//! Keys of the open panels and windows.

mod connection;
mod models;
mod plugins;
use super::EFFORTS;
use crate::app::{
    Action, App, Panel,
    panels::{AtOnceEdit, Connection, ModelRow, PlansAsk, SecretEntry, step},
    schedule::ScheduleAction,
};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use dusk_protocol::{
    client::Command,
    config::bounds::MIN_TEAM_AT_ONCE,
    release::InstallStage,
    thread::{MAX_TEAM_AT_ONCE, PlanFile},
};

impl App {
    pub(super) fn panel_key(&mut self, key: KeyEvent) -> Action {
        if matches!(self.panel, Some(Panel::Settings(_))) {
            return self.settings_key(key);
        }
        if matches!(self.panel, Some(Panel::Workshop(_))) {
            return self.workshop_key(key);
        }
        if let Some(action) = self.providers_key(key) {
            return action;
        }
        if matches!(self.panel, Some(Panel::Threads(_))) {
            return self.threads_key(key);
        }
        if matches!(self.panel, Some(Panel::Sheet(_))) {
            return self.sheet_key(key);
        }
        if matches!(self.panel, Some(Panel::Work(_))) {
            return self.work_key(key);
        }
        if self.panel.as_ref().is_some_and(super::folders::owns) {
            return self.folders_key(key);
        }
        let busy = self.is_busy();
        let Some(panel) = &mut self.panel else {
            return Action::None;
        };
        let down = matches!(key.code, KeyCode::Down | KeyCode::Char('j'));
        let up = matches!(key.code, KeyCode::Up | KeyCode::Char('k'));
        match panel {
            Panel::Connect(_) => return self.connection_key(key, up, down),
            Panel::Update {
                info,
                note,
                progress,
                ..
            } => {
                // Once replacement starts there is no safe cancellation contract.
                if progress.is_some_and(|progress| progress.stage != InstallStage::Complete) {
                    return Action::None;
                }
                match key.code {
                    KeyCode::Enter if progress.is_none() => {
                        if let Some(info) = info.as_ref().filter(|info| info.to_install()) {
                            return Action::InstallUpdate(info.latest.clone());
                        }
                    }
                    // What the window says, an error above all, to paste elsewhere.
                    KeyCode::Char('y') => {
                        let mut text = info
                            .as_ref()
                            .map(|info| {
                                format!("running {}\nnewest {}\n", info.current, info.latest)
                            })
                            .unwrap_or_default();
                        text.extend(note.iter().map(|note| format!("{note}\n")));
                        if !text.is_empty() {
                            return Action::Copy(text.trim_end().to_owned());
                        }
                    }
                    KeyCode::Tab | KeyCode::Char('c') => {
                        if let Some(info) = info {
                            let channel = info.channel.other().name().to_owned();
                            return Action::Command(Command::Update {
                                channel: Some(channel),
                            });
                        }
                    }
                    KeyCode::Esc => self.panel = None,
                    _ => {}
                }
                return Action::None;
            }
            Panel::Undo { points, selected } => {
                match key.code {
                    _ if up || down => step(selected, points.len(), down),
                    KeyCode::Enter if busy => {
                        self.flash = Some("stop the agent first: Esc".into());
                    }
                    KeyCode::Enter => {
                        let sequence = points.get(*selected).map(|point| point.sequence);
                        self.panel = None;
                        if let Some(sequence) = sequence {
                            return Action::Send(format!("/undo {sequence}"));
                        }
                    }
                    KeyCode::Esc => self.panel = None,
                    _ => {}
                }
                return Action::None;
            }
            Panel::Sources {
                sources,
                selected,
                removing,
            } => {
                let source = sources.get(*selected);
                match key.code {
                    KeyCode::Char('d') if !*removing => {
                        *removing = true;
                        return Action::None;
                    }
                    KeyCode::Char('d') => {
                        if let Some(source) = source {
                            return Action::RemoveSource(source.source_id.clone());
                        }
                    }
                    _ if up || down => step(selected, sources.len(), down),
                    KeyCode::Enter => {
                        if let Some(source) = source {
                            return Action::ReadSource {
                                id: source.source_id.clone(),
                                offset: 0,
                            };
                        }
                    }
                    KeyCode::Char(' ') => {
                        if let Some(source) = source {
                            return Action::PinSource {
                                id: source.source_id.clone(),
                                pinned: !source.pinned,
                            };
                        }
                    }
                    KeyCode::Esc => {
                        self.panel = None;
                        return Action::None;
                    }
                    _ => {}
                }
                *removing = false;
                return Action::None;
            }
            Panel::Plans {
                plans,
                selected,
                asking,
            } => {
                // A key held down sends `d` twice: only `y` answers yes.
                if let Some(ask) = asking.take() {
                    if key.code != KeyCode::Char('y') {
                        return Action::None;
                    }
                    return match ask {
                        PlansAsk::Delete => plans.get(*selected).map_or(Action::None, |plan| {
                            Action::RemovePlan(plan.source_id.clone())
                        }),
                        PlansAsk::Old => Action::RemoveOldPlans,
                    };
                }
                match key.code {
                    KeyCode::Char('d') if !plans.is_empty() => *asking = Some(PlansAsk::Delete),
                    KeyCode::Char('o') if plans.iter().any(PlanFile::old) => {
                        *asking = Some(PlansAsk::Old);
                    }
                    KeyCode::Char('o') => {
                        self.flash = Some("no old plans: none is replaced or finished".into());
                    }
                    _ if up || down => step(selected, plans.len(), down),
                    KeyCode::Esc => self.panel = None,
                    _ => {}
                }
                return Action::None;
            }
            Panel::Jobs(view) => {
                match key.code {
                    _ if up || down => {
                        step(&mut view.selected, view.jobs.len(), down);
                        view.open = false;
                        view.stale = true;
                    }
                    KeyCode::Enter => {
                        view.open = !view.open;
                        view.stale = true;
                    }
                    KeyCode::Char('x') => {
                        let stoppable = view
                            .jobs
                            .get(view.selected)
                            .filter(|job| job.running && job.stoppable);
                        match stoppable {
                            Some(job) => return Action::StopJob(job.job_id.clone()),
                            None => self.flash = Some("this job cannot be stopped here".into()),
                        }
                    }
                    KeyCode::Char('r') => view.stale = true,
                    KeyCode::Esc => self.panel = None,
                    _ => {}
                }
                return Action::None;
            }
            Panel::Effort { selected } => {
                match key.code {
                    _ if up || down => step(selected, EFFORTS.len(), down),
                    KeyCode::Enter => {
                        let level = EFFORTS[*selected].to_owned();
                        self.panel = None;
                        return Action::Command(Command::Effort {
                            level: Some(level),
                            thread_id: None,
                        });
                    }
                    KeyCode::Esc => self.panel = None,
                    _ => {}
                }
                return Action::None;
            }
            Panel::Plugins { .. } => return self.plugins_key(key, up, down),
            Panel::Unsent { selected } => {
                match key.code {
                    _ if up || down => step(selected, self.local_unsent.len(), down),
                    KeyCode::Enter => {
                        return self
                            .local_unsent
                            .get(*selected)
                            .map_or(Action::None, |item| Action::Resend(item.id.clone()));
                    }
                    KeyCode::Esc => self.panel = None,
                    _ => {}
                }
                return Action::None;
            }
            Panel::Paste(_) => return self.editor_key(key),
            Panel::Agent(_) => return self.agent_window_key(key),
            Panel::Models(_) => return self.models_key(key, up, down),
            Panel::Schedules {
                tasks,
                selected,
                removing,
            } => {
                let id = tasks.get(*selected).map(|task| task.id.clone());
                match key.code {
                    _ if up || down => {
                        step(selected, tasks.len(), down);
                        *removing = false;
                    }
                    KeyCode::Enter => {
                        return id
                            .map_or(Action::None, |id| Action::Schedule(ScheduleAction::Run(id)));
                    }
                    KeyCode::Char(' ') => {
                        let on = tasks.get(*selected).is_some_and(|task| !task.enabled);
                        return id.map_or(Action::None, |id| {
                            Action::Schedule(ScheduleAction::Toggle { id, on })
                        });
                    }
                    // Removing asks twice.
                    KeyCode::Char('d') if *removing => {
                        return id.map_or(Action::None, |id| {
                            Action::Schedule(ScheduleAction::Delete(id))
                        });
                    }
                    KeyCode::Char('d') => *removing = true,
                    KeyCode::Char('n') => return Action::Schedule(ScheduleAction::New),
                    KeyCode::Char('e') => {
                        return id.map_or(Action::None, |id| {
                            Action::Schedule(ScheduleAction::Edit(id))
                        });
                    }
                    KeyCode::Char('w') => return Action::Schedule(ScheduleAction::Away),
                    KeyCode::Esc => self.panel = None,
                    _ => {}
                }
            }
            Panel::Help => {
                if !scroll(&mut self.help_row, key.code, up, down) {
                    self.panel = None;
                }
            }
            // The drawing keeps the row within the lines.
            Panel::Context { row, .. } => {
                if !scroll(row, key.code, up, down) {
                    self.panel = None;
                }
            }
            Panel::Source(reader) => {
                if scroll(&mut reader.row, key.code, up, down) {
                    return Action::None;
                }
                match key.code {
                    KeyCode::Char('m') if reader.reads_on() => {
                        if let Some(offset) = reader.next {
                            return Action::ReadSource {
                                id: reader.source.source_id.clone(),
                                offset,
                            };
                        }
                    }
                    KeyCode::Char('c') if !reader.text.is_empty() => {
                        return Action::Copy(reader.text.clone());
                    }
                    KeyCode::Esc => {
                        let (sources, selected) =
                            (std::mem::take(&mut reader.sources), reader.selected);
                        self.panel = Some(Panel::Sources {
                            sources,
                            selected,
                            removing: false,
                        });
                    }
                    _ => {}
                }
            }
            Panel::Overview(view) => {
                let team = self.team.as_ref().filter(|team| team.ended().is_none());
                if let Some(edit) = &mut view.at_once {
                    // The protocol's most bounds the stepper; the core holds it to the
                    // settings and says so under it.
                    let by = match key.code {
                        KeyCode::Esc => {
                            view.at_once = None;
                            return Action::None;
                        }
                        KeyCode::Enter => return Action::SetTeamAtOnce(edit.at_once),
                        KeyCode::Left | KeyCode::Down | KeyCode::Char('-') => -1,
                        KeyCode::Right | KeyCode::Up | KeyCode::Char('+' | '=') => 1,
                        _ => 0,
                    };
                    edit.at_once = edit
                        .at_once
                        .saturating_add_signed(by)
                        .clamp(MIN_TEAM_AT_ONCE, MAX_TEAM_AT_ONCE);
                    edit.error = None;
                    return Action::None;
                }
                // `s` asks "Stop team? y/n": only `y` stops, and any other key, `s` held
                // down included, answers no.
                let stopping = std::mem::take(&mut view.stopping);
                let retrying = std::mem::take(&mut view.retrying);
                let members = self.team.as_ref().map_or(0, |team| team.members.len());
                let failed = failed_ids(&self.tasks);
                match (key.code, team) {
                    (KeyCode::Tab, _) if members > 0 => {
                        view.member = Some(view.member.map_or(0, |at| (at + 1) % members));
                    }
                    (KeyCode::BackTab, _) if members > 0 => {
                        view.member = Some(
                            view.member
                                .map_or(members - 1, |at| (at + members - 1) % members),
                        );
                    }
                    (KeyCode::Enter, _) if view.member.is_some() => {
                        let chosen = self
                            .team
                            .as_ref()
                            .zip(view.member)
                            .and_then(|(team, at)| team.members.get(at));
                        if let Some(member) = chosen {
                            return Action::OpenAgent(member.thread_id.clone());
                        }
                    }
                    (KeyCode::Char('y'), Some(_)) if stopping => {
                        return Action::StopTeam { turn: false };
                    }
                    (KeyCode::Char('y'), _) if retrying && !failed.is_empty() => {
                        return Action::RetryTasks(failed);
                    }
                    // Any other key answers no, and does nothing else.
                    _ if stopping || retrying => {}
                    (KeyCode::Char('r'), _) if !failed.is_empty() => view.retrying = true,
                    (KeyCode::Char('s'), Some(_)) => view.stopping = true,
                    (KeyCode::Char('t'), _) => return self.open_work("/team"),
                    (KeyCode::Char('l'), _) => return self.open_work("/log"),
                    (KeyCode::Char('p'), _) => return self.open_work("/pulls"),
                    (KeyCode::Char('a'), Some(team)) => {
                        view.at_once = Some(AtOnceEdit {
                            at_once: team.at_once,
                            error: None,
                        });
                    }
                    _ if !scroll(&mut view.row, key.code, up, down) => self.panel = None,
                    _ => {}
                }
            }
            Panel::Settings(_) | Panel::Workshop(_) => {}
            Panel::Threads(_) | Panel::Sheet(_) | Panel::Work(_) => {}
            // `folders_key` takes these.
            Panel::Diff(_)
            | Panel::Projects(_)
            | Panel::Files(_)
            | Panel::ScheduleEdit(_)
            | Panel::Away(_)
            | Panel::Contents(_) => {}
        }
        Action::None
    }
}

/// Moves a text panel's top row; any key but the scrolling ones answers false, to close.
fn scroll(row: &mut usize, code: KeyCode, up: bool, down: bool) -> bool {
    *row = match code {
        _ if up => row.saturating_sub(1),
        _ if down => *row + 1,
        KeyCode::PageUp => row.saturating_sub(10),
        KeyCode::PageDown => *row + 10,
        _ => return false,
    };
    true
}

impl App {
    /// The plan's failed tasks of the lead's own work, which `r` in the Overview retries.
    pub fn failed_tasks(&self) -> Vec<String> {
        failed_ids(&self.tasks)
    }
}

fn failed_ids(tasks: &[dusk_protocol::thread::Task]) -> Vec<String> {
    use dusk_protocol::thread::{TaskDuty, TaskStatus};
    tasks
        .iter()
        .filter(|task| task.status == TaskStatus::Failed && task.duty == TaskDuty::Work)
        .map(|task| task.task_id.clone())
        .collect()
}

#[cfg(test)]
mod team_tests;
#[cfg(test)]
mod tests;
