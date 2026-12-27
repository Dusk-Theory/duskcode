//! The whole client drawn at every size an embedded terminal may have, from a full
//! window down to one cell: nothing panics, nothing is written or clickable outside the
//! screen, and a question to the user stays readable and answerable in a small split.
//! With `DUSK_SHOTS` set to a folder, the main screen and three panels are written there
//! as text at three sizes, to look at.

mod agents;
mod approvals;
mod diff;
mod fixtures;
mod screens;

use fixtures::*;
use screens::*;
use std::panic::{AssertUnwindSafe, catch_unwind};

use dusk_protocol::{
    model::{Model, ModelEvent, ProviderStatus},
    thread::{
        AgentState, ContextReport, JobInfo, Overview, PlanFile, Source, Thread, ThreadEvent,
        UndoPoint,
    },
    tools::Question,
};
use ratatui::{Terminal, backend::TestBackend, layout::Rect};

use crate::app::{
    Activity, AgentWindow, App, Connection, DiffView, EventLog, FilesView, GitBar, JobsView,
    ModelList, OverviewView, Panel, PasteEditor, ProjectRow, ProjectsView, PullList,
    ScheduleEditor, TaskList, ThreadList, Transcript, ViewTarget, Viewer, WorkPanel,
    approval_batch,
    settings::tests::view as settings_view,
    sheet::{Page, Sheet, Welcome},
    test_app,
};

/// The sizes every screen is reasoned through, as (columns, rows).
pub const MATRIX: [(u16, u16); 10] = [
    (20, 6),
    (30, 10),
    (40, 12),
    (50, 15),
    (60, 20),
    (80, 24),
    (120, 40),
    (200, 60),
    (160, 8),
    (28, 50),
];

/// The matrix, and every small size around the floor where the arithmetic is tightest.
fn sizes() -> Vec<(u16, u16)> {
    let mut sizes = MATRIX.to_vec();
    sizes.extend([
        (37, 17),
        (38, 18),
        (76, 24),
        (83, 24),
        (84, 24),
        (85, 24),
        (131, 39),
        (132, 40),
    ]);
    for width in 1..=44 {
        for height in 1..=14 {
            sizes.push((width, height));
        }
    }
    sizes.extend([(1, 60), (200, 1), (2, 2), (16, 4), (15, 3), (300, 3)]);
    sizes
}

/// The app drawn on a screen this large, as rows of text.
fn drawn(app: &mut App, width: u16, height: u16) -> Vec<String> {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).expect("test terminal");
    terminal
        .draw(|frame| super::draw(frame, app))
        .expect("draw");
    let buffer = terminal.backend().buffer();
    (0..height)
        .map(|y| {
            (0..width)
                .map(|x| buffer[(x, y)].symbol())
                .collect::<String>()
                .trim_end()
                .to_owned()
        })
        .collect()
}

/// Draws at every size; answers the sizes that panicked, each with what it said.
fn panics(make: impl Fn() -> App) -> Vec<String> {
    let mut failed = Vec::new();
    for (width, height) in sizes() {
        let result = catch_unwind(AssertUnwindSafe(|| {
            let mut app = make();
            drawn(&mut app, width, height);
            // A second frame draws over the first one's hits and scroll.
            drawn(&mut app, width, height);
            outside(&app, width, height)
        }));
        match result {
            Ok(None) => {}
            Ok(Some(what)) => failed.push(format!("{width}x{height}: {what}")),
            Err(panic) => {
                let said = panic
                    .downcast_ref::<String>()
                    .cloned()
                    .or_else(|| panic.downcast_ref::<&str>().map(|said| (*said).to_owned()))
                    .unwrap_or_default();
                let at = WHERE.lock().map(|at| at.clone()).unwrap_or_default();
                failed.push(format!("{width}x{height}: panic at {at}: {said}"));
            }
        }
    }
    failed
}

/// Where the last caught panic was raised, as the hook saw it.
static WHERE: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

