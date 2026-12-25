//! Route the active dialog to its content and place the backdrop.

use super::*;

pub(super) fn shade(t: f32) -> Div {
    div()
        .absolute()
        .inset_0()
        .bg(gpui_kit::black().opacity(0.45 * t))
}

pub(super) fn layer(
    ws: &mut Workspace,
    shown: &motion::Shown<()>,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) -> Option<Div> {
    let leaving = shown.leaving;
    let (title, width, body) = match ws.modal.as_ref()? {
        Modal::Search => ("Search chats".to_owned(), 640., search::render(ws, cx)),
        Modal::Interface => (
            "Switch interface".to_owned(),
            crate::interface::picker::WIDTH,
            crate::interface::picker::render(ws, cx),
        ),
        Modal::ConnectProvider => (
            "Providers".to_owned(),
            640.,
            div()
                .p_3()
                .child(crate::pages::settings::providers::connect_window(ws, cx)),
        ),
        Modal::Project(form) => (
            if form.id.is_some() {
                "Edit project"
            } else {
                "New project"
            }
            .to_owned(),
            640.,
            project::render(form, cx),
        ),
        Modal::Viewer { path, content } => (
            "File".to_owned(),
            880.,
            viewer::render(path, content, window, cx),
        ),
        Modal::Source(view) => (view.source.name.clone(), 880., source::render(view, cx)),
        Modal::Rename { title, .. } => {
            ("Rename chat".to_owned(), 480., chat_menu::rename(title, cx))
        }
        Modal::Delete { title, .. } => {
            ("Delete chat".to_owned(), 480., chat_menu::delete(title, cx))
        }
        Modal::DeleteArchived { entries, removals } => (
            "Delete from the archive".to_owned(),
            520.,
            crate::pages::archive::delete_dialog(entries, removals, cx),
        ),
        Modal::Archive { name, effect, .. } => (
            "Archive".to_owned(),
            480.,
            crate::pages::archive::archive_dialog(name, effect, cx),
        ),
        Modal::RemoveProject { removal, .. } => (
            "Delete project".to_owned(),
            520.,
            project::remove(removal, cx),
        ),
        Modal::TaskCard { task_id } => (
            task_card::title(ws, task_id).unwrap_or_else(|| "Task".to_owned()),
            560.,
            task_card::render(ws, task_id, cx),
        ),
        Modal::StopTeam { .. } => ("Stop team".to_owned(), 480., team::stop(cx)),
        Modal::DeletePlan(delete) => {
            let title = match delete {
                crate::columns::inspector::plan::PlanDelete::One { .. } => "Delete plan",
                crate::columns::inspector::plan::PlanDelete::Old { .. } => "Delete old plans",
            };
            let body = crate::columns::inspector::plan::confirm(delete, cx);
            (title.to_owned(), 480., body)
        }
        Modal::TeamAtOnce(form) => ("Members at once".to_owned(), 400., team::at_once(form, cx)),
        // It has the whole window, not a panel with a title.
        Modal::Picture { image, size, view } => {
            return Some(picture::render(ws, image, *size, view, window, cx));
        }
        Modal::Uninstall(state) => (
            "Remove duskcode".to_owned(),
            520.,
            crate::pages::settings::uninstall::render(state, cx),
        ),
        Modal::Schedule(editor) => (
            if editor.id.is_some() {
                "Edit task"
            } else {
                "New task"
            }
            .to_owned(),
            600.,
            crate::pages::schedules::editor::render(ws, cx),
        ),
        Modal::WhatsNew { from } => (
            "What's new".to_owned(),
            640.,
            whats_new::render(from.as_deref(), cx),
        ),
        Modal::RemoveProviders => (
            "Remove all providers".to_owned(),
            480.,
            crate::pages::settings::providers::confirm_remove_all(cx),
        ),
        Modal::Git(confirm) => {
            let confirm = confirm.clone();
            (
                "Git".to_owned(),
                480.,
                crate::pages::review::git_confirm(&confirm, cx),
            )
        }
        Modal::VoiceMissing { speech } => (
            "Voice".to_owned(),
            480.,
            crate::pages::settings::ai::voice::missing(*speech, cx),
        ),
        Modal::Workshop(confirm) => {
            let confirm = confirm.clone();
            (
                confirm.title(),
                480.,
                crate::pages::customize::plugins::confirm(
                    &confirm,
                    ws.workshop.review.as_ref(),
                    &ws.confirm_focus,
                    cx,
                ),
            )
        }
        Modal::Listing { source, name } => {
            let (source, name) = (source.clone(), name.clone());
            let width = (window.viewport_size().width.as_f32() - 32.).clamp(320., listing::WIDTH);
            (
                name.clone(),
                width,
                listing::render(
                    ws,
                    &source,
                    &name,
                    (width, window.viewport_size().height.as_f32()),
                    cx,
                ),
            )
        }
        Modal::DeleteMessage { .. } => ("Delete message".to_owned(), 460., delete_message(cx)),
        Modal::Rollback { .. } => ("Go back".to_owned(), 480., rollback(cx)),
        Modal::Arbiter { thread_id } => {
            let thread_id = thread_id.clone();
            (
                "Arbiter".to_owned(),
                1040.,
                arbiter::render(ws, &thread_id, cx),
            )
        }
        Modal::Agents { thread_id } => {
            let thread_id = thread_id.clone();
            let width = (window.viewport_size().width.as_f32() - 32.).clamp(220., 860.);
            (
                crate::i18n::UI_SUBAGENTS.get().to_owned(),
                width,
                agents::render(ws, &thread_id, width >= 720., cx),
            )
        }
        Modal::AgentChat { agent, name } => {
            let (agent, name) = (agent.clone(), name.clone());
            let width = (window.viewport_size().width.as_f32() - 32.).clamp(220., 760.);
            (name, width, agent_chat::render(ws, &agent, window, cx))
        }
        Modal::DeleteFiles { paths } => (
            "Delete files".to_owned(),
            480.,
            chat_menu::delete_files(paths.len(), cx),
        ),
        Modal::DeleteFile { path } => (
            "Delete file".to_owned(),
            480.,
            chat_menu::delete_file(path, cx),
        ),
        Modal::Plugin(key) => {
            let key = key.clone();
            let room = crate::plugins::Room {
                width: 640. - 40.,
                height: f32::INFINITY,
            };
            (
                crate::plugins::title(ws, &key),
                640.,
                div().p_5().child(crate::plugins::view(ws, &key, room, cx)),
            )
        }
        Modal::Quote(text) => (
            "Quote".to_owned(),
            (window.viewport_size().width.as_f32() - 32.).clamp(0., 680.),
            div()
                .p_5()
                .min_w_0()
                .body()
                .line_height(relative(1.6))
                .child(crate::ui::plain_text("quoted-passage", text.clone())),
        ),
        Modal::Detail(item) => {
            let item = item.clone();
            (item.title().to_owned(), 720., detail::render(ws, &item, cx))
        }
    };
    // A subagent's chat opens from the list of subagents; Back returns to it.
    let back = matches!(ws.modal, Some(Modal::AgentChat { .. }))
        .then(|| ws.shown.clone())
        .flatten()
        .map(|thread_id| {
            Button::new("modal-back")
                .fit_square(Height::Inline)
                .ghost()
                .icon(IconName::ArrowLeft)
                .tooltip(crate::i18n::UI_BACK_TO_THE_SUBAGENTS.get())
                .on_press(
                    "modal.back",
                    cx.listener(move |ws, _, _, cx| {
                        ws.modal = Some(Modal::Agents {
                            thread_id: thread_id.clone(),
                        });
                        cx.notify();
                    }),
                )
        });
    let agent_focus = matches!(
        ws.modal,
        Some(
            Modal::Agents { .. }
                | Modal::AgentChat { .. }
                | Modal::Listing { .. }
                | Modal::Quote(_)
        )
    )
    .then(|| ws.modal_focus.clone());
    // A listing's gallery steps with Left and Right.
    let gallery = matches!(ws.modal, Some(Modal::Listing { .. }));
    // A subagent's chat scrolls as a list of its own.
    let agent_chat = matches!(ws.modal, Some(Modal::AgentChat { .. }));
    let theme = cx.theme();
    // A press inside is marked rather than stopped: the window's text selection hears
    // presses only after every element, so a stopped one could not start a selection.
    let inside = std::rc::Rc::new(std::cell::Cell::new(false));
    let pressed = inside.clone();
    let panel = div()
        .id("modal-panel")
        // The window itself takes the keys, not its close button: a focused button
        // is drawn as if the pointer were on it.
        .when_some(agent_focus.filter(|_| !leaving), |panel, focus| {
            panel.track_focus(&focus)
        })
        .when(gallery && !leaving, |panel| {
            panel.on_key_down(cx.listener(|ws, event: &KeyDownEvent, _, cx| {
                match event.keystroke.key.as_str() {
                    "left" => ws.gallery_step(-1, cx),
                    "right" => ws.gallery_step(1, cx),
                    _ => {}
                }
            }))
        })
        .w(px(width))
        .max_h(relative(0.86))
        // A subagent's chat is a list that fills its window, so the window has a height
        // of its own; any other window is as tall as what it holds.
        .when(agent_chat, |panel| panel.h(relative(0.86)))
        .flex()
        .flex_col()
        .rounded(px(crate::ui::radius::L))
        .elevation(Level::Floating, cx)
        // Clicks inside stay inside.
        .on_mouse_down(MouseButton::Left, move |_, _, _| pressed.set(true))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .px_5()
                .py_3()
                .border_b_1()
                .border_color(theme.border)
                // A long title is cut short instead of pushing past the panel.
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .children(back)
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(title),
                        ),
                )
                .child(
                    div().flex_none().child(
                        Button::new("modal-close")
                            .fit_square(Height::Inline)
                            .ghost()
                            .icon(IconName::Close)
                            .tooltip(crate::i18n::UI_CLOSE.get())
                            .on_press(
                                "modal.close",
                                cx.listener(|ws, _, window, cx| {
                                    ws.close_modal_from_window(window, cx)
                                }),
                            ),
                    ),
                ),
        )
        .child(
            div()
                .id("modal-body")
                .flex_1()
                .min_h_0()
                .when(agent_chat, |body| body.flex().flex_col())
                .when(!agent_chat, |body| body.overflow_y_scroll())
                .child(body),
        );
    let layer = div()
        .absolute()
        .inset_0()
        .flex()
        .items_start()
        .justify_center()
        .pt(px(72.))
        // The shade comes and goes with the panel instead of falling at once.
        .child(shade(shown.t));
    // A window that is leaving takes no mouse: a click beside it lands on the page.
    let layer = if leaving {
        layer
    } else {
        // Nothing behind takes the mouse, scrolling included.
        layer.occlude().on_mouse_down(
            MouseButton::Left,
            cx.listener(move |ws, _, window, cx| {
                if !inside.replace(false) {
                    ws.close_modal_from_window(window, cx);
                }
            }),
        )
    };
    Some(layer.child(shown.dress(panel, motion::RISE_WINDOW)))
}
