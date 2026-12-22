//! Project changed log items into display entries and retain their open state.

use super::*;

impl Transcript {
    /// Draws every entry again, as when the look of all of them changed.
    pub(super) fn redraw_all(&mut self) {
        self.reproject(0);
    }

    /// Draws again the entries of the items that changed or came since the last time.
    pub(super) fn sync(&mut self) {
        let items = self.log.items.len();
        let mut from = self.log.take_changed().unwrap_or(items);
        // Items that came since are drawn too.
        from = from.min(self.starts.len());
        let skills_changed = self.skills != self.log.skill_changes;
        if skills_changed {
            // A change shows under its step: draw again from the first step whose
            // changes differ, or the end.
            let changed = self
                .log
                .skill_changes
                .iter()
                .filter(|change| !self.skills.contains(change))
                .chain(
                    self.skills
                        .iter()
                        .filter(|change| !self.log.skill_changes.contains(change)),
                )
                .filter_map(|change| self.step_of(&change.call_id))
                .min()
                .unwrap_or(items);
            from = from.min(changed);
            self.skills = self.log.skill_changes.clone();
        }
        if from < items || self.starts.len() != items || skills_changed {
            self.reproject(from);
        }
    }

    pub(super) fn step_of(&self, call_id: &str) -> Option<usize> {
        self.log
            .items
            .iter()
            .position(|item| matches!(item, Item::Tool(tool) if tool.call_id == call_id))
    }

    /// Draws the entries of item `from` and every item after it again; open entries stay
    /// open.
    pub(super) fn reproject(&mut self, from: usize) {
        let end = self.entries.len() - self.orphans;
        let cut = self.starts.get(from).copied().unwrap_or(end).min(end);
        let mut open: HashMap<Key, bool> = HashMap::new();
        for (key, entry) in self.keys[cut..].iter().zip(&self.entries[cut..]) {
            if let Some(was) = open_of(entry) {
                open.insert(*key, was);
            }
        }
        self.entries.truncate(cut);
        self.keys.truncate(cut);
        self.items.truncate(cut);
        self.stamps.truncate(cut);
        self.starts.truncate(from);
        for index in from..self.log.items.len() {
            self.starts.push(self.entries.len());
            self.project(index, &open);
        }
        // A change whose step is not in the chat shows at its end.
        let orphans: Vec<Entry> = self
            .log
            .skill_changes
            .iter()
            .filter(|change| self.step_of(&change.call_id).is_none())
            .map(skill_entry)
            .collect();
        self.orphans = orphans.len();
        let last = self.log.items.len().saturating_sub(1);
        for entry in orphans {
            let Entry::Skill { id, .. } = entry else {
                continue;
            };
            self.put(Key::Skill(id), last, entry, &open);
        }
    }

    fn put(&mut self, key: Key, item: usize, mut entry: Entry, open: &HashMap<Key, bool>) {
        if let (Some(was), Some(now)) = (open.get(&key), open_mut(&mut entry)) {
            *now = *was;
        }
        self.entries.push(entry);
        self.keys.push(key);
        self.items.push(item);
        self.stamps.push(next_stamp());
    }

    /// A step: after an activity line when it starts a run.
    fn put_step(&mut self, id: u64, item: usize, entry: Entry, open: &HashMap<Key, bool>) {
        let in_run = matches!(
            self.entries.last(),
            Some(Entry::Activity { .. } | Entry::Reasoning { .. } | Entry::Tool { .. })
        );
        if !in_run {
            let activity = Entry::Activity { open: false };
            self.put(Key::Item(id, Part::Activity), item, activity, open);
        }
        let part = match entry {
            Entry::Reasoning { .. } => Part::Thinking,
            _ => Part::Main,
        };
        self.put(Key::Item(id, part), item, entry, open);
    }

    /// The entries of the item at `index`.
    fn project(&mut self, index: usize, open: &HashMap<Key, bool>) {
        let id = self.log.id(index);
        let main = Key::Item(id, Part::Main);
        let entry = match &self.log.items[index] {
            Item::User { text, answered, .. } => Entry::User {
                text: text.clone(),
                open: false,
                answered: answered.clone(),
            },
            Item::Agent {
                thread_id, text, ..
            } => {
                let from = thread_id.clone().unwrap_or_default();
                match self.asker.as_ref() == Some(&from) {
                    true => Entry::User {
                        text: text.clone(),
                        open: false,
                        answered: Vec::new(),
                    },
                    false => Entry::FromAgent {
                        open: text.lines().count() <= OPEN_AGENT_LINES,
                        thread_id: from,
                        text: text.clone(),
                    },
                }
            }
            Item::Job(result) => Entry::Job {
                result: job_shown(result),
                open: false,
            },
            Item::Assistant { text, reasoning } => {
                let (text, reasoning) = (text.clone(), reasoning.clone());
                if !reasoning.is_empty() {
                    let thinking = Entry::Reasoning {
                        text: reasoning,
                        open: false,
                    };
                    self.put_step(id, index, thinking, open);
                }
                // Models often open with blank lines; a new block does not need them.
                let text = text.trim_start();
                if !text.is_empty() {
                    self.put(main, index, Entry::Answer(text.to_owned()), open);
                }
                return;
            }
            Item::Summary(text) => Entry::Summary {
                text: text.clone(),
                open: false,
            },
            Item::Goal(evaluation) => Entry::Goal {
                evaluation: evaluation.clone(),
                open: false,
            },
            Item::Tool(tool) => {
                let (tool, call_id) = (tool.clone(), tool.call_id.clone());
                let step = Entry::Tool {
                    tool,
                    pictures: Vec::new(),
                    open: false,
                };
                self.put_step(id, index, step, open);
                let changes: Vec<Entry> = self
                    .log
                    .skill_changes_of(&call_id)
                    .map(skill_entry)
                    .collect();
                for change in changes {
                    let Entry::Skill { id, .. } = change else {
                        continue;
                    };
                    self.put(Key::Skill(id), index, change, open);
                }
                return;
            }
            Item::Block(block) => Entry::Block(block.clone()),
            Item::Suggestion(card) => Entry::Suggestion(card.clone()),
            Item::Proposal { proposal, state } => Entry::Proposal {
                proposal: proposal.clone(),
                state: state.clone(),
            },
            Item::Run(_) => {
                let seen = now_ms();
                let Some(card) = self.log.run_card(index, seen) else {
                    return;
                };
                Entry::Run { card, seen }
            }
            // A picture `display_image` showed stays with its step.
            Item::Image {
                card,
                call_id: Some(call_id),
                aside: false,
            } => {
                let card = card.clone();
                let step = self.entries.iter().rposition(
                    |entry| matches!(entry, Entry::Tool { tool, .. } if tool.call_id == *call_id),
                );
                if let Some(step) = step
                    && let Entry::Tool { pictures, .. } = &mut self.entries[step]
                    && !pictures.iter().any(|shown| shown.id == card.id)
                {
                    pictures.push(card);
                    self.stamps[step] = next_stamp();
                }
                return;
            }
            // Sounds, and pictures the model took to see, are not drawn here.
            Item::Image { .. } | Item::Audio(_) => return,
            Item::Notice(text) => Entry::Notice {
                text: text.clone(),
                tone: Tone::Info,
            },
            Item::Error(text) => Entry::Notice {
                text: text.clone(),
                tone: Tone::Error,
            },
            Item::Local(Local { run: Some(run), .. }) => Entry::Command(run.clone()),
            Item::Local(local) => Entry::Notice {
                text: local.text.clone(),
                tone: local.tone,
            },
        };
        self.put(main, index, entry, open);
    }
}
