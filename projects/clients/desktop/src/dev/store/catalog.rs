//! Offline connector and plugin listings used in screenshots.

use super::*;

/// A connector listing as the core shows one: its server as its one connector, and the
/// lines asked before it is added.
fn connector(name: &str, runs: Runs, server: ServerSpec, description: &str) -> Listing {
    let target = match &runs {
        Runs::Url(url) => format!("send the agent's requests for the tools of {name} to {url}"),
        Runs::Command(line) => format!(
            "start the MCP server {name} ({line}) on this computer; the agent may use its tools"
        ),
    };
    let mut permissions = vec![target];
    permissions.extend(server.package.as_ref().map(|package| {
        format!("download {package} the first time {name} starts, and run it as you")
    }));
    permissions.push(match server.run_by {
        RunBy::Vendor => format!("{name} is run by the service it reaches"),
        RunBy::Community => format!("{name} is run by somebody other than the service"),
    });
    permissions.push(format!("reach {}", server.reaches));
    if server.auth == Auth::OAuth {
        permissions.push(
            "ask you to sign in in your browser; the token stays in duskcode's config folder"
                .into(),
        );
    }
    Listing {
        name: name.into(),
        version: "1.0.0".into(),
        description: description.into(),
        kind: Kind::Connector,
        tier: Tier::Verified,
        source: "official".into(),
        author: "a service".into(),
        license: "LicenseRef-vendor-terms".into(),
        homepage: server.docs.clone(),
        category: "productivity".into(),
        categories: vec!["productivity".into()],
        connectors: vec![Connector {
            name: name.into(),
            runs,
            state: ConnectorState::NotAdded,
        }],
        permissions,
        server: Some(server),
        ..Listing::default()
    }
}