thread_local! {
    /// Set on the thread that draws the matrix, while it gathers its own panics.
    static QUIET: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// A clickable place of the last frame that is not on the screen, named.
fn outside(app: &App, width: u16, height: u16) -> Option<String> {
    let screen = Rect::new(0, 0, width, height);
    let row = |name: &str, row: u16, left: u16, right: u16| {
        (row >= height || right > width || left > right)
            .then(|| format!("{name} hit at row {row}, columns {left}..{right}"))
    };
    let rect = |name: &str, area: Option<Rect>| {
        area.filter(|area| area.intersection(screen) != *area)
            .map(|area| format!("{name} area {area:?}"))
    };
    let mut found = Vec::new();
    found.extend(
        app.tab_hits
            .iter()
            .filter_map(|hit| row("tab", hit.row, hit.left, hit.right)),
    );
    found.extend(
        app.approval_hits
            .iter()
            .filter_map(|hit| row("approval", hit.row, hit.left, hit.right)),
    );
    found.extend(
        app.transcript_hits
            .iter()
            .filter_map(|hit| row("transcript", hit.row, hit.left, hit.right)),
    );
    found.extend(
        app.button_hits
            .iter()
            .filter_map(|hit| row("button", hit.row, hit.left, hit.right)),
    );
    found.extend(
        app.queue_hits
            .iter()
            .filter_map(|hit| row("queue", hit.row, hit.left, hit.right)),
    );
    found.extend(
        app.goal_hits
            .iter()
            .filter_map(|hit| row("goal", hit.row, hit.left, hit.right)),
    );
    if let Some(poll) = &app.poll {
        found.extend(
            poll.hits
                .iter()
                .filter_map(|hit| row("poll", hit.row, hit.left, hit.right)),
        );
    }
    found.extend(
        app.input_rows
            .iter()
            .filter_map(|hit| row("input row", hit.row, 0, hit.right)),
    );
    found.extend(rect("input", app.input_area));
    found.extend(rect("transcript", app.transcript_area));
    found.extend(rect("sidebar", app.sidebar_area));
    found.extend(rect("pulls mark", app.pulls_mark));
    found.into_iter().next()
}

#[test]
fn every_screen_draws_at_every_size_without_a_panic_or_a_hit_off_screen() {
    let mut all = screens();
    for (name, changes) in change_sets() {
        let _ = name;
        all.push(("a diff", Box::new(move || edited(changes.clone(), false))));
    }
    let mut failed = Vec::new();
    // The default hook would print each panic caught on this thread; they are gathered
    // here instead. Other tests' panics still go to the hook that was there.
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if !QUIET.with(std::cell::Cell::get) {
            return hook(info);
        }
        if let (Some(place), Ok(mut at)) = (info.location(), WHERE.lock()) {
            *at = format!("{}:{}", place.file(), place.line());
        }
    }));
    QUIET.with(|quiet| quiet.set(true));
    for (name, make) in all {
        for failure in panics(make) {
            failed.push(format!("{name} at {failure}"));
        }
    }
    QUIET.with(|quiet| quiet.set(false));
    assert!(
        failed.is_empty(),
        "{} failures:\n{}",
        failed.len(),
        failed.join("\n")
    );
}

/// The screen as one text, rows joined.
fn text(app: &mut App, width: u16, height: u16) -> String {
    drawn(app, width, height).join("\n")
}

/// A `!` line shows it runs in the shell from its first character: the `$` prompt and
/// where it runs, on the card's edge at a full window and on the rule in a small split.
#[test]
fn a_shell_line_shows_its_prompt_and_folder() {
    for (width, height) in [(80, 24), (30, 10)] {
        let mut app = chat();
        app.input.set("!ls".into());
        let screen = text(&mut app, width, height);
        assert!(screen.contains(" $ !ls"), "{width}x{height}:\n{screen}");
        assert!(
            screen.contains("shell \u{2014} runs in"),
            "{width}x{height}:\n{screen}"
        );
        app.input.set("ls".into());
        let screen = text(&mut app, width, height);
        assert!(
            !screen.contains("shell \u{2014}"),
            "{width}x{height}:\n{screen}"
        );
    }
    let mut app = chat();
    app.input.set("!ls".into());
    assert!(text(&mut app, 80, 24).contains("runs in shop; the agent does not see it"));
}

