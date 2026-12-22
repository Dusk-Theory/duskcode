//! Expanded tool payloads. Only a shell command gets syntax colours.
use crate::{
    pages::chat::keys,
    ui::{Type, widgets},
    workspace::Workspace,
};
use dusk_protocol::thread::{Tool, ToolState};
use gpui_kit::{component::ActiveTheme, *};

pub(super) fn render(
    shown: &str,
    index: usize,
    tool: &Tool,
    mono: String,
    cx: &Context<Workspace>,
) -> Div {
    let surface = cx.theme().muted;
    let muted = cx.theme().muted_foreground;
    // The look of the plain monospace cells: `meta` size in the mono font.
    let mono_meta = gpui::TextStyleRefinement {
        font_family: Some(mono.into()),
        font_size: Some(rems(0.78).into()),
        ..Default::default()
    };
    // Output still coming may end in a key not yet whole.
    let growing = tool.state == ToolState::Running;
    let block = |title: &'static str, text: &str| {
        let group = SharedString::from(format!("step-{title}-{shown}-{index}"));
        let body = SharedString::from(format!("step-body-{title}-{shown}-{index}"));
        let (drawn, eye) = keys::plain(&body, text, growing, cx);
        // Ranges must refer to the masked string, never the secret-bearing original.
        let spans = if title == "Command" {
            let theme = cx.theme();
            use dusk_protocol::thread::display::{Ink, highlights};
            highlights(&drawn)
                .into_iter()
                .map(|(range, ink)| {
                    let color = match ink {
                        Ink::Program => theme.info,
                        Ink::Literal => theme.success,
                        Ink::Variable | Ink::Operator => theme.primary,
                        Ink::Flag => theme.warning,
                        Ink::Comment => theme.muted_foreground,
                    };
                    (range, color.into())
                })
                .collect()
        } else {
            Vec::new()
        };
        div()
            .group(group.clone())
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(div().meta().text_color(muted).child(title))
                    .children(eye)
                    // The copy button copies the real text; a selection, what is drawn.
                    .child(widgets::copy(
                        SharedString::from(format!("step-copy-{title}-{shown}-{index}")),
                        &group,
                        text,
                        cx,
                    )),
            )
            .child(
                div()
                    .p_2()
                    .rounded(px(crate::ui::radius::S))
                    .bg(surface)
                    .child(
                        // Selectable so part of the command or output can be copied, not
                        // only the whole through the button. The raw text is shown as is:
                        // JSON and output, never markdown.
                        crate::ui::plain_text(body, drawn)
                            .highlights(spans)
                            .text_style(mono_meta.clone()),
                    ),
            )
    };
    let mut details = div().flex().flex_col().gap_2().pl_4().pt_1();
    if tool.name == "run_command"
        && let Some((command, extra)) = dusk_protocol::thread::display::command(&tool.arguments)
    {
        details = details.child(block("Command", &command));
        if let Some(extra) = extra {
            details = details.child(block("Arguments", &extra));
        }
    } else {
        details = details.child(block("Arguments", &tool.arguments));
    }
    if !tool.output.is_empty() {
        details = details.child(block("Answer", &tool.output));
    }
    details
}
