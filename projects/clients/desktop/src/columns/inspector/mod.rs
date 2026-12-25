//! The right column, the engineering side, as modules stacked one under another like
//! the TUI's sidebar: where the chat works, its context, what it wrote and changed, the
//! project's files, and the chat's todo list, subagents and background jobs. Each module
//! folds on its header and is dragged to another place by its grip (see `order`).

mod changes;
pub mod context;
mod environment;
mod files;
pub mod git;
pub mod jobs;
mod navigation;
pub mod order;
mod outputs;
pub mod overview;
pub mod plan;
mod screenshots;
mod sections;
mod sources;
mod stack;
pub mod team;
use crate::ui::Reported;
pub use git::{checks, pulls, touched};
use plan::todo;
use sections::*;
use stack::list;

use gpui_kit::{
    component::{ActiveTheme, Icon, IconName, Sizable, button::ButtonVariants},
    *,
};

use crate::{
    pages::settings::SettingsPage,
    ui::{Type, widgets, widgets::Focusable as _},
    workspace::{Center, Right, Workspace},
};

pub const WIDTH: f32 = 300.;
/// How long a screen takes to slide over the list, or the list back.
const SLIDE: std::time::Duration = std::time::Duration::from_millis(180);

/// The tallest a light module with a long body grows in the list before it scrolls
/// inside, so the modules under it stay in reach.
const TALL: f32 = 360.;

/// A heavy module opens as a screen of the whole column; a light one unfolds in place.
/// The Todo is light while its board is short, and a screen once its open cards would
/// stack down the column.
pub fn heavy(ws: &Workspace, module: Right) -> bool {
    match module {
        Right::Overview | Right::Team | Right::Plan => true,
        Right::Todo => todo::open_count(ws) > todo::IN_PLACE,
        _ => false,
    }
}

pub fn render(ws: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) -> Div {
    let theme = cx.theme();
    let (panel, border) = (theme.sidebar, theme.sidebar_border);
    let width = ws.column_width(crate::columns::edge::Side::Right, window, cx);
    let shown = match ws.right_screen_shown() {
        Some(module) => screen_view(ws, module, width, window, cx).into_any_element(),
        None => list(ws, width, window, cx).into_any_element(),
    };
    div()
        .w(px(width))
        // Never narrower than its width: while the column slides its frame is narrower
        // and clips it; a shrinking column would wrap its titles a letter a line.
        .flex_none()
        .h_full()
        .flex()
        .flex_col()
        .bg(panel)
        .border_l_1()
        .border_color(border)
        .overflow_hidden()
        .child(shown)
        // Where the chat works waits folded under everything that scrolls: a bar across
        // the column's width unfolds it.
        .child(footer(ws, cx))
}

/// A heavy module as the column's screen: Back and its name on top, its body under them.
fn screen_view(
    ws: &mut Workspace,
    module: Right,
    width: f32,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) -> AnyElement {
    let theme = cx.theme();
    let (muted, hover) = (theme.muted_foreground, theme.list_hover);
    let back = div()
        .id("right-back")
        .flex()
        .flex_row()
        .items_center()
        .gap_1()
        .pl_1()
        .pr_2()
        .py_1()
        .rounded(px(crate::ui::radius::S))
        .small()
        .text_color(muted)
        .cursor_pointer()
        .hover(move |back| back.bg(hover))
        .child(widgets::icon(IconName::ChevronLeft, muted))
        .child(crate::i18n::UI_BACK.get())
        .on_press(
            "inspector.back",
            cx.listener(|ws, _, _, cx| ws.close_right(cx)),
        );
    // The Team and the Overview have a page of their own as well.
    let page: Option<fn(&mut Workspace, &mut Context<Workspace>)> = match module {
        Right::Team => Some(|ws, cx| ws.open_team(cx)),
        Right::Overview => Some(|ws, cx| ws.open_overview(cx)),
        _ => None,
    };
    let page = page.map(|open| {
        div()
            .id("right-page")
            .ml_auto()
            .meta()
            .text_color(muted)
            .cursor_pointer()
            .hover(|link| link.text_color(cx.theme().foreground))
            .child("Open \u{203A}")
            .on_press(
                "inspector.open_page",
                cx.listener(move |ws, _, _, cx| open(ws, cx)),
            )
    });
    let top = div()
        .flex_none()
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .px_3()
        .pt_3()
        .pb_2()
        .child(back)
        .child(
            div()
                .body()
                .font_weight(FontWeight::MEDIUM)
                .child(title(module)),
        )
        .children(page);
    let body = match module {
        Right::Overview => div().flex().flex_col().children(overview::sections::all(
            ws,
            overview::Form::Narrow,
            cx,
        )),
        Right::Team => team::render(ws, cx),
        Right::Plan => plan::render(ws, window, cx),
        Right::Todo => todo::render(ws, cx),
        Right::Sources => sources::render(ws, true, cx),
        _ => div(),
    };
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .child(top)
        .child(
            div()
                .id(SharedString::from(format!("right-screen-{}", module.key())))
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .pt_1()
                .pb_6()
                .child(body),
        )
        .with_animation(
            ("right-screen", ws.right_moves),
            crate::ui::motion::once(SLIDE, crate::ui::motion::ease_out),
            move |screen, t| screen.relative().left(px(width * (1. - t))),
        )
        .into_any_element()
}

/// The foot of the column: a bar with an arrow while folded; open, the chat's project,
/// folder, branch, model and mode, and the version.
fn footer(ws: &Workspace, cx: &mut Context<Workspace>) -> Div {
    let theme = cx.theme();
    let (border, muted, hover) = (
        theme.sidebar_border,
        theme.muted_foreground,
        theme.list_hover,
    );
    let open = crate::ui::theme::prefs(cx).footer_open;
    let bar = div()
        .id("footer-toggle")
        .h(px(32.))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(move |bar| bar.bg(hover))
        .tooltip(move |window, cx| {
            gpui_kit::component::tooltip::Tooltip::new(if open {
                "Fold where the chat works"
            } else {
                "Show where the chat works"
            })
            .build(window, cx)
        })
        .child(widgets::icon(
            if open {
                IconName::ChevronDown
            } else {
                IconName::ChevronUp
            },
            muted,
        ))
        .on_press(
            "inspector.fold_footer",
            cx.listener(|_, _, _, cx| {
                crate::ui::theme::change(cx, |prefs| prefs.footer_open = !prefs.footer_open);
            }),
        );
    let footer = div()
        .flex_none()
        .flex()
        .flex_col()
        .border_t_1()
        .border_color(border)
        .child(bar);
    if !open {
        return footer;
    }
    footer.child(widgets::appear(
        "footer-body",
        div()
            .flex()
            .flex_col()
            .pb_2()
            .child(environment::render(ws, cx))
            .child(
                div()
                    .id("version")
                    .px_4()
                    .pt_1()
                    .flex()
                    .justify_end()
                    .meta()
                    .text_color(muted)
                    .cursor_pointer()
                    .hover(|version| version.text_color(cx.theme().foreground))
                    .child(format!("duskcode {}", env!("CARGO_PKG_VERSION")))
                    .on_press(
                        "inspector.version",
                        cx.listener(|ws, _, _, cx| {
                            ws.center = Center::Settings;
                            ws.settings_page = SettingsPage::Updates;
                            ws.load_page(SettingsPage::Updates, cx);
                            cx.notify();
                        }),
                    ),
            ),
    ))
}
