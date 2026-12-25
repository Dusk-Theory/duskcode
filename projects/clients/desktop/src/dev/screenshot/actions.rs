//! Dispatch scripted steps to the matching view or fixture.

use super::*;

pub(super) fn act(
    ws: &mut Workspace,
    window: &mut Window,
    name: &str,
    value: &str,
    cx: &mut Context<Workspace>,
) {
    match name {
        "error" => {
            if value.is_empty() {
                ws.notice = None;
            } else {
                ws.fail(anyhow::anyhow!("{}", value.replace("\\n", "\n")), cx);
            }
        }
        "error-details" => {
            ws.expanded_error = Some("workspace".into());
        }
        "expect-draft" => assert_eq!(ws.composer.read(cx).value().to_string(), value),
        "fake" if value == "usage" => usage::table(ws, cx),
        "project" => {
            let id = value
                .parse::<usize>()
                .ok()
                .and_then(|n| ws.projects.get(n))
                .map(|project| project.id.clone());
            ws.select_project(id.as_deref(), cx);
        }
        "thread" => {
            let id = value
                .parse::<usize>()
                .ok()
                .and_then(|n| ws.threads.get(n))
                .map(|thread| thread.id.clone());
            if let Some(id) = id {
                ws.open_chat(&id, cx);
            }
        }
        "center" => {
            ws.center = match value {
                "review" => Center::Review,
                "settings" => Center::Settings,
                "customize" | "connectors" => Center::Customize,
                "artifacts" => Center::Artifacts,
                "schedules" => Center::Schedules,
                "archive" => Center::Archive,
                "overview" => {
                    ws.overview.back = Some(Center::Chat);
                    Center::Overview
                }
                "team" => {
                    ws.team_page.back = Some(Center::Chat);
                    Center::Team
                }
                _ => Center::Chat,
            };
            if ws.center == Center::Schedules {
                ws.load_schedules(cx);
            }
            cx.notify();
        }
        "review" => ws.open_review(cx),
        "quiet" => ws.quiet = true,
        // The window's size, as a drag of its edge would set it.
        "size" => match value.split_once('x').map(|(w, h)| (w.parse(), h.parse())) {
            Some((Ok(width), Ok(height))) => window.resize(size(px(width), px(height))),
            _ => eprintln!("size=WIDTHxHEIGHT: {value}"),
        },
        // A turn of the shown chat that began `value` minutes ago and goes on.
        "working" => {
            let minutes: i64 = value.parse().unwrap_or(7);
            if let Some(chat) = ws.shown.clone().and_then(|id| ws.chats.get_mut(&id)) {
                chat.working = true;
                let end = chat.items.len();
                chat.activity_boundaries.push(end);
                chat.boundary_times
                    .push(dusk_protocol::system::now_ms() - minutes * 60_000);
                chat.boundary_spend.push(None);
            }
        }
        "detail" => {
            use crate::modal::detail::Detail;
            let first = |names: Vec<String>| names.into_iter().next();
            let detail = ws.settings.as_ref().and_then(|settings| match value {
                "skill" => first(settings.skills.iter().map(|s| s.name.clone()).collect())
                    .map(|name| Detail::Skill { name, file: None }),
                _ => first(settings.mcp.iter().map(|m| m.name.clone()).collect()).map(Detail::Mcp),
            });
            if let Some(detail) = detail {
                ws.open_detail(detail, cx);
            }
        }
        "settings" => dialogs::settings(ws, value, cx),
        // Types into the settings search, as a person would.
        "find" => {
            let query = value.to_owned();
            ws.settings_find
                .query
                .update(cx, |input, cx| input.set_value(query, window, cx));
        }
        // Opens the Nth hit of the settings search, as a click on it does.
        "hit" => {
            let hits = crate::pages::settings::find::hits(ws, cx);
            match value
                .parse::<usize>()
                .ok()
                .and_then(|n| hits.get(n).copied())
            {
                Some(hit) => ws.open_hit(hit, window, cx),
                None => eprintln!("hit=N: no hit {value}"),
            }
        }
        "shelf" => {
            ws.shelf = match value {
                "skills" => Shelf::Skills,
                "plugins" => Shelf::Plugins,
                "tools" => Shelf::Tools,
                "agents" => Shelf::Agents,
                _ => Shelf::Connectors,
            };
            ws.center = Center::Customize;
            ws.load_settings(cx);
        }
        "artifacts" => {
            ws.center = Center::Artifacts;
            ws.load_outputs(cx);
        }
        "modal" => dialogs::modal(ws, value, window, cx),
        "picker" => dialogs::picker(ws, value, window, cx),
        "attach" => {
            ws.attach_open = true;
            cx.notify();
        }
        "idle" => {
            let minutes: u64 = value.parse().unwrap_or(10);
            if let Some(past) =
                std::time::Instant::now().checked_sub(Duration::from_secs(minutes * 60))
            {
                ws.last_input = past;
            }
            cx.notify();
        }
        "dawn" => ws.dawn(cx),
        "terminal" => ws.toggle_terminal(window, cx),
        "run" => ws.type_in_terminal(format!("{value}\r").into_bytes(), cx),
        // Cells of a row of the shown shell selected, as a drag would: `select=ROW:FROM-TO`.
        "select" => {
            let cells = value.split_once(':').and_then(|(row, cols)| {
                let (from, to) = cols.split_once('-')?;
                Some((row.parse().ok()?, from.parse().ok()?, to.parse().ok()?))
            });
            match cells {
                Some((row, from, to)) => ws.terminal.select_cells(row, from, to),
                None => eprintln!("select=ROW:FROM-TO: {value}"),
            }
            cx.notify();
        }
        // The removal window at a step or phase; `removed` closes the app as a removal would.
        "uninstall" => ws.dev_uninstall(value, window, cx),
        // Fills the open project form with a name and a folder (`NAME:DIR`) and saves it.
        "add-project" => {
            let (name, dir) = value.split_once(':').unwrap_or((value, value));
            if let Some(Modal::Project(form)) = &ws.modal {
                let (name_field, dir_field) = (form.name.clone(), form.dir.clone());
                name_field.update(cx, |state, cx| state.set_value(name.to_owned(), window, cx));
                dir_field.update(cx, |state, cx| state.set_value(dir.to_owned(), window, cx));
                ws.save_form(cx);
            }
        }
        "type" => {
            ws.edit_draft(
                ws.shown.clone(),
                crate::pages::chat::composer::Change::Replace(value.to_owned()),
                cx,
            );
            cx.notify();
        }
        "menu" => dialogs::menu(ws, value, window, cx),
        "right" => {
            use crate::workspace::Right;
            ws.folded.clear();
            // `right=lower`: the tall upper modules folded, so the lower ones are in sight.
            if value == "lower" {
                ws.folded
                    .extend([Right::Overview, Right::Files, Right::Arbiter]);
            }
            ws.right_hidden = false;
            ws.refresh_inspector(cx);
        }
        // A heavy module of the right column opened as its screen, by its key.
        "screen" => match crate::workspace::Right::ALL
            .into_iter()
            .find(|module| module.key() == value)
        {
            Some(module) => ws.open_right(module, cx),
            None => ws.close_right(cx),
        },
        "fake" if value == "plans" => tasks::plans(ws, cx),
        // A board of 200 tasks in the Overview; the next real answer replaces it.
        "fake" if value == "overview" => tasks::overview(ws, cx),
        // After `fake=chat`: its board cut to three open tasks, so the Todo unfolds in place.
        "fake" if value == "todo-short" => {
            if let Some(chat) = ws.shown.clone().and_then(|id| ws.chats.get_mut(&id)) {
                let mut open = 0;
                for task in &mut chat.tasks {
                    open += usize::from(!task.done);
                    task.done |= open > 3;
                }
            }
            cx.notify();
        }
        "fake" if value == "pulls" => repository::fake_pulls(ws, cx),
        "fake" if value == "chat-pulls" => repository::fake_chat_pulls(ws, cx),
        "fake" if value == "unread" => repository::fake_unread(ws, cx),
        "fake" if value == "archive" => crate::dev::archive::fake(ws, cx),
        // Four jobs of the shown chat in the Jobs module, one in each state; `-open`
        // unfolds the failed one with its output.
        "fake" if value == "jobs" || value == "jobs-open" => {
            tasks::fake_jobs(ws, value == "jobs-open", cx)
        }
        // What the shown chat runs, handed over and changed, for the Background tasks,
        // Outputs and Changes modules; `session-empty`: nothing of any.
        "fake" if value == "session" || value == "session-empty" => {
            tasks::fake_session(ws, value == "session", cx)
        }
        // The shown chat works on a branch of its own in a worktree.
        "fake" if value == "branch" => repository::branch(ws, cx),
        "fake" if value == "forge-signin" || value == "forge-unserved" => {
            repository::fake_forge(ws, value == "forge-signin", cx)
        }
        "fake" if value == "plugins" => {
            ws.status.plugin_parts = std::sync::Arc::new(crate::dev::plugins::parts());
            ws.status.plugin_buttons = std::sync::Arc::new(crate::dev::plugins::buttons());
            cx.notify();
        }
        "plugins" => dialogs::plugins(ws, value, window, cx),
        "fake" if value.starts_with("blocks") => crate::dev::blocks::fake(ws, value, cx),
        "fake" if value.starts_with("panels") => crate::dev::diagrams::panels(ws, value, cx),
        "fake" if value.starts_with("diagram") => crate::dev::diagrams::fake(ws, value, cx),
        "fake" if value == "mcp" => crate::dev::chat::fixtures::mcp(ws, cx),
        "fake" if value == "queued" => crate::dev::chat::fixtures::queued(ws, window, cx),
        "fake"
            if matches!(
                value,
                "retry"
                    | "unreachable"
                    | "busy-threads"
                    | "limits-high"
                    | "agent-tree"
                    | "long-prompt"
                    | "link-prompt"
            ) || value.starts_with("activity-") =>
        {
            crate::dev::chat::fixtures::state(ws, value, cx)
        }
        "away" => crate::dev::away::step(ws, value, cx),
        "fake" if value == "keys" => crate::dev::keys::fake(ws, cx),
        "fake" if value == "keys-show" => crate::dev::keys::show(ws, cx),
        "fake" if value.starts_with("chat") => crate::dev::chat::fixtures::fake(ws, value, cx),
        "fake" if value.starts_with("fold-") => {
            if let Ok(percent) = value["fold-".len()..].parse::<f32>() {
                ws.pin_fold(percent / 100.);
            }
            cx.notify();
        }
        "fake" if value.starts_with("goal-") => crate::dev::goal::fake(ws, value, cx),
        "fake" if value == "team" || value == "team-ended" => crate::dev::team::fake(ws, value, cx),
        "fake" if value == "subagents" || value == "subagents-ended" => {
            crate::dev::team::subagents(ws, value, cx)
        }
        "fake" if value == "agent-approvals" => crate::dev::team::agent_approvals(ws, cx),
        "fake" if value.starts_with("team-") => crate::dev::team_sizes::fake(ws, value, cx),
        // The Team page's layers, and a long plan's done waves shown.
        "layer" => {
            use crate::pages::team::Layer;
            match value {
                "people" => ws.team_page.layer = Layer::People,
                "plan" => ws.team_page.layer = Layer::Plan,
                "unfold" => ws.team_page.unfold = true,
                _ => ws.team_page.layer = Layer::Both,
            }
            cx.notify();
        }
        // The transcript scrolled so its Nth row is at the top.
        "scroll" => {
            ws.list.scroll_to(ListOffset {
                item_ix: value.parse().unwrap_or(0),
                offset_in_item: px(0.),
            });
            cx.notify();
        }
        // The chat's folds, as a click on each would open them.
        "open" => {
            match value {
                "pins" => ws.pins.open = true,
                "plan" => ws.dock.plan_open = true,
                "goal" => ws.dock.goal_open = true,
                "panel" => ws.toggle_panel(cx),
                "history" => ws.navigator_open = true,
                "done" => ws.todo_done_open = true,
                "finished" => {
                    ws.unfolded_modules.insert(crate::workspace::Right::Jobs);
                }
                other if other.starts_with("models:") => {
                    ws.providers_page.open_models(&other["models:".len()..]);
                }
                other => eprintln!("no such fold: {other}"),
            }
            cx.notify();
        }
        "fake" if value == "store" => crate::dev::store::fake(ws, cx),
        // A next message suggested in the shown chat, greyed in its empty box.
        "fake" if value == "next" => {
            use dusk_protocol::thread::ThreadEvent;
            // A home without a provider would show the welcome over the chat.
            ws.welcome.page = None;
            let shown = ws.shown.clone().unwrap_or_default();
            ws.suggestions
                .entry(shown)
                .or_default()
                .hear(&ThreadEvent::NextSuggested {
                    text: "Run the tests and fix whatever fails".into(),
                });
            cx.notify();
        }
        "fake" if value == "suggest" => crate::dev::store::suggest(ws, cx),
        "fake" if value == "proposal" => crate::dev::blocks::proposals(ws, cx),
        "workshop" => crate::dev::store::step(ws, value, window, cx),
        "fake" if value == "limits" => {
            use dusk_protocol::model::{RateLimit, RateLimits};
            ws.status.limits = Some(RateLimits {
                requests: Some(RateLimit {
                    limit: 100,
                    remaining: 35,
                    resets_in: Some(360),
                }),
                tokens: None,
                plan: Vec::new(),
            });
            cx.notify();
        }
        // The Permissions list as a system in that state would give it.
        "fake" if value.starts_with("permissions") => {
            let state = value.strip_prefix("permissions-").unwrap_or("fresh");
            ws.fake_permissions(state);
            cx.notify();
        }
        "fake" if value == "welcome" => {
            ws.providers.clear();
            ws.center = Center::Chat;
            ws.welcome.page = Some(crate::pages::welcome::Page::Hello);
            ws.load_settings(cx);
            cx.notify();
        }
        // Kinds two plugins bring, one signed in to and one with a key, and a saved
        // provider waiting for a plugin, for the connect form; `-waiting`: the sign-in out
        // in the browser.
        "fake" if value.starts_with("connect") => providers::connection(ws, value, cx),
        // The connect form with a kind chosen, by its id, and an address typed:
        // `connect=openai_compatible:http://localhost:11434/v1`, `connect=chatgpt`.
        "connect" => {
            let (kind, address) = value.split_once(':').unwrap_or((value, ""));
            let kind = serde_json::from_value(kind.into()).unwrap_or_default();
            ws.fill_connect_form(kind, address, window, cx);
        }
        // Two providers, to look at a row's switch and buttons.
        "fake" if value == "providers" => providers::providers(ws, cx),
        // The chatgpt provider with a list of models and one in use at medium effort, to
        // look at the model menu (`picker=model`).
        "fake" if value == "models" => providers::models(ws, cx),
        // Two providers with models and the subagent tiers in each state: strong chosen,
        // default left on the chat's model, weak on a provider no longer connected.
        "fake" if value == "tiers" => providers::tiers(ws, cx),
        "fake" if matches!(value, "sentpicture" | "album") => {
            crate::dev::chat::sources::pictures(ws, value == "album", demo_png());
            cx.notify();
        }
        // The same picture large over the window, as a click on the thumbnail opens it.
        "viewer" if value == "picture" => {
            let image = std::sync::Arc::new(Image::from_bytes(ImageFormat::Png, demo_png()));
            ws.open_picture(image.into(), window, cx);
        }
        // The ChatGPT plan's windows, as its sign-in reports them.
        "fake" if value == "plan-limits" => usage::plan_limits(ws, cx),
        // A NanoGPT subscription and an OpenRouter key with a weekly limit, as their usage
        // endpoints report them: the windows beside each balance, one past the warning share.
        "fake" if value == "usage-windows" => usage::windows(ws, cx),
        "fake" if value == "plan-unavailable" => {
            ws.status.usage_url = Some("https://chatgpt.com/codex/settings/usage".into());
            ws.status.model = Some("chatgpt/gpt-6.1-sol".into());
            ws.status.limits = None;
            cx.notify();
        }
        "fake" if value == "agents" => agents::roster(ws, cx),
        "fake" if value.starts_with("agentchat-") => {
            agents::long_agent_chat(ws, value.trim_start_matches("agentchat-"), cx);
        }
        "fake" if value == "agentchat" => agents::chat(ws, cx),
        "demo" => conversation::audio(ws, cx),
        // A chat that exists only in the window, so a profile with no chats can show one.
        "chat" => {
            ws.chats.insert("shot".into(), Default::default());
            ws.shown = Some("shot".into());
            ws.center = Center::Chat;
        }
        "fake" => conversation::event(ws, value, cx),
        "theme" => ws.wear_theme(value, cx),
        "sidebar" => {
            use crate::columns::sidebar::Order;
            let order = if value == "recent" {
                Order::Recent
            } else {
                Order::Project
            };
            ws.list_chats_by(order, cx);
        }
        "welcome" => {
            use crate::pages::welcome::Page;
            match value.split_once(':') {
                Some(("address", address)) => ws.welcome_address(address, window, cx),
                Some(("page", n)) => {
                    let page = n
                        .parse::<usize>()
                        .ok()
                        .and_then(|n| Page::ALL.get(n.checked_sub(1)?));
                    if let Some(page) = page {
                        ws.welcome_go(*page, window, cx);
                    }
                }
                Some(("connected", name)) => ws.welcome_joined(name),
                Some(("customize", _)) => ws.welcome_customize(),
                _ => ws.welcome_go(Page::Model, window, cx),
            }
        }
        "file" => {
            let (path, line) = match value.rsplit_once(':') {
                Some((path, line)) if line.parse::<u32>().is_ok() => (path, line.parse().ok()),
                _ => (value, None),
            };
            ws.open_file(PathBuf::from(path), line, cx);
        }
        other => eprintln!("no such step: {other}"),
    }
}
