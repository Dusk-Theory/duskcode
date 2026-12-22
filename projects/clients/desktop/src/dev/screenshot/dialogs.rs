//! Screenshot scenarios for dialogs.

use super::*;

pub(super) fn settings(ws: &mut Workspace, value: &str, cx: &mut Context<Workspace>) {
    ws.settings_page = match value {
        "ai" | "llm" | "model" | "models" => SettingsPage::Models,
        "voice" => SettingsPage::Voice,
        "chat" => SettingsPage::Chat,
        "safety" | "approvals" => SettingsPage::Approvals,
        "permissions" => SettingsPage::Permissions,
        "web" => SettingsPage::WebAccess,
        "secrets" => SettingsPage::Secrets,
        "limits" => SettingsPage::Limits,
        "me" => SettingsPage::AboutMe,
        "notifications" => SettingsPage::Notifications,
        "vcs" => SettingsPage::VersionControl,
        "sources" => SettingsPage::StoreSources,
        "memory" => SettingsPage::Memory,
        "advanced" => SettingsPage::Advanced,
        "keyboard" => SettingsPage::Keyboard,
        "updates" => SettingsPage::Updates,
        "usage" => SettingsPage::Usage,
        "plugins" => SettingsPage::Plugins,
        _ => SettingsPage::Appearance,
    };
    ws.center = Center::Settings;
    ws.load_settings(cx);
    ws.load_page(ws.settings_page, cx);
}
pub(super) fn modal(
    ws: &mut Workspace,
    value: &str,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    match value {
        kind if kind.starts_with("source-") => {
            crate::dev::sources::open(ws, &kind["source-".len()..], cx)
        }
        "search" => ws.modal = Some(Modal::Search),
        "connect" => ws.modal = Some(Modal::ConnectProvider),
        "project" => ws.open_form(None, window, cx),
        "schedule" => ws.open_schedule_editor(None, window, cx),
        // After `fake=team`: the yes Stop team asks for, members at once and a task's card.
        "team-stop" => ws.ask_stop_team(cx),
        // After `fake=plans`.
        "plan-delete" => {
            if let Some(plan) = ws.plan.plans.first().cloned() {
                ws.ask_delete_plan(plan, cx);
            }
        }
        "plan-delete-old" => ws.ask_delete_old_plans(cx),
        // The card of task #4, blocked on the lead with a note; #5 failed, with Retry.
        "task-card" => ws.open_task_card("t4", cx),
        "task-card-failed" => ws.open_task_card("t5", cx),
        "team-at-once" => {
            if let Some(team) = ws.overview.team.clone() {
                ws.ask_team_at_once(&team, cx);
            }
        }
        // The arbiter's window, with a few things said so its timeline has rows.
        "whatsnew" => {
            ws.modal = Some(crate::modal::Modal::WhatsNew {
                from: Some("0.73.3".to_owned()),
            });
        }
        "arbiter" => {
            use crate::pages::chat::transcript::{CHAT, Exchange, ExchangeKind};
            let Some(thread_id) = ws.shown.clone() else {
                return;
            };
            if let Some(chat) = ws.chats.get_mut(&thread_id) {
                let now = std::time::Instant::now();
                let said = [
                    (
                        2400,
                        CHAT,
                        "Ember-79",
                        ExchangeKind::Asked,
                        "Second design pass on the dashboard. You must edit src/App.jsx and src/index.css.",
                    ),
                    (
                        1900,
                        "Ember-79",
                        CHAT,
                        ExchangeKind::Reported,
                        "finished:\nStatus: done.\n\nPer file:\n- **tailwind.config.js**: palette replaced with the pass-3 tokens",
                    ),
                    (
                        700,
                        "Ember-79",
                        "arbiter",
                        ExchangeKind::Approval,
                        "run `npm run build` in app/frontend",
                    ),
                    (
                        690,
                        "arbiter",
                        "Ember-79",
                        ExchangeKind::Allowed,
                        "A build inside the project folder changes nothing outside it.",
                    ),
                    (
                        40,
                        "arbiter",
                        "Ember-79",
                        ExchangeKind::Denied,
                        "Deleting the lockfile is outside what was asked.",
                    ),
                ];
                for (ago, from, to, kind, text) in said {
                    chat.exchanges.push(Exchange {
                        at: now - Duration::from_secs(ago),
                        from: from.into(),
                        to: to.into(),
                        kind,
                        text: text.into(),
                    });
                }
            }
            ws.modal = Some(Modal::Arbiter { thread_id });
        }
        "agents" => {
            ws.modal = ws
                .shown
                .clone()
                .map(|thread_id| Modal::Agents { thread_id });
        }
        _ => ws.modal = None,
    }
}
pub(super) fn picker(
    ws: &mut Workspace,
    value: &str,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    if ws.providers.is_empty() {
        ws.load_models(cx);
    }
    // The mode's button reads the modes as it opens its menu; so does this.
    if ws.settings.is_none() {
        ws.load_settings(cx);
    }
    // The models list of Settings opens as its button does.
    if value == "new" {
        ws.picker = None;
        ws.toggle_default_models(window, cx);
    } else if value == "schedule" {
        // The models list of the scheduled task's window, after `modal=schedule`.
        ws.picker = None;
        let chosen = ws.schedule_model();
        ws.toggle_models_list(Picker::Schedule, Some(&chosen), window, cx);
    } else if let Some(tier) = value
        .strip_prefix("tier:")
        .and_then(dusk_protocol::config::ModelTier::parse)
    {
        ws.picker = None;
        let chosen = ws.status.model_tiers.get(tier).chosen.clone();
        ws.toggle_models_list(Picker::Tier(tier), chosen.as_deref(), window, cx);
    } else {
        ws.picker = None;
        ws.picker_closed = None;
        match value {
            "mode" => ws.picker = Some(Picker::Mode),
            "access" => ws.picker = Some(Picker::Access),
            // As a click opens it: the provider in use unfolded and the search
            // has the keys, so `key=` steps type into it. `custom` unfolds the
            // section at the list's end too.
            other => {
                ws.custom_open = other == "custom";
                ws.toggle_models(window, cx);
            }
        }
    }
    cx.notify();
}
pub(super) fn menu(
    ws: &mut Workspace,
    value: &str,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let id = ws.shown.clone().unwrap_or_default();
    match value {
        "path" => ws.path_menu = true,
        "delete" => {
            ws.modal = Some(Modal::Delete {
                thread_id: id,
                title: "Explain get() Function and Risk".into(),
            })
        }
        "remove-project" => {
            let kept = dusk_protocol::project::KeptBranch {
                branch: "agent/fix-login".into(),
                dir: "/Users/me/code/app-worktrees/agent-fix-login".into(),
                why: "2 uncommitted files, 1 commit not merged".into(),
            };
            ws.modal = Some(Modal::RemoveProject {
                id: String::new(),
                removal: dusk_protocol::project::ProjectRemoval {
                    chats: 12,
                    kept: vec![kept],
                },
            })
        }
        "rename" => {
            let title = cx.new(|cx| {
                let mut input = InputState::new(window, cx);
                input.set_value("Explain get() Function and Risk", window, cx);
                input
            });
            ws.modal = Some(Modal::Rename {
                thread_id: id,
                title,
            })
        }
        "voice" => {
            ws.modal = Some(Modal::VoiceMissing {
                speech: crate::pages::settings::ai::voice::Speech::Recognition,
            })
        }
        "rollback" => {
            ws.modal = Some(Modal::Rollback {
                thread_id: id,
                sequence: 1,
                at: 0,
                text: String::new(),
            })
        }
        _ => ws.chat_menu = Some((id, point(px(320.), px(300.)))),
    }
    cx.notify();
}
pub(super) fn plugins(
    ws: &mut Workspace,
    value: &str,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let (what, arg) = value.split_once(':').unwrap_or((value, ""));
    match what {
        "menu" => ws.toggle_plugins_menu(cx),
        "open" => crate::dev::plugins::open(ws, arg, cx),
        // Through the core, from a real plugin's process.
        "real" => {
            if let Some((plugin, part)) = arg.split_once('/') {
                let key = crate::plugins::Key {
                    plugin: plugin.into(),
                    part: part.into(),
                };
                ws.open_plugin_part(key, cx);
            }
        }
        "search" => {
            let search = ws.plugins.search.clone();
            search.update(cx, |search, cx| {
                search.set_value(arg.to_owned(), window, cx)
            });
        }
        "fold" => {
            let dock = match arg {
                "bottom" => &mut ws.plugins.bottom,
                _ => &mut ws.plugins.right,
            };
            dock.collapsed = !dock.collapsed;
        }
        // As if the bottom dock's edge were dragged to this height.
        "height" => match arg.parse::<f32>() {
            Ok(height) => ws.plugins.bottom_height = height,
            Err(_) => eprintln!("plugins=height wants a number: {arg}"),
        },
        "notice" => ws.plugin_notice("notes", arg, cx),
        other => eprintln!("no such plugins step: {other}"),
    }
    cx.notify();
}
