//! Filtering, choosing and removing models.

use super::*;

impl App {
    pub(super) fn models_key(&mut self, key: KeyEvent, up: bool, down: bool) -> Action {
        match &mut self.panel {
            // While filtering, letters are the filter's; Escape empties it, then stops it.
            Some(Panel::Models(list)) if list.filter.is_some() => {
                let filter = list.filter.get_or_insert_default();
                match key.code {
                    KeyCode::Char(typed) => filter.push(typed),
                    KeyCode::Backspace => {
                        filter.pop();
                    }
                    KeyCode::Esc if filter.is_empty() => list.filter = None,
                    KeyCode::Esc => filter.clear(),
                    KeyCode::Up | KeyCode::Down => {
                        let count = list.rows().len();
                        step(&mut list.selected, count, key.code == KeyCode::Down);
                        return Action::None;
                    }
                    KeyCode::Enter => {
                        if let Some(ModelRow::Model { name, .. }) =
                            list.rows().get(list.selected).cloned()
                        {
                            return Action::Command(Command::Model {
                                name: Some(name),
                                thread_id: None,
                            });
                        }
                        return Action::None;
                    }
                    _ => return Action::None,
                }
                // The first match is selected as the filter changes.
                list.selected = list
                    .rows()
                    .iter()
                    .position(|row| matches!(row, ModelRow::Model { .. }))
                    .unwrap_or(0);
                list.removing = None;
            }
            Some(Panel::Models(list)) => match key.code {
                KeyCode::Char('/') => {
                    list.filter = Some(String::new());
                    list.removing = None;
                }
                _ if up || down => {
                    let count = list.rows().len();
                    step(&mut list.selected, count, down);
                    list.removing = None;
                }
                KeyCode::Enter => match list.rows().get(list.selected).cloned() {
                    Some(ModelRow::Model { name, .. }) => {
                        return Action::Command(Command::Model {
                            name: Some(name),
                            thread_id: None,
                        });
                    }
                    Some(ModelRow::Provider(_)) => {
                        return Action::Command(Command::Model {
                            name: None,
                            thread_id: None,
                        });
                    }
                    None => {}
                },
                // Removing asks twice: the first press names the provider.
                KeyCode::Char('d') => {
                    let Some(provider) = list
                        .rows()
                        .get(list.selected)
                        .map(|row| row.provider().to_owned())
                    else {
                        return Action::None;
                    };
                    if list.removing.as_deref() == Some(provider.as_str()) {
                        list.removing = None;
                        return Action::Disconnect(provider);
                    }
                    list.removing = Some(provider);
                }
                KeyCode::Char('t') => {
                    let rows = list.rows();
                    let Some(provider) = rows.get(list.selected).map(ModelRow::provider) else {
                        return Action::None;
                    };
                    let on = list
                        .providers
                        .iter()
                        .flatten()
                        .any(|status| status.name == provider && status.enabled);
                    return Action::ProviderEnabled(provider.to_owned(), !on);
                }
                KeyCode::Char('c') => {
                    self.panel = Some(Panel::Connect(Connection::of(&self.status)))
                }
                KeyCode::Char('r') => {
                    return Action::Command(Command::Model {
                        name: None,
                        thread_id: None,
                    });
                }
                KeyCode::Esc => self.panel = None,
                _ => {}
            },

            _ => return Action::None,
        }
        Action::None
    }
}