/// Under the floor one line says how the chat stands, and nothing answers the mouse.
#[test]
fn a_screen_under_the_floor_says_how_the_chat_stands() {
    let mut app = asked();
    assert!(text(&mut app, 40, 3).contains("? asks you Fix the flaky"));
    assert!(app.approval_hits.is_empty() && app.tab_hits.is_empty());
    assert!(text(&mut app, 12, 20).contains("asks you"));
    let mut idle = chat();
    assert!(text(&mut idle, 60, 1).contains("idle Fix the flaky checkout test"));
    let mut busy = chat();
    busy.activity = Activity::Thinking;
    assert!(text(&mut busy, 60, 2).contains("working"));
}

/// A panel draws inside the screen it is given and nowhere else: around it every cell
/// keeps the mark it had.
#[test]
fn no_panel_writes_outside_its_screen() {
    const MARK: &str = "#";
    for (name, make) in screens() {
        for (width, height) in [
            (1, 1),
            (9, 3),
            (20, 6),
            (30, 10),
            (50, 15),
            (80, 24),
            (120, 40),
        ] {
            let mut app = make();
            if app.panel.is_none() {
                continue;
            }
            let outer = Rect::new(0, 0, width + 6, height + 4);
            let inner = Rect::new(3, 2, width, height);
            let mut terminal =
                Terminal::new(TestBackend::new(outer.width, outer.height)).expect("terminal");
            terminal
                .draw(|frame| {
                    let buffer = frame.buffer_mut();
                    for y in 0..outer.height {
                        for x in 0..outer.width {
                            buffer[(x, y)].set_symbol(MARK);
                        }
                    }
                    super::layout::forget_keys();
                    super::windows::panels::draw(frame, inner, &mut app);
                    let shape = super::layout::Shape::of(inner, false);
                    super::layout::all_keys(frame, inner, shape);
                })
                .expect("draw");
            let buffer = terminal.backend().buffer();
            for y in 0..outer.height {
                for x in 0..outer.width {
                    let inside = (inner.x..inner.right()).contains(&x)
                        && (inner.y..inner.bottom()).contains(&y);
                    assert!(
                        inside || buffer[(x, y)].symbol() == MARK,
                        "{name} at {width}x{height} wrote at {x},{y}"
                    );
                }
            }
        }
    }
}

/// A key with no modifier, as an event.
fn press(code: crossterm::event::KeyCode) -> crossterm::event::Event {
    crossterm::event::Event::Key(crossterm::event::KeyEvent::new(
        code,
        crossterm::event::KeyModifiers::NONE,
    ))
}

/// The name an agent of the fixtures is shown by.
fn name(short: &str) -> String {
    crate::ui::loader::agent_name(&format!("agent-{short}"))
}

/// The buttons of the entry under the mouse never lie over its text: a row whose text
/// runs to the right edge keeps it, and the buttons take the blank row above.
#[test]
fn the_hover_buttons_do_not_cover_what_is_written() {
    let mut app = test_app();
    app.provider_available = true;
    app.transcript.add_user("go");
    let long = "The cache is stale after a deploy because the key holds no version at all.";
    app.apply(ThreadEvent::Model(ModelEvent::Text(long.repeat(3))));
    app.activity = Activity::Idle;
    drawn(&mut app, 60, 20);
    app.hover = Some(app.transcript.entries.len() - 1);
    let rows = drawn(&mut app, 60, 20);
    let button = app.button_hits.first().expect("the buttons are drawn");
    let row = &rows[button.row as usize];
    assert!(row.contains("copy"), "{rows:#?}");
    // Nothing of the answer is on the row the buttons took.
    assert!(!row.contains("cache") && !row.contains("deploy"), "{row}");
    let answer = rows.join("\n");
    assert!(
        answer.contains("The cache is stale after a deploy because"),
        "{answer}"
    );
}

