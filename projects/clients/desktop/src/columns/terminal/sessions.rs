//! Terminal tabs, shell lifecycle and ordered input delivery.

use super::*;

impl Workspace {
    /// Whether the keys go to a shell now, so the window's own bare keys stand aside.
    pub fn terminal_focused(&self, window: &Window) -> bool {
        self.terminal.open && self.terminal.focus.is_focused(window)
    }

    pub fn toggle_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.terminal.open = !self.terminal.open;
        if !self.terminal.open {
            window.focus(&self.focus, cx);
        } else if self.terminal.tabs.is_empty() {
            self.new_terminal(window, cx);
        } else {
            self.terminal.focus.focus(window, cx);
        }
        cx.notify();
    }

    /// Opens a shell in the chosen project's folder, or in the workspace when none is.
    pub fn new_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let cwd: PathBuf = self.project_dir().unwrap_or_else(|| self.home.clone());
        let size = self
            .terminal
            .tabs
            .last()
            .map_or(FIRST, |tab| tab.screen.size);
        let key = self.terminal.next_key;
        self.terminal.next_key += 1;
        self.terminal.tabs.push(Tab {
            key,
            id: None,
            title: String::new(),
            screen: Screen::new(size),
            ended: None,
        });
        self.terminal.active = self.terminal.tabs.len() - 1;
        self.terminal.open = true;
        self.terminal.focus.focus(window, cx);
        cx.notify();
        self.core.call(
            cx,
            move |client| async move { client.terminal().open(cwd, size.cols, size.rows).await },
            move |ws, result, cx| {
                match result {
                    Ok(id) => match ws.terminal.tabs.iter_mut().find(|tab| tab.key == key) {
                        Some(tab) => tab.id = Some(id),
                        // The tab was closed before its shell started: the shell goes too.
                        None => ws.send_terminal(Sent::Close(id), cx),
                    },
                    Err(error) => {
                        ws.terminal.tabs.retain(|tab| tab.key != key);
                        ws.terminal.active = ws
                            .terminal
                            .active
                            .min(ws.terminal.tabs.len().saturating_sub(1));
                        ws.fail(error, cx);
                    }
                }
                cx.notify();
            },
        );
    }

    pub(super) fn close_terminal(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if index >= self.terminal.tabs.len() {
            return;
        }
        let tab = self.terminal.tabs.remove(index);
        if let (Some(id), None) = (tab.id, tab.ended) {
            self.send_terminal(Sent::Close(id), cx);
        }
        if self.terminal.active >= index {
            self.terminal.active = self.terminal.active.saturating_sub(1);
        }
        // The last tab takes the panel with it.
        if self.terminal.tabs.is_empty() {
            self.terminal.open = false;
            window.focus(&self.focus, cx);
        }
        cx.notify();
    }

    /// What a shell wrote. The answers its programs ask the terminal for go straight back.
    pub fn terminal_output(&mut self, id: &str, data: &[u8], cx: &mut Context<Self>) {
        let Some(tab) = self
            .terminal
            .tabs
            .iter_mut()
            .find(|tab| tab.id.as_deref() == Some(id))
        else {
            return;
        };
        let replies = tab.screen.feed(data);
        if let Some(title) = tab.screen.take_title() {
            tab.title = title;
        }
        if !replies.is_empty() {
            self.send_terminal(Sent::Input(id.to_owned(), replies), cx);
        }
        cx.notify();
    }

    /// A shell the agent opened: shown as a new tab, without taking the keyboard from
    /// where the user types.
    pub fn terminal_opened(&mut self, id: String, cx: &mut Context<Self>) {
        if self
            .terminal
            .tabs
            .iter()
            .any(|tab| tab.id.as_deref() == Some(&id))
        {
            return;
        }
        let size = self
            .terminal
            .tabs
            .last()
            .map_or(FIRST, |tab| tab.screen.size);
        let key = self.terminal.next_key;
        self.terminal.next_key += 1;
        self.terminal.tabs.push(Tab {
            key,
            id: Some(id.clone()),
            title: String::new(),
            screen: Screen::new(size),
            ended: None,
        });
        self.terminal.active = self.terminal.tabs.len() - 1;
        self.terminal.open = true;
        // The core started it at its own size; the panel's comes with the next draw.
        if size != (Cells { cols: 80, rows: 24 }) {
            self.send_terminal(Sent::Resize(id, size), cx);
        }
        cx.notify();
    }

    pub fn terminal_closed(&mut self, id: &str, code: Option<i32>, cx: &mut Context<Self>) {
        if let Some(tab) = self
            .terminal
            .tabs
            .iter_mut()
            .find(|tab| tab.id.as_deref() == Some(id))
        {
            tab.ended = Some(code);
            cx.notify();
        }
    }

    /// Puts something on the queue to the shells, starting the task that empties it. The
    /// calls go one after another, so what is typed fast still arrives in order.
    pub(super) fn send_terminal(&mut self, sent: Sent, cx: &mut Context<Self>) {
        let queue = self.terminal.sent.get_or_insert_with(|| {
            let (queue, mut waiting) = mpsc::unbounded_channel();
            self.core.run(move |client| async move {
                while let Some(sent) = waiting.recv().await {
                    let terminal = client.terminal();
                    let done = match sent {
                        Sent::Input(id, data) => terminal.input(&id, data).await,
                        Sent::Resize(id, size) => terminal.resize(&id, size.cols, size.rows).await,
                        Sent::Close(id) => terminal.close(&id).await,
                    };
                    // A shell that ended meanwhile refuses what was on its way: not news.
                    if let Err(error) = done {
                        tracing::debug!("terminal: {error:#}");
                    }
                }
            });
            queue
        });
        if queue.send(sent).is_err() {
            self.terminal.sent = None;
            self.fail(anyhow::anyhow!("the terminal lost its way to the core"), cx);
        }
    }

    /// Bytes for the shown shell, with its view back at the newest line.
    pub fn type_in_terminal(&mut self, data: Vec<u8>, cx: &mut Context<Self>) {
        let Some(tab) = self.terminal.tabs.get_mut(self.terminal.active) else {
            return;
        };
        let (Some(id), None) = (tab.id.clone(), tab.ended) else {
            return;
        };
        tab.screen.follow();
        tab.screen.clear_selection();
        self.send_terminal(Sent::Input(id, data), cx);
        cx.notify();
    }
}
