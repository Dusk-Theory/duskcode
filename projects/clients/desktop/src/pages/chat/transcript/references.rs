//! Only links from visible conversation text, never reasoning, tool payloads or code.
use super::{Item, Log};
use pulldown_cmark::{Event, Parser, Tag, TagEnd};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

#[derive(Default)]
pub(super) struct Index {
    stamp: Option<(u64, u64)>,
    rows: HashMap<u64, (u64, Vec<String>)>,
    links: Rc<Vec<String>>,
}

impl Index {
    pub(super) fn links(&mut self, log: &Log) -> Rc<Vec<String>> {
        let stamp = (log.shape(), log.content_revision());
        // Tool output can stream for minutes without changing a single link.
        // Leave the index intact when only non-message rows were touched.
        if let Some((shape, revision)) = self.stamp
            && shape == stamp.0
            && revision != stamp.1
            && !log.items.iter().enumerate().rev().any(|(i, item)| {
                log.revision(i) > revision
                    && matches!(item, Item::Assistant { .. } | Item::Agent { .. })
            })
        {
            self.stamp = Some(stamp);
        }
        if self.stamp != Some(stamp) {
            let mut rows = HashMap::new();
            let mut links = Vec::new();
            let mut seen = HashSet::new();
            for (i, item) in log.items.iter().enumerate().rev() {
                let (Item::Assistant { text, .. } | Item::Agent { text, .. }) = item else {
                    continue;
                };
                let id = log.id(i);
                let revision = log.revision(i);
                let row = self
                    .rows
                    .remove(&id)
                    .filter(|(r, _)| *r == revision)
                    .unwrap_or_else(|| (revision, extract(text)));
                for link in &row.1 {
                    if seen.insert(link.clone()) {
                        links.push(link.clone());
                    }
                }
                rows.insert(id, row);
            }
            self.rows = rows;
            self.links = Rc::new(links);
            self.stamp = Some(stamp);
        }
        self.links.clone()
    }
}

fn extract(text: &str) -> Vec<String> {
    if !text.contains("://") {
        return Vec::new();
    }
    let mut links = Vec::new();
    let mut add = |raw: &str| {
        if let Ok(url) = url::Url::parse(raw)
            && matches!(url.scheme(), "http" | "https")
            && url.host_str().is_some()
            && url.username().is_empty()
            && url.password().is_none()
            && dusk_protocol::text::find_keys(raw).is_empty()
        {
            links.push(url.to_string());
        }
    };
    let mut skip = 0usize;
    for event in Parser::new(text) {
        match event {
            Event::Start(Tag::CodeBlock(_) | Tag::Image { .. }) => skip += 1,
            Event::Start(Tag::Link { dest_url, .. }) => {
                if skip == 0 {
                    add(&dest_url);
                }
                skip += 1;
            }
            Event::End(TagEnd::CodeBlock | TagEnd::Image | TagEnd::Link) => {
                skip = skip.saturating_sub(1)
            }
            Event::Text(t) if skip == 0 => {
                for token in
                    t.split(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"' | '«' | '»'))
                {
                    let mut raw = token
                        .trim_start_matches(['(', '[', '\''])
                        .trim_end_matches(['.', ',', '!', ':', ';', '\'', ']']);
                    if raw.ends_with(')') && raw.matches(')').count() > raw.matches('(').count() {
                        raw = &raw[..raw.len() - 1];
                    }
                    if raw.starts_with("https://") || raw.starts_with("http://") {
                        add(raw);
                    }
                }
            }
            _ => {}
        }
    }
    links
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_public_web_links_in_prose_or_markdown() {
        assert_eq!(
            extract(
                "[Docs](https://example.com/a_(b)) and https://example.com/ref. `https://hidden.com` [local](file:///tmp/a) https://a:b@private.org\n\n```\nhttps://hidden.org\n```"
            ),
            ["https://example.com/a_(b)", "https://example.com/ref"]
        );
    }
    #[test]
    fn multiple_mentions_share_an_entry() {
        let mut log = Log::default();
        for _ in 0..2 {
            log.push(
                Item::Assistant {
                    text: "https://example.org".into(),
                    reasoning: "https://private.org".into(),
                },
                0,
            );
        }
        let mut index = Index::default();
        let links = index.links(&log);
        assert_eq!(&*links, &["https://example.org/"]);
        assert!(Rc::ptr_eq(&links, &index.links(&log)));
    }
}
