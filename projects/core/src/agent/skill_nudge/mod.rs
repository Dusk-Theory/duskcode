//! When to suggest improving a skill (`limits.skill_nudges`). The core notices that a
//! skill in use fell short: the user corrected the agent or asked it to remember a rule
//! right after the skill was used, or the same error came back while it was in use. The
//! turn then carries one short note, said last at each of its steps, that asks the model
//! to propose a small fix once the task is done. One automatic note per skill per chat; it stops
//! once the model takes it up.

mod signals;
#[cfg(test)]
mod tests;

use std::collections::HashSet;

pub use signals::{Signal, correction, feedback_text, named_skills, recent_skills};

/// The skill that edits skills; the note points to it.
pub const EVOLVE: &str = "skill-evolve";

/// Skills that write skills: a note about them would only loop.
pub fn is_editor(name: &str) -> bool {
    name == EVOLVE || name == "skill-creator"
}

/// Whether the agent may edit the skill: the user's own, or a built-in or store one that
/// a release or the store would replace.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Editable {
    Own,
    Replaced,
}

/// The note due in a turn.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Due {
    turn: String,
    skill: String,
    note: String,
    managed: bool,
}

/// Kept per chat for as long as its agent runs.
#[derive(Debug, Default)]
pub struct Nudges {
    /// Skills a note was given for in this chat; each gets one.
    given: HashSet<String>,
    requested: HashSet<String>,
    verify_turn: Option<String>,
    due: Option<Due>,
    /// Skills in use in the turn at hand, newest first: those the work before it loaded,
    /// then those it loads.
    in_use: Vec<String>,
    /// A correction may name a skill before its first load in this chat.
    pending: Option<(Signal, String)>,
    // Fingerprints only. Never put command lines or their output into a skill note.
    checks: std::collections::HashMap<u64, bool>,
    steps: HashSet<u64>,
    reviewed: bool,
}

impl Nudges {
    /// A turn starts: `recent` are the skills the work before it loaded, newest first.
    pub fn begin(&mut self, turn: &str, recent: Vec<String>) {
        if self.due.as_ref().is_some_and(|due| due.turn != turn) {
            self.due = None;
        }
        self.requested.clear();
        self.verify_turn = None;
        self.checks.clear();
        self.steps.clear();
        self.reviewed = false;
        self.in_use = recent;
        self.pending = None;
    }

    /// Only a real foreground check with an exit status counts. A passing
    /// retry of the same check is evidence even after a single failure.
    pub fn checked(
        &mut self,
        turn: &str,
        command: &str,
        success: bool,
        enabled: impl FnOnce() -> bool,
    ) {
        use std::hash::{DefaultHasher, Hash, Hasher};
        if self.reviewed || self.due.is_some() {
            return;
        }
        let mut hash = DefaultHasher::new();
        command.trim().hash(&mut hash);
        let id = hash.finish();
        if self.steps.len() < 256 {
            self.steps.insert(id);
        }
        if self.checks.len() >= 256 && !self.checks.contains_key(&id) {
            return;
        }
        if !crate::state::is_skill_check(command) {
            return;
        }
        let recovered = self.checks.insert(id, success) == Some(false);
        if !success || (!recovered && self.steps.len() < 3) || !enabled() {
            return;
        }
        self.reviewed = true;
        let evidence = if recovered {
            "A previously failing check just passed."
        } else {
            "A multi-step workflow passed a check."
        };
        self.due = Some(Due {
            turn: turn.into(),
            skill: EVOLVE.into(),
            managed: false,
            note: format!(
                "[skill check] {evidence} Finish the task first. If you verified a reusable non-obvious technique, load skill-evolve. Check existing skills, correct the closest editable one or create a focused skill if none fits. Include the failure symptom, verified method and regression check. Never save raw output, secrets, or one-off project details. Skip routine successes."
            ),
        });
    }

    pub fn remember_cue(&mut self, signal: Signal, text: &str) {
        self.pending = Some((
            signal,
            text.chars().take(600).collect::<String>().to_lowercase(),
        ));
    }

    pub fn take_cue(&mut self, skill: &str) -> Option<Signal> {
        if self.due.is_some() || !self.may_raise(skill) {
            return None;
        }
        let (_, text) = self.pending.as_ref()?;
        if !text
            .split(|c: char| !dusk_protocol::config::is_name_char(c) && c != '/')
            .any(|token| token.trim_start_matches('/').eq_ignore_ascii_case(skill))
        {
            return None;
        }
        self.pending.take().map(|(signal, _)| signal)
    }

