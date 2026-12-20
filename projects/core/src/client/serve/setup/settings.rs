//! Requests that change the settings.

use super::super::Server;
use crate::config::{Config, RecordMode};
use anyhow::{Result, ensure};
use dusk_protocol::{
    client::{Response, SettingsRequest, Switch},
    config::ApprovalPolicy,
    release::Channel,
};

use dusk_protocol::{client::Command, model::Effort};
use serde_json::Value;

pub(in crate::client::serve) struct WebEdit {
    before: Value,
    after: Value,
    chat: Option<ChatEdit>,
}
enum ChatEdit {
    Model(String, Option<String>, Option<String>),
    Effort(String, Option<Effort>, Option<Effort>),
}
impl Server {
    fn browser(&self) -> bool {
        self.clients
            .get(&self.caller)
            .is_some_and(|c| c.scope.name() == "web")
    }

    pub(in crate::client::serve) async fn select_model(
        &mut self,
        cmd: Command,
    ) -> Result<Response> {
        let web = self.browser();
        ensure!(!web || !self.web_locked, "Web settings are read-only");
        let previous = web.then(|| self.runtime.config().current());
        let chat = match &cmd {
            Command::Model {
                thread_id: Some(t), ..
            }
            | Command::Effort {
                thread_id: Some(t), ..
            } if web => Some((
                t.clone(),
                matches!(&cmd, Command::Model { .. }),
                self.runtime.model_of(Some(t)).await?,
                self.runtime.effort(Some(t)).await?,
            )),
            _ => None,
        };
        let answer = crate::message::commands::answer(cmd, &self.runtime).await?;
        let edit = match chat {
            Some((id, true, old, _)) => {
                let new = self.runtime.model_of(Some(&id)).await?;
                (new != old).then_some(ChatEdit::Model(id, old, new))
            }
            Some((id, false, _, old)) => {
                let new = self.runtime.effort(Some(&id)).await?;
                (new != old).then_some(ChatEdit::Effort(id, old, new))
            }
            None => None,
        };
        self.record_edit(previous, edit);
        Ok(Response::Answer(Box::new(answer)))
    }

    fn record_edit(&mut self, previous: Option<std::sync::Arc<Config>>, chat: Option<ChatEdit>) {
        if let Some(previous) = previous
            && let (Ok(mut before), Ok(mut after)) = (
                serde_json::to_value(&*previous),
                serde_json::to_value(&*self.runtime.config().current()),
            )
            && (before != after || chat.is_some())
        {
            // Do not keep unrelated secrets in the undo stack.
            if let (Some(b), Some(a)) = (before.as_object_mut(), after.as_object_mut()) {
                let same = b
                    .iter()
                    .filter(|(k, v)| a.get(*k) == Some(*v))
                    .map(|(k, _)| k.clone())
                    .collect::<Vec<_>>();
                for k in same {
                    a.remove(&k);
                    b.remove(&k);
                }
            }
            if self.web_edits.len() >= 32 {
                self.web_edits.pop_front();
            }
            self.web_edits.push_back(WebEdit {
                before,
                after,
                chat,
            });
            self.broadcast_settings();
        }
    }

