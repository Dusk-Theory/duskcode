//! The list the interface is chosen from: the native window first, then every plugin
//! that brings an interface and runs here, under a search. It opens over the window from
//! Settings → Appearance and from the app menu ("Switch Interface..."), so it is reached
//! the same way whatever is on screen. Typing filters by title and author, Up and Down
//! move, Enter picks the lit row.
//!
//! Choosing a plugin saves it and starts the app again in it; "Open now" starts it beside
//! this window to try it. What a row says about a plugin beyond its title (authors, tier,
//! cover) is the store's word, read once when the list first opens.

use crate::ui::Reported;
use dusk_protocol::{
    config::PluginInfo,
    plugin::{Client, Kind, Listing, Order, Os, Scope, Tier},
};
use gpui_kit::{
    component::{
        ActiveTheme, Icon, IconName, Sizable,
        button::{Button, ButtonVariants},
        input::{Input, InputEvent, InputState},
    },
    prelude::FluentBuilder,
    *,
};

use super::{
    Choice, Preference,
    carry::{self, Left},
    launch::{self, Then},
};
use crate::{
    modal::Modal,
    pages::customize::plugins::workshop::{covers::Shown, tier},
    ui::{
        Type,
        controls::{Fit, Height},
        icons, widgets,
    },
    workspace::{Center, Workspace},
};

actions!(duskcode, [SwitchInterface, InterfaceUp, InterfaceDown]);

mod selection;
mod view;
pub use view::{button, render};

/// The list's own place in the key contexts, for its arrows.
const CONTEXT: &str = "InterfacePicker";
pub const WIDTH: f32 = 520.;
const ROW: f32 = 52.;
const TILE: f32 = 32.;

/// The menu's action, and the arrows over the search box: the box binds Up and Down for
/// its own lines, so the list's are bound after it, on the box inside the list.
pub fn bind(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("up", InterfaceUp, Some("InterfacePicker > Input")),
        KeyBinding::new("down", InterfaceDown, Some("InterfacePicker > Input")),
    ]);
    // Heard with no window too: it opens the native one on the list.
    cx.on_action(|_: &SwitchInterface, cx| launch::show_native(Then::Pick, cx));
}

pub struct Picking {
    pub search: Entity<InputState>,
    /// What the search held when the lit row was last set.
    typed: String,
    /// The lit row; the one after the last is "Get more in the Workshop".
    at: usize,
    scroll: ScrollHandle,
    /// The store's listings of interface plugins.
    listings: Vec<Listing>,
    asked: bool,
    /// The plugin whose interface runs beside this window.
    beside: Option<String>,
}

impl Picking {
    pub fn new(window: &mut Window, cx: &mut Context<Workspace>) -> Self {
        let search = cx.new(|cx| {
            InputState::new(window, cx).placeholder(crate::i18n::UI_SEARCH_INTERFACES.get())
        });
        cx.subscribe_in(&search, window, |ws, _, event: &InputEvent, window, cx| {
            if let InputEvent::PressEnter { .. } = event {
                ws.pick_lit_interface(window, cx);
                return;
            }
            // A new search lights its first match.
            let typed = query(ws, cx);
            if typed != ws.interface.typed {
                ws.interface.typed = typed;
                ws.interface.at = 0;
            }
            cx.notify();
        })
        .detach();
        Self {
            search,
            typed: String::new(),
            at: 0,
            scroll: ScrollHandle::new(),
            listings: Vec::new(),
            asked: false,
            beside: None,
        }
    }
}

/// One row of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub choice: Choice,
    pub title: String,
    /// One line, as the store gives it; empty when it gives none.
    pub authors: String,
    pub tier: Option<Tier>,
    /// What it asks for, in a few words.
    pub asks: String,
    /// Why it cannot be chosen now.
    pub off: Option<String>,
}

/// The rows for `query` (lowercase): the native window first, then the interface plugins
/// that run here by title. A plugin that is off or broken is listed, and says so.
pub fn entries(plugins: &[PluginInfo], listings: &[Listing], query: &str) -> Vec<Entry> {
    let mut rows = vec![Entry {
        choice: Choice::Native,
        title: crate::i18n::UI_NATIVE.get().to_owned(),
        authors: "Duskcode".to_owned(),
        tier: None,
        asks: "The window built into the app".to_owned(),
        off: None,
    }];
    let mut brought: Vec<Entry> = plugins
        .iter()
        .filter(|plugin| runs_here(plugin))
        .filter_map(|plugin| {
            let listing = listing_of(listings, &plugin.name);
            Some(Entry {
                choice: Choice::Plugin(plugin.name.clone()),
                title: plugin.interface.clone()?,
                authors: listing.map(|l| l.author.clone()).unwrap_or_default(),
                tier: listing.map(|l| l.tier),
                asks: asks(&plugin.permissions),
                off: match (&plugin.problem, plugin.enabled) {
                    (Some(problem), _) => Some(problem.clone()),
                    (None, false) => Some("Switch it on in Plugins".to_owned()),
                    (None, true) => None,
                },
            })
        })
        .collect();
    brought.sort_by_key(|entry| entry.title.to_lowercase());
    rows.extend(brought);
    rows.retain(|entry| {
        query.is_empty()
            || entry.title.to_lowercase().contains(query)
            || entry.authors.to_lowercase().contains(query)
    });
    rows
}

/// The store's listing of an installed plugin, when the store was read and has one.
fn listing_of<'a>(listings: &'a [Listing], plugin: &str) -> Option<&'a Listing> {
    listings
        .iter()
        .find(|listing| listing.name == plugin && listing.installed.is_some())
}

/// Whether the plugin is made for this system and for the desktop app.
fn runs_here(plugin: &PluginInfo) -> bool {
    let system = plugin.platforms.is_empty()
        || Os::current().is_some_and(|os| plugin.platforms.contains(&os));
    system && plugin.supports(Client::Gui)
}

/// What an interface asks for, short, from the lines its user agreed to (`docs/plugins.md`,
/// "What the user agrees to"): every interface acts as the user, a need adds a word.
fn asks(permissions: &[String]) -> String {
    let mut words = vec!["Acts as you"];
    let has = |part: &str| permissions.iter().any(|line| line.contains(part));
    if has("in your own shell") {
        words.push("terminal");
    }
    if has("write files in your projects") {
        words.push("writes files");
    }
    if has("your MCP servers") {
        words.push("MCP servers");
    }
    words.join(" \u{b7} ")
}

fn query(ws: &Workspace, cx: &App) -> String {
    ws.interface.search.read(cx).value().trim().to_lowercase()
}

fn shown(ws: &Workspace, cx: &App) -> Vec<Entry> {
    entries(&ws.status.plugins, &ws.interface.listings, &query(ws, cx))
}

/// The chosen interface by its title, for the button that opens the list.
pub fn current_title(ws: &Workspace, cx: &App) -> String {
    match &cx.global::<Preference>().saved {
        Choice::Native => crate::i18n::UI_NATIVE.get().to_owned(),
        Choice::Plugin(name) => ws
            .status
            .plugins
            .iter()
            .find(|plugin| plugin.name == *name)
            .and_then(|plugin| plugin.interface.clone())
            .unwrap_or_else(|| name.clone()),
    }
}

#[cfg(test)]
mod tests;
