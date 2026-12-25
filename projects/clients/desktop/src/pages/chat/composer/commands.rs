//! Slash commands in the message box: the list offered while a `/word` is typed, and
//! running one. The core says what a command is and does the work; a command that only
//! shows something opens the window's own place for it.

use dusk_protocol::client::{Answer, COMMANDS, Command, parse};
use gpui_kit::*;

use crate::{
    modal::Modal,
    pages::settings::SettingsPage,
    workspace::{Center, Right, Workspace},
};

/// The commands this window has a place for; the rest are the TUI's panels so far.
const OFFERED: &[&str] = &[
    "/new",
    "/compact",
    "/fork",
    "/goal",
    "/graph",
    "/resume",
    "/model",
    "/effort",
    "/context",
    "/settings",
    "/update",
    "/migrate",
];

impl Workspace {
    /// What the box's text may go on to while it is one `/word`.
    pub(in crate::pages::chat) fn command_matches(
        &self,
        cx: &App,
    ) -> Vec<(&'static str, &'static str)> {
        let typed = self.composer.read(cx).value();
        if !typed.starts_with('/') || typed.contains(char::is_whitespace) {
            return Vec::new();
        }
        // In the order this window offers them: the common ones first.
        OFFERED
            .iter()
            .filter(|name| name.starts_with(typed.as_ref()))
            .filter_map(|name| COMMANDS.iter().find(|(known, _)| known == name))
            .copied()
            .collect()
    }

    /// Runs the text when it is a command that does not go to the thread as a message.
    /// True when the text was taken: run, or refused with the reason shown.
    pub(in crate::pages::chat) fn run_command(
        &mut self,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let command = match parse(text) {
            None => return false,
            Some(Err(error)) => {
                self.fail(error, cx);
                return true;
            }
            Some(Ok(command)) => command,
        };
        if command.runs_in_thread() {
            // The thread runs it; without a chat there is nothing to run it on.
            if self.shown.is_some() {
                return false;
            }
            self.fail(anyhow::anyhow!("open a chat to use this command"), cx);
            return true;
        }
        self.write_composer("", window, cx);
        match command {
            Command::New => self.new_chat(None, window, cx),
            Command::Temporary => {
                let project = self.project_for_new_chat(cx);
                self.new_temporary_chat(project.as_deref(), window, cx);
            }
            Command::Resume { .. } => self.modal = Some(Modal::Search),
            Command::Model {
                name: Some(name), ..
            } => self.choose_model(name, cx),
            Command::Effort {
                level: Some(level), ..
            } => self.choose_effort(&level, cx),
            // The models' menu, whatever was open; the effort stands at its foot.
            Command::Model { name: None, .. } | Command::Effort { level: None, .. } => {
                self.picker = None;
                self.picker_closed = None;
                self.toggle_models(window, cx);
            }
            Command::Settings => self.open_settings(cx),
            // The server describes the shown chat's project in the background.
            Command::Graph { argument, .. } => {
                let thread_id = self.shown.clone();
                self.core.call(
                    cx,
                    move |client| async move {
                        let command = Command::Graph {
                            argument,
                            thread_id,
                        };
                        client.command(command).await
                    },
                    |ws, result, cx| {
                        match result {
                            Ok(Answer::GraphRun(run)) => {
                                ws.toast(
                                    format!(
                                        "{} in the background. The Project Graph plugin shows it.",
                                        run.title()
                                    ),
                                    cx,
                                );
                            }
                            Ok(_) => {}
                            Err(error) => return ws.fail(error, cx),
                        }
                        cx.notify();
                    },
                )
            }
            Command::Update { .. } => {
                self.center = Center::Settings;
                self.settings_page = SettingsPage::Updates;
                self.load_settings(cx);
                self.load_page(SettingsPage::Updates, cx);
            }
            Command::Context { .. } => {
                self.right_hidden = false;
                self.folded.remove(&Right::Overview);
                self.load_context(cx);
            }
            Command::Migrate { .. } => self.core.call(
                cx,
                move |client| async move { client.command(command).await },
                |ws, result, cx| {
                    match result {
                        Ok(Answer::Migrated(path)) => {
                            ws.toast(format!("Saved to {}", path.display()), cx);
                        }
                        Ok(_) => {}
                        Err(error) => return ws.fail(error, cx),
                    }
                    cx.notify();
                },
            ),
            other => {
                let name = text.split_whitespace().next().unwrap_or_default();
                tracing::debug!("no place in the window for {other:?}");
                self.fail(anyhow::anyhow!("{name} has no window here yet"), cx);
            }
        }
        cx.notify();
        true
    }
}
