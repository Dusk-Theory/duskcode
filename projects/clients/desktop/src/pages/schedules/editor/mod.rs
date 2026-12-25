//! The window that makes or changes a scheduled task: the project or none, the
//! instructions, the model, picked from the list the chat's own menu shows, how it
//! repeats, and under that the choice the repeat needs: a date, an interval, a day or
//! days, and a time typed in or picked from a list.

mod calendar;
mod draft;
mod pickers;
use crate::ui::Reported;
use crate::ui::elevation::{Elevation, Level};
use calendar::{date_name, day_chips, time_field};
use chrono::{Days, Local, NaiveTime, TimeZone};
pub use draft::draft_of;
use draft::{clock_of, draft};
use dusk_protocol::project::{
    Clock, DAY_NAMES, Repeat, RepeatKind, Schedule, ScheduleDraft, WEEKDAYS, interval_name,
};
use gpui_kit::{
    component::{
        ActiveTheme, IconName,
        button::{Button, ButtonVariants},
        input::{Input, InputState, Textarea, TextareaState},
        switch::Switch,
    },
    prelude::FluentBuilder,
    *,
};
pub use pickers::chosen_matches;
use pickers::{choice, model_picker, picker};

use crate::{
    modal::Modal,
    pages::{
        chat::model_menu::models_query,
        settings::{default_model::models_list, tiers::first_row},
    },
    ui::{
        Type,
        controls::{Fit, Height},
        widgets,
    },
    workspace::{Picker, Workspace},
};

/// The project choice of a task that runs without one, where chats without one work.
pub const NO_PROJECT: &str = "No project";
/// The model choice of a task that runs with the model new chats start with.
const CHOSEN: &str = "The chosen model";

const KINDS: [(RepeatKind, &str); 7] = [
    (RepeatKind::Once, "Once"),
    (RepeatKind::Interval, "Interval"),
    (RepeatKind::Daily, "Every day"),
    (RepeatKind::Weekdays, "Weekdays"),
    (RepeatKind::Weekends, "Weekends"),
    (RepeatKind::Weekly, "Every week"),
    (RepeatKind::Custom, "Custom"),
];

const INTERVALS: [u32; 9] = [15, 30, 60, 120, 180, 360, 720, 1440, 2880];

/// Which list is open over the editor.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Menu {
    Project,
    Repeat,
    Interval,
    Day,
    Date,
    Time,
}

pub struct Editor {
    pub id: Option<String>,
    pub project_id: Option<String>,
    pub prompt: Entity<TextareaState>,
    pub kind: RepeatKind,
    pub interval: u32,
    /// For a weekly task, 0 for Monday.
    pub day: u8,
    /// For a custom task, bit 0 for Monday.
    pub days: u8,
    /// For a single run, days from today.
    pub date: u64,
    pub time: Entity<InputState>,
    pub enabled: bool,
    /// `provider/model`; `None` runs with the chosen one.
    pub model: Option<String>,
    pub menu: Option<Menu>,
}

