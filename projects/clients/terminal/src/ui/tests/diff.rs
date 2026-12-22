//! Diff visibility and snapshots for each display width.

use super::*;

/// What a step changed stands under it as a diff at every size: the file and its counts,
/// the marks without any colour, and a fold line that counts what is not shown. A step
/// that failed changed nothing and shows no diff as applied.
#[test]
fn a_steps_changes_are_drawn_as_a_diff_at_every_size() {
    for (name, changes) in change_sets() {
        for (width, height) in [(30, 10), (50, 15), (100, 30)] {
            let mut app = edited(changes.clone(), false);
            // Scrolled to where the step is, on a screen too short to hold it all.
            let screen = text(&mut app, width, height.max(60));
            let word = match name {
                "new file" => "new file",
                "delete" => "deleted",
                "rename" => "new file",
                _ => "edit",
            };
            assert!(
                screen.contains(word),
                "{name} at {width}x{height}:\n{screen}"
            );
            match name {
                "modify" => {
                    assert!(
                        screen.contains("+4") && screen.contains("\u{2212}2"),
                        "{screen}"
                    );
                    assert!(screen.contains("+ ") && screen.contains("- "), "{screen}");
                }
                "add" => assert!(screen.contains("+ pub mod clock;"), "{screen}"),
                "remove" => assert!(screen.contains("- pub fn now()"), "{screen}"),
                "new file" => {
                    // As many lines as the thread's width folds to, and the rest counted.
                    let shown = screen.matches("+ line ").count();
                    assert!([6, 14, 30].contains(&shown), "{name} at {width}:\n{screen}");
                    let fold = format!("+{} more lines", 40 - shown);
                    assert!(
                        screen.contains(&fold),
                        "{name} at {width}: {fold}\n{screen}"
                    );
                }
                "delete" => assert!(screen.contains("\u{2212}3"), "{screen}"),
                "rename" => assert!(
                    screen.contains("deleted") && screen.contains("ock.rs"),
                    "{screen}"
                ),
                _ => assert!(screen.contains("no diff kept"), "{screen}"),
            }
            // The real size draws too, and holds the end of the thread.
            assert!(
                text(&mut app, width, height).contains("frozen"),
                "{name} {width}x{height}"
            );
        }
    }
    let mut failed = edited(Vec::new(), true);
    let screen = text(&mut failed, 100, 30);
    assert!(screen.contains('\u{2717}'), "{screen}");
    assert!(
        !screen.contains("edit ") && !screen.contains("+ "),
        "{screen}"
    );
}

/// The diff captures: `DUSK_SHOTS=dir cargo test -p dusk_terminal ui::tests`.
#[test]
pub(super) fn diff_shots() {
    let Some(dir) = std::env::var_os("DUSK_SHOTS") else {
        return;
    };
    let dir = std::path::PathBuf::from(dir);
    std::fs::create_dir_all(&dir).expect("shots folder");
    for (name, changes) in change_sets() {
        for (width, height) in [(30, 10), (50, 15), (100, 30), (140, 40)] {
            for open in [false, true] {
                let mut app = edited(changes.clone(), false);
                if open {
                    // The step unfolded, as Enter on it does.
                    for index in 0..app.transcript.entries.len() {
                        if app.transcript.is_foldable(index) {
                            app.transcript.toggle(index);
                        }
                    }
                }
                // Tall enough to see the whole block, and the real size beside it.
                let state = if open { "-open" } else { "" };
                let file = format!(
                    "diff-{}{state}-{width}x{height}.txt",
                    name.replace(' ', "-")
                );
                let whole = drawn(&mut app, width, 48).join("\n");
                let real = drawn(&mut app, width, height).join("\n");
                let rule = "-".repeat(width as usize);
                let shot = format!(
                    "as scrolled through:\n{rule}\n{whole}\n{rule}\n\nat {width}x{height}:\n{rule}\n{real}\n{rule}\n"
                );
                std::fs::write(dir.join(file), shot).expect("shot");
            }
        }
    }
}
