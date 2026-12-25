//! One row of the list: the user's words, an answer, a command, a block, a picture, a
//! notice, the working row; and going back to a sent message.

use crate::ui::Reported;
use dusk_protocol::thread::display::sent;
use gpui_kit::{
    component::{
        ActiveTheme, Disableable, IconName, Sizable,
        button::{Button, ButtonVariants},
    },
    prelude::FluentBuilder,
    *,
};

use super::{
    Row,
    activity::{agent_report, notice, turn_activity},
    block,
    command::command_card,
    cost::spend_label,
    error_row::error_row,
    picture::picture,
    sent_picture::{load_sent_pictures, sent_files, sent_pictures},
};

use crate::{
    pages::chat::transcript::{Item, Transcript},
    ui::{Type, clipboard, motion},
    workspace::Workspace,
};

mod bubble;
mod rollback;
use bubble::*;
impl Workspace {
    pub fn transcript_row(&mut self, ix: usize, cx: &mut Context<Self>) -> AnyElement {
        let shown = self.shown.clone().unwrap_or_default();
        let arriving = self.arriving(&shown, ix);
        let drawn = match self.folding_row(ix, cx) {
            Some(drawn) => Some(drawn),
            None => match self.rows.get(ix).copied() {
                Some(row) => self.row_element(row, self.row_place(ix), cx),
                None => None,
            },
        };
        let Some(row) = drawn else {
            return div().into_any_element();
        };
        match arriving {
            Some((at, since)) => {
                let id = SharedString::from(format!("arrive-{shown}-{at}"));
                motion::arrive(id, row, since).into_any_element()
            }
            None => row.into_any_element(),
        }
    }

    /// Where row `ix` stands in the list, which sets the air around it.
    pub(super) fn row_place(&self, ix: usize) -> Place {
        Place {
            first: ix == 0,
            last: ix + 1 == self.rows.len(),
            next: self.rows.get(ix + 1).copied(),
        }
    }

