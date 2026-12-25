//! Chat, notifications, version control, approvals, memory and limits.
pub(super) mod advanced;
pub mod arbiter;
pub mod compaction;
pub(super) mod economy;
mod limit_editor;
pub(super) mod limits;
mod sound;

use crate::ui::Reported;
use dusk_protocol::{client::Switch as CoreSwitch, config::SettingRow};
use gpui_kit::{
    component::{
        Disableable,
        button::Button,
        input::{Input, InputState},
        switch::Switch,
    },
    *,
};
pub use limit_editor::LimitEdit;
use limit_editor::save_limit;
pub(super) use limit_editor::{Limit, stepper};

use super::{SettingsPage, list, loading, marks, setting, setting_hinted};
use crate::{
    ui::{
        controls,
        controls::{Fit, Height},
        widgets,
    },
    workspace::Workspace,
};

pub fn render(ws: &mut Workspace, page: SettingsPage, cx: &mut Context<Workspace>) -> Div {
    let body = div().flex().flex_col().gap_6();
    match page {
        SettingsPage::Chat => {
            let compaction = ws.settings.clone().map(|settings| {
                let economy = super::economy::render(ws, &settings, cx);
                (super::compaction::render(ws, &settings, cx), economy)
            });
            let body = body.child(list(
                [setting(ws, SettingRow::Mode, cx).child(
                    div()
                        .relative()
                        .child(
                            Button::new("settings-mode")
                                .fit(Height::Form)
                                .outline()
                                .label(crate::pages::chat::mode_menu::title(&ws.status.mode))
                                .dropdown_caret(true)
                                .tooltip(crate::i18n::UI_PICK_A_MODE.get())
                                .on_press(
                                    "settings.mode",
                                    cx.listener(|ws, _, _, cx| {
                                        ws.toggle_picker(crate::workspace::Picker::Mode, cx)
                                    }),
                                ),
                        )
                        .children(
                            matches!(ws.picker, Some(crate::workspace::Picker::Mode)).then(|| {
                                widgets::on_top(widgets::appear(
                                    "settings-mode-open",
                                    crate::pages::chat::mode_menu::render(ws, true, cx),
                                ))
                            }),
                        ),
                )],
                cx,
            ));
            match compaction {
                Some(((rows, warning), economy)) => body
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(list(rows, cx))
                            .children(warning),
                    )
                    .child(economy),
                None => body.child(loading(cx)),
            }
        }
        // The switches are part of the status, which the core sends again when they change.
        SettingsPage::Notifications => {
            let (notifications, sound) = (ws.status.notifications, ws.status.sound_notifications);
            body.child(list(
                [
                    switch_line(
                        ws,
                        SettingRow::Notifications,
                        notifications,
                        CoreSwitch::Notifications,
                        cx,
                    ),
                    switch_line(
                        ws,
                        SettingRow::Sound,
                        sound,
                        CoreSwitch::SoundNotifications,
                        cx,
                    ),
                    sound::line(ws, cx),
                ],
                cx,
            ))
        }
        SettingsPage::VersionControl => match ws.settings.clone() {
            Some(settings) => {
                let prefix = settings.version_control.branch_prefix.clone();
                let current = if prefix.is_empty() {
                    "Branches the agents make have no prefix".to_owned()
                } else {
                    format!("Now: {prefix}")
                };
                body.child(list(
                    [setting_hinted(ws, SettingRow::BranchPrefix, &current, cx)
                        .child(
                            div()
                                .w(px(200.))
                                .child(Input::new(&ws.branch_input).fit(Height::Form)),
                        )
                        .child(
                            Button::new("branch-prefix-save")
                                .fit(Height::Form)
                                .outline()
                                .label(crate::i18n::UI_SAVE.get())
                                .on_press(
                                    "settings.branch_prefix_save",
                                    cx.listener(|ws, _, _, cx| ws.save_branch_prefix(cx)),
                                ),
                        )],
                    cx,
                ))
            }
            None => body.child(loading(cx)),
        },
        // One mode at a time, so a radio list; Auto's own settings follow under it.
        SettingsPage::Approvals => {
            let choices = list(
                crate::pages::welcome::access::choices(
                    ws,
                    crate::pages::welcome::access::Place::Settings,
                    cx,
                ),
                cx,
            );
            body.child(marks::mark(ws, SettingRow::Approvals, choices, cx))
        }
        SettingsPage::Memory => match ws.settings.clone() {
            Some(settings) => body.child(list(
                [
                    switch_line(
                        ws,
                        SettingRow::Memory,
                        settings.memory.enabled,
                        CoreSwitch::Memory,
                        cx,
                    ),
                    size_line(
                        ws,
                        SettingRow::MemorySize,
                        settings.memory.max_chars,
                        (true, settings.memory.enabled),
                        cx,
                    ),
                    switch_line(
                        ws,
                        SettingRow::WorkHistory,
                        settings.work_history.enabled,
                        CoreSwitch::WorkHistory,
                        cx,
                    ),
                    size_line(
                        ws,
                        SettingRow::WorkHistorySize,
                        settings.work_history.max_chars,
                        (false, settings.work_history.enabled),
                        cx,
                    ),
                    switch_line(
                        ws,
                        SettingRow::SkillNudges,
                        settings.skill_nudges,
                        CoreSwitch::SkillNudges,
                        cx,
                    ),
                ],
                cx,
            )),
            None => body.child(loading(cx)),
        },

        SettingsPage::Limits => match ws.settings.clone() {
            Some(settings) => body.children(super::limits::groups(ws, &settings, cx)),
            None => body.child(loading(cx)),
        },
        SettingsPage::Advanced => {
            let body = match ws.settings.clone() {
                Some(settings) => body.children(super::advanced::groups(ws, &settings, cx)),
                None => body.child(loading(cx)),
            };
            body.child(super::uninstall::danger_zone(cx))
        }
        SettingsPage::Models
        | SettingsPage::WebAccess
        | SettingsPage::Voice
        | SettingsPage::Agents
        | SettingsPage::Skills
        | SettingsPage::Tools
        | SettingsPage::Mcp
        | SettingsPage::Appearance
        | SettingsPage::AboutMe
        | SettingsPage::Keyboard
        | SettingsPage::Updates
        | SettingsPage::Usage
        | SettingsPage::Secrets
        | SettingsPage::Permissions
        | SettingsPage::StoreSources
        | SettingsPage::Plugins => body,
    }
}

