//! Opening catalog entries, providing secrets and removing installations.

use super::*;

/// Remove, which asks first. A plugin or skill put in its folder by hand gets one too:
/// only the core knows what the Workshop installed, and it says why it refuses.
pub(super) fn remove(ws: &Workspace, detail: &Detail, cx: &mut Context<Workspace>) -> Option<Div> {
    let confirm = match detail {
        Detail::Mcp(name) => {
            let server = ws.settings.as_ref()?.mcp.iter().find(|s| &s.name == name)?;
            match server.added_from {
                Some(_) => Confirm::Remove(name.clone(), Kind::Connector),
                None => Confirm::RemoveServer(name.clone()),
            }
        }
        Detail::Plugin(name) => Confirm::Remove(name.clone(), Kind::Plugin),
        Detail::Skill { name, .. } => {
            // A built-in skill comes with duskcode; there is nothing to remove.
            let skills = &ws.settings.as_ref()?.skills;
            if skills
                .iter()
                .any(|s| &s.name == name && s.kind == SkillKind::Builtin)
            {
                return None;
            }
            Confirm::Remove(name.clone(), Kind::Skill)
        }
        Detail::Agent { .. } | Detail::Tool(_) => return None,
    };
    if ws.workshop.busy.contains_key(detail.title()) {
        return None;
    }
    let failed = ws.workshop.failed.get(detail.title()).map(|error| {
        div()
            .flex_1()
            .small()
            .text_color(cx.theme().danger)
            .child(error.clone())
    });
    Some(
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap_3()
            .justify_end()
            .pt_2()
            .children(failed)
            .child(
                Button::new("detail-remove")
                    .fit(Height::Form)
                    .danger()
                    .outline()
                    .label(crate::i18n::UI_REMOVE.get())
                    .on_press(
                        "detail.remove",
                        cx.listener(move |ws, _, window, cx| {
                            ws.confirm_store(confirm.clone(), window, cx)
                        }),
                    ),
            ),
    )
}

impl Workspace {
    /// A plugin's window, with a hidden field for each setting it still lacks.
    pub fn open_plugin(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        let missing = self
            .status
            .plugins
            .iter()
            .find(|plugin| plugin.name == name)
            .map(|plugin| plugin.missing_settings.clone())
            .unwrap_or_default();
        self.secret_inputs = missing
            .into_iter()
            .map(|key| {
                let input = cx.new(|cx| {
                    InputState::new(window, cx)
                        .masked(true)
                        .placeholder(crate::i18n::UI_VALUE.get())
                });
                (key, input)
            })
            .collect();
        self.open_detail(Detail::Plugin(name.to_owned()), cx);
    }

    pub(super) fn give_secret(
        &mut self,
        plugin: &str,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((_, input)) = self.secret_inputs.iter().find(|(name, _)| name == key) else {
            return;
        };
        let value = input.read(cx).value().trim().to_owned();
        if value.is_empty() {
            return;
        }
        // The field forgets the value at once; only the core holds it now.
        input.update(cx, |input, cx| input.set_value("", window, cx));
        let (plugin, key) = (plugin.to_owned(), key.to_owned());
        self.core.call(
            cx,
            move |client| async move { client.settings().plugin_secret(&plugin, &key, &value).await },
            |ws, result, cx| match result {
                Ok(()) => cx.notify(),
                Err(error) => ws.fail(error, cx),
            },
        );
    }

    pub fn open_detail(&mut self, detail: Detail, cx: &mut Context<Self>) {
        let name = detail.title().to_owned();
        let load = match &detail {
            Detail::Skill { .. } => Some(true),
            Detail::Agent { .. } => Some(false),
            _ => None,
        };
        self.modal = Some(Modal::Detail(detail));
        cx.notify();
        let Some(skill) = load else {
            return;
        };
        self.core.call(
            cx,
            move |client| async move {
                if skill {
                    client.catalog().skill(&name).await
                } else {
                    client.catalog().agent(&name).await
                }
            },
            |ws, result, cx| match result {
                Ok(text) => {
                    if let Some(Modal::Detail(
                        Detail::Skill { file, .. } | Detail::Agent { file, .. },
                    )) = &mut ws.modal
                    {
                        *file = Some(text);
                        cx.notify();
                    }
                }
                Err(error) => ws.fail(error, cx),
            },
        );
    }
}
