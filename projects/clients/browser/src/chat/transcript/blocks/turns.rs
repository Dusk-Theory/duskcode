//! Working and completed turns, their headings and groups of steps.

use super::*;

/// What a turn's fold line says: its latest step, the tools by name, and how many failed.
#[derive(Clone, PartialEq)]
struct Heading {
    running: bool,
    title: String,
    names: String,
    failed: usize,
}

fn heading(chat: &ChatLog, steps: &[(u64, Part)], took: Option<i64>) -> Heading {
    let tools: Vec<&Tool> = steps
        .iter()
        .filter_map(
            |(id, _)| match chat.index_of(*id).map(|at| &chat.items[at]) {
                Some(Item::Tool(tool)) => Some(tool),
                _ => None,
            },
        )
        .collect();
    // The latest step's command or path, as the program read it, finished or not: the
    // line unfolds the rest. What the model said the step does is on the step's own row,
    // inside the fold; how long a finished turn worked, under its answer.
    let title = tools
        .iter()
        .rev()
        .map(|tool| match tool.detail.trim().is_empty() {
            true => tool.name.clone(),
            false => masked(&tool.detail),
        })
        .next()
        .unwrap_or_else(|| "Thinking".to_owned());
    Heading {
        // A step that runs marks the turn's line; what else the turn does, the row
        // below says.
        running: took.is_none()
            && chat.working
            && tools.iter().any(|tool| tool.state == ToolState::Running),
        title,
        names: summary_line(&tools),
        failed: tools
            .iter()
            .filter(|tool| tool.state == ToolState::Failed)
            .count(),
    }
}

fn head_of(block: Memo<Option<Block>>, source: Source) -> Memo<Heading> {
    Memo::new(move |_| match block.get() {
        Some(Block::Turn { steps, took, .. }) => source.with(|c| heading(c, &steps, took)),
        _ => source.with(|c| heading(c, &[], None)),
    })
}

/// The steps of a turn's fold, as they are now.
fn steps_of(block: Memo<Option<Block>>) -> Memo<Vec<(u64, Part)>> {
    Memo::new(move |_| match block.get() {
        Some(Block::Turn { steps, .. }) => steps,
        _ => Vec::new(),
    })
}

/// How long a finished turn worked, as its fold says it.
fn took_of(block: Memo<Option<Block>>) -> Memo<Option<String>> {
    Memo::new(move |_| match block.get() {
        Some(Block::Turn { took: Some(ms), .. }) => Some(format!("Worked for {}", duration(ms))),
        _ => None,
    })
}

/// A folded turn still shows what its steps changed in files and skills, as the desktop
/// does.
#[component]
fn TurnChanges(steps: Memo<Vec<(u64, Part)>>, source: Source) -> impl IntoView {
    let calls = move || {
        steps.with(|steps| {
            source.with(|c| {
                steps
                    .iter()
                    .filter_map(|(id, _)| match c.index_of(*id).map(|at| &c.items[at]) {
                        Some(Item::Tool(tool)) => Some(tool.call_id.clone()),
                        _ => None,
                    })
                    .collect::<Vec<_>>()
            })
        })
    };
    view! {
        <For each=calls key=|call_id| call_id.clone() let:call_id>
            <FileChanges call_id=call_id.clone() source />
            <SkillChanges call_id source />
        </For>
    }
}

/// A turn's way while it goes on, or of a turn that ended on its steps: one line that
/// says its latest step, and under it every step, thought and remark; once the turn is
/// over, how long it worked, as plain text after it. The fold is drawn once: steps come
/// and change under it, and the reader's open or closed stays.
#[component]
pub(super) fn TurnView(block: Memo<Option<Block>>, source: Source, opener: u64) -> impl IntoView {
    let steps = steps_of(block);
    let head = head_of(block, source);
    let title = Memo::new(move |_| head.with(|h| h.title.clone()));
    let took = took_of(block);
    let drawn = StoredValue::new(false);
    view! {
        <details class="steps" data-turn=opener>
            <summary>
                {move || head.with(|h| h.running).then(|| view! { <span class="act-slot" aria-hidden="true"><span class="act-live"></span></span> })}
                {move || {
                    // A phrase that takes another's place comes in softly; the one a
                    // turn is first drawn with simply stands.
                    let title = title.get();
                    let coming = drawn.get_value();
                    drawn.set_value(true);
                    view! { <span class="steps-title" class:coming=coming>{title}</span> }
                }}
                <span class="muted">{move || head.with(|h| h.names.clone())}</span>
                {move || {
                    let failed = head.with(|h| h.failed);
                    (failed > 0).then(|| view! { <span class="bad">{format!("{failed} failed")}</span> })
                }}
            </summary>
            <For each=move || steps.get() key=|step| *step let:step>
                <StepView id=step.0 part=step.1 source />
            </For>
        </details>
        {move || took.get().map(|words| view! { <p class="worked">{words}</p> })}
        <TurnChanges steps source />
    }
}

