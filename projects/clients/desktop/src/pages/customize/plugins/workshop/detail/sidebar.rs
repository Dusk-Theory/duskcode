//! Installation actions, origin, metadata and external links.

use super::*;

pub(super) fn side(ws: &Workspace, listing: &Listing, cx: &mut Context<Workspace>) -> Div {
    let theme = cx.theme();
    let (muted, warning, danger) = (theme.muted_foreground, theme.warning, theme.danger);
    let mut column = div()
        .flex()
        .flex_col()
        .flex_none()
        .gap(px(size::GAP_XL))
        .child(action(ws, listing, cx));
    let headless = !listing.supports(Client::Gui);
    let notes = [
        listing.clash.then(|| {
            (
                "Another source offers the same name; check where it comes from.".to_owned(),
                warning,
            )
        }),
        listing.unfit.clone().map(|why| (why, warning)),
        headless.then(|| ("Its panels do not show in this app.".to_owned(), muted)),
        ws.workshop
            .failed
            .get(&listing.name)
            .map(|error| (error.clone(), danger)),
    ];
    for (text, color) in notes.into_iter().flatten() {
        column = column.child(
            div()
                .flex()
                .flex_row()
                .items_start()
                .gap(px(size::GAP_S))
                .small()
                .text_color(color)
                .child(
                    Icon::new(IconName::TriangleAlert)
                        .size(px(size::ICON))
                        .text_color(color),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(capsule::clip(&text, LINE_CHARS)),
                ),
        );
    }
    let access = match (listing.kind, listing.permissions.is_empty()) {
        (Kind::Connector, _) => listing.permissions.clone(),
        (Kind::Plugin, true) => vec!["Nothing beyond its own folder".to_owned()],
        (Kind::Plugin, false) => listing.permissions.clone(),
        _ => vec!["Nothing: it is text the model reads; it runs nothing".to_owned()],
    };
    // What a listing this duskcode cannot read asks for is not known.
    if listing.incompatible.is_none() {
        column = column.child(list("What it may access", access, cx));
    }
    column
        .child(origin(listing, cx))
        .child(details(listing, cx))
}

/// The one thing to do (Install, Retry or Update, filled), or "Installed" with its
/// version; Remove under it, apart, in the danger colour.
pub(super) fn action(ws: &Workspace, listing: &Listing, cx: &mut Context<Workspace>) -> Div {
    let muted = cx.theme().muted_foreground;
    let mut block = div().flex().flex_col().gap(px(size::GAP_S));
    let failed = ws.workshop.failed.contains_key(&listing.name);
    let asks = match (
        ws.workshop.busy.get(&listing.name).copied(),
        &listing.installed,
        &listing.update,
    ) {
        (Some(doing), _, _) => {
            block = block.child(
                actions::busy(listing, "detail", doing)
                    .h(px(ACTION))
                    .w_full(),
            );
            false
        }
        (None, None, _) => {
            let label = if failed { "Retry" } else { "Install" };
            block = block.child(
                actions::install(listing, "detail", label.into(), true, cx)
                    .h(px(ACTION))
                    .w_full(),
            );
            true
        }
        (None, Some(_), Some(version)) => {
            block = block.child(
                actions::install(listing, "detail", format!("Update to {version}"), true, cx)
                    .h(px(ACTION))
                    .w_full(),
            );
            true
        }
        (None, Some(version), None) => {
            block = block.child(actions::state(
                IconName::Check,
                format!("Installed {version}"),
                cx.theme().success,
            ));
            false
        }
    };
    if asks && listing.incompatible.is_none() {
        block = block.child(
            div()
                .meta()
                .text_color(muted)
                .child("You are asked once more, with the list of what it may do."),
        );
    }
    if let Some(remove) = actions::remove(listing, "detail", ws, cx) {
        block = block.child(div().flex().pt(px(size::GAP_L)).child(remove));
    }
    block
}