/// `F1` over a panel whose keys line is cut lists every key of it.
#[test]
fn the_keys_cut_from_a_panel_are_listed_on_f1() {
    let mut app = with(Panel::Threads(ThreadList::new(
        vec![thread("a", "Fix the flaky checkout test")],
        Some("a"),
        Vec::new(),
    )));
    let screen = text(&mut app, 40, 12);
    assert!(
        screen.contains("F1 more") && !screen.contains("rename"),
        "{screen}"
    );
    app.handle(crossterm::event::Event::Key(
        crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::F(1),
            crossterm::event::KeyModifiers::NONE,
        ),
    ));
    let screen = text(&mut app, 40, 12);
    assert!(
        screen.contains("keys") && screen.contains("r rename"),
        "{screen}"
    );
    // Any key goes back to the panel, which is still open.
    app.handle(crossterm::event::Event::Key(
        crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Char('q'),
            crossterm::event::KeyModifiers::NONE,
        ),
    ));
    assert!(matches!(app.panel, Some(Panel::Threads(_))));
    assert!(text(&mut app, 40, 12).contains("F1 more"));
}

/// A resize changes what is drawn and nothing the user did: the draft and the open panel
/// are the same after a trip through every size, and the scroll after one through the
/// sizes that leave something to scroll.
#[test]
fn a_resize_keeps_the_draft_the_scroll_and_the_panel() {
    let mut app = chat();
    app.input.insert("half a thought");
    drawn(&mut app, 30, 10);
    app.panel = Some(Panel::Effort { selected: 3 });
    for (width, height) in MATRIX.into_iter().chain([
        (8, 2),
        (30, 10),
        (84, 24),
        (83, 24),
        (132, 40),
        (38, 18),
        (37, 17),
        (84, 24),
    ]) {
        drawn(&mut app, width, height);
    }
    assert_eq!(app.input.text, "half a thought");
    assert!(matches!(app.panel, Some(Panel::Effort { selected: 3 })));
    app.panel = None;
    drawn(&mut app, 30, 10);
    app.scroll_by(2, true);
    let scroll = app.scroll;
    for (width, height) in [(30, 8), (8, 2), (32, 9), (30, 3), (30, 10)] {
        drawn(&mut app, width, height);
    }
    let rows = drawn(&mut app, 30, 10);
    assert!(scroll > 0);
    assert_eq!(app.scroll, scroll, "{rows:?}");
    assert!(rows.join("\n").contains("half a thought"));
}

/// The captures to look at: `DUSK_SHOTS=dir cargo test -p dusk_terminal ui::tests`.
#[test]
fn shots() {
    let Some(dir) = std::env::var_os("DUSK_SHOTS") else {
        return;
    };
    let dir = std::path::PathBuf::from(dir);
    std::fs::create_dir_all(&dir).expect("shots folder");
    let wanted = [
        "chat",
        "five tabs",
        "approval",
        "question",
        "chats",
        "settings",
        "diff",
        "help",
        "welcome",
        "models",
        "rail overlay",
        "commands",
        "busy with a queue",
        "one agent",
        "three agents",
        "six agents",
        "agent view of one",
        "agent view of three",
        "agent view of six",
        "agent view with a draft",
    ];
    for (name, make) in screens() {
        if !wanted.contains(&name) {
            continue;
        }
        let sizes = [
            (20, 6),
            (30, 10),
            (40, 12),
            (50, 15),
            (80, 24),
            (160, 8),
            (28, 50),
        ];
        for (width, height) in sizes {
            let mut app = make();
            drawn(&mut app, width, height);
            let rows = drawn(&mut app, width, height);
            let frame = format!("+{}+", "-".repeat(width as usize));
            let body: String = rows
                .iter()
                .map(|row| {
                    let pad = (width as usize)
                        .saturating_sub(unicode_width::UnicodeWidthStr::width(row.as_str()));
                    format!("|{row}{}|\n", " ".repeat(pad))
                })
                .collect();
            let file = format!("{}-{width}x{height}.txt", name.replace(' ', "-"));
            std::fs::write(dir.join(file), format!("{frame}\n{body}{frame}\n")).expect("shot");
        }
    }
}

