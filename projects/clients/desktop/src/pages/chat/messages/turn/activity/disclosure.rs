//! Toggle affordances and state shared by foldable activity rows.

use super::*;

pub fn step_muted(cx: &App) -> Hsla {
    let theme = cx.theme();
    theme.foreground.mix_oklab(theme.muted_foreground, 0.16)
}

pub fn disclosure(id: impl Into<ElementId>, open: bool, cx: &App) -> Stateful<Div> {
    let hover = cx.theme().list_hover;
    div()
        .id(id)
        .focusable_row(cx)
        .role(Role::Button)
        .aria_expanded(open)
        .flex()
        .items_center()
        .gap_2()
        .min_h(px(28.))
        .min_w_0()
        .px_2()
        .rounded(px(crate::ui::radius::S))
        .small()
        .text_color(step_muted(cx))
        .cursor_pointer()
        .owns_press()
        .border_1()
        .border_color(gpui_kit::transparent_black())
        .when(open, |row| {
            row.bg(cx.theme().primary.opacity(0.07))
                .border_color(cx.theme().primary.opacity(0.22))
                .text_color(cx.theme().foreground)
        })
        .hover(move |row| row.bg(hover))
        .press(hover, cx)
}

/// Whether an unfolded text is long enough that its end is far from its heading.
pub fn long(text: &str) -> bool {
    text.len() > 500 || text.lines().count() > 8
}

/// The heading again under a long unfolded block, so it folds from where the reading
/// ended instead of after a scroll back up to where it began.
pub fn fold_foot(
    id: impl Into<ElementId>,
    title: impl Into<SharedString>,
    cx: &App,
) -> Stateful<Div> {
    disclosure(id, false, cx)
        .aria_label(crate::i18n::UI_FOLD.get())
        .child(widgets::icon(IconName::ChevronUp, step_muted(cx)))
        .child(div().min_w_0().truncate().child(title.into()))
}

pub fn disclosure_icon(open: bool, color: Hsla) -> impl IntoElement {
    widgets::icon(
        if open {
            IconName::ChevronDown
        } else {
            IconName::ChevronRight
        },
        color,
    )
}

impl Workspace {
    pub fn fold(&mut self, chat: &str, key: usize, cx: &mut Context<Self>) {
        let unfolded = (chat.to_owned(), key);
        let opening = !self.unfolded.remove(&unfolded);
        if opening {
            self.unfolded.insert(unfolded);
        }
        if key & TURN != 0 {
            self.fold_pressed(chat, key, opening, cx);
        }
        self.measure_again = true;
        self.agent_list.measure_again = true;
        cx.notify();
    }
}
