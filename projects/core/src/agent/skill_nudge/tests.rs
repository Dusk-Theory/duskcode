use serde_json::json;

use super::*;
use crate::providers::ToolCall;
use crate::state::{Message, MessageRole};

fn message(sequence: u64, role: MessageRole, content: &str, loads: &[&str]) -> Message {
    Message {
        message_id: format!("m{sequence}"),
        thread_id: "t".into(),
        sequence,
        role,
        content: content.into(),
        reasoning: None,
        tool_calls: loads
            .iter()
            .map(|name| ToolCall {
                id: format!("c{sequence}{name}"),
                name: "load_skill".into(),
                arguments: json!({ "name": name }),
            })
            .collect(),
        tool_call_id: None,
        artifacts: Vec::new(),
        from_thread_id: None,
        from_job_id: None,
        content_tokens: 0,
        tool_calls_tokens: 0,
        reasoning_tokens: 0,
        created_at: 0,
    }
}

#[test]
fn corrections_and_rules_are_read() {
    for text in [
        "No, use pnpm here",
        "nope",
        "That's wrong: the tag goes first",
        "you forgot to run the linter",
        "Нет, не так",
        "неправильно, надо было через rebase",
    ] {
        assert_eq!(correction(text), Some(Signal::Corrected), "{text}");
    }
    for text in [
        "Remember to sign the tag",
        "from now on run cargo fmt first",
        "Запомни: всегда через --ff-only",
        "в следующий раз сначала тесты",
    ] {
        assert_eq!(correction(text), Some(Signal::Remember), "{text}");
    }
}

#[test]
fn plain_requests_are_not_corrections() {
    for text in [
        "Now add a test for the parser",
        "Nothing else, thanks",
        "Notes: the release is on Friday",
        "> обнови скилл [skill: mine]",
        "Example: `remember to sign`",
        "Example:\n```text\nupdate this skill\n```",
        "Сделай релиз",
        "",
    ] {
        assert_eq!(correction(text), None, "{text}");
    }
    // A correction deep in a pasted log does not count.
    let pasted = format!("Look at this log:\n{}\nthat's wrong", "x".repeat(800));
    assert_eq!(correction(&pasted), None);
}

#[test]
fn recent_skills_are_those_of_the_work_just_answered() {
    let messages = vec![
        message(1, MessageRole::User, "first", &[]),
        message(2, MessageRole::Assistant, "", &["old"]),
        message(3, MessageRole::Assistant, "done", &[]),
        message(4, MessageRole::User, "release it", &[]),
        message(5, MessageRole::Assistant, "", &["git-release", "notes"]),
        message(6, MessageRole::Assistant, "", &["git-release"]),
        message(7, MessageRole::Assistant, "released", &[]),
        message(8, MessageRole::User, "no, sign the tag", &[]),
    ];
    assert_eq!(recent_skills(&messages, 8), ["git-release", "notes"]);
    // Named outright, an older skill counts too; a short or unnamed one does not.
    assert_eq!(named_skills(&messages, "the OLD skill is stale"), ["old"]);
    assert!(named_skills(&messages, "no").is_empty());
}

#[test]
fn one_note_per_skill_per_chat() {
    let mut nudges = Nudges::default();
    assert!(nudges.raise("t1", "mine", Signal::Corrected, Editable::Own));
    let note = nudges.note("t1").unwrap();
    assert!(
        note.contains("skill mine") && note.contains(EVOLVE),
        "{note}"
    );
    assert!(note.contains("Not now"), "{note}");
    // One at a time in a turn, and never twice for a skill.
    assert!(!nudges.raise("t1", "other", Signal::Corrected, Editable::Own));
    nudges.begin("t2", vec!["mine".into()]);
    assert_eq!(nudges.note("t2"), None);
    assert!(!nudges.raise("t2", "mine", Signal::Remember, Editable::Own));
    assert!(nudges.raise("t2", "other", Signal::RepeatedError(3), Editable::Own));
    assert_eq!(nudges.due_skill("t2"), Some("other"));
    // Taken up: nothing more is said in the turn.
    nudges.settle();
    assert_eq!(nudges.note("t2"), None);
    // A skill the chat changed already, and the editing skills, never get one.
    nudges.mark_given("changed");
    assert!(!nudges.may_raise("changed"));
    assert!(!nudges.may_raise(EVOLVE) && !nudges.may_raise("skill-creator"));
}

