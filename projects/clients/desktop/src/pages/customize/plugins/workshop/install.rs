//! Pack changes, listing review, confirmation and installation.

use super::*;

impl Workspace {
    pub fn load_packs(&mut self, cx: &mut Context<Self>) {
        self.core.call(
            cx,
            |client| async move { client.catalog().skill_packs().await },
            |ws, result, cx| match result {
                Ok(packs) => {
                    ws.workshop.packs = Some(packs);
                    cx.notify();
                }
                Err(error) => ws.fail(error, cx),
            },
        );
    }

    /// Switches a pack or a skill of one, then reads the packs and settings again.
    pub fn pack_switch(&mut self, switch: CoreSwitch, on: bool, cx: &mut Context<Self>) {
        self.core.call(
            cx,
            move |client| async move { client.settings().switch(switch, on).await },
            |ws, result, cx| match result {
                Ok(()) => {
                    ws.load_packs(cx);
                    ws.load_settings(cx);
                }
                Err(error) => ws.fail(error, cx),
            },
        );
    }

    /// Updates what asks for nothing more, then shows what was done and left.
    pub fn update_all(&mut self, cx: &mut Context<Self>) {
        if self.workshop.updating {
            return;
        }
        self.workshop.updating = true;
        self.core.call(
            cx,
            |client| async move { client.plugins().update_all().await },
            |ws, result, cx| {
                ws.workshop.updating = false;
                match result {
                    Ok(report) => {
                        ws.workshop.report = Some(report);
                        ws.load_store(cx);
                    }
                    Err(error) => ws.fail(error, cx),
                }
                cx.notify();
            },
        );
        cx.notify();
    }

    /// Opens a listing's window at its cover, with the keys for its gallery.
    pub fn open_listing(&mut self, listing: &Listing, window: &mut Window, cx: &mut Context<Self>) {
        self.workshop.detail_tab = detail::Tab::Overview;
        self.workshop.gallery = 0;
        self.workshop.filters = false;
        self.workshop.add = false;
        self.workshop.row_menu = None;
        self.workshop.strip = ScrollHandle::new();
        self.load_screenshots(listing, cx);
        self.modal = Some(Modal::Listing {
            source: listing.source.clone(),
            name: listing.name.clone(),
        });
        self.modal_focus.focus(window, cx);
        cx.notify();
    }

    /// Asks before installing or removing; nothing happens until the yes. The keyboard
    /// starts on Cancel, so Enter alone never installs or removes.
    pub fn confirm_store(&mut self, confirm: Confirm, window: &mut Window, cx: &mut Context<Self>) {
        self.workshop.review = None;
        if let Confirm::Install(listing) = &confirm
            && reviewed_first(listing)
        {
            // Nobody signed its list: the files are shown before the yes, and the install
            // names the ones shown.
            self.workshop.review = Some(Reviewed::Reading);
            let (source, name) = (listing.source.clone(), listing.name.clone());
            self.core.call(
                cx,
                move |client| async move { client.plugins().review(&source, &name).await },
                |ws, result, cx| {
                    ws.workshop.review = Some(match result {
                        Ok(review) => Reviewed::Read(Box::new(review)),
                        Err(error) => Reviewed::Failed(format!("{error:#}")),
                    });
                    cx.notify();
                },
            );
        }
        self.modal = Some(Modal::Workshop(confirm));
        self.confirm_focus.focus(window, cx);
        cx.notify();
    }

    /// The yes of the confirmation window.
    pub fn store_confirmed(&mut self, cx: &mut Context<Self>) {
        let Some(Modal::Workshop(confirm)) = self.modal.take() else {
            return;
        };
        cx.notify();
        match confirm {
            Confirm::Install(listing) => {
                let sha256 = match self.workshop.review.take() {
                    Some(Reviewed::Read(review)) if review.refused.is_none() => {
                        Some(review.package_sha256)
                    }
                    _ => None,
                };
                if reviewed_first(&listing) && sha256.is_none() {
                    return;
                }
                self.store_work(
                    listing.name.clone(),
                    "Installing...",
                    None,
                    cx,
                    move |client| async move {
                        client.plugins().install(&listing, sha256.as_deref()).await
                    },
                );
            }
            Confirm::Remove(name, kind) => {
                let back = match kind {
                    Kind::Plugin => Detail::Plugin(name.clone()),
                    Kind::Skill => Detail::Skill {
                        name: name.clone(),
                        file: None,
                    },
                    _ => Detail::Mcp(name.clone()),
                };
                let removed = name.clone();
                self.store_work(
                    name,
                    "Removing...",
                    Some(back),
                    cx,
                    move |client| async move { client.plugins().remove(&removed).await },
                );
            }
            Confirm::RemoveServer(name) => {
                self.workshop.failed.remove(&name);
                let removed = name.clone();
                self.core.call(
                    cx,
                    move |client| async move {
                        client.catalog().save_mcp_server(Some(&removed), "").await
                    },
                    move |ws, result, cx| match result {
                        Ok(_) => ws.load_settings(cx),
                        Err(error) => ws.removal_failed(name.clone(), Detail::Mcp(name), error, cx),
                    },
                );
            }
        }
    }

    /// Runs one install or removal, shows it on the card, then reads the store again.
    /// `back` is the detail window a removal started from, which shows a failure when no
    /// card does.
    pub(super) fn store_work<F, Fut>(
        &mut self,
        name: String,
        doing: &'static str,
        back: Option<Detail>,
        cx: &mut Context<Self>,
        work: F,
    ) where
        F: FnOnce(std::sync::Arc<dusk_core::client::Client>) -> Fut + Send + 'static,
        Fut: std::future::Future<Output = anyhow::Result<()>> + Send + 'static,
    {
        self.workshop.failed.remove(&name);
        self.workshop.busy.insert(name.clone(), doing);
        self.core.call(cx, work, move |ws, result, cx| {
            ws.workshop.busy.remove(&name);
            if let Err(error) = result {
                let carded =
                    (ws.workshop.listings.iter().flatten()).any(|listing| listing.name == name);
                match back {
                    Some(back) if !carded => ws.removal_failed(name, back, error, cx),
                    _ => {
                        ws.workshop.failed.insert(name, format!("{error:#}"));
                    }
                }
            }
            ws.load_store(cx);
            ws.reload_suggested(cx);
            // A skill installed or removed shows on the Skills page at once.
            ws.load_settings(cx);
        });
    }

    /// A removal the core refused, shown in the detail window it started from: the yes
    /// closed that window, and only a Workshop card or that window shows `failed`.
    fn removal_failed(
        &mut self,
        name: String,
        back: Detail,
        error: anyhow::Error,
        cx: &mut Context<Self>,
    ) {
        self.workshop.failed.insert(name, format!("{error:#}"));
        if self.modal.is_none() {
            self.open_detail(back, cx);
        } else {
            self.fail(error, cx);
        }
    }
}