/// The way of a turn that ended on its answer: one quiet line above the answer, "Worked
/// for …", that unfolds all the agent did and said on its way, in order.
#[component]
pub(super) fn WorkedView(
    block: Memo<Option<Block>>,
    source: Source,
    opener: u64,
    folding: StoredValue<Option<Folding>, LocalStorage>,
) -> impl IntoView {
    let steps = steps_of(block);
    let took = took_of(block);
    let runs = Memo::new(move |_| steps.with(|steps| source.with(|c| runs(c, steps))));
    let line = NodeRef::<html::Details>::new();
    let away = NodeRef::<html::Div>::new();
    // Just folded at the end of the list: the way's copies stand under the line, kept to
    // the bottom, and their room closes as they fade; the line comes in at the end.
    Effect::new(move |_| {
        let (Some(line), Some(away)) = (line.get(), away.get()) else {
            return;
        };
        let Some(folding) = folding
            .try_update_value(|folding| folding.take_if(|folding| folding.opener == opener))
            .flatten()
        else {
            return;
        };
        let line: &web_sys::Element = line.unchecked_ref();
        let away: &web_sys::HtmlElement = away.unchecked_ref();
        let Some(answer) = line
            .parent_element()
            .and_then(|list| answer_of(&list, folding.answer))
        else {
            return;
        };
        let rest = answer.get_bounding_client_rect().top() - line.get_bounding_client_rect().top();
        let Ok(copies) = web_sys::window()
            .and_then(|window| window.document())
            .ok_or(())
            .and_then(|document| document.create_element("div").map_err(|_| ()))
        else {
            return;
        };
        for node in &folding.nodes {
            let _ = copies.append_child(node);
        }
        let _ = away.append_child(&copies);
        let _ = away
            .style()
            .set_property("--from", &format!("{}px", (folding.from - rest).max(0.)));
        let _ = away.class_list().add_1("going");
        let _ = line.class_list().add_1("coming");
    });
    let done = move |_| {
        if let Some(away) = away.get_untracked() {
            let away: &web_sys::Element = away.unchecked_ref();
            away.set_inner_html("");
            let _ = away.class_list().remove_1("going");
        }
        if let Some(line) = line.get_untracked() {
            let line: &web_sys::Element = line.unchecked_ref();
            let _ = line.class_list().remove_1("coming");
        }
    };
    view! {
        <details class="worked-fold" node_ref=line>
            <summary data-ui="chat.fold_turn">
                <span>{move || took.get().unwrap_or_else(|| "Worked".to_owned())}</span>
                <Icon name=IconName::ChevronRight />
            </summary>
            <div class="worked-history">
                <For each=move || runs.get() key=|run| run.clone() let:run>
                    {match run {
                        Run::Said(id) => view! {
                            <div class="worked-said"><StepView id part=Part::Said source /></div>
                        }.into_any(),
                        Run::Steps(steps, count) => view! {
                            <div class="worked-steps">
                                {(count > 0).then(|| view! {
                                    <div class="worked-steps-count">
                                        {if count == 1 { "1 step".to_owned() } else { format!("{count} steps") }}
                                    </div>
                                })}
                                {steps.into_iter().map(|(id, part)| view! { <StepView id part source /> }).collect_view()}
                            </div>
                        }.into_any(),
                    }}
                </For>
            </div>
        </details>
        <div class="fold-away" aria-hidden="true" node_ref=away on:animationend=done></div>
        <TurnChanges steps source />
    }
}

