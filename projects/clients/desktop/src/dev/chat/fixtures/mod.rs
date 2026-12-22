//! `fake=chat`: a long chat with everything a transcript draws (folded turns, steps of
//! each state, markdown with code and a table, a picture, a notice, an error), tasks for
//! the plan strip and the Todo, pins and a context reading. `fake=chat-open` unfolds the
//! first turn and one of its steps. Made-up data only.

use dusk_protocol::{
    system::now_ms,
    thread::{Pin, PlanCounts, Task, Tool, ToolState},
};
use gpui_kit::*;

use crate::{
    pages::chat::{
        messages::STEP,
        transcript::{Item, Transcript},
    },
    workspace::{Center, Workspace},
};

const ANSWER: &str = "Entries now expire. The change is in three places:\n\n\
```bash\ncargo test -p cache --all-features -- --nocapture expiry::sweep_removes_entries_nobody_reads --test-threads=1 && cargo clippy -p cache --all-targets\n```\n\n\
## What changed\n\n\
1. `Entry` carries a `deadline`, set from the cache's `ttl` when the value is stored.\n\
2. `get()` compares the deadline with the clock and removes an entry that is past it.\n\
3. A sweep runs every 30 s for entries nobody reads.\n\n\
```rust\npub fn get(&mut self, key: &str) -> Option<&str> {\n    let expired = self.entries.get(key)?.deadline <= Instant::now();\n    if expired {\n        self.entries.remove(key);\n        return None;\n    }\n    self.entries.get(key).map(|entry| entry.value.as_str())\n}\n```\n\n\
| Check | Result | Time |\n|---|---|---|\n| unit tests | 14 passed | 0.8 s |\n| clippy | clean | 3.1 s |\n| expiry property test | 256 cases | 1.4 s |\n\n\
The sweep is **off** in tests, so they stay deterministic; see the [Instant docs](https://doc.rust-lang.org/std/time/struct.Instant.html) for why the clock is monotonic.";

const SECOND: &str = "Yes: `ttl` is read once, when the cache is built. A cache that is \
already running keeps its old value until it is rebuilt.\n\n\
- Changing it live needs a lock around the sweep.\n\
\x20 - The sweep takes it for the whole pass.\n\
\x20   - A read waits at most one pass.\n\
\x20 - `get()` takes it for one entry.\n\
- Entries stored earlier keep the deadline they were given.\n\n\
1. Build the cache with the new `ttl`.\n\
2. Move the entries over.\n\
\x20  1. Live ones first.\n\
\x20  2. Then the rest.\n\
10. Drop the old cache.\n\n\
> A shorter `ttl` never shortens the life of what is already stored.";

/// `fake=mcp`: five servers, one of each state, in the place of the config's.
pub fn mcp(ws: &mut Workspace, cx: &mut Context<Workspace>) {
    use dusk_protocol::config::{McpInfo, McpState};
    let server = |name: &str, target: &str, remote: bool, state: McpState| McpInfo {
        name: name.into(),
        target: target.into(),
        remote,
        state,
        tools: Vec::new(),
        icon: None,
        added_from: None,
    };
    let ready = |tools: &[&str]| McpState::Ready(tools.iter().map(|tool| (*tool).into()).collect());
    if let Some(settings) = ws.settings.as_mut() {
        settings.mcp = vec![
            server(
                "github",
                "https://mcp.example.com/github",
                true,
                ready(&["a", "b", "c"]),
            ),
            server(
                "postgres",
                "npx -y @example/postgres-mcp --read-only",
                false,
                ready(&["query"]),
            ),
            server(
                "browser",
                "npx -y @example/browser-mcp",
                false,
                McpState::Starting,
            ),
            server(
                "sentry",
                "https://mcp.example.com/sentry",
                true,
                McpState::Off,
            ),
            server(
                "figma",
                "",
                true,
                McpState::Failed("the server answered 401: sign in again".into()),
            ),
        ];
    }
    cx.notify();
}