    /// One row as the list draws it at `place`, the air above and under it included.
    pub(super) fn row_element(
        &mut self,
        row: Row,
        place: Place,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let shown = self.shown.clone().unwrap_or_default();
        // The first answer that came while the chat was away has the "New" line over it.
        let new_line =
            matches!(row, Row::Item(at) if crate::pages::chat::away::marks(self, &shown, at));
        let chat = self.chats.get(&shown)?;
        let theme = cx.theme();
        let (muted, accent) = (theme.muted_foreground, theme.primary);
        // Space between rows lives in the rows, as the list has no gap of its own.
        let content = match row {
            Row::Working => super::working_row::render(chat, cx),
            Row::Activity {
                start,
                end,
                span,
                spent,
                live,
                turn,
            } => {
                let spend = spend_of(chat, spent);
                // A turn's fold stands just above its answer.
                let answer = match (turn, place.next) {
                    (true, Some(Row::Item(answer))) => Some(answer),
                    _ => None,
                };
                turn_activity(
                    self,
                    &shown,
                    start,
                    &chat.items[start..end],
                    span,
                    spend,
                    live,
                    answer,
                    cx,
                )
                .into_any_element()
            }
            Row::Item(at) => {
                let key = format!("{shown}-{at}");
                match &chat.items[at] {
                    Item::User {
                        text,
                        sequence,
                        answered,
                    } => {
                        let group = SharedString::from(format!("user-row-{key}"));
                        let message = sent(text);
                        load_sent_pictures(
                            &self.core,
                            &mut self.sent_pictures,
                            &shown,
                            &message.pictures,
                            cx,
                        );
                        let attached = !message.files.is_empty()
                            || !message.pictures.is_empty()
                            || !message.sounds.is_empty();
                        let shown_text = message.words;
                        // The message says when it was sent, before its tools.
                        let format = self.status.time_format;
                        let sent = chat
                            .sent_at(at)
                            .filter(|_| self.status.message_time)
                            .and_then(|at| crate::pages::chat::timing::received(at, format));
                        let mut tools = div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_1()
                            // Faded out, not hidden, as an answer's tools are: a hidden
                            // element paints none of its buttons' mouse listeners, so a
                            // tooltip up when the row slid from under a resting pointer
                            // (a scroll, a growing answer) never heard the pointer leave.
                            .opacity(0.)
                            .group_hover(group.clone(), |tools| tools.opacity(1.))
                            .children(sent.map(|time| {
                                crate::pages::chat::timing::stamp(
                                    SharedString::from(format!("sent-time-{key}")),
                                    time,
                                    cx,
                                )
                                .pr_1()
                            }));
                        // The copy rule (`keys`): the whole message copies its real text,
                        // keys and all; a selection copies a hidden key as its dots.
                        let original = std::rc::Rc::<str>::from(text.as_str());
                        let copied = if attached {
                            std::rc::Rc::<str>::from(shown_text.as_ref())
                        } else {
                            original.clone()
                        };
                        let copy_id = SharedString::from(format!("copy-{key}"));
                        tools = tools.when(!copied.is_empty(), |tools| {
                            tools.child(
                                Button::new(copy_id.clone())
                                    .ghost()
                                    .small()
                                    .icon(clipboard::icon(&copy_id, cx))
                                    .tooltip(crate::i18n::UI_COPY_THE_MESSAGE.get())
                                    .on_press("chat.copy_message", move |_, _, cx| {
                                        clipboard::copy(&copy_id, copied.to_string(), cx)
                                    }),
                            )
                        });
                        tools =
                            tools.children(crate::pages::chat::pins::button(self, &shown, at, cx));
                        tools = tools
                            .children(crate::pages::chat::pins::delete_button(
                                self, &shown, at, cx,
                            ))
                            .children(crate::pages::chat::pins::fork_button(self, &shown, at, cx));
                        // The core refuses to go back inside a turn, so the button waits.
                        if let (Some(sequence), false) = (*sequence, chat.working) {
                            let thread_id = shown.clone();
                            tools = tools.child(
                                Button::new(SharedString::from(format!("rollback-{key}")))
                                    .ghost()
                                    .small()
                                    .icon(IconName::Undo2)
                                    .tooltip(crate::i18n::UI_GO_BACK_TO_THIS_MESSAGE.get())
                                    .on_press(
                                        "chat.rollback",
                                        cx.listener(move |ws, _, _, cx| {
                                            ws.ask_rollback(&thread_id, sequence, at, &original, cx)
                                        }),
                                    ),
                            );
                        }
                        // A bubble hugs its words, so its width comes from them, but only
                        // while each line stands whole: the text view lays words that wrap
                        // out at another width than the one it paints them at, so the bubble
                        // was drawn taller than the room the list gave its row, and the rows
                        // after it (the live line of the turn, the answer) stood over its
                        // last lines. A message whose words wrap, or with a list, a quote or
                        // a table, whose rows are sized with their words on one line, takes
                        // the full width instead, which is definite.
                        let theme = cx.theme();
                        let bubble =
                            crate::ui::theme::sent_fill(theme.background, accent, theme.is_dark());
                        let rim = bubble.blend(accent.opacity(0.20));
                        let wide = wraps_late(&shown_text)
                            || wraps(&shown_text, bubble_room(self.reading_width), cx);
                        let row = div()
                            .id(group.clone())
                            .group(group)
                            .max_w_full()
                            .when(wide || attached, |row| row.w_full())
                            .flex()
                            .flex_col()
                            .items_end()
                            .gap_1()
                            .children(sent_pictures(self, &shown, &key, &message.pictures, cx))
                            .children(sent_files(&key, &message.files, cx))
                            .children(message.sounds.iter().enumerate().map(|(n, (id, path))| {
                                crate::pages::chat::audio::card(
                                    self,
                                    &format!("{key}-sound-{n}"),
                                    &crate::pages::chat::transcript::Clip::sent(id, path),
                                    cx,
                                )
                            }))
                            .when(!answered.is_empty(), |row| {
                                row.child(super::answered(&key, answered, cx))
                            })
                            .when(
                                answered.is_empty() && !shown_text.trim().is_empty(),
                                |row| {
                                    row.child(
                                        div()
                                            .relative()
                                            .max_w_full()
                                            .when(wide, |bubble| bubble.w_full())
                                            .px_4()
                                            .py_2()
                                            .border_1()
                                            .border_color(transparent_black())
                                            .child(
                                                crate::ui::smooth::Shape::Message
                                                    .surface(bubble, rim),
                                            )
                                            // Only the authored text belongs in the bubble.
                                            .child(self.texts.message(
                                                SharedString::from(format!("user-{key}")),
                                                at,
                                                &shown_text,
                                                cx,
                                            )),
                                    )
                                },
                            )
                            .child(tools);
                        // A definite width up to `SENT_WIDTH`: the bubble is capped by the
                        // lane as well, so on a narrow column it wraps instead of spilling
                        // left over the sidebar. The hover group stays on the bubble.
                        div()
                            .w_full()
                            .max_w(px(SENT_WIDTH))
                            .self_end()
                            .flex()
                            .flex_col()
                            .items_end()
                            .child(row)
                            .into_any_element()
                    }
                    Item::Job(result) => {
                        super::job(self, &shown, at, result, cx).into_any_element()
                    }
                    Item::Local(run) => command_card(&key, run, cx),
                    Item::Agent { from, text, .. } => {
                        agent_report(self, &shown, at, (from, text), Some(&self.texts), cx)
                            .into_any_element()
                    }
                    Item::Assistant { text, .. } => {
                        let group = SharedString::from(format!("answer-row-{key}"));
                        let mut answer = div()
                            .id(group.clone())
                            .group(group.clone())
                            .flex()
                            .flex_col()
                            .gap_1();
                        if !text.is_empty() {
                            // Only the chat's last answer while a turn runs still grows.
                            let growing = chat.working && at + 1 == chat.items.len();
                            answer = answer.child(crate::pages::chat::media::render(
                                &format!("answer-{key}"),
                                at,
                                text,
                                growing,
                                &mut self.texts,
                                self.reading_width,
                                cx,
                            ));
                            // What a tool showed on the way is the answer's too, under its
                            // words, so the fold over the steps hides none of it.
                            let shown_by_tools = super::completed_answer(chat, at)
                                .map(super::shown_pictures)
                                .unwrap_or_default();
                            answer = answer.children(shown_by_tools.into_iter().map(|card| {
                                picture(
                                    &self.status.artifacts_dir,
                                    &card.into(),
                                    self.reading_width,
                                    cx,
                                )
                            }));
                            // Copies the real answer, its keys whole, as the user's own.
                            let (copied, spoken) = (text.clone(), text.clone());
                            let listening = self.audio.listening.as_deref() == Some(key.as_str());
                            let (spoken_key, other_busy) =
                                (key.clone(), self.audio.listening.is_some() && !listening);
                            // The answer reads as plain text; its tools come up under the
                            // pointer, or while it is read aloud.
                            let copy_id = SharedString::from(format!("copy-{key}"));
                            // A turn's final answer says when it was received, beside
                            // its tools.
                            let format = self.status.time_format;
                            let received = chat
                                .answered_at(at)
                                .filter(|_| self.status.answer_time)
                                .and_then(|at| crate::pages::chat::timing::received(at, format));
                            let tools = div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_1()
                                .when(!listening, |row| {
                                    row.opacity(0.)
                                        .group_hover(group.clone(), |row| row.opacity(1.))
                                })
                                .child(
                                    Button::new(copy_id.clone())
                                        .ghost()
                                        .small()
                                        .icon(clipboard::icon(&copy_id, cx))
                                        .tooltip(crate::i18n::UI_COPY_THE_ANSWER.get())
                                        .on_press("chat.copy_answer", move |_, _, cx| {
                                            clipboard::copy(&copy_id, copied.clone(), cx)
                                        }),
                                )
                                .child(
                                    Button::new(SharedString::from(format!("listen-{key}")))
                                        .ghost()
                                        .small()
                                        .icon(if listening {
                                            IconName::Square
                                        } else {
                                            IconName::Play
                                        })
                                        .disabled(other_busy)
                                        .tooltip(if listening { "Stop reading" } else { "Listen" })
                                        .on_press(
                                            "chat.listen",
                                            cx.listener(move |ws, _, _, cx| {
                                                if listening {
                                                    ws.stop_listening(cx);
                                                } else {
                                                    ws.speak_answer(&spoken_key, &spoken, cx);
                                                }
                                            }),
                                        ),
                                )
                                .children(crate::pages::chat::pins::button(self, &shown, at, cx))
                                .children(crate::pages::chat::pins::delete_button(
                                    self, &shown, at, cx,
                                ))
                                .children(crate::pages::chat::pins::fork_button(
                                    self, &shown, at, cx,
                                ))
                                .children(received.map(|time| {
                                    crate::pages::chat::timing::stamp(
                                        SharedString::from(format!("answer-time-{key}")),
                                        time,
                                        cx,
                                    )
                                    .pl_1()
                                }));
                            answer = answer.child(tools);
                        }
                        answer.into_any_element()
                    }
                    Item::Block(shown_block) => block::render(self, &shown, at, shown_block, cx),
                    Item::Image { card, .. } => picture(
                        &self.status.artifacts_dir,
                        &card.into(),
                        self.reading_width,
                        cx,
                    ),
                    Item::Audio(card) => {
                        crate::pages::chat::audio::card(self, &key, &card.into(), cx)
                    }
                    // What a compaction wrote reads as a quiet note.
                    Item::Notice(text) | Item::Summary(text) => {
                        notice(&key, div().meta().text_color(muted), text, cx).into_any_element()
                    }
                    // The evaluator's verdict on the goal, folded over its reason.
                    Item::Goal(evaluation) => {
                        super::goal::verdict(self, &shown, at, evaluation, cx).into_any_element()
                    }
                    Item::Error(text) => {
                        // Only the error the chat ends with can be answered by sending
                        // again, and only while no turn runs.
                        let last = at + 1 == chat.items.len() && !chat.working;
                        let again = (last && chat.last_sent().is_some()).then(|| shown.clone());
                        error_row(self, &key, text, again, cx)
                    }
                    Item::Suggestion(card) => {
                        crate::pages::customize::plugins::workshop::suggested::render(
                            self, &key, card, cx,
                        )
                    }
                    Item::Run(_) => super::run_card::render(chat, &shown, &key, at, cx),
                    Item::Proposal { proposal, state } => {
                        crate::pages::chat::proposal::card(self, &shown, proposal, state, cx)
                    }
                    Item::Tool(_) => div().into_any_element(),
                }
            }
        };
        let activity = matches!(row, Row::Activity { .. });
        let gutter = if activity { 3. } else { 8. };
        // A message of the user opens a turn: the air above it parts one exchange from the
        // next, so the chat reads in pieces.
        let opens_turn = matches!(row, Row::Item(at) if matches!(chat.items[at], Item::User { sequence: Some(_), .. }));
        let top = match (place.first, opens_turn) {
            (true, _) => 24.,
            (_, true) => TURN_GAP - 8.,
            _ => gutter,
        };
        // The last row stands clear of the foot the transcript runs on under the box.
        let bottom = if place.last {
            crate::pages::chat::UNDER + 14.
        } else {
            gutter
        };
        // A message gone to from the pinned bar is tinted for a moment, then plain.
        let flashed = matches!(row, Row::Item(at) if self.flashed(&shown, at));
        Some(
            div()
                .pt(px(top))
                .pb(px(bottom))
                .when(flashed, |row| row.bg(accent.opacity(0.12)))
                .when(new_line, |row| {
                    row.child(lane(crate::pages::chat::away::line(cx).into_any_element()))
                })
                .child(lane(content)),
        )
    }