/// Inside an editor the title is written again only when the chat's state changes, not on
/// every turn of the spinner.
#[test]
fn a_still_title_does_not_change_while_the_agent_works() {
    let mut app = chat();
    app.activity = Activity::Thinking;
    let first = super::tab_title(&app, false);
    let turning = super::tab_title(&app, true);
    for _ in 0..4 {
        app.tick();
    }
    assert_eq!(super::tab_title(&app, false), first);
    assert_ne!(super::tab_title(&app, true), turning);
    app.activity = Activity::Idle;
    assert_ne!(super::tab_title(&app, false), first);
}

#[test]
fn resizing_reflows_the_rail_and_keeps_input_requests_visible() {
    let mut app = asked();
    app.sidebar_visible = true;
    for width in [132, 84, 83, 38, 76, 84, 131] {
        let rows = drawn(&mut app, width, 24);
        assert_eq!(app.sidebar_area.is_some(), width >= 84, "{width}");
        assert!(rows[1].contains("Needs input"), "{width}: {rows:?}");
        let content: String = rows
            .join("")
            .chars()
            .filter(|ch| ch.is_ascii_alphanumeric())
            .collect();
        assert!(content.contains("cargotestworkspace"), "{width}: {rows:?}");
        assert!(content.contains("allowonce") && content.contains("deny"));
    }
}

#[test]
fn a_meteor_never_writes_over_the_title() {
    let mut app = chat();
    app.activity = Activity::Thinking;
    for tick in 0..6 {
        app.frame = tick;
        let mut terminal = Terminal::new(TestBackend::new(80, 2)).unwrap();
        terminal
            .draw(|frame| {
                frame.buffer_mut().set_string(
                    0,
                    0,
                    "x".repeat(80),
                    ratatui::style::Style::default(),
                );
                super::thread::sky::draw(frame, frame.area(), &app);
            })
            .unwrap();
        assert!((0..80).all(|x| terminal.backend().buffer()[(x, 0)].symbol() == "x"));
    }
}

#[test]
fn a_zero_column_label_is_empty() {
    assert_eq!(super::text::wrap::clip("abc", 0), "");
}

#[test]
fn clicking_the_body_folds_the_open_entry_even_when_its_header_scrolled_away() {
    use crate::app::Entry;
    use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
    let mut app = test_app();
    app.provider_available = true;
    app.transcript.add_user("go");
    app.apply(ThreadEvent::Model(ModelEvent::Reasoning(format!(
        "{}last detail",
        "thinking line\n".repeat(60)
    ))));
    app.activity = Activity::Idle;
    let index = app
        .transcript
        .entries
        .iter()
        .position(|e| matches!(e, Entry::Reasoning { .. }))
        .unwrap();
    app.transcript.toggle(index - 1);
    app.transcript.toggle(index);
    let rows = drawn(&mut app, 80, 24);
    let row = rows
        .iter()
        .position(|r| r.contains("last detail"))
        .expect("body is visible");
    let column = app.transcript_area.unwrap().right() - 2;
    for kind in [
        MouseEventKind::Down(MouseButton::Left),
        MouseEventKind::Up(MouseButton::Left),
    ] {
        app.mouse(MouseEvent {
            kind,
            column,
            row: row as u16,
            modifiers: crossterm::event::KeyModifiers::NONE,
        });
    }
    assert!(matches!(
        app.transcript.entries[index],
        Entry::Reasoning { open: false, .. }
    ));
    assert!(matches!(
        app.transcript.entries[index - 1],
        Entry::Activity { open: true }
    ));
}
