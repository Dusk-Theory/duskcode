//! Typed keys for desktop copy. Shared protocol labels are translated at the
//! view boundary only. Never pass user, model, plugin or command text to shared.
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicUsize, Ordering};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Language(usize);
impl Serialize for Language {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(CODES[self.0])
    }
}
impl<'de> Deserialize<'de> for Language {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(language(&String::deserialize(d)?))
    }
}
static CURRENT: AtomicUsize = AtomicUsize::new(0);
pub fn select(language: Language) {
    CURRENT.store(language.0, Ordering::Relaxed);
}
pub struct Text(&'static [&'static str]);
impl Text {
    pub fn get(&self) -> &'static str {
        self.0[CURRENT.load(Ordering::Relaxed)]
    }
}
include!(concat!(env!("OUT_DIR"), "/catalog.rs"));

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stable_locale_codes_and_fallback() {
        assert_eq!(language("unknown"), Language::default());
        for &(locale, _) in LANGUAGES {
            let json = serde_json::to_string(&locale).unwrap();
            assert!(serde_json::from_str::<Language>(&json).unwrap() == locale);
        }
        assert_eq!(UI_SEARCH_MODELS.0[language("ru").0], "Поиск моделей");
    }
}