/// A size in characters as a few steps; one the config holds beside them shows as it is.
/// Off while its feature is off, since the size then means nothing.
fn size_line(
    ws: &Workspace,
    row: SettingRow,
    current: usize,
    (memory, enabled): (bool, bool),
    cx: &mut Context<Workspace>,
) -> Div {
    let mut sizes = vec![1000, 2000, 4000, 8000];
    if !sizes.contains(&current) {
        sizes.push(current);
        sizes.sort_unstable();
    }
    let mut choices = div().flex().flex_row().gap_1();
    for size in sizes {
        let button = Button::new(SharedString::from(format!("{row:?}-{size}")))
            .compact()
            // Whole thousands read as 2k, not 2.0k.
            .label(match size % 1000 {
                0 => format!("{}k", size / 1000),
                _ => widgets::short(size as u64),
            })
            .on_press(
                "settings.memory_chars",
                cx.listener(move |ws, _, _, cx| ws.set_chars(memory, size, cx)),
            );
        choices = choices.child(controls::choice(button, size == current, cx).disabled(!enabled));
    }
    let hint = match enabled {
        true => row.hint().to_owned(),
        false => format!("{}. Switch it on to change the size", row.hint()),
    };
    setting_hinted(ws, row, &hint, cx).child(choices)
}

pub(super) fn switch_line(
    ws: &Workspace,
    row: SettingRow,
    on: bool,
    switch: CoreSwitch,
    cx: &mut Context<Workspace>,
) -> Div {
    setting(ws, row, cx).child(Switch::new(row.label()).checked(on).on_click(cx.listener(
        move |ws, on: &bool, _, cx| {
            crate::ui::reported::report("settings.switch", cx);
            ws.switch(switch.clone(), *on, cx)
        },
    )))
}

impl Workspace {
    pub fn next_mode(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.shown.clone() else {
            if let Some(list) = self
                .settings
                .as_ref()
                .map(|settings| &settings.modes)
                .filter(|m| !m.is_empty())
            {
                let i = list
                    .iter()
                    .position(|m| m.name == self.chat_mode())
                    .map_or(0, |i| (i + 1) % list.len());
                self.mode_next = Some(list[i].name.clone());
                cx.notify();
            } else {
                self.load_settings(cx);
            }
            return;
        };
        self.core.call(
            cx,
            move |client| async move { client.threads().set_mode(&id, None).await },
            |ws, result, cx| {
                if let Err(error) = result {
                    ws.fail(error, cx);
                }
            },
        );
    }

    fn set_chars(&mut self, memory: bool, chars: usize, cx: &mut Context<Self>) {
        self.core.call(
            cx,
            move |client| async move {
                match memory {
                    true => client.settings().memory_chars(chars).await,
                    false => client
                        .settings()
                        .work_history_chars(chars)
                        .await
                        .map(|_| ()),
                }
            },
            |ws, result, cx| match result {
                Ok(()) => ws.load_settings(cx),
                Err(error) => ws.fail(error, cx),
            },
        );
    }

    pub fn save_branch_prefix(&mut self, cx: &mut Context<Self>) {
        let prefix = self.branch_input.read(cx).value().trim().to_owned();
        self.core.call(
            cx,
            move |client| async move { client.settings().branch_prefix(&prefix).await },
            |ws, result, cx| match result {
                Ok(()) => ws.load_settings(cx),
                Err(error) => ws.fail(error, cx),
            },
        );
    }
}