    pub(in crate::client::serve) async fn settings(
        &mut self,
        request: SettingsRequest,
    ) -> Result<Response> {
        let web = self.browser();
        if let SettingsRequest::WebControl { writable, undo } = request {
            if let Some(enabled) = writable {
                self.web_locked = !enabled;
            }
            if undo {
                let WebEdit {
                    before,
                    after,
                    chat,
                } = self.web_edits.back().ok_or_else(|| {
                    anyhow::anyhow!("No more web settings to undo in this session")
                })?;
                let restored = self.runtime.config().try_update(|current| {
                    let mut value = serde_json::to_value(current)?;
                    restore(&mut value, before, after);
                    let cfg: Config = serde_json::from_value(value)
                        .map_err(|_| anyhow::anyhow!("Cannot restore these settings"))?;
                    cfg.to_yaml()?;
                    Ok(cfg)
                })?;
                let providers = before["providers"] != after["providers"];
                crate::init::logs::set_enabled(restored.logging().enabled);
                if before["model"] != after["model"] || providers {
                    self.runtime.restore_selected_model()?;
                }
                match chat {
                    Some(ChatEdit::Model(id, old, new))
                        if &self.runtime.model_of(Some(id)).await? == new =>
                    {
                        self.runtime
                            .restore_chat_choice(id, old.as_deref(), None)
                            .await?
                    }
                    Some(ChatEdit::Effort(id, old, new))
                        if &self.runtime.effort(Some(id)).await? == new =>
                    {
                        self.runtime
                            .restore_chat_choice(id, None, Some(*old))
                            .await?
                    }
                    _ => {}
                }
                self.web_edits.pop_back();
                if providers {
                    for name in restored.providers().keys() {
                        self.runtime.reconnect_provider(name, None)?;
                    }
                }
                self.broadcast_settings();
            }
            return Ok(Response::Number(u64::from(!self.web_locked)));
        }
        let read = matches!(
            &request,
            SettingsRequest::ProviderProxy { lines: None, .. }
                | SettingsRequest::ProviderChats { .. }
        );
        ensure!(
            !web || !self.web_locked || read,
            "Web settings are read-only. Enable editing in the desktop app."
        );
        let previous = (web && !read).then(|| self.runtime.config().current());
        // What changed, by its config key or the request's name; never the value.
        let changed = match &request {
            SettingsRequest::Config { key, .. } => key.clone(),
            SettingsRequest::PluginSetting { plugin, key, .. } => format!("plugins.{plugin}.{key}"),
            other => {
                crate::client::scope::name(&dusk_protocol::client::Request::Settings(other.clone()))
                    .trim_start_matches("settings.")
                    .to_owned()
            }
        };
        let answer = self.change_settings(request).await;
        self.record_edit(previous, None);
        if answer.is_ok() {
            self.runtime
                .hooks()
                .record("setting.change", serde_json::json!({ "key": changed }));
        }
        answer
    }

    fn broadcast_settings(&self) {
        self.subscribers.lock().retain(|s| {
            !s.scope.reads_status()
                || s.queue
                    .send(dusk_protocol::client::Event::SettingsChanged)
                    .is_ok()
        });
    }

