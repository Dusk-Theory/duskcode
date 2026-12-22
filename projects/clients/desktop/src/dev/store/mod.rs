//! A made-up plugin store for the screenshot tool, so the Workshop can be photographed
//! before the real store is online: twenty listings of every tier and kind, some
//! installed, one with an update, one that cannot run here, one this build cannot read,
//! one that asks for nothing,
//! one for the terminal only, packs (two of the official list written by somebody else,
//! so Verified), a clash, two from a mirror with their repository's GitHub stars, and a
//! source that failed, drawn with the Workshop's real covers and screenshots. Nothing
//! here is named after a company or wears its logo. They are built in only with the
//! feature.

use std::sync::Arc;

use dusk_protocol::{
    catalog::{PackSkill, SkillPack},
    plugin::{
        Auth, Client, Connector, ConnectorState, Contents, Cover, FilePreview, FileRef, Filed,
        Incompatibility, Kind, KindTab, Listing, Os, RepoStars, RunBy, Runs, ScreenshotRef,
        Section, ServerSpec, Sort, SourceFailure, Tier, UpdateReport,
    },
};
use gpui_kit::*;

use crate::{
    modal::Modal,
    pages::customize::{
        Shelf,
        plugins::{
            Confirm, Scope,
            workshop::{
                View,
                contents::{Loaded, Opened},
                covers::{self, Cover as Drawn},
                detail::Tab,
            },
        },
    },
    workspace::{Center, Workspace},
};

mod assets;
mod catalog;
mod packs;
use assets::*;
pub use catalog::listings;
use packs::*;
/// `fake=store`: the made-up listings in the Workshop instead of the store's, with the
/// Workshop's real covers and screenshots.
pub fn fake(ws: &mut Workspace, cx: &mut Context<Workspace>) {
    let mut listings = listings();
    listings.extend(skill_listings());
    for listing in &listings {
        if let (Some(cover), Some(bytes)) = (&listing.cover, art(&listing.name)) {
            ws.workshop
                .covers
                .0
                .insert(cover.sha256.clone(), Drawn::Ready(webp(bytes)));
        }
        let shots: Vec<Drawn> = screenshots(&listing.name)
            .into_iter()
            .map(|bytes| Drawn::Ready(webp(bytes)))
            .collect();
        if !shots.is_empty() {
            ws.workshop.shots.0.insert(covers::key(listing), shots);
        }
    }
    ws.workshop.listings = Some(listings);
    ws.workshop.packs = Some(packs());
    ws.workshop.failed_sources = vec![SourceFailure {
        source: "old-mirror".into(),
        error: "its list is not signed by the key it was added with".into(),
    }];
    ws.workshop.error = None;
    cx.notify();
}

/// `fake=suggest`: a chat whose agent put a card of three made-up listings in it, one of
/// them installed, read as the store's for the card; after `fake=store`.
pub fn suggest(ws: &mut Workspace, cx: &mut Context<Workspace>) {
    use crate::pages::chat::transcript::{Item, Transcript};
    use dusk_protocol::plugin::{Kind, Suggested, Suggestion};
    let listings = ws.workshop.listings.clone().unwrap_or_else(listings);
    let pick = |kind: Kind, installed: bool| {
        listings
            .iter()
            .find(|listing| listing.kind == kind && listing.installed.is_some() == installed)
            .map(Suggested::of)
    };
    let rows: Vec<Suggested> = [
        pick(Kind::Pack, false),
        pick(Kind::Plugin, true),
        pick(Kind::Skill, false),
    ]
    .into_iter()
    .flatten()
    .collect();
    let mut chat = Transcript::default();
    chat.push(
        Item::User {
            text: "Find me something for interface animation".into(),
            sequence: Some(1),
            answered: Vec::new(),
        },
        0,
    );
    chat.push(
        Item::Suggestion(Suggestion {
            label: "Design and interface animation skills".into(),
            listings: rows,
        }),
        0,
    );
    chat.push(
        Item::Assistant {
            text: "These two fit the motion work; add the one you want.".into(),
            reasoning: String::new(),
        },
        0,
    );
    ws.workshop.suggested.listings = Some(listings);
    ws.chats.insert("suggest".into(), chat);
    ws.shown = Some("suggest".into());
    ws.center = Center::Chat;
    cx.notify();
}

