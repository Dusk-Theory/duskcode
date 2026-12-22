use dusk_protocol::thread::{
    TaskStatus, Team, TeamEnd, TeamMember, TeamStatus, TeamUsed, ThreadEvent,
};

use crate::app::tabs::tests::app;

fn team(status: TeamStatus, members: &[(&str, &str, TaskStatus)]) -> Team {
    Team {
        thread_id: "lead".into(),
        status,
        at_once: 2,
        used: TeamUsed::default(),
        members: members
            .iter()
            .map(|(thread, task, status)| TeamMember {
                thread_id: (*thread).into(),
                name: (*thread).into(),
                role: None,
                model: None,
                task_id: (*task).into(),
                summary: String::new(),
                status: *status,
            })
            .collect(),
        started_at: None,
        ended_at: None,
        winding_since: None,
        branch: None,
        goal: String::new(),
    }
}

/// The terminal's agent cards follow a team as the other clients' chats do: a chat
/// opened while it runs lists its members, an ended team stops those the core no
/// longer names, and an answer older than an event changes nothing.
#[test]
fn a_team_s_members_are_the_terminal_s_agents() {
    let mut app = app();
    let running = team(
        TeamStatus::Running,
        &[
            ("m1", "t1", TaskStatus::Running),
            ("m2", "t2", TaskStatus::Done),
        ],
    );
    app.team_heard(running.clone(), true);
    assert_eq!(app.subagents.len(), 2);
    assert!(
        app.subagents
            .iter()
            .any(|card| card.thread_id == "m1" && card.state.working())
    );

    let ended = team(
        TeamStatus::Ended(TeamEnd::Stopped),
        &[("m2", "t2", TaskStatus::Done)],
    );
    app.apply(ThreadEvent::Team(ended));
    assert_eq!(app.subagents.len(), 2);
    assert!(app.subagents.iter().all(|card| !card.state.working()));
    // The answer to a request that left before the end does not bring it back.
    app.team_heard(running, true);
    assert!(app.team.as_ref().is_some_and(|team| team.ended().is_some()));
}

/// `/agents clear` takes the finished members off and the roster does not bring them
/// back; the working one and one whose request waits stay.
#[test]
fn cleared_members_stay_away_but_not_the_asked_or_working() {
    use dusk_protocol::tools::{ApprovalRequest, Request};
    let mut app = app();
    let roster = team(
        TeamStatus::Running,
        &[
            ("m1", "t1", TaskStatus::Running),
            ("m2", "t2", TaskStatus::Done),
            ("m3", "t3", TaskStatus::Done),
        ],
    );
    app.team_heard(roster.clone(), false);
    app.apply(ThreadEvent::Subagent {
        thread_id: "m3".into(),
        event: Box::new(ThreadEvent::Approval(ApprovalRequest {
            id: 4,
            request: Request::Command {
                command: "make".into(),
            },
            session: None,
            steps: Vec::new(),
            diff: None,
        })),
    });
    assert_eq!(app.clear_agents().len(), 1);
    app.team_heard(roster, false);
    let listed: Vec<&str> = app.subagents.iter().map(|c| c.thread_id.as_str()).collect();
    assert_eq!(listed, ["m1", "m3"]);
}
