//! Read local text transcripts. Never replay requests, tool calls, or instructions.
use crate::workspace::Workspace;
use anyhow::{Context as _, Result, ensure};
use gpui_kit::{Context, PathPromptOptions};
use serde_json::Value;
use std::{collections::HashSet, io::Read, path::Path};

type Chat = (String, Vec<(bool, String)>);

fn message(record: &Value) -> Option<(bool, String)> {
    let m = record
        .get("message")
        .filter(|v| v.is_object())
        .unwrap_or(record);
    if m.pointer("/metadata/is_visually_hidden_from_conversation") == Some(&Value::Bool(true)) {
        return None;
    }
    let role = m
        .pointer("/author/role")
        .or_else(|| m.pointer("/info/role"))
        .or_else(|| m.get("role"))
        .or_else(|| m.get("sender"))?
        .as_str()?;
    let user = match role {
        "user" | "human" => true,
        "assistant" => false,
        _ => return None,
    };
    let body = m
        .pointer("/content/parts")
        .or_else(|| m.get("parts"))
        .or_else(|| m.get("content"))
        .or_else(|| m.get("text"))?;
    let text = match body {
        Value::String(s) => s.clone(),
        Value::Array(parts) => parts
            .iter()
            .filter_map(|p| match p.get("type").and_then(Value::as_str) {
                Some("text" | "input_text" | "output_text") => p["text"].as_str(),
                None => p.as_str(),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("\n"),
        _ => return None,
    };
    (!text.trim().is_empty()).then_some((user, text))
}

fn conversation(c: &Value) -> Result<Chat> {
    let mut rows = Vec::new();
    if let Some(nodes) = c["mapping"].as_object() {
        let mut cursor = c["current_node"]
            .as_str()
            .context("Missing active branch")?;
        let mut seen = HashSet::new();
        loop {
            ensure!(seen.insert(cursor), "Circular conversation branch");
            let node = nodes.get(cursor).context("Missing conversation node")?;
            rows.extend(message(node));
            let Some(parent) = node["parent"].as_str() else {
                break;
            };
            cursor = parent;
        }
        rows.reverse();
    } else if let Some(messages) = c
        .get("chat_messages")
        .or_else(|| c.get("messages"))
        .and_then(Value::as_array)
    {
        rows.extend(messages.iter().filter_map(message));
    }
    let title = [&c["title"], &c["name"], &c["info"]["title"]]
        .into_iter()
        .filter_map(Value::as_str)
        .find(|s| !s.trim().is_empty())
        .unwrap_or("Imported chat");
    Ok((title.chars().take(160).collect(), rows))
}

fn parse(bytes: &[u8]) -> Result<Vec<Chat>> {
    let records = serde_json::Deserializer::from_slice(bytes)
        .into_iter::<Value>()
        .collect::<serde_json::Result<Vec<_>>>()?;
    let list = match records.as_slice() {
        [Value::Array(list)] => list.as_slice(),
        _ => &records,
    };
    let mut chats = Vec::new();
    if list.iter().any(|c| {
        c.get("mapping").is_some()
            || c.get("messages").is_some()
            || c.get("chat_messages").is_some()
    }) {
        for c in list {
            let chat = conversation(c)?;
            if !chat.1.is_empty() {
                chats.push(chat);
            }
        }
    } else {
        let messages: Vec<_> = list.iter().filter_map(message).collect();
        if !messages.is_empty() {
            chats.push(("Imported chat".into(), messages));
        }
    }
    ensure!(
        !chats.is_empty(),
        "No user or assistant text found in this export"
    );
    Ok(chats)
}

fn read(path: &Path) -> Result<Vec<Chat>> {
    const MAX: u64 = 128 * 1024 * 1024;
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take(MAX + 1)
        .read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 <= MAX, "Export exceeds 128 MiB");
    parse(&bytes)
}

impl Workspace {
    pub fn import_history(&mut self, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(crate::i18n::UI_IMPORT_CHATS.get().into()),
        });
        cx.spawn(async move |ws, cx| {
            let Ok(Ok(Some(mut files))) = picked.await else {
                return;
            };
            let Some(path) = files.pop() else { return };
            let _ = ws.update(cx, |ws, cx| {
                ws.core.call_hub(
                    cx,
                    move |hub| async move {
                        let chats = tokio::task::spawn_blocking(move || read(&path)).await??;
                        hub.import_history(chats).await
                    },
                    |ws, result, cx| match result {
                        Ok(n) => {
                            ws.reload_threads(cx);
                            ws.toast(
                                crate::i18n::UI_IMPORTED_CHATS_N
                                    .get()
                                    .replace("{n}", &n.to_string()),
                                cx,
                            );
                        }
                        Err(e) => ws.fail(e, cx),
                    },
                );
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_active_branch_and_visible_roles() {
        let data=br#"[{"mapping":{"b":{"parent":"a","message":{"author":{"role":"assistant"},"content":{"parts":["reply"]}}},"a":{"message":{"author":{"role":"user"},"content":{"parts":["hello"]}}},"x":{"role":"user","content":"alternate"}},"current_node":"b"}]"#;
        assert_eq!(
            parse(data).unwrap()[0].1,
            vec![(true, "hello".into()), (false, "reply".into())]
        );
        assert!(parse(br#"{"mapping":{"a":{"parent":"a"}},"current_node":"a"}"#).is_err());
    }
    #[test]
    fn text_exports_and_json_lines() {
        for data in [
            r#"{"chat_messages":[{"sender":"human","text":"ok"}]}"#,
            r#"{"messages":[{"info":{"role":"user"},"parts":[{"type":"text","text":"ok"},{"type":"tool","text":"skip"}]}]}"#,
            "{\"role\":\"system\",\"content\":\"skip\"}\n{\"role\":\"user\",\"content\":\"ok\"}",
            r#"{"type":"user","message":{"role":"user","content":"ok"}}"#,
        ] {
            assert_eq!(
                parse(data.as_bytes()).unwrap()[0].1,
                vec![(true, "ok".into())]
            );
        }
    }
}
