//! Skill pack listings, previews and sample contents.

use super::*;

pub(super) fn packs() -> Vec<SkillPack> {
    let skills = |names: &[&str], off: usize| {
        names
            .iter()
            .enumerate()
            .map(|(index, name)| PackSkill {
                name: (*name).into(),
                enabled: index != off,
            })
            .collect()
    };
    vec![
        SkillPack {
            name: "duskcode".into(),
            title: String::new(),
            description: String::new(),
            builtin: true,
            enabled: true,
            skills: skills(
                &[
                    "duskcode",
                    "skill-creator",
                    "skill-evolve",
                    "computer-use",
                    "token-thrift",
                ],
                usize::MAX,
            ),
            official: true,
        },
        SkillPack {
            name: "duskcode-engineering".into(),
            title: "Engineering".into(),
            description: "Skills for engineering work.".into(),
            builtin: false,
            enabled: true,
            skills: skills(
                &[
                    "duskcode-engineering/spike",
                    "duskcode-engineering/review",
                    "duskcode-engineering/refactor",
                ],
                1,
            ),
            official: true,
        },
        SkillPack {
            name: "team-notes".into(),
            title: String::new(),
            description: String::new(),
            builtin: false,
            enabled: false,
            skills: skills(&["team-notes/standup", "team-notes/retro"], usize::MAX),
            official: false,
        },
    ]
}

pub(super) fn webp(bytes: &'static [u8]) -> Arc<Image> {
    Arc::new(Image::from_bytes(
        gpui_kit::ImageFormat::Webp,
        bytes.to_vec(),
    ))
}

/// Single skills, as the Skills page's Workshop lists them: of each tier, one here.
pub(super) fn skill_listings() -> Vec<Listing> {
    let skill = |name: &str, author: &str, tier: Tier, description: &str| Listing {
        name: name.into(),
        version: "1.0.0".into(),
        description: description.into(),
        kind: Kind::Skill,
        source: match tier {
            Tier::Community => "friends".into(),
            _ => "official".into(),
        },
        tier,
        author: author.into(),
        license: "MIT".into(),
        categories: vec!["coding".into()],
        created: Some("2026-11-02T00:00:00Z".into()),
        updated: Some("2026-11-12T00:00:00Z".into()),
        ..Listing::default()
    };
    vec![
        Listing {
            installed: Some("1.0.0".into()),
            ..skill(
                "commit-messages",
                "duskcode",
                Tier::Official,
                "Write commit subjects as area: imperative summary, with a body that says why.",
            )
        },
        skill(
            "changelog",
            "duskcode",
            Tier::Official,
            "Keep a changelog of fragments, one per change, merged at release.",
        ),
        skill(
            "sql-review",
            "Data Tools Collective",
            Tier::Verified,
            "Read a migration for locks, missing indexes and irreversible steps.",
        ),
        skill(
            "short-docs",
            "someone",
            Tier::Community,
            "Explain a module in three short lines before the details.",
        ),
        Listing {
            source: "skill-hub".into(),
            from: Some("hub.example.com".into()),
            upstream: Some("github.com/someone/skills at 0123456".into()),
            ..skill(
                "pdf-forms",
                "Form Tools Co",
                Tier::Unverified,
                "Fill PDF forms from a list of fields.",
            )
        },
    ]
}

/// The files of a pack, the way the core lists them, with its first skill open.
pub(super) fn contents(source: &str, name: &str) -> Opened {
    let file = |path: &str, size: u64, text: bool| FileRef {
        path: path.into(),
        size,
        text,
    };
    Opened {
        source: source.into(),
        name: name.into(),
        files: Loaded::Ready(Contents {
            files: vec![
                file("LICENSE", 1071, true),
                file("bin/helper", 2_411_520, false),
                file("pack.yml", 214, true),
                file("review/SKILL.md", 3_890, true),
                file("review/references/checklist.md", 1_204, true),
                file("spike/SKILL.md", 2_317, true),
                file("spike/scripts/time.sh", 402, true),
            ],
            package_sha256: "4f1c9a07be2d5e3f6a8b9c0d1e2f3a4b5c6d7e8f9a0b1c2d3e4f5a6b7c8d9e0f"
                .into(),
            installed: false,
        }),
        chosen: Some("spike/SKILL.md".into()),
        preview: Loaded::Ready(FilePreview {
            text: "---\ndescription: Answer one question with the smallest experiment.\n---\n\n\
                   # Spike\n\nWrite down the question first. Then build the least code that answers \
                   it, and **throw it away** once you know.\n\n- Time-box it: an hour, not a day.\n\
                   - Keep notes of what you tried.\n- Report the answer, not the code.\n"
                .into(),
            truncated: false,
        }),
    }
}