pub fn render(ws: &Workspace, cx: &mut Context<Workspace>) -> Div {
    let Some(Modal::Schedule(editor)) = &ws.modal else {
        return div();
    };
    let muted = cx.theme().muted_foreground;
    let label = |text: &'static str| div().small().text_color(muted).child(text);
    let project = match &editor.project_id {
        None => NO_PROJECT.to_owned(),
        Some(id) => ws
            .projects
            .iter()
            .find(|project| &project.id == id)
            .map_or("a removed project".to_owned(), |project| {
                project.name.clone()
            }),
    };
    let mut projects = vec![choice(NO_PROJECT.to_owned(), |editor| {
        editor.project_id = None
    })];
    for listed in &ws.projects {
        let id = listed.id.clone();
        projects.push(choice(listed.name.clone(), move |editor| {
            editor.project_id = Some(id.clone())
        }));
    }
    let kind_name = KINDS
        .iter()
        .find(|(kind, _)| *kind == editor.kind)
        .map_or("", |(_, name)| *name);
    let mut when = div()
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap_2()
        .child(picker(
            "schedule-repeat",
            kind_name.to_owned(),
            Menu::Repeat,
            editor.menu,
            KINDS
                .iter()
                .map(|(kind, name)| {
                    let kind = *kind;
                    choice(name.to_string(), move |editor| editor.kind = kind)
                })
                .collect(),
            cx,
        ));
    match editor.kind {
        RepeatKind::Once => {
            when = when.child(picker(
                "schedule-date",
                date_name(editor.date),
                Menu::Date,
                editor.menu,
                (0..14)
                    .map(|offset| choice(date_name(offset), move |editor| editor.date = offset))
                    .collect(),
                cx,
            ));
        }
        RepeatKind::Interval => {
            when = when.child(picker(
                "schedule-interval",
                format!("Every {}", interval_name(editor.interval)),
                Menu::Interval,
                editor.menu,
                INTERVALS
                    .iter()
                    .map(|&minutes| {
                        choice(format!("Every {}", interval_name(minutes)), move |editor| {
                            editor.interval = minutes
                        })
                    })
                    .collect(),
                cx,
            ));
        }
        RepeatKind::Weekly => {
            when = when.child(picker(
                "schedule-day",
                format!("on {}", DAY_NAMES[usize::from(editor.day.min(6))]),
                Menu::Day,
                editor.menu,
                (0u8..7)
                    .map(|day| {
                        choice(DAY_NAMES[usize::from(day)].to_owned(), move |editor| {
                            editor.day = day
                        })
                    })
                    .collect(),
                cx,
            ));
        }
        RepeatKind::Custom => when = when.child(day_chips(editor.days, cx)),
        RepeatKind::Daily | RepeatKind::Weekdays | RepeatKind::Weekends => {}
    }
    if editor.kind != RepeatKind::Interval {
        when = when.child(time_field(editor, cx));
    }
    div()
        .flex()
        .flex_col()
        .gap_2()
        .p_5()
        .child(label("Project"))
        .child(picker(
            "schedule-project",
            project,
            Menu::Project,
            editor.menu,
            projects,
            cx,
        ))
        .child(div().h_2())
        .child(label(
            "Instructions: what the agent does each time, in a new chat",
        ))
        .child(Textarea::new(&editor.prompt).h(px(160.)))
        .child(div().h_2())
        .child(label("Model"))
        .child(model_picker(ws, editor, cx))
        .child(div().h_2())
        .child(label("Repeat"))
        .child(when)
        .child(div().h_2())
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_3()
                .child(
                    Switch::new("schedule-enabled")
                        .checked(editor.enabled)
                        .on_click(cx.listener(|ws, on: &bool, _, cx| {
                            crate::ui::reported::report("schedules.enable", cx);
                            let on = *on;
                            ws.edit_schedule(cx, move |editor| editor.enabled = on);
                        })),
                )
                .child(div().body().child(crate::i18n::UI_ON.get()))
                .child(div().flex_1())
                .child(
                    Button::new("schedule-cancel")
                        .fit(Height::Form)
                        .ghost()
                        .label(crate::i18n::UI_CANCEL.get())
                        .on_press(
                            "schedules.cancel",
                            cx.listener(|ws, _, _, cx| ws.close_modal(cx)),
                        ),
                )
                .child(
                    Button::new("schedule-save")
                        .fit(Height::Form)
                        .primary()
                        .label(crate::i18n::UI_SAVE.get())
                        .on_press(
                            "schedules.save",
                            cx.listener(|ws, _, _, cx| ws.submit_schedule(cx)),
                        ),
                ),
        )
}

