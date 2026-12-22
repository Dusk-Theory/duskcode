//! Approvals, team delivery and questions at small sizes.

use super::*;

/// An approval is the one thing that cannot wait for a larger window: in every size
/// above the floor what is asked is read whole, a step of a batch shows, a choice is
/// under the cursor and answerable, and the mouse reaches it.
#[test]
fn an_approval_is_read_and_answered_in_the_smallest_split() {
    for (width, height) in [
        (16, 4),
        (20, 6),
        (30, 10),
        (40, 12),
        (50, 15),
        (160, 8),
        (28, 50),
    ] {
        let mut app = asked();
        let screen = text(&mut app, width, height);
        let plain: String = screen.split_whitespace().collect::<Vec<_>>().join(" ");
        if height >= 6 {
            for word in ["the agent wants to", "run 2", "computer", "actions"] {
                let word: String = word.split_whitespace().collect::<Vec<_>>().join(" ");
                assert!(
                    plain.contains(&word),
                    "{width}x{height} lacks {word:?}:\n{screen}"
                );
            }
        }
        assert!(plain.contains("allow once"), "{width}x{height}:\n{screen}");
        assert!(
            plain.contains("1."),
            "{width}x{height} shows no step:\n{screen}"
        );
        assert!(
            !app.approval_hits.is_empty(),
            "{width}x{height}: nothing to click"
        );
        // Down reaches the other choice and the screen says so.
        app.handle(crossterm::event::Event::Key(
            crossterm::event::KeyEvent::new(
                crossterm::event::KeyCode::Down,
                crossterm::event::KeyModifiers::NONE,
            ),
        ));
        let screen = text(&mut app, width, height);
        assert!(screen.contains("deny"), "{width}x{height}:\n{screen}");
        if height >= 10 {
            assert!(
                screen.contains("enter") && screen.contains("esc"),
                "{width}x{height} names no keys:\n{screen}"
            );
        }
    }
}

/// A write outside the project asks with the change it would make: the file, its
/// counts and the changed lines are read above the choices, in a small split too.
#[test]
fn an_approval_of_a_write_shows_the_proposed_diff() {
    use dusk_protocol::tools::{ApprovalRequest, Request};
    let request = ApprovalRequest {
        id: 7,
        request: Request::Path {
            path: "/srv/site/nginx.conf".into(),
            write: true,
        },
        session: Some("/srv/site".into()),
        steps: Vec::new(),
        diff: Some("@@ -1,3 +1,3 @@\n server {\n-    listen 80;\n+    listen 8080;\n }\n".into()),
    };
    for (width, height) in [(30, 12), (50, 15), (120, 30)] {
        let mut app = chat();
        app.ask_approval(request.clone(), None);
        let screen = text(&mut app, width, height);
        for said in [
            "nginx.conf",
            "- ",
            "listen 80;",
            "+ ",
            "listen 8080;",
            "allow once",
        ] {
            assert!(
                screen.contains(said),
                "{width}x{height} lacks {said:?}:\n{screen}"
            );
        }
        assert!(!app.approval_hits.is_empty(), "{width}x{height}");
    }
    // Rows too few for the diff: its first row and the answer still show, and the
    // rest is a page away.
    let mut app = chat();
    app.ask_approval(request, None);
    let screen = text(&mut app, 40, 6);
    assert!(
        screen.contains("nginx.conf") && screen.contains("allow once"),
        "{screen}"
    );
}

