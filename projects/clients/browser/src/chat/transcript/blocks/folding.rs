//! Fold decisions, scroll anchoring and DOM measurements.

use super::*;

/// How a turn's way folds when it ends.
#[derive(Debug, PartialEq)]
pub(super) enum Way {
    /// Its height runs to the line as it fades.
    Animate,
    /// At once: out of sight, too tall to watch run, or motion is asked to stand still.
    Instant,
    /// Not yet: the reader reads it.
    Hold,
}

/// How a way folds: `following` the list's end or not, the way `seen` or not, motion
/// `still` or not, `tall` (more than a list and a half) or not.
pub(super) fn fold_way(following: bool, seen: bool, still: bool, tall: bool) -> Way {
    match (seen, following) {
        (false, _) => Way::Instant,
        (true, false) => Way::Hold,
        (true, true) if still || tall => Way::Instant,
        (true, true) => Way::Animate,
    }
}

/// The fold of a turn's way that `now` has and `before` had not: the turn's opener, its
/// answer, and the blocks of `before` the fold takes in.
pub(super) fn new_fold(before: &[Block], now: &[Block]) -> Option<(u64, u64, Vec<BlockKey>)> {
    let (opener, answer) = now.windows(2).rev().find_map(|pair| match pair {
        [
            turn @ Block::Turn {
                settled: true,
                opener,
                ..
            },
            Block::Final(answer, ..),
        ] if !before.iter().any(|b| b.key() == turn.key()) => Some((*opener, *answer)),
        _ => None,
    })?;
    let from = before
        .iter()
        .position(|b| b.key() == (Kind::Item, opener))?;
    let to = before
        .iter()
        .position(|b| b.key() == (Kind::Item, answer))?;
    let kept: Vec<BlockKey> = now.iter().map(Block::key).collect();
    let gone = before[from + 1..to.max(from + 1)]
        .iter()
        .map(Block::key)
        .filter(|key| !kept.contains(key))
        .collect();
    Some((opener, answer, gone))
}

/// What a way's fold runs from: how tall the way stood, and copies of its blocks.
pub(super) struct Folding {
    pub(super) opener: u64,
    pub(super) answer: u64,
    pub(super) from: f64,
    pub(super) nodes: Vec<web_sys::Node>,
}

/// The drawn blocks of `keys` in the list, in order.
pub(super) fn elements(list: &web_sys::Element, keys: &[BlockKey]) -> Vec<web_sys::Element> {
    keys.iter()
        .filter_map(|(kind, id)| {
            let selector = match kind {
                Kind::Item => format!("[data-item=\"{id}\"]"),
                Kind::Steps => format!("[data-turn=\"{id}\"]"),
                Kind::Worked => return None,
            };
            list.query_selector(&selector).ok().flatten()
        })
        .collect()
}

/// Whether any of `way` is in sight in the list.
pub(super) fn in_sight(list: &web_sys::Element, way: &[web_sys::Element]) -> bool {
    let view = list.get_bounding_client_rect();
    way.iter().any(|element| {
        let at = element.get_bounding_client_rect();
        at.bottom() > view.top() && at.top() < view.bottom()
    })
}

/// The answer `id` drawn in the list.
pub(super) fn answer_of(list: &web_sys::Element, id: u64) -> Option<web_sys::Element> {
    list.query_selector(&format!("[data-item=\"{id}\"]"))
        .ok()
        .flatten()
}

/// From the top of the way to its answer, as it stands now.
fn way_height(list: &web_sys::Element, way: &[web_sys::Element], answer: u64) -> Option<f64> {
    let top = way.first()?.get_bounding_client_rect().top();
    Some(answer_of(list, answer)?.get_bounding_client_rect().top() - top)
}

/// A way more than a list and a half tall is not watched run.
pub(super) fn tall(list: &web_sys::Element, way: &[web_sys::Element], answer: u64) -> bool {
    way_height(list, way, answer)
        .is_some_and(|height| height > 1.5 * f64::from(list.client_height()))
}

/// Whether the system asks for less motion.
pub(super) fn reduced() -> bool {
    web_sys::window()
        .and_then(|window| {
            window
                .match_media("(prefers-reduced-motion: reduce)")
                .ok()
                .flatten()
        })
        .is_some_and(|query| query.matches())
}

/// How tall a way stands and copies of its blocks, taken before the fold replaces them.
pub(super) fn ghost(
    list: &web_sys::Element,
    way: &[web_sys::Element],
    answer: u64,
) -> Option<(f64, Vec<web_sys::Node>)> {
    let from = way_height(list, way, answer)?;
    let nodes = way
        .iter()
        .filter_map(|element| element.clone_node_with_deep(true).ok())
        .collect();
    Some((from, nodes))
}

/// Keeps the answer `id` where the reader sees it while the list above it changes: its
/// place is read now, before the change is drawn, and the list scrolled by what it moved
/// once it is. A list that follows its end needs none, and an answer below the list's
/// bottom moves nothing in sight.
pub(super) fn hold_in_place(scroller: NodeRef<html::Div>, id: u64) {
    let Some(div) = scroller.get_untracked() else {
        return;
    };
    let element: &web_sys::Element = div.unchecked_ref();
    if near_end(element) {
        return;
    }
    let Some(answer) = answer_of(element, id) else {
        return;
    };
    let top = answer.get_bounding_client_rect().top();
    if top > element.get_bounding_client_rect().bottom() {
        return;
    }
    request_animation_frame(move || {
        if let Some(div) = scroller.try_get_untracked().flatten() {
            let element: &web_sys::Element = div.unchecked_ref();
            let moved = answer.get_bounding_client_rect().top() - top;
            element.set_scroll_top(element.scroll_top() + moved.round() as i32);
        }
    });
}

/// A scroll asked for just before the chat on screen changed finds its list gone: it
/// does nothing then, rather than stop the page.
pub(super) fn element_to_end(scroller: &NodeRef<html::Div>) {
    if let Some(div) = scroller.try_get_untracked().flatten() {
        let element: &web_sys::Element = div.unchecked_ref();
        element.set_scroll_top(element.scroll_height());
    }
}