pub fn listings() -> Vec<Listing> {
    let listing = |name: &str, description: &str| Listing {
        name: name.into(),
        version: "1.0.0".into(),
        description: description.into(),
        permissions: vec!["Reach https://api.example.com".into()],
        homepage: Some(format!("https://example.com/{name}")),
        source: "official".into(),
        author: "duskcode".into(),
        license: "MIT".into(),
        origin: Some(format!(
            "https://github.com/duskcode/workshop/tree/main/{name}"
        )),
        ..Listing::default()
    };
    let filed = |categories: &[&str]| -> Vec<String> {
        categories.iter().map(|item| (*item).to_owned()).collect()
    };
    let shots = |captions: &[&str]| -> Vec<ScreenshotRef> {
        captions
            .iter()
            .map(|caption| ScreenshotRef {
                caption: Some((*caption).into()),
            })
            .collect()
    };
    let mut all = vec![
        Listing {
            kind: Kind::Pack,
            permissions: Vec::new(),
            skills: vec![
                "duskcode-engineering/spike".into(),
                "duskcode-engineering/review".into(),
                "duskcode-engineering/refactor".into(),
                "duskcode-engineering/debugging".into(),
            ],
            installed: Some("1.2.0".into()),
            version: "1.2.0".into(),
            category: "coding".into(),
            categories: filed(&["coding", "review", "testing"]),
            tags: vec!["review".into(), "refactor".into()],
            screenshots: shots(&[
                "The pack's page with its skills",
                "Skills switched one by one",
                "Debugging a failing test",
            ]),
            ..listing(
                "duskcode-engineering",
                "Skills for engineering work: spikes, reviews, refactors and debugging, \
                 written from practice and kept short so they cost few tokens.",
            )
        },
        Listing {
            kind: Kind::Pack,
            permissions: Vec::new(),
            skills: vec![
                "duskcode-security/threat-model".into(),
                "duskcode-security/web-audit".into(),
            ],
            version: "0.9.0".into(),
            category: "security".into(),
            categories: filed(&["security"]),
            tags: vec!["owasp".into()],
            screenshots: shots(&["Its skills", "A web audit under way"]),
            ..listing(
                "duskcode-security",
                "Threat models and web audits against OWASP ASVS, with findings mapped to CWE.",
            )
        },
        Listing {
            platforms: vec![Os::Macos],
            clients: vec![Client::Gui, Client::Tui],
            // The core's lines: its program, its servers, then what else it may reach.
            permissions: vec![
                "run the program ./bin/telegram on this computer while it is on".into(),
                "start the MCP server telegram-history (./bin/telegram mcp) on this computer; \
                 the agent may use its tools"
                    .into(),
                "send the agent's requests for the tools of chat-search to \
                 https://search.example.com/mcp"
                    .into(),
                "Reach https://api.telegram.org".into(),
                "Use the secret TELEGRAM_TOKEN".into(),
            ],
            programs: vec!["./bin/telegram".into()],
            connectors: vec![
                Connector {
                    name: "telegram-history".into(),
                    runs: Runs::Command("./bin/telegram mcp".into()),
                    state: ConnectorState::Added,
                },
                Connector {
                    name: "chat-search".into(),
                    runs: Runs::Url("https://search.example.com/mcp".into()),
                    state: ConnectorState::Yours,
                },
            ],
            installed: Some("1.0.0".into()),
            category: "communication".into(),
            categories: filed(&["communication", "devices"]),
            ..listing(
                "telegram",
                "Chat with your agents from Telegram, with voice notes.",
            )
        },
        Listing {
            kind: Kind::Agent,
            permissions: Vec::new(),
            category: "coding".into(),
            categories: filed(&["coding"]),
            ..listing(
                "duskcode-agents",
                "Agents that plan, build and review, each with its own model and tools.",
            )
        },
        Listing {
            platforms: vec![Os::Macos],
            clients: vec![Client::Gui],
            permissions: vec!["Run xcrun simctl".into()],
            unfit: Some("It runs on macOS only".into()),
            category: "devices".into(),
            categories: filed(&["devices", "testing"]),
            ..listing(
                "ios-simulator",
                "Drive the iOS Simulator and see its screen in a panel.",
            )
        },
        // From a newer list than this build reads: shown, never installed.
        Listing {
            version: "3.0.0".into(),
            permissions: Vec::new(),
            unfit: Some(Incompatibility::NeedsUpdate.text().into()),
            incompatible: Some(Incompatibility::NeedsUpdate),
            category: "productivity".into(),
            categories: filed(&["productivity"]),
            ..listing(
                "focus-timer",
                "Keeps a timer beside the chat and pauses agents while you focus.",
            )
        },
        Listing {
            version: "2.1.0".into(),
            installed: Some("2.0.3".into()),
            update: Some("2.1.0".into()),
            tier: Tier::Verified,
            source: "dusk-mirror".into(),
            category: "devices".into(),
            categories: filed(&["devices"]),
            author: "phone-tools".into(),
            license: "Apache-2.0".into(),
            ..listing("vphone", "A virtual phone for testing calls and messages.")
        },
        // The official list's packs of somebody else's skills: Verified, not Official.
        Listing {
            kind: Kind::Pack,
            tier: Tier::Verified,
            permissions: Vec::new(),
            skills: vec![
                "skills-for-chat/documents".into(),
                "skills-for-chat/spreadsheets".into(),
                "skills-for-chat/slides".into(),
            ],
            category: "writing".into(),
            categories: filed(&["writing", "productivity"]),
            author: "skill-authors".into(),
            license: "Apache-2.0".into(),
            origin: Some("https://github.com/skill-authors/skills".into()),
            ..listing(
                "skills-for-chat",
                "Documents, spreadsheets and slides, written for chat models.",
            )
        },
        Listing {
            kind: Kind::Pack,
            tier: Tier::Verified,
            permissions: Vec::new(),
            skills: vec!["skills-for-gpt/plan".into(), "skills-for-gpt/patch".into()],
            category: "coding".into(),
            categories: filed(&["coding"]),
            author: "skill-authors".into(),
            license: "MIT".into(),
            origin: Some("https://github.com/skill-authors/gpt-skills".into()),
            clash: true,
            ..listing(
                "skills-for-gpt",
                "Plans and patches, written for GPT models.",
            )
        },
        Listing {
            kind: Kind::Pack,
            tier: Tier::Community,
            source: "friends".into(),
            permissions: Vec::new(),
            skills: vec!["skills-for-gpt/plan".into()],
            category: "coding".into(),
            categories: filed(&["coding"]),
            // A mirror's claim, drawn as such.
            author: "duskcode".into(),
            clash: true,
            ..listing(
                "skills-for-gpt",
                "The same skills, through a friend's mirror.",
            )
        },
        Listing {
            kind: Kind::Pack,
            tier: Tier::Community,
            source: "friends".into(),
            permissions: Vec::new(),
            skills: vec![
                "gpu-computing-skills/kernels".into(),
                "gpu-computing-skills/profiling".into(),
            ],
            category: "data".into(),
            categories: filed(&["data", "coding"]),
            author: "friends-example".into(),
            license: "BSD-3-Clause".into(),
            origin: Some("https://github.com/friends-example/gpu-skills".into()),
            ..listing("gpu-computing-skills", "Writing and profiling GPU kernels.")
        },
        Listing {
            permissions: Vec::new(),
            homepage: None,
            tier: Tier::Community,
            source: "friends".into(),
            category: "writing".into(),
            categories: filed(&["writing"]),
            author: "friends-example".into(),
            ..listing(
                "word-count",
                "Counts the words of the shown file. Asks for nothing.",
            )
        },
        Listing {
            clients: vec![Client::Tui],
            tier: Tier::Community,
            source: "friends".into(),
            category: "productivity".into(),
            categories: filed(&["productivity", "devops"]),
            author: "friends-example".into(),
            homepage: Some("https://github.com/friends-example/tmux-panes".into()),
            repo_stars: Some(RepoStars {
                repo: "friends-example/tmux-panes".into(),
                stars: 122,
            }),
            ..listing(
                "tmux-panes",
                "Opens each agent in its own tmux pane of the terminal.",
            )
        },
        Listing {
            kind: Kind::Pack,
            tier: Tier::Community,
            source: "friends".into(),
            permissions: Vec::new(),
            skills: vec!["writing/edit".into(), "writing/outline".into()],
            category: "writing".into(),
            categories: filed(&["writing"]),
            author: "friends-example".into(),
            homepage: Some("https://github.com/friends-example/writing".into()),
            repo_stars: Some(RepoStars {
                repo: "friends-example/writing".into(),
                stars: 37,
            }),
            ..listing("writing", "Outlines and edits for prose.")
        },
        Listing {
            tier: Tier::Local,
            source: "local".into(),
            installed: Some("0.1.0".into()),
            version: "0.1.0".into(),
            permissions: Vec::new(),
            author: String::new(),
            license: String::new(),
            origin: None,
            ..listing(
                "my-hooks",
                "Hooks of my own, dropped into the plugins folder.",
            )
        },
        // Connectors: a service's server to sign in to, one run here from a pinned
        // package and already added, and one from a source without a key.
        connector(
            "issue-tracker",
            Runs::Url("https://mcp.tracker.example.com/mcp".into()),
            ServerSpec {
                auth: Auth::OAuth,
                docs: Some("https://tracker.example.com/docs/mcp".into()),
                reaches: "the issues and projects of the workspace you allow".into(),
                ..ServerSpec::default()
            },
            "Find, create and update the issues of your tracker. The service's own server; \
             you sign in with your account.",
        ),
        Listing {
            installed: Some("1.0.0".into()),
            ..connector(
                "web-browser",
                Runs::Command("npx -y @example/browser-mcp@1.4.2".into()),
                ServerSpec {
                    package: Some("@example/browser-mcp@1.4.2 from npm".into()),
                    reaches: "any web page the agent opens in a browser here".into(),
                    ..ServerSpec::default()
                },
                "A browser the agent drives: open pages, click, type and take screenshots.",
            )
        },
        Listing {
            tier: Tier::Unverified,
            source: "loose".into(),
            from: Some("lists.example.net".into()),
            ..connector(
                "docs-search",
                Runs::Url("https://docs.example.net/mcp".into()),
                ServerSpec {
                    run_by: RunBy::Community,
                    reaches: "the public documentation it indexes".into(),
                    ..ServerSpec::default()
                },
                "Searches the documentation of popular libraries.",
            )
        },
    ];
    let words = [
        (
            "metrics",
            "Charts of the project's metrics from Prometheus.",
        ),
        (
            "logs",
            "Tails and searches the logs of the running services.",
        ),
        ("traces", "Shows the traces of a request across services."),
        ("deploy", "Deploys the shown branch to the staging cluster."),
        (
            "tickets",
            "Links chats to the tickets of the issue tracker.",
        ),
        (
            "calendar",
            "Reads the calendar so agents plan around meetings.",
        ),
    ];
    for (index, (word, description)) in words.iter().enumerate() {
        all.push(Listing {
            version: format!("0.{}.{}", index % 4 + 1, index % 3),
            tier: [Tier::Official, Tier::Verified, Tier::Community][index % 3],
            source: ["official", "dusk-mirror", "friends"][index % 3].into(),
            category: ["devops", "productivity"][index % 2].into(),
            categories: filed(&[["devops", "productivity"][index % 2]]),
            author: ["duskcode", "ops-tools", "friends-example"][index % 3].into(),
            ..listing(word, description)
        });
    }
    for (index, listing) in all.iter_mut().enumerate() {
        listing.created = Some(format!(
            "2026-{:02}-{:02}T10:00:00Z",
            1 + index % 10,
            1 + index * 7 % 27
        ));
        listing.updated = Some(format!("2026-11-{:02}T10:00:00Z", 1 + index * 5 % 16));
        // Filed as the Workshop files them; the old topic stays among `categories`, and
        // one word this build does not know shows Other.
        let topic = std::mem::take(&mut listing.category);
        if listing.categories.is_empty() && !topic.is_empty() {
            listing.categories = vec![topic.clone()];
        }
        listing.category = match (listing.kind, topic.as_str()) {
            _ if index == 7 => "robotics",
            (Kind::Connector, _) => ["work", "cloud", "research"][index % 3],
            (Kind::Plugin, "devices") => "devices",
            (Kind::Plugin, "security") => "safety",
            (Kind::Plugin, "communication") => "automation",
            (Kind::Plugin, "productivity") if index % 2 == 0 => "interface",
            (Kind::Plugin, _) => ["providers", "automation", "coding"][index % 3],
            (_, "writing" | "data") => "work",
            (_, "devops") => "cloud",
            _ => ["coding", "design"][index % 2],
        }
        .into();
        if listing.installs.is_none() && index % 3 != 2 {
            listing.installs = Some((index as u64 * 137 + 11) % 900);
        }
        if listing.category == "interface" {
            listing.interface = Some(listing.name.clone());
        }
        if art(&listing.name).is_some() {
            listing.cover = Some(Cover {
                path: format!("covers/{}.webp", listing.name),
                sha256: format!("fake-{}", listing.name),
                size: 1,
            });
        }
    }
    all
}
