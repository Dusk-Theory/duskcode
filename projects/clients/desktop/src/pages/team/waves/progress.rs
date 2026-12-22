//! Compact task progress, status squares and activity marks.

use super::*;

/// "2 running · 2 done · 1 needs you", the last part brighter, behind the accent's dot.
/// The lead's tasks only: a review rides on its task, and the critic is the core's.
pub fn summary(tasks: &[Task], cx: &App) -> Div {
    let theme = cx.theme();
    let work = || tasks.iter().filter(|task| task.duty == TaskDuty::Work);
    let running = work().filter(|task| task.status.at_work()).count();
    let done = work()
        .filter(|task| task.status == TaskStatus::Done)
        .count();
    let need = tasks.iter().filter(|task| for_user(task)).count();
    // Each part whole, the dot that parts them leading the next: a narrow card wraps the
    // line between parts rather than cutting one.
    let mut parts = Vec::new();
    if running > 0 {
        parts.push(div().child(format!("{running} running")));
    }
    parts.push(div().child(format!("{done} done")));
    if need > 0 {
        parts.push(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_1p5()
                .text_color(theme.foreground.opacity(0.8))
                .child(div().size(px(6.)).rounded_full().bg(theme.primary))
                .child(format!("{need} needs you")),
        );
    }
    let mut line = div()
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap_x_1()
        .small()
        .text_color(theme.muted_foreground);
    for (at, part) in parts.into_iter().enumerate() {
        line = line.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_1()
                .when(at > 0, |part| part.child("\u{00B7}"))
                .child(part),
        );
    }
    line
}

/// A wave's tasks as small squares in a row, one each, coloured by state. A square of a
/// task that just came, by `came`, fades in.
pub fn squares(
    tasks: &[Task],
    wave: &[usize],
    came: Option<&HashMap<String, Instant>>,
    cx: &App,
) -> Div {
    let mut row = div().flex().flex_row().flex_wrap().gap_1();
    let mut moving = false;
    for &at in wave {
        let task = &tasks[at];
        let mut square = square(task, cx);
        let arriving = came
            .and_then(|came| came.get(&task.task_id))
            .and_then(|&since| {
                activity::arriving(since, ARRIVE, cx)
                    .or_else(|| (since > Instant::now()).then_some(0.))
            });
        if let Some(t) = arriving {
            square = square.opacity(t);
            moving = true;
        }
        row = match task.status == TaskStatus::Running && arriving.is_none() {
            true => row.child(breathe(square)),
            false => row.child(square),
        };
    }
    row.when(moving, |row| row.child(activity::next_frame()))
}

/// What runs breathes, slowly: dimmer and back once every `BREATH`.
pub fn breathe<E: IntoElement + Styled + 'static>(mark: E) -> impl IntoElement {
    mark.looping(BREATH, |mark, phase| {
        let deep = 0.5 - 0.5 * (phase * std::f32::consts::TAU).cos();
        mark.opacity(1. - 0.45 * deep)
    })
    .breathing()
}

pub(super) fn square(task: &Task, cx: &App) -> Div {
    mark_square(RunMark::of_task(task), cx)
}

/// Done is a quiet fill, running the accent; open is a hollow outline, waiting for a
/// decision an accent ring, failed the danger's fill, blocked the warning's ring. The
/// chat's run cards draw their tasks and agents with it too.
pub fn mark_square(mark: RunMark, cx: &App) -> Div {
    let theme = cx.theme();
    let square = div().flex_none().size(px(SQUARE)).rounded(px(2.5));
    match mark {
        RunMark::Done => square.bg(theme.foreground.opacity(0.26)),
        RunMark::Running => square.bg(theme.primary),
        RunMark::Failed => square.bg(theme.danger),
        RunMark::Waiting | RunMark::Confirm => square.border_1().border_color(theme.primary),
        RunMark::Blocked => square.border_1().border_color(theme.warning),
        RunMark::Open => square
            .border_1()
            .border_color(theme.foreground.opacity(0.3)),
    }
}
