//! Cursor-local completion. A choice replaces just the operator and its query.
use crate::{
    ui::{
        Reported, Type,
        elevation::{Elevation, Level},
        widgets,
    },
    workspace::Workspace,
};
use gpui_kit::{
    component::{ActiveTheme, IconName, tooltip::Tooltip},
    *,
};

#[derive(Default)]
pub struct Completion {
    index: usize,
    dismissed: bool,
    scroll: ScrollHandle,
}

#[derive(Clone)]
enum Action {
    Insert(String),
    Skill(String),
    Attach(bool),
}

struct Choice {
    title: String,
    help: String,
    icon: IconName,
    action: Action,
}

fn token(text: &str, cursor: usize) -> Option<(usize, char, &str)> {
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

fn skill_text(name: &str) -> String {
    format!("[skill: {name}] ")
}

/// Expand exact skill references only in prose, leaving URLs, paths and code untouched.
fn expand_skills(text: &str, enabled: impl Fn(&str) -> bool) -> String {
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

impl Workspace {
    pub(super) fn expand_skill_names(&self, text: &str) -> String {
        let Some(settings) = &self.settings else {
            return text.to_owned();
        };
        expand_skills(text, |name| {
            settings
                .skills
                .iter()
                .any(|s| s.name == name && s.enabled && s.problem.is_none())
        })
    }
}

impl Workspace {
    pub fn completion_changed(&mut self, cx: &mut Context<Self>) {
        self.completion.dismissed = false;
        self.completion.index = 0;
        self.completion.scroll.set_offset(point(px(0.), px(0.)));
        let input = self.composer.read(cx);
        if let Some((_, _, query)) = token(&input.value(), input.cursor())
            && (query.is_empty() || self.settings.is_none())
        {
            self.load_settings(cx);
        }
        cx.notify();
    }

    fn completions(&self, cx: &App) -> Vec<Choice> {
        if self.completion.dismissed {
            return Vec::new();
        }
        let input = self.composer.read(cx);
        let value = input.value();
        let Some((start, op, query)) = token(&value, input.cursor()) else {
            return Vec::new();
        };
        let mut choices = Vec::new();
        let q = query.to_ascii_lowercase();
        if op == '@' {
            let actions = [
                (
                    "Files",
                    "Attach files",
                    IconName::File,
                    Action::Attach(false),
                ),
                (
                    "Folders",
                    "Attach a folder",
                    IconName::Folder,
                    Action::Attach(true),
                ),
            ];
            for (name, help, icon, action) in actions {
                if name.to_ascii_lowercase().contains(&q) {
                    choices.push(Choice {
                        title: name.into(),
                        help: help.into(),
                        icon,
                        action,
                    });
                }
            }
            if start == 0 && self.shown.is_some() && "goal".starts_with(&q) {
                choices.push(Choice {
                    title: "Goal".into(),
                    help: "Set a goal for this chat".into(),
                    icon: IconName::CircleCheck,
                    action: Action::Insert("/goal ".into()),
                });
            }
            if self.settings.as_ref().is_some_and(|settings| {
                settings
                    .skills
                    .iter()
                    .any(|s| s.name == "skill-creator" && s.enabled && s.problem.is_none())
            }) {
                for (title, help, task) in [
                    (
                        "Create skill",
                        "Save a reusable workflow",
                        "Create and verify a skill for ",
                    ),
                    (
                        "Import skill",
                        "From a link or local file",
                        "Review and import the skill from ",
                    ),
                ] {
                    if title.to_ascii_lowercase().contains(&q) {
                        choices.push(Choice {
                            title: title.into(),
                            help: help.into(),
                            icon: IconName::Bot,
                            action: Action::Insert(format!(
                                "{}{task}",
                                skill_text("skill-creator")
                            )),
                        });
                    }
                }
            }
            for name in self.me.names().filter(|n| n.starts_with(query)) {
                choices.push(Choice {
                    title: format!("@{name}"),
                    help: "Mention".into(),
                    icon: IconName::FileText,
                    action: Action::Insert(format!("@{name} ")),
                });
            }
        }
        if let Some(settings) = &self.settings {
            let mut skills = settings
                .skills
                .iter()
                .filter(|s| {
                    s.enabled && s.problem.is_none() && s.name.to_ascii_lowercase().contains(&q)
                })
                .collect::<Vec<_>>();
            skills.sort_by_key(|s| {
                (
                    !s.name.eq_ignore_ascii_case(query),
                    !s.name.to_ascii_lowercase().starts_with(&q),
                )
            });
            for s in skills {
                choices.push(Choice {
                    title: format!("/{}", s.name),
                    help: s.description.clone(),
                    icon: IconName::Bot,
                    action: Action::Skill(s.name.clone()),
                });
            }
        }
        if op == '/' && start == 0 {
            let commands = self
                .command_matches(cx)
                .into_iter()
                .map(|(name, help)| Choice {
                    title: name.to_owned(),
                    help: help.to_owned(),
                    icon: IconName::SquareTerminal,
                    action: Action::Insert(format!("{name} ")),
                });
            if q.is_empty() {
                choices.extend(commands)
            } else {
                choices.splice(0..0, commands);
            }
        }
        choices
    }

    pub fn step_completion(&mut self, next: bool, cx: &mut Context<Self>) {
        let n = self.completions(cx).len();
        if n > 0 {
            self.completion.index = (self.completion.index + if next { 1 } else { n - 1 }) % n;
            self.completion.scroll.scroll_to_item(self.completion.index);
            cx.notify();
        }
    }

    pub fn dismiss_completion(&mut self, cx: &mut Context<Self>) {
        self.completion.dismissed = true;
        cx.notify();
    }

    pub fn pick_completion(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let choices = self.completions(cx);
        let Some(choice) = choices.get(self.completion.index).or(choices.first()) else {
            return false;
        };
        self.insert_choice(choice.action.clone(), window, cx);
        true
    }

    fn insert_choice(&mut self, action: Action, window: &mut Window, cx: &mut Context<Self>) {
        let input = self.composer.read(cx);
        let cursor = input.cursor();
        let value = input.value();
        let Some((start, _, _)) = token(&value, cursor) else {
            return;
        };
        let replacement = match &action {
            Action::Insert(text) => text.clone(),
            Action::Skill(name) => skill_text(name),
            _ => String::new(),
        };
        self.composer.update(cx, |input, cx| {
            input.set_selected_range(start..cursor, cx);
            input.replace(replacement, window, cx);
            input.focus(window, cx);
        });
        match action {
            Action::Attach(folders) => self.attach(folders, window, cx),
            _ => {}
        }
        cx.notify();
    }
}

pub fn mention_menu(ws: &Workspace, cx: &mut Context<Workspace>) -> Option<Div> {
    let choices = ws.completions(cx);
    if choices.is_empty() {
        return None;
    }
    let muted = cx.theme().muted_foreground;
    let active = ws.completion.index.min(choices.len() - 1);
    let mut list = div()
        .id("completion-list")
        .max_h(px(272.))
        .overflow_y_scroll()
        .track_scroll(&ws.completion.scroll)
        .occlude();
    for (index, choice) in choices.into_iter().enumerate() {
        let action = choice.action;
        let help = choice.help;
        let hint = format!("{} · {help}", choice.title);
        list = list.child(
            widgets::row(("completion", index), index == active, cx)
                .h(px(36.))
                .gap_2()
                .child(widgets::icon(
                    choice.icon,
                    if index == active {
                        cx.theme().primary
                    } else {
                        muted
                    },
                ))
                .child(
                    div()
                        .max_w(relative(0.6))
                        .truncate()
                        .small()
                        .child(choice.title),
                )
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .truncate()
                        .meta()
                        .text_color(muted)
                        .child(help),
                )
                .tooltip(move |window, cx| Tooltip::new(hint.clone()).build(window, cx))
                .on_press(
                    "composer.pick_completion",
                    cx.listener(move |ws, _, window, cx| {
                        ws.insert_choice(action.clone(), window, cx)
                    }),
                ),
        );
    }
    Some(
        div()
            .absolute()
            .bottom(relative(1.))
            .left_0()
            .mb_2()
            .w_full()
            .max_w(px(560.))
            .py_1()
            .rounded(px(crate::ui::radius::L))
            .elevation(Level::Floating, cx)
            .child(
                div()
                    .px_3()
                    .py_2()
                    .flex()
                    .justify_between()
                    .meta()
                    .text_color(muted)
                    .child("Add to message")
                    .child("↑ ↓   ·   Tab   ·   Esc"),
            )
            .child(list),
    )
}

#[cfg(test)]
mod tests {
    use super::{expand_skills, token};
    #[test]
    fn quoted_skills_are_inert() {
        assert_eq!(expand_skills("> /pack/check", |_| true), "> /pack/check");
    }
    #[test]
    fn expands_only_explicit_skills_in_prose() {
        let text = "проверь /pack/check потом /goal https://x/pack/check /pack/check/file `a /pack/check b`";
        assert_eq!(
            expand_skills(text, |n| matches!(n, "pack/check" | "goal")),
            text.replacen("/pack/check", "[skill: pack/check]", 1)
        );
    }

    #[test]
    fn completion_is_local_to_a_unicode_caret_and_ignores_addresses() {
        let s = "Проверь /pack/check потом";
        let at = s.find(" потом").unwrap();
        assert_eq!(token(s, at), Some(("Проверь ".len(), '/', "pack/check")));
        for s in [
            "https://example.org/a",
            "user@email",
            "src/file",
            "//server/share",
        ] {
            assert!(token(s, s.len()).is_none());
        }
        assert_eq!(token("(@me", 4), Some((1, '@', "me")));
    }
}
