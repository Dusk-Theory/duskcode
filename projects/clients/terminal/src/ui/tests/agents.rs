//! Agent strip and subagent window behavior across sizes.

use super::*;

/// Without a rail the agents are a strip over the box: a row each up to three, `+N
/// more` past that, one line that sums them up where a class is tiny, and nothing when
/// there are none. A click on a row asks for that agent's view.
#[test]
fn the_agents_strip_shows_rows_then_more_then_a_summary() {
    for (width, height) in [(30, 10), (40, 12), (50, 15)] {
        let screen = text(&mut with_agents(1), width, height);
        assert!(
            screen.contains(&name("scout")),
            "{width}x{height}:\n{screen}"
        );
        assert!(!screen.contains("more"), "{width}x{height}:\n{screen}");

        let mut three = with_agents(3);
        let screen = text(&mut three, width, height);
        if width >= 38 {
            for agent in ["scout", "tests", "docs"] {
                let agent = name(agent);
                assert!(
                    screen.contains(&agent),
                    "{width}x{height} lacks {agent}:\n{screen}"
                );
            }
            assert!(screen.contains("done"), "{width}x{height}:\n{screen}");
            assert_eq!(three.view_hits.len(), 3, "{width}x{height}");
        } else {
            assert!(screen.contains("3 agents"), "{width}x{height}:\n{screen}");
            assert!(screen.contains("2 at work"), "{width}x{height}:\n{screen}");
            assert_eq!(three.view_hits.len(), 1);
        }

        let mut six = with_agents(6);
        let screen = text(&mut six, width, height);
        if width >= 38 {
            assert!(
                screen.contains(&name("scout")) && screen.contains(&name("tests")),
                "{screen}"
            );
            assert!(screen.contains("+4 more"), "{width}x{height}:\n{screen}");
            assert!(
                !screen.contains(&name("bench")),
                "{width}x{height}:\n{screen}"
            );
            // The row of an agent opens its view.
            let hit = &six.view_hits[0];
            let (x, y) = (hit.area.x + 2, hit.area.y);
            assert!(matches!(
                six.view_click(x, y),
                Some(crate::app::Action::OpenAgent(id)) if id == "agent-scout"
            ));
        } else {
            assert!(screen.contains("6 agents"), "{width}x{height}:\n{screen}");
        }
    }
    // No agents, no strip; and where the rail shows them, none either.
    let mut none = with_agents(0);
    drawn(&mut none, 40, 12);
    assert!(none.view_hits.is_empty());
    let mut wide = with_agents(3);
    drawn(&mut wide, 120, 40);
    assert!(wide.view_hits.is_empty());
}

/// An agent approval that waits is said on its row and in the summary, and is still
/// answered over the box of the chat.
#[test]
fn an_agent_that_asks_is_marked_in_the_strip() {
    let mut app = with_agents(3);
    let mut asked = approval_batch(1, "rm -rf build");
    asked.thread_id = Some("agent-tests".into());
    asked.agent = Some("tests".into());
    app.approvals.push(asked);
    let narrow = text(&mut app, 28, 50);
    assert!(narrow.contains("1 asks"), "{narrow}");
    let screen = text(&mut app, 50, 30);
    assert!(screen.contains("asks for your approval"), "{screen}");
    assert!(screen.contains("allow once"), "{screen}");
}

/// On a small screen an agent's view takes the chat's place: the line of views with
/// `main` first, the agent's chat, the strip to hop on and the box to write to it. A
/// large screen keeps the window over the chat. The same state draws both, so a resize
/// across the breakpoint keeps the draft.
#[test]
fn an_agents_view_replaces_the_chat_when_small_and_is_a_window_when_large() {
    for (width, height) in [(30, 10), (40, 12), (50, 15)] {
        for count in [1, 3, 6] {
            let mut app = agent_view(count);
            let rows = drawn(&mut app, width, height);
            let screen = rows.join("\n");
            assert!(rows[0].starts_with(" main"), "{width}x{height}:\n{screen}");
            assert!(
                rows[0].contains(&name("scout")),
                "{width}x{height}:\n{screen}"
            );
            assert!(screen.contains("join on"), "{width}x{height}:\n{screen}");
            assert!(
                screen.contains(&format!("to {}", name("scout"))),
                "{width}x{height}:\n{screen}"
            );
            // The chat's own header and box are not under it.
            assert!(
                !screen.contains("Fix the flaky"),
                "{width}x{height}:\n{screen}"
            );
            // `main` is the first place to click, and it returns to the chat.
            let main = app
                .view_hits
                .iter()
                .find(|hit| hit.target == ViewTarget::Main);
            let main = main.expect("main can be clicked");
            assert_eq!((main.area.x, main.area.y), (0, 0));
            app.view_click(1, 0);
            assert!(app.panel.is_none());
        }
    }
    let mut app = agent_view(3);
    for c in "which query?".chars() {
        app.handle(press(crossterm::event::KeyCode::Char(c)));
    }
    let small = text(&mut app, 40, 12);
    assert!(
        small.contains("which query?") && small.contains(" main"),
        "{small}"
    );
    // Large: the window, with the same draft in its box and the chat around it.
    let large = text(&mut app, 120, 40);
    assert!(large.contains("which query?"), "{large}");
    assert!(large.contains(&format!("to {}", name("scout"))), "{large}");
    assert!(large.contains("Fix the flaky"), "{large}");
    // And back.
    assert!(text(&mut app, 40, 12).contains("which query?"));
    assert_eq!(app.agent_draft("agent-scout").text, "which query?");
}

/// Tab goes from an agent's view to the next and from the last to `main`.
#[test]
fn tab_hops_between_the_views() {
    let mut app = agent_view(3);
    let next = app.handle(press(crossterm::event::KeyCode::Tab));
    assert!(matches!(next, crate::app::Action::OpenAgent(id) if id == "agent-tests"));
    // From the last agent in the order, the chat.
    if let Some(Panel::Agent(window)) = &mut app.panel {
        window.thread_id = "agent-docs".into();
    }
    app.handle(press(crossterm::event::KeyCode::Tab));
    assert!(app.panel.is_none());
}
