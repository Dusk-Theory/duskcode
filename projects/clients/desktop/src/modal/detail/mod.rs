//! The detail window of a connector: an MCP server with each of its tools and their
//! switches, a skill or an agent with its file, a plugin with what it brings, a tool
//! with what it tells the model.

mod actions;
mod pentacore;
mod skill;
use crate::ui::Reported;
use actions::remove;
use dusk_protocol::{
    catalog::{NodeText, SkillKind},
    client::Switch as CoreSwitch,
    config::McpState,
    plugin::Kind,
};
use gpui_kit::{
    base::SelectableText,
    component::{
        ActiveTheme, Disableable,
        button::{Button, ButtonVariants},
        input::InputState,
        switch::Switch,
    },
    *,
};
use pentacore::{MEMORY_PLUGIN, memory_menu};
use skill::skill;

use super::Modal;
use crate::{
    pages::{chat::links, customize::plugins::Confirm},
    ui::{
        Type,
        controls::{Fit, Height},
        widgets,
    },
    workspace::Workspace,
};

#[derive(Clone)]
pub enum Detail {
    Mcp(String),
    Skill {
        name: String,
        file: Option<NodeText>,
    },
    Agent {
        name: String,
        file: Option<NodeText>,
    },
    Plugin(String),
    Tool(String),
}

impl Detail {
    pub fn title(&self) -> &str {
        match self {
            Self::Mcp(name) | Self::Plugin(name) | Self::Tool(name) => name,
            Self::Skill { name, .. } | Self::Agent { name, .. } => name,
        }
    }
}