    /// The item of row `ix` and when it was first drawn, when it came after the chat was
    /// opened; the ones stored before stand still.
    fn arriving(&mut self, shown: &str, ix: usize) -> Option<(usize, std::time::Instant)> {
        let Some(Row::Item(at)) = self.rows.get(ix).copied() else {
            return None;
        };
        let chat = self.chats.get_mut(shown)?;
        if at < chat.loaded {
            return None;
        }
        let since = *chat
            .arrived
            .entry(at)
            .or_insert_with(std::time::Instant::now);
        Some((at, since))
    }
}

/// Where a row stands in the list: first, last, and the row after it.
#[derive(Clone, Copy, Default)]
pub(super) struct Place {
    pub first: bool,
    pub last: bool,
    pub next: Option<Row>,
}

/// The air between the end of one turn and the message that opens the next.
const TURN_GAP: f32 = crate::ui::size::GAP_XXL;

pub fn label(text: &str) -> String {
    use dusk_protocol::thread::labelled;
    let text = match text
        .strip_prefix("QUESTION: ")
        .and_then(|rest| rest.split_once("\nANSWER: "))
    {
        Some((_, answer)) => format!("Answer: {answer}"),
        None => text.to_owned(),
    };
    let plain = labelled(&text, crate::pages::chat::composer::paste_label);
    plain.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// What a turn spent as its Worked for line says it, and whether that is dearer than the chat's usual.
fn spend_of(chat: &Transcript, spent: Option<(u64, u64)>) -> Option<(String, bool)> {
    let dear = spent
        .zip(chat.mean_turn_cost())
        .is_some_and(|((_, micro), mean)| micro > 2 * mean.max(1));
    spend_label(spent, dear).map(|text| (text, dear))
}

/// A row at the chat's reading width, centered.
fn lane(content: AnyElement) -> AnyElement {
    crate::pages::chat::composer::text_column(content).into_any_element()
}
