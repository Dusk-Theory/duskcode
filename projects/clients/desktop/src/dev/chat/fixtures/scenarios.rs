//! Simulate provider failures, prompt links and large agent trees.

use super::*;

/// The sent message of `fake=link-prompt`: paragraphs, a bare address longer than a line,
/// one a little shorter than the 64 characters a link is drawn whole up to, and a
/// labelled link.
const LINK_PROMPT: &str = "Сейчас при запуске приложение проверяет версию и, если есть новая, \
показывает простое окно. Хочется, чтобы обновление выглядело так же аккуратно, как установка.\n\
Вот как это сделано у других: https://github.com/example-org/handbook/blob/main/docs/updates/n/09-linux-app-updates-and-rollbacks.md\n\
И короткая заметка: https://example.com/notes/2026/updates-for-linux-phones-v2\n\n\
[Обсуждение экрана обновления на форуме разработчиков](https://example.com/forum/t/1234)\n\n\
В то же время предлагаем обновление, которое уже скачано и подтягивает изменения в фоне, \
и предлагает установку. Начни с классного экрана обновления телефона.";

/// `fake=retry|unreachable|busy-threads|limits-high|agent-tree|long-prompt|link-prompt`: states that need a live
/// provider, a running turn or a broken config to come by.
pub fn state(ws: &mut Workspace, value: &str, cx: &mut Context<Workspace>) {
    use dusk_protocol::{
        model::{PlanWindow, ProviderErrorKind, RateLimits},
        thread::{ThreadEvent, Turn, TurnStatus, TurnWait},
    };
    let turn = |thread: &str, waiting| Turn {
        turn_id: "polish".into(),
        thread_id: thread.into(),
        last_sequence: 1,
        response_message_id: None,
        status: TurnStatus::Running,
        started_at: now_ms() - 140_000,
        finished_at: None,
        error_message: None,
        waiting,
        steps: 3,
        tokens: 18_420,
        cost_micro_usd: 0,
    };
    let shown = ws.shown.clone().unwrap_or_default();
    match value {
        // A model call being tried again: the row counts down to the next attempt.
        "retry" => {
            if let Some(chat) = ws.chats.get_mut(&shown) {
                chat.apply(ThreadEvent::TurnStarted(turn(&shown, None)));
                chat.apply(ThreadEvent::Retrying {
                    attempt: 2,
                    error: "529 overloaded".into(),
                    kind: ProviderErrorKind::Overloaded,
                    wait_ms: 8_000,
                    max_attempts: Some(6),
                });
            }
        }
        // The turn waits for a provider that does not answer.
        "unreachable" => {
            if let Some(chat) = ws.chats.get_mut(&shown) {
                chat.apply(ThreadEvent::TurnStarted(turn(&shown, None)));
                let now = now_ms();
                let waiting = TurnWait::provider(ProviderErrorKind::Unreachable, now, now + 45_000);
                chat.apply(ThreadEvent::TurnWaiting(turn(&shown, waiting)));
            }
        }
        // Two other chats of the list at work, so their rows show it.
        "busy-threads" => {
            let others: Vec<String> = ws
                .threads
                .iter()
                .map(|thread| thread.id.clone())
                .filter(|id| *id != shown)
                .take(3)
                .skip(1)
                .collect();
            for id in others {
                let mut chat = Transcript::default();
                chat.working = true;
                ws.chats.insert(id, chat);
            }
        }
        // The plan's windows near their end: the rings turn amber and red and breathe.
        "limits-high" => {
            ws.status.usage_url = Some("https://chatgpt.com/codex/settings/usage".into());
            let window = |minutes, used_percent, resets_in| PlanWindow {
                minutes: Some(minutes),
                used_percent,
                resets_in: Some(resets_in),
                ..PlanWindow::default()
            };
            ws.status.limits = Some(RateLimits {
                requests: None,
                tokens: None,
                plan: vec![window(300, 88, 2_400), window(10_080, 97, 86_400)],
            });
            if let Some(chat) = ws.chats.get_mut(&shown) {
                chat.tokens = Some((113_000, 128_000));
            }
        }
        // A sent message taller than the window, then a turn that thinks under it: the
        // live line stands after the message, never over it.
        "long-prompt" => {
            if let Some(chat) = ws.chats.get_mut(&shown) {
                let prompt = include_str!("../../../../../../../resources/internal/GRAPH.md");
                chat.add_user(prompt.to_owned(), Some(900), now_ms());
                chat.apply(ThreadEvent::TurnStarted(turn(&shown, None)));
                chat.apply(ThreadEvent::Model(
                    dusk_protocol::model::ModelEvent::Reasoning("Let me look.".into()),
                ));
            }
        }
        // A sent message of plain paragraphs with long links, then a turn that thinks
        // and starts to answer under it: the rows after it stand below its last line,
        // and no link runs past the bubble's edge.
        "link-prompt" => {
            if let Some(chat) = ws.chats.get_mut(&shown) {
                chat.add_user(LINK_PROMPT.to_owned(), Some(901), now_ms());
                chat.apply(ThreadEvent::TurnStarted(turn(&shown, None)));
                chat.apply(ThreadEvent::Model(
                    dusk_protocol::model::ModelEvent::Reasoning("Let me look.".into()),
                ));
                chat.apply(ThreadEvent::Model(dusk_protocol::model::ModelEvent::Text(
                    "Посмотрю структуру `update_fr` и существующий экран установки, затем \
                     сделаю экран обновления в том же стиле и проверю сборку."
                        .into(),
                )));
            }
        }
        // A tree of agents with levels, links both ways, and what could not be read.
        "agent-tree" => agent_tree(ws),
        kind if kind.starts_with("activity-") => {
            activity(ws, &shown, &kind["activity-".len()..], turn(&shown, None));
        }
        other => eprintln!("no such state: {other}"),
    }
    cx.notify();
}