pub fn render(ws: &Workspace, detail: &Detail, cx: &mut Context<Workspace>) -> Div {
    let remove = remove(ws, detail, cx);
    let theme = cx.theme();
    let (muted, success, danger, warning) = (
        theme.muted_foreground,
        theme.success,
        theme.danger,
        theme.warning,
    );
    let page = div().flex().flex_col().gap_3().p_5();
    let Some(settings) = &ws.settings else {
        return page.child(widgets::muted(crate::i18n::UI_LOADING.get(), cx));
    };
    let shown = match detail {
        Detail::Mcp(name) => {
            let Some(server) = settings.mcp.iter().find(|server| &server.name == name) else {
                return page.child(widgets::muted(
                    crate::i18n::UI_THIS_SERVER_IS_GONE.get(),
                    cx,
                ));
            };
            let (state, color) = match &server.state {
                McpState::Off => ("Off".to_owned(), muted),
                McpState::Starting => ("Starting".to_owned(), warning),
                McpState::Ready(_) => ("Ready".to_owned(), success),
                McpState::Failed(error) => (format!("Failed: {error}"), danger),
            };
            // Selectable, so an error or the command can be copied in part.
            let mut page = page
                .child(div().small().text_color(color).child(SelectableText::new(
                    SharedString::from(format!("detail-state-{name}")),
                    state,
                )))
                .child(div().meta().text_color(muted).child(SelectableText::new(
                    SharedString::from(format!("detail-target-{name}")),
                    server.target.clone(),
                )));
            if cfg!(target_os = "macos") && name == "pentacore" && !server.remote {
                page = page.child(memory_menu(ws, cx));
            }
            if server.tools.is_empty() {
                page = page.child(
                    widgets::muted(crate::i18n::UI_ITS_TOOLS_SHOW_ONCE_THE_SERVER_IS.get(), cx)
                        .px_0(),
                );
            }
            for tool in &server.tools {
                let short = tool
                    .name
                    .split_once("__")
                    .map_or(tool.name.as_str(), |(_, short)| short)
                    .to_owned();
                page = page.child(row(
                    &short,
                    &tool.description,
                    toggle(
                        &tool.name,
                        tool.enabled,
                        CoreSwitch::Tool(tool.name.clone()),
                        cx,
                    ),
                    cx,
                ));
            }
            page
        }
        Detail::Tool(name) => {
            let Some(tool) = settings.tools.iter().find(|tool| &tool.name == name) else {
                return page.child(widgets::muted(crate::i18n::UI_THIS_TOOL_IS_GONE.get(), cx));
            };
            page.child(row(
                kind_label(tool.kind.name()),
                "",
                toggle(
                    &tool.name,
                    tool.enabled,
                    CoreSwitch::Tool(tool.name.clone()),
                    cx,
                ),
                cx,
            ))
            .child(links::markdown(
                "tool-description",
                tool.description.clone(),
                links::Links::Web,
            ))
        }
        Detail::Plugin(name) => {
            let Some(plugin) = ws.status.plugins.iter().find(|plugin| &plugin.name == name) else {
                return page.child(widgets::muted(
                    crate::i18n::UI_THIS_PLUGIN_IS_GONE.get(),
                    cx,
                ));
            };
            let mut page = page
                .child(div().meta().text_color(muted).child(format!(
                    "Version {} · brings {}",
                    plugin.version,
                    plugin.parts.join(", ")
                )))
                .child(links::markdown(
                    "plugin-description",
                    plugin.description.clone(),
                    links::Links::Web,
                ));
            if cfg!(target_os = "macos") && name == MEMORY_PLUGIN {
                page = page.child(memory_menu(ws, cx));
            }
            if let Some(version) = &plugin.duskcode_version {
                page = page.child(
                    div()
                        .meta()
                        .text_color(muted)
                        .child(format!("Written for Dusk Code {version}")),
                );
            }
            if !plugin.missing_settings.is_empty() {
                page = page.child(div().small().text_color(warning).child(format!(
                    "Needs settings: {}",
                    plugin.missing_settings.join(", ")
                )));
            }
            for (key, input) in &ws.secret_inputs {
                let (plugin, key_name) = (plugin.name.clone(), key.clone());
                page = page.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(div().small().child(key.clone()))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .gap_2()
                                .child(div().flex_1().child(
                                    gpui_kit::component::input::Input::new(input).fit(Height::Form),
                                ))
                                .child(
                                    gpui_kit::component::button::Button::new(SharedString::from(
                                        format!("secret-{key}"),
                                    ))
                                    .fit(Height::Form)
                                    .label(crate::i18n::UI_USE_FOR_THIS_RUN.get())
                                    .on_press(
                                        "detail.use_for_run",
                                        cx.listener(move |ws, _, window, cx| {
                                            ws.give_secret(&plugin, &key_name, window, cx);
                                        }),
                                    ),
                                ),
                        ),
                );
            }
            for host in &plugin.choose {
                let (name, chosen) = (plugin.name.clone(), host.clone());
                page = page.child(
                    gpui_kit::component::button::Button::new(SharedString::from(format!(
                        "use-for-{host}"
                    )))
                    .fit(Height::Form)
                    .label(format!("Use for {host}"))
                    .on_press(
                        "detail.use_for_host",
                        cx.listener(move |ws, _, _, cx| {
                            ws.use_for_host(&name, &chosen, cx);
                        }),
                    ),
                );
            }
            if !ws.secret_inputs.is_empty() {
                page = page.child(div().meta().text_color(muted).child(
                    "Kept in memory on this machine until duskcode stops; never written to the config. Enter it again after a restart.",
                ));
            }
            page
        }
        Detail::Skill {
            name,
            file: Some(file),
        } => skill(ws, page, name, file, cx),
        Detail::Skill { file, .. } | Detail::Agent { file, .. } => match file {
            None => page.child(widgets::muted(crate::i18n::UI_LOADING.get(), cx)),
            Some(file) => {
                let mut page = page;
                for (key, value) in &file.metadata {
                    page = page.child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_3()
                            .small()
                            .child(
                                div()
                                    .w(px(120.))
                                    .flex_none()
                                    .text_color(muted)
                                    .child(key.clone()),
                            )
                            .child(div().flex_1().min_w_0().child(value.clone())),
                    );
                }
                page.child(div().pt_2().small().child(links::markdown(
                    "node-text",
                    body(&file.text),
                    links::Links::Web,
                )))
            }
        },
    };
    shown.children(remove)
}

/// The file without its front matter, which the rows above already show.
fn body(text: &str) -> String {
    dusk_protocol::catalog::split_front_matter(text)
        .map_or(text, |(_, body)| body)
        .trim_start()
        .to_owned()
}

fn kind_label(kind: &str) -> &str {
    kind
}

fn row(name: &str, description: &str, control: impl IntoElement, cx: &App) -> Div {
    let theme = cx.theme();
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .py_2()
        .border_b_1()
        .border_color(theme.border)
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .child(div().font_family("Menlo").small().child(name.to_owned()))
                // Whole and selectable: this window is where a description is read.
                .child(
                    div()
                        .meta()
                        .text_color(theme.muted_foreground)
                        .child(SelectableText::new(
                            SharedString::from(format!("detail-description-{name}")),
                            description.to_owned(),
                        )),
                ),
        )
        .child(control)
}

fn toggle(id: &str, on: bool, switch: CoreSwitch, cx: &mut Context<Workspace>) -> Switch {
    Switch::new(SharedString::from(format!("detail-{id}")))
        .checked(on)
        .on_click(cx.listener(move |ws, on: &bool, _, cx| {
            crate::ui::reported::report("detail.switch", cx);
            ws.switch(switch.clone(), *on, cx)
        }))
}
