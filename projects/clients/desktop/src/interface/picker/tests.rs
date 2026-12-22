// Not `super::*`: the window toolkit's own `test` would stand in for `#[test]`.
use dusk_protocol::{
    config::PluginInfo,
    plugin::{Client, Listing, Os, Tier},
};

use super::{Choice, Entry, entries};

fn plugin(name: &str, title: Option<&str>) -> PluginInfo {
    PluginInfo {
        name: name.to_owned(),
        title: None,
        version: "1.0.0".to_owned(),
        duskcode_version: None,
        description: String::new(),
        enabled: true,
        parts: Vec::new(),
        missing_settings: Vec::new(),
        secrets: Vec::new(),
        permissions: Vec::new(),
        platforms: Vec::new(),
        clients: Vec::new(),
        choose: Vec::new(),
        interface: title.map(str::to_owned),
        problem: None,
        fields: Vec::new(),
    }
}

fn titles(rows: &[Entry]) -> Vec<&str> {
    rows.iter().map(|entry| entry.title.as_str()).collect()
}

#[test]
fn native_is_first_and_only_interfaces_that_run_here_follow() {
    let mut off = plugin("zen", Some("Zen"));
    off.enabled = false;
    let mut terminal_only = plugin("tty", Some("Tty"));
    terminal_only.clients = vec![Client::Tui];
    let mut elsewhere = plugin("other", Some("Other"));
    elsewhere.platforms = vec![match Os::current() {
        Some(Os::Macos) => Os::Linux,
        _ => Os::Macos,
    }];
    let mut needy = plugin("compact", Some("Compact"));
    needy.permissions = every_line();
    let plugins = [
        off,
        plugin("telegram", None),
        terminal_only,
        elsewhere,
        needy,
        plugin("atlas", Some("atlas")),
    ];
    let listings = [Listing {
        name: "compact".to_owned(),
        author: "Duskcode, fuad00".to_owned(),
        tier: Tier::Official,
        installed: Some("1.0.0".to_owned()),
        interface: Some("Compact".to_owned()),
        ..Listing::default()
    }];
    let rows = entries(&plugins, &listings, "");
    assert_eq!(titles(&rows), ["Native", "atlas", "Compact", "Zen"]);
    assert_eq!(rows[0].choice, Choice::Native);
    assert_eq!(rows[2].authors, "Duskcode, fuad00");
    assert_eq!(rows[2].tier, Some(Tier::Official));
    assert_eq!(
        rows[2].asks,
        "Acts as you \u{b7} terminal \u{b7} writes files \u{b7} MCP servers"
    );
    assert_eq!(rows[1].asks, "Acts as you");
    assert_eq!(rows[3].off.as_deref(), Some("Switch it on in Plugins"));
    // The search holds a title or an author; Native is a row like the others in it.
    assert_eq!(titles(&entries(&plugins, &listings, "fuad")), ["Compact"]);
    assert_eq!(titles(&entries(&plugins, &listings, "nat")), ["Native"]);
    assert_eq!(
        titles(&entries(&plugins, &listings, "a")),
        ["Native", "atlas", "Compact"]
    );
    assert!(entries(&plugins, &listings, "nothing").is_empty());
}

/// The lines an interface with every need shows, as the core words them
/// (`docs/plugins.md`, "What the user agrees to").
fn every_line() -> Vec<String> {
    [
        "open its own window as a Dusk Code interface, where it acts as you: it reads and \
         writes your chats, settings, projects and Git",
        "reach any address on the internet from its window: the system cannot hold a web \
         view to the plugin's network rules",
        "run commands in your own shell, outside its sandbox: with this it is fully trusted",
        "write files in your projects",
        "read and change the text of your MCP servers, keys included",
    ]
    .map(str::to_owned)
    .to_vec()
}
