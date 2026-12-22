//! Keep rarely used schemas out of large requests. Selection is reconstructed from
//! retained calls, so it survives reopening and cannot leak across chats or modes.
use std::collections::BTreeSet;

use super::{ToolKind, ToolRegistry, ToolResult};
use crate::providers::{ToolCall, ToolSpec};
use serde_json::json;

pub(crate) const LOAD: &str = "load_tools";

fn optional(name: &str, kind: Option<ToolKind>) -> bool {
    kind == Some(ToolKind::Mcp)
        || matches!(
            name,
            "show"
                | "draw_diagram"
                | "project_graph"
                | "display_audio"
                | "display_image"
                | "search_workshop"
                | "add_workshop_source"
                | "suggest_from_workshop"
                | "terminal"
                | "propose_session"
                | "plan_edit"
        )
}

pub(crate) fn selection<'a>(calls: impl Iterator<Item = &'a ToolCall>) -> BTreeSet<&'a str> {
    let mut names = BTreeSet::new();
    for call in calls {
        names.insert(call.name.as_str());
        if call.name == LOAD
            && let Some(items) = call.arguments["names"].as_array()
        {
            names.extend(items.iter().filter_map(|v| v.as_str()));
        }
    }
    names
}

impl ToolRegistry {
    pub(crate) fn catalog<'a>(
        &self,
        specs: &mut Vec<ToolSpec>,
        calls: impl Iterator<Item = &'a ToolCall>,
    ) {
        if specs.len() < 16 || self.kind_of(LOAD).is_some() {
            return;
        }
        let mut available: Vec<_> = specs
            .iter()
            .filter(|s| optional(&s.name, self.kind_of(&s.name)))
            .map(|s| s.name.clone())
            .collect();
        if available.len() < 4 {
            return;
        }
        available.sort_unstable();
        let selected = selection(calls);
        specs.retain(|s| {
            selected.contains(s.name.as_str()) || available.binary_search(&s.name).is_err()
        });
        specs.push(ToolSpec {
            name: LOAD.into(),
            description: "Load optional tools by exact name before using them. Their full schemas appear next step. This only reveals definitions, it runs nothing.".into(),
            parameters: json!({
                "type":"object",
                "properties":{"names":{"type":"array","items":{"type":"string","enum":available},"minItems":1}},
                "required":["names"],"additionalProperties":false
            }),
        });
    }
}

pub(super) fn load(call: &ToolCall, specs: &[ToolSpec]) -> ToolResult {
    let valid = call.arguments["names"].as_array().is_some_and(|names| {
        !names.is_empty()
            && names.iter().all(|n| {
                n.as_str()
                    .is_some_and(|s| specs.iter().any(|t| t.name == s))
            })
    });
    ToolResult {
        content: if valid {
            "Requested tools loaded. Use their schemas now."
        } else {
            "Choose available names from the load_tools enum."
        }
        .into(),
        is_error: !valid,
        exit_code: None,
        artifacts: vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn specs() -> Vec<ToolSpec> {
        (0..12)
            .map(|i| format!("basic{i}"))
            .chain(["show", "draw_diagram", "terminal", "project_graph"].map(str::to_owned))
            .map(|name| ToolSpec {
                name,
                description: String::new(),
                parameters: json!({"type":"object"}),
            })
            .collect()
    }

    #[test]
    fn catalog_retains_used_tools_and_restores_requested_schemas() {
        let registry = ToolRegistry::default();
        let mut initial = specs();
        registry.catalog(&mut initial, std::iter::empty());
        assert_eq!(initial.len(), 13);
        assert_eq!(initial.last().unwrap().name, LOAD);
        let request = ToolCall {
            id: "1".into(),
            name: LOAD.into(),
            arguments: json!({"names":["show","terminal"]}),
        };
        assert!(!load(&request, &specs()).is_error);
        let used = ToolCall {
            id: "2".into(),
            name: "project_graph".into(),
            arguments: json!({}),
        };
        let mut active = specs();
        registry.catalog(&mut active, [&request, &used].into_iter());
        assert_eq!(active.len(), 16);
        assert!(!active.iter().any(|t| t.name == "draw_diagram"));
        assert_eq!(active.last(), initial.last());
    }

    #[test]
    fn disabled_tools_do_not_reappear_and_small_registries_stay_intact() {
        let registry = ToolRegistry::default();
        let mut active = specs();
        let request = ToolCall {
            id: "1".into(),
            name: LOAD.into(),
            arguments: json!({"names":["disabled"]}),
        };
        assert!(load(&request, &active).is_error);
        registry.catalog(&mut active, std::iter::once(&request));
        assert!(!active.iter().any(|t| t.name == "disabled"));
        let small = specs()[11..].to_vec();
        let mut result = small.clone();
        registry.catalog(&mut result, std::iter::empty());
        assert_eq!(result, small);
    }
}
