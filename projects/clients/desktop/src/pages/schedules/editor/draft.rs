//! Build and validate a scheduled task from editor state.

use super::*;

/// A task as a draft, for a change that keeps everything but whether it is on.
pub fn draft_of(task: &Schedule, enabled: bool) -> ScheduleDraft {
    ScheduleDraft {
        id: Some(task.id.clone()),
        project_id: task.project_id.clone(),
        prompt: task.prompt.clone(),
        repeat: task.repeat.clone(),
        enabled,
        model: task.model.clone(),
    }
}

pub(super) fn draft(editor: &Editor, cx: &App) -> anyhow::Result<ScheduleDraft> {
    let typed = editor.time.read(cx).value().to_string();
    let once = |at: Clock| -> Result<i64, String> {
        let date = Local::now()
            .date_naive()
            .checked_add_days(Days::new(editor.date))
            .ok_or("the date is out of range")?;
        let time = NaiveTime::from_hms_opt(u32::from(at.hour), u32::from(at.minute), 0)
            .ok_or("write the time as 09:30")?;
        let moment = Local
            .from_local_datetime(&date.and_time(time))
            .earliest()
            .ok_or("that time does not exist on this day")?;
        Ok(moment.timestamp_millis())
    };
    let repeat = editor
        .kind
        .repeat(&typed, editor.interval, editor.day, editor.days, once)
        .map_err(anyhow::Error::msg)?;
    Ok(ScheduleDraft {
        id: editor.id.clone(),
        project_id: editor.project_id.clone(),
        prompt: editor.prompt.read(cx).value().to_string(),
        repeat,
        enabled: editor.enabled,
        model: editor.model.clone(),
    })
}

pub(super) fn clock_of(time: NaiveTime) -> Clock {
    use chrono::Timelike;
    Clock {
        hour: u8::try_from(time.hour()).unwrap_or(0),
        minute: u8::try_from(time.minute()).unwrap_or(0),
    }
}
