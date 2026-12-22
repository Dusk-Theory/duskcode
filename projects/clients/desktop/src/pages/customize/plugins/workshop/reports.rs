//! Store availability and update results.

use super::*;

/// A calm line for each source that could not be read.
pub(super) fn failed_sources(failures: &[SourceFailure], cx: &App) -> Div {
    let muted = cx.theme().muted_foreground;
    div()
        .flex()
        .flex_col()
        .gap_1()
        .children(failures.iter().map(|failure| {
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .meta()
                .text_color(muted)
                .child(widgets::icon(IconName::CircleAlert, muted))
                .child(format!(
                    "{} could not be read: {}",
                    failure.source, failure.error
                ))
        }))
}

/// What "Update all" updated, and what it left for the user with why.
pub(super) fn update_report(report: &UpdateReport, cx: &mut Context<Workspace>) -> Div {
    let theme = cx.theme();
    let (muted, success, warning) = (theme.muted_foreground, theme.success, theme.warning);
    let headline = match report.updated.len() {
        0 => "Nothing was updated".to_owned(),
        n => format!("Updated {}", widgets::count(n, "listing")),
    };
    let mut body = div().flex().flex_col().gap_1().flex_1().min_w_0().child(
        div()
            .body()
            .font_weight(FontWeight::SEMIBOLD)
            .child(headline),
    );
    for line in &report.updated {
        body = body.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .small()
                .child(widgets::icon(IconName::Check, success))
                .child(line.clone()),
        );
    }
    for (name, why) in &report.skipped {
        body = body.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .small()
                .child(widgets::icon(IconName::CircleAlert, warning))
                .child(format!("{name} left for you: {why}")),
        );
    }
    if report.updated.is_empty() && report.skipped.is_empty() {
        body = body.child(
            div()
                .small()
                .text_color(muted)
                .child("Everything installed from the store is current."),
        );
    }
    widgets::card(cx)
        .flex_row()
        .items_start()
        .child(body)
        .child(
            Button::new("workshop-report-close")
                .ghost()
                .icon(Icon::new(IconName::Close))
                .tooltip("Close")
                .on_press(
                    "workshop.close_report",
                    cx.listener(|ws, _, _, cx| {
                        ws.workshop.report = None;
                        cx.notify();
                    }),
                ),
        )
}

/// The store did not answer: what went wrong and a way to ask again.
pub(super) fn unreachable_store(error: &str, cx: &mut Context<Workspace>) -> Div {
    crate::ui::empty(
        IconName::Inbox,
        &format!("The store could not be read: {error}"),
        Some(crate::ui::action("workshop-retry", "Retry").on_press(
            "workshop.retry",
            cx.listener(|ws, _, _, cx| ws.load_store(cx)),
        )),
        cx,
    )
}
