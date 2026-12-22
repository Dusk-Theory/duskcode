//! Provider preset selection and connection form editing.

use super::*;

impl App {
    pub(super) fn connection_key(&mut self, key: KeyEvent, up: bool, down: bool) -> Action {
        match &mut self.panel {
            Some(Panel::Connect(form)) if form.preset.is_none() => match key.code {
                KeyCode::Esc => self.panel = None,
                KeyCode::Enter => match form.preset_at(form.choice) {
                    Some(preset) if preset.signs_in() => {
                        self.panel = None;
                        return Action::SignIn(preset.kind.id());
                    }
                    Some(preset) => form.pick(preset),
                    None => {}
                },
                // The Workshop, at the plugin saved providers wait for when there is one.
                KeyCode::Char('w') => {
                    let filter = form.missing_plugin().unwrap_or_default();
                    let view = crate::app::Workshop {
                        filter,
                        ..crate::app::Workshop::default()
                    };
                    self.panel = Some(Panel::Workshop(Box::new(view)));
                    return Action::LoadStore;
                }
                _ if up || down => step(&mut form.choice, form.presets.len(), down),
                _ => {}
            },
            Some(Panel::Connect(form)) => {
                let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
                let Some(preset) = form.preset.clone() else {
                    return Action::None;
                };
                match key.code {
                    KeyCode::Esc => form.back(),
                    KeyCode::Char('o') if ctrl => {
                        if let Some(page) = preset.key_page() {
                            return Action::OpenLink(page.into());
                        }
                    }
                    KeyCode::Up | KeyCode::Down => {
                        step(
                            &mut form.selected,
                            Connection::FIELDS,
                            key.code == KeyCode::Down,
                        );
                    }
                    KeyCode::Tab | KeyCode::BackTab => {
                        let back = key.code == KeyCode::BackTab
                            || key.modifiers.contains(KeyModifiers::SHIFT);
                        let count = Connection::FIELDS;
                        form.selected = if back {
                            (form.selected + count - 1) % count
                        } else {
                            (form.selected + 1) % count
                        };
                    }
                    KeyCode::Enter if form.selected + 1 < Connection::FIELDS => form.selected += 1,
                    KeyCode::Enter => {
                        let base_url = form.fields[1].text.trim().to_owned();
                        let address = match preset.own_url() && base_url.is_empty() {
                            true => Ok(base_url),
                            false => dusk_protocol::client::connect::check_address(&base_url),
                        };
                        if let Err(why) = &address {
                            form.error = Some((*why).into());
                            form.selected = 1;
                        } else if dusk_protocol::config::is_reserved_name(&form.fields[0].text) {
                            form.error = Some(dusk_protocol::config::RESERVED_NAME_WARNING.into());
                            form.selected = 0;
                        } else if preset.needs_key() && form.fields[2].is_empty() {
                            form.error = Some("This provider needs an API key".into());
                            form.selected = 2;
                        } else {
                            let given = |index: usize| {
                                let text = form.fields[index].text.trim();
                                (!text.is_empty()).then(|| text.to_owned())
                            };
                            return Action::Connect {
                                kind: preset.kind(),
                                name: given(0),
                                base_url: address.unwrap_or_default(),
                                api_key: given(2),
                            };
                        }
                    }
                    code => {
                        let alt = key.modifiers.contains(KeyModifiers::ALT);
                        if let Some(field) = form.field() {
                            match code {
                                KeyCode::Char(c) if !ctrl && !alt => {
                                    field.insert(c.encode_utf8(&mut [0; 4]));
                                    form.error = None;
                                }
                                KeyCode::Backspace => field.backspace(),
                                KeyCode::Delete => field.delete(),
                                KeyCode::Left => field.left(),
                                KeyCode::Right => field.right(),
                                KeyCode::Home => field.home(),
                                KeyCode::End => field.end(),
                                _ => {}
                            }
                        }
                    }
                }
                return Action::None;
            }

            _ => return Action::None,
        }
        Action::None
    }
}
