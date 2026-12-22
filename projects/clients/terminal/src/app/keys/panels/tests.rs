use crossterm::event::{KeyCode, KeyEvent};
use dusk_protocol::thread::{
    ContextReport, Overview, TaskStatus, Team, TeamEnd, TeamMember, TeamStatus, TeamUsed,
};

use crate::app::{Action, App, OverviewView, Panel, tabs::tests::app};

fn team(status: TeamStatus) -> Team {
    let member = |thread: &str| TeamMember {
        thread_id: thread.into(),
        name: thread.into(),
        role: None,
        model: None,
        task_id: format!("task-{thread}"),
        summary: String::new(),
        status: TaskStatus::Running,
    };
    Team {
        thread_id: "lead".into(),
        status,
        at_once: 3,
        used: TeamUsed::default(),
        members: vec![member("m1"), member("m2")],
        started_at: None,
        ended_at: None,
        winding_since: None,
        branch: None,
        goal: String::new(),
    }
}

fn overview(status: TeamStatus) -> App {
    let mut app = app();
    app.team = Some(team(status));
    let report = ContextReport {
        total: 0,
        limit: 0,
        sections: Vec::new(),
        sources: Vec::new(),
        compactions: 0,
        saved_tokens: 0,
    };
    app.panel = Some(Panel::Overview(Box::new(OverviewView::new(
        Overview::default(),
        report,
    ))));
    app
}

fn press(app: &mut App, code: KeyCode) -> Action {
    app.panel_key(KeyEvent::from(code))
}

/// Hidden models are left out but for the one in use; `/` filters, letters are its
/// text, and Escape empties it before it stops filtering.
#[test]
fn the_model_list_filters_and_leaves_hidden_models_out() {
    use crate::app::{ModelList, panels::ModelRow};
    use dusk_protocol::model::{Model, ProviderStatus};

    let model = |id: &str| Model {
        id: id.into(),
        context_window: None,
        max_output: None,
    };
    let provider = ProviderStatus {
        name: "or".into(),
        kind: Default::default(),
        models: Ok(vec![model("qwen-max"), model("qwen-coder"), model("glm")]),
        balance: None,
        limits: None,
        enabled: true,
        failure: None,
        hidden: vec!["qwen-coder".into(), "glm".into()],
    };
    let mut app = app();
    let list = ModelList::checked(Some("or/glm".into()), vec![provider]);
    app.panel = Some(Panel::Models(list));
    let names = |app: &App| match &app.panel {
        Some(Panel::Models(list)) => list
            .rows()
            .into_iter()
            .filter_map(|row| match row {
                ModelRow::Model { name, .. } => Some(name),
                ModelRow::Provider(_) => None,
            })
            .collect::<Vec<_>>(),
        _ => panic!("the list closed"),
    };
    assert_eq!(names(&app), ["or/qwen-max", "or/glm"]);
    press(&mut app, KeyCode::Char('/'));
    for typed in "max".chars() {
        press(&mut app, KeyCode::Char(typed));
    }
    assert_eq!(names(&app), ["or/qwen-max"]);
    assert!(matches!(
        press(&mut app, KeyCode::Enter),
        Action::Command(dusk_protocol::client::Command::Model { name: Some(name), .. }) if name == "or/qwen-max"
    ));
    press(&mut app, KeyCode::Esc);
    assert_eq!(names(&app).len(), 2);
    press(&mut app, KeyCode::Esc);
    press(&mut app, KeyCode::Esc);
    assert!(app.panel.is_none());
}

/// Esc in a chat whose team runs asks first, with who is at work: only `y` stops
/// the chat and its team; any other key, a second Esc included, answers no. A chat
/// without a running team stops on Esc as before.
#[test]
fn esc_stops_a_running_team_only_on_yes() {
    use crate::app::Activity;
    let chat = |status| {
        let mut app = app();
        app.thread_id = Some("lead".into());
        app.team = Some(team(status));
        app.activity = Activity::Thinking;
        app
    };
    let esc = |app: &mut App| app.key(KeyEvent::from(KeyCode::Esc));
    let mut app = chat(TeamStatus::Running);
    assert!(matches!(esc(&mut app), Action::None));
    assert_eq!(
        app.flash.as_deref(),
        Some("Stop the team? y/n: 2 members at work (m1, m2)")
    );
    assert!(matches!(esc(&mut app), Action::None), "Esc again is a no");
    assert!(app.stopping_team.is_none());
    assert!(matches!(esc(&mut app), Action::None), "and asks anew");
    assert!(matches!(
        app.key(KeyEvent::from(KeyCode::Char('y'))),
        Action::StopTeam { turn: true }
    ));
    // Asked in one chat, a `y` in another stops nothing.
    let mut app = chat(TeamStatus::Running);
    esc(&mut app);
    app.thread_id = Some("other".into());
    assert!(matches!(
        app.key(KeyEvent::from(KeyCode::Char('y'))),
        Action::None
    ));
    let mut ended = chat(TeamStatus::Ended(TeamEnd::Done));
    assert!(matches!(esc(&mut ended), Action::Cancel));
}

/// With the lead idle and its members at work, Esc asks about the team whatever the
/// agents' cards say, and `y` stops the team without a turn of the chat to stop.
#[test]
fn esc_asks_about_a_team_at_work_while_the_lead_is_idle() {
    let mut app = app();
    app.thread_id = Some("lead".into());
    app.team = Some(team(TeamStatus::Running));
    assert!(!app.is_busy() && !app.agents_at_work());
    assert!(matches!(
        app.key(KeyEvent::from(KeyCode::Esc)),
        Action::None
    ));
    assert_eq!(
        app.flash.as_deref(),
        Some("Stop the team? y/n: 2 members at work (m1, m2)")
    );
    assert!(matches!(
        app.key(KeyEvent::from(KeyCode::Char('y'))),
        Action::StopTeam { turn: false }
    ));
    // Nothing at work in a running team, and nothing else: Esc stops nothing.
    let mut idle = team(TeamStatus::Running);
    for member in &mut idle.members {
        member.status = TaskStatus::Done;
    }
    app.team = Some(idle);
    assert!(!app.team_at_work());
}