/// A chat whose team ended and asks the user to merge its branch.
pub(super) fn delivering() -> App {
    use dusk_protocol::thread::{
        DeliveryState, Team, TeamBranch, TeamDelivery, TeamEnd, TeamStatus, TeamUsed,
    };
    let mut app = chat();
    app.team = Some(Team {
        thread_id: "lead".into(),
        status: TeamStatus::Ended(TeamEnd::Done),
        at_once: 2,
        used: TeamUsed::default(),
        members: Vec::new(),
        started_at: None,
        ended_at: None,
        winding_since: None,
        branch: Some(TeamBranch {
            name: "team/b93c2fb9".into(),
            into: "main".into(),
            queue: Vec::new(),
            delivery: Some(TeamDelivery {
                state: DeliveryState::PendingApproval,
                commits: 5,
                files: 2,
                tasks: vec!["a".into(), "b".into()],
                note: String::new(),
            }),
        }),
        goal: String::new(),
    });
    app
}

/// The ended team's question stands in the chat, over the message box, and not only in
/// the team's tasks: read and answered with `y` or `n` in a window and in a small split,
/// and a message being typed keeps its letters.
#[test]
fn the_teams_merge_question_is_asked_and_answered_in_the_chat() {
    use crate::app::{Action, WorkAction};
    let mut app = delivering();
    let wide = text(&mut app, 80, 24);
    for said in [
        "Merge team branch into main?",
        "5 commits",
        "2 files",
        "y\u{21B5} merge",
        "n\u{21B5} keep",
    ] {
        assert!(wide.contains(said), "80x24 lacks {said:?}:\n{wide}");
    }
    let small = text(&mut app, 30, 10);
    assert!(
        small.contains("Merge team branch into main?"),
        "30x10:\n{small}"
    );
    assert!(
        small.contains("y\u{21B5} merge") && small.contains("n\u{21B5} keep"),
        "30x10:\n{small}"
    );
    // The box is still there to write in.
    assert!(
        small.contains('\u{203A}'),
        "30x10 has no message box:\n{small}"
    );
    for (width, height) in sizes() {
        let mut app = delivering();
        let screen = text(&mut app, width, height);
        if width >= 16 && height >= 6 {
            assert!(screen.contains("Merge"), "{width}x{height}:\n{screen}");
        }
    }

    use crossterm::event::KeyCode;
    // A letter alone answers nothing: it is typed, and Enter sends the answer.
    let mut yes = delivering();
    assert!(!matches!(
        yes.handle(press(KeyCode::Char('y'))),
        Action::Work(_)
    ));
    assert_eq!(yes.input.text, "y");
    assert!(matches!(
        yes.handle(press(KeyCode::Enter)),
        Action::Work(WorkAction::Deliver(true))
    ));
    assert!(yes.input.text.is_empty());
    let mut no = delivering();
    no.handle(press(KeyCode::Char('n')));
    no.handle(press(KeyCode::Char('o')));
    assert!(matches!(
        no.handle(press(KeyCode::Enter)),
        Action::Work(WorkAction::Deliver(false))
    ));
    // A message that starts with either letter is a message.
    let mut typing = delivering();
    for letter in ['y', 'e', 's', 't', 'e', 'r'] {
        assert!(!matches!(
            typing.handle(press(KeyCode::Char(letter))),
            Action::Work(_)
        ));
    }
    assert_eq!(typing.input.text, "yester");
    assert!(!matches!(
        typing.handle(press(KeyCode::Enter)),
        Action::Work(WorkAction::Deliver(_))
    ));
    // With no question asked the letters are typed as ever.
    let mut plain = chat();
    plain.handle(press(KeyCode::Char('y')));
    assert_eq!(plain.input.text, "y");
}

/// A question keeps its text and the option under the cursor at every size.
#[test]
fn a_question_is_read_and_answered_in_the_smallest_split() {
    for (width, height) in [(16, 4), (20, 6), (30, 10), (50, 15), (160, 8)] {
        let mut app = questioned();
        let screen = text(&mut app, width, height);
        assert!(screen.contains("Which"), "{width}x{height}:\n{screen}");
        assert!(screen.contains("staging"), "{width}x{height}:\n{screen}");
        let hits = app.poll.as_ref().map_or(0, |poll| poll.hits.len());
        assert!(hits > 0, "{width}x{height}: nothing to click");
    }
}
