//! A corner that stays in sight: a child kept at the top-right of the visible part of
//! the block it is put in, the way CSS `position: sticky` keeps a header. gpui has no
//! sticky position, so this element reads the clip of the scroll it is drawn in.

use gpui_kit::*;

/// Keeps `child` at the top-right of `block`'s visible part while it scrolls, and never
/// outside the block. Put it as the last child of a `relative` block, so it is drawn over
/// the text.
pub fn top_right(child: impl IntoElement) -> Sticky {
    Sticky {
        child: child.into_any_element(),
        clipped_block: false,
    }
}

/// Markdown supplies a zero-size anchor inside an already clipped code block.
/// Its visible mask, rather than the anchor, gives us the bottom of the block.
pub fn code_actions(child: impl IntoElement) -> Sticky {
    Sticky {
        clipped_block: true,
        ..top_right(child)
    }
}

pub struct Sticky {
    clipped_block: bool,
    child: AnyElement,
}

impl Element for Sticky {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        // As tall as the block and no wider than its right edge, so it takes no room.
        let mut style = Style {
            position: Position::Absolute,
            ..Style::default()
        };
        style.inset.top = px(0.).into();
        style.inset.bottom = px(0.).into();
        style.inset.right = px(0.).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let size = self
            .child
            .layout_as_root(AvailableSpace::min_size(), window, cx);
        let visible = window.content_mask().bounds;
        let (top, bottom) = if self.clipped_block {
            (visible.top() + px(8.), visible.bottom() - px(8.))
        } else {
            (visible.top(), bounds.bottom())
        };
        let y = sticky_y(bounds.top(), top, bottom, size.height);
        let x = bounds.right() - size.width;
        self.child.prepaint_at(point(x, y), window, cx);
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.paint(window, cx);
    }
}

fn sticky_y(anchor: Pixels, visible_top: Pixels, bottom: Pixels, height: Pixels) -> Pixels {
    visible_top.clamp(anchor, (bottom - height).max(anchor))
}

#[cfg(test)]
mod tests {
    use super::{px, sticky_y};

    #[test]
    fn actions_follow_the_visible_top_and_leave_with_the_block() {
        let y = |anchor, bottom| sticky_y(px(anchor), px(80.), px(bottom), px(24.));
        assert_eq!(y(130., 450.), px(130.));
        assert_eq!(y(-60., 250.), px(80.));
        assert_eq!(y(-240., 90.), px(66.));
        assert_eq!(y(-300., 30.), px(6.));
        assert_eq!(y(440., 435.), px(440.));
    }
}
