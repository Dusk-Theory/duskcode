//! Plugin switches and secret entry.

use super::*;

impl App {
    pub(super) fn plugins_key(&mut self, key: KeyEvent, up: bool, down: bool) -> Action {
        match &mut self.panel {
            Some(Panel::Plugins {
                entry: Some(entry), ..
            }) => {
                let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
                let alt = key.modifiers.contains(KeyModifiers::ALT);
                match key.code {
                    KeyCode::Esc => {
                        if let Some(Panel::Plugins { entry, .. }) = &mut self.panel {
                            *entry = None;
                        }
                    }
                    KeyCode::Enter if entry.key.is_empty() => {
                        let typed = entry.input.text.trim();
                        let Some((key, value)) = typed.split_once('=') else {
                            entry.error = Some("type key=value, or key= for its default".into());
                            return Action::None;
                        };
                        let value = value.trim();
                        return Action::SetPluginSetting {
                            plugin: entry.plugin.clone(),
                            key: key.trim().to_owned(),
                            value: (!value.is_empty()).then(|| value.to_owned()),
                        };
                    }
                    KeyCode::Enter => {
                        return Action::SetPluginSecret {
                            plugin: entry.plugin.clone(),
                            key: entry.key.clone(),
                            value: entry.input.text.clone(),
                        };
                    }
                    KeyCode::Char(c) if !ctrl && !alt => {
                        entry.input.insert(c.encode_utf8(&mut [0; 4]));
                        entry.error = None;
                    }
                    KeyCode::Backspace => entry.input.backspace(),
                    KeyCode::Delete => entry.input.delete(),
                    KeyCode::Left => entry.input.left(),
                    KeyCode::Right => entry.input.right(),
                    KeyCode::Home => entry.input.home(),
                    KeyCode::End => entry.input.end(),
                    _ => {}
                }
            }
            Some(Panel::Plugins { selected, entry }) => {
                let plugin = self
                    .plugins
                    .get(*selected)
                    .map(|plugin| plugin.name.clone());
                match key.code {
                    _ if up || down => step(selected, self.plugins.len(), down),
                    KeyCode::Char('s') => {
                        let secret = self.plugins.get(*selected).and_then(|plugin| {
                            let (key, _) = plugin.secrets.first()?;
                            Some(SecretEntry {
                                plugin: plugin.name.clone(),
                                key: key.clone(),
                                input: crate::app::Input::default(),
                                error: None,
                            })
                        });
                        match secret {
                            Some(secret) => *entry = Some(secret),
                            None => self.flash = Some("this plugin has no secret setting".into()),
                        }
                    }
                    KeyCode::Char('e') => {
                        let setting = self.plugins.get(*selected).and_then(|plugin| {
                            plugin
                                .fields
                                .iter()
                                .any(|(_, value)| value.is_some())
                                .then(|| SecretEntry {
                                    plugin: plugin.name.clone(),
                                    key: String::new(),
                                    input: crate::app::Input::default(),
                                    error: None,
                                })
                        });
                        match setting {
                            Some(setting) => *entry = Some(setting),
                            None => self.flash = Some("this plugin has no settings to edit".into()),
                        }
                    }
                    KeyCode::Char(' ') | KeyCode::Enter => {
                        return plugin.map_or(Action::None, Action::TogglePlugin);
                    }
                    KeyCode::Char('w') => {
                        let view = crate::app::Workshop {
                            from_plugins: true,
                            ..crate::app::Workshop::default()
                        };
                        self.panel = Some(Panel::Workshop(Box::new(view)));
                        return Action::LoadStore;
                    }
                    KeyCode::Esc => self.panel = None,
                    _ => {}
                }
            }

            _ => {}
        }
        Action::None
    }
}
