//! Rollback and message deletion confirmations.

use super::*;

/// What going back costs, said before it happens: there is no way to bring it back.
pub(super) fn rollback(cx: &mut Context<Workspace>) -> Div {
    let muted = cx.theme().muted_foreground;
    div()
        .flex()
        .flex_col()
        .gap_3()
        .p_5()
        .child(crate::i18n::UI_GO_BACK_TO_THIS_MESSAGE_ALT.get())
        .child(div().small().text_color(muted).child(
            "The message and everything after it are erased from the chat for good. \
             Files the agents wrote stay. The message returns to the box.",
        ))
        .child(
            div()
                .flex()
                .flex_row()
                .justify_end()
                .gap_2()
                .child(
                    Button::new("rollback-cancel")
                        .fit(Height::Form)
                        .ghost()
                        .label(crate::i18n::UI_CANCEL.get())
                        .on_press(
                            "chat.rollback_cancel",
                            cx.listener(|ws, _, _, cx| ws.close_modal(cx)),
                        ),
                )
                .child(
                    Button::new("rollback-go")
                        .fit(Height::Form)
                        .danger()
                        .label(crate::i18n::UI_GO_BACK.get())
                        .on_press(
                            "chat.rollback_confirm",
                            cx.listener(|ws, _, _, cx| ws.rollback(cx)),
                        ),
                ),
        )
}

pub(super) fn delete_message(cx: &mut Context<Workspace>) -> Div {
    let muted = cx.theme().muted_foreground;
    div()
        .flex()
        .flex_col()
        .gap_3()
        .p_5()
        .child(crate::i18n::UI_DELETE_ONLY_THIS_MESSAGE_ALT.get())
        .child(div().small().text_color(muted).child(
            "This permanently removes the message from future context. Later messages, copies in other replies and files stay.",
        ))
        .child(
            div()
                .flex()
                .flex_row()
                .justify_end()
                .gap_2()
                .child(
                    Button::new("delete_message-cancel")
                        .fit(Height::Form)
                        .ghost()
                        .label(crate::i18n::UI_CANCEL.get())
                        .on_press(
                            "chat.delete_message_cancel",
                            cx.listener(|ws, _, _, cx| ws.close_modal(cx)),
                        ),
                )
                .child(
                    Button::new("delete_message-go")
                        .fit(Height::Form)
                        .danger()
                        .label(crate::i18n::UI_DELETE.get())
                        .on_press(
                            "chat.delete_message_confirm",
                            cx.listener(|ws, _, _, cx| {
                                let Some(Modal::DeleteMessage { thread_id, message_id }) = ws.modal.as_ref() else { return };
                                let (thread,id) = (thread_id.clone(),message_id.clone());
                                ws.close_modal(cx);
                                ws.core.call(
                                    cx,
                                    move |client| async move { client.threads().delete_message(&thread, &id).await },
                                    |ws, result, cx| {
                                        if let Err(error) = result { ws.fail(error, cx); }
                                    },
                                );
                             }),
                        ),
                ),
        )
}
