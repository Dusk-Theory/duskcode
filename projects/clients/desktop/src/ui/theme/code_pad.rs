//! Room for the buttons in a code block's corner. The library draws them over the
//! block, so a long line runs under them unless the block keeps its right side free.
//! The library's own text style is rebuilt as the component theme builds it (same
//! fields, `TextViewDefaults` of the component keeps the highlighter and the
//! inherited text color) with room for actions and a recessed background for code.

use gpui_kit::{
    base::{TextViewDefaults, TextViewStyle},
    component::{ActiveTheme, Theme},
    *,
};

/// Two small buttons, the gap between them, and the corner offset they sit at, plus
/// air before the text. A plain block has one button; the width is the same for all.
const RIGHT: Pixels = px(68.);

pub fn install(cx: &mut App) {
    let style = style(cx.theme());
    TextViewDefaults::global(cx).with_style(style).install(cx);
}

fn style(theme: &Theme) -> TextViewStyle {
    let radius = theme.semantic_tokens().radius.md;
    let mut table = StyleRefinement::default();
    table.corner_radii.top_left = Some(radius.into());
    table.corner_radii.top_right = Some(radius.into());
    table.corner_radii.bottom_left = Some(radius.into());
    table.corner_radii.bottom_right = Some(radius.into());
    let mut code_block = StyleRefinement::default()
        .pr(RIGHT)
        .pl_4()
        .py_4()
        .line_height(relative(1.55));
    // Expose the intersection of this block and the chat viewport to sticky::code_actions.
    code_block.overflow.y = Some(Overflow::Hidden);
    code_block = code_block.rounded(px(crate::ui::radius::L));
    let table_head = StyleRefinement::default()
        .bg(theme.foreground.opacity(0.035))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme.table_head_foreground);

    TextViewStyle::default()
        .with_foreground(theme.foreground)
        .with_muted_foreground(theme.muted_foreground)
        .with_link(theme.link)
        .with_selection(theme.selection)
        .with_code_background(if theme.is_dark() {
            theme.sidebar
        } else {
            theme.muted
        })
        .with_border(theme.border)
        .with_heading(|level| {
            StyleRefinement::default()
                .text_size(rems(match level {
                    1 => 1.35,
                    2 => 1.21,
                    3 => 1.1,
                    _ => 1.,
                }))
                .font_weight(FontWeight::SEMIBOLD)
        })
        .with_paragraph_gap(rems(0.95))
        .with_blockquote_style(
            StyleRefinement::default()
                .pl_3()
                .border_l(px(3.))
                .border_color(theme.primary.opacity(0.5))
                .text_color(theme.foreground.opacity(0.85)),
        )
        .with_table_cell(
            StyleRefinement::default()
                .px_3()
                .py_2()
                .text_size(rems(0.9)),
        )
        .with_table_row_hover(theme.foreground.opacity(0.045))
        .with_code_block(code_block)
        .with_table(table)
        .with_table_head(table_head)
        .with_inline_code(HighlightStyle {
            background_color: Some(theme.accent),
            ..Default::default()
        })
        .with_dark(theme.is_dark())
}
