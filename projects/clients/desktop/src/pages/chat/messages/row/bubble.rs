//! Measure user text and decide when the bubble needs the full line.

use super::*;

/// The widest a sent message stands.
pub(super) const SENT_WIDTH: f32 = 600.;
/// A sent message's bubble around its words: its padding and its border, each side.
const BUBBLE_EDGE: f32 = 16. + 1.;

/// The width a sent message's words have in its bubble, in a lane `reading_width` wide.
pub(super) fn bubble_room(reading_width: f32) -> f32 {
    reading_width.min(SENT_WIDTH) - 2. * BUBBLE_EDGE
}

/// Whether a line of `text`, as written, is wider than `room` in the chat's font, so its
/// words wrap. A letter the font lacks counts as wide as the font is tall.
pub(super) fn wraps(text: &str, room: f32, cx: &App) -> bool {
    let theme = cx.theme();
    let system = cx.text_system();
    let face = system.resolve_font(&font(theme.font_family.clone()));
    let size = theme.font_size;
    exceeds_width(text, room, |c| {
        f32::from(system.advance(face, size, c).map_or(size, |a| a.width))
    })
}

/// A long unbroken paste only needs measuring as far as the first wrap.
fn exceeds_width(text: &str, room: f32, mut advance: impl FnMut(char) -> f32) -> bool {
    text.lines().any(|line| {
        let mut width = 0.;
        line.chars().any(|c| {
            width += advance(c);
            width > room
        })
    })
}

/// Whether the markdown of `text` has a block whose rows find their height only once
/// their width is set: a list, a quote or a table. Told by how a line starts.
pub(super) fn wraps_late(text: &str) -> bool {
    text.lines().any(|line| {
        let line = line.trim();
        let after_digits = line.trim_start_matches(|c: char| c.is_ascii_digit());
        let numbered = after_digits.len() < line.len()
            && after_digits
                .strip_prefix(['.', ')'])
                .is_some_and(|rest| rest.starts_with([' ', '\t']));
        let bullet = line
            .strip_prefix(['-', '*', '+'])
            .is_some_and(|rest| rest.starts_with([' ', '\t']));
        // A table may omit its outside pipes. Recognize its delimiter row
        // without treating a command containing a pipe as a table.
        let table = line.starts_with(['-', ':'])
            && line.contains('|')
            && line.trim_end_matches('|').split('|').all(|cell| {
                let rule = cell.trim().trim_matches(':');
                !rule.is_empty() && rule.bytes().all(|b| b == b'-')
            });
        numbered || bullet || line.starts_with(['>', '|']) || table
    })
}

/// A message as one short line for a list: attachments by name, and an answer to the
/// agent's question as the answer alone.
#[cfg(test)]
mod tests {
    use super::{exceeds_width, sent, wraps_late};

    #[test]
    fn plain_messages_borrow_their_text_and_stop_at_the_first_wrap() {
        let text = "абвгд".repeat(2000);
        assert!(matches!(sent(&text).words, std::borrow::Cow::Borrowed(_)));
        let mut calls = 0;
        assert!(exceeds_width(&text, 30., |_| {
            calls += 1;
            10.
        }));
        assert_eq!(calls, 4);
        assert!(!exceeds_width("abc\r\nабв", 30., |_| 10.));
    }

    #[test]
    fn attachments_do_not_leak_into_the_message_text() {
        let parts = sent(
            "Look <source>a.JPG</source><source>notes.md</source><sound>123 sound.wav</sound>",
        );
        assert_eq!(parts.pictures, ["a.JPG"]);
        assert_eq!(parts.sounds.len(), 1);
        assert_eq!(parts.files, ["notes.md"]);
        assert_eq!(parts.words, "Look");
    }

    #[test]
    fn a_message_with_a_list_a_quote_or_a_table_takes_the_full_width() {
        for text in [
            "Do this:\n1. Call the tool\n2. Read the files",
            "12) one item that is long enough to wrap in the bubble",
            "Notes\n  - nested\n  * other\n  + more",
            "> quoted",
            "-\titem",
            "3)\titem",
            "Name | Value\n:--- | ---:\na | b",
            "| a | b |\n|---|---|",
        ] {
            assert!(wraps_late(text), "{text}");
        }
        for text in [
            "A plain sentence.",
            "Two lines\nof plain words",
            "Version 1.2 is out, and 3.14 too",
            ". a dot first",
            "cat file | sort",
            "-dash without a space, *star*, 2024.",
            "",
        ] {
            assert!(!wraps_late(text), "{text}");
        }
    }
}
