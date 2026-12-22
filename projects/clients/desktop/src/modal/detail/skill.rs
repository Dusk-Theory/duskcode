//! Skill instructions, associated files and metadata.

use super::*;

/// A skill's sheet: when the agent reaches for it, where it comes from, the files beside
/// it and its instructions.
pub(super) fn skill(
    ws: &Workspace,
    page: Div,
    name: &str,
    file: &NodeText,
    cx: &mut Context<Workspace>,
) -> Div {
    let muted = cx.theme().muted_foreground;
    let field = |key: &str| {
        file.metadata
            .iter()
            .find(|(field, _)| field == key)
            .map(|(_, value)| value.clone())
            .filter(|value| !value.is_empty())
    };
    let pack = ws
        .workshop
        .packs
        .iter()
        .flatten()
        .find(|pack| pack.skills.iter().any(|skill| skill.name == name));
    let pack = pack.map(|pack| match pack.builtin {
        true => "Duskcode".to_owned(),
        false if pack.title.is_empty() => pack.name.clone(),
        false => pack.title.clone(),
    });
    let mut facts = vec![
        ("Source", field("source")),
        ("Author", field("author")),
        ("Pack", pack),
        ("License", field("license")),
        ("Version", field("version")),
    ];
    // The author goes unsaid when it is the source again.
    if facts[0].1 == facts[1].1 {
        facts[1].1 = None;
    }
    let mut page = page
        .child(heading("When it is used", cx))
        .child(div().small().child(SelectableText::new(
            SharedString::from(format!("skill-when-{name}")),
            field("description").unwrap_or_else(|| "Its file gives no description.".to_owned()),
        )));
    let facts: Vec<_> = facts
        .into_iter()
        .filter_map(|(key, value)| Some((key, value?)))
        .collect();
    if !facts.is_empty() {
        page = page.child(heading("About", cx));
        for (key, value) in facts {
            page = page.child(fact(key, value, muted));
        }
    }
    if !file.files.is_empty() {
        page = page.child(heading("Files", cx)).child(
            div()
                .flex()
                .flex_col()
                .gap_0p5()
                .meta()
                .font_family("Menlo")
                .text_color(muted)
                .children(
                    file.files
                        .iter()
                        .map(|path| div().truncate().child(path.clone())),
                ),
        );
    }
    page.child(heading("Instructions", cx))
        .child(div().small().child(links::markdown(
            "node-text",
            body(&file.text),
            links::Links::Web,
        )))
}

fn heading(text: &'static str, cx: &App) -> Div {
    div()
        .pt_2()
        .meta()
        .font_weight(FontWeight::MEDIUM)
        .text_color(cx.theme().muted_foreground)
        .child(text)
}

fn fact(key: &'static str, value: String, muted: Hsla) -> Div {
    div()
        .flex()
        .flex_row()
        .gap_3()
        .small()
        .child(div().w(px(120.)).flex_none().text_color(muted).child(key))
        .child(div().flex_1().min_w_0().child(value))
}
