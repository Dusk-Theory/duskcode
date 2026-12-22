//! Scroll anchoring while messages stream or change their measured height.

use super::*;

#[test]
fn scroll_anchor_prefers_public_text_to_its_reasoning() {
    let rows = [
        Row::Activity {
            start: 0,
            end: 1,
            span: None,
            spent: None,
            live: false,
            turn: false,
        },
        Row::Item(0),
    ];
    assert_eq!(find(&rows, &Row::Item(0)), Some(1));
}
#[test]
fn repeated_frames_and_streaming_preserve_the_readers_offset() {
    let list = ListState::new(2, ListAlignment::Top, px(800.));
    let rows = [Row::Item(0), Row::Item(1)];
    list.set_follow_mode(FollowMode::Tail);
    list.scroll_to(ListOffset {
        item_ix: 1,
        offset_in_item: px(350.),
    });
    for changed in [None, None, Some(1), None] {
        sync_list(&list, &rows, &rows, changed, &mut false);
        let top = list.logical_scroll_top();
        assert_eq!(top.item_ix, 1);
        assert_eq!(top.offset_in_item, px(350.));
        assert!(!list.is_following_tail());
    }
    list.set_follow_mode(FollowMode::Tail);
    sync_list(&list, &rows, &rows, Some(1), &mut false);
    assert!(list.is_following_tail());
}

#[cfg(feature = "screenshot")]
#[gpui_pre::test]
fn measured_rows_keep_scroll_position_and_resume_tail(cx: &mut gpui_pre::TestAppContext) {
    use gpui::{AppContext, Context, IntoElement, Render, Styled, Window, div, list, point, size};
    let cx = cx.add_empty_window();
    let list_state = ListState::new(2, ListAlignment::Top, px(0.));
    struct View {
        list: ListState,
        height: f32,
    }
    impl Render for View {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let height = self.height;
            list(self.list.clone(), move |_, _, _| {
                div().h(px(height)).w_full().into_any_element()
            })
            .size_full()
        }
    }
    let view = cx.update(|_, cx| {
        cx.new(|_| View {
            list: list_state.clone(),
            height: 1600.,
        })
    });
    let draw = |cx: &mut gpui::VisualTestContext| {
        cx.draw(point(px(0.), px(0.)), size(px(300.), px(400.)), |_, _| {
            view.clone().into_any_element()
        });
    };
    let rows = [Row::Item(0), Row::Item(1)];
    list_state.set_follow_mode(FollowMode::Tail);
    draw(cx);
    list_state.scroll_to(ListOffset {
        item_ix: 1,
        offset_in_item: px(350.),
    });
    draw(cx);
    for _ in 0..5 {
        sync_list(&list_state, &rows, &rows, None, &mut false);
        draw(cx);
        assert_eq!(list_state.logical_scroll_top().offset_in_item, px(350.));
    }
    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.height = 1900.;
            cx.notify();
        })
    });
    sync_list(&list_state, &rows, &rows, Some(1), &mut false);
    draw(cx);
    assert_eq!(list_state.logical_scroll_top().item_ix, 1);
    assert_eq!(list_state.logical_scroll_top().offset_in_item, px(350.));
    assert!(!list_state.is_following_tail());
    list_state.set_follow_mode(FollowMode::Tail);
    draw(cx);
    assert!(list_state.is_following_tail());
    assert_eq!(list_state.logical_scroll_top().item_ix, 1);
    assert_eq!(list_state.logical_scroll_top().offset_in_item, px(1500.));
}

/// A row of wrapped content, read from inside while it grows, as a long output does
/// in a subagent's chat. A list sized by its rows (`ListSizingBehavior::Infer`)
/// measures them once more with no width, where nothing wraps: the short row looks
/// read to its end and the list follows the tail again. Given its size, it stays.
#[cfg(feature = "screenshot")]
#[gpui_pre::test]
fn a_reader_inside_a_wrapped_row_stays_while_it_is_measured_again(
    cx: &mut gpui_pre::TestAppContext,
) {
    use gpui::{
        AppContext, Context, IntoElement, ParentElement, Render, Styled, Window, div, list, point,
        size,
    };
    let cx = cx.add_empty_window();
    struct View {
        list: ListState,
        infer: bool,
    }
    impl Render for View {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            // Sixty squares of 100 in a width of 300: twenty lines, or one unwrapped.
            let rows = list(self.list.clone(), move |_, _, _| {
                div()
                    .w_full()
                    .flex()
                    .flex_wrap()
                    .children((0..60).map(|_| div().size(px(100.))))
                    .into_any_element()
            });
            let rows = match self.infer {
                true => rows
                    .with_sizing_behavior(gpui::ListSizingBehavior::Infer)
                    .flex_1()
                    .min_h_0(),
                false => rows.size_full(),
            };
            div().size_full().flex().flex_col().child(rows)
        }
    }
    let rows = [Row::Item(0), Row::Item(1)];
    for infer in [false, true] {
        let list_state = ListState::new(2, ListAlignment::Top, px(0.));
        let view = cx.update(|_, cx| {
            cx.new(|_| View {
                list: list_state.clone(),
                infer,
            })
        });
        let draw = |cx: &mut gpui::VisualTestContext| {
            cx.draw(point(px(0.), px(0.)), size(px(300.), px(400.)), |_, _| {
                view.clone().into_any_element()
            });
        };
        list_state.set_follow_mode(FollowMode::Tail);
        draw(cx);
        list_state.scroll_to(ListOffset {
            item_ix: 1,
            offset_in_item: px(1200.),
        });
        draw(cx);
        for _ in 0..3 {
            sync_list(&list_state, &rows, &rows, Some(1), &mut false);
            draw(cx);
        }
        // Should the list sized by its rows keep the place one day, this says so.
        assert_eq!(list_state.is_following_tail(), infer);
        let top = list_state.logical_scroll_top().offset_in_item;
        assert_eq!(top == px(1200.), !infer);
    }
}
