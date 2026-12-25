//! Shared presentation for application notices, chat failures and subagent errors.
use crate::{
    i18n::*,
    ui::{
        Reported, Type,
        elevation::{Elevation, Level},
        motion, widgets,
    },
    workspace::Workspace,
};
use gpui_kit::{
    component::{
        ActiveTheme, Icon, IconName, Sizable,
        button::{Button, ButtonVariants},
    },
    *,
};

#[derive(Clone, PartialEq)]
pub enum Notice {
    Info(String),
    Failure(String),
}

#[derive(Debug, PartialEq, Eq)]
enum Action {
    None,
    Permissions,
    Provider,
}

struct Explanation {
    title: &'static str,
    summary: String,
    details: bool,
    action: Action,
}

// Stored failures include the protocol label, sometimes followed by an
// attempt count. Leave unknown diagnostics intact instead of guessing.
fn provider_copy(line: &str) -> Option<(crate::i18n::Text, crate::i18n::Text)> {
    use dusk_protocol::model::ProviderErrorKind::*;
    let kind = [
        Unreachable,
        TimedOut,
        RateLimited,
        Overloaded,
        Auth,
        Quota,
        Refused,
        TooLong,
        Interrupted,
    ]
    .into_iter()
    .find(|kind| {
        line.strip_prefix(kind.label()).is_some_and(|tail| {
            tail.is_empty() || tail.starts_with(':') || tail.starts_with(" after ")
        })
    });
    let kind = match kind {
        Some(kind) => kind,
        None if line.starts_with("Request timed out") => TimedOut,
        None if line.starts_with("The provider closed the stream: 529 overloaded") => Overloaded,
        None if line.starts_with("HTTP 429 ") || line.starts_with("Too many requests") => {
            RateLimited
        }
        None => return None,
    };
    Some(match kind {
        Unreachable => (ERROR_UNREACHABLE, ERROR_UNREACHABLE_HINT),
        TimedOut => (ERROR_TIMEOUT, ERROR_TIMEOUT_HINT),
        RateLimited => (ERROR_RATE, ERROR_RATE_HINT),
        Overloaded => (ERROR_BUSY, ERROR_BUSY_HINT),
        Auth => (ERROR_AUTH, ERROR_AUTH_HINT),
        Quota => (ERROR_QUOTA, ERROR_QUOTA_HINT),
        Refused => (ERROR_REFUSED, ERROR_REFUSED_HINT),
        TooLong => (ERROR_CONTEXT, ERROR_CONTEXT_HINT),
        Interrupted => (ERROR_INTERRUPTED, ERROR_INTERRUPTED_HINT),
    })
}

fn explain(text: &str, failed: bool) -> Explanation {
    let raw = text.trim();
    let first = raw.lines().next().unwrap_or_default();
    let mut summary: String = first.chars().take(145).collect();
    let mut details = summary.len() < raw.len();
    if summary.len() < first.len() {
        summary.push('…');
    }
    let mut action = Action::None;
    let title = if !failed {
        NOTICE_TITLE.get()
    } else if dusk_protocol::system::PermissionKind::named_in(raw).is_some() {
        action = Action::Permissions;
        ERROR_PERMISSION.get()
    } else if let Some(name) = raw
        .strip_prefix("no provider ")
        .and_then(|s| s.strip_suffix(" in the config"))
        .filter(|s| !s.is_empty() && s.len() <= 80 && !s.contains(char::is_whitespace))
    {
        summary = ERROR_PROVIDER_HINT.get().replace("{}", name);
        details = true;
        action = Action::Provider;
        ERROR_PROVIDER.get()
    } else if raw == "write the model as provider/model"
        || raw == UI_WRITE_THE_MODEL_AS_PROVIDER_MODEL.get()
    {
        summary = ERROR_MODEL_HINT.get().into();
        details = true;
        ERROR_MODEL.get()
    } else if let Some((heading, hint)) = provider_copy(first) {
        details = true;
        summary = hint.get().to_owned();
        heading.get()
    } else {
        ERROR_TITLE.get()
    };
    Explanation {
        title,
        summary,
        details,
        action,
    }
}

/// Render in the active page, including Settings, so an error stays near its cause.
pub fn banner(ws: &Workspace, window: &mut Window, cx: &mut Context<Workspace>) -> Option<Div> {
    let shown = motion::linger(
        "workspace-notice",
        ws.notice.clone(),
        (motion::OPEN, motion::CLOSE),
        window,
        cx,
    )?;
    let (text, failed) = match &shown.value {
        Notice::Info(text) => (text, false),
        Notice::Failure(text) => (text, true),
    };
    let body = card(ws, "workspace", text, failed, true, None, cx);
    Some(
        shown.dress(
            div()
                .flex_none()
                .pt_2()
                .px_3()
                .flex()
                .justify_center()
                .child(div().w_full().min_w_0().max_w(px(760.)).child(body)),
            motion::RISE,
        ),
    )
}

pub fn error_row(
    ws: &Workspace,
    key: &str,
    text: &str,
    again: Option<String>,
    cx: &mut Context<Workspace>,
) -> AnyElement {
    card(ws, key, text, true, false, again, cx).into_any_element()
}

