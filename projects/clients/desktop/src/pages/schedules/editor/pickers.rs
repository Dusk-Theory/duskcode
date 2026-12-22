//! Schedule model selection and drop-down menus.

use super::*;

/// The task's model on a button; its list is the one the model for new chats is picked
/// from, with its search, providers and favourites, and offers the chosen model first.
pub(super) fn model_picker(ws: &Workspace, editor: &Editor, cx: &mut Context<Workspace>) -> Div {
    let current = editor.model.clone().unwrap_or_default();
    let query = models_query(ws, cx);
    let top = chosen_matches(&query).then(|| {
        first_row("schedule-model-chosen", CHOSEN, editor.model.is_none(), cx).into_any_element()
    });
    let button = Button::new("schedule-model")
        .fit(Height::Form)
        .outline()
        .label(editor.model.clone().unwrap_or_else(|| CHOSEN.to_owned()))
        .dropdown_caret(true)
        .on_press(
            "schedules.model",
            cx.listener(|ws, _, window, cx| {
                let chosen = ws.schedule_model();
                ws.edit_schedule(cx, |editor| editor.menu = None);
                ws.toggle_models_list(Picker::Schedule, Some(&chosen), window, cx);
            }),
        );
    div()
        .flex()
        .child(div().relative().child(button).children(models_list(
            ws,
            Picker::Schedule,
            &current,
            top,
            cx,
        )))
}

/// Whether "The chosen model" stays in the list under the search.
pub fn chosen_matches(query: &str) -> bool {
    CHOSEN.to_lowercase().contains(query)
}

pub(super) type Pick = Box<dyn Fn(&mut Editor) + 'static>;

pub(super) fn choice(label: String, pick: impl Fn(&mut Editor) + 'static) -> (String, Pick) {
    (label, Box::new(pick))
}

/// A button with a caret that opens its list right under it, as the model picker does.
pub(super) fn picker(
    id: &'static str,
    label: String,
    menu: Menu,
    open: Option<Menu>,
    choices: Vec<(String, Pick)>,
    cx: &mut Context<Workspace>,
) -> Div {
    let list = (open == Some(menu)).then(|| {
        let mut panel = div()
            .id(SharedString::from(format!("{id}-menu")))
            .absolute()
            .top(px(40.))
            .left_0()
            .min_w(px(200.))
            .max_h(px(280.))
            .overflow_y_scroll()
            .p_1()
            .flex()
            .flex_col()
            .rounded(px(crate::ui::radius::L))
            .elevation(Level::Floating, cx)
            // Painted over the window, the list must keep its clicks: the dimmed backdrop
            // under it closes the window on any press that reaches it.
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
        for (index, (label, pick)) in choices.into_iter().enumerate() {
            let pick: std::rc::Rc<dyn Fn(&mut Editor)> = pick.into();
            panel = panel.child(
                widgets::menu_item((SharedString::from(id), index), cx)
                    .child(label)
                    .on_press(
                        "schedules.pick",
                        cx.listener(move |ws, _, _, cx| {
                            let pick = std::rc::Rc::clone(&pick);
                            ws.edit_schedule(cx, move |editor| {
                                pick(editor);
                                editor.menu = None;
                            });
                        }),
                    ),
            );
        }
        widgets::on_top(widgets::appear(
            SharedString::from(format!("{id}-fade")),
            panel,
        ))
    });
    div()
        .relative()
        .child(
            Button::new(id)
                .fit(Height::Form)
                .outline()
                .label(label)
                .dropdown_caret(true)
                .on_press(
                    "schedules.picker",
                    cx.listener(move |ws, _, _, cx| {
                        ws.edit_schedule(cx, move |editor| {
                            editor.menu = (editor.menu != Some(menu)).then_some(menu);
                        });
                    }),
                ),
        )
        .children(list)
}
