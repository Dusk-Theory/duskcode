use dusk_protocol::{
    model::{ModelEvent, ToolCall},
    thread::{Block, Message, MessageRole, SHOW_TOOL, ThreadEvent, ToolState},
    tools::ToolResult,
};

use super::{Item, Row, Transcript, find, sent_of, sent_rows, sync_list, transcript_rows};
use gpui_kit::{FollowMode, ListAlignment, ListOffset, ListState, px};

fn call(id: &str) -> ToolCall {
    ToolCall {
        id: id.into(),
        name: "read_file".into(),
        arguments: serde_json::json!({ "path": id }),
    }
}

fn layout(chat: &Transcript) -> Vec<(usize, usize)> {
    transcript_rows(chat, None)
        .iter()
        .filter_map(|row| match *row {
            Row::Activity { start, end, .. } => Some((start, end)),
            Row::Item(index) => Some((index, index)),
            Row::Working => None,
        })
        .collect()
}

#[test]
fn public_text_stays_between_activity_groups_as_the_turn_streams() {
    let mut chat = Transcript::default();
    chat.working = true;
    chat.apply(ThreadEvent::ToolStarted(call("a")));
    chat.apply(ThreadEvent::Model(ModelEvent::Reasoning("think".into())));
    chat.apply(ThreadEvent::Model(ModelEvent::Text("intermediate".into())));
    assert_eq!(layout(&chat), [(0, 2), (1, 1)]);

    chat.apply(ThreadEvent::ToolStarted(call("b")));
    assert_eq!(layout(&chat), [(0, 2), (1, 1), (2, 3)]);

    chat.apply(ThreadEvent::Model(ModelEvent::Text("final".into())));
    chat.apply(ThreadEvent::Idle);
    assert_eq!(layout(&chat), [(0, 2), (1, 1), (2, 3), (3, 3)]);
}

#[test]
fn the_live_group_is_the_working_row_and_earlier_ones_are_not() {
    let mut chat = Transcript::default();
    chat.working = true;
    let tail = |chat: &Transcript| {
        transcript_rows(chat, None)
            .iter()
            .rev()
            .take(2)
            .map(|row| match *row {
                Row::Activity { live, .. } => {
                    if live {
                        "live"
                    } else {
                        "group"
                    }
                }
                Row::Item(_) => "item",
                Row::Working => "working",
            })
            .collect::<Vec<_>>()
    };
    // Before any step there is no group: the working row stands alone.
    assert_eq!(tail(&chat), ["working"]);
    chat.apply(ThreadEvent::ToolStarted(call("a")));
    assert_eq!(tail(&chat), ["live"]);
    // Text after the group: the group is earlier, the working row comes back.
    chat.apply(ThreadEvent::Model(ModelEvent::Text("intermediate".into())));
    assert_eq!(tail(&chat), ["working", "item"]);
    chat.apply(ThreadEvent::ToolStarted(call("b")));
    assert_eq!(tail(&chat), ["live", "item"]);
    chat.apply(ThreadEvent::Idle);
    assert_eq!(tail(&chat), ["group", "item"]);
}

/// The owner's case: the model says a line, then writes a file for minutes. The call
/// being written is a step of the group that unfolds, and the live line says its
/// kind, never the description the model gave it.
#[test]
fn a_file_being_written_has_its_row_and_the_line_says_editing() {
    let mut chat = Transcript::default();
    chat.working = true;
    chat.apply(ThreadEvent::Model(ModelEvent::Text(
        "Writing the file:".into(),
    )));
    chat.apply(ThreadEvent::Model(ModelEvent::ToolCall {
        index: 0,
        id: "w".into(),
        name: "write_file".into(),
    }));
    chat.apply(ThreadEvent::Model(ModelEvent::ToolArguments {
            index: 0,
            fragment: r#"{"description":"Write 3D city driving game HTML","path":"game.html","content":"<html>"#
                .into(),
        }));
    let rows = transcript_rows(&chat, None);
    let Some(Row::Activity {
        start,
        end,
        live: true,
        ..
    }) = rows.last()
    else {
        panic!("the live line is the heading of the group the step is in");
    };
    assert!(chat.items[*start..*end].iter().any(
        |item| matches!(item, Item::Tool(tool) if tool.call_id == "w" && tool.description.is_none())
    ));
}

