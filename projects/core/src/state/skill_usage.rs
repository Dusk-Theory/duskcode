//! Skill activity from retained tool provenance. Never infer task quality from turn status.
use super::State;
use anyhow::Result;
use dusk_protocol::system::SkillUsage;
use sqlx::Row;
use std::collections::{BTreeMap, HashSet};

pub(crate) fn is_skill_check(command: &str) -> bool {
    let mut words = command.split_whitespace().peekable();
    let program = words.next().unwrap_or("").rsplit('/').next().unwrap_or("");
    if program == "cargo" && words.peek().is_some_and(|s| s.starts_with('+')) {
        words.next();
    }
    if matches!(program, "npm" | "pnpm" | "yarn" | "bun") && words.peek() == Some(&"run") {
        words.next();
    }
    let check = match program {
        "pytest" | "tsc" | "vitest" | "jest" | "ruff" | "eslint" => true,
        "cargo" | "go" | "npm" | "pnpm" | "yarn" | "bun" | "make" | "deno" => matches!(
            words.next(),
            Some("test" | "check" | "lint" | "clippy" | "build")
        ),
        "python" | "python3" => {
            while matches!(words.peek(), Some(&"-B" | &"-u" | &"-I" | &"-q")) {
                words.next();
            }
            words.next() == Some("-m") && matches!(words.next(), Some("pytest" | "unittest"))
        }
        _ => false,
    };
    check
        && !command.split_whitespace().any(|arg| {
            matches!(
                arg,
                "--help"
                    | "-h"
                    | "--version"
                    | "--list"
                    | "--collect-only"
                    | "--dry-run"
                    | "--no-run"
                    | "--collectonly"
                    | "--list-only"
                    | "--dryRun"
            )
        })
        && !command.contains([';', '|', '&', '\n', '`', '$'])
}

impl State {
    // Successful calls only. A compacted turn may no longer be present in Conversation.
    pub(crate) async fn previous_skills(&self, thread: &str, before: u64) -> Result<Vec<String>> {
        Ok(sqlx::query_scalar(
            "SELECT json_extract(e.arguments_json,'$.name') AS skill
             FROM tool_executions e WHERE e.turn_id=(
               SELECT turn_id FROM turns WHERE thread_id=? AND last_sequence < ?
               ORDER BY last_sequence DESC, started_at DESC LIMIT 1)
             AND e.tool_name='load_skill' AND e.outcome='succeeded'
             AND json_type(e.arguments_json,'$.name')='text'
             GROUP BY skill ORDER BY MAX(e.rowid) DESC",
        )
        .bind(thread)
        .bind(i64::try_from(before)?)
        .fetch_all(&self.pool)
        .await?)
    }

