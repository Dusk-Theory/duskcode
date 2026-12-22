//! The judge's answer is untrusted model text: it is read when it is a JSON object
//! anywhere in the text, brought into range, and anything else lets the turn go on. A
//! stall candidate is given once per mark, waits longer after each judge, and stops
//! coming once the judge's calls are spent.

use dusk_protocol::thread::RepeatRung;
use serde_json::json;

use super::super::{Digest, Facts, Repeats, Stall, digest, judge_stop, verdict};
use crate::{config::Limits, providers::ToolCall, tools::ToolResult};

fn stall() -> Stall {
    Stall {
        count: 30,
        what: "30 steps in a row brought nothing new".into(),
    }
}

#[test]
fn a_verdict_is_read_from_json_anywhere_in_the_answer() {
    let found = verdict(
        "Sure.\n```json\n{\"stuck\": true, \"confidence\": 0.95, \"redirect\": \"Read the \
         error.\"}\n```",
    )
    .unwrap();
    assert!(found.stuck && found.sure_stuck());
    assert_eq!(found.redirect, "Read the error.");
    let unsure = verdict(r#"{"stuck": true, "confidence": 0.6, "redirect": "x"}"#).unwrap();
    assert!(!unsure.sure_stuck(), "only a confident judge ends a turn");
    let words = verdict(r#"{"stuck": "yes", "confidence": "0.91"}"#).unwrap();
    assert!(words.sure_stuck());
    assert_eq!(words.redirect, "");
}

#[test]
fn an_answer_that_cannot_be_read_is_no_verdict() {
    for text in [
        "",
        "STUCK",
        "{not json}",
        "} {",
        r#"{"confidence": 1.0}"#,
        r#"{"stuck": "maybe", "confidence": 1.0}"#,
        r#"{"stuck": 1, "confidence": 1.0}"#,
        "{\"stuck\": true, \"confidence\": 1.0",
    ] {
        assert_eq!(verdict(text), None, "{text:?}");
    }
}

#[test]
fn confidence_and_redirect_are_bounded() {
    let high = verdict(r#"{"stuck": true, "confidence": 7}"#).unwrap();
    assert_eq!(high.confidence, 1.0);
    let low = verdict(r#"{"stuck": true, "confidence": -3}"#).unwrap();
    assert_eq!(low.confidence, 0.0);
    let text = json!({ "stuck": false, "confidence": 0.2, "redirect":
        format!("line one\nline\u{202e}two\u{0007} {}", "x".repeat(5000)) })
    .to_string();
    let long = verdict(&text).unwrap();
    assert!(!long.redirect.contains('\n') && !long.redirect.contains('\u{202e}'));
    assert!(!long.redirect.contains('\u{0007}'));
    assert!(
        long.redirect.starts_with("line one linetwo "),
        "{}",
        long.redirect
    );
    assert!(long.redirect.chars().count() <= 310);
}

#[test]
fn the_digest_and_the_stop_say_what_was_tried() {
    let kept = Digest {
        calls: (0..12)
            .map(|i| format!("cargo test case_{i} -> failed, exit 101"))
            .collect(),
        error: Some("this error came back 4 times:\nerror: boom".into()),
    };
    let text = digest(&"fix the parser ".repeat(500), &stall(), &kept);
    assert!(
        text.starts_with("What the rule saw: 30 steps in a row"),
        "{text}"
    );
    assert!(text.contains("case_0 -> failed") && text.contains("case_11"));
    assert!(text.contains("error: boom"));
    assert!(text.len() < 4000, "the request is clipped: {}", text.len());
    let found = verdict(r#"{"stuck": true, "confidence": 0.97, "redirect": "Ask the user."}"#);
    let why = judge_stop(&stall(), &found.unwrap(), &kept);
    assert!(why.starts_with("the agent stopped: 30 steps"), "{why}");
    assert!(!why.contains("case_3 ") && why.contains("- cargo test case_4"));
    assert!(why.ends_with("suggested: Ask the user."), "{why}");
}

fn command(text: &str) -> ToolCall {
    ToolCall {
        id: "call".into(),
        name: "run_command".into(),
        arguments: json!({ "command": text }),
    }
}

/// Runs `text` as its own step with the same result each time; the notice's rung.
fn step(repeats: &mut Repeats, text: &str, limits: &Limits) -> Option<RepeatRung> {
    repeats.step("t");
    let result = ToolResult {
        content: "same".into(),
        is_error: false,
        exit_code: Some(0),
        artifacts: Vec::new(),
    };
    let facts = Facts {
        read_only: true,
        ..Facts::default()
    };
    let call = command(text);
    repeats
        .note("t", &call, &result, "same", &facts, limits)
        .map(|notice| notice.rung)
}

#[test]
fn a_cycle_asked_twice_to_replan_is_a_stall_and_judges_wait_longer() {
    let mut repeats = Repeats::default();
    let limits = Limits::default();
    let mut replans = 0;
    let mut stalls = Vec::new();
    for i in 0..40 {
        // A two-call cycle: status, diff, status, diff...
        let text = if i % 2 == 0 { "git status" } else { "git diff" };
        if step(&mut repeats, text, &limits) == Some(RepeatRung::CycleReplan) {
            replans += 1;
        }
        if let Some(stall) = repeats.take_stall("t", &limits) {
            stalls.push(replans);
            assert!(stall.what.contains("came round"), "{}", stall.what);
            repeats.judged("t");
        }
    }
    // The 2nd re-plan marks one; after a judge one mark passes, after the next two.
    assert_eq!(stalls, [2, 6, 12]);
    let digest = repeats.digest("t");
    assert_eq!(digest.calls.len(), super::super::judge::RECENT_CALLS);
    assert_eq!(digest.calls.last().unwrap(), "git diff -> ok");
    // The default three calls are spent.
    for i in 0..40 {
        let text = if i % 2 == 0 { "git status" } else { "git diff" };
        step(&mut repeats, text, &limits);
        assert_eq!(repeats.take_stall("t", &limits), None);
    }
}

/// One call of the step running, `read_only` or not, with the same result each time.
fn call(repeats: &mut Repeats, text: &str, read_only: bool) -> Option<RepeatRung> {
    let result = ToolResult {
        content: "same".into(),
        is_error: false,
        exit_code: Some(0),
        artifacts: Vec::new(),
    };
    let facts = Facts {
        read_only,
        ..Facts::default()
    };
    repeats
        .note(
            "t",
            &command(text),
            &result,
            "same",
            &facts,
            &Limits::default(),
        )
        .map(|notice| notice.rung)
}

#[test]
fn two_cycles_far_apart_that_each_replan_once_make_no_stall() {
    let mut repeats = Repeats::default();
    let limits = Limits::default();
    for round in 0..3 {
        let mut replanned = false;
        for i in 0..40 {
            let text = if i % 2 == 0 { "git status" } else { "git diff" };
            if step(&mut repeats, text, &limits) == Some(RepeatRung::CycleReplan) {
                replanned = true;
                break;
            }
        }
        assert!(replanned, "round {round}");
        assert_eq!(repeats.take_stall("t", &limits), None, "round {round}");
        // Other work in between: each call reads a new file.
        for i in 0..8 {
            repeats.step("t");
            call(&mut repeats, &format!("cat src/round_{round}_{i}.rs"), true);
        }
    }
}

#[test]
fn a_step_of_several_calls_in_the_cycle_counts_as_one_replan() {
    let mut repeats = Repeats::default();
    let limits = Limits::default();
    let texts = ["git status", "git diff"];
    let mut at = None;
    for i in 0..40 {
        repeats.step("t");
        if call(&mut repeats, texts[i % 2], false) == Some(RepeatRung::CycleReplan) {
            at = Some(i);
            break;
        }
    }
    let at = at.expect("a re-plan");
    // The same step calls again, still in the cycle: asked again, but the model has not
    // read the first re-plan yet, so no stall.
    let again = call(&mut repeats, texts[(at + 1) % 2], false);
    assert_eq!(again, Some(RepeatRung::CycleReplan));
    assert_eq!(repeats.take_stall("t", &limits), None);
    // The next step, still in the cycle, is the second re-plan.
    repeats.step("t");
    call(&mut repeats, texts[at % 2], false);
    assert!(repeats.take_stall("t", &limits).is_some());
}

#[test]
fn with_the_judge_off_no_stall_is_given() {
    let mut repeats = Repeats::default();
    let mut limits = Limits::default();
    limits.loop_judge = false;
    for i in 0..40 {
        let text = if i % 2 == 0 { "git status" } else { "git diff" };
        step(&mut repeats, text, &limits);
        assert_eq!(repeats.take_stall("t", &limits), None);
    }
    assert!(repeats.digest("t").calls.is_empty());
}

#[test]
fn unchanged_successful_reads_switch_to_synthesis_after_the_judge_budget() {
    let limits = Limits::default();
    let mut r = Repeats::default();
    for _ in 0..limits.loop_judge_calls {
        r.judged("t");
    }
    for i in 0..8 {
        step(&mut r, ["git status", "git diff"][i % 2], &limits);
        assert!(r.take_stop("t").is_none());
        assert_eq!(r.answer_only("t"), i == 7);
    }
    assert!(r.take_stop("t").is_none());
    r.step("next");
    assert!(!r.answer_only("next"));
    for _ in 0..limits.loop_judge_calls {
        r.judged("t");
    }
    for i in 0..24 {
        step(&mut r, "git status", &limits);
        if i % 5 == 4 {
            call(&mut r, "make", false);
        }
        assert!(r.take_stop("t").is_none());
        assert!(!r.answer_only("t"));
    }
}

#[test]
fn varied_calls_make_no_stall() {
    let mut repeats = Repeats::default();
    let limits = Limits::default();
    for i in 0..60 {
        let result = ToolResult {
            content: format!("file {i}"),
            is_error: false,
            exit_code: None,
            artifacts: Vec::new(),
        };
        repeats.step("t");
        let call = ToolCall {
            id: "c".into(),
            name: "read_file".into(),
            arguments: json!({ "path": format!("src/f{i}.rs") }),
        };
        let facts = Facts {
            read_only: true,
            ..Facts::default()
        };
        assert!(
            repeats
                .note("t", &call, &result, &result.content, &facts, &limits)
                .is_none()
        );
        assert_eq!(repeats.take_stall("t", &limits), None);
    }
}

#[test]
fn reordered_batches_count_once_and_a_steer_reopens_tools() {
    let mut r = Repeats::default();
    assert!(!r.observe_input("t", 1));
    for i in 0..12 {
        r.step("t");
        let mut calls = ["git status", "git diff", "pwd"];
        calls.rotate_left((i * i + i / 2) % 3);
        for text in calls {
            call(&mut r, text, true);
            assert!(!r.answer_only("t"));
        }
        assert_eq!(r.take_stop("t"), None);
        assert_eq!(r.observe_input("t", 1), i == 11);
    }
    assert!(r.take_stall("t", &Limits::default()).is_none());
    assert!(!r.observe_input("t", 2));
    step(&mut r, "pwd", &Limits::default());
    r.take_stop("t");
    assert!(!r.answer_only("t"));
}

#[test]
fn only_identical_refusals_count_and_cancellation_breaks_the_run() {
    let limits = Limits::default();
    let mut r = Repeats::default();
    for _ in 0..limits.loop_judge_calls {
        r.judged("t");
    }
    for i in 0..18 {
        r.step("t");
        let reason = match i {
            5 => None,
            11 => Some("another reason"),
            _ => Some("blocked"),
        };
        r.skipped(&command("pwd"), reason, &limits);
        assert!(r.take_stop("t").is_none());
        assert_eq!(r.answer_only("t"), i == 17);
    }
}
