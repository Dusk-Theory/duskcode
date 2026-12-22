use super::*;
use crate::app::Entry;
use dusk_protocol::{
    client::Status, config::ApprovalPolicy, model::ModelEvent, thread::ThreadEvent,
};

pub(crate) fn app() -> App {
    App::new(Status {
        model: None,
        model_tiers: Default::default(),
        discovering_model: false,
        input_limit: 0,
        context_policy: None,
        effort: None,
        mode: String::new(),
        approvals: ApprovalPolicy::Ask,
        idle_screen_minutes: 0,
        theme: String::new(),
        edit_diffs: false,
        answer_time: true,
        message_time: true,
        sky: Default::default(),
        composer_glow: true,
        link_previews: true,
        ui_events: false,
        time_format: Default::default(),
        auto_compact_at: None,
        notifications: false,
        sound_notifications: false,
        notification_sound: None,
        open_files_with: None,
        hide_keys: true,
        mcp: Vec::new(),
        mcp_starting: false,
        plugins: Vec::new(),
        available_update: None,
        installed_update: None,
        install: None,
        updated_builtin: Vec::new(),
        notices: Vec::new(),
        plugin_kinds: Vec::new(),
        missing_plugins: Vec::new(),
        usage_url: None,
        plugin_parts: Default::default(),
        plugin_buttons: Default::default(),
        limits: None,
        provider_health: Vec::new(),
        artifacts_dir: Default::default(),
        workspace_dir: Default::default(),
    })
}

