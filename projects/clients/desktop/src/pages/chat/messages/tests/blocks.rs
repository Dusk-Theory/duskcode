//! Tool output placement and restoration.

use super::*;

pub(super) fn show(id: &str, arguments: serde_json::Value) -> ToolCall {
    ToolCall {
        id: id.into(),
        name: SHOW_TOOL.into(),
        arguments,
    }
}

pub(super) fn flow() -> serde_json::Value {
    serde_json::json!({ "flow": { "layers": [
            { "title": "Parse", "cards": [{ "title": "lexer", "line": "tokens" }] },
            { "title": "Check", "emphasis": true },
        ] } })
}

pub(super) fn blocks(chat: &Transcript) -> Vec<&Block> {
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