/// `workshop`: the Plugins shelf's Workshop shown, `workshop=connectors|skills|agents`
/// another shelf's, `workshop=installed:SHELF` a shelf's Installed list;
/// `workshop=install:NAME|remove:NAME`: its window that asks first; `workshop=busy:NAME`:
/// the row at work; `workshop=failed:NAME`: the row after a failure; `workshop=pack:NAME`:
/// a pack's page; `workshop=open:NAME`: a listing's window, `workshop=gallery:N` its Nth
/// picture, `workshop=tab:skills|contents|connectors` that tab; `workshop=hero:N`: the
/// Nth featured pick; `workshop=kind:all|plugins|interfaces|connectors|skills|agents`: that
/// kind tab; `workshop=category:KEY`: that category whole (`other` for Other);
/// `workshop=section:yours|most|new|updated`: that section whole; `workshop=search:TEXT`:
/// type in the search; `workshop=sort:N`: the Nth order; `workshop=only:verified|installed|compatible`:
/// that switch on; `workshop=add:`, `workshop=filters:`: that menu open;
/// `workshop=menu:NAME`: the row menu of an installed listing open; `workshop=back:`: what
/// Escape does; `workshop=coming:NAME`: its cover still coming; `workshop=offline:`: the
/// store could not be read again; `workshop=scroll:PX`: the page that far down;
/// `workshop=report`: what "Update all" did.
pub fn step(ws: &mut Workspace, value: &str, window: &mut Window, cx: &mut Context<Workspace>) {
    ws.center = Center::Customize;
    let (what, name) = value.split_once(':').unwrap_or((value, ""));
    // `connectors`, `skills`, `plugins` or `agents` shows that shelf's Discover;
    // `installed:SHELF` its Installed list.
    let named = |word: &str| Scope::ALL.into_iter().find(|scope| scope.noun() == word);
    let opening = named(what).is_some() || matches!(what, "" | "installed");
    if opening {
        let (scope, view) = match (named(what), what) {
            (Some(scope), _) => (scope, View::Discover),
            (None, "installed") => (named(name).unwrap_or_default(), View::Installed),
            _ => (Scope::Plugins, View::Discover),
        };
        ws.shelf = Shelf::of(scope);
        ws.show_view(scope, view, cx);
    }
    if ws.settings.is_none() {
        ws.load_settings(cx);
    }
    if ws.workshop.listings.is_none() {
        ws.load_store(cx);
    }
    if value == "report" {
        ws.workshop.report = Some(UpdateReport {
            updated: vec!["notes 2.1.0".into()],
            skipped: vec![(
                "telegram".into(),
                "it asks to reach https://api.example.org".into(),
            )],
        });
        cx.notify();
        return;
    }
    let listing = ws
        .workshop
        .listings
        .iter()
        .flatten()
        .find(|listing| listing.name == name)
        .cloned();
    match (what, listing) {
        _ if opening => {}
        ("pack", _) => ws.workshop.pack = Some(name.into()),
        ("open", Some(listing)) => {
            ws.workshop.gallery = 0;
            ws.workshop.filters = false;
            ws.modal = Some(Modal::Listing {
                source: listing.source,
                name: listing.name,
            });
        }
        ("gallery", _) => ws.workshop.gallery = name.parse().unwrap_or(0),
        ("tab", _) => {
            ws.workshop.detail_tab = match name {
                "skills" => Tab::Skills,
                "contents" => Tab::Contents,
                "connectors" => Tab::Connectors,
                _ => Tab::Overview,
            };
            if let Some(Modal::Listing { source, name }) = &ws.modal {
                ws.workshop.contents = Some(contents(source, name));
            }
        }
        ("hero", _) => ws.workshop.hero = name.parse().unwrap_or(0),
        ("kind", _) => {
            let tab = KindTab::ALL
                .into_iter()
                .find(|tab| tab.label().eq_ignore_ascii_case(name))
                .unwrap_or_default();
            ws.show_tab(tab, cx);
        }
        ("category", _) => ws.open_section(Some(Section::Filed(Filed::from_key(name))), cx),
        ("section", _) => {
            let section = match name {
                "most" => Section::MostUsed,
                "new" => Section::New,
                "updated" => Section::Updated,
                _ => Section::Yours,
            };
            ws.open_section(Some(section), cx);
        }
        ("search", _) => ws
            .shelf_search
            .update(cx, |search, cx| search.set_value(name, window, cx)),
        ("sort", _) => ws.workshop.sort = Sort::ALL[name.parse().unwrap_or(0) % Sort::ALL.len()],
        ("only", _) => match name {
            "verified" => ws.workshop.verified_only = true,
            "installed" => ws.workshop.installed_only = true,
            _ => ws.workshop.compatible_only = true,
        },
        ("add", _) => ws.workshop.add = true,
        ("filters", _) => ws.workshop.filters = true,
        ("menu", Some(listing)) => {
            ws.workshop.row_menu = Some(format!("{}-{}", listing.source, listing.name))
        }
        ("back", _) => {
            ws.close_top(window, cx);
        }
        ("scroll", _) => ws
            .shelf_scroll
            .set_offset(point(px(0.), px(-name.parse::<f32>().unwrap_or(0.)))),
        ("install", Some(listing)) => {
            ws.confirm_store(Confirm::Install(Box::new(listing)), window, cx)
        }
        ("remove", Some(listing)) => {
            ws.confirm_store(Confirm::Remove(name.into(), listing.kind), window, cx)
        }
        ("busy", Some(_)) => {
            ws.workshop.busy.insert(name.into(), "Installing...");
        }
        // The cover still coming; with `offline:` as well, one not fetched while offline.
        ("coming", Some(listing)) => {
            if let Some(cover) = &listing.cover {
                ws.workshop
                    .covers
                    .0
                    .insert(cover.sha256.clone(), Drawn::Loading);
            }
        }
        ("offline", _) => {
            ws.workshop.error = Some("the network is unreachable".into());
        }
        ("failed", Some(_)) => {
            ws.workshop.failed.insert(
                name.into(),
                "cannot install: the package size differs from the list".into(),
            );
        }
        _ => eprintln!(
            "workshop=install|remove|busy|failed|coming|pack|open|menu:NAME, gallery|hero|sort:N, \
             tab:skills, kind|category|section|search|only:WORD, add:, filters:, back:, \
             offline: or report: {value}"
        ),
    }
    cx.notify();
}
