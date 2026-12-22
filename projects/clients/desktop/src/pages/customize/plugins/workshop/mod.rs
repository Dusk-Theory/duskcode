//! The Workshop: what the store's sources offer, read through the core once for every
//! kind, as one page. A toolbar (search, kind tabs, filters and order, Add), the rail of
//! categories, then the landing's sections: what is installed here, the featured picks,
//! the most used, the new, the recently updated and one per category, each opening whole
//! with "Show all"; a search or a category shows its rows the same way. A row opens the
//! listing's window, a pack also has a page of its skills and their switches. The core
//! checks the lists and sorts them; the page narrows and orders what it read with the
//! protocol's `StoreFilter`, `Sort` and `Section`, and asks before anything changes.

mod capsule;
pub mod covers;
pub mod detail;
pub mod filters;
mod install;
mod listing;
mod navigation;
mod pack;
mod reports;
mod rows;
mod sections;
pub mod suggested;
mod toolbar;
use reports::*;

use crate::ui::Reported;
use covers::placeholder;
pub use detail::{connectors, contents};
pub use listing::tier;
use listing::{actions, byline};
use sections::{grid, hero};

use std::{collections::HashMap, time::Instant};

use dusk_protocol::{
    catalog::SkillPack,
    client::Switch as CoreSwitch,
    plugin::{
        Client, Kind, KindTab, Listing, Order, Section, Sort, SourceFailure, StoreFilter, Tier,
        UpdateReport,
    },
};
use gpui_kit::{
    component::{
        ActiveTheme, Icon, IconName,
        button::{Button, ButtonVariants},
    },
    *,
};

use super::Confirm;
use crate::{
    modal::{Modal, detail::Detail},
    ui::{Type, controls, size, widgets},
    workspace::Workspace,
};

pub use capsule::clip;
pub use dusk_protocol::plugin::Scope;
pub use grid::Grid;

/// "Discover | Installed" of a page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Discover,
    Installed,
}

#[derive(Default)]
pub struct Workshop {
    /// What each shelf shows, once the user chose; until then Discover when nothing is
    /// installed there, Installed otherwise.
    pub views: HashMap<Scope, View>,
    /// The shelf of Customize the Workshop was opened from.
    pub scope: Scope,
    /// The kind tab in view; it starts on the shelf's.
    pub tab: KindTab,
    /// The store's listings of every kind, once read; kept while it is read again.
    pub listings: Option<Vec<Listing>>,
    /// The sources the last read could not reach; the others are listed all the same.
    pub failed_sources: Vec<SourceFailure>,
    pub loading: bool,
    /// Why the store could not be asked at all.
    pub error: Option<String>,
    /// Listings being installed or removed, by name, with what the card says meanwhile.
    pub busy: HashMap<String, &'static str>,
    /// Why the last install or removal of a listing failed, by name.
    pub failed: HashMap<String, String>,
    /// The order of a section shown whole and of a search.
    pub sort: Sort,
    /// The filter menu's switches.
    pub verified_only: bool,
    pub installed_only: bool,
    pub compatible_only: bool,
    /// The filter menu is open; when it last closed, so the click that closed it does
    /// not open it again.
    pub filters: bool,
    pub filters_closed: Option<Instant>,
    /// The Add menu, the same way.
    pub add: bool,
    pub add_closed: Option<Instant>,
    /// The row whose "..." menu is open, by its key, and when one last closed.
    pub row_menu: Option<String>,
    pub row_menu_closed: Option<Instant>,
    /// The featured pick in view.
    pub hero: usize,
    /// The section shown whole after "Show all" or a category; the landing when none.
    pub section: Option<Section>,
    /// How many rows a section or a search shows, grown by "Show more".
    pub shown: usize,
    /// Where the landing was scrolled to when a section opened, so Back returns there.
    pub landing_scroll: Option<Point<Pixels>>,
    /// The skill packs here, with their switches.
    pub packs: Option<Vec<SkillPack>>,
    /// The Skills shelf asked for the packs once, so a failed read is not asked again
    /// on every frame.
    pub packs_asked: bool,
    /// The pack whose page is open, by name.
    pub pack: Option<String>,
    pub covers: covers::Covers,
    pub shots: covers::Shots,
    /// The open listing's window: its tab in view, the picture in view and its strip.
    pub detail_tab: detail::Tab,
    /// The files of the listing last shown on its Contents tab.
    pub contents: Option<contents::Opened>,
    pub gallery: usize,
    pub strip: ScrollHandle,
    /// What an install of the Unverified listing being confirmed would write, read by the
    /// core before the yes is offered.
    pub review: Option<Reviewed>,
    /// What the last "Update all" did, until it is closed.
    pub report: Option<UpdateReport>,
    pub updating: bool,
    /// The page's width as last drawn, which the grid's columns come from.
    pub measured: grid::Measured,
    /// Every listing of every kind, read for the cards the agent put in a chat: what
    /// their rows say of being installed, and what their Add installs.
    pub suggested: suggested::Read,
}

/// The review of an Unverified listing: being read, read, or why it could not be.
pub enum Reviewed {
    Reading,
    Read(Box<dusk_protocol::plugin::Review>),
    Failed(String),
}