pub fn fake(ws: &mut Workspace, value: &str, cx: &mut Context<Workspace>) {
    if value == "chat-skill" {
        return skill(ws, cx);
    }
    if let Some(turns) = value.strip_prefix("chat-long-") {
        return long(ws, turns.parse().unwrap_or(150), cx);
    }
    let tool = |id: &str, name: &str, detail: &str, state: ToolState| {
        // Some steps say what they do in the model's words, as a live call does.
        let description = match id {
            "a1" => Some("Read how the cache stores its entries"),
            "a4" => Some("Run the cache tests after adding the deadline"),
            "a6" => Some("Run the cache tests again"),
            _ => None,
        };
        Item::Tool(Tool {
            call_id: id.into(),
            name: name.into(),
            detail: detail.into(),
            description: description.map(str::to_owned),
            arguments: if name == "run_command" {
                serde_json::json!({"command": detail})
            } else {
                serde_json::json!({"path": detail})
            }
            .to_string(),
            output: "running 14 tests\ntest ttl::expires_after_deadline ... ok\n\
                     test ttl::keeps_live_entries ... ok\ntest result: ok. 14 passed; 0 failed"
                .into(),
            state,
        })
    };
    let said = |text: &str, reasoning: &str| Item::Assistant {
        text: text.into(),
        reasoning: reasoning.into(),
    };
    let mut chat = Transcript::default();
    chat.extend(
        vec![
            Item::User {
                text: "Add expiry to the cache: an entry should be gone after `ttl`, and `get()` \
                   must never return a stale value."
                    .into(),
                sequence: Some(1),
                answered: Vec::new(),
            },
            said(
                "",
                "The cache keeps values in a map; a deadline per entry is the smallest change.",
            ),
            tool("a1", "read_file", "src/lib.rs", ToolState::Done),
            tool("a2", "search_files", "ttl", ToolState::Done),
            tool("a3", "edit_file", "src/lib.rs", ToolState::Done),
            said(
                "The deadline is in [the cache](src/lib.rs); now the tests.",
                "",
            ),
            tool(
                "a4",
                "run_command",
                "cargo test -p cache",
                ToolState::Failed,
            ),
            tool("a5", "edit_file", "src/lib.rs", ToolState::Done),
            tool("a6", "run_command", "cargo test -p cache", ToolState::Done),
            // A picture the agent showed on the way travels with its answer.
            Item::Image {
                card: dusk_protocol::tools::Card {
                    id: "0000-c4a7".into(),
                    title: Some("Test run".into()),
                    description: Some("14 passed after the deadline.".into()),
                    ..Default::default()
                },
                call_id: Some("a7".into()),
                aside: false,
            },
            said(ANSWER, ""),
            Item::User {
                text: "Can `ttl` be changed while the cache runs?".into(),
                sequence: Some(2),
                answered: Vec::new(),
            },
            tool("b1", "read_file", "src/config.rs", ToolState::Done),
            said(SECOND, ""),
            Item::Image {
                card: dusk_protocol::tools::Card {
                    id: "0000-face".into(),
                    title: Some("Entry lifetime".into()),
                    description: Some(
                        "Stored at t0, readable until `t0 + ttl`, swept after.".into(),
                    ),
                    ..Default::default()
                },
                call_id: None,
                aside: false,
            },
            Item::Notice("The context was compacted: 41.2k tokens summed up into 3.8k.".into()),
            Item::Error(
                "The provider closed the stream: 529 overloaded. Send again to go on.".into(),
            ),
        ],
        0,
    );
    let now = now_ms();
    chat.activity_boundaries = vec![0, 11, chat.items.len()];
    chat.boundary_times = vec![now - 600_000, now - 466_000, now - 430_000];
    chat.boundary_spend = vec![None, Some((48_200, 212_000)), Some((6_100, 31_000))];
    chat.tokens = Some((58_400, 128_000));
    chat.cost = Some("$0.24".into());
    for (at, id) in [(0, "m1"), (10, "m2"), (11, "m3"), (13, "m4")] {
        chat.set_message_id(at, id.into());
    }
    chat.pins = pins(now);
    chat.tasks = tasks(now);
    // The picture card reads its file from the pictures folder of the throwaway profile.
    for card in ["0000-face", "0000-c4a7"] {
        let folder = ws.status.artifacts_dir.join(card);
        if std::fs::create_dir_all(&folder).is_ok() {
            let _ = std::fs::write(folder.join("image"), crate::dev::screenshot::demo_png());
        }
    }
    // What the two edits of the first turn changed, as the ledger would answer.
    let edited = |id: &str, diff: &str| dusk_protocol::project::FileChange {
        change_id: id.into(),
        thread_id: "shot".into(),
        turn_id: None,
        turn: Some(1),
        call_id: Some(id.into()),
        path: "src/lib.rs".into(),
        kind: dusk_protocol::project::EditKind::Modified,
        size_before: Some(1840),
        size_after: Some(2012),
        hash_after: None,
        diff: Some(diff.into()),
        diff_cut: false,
        at: 0,
    };
    chat.file_changes = vec![
        edited(
            "a5",
            "@@ -31,7 +31,7 @@\n     pub fn get(&self, key: &K) -> Option<&V> {\n         let \
             entry = self.map.get(key)?;\n-        if entry.deadline < Instant::now() {\n+        \
             if entry.deadline <= Instant::now() {\n             return None;\n         }\n         \
             Some(&entry.value)\n",
        ),
        edited(
            "a3",
            "@@ -8,6 +8,7 @@\n pub struct Cache<K, V> {\n     map: HashMap<K, Entry<V>>,\n+    \
             ttl: Duration,\n }\n \n struct Entry<V> {\n@@ -28,5 +29,9 @@\n     pub fn \
             get(&self, key: &K) -> Option<&V> {\n-        self.map.get(key).map(|entry| \
             &entry.value)\n+        let entry = self.map.get(key)?;\n+        if entry.deadline \
             < Instant::now() {\n+            return None;\n+        }\n+        \
             Some(&entry.value)\n     }\n }\n",
        ),
    ];
    let thread_id = ws.shown.clone().unwrap_or_else(|| "shot".to_owned());
    if value == "chat-open" {
        use crate::pages::chat::messages::TURN;
        ws.unfolded.insert((thread_id.clone(), 1 | TURN));
        ws.unfolded.insert((thread_id.clone(), 6 | STEP));
    }
    ws.dock.counts = Some((
        thread_id.clone(),
        PlanCounts {
            open: 2,
            claimed: 0,
            running: 1,
            blocked: 1,
            review: 1,
            done: 3,
            failed: 0,
        },
    ));
    ws.chats.insert(thread_id.clone(), chat);
    ws.shown = Some(thread_id);
    ws.center = Center::Chat;
    cx.notify();
}

/// `fake=queued`: two messages written while the shown chat works, and one the core holds
/// while it compacts the context.
pub fn queued(ws: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
    use crate::pages::chat::composer::Draft;
    let Some(shown) = ws.shown.clone() else {
        return;
    };
    for text in [
        "Also cover the empty list in the test",
        "Then rename the helper to load_all",
    ] {
        let draft = Draft {
            text: text.into(),
            ..Draft::default()
        };
        ws.queue(shown.clone(), draft, window, cx);
    }
    ws.held_by_core(shown, "Keep the cached config here".into(), window, cx);
}

mod activity;
mod history;
mod scenarios;
use activity::activity;
use history::*;
pub use scenarios::state;
