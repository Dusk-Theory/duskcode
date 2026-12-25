//! Model picker, reasoning effort and context window.

pub mod default_model;
pub mod tiers;

use super::{list, marks};
use crate::ui::widgets;
use crate::{
    ui::{
        Reported, controls,
        controls::{Fit, Height},
    },
    workspace::Workspace,
};
use dusk_protocol::config::{ContextPolicy, ContextPreset, SettingRow};
use gpui_kit::{
    component::{button::Button, input::Input},
    *,
};

pub(super) fn render(ws: &Workspace, cx: &mut Context<Workspace>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_5()
        .child(
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(super::ai::section(
                    crate::i18n::UI_LANGUAGE_MODELS.get(),
                    "What new chats start with. Each chat keeps its own model and effort; \
                     change them for one chat from its message box.",
                    cx,
                ))
                .child(list(
                    [
                        model_line(ws, SettingRow::Model, "", default_model::picker(ws, cx), cx),
                        model_line(
                            ws,
                            SettingRow::Effort,
                            SettingRow::Effort.hint(),
                            default_model::effort(ws, cx),
                            cx,
                        ),
                        context_line(ws, cx),
                        model_line(
                            ws,
                            SettingRow::ModelByName,
                            SettingRow::ModelByName.hint(),
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            div().flex_1().min_w_0().child(
                                                Input::new(&ws.model_input).fit(Height::Form),
                                            ),
                                        )
                                        .child(
                                            Button::new("model-use")
                                                .fit(Height::Form)
                                                .outline()
                                                .label(crate::i18n::UI_USE.get())
                                                .on_press(
                                                    "settings.model_use",
                                                    cx.listener(|ws, _, window, cx| {
                                                        ws.use_typed_model(window, cx)
                                                    }),
                                                ),
                                        ),
                                )
                                .children(widgets::reserved_name(
                                    ws.typed_reserved(ws.model_input.read(cx).value().trim()),
                                    cx,
                                )),
                            cx,
                        ),
                    ],
                    cx,
                )),
        )
        .child(tiers::render(ws, cx))
        .child(super::providers::render(ws, cx))
}

fn model_line(
    ws: &Workspace,
    row: SettingRow,
    hint: &str,
    control: Div,
    cx: &mut Context<Workspace>,
) -> Div {
    let names = marks::names(ws, row, hint, cx)
        .flex_1()
        .flex_basis(px(140.));
    let line = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x_4()
        .gap_y_2()
        .px_4()
        .py_3()
        .child(names)
        .children(marks::reset(ws, row, cx))
        .child(control.flex_1().flex_basis(px(260.)).min_w_0());
    marks::mark(ws, row, line, cx)
}

/// How much of the model's window a request may fill: the model's own, or a fixed size.
fn context_line(ws: &Workspace, cx: &mut Context<Workspace>) -> Div {
    let current = ws.status.context_policy.unwrap_or_default();
    let choices = std::iter::once(("Auto", ContextPolicy::Auto)).chain(
        ContextPreset::ALL
            .into_iter()
            .map(|preset| (preset.name(), ContextPolicy::Fixed(preset))),
    );
    let mut row = div().flex().flex_wrap().gap_1();
    for (label, policy) in choices {
        let button = Button::new(SharedString::from(format!("context-{label}")))
            .compact()
            .label(label)
            .on_press(
                "settings.context_policy",
                cx.listener(move |ws, _, _, cx| ws.set_context_policy(policy, cx)),
            );
        row = row.child(controls::choice(button, policy == current, cx));
    }
    let limit = match ws.status.input_limit {
        limit if limit % 1000 == 0 && limit < 1_000_000 => format!("{}k", limit / 1000),
        limit => widgets::short(limit),
    };
    let hint = format!("{limit} tokens per request");
    model_line(ws, SettingRow::ContextWindow, &hint, row, cx)
}

impl Workspace {
    /// The choice shows as made at once; the core answers with the limit it gives, which
    /// the hint and the ring show, or with a refusal that puts the one before back.
    fn set_context_policy(&mut self, policy: ContextPolicy, cx: &mut Context<Self>) {
        let before = self.status.context_policy.replace(policy);
        cx.notify();
        self.core.call(
            cx,
            move |client| async move { client.settings().context_policy(policy).await },
            move |ws, result, cx| match result {
                Ok(limit) => {
                    ws.status.input_limit = limit;
                    cx.notify();
                }
                Err(error) => {
                    if ws.status.context_policy == Some(policy) {
                        ws.status.context_policy = before;
                    }
                    ws.fail(error, cx);
                    cx.notify();
                }
            },
        );
    }

    /// A model the provider does not list, typed as provider/model.
    pub fn use_typed_model(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.model_input.read(cx).value().trim().to_owned();
        if !dusk_protocol::config::is_model_name(&name) {
            self.fail(
                anyhow::anyhow!(crate::i18n::UI_WRITE_THE_MODEL_AS_PROVIDER_MODEL.get()),
                cx,
            );
            return;
        }
        if self.typed_reserved(&name) {
            self.fail(
                anyhow::anyhow!(dusk_protocol::config::RESERVED_NAME_WARNING),
                cx,
            );
            return;
        }
        if self.picker == Some(crate::workspace::Picker::Model) {
            self.leave_models_search(window, cx);
        }
        self.choose_model(name, cx);
    }
}
