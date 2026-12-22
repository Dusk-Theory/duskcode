//! Switching shelves, loading the catalog and navigating listings.

use super::*;

impl Workspace {
    /// What `scope`'s shelf shows: the user's choice, or Discover while nothing is
    /// installed there. The agents' graph always holds the built-in ones.
    pub fn view(&self, scope: Scope) -> View {
        let settings = self.settings.as_ref();
        let empty = match scope {
            Scope::Connectors => settings.is_some_and(|settings| settings.mcp.is_empty()),
            Scope::Skills => settings.is_some_and(|settings| settings.skills.is_empty()),
            Scope::Plugins => !self
                .status
                .plugins
                .iter()
                .any(|plugin| plugin.supports(Client::Gui)),
            Scope::Agents => false,
        };
        self.workshop
            .views
            .get(&scope)
            .copied()
            .unwrap_or(if empty {
                View::Discover
            } else {
                View::Installed
            })
    }

    /// Shows `scope`'s shelf on `view`, reading the store when it is Discover.
    pub fn show_view(&mut self, scope: Scope, view: View, cx: &mut Context<Self>) {
        self.workshop.views.insert(scope, view);
        if view == View::Discover {
            let shop = &mut self.workshop;
            shop.scope = scope;
            shop.tab = KindTab::of(scope);
            shop.section = None;
            shop.pack = None;
        }
        self.ensure_store(cx);
        cx.notify();
    }

    /// Opens `scope`'s shelf on its Discover.
    pub fn discover(&mut self, scope: Scope, cx: &mut Context<Self>) {
        self.shelf = crate::pages::customize::Shelf::of(scope);
        self.show_view(scope, View::Discover, cx);
    }

    /// The shelf whose Workshop is in view, if one is.
    pub fn discovering(&self) -> Option<Scope> {
        self.shelf
            .scope()
            .filter(|scope| self.view(*scope) == View::Discover)
    }

    /// Reads the store for the Workshop in view when it has not been read yet; a read that
    /// failed waits for Retry. Opened from another shelf, it starts on that shelf's tab.
    pub fn ensure_store(&mut self, cx: &mut Context<Self>) {
        let Some(scope) = self.discovering() else {
            return;
        };
        let shop = &mut self.workshop;
        if shop.scope != scope {
            shop.scope = scope;
            shop.tab = KindTab::of(scope);
            shop.section = None;
            shop.pack = None;
        }
        if shop.loading {
            return;
        }
        if shop.listings.is_none() && shop.error.is_none() {
            self.load_store(cx);
        }
    }

    /// Reads every listing of every kind in the core's order, and the skill packs here;
    /// the page narrows and orders them itself.
    pub fn load_store(&mut self, cx: &mut Context<Self>) {
        if self.workshop.loading {
            return;
        }
        self.workshop.loading = true;
        self.core.call(
            cx,
            move |client| async move {
                client
                    .plugins()
                    .store(Order::Trust, None, Vec::new())
                    .await
            },
            move |ws, result, cx| {
                let shop = &mut ws.workshop;
                shop.loading = false;
                match result {
                    Ok(list) => {
                        shop.listings = Some(list.listings);
                        shop.failed_sources = list.failed;
                        shop.error = None;
                        ws.load_covers(cx);
                    }
                    Err(error) => shop.error = Some(format!("{error:#}")),
                }
                cx.notify();
            },
        );
        self.load_packs(cx);
        cx.notify();
    }

    /// Opens `section` whole, or the landing when none, keeping the landing's scroll to
    /// come back to.
    pub fn open_section(&mut self, section: Option<Section>, cx: &mut Context<Self>) {
        let shop = &mut self.workshop;
        if shop.section == section {
            return;
        }
        match section {
            Some(_) => {
                if shop.section.is_none() {
                    shop.landing_scroll = Some(self.shelf_scroll.offset());
                }
                self.shelf_scroll.set_offset(Point::default());
            }
            None => {
                let back = shop.landing_scroll.take().unwrap_or_default();
                self.shelf_scroll.set_offset(back);
            }
        }
        let shop = &mut self.workshop;
        shop.section = section;
        shop.shown = PAGE;
        shop.pack = None;
        cx.notify();
    }

    /// Shows the kind tab `tab`; a tab of a shelf makes that shelf the one Installed
    /// goes back to.
    pub fn show_tab(&mut self, tab: KindTab, cx: &mut Context<Self>) {
        if let Some(scope) = tab.scope() {
            self.workshop.scope = scope;
            self.workshop.views.insert(scope, View::Discover);
            self.shelf = crate::pages::customize::Shelf::of(scope);
        }
        self.workshop.tab = tab;
        // A category may hold nothing under another tab; the landing always holds what
        // there is.
        if matches!(self.workshop.section, Some(Section::Filed(_))) {
            self.open_section(None, cx);
        }
        self.workshop.shown = PAGE;
        cx.notify();
    }

    /// Back from a section, a search or a pack's page to the landing: what Escape does on
    /// the Workshop. False when there is nowhere to go back to.
    pub fn workshop_back(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.discovering().is_none() {
            return false;
        }
        if self.workshop.pack.take().is_some() {
            cx.notify();
            return true;
        }
        let searching = !self.shelf_search.read(cx).value().trim().is_empty();
        if searching {
            self.shelf_search
                .update(cx, |search, cx| search.set_value("", window, cx));
            cx.notify();
            return true;
        }
        if self.workshop.section.is_some() {
            self.open_section(None, cx);
            return true;
        }
        false
    }
}
