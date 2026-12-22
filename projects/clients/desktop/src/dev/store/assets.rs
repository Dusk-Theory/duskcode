//! Local cover and gallery images for Workshop fixtures.

/// The Workshop's own art for the listings that have it.
pub(super) fn art(name: &str) -> Option<&'static [u8]> {
    Some(match name {
        "duskcode-agents" => include_bytes!("../media/duskcode-agents.webp"),
        "duskcode-engineering" => include_bytes!("../media/duskcode-engineering.webp"),
        "duskcode-security" => include_bytes!("../media/duskcode-security.webp"),
        "ios-simulator" => include_bytes!("../media/ios-simulator.webp"),
        "telegram" => include_bytes!("../media/telegram.webp"),
        "vphone" => include_bytes!("../media/vphone.webp"),
        _ => return None,
    })
}

/// The Workshop's demo screenshots of the two packs that have them.
pub(super) fn screenshots(name: &str) -> Vec<&'static [u8]> {
    match name {
        "duskcode-engineering" => vec![
            include_bytes!("../media/engineering-1.webp"),
            include_bytes!("../media/engineering-2.webp"),
            include_bytes!("../media/engineering-3.webp"),
        ],
        "duskcode-security" => vec![
            include_bytes!("../media/security-1.webp"),
            include_bytes!("../media/security-2.webp"),
        ],
        _ => Vec::new(),
    }
}
