//! The model's text going round: one piece written again and again, as a model that
//! lost its way does, burning the output cap on a loop no tool rule sees. As Gemini CLI
//! does, the streamed answer is read in 50-character pieces, each piece's places kept,
//! and a piece that comes back `limits.text_loop_repeats` times close together (on
//! average within `MAX_GAP` characters of the one before) is a loop when what lies
//! between its places is mostly the same too: a list of paths or links that share a
//! long start says something new after each. Only places that do not overlap count, so
//! a run of one character or a short pattern is a loop only once it is ten pieces long.
//!
//! The prose rule excludes structured text: code (inside a fence or indented),
//! tables, lists, headings, quotes and rules. Such a line also forgets what came
//! before it, so items of a list or rows of a table never add up to a loop with the
//! prose around them. Only the place of a line's start decides what it is, so a line is
//! held back until its first few characters are known.
//!
//! What the model wrote is untrusted and may be long: everything kept is bounded, and
//! nothing here can fail on any text.

use std::collections::{HashMap, VecDeque};

use super::hash;

/// Characters a piece holds.
pub const CHUNK: usize = 50;
/// The most a piece may on average move from one return to the next and still count as
/// close together: a paragraph of up to five pieces said again and again.
const MAX_GAP: usize = 5 * CHUNK;
/// Characters of a line, after its indent, that tell what kind of line it is.
const DECIDE_CHARS: usize = 8;
/// A line's start held back at most: an indent this long is code anyway.
const MAX_HELD: usize = 64;
/// Characters read between two sweeps of places too old to matter.
const SWEEP_EVERY: usize = 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Line {
    Prose,
    Skipped,
}

// Exact periodicity is a separate, conservative backstop for structured output.
// A bounded suffix and a prefix table keep the cost linear even on a single long line.
const TAIL: usize = 8192;

fn period(chars: &[char]) -> usize {
    let mut prefix = vec![0; chars.len()];
    for i in 1..chars.len() {
        let mut j = prefix[i - 1];
        while j > 0 && chars[i] != chars[j] {
            j = prefix[j - 1];
        }
        if chars[i] == chars[j] {
            j += 1;
        }
        prefix[i] = j;
    }
    chars.len() - prefix[chars.len() - 1]
}

pub struct Chant {
    tail: VecDeque<char>,
    items: VecDeque<(u64, usize)>,
    line_start: usize,
    /// Times a piece must come back to make a loop.
    repeats: usize,
    /// The start of the line being written, until its kind is known.
    held: String,
    /// The kind of the line being written, once known.
    line: Option<Line>,
    fence: Option<char>,
    /// The newest prose characters, at most a piece.
    piece: VecDeque<char>,
    /// Where each piece started, its newest `repeats` places, by the piece's hash.
    places: HashMap<u64, VecDeque<usize>>,
    /// The newest prose characters with their places, as far back as a loop reaches.
    recent: VecDeque<(usize, char)>,
    /// Characters of the answer read so far.
    read: usize,
    /// Prose characters read so far.
    fed: usize,
    /// Where the answer should be cut, once it went round.
    cut: Option<usize>,
}

impl Chant {
    pub fn new(repeats: u32) -> Self {
        Self {
            repeats: usize::try_from(repeats).unwrap_or(usize::MAX).max(2),
            tail: VecDeque::new(),
            items: VecDeque::new(),
            line_start: 0,
            held: String::new(),
            line: None,
            fence: None,
            piece: VecDeque::with_capacity(CHUNK + 1),
            places: HashMap::new(),
            recent: VecDeque::new(),
            read: 0,
            fed: 0,
            cut: None,
        }
    }

    /// Reads the next part of the answer; true once it went round, the first time.
    pub fn push(&mut self, text: &str) -> bool {
        if self.cut.is_some() {
            return false;
        }
        for c in text.chars() {
            self.char(c);
            if self.tail.len() == TAIL {
                self.tail.pop_front();
            }
            self.tail.push_back(c);
            if self.tail.len() == TAIL && self.read.is_multiple_of(TAIL / 4) && self.cut.is_none() {
                let span = period(self.tail.make_contiguous());
                if span <= TAIL / self.repeats.max(8) {
                    self.cut = Some(self.read - TAIL + span);
                }
            }
            if self.cut.is_some() {
                return true;
            }
        }
        false
    }