/// `s` asks before a team stops: only `y` stops it, and any other key, a second
/// `s` from a key held down included, answers no.
#[test]
fn a_team_stops_only_on_yes() {
    let asking = |app: &App| matches!(&app.panel, Some(Panel::Overview(view)) if view.stopping);
    let mut app = overview(TeamStatus::Running);
    assert!(matches!(press(&mut app, KeyCode::Char('s')), Action::None));
    assert!(asking(&app));
    // A second `s`, as a key held down sends, answers no.
    assert!(matches!(press(&mut app, KeyCode::Char('s')), Action::None));
    assert!(!asking(&app));
    press(&mut app, KeyCode::Char('s'));
    assert!(matches!(press(&mut app, KeyCode::Char('n')), Action::None));
    assert!(
        !asking(&app) && app.panel.is_some(),
        "an answer closes nothing"
    );
    press(&mut app, KeyCode::Char('s'));
    assert!(matches!(
        press(&mut app, KeyCode::Char('y')),
        Action::StopTeam { turn: false }
    ));
    // An ended team has nothing to stop: `s` closes the panel as any key does.
    let mut ended = overview(TeamStatus::Ended(TeamEnd::Steps));
    press(&mut ended, KeyCode::Char('s'));
    assert!(ended.panel.is_none());
}

/// `a` opens members at once on the team's own; left and right step it within the
/// protocol's bounds, enter saves, esc leaves it.
#[test]
fn members_at_once_step_and_save() {
    let mut app = overview(TeamStatus::Running);
    press(&mut app, KeyCode::Char('a'));
    press(&mut app, KeyCode::Right);
    assert!(matches!(
        press(&mut app, KeyCode::Enter),
        Action::SetTeamAtOnce(4)
    ));
    for _ in 0..12 {
        press(&mut app, KeyCode::Left);
    }
    assert!(matches!(
        press(&mut app, KeyCode::Enter),
        Action::SetTeamAtOnce(1)
    ));
    press(&mut app, KeyCode::Esc);
    let Some(Panel::Overview(view)) = &app.panel else {
        panic!("the Overview closed");
    };
    assert!(view.at_once.is_none());
}

/// `r` asks before the failed tasks are retried, ended team or not: only `y` retries
/// them, and with none failed `r` closes the panel as any key does.
#[test]
fn failed_tasks_retry_only_on_yes() {
    use dusk_protocol::thread::{Task, TaskDuty};
    let task = |id: &str, status: TaskStatus, duty: TaskDuty| Task {
        task_id: id.into(),
        status,
        duty,
        ..Task::default()
    };
    let mut app = overview(TeamStatus::Ended(TeamEnd::Steps));
    app.tasks = vec![
        task("t1", TaskStatus::Failed, TaskDuty::Work),
        task("t2", TaskStatus::Done, TaskDuty::Work),
        task("r1", TaskStatus::Failed, TaskDuty::Review),
    ];
    press(&mut app, KeyCode::Char('r'));
    assert!(matches!(press(&mut app, KeyCode::Char('n')), Action::None));
    assert!(app.panel.is_some(), "an answer closes nothing");
    press(&mut app, KeyCode::Char('r'));
    let Action::RetryTasks(ids) = press(&mut app, KeyCode::Char('y')) else {
        panic!("nothing retried");
    };
    assert_eq!(ids, ["t1"]);
    app.tasks.clear();
    press(&mut app, KeyCode::Char('r'));
    assert!(app.panel.is_none());
}

/// Tab chooses a member and enter opens its chat.
#[test]
fn a_member_opens_from_the_overview() {
    let mut app = overview(TeamStatus::Running);
    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Tab);
    let Action::OpenAgent(thread) = press(&mut app, KeyCode::Enter) else {
        panic!("no member opened");
    };
    assert_eq!(thread, "m2");
}

/// `d` and `o` ask first; only `y` deletes, any other key, `d` again too, keeps.
#[test]
fn a_plan_is_deleted_only_on_yes() {
    use crate::app::PlansAsk;
    use dusk_protocol::thread::PlanFile;
    let plan = |id: &str, current: bool| PlanFile {
        source_id: id.into(),
        name: format!("{id}.md"),
        bytes: 1,
        written_at: 0,
        current,
        finished: false,
    };
    let mut app = app();
    app.panel = Some(Panel::Plans {
        plans: vec![plan("now", true), plan("before", false)],
        selected: 0,
        asking: None,
    });
    let asking = |app: &App| match &app.panel {
        Some(Panel::Plans { asking, .. }) => *asking,
        _ => None,
    };
    press(&mut app, KeyCode::Char('d'));
    assert_eq!(asking(&app), Some(PlansAsk::Delete));
    assert!(matches!(press(&mut app, KeyCode::Char('d')), Action::None));
    assert_eq!(asking(&app), None);
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Char('d'));
    let Action::RemovePlan(id) = press(&mut app, KeyCode::Char('y')) else {
        panic!("no plan deleted");
    };
    assert_eq!(id, "before");
    press(&mut app, KeyCode::Char('o'));
    assert!(matches!(
        press(&mut app, KeyCode::Char('y')),
        Action::RemoveOldPlans
    ));
}
