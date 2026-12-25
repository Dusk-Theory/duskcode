//! Model activity is independent of the current process's resource usage.
use super::*;
use gpui_kit::prelude::FluentBuilder;

impl Workspace {
    pub(super) fn fetch_usage(&mut self, cx: &mut Context<Self>) {
        let days = self.usage_days;
        let since = if days == 0 {
            0
        } else {
            dusk_protocol::system::now_ms() - i64::from(days) * 86_400_000
        };
        self.core.call(
            cx,
            move |client| async move { client.model_usage(since).await },
            move |ws, result, cx| {
                if days != ws.usage_days {
                    return;
                }
                match result {
                    Ok(report) => {
                        ws.usage_table = Some(report);
                        cx.notify()
                    }
                    Err(e) => ws.fail(e, cx),
                }
            },
        );
    }
}
fn number(n: u64) -> String {
    let mut out = String::new();
    let raw = n.to_string();
    for (i, c) in raw.chars().enumerate() {
        if i > 0 && (raw.len() - i).is_multiple_of(3) {
            out.push(' ');
        }
        out.push(c);
    }
    out
}
pub(super) fn render(ws: &Workspace, cx: &mut Context<Workspace>) -> Div {
    let theme = cx.theme();
    let (muted, edge, amber) = (theme.muted_foreground, theme.border, theme.primary);
    let mut head = div()
        .flex()
        .flex_wrap()
        .gap_2()
        .items_center()
        .child(div().title().child(crate::i18n::UI_USAGE.get()))
        .child(div().flex_1());
    for (days, label) in [(7, "7 days"), (30, "30 days"), (0, "All time")] {
        head = head.child(
            controls::choice(
                Button::new(label).fit(Height::Form),
                ws.usage_days == days,
                cx,
            )
            .label(label)
            .on_press(
                "usage.period",
                cx.listener(move |ws, _, _, cx| {
                    ws.usage_days = days;
                    ws.usage_table = None;
                    ws.fetch_usage(cx);
                    cx.notify();
                }),
            ),
        );
    }
    let body = div().flex().flex_col().gap_3().child(head);
    let Some(table) = &ws.usage_table else {
        return body.child(widgets::muted(crate::i18n::UI_COUNTING_CALLS.get(), cx));
    };
    let body = if table.models.is_empty() {
        body.child(widgets::muted(
            crate::i18n::UI_NO_RECORDED_MODEL_CALLS_IN_THIS_PERIOD.get(),
            cx,
        ))
    } else {
        models(body, table, cx)
    };
    let body = body.child(
        div()
            .mt_3()
            .title()
            .child(crate::i18n::UI_SKILL_ACTIVITY.get()),
    );
    if table.skills.is_empty() {
        return body.child(widgets::muted(
            crate::i18n::UI_NO_RECORDED_SKILL_ACTIVITY_IN_THIS_PERIOD.get(),
            cx,
        ));
    }
    let row = || {
        div()
            .flex()
            .items_center()
            .gap_2()
            .py_2()
            .border_b_1()
            .border_color(edge.opacity(0.75))
    };
    let cell = |text: String| {
        div()
            .w(px(67.))
            .flex_none()
            .text_right()
            .small()
            .child(text)
    };
    let mut list = div().min_w(px(760.)).child(
        row()
            .text_color(muted)
            .child(
                div()
                    .flex_1()
                    .small()
                    .child(crate::i18n::UI_SKILL_LAST_ACTIVITY.get()),
            )
            .children(
                [
                    "Turns", "Chats", "Loads", "Errors", "Passed", "Failed", "Fixed", "Edits",
                    "Undone",
                ]
                .into_iter()
                .map(|label| cell(label.into())),
            ),
    );
    for skill in &table.skills {
        let date = chrono::DateTime::from_timestamp_millis(skill.last_ms)
            .map(|t| {
                t.with_timezone(&chrono::Local)
                    .format("%b %d, %Y · %H:%M")
                    .to_string()
            })
            .unwrap_or_default();
        let data = [
            skill.turns,
            skill.chats,
            skill.loads,
            skill.load_errors,
            skill.passed,
            skill.failed,
            skill.recovered,
            skill.edits,
            skill.undos,
        ];
        list = list.child(
            row()
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .child(div().small().child(skill.name.clone()))
                        .child(div().meta().text_color(muted).child(date))
                        .when(skill.created + skill.deleted > 0, |item| {
                            item.child(div().meta().text_color(muted).child(format!(
                                "{} created · {} deleted",
                                skill.created, skill.deleted
                            )))
                        }),
                )
                .children(data.into_iter().enumerate().map(|(i, n)| {
                    cell(number(n))
                        .when(n == 0, |c| c.text_color(muted))
                        .when(i == 6 && n > 0, |c| c.text_color(amber))
                })),
        );
    }
    body.child(div().id("skill-usage-scroll").overflow_x_scroll().child(list))
        .child(div().meta().text_color(muted).child("Each turn counts once per skill. Errors are failed loads. Passed and Failed count turns with matching checks after loading, so a turn can count in both. Fixed means the same check later passed. Each save and undo counts on its own date."))
}

