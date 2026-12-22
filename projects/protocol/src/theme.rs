//! Appearance identifiers exchanged in settings and status messages.
//! The client UI crate owns the palettes.

pub const DEFAULT: &str = "dusk";
pub const IDS: &[&str] = &[
    "dusk",
    "dusk-light",
    "github-dark",
    "github-light",
    "dracula",
    "catppuccin-mocha",
    "catppuccin-macchiato",
    "catppuccin-frappe",
    "catppuccin-latte",
    "tokyo-night",
    "nord",
    "gruvbox-dark",
    "gruvbox-light",
    "solarized-dark",
    "solarized-light",
    "one-dark",
    "rose-pine",
    "dark",
    "solar-dusk",
    "eclipse",
];

pub fn known_id(id: &str) -> &'static str {
    IDS.iter()
        .copied()
        .find(|known| *known == id)
        .unwrap_or(DEFAULT)
}

/// Existing local desktop preferences apply until a shared style is selected.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkyMode {
    #[default]
    Local,
    Off,
    Minimalist,
    Enchanted,
}