pub(super) fn agent_tree(ws: &mut Workspace) {
    use dusk_protocol::catalog::{AgentNode, AgentTree, Problem};
    let node = |name: &str, about: &str, links: &[&str], children: Vec<AgentNode>| AgentNode {
        name: name.into(),
        description: about.into(),
        version: None,
        enabled: name != "docs",
        links: links.iter().map(|link| (*link).to_owned()).collect(),
        children,
        source: None,
    };
    let problem = |node: &str, reason: &str| Problem {
        node: node.into(),
        reason: reason.into(),
    };
    let Some(settings) = ws.settings.as_mut() else {
        eprintln!("fake=agent-tree: open a shelf first, so the settings are read");
        return;
    };
    settings.agents = AgentTree {
        root: node(
            "chat",
            "",
            &[],
            vec![
                node(
                    "general",
                    "Works like the chat in MAIN mode, with every tool the chat has.",
                    &[],
                    vec![],
                ),
                node(
                    "appsec-reviewer",
                    "Application security engineering and review: threat models, trust \
                     boundaries, injection, authorization and secrets handling.",
                    &[],
                    vec![],
                ),
                node(
                    "architect",
                    "System design, integration boundaries and structural trade-offs.",
                    &["code-reviewer", "appsec-reviewer", "qa-engineer"],
                    vec![node("planner", "Breaks a goal into tasks.", &[], vec![])],
                ),
                node(
                    "code-reviewer",
                    "Independent defect review with QA, performance and maintainability \
                     in mind; reports findings by severity.",
                    &["appsec-reviewer"],
                    vec![],
                ),
                node("docs", "Writes what changed.", &[], vec![]),
                node("qa-engineer", "", &[], vec![]),
            ],
        ),
        problems: vec![
            problem("release-manager", "agent.md has no description"),
            problem(
                "translator",
                "the front matter is not YAML: line 3, column 7",
            ),
        ],
        skipped: vec![problem(
            "architect",
            "asks data-engineer, which is not installed",
        )],
    };
}