    /// The model loaded `skill` in this turn.
    pub fn use_skill(&mut self, skill: &str) {
        self.in_use.retain(|known| known != skill);
        self.in_use.insert(0, skill.to_owned());
    }

    /// The skills in use, newest first.
    pub fn in_use(&self) -> Vec<String> {
        self.in_use.clone()
    }

    pub fn request_review(&mut self, names: &[String]) {
        self.requested.extend(names.iter().cloned());
    }

    /// Whether a note about `skill` may still be given in this chat.
    pub fn may_raise(&self, skill: &str) -> bool {
        !is_editor(skill) && (self.requested.contains(skill) || !self.given.contains(skill))
    }

    /// Makes a note about `skill` due for the rest of `turn`. Refused when the chat had
    /// one for that skill, or the turn has one already: one at a time is enough.
    pub fn raise(&mut self, turn: &str, skill: &str, signal: Signal, editable: Editable) -> bool {
        let busy = self.due.as_ref().is_some_and(|due| due.turn == turn);
        if busy || !self.may_raise(skill) {
            return false;
        }
        self.requested.clear();
        self.given.insert(skill.to_owned());
        self.due = Some(Due {
            turn: turn.to_owned(),
            skill: skill.to_owned(),
            note: note(skill, signal, editable),
            managed: editable == Editable::Replaced,
        });
        true
    }

    /// The note for a step of `turn`, while one is due.
    pub fn note(&mut self, turn: &str) -> Option<String> {
        if self.verify_turn.as_deref() == Some(turn) {
            self.verify_turn = None;
            return Some("[skill verification] Read only. Reload the saved skill once with load_skill. Compare its steps to the verified case. If reload fails, report that verification failed. Do not retry unchanged calls.".into());
        }
        self.due
            .as_ref()
            .filter(|due| due.turn == turn)
            .map(|due| due.note.clone())
    }

    // Reading the editor is not itself a change. Keep the target across
    // further tool calls without asking the model to reload the editor.
    pub fn review_loaded(&mut self, turn: &str) {
        self.reviewed = true;
        self.pending = None;
        if let Some(due) = self.due.as_mut().filter(|d| d.turn == turn) {
            if due.managed {
                return;
            }
            let target = if due.skill == EVOLVE {
                "the closest relevant skill"
            } else {
                &due.skill
            };
            due.note = format!(
                "[skill check] Read {target} before editing. Patch only a verified gap. If no skill fits a reproducible technique, create one focused skill. Never rewrite managed skills. Skip routine details and secrets. If nothing needs changing, finish normally."
            );
        }
    }

    pub fn changed(&mut self, skill: &str, saved: bool) {
        if let Some(due) = &self.due
            && (due.skill == skill || due.skill == EVOLVE)
            && !due.managed
            && saved
        {
            self.verify_turn = Some(due.turn.clone());
        }
        if self
            .due
            .as_ref()
            .is_none_or(|d| d.skill == skill || d.skill == EVOLVE)
        {
            self.settle();
        }
    }

    /// The target changed, or the turn ended.
    pub fn settle(&mut self) {
        self.reviewed = true;
        self.pending = None;
        self.due = None;
    }

    /// A change to `skill` made in this chat counts as its note: none is given after.
    pub fn mark_given(&mut self, skill: &str) {
        self.given.insert(skill.to_owned());
    }

    /// The skill the due note is about.
    #[cfg(test)]
    pub fn due_skill(&self, turn: &str) -> Option<&str> {
        self.due
            .as_ref()
            .filter(|due| due.turn == turn)
            .map(|due| due.skill.as_str())
    }
}

/// The note itself: why, and what to do once the task is done.
fn note(skill: &str, signal: Signal, editable: Editable) -> String {
    let why = match signal {
        Signal::Corrected => format!("The user corrected you right after skill {skill} was used."),
        Signal::Remember => {
            format!("The user asked you to remember a rule right after skill {skill} was used.")
        }
        Signal::RepeatedError(count) => {
            format!("The same error came back {count} times while skill {skill} was in use.")
        }
    };
    let what = match editable {
        Editable::Own => format!(
            "load {EVOLVE}, read the current instructions and make the smallest edit to {skill}; the user sees the diff and \
             can undo it"
        ),
        Editable::Replaced => format!(
            "do not edit it, an update replaces it: end your answer with one line, \
             \"Skill {skill} could say: ...\""
        ),
    };
    format!(
        "[skill check] {why} Not now: finish the task first. Then, if {skill} misses this or \
         says it wrongly, {what}. If it is fine, say nothing about it."
    )
}
