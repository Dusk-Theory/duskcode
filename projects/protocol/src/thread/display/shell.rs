//! Small, non-executing lexer for the command in an expanded tool call.
use std::ops::Range;

pub fn command(arguments: &str) -> Option<(String, Option<String>)> {
    let mut args: serde_json::Value = serde_json::from_str(arguments).ok()?;
    let fields = args.as_object_mut()?;
    let serde_json::Value::String(command) = fields.remove("command")? else {
        return None;
    };
    Some((command, (!fields.is_empty()).then(|| args.to_string())))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ink {
    Program,
    Flag,
    Literal,
    Operator,
    Variable,
    Comment,
}

pub fn highlights(text: &str) -> Vec<(Range<usize>, Ink)> {
    let mut spans = Vec::new();
    let mut chars = text.char_indices().peekable();
    let mut program = true;
    while let Some((start, c)) = chars.next() {
        if c.is_whitespace() {
            program |= c == '\n';
            continue;
        }
        let kind = match c {
            '#' => {
                while chars.next_if(|(_, x)| *x != '\n').is_some() {}
                Ink::Comment
            }
            '\'' | '"' => {
                while let Some((_, x)) = chars.next() {
                    if x == c {
                        break;
                    }
                    if x == '\\' && c == '"' {
                        chars.next();
                    }
                }
                program = false;
                Ink::Literal
            }
            '|' | '&' | ';' | '<' | '>' | '(' | ')' => {
                program = matches!(c, '|' | '&' | ';' | '(');
                Ink::Operator
            }
            _ => {
                while chars
                    .next_if(|(_, x)| !x.is_whitespace() && !"|&;<>\"'()".contains(*x))
                    .is_some()
                {}
                let end = chars.peek().map_or(text.len(), |x| x.0);
                if program && text[start..end].contains('=') {
                    Ink::Variable
                } else if std::mem::take(&mut program) {
                    Ink::Program
                } else if c == '-' {
                    Ink::Flag
                } else if c == '$' {
                    Ink::Variable
                } else {
                    continue;
                }
            }
        };
        spans.push((start..chars.peek().map_or(text.len(), |x| x.0), kind));
    }
    spans
}
