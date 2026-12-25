//! The page of a chat not started yet: a line in a warm serif, as on a cafe's board, that
//! changes with the time of day, and under it where the first message will go.

use crate::ui::Reported;
use chrono::Timelike;
use gpui_kit::{component::ActiveTheme, *};

use crate::{ui::Type, workspace::Workspace};

/// Warm serif faces, the first one installed is used; the interface font otherwise.
const FACES: &[&str] = &[
    "Fraunces",
    "Playfair Display",
    "Cormorant Garamond",
    "Iowan Old Style",
    "Palatino",
    "Baskerville",
    "Georgia",
    "DejaVu Serif",
    "Liberation Serif",
];

const MORNING: &[crate::i18n::Text] = &[
    crate::i18n::UI_FRESH_PAGE_FRESH_COFFEE_WHAT_ARE_WE,
    crate::i18n::UI_GOOD_MORNING_WHAT_MATTERS_MOST_TODAY,
    crate::i18n::UI_THE_DAY_IS_STILL_QUIET_A_GOOD,
    crate::i18n::UI_MORNING_TELL_ME_THE_IDEA_BEFORE_IT,
];
const DAY: &[crate::i18n::Text] = &[
    crate::i18n::UI_WHAT_SHALL_WE_BUILD_TODAY,
    crate::i18n::UI_GOT_AN_IDEA_WORTH_A_SECOND_CUP,
    crate::i18n::UI_PULL_UP_A_CHAIR_WHAT_S_ON,
    crate::i18n::UI_SMALL_STEP_OR_BIG_LEAP_I_M,
    crate::i18n::UI_LET_S_TURN_THAT_THOUGHT_INTO_SOMETHING,
];
const EVENING: &[crate::i18n::Text] = &[
    crate::i18n::UI_DUSK_IS_A_GOOD_HOUR_FOR_A,
    crate::i18n::UI_THE_LIGHT_IS_GOING_SOFT_WHAT_ARE,
    crate::i18n::UI_ONE_MORE_GOOD_THING_BEFORE_THE_DAY,
    crate::i18n::UI_EVENING_LET_S_MAKE_TOMORROW_S_WORK,
];
const NIGHT: &[crate::i18n::Text] = &[
    crate::i18n::UI_STILL_UP_LET_S_MAKE_IT_COUNT,
    crate::i18n::UI_THE_QUIET_HOURS_NOBODY_WILL_INTERRUPT_US,
    crate::i18n::UI_NIGHT_SHIFT_I_LL_KEEP_THE_LAMP,
];

/// The line for this hour; it holds for the hour and differs from day to day.
fn line(now: chrono::DateTime<chrono::Local>) -> &'static str {
    let lines = match now.hour() {
        5..=10 => MORNING,
        11..=16 => DAY,
        17..=21 => EVENING,
        _ => NIGHT,
    };
    let turn = now.timestamp() / 3600;
    lines[turn.rem_euclid(lines.len() as i64) as usize].get()
}

pub(super) fn render(ws: &Workspace, cx: &mut Context<Workspace>) -> Div {
    let hint = if ws.temporary_next {
        ws.selected_project().map_or_else(
            || {
                crate::i18n::UI_TEMPORARY_CHAT_OUTSIDE_PROJECTS_GONE_WHEN_THE
                    .get()
                    .to_owned()
            },
            |project| {
                crate::i18n::UI_TEMPORARY_CHAT_IN_GONE_WHEN_THE_APP_CLOSES
                    .get()
                    .replace("{}", &project.name)
            },
        )
    } else if ws.projects.is_empty() {
        crate::i18n::UI_A_PROJECT_IS_A_FOLDER_THE_AGENTS_ALT
            .get()
            .to_owned()
    } else if let Some(project) = ws.selected_project() {
        crate::i18n::UI_WRITE_A_MESSAGE_TO_START_A_CHAT_IN
            .get()
            .replace("{}", &project.name)
    } else {
        crate::i18n::UI_WRITE_A_MESSAGE_TO_START_A_CHAT
            .get()
            .to_owned()
    };
    let add_project = (ws.projects.is_empty() && !ws.temporary_next).then(|| {
        crate::ui::action("welcome-add-project", crate::i18n::UI_ADD_A_PROJECT.get()).on_press(
            "welcome.add_project",
            cx.listener(|ws, _, window, cx| ws.open_form(None, window, cx)),
        )
    });
    let theme = cx.theme();
    let face = FACES
        .iter()
        .find(|face| ws.fonts.iter().any(|family| family == *face));
    let mut greeting = div()
        .max_w(px(620.))
        .text_center()
        .text_size(rems(2.1))
        .line_height(relative(1.25))
        .italic()
        .text_color(theme.foreground.opacity(0.92))
        .child(line(chrono::Local::now()));
    if let Some(face) = face {
        greeting = greeting.font_family(*face);
    }
    div()
        .size_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_4()
        .px_8()
        .child(
            div()
                .relative()
                .flex()
                .flex_col()
                .items_center()
                .children(crate::effects::sky::chosen(ws, cx).0.then(|| dusk(cx)))
                .child(greeting),
        )
        .child(
            div()
                .small()
                .text_center()
                .text_color(theme.muted_foreground)
                .child(hint),
        )
        // With no project yet there is one thing to do, and it is offered here.
        .children(add_project)
}

/// Keep the decoration outside the text flow, so neither the greeting nor
/// its controls move when the sky is switched off.
fn dusk(cx: &App) -> Div {
    let warm = cx.theme().primary;
    let iris = crate::ui::theme::identity(cx);
    let mut sky = div()
        .absolute()
        .bottom_full()
        .mb_6()
        .w(px(232.))
        .h(px(76.))
        .flex()
        .items_end()
        .justify_center();
    for (x, y, radius) in [
        (12., 43., 1.),
        (44., 22., 2.),
        (73., 36., 1.),
        (144., 9., 1.),
        (177., 30., 2.5),
        (204., 44., 1.),
    ] {
        let color = warm.blend(iris.opacity(x / 232.)).opacity(0.8);
        sky = sky.child(
            div()
                .absolute()
                .top(px(y))
                .left(px(x))
                .flex()
                .items_center()
                .justify_center()
                .size(px(radius * 4.))
                .child(div().absolute().w_full().h(px(1.)).bg(color))
                .child(div().w(px(1.)).h_full().bg(color)),
        );
    }
    for (x, angle) in [(0., 90.), (144., 270.)] {
        sky = sky.child(
            div()
                .absolute()
                .bottom(px(15.))
                .left(px(x))
                .w(px(88.))
                .h(px(1.))
                .bg(linear_gradient(
                    angle,
                    linear_color_stop(iris.opacity(0.), 0.),
                    linear_color_stop(warm.opacity(0.52), 1.),
                )),
        );
    }
    sky.child(crate::ui::widgets::wordmark::horizon(56., cx))
}
