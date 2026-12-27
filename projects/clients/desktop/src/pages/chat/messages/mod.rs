//! The transcript drawn as a virtual list: only the rows in sight are laid out, their
//! heights cached, so a long chat scrolls without lag. Messages are markdown, reasoning
//! folds, pictures are cards, and the agent's steps fold so only the latest shows. The
//! list follows new output while it is scrolled to the end. `row` draws one row, `activity`
//! a group of steps folded into one, `step` the agent's steps, and `command`, `picture` and `cost` the
//! cards and notes beside them; `sent_picture` the pictures a user's message carries;
//! `block` what the model showed with `show`; `working_row` the last row while a turn runs;
//! `texts` the parsed words of the rows, kept while the chat is shown; `run_card` a team
//! or subagents the chat started, where it started them; `warm` the rows above the reader
//! drawn once out of sight before they scroll in; `fold` a finished turn's way folding
//! into its line in motion.

mod block;
mod command;
pub(crate) mod error_row;
mod feedback;
mod pictures;
pub(crate) use pictures::menu as picture_menu;
mod row;
mod run_card;
mod steps;
mod texts;
mod turn;
mod warm;

use pictures::{picture, sent_picture};
use steps::{file_diff, skill_change, step};
use turn::{activity, cost, fold, goal, working_row};

pub use activity::{activity_text, agent_report, notice, selectable};
pub use block::{Pick, pills, render as block};
pub use feedback::{answered, job};
pub use file_diff::block as diff_block;
pub use fold::{Held as HeldFold, Motion as FoldMotion};
pub use picture::picture_path;
pub use row::label;
pub use sent_picture::SentPicture;
pub use skill_change::SkillRow;
pub use step::{run, steps};
pub use texts::{Texts, row_of};
pub use warm::Warm;

use gpui_kit::*;

use super::transcript::{Item, Transcript};
use crate::{ui::widgets, workspace::Workspace};

/// Keys of unfolded things share one set: answers by index, runs and steps apart.
pub(crate) const RUN: usize = 1 << 40;
pub(crate) const STEP: usize = 1 << 41;
pub(crate) const ACTIVITY: usize = 1 << 42;
pub(crate) const SKILL: usize = 1 << 43;
pub(crate) const FILE: usize = 1 << 44;
/// A finished turn's fold over its way to the answer, apart from its first group's.
pub(crate) const TURN: usize = 1 << 45;

/// One row of the list: a visible item, a turn disclosure, or the working figure.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Row {
    Item(usize),
    Activity {
        start: usize,
        end: usize,
        /// The turn's begin and end, for how long it took.
        span: Option<super::timing::Span>,
        /// What it spent, as tokens and micro-dollars, when that was seen.
        spent: Option<(u64, u64)>,
        /// The group the turn works in now, last in the list: its heading is the
        /// working row, so there is no other.
        live: bool,
        /// A finished turn's way to its final answer, every step, thought and word before
        /// it, folded into the line that says how long it worked.
        turn: bool,
    },
    Working,
}

