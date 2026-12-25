//! The composer's panel: a small tab on the box's upper edge, and the band it opens, glued
//! on top of the box. The band shows where the chat works on the left and the plan's
//! limits on the right. Open or closed is the window's, never the core's.

use crate::ui::Reported;
use crate::ui::press::Press;
use gpui_kit::{
    component::{ActiveTheme, Icon, IconName, Sizable},
    *,
};

use crate::{
    pages::chat::ring,
    ui::{Type, motion},
    workspace::Workspace,
};

/// The tab's width and height; its lower pixel covers the edge it stands on.
pub const TAB: (f32, f32) = (54., 15.);
const RING: f32 = 16.;

/// The band's color, the theme's: a shade beside the box's, so the two read as one piece.
pub fn surface(cx: &App) -> Hsla {
    crate::ui::theme::band(cx)
}

/// How long the tab takes to rise out of the edge and sink back into it.
const TAB_SLIDE: std::time::Duration = std::time::Duration::from_millis(310);

/// The tab over the upper edge of whatever stands on top, the band or the box, in the
/// band's color: it is the band's handle. `border` is the edge's color. A later sibling
/// of both, so it paints over their edge. It is in sight only while the pointer is over
/// the box, the panel is open or the keyboard is on it; out of sight it is still there,
/// sunk below the edge, so Tab reaches it and it shows itself.
pub fn tab(
    ws: &Workspace,
    border: Hsla,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) -> Option<Div> {
    ws.shown.as_ref()?;
    let open = ws.dock.panel_open;
    let muted = cx.theme().muted_foreground;
    let focused = ws.dock.panel_focus.is_focused(window);
    let shown = open || focused || ws.dock.box_hovered;
    let progress = motion::toward(
        "composer-tab-rise",
        if shown { 1_f32 } else { 0. },
        TAB_SLIDE,
        window,
        cx,
    );
    let fill = if ws.dock.panel_open {
        surface(cx)
    } else {
        cx.theme().muted
    };
    let rim = fill.blend(border);
    let handle = div()
        .id("composer-tab")
        .track_focus(&ws.dock.panel_focus)
        .role(Role::Button)
        .aria_label(if open {
            crate::i18n::UI_CLOSE_THE_PANEL.get()
        } else {
            crate::i18n::UI_OPEN_THE_PANEL.get()
        })
        .w(px(TAB.0))
        .h(px(TAB.1))
        .flex()
        .items_center()
        .justify_center()
        .relative()
        .child(
            canvas(
                |_, _, _| (),
                move |bounds, _, window, _| {
                    if progress <= 0. {
                        return;
                    }
                    // Horizontal tangents at the shoulders meet the composer's hairline.
                    let at = |x: f32, y: f32| bounds.origin + point(px(x), px(y));
                    let base = TAB.1 - 0.5;
                    let peak = base - (TAB.1 - 1.) * progress;
                    let profile = |mut path: PathBuilder| {
                        path.move_to(at(0., base));
                        let r = 4. * progress;
                        let right = TAB.0 - 8.;
                        path.cubic_bezier_to(at(8., base - r), at(7., base), at(8., base));
                        path.line_to(at(8., peak + r));
                        path.cubic_bezier_to(at(13., peak), at(8., peak), at(10., peak));
                        path.line_to(at(right - 5., peak));
                        path.cubic_bezier_to(
                            at(right, peak + r),
                            at(right - 2., peak),
                            at(right, peak),
                        );
                        path.line_to(at(right, base - r));
                        path.cubic_bezier_to(
                            at(TAB.0, base),
                            at(right, base),
                            at(right + 1., base),
                        );
                        path
                    };
                    let mut inside = profile(PathBuilder::fill());
                    inside.line_to(at(TAB.0, TAB.1));
                    inside.line_to(at(0., TAB.1));
                    inside.close();
                    if let Ok(path) = inside.build() {
                        window.paint_path(path, fill);
                    }
                    if let Ok(path) = profile(PathBuilder::stroke(px(1.))).build() {
                        window.paint_path(path, rim);
                    }
                },
            )
            .absolute()
            .inset_0(),
        )
        .cursor_pointer()
        .child(
            div()
                .relative()
                .top(px((1. - progress) * 7.))
                .opacity(progress)
                .child(
                    Icon::new(if open {
                        IconName::ChevronDown
                    } else {
                        IconName::ChevronUp
                    })
                    .xsmall()
                    .text_color(if focused {
                        cx.theme().primary
                    } else {
                        muted
                    }),
                ),
        )
        .on_key_down(cx.listener(|ws, event: &KeyDownEvent, _, cx| {
            if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                cx.stop_propagation();
                ws.toggle_panel(cx);
            }
        }))
        .on_press(
            "chat.fold_panel",
            cx.listener(|ws, _, _, cx| ws.toggle_panel(cx)),
        );
    Some(
        div()
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .h(px(TAB.1))
            .overflow_hidden()
            .flex()
            .justify_center()
            .child(handle),
    )
}

/// The band on top of the box, as wide as it, sharing its edge: the project's folder on
/// the left, the meters on the right. `border` is the box's edge color.
pub fn panel(
    ws: &Workspace,
    border: Hsla,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) -> Option<Div> {
    let transition = motion::linger(
        "composer-panel",
        ws.dock.panel_open.then_some(()),
        (motion::OPEN_WINDOW, motion::CLOSE_WINDOW),
        window,
        cx,
    )?;
    ws.shown.as_ref()?;
    let band = div()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .px_3()
        .py_1()
        .rounded_t(px(crate::ui::radius::XL))
        .relative()
        .border_1()
        .border_b_0()
        .border_color(transparent_black())
        .child(crate::ui::smooth::Shape::Panel.surface(surface(cx), surface(cx).blend(border)))
        .child(folder(ws, cx))
        .child(div().flex_1())
        .children(ring::limits(ws, RING, window, cx));
    Some(
        div().overflow_hidden().child(
            transition
                .dress(band, 0.)
                .mt(px(-28. * (1. - transition.t))),
        ),
    )
}

/// The chat's project folder, or the workspace root for a chat without a project; a
/// click opens it in the file manager.
fn folder(ws: &Workspace, cx: &mut Context<Workspace>) -> Stateful<Div> {
    let theme = cx.theme();
    let (muted, raised) = (theme.muted_foreground, theme.list_hover);
    let dir = ws
        .selected_project()
        .map_or_else(|| ws.home.clone(), |project| project.dir.clone());
    let name = dir.file_name().map_or_else(
        || dir.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    );
    let tip = SharedString::from(format!("Open {}", dir.display()));
    div()
        .id("composer-folder")
        .flex()
        .flex_row()
        .items_center()
        .gap_1()
        .min_w_0()
        .px_1()
        .rounded(px(crate::ui::radius::S))
        .cursor_pointer()
        .hover(move |link| link.bg(raised))
        .press(raised, cx)
        .child(Icon::new(IconName::Folder).xsmall().text_color(muted))
        .child(
            div()
                .min_w_0()
                .truncate()
                .meta()
                .text_color(muted)
                .child(name),
        )
        .tooltip(move |window, cx| {
            gpui_kit::component::tooltip::Tooltip::new(tip.clone()).build(window, cx)
        })
        .on_press(
            "chat.open_folder",
            cx.listener(move |_, _, _, cx| cx.open_with_system(&dir)),
        )
}

impl Workspace {
    pub fn toggle_panel(&mut self, cx: &mut Context<Self>) {
        if self.shown.is_none() {
            return;
        }
        self.dock.panel_open = !self.dock.panel_open;

        cx.notify();
    }
}
