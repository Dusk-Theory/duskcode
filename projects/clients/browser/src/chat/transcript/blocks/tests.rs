use super::*;
use dusk_protocol::{
    model::{ModelEvent, ToolCall},
    thread::{ThreadEvent, Turn, TurnStatus},
};

fn running_turn() -> Turn {
    Turn {
        turn_id: "turn".into(),
        thread_id: "thread".into(),
        last_sequence: 1,
        response_message_id: None,
        status: TurnStatus::Running,
        started_at: 0,
        finished_at: None,
        error_message: None,
        waiting: None,
        steps: 0,
        tokens: 0,
        cost_micro_usd: 0,
    }
}

fn said(chat: &ChatLog, block: &Block) -> Option<String> {
    let (Block::One(id, _) | Block::Final(id, _, _)) = block else {
        return None;
    };
    match &chat.items[chat.index_of(*id)?] {
        Item::Assistant { text, .. } => Some(text.clone()),
        _ => None,
    }
}

/// A turn of thinking and an answer, with no tool: the fold holds only the answer's
/// thinking. Two blocks under one key made the list draw the fold twice and never
/// the answer.
#[test]
fn a_turn_of_thought_and_answer_draws_each_block_once() {
    let mut chat = ChatLog::default();
    // Any item opens the turn the way the user's message does.
    chat.apply(
        ThreadEvent::Rejected {
            reason: "first".into(),
        },
        0,
    );
    chat.apply(ThreadEvent::Model(ModelEvent::Reasoning("hm".into())), 0);
    chat.apply(ThreadEvent::Model(ModelEvent::Text("done".into())), 0);
    let blocks = blocks(&chat);
    assert_eq!(blocks.len(), 3);
    // The fold stands before the answer: the turn ended on it.
    assert!(matches!(&blocks[1], Block::Turn { settled: true, .. }));
    assert_eq!(said(&chat, &blocks[2]).as_deref(), Some("done"));
    assert!(matches!(blocks[2], Block::Final(_, Part::Said, _)));
    assert_ne!(blocks[1].key(), blocks[2].key());
}

/// A client that joins a turn in flight must keep its earlier remarks in sight: it
/// missed the turn's start, but the fold of a finished turn would hide them.
#[test]
fn a_turn_joined_midway_keeps_its_earlier_remark_in_sight() {
    let call = ToolCall {
        id: "call".into(),
        name: "bash".into(),
        arguments: serde_json::json!({ "command": "ls" }),
    };
    let mut chat = ChatLog::default();
    chat.add_user("go".into(), Some(1), 1);
    chat.push(
        Item::Assistant {
            text: "first".into(),
            reasoning: String::new(),
        },
        2,
    );
    chat.push(Item::Tool(Tool::new(&call, ToolState::Done)), 3);
    chat.apply(ThreadEvent::TurnRunning(running_turn()), 4);
    chat.apply(ThreadEvent::Model(ModelEvent::Text("second".into())), 4);
    let blocks = blocks(&chat);
    let texts: Vec<String> = blocks.iter().filter_map(|b| said(&chat, b)).collect();
    assert_eq!(texts, ["first", "second"]);
}

/// The goal's verdict comes after a turn and is the user's to read: the finished
/// turn's fold must not take it in, where nothing draws it.
#[test]
fn a_goal_verdict_stays_out_of_the_finished_turn() {
    use dusk_protocol::thread::GoalEvaluation;
    let mut chat = ChatLog::default();
    chat.add_user("go".into(), Some(1), 1);
    chat.apply(ThreadEvent::Model(ModelEvent::Reasoning("hm".into())), 2);
    chat.apply(ThreadEvent::Model(ModelEvent::Text("done".into())), 2);
    let verdict = GoalEvaluation {
        verdict: GoalVerdict::NotMet,
        reason: "run the tests".into(),
        turn: 1,
        tokens: 10,
        elapsed_ms: 10,
    };
    chat.apply(ThreadEvent::GoalEvaluated(verdict.clone()), 3);
    let blocks = blocks(&chat);
    assert!(blocks.iter().any(|block| matches!(block, Block::One(id, _)
            if chat.items[chat.index_of(*id).unwrap()] == Item::Goal(verdict.clone()))));
}

