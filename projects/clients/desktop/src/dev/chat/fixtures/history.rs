//! Build long chats, skill changes, pinned messages and plans.

use super::*;

/// `fake=chat-long-N`: N turns of a working session, each a question, a thought, five steps
/// with long outputs and an answer with code and a table, to scroll and time with `frames=`.
pub(super) fn long(ws: &mut Workspace, turns: usize, cx: &mut Context<Workspace>) {
    let output: String = (0..120)
        .map(|line| format!("test cache::case_{line} ... ok\n"))
        .collect();
    let code: String = (0..40)
        .map(|line| {
            format!("    let value_{line} = cache.get(\"key-{line}\").unwrap_or_default();\n")
        })
        .collect();
    let mut chat = Transcript::default();
    let mut boundaries = vec![0];
    for turn in 0..turns {
        let mut items = vec![
            Item::User {
                text: format!("Turn {turn}: make the cache expire entries after `ttl`."),
                sequence: Some(turn as u64 + 1),
                answered: Vec::new(),
            },
            Item::Assistant {
                text: String::new(),
                reasoning: format!("Turn {turn}: a deadline per entry is the smallest change."),
            },
        ];
        for (step, name) in [
            "read_file",
            "search_files",
            "edit_file",
            "run_command",
            "run_command",
        ]
        .into_iter()
        .enumerate()
        {
            items.push(Item::Tool(Tool {
                call_id: format!("t{turn}-{step}"),
                name: name.into(),
                detail: format!("src/cache/part_{turn}_{step}.rs"),
                description: None,
                arguments: "{}".into(),
                output: output.clone(),
                state: ToolState::Done,
            }));
        }
        let text = match turn % 3 {
            0 => ANSWER.to_owned(),
            1 => SECOND.to_owned(),
            _ => format!(
                "Turn {turn} reads every key once:\n\n```rust\nfn warm(cache: &mut Cache) {{\n{code}}}\n```\n\nAll 120 tests pass."
            ),
        };
        items.push(Item::Assistant {
            text,
            reasoning: String::new(),
        });
        chat.extend(items, 0);
        boundaries.push(chat.items.len());
    }
    let now = now_ms();
    chat.boundary_times = (0..boundaries.len())
        .map(|at| now - 60_000 * (boundaries.len() - at) as i64)
        .collect();
    chat.boundary_spend = vec![Some((48_200, 212_000)); boundaries.len()];
    chat.activity_boundaries = boundaries;
    // A home without a provider would show the welcome over the chat.
    ws.welcome.page = None;
    let thread_id = ws.shown.clone().unwrap_or_else(|| "shot".to_owned());
    ws.chats.insert(thread_id.clone(), chat);
    ws.shown = Some(thread_id);
    ws.center = Center::Chat;
    cx.notify();
}

/// `fake=chat-skill`: one turn whose step changed a skill, the row open on its diff, and a
/// second change already undone.
pub(super) fn skill(ws: &mut Workspace, cx: &mut Context<Workspace>) {
    use crate::pages::chat::messages::{ACTIVITY, SkillRow};
    use dusk_protocol::catalog::{DiffKind, DiffLine, SkillChange, SkillDiff, SkillSaveAction};
    let step = |id: &str| {
        Item::Tool(Tool {
            call_id: id.into(),
            name: "skill_evolve".into(),
            detail: "release".into(),
            description: None,
            arguments: "{}".into(),
            output: String::new(),
            state: ToolState::Done,
        })
    };
    let mut chat = Transcript::default();
    chat.extend(
        vec![
            Item::User {
                text: "Cut the release.".into(),
                sequence: Some(1),
                answered: Vec::new(),
            },
            step("s1"),
            step("s2"),
            Item::Assistant {
                text: "Released 1.4.0.".into(),
                reasoning: String::new(),
            },
        ],
        0,
    );
    chat.activity_boundaries = vec![0, 4];
    chat.boundary_times = vec![now_ms() - 90_000, now_ms()];
    chat.boundary_spend = vec![None, None];
    let change = |id: i64, call: &str, action, reason: &str, undone: bool| SkillChange {
        id,
        skill: "release".into(),
        call_id: call.into(),
        action,
        reason: reason.into(),
        changed_at_ms: now_ms(),
        undone,
        can_undo: !undone,
    };
    let line = |kind, text: &str| DiffLine {
        kind,
        text: text.into(),
    };
    let first_change = change(
        1,
        "s1",
        SkillSaveAction::Updated,
        "tag after the changelog is committed, not before",
        false,
    );
    let first = SkillRow {
        diff: Some(SkillDiff {
            change: first_change.clone(),
            lines: vec![
                line(DiffKind::Same, "## Release"),
                line(DiffKind::Same, ""),
                line(DiffKind::Removed, "1. Tag the commit."),
                line(DiffKind::Removed, "2. Update CHANGELOG.md."),
                line(DiffKind::Added, "1. Update CHANGELOG.md and commit it."),
                line(DiffKind::Added, "2. Tag that commit."),
                line(DiffKind::Same, "3. Push the tag."),
            ],
            cut: false,
        }),
        ..SkillRow::default()
    };
    let second = change(
        2,
        "s2",
        SkillSaveAction::Updated,
        "run the dry run first",
        true,
    );
    chat.skills_loaded(vec![first_change, second]);
    chat.skill_rows.insert(1, first);
    let thread_id = ws.shown.clone().unwrap_or_else(|| "shot".to_owned());
    ws.unfolded.insert((thread_id.clone(), 1 | ACTIVITY));
    ws.unfolded.insert((
        thread_id.clone(),
        (1usize & ((1 << 43) - 1)) | crate::pages::chat::messages::SKILL,
    ));
    ws.chats.insert(thread_id.clone(), chat);
    ws.shown = Some(thread_id);
    ws.center = Center::Chat;
    cx.notify();
}

