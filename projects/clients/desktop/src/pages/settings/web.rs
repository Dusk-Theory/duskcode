//! Browser sharing, permissions and undo for web changes.

use super::{list, setting, setting_hinted};
use crate::{
    ui::{
        Reported, Type, controls,
        controls::{Fit, Height},
    },
    workspace::Workspace,
};
use dusk_protocol::config::SettingRow;
use gpui_kit::{
    component::{ActiveTheme, Disableable, IconName, button::Button, input::Input, switch::Switch},
    *,
};

pub(super) fn render(ws: &Workspace, cx: &mut Context<Workspace>) -> Div {
    let mut web = vec![web_line(ws, cx), web_global_line(ws, cx)];
    web.push(
        super::line(
            "Edit shared settings",
            "Allow the browser to change this core’s settings for this session",
            cx,
        )
        .child(
            Switch::new("web-writable")
                .checked(ws.web_writable)
                .on_click(cx.listener(|ws, on: &bool, _, cx| ws.web_control(Some(*on), false, cx))),
        ),
    );
    web.push(
        super::line(
            "Web changes",
            "Undo the last saved web edit in this session. Later desktop edits stay.",
            cx,
        )
        .child(
            Button::new("undo-web")
                .fit(Height::Form)
                .label(crate::i18n::UI_UNDO_WEB_CHANGE.get())
                .on_press(
                    "settings.undo_web",
                    cx.listener(|ws, _, _, cx| ws.web_control(None, true, cx)),
                ),
        ),
    );
    web.extend(web_address(ws, cx));
    list(web, cx)
}
/// The switch that serves this core to browsers on this machine, with its port.
fn web_line(ws: &Workspace, cx: &mut Context<Workspace>) -> Div {
    setting(ws, SettingRow::ServeChats, cx)
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .meta()
                        .text_color(cx.theme().muted_foreground)
                        .child(crate::i18n::UI_PORT.get()),
                )
                .child(
                    div()
                        .w(px(84.))
                        .child(Input::new(&ws.web_port).fit(Height::Form)),
                ),
        )
        .child(
            Switch::new("web-access")
                .checked(ws.web.is_some())
                .disabled(ws.web_busy)
                .on_click(cx.listener(|ws, on: &bool, _, cx| {
                    crate::ui::reported::report("settings.web_access", cx);
                    ws.set_web(*on, cx)
                })),
        )
}

/// Whether the server listens for other devices too. Set before it starts; the hint
/// says what that opens, since nothing on the wire is encrypted.
fn web_global_line(ws: &Workspace, cx: &mut Context<Workspace>) -> Div {
    let hint = match ws.web_global {
        true => {
            "Anyone on your network who holds the address can use your agents and files; \
             the traffic is not encrypted"
        }
        false => SettingRow::OtherDevices.hint(),
    };
    setting_hinted(ws, SettingRow::OtherDevices, hint, cx).child(
        Switch::new("web-global")
            .checked(ws.web_global)
            .disabled(ws.web_busy || ws.web.is_some())
            .tooltip(crate::i18n::UI_STOP_WEB_ACCESS_TO_CHANGE_THIS.get())
            .on_click(cx.listener(|ws, on: &bool, _, cx| {
                crate::ui::reported::report("settings.web_other_devices", cx);
                ws.web_global = *on;
                cx.notify();
            })),
    )
}

/// While the server runs: the address to open once, with the token of this run in it.
/// It takes the row's whole width under its name, so a long token never pushes the
/// buttons out of the card.
fn web_address(ws: &Workspace, cx: &mut Context<Workspace>) -> Option<Div> {
    let url = ws.web.as_ref()?.sign_in_url();
    let opened = url.clone();
    let muted = cx.theme().muted_foreground;
    Some(
        div()
            .flex()
            .flex_col()
            .gap_2p5()
            .px_4()
            .py_3()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(div().body().child(crate::i18n::UI_ADDRESS.get()))
                    .child(
                        div()
                            .small()
                            .text_color(muted)
                            .child(crate::i18n::UI_OPEN_IT_ONCE_THE_PART_AFTER_SIGNS.get()),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(div().flex_1().min_w_0().child(controls::copy_field(
                        "web-copy",
                        "settings.copy_web_address",
                        url.into(),
                        cx,
                    )))
                    .child(
                        Button::new("web-open")
                            .fit(Height::Form)
                            .outline()
                            .icon(IconName::ExternalLink)
                            .label(crate::i18n::UI_OPEN.get())
                            .tooltip(crate::i18n::UI_OPEN_IT_IN_THE_DEFAULT_BROWSER.get())
                            .on_press(
                                "settings.web_open",
                                cx.listener(move |_, _, _, cx| cx.open_url(&opened)),
                            ),
                    ),
            ),
    )
}

impl Workspace {
    /// Starts or stops the web server of this core. It listens on this machine only
    /// unless the user opened it to other devices.
    fn set_web(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.web_busy {
            return;
        }
        let typed = self.web_port.read(cx).value().trim().to_owned();
        let port = match typed.as_str() {
            "" => dusk_server::DEFAULT_PORT,
            text => match text.parse::<u16>() {
                Ok(port) if port > 0 => port,
                _ => {
                    self.fail(anyhow::anyhow!("{text:?} is not a port number"), cx);
                    return;
                }
            },
        };
        self.web_busy = true;
        let address = match self.web_global {
            true => [0, 0, 0, 0],
            false => [127, 0, 0, 1],
        };
        if on {
            self.core.call_hub(
                cx,
                move |hub| async move {
                    let config = dusk_server::Config {
                        bind: (address, port).into(),
                        ..dusk_server::Config::default()
                    };
                    dusk_server::start(hub, config).await
                },
                |ws, result, cx| {
                    ws.web_busy = false;
                    match result {
                        Ok(server) => ws.web = Some(server),
                        Err(error) => ws.fail(error, cx),
                    }
                    cx.notify();
                },
            );
        } else if let Some(server) = self.web.take() {
            self.core.call_hub(
                cx,
                |_| async move {
                    server.stop().await;
                    anyhow::Ok(())
                },
                |ws, _, cx| {
                    ws.web_busy = false;
                    cx.notify();
                },
            );
        } else {
            self.web_busy = false;
        }
    }
}
impl Workspace {
    pub fn web_control(&mut self, writable: Option<bool>, undo: bool, cx: &mut Context<Self>) {
        self.core.call(
            cx,
            move |client| async move { client.settings().web_control(writable, undo).await },
            move |ws, result, cx| {
                match result {
                    Ok(n) => {
                        ws.web_writable = n != 0;
                        if undo {
                            ws.toast("Undid the last web change".to_owned(), cx);
                        }
                    }
                    Err(e) => ws.fail(e, cx),
                }
                cx.notify()
            },
        );
    }
}