pub fn render(ws: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) -> AnyElement {
    // Rows stand in the text column, as wide as the box under them. An open right dock
    // takes its width from the chat too, or a diagram is laid out wider than its room.
    let room = ws.chat_width(window, cx) - crate::plugins::right_width(ws);
    ws.reading_width = super::composer::lane_width(room);
    let shown = ws.shown.clone().unwrap_or_default();
    let still = crate::ui::motion::still(cx);
    ws.release_held(&shown, still);
    let held = ws.held_turn(&shown);
    let Some(chat) = ws.chats.get(&shown) else {
        // Read again, the chat may be the one the rows were built from: they are not its
        // rows until it is drawn.
        ws.rows_key = None;
        return widgets::muted(crate::i18n::UI_OPENING.get(), cx).into_any_element();
    };
    // The rows change only with the chat's shape: streamed text and timers keep them.
    let mut key = (shown.clone(), chat.shape(), chat.working, held);
    let fresh = ws.rows_key.as_ref() != Some(&key);
    let mut rows = match fresh {
        true => transcript_rows(chat, held),
        false => std::mem::take(&mut ws.rows),
    };
    // A turn's way that folds now: in motion at the end of the chat, at once out of sight,
    // and not yet while the reader reads it.
    let same_list = ws.list_chat.as_deref() == Some(shown.as_str())
        && ws.rows_key.as_ref().is_some_and(|key| key.0 == shown);
    if let Some((fold_row, taken)) = fresh
        .then(|| fold::new_fold(&ws.rows, &rows))
        .flatten()
        .filter(|_| same_list)
        && let Row::Activity { start, .. } = fold_row
    {
        match fold::decide(fold::reader(&ws.list, &taken), still, false) {
            fold::Fold::Hold => {
                let turn = fold::turn_of(chat, start);
                let way = taken.iter().map(|&ix| ws.rows[ix]).collect();
                ws.held_fold = Some(fold::Held::new(&shown, turn, way));
                key.3 = Some(turn);
                rows = transcript_rows(chat, Some(turn));
            }
            fold::Fold::Instant => {}
            fold::Fold::Animate | fold::Fold::Fade => {
                let drawn = taken
                    .iter()
                    .filter(|&&ix| ws.list.bounds_for_item(ix).is_some())
                    .map(|&ix| ws.rows[ix])
                    .collect();
                ws.fold_motion = Some(fold::Motion::ended(&shown, start, drawn));
            }
        }
    }
    if fresh {
        ws.sent_rows = sent_rows(&rows, chat);
    }
    // A chat opened from a found message shows that message, not its end.
    let jump = ws
        .jump
        .as_ref()
        .filter(|(chat, _)| *chat == shown)
        .map(|(_, words)| {
            let words = words.to_lowercase();
            let says = |item: &Item| match item {
                Item::User { text, .. } | Item::Assistant { text, .. } => {
                    text.to_lowercase().contains(&words)
                }
                _ => false,
            };
            rows.iter().position(|row| match *row {
                Row::Item(index) => says(&chat.items[index]),
                Row::Activity { .. } | Row::Working => false,
            })
        });
    let changed_from = ws
        .chats
        .get_mut(&shown)
        .and_then(|chat| chat.take_changed());
    sync(ws, &shown, &rows, changed_from, fresh, cx);
    if let Some(at) = jump {
        ws.jump = None;
        if let Some(item_ix) = at {
            ws.list.scroll_to(ListOffset {
                item_ix,
                offset_in_item: px(0.),
            });
        }
    }
    // A chat opened again on an answer that came while it was away shows its line.
    if ws.away.reveal
        && let Some((chat, at)) = &ws.away.line
        && *chat == shown
    {
        ws.away.reveal = false;
        if let Some(item_ix) = rows.iter().position(|row| *row == Row::Item(*at)) {
            ws.list.scroll_to(ListOffset {
                item_ix,
                offset_in_item: px(0.),
            });
        }
    }
    ws.rows = rows;
    ws.rows_key = Some(key);
    ws.advance_fold(window, cx);
    div()
        .relative()
        .size_full()
        .child(
            list(
                ws.list.clone(),
                cx.processor(|ws, ix: usize, _window, cx| ws.transcript_row(ix, cx)),
            )
            .size_full(),
        )
        .child(warm::element(cx))
        .into_any_element()
}

/// The user's sent messages among `rows`: each one's row and its item.
fn sent_rows(rows: &[Row], chat: &Transcript) -> Vec<(usize, usize)> {
    rows.iter()
        .enumerate()
        .filter_map(|(row, entry)| match *entry {
            Row::Item(index) => matches!(
                chat.items[index],
                Item::User {
                    sequence: Some(_),
                    ..
                }
            )
            .then_some((row, index)),
            _ => None,
        })
        .collect()
}

/// `sent` while it was built from the chat shown now, and nothing otherwise. The rows
/// are built only when a chat's transcript is drawn, so over a new chat or one still
/// being opened they are still those of the chat shown before.
fn sent_of<'a>(
    sent: &'a [(usize, usize)],
    built_from: Option<&str>,
    shown: Option<&str>,
) -> &'a [(usize, usize)] {
    match shown {
        Some(shown) if built_from == Some(shown) => sent,
        _ => &[],
    }
}