/// A block is what the agent showed, not a step on its way: a finished turn keeps it
/// in sight with the answer.
#[test]
fn a_finished_turn_keeps_its_block_in_sight() {
    let call = ToolCall {
        id: "show".into(),
        name: dusk_protocol::thread::SHOW_TOOL.into(),
        arguments: serde_json::json!({ "choices": { "labels": ["Yes", "No"] } }),
    };
    let shown = dusk_protocol::thread::Block::asked(&call).expect("a block");
    let mut chat = ChatLog::default();
    chat.apply(
        ThreadEvent::Rejected {
            reason: "first".into(),
        },
        0,
    );
    chat.apply(ThreadEvent::ToolStarted(call), 0);
    chat.apply(
        ThreadEvent::ToolFinished {
            call_id: "show".into(),
            result: dusk_protocol::tools::ToolResult::text(shown.text()),
        },
        0,
    );
    chat.apply(ThreadEvent::Model(ModelEvent::Text("Pick one".into())), 0);
    let blocks = blocks(&chat);
    assert!(blocks.iter().any(|block| matches!(block, Block::One(id, _)
            if matches!(&chat.items[chat.index_of(*id).unwrap()], Item::Block(block) if *block == shown))));
    assert!(
        !blocks
            .iter()
            .any(|block| matches!(block, Block::Turn { .. }))
    );
}

/// A Workshop card is what the agent showed too: a finished turn keeps it in sight,
/// where its rows can still be read and opened.
#[test]
fn a_finished_turn_keeps_its_workshop_card_in_sight() {
    use dusk_protocol::plugin::{Listing, SUGGEST_TOOL, Suggested, Suggestion};
    let card = Suggestion {
        label: "Design skills".into(),
        listings: vec![Suggested::of(&Listing {
            source: "official".into(),
            name: "motion".into(),
            ..Listing::default()
        })],
    };
    let call = ToolCall {
        id: "card".into(),
        name: SUGGEST_TOOL.into(),
        arguments: serde_json::json!({ "ids": ["official/motion"], "label": "x" }),
    };
    let mut chat = ChatLog::default();
    chat.add_user("go".into(), Some(1), 0);
    chat.apply(ThreadEvent::TurnStarted(running_turn()), 0);
    chat.apply(ThreadEvent::ToolStarted(call), 0);
    chat.apply(
        ThreadEvent::ToolFinished {
            call_id: "card".into(),
            result: dusk_protocol::tools::ToolResult::text(card.result()),
        },
        0,
    );
    chat.apply(ThreadEvent::Model(ModelEvent::Text("Here".into())), 0);
    chat.apply(ThreadEvent::Idle, 0);
    let blocks = blocks(&chat);
    assert!(blocks.iter().any(|block| matches!(block, Block::One(id, _)
            if matches!(&chat.items[chat.index_of(*id).unwrap()], Item::Suggestion(shown) if *shown == card))));
}

/// Streamed text changes no block, so the running turn's fold is not drawn again and
/// a fold the reader opened stays open.
#[test]
fn streamed_text_leaves_the_blocks_as_they_are() {
    let call = ToolCall {
        id: "call".into(),
        name: "bash".into(),
        arguments: serde_json::json!({ "command": "ls" }),
    };
    let mut chat = ChatLog::default();
    chat.add_user("go".into(), Some(1), 0);
    chat.apply(ThreadEvent::TurnStarted(running_turn()), 0);
    chat.apply(
        ThreadEvent::Model(ModelEvent::Reasoning("let me".into())),
        0,
    );
    chat.apply(ThreadEvent::ToolStarted(call), 0);
    chat.apply(ThreadEvent::Model(ModelEvent::Reasoning("so".into())), 0);
    let (shape, before) = (chat.shape(), blocks(&chat));
    for piece in [" then", " more"] {
        let applied = chat.apply(ThreadEvent::Model(ModelEvent::Reasoning(piece.into())), 0);
        assert!(matches!(applied, dusk_protocol::thread::Applied::Item(_)));
    }
    assert_eq!(chat.shape(), shape);
    assert_eq!(blocks(&chat), before);
}