/// The tier's mark, what it means, and the source by name.
fn origin(listing: &Listing, cx: &App) -> Div {
    let muted = cx.theme().muted_foreground;
    let source = match listing.source.as_str() {
        "" => "none, found on this machine",
        source => dusk_protocol::plugin::source_label(source),
    };
    div()
        .flex()
        .flex_col()
        .gap(px(size::GAP_XS))
        .child(
            div()
                .group_name()
                .text_color(muted)
                .child("Where it comes from"),
        )
        .child(tier::mark(listing.tier, cx))
        .child(
            div()
                .small()
                .text_color(muted)
                .child(tier::about(listing.tier)),
        )
        .child(fact("Source", source.to_owned(), cx))
        .children(listing.upstream.as_ref().map(|upstream| {
            div()
                .flex()
                .flex_col()
                .gap(px(size::GAP_XS))
                .child(fact("From", upstream.clone(), cx))
                .child(div().small().text_color(muted).child(
                    "Fetched from the author's repository; not copied or changed by duskcode.",
                ))
        }))
}

/// The version, the dates in words, the license, and the addresses of its page and its
/// origin with the external glyph.
fn details(listing: &Listing, cx: &mut Context<Workspace>) -> Div {
    let muted = cx.theme().muted_foreground;
    let mut block = div()
        .flex()
        .flex_col()
        .gap(px(size::GAP_XS))
        .child(div().group_name().text_color(muted).child("Details"))
        .child(fact("Version", listing.version.clone(), cx));
    if let Some(date) = day(listing.created.as_deref()) {
        block = block.child(fact("Released", date, cx));
    }
    if let Some(date) = day(listing.updated.as_deref()) {
        block = block.child(fact("Updated", date, cx));
    }
    if let Some(version) = &listing.installed {
        block = block.child(fact("Installed", version.clone(), cx));
    }
    if !listing.license.is_empty() {
        block = block.child(fact("License", listing.license.clone(), cx));
    }
    let links = [
        ("detail-homepage", "Page", listing.homepage.as_deref()),
        ("detail-origin", "Origin", listing.origin.as_deref()),
    ];
    for (id, label, url) in links {
        if let Some(url) = url {
            block = block.children(link(id, label, url, cx));
        }
    }
    block
}

/// A label and an `https` address shown as its host and path, opened on a click; none
/// for an address that is not one.
pub(super) fn link(id: &'static str, label: &'static str, url: &str, cx: &App) -> Option<Div> {
    let muted = cx.theme().muted_foreground;
    let shown = address(url)?;
    let url = url.to_owned();
    Some(
        div()
            .flex()
            .flex_row()
            .items_center()
            .small()
            .child(
                div()
                    .flex_none()
                    .w(px(SIDE / 3.))
                    .text_color(muted)
                    .child(label),
            )
            .child(
                div().flex_1().min_w_0().child(
                    Button::new(id)
                        .link()
                        .icon(Icon::new(IconName::ExternalLink))
                        .label(shown)
                        .tooltip(url.clone())
                        .on_press("workshop.open_link", move |_, _, cx| cx.open_url(&url)),
                ),
            ),
    )
}

/// A label and its value on one row.
fn fact(label: &'static str, value: String, cx: &App) -> Div {
    div()
        .flex()
        .flex_row()
        .small()
        .child(
            div()
                .flex_none()
                .w(px(SIDE / 3.))
                .text_color(cx.theme().muted_foreground)
                .child(label),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(capsule::clip(&value, LINE_CHARS)),
        )
}

/// A titled list of plain lines.
pub(super) fn list(title: &str, lines: Vec<String>, cx: &App) -> Div {
    let muted = cx.theme().muted_foreground;
    div()
        .flex()
        .flex_col()
        .gap(px(size::GAP_XS))
        .child(div().group_name().text_color(muted).child(title.to_owned()))
        .children(
            lines
                .into_iter()
                .map(|line| div().small().child(capsule::clip(&line, LINE_CHARS))),
        )
}