    async fn change_settings(&self, request: SettingsRequest) -> Result<Response> {
        let runtime = &self.runtime;
        match request {
            SettingsRequest::WebControl { .. } => unreachable!(),
            SettingsRequest::ProviderProxy { name, lines } => {
                return Ok(Response::Text(
                    runtime.provider_proxy(&name, lines.map(|s| s.0))?,
                ));
            }
            SettingsRequest::ContextPolicy(policy) => {
                return Ok(Response::Number(runtime.set_context_policy(policy)?));
            }
            SettingsRequest::MaxAgentsAtWork(limit) => runtime.set_max_agents_at_work(limit)?,
            SettingsRequest::IdleScreenMinutes(minutes) => {
                runtime.set_idle_screen_minutes(minutes)?;
                let saved = runtime.config().current().appearance().idle_screen_minutes;
                return Ok(Response::Number(saved.into()));
            }
            SettingsRequest::ModelTimeout(seconds) => {
                runtime.set_model_timeout(seconds)?;
                let saved = runtime.config().current().limits().model_timeout_seconds;
                return Ok(Response::Number(saved.into()));
            }
            SettingsRequest::MaxAttempts(attempts) => {
                runtime.set_max_attempts(attempts)?;
                let saved = runtime.config().current().limits().max_attempts;
                return Ok(Response::Number(saved.into()));
            }
            SettingsRequest::AutoCompactPercent(percent) => {
                runtime.set_auto_compact_percent(percent)?;
                let saved = runtime.config().current().limits().auto_compact_percent;
                return Ok(Response::Number(saved));
            }
            SettingsRequest::MemoryChars(chars) => runtime.set_memory_chars(chars)?,
            SettingsRequest::WorkHistoryChars(chars) => {
                runtime.set_work_history_chars(chars)?;
                let saved = runtime.config().current().work_history().max_chars;
                return Ok(Response::Number(saved as u64));
            }
            SettingsRequest::TeamAtOnce(at_once) => {
                runtime.set_default_team_at_once(at_once)?;
                let saved = runtime.config().current().limits().team_at_once;
                return Ok(Response::Number(saved as u64));
            }
            SettingsRequest::PlanTextChars(chars) => {
                runtime.set_plan_text_chars(chars)?;
                let saved = runtime.config().current().limits().plan_text_chars;
                return Ok(Response::Number(saved as u64));
            }
            SettingsRequest::ResumeWithinSeconds(seconds) => {
                runtime.set_resume_within_seconds(seconds)?;
                let saved = runtime.config().current().limits().resume_within_seconds;
                return Ok(Response::Number(saved.into()));
            }
            SettingsRequest::DropKeepTurns(turns) => {
                self.save(|config| config.set_drop_keep_turns(turns))?;
                let saved = runtime.config().current().limits().drop_keep_turns;
                return Ok(Response::Number(saved.into()));
            }
            SettingsRequest::ClearLogs => return Ok(Response::Number(runtime.clear_logs()?)),
            SettingsRequest::Reset(keys) => runtime.reset_settings(&keys)?,
            SettingsRequest::Config { key, value } => {
                return Ok(Response::Text(runtime.set_config_key(&key, &value)?));
            }
            SettingsRequest::Switch { switch, on } => self.switch(switch, on)?,
            SettingsRequest::BranchPrefix(prefix) => runtime.set_branch_prefix(&prefix)?,
            SettingsRequest::Preset(preset) => runtime.apply_preset(preset)?,
            SettingsRequest::Arbiter(arbiter) => runtime.set_arbiter(arbiter)?,
            SettingsRequest::ModelTier { tier, model } => runtime.set_model_tier(tier, model)?,
            SettingsRequest::NextMode => return Ok(Response::Text(runtime.next_mode()?)),
            SettingsRequest::Mode(name) => runtime.set_mode(&name)?,
            SettingsRequest::Connect {
                kind,
                name,
                base_url,
                api_key,
            } => {
                let api_key = api_key.map(|key| key.0);
                let name = runtime.connect_provider(kind, name, base_url, api_key)?;
                return Ok(Response::Text(name));
            }
            SettingsRequest::SignIn { kind } => {
                return Ok(Response::Text(runtime.sign_in(&kind).await?));
            }
            SettingsRequest::CheckProvider(target) => {
                return Ok(Response::Provider(runtime.check_provider(target).await?));
            }
            SettingsRequest::ReconnectProvider { name, api_key } => {
                runtime.reconnect_provider(&name, api_key.map(|key| key.0))?;
                let target = dusk_protocol::client::ProviderTarget::Saved { name };
                return Ok(Response::Provider(runtime.check_provider(target).await?));
            }
            SettingsRequest::RemoveProvider { name } => runtime.remove_provider(&name)?,
            SettingsRequest::ProviderEnabled { name, enabled } => {
                runtime.set_provider_enabled(&name, enabled)?;
            }
            SettingsRequest::ProviderChats { name } => {
                return Ok(Response::Names(runtime.provider_chats(&name).await?));
            }
            SettingsRequest::ModelsHidden {
                provider,
                models,
                hidden,
            } => runtime.set_models_hidden(&provider, &models, hidden)?,
            SettingsRequest::RemoveAllProviders => runtime.remove_all_providers()?,
            SettingsRequest::SetSecret { name, value } => {
                runtime.set_secret(&name, &value.0).await?
            }
            SettingsRequest::DeleteSecret { name } => runtime.delete_secret(&name).await?,
            SettingsRequest::Voice(voice) => runtime.set_voice(voice)?,
            SettingsRequest::PluginEnabled { name, enabled } => {
                runtime.set_plugin_enabled(&name, enabled).await?;
            }
            SettingsRequest::SetContractPlugin {
                contract,
                host,
                plugin,
            } => {
                runtime.set_contract_plugin(&contract, &host, &plugin)?;
                // Read again under the new routing, not at the next period.
                self.pulls.all_due();
            }
            SettingsRequest::PluginSetting { plugin, key, value } => {
                runtime
                    .set_plugin_setting(&plugin, &key, value.as_deref())
                    .await?;
            }
            SettingsRequest::PluginSecret { plugin, key, value } => {
                runtime.set_plugin_secret(&plugin, &key, &value.0)?;
            }
        }
        Ok(Response::Done)
    }

