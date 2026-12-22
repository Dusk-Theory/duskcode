//! A disposable view for the summarizer only. Leave the database, cached tool
//! stubs, normal model requests and the retained tail alone.
use std::collections::{HashMap, HashSet};

use anyhow::Result;

use crate::{
    agent::conversation::Conversation,
    agent::repeats::is_test_run,
    state::{Ended, MessageRole, State, calls_of},
    tools::console::known_safe::parallel_read,
};

pub(super) async fn reduce(
    state: &State,
    thread: &str,
    conversation: &mut Conversation,
    through: u64,
) -> Result<()> {
    let Some(first) = conversation
        .messages
        .iter()
        .find(|m| m.sequence <= through && m.role == MessageRole::Tool)
        .map(|m| m.sequence)
    else {
        return Ok(());
    };
    let ends = state.call_ends(thread, first).await?;
    let calls = calls_of(&conversation.messages);
    let mut omit = HashSet::new();
    let mut removed = HashMap::<u64, HashSet<String>>::new();
    let mut excerpts = HashMap::new();
    for result in conversation
        .messages
        .iter()
        .filter(|m| m.sequence <= through && m.role == MessageRole::Tool)
    {
        let Some(&(step, call)) = calls.get(result.message_id.as_str()) else {
            continue;
        };
        let Some(end) = ends.get(&result.message_id) else {
            continue;
        };
        let command = call.arguments["command"].as_str().unwrap_or_default();
        let shell = call.name == "run_command"
            && call.arguments.get("background").is_none_or(|v| v == false);
        let ok = end.ended == Ended::Succeeded && end.exit_code.is_none_or(|n| n == 0);
        let read = matches!(call.name.as_str(), "read_file" | "search_files")
            || (shell && parallel_read(command));
        // Large successful source inspections are reproducible. Remove both
        // halves of the exchange, including when a batch mixes reads and writes.
        if ok && read && result.content.len() > 1024 && result.artifacts.is_empty() {
            omit.insert(result.sequence);
            removed
                .entry(step.sequence)
                .or_default()
                .insert(call.id.clone());
            continue;
        }
        if !shell || conversation.stubs.contains_key(&result.message_id) {
            continue;
        }
        // Preserve the actual outcome. The last part of a test log often has
        // the totals, while the first error may only appear near the beginning.
        let limit = if !ok {
            1600
        } else if is_test_run(call) {
            400
        } else {
            1200
        };
        let content = conversation
            .shaped
            .get(&result.message_id)
            .map_or(result.content.as_str(), |s| s.text.as_str());
        if let Some(text) = excerpt(content, limit, result.sequence, ok) {
            excerpts.insert(result.sequence, text);
        }
    }
    conversation.messages.retain_mut(|m| {
        if let Some(ids) = removed.get(&m.sequence) {
            m.tool_calls.retain(|call| !ids.contains(&call.id));
            return !m.tool_calls.is_empty() || !m.content.trim().is_empty();
        }
        if let Some(text) = excerpts.remove(&m.sequence) {
            conversation.shaped.remove(&m.message_id);
            m.content = text;
        }
        !omit.contains(&m.sequence)
    });
    Ok(())
}

fn excerpt(content: &str, limit: usize, sequence: u64, ok: bool) -> Option<String> {
    let head = content.char_indices().nth(limit / 3)?.0;
    let tail = content.char_indices().rev().nth(limit - limit / 3)?.0;
    if tail <= head + 100 {
        return None;
    }
    let mut diagnostic = String::new();
    if !ok {
        // The build error may be buried between progress and a long backtrace.
        for line in content[head..tail].lines() {
            let lower = line
                .chars()
                .take(240)
                .collect::<String>()
                .to_ascii_lowercase();
            if [
                "error",
                "failed",
                "panic",
                "exception",
                "denied",
                "not found",
            ]
            .iter()
            .any(|key| lower.contains(key))
            {
                diagnostic.extend(line.chars().take(240));
                diagnostic.push('\n');
                break;
            }
        }
    }
    let status = if ok { "succeeded" } else { "did not succeed" };
    Some(format!(
        "{}\n[… result {sequence} {status}, output shortened …]\n{diagnostic}{}",
        &content[..head],
        &content[tail..]
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_an_error_buried_in_a_long_unicode_log() {
        let log = format!(
            "{}\nsrc/lib.rs:54 error[E0308]\n{}\nexit 101",
            "шаг…".repeat(900),
            "尾".repeat(2000)
        );
        let short = excerpt(&log, 1600, 9, false).unwrap();
        assert!(short.contains("src/lib.rs:54 error[E0308]"));
        assert!(short.ends_with("exit 101"));
        assert!(short.chars().count() < 2000);
        assert!(excerpt("short log", 400, 10, true).is_none());
    }
}