    /// The characters of the answer to keep once it went round: up to the second time
    /// the piece came, so what it said is there once.
    pub fn cut(&self) -> Option<usize> {
        self.cut
    }

    fn char(&mut self, c: char) {
        let at = self.read;
        self.read += 1;
        if c == '\n' {
            if self.line.is_none() {
                self.decide(true);
            }
            if self.line == Some(Line::Prose) {
                self.prose(c, at);
            }
            self.list_item(at);
            self.line_start = self.read;
            self.held.clear();
            self.line = None;
            return;
        }
        match self.line {
            Some(Line::Prose) => self.prose(c, at),
            Some(Line::Skipped) => {}
            None => {
                self.held.push(c);
                self.decide(false);
                if self.line == Some(Line::Prose) {
                    // The held start was not read yet; it ends at `at`.
                    let held = std::mem::take(&mut self.held);
                    let first = at + 1 - held.chars().count();
                    for (i, c) in held.chars().enumerate() {
                        self.prose(c, first + i);
                        if self.cut.is_some() {
                            return;
                        }
                    }
                }
            }
        }
    }

    // A block of titles can recur with fresh numbering and a few insertions.
    // Require distinct repeats so checklists with identical rows stay intact.
    fn list_item(&mut self, end: usize) {
        let len = end - self.line_start;
        if self.fence.is_some() || self.line != Some(Line::Skipped) || len > 512 {
            self.items.clear();
            return;
        }
        let line: String = self.tail.range(self.tail.len() - len..).collect();
        let marker = line.trim_start_matches(|c: char| c.is_ascii_digit());
        let Some((prefix, body)) = marker.split_once(' ') else {
            self.items.clear();
            return;
        };
        let valid = if marker.len() == line.len() {
            matches!(prefix, "-" | "*" | "+" | "•")
        } else {
            matches!(prefix, "." | ")")
        };
        if !valid || body.trim().is_empty() {
            self.items.clear();
            return;
        }
        if self.items.len() == 128 {
            self.items.pop_front();
        }
        self.items.push_back((hash(body.trim()), self.line_start));
        let width = self.repeats.saturating_mul(4).div_ceil(5).max(8);
        let Some(start) = self.items.len().checked_sub(width) else {
            return;
        };
        let mut duplicates = Vec::new();
        let mut first = None;
        for &(key, offset) in self.items.range(start..) {
            if !duplicates.contains(&key) && self.items.range(..start).any(|&(old, _)| old == key) {
                first.get_or_insert(offset);
                duplicates.push(key);
            }
        }
        if duplicates.len() * 4 >= width * 3 {
            self.cut = first;
        }
    }

    /// Tells the kind of the line held, when its start says it or it `ended`.
    fn decide(&mut self, ended: bool) {
        let held = self.held.as_str();
        let rest = held.trim_start();
        let indent = held.len() - rest.len();
        // Wait for the marker in both directions. Classifying the very first
        // backtick as prose (or as code inside a fence) loses the delimiter.
        if !ended && matches!(rest, "" | "`" | "``" | "~" | "~~") && indent < 4 {
            return;
        }
        let fence = indent < 4 && (rest.starts_with("```") || rest.starts_with("~~~"));
        let known = ended || rest.chars().count() >= DECIDE_CHARS || held.len() >= MAX_HELD;
        let kind = if fence {
            let marker = rest.chars().next();
            if self.fence.is_none() {
                self.fence = marker;
            } else if self.fence == marker {
                self.fence = None;
            }
            Line::Skipped
        } else if self.fence.is_some() || held.starts_with('\t') || indent >= 4 {
            Line::Skipped
        } else if rest.is_empty() {
            if !known {
                return;
            }
            Line::Prose
        } else if structured(rest) {
            Line::Skipped
        } else if rest.chars().all(rule_char) {
            // A rule, or a line of marks still to tell.
            if !known {
                return;
            }
            Line::Skipped
        } else if !known && could_be_list(rest) {
            return;
        } else {
            Line::Prose
        };
        if kind == Line::Skipped && self.fence.is_none() || fence {
            self.forget();
        }
        self.line = Some(kind);
    }