    pub(in crate::client::serve) fn switch(&self, switch: Switch, on: bool) -> Result<()> {
        let runtime = &self.runtime;
        match switch {
            Switch::Agent(name) => runtime.set_agent_enabled(&name, on),
            Switch::Tool(name) => runtime.set_tool_enabled(&name, on),
            Switch::Skill(name) => runtime.set_skill_enabled(&name, on),
            Switch::SkillPack(name) => runtime.set_pack_enabled(&name, on),
            Switch::Mcp(name) => runtime.set_mcp_enabled(&name, on),
            Switch::Memory => runtime.set_memory_enabled(on),
            Switch::WorkHistory => runtime.set_work_history_enabled(on),
            Switch::DevChannel => runtime.set_update_channel(match on {
                true => Channel::Dev,
                false => Channel::Stable,
            }),
            Switch::Approvals(ApprovalPolicy::Sandbox) if on => {
                ensure!(
                    runtime.config().current().command_wrapper().is_some(),
                    "no plugin confines commands: install Sandbox from the Workshop"
                );
                runtime.set_approvals(ApprovalPolicy::Sandbox)
            }
            Switch::Approvals(policy) => runtime.set_approvals(match on {
                true => policy,
                false => ApprovalPolicy::Ask,
            }),
            Switch::Logging => runtime.set_logging_enabled(on),
            Switch::Notifications => runtime.set_notifications(on),
            Switch::SoundNotifications => runtime.set_sound_notifications(on),
            Switch::AutoCompact => runtime.set_auto_compact(on),
            Switch::WaitForProvider => self.save(|config| config.set_wait_for_provider(on)),
            Switch::RecordChanges => self.save(|config| config.set_record_changes(on)),
            Switch::HideKeys => self.save(|config| config.set_hide_keys(on)),
            Switch::SkillNudges => self.save(|config| config.set_skill_nudges(on)),
            Switch::Teams => self.save(|config| config.set_teams(on)),
            Switch::RecordReasoning => self.save(|config| {
                config.set_record(match on {
                    true => RecordMode::Full,
                    false => RecordMode::Answer,
                })
            }),
            Switch::Saver(saver) => self.save(|config| config.set_saver(saver, on)),
        }
    }

    /// Saves a switch that only the config file holds; every turn reads it as it starts.
    fn save(&self, change: impl FnOnce(&mut Config)) -> Result<()> {
        self.runtime.config().update(change)?;
        Ok(())
    }
}

/// Reverse only the fields that still hold the value written by the browser.
fn restore(now: &mut serde_json::Value, before: &serde_json::Value, after: &serde_json::Value) {
    if before == after {
        return;
    }
    if now == after {
        *now = before.clone();
        return;
    }
    if let (Some(n), Some(b), Some(a)) =
        (now.as_object_mut(), before.as_object(), after.as_object())
    {
        for (key, value) in a {
            if let Some(old) = b.get(key) {
                if let Some(current) = n.get_mut(key) {
                    restore(current, old, value)
                }
            } else if n.get(key) == Some(value) {
                n.remove(key);
            }
        }
        for (key, value) in b {
            if !a.contains_key(key) && !n.contains_key(key) {
                n.insert(key.clone(), value.clone());
            }
        }
    }
}
#[test]
fn web_undo_keeps_desktop_edits() {
    use serde_json::json;
    let mut now = json!({"limits":{"a":4,"b":7},"c":true});
    restore(
        &mut now,
        &json!({"limits":{"a":1,"b":2}}),
        &json!({"limits":{"a":4,"b":5},"c":true}),
    );
    assert_eq!(now, json!({"limits":{"a":1,"b":7}}));
}
