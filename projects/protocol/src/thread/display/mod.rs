//! Presentation shared by the desktop and browser, without changing history or model input.
mod shell;
pub use shell::{Ink, command, highlights};

use super::{Part, split};
use std::borrow::Cow;

#[derive(Default)]
pub struct Sent<'a> {
    pub words: Cow<'a, str>,
    pub pictures: Vec<&'a str>,
    pub files: Vec<&'a str>,
    pub sounds: Vec<(&'a str, &'a str)>,
}

// The desktop appends copies as separate lines. Only recognize its two storage
// directories, never an arbitrary path the author mentioned in their prose.
fn copy_name(line: &str) -> Option<&str> {
    let path = line
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .unwrap_or(line);
    if !(path.starts_with('/') || path.as_bytes().get(1..3) == Some(b":\\")) {
        return None;
    }
    let mut parts = path.rsplit(['/', '\\']);
    let name = parts.next()?;
    (matches!(parts.next()?, "attachments" | ".drafts") && !name.is_empty()).then_some(name)
}

pub fn sent(text: &str) -> Sent<'_> {
    if !text.contains('<') && !text.contains("attachments") && !text.contains(".drafts") {
        return Sent {
            words: Cow::Borrowed(text),
            ..Default::default()
        };
    }
    let mut result = Sent::default();
    let mut words = Vec::new();
    let mut tail = true;
    // Tags and copied files can alternate at the end of one message.
    for part in split(text).into_iter().rev() {
        match part {
            Part::Text(mut t) => {
                while tail {
                    let end = t.trim_end();
                    let (rest, line) = end.rsplit_once('\n').unwrap_or(("", end));
                    if let Some(name) = copy_name(line) {
                        result.files.push(name);
                        t = rest;
                    } else {
                        tail = end.is_empty();
                        break;
                    }
                }
                if !t.is_empty() {
                    words.push(t);
                }
            }
            Part::Source(name) => {
                if name.rsplit_once('.').is_some_and(|(_, ext)| {
                    ["jpg", "jpeg", "png"]
                        .iter()
                        .any(|e| ext.eq_ignore_ascii_case(e))
                }) {
                    result.pictures.push(name);
                } else {
                    result.files.push(name);
                }
            }
            Part::Pasted(_) => result.files.push("Pasted text"),
            Part::Sound { id, path } => result.sounds.push((id, path)),
        }
    }
    words.reverse();
    while words.last().is_some_and(|s| s.trim().is_empty()) {
        words.pop();
    }
    if let Some(last) = words.last_mut() {
        *last = last.trim_end();
    }
    result.words = match words.as_slice() {
        [] => Cow::Borrowed(""),
        [one] => Cow::Borrowed(one),
        _ => Cow::Owned(words.concat()),
    };
    result.files.reverse();
    result.pictures.reverse();
    result.sounds.reverse();
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sent_layout_keeps_order_and_hides_only_attachment_lines() {
        let row = sent(
            "See /tmp/attachments/a.txt\n<source>a.JPG</source>\n\"/Users/A B/.drafts/new file.pdf\"\n<source>b.png</source>\n<source>notes.md</source>\n/work/attachments/项目.zip",
        );
        assert_eq!(row.words, "See /tmp/attachments/a.txt");
        assert_eq!(row.files, ["new file.pdf", "notes.md", "项目.zip"]);
        assert_eq!(row.pictures, ["a.JPG", "b.png"]);
        assert_eq!(sent("<source>b.png</source>").words, "");
        assert_eq!(sent("one <source>x.csv</source> two").words, "one  two");
        assert_eq!(
            sent("/tmp/attachments/a.txt\nmore").words,
            "/tmp/attachments/a.txt\nmore"
        );
    }
    #[test]
    fn command_spans_preserve_utf8_and_fall_back_for_clipped_json() {
        assert!(command("{\"command\":").is_none());
        let (cmd, extra) =
            command(r#"{"command":"echo 'привет' | grep -i $USER # ok","timeout":5}"#).unwrap();
        assert_eq!(extra.unwrap(), r#"{"timeout":5}"#);
        assert_eq!(
            highlights(&cmd)
                .into_iter()
                .map(|(r, _)| &cmd[r])
                .collect::<Vec<_>>(),
            ["echo", "'привет'", "|", "grep", "-i", "$USER", "# ok"]
        );
    }
}
