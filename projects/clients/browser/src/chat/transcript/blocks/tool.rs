use super::*;
#[component]
pub(super) fn ToolStep(tool: Memo<Option<Tool>>) -> impl IntoView {
    let field = move |get: fn(&Tool) -> String| {
        move || tool.with(|t| t.as_ref().map(get).unwrap_or_default())
    };
    let state_class = move || {
        let state = tool.with(|t| t.as_ref().map(|t| t.state));
        match state {
            Some(ToolState::Running) | None => "tool running",
            Some(ToolState::Done) => "tool done",
            Some(ToolState::Failed) => "tool failed",
        }
    };
    let name_class = move || {
        let agent = tool.with(|t| {
            t.as_ref()
                .is_some_and(|t| dusk_protocol::tools::is_agent_tool(&t.name))
        });
        let described = tool.with(|t| t.as_ref().is_some_and(|t| t.description.is_some()));
        match (agent, described) {
            (true, true) => "tool-name agent described",
            (true, false) => "tool-name agent",
            (false, true) => "tool-name described",
            (false, false) => "tool-name",
        }
    };
    // The model's own words for the call title the step when it gave them; the phrase
    // stays on hover, and the command or path beside it either way.
    // An MCP server's tool: its server in a tag, then the tool's own name, which says more
    // than a phrase could, in the place of `server__tool`.
    let server = field(|t| {
        dusk_protocol::tools::mcp_call(&t.name)
            .map(|(server, _)| server.to_owned())
            .unwrap_or_default()
    });
    let name = field(|t| {
        dusk_protocol::tools::mcp_call(&t.name)
            .map_or(t.name.as_str(), |(_, name)| name)
            .to_owned()
    });
    let phrase = field(|t| match dusk_protocol::tools::mcp_call(&t.name) {
        Some((_, name)) => name.to_owned(),
        None => dusk_protocol::tools::phrase(&t.name, &t.call_id).to_owned(),
    });
    let described = move || tool.with(|t| t.as_ref().and_then(|t| t.description.clone()));
    let title = move || described().map(|d| masked(&d)).unwrap_or_else(&phrase);
    let output = field(|t| t.output.clone());
    // The state at the end of the line: a live mark while it runs, then a check or a
    // cross. One that finishes while it is on the page settles in once; one that was
    // finished when it was drawn simply stands.
    let state = Memo::new(move |_| tool.with(|t| t.as_ref().map(|t| t.state)));
    let ran = StoredValue::new(false);
    let mark = move || {
        let settles = ran.get_value();
        let class = if settles { "glyph-settle" } else { "" };
        match state.get() {
            Some(ToolState::Running) | None => {
                ran.set_value(true);
                view! { <span class="act-live"></span> }.into_any()
            }
            Some(ToolState::Done) => {
                view! { <span class=class><Icon name=IconName::Check /></span> }.into_any()
            }
            Some(ToolState::Failed) => {
                view! { <span class=class><Icon name=IconName::Close /></span> }.into_any()
            }
        }
    };
    view! {
        <details class=state_class>
            <summary>
                <Show when=move || !server().is_empty()>
                    <span class="state-chip mcp-server" title=move || format!("MCP server {}", server())>{server}</span>
                </Show>
                <span class=name_class title=move || described().is_some().then(phrase)>{title}</span>
                <span class="muted">{field(|t| masked(&t.detail))}</span>
                <Show when=move || state.get() == Some(ToolState::Failed)>
                    <span class="tool-failed">"Failed"</span>
                </Show>
                <span class="tool-mark" aria-hidden="true">{mark}</span>
            </summary>
            <div class="muted mono">{name}</div>
            {move ||tool.with(|t|t.as_ref().map(|t|{
                if t.name=="run_command" && let Some((cmd,extra))=dusk_protocol::thread::display::command(&t.arguments) {
                    view!{<pre class="tool-args"><KeyedText text=cmd shell=true /></pre>
                    {extra.map(|text|view!{<pre class="tool-args"><KeyedText text /></pre>})}}.into_any()
                }else{view!{<pre class="tool-args"><KeyedText text=t.arguments.clone() /></pre>}.into_any()}
            }))}
            <Show when=move || !output().is_empty()>
                <Fold text=Signal::derive(output)><pre class="tool-out"><KeyedText text=Signal::derive(output) /></pre></Fold>
            </Show>
        </details>
    }
}
