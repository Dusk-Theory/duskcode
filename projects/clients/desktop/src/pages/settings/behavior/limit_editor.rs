//! Numeric controls, validation and storage for configurable limits.

use super::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Limit {
    Agents,
    Timeout,
    Attempts,
    TeamAtOnce,
    PlanText,
    /// Kept in seconds, shown and typed in minutes.
    ResumeMinutes,
    IdleMinutes,
    DropKeepTurns,
}

impl Limit {
    /// What the limit is called where a typed number is refused.
    fn name(self) -> &'static str {
        match self {
            Self::Agents => "Agents at work at once",
            Self::Timeout => "The model timeout",
            Self::Attempts => "Tries per call",
            Self::TeamAtOnce => "Team members at once",
            Self::PlanText => "The plan text limit",
            Self::ResumeMinutes => "Resume within",
            Self::IdleMinutes => "The mist",
            Self::DropKeepTurns => "Turns kept whole",
        }
    }

    /// The number saved now, for a limit of the Limits page, whose changes wait for
    /// Apply; `None` for one saved at once, or before the settings have come.
    fn saved(self, settings: Option<&dusk_protocol::config::Settings>) -> Option<u64> {
        let settings = settings?;
        Some(match self {
            Self::Agents => settings.max_agents_at_work as u64,
            Self::Timeout => settings.model_timeout_seconds.into(),
            Self::Attempts => settings.max_attempts.into(),
            Self::TeamAtOnce => settings.team_at_once.into(),
            Self::PlanText => settings.plan_text_chars.into(),
            Self::ResumeMinutes => (settings.resume_within_seconds / 60).into(),
            Self::IdleMinutes | Self::DropKeepTurns => return None,
        })
    }

    /// What the minus and the plus change the number by.
    fn step(self) -> u64 {
        match self {
            Self::PlanText => 1_000,
            _ => 1,
        }
    }
}

/// A limit's number with a minus and a plus, kept inside its bounds.
pub(in crate::pages::settings) fn stepper(
    ws: &Workspace,
    id: &'static str,
    value: u64,
    (min, max): (u64, u64),
    limit: Limit,
    cx: &mut Context<Workspace>,
) -> Div {
    let step = limit.step();
    // A limit of the Limits page shows the number waiting for Apply.
    let value = ws.limit_edit.pending_limit(limit).unwrap_or(value);
    let less = cx.listener(move |ws, _, _, cx| {
        crate::ui::reported::report("settings.limit_less", cx);
        ws.edit_limit(limit, value.saturating_sub(step).max(min), cx)
    });
    let more = cx.listener(move |ws, _, _, cx| {
        crate::ui::reported::report("settings.limit_more", cx);
        ws.edit_limit(limit, (value + step).min(max), cx)
    });
    let middle = if ws.limit_edit.limit == Some((limit, (min, max))) {
        div()
            .w(px(64.))
            // Escape leaves the number as it was; the input itself only lets it pass.
            .capture_key_down(cx.listener(|ws, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" {
                    ws.limit_edit.limit = None;
                    cx.notify();
                }
            }))
            .child(
                Input::new(&ws.limit_edit.input)
                    .fit(Height::Form)
                    .appearance(false),
            )
            .into_any_element()
    } else {
        div()
            .id(SharedString::from(format!("{id}-value")))
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .cursor_text()
            .child(value.to_string())
            .on_press(
                "settings.limit_type",
                cx.listener(move |ws, _, window, cx| {
                    ws.limit_edit.limit = Some((limit, (min, max)));
                    ws.limit_edit.input.update(cx, |input, cx| {
                        input.set_value(value.to_string(), window, cx);
                        input.focus(window, cx);
                    });
                    cx.notify();
                }),
            )
            .into_any_element()
    };
    controls::stepper(id, value, (min, max), middle, less, more, cx)
}

/// The limit whose number is being typed, with its bounds, and the box it is typed in;
/// and the changes on the Limits page that wait for Apply.
pub struct LimitEdit {
    pub limit: Option<(Limit, (u64, u64))>,
    pub input: Entity<InputState>,
    pub(super) pending: super::limits::Pending,
}

impl LimitEdit {
    pub fn new(window: &mut Window, cx: &mut App) -> Self {
        Self {
            limit: None,
            input: cx.new(|cx| InputState::new(window, cx)),
            pending: Default::default(),
        }
    }
}

/// Saves one limit through the core.
pub(super) async fn save_limit(
    client: &dusk_core::client::Client,
    limit: Limit,
    value: u64,
) -> anyhow::Result<()> {
    let settings = client.settings();
    match limit {
        Limit::Agents => settings.max_agents_at_work(value as usize).await,
        Limit::Timeout => settings.model_timeout(value as u32).await,
        Limit::Attempts => settings.max_attempts(value as u32).await,
        Limit::TeamAtOnce => settings.team_at_once(value as u32).await.map(drop),
        Limit::PlanText => settings.plan_text_chars(value as u32).await.map(drop),
        Limit::ResumeMinutes => settings
            .resume_within_seconds(value as u32 * 60)
            .await
            .map(drop),
        Limit::DropKeepTurns => settings.drop_keep_turns(value as u32).await.map(drop),
        // The status carries the minutes back.
        Limit::IdleMinutes => settings.idle_screen_minutes(value as u32).await.map(drop),
    }
}

/// The typed number, or why it is refused: it is no whole number, or it is outside the
/// bounds the minus and plus keep.
fn typed_limit(text: &str, (min, max): (u64, u64), name: &str) -> Result<u64, String> {
    let text = text.trim();
    let value = text
        .parse::<u64>()
        .map_err(|_| format!("{text:?} is not a whole number; {name} takes {min} to {max}"))?;
    match (min..=max).contains(&value) {
        true => Ok(value),
        false => Err(format!("{name} takes {min} to {max}, not {value}")),
    }
}

impl Workspace {
    /// Enter or leaving the box sets the typed number; one outside the bounds, or text
    /// that is no number, changes nothing and says why.
    pub fn commit_limit(&mut self, cx: &mut Context<Self>) {
        let Some((limit, bounds)) = self.limit_edit.limit.take() else {
            return;
        };
        cx.notify();
        let typed = self.limit_edit.input.read(cx).value();
        match typed_limit(typed.as_ref(), bounds, limit.name()) {
            Ok(value) => self.edit_limit(limit, value, cx),
            Err(reason) => self.fail(anyhow::anyhow!(reason), cx),
        }
    }

    /// A limit of the Limits page waits for Apply; any other is saved at once.
    fn edit_limit(&mut self, limit: Limit, value: u64, cx: &mut Context<Self>) {
        match limit.saved(self.settings.as_ref()) {
            Some(saved) => {
                self.limit_edit.pending.set_limit(limit, value, saved);
                cx.notify();
            }
            None => self.set_limit(limit, value, cx),
        }
    }

    fn set_limit(&mut self, limit: Limit, value: u64, cx: &mut Context<Self>) {
        self.core.call(
            cx,
            move |client| async move { save_limit(&client, limit, value).await },
            |ws, result, cx| match result {
                Ok(()) => ws.load_settings(cx),
                Err(error) => ws.fail(error, cx),
            },
        );
    }
}