#[test]
fn a_finished_turn_folds_its_way_into_one_timed_line_above_its_answer() {
    let answer_to = |id: &str| Message {
        tool_call_id: Some(id.into()),
        ..message(MessageRole::Tool, "ok", Vec::new())
    };
    let chat = Transcript::from_history(&[
        message(MessageRole::User, "go", Vec::new()),
        message(MessageRole::Assistant, "", vec![call("a")]),
        answer_to("a"),
        message(MessageRole::Assistant, "Now the rest.", vec![call("b")]),
        answer_to("b"),
        message(MessageRole::Assistant, "Done.", Vec::new()),
        // A turn that ends on a step keeps its groups.
        message(MessageRole::User, "again", Vec::new()),
        message(MessageRole::Assistant, "Looking.", vec![call("c")]),
        answer_to("c"),
    ]);
    let rows = transcript_rows(&chat, None);
    let [
        Row::Item(asked),
        Row::Activity {
            start,
            end,
            span: Some((_, Some(_))),
            turn: true,
            ..
        },
        Row::Item(answer),
        Row::Item(again),
        Row::Item(looking),
        Row::Activity { turn: false, .. },
    ] = rows.as_slice()
    else {
        panic!("one fold, then the answer: {:?}", layout(&chat));
    };
    assert!(matches!(&chat.items[*asked], Item::User { text, .. } if text == "go"));
    assert!(matches!(&chat.items[*answer], Item::Assistant { text, .. } if text == "Done."));
    // The fold holds every step and the words said on the way, in order.
    let said = chat.items[*start..*end]
        .iter()
        .any(|item| matches!(item, Item::Assistant { text, .. } if text == "Now the rest."));
    assert!(said && *end <= *answer);
    assert!(matches!(&chat.items[*again], Item::User { text, .. } if text == "again"));
    assert!(matches!(&chat.items[*looking], Item::Assistant { text, .. } if text == "Looking."));
}

#[test]
fn a_turn_under_way_or_with_nothing_before_its_answer_does_not_fold() {
    let mut chat = Transcript::default();
    chat.working = true;
    chat.apply(ThreadEvent::ToolStarted(call("a")));
    chat.apply(ThreadEvent::Model(ModelEvent::Text("final".into())));
    assert!(
        !transcript_rows(&chat, None)
            .iter()
            .any(|row| matches!(row, Row::Activity { turn: true, .. })),
        "nothing folds while the turn works"
    );
    let plain = Transcript::from_history(&[
        message(MessageRole::User, "hi", Vec::new()),
        message(MessageRole::Assistant, "Hello.", Vec::new()),
    ]);
    assert_eq!(layout(&plain), [(0, 0), (1, 1)]);
}

#[test]
fn pictures_a_tool_showed_travel_with_the_finished_answer_once() {
    let show = |id: &str| ToolCall {
        name: "display_image".into(),
        ..call(id)
    };
    let shown = |id: &str, card: &str| Message {
        tool_call_id: Some(id.into()),
        artifacts: vec![dusk_protocol::tools::Card {
            id: card.into(),
            ..Default::default()
        }],
        ..message(MessageRole::Tool, "shown", Vec::new())
    };
    let images = Transcript::from_history(&[
        message(MessageRole::User, "show it", Vec::new()),
        message(MessageRole::Assistant, "", vec![show("one")]),
        shown("one", "photo"),
        message(MessageRole::Assistant, "", vec![show("two")]),
        shown("two", "photo"),
        message(MessageRole::Assistant, "", vec![show("three")]),
        shown("three", "chart"),
        message(MessageRole::Assistant, "Here they are.", Vec::new()),
    ]);
    let answer = images
        .items
        .iter()
        .position(|item| matches!(item, Item::Assistant { text, .. } if text == "Here they are."))
        .unwrap();
    let carried = super::shown_pictures(super::completed_answer(&images, answer).unwrap());
    let ids: Vec<&str> = carried.iter().map(|card| card.id.as_str()).collect();
    assert_eq!(ids, ["photo", "chart"]);
    // Only the answer draws them, and only the turn's final answer carries them.
    assert!(!transcript_rows(&images, None).iter().any(
        |row| matches!(row, Row::Item(index) if matches!(images.items[*index], Item::Image { .. }))
    ));
    assert!(super::completed_answer(&images, 0).is_none());
}