fn answers(app: &App) -> Vec<&str> {
    app.transcript
        .entries
        .iter()
        .filter_map(|entry| match entry {
            Entry::Answer(text) => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

fn text(text: &str) -> ThreadEvent {
    ThreadEvent::Model(ModelEvent::Text(text.into()))
}

/// A tab in the background takes its thread's events, and has them when shown again;
/// the shown thread never sees them.
#[test]
fn a_background_tab_keeps_its_events() {
    let mut app = app();
    app.thread_id = Some("a".into());
    app.apply(text("first"));
    app.new_tab();
    app.thread_id = Some("b".into());
    assert_eq!(app.strip().len(), 2);

    let index = app.tab_of("a").expect("thread a has a tab");
    app.in_tab(index, |app| {
        app.apply(text(" and more"));
        app.apply(ThreadEvent::TitleChanged { title: "A".into() });
    });
    assert_eq!(app.thread_id.as_deref(), Some("b"));
    assert!(answers(&app).is_empty());
    assert_eq!(app.title, None);

    app.go_tab(0);
    assert_eq!(app.thread_id.as_deref(), Some("a"));
    assert_eq!(answers(&app), ["first and more"]);
    assert_eq!(app.title.as_deref(), Some("A"));
    assert_eq!(app.tab_of("b"), Some(1));
}

#[test]
fn chat_access_follows_tabs_and_default_changes() {
    use dusk_protocol::config::ApprovalPolicy::{Ask, FullAccess};
    let mut app = app();
    app.status.approvals = FullAccess;
    app.thread_id = Some("a".into());
    app.apply(ThreadEvent::AccessSelected(Some(Ask)));
    app.apply(ThreadEvent::ModeSelected("PLAN".into()));
    app.new_tab();
    assert_eq!(app.effective_access(), FullAccess);
    app.apply(ThreadEvent::ModeSelected("MAIN".into()));
    app.go_tab(0);
    assert_eq!(app.mode, "PLAN");
    assert_eq!(app.effective_access(), Ask);
    app.apply(ThreadEvent::AccessSelected(None));
    assert_eq!(app.effective_access(), FullAccess);
}

/// A tab closed while its agent works stays off the strip until the work ends.
#[test]
fn a_closed_tab_waits_for_its_work_to_end() {
    let mut app = app();
    app.thread_id = Some("a".into());
    app.new_tab();
    app.thread_id = Some("b".into());
    app.go_tab(0);
    app.activity = Activity::Thinking;

    assert!(app.close_tab(app.working()));
    assert_eq!(app.thread_id.as_deref(), Some("b"));
    assert_eq!(app.strip().len(), 1);
    assert!(app.forget_closed().is_empty());

    let index = app.tab_of("a").expect("the closed tab is kept");
    app.in_tab(index, |app| app.apply(ThreadEvent::Idle));
    assert_eq!(app.forget_closed(), ["a"]);
    assert_eq!(app.tab_of("a"), None);
    assert_eq!(app.thread_id.as_deref(), Some("b"));
}

/// The status line's folder and git line go with their tab at once, and git is read
/// again for the tab shown; another tab's team stays its own.
#[test]
fn the_git_line_and_team_go_with_their_tab() {
    use dusk_protocol::project::GitSummary;
    let summary = |repository: &str| GitSummary {
        repository: repository.into(),
        branch: Some("main".into()),
        commits: 5,
        changed: 0,
        ahead_behind: None,
    };
    let mut app = app();
    app.thread_id = Some("a".into());
    app.git = Some(summary("r1"));
    app.team = Some(running_team("a"));
    app.new_tab();
    assert!(app.git.is_none() && app.team.is_none());
    app.git = Some(summary("p1"));
    app.git_stale = false;
    app.go_tab(0);
    assert_eq!(
        app.git.as_ref().map(|git| git.repository.as_str()),
        Some("r1")
    );
    assert!(app.git_stale, "git is read again for the tab shown");
    assert_eq!(
        app.team.as_ref().map(|team| team.thread_id.as_str()),
        Some("a")
    );
}

fn running_team(lead: &str) -> dusk_protocol::thread::Team {
    use dusk_protocol::thread::{Team, TeamStatus, TeamUsed};
    Team {
        thread_id: lead.into(),
        status: TeamStatus::Running,
        at_once: 1,
        used: TeamUsed::default(),
        members: Vec::new(),
        started_at: None,
        ended_at: None,
        winding_since: None,
        branch: None,
        goal: String::new(),
    }
}

/// The idle screen waits while any chat's team runs or a chat asks the user, the
/// shown one or one in the background.
#[test]
fn a_team_or_a_question_anywhere_holds_the_screen() {
    let mut app = app();
    app.thread_id = Some("a".into());
    assert!(!app.holds_the_screen());
    app.team = Some(running_team("a"));
    app.new_tab();
    assert!(app.holds_the_screen(), "a team runs in the other tab");
    app.go_tab(0);
    app.team = None;
    assert!(!app.holds_the_screen());
    app.questions.ask(dusk_protocol::tools::Question {
        question: "Which?".into(),
        options: vec!["a".into(), "b".into()],
        multiple: false,
    });
    assert!(app.holds_the_screen(), "a question waits");
}

/// Five tabs fit; a sixth is refused with the reason, from the key and the `+` alike.
#[test]
fn a_sixth_tab_is_refused() {
    let mut app = app();
    for _ in 1..MAX_TABS {
        assert!(app.new_tab());
    }
    assert_eq!(app.strip().len(), MAX_TABS);
    assert!(!app.new_tab());
    assert_eq!(app.flash.as_deref(), Some(TAB_LIMIT));
    app.flash = None;
    assert!(matches!(app.tab_action(TabMove::New), Action::None));
    assert_eq!(app.flash.as_deref(), Some(TAB_LIMIT));
    assert_eq!(app.strip().len(), MAX_TABS);

    app.close_tab(false);
    assert!(matches!(
        app.tab_action(TabMove::New),
        Action::Tab(TabMove::New)
    ));
}

/// Each tab keeps its draft, scroll and panel while another shows.
#[test]
fn a_tab_keeps_its_draft_scroll_and_panel() {
    let mut app = app();
    app.input.set("half a thought".into());
    app.scroll = 7;
    app.panel = Some(Panel::Help);
    app.new_tab();
    assert!(app.input.is_empty());
    assert_eq!(app.scroll, 0);
    assert!(app.panel.is_none());
    app.input.set("another".into());

    app.go_tab(0);
    assert_eq!(app.input.text, "half a thought");
    assert_eq!(app.scroll, 7);
    assert!(matches!(app.panel, Some(Panel::Help)));
    app.step_tab(true);
    assert_eq!(app.input.text, "another");
}

/// Closing a working chat's tab waits for `y`; any other key keeps it. An idle one
/// closes at once, and a click on another tab's close mark closes that one.
#[test]
fn closing_a_working_tab_asks_first() {
    use crossterm::event::{KeyCode, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
    let mut app = app();
    app.thread_id = Some("a".into());
    app.new_tab();
    app.thread_id = Some("b".into());
    app.activity = Activity::Thinking;

    assert!(matches!(app.tab_action(TabMove::Close), Action::None));
    assert_eq!(app.closing, Some(1));
    let key = |code, modifiers| crossterm::event::KeyEvent::new(code, modifiers);
    assert!(matches!(
        app.key(key(KeyCode::Char('n'), KeyModifiers::NONE)),
        Action::None
    ));
    assert_eq!(app.closing, None);
    assert!(app.input.is_empty(), "the answer is not typed");

    assert!(matches!(
        app.key(key(KeyCode::Char('w'), KeyModifiers::CONTROL)),
        Action::None
    ));
    assert!(matches!(
        app.key(key(KeyCode::Char('y'), KeyModifiers::NONE)),
        Action::Tab(TabMove::CloseAt(1))
    ));

    // The idle tab's close mark, drawn at its place on the strip.
    app.tab_hits = Strip::new(0, 60, 2).hits(0);
    let close_first = MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: 24,
        row: 0,
        modifiers: KeyModifiers::NONE,
    };
    assert_eq!(app.tab_at(24, 0), Some(TabTarget::Close(0)));
    assert!(matches!(
        app.handle(crossterm::event::Event::Mouse(close_first)),
        Action::Tab(TabMove::CloseAt(0))
    ));
    let middle = MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Middle),
        column: 2,
        ..close_first
    };
    assert!(matches!(
        app.tab_mouse(middle),
        Some(Action::Tab(TabMove::CloseAt(0)))
    ));
    let plus = MouseEvent {
        column: 57,
        ..close_first
    };
    assert!(matches!(
        app.tab_mouse(plus),
        Some(Action::Tab(TabMove::New))
    ));
}

/// The tabs to open next time: chats in strip order, never a new or temporary one,
/// with the shown one's place among them; a closed tab is not among them.
#[test]
fn the_saved_tabs_are_the_strip_s_chats() {
    let mut app = app();
    app.thread_id = Some("a".into());
    app.new_tab();
    app.new_tab();
    app.thread_id = Some("t".into());
    app.temporary = true;
    app.new_tab();
    app.thread_id = Some("c".into());
    assert_eq!(app.saved_tabs(), (vec!["a".into(), "c".into()], 1));

    app.go_tab(0);
    app.activity = Activity::Thinking;
    assert!(app.close_tab(true));
    assert_eq!(app.saved_tabs(), (vec!["c".into()], 0));
}

#[test]
fn a_retry_is_one_footer_state_that_leaves_no_line_and_goes_with_the_answer() {
    let retrying = |attempt| ThreadEvent::Retrying {
        attempt,
        error: "timeout".into(),
        kind: dusk_protocol::model::ProviderErrorKind::Overloaded,
        wait_ms: 1000,
        max_attempts: Some(3),
    };
    let mut app = app();
    let lines = app.transcript.entries.len();
    app.apply(retrying(1));
    app.apply(retrying(2));
    assert!(matches!(&app.activity, Activity::Retrying(retry, _) if retry.attempt == 2));
    assert_eq!(app.transcript.entries.len(), lines);

    app.apply(text("hi"));
    assert!(app.activity == Activity::Writing);
}