    pub(super) async fn skill_usage(&self, since: i64) -> Result<Vec<SkillUsage>> {
        use futures::TryStreamExt;
        // A command dispatched in the same assistant message as a load cannot
        // have used its result. Compare the command's sequence to the first result.
        let mut rows = sqlx::query(
            "WITH RECURSIVE tree(id,chat) AS (
               SELECT id,id FROM threads WHERE parent_thread_id IS NULL UNION ALL
               SELECT t.id,tree.chat FROM threads t JOIN tree ON t.parent_thread_id=tree.id
             ), loads AS (
               SELECT json_extract(e.arguments_json,'$.name') AS skill,e.turn_id,tree.chat,
                 SUM(e.outcome='succeeded') AS n,SUM(e.outcome='failed') AS errors,
                 MIN(CASE WHEN e.outcome='succeeded' THEN m.sequence END) AS first_seq,
                 MAX(m.created_at) AS last_ms
               FROM tool_executions e JOIN messages m ON m.message_id=e.result_message_id
               JOIN tree ON tree.id=e.thread_id
               WHERE e.tool_name='load_skill' AND e.outcome IN ('succeeded','failed')
                 AND m.created_at>=? AND json_type(e.arguments_json,'$.name')='text'
               GROUP BY skill,e.turn_id,tree.chat
             )
             SELECT l.*,c.exit_code,substr(json_extract(c.arguments_json,'$.command'),1,4097) AS cmd
             FROM loads l LEFT JOIN tool_executions c
               ON c.turn_id=l.turn_id AND c.tool_name='run_command' AND c.exit_code IS NOT NULL
               AND c.outcome IN ('succeeded','failed')
               AND json_type(c.arguments_json,'$.command')='text'
               AND (SELECT sequence FROM messages WHERE message_id=c.call_message_id)>l.first_seq
             ORDER BY l.skill,l.turn_id,c.rowid",
        )
        .bind(since)
        .fetch(&self.pool);
        let mut totals = BTreeMap::<String, SkillUsage>::new();
        let mut chats = HashSet::new();
        let mut last = None;
        let mut failed = HashSet::new();
        let mut passed = false;
        let mut recovered = false;
        while let Some(row) = rows.try_next().await? {
            let name: String = row.try_get("skill")?;
            if name.trim().is_empty() || name.len() > 512 || name.chars().any(char::is_control) {
                continue;
            }
            let turn: String = row.try_get("turn_id")?;
            let entry = totals.entry(name.clone()).or_default();
            if last.as_ref() != Some(&turn) || entry.name.is_empty() {
                last = Some(turn);
                passed = false;
                recovered = false;
                failed.clear();
                entry.name = name.clone();
                let n = u64::try_from(row.try_get::<i64, _>("n")?)?;
                entry.loads += n;
                entry.turns += u64::from(n > 0);
                entry.load_errors += u64::try_from(row.try_get::<i64, _>("errors")?)?;
                entry.last_ms = entry.last_ms.max(row.try_get("last_ms")?);
                if n > 0 && chats.insert((name, row.try_get::<String, _>("chat")?)) {
                    entry.chats += 1;
                }
            }
            if let Some(cmd) = row.try_get::<Option<String>, _>("cmd")?
                && cmd.len() <= 4096
                && is_skill_check(&cmd)
            {
                if row.try_get::<i64, _>("exit_code")? == 0 {
                    if !passed {
                        entry.passed += 1;
                        passed = true;
                    }
                    if !recovered && failed.contains(cmd.trim()) {
                        entry.recovered += 1;
                        recovered = true;
                    }
                } else {
                    if failed.is_empty() {
                        entry.failed += 1;
                    }
                    failed.insert(cmd.trim().to_owned());
                }
            }
        }
        // Count events at their own timestamps, even after the diff expires.
        for row in sqlx::query(
            "SELECT skill, SUM(action='created') AS created, SUM(action='updated') AS edits,
                    SUM(action='deleted') AS deleted, SUM(action='undone') AS undos,
                    MAX(at_ms) AS latest FROM skill_activity WHERE at_ms>=? GROUP BY skill",
        )
        .bind(since)
        .fetch_all(&self.pool)
        .await?
        {
            let name: String = row.try_get("skill")?;
            let entry = totals.entry(name.clone()).or_default();
            entry.name = name;
            entry.created = u64::try_from(row.try_get::<i64, _>("created")?)?;
            entry.edits = u64::try_from(row.try_get::<i64, _>("edits")?)?;
            entry.deleted = u64::try_from(row.try_get::<i64, _>("deleted")?)?;
            entry.undos = u64::try_from(row.try_get::<i64, _>("undos")?)?;
            entry.last_ms = entry.last_ms.max(row.try_get("latest")?);
        }
        Ok(totals.into_values().collect())
    }
}

#[cfg(test)]
mod tests {
    use crate::{providers::ToolCall, state::TurnAnswer};
    use serde_json::json;

    #[tokio::test]
    async fn dedup_and_recovery_only_after_a_real_load() {
        let state = crate::testing::temp_state("skill_stats").await;
        state.create_thread("chat", "test").await.unwrap();
        state.add_user_message("chat", "u", "go").await.unwrap();
        let turn = state.start_turn("chat").await.unwrap().unwrap();
        let id = &turn.turn_id;
        for (i, (cmd, ok)) in [
            ("pytest", false),
            ("load", false),
            ("load", true),
            ("load", true),
            ("pytest", true),
            ("cargo test", false),
            ("cargo test", true),
            ("pytest || true", false),
        ]
        .into_iter()
        .enumerate()
        {
            let (name, arguments) = if cmd == "load" {
                ("load_skill", json!({"name":"build"}))
            } else {
                ("run_command", json!({"command":cmd}))
            };
            let call = ToolCall {
                id: i.to_string(),
                name: name.into(),
                arguments,
            };
            state
                .record_tool_calls(
                    id,
                    TurnAnswer {
                        content: String::new(),
                        reasoning: None,
                    },
                    vec![call],
                )
                .await
                .unwrap();
            state
                .record_tool_result_with_outcome(
                    id,
                    &i.to_string(),
                    "result".into(),
                    vec![],
                    if ok { "succeeded" } else { "failed" },
                    Some(i32::from(!ok)),
                )
                .await
                .unwrap();
            if i == 4 {
                assert_eq!(state.skill_usage(0).await.unwrap()[0].recovered, 0);
            }
        }
        let s = state.model_usage(0).await.unwrap().skills.remove(0);
        assert_eq!((s.loads, s.turns, s.chats, s.load_errors), (2, 1, 1, 1));
        assert_eq!((s.passed, s.failed, s.recovered), (1, 1, 1));
        assert!(state.skill_usage(s.last_ms + 1).await.unwrap().is_empty());
        assert_eq!(state.previous_skills("chat", 99).await.unwrap(), ["build"]);
    }
}
