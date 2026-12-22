//! Group log items into stable rows, keeping a turn open during its fold animation.

use super::*;

/// What of an item a block draws: all of it, an answer's words without its thinking, or
/// its thinking alone, folded with the steps of its turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Part {
    Whole,
    Said,
    Thought,
}

/// What the list draws: one item, a turn's final answer with the pictures its tools
/// showed, or what the agent did on its way to an answer, folded into one line. Items by
/// their ID.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Block {
    One(u64, Part),
    /// The answer a finished turn ended on, and under it the pictures the agent showed
    /// with a tool on the way, once each.
    Final(u64, Part, Vec<u64>),
    Turn {
        /// The item the turn starts from, which names the fold.
        opener: u64,
        steps: Vec<(u64, Part)>,
        /// How long a finished turn worked; `None` while it goes on.
        took: Option<i64>,
        /// The turn ended on its answer: the fold is one line, "Worked for …", above it.
        settled: bool,
    },
}

/// What a block is: an item, the steps of a turn that runs or ended on its steps, or the
/// way of a turn that ended on its answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Kind {
    Item,
    Steps,
    Worked,
}

/// What tells one drawn block from another: its kind, and its item, or for a fold the
/// item its turn starts from. What a fold holds changes as its turn goes on, but its name
/// does not, so an open fold stays open; a turn that ends on its answer folds anew into
/// one closed line.
pub(super) type BlockKey = (Kind, u64);

impl Block {
    pub(super) fn key(&self) -> BlockKey {
        match self {
            Block::One(id, _) | Block::Final(id, _, _) => (Kind::Item, *id),
            Block::Turn {
                opener, settled, ..
            } => (if *settled { Kind::Worked } else { Kind::Steps }, *opener),
        }
    }
}

/// What opens a turn: the user's words or a job's result.
fn opens_turn(item: &Item) -> bool {
    matches!(item, Item::User { .. } | Item::Job(_))
}

/// What a finished turn folds away: all but its answer, the user's words, the blocks and
/// Workshop cards the agent showed, the runs it started, the goal's verdict on it,
/// notices and errors.
fn folds(item: &Item) -> bool {
    !matches!(
        item,
        Item::User { .. }
            | Item::Job(_)
            | Item::Block(_)
            | Item::Suggestion(_)
            | Item::Proposal { .. }
            | Item::Run(_)
            | Item::Goal(_)
            | Item::Notice(_)
            | Item::Error(_)
    )
}

/// A step on the agent's way: a tool, a subagent's report, or thinking with no words.
fn step(item: &Item) -> bool {
    matches!(item, Item::Tool(_) | Item::Agent { .. })
        || matches!(item, Item::Assistant { text, .. } if text.trim().is_empty())
}

/// A picture the agent showed with a tool, for the user to see.
fn shown_picture(item: &Item) -> bool {
    matches!(
        item,
        Item::Image {
            call_id: Some(_),
            aside: false,
            ..
        }
    )
}

/// When the turn whose items end before `end` ended: the boundary that closed it, else
/// its last item.
fn ended(chat: &ChatLog, end: usize) -> Option<i64> {
    chat.activity_boundaries
        .binary_search(&end)
        .ok()
        .and_then(|at| chat.boundary_times.get(at).copied())
        .or_else(|| chat.at(end.checked_sub(1)?))
}

/// The chat as blocks: each turn's way to its answer in one, the rest one by one.
#[cfg(test)]
pub(super) fn blocks(chat: &ChatLog) -> Vec<Block> {
    blocks_holding(chat, None)
}

/// The chat as blocks; the turn opened by `held` is drawn as it was while it ran, its way
/// not yet folded, as the reader reads it.
pub(super) fn blocks_holding(chat: &ChatLog, held: Option<u64>) -> Vec<Block> {
    let items = &chat.items;
    let mut blocks = Vec::new();
    let mut at = 0;
    while at < items.len() {
        blocks.push(Block::One(chat.id(at), Part::Whole));
        let end = items[at + 1..]
            .iter()
            .position(opens_turn)
            .map_or(items.len(), |offset| at + 1 + offset);
        let open = (end == items.len() && chat.working) || held == Some(chat.id(at));
        // The answer is the last thing said; while the turn goes on, everything is on
        // the way.
        let answer = (!open)
            .then(|| {
                (at + 1..end).rev().find(|&index| {
                    matches!(&items[index], Item::Assistant { text, .. } if !text.trim().is_empty())
                })
            })
            .flatten();
        let started = opens_turn(&items[at]).then(|| chat.at(at)).flatten();
        // A turn that ended on its answer, no step after it.
        let settled = answer.filter(|&index| !items[index + 1..end].iter().any(step));
        // The pictures its tools showed go under the answer, each once.
        let mut pictures = Vec::new();
        let mut cards: Vec<&str> = Vec::new();
        if settled.is_some() {
            for (index, item) in items.iter().enumerate().take(end).skip(at + 1) {
                if let Item::Image { card, .. } = item
                    && shown_picture(item)
                    && !cards.contains(&card.id.as_str())
                {
                    cards.push(&card.id);
                    pictures.push(chat.id(index));
                }
            }
        }
        // Those pictures are drawn there alone.
        let attached = |item: &Item| settled.is_some() && shown_picture(item);
        // While the turn goes on, what the agent says stays in sight and only its steps
        // fold; once it is over, all but the answer folds.
        let folds_now = |item: &Item| {
            if open {
                step(item)
            } else {
                folds(item) && !attached(item)
            }
        };
        let mut steps: Vec<(u64, Part)> = (at + 1..end)
            .filter(|&index| Some(index) != answer && folds_now(&items[index]))
            .map(|index| (chat.id(index), Part::Whole))
            .collect();
        // The answer's own thinking folds with the rest; the answer shows only what it says.
        let mut answer_part = Part::Whole;
        if let Some(index) = answer
            && let Item::Assistant { reasoning, .. } = &items[index]
            && !reasoning.trim().is_empty()
        {
            steps.push((chat.id(index), Part::Thought));
            answer_part = Part::Said;
        }
        let rows = |blocks: &mut Vec<Block>, from: usize, to: usize| {
            for (index, item) in items.iter().enumerate().take(to).skip(from) {
                if Some(index) == answer {
                    blocks.push(match settled {
                        Some(_) => Block::Final(chat.id(index), answer_part, pictures.clone()),
                        None => Block::One(chat.id(index), answer_part),
                    });
                } else if !folds_now(item) && !attached(item) {
                    blocks.push(Block::One(chat.id(index), Part::Whole));
                }
            }
        };
        match settled {
            // What the turn showed on its way stays in sight above one line that holds
            // the rest, then the answer and what came after it.
            Some(index) => {
                rows(&mut blocks, at + 1, index);
                if !steps.is_empty() {
                    let done = chat.answered_at(index).or_else(|| chat.at(index));
                    blocks.push(Block::Turn {
                        opener: chat.id(at),
                        steps,
                        took: done.zip(started).map(|(done, started)| done - started),
                        settled: true,
                    });
                }
                rows(&mut blocks, index, end);
            }
            None => {
                if !steps.is_empty() {
                    let took = (!open)
                        .then(|| ended(chat, end).zip(started))
                        .flatten()
                        .map(|(done, started)| done - started);
                    blocks.push(Block::Turn {
                        opener: chat.id(at),
                        steps,
                        took,
                        settled: false,
                    });
                }
                rows(&mut blocks, at + 1, end);
            }
        }
        at = end;
    }
    blocks
}
