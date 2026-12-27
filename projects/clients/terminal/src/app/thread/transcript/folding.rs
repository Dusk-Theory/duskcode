//! Hide, reveal and navigate collapsible transcript entries.

use super::*;

impl Transcript {
    pub fn hide(&mut self, index: usize) {
        if let Some(key) = self.keys.get(index) {
            self.hidden.insert(*key);
            self.stamps[index] = next_stamp();
        }
    }

    pub fn is_hidden(&self, index: usize) -> bool {
        self.keys
            .get(index)
            .is_some_and(|key| self.hidden.contains(key))
    }

    /// A hidden entry opens like a folded one.
    pub fn is_foldable(&self, index: usize) -> bool {
        if self.is_hidden(index) {
            return true;
        }
        if self.is_folded_away(index) {
            return false;
        }
        match self.entries.get(index) {
            Some(Entry::User { text, .. }) => paste::has_pasted(text),
            entry => matches!(
                entry,
                Some(
                    Entry::Activity { .. }
                        | Entry::Reasoning { .. }
                        | Entry::Tool { .. }
                        | Entry::Summary { .. }
                        | Entry::Goal { .. }
                        | Entry::FromAgent { .. }
                        | Entry::Job { .. }
                )
            ),
        }
    }

    pub fn is_open(&self, index: usize) -> bool {
        self.entries.get(index).and_then(open_of) == Some(true)
    }

    pub fn toggle(&mut self, index: usize) {
        let Some(key) = self.keys.get(index) else {
            return;
        };
        self.stamps[index] = next_stamp();
        if self.hidden.remove(key) {
            return;
        }
        if let Some(open) = self.entries.get_mut(index).and_then(open_mut) {
            *open = !*open;
        }
    }

    /// Opens every thinking block, or folds them all when any is open.
    pub fn toggle_reasoning(&mut self) {
        let any_open = self
            .entries
            .iter()
            .any(|entry| matches!(entry, Entry::Reasoning { open: true, .. }));
        for (index, entry) in self.entries.iter_mut().enumerate() {
            let changed = match entry {
                Entry::Reasoning { open, .. } => {
                    *open = !any_open;
                    true
                }
                // What is opened has to show.
                Entry::Activity { open } if !any_open => {
                    *open = true;
                    true
                }
                _ => false,
            };
            if changed {
                self.stamps[index] = next_stamp();
            }
        }
    }

    /// The nearest entry before or after `from` that folds or offers something.
    pub fn next_foldable(&self, from: usize, forward: bool) -> Option<usize> {
        let stops = |index: &usize| {
            self.is_foldable(*index) || self.offers(*index) || self.has_keys(*index)
        };
        if forward {
            (from + 1..self.entries.len()).find(stops)
        } else {
            (0..from).rev().find(stops)
        }
    }

    pub fn last_foldable(&self) -> Option<usize> {
        (0..self.entries.len())
            .rev()
            .find(|&index| self.is_foldable(index) || self.offers(index) || self.has_keys(index))
    }
}

pub(super) fn open_of(entry: &Entry) -> Option<bool> {
    match entry {
        Entry::User { open, .. }
        | Entry::Activity { open }
        | Entry::Reasoning { open, .. }
        | Entry::Tool { open, .. }
        | Entry::Summary { open, .. }
        | Entry::Goal { open, .. }
        | Entry::FromAgent { open, .. }
        | Entry::Job { open, .. } => Some(*open),
        _ => None,
    }
}

pub(super) fn open_mut(entry: &mut Entry) -> Option<&mut bool> {
    match entry {
        Entry::User { open, .. }
        | Entry::Activity { open }
        | Entry::Reasoning { open, .. }
        | Entry::Tool { open, .. }
        | Entry::Summary { open, .. }
        | Entry::Goal { open, .. }
        | Entry::FromAgent { open, .. }
        | Entry::Job { open, .. } => Some(open),
        _ => None,
    }
}
