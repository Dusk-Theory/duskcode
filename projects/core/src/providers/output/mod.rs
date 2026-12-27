//! What the model sends back. Every provider turns its stream into `ModelEvent`s;
//! `ModelOutput` assembles them into text, reasoning and tool calls. Some servers leave
//! reasoning and calls in the text: `inline_tags` and `text_calls` take them out.

pub mod inline_tags;
pub mod text_calls;

use std::collections::{BTreeMap, HashSet};

use anyhow::{Context, Result, bail, ensure};
use serde_json::Value;
use uuid::Uuid;

use super::errors::{OutputLimit, ProviderError, ProviderErrorKind};
use crate::BoxFuture;

pub use dusk_protocol::model::{FinishReason, ModelEvent, ToolCall, Usage};

/// Bounds memory for a provider that never finishes; every kind of output counts.
const MAX_OUTPUT_BYTES: usize = 8 * 1024 * 1024;

/// A streamed model response.
pub trait ChatStream: Send {
    /// Returns `None` once the response has ended; an error ends the stream.
    fn next_event(&mut self) -> BoxFuture<'_, Option<ModelEvent>>;
}

/// The response assembled so far. It stays usable when the stream stops early.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct ModelOutput {
    pub text: String,
    pub reasoning: String,
    pub usage: Option<Usage>,
    // A provider index is a key, not an offset. Keep provider order for execution
    // without allocating holes for sparse indexes.
    calls: BTreeMap<u32, PendingCall>,
    finish: Option<FinishReason>,
    size: usize,
}

#[derive(Debug, PartialEq, Eq)]
struct PendingCall {
    live_index: u32,
    id: String,
    name: String,
    arguments: String,
}

impl ModelOutput {
    /// Whether the model wrote any of its answer or a tool call; reasoning alone is not.
    pub fn answered(&self) -> bool {
        !self.text.trim().is_empty() || !self.calls.is_empty()
    }

    /// A clean stop with explicit usage. A disconnected stream or hidden
    /// reasoning may still succeed on retry.
    pub(crate) fn zero_completion(&self) -> bool {
        self.finish == Some(FinishReason::Stop)
            && !self.answered()
            && self.reasoning.trim().is_empty()
            && self.usage.is_some_and(|usage| {
                usage.prompt_tokens > 0
                    && usage.completion_tokens == 0
                    && usage.reasoning_tokens == 0
            })
    }

    pub fn apply(&mut self, event: &ModelEvent) -> Result<()> {
        match event {
            ModelEvent::Reasoning(text) => self.grow(text, |output| &mut output.reasoning)?,
            ModelEvent::Text(text) => self.grow(text, |output| &mut output.text)?,
            ModelEvent::ToolCall { index, id, name } => {
                ensure!(!name.trim().is_empty(), "tool call has no name");
                self.size += id.len() + name.len();
                ensure!(self.size <= MAX_OUTPUT_BYTES, "model answer is too large");
                if let Some(call) = self.calls.get(index) {
                    // Some compatible servers repeat the name on each argument delta.
                    ensure!(
                        call.name == *name && call.id == *id,
                        "conflicting tool calls at the same index"
                    );
                    return Ok(());
                }
                self.calls.insert(
                    *index,
                    PendingCall {
                        live_index: self.calls.len() as u32,
                        id: id.clone(),
                        name: name.clone(),
                        arguments: String::new(),
                    },
                );
            }
            ModelEvent::ToolArguments { index, fragment } => {
                let call = self
                    .calls
                    .get_mut(index)
                    .context("arguments for an unknown tool call")?;
                self.size += fragment.len();
                ensure!(self.size <= MAX_OUTPUT_BYTES, "model answer is too large");
                call.arguments.push_str(fragment);
            }
            ModelEvent::Usage(usage) => self.usage = Some(*usage),
            ModelEvent::Finished(reason) => self.finish = Some(*reason),
        }
        Ok(())
    }