impl Workshop {
    /// The kind tab, the search `query`, the section's category and the switches chosen,
    /// as one filter.
    pub fn filter(&self, query: &str) -> StoreFilter<'_> {
        let category = match self.section {
            Some(Section::Filed(filed)) => Some(filed.key()),
            _ => None,
        };
        StoreFilter::new(None, query, &[], &[], category)
            .client(Client::Gui)
            .tab(self.tab)
            .switches(
                self.verified_only,
                self.installed_only,
                self.compatible_only,
            )
    }

    /// The landing's listings: the tab and the switches, no search and no category.
    pub fn landing(&self) -> Vec<&Listing> {
        let filter = StoreFilter::new(None, "", &[], &[], None)
            .client(Client::Gui)
            .tab(self.tab)
            .switches(
                self.verified_only,
                self.installed_only,
                self.compatible_only,
            );
        filter.visible(self.listings.as_deref().unwrap_or_default())
    }

    /// The packs here that no listing names, under the filters of `query`.
    pub fn local_packs(&self, query: &str) -> Vec<&SkillPack> {
        let packs = self.packs.as_deref().unwrap_or_default();
        let listings = self.listings.as_deref().unwrap_or_default();
        self.filter(query).local_packs(packs, listings)
    }
}

/// How many rows a section or a search shows at first, and adds with "Show more".
pub const PAGE: usize = 30;

pub fn render(ws: &Workspace, query: &str, window: &Window, cx: &mut Context<Workspace>) -> Div {
    let shop = &ws.workshop;
    let grid = Grid::of(ws, window, cx);
    // The page fills the column so its width can be measured; the page stays inside it.
    let measured = div()
        .relative()
        .w_full()
        .child(grid::measure(&shop.measured));
    if let Some(name) = &shop.pack
        && shop.listings.is_some()
    {
        return measured.child(pack::render(ws, name, grid, cx));
    }
    let mut page = div()
        .flex()
        .flex_col()
        .gap(px(size::GAP_XL))
        .w(px(grid.width))
        .child(toolbar::render(ws, cx));
    let Some(listings) = &shop.listings else {
        let state = match &shop.error {
            Some(error) if !shop.loading => unreachable_store(error, cx),
            _ => crate::ui::loading("Reading the Workshop...", cx),
        };
        return measured.child(page.child(state));
    };
    if let Some(rail) = toolbar::rail(ws, cx) {
        page = page.child(rail);
    }
    let mut notes = div().flex().flex_col().gap(px(size::GAP_M));
    if let Some(error) = shop.error.as_ref().filter(|_| !shop.loading) {
        notes = notes.child(widgets::muted(
            format!("The store could not be read again: {error}"),
            cx,
        ));
    }
    if let Some(report) = &shop.report {
        notes = notes.child(update_report(report, cx));
    }
    if !shop.failed_sources.is_empty() {
        notes = notes.child(failed_sources(&shop.failed_sources, cx));
    }
    let _ = listings;
    measured.child(
        page.child(notes)
            .child(sections::render(ws, query, grid, cx)),
    )
}

/// The listing a window or a page is about, by its source and name.
pub fn find<'a>(ws: &'a Workspace, source: &str, name: &str) -> Option<&'a Listing> {
    let shop = &ws.workshop;
    shop.listings
        .iter()
        .flatten()
        .chain(shop.suggested.listings.iter().flatten())
        .find(|listing| listing.source == source && listing.name == name)
}

/// "Workshop  Discover | Installed" of a shelf, and while the listings are shown "Update
/// all" and a refresh. There is no auto-update switch: the core has no such setting, and
/// a client keeps no timers of its own.
pub fn switch(ws: &Workspace, scope: Scope, cx: &mut Context<Workspace>) -> Div {
    let open = ws.view(scope) == View::Discover;
    let view = |id: &'static str, label: &'static str, this: View| {
        let id = SharedString::from(format!("{}-{id}", scope.noun()));
        controls::text_choice(id, label, ws.view(scope) == this, cx).on_press(
            "workshop.view",
            cx.listener(move |ws, _, _, cx| ws.show_view(scope, this, cx)),
        )
    };
    let mut row = div()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .child(div().title().pr_2().child("Workshop"))
        .child(view("workshop", "Discover", View::Discover))
        .child(controls::pipe(cx))
        .child(view("installed", "Installed", View::Installed));
    if open {
        row = row
            .child(div().flex_1())
            .child(
                Button::new("workshop-update-all")
                    .outline()
                    .label("Update all")
                    .loading(ws.workshop.updating)
                    .tooltip("Update everything whose update asks for nothing more")
                    .on_press(
                        "workshop.update_all",
                        cx.listener(|ws, _, _, cx| ws.update_all(cx)),
                    ),
            )
            .child(
                Button::new("workshop-refresh")
                    .ghost()
                    .icon(Icon::default().path(crate::ui::icons::REFRESH))
                    .loading(ws.workshop.loading)
                    .tooltip("Read the store again")
                    .on_press(
                        "workshop.refresh",
                        cx.listener(|ws, _, _, cx| ws.load_store(cx)),
                    ),
            );
    }
    row
}

/// Whether the files of `listing` are shown before the yes: an Unverified one's, since
/// nobody signed its list. A connector has no files; its address is in the yes itself.
pub fn reviewed_first(listing: &Listing) -> bool {
    listing.tier == Tier::Unverified && listing.kind != Kind::Connector
}

/// What a listing is, in a word.
pub fn kind_word(kind: Kind) -> &'static str {
    match kind {
        Kind::Plugin => "Plugin",
        Kind::Skill => "Skill",
        Kind::Pack => "Pack",
        Kind::Agent => "Agent",
        Kind::Connector => "Connector",
    }
}

/// An empty Installed list of a shelf, with the way to its Discover.
pub fn nothing_installed(scope: Scope, cx: &mut Context<Workspace>) -> Div {
    let id = SharedString::from(format!("{}-empty-discover", scope.noun()));
    crate::ui::empty(
        IconName::Inbox,
        &format!(
            "Nothing installed yet. Discover {} in the Workshop.",
            scope.noun()
        ),
        Some(crate::ui::action(id, "Discover").on_press(
            "workshop.discover",
            cx.listener(move |ws, _, _, cx| ws.discover(scope, cx)),
        )),
        cx,
    )
}