impl Workspace {
    pub fn open_schedule_editor(
        &mut self,
        task: Option<Schedule>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let prompt_text = task.as_ref().map(|t| t.prompt.clone()).unwrap_or_default();
        let prompt = cx.new(|cx| {
            let mut state = TextareaState::new(window, cx)
                .placeholder(crate::i18n::UI_LOOK_THROUGH_THE_OPEN_ISSUES_AND_SUM.get());
            state.set_value(prompt_text, window, cx);
            state
        });
        let mut editor = Editor {
            id: None,
            project_id: self.selected_project().map(|project| project.id.clone()),
            prompt,
            kind: RepeatKind::Daily,
            interval: 60,
            day: 0,
            days: WEEKDAYS,
            date: 0,
            time: cx.new(|cx| InputState::new(window, cx).placeholder("09:00")),
            enabled: true,
            model: None,
            menu: None,
        };
        if self.providers.is_empty() {
            self.load_models(cx);
        }
        let mut time = Clock { hour: 9, minute: 0 };
        if let Some(task) = task {
            editor.id = Some(task.id);
            editor.project_id = task.project_id;
            editor.enabled = task.enabled;
            editor.model = task.model.clone();
            match task.repeat {
                Repeat::Once { at } => {
                    editor.kind = RepeatKind::Once;
                    if let Some(moment) = Local.timestamp_millis_opt(at).single() {
                        let days = (moment.date_naive() - Local::now().date_naive()).num_days();
                        editor.date = u64::try_from(days).unwrap_or(0);
                        time = clock_of(moment.time());
                    }
                }
                Repeat::Interval { minutes } => {
                    editor.kind = RepeatKind::Interval;
                    editor.interval = minutes;
                }
                Repeat::Daily { at } => (editor.kind, time) = (RepeatKind::Daily, at),
                Repeat::Weekdays { at } => (editor.kind, time) = (RepeatKind::Weekdays, at),
                Repeat::Weekends { at } => (editor.kind, time) = (RepeatKind::Weekends, at),
                Repeat::Weekly { day, at } => {
                    (editor.kind, editor.day, time) = (RepeatKind::Weekly, day, at);
                }
                Repeat::Custom { days, at } => {
                    (editor.kind, editor.days, time) = (RepeatKind::Custom, days, at);
                }
            }
        }
        editor.time.update(cx, |state, cx| {
            state.set_value(time.to_string(), window, cx)
        });
        self.modal = Some(Modal::Schedule(editor));
        cx.notify();
    }

    /// The model of the task being edited, as `provider/model`; empty for the chosen one.
    pub fn schedule_model(&self) -> String {
        match &self.modal {
            Some(Modal::Schedule(editor)) => editor.model.clone().unwrap_or_default(),
            _ => String::new(),
        }
    }

    /// A pick from the models list for the task being edited; `None` is the chosen model.
    pub fn set_schedule_model(&mut self, name: Option<String>, cx: &mut Context<Self>) {
        self.edit_schedule(cx, |editor| editor.model = name);
    }

    fn edit_schedule(&mut self, cx: &mut Context<Self>, edit: impl FnOnce(&mut Editor)) {
        if let Some(Modal::Schedule(editor)) = &mut self.modal {
            edit(editor);
        }
        cx.notify();
    }

    fn pick_schedule_time(&mut self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(Modal::Schedule(editor)) = &mut self.modal {
            editor.menu = None;
            editor
                .time
                .update(cx, |state, cx| state.set_value(text, window, cx));
        }
        cx.notify();
    }

    /// Reads the editor into a draft and asks the core to keep it; the core checks it
    /// again and works out when it runs.
    fn submit_schedule(&mut self, cx: &mut Context<Self>) {
        let Some(Modal::Schedule(editor)) = &self.modal else {
            return;
        };
        let draft = match draft(editor, cx) {
            Ok(draft) => draft,
            Err(error) => {
                self.fail(error, cx);
                return;
            }
        };
        self.save_schedule(draft, cx);
    }
}
