/// What an agent is doing at this moment, as a word for any client to show; a tool
/// is told by its name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentActivity {
    Thinking,
    Writing,
    Searching,
    Reading,
    Planning,
    Running,
}

impl AgentActivity {
    pub fn of_tool(name: &str) -> AgentActivity {
        let has = |words: &[&str]| words.iter().any(|word| name.contains(word));
        if has(&["search", "grep", "find", "glob"]) {
            Self::Searching
        } else if has(&["read", "fetch", "open", "load", "navigate", "snapshot"]) {
            Self::Reading
        } else if has(&["write", "edit", "plan", "task", "remember", "name"]) {
            Self::Planning
        } else {
            Self::Running
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Thinking => "thinking",
            Self::Writing => "writing",
            Self::Searching => "searching",
            Self::Reading => "reading",
            Self::Planning => "planning",
            Self::Running => "running",
        }
    }
}