/// A fold keeps its name from the turn's start to an end on its steps, though what
/// it holds changes; a turn that ends on its answer folds anew, closed.
#[test]
fn a_fold_keeps_its_name_as_its_turn_ends() {
    let call = ToolCall {
        id: "call".into(),
        name: "bash".into(),
        arguments: serde_json::json!({ "command": "ls" }),
    };
    let fold = |chat: &ChatLog| {
        blocks(chat)
            .iter()
            .find(|block| matches!(block, Block::Turn { .. }))
            .map(Block::key)
    };
    let turn = |answer: bool| {
        let mut chat = ChatLog::default();
        chat.add_user("go".into(), Some(1), 0);
        chat.apply(ThreadEvent::TurnStarted(running_turn()), 0);
        chat.apply(
            ThreadEvent::Model(ModelEvent::Text("Let me look.".into())),
            0,
        );
        chat.apply(ThreadEvent::ToolStarted(call.clone()), 0);
        let running = fold(&chat);
        assert!(running.is_some());
        if answer {
            chat.apply(ThreadEvent::Model(ModelEvent::Text("Found it.".into())), 0);
        }
        chat.apply(ThreadEvent::TurnFinished(running_turn()), 0);
        (running, fold(&chat))
    };
    let (running, ended) = turn(false);
    assert_eq!(ended, running);
    let (running, answered) = turn(true);
    assert_eq!(answered.map(|(kind, _)| kind), Some(Kind::Worked));
    assert_eq!(answered.map(|(_, id)| id), running.map(|(_, id)| id));
}

#[test]
fn what_a_turn_said_on_its_way_stands_apart_from_its_steps() {
    let call = |id: &str| ToolCall {
        id: id.into(),
        name: "bash".into(),
        arguments: serde_json::json!({ "command": "ls" }),
    };
    let mut chat = ChatLog::default();
    chat.add_user("go".into(), Some(1), 0);
    chat.apply(ThreadEvent::TurnStarted(running_turn()), 0);
    chat.apply(ThreadEvent::ToolStarted(call("a")), 0);
    chat.apply(ThreadEvent::Model(ModelEvent::Reasoning("hm".into())), 0);
    chat.apply(
        ThreadEvent::Model(ModelEvent::Text("Now the tests.".into())),
        0,
    );
    chat.apply(ThreadEvent::ToolStarted(call("b")), 0);
    chat.apply(ThreadEvent::Model(ModelEvent::Text("Done.".into())), 0);
    chat.apply(ThreadEvent::TurnFinished(running_turn()), 0);
    let Some(Block::Turn { steps, .. }) = blocks(&chat)
        .into_iter()
        .find(|block| matches!(block, Block::Turn { .. }))
    else {
        panic!("the turn folds");
    };
    let said = chat.id(2);
    assert_eq!(
        runs(&chat, &steps),
        vec![
            Run::Steps(vec![(chat.id(1), Part::Whole), (said, Part::Thought)], 1),
            Run::Said(said),
            Run::Steps(vec![(chat.id(3), Part::Whole)], 1),
        ]
    );
}

fn picture(id: &str, call_id: Option<&str>) -> Item {
    Item::Image {
        card: Card {
            id: id.into(),
            ..Card::default()
        },
        call_id: call_id.map(str::to_owned),
        aside: false,
    }
}

/// A turn of remarks, steps and pictures shown with a tool, read back finished.
fn finished_turn() -> ChatLog {
    let call = ToolCall {
        id: "show".into(),
        name: "display_image".into(),
        arguments: serde_json::json!({ "path": "a.png" }),
    };
    let mut chat = ChatLog::default();
    chat.add_user("go".into(), Some(1), 1_000);
    chat.push(
        Item::Assistant {
            text: "Let me look.".into(),
            reasoning: "hm".into(),
        },
        2_000,
    );
    chat.push(Item::Tool(Tool::new(&call, ToolState::Done)), 3_000);
    chat.push(picture("photo", Some("show")), 3_000);
    chat.push(Item::Notice("Model changed".into()), 4_000);
    chat.push(picture("photo", Some("show")), 4_000);
    chat.push(picture("pasted", None), 4_000);
    chat.push(
        Item::Assistant {
            text: "Here it is.".into(),
            reasoning: String::new(),
        },
        28_000,
    );
    chat
}