    fn forget(&mut self) {
        self.piece.clear();
        self.places.clear();
        self.recent.clear();
    }

    fn prose(&mut self, c: char, at: usize) {
        self.piece.push_back(c);
        if self.piece.len() > CHUNK {
            self.piece.pop_front();
        }
        if self.recent.len() > self.reach().saturating_add(CHUNK) {
            self.recent.pop_front();
        }
        self.recent.push_back((at, c));
        self.fed += 1;
        if self.fed.is_multiple_of(SWEEP_EVERY) {
            self.sweep(at);
        }
        if self.piece.len() < CHUNK {
            return;
        }
        let start = at + 1 - CHUNK;
        let key = hash(&self.piece);
        let places = self.places.entry(key).or_default();
        // Only places that do not overlap count: inside a run of one character, or of a
        // short pattern, every piece is the same one place later, and a long hash, a
        // rule after a word or a bar of blocks is no loop.
        if places.back().is_some_and(|last| start < last + CHUNK) {
            return;
        }
        places.push_back(start);
        if places.len() > self.repeats {
            places.pop_front();
        }
        if places.len() < self.repeats {
            return;
        }
        let (Some(&first), Some(&last), Some(&second)) =
            (places.front(), places.back(), places.get(1))
        else {
            return;
        };
        let close = last.saturating_sub(first) <= MAX_GAP * (self.repeats - 1);
        if close
            && self
                .places
                .get(&key)
                .is_some_and(|places| self.spans_alike(places))
        {
            self.cut = Some(second);
        }
    }

    /// Whether most of the text between `places` of a piece that came back is the same:
    /// a loop says one thing again, a list says a new thing after a shared start.
    fn spans_alike(&self, places: &VecDeque<usize>) -> bool {
        let spans: Vec<String> = places
            .iter()
            .zip(places.iter().skip(1))
            .map(|(from, to)| self.text(*from, *to))
            .collect();
        let Some(newest) = spans.last() else {
            return false;
        };
        let alike = spans.iter().filter(|span| *span == newest).count();
        alike * 2 > spans.len()
    }

    /// The prose characters kept from place `from` up to `to`.
    fn text(&self, from: usize, to: usize) -> String {
        let start = self.recent.partition_point(|(at, _)| *at < from);
        let end = self.recent.partition_point(|(at, _)| *at < to);
        self.recent.range(start..end).map(|(_, c)| *c).collect()
    }

    /// Characters a loop may span: its places on average `MAX_GAP` apart.
    fn reach(&self) -> usize {
        MAX_GAP.saturating_mul(self.repeats)
    }

    /// Forgets pieces too far back to make a loop with anything still to come.
    fn sweep(&mut self, at: usize) {
        let reach = self.reach();
        self.places
            .retain(|_, places| places.back().is_some_and(|last| last + reach >= at));
    }
}

/// A table row, a heading, a quote or a list item, by its start after the indent.
fn structured(rest: &str) -> bool {
    if rest.starts_with(['|', '#', '>']) {
        return true;
    }
    let mut chars = rest.chars();
    match chars.next() {
        Some('-' | '*' | '+' | '•') => chars.next() == Some(' '),
        Some(c) if c.is_ascii_digit() => {
            let after = rest.trim_start_matches(|c: char| c.is_ascii_digit());
            after.starts_with(". ") || after.starts_with(") ")
        }
        _ => false,
    }
}

/// Whether more of the line could still make it a numbered item: digits so far, then
/// maybe the mark.
fn could_be_list(rest: &str) -> bool {
    let after = rest.trim_start_matches(|c: char| c.is_ascii_digit());
    after.len() < rest.len() && matches!(after, "" | "." | ")")
}

fn rule_char(c: char) -> bool {
    matches!(c, '-' | '_' | '=' | '*' | '+' | '~') || ('\u{2500}'..='\u{257f}').contains(&c)
}

/// What the model reads when its answer was cut for going round.
pub fn note(repeats: u32) -> String {
    format!(
        "[Your last answer was cut for repetition (threshold {repeats}). Start fresh. Give a concise answer. For an inventory without a verified index, give at most eight distinct, certain examples and mark it partial. Respect any explicit count or supplied list.]"
    )
}