fn card(
    ws: &Workspace,
    key: &str,
    text: &str,
    failed: bool,
    dismissible: bool,
    again: Option<String>,
    cx: &mut Context<Workspace>,
) -> Div {
    // Mask before clipping, including what the copy button puts on the clipboard.
    let safe = super::super::keys::mask(text, cx);
    let explanation = explain(&safe, failed);
    let theme = cx.theme();
    let background = theme.background;
    let accent = if failed { theme.danger } else { theme.info };
    let (fg, muted, border) = (
        theme.foreground,
        theme.foreground.blend(theme.background.opacity(0.23)),
        theme.border,
    );
    let id = |part: &str| SharedString::from(format!("issue-{part}-{key}"));
    let expanded = explanation.details && ws.expanded_error.as_deref() == Some(key);
    let mut header = div()
        .flex()
        .items_center()
        .gap_1()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .body()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(fg)
                .child(explanation.title),
        )
        .child(widgets::copy_shown(id("copy"), &safe, cx));
    if dismissible {
        header = header.child(
            Button::new("notice-close")
                .ghost()
                .small()
                .icon(IconName::Close)
                .tooltip(UI_DISMISS.get())
                .on_press(
                    "chat.dismiss_notice",
                    cx.listener(|ws, _, _, cx| {
                        ws.notice = None;
                        cx.notify();
                    }),
                ),
        );
    }
    let mut body = div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap_1()
        .child(header)
        .child(
            div()
                .small()
                .text_color(muted)
                .child(crate::ui::plain_text(id("summary"), explanation.summary)),
        );
    let actions = explanation.details || again.is_some() || explanation.action != Action::None;
    if actions {
        let mut footer = div().flex().flex_wrap().items_center().gap_2().pt_1();
        if explanation.action == Action::Permissions {
            footer = footer.child(super::super::open_permissions(id("permissions"), cx));
        } else if explanation.action == Action::Provider && ws.modal.is_none() {
            footer = footer.child(
                Button::new(id("provider"))
                    .outline()
                    .small()
                    .label(UI_CONNECT_A_PROVIDER.get())
                    .on_press(
                        "chat.connect_provider",
                        cx.listener(move |ws, _, _, cx| {
                            if dismissible {
                                ws.notice = None;
                            }
                            ws.modal = Some(crate::modal::Modal::ConnectProvider);
                            cx.notify();
                        }),
                    ),
            );
        }
        if let Some(thread) = again {
            footer = footer.child(
                Button::new(id("again"))
                    .outline()
                    .small()
                    .icon(IconName::Redo2)
                    .label(UI_SEND_AGAIN.get())
                    .tooltip(UI_SEND_YOUR_LAST_MESSAGE_ONCE_MORE.get())
                    .on_press(
                        "chat.send_again",
                        cx.listener(move |ws, _, _, cx| ws.send_again(&thread, cx)),
                    ),
            );
        }
        if explanation.details {
            let target = key.to_owned();
            footer = footer.child(
                Button::new(id("toggle"))
                    .ghost()
                    .small()
                    .icon(if expanded {
                        IconName::ChevronUp
                    } else {
                        IconName::ChevronDown
                    })
                    .label(if expanded {
                        ERROR_HIDE.get()
                    } else {
                        UI_DETAILS.get()
                    })
                    .on_press(
                        "chat.error_details",
                        cx.listener(move |ws, _, _, cx| {
                            ws.expanded_error = (!expanded).then(|| target.clone());
                            ws.measure_again = true;
                            ws.agent_list.measure_again = true;
                            cx.notify();
                        }),
                    ),
            );
        }
        body = body.child(footer);
    }
    if expanded {
        body = body.child(
            div()
                .id(id("scroll"))
                .max_h(px(164.))
                .overflow_y_scroll()
                .bg(background)
                .rounded(px(crate::ui::radius::S))
                .border_1()
                .border_color(border)
                .p_2()
                .meta()
                .text_color(fg)
                .child(crate::ui::plain_text(id("full"), safe.into_owned())),
        );
    }
    div()
        .w_full()
        .min_w_0()
        .flex()
        .items_start()
        .gap_3()
        .px_3()
        .py_2()
        .rounded(px(crate::ui::radius::L))
        .elevation(Level::Raised, cx)
        .border_color(border.blend(accent.opacity(0.28)))
        .child(
            div()
                .mt_0p5()
                .size(px(28.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(crate::ui::radius::M))
                .bg(accent.opacity(0.12))
                .child(
                    Icon::new(if failed {
                        IconName::CircleAlert
                    } else {
                        IconName::Bell
                    })
                    .size(px(16.))
                    .text_color(accent),
                ),
        )
        .child(body)
}

#[cfg(test)]
mod tests {
    use super::{Action, explain};
    #[test]
    fn provider_failures_have_a_hint_and_keep_the_original_in_details() {
        for value in [
            "Provider unreachable after 9 attempts: host",
            "Key or sign-in not accepted: auth",
            "Request timed out after 60 seconds.",
            "HTTP 429 Too many requests",
            "The provider closed the stream: 529 overloaded.",
        ] {
            let issue = explain(value, true);
            assert!(issue.details && !issue.summary.is_empty());
            assert_ne!(issue.summary, value);
        }
        let unrelated = "Test failed: expected HTTP 429 when quota is exhausted";
        assert_eq!(explain(unrelated, true).summary, unrelated);
    }

    #[test]
    fn only_a_missing_provider_offers_connection() {
        let issue = explain("no provider local in the config", true);
        assert_eq!(issue.action, Action::Provider);
        assert!(issue.summary.contains("local") && issue.details);
        assert_eq!(
            explain("no provider local in the config", false).action,
            Action::None
        );
        assert!(!explain("File not found", true).details);
    }
    #[test]
    fn details_keep_multiline_and_long_messages_out_of_the_heading() {
        let issue = explain("Ошибка\ntrace", true);
        assert_eq!(issue.summary, "Ошибка");
        assert!(issue.details);
        let issue = explain(&"я".repeat(155), true);
        assert!(issue.summary.ends_with('…') && issue.details);
    }
}
