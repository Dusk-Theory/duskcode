//! Composer token boundaries and explicit skill calls shared by both clients.
pub fn token(text: &str, cursor: usize) -> Option<(usize, char, &str)> {
    let before = text.get(..cursor)?;
    let start = before
        .char_indices()
        .rev()
        .find(|(_, c)| c.is_whitespace() || matches!(c, '(' | '[' | '{'))
        .map_or(0, |(i, c)| i + c.len_utf8());
    let mut word = before[start..].chars();
    let op = word.next()?;
    let query = word.as_str();
    if !matches!(op, '@' | '/')
        || query.starts_with('/')
        || !query
            .chars()
            .all(|c| dusk_protocol::config::is_name_char(c) || c == '/')
    {
        return None;
    }
    Some((start, op, query))
}

pub fn skill_text(name: &str) -> String {
    format!("[skill: {name}] ")
}

/// Expand exact skill references only in prose, leaving URLs, paths and code untouched.
pub fn expand_skills(text: &str, enabled: impl Fn(&str) -> bool) -> String {
    let mut result = String::new();
    let mut code = false;
    for line in text.split_inclusive('\n') {
        if !code && line.trim_start().starts_with('>') {
            result.push_str(line);
            continue;
        }
        for word in line.split_inclusive(char::is_whitespace) {
            let bare = word.trim_end_matches(|c: char| c.is_whitespace() || ",.:!?)]}".contains(c));
            let key = bare.trim_start_matches(['(', '[', '{']);
            if !code
                && let Some(name) = key.strip_prefix('/')
                && !name.is_empty()
                && !dusk_protocol::client::COMMANDS
                    .iter()
                    .any(|(cmd, _)| *cmd == key)
                && enabled(name)
            {
                result.push_str(&bare[..bare.len() - key.len()]);
                result.push_str(skill_text(name).trim_end());
                result.push_str(&word[bare.len()..]);
            } else {
                result.push_str(word);
            }
            if word.matches('`').count() % 2 == 1 {
                code = !code;
            }
        }
    }
    result
}
