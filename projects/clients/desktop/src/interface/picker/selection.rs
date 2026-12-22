//! Load available interfaces, move the highlight and apply a selection.

use super::*;

impl Workspace {
    /// Opens the list over the window, its search empty and taking the keys, the chosen
    /// interface lit.
    pub fn open_interface_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.modal = Some(Modal::Interface);
        self.interface.search.update(cx, |search, cx| {
            search.set_value("", window, cx);
            search.focus(window, cx);
        });
        self.interface.typed.clear();
        let saved = cx.global::<Preference>().saved.clone();
        let rows = entries(&self.status.plugins, &self.interface.listings, "");
        self.interface.at = rows
            .iter()
            .position(|entry| entry.choice == saved)
            .unwrap_or(0);
        self.load_interface_listings(cx);
        cx.notify();
    }

    /// Reads what the store says about the interface plugins, once; without it the rows
    /// show their titles alone.
    fn load_interface_listings(&mut self, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.interface.asked, true) {
            return;
        }
        self.core.call(
            cx,
            |client| async move {
                let kinds = vec![Kind::Plugin];
                client.plugins().store(Order::Trust, None, kinds).await
            },
            |ws, result, cx| match result {
                Ok(list) => {
                    let brings = |listing: &Listing| listing.interface.is_some();
                    ws.interface.listings = list.listings.into_iter().filter(brings).collect();
                    cx.notify();
                }
                Err(error) => {
                    // Asked again the next time the list opens.
                    ws.interface.asked = false;
                    tracing::debug!("the store was not read for the interfaces: {error:#}");
                }
            },
        );
    }

    pub(super) fn step_interface(&mut self, by: isize, cx: &mut Context<Self>) {
        // The Workshop row is one more.
        let count = shown(self, cx).len() + 1;
        let at = (self.interface.at.min(count - 1) as isize + by).rem_euclid(count as isize);
        self.interface.at = at as usize;
        if self.interface.at + 1 < count {
            self.interface.scroll.scroll_to_item(self.interface.at);
        }
        cx.notify();
    }

    /// Enter: the lit row is pressed.
    pub(super) fn pick_lit_interface(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rows = shown(self, cx);
        match rows.get(self.interface.at) {
            Some(Entry {
                off: Some(reason), ..
            }) => self.toast(reason.clone(), cx),
            Some(entry) => self.choose_interface(entry.choice.clone(), cx),
            None if self.interface.at == rows.len() => self.interfaces_in_workshop(window, cx),
            None => {}
        }
    }

    /// Saves the choice. The native window is this one, so nothing else changes; a
    /// plugin's opens in the app's place, so the app starts again in it.
    pub fn choose_interface(&mut self, choice: Choice, cx: &mut Context<Self>) {
        let before = cx.global::<Preference>().saved.clone();
        if let Err(error) = cx.global_mut::<Preference>().save(choice.clone()) {
            self.fail(error.context("the interface was not saved"), cx);
            return;
        }
        self.close_modal(cx);
        match choice {
            Choice::Native if before != Choice::Native => {
                self.toast("Dusk Code opens with its native window".to_owned(), cx);
            }
            Choice::Native => {}
            Choice::Plugin(_) => {
                if let Err(error) = launch::relaunch(cx) {
                    // Not started again: the choice goes back with it.
                    let _ = cx.global_mut::<Preference>().save(before);
                    self.fail(error, cx);
                }
            }
        }
    }

    /// Starts a plugin's interface beside this window, to try it without a restart. It
    /// ends with the app, or when its own window is closed.
    pub(super) fn open_interface_beside(&mut self, plugin: String, cx: &mut Context<Self>) {
        if self.interface.beside.is_some() {
            self.toast("Close the interface that is open first".to_owned(), cx);
            return;
        }
        self.interface.beside = Some(plugin.clone());
        self.close_modal(cx);
        let title = self
            .status
            .plugins
            .iter()
            .find(|each| each.name == plugin)
            .and_then(|each| each.interface.clone())
            .unwrap_or_else(|| plugin.clone());
        let hub = self.core.hub();
        self.core.call(
            cx,
            move |client| async move { Ok(carry::run(hub, client, plugin).await) },
            move |ws, left, cx| {
                ws.interface.beside = None;
                match left {
                    Ok(Left::Closed) => {}
                    // What it asked for is kept for the next start; this window stays.
                    Ok(Left::Use(choice)) => {
                        if let Err(error) = cx.global_mut::<Preference>().save(choice) {
                            ws.fail(error.context("the interface was not saved"), cx);
                        }
                    }
                    Ok(Left::Failed(reason)) => {
                        ws.fail(anyhow::anyhow!("{title} stopped: {reason}"), cx);
                    }
                    Err(error) => ws.fail(error, cx),
                }
                cx.notify();
            },
        );
    }

    /// The Workshop's plugins, searched for interfaces.
    pub(super) fn interfaces_in_workshop(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_modal(cx);
        self.center = Center::Customize;
        self.discover(Scope::Plugins, cx);
        self.shelf_search
            .update(cx, |search, cx| search.set_value("interface", window, cx));
        cx.notify();
    }
}
