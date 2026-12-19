//! A titled collection of plain records. Keep chart values exact in the transcript.
use anyhow::ensure;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::fmt::Write;

use super::Line;
use crate::thread::Tone;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Layout {
    Cards,
    Gallery,
    Specs,
    Ranking,
    Bars,
    Line,
    Donut,
    Checklist,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Record {
    pub name: Line<80>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<Line<240>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub badge: Option<Line<32>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tone: Option<Tone>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<Line<1024>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub done: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(try_from = "Fields")]
pub struct Panel(Fields);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Comparison {
    primary: Line<32>,
    secondary: Line<32>,
    #[schemars(length(min = 1, max = 16))]
    values: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Fields {
    #[serde(skip_serializing_if = "Option::is_none")]
    comparison: Option<Comparison>,
    layout: Layout,
    title: Line<96>,
    #[serde(skip_serializing_if = "Option::is_none")]
    caption: Option<Line<180>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    unit: Option<Line<16>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max: Option<u32>,
    #[schemars(length(min = 1, max = 16))]
    items: Vec<Record>,
}

impl TryFrom<Fields> for Panel {
    type Error = anyhow::Error;
    fn try_from(f: Fields) -> anyhow::Result<Self> {
        use Layout::*;
        ensure!((1..=16).contains(&f.items.len()), "give 1 to 16 items");
        if let Some(c) = &f.comparison {
            ensure!(
                matches!(f.layout, Bars | Line),
                "comparison requires bars or line"
            );
            ensure!(
                c.primary != c.secondary && c.values.len() == f.items.len(),
                "give distinct series names and one comparison value per item"
            );
            ensure!(
                c.values.iter().all(|v| *v <= f.max.unwrap_or(u32::MAX)),
                "comparison exceeds max"
            );
        }
        let chart = matches!(f.layout, Ranking | Bars | Line | Donut);
        ensure!(chart || f.unit.is_none(), "unit needs a chart");
        ensure!(
            f.max.is_none() || (chart && f.layout != Donut && f.max != Some(0)),
            "max needs a positive scale on a ranking, bars or line"
        );
        if f.layout == Line {
            ensure!(f.items.len() >= 2, "line needs two or more points");
        }
        if f.layout == Donut {
            ensure!(
                f.items.iter().any(|i| i.value.unwrap_or(0) > 0),
                "donut needs a positive total"
            );
        }
        for item in &f.items {
            ensure!(
                item.value.is_some() == chart,
                "give value for each chart or ranking item only"
            );
            ensure!(
                item.value.unwrap_or(0) <= f.max.unwrap_or(u32::MAX),
                "value exceeds max"
            );
            ensure!(
                item.done.is_none() || f.layout == Checklist,
                "done needs checklist"
            );
            ensure!(
                item.tone.is_none() || item.badge.is_some(),
                "tone needs badge"
            );
            ensure!(
                item.image.is_some() || f.layout != Gallery,
                "gallery needs an image per item"
            );
            if let Some(url) = &item.image {
                ensure!(
                    matches!(f.layout, Cards | Gallery | Ranking),
                    "images need cards, gallery or ranking"
                );
                let host = url
                    .as_str()
                    .strip_prefix("https://")
                    .and_then(|s| s.split(['/', '?', '#']).next())
                    .unwrap_or_default();
                ensure!(
                    !host.is_empty() && !host.contains('@') && !url.as_str().contains(['\\', ' ']),
                    "use an HTTPS image URL"
                );
            }
        }
        Ok(Self(f))
    }
}

impl Panel {
    pub fn layout(&self) -> Layout {
        self.0.layout
    }
    pub fn items(&self) -> &[Record] {
        &self.0.items
    }
    pub fn title(&self) -> &str {
        self.0.title.as_str()
    }
    pub fn caption(&self) -> Option<&str> {
        self.0.caption.as_ref().map(Line::as_str)
    }
    pub fn comparison(&self) -> Option<(&str, &str, &[u32])> {
        self.0.comparison.as_ref().map(|c| {
            (
                c.primary.as_str(),
                c.secondary.as_str(),
                c.values.as_slice(),
            )
        })
    }
    pub fn scale(&self) -> u32 {
        self.0
            .max
            .unwrap_or_else(|| {
                self.items()
                    .iter()
                    .filter_map(|i| i.value)
                    .chain(
                        self.0
                            .comparison
                            .iter()
                            .flat_map(|c| c.values.iter().copied()),
                    )
                    .max()
                    .unwrap_or(0)
            })
            .max(1)
    }
    pub fn label(&self, value: u32) -> String {
        let unit = self.0.unit.as_ref().map(Line::as_str).unwrap_or("");
        let space = if unit.is_empty() || unit == "%" {
            ""
        } else {
            " "
        };
        match self.0.max {
            Some(max) if self.layout() == Layout::Ranking && unit.is_empty() => {
                format!("{value}/{max}")
            }
            _ => format!("{value}{space}{unit}"),
        }
    }
    pub(super) fn write(&self, out: &mut String) {
        let _ = writeln!(out, "{}", self.title());
        if let Some(c) = self.caption() {
            let _ = writeln!(out, "{c}");
        }
        for (index, i) in self.items().iter().enumerate() {
            match self.layout() {
                Layout::Checklist => {
                    out.push_str(if i.done == Some(true) { "[x] " } else { "[ ] " })
                }
                Layout::Ranking => {
                    let _ = write!(out, "{}. ", index + 1);
                }
                _ => out.push_str("• "),
            }
            out.push_str(i.name.as_str());
            if let Some(v) = i.value {
                if let Some((a, b, values)) = self.comparison() {
                    let _ = write!(
                        out,
                        " — {a} {}, {b} {}",
                        self.label(v),
                        self.label(values[index])
                    );
                } else {
                    let _ = write!(out, " — {}", self.label(v));
                }
            }
            if let Some(b) = &i.badge {
                let _ = write!(out, " [{b}]");
            }
            if let Some(d) = &i.detail {
                let _ = write!(out, " — {d}");
            }
            if let Some(url) = &i.image {
                let _ = write!(out, " ({url})");
            }
            out.push('\n');
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Panel;
    #[test]
    fn comparison_shares_axis_and_survives_text_export() {
        let mut data = serde_json::json!({"layout":"bars","title":"Time","items":[{"name":"A","value":2}],"comparison":{"primary":"Before","secondary":"After","values":[5]}});
        let panel: Panel = serde_json::from_value(data.clone()).unwrap();
        assert_eq!(panel.scale(), 5);
        let mut text = String::new();
        panel.write(&mut text);
        assert!(text.contains("Before 2, After 5"));
        for (key, value) in [
            ("layout", serde_json::json!("donut")),
            ("max", serde_json::json!(4)),
        ] {
            let mut bad = data.clone();
            bad[key] = value;
            assert!(serde_json::from_value::<Panel>(bad).is_err());
        }
        data["comparison"]["values"] = serde_json::json!([]);
        assert!(serde_json::from_value::<Panel>(data).is_err());
    }
}
