//! How the chat draws the text of a message: links and pictures over http(s) only, the
//! coloured labels, media cards, hidden keys, the buttons on code blocks and pull request chips.

pub mod code;
pub mod keys;
pub mod links;
pub(super) mod marks;
pub(super) mod media;
pub mod pull_link;

/// Markdown fences can contain shorter runs of the same delimiter.
#[derive(Default)]
struct Fence(Option<(char, usize)>);
impl Fence {
    fn code(&mut self, line: &str) -> bool {
        let text = line.trim_start();
        let marker = text.chars().next();
        let count = text.chars().take_while(|&c| Some(c) == marker).count();
        if let Some((c, n)) = self.0 {
            if Some(c) == marker && count >= n && text[count..].trim().is_empty() {
                self.0 = None;
            }
            return true;
        }
        if let Some(c @ ('~' | '`')) = marker
            && count >= 3
            && (c != '`' || !text[count..].contains('`'))
        {
            self.0 = Some((c, count));
            return true;
        }
        false
    }
}