/// A turn that ended on its answer draws what it showed, then one line that holds
/// all it did and said on its way, in order, then the answer with the pictures its
/// tools showed, once each.
#[test]
fn a_turn_that_ends_on_its_answer_folds_its_way_above_it() {
    let chat = finished_turn();
    let blocks = blocks(&chat);
    let id = |index: usize| chat.id(index);
    assert_eq!(
        blocks,
        [
            Block::One(id(0), Part::Whole),
            Block::One(id(4), Part::Whole),
            Block::Turn {
                opener: id(0),
                steps: vec![
                    (id(1), Part::Whole),
                    (id(2), Part::Whole),
                    (id(6), Part::Whole),
                ],
                took: Some(27_000),
                settled: true,
            },
            Block::Final(id(7), Part::Whole, vec![id(3)]),
        ]
    );
}

/// A way folds in motion at the end of the list, at once out of sight or with motion
/// stilled, and not while the reader reads it; held, it is drawn as it ran.
#[test]
fn a_way_folds_as_the_reader_stands() {
    assert_eq!(fold_way(true, true, false, false), Way::Animate);
    assert_eq!(fold_way(false, true, false, false), Way::Hold);
    assert_eq!(fold_way(false, false, false, false), Way::Instant);
    assert_eq!(fold_way(true, false, false, false), Way::Instant);
    assert_eq!(fold_way(true, true, true, false), Way::Instant);
    assert_eq!(fold_way(true, true, false, true), Way::Instant);
    let chat = finished_turn();
    let held = blocks_holding(&chat, Some(chat.id(0)));
    assert!(
        !held
            .iter()
            .any(|block| matches!(block, Block::Turn { settled: true, .. }))
    );
    let (opener, answer, gone) = new_fold(&held, &blocks(&chat)).unwrap();
    assert_eq!((opener, answer), (chat.id(0), chat.id(7)));
    assert!(!gone.is_empty() && !gone.contains(&(Kind::Item, chat.id(7))));
    assert!(new_fold(&blocks(&chat), &blocks(&chat)).is_none());
}

/// While the turn goes on, its pictures and remarks stay where they came.
#[test]
fn a_running_turn_keeps_its_pictures_where_they_came() {
    let mut chat = finished_turn();
    chat.apply(ThreadEvent::TurnRunning(running_turn()), 30_000);
    let blocks = blocks(&chat);
    assert!(
        !blocks
            .iter()
            .any(|block| matches!(block, Block::Final(..) | Block::Turn { settled: true, .. }))
    );
    for index in [1, 3, 5, 6, 7] {
        assert!(
            blocks.contains(&Block::One(chat.id(index), Part::Whole)),
            "{index}"
        );
    }
}

/// A turn that ends on its steps keeps its fold and says how long it worked after it;
/// a turn with nothing before its answer has no line.
#[test]
fn a_turn_without_a_final_answer_keeps_its_fold() {
    let call = ToolCall {
        id: "call".into(),
        name: "bash".into(),
        arguments: serde_json::json!({ "command": "ls" }),
    };
    let mut chat = ChatLog::default();
    chat.add_user("go".into(), Some(1), 1_000);
    chat.push(Item::Tool(Tool::new(&call, ToolState::Failed)), 5_000);
    chat.add_user("hi".into(), Some(2), 6_000);
    chat.push(
        Item::Assistant {
            text: "Hello.".into(),
            reasoning: String::new(),
        },
        7_000,
    );
    let blocks = blocks(&chat);
    assert_eq!(
        blocks,
        [
            Block::One(chat.id(0), Part::Whole),
            Block::Turn {
                opener: chat.id(0),
                steps: vec![(chat.id(1), Part::Whole)],
                took: Some(4_000),
                settled: false,
            },
            Block::One(chat.id(2), Part::Whole),
            Block::Final(chat.id(3), Part::Whole, Vec::new()),
        ]
    );
}
