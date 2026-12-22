//! Interface picker layout, list rows and provider icons.

use super::*;

/// The button of Settings → Appearance: the chosen interface, opening the list.
pub fn button(ws: &Workspace, cx: &mut Context<Workspace>) -> Button {
    Button::new("settings-interface")
        .fit(Height::Form)
        .outline()
        .label(current_title(ws, cx))
        .dropdown_caret(true)
        .tooltip("Choose the interface the app opens with")
        .on_press(
            "settings.interface",
            cx.listener(|ws, _, window, cx| ws.open_interface_picker(window, cx)),
        )
}

/// The list, as the body of its window.
pub fn render(ws: &Workspace, cx: &mut Context<Workspace>) -> Div {
    let saved = cx.global::<Preference>().saved.clone();
    let rows = shown(ws, cx);
    let muted = cx.theme().muted_foreground;
    let mut list = div()
        .id("interfaces")
        .track_scroll(&ws.interface.scroll)
        .max_h(px(420.))
        .overflow_y_scroll()
        // The wheel over the list moves the list, not the page under it.
        .occlude()
        .flex()
        .flex_col()
        .gap_0p5()
        .px_1();
    for (index, entry) in rows.iter().enumerate() {
        list = list.child(row(ws, index, entry, entry.choice == saved, cx));
    }
    if rows.is_empty() {
        list = list.child(widgets::muted("No interfaces match", cx));
    }
    let more = widgets::row("interface-more", ws.interface.at == rows.len(), cx)
        .role(Role::Button)
        .child(widgets::icon(Icon::default().path(icons::STORE), muted))
        .child(div().flex_1().child("Get more in the Workshop"))
        .child(widgets::icon(IconName::ChevronRight, muted))
        .on_press(
            "interface.workshop",
            cx.listener(|ws, _, window, cx| ws.interfaces_in_workshop(window, cx)),
        );
    div()
        .key_context(CONTEXT)
        .on_action(cx.listener(|ws, _: &InterfaceUp, _, cx| ws.step_interface(-1, cx)))
        .on_action(cx.listener(|ws, _: &InterfaceDown, _, cx| ws.step_interface(1, cx)))
        .flex()
        .flex_col()
        .child(
            div().p_3().child(
                Input::new(&ws.interface.search)
                    .fit(Height::Form)
                    .prefix(widgets::icon(IconName::Search, muted))
                    .aria_label("Search interfaces"),
            ),
        )
        .child(list)
        .child(
            div()
                .mt_1()
                .p_1()
                .border_t_1()
                .border_color(cx.theme().border)
                .child(more),
        )
}

fn row(
    ws: &Workspace,
    index: usize,
    entry: &Entry,
    current: bool,
    cx: &mut Context<Workspace>,
) -> Stateful<Div> {
    let theme = cx.theme();
    let (muted, accent) = (theme.muted_foreground, theme.primary);
    let mut line = Vec::new();
    if !entry.authors.is_empty() {
        line.push(format!("by {}", entry.authors));
    }
    line.push(entry.off.clone().unwrap_or_else(|| entry.asks.clone()));
    let plugin = match &entry.choice {
        Choice::Plugin(name) => Some(name.clone()),
        Choice::Native => None,
    };
    // Tried beside this window without a restart: only what can start, and not twice.
    let beside = ws.interface.beside.as_deref();
    let try_now = plugin
        .clone()
        .filter(|name| entry.off.is_none() && beside != Some(name.as_str()))
        .map(|name| {
            Button::new(("interface-open-now", index))
                .ghost()
                .small()
                .label("Open now")
                .tooltip("Open it beside this window, without a restart")
                .on_press(
                    "interface.open_now",
                    cx.listener(move |ws, _, _, cx| {
                        // The row under the button is not pressed with it.
                        cx.stop_propagation();
                        ws.open_interface_beside(name.clone(), cx);
                    }),
                )
        });
    let running = plugin.as_deref().is_some_and(|name| beside == Some(name));
    let choice = entry.choice.clone();
    let off = entry.off.clone();
    widgets::row(("interface", index), index == ws.interface.at, cx)
        .role(Role::Button)
        .aria_label(entry.title.clone())
        .when(current, |row| row.aria_description("The chosen interface"))
        .h(px(ROW))
        .flex_none()
        .child(tile(ws, entry, cx))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .when(entry.off.is_some(), |text| text.opacity(0.6))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .font_weight(FontWeight::MEDIUM)
                                .child(entry.title.clone()),
                        )
                        .children(entry.tier.map(|each| tier::mark(each, cx))),
                )
                .child(
                    div()
                        .meta()
                        .truncate()
                        .text_color(muted)
                        .child(line.join(" \u{b7} ")),
                ),
        )
        .children(try_now)
        .when(running, |row| {
            row.child(div().meta().text_color(muted).child("Open"))
        })
        .when(current, |row| {
            row.child(widgets::icon(IconName::Check, accent))
        })
        .on_press(
            "interface.choose",
            cx.listener(move |ws, _, _, cx| match &off {
                Some(reason) => ws.toast(reason.clone(), cx),
                None => ws.choose_interface(choice.clone(), cx),
            }),
        )
}

/// The cover the Workshop has shown for it this session, or an icon in its place.
fn tile(ws: &Workspace, entry: &Entry, cx: &App) -> Div {
    let theme = cx.theme();
    let tile = div()
        .size(px(TILE))
        .flex_none()
        .rounded(px(crate::ui::radius::S))
        .overflow_hidden()
        .bg(theme.list_active)
        .flex()
        .items_center()
        .justify_center();
    let cover = match &entry.choice {
        Choice::Plugin(name) => listing_of(&ws.interface.listings, name)
            .map(|listing| ws.workshop.covers.shown(listing, false)),
        Choice::Native => None,
    };
    match (cover, &entry.choice) {
        (Some(Shown::Ready(image)), _) => {
            tile.child(img(image).size_full().object_fit(ObjectFit::Cover))
        }
        (_, Choice::Native) => tile.child(widgets::icon(
            Icon::default().path(icons::HOME),
            theme.foreground,
        )),
        (_, Choice::Plugin(_)) => tile.child(widgets::icon(
            Icon::default().path(icons::KIND_PLUGIN),
            theme.muted_foreground,
        )),
    }
}