impl Workspace {
    /// The shown chat's sent messages, by transcript row and item, for the navigator.
    pub fn sent_messages(&self) -> &[(usize, usize)] {
        let built_from = self.rows_key.as_ref().map(|(chat, ..)| chat.as_str());
        sent_of(&self.sent_rows, built_from, self.shown.as_deref())
    }

    /// Whether the transcript's list holds the shown chat's rows, not those of a chat
    /// shown before.
    pub fn list_is_shown_chat(&self) -> bool {
        self.shown.is_some() && self.list_chat == self.shown
    }
}

/// The rows of `chat`; the way of turn `held` stays open as it was drawn while it ran.
fn transcript_rows(chat: &Transcript, held: Option<usize>) -> Vec<Row> {
    let mut rows = Vec::new();
    let mut start = 0;
    for (turn, end) in chat
        .activity_boundaries
        .iter()
        .copied()
        .chain(std::iter::once(chat.items.len()))
        .enumerate()
    {
        let first_row = rows.len();
        let held = held == Some(turn);
        let finished = !held && matches!(chat.span(turn), Some((_, Some(_))));
        // A finished turn's pictures shown by a tool travel with its final answer
        // (`completed_answer`), so the fold over the steps that showed them hides none.
        let answered = finished && final_answer(&chat.items[start..end]).is_some();
        let mut group = start;
        for index in start..end {
            let item = &chat.items[index];
            let visible = match item {
                // A picture the model took to see stays in the right column.
                Item::Image { aside: true, .. } => false,
                Item::Image {
                    call_id: Some(_), ..
                } if answered => false,
                Item::Assistant { text, .. } => !text.trim().is_empty(),
                Item::User { sequence, .. } => sequence.is_some(),
                Item::Tool(_) | Item::Agent { .. } => false,
                _ => true,
            };
            if visible {
                // Reasoning was recorded together with the public text, but it belongs
                // above it. Only the reasoning is drawn in the activity disclosure.
                let through = index + usize::from(primary_activity(item));
                add_activity(&mut rows, &chat.items, group, through, answered);
                rows.push(Row::Item(index));
                group = index + 1;
            }
        }
        add_activity(&mut rows, &chat.items, group, end, answered);
        if answered {
            fold_to_answer(&mut rows, first_row, &chat.items);
        }
        // Elapsed time and spend describe the whole turn. Show them once.
        if let Some(Row::Activity { span, spent, .. }) = rows[first_row..]
            .iter_mut()
            .rfind(|row| matches!(row, Row::Activity { .. }))
        {
            *span = chat
                .span(turn)
                .map(|(began, ended)| (began, ended.filter(|_| !held)));
            *spent = chat.boundary_spend.get(turn).copied().flatten();
        }
        start = end;
    }
    // The group the turn works in, when nothing follows it, says what the turn does on
    // its own heading, as one line. Before any step, after an answer's text, and for
    // agents that work on after the chat's own turn, the working row stands alone.
    if chat.work(dusk_protocol::system::now_ms()).is_some() {
        match rows.last_mut() {
            Some(Row::Activity {
                end, span, live, ..
            }) if chat.working
                && *end == chat.items.len()
                && !matches!(span, Some((_, Some(_)))) =>
            {
                *live = true
            }
            _ => rows.push(Row::Working),
        }
    }
    rows
}

