//! The composer and settings share a grouped mode picker. Keep the core cycle order.
use crate::ui::Reported;
use gpui_kit::{
    component::{ActiveTheme, IconName},
    prelude::FluentBuilder,
    *,
};

use super::model_bar::{picker_heading, picker_panel};
use crate::{
    ui::{Type, widgets},
    workspace::Workspace,
};

/// The menu, opening upward from the composer's control, or downward from a settings
/// row when `down`.
pub fn render(ws: &Workspace, down: bool, cx: &mut Context<Workspace>) -> Stateful<Div> {
    let theme = cx.theme();
    let (muted, accent) = (theme.muted_foreground, theme.primary);
    let list = picker_panel(cx).id("mode-menu").absolute().occlude();
    let list = if down {
        list.top(px(40.)).right_0()
    } else {
        list.bottom(px(36.)).left_0()
    };
    let mut list = list.w(px(336.)).max_h(px(400.)).overflow_y_scroll();
    let modes = ws
        .settings
        .as_ref()
        .map(|settings| settings.modes.clone())
        .unwrap_or_default();
    if modes.is_empty() {
        list = list.child(widgets::muted(crate::i18n::UI_LOADING_THE_MODES.get(), cx));
    }
    let mut previous = "";
    for mode in modes {
        let (group, icon, summary) = match mode.name.as_str() {
            "MAIN" => ("Direct", IconName::Bot, "Work directly on the task"),
            "PLAN" => (
                "Direct",
                IconName::FileText,
                "Explore and plan without editing",
            ),
            "ORCHESTRATOR" => (
                "Delegation",
                IconName::Network,
                "Delegate one step at a time",
            ),
            "TEAM" => (
                "Delegation",
                IconName::LayoutDashboard,
                "Run a shared plan in parallel",
            ),
            _ => ("Custom", IconName::Frame, mode.summary.trim()),
        };
        if group != previous {
            list = list.child(picker_heading(group, cx).flex_none());
            previous = group;
        }
        let current = mode.name
            == if down {
                &ws.status.mode
            } else {
                ws.chat_mode()
            };
        let name = mode.name.clone();
        list = list.child(
            widgets::row(
                SharedString::from(format!("mode-{}", mode.name)),
                current,
                cx,
            )
            .h_auto()
            .flex_none()
            .items_center()
            .min_h(px(crate::ui::ROW))
            .px_3()
            .py_1p5()
            .child(widgets::icon(icon, if current { accent } else { muted }).flex_none())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .gap_0p5()
                    .child(
                        div()
                            .body()
                            .font_weight(FontWeight::MEDIUM)
                            .child(title(&mode.name)),
                    )
                    // A mode that says nothing of itself is a name alone, not a name
                    // over an empty line.
                    .when(!summary.is_empty(), |text| {
                        text.child(
                            div()
                                .small()
                                .text_color(muted)
                                .line_clamp(2)
                                .text_ellipsis()
                                .child(summary.to_owned()),
                        )
                    }),
            )
            .when(current, |row| {
                row.child(widgets::icon(IconName::Check, accent))
            })
            .on_press(
                "composer.pick_mode",
                cx.listener(move |ws, _, _, cx| ws.choose_mode(&name, down, cx)),
            ),
        );
    }
    list.on_mouse_down_out(cx.listener(|ws, _, _, cx| {
        ws.picker = None;
        ws.picker_closed = Some(std::time::Instant::now());
        cx.notify();
    }))
}

/// `PLAN` as `Plan`.
pub(crate) fn title(name: &str) -> String {
    if !matches!(name, "MAIN" | "PLAN" | "ORCHESTRATOR" | "TEAM") {
        return name.to_owned();
    }
    let lower = name.to_lowercase();
    let mut chars = lower.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

impl Workspace {
    pub fn chat_mode(&self) -> &str {
        match &self.shown {
            Some(_) => self.shown_chat().and_then(|chat| chat.log.mode.as_deref()),
            None => self.mode_next.as_deref(),
        }
        .unwrap_or(&self.status.mode)
    }
    fn choose_mode(&mut self, name: &str, default: bool, cx: &mut Context<Self>) {
        self.picker = None;
        let name = name.to_owned();
        if !default {
            if let Some(id) = self.shown.clone() {
                self.core.call(
                    cx,
                    move |client| async move { client.threads().set_mode(&id, Some(name)).await },
                    |ws, result, cx| {
                        if let Err(error) = result {
                            ws.fail(error, cx);
                        }
                    },
                );
            } else {
                self.mode_next = Some(name);
            }
            cx.notify();
            return;
        }
        self.core.call(
            cx,
            move |client| async move { client.settings().mode(&name).await },
            |ws, result, cx| match result {
                Ok(()) => ws.load_settings(cx),
                Err(error) => ws.fail(error, cx),
            },
        );
        cx.notify();
    }
}
