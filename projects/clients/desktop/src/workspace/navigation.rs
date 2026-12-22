//! The center page, active inspector section and open picker.

use std::collections::HashSet;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Center {
    Chat,
    Artifacts,
    Customize,
    Settings,
    /// The project's changes, file by file.
    Review,
    /// One file, read-only, as an editor shows it.
    File,
    /// Prompts the core runs on a timetable.
    Schedules,
    /// How the shown chat's work stands, as a page.
    Overview,
    /// The team that runs the shown chat's plan, as a graph.
    Team,
    /// The chats and projects put away.
    Archive,
}

/// The modules of the right column, in their default order top to bottom.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Right {
    Arbiter,
    /// How the shown chat's work stands: plan, team, tokens, context, changes, activity
    /// and its log.
    Overview,
    /// The team that runs the shown chat's plan, in rows.
    Team,
    Screenshots,
    Files,
    /// The files the shown chat's commands changed.
    Touched,
    Plan,
    Todo,
    /// The files the shown chat created and the pictures it showed.
    Outputs,
    /// What the shown chat changed, file by file; it opens the full review of the
    /// changes with the repository's branch, commit and push.
    Changes,
    /// Everything the shown chat runs in the background.
    Jobs,
    /// The files and pastes attached to the shown chat.
    Sources,
}

impl Right {
    pub const ALL: [Right; 12] = [
        Right::Arbiter,
        Right::Overview,
        Right::Team,
        Right::Screenshots,
        Right::Files,
        Right::Touched,
        Right::Plan,
        Right::Todo,
        Right::Outputs,
        Right::Changes,
        Right::Jobs,
        Right::Sources,
    ];

    /// The name the choices of folding and order are kept under.
    pub fn key(self) -> &'static str {
        match self {
            Self::Arbiter => "arbiter",
            Self::Overview => "overview",
            Self::Team => "team",
            Self::Screenshots => "screenshots",
            Self::Files => "files",
            Self::Touched => "touched",
            Self::Plan => "plan",
            Self::Todo => "todo",
            Self::Outputs => "outputs",
            Self::Changes => "changes",
            Self::Jobs => "jobs",
            Self::Sources => "sources",
        }
    }

    /// What the work itself is about stays open; the rest opens when asked.
    fn folded_at_first() -> HashSet<Right> {
        [
            Right::Arbiter,
            Right::Overview,
            Right::Screenshots,
            Right::Files,
            Right::Touched,
            Right::Sources,
        ]
        .into_iter()
        .collect()
    }

    /// The modules folded as the user left them, or at first start.
    pub fn folded_from(kept: Option<&[String]>) -> HashSet<Right> {
        match kept {
            Some(keys) => Self::ALL
                .into_iter()
                .filter(|module| keys.iter().any(|key| key == module.key()))
                .collect(),
            None => Self::folded_at_first(),
        }
    }
}

/// The model menu over the composer, and which of its submenus is open.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Picker {
    Mode,
    Access,
    /// The models over the model bar, with the effort at their foot.
    Model,
    /// The models list of Settings, for the model new chats start with.
    DefaultModel,
    /// The same list, for a subagent tier's model.
    Tier(dusk_protocol::config::ModelTier),
    /// The same list, for the model of the scheduled task being edited.
    Schedule,
}