/// Folds a finished turn's way to its final answer, the last row of the turn's own words,
/// into one row before it: every group of steps and every word said before, from the
/// first of them. What the fold does not draw (the user's message, cards, notices, errors)
/// stays in sight above it. A turn that went on working after its last words, or did
/// nothing before them, is left as it is.
fn fold_to_answer(rows: &mut Vec<Row>, turn: usize, items: &[Item]) {
    let said = |row: &Row| matches!(*row, Row::Item(index) if matches!(items[index], Item::Assistant { .. }));
    let Some(answer) = rows[turn..].iter().rposition(said).map(|at| turn + at) else {
        return;
    };
    if rows[answer + 1..]
        .iter()
        .any(|row| matches!(row, Row::Activity { .. }))
    {
        return;
    }
    let Some(start) = rows[turn..answer].iter().find_map(|row| match *row {
        Row::Activity { start, .. } => Some(start),
        Row::Item(index) if matches!(items[index], Item::Assistant { .. }) => Some(index),
        _ => None,
    }) else {
        return;
    };
    let Row::Item(at) = rows[answer] else {
        return;
    };
    let kept: Vec<Row> = rows
        .drain(turn..answer)
        .filter(|row| matches!(*row, Row::Item(index) if !folded(&items[index])))
        .collect();
    let fold = Row::Activity {
        start,
        // The answer's own thinking is the last of the way to it.
        end: at + usize::from(primary_activity(&items[at])),
        span: None,
        spent: None,
        live: false,
        turn: true,
    };
    rows.splice(turn..turn, kept.into_iter().chain(std::iter::once(fold)));
}

/// Whether the fold of a turn draws the item, so it is not a row of its own beside it.
fn folded(item: &Item) -> bool {
    matches!(
        item,
        Item::Assistant { .. } | Item::Agent { .. } | Item::User { sequence: None, .. }
    )
}

/// The turn's final answer among its `items`: its last words.
pub(crate) fn final_answer(items: &[Item]) -> Option<usize> {
    items
        .iter()
        .rposition(|item| matches!(item, Item::Assistant { text, .. } if !text.trim().is_empty()))
}

/// The items of the finished turn whose final answer is item `at`, else none.
pub(crate) fn completed_answer(chat: &Transcript, at: usize) -> Option<&[Item]> {
    let turn = chat.activity_boundaries.partition_point(|&end| end <= at);
    if !matches!(chat.span(turn), Some((_, Some(_)))) {
        return None;
    }
    let start = turn
        .checked_sub(1)
        .map_or(0, |previous| chat.activity_boundaries[previous]);
    let end = chat
        .activity_boundaries
        .get(turn)
        .copied()
        .unwrap_or(chat.items.len());
    let items = &chat.items[start..end];
    (final_answer(items)? + start == at).then_some(items)
}

/// The pictures a tool showed in `items`, each once, in order: what a finished turn's
/// final answer carries under its words.
pub(crate) fn shown_pictures(items: &[Item]) -> Vec<&dusk_protocol::tools::Card> {
    let mut seen = std::collections::HashSet::new();
    items
        .iter()
        .filter_map(|item| match item {
            Item::Image {
                card,
                call_id: Some(_),
                aside: false,
            } => Some(card),
            _ => None,
        })
        .filter(|card| seen.insert(card.id.clone()))
        .collect()
}

/// The rows of `items[start..end]`, which hold no visible item: one group when a step or
/// a thought is among them, else each item alone. `answered`: pictures a tool showed go
/// with the turn's final answer instead.
fn add_activity(rows: &mut Vec<Row>, items: &[Item], start: usize, end: usize, answered: bool) {
    let group = &items[start..end];
    if group.iter().any(primary_activity) {
        rows.push(Row::Activity {
            start,
            end,
            span: None,
            spent: None,
            live: false,
            turn: false,
        });
    } else {
        for (offset, item) in group.iter().enumerate() {
            let shown_by_tool = matches!(
                item,
                Item::Image {
                    call_id: Some(_),
                    ..
                }
            );
            if !matches!(
                item,
                Item::Assistant { .. } | Item::Image { aside: true, .. }
            ) && !(answered && shown_by_tool)
            {
                rows.push(Row::Item(start + offset));
            }
        }
    }
}