    /// Clients use zero to start a new set of drafts. Give them dense indexes in
    /// arrival order, and do not restart a draft on a repeated header.
    pub(crate) fn apply_live(&mut self, event: &mut ModelEvent) -> Result<bool> {
        let before = self.calls.len();
        self.apply(event)?;
        match event {
            ModelEvent::ToolCall { .. } if self.calls.len() == before => return Ok(false),
            ModelEvent::ToolCall { index, .. } | ModelEvent::ToolArguments { index, .. } => {
                *index = self.calls[index].live_index;
            }
            _ => {}
        }
        Ok(true)
    }

    /// Checks that the model finished normally and parses the tool call arguments.
    pub fn finish(&self) -> Result<Vec<ToolCall>> {
        match self.finish.context("model response has no finish reason")? {
            FinishReason::Stop | FinishReason::ToolCalls => {}
            FinishReason::Length => return Err(OutputLimit.into()),
            FinishReason::ContentFilter => bail!("model answer was blocked by the content filter"),
        }
        let mut calls = self
            .calls
            .values()
            .map(|call| {
                // An empty string is how some servers send "no arguments". Text that is not
                // JSON is kept as it came: the tool call fails, and the model is told why.
                let arguments = match call.arguments.trim() {
                    "" => Value::Object(Default::default()),
                    json => serde_json::from_str(json)
                        .unwrap_or_else(|_| Value::String(call.arguments.clone())),
                };
                Ok(ToolCall {
                    id: call.id.clone(),
                    name: call.name.clone(),
                    arguments,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        unique_ids(&mut calls, HashSet::new());
        // Some servers end a stream with nothing after a long think; asking again helps.
        // A call written at the end of the reasoning is the step's to read instead.
        if self.text.trim().is_empty()
            && calls.is_empty()
            && !text_calls::ends_in_call(&self.reasoning)
        {
            let kind = ProviderErrorKind::Interrupted;
            return Err(ProviderError::new(kind, "model returned an empty answer").into());
        }
        Ok(calls)
    }

    fn grow(&mut self, text: &str, field: impl FnOnce(&mut Self) -> &mut String) -> Result<()> {
        self.size += text.len();
        ensure!(self.size <= MAX_OUTPUT_BYTES, "model answer is too large");
        field(self).push_str(text);
        Ok(())
    }
}

/// Results are matched to calls by ID, and a turn's IDs must differ, so a call whose ID
/// is empty, repeats one before it, or is in `taken` (the IDs the turn used already)
/// gets a fresh one. Local servers send the same ID for parallel calls, or `call_0`
/// at every step. The new ID is the one the model, the records and the clients see.
pub fn unique_ids(calls: &mut [ToolCall], mut taken: HashSet<String>) {
    for call in calls {
        if call.id.trim().is_empty() || taken.contains(&call.id) {
            call.id = format!("call_{}", Uuid::now_v7().simple());
        }
        taken.insert(call.id.clone());
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn assemble(events: &[ModelEvent]) -> Result<(ModelOutput, Vec<ToolCall>)> {
        let mut output = ModelOutput::default();
        for event in events {
            output.apply(event)?;
        }
        let calls = output.finish()?;
        Ok((output, calls))
    }

    fn call(index: u32, id: &str, name: &str) -> ModelEvent {
        ModelEvent::ToolCall {
            index,
            id: id.into(),
            name: name.into(),
        }
    }

    fn arguments(index: u32, fragment: &str) -> ModelEvent {
        ModelEvent::ToolArguments {
            index,
            fragment: fragment.into(),
        }
    }

    #[test]
    fn sparse_calls_can_arrive_in_reverse_order_with_repeated_headers() {
        let (output, calls) = assemble(&[
            ModelEvent::Text("Starting".into()),
            call(u32::MAX, "b", "second"),
            arguments(u32::MAX, r#"{"b":"#),
            call(2, "a", "first"),
            arguments(2, r#"{"a":1}"#),
            call(u32::MAX, "b", "second"),
            arguments(u32::MAX, "2}"),
            ModelEvent::Finished(FinishReason::ToolCalls),
        ])
        .unwrap();
        assert_eq!(output.text, "Starting");
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[0].arguments, json!({"a":1}));
        assert_eq!(calls[1].arguments, json!({"b":2}));
    }

    #[test]
    fn live_indexes_stay_with_their_calls_and_only_one_header_starts_a_draft() {
        let mut output = ModelOutput::default();
        let mut live = vec![];
        for mut event in [
            call(7, "a", "first"),
            call(0, "b", "second"),
            call(7, "a", "first"),
            arguments(7, "{}"),
            arguments(0, "{}"),
        ] {
            if output.apply_live(&mut event).unwrap() {
                live.push(event);
            }
        }
        assert_eq!(
            live,
            [
                call(0, "a", "first"),
                call(1, "b", "second"),
                arguments(0, "{}"),
                arguments(1, "{}")
            ]
        );
        assert!(output.apply(&call(7, "other", "first")).is_err());
        assert!(output.apply(&call(7, "a", "other")).is_err());
        assert!(output.apply(&arguments(9, "{}")).is_err());
    }

    #[test]
    fn assembles_interleaved_tool_call_arguments() {
        let (_, calls) = assemble(&[
            call(0, "a", "weather"),
            arguments(0, "{\"city\":"),
            call(1, "b", "weather"),
            arguments(1, "{\"city\": \"Kazan\"}"),
            arguments(0, " \"Moscow\"}"),
            ModelEvent::Finished(FinishReason::ToolCalls),
        ])
        .unwrap();
        assert_eq!(calls[0].arguments, json!({"city": "Moscow"}));
        assert_eq!(calls[1].id, "b");
        assert_eq!(calls[1].arguments, json!({"city": "Kazan"}));
    }

    #[test]
    fn missing_and_repeated_call_ids_are_made_unique() {
        let (_, calls) = assemble(&[
            call(0, "same", "weather"),
            call(1, "same", "weather"),
            call(2, "", "weather"),
            ModelEvent::Finished(FinishReason::ToolCalls),
        ])
        .unwrap();
        assert_eq!(calls[0].id, "same");
        assert_ne!(calls[1].id, "same");
        assert!(!calls[2].id.trim().is_empty());
        assert_ne!(calls[1].id, calls[2].id);
    }

    #[test]
    fn a_fresh_id_never_meets_one_the_server_sent() {
        let (_, calls) = assemble(&[
            call(0, "call_1", "weather"),
            call(1, "call_1", "weather"),
            call(2, "call_2", "weather"),
            ModelEvent::Finished(FinishReason::ToolCalls),
        ])
        .unwrap();
        let ids: HashSet<&str> = calls.iter().map(|call| call.id.as_str()).collect();
        assert_eq!(ids.len(), 3);
    }

    #[test]
    fn ids_the_turn_used_are_replaced() {
        let mut calls = vec![
            ToolCall {
                id: "call_0".into(),
                name: "read".into(),
                arguments: json!({}),
            },
            ToolCall {
                id: "new".into(),
                name: "read".into(),
                arguments: json!({}),
            },
        ];
        unique_ids(&mut calls, HashSet::from(["call_0".to_owned()]));
        assert_ne!(calls[0].id, "call_0");
        assert_eq!(calls[1].id, "new");
    }

    #[test]
    fn arguments_that_are_not_json_stay_as_written() {
        let (_, calls) = assemble(&[
            call(0, "a", "read_file"),
            arguments(0, "{\"path\": \"cut"),
            ModelEvent::Finished(FinishReason::ToolCalls),
        ])
        .unwrap();
        assert_eq!(calls[0].arguments, json!("{\"path\": \"cut"));
    }

    #[test]
    fn reasoning_alone_is_empty_unless_it_ends_in_a_call() {
        let done = ModelEvent::Finished(FinishReason::Stop);
        let thought = ModelEvent::Reasoning("Let me think.".into());
        assert!(assemble(&[thought, done.clone()]).is_err());
        let call = ModelEvent::Reasoning("Search.\n<tool_call><function=x></tool_call>".into());
        assert_eq!(assemble(&[call, done]).unwrap().1, []);
    }

    #[test]
    fn rejects_oversized_output() {
        let mut output = ModelOutput::default();
        let half = "a".repeat(MAX_OUTPUT_BYTES / 2 + 1);
        output.apply(&ModelEvent::Reasoning(half.clone())).unwrap();
        assert!(output.apply(&ModelEvent::Text(half)).is_err());
    }
}