#[test]
fn a_replaced_skill_is_never_edited() {
    let mut nudges = Nudges::default();
    nudges.raise("t", "duskcode", Signal::Corrected, Editable::Replaced);
    let note = nudges.note("t").unwrap();
    assert!(note.contains("do not edit it"), "{note}");
    assert!(!note.contains(EVOLVE), "{note}");
    nudges.review_loaded("t");
    assert_eq!(nudges.note("t"), Some(note));
}

#[test]
fn skills_in_use_are_newest_first() {
    let mut nudges = Nudges::default();
    nudges.begin("t", vec!["a".into(), "b".into()]);
    nudges.use_skill("b");
    assert_eq!(nudges.in_use(), ["b", "a"]);
}

#[test]
fn first_load_can_hear_a_named_correction_only_in_this_turn() {
    let mut nudges = Nudges::default();
    let text = "Обнови скилл [skill: pack/build]";
    nudges.remember_cue(correction(text).unwrap(), text);
    assert_eq!(nudges.take_cue("build"), None);
    assert_eq!(nudges.take_cue("pack/build"), Some(Signal::Remember));
    assert_eq!(nudges.take_cue("pack/build"), None);
    nudges.remember_cue(Signal::Corrected, text);
    nudges.begin("new", vec![]);
    assert_eq!(nudges.take_cue("pack/build"), None);
}

#[test]
fn verified_workflows_and_recovered_checks_offer_one_review() {
    let mut n = Nudges::default();
    n.begin("a", vec![]);
    n.checked("a", "cargo test", false, || true);
    n.checked("a", "rg foo", true, || true);
    assert!(n.note("a").is_none());
    n.checked("a", "cargo test", true, || true);
    assert!(n.note("a").unwrap().contains("previously failing"));
    n.settle();
    n.checked("a", "pytest", true, || true);
    assert!(n.note("a").is_none());
    n.begin("b", vec![]);
    for cmd in ["ls", "cat x", "pytest || true"] {
        n.checked("b", cmd, true, || true);
    }
    assert!(n.note("b").is_none());
    n.checked("b", "pytest", true, || true);
    assert!(n.note("b").unwrap().contains("multi-step"));
}

#[test]
fn check_switch_only_after_real_evidence() {
    let mut n = Nudges::default();
    n.begin("c", vec![]);
    for cmd in [
        "ls",
        "rg sample",
        "cargo test --no-run",
        "pytest --collect-only",
    ] {
        n.checked("c", cmd, true, || panic!("unnecessary lookup"));
    }
    n.checked("c", "npm run build", true, || false);
    assert!(n.note("c").is_none());
    n.checked("c", "cargo +stable test", true, || true);
    assert!(n.note("c").is_some());
}

#[test]
fn editor_read_and_unrelated_edits_do_not_lose_the_target() {
    let mut n = Nudges::default();
    n.begin("t", vec![]);
    assert!(n.raise("t", "release", Signal::Corrected, Editable::Own));
    n.review_loaded("t");
    n.changed("unrelated", true);
    let note = n.note("t").unwrap();
    assert!(note.contains("release") && !note.contains("load skill-evolve"));
    n.changed("release", true);
    assert!(n.note("t").unwrap().contains("Reload"));
    assert!(n.note("t").is_none());
}

#[test]
fn fresh_named_feedback_reopens_review_without_repeating_automatically() {
    let mut n = Nudges::default();
    let messages = [message(
        1,
        MessageRole::Assistant,
        "",
        &["git", "git-release"],
    )];
    let named = named_skills(&messages, "обнови скилл /git-release");
    assert_eq!(named, ["git-release"]);
    n.mark_given("git-release");
    n.begin("t", vec![]);
    n.request_review(&named);
    n.mark_given("git-release");
    assert!(n.raise("t", "git-release", Signal::Remember, Editable::Own));
    n.changed("git-release", false);
    assert!(n.note("t").is_none());
    n.begin("next", vec![]);
    assert!(!n.may_raise("git-release"));
}

#[test]
fn recovered_technique_keeps_creation_available_and_checks_the_save_once() {
    let mut n = Nudges::default();
    n.begin("t", vec![]);
    n.checked("t", "pytest", false, || true);
    n.checked("t", "pytest", true, || true);
    n.review_loaded("t");
    assert!(n.note("t").unwrap().contains("create"));
    n.changed("new-skill", true);
    assert!(n.note("t").unwrap().contains("load_skill"));
    assert!(n.note("t").is_none());
}
