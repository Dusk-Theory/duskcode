//! Clock input, day selection and local date labels.

use super::*;

/// The time: typed as 09:30, or picked from every half hour.
pub(super) fn time_field(editor: &Editor, cx: &mut Context<Workspace>) -> Div {
    let times = (0..48u8).map(|half| {
        Clock {
            hour: half / 2,
            minute: (half % 2) * 30,
        }
        .to_string()
    });
    // The list writes into the box through the workspace, which owns the window.
    let list = (editor.menu == Some(Menu::Time)).then(|| {
        let mut panel = div()
            .id("schedule-time-menu")
            .absolute()
            .top(px(40.))
            .right_0()
            .w(px(120.))
            .max_h(px(280.))
            .overflow_y_scroll()
            .p_1()
            .flex()
            .flex_col()
            .rounded(px(crate::ui::radius::L))
            .elevation(Level::Floating, cx)
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
        for (index, text) in times.enumerate() {
            let value = text.clone();
            panel = panel.child(
                widgets::menu_item(("schedule-time", index), cx)
                    .child(text)
                    .on_press(
                        "schedules.pick_time",
                        cx.listener(move |ws, _, window, cx| {
                            ws.pick_schedule_time(value.clone(), window, cx)
                        }),
                    ),
            );
        }
        widgets::on_top(widgets::appear("schedule-time-fade", panel))
    });
    div()
        .relative()
        .flex()
        .flex_row()
        .items_center()
        .gap_1()
        .child(
            div()
                .small()
                .text_color(cx.theme().muted_foreground)
                .child("at"),
        )
        .child(
            div()
                .w(px(84.))
                .child(Input::new(&editor.time).fit(Height::Form)),
        )
        .child(
            Button::new("schedule-time-list")
                .fit_square(Height::Form)
                .ghost()
                .icon(IconName::ChevronDown)
                .tooltip(crate::i18n::UI_PICK_A_TIME.get())
                .on_press(
                    "schedules.time_list",
                    cx.listener(|ws, _, _, cx| {
                        ws.edit_schedule(cx, |editor| {
                            editor.menu = (editor.menu != Some(Menu::Time)).then_some(Menu::Time);
                        });
                    }),
                ),
        )
        .children(list)
}

/// Seven toggles, Monday to Sunday, for a custom task.
pub(super) fn day_chips(days: u8, cx: &mut Context<Workspace>) -> Div {
    let mut row = div().flex().flex_row().gap_1();
    for (index, name) in DAY_NAMES.iter().enumerate() {
        let bit = 1u8 << index;
        let on = days & bit != 0;
        row = row.child(
            Button::new(("schedule-chip", index))
                .fit(Height::Inline)
                .label(*name)
                .map(|chip| if on { chip.primary() } else { chip.outline() })
                .on_press(
                    "schedules.day",
                    cx.listener(move |ws, _, _, cx| {
                        ws.edit_schedule(cx, move |editor| editor.days ^= bit);
                    }),
                ),
        );
    }
    row
}

pub(super) fn date_name(offset: u64) -> String {
    match offset {
        0 => "Today".to_owned(),
        1 => "Tomorrow".to_owned(),
        _ => Local::now()
            .date_naive()
            .checked_add_days(Days::new(offset))
            .map_or("Later".to_owned(), |date| {
                date.format("%a %-d %b").to_string()
            }),
    }
}