fn models(body: Div, table: &dusk_protocol::system::UsageTable, cx: &App) -> Div {
    let theme = cx.theme();
    let (muted, edge, amber, base) = (
        theme.muted_foreground,
        theme.border,
        theme.primary,
        theme.background,
    );
    let total = table.models.iter().map(|m| m.input + m.output).sum::<u64>();
    let calls = table.models.iter().map(|m| m.calls).sum::<u64>();
    let metrics = div()
        .flex()
        .flex_wrap()
        .gap_6()
        .rounded_xl()
        .border_1()
        .border_color(edge)
        .bg(linear_gradient(
            110.,
            linear_color_stop(base.blend(amber.opacity(0.10)), 0.),
            linear_color_stop(base, 1.),
        ))
        .p_4()
        .children(
            [
                (total, "Tokens"),
                (table.chats, "Chats"),
                (calls, "API calls"),
            ]
            .into_iter()
            .map(|(n, label)| {
                div()
                    .flex_1()
                    .child(div().small().text_color(muted).child(label))
                    .child(div().title().child(number(n)))
            }),
        );
    let row = || {
        div()
            .flex()
            .items_center()
            .gap_2()
            .py_2()
            .border_b_1()
            .border_color(edge.opacity(0.75))
    };
    let cell = |text: String, width: f32| {
        div()
            .w(px(width))
            .flex_none()
            .text_right()
            .small()
            .child(text)
    };
    let mut rows = div().min_w(px(670.)).child(
        row()
            .text_color(muted)
            .child(
                div()
                    .flex_1()
                    .small()
                    .child(crate::i18n::UI_MODEL_PROVIDER.get()),
            )
            .child(cell("Chats".into(), 55.))
            .child(cell("API calls".into(), 76.))
            .child(cell("Input".into(), 108.))
            .child(cell("Output".into(), 108.))
            .child(cell("Total".into(), 114.)),
    );
    for m in &table.models {
        let tokens = m.input + m.output;
        rows = rows.child(
            row()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(div().small().child(m.model.clone()))
                        .child(
                            div().meta().text_color(muted).child(
                                m.provider
                                    .clone()
                                    .unwrap_or_else(|| "Unknown provider".into()),
                            ),
                        )
                        .child(
                            div().mt_1().h(px(3.)).rounded_full().bg(edge).child(
                                div()
                                    .rounded_full()
                                    .h_full()
                                    .bg(amber)
                                    .w(relative(tokens as f32 / total.max(1) as f32)),
                            ),
                        ),
                )
                .child(cell(number(m.chats), 55.))
                .child(cell(number(m.calls), 76.))
                .child(cell(number(m.input), 108.))
                .child(cell(number(m.output), 108.))
                .child(cell(number(tokens), 114.).font_weight(FontWeight::SEMIBOLD)),
        );
    }
    body.child(metrics).child(div().id("usage-model-scroll").overflow_x_scroll().child(rows))
      .child(div().meta().text_color(muted).child("Includes agent and background calls. Chats using multiple models count once in the summary."))
}