#[test]
fn a_described_step_keeps_its_row_in_the_group_that_unfolds() {
    let described = |id: &str| ToolCall {
        id: id.into(),
        name: "run_command".into(),
        arguments: serde_json::json!({
            "command": "cargo test",
            "description": "Run the cache tests with their output",
        }),
    };
    let mut chat = Transcript::default();
    chat.working = true;
    chat.apply(ThreadEvent::Model(ModelEvent::Reasoning(
        "**Tracing the cache**\n\nLet me look.".into(),
    )));
    chat.apply(ThreadEvent::ToolStarted(described("a")));
    // While it runs: one group that unfolds, holding the thought and the step; its
    // heading is the live line (`working_row` tests what that says).
    let live = [Row::Activity {
        start: 0,
        end: chat.items.len(),
        span: None,
        spent: None,
        live: true,
        turn: false,
    }];
    assert!(transcript_rows(&chat, None) == live);
    let steps = |chat: &Transcript| {
        chat.items
            .iter()
            .filter_map(|item| match item {
                Item::Tool(tool) => Some((tool.call_id.clone(), tool.description.clone())),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let said = Some("Run the cache tests with their output".to_owned());
    assert_eq!(steps(&chat), [("a".to_owned(), said.clone())]);
    // After the turn: the same group, no longer live, the step still in it.
    chat.apply(ThreadEvent::ToolFinished {
        call_id: "a".into(),
        result: dusk_protocol::tools::ToolResult::text("ok".into()),
    });
    chat.apply(ThreadEvent::Idle);
    assert!(matches!(
        transcript_rows(&chat, None).as_slice(),
        [Row::Activity {
            start: 0,
            live: false,
            ..
        }]
    ));
    assert_eq!(steps(&chat), [("a".to_owned(), said)]);
}

#[test]
fn one_retry_row_is_replaced_and_goes_when_the_call_answers() {
    let retrying = |attempt| ThreadEvent::Retrying {
        attempt,
        error: "timeout".into(),
        kind: dusk_protocol::model::ProviderErrorKind::Overloaded,
        wait_ms: 1000,
        max_attempts: Some(3),
    };
    let mut chat = Transcript::default();
    chat.working = true;
    chat.apply(ThreadEvent::ToolStarted(call("a")));
    chat.apply(ThreadEvent::ToolFinished {
        call_id: "a".into(),
        result: ToolResult::text("done".into()),
    });
    chat.apply(retrying(1));
    chat.apply(retrying(2));

    // No notice per attempt; the one row holds the newest.
    assert_eq!(layout(&chat), [(0, 1)]);
    let held = chat.work(dusk_protocol::system::now_ms()).unwrap();
    assert_eq!(held.kind, dusk_protocol::thread::WorkKind::Held);
    assert!(
        held.label
            .starts_with("Provider overloaded: timeout; trying again, attempt 3 of 3"),
        "{}",
        held.label
    );

    chat.apply(ThreadEvent::Model(ModelEvent::Text("hi".into())));
    let after = chat.work(dusk_protocol::system::now_ms()).unwrap();
    assert_ne!(after.kind, dusk_protocol::thread::WorkKind::Held);
}

#[test]
fn reopened_turn_keeps_public_text_outside_disclosures() {
    let message = |sequence: u64, content: &str, reasoning: Option<&str>, tool_calls| Message {
        message_id: sequence.to_string(),
        thread_id: "thread".into(),
        sequence,
        role: MessageRole::Assistant,
        content: content.into(),
        reasoning: reasoning.map(str::to_owned),
        tool_calls,
        tool_call_id: None,
        artifacts: Vec::new(),
        from_thread_id: None,
        from_job_id: None,
        content_tokens: 0,
        tool_calls_tokens: 0,
        reasoning_tokens: 0,
        created_at: 0,
    };
    let chat = Transcript::from_history(&[
        message(1_u64, "", None, vec![call("a")]),
        message(2, "intermediate", Some("think"), vec![call("b")]),
        message(3, "final", None, Vec::new()),
    ]);
    assert_eq!(layout(&chat), [(0, 2), (1, 1), (2, 3), (3, 3)]);
}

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

#[test]
fn job_results_are_visible_beside_activity() {
    let mut chat = Transcript::default();
    chat.apply(ThreadEvent::ToolStarted(call("a")));
    let message = message(MessageRole::Job, "legacy output", Vec::new());
    chat.apply(ThreadEvent::FromJob(message));
    assert!(matches!(&chat.items[1], Item::Job(result) if result.output == "legacy output"));
    assert_eq!(layout(&chat), [(0, 1), (1, 1)]);
}
fn message(role: MessageRole, content: &str, tool_calls: Vec<ToolCall>) -> Message {
    Message {
        message_id: "1".into(),
        thread_id: "thread".into(),
        sequence: 1,
        role,
        content: content.into(),
        reasoning: None,
        tool_calls,
        tool_call_id: None,
        artifacts: Vec::new(),
        from_thread_id: None,
        from_job_id: None,
        content_tokens: 0,
        tool_calls_tokens: 0,
        reasoning_tokens: 0,
        created_at: 0,
    }
}

#[test]
fn answers_use_the_same_question_data_live_and_after_reopening() {
    let question = dusk_protocol::tools::Question {
        question: "Which?".into(),
        options: vec!["First".into(), "Second".into()],
        multiple: false,
    };
    let call = ToolCall {
        id: "q".into(),
        name: "ask_user".into(),
        arguments: serde_json::to_value(&question).unwrap(),
    };
    let answer = message(
        MessageRole::User,
        &question.answer(&[1], "my note"),
        Vec::new(),
    );
    let history = Transcript::from_history(&[
        message(MessageRole::Assistant, "", vec![call.clone()]),
        answer.clone(),
    ]);
    let mut live = Transcript::default();
    live.apply(ThreadEvent::ToolStarted(call));
    live.apply(ThreadEvent::UserMessage(answer));
    let answered = |chat: &Transcript| {
        chat.items.iter().find_map(|item| match item {
            Item::User { answered, .. } => Some(answered.clone()),
            _ => None,
        })
    };
    assert_eq!(answered(&live), answered(&history));
    let answers = answered(&live).unwrap_or_default();
    assert_eq!(
        answers[0].options,
        [("First".into(), false), ("Second".into(), true)]
    );
    assert_eq!(answers[0].own, "my note");
    let plain = Transcript::from_history(&[message(
        MessageRole::User,
        "QUESTION: Which?\nANSWER: Second",
        Vec::new(),
    )]);
    assert_eq!(answered(&plain), Some(Vec::new()));
}

fn show(id: &str, arguments: serde_json::Value) -> ToolCall {
    ToolCall {
        id: id.into(),
        name: SHOW_TOOL.into(),
        arguments,
    }
}

fn flow() -> serde_json::Value {
    serde_json::json!({ "flow": { "layers": [
            { "title": "Parse", "cards": [{ "title": "lexer", "line": "tokens" }] },
            { "title": "Check", "emphasis": true },
        ] } })
}

fn blocks(chat: &Transcript) -> Vec<&Block> {
    chat.items
        .iter()
        .filter_map(|item| match item {
            Item::Block(block) => Some(block),
            _ => None,
        })
        .collect()
}

#[test]
fn a_shown_block_takes_the_place_of_its_step_in_order() {
    let block: Block = serde_json::from_value(flow()).unwrap();
    let mut chat = Transcript::default();
    chat.apply(ThreadEvent::ToolStarted(call("a")));
    chat.apply(ThreadEvent::ToolStarted(show("s", flow())));
    // Until its result comes it is a step like any other.
    assert!(matches!(&chat.items[1], Item::Tool(tool) if tool.call_id == "s"));
    chat.apply(ThreadEvent::ToolFinished {
        call_id: "s".into(),
        result: ToolResult::text(block.text()),
    });
    chat.apply(ThreadEvent::Model(ModelEvent::Text("after".into())));
    assert_eq!(chat.items.len(), 3);
    assert!(matches!(&chat.items[1], Item::Block(shown) if *shown == block));
    assert_eq!(layout(&chat), [(0, 1), (1, 1), (2, 2)]);
}

#[test]
fn a_show_call_that_was_not_shown_stays_a_step() {
    let long = "x".repeat(100_000);
    let refused = [
        // Out of caps, unknown fields, not an object, and a heading of another kind.
        serde_json::json!({ "flow": { "layers": [{ "title": "only one" }] } }),
        serde_json::json!({ "flow": { "layers": [{ "title": long }, { "title": "b" }] } }),
        serde_json::json!({ "choices": { "labels": ["a", "b"], "style": "danger" } }),
        serde_json::json!("<button>Approve</button>"),
        serde_json::json!({ "checks": { "items": [{ "name": "t", "state": "passed" }] } }),
    ];
    for arguments in refused {
        let mut chat = Transcript::default();
        chat.apply(ThreadEvent::ToolStarted(show("s", arguments)));
        chat.apply(ThreadEvent::ToolFinished {
            call_id: "s".into(),
            result: ToolResult::text(format!("Flow:\n{long}")),
        });
        assert!(blocks(&chat).is_empty());
        assert!(matches!(&chat.items[0], Item::Tool(tool) if tool.call_id == "s"));
    }
    // A refused call answers with an error, not the block's heading.
    let mut chat = Transcript::default();
    chat.apply(ThreadEvent::ToolStarted(show("s", flow())));
    chat.apply(ThreadEvent::ToolFinished {
        call_id: "s".into(),
        result: ToolResult {
            is_error: true,
            ..ToolResult::text("show is switched off".into())
        },
    });
    assert!(blocks(&chat).is_empty());
    assert!(matches!(&chat.items[0], Item::Tool(tool) if tool.state == ToolState::Failed));
}

#[test]
fn a_restored_chat_shows_the_same_blocks() {
    let block: Block = serde_json::from_value(flow()).unwrap();
    let mut live = Transcript::default();
    live.apply(ThreadEvent::Model(ModelEvent::Text("Here it is".into())));
    live.apply(ThreadEvent::ToolStarted(show("s", flow())));
    live.apply(ThreadEvent::ToolFinished {
        call_id: "s".into(),
        result: ToolResult::text(block.text()),
    });
    live.apply(ThreadEvent::Model(ModelEvent::Text("Done".into())));
    live.apply(ThreadEvent::Idle);

    let result = Message {
        tool_call_id: Some("s".into()),
        ..message(MessageRole::Tool, &block.text(), Vec::new())
    };
    let history = Transcript::from_history(&[
        message(
            MessageRole::Assistant,
            "Here it is",
            vec![show("s", flow())],
        ),
        result,
        message(MessageRole::Assistant, "Done", Vec::new()),
    ]);
    assert_eq!(blocks(&live), [&block]);
    assert_eq!(blocks(&history), blocks(&live));
    assert_eq!(layout(&history), layout(&live));
    assert_eq!(layout(&history), [(0, 0), (1, 1), (2, 2)]);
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

#[test]
fn sent_messages_belong_to_the_chat_they_were_built_from() {
    let chat = Transcript::from_history(&[
        message(MessageRole::User, "first", Vec::new()),
        message(MessageRole::Assistant, "answer", Vec::new()),
        message(MessageRole::User, "second", Vec::new()),
    ]);
    let sent = sent_rows(&transcript_rows(&chat, None), &chat);
    assert_eq!(sent.len(), 2);
    for &(_, item) in &sent {
        assert!(matches!(chat.items[item], Item::User { .. }));
    }

    assert_eq!(sent_of(&sent, Some("a"), Some("a")), sent.as_slice());
    // Another chat shown before its transcript was drawn, as one still being opened.
    assert!(sent_of(&sent, Some("a"), Some("b")).is_empty());
    // A new chat, which has no thread until its first message is sent.
    assert!(sent_of(&sent, Some("a"), None).is_empty());
    assert!(sent_of(&sent, None, None).is_empty());
}
