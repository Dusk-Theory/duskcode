//! Visibility, navigation and refresh policy for inspector sections.

use super::*;

impl Workspace {
    /// A module shows only once it has something to show.
    pub fn has_content(&self, module: Right) -> bool {
        let chat = self.shown_chat();
        match module {
            // Only a chat in arbiter mode has an arbiter to show.
            Right::Arbiter => {
                crate::pages::chat::access_menu::current(self)
                    == dusk_protocol::config::ApprovalPolicy::Arbiter
            }
            Right::Overview => chat.is_some(),
            Right::Team => team::has_content(self),
            Right::Screenshots => chat.is_some_and(|chat| chat.screenshots().next().is_some()),
            Right::Files => self.project.is_some(),
            Right::Touched => !self.touched.is_empty(),
            Right::Plan => plan::has_content(self) && !plan::hidden_by_mode(self),
            Right::Todo => chat.is_some_and(|chat| !chat.tasks.is_empty()),
            Right::Outputs => chat.is_some_and(|chat| {
                !self.chat_outputs.is_empty()
                    || chat.items.iter().any(|item| {
                        matches!(
                            item,
                            dusk_protocol::thread::transcript::Item::Image {
                                call_id: Some(_),
                                aside: false,
                                ..
                            }
                        )
                    })
            }),
            Right::Changes => {
                chat.is_some()
                    && (!self.chat_files.is_empty()
                        || self.chat_changes.as_ref().is_some_and(|changes| {
                            !changes.pulls.is_empty()
                                || changes.branches.iter().any(|b| {
                                    b.stat.files > 0 || self.project_dir().as_ref() != Some(&b.dir)
                                })
                        }))
            }
            Right::Jobs => {
                chat.is_some_and(|chat| !self.jobs.is_empty() || !chat.agents.is_empty())
            }
            Right::Sources => {
                !self.sources.is_empty() || chat.is_some_and(|c| !c.web_links().is_empty())
            }
        }
    }

    /// Whether the project is a repository, or a folder with repositories inside, so the
    /// full view of the changes has something to show.
    pub fn has_repository(&self) -> bool {
        self.git.as_ref().is_some_and(|git| {
            git.branch.is_some() || !git.branches.is_empty() || !git.repositories.is_empty()
        })
    }

    /// The screen the column shows: one whose module has nothing for this chat, or has
    /// turned light (a Todo down to a short board), gives way to the list, and is kept
    /// to come back when it is a screen again.
    pub fn right_screen_shown(&self) -> Option<Right> {
        self.right_screen.filter(|module| {
            self.has_content(*module) && (*module == Right::Sources || heavy(self, *module))
        })
    }

    /// Opens a heavy module as the column's screen, over the list.
    pub fn open_right(&mut self, module: Right, cx: &mut Context<Self>) {
        self.right_screen = Some(module);
        self.right_moves += 1;
        self.refresh_module(module, cx);
        cx.notify();
    }

    /// Back from the column's screen to the list, where it was scrolled.
    pub fn close_right(&mut self, cx: &mut Context<Self>) {
        if self.right_screen.take().is_some() {
            self.right_moves += 1;
            cx.notify();
        }
    }

    /// Whether a module's body is drawn now: a heavy one as the open screen, a light one
    /// unfolded in the list.
    pub fn module_shown(&self, module: Right) -> bool {
        match heavy(self, module) {
            true => self.right_screen_shown() == Some(module),
            false => !self.folded.contains(&module),
        }
    }

    /// Asks the core again for what the open modules show.
    pub fn refresh_inspector(&mut self, cx: &mut Context<Self>) {
        for module in Right::ALL {
            if self.module_shown(module) {
                self.refresh_module(module, cx);
            }
        }
        // The repository: the footer names its branch, and the full view of the changes
        // and the header's way to it follow it.
        self.load_git(cx);
        // Likewise the jobs: the module's line counts them while it is folded.
        if !self.module_shown(Right::Jobs) {
            self.load_jobs(cx);
        }
        // And what the chat handed over and changed, which their lines count.
        if !self.module_shown(Right::Outputs) {
            self.load_chat_outputs(cx);
        }
        if !self.module_shown(Right::Changes) {
            self.load_chat_changes(cx);
        }
        if !self.module_shown(Right::Sources) {
            self.load_sources(cx);
        }
        // The Overview opened as a page follows the shown chat with its screen closed;
        // the list's line of it needs the context too.
        if !self.module_shown(Right::Overview) {
            match self.center == Center::Overview {
                true => self.refresh_module(Right::Overview, cx),
                false => self.load_context(cx),
            }
        }
    }

    pub fn refresh_module(&mut self, module: Right, cx: &mut Context<Self>) {
        match module {
            Right::Files => self.load_folder(String::new(), cx),
            Right::Overview => {
                self.load_context(cx);
                self.load_overview(cx);
            }
            Right::Outputs => self.load_chat_outputs(cx),
            Right::Changes => self.load_chat_changes(cx),
            Right::Jobs => self.load_jobs(cx),
            Right::Sources => self.load_sources(cx),
            Right::Plan => self.load_plan(cx),
            Right::Touched => self.load_touched(cx),
            Right::Arbiter | Right::Screenshots | Right::Todo | Right::Team => {}
        }
    }
}
