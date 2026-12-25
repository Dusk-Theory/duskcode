//! Project-aware PentaCore entry point and installation fallback.

use super::*;

pub(super) const MEMORY_PLUGIN: &str = "pentacore-memory";

/// Use the same permission-checked action and selected project as the rail.
pub(super) fn memory_menu(ws: &Workspace, cx: &mut Context<Workspace>) -> Div {
    use crate::plugins::buttons;
    let button = buttons::offered(ws).find(|b| b.plugin == MEMORY_PLUGIN && b.id == "memory");
    let action = Button::new("memory-dashboard").fit(Height::Form).outline();
    let (description, action) = if let Some(button) = button {
        let project = ws
            .selected_project()
            .and_then(|p| p.dir.file_name())
            .map(|name| format!("{} · ", name.to_string_lossy()))
            .unwrap_or_default();
        let id = buttons::id(button);
        let busy = buttons::running(ws, &id);
        (
            format!("{project}Records, recent notes and database controls"),
            action
                .label(if busy { "Already open" } else { "Open memory" })
                .disabled(busy)
                .on_press(
                    "detail.open_memory",
                    cx.listener(move |ws, _, window, cx| {
                        ws.close_modal(cx);
                        ws.press_plugin_button(id.clone(), None, window, cx);
                    }),
                ),
        )
    } else if ws
        .status
        .plugins
        .iter()
        .any(|plugin| plugin.name == MEMORY_PLUGIN)
    {
        return widgets::muted(
            crate::i18n::UI_ENABLE_PENTACORE_MEMORY_UNDER_PLUGINS_TO_OPEN.get(),
            cx,
        );
    } else {
        (
            "Get the memory dashboard for project records and database controls.".to_owned(),
            action.label(crate::i18n::UI_VIEW_PLUGIN.get()).on_press(
                "detail.memory_workshop",
                cx.listener(|ws, _, window, cx| {
                    ws.open_in_workshop(Some(MEMORY_PLUGIN), window, cx)
                }),
            ),
        )
    };
    row("PentaCore memory", &description, action, cx)
}