/// A part of a finished turn's way: words the agent said on it, or a run of steps and
/// thoughts between two of them, with how many of those are steps.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) enum Run {
    Said(u64),
    Steps(Vec<(u64, Part)>, usize),
}

/// The turn's way cut where the agent said something: its words stand apart from the
/// steps around them. A message's thinking stays with the steps before its words.
pub(super) fn runs(chat: &ChatLog, steps: &[(u64, Part)]) -> Vec<Run> {
    let mut runs = Vec::new();
    let mut run: Vec<(u64, Part)> = Vec::new();
    let mut count = 0;
    let flush = |runs: &mut Vec<Run>, run: &mut Vec<(u64, Part)>, count: &mut usize| {
        if !run.is_empty() {
            runs.push(Run::Steps(std::mem::take(run), std::mem::take(count)));
        }
    };
    for &(id, part) in steps {
        match chat.index_of(id).map(|at| &chat.items[at]) {
            Some(Item::Assistant { text, reasoning })
                if part == Part::Whole && !text.trim().is_empty() =>
            {
                if !reasoning.trim().is_empty() {
                    run.push((id, Part::Thought));
                }
                flush(&mut runs, &mut run, &mut count);
                runs.push(Run::Said(id));
            }
            item => {
                count += usize::from(matches!(item, Some(Item::Tool(_))));
                run.push((id, part));
            }
        }
    }
    flush(&mut runs, &mut run, &mut count);
    runs
}

#[component]
fn StepView(id: u64, part: Part, source: Source) -> impl IntoView {
    let rev = revision(source, id);
    let answer = Memo::new(move |_| {
        let _ = rev.get();
        source.with_untracked(|c| {
            c.index_of(id).map(|at| match &c.items[at] {
                Item::Assistant { .. } => 1,
                Item::Tool(_) => 2,
                _ => 0,
            })
        })
    });
    move || {
        match answer.get() {
        Some(1) => {
            let text = answer_text(source, id, rev, true);
            let reasoning = answer_text(source, id, rev, false);
            let said = part != Part::Thought;
            let growing = writing(source, id);
            view! {
                <div class="step-said">
                    <Show when=move || part != Part::Said && !reasoning.with(|r| r.trim().is_empty())>
                        <details class="reasoning"><summary>"Thinking"</summary><Markdown text=reasoning growing /></details>
                    </Show>
                    <Show when=move || said && !text.with(|t| t.trim().is_empty())>
                        <Markdown text marks=true growing />
                    </Show>
                </div>
            }
            .into_any()
        }
        Some(2) => {
            let tool = Memo::new(move |_| {
                let _ = rev.get();
                match item_now(source, id) {
                    Some(Item::Tool(tool)) => Some(tool),
                    _ => None,
                }
            });
            view! { <ToolStep tool /> }.into_any()
        }
        Some(_) => (move || {
            let _ = rev.get();
            item_now(source, id).map(|item| match item {
                Item::Agent { from, text, .. } => view! {
                    <div class="step-said"><div class="muted">{format!("From {from}")}</div><Markdown text=text /></div>
                }.into_any(),
                Item::Image { card, .. } => view! { <ImageCard card /> }.into_any(),
                Item::Audio(card) => view! { <AudioCard card /> }.into_any(),
                Item::Summary(text) => {
                    view! { <div class="step-said muted"><KeyedText text /></div> }.into_any()
                }
                _ => ().into_any(),
            })
        })
        .into_any(),
        None => ().into_any(),
    }
    }
}

/// The tools of a run by name with counts, such as `bash x3, read x2`.
fn summary_line(tools: &[&Tool]) -> String {
    let mut counts: Vec<(String, usize)> = Vec::new();
    for tool in tools {
        // An MCP server's tool by its server and its own name.
        let name = match dusk_protocol::tools::mcp_call(&tool.name) {
            Some((server, name)) => format!("{server} \u{00B7} {name}"),
            None => tool.name.clone(),
        };
        match counts.iter_mut().find(|(seen, _)| *seen == name) {
            Some((_, n)) => *n += 1,
            None => counts.push((name, 1)),
        }
    }
    counts
        .into_iter()
        .map(|(name, n)| {
            if n == 1 {
                name
            } else {
                format!("{name} ×{n}")
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}