/// Tells the list what changed: a new chat is measured anew; rows that came or changed
/// at the end, where streaming text grows, are measured again.
fn sync(
    ws: &mut Workspace,
    shown: &str,
    rows: &[Row],
    changed_from: Option<usize>,
    fresh: bool,
    cx: &mut App,
) {
    if ws.list_chat.as_deref() != Some(shown) {
        ws.list_chat = Some(shown.to_owned());
        ws.texts = Texts::default();
        // Keys shown in a chat are hidden again once another is opened.
        crate::pages::chat::keys::forget(cx);
        ws.list.reset(rows.len());
        ws.list.set_follow_mode(FollowMode::Tail);
        ws.fold_motion = None;
        ws.held_fold = None;
        return;
    }
    // A scroll frame reuses the same row buffer. Avoid three full history scans.
    if !fresh && changed_from.is_none() && !ws.measure_again {
        return;
    }
    // Rows kept from the last frame are the rows the list has.
    let previous = if fresh { ws.rows.as_slice() } else { rows };
    // Rows only added at the end leave the ones above as they were drawn; any other
    // change, as going back to a message, may put other words under the same row.
    if fresh && !rows.starts_with(&previous[..previous.len().saturating_sub(1)]) {
        ws.warm = Warm::default();
    }
    sync_list(
        &ws.list,
        previous,
        rows,
        changed_from,
        &mut ws.measure_again,
    );
}

pub(crate) fn sync_list(
    list: &ListState,
    previous: &[Row],
    rows: &[Row],
    changed_from: Option<usize>,
    measure_again: &mut bool,
) {
    // Measuring a row again sends a reader inside it back to its top, which a long last
    // answer shows as a chat that cannot be scrolled down: remember where they are.
    let reading = (!list.is_following_tail()).then(|| list.logical_scroll_top());
    let old = list.item_count();
    let same = old.min(rows.len());
    let identical = std::ptr::eq(previous, rows);
    let changed = if identical {
        None
    } else {
        previous.iter().zip(rows).position(|(a, b)| a != b)
    };
    let structural = if identical {
        None
    } else {
        previous
            .iter()
            .zip(rows)
            .position(|(a, b)| match (*a, *b) {
                (Row::Item(a), Row::Item(b)) => a != b,
                (Row::Activity { start: a, .. }, Row::Activity { start: b, .. }) => a != b,
                (Row::Working, Row::Working) => false,
                _ => true,
            })
            .or_else(|| (old != rows.len()).then_some(same))
    };
    let content = changed_from.and_then(|index| {
        rows.iter().position(|row| match *row {
            Row::Item(at) => at >= index,
            Row::Activity { end, .. } => end > index,
            Row::Working => false,
        })
    });
    let content = if std::mem::take(measure_again) {
        Some(0)
    } else {
        changed.into_iter().chain(content).min()
    };
    let Some(first) = structural else {
        // Keep measured height hints and the absolute anchor while a row grows.
        // Timers and unrelated status updates leave every measurement intact.
        if let Some(first) = content {
            list.remeasure_items(first..rows.len());
        }
        return;
    };
    list.splice(first..old, rows.len() - first);
    if let Some(content) = content.filter(|content| *content < first) {
        list.remeasure_items(content..first);
    }
    // As activity groups grow, keep the reader anchored to the same content.
    if let Some(top) = reading.filter(|top| top.item_ix >= first)
        && let Some(was) = previous.get(top.item_ix)
        && let Some(item_ix) = find(rows, was)
    {
        let same_kind = std::mem::discriminant(was) == std::mem::discriminant(&rows[item_ix]);
        list.scroll_to(ListOffset {
            item_ix,
            offset_in_item: if same_kind {
                top.offset_in_item
            } else {
                px(0.)
            },
        });
    }
}

/// Where `rows` now shows what `was` showed: the same item, else the fold that took it in.
fn find(rows: &[Row], was: &Row) -> Option<usize> {
    let item = match *was {
        Row::Item(index) | Row::Activity { start: index, .. } => index,
        Row::Working => return rows.iter().position(|row| *row == Row::Working),
    };
    let exact = |row: &Row| match (*was, *row) {
        (Row::Item(_), Row::Item(index)) => index == item,
        (Row::Activity { .. }, Row::Activity { start, .. }) => start == item,
        _ => false,
    };
    rows.iter().position(exact).or_else(|| {
        rows.iter().position(
            |row| matches!(*row, Row::Activity { start, end, .. } if (start..end).contains(&item)),
        )
    })
}

fn primary_activity(item: &Item) -> bool {
    match item {
        Item::Tool(_) => true,
        Item::Assistant { reasoning, .. } => !reasoning.trim().is_empty(),
        _ => false,
    }
}

#[cfg(test)]
mod tests;
