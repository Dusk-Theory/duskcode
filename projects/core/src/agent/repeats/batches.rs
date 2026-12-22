//! Exact repeats of complete read batches. Parallel reads can arrive in any
//! order. Keep multiplicity and raw output changes, even timestamps.
use std::collections::VecDeque;

#[derive(Default)]
pub(super) struct Batches {
    current: Option<Vec<u64>>,
    history: VecDeque<u64>,
    reviewed: bool,
}

impl Batches {
    pub fn begin(&mut self) {
        self.current = Some(Vec::new());
    }

    pub fn record(&mut self, signature: u64, reviewed: bool) {
        if let Some(batch) = &mut self.current {
            batch.push(signature);
            self.reviewed = reviewed;
        }
    }

    pub fn repeated(&mut self) -> bool {
        let Some(mut batch) = self.current.take() else {
            return false;
        };
        if batch.is_empty() {
            self.history.clear();
            return false;
        }
        batch.sort_unstable();
        if self.history.len() == 24 {
            self.history.pop_front();
        }
        self.history.push_back(super::hash(batch));
        let n = self.history.len();
        // Leave extra time for the judge. Reordering parallel calls can
        // prevent the sequential cycle rule from ever requesting a review.
        (1..=4).any(|period| {
            let span = if self.reviewed {
                (period * 4).max(6)
            } else {
                (period * 6).max(12)
            };
            n >= span && (n - span + period..n).all(|i| self.history[i] == self.history[i - period])
        })
    }
}