pub(super) fn pins(now: i64) -> Vec<Pin> {
    let pin = |id: &str, sequence: u64, role: &str, excerpt: &str, compacted: bool| {
        serde_json::from_value::<Pin>(serde_json::json!({
            "message_id": id, "sequence": sequence, "role": role, "excerpt": excerpt,
            "pinned_at": now - 60_000, "compacted": compacted,
        }))
        .expect("a made-up pin is within caps")
    };
    vec![
        pin(
            "m1",
            1,
            "User",
            "Add expiry to the cache: an entry should be gone after ttl, and get() must never return a stale value.",
            true,
        ),
        pin(
            "m2",
            2,
            "Assistant",
            "Entries now expire. The change is in three places",
            false,
        ),
        pin(
            "m4",
            4,
            "Assistant",
            "Yes: ttl is read once, when the cache is built.",
            false,
        ),
    ]
}

pub(super) fn tasks(now: i64) -> Vec<Task> {
    let task = |n: u32, text: &str, status: &str, owner: Option<&str>, confirm: bool| {
        let mut json = serde_json::json!({
            "task_id": format!("t{n}"), "description": text, "done": status == "done",
            "created_at": now - 500_000, "updated_at": now - 60_000, "items": [],
            "status": status, "phase": "expiry",
        });
        if let Some(name) = owner {
            json["owner"] =
                serde_json::json!({ "thread_id": format!("0000000{n}-fake"), "name": name });
        }
        if confirm {
            json["gate"] = serde_json::json!({ "kind": "user_confirmation" });
        }
        // The task in work has items, so the Todo's card shows its line of them.
        if status == "running" {
            let item = |id: u32, text: &str, done: bool, started: bool| {
                serde_json::json!({
                    "item_id": format!("i{id}"), "description": text, "done": done,
                    "created_at": now - 400_000, "updated_at": now - 60_000,
                    "started_at": started.then_some(now - 300_000),
                    "finished_at": done.then_some(now - 200_000),
                })
            };
            json["items"] = serde_json::json!([
                item(1, "Put the sweep behind a lock", true, true),
                item(2, "Read ttl through the lock in get()", false, true),
                item(3, "Test a change while a sweep runs", false, false),
            ]);
        }
        serde_json::from_value::<Task>(json).expect("a made-up task reads back")
    };
    vec![
        task(1, "Give Entry a deadline", "done", Some("Ember-79"), false),
        task(
            2,
            "Remove expired entries in get()",
            "done",
            Some("Ember-79"),
            false,
        ),
        task(
            3,
            "Property test for expiry",
            "done",
            Some("Fable-3a"),
            false,
        ),
        task(
            4,
            "Sweep entries nobody reads",
            "review",
            Some("Ember-79"),
            true,
        ),
        task(
            5,
            "Make ttl changeable while the cache runs, behind a lock around the sweep",
            "running",
            Some("Fable-3a"),
            false,
        ),
        task(
            6,
            "Document the expiry in the README",
            "blocked",
            None,
            false,
        ),
        task(7, "Benchmark get() with a full map", "open", None, false),
        task(8, "Release notes", "open", None, false),
    ]
}
