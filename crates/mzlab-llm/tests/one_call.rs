//! One call of the `structures` role outside a conversation: the request for the synthetic structure task of `tests/dati/structure_proposal.json`
//! (the bytes the page sends, replayed STRICT by `tests_e2e/e2e_struct_ai.py` from `tests/data/structures.jsonl`), its forced answer shape, the log
//! and the recording. `MZLAB_UPDATE_LLM=1 cargo test -p mzlab-llm --test one_call` rewrites the recording.

mod common;
use common::*;

use mzlab_core::json::{parse, Out, Value};
use mzlab_llm::assist::with_prompts;
use mzlab_llm::event::{Event, StopReason, Usage};
use mzlab_llm::fake::record_line;
use mzlab_llm::one_call::OneCall;
use mzlab_llm::tools::value;

const ROLES: &str = include_str!("../data/assist/assist-roles-1.json");
const PROMPT: &str = include_str!("../data/assist/09_structures.md");
const FIXTURE: &str = include_str!("../../../tests/dati/structure_proposal.json");

fn json(v: &Value) -> String {
    let mut o = Out::default();
    value(&mut o, v);
    o.0
}

/// `{"structure-task/1": task}`, the data block the page sends, and the model's answer of the fixture as text.
fn task_and_answer() -> (Value, String) {
    let f = parse(FIXTURE.as_bytes()).unwrap();
    // the fixture holds the task as the text the engine wrote
    let task = f.get("task").and_then(Value::str).unwrap();
    let input = parse(format!("{{\"structure-task/1\":{task}}}").as_bytes()).unwrap();
    (
        input,
        json(f.get("answer_request").unwrap().get("answer").unwrap()),
    )
}

fn call() -> OneCall {
    let prompts = with_prompts(&[("09_structures.md", PROMPT)]);
    OneCall::new(provider("anthropic"), ROLES, &prompts, "structures").unwrap()
}

fn events(answer: &str) -> Vec<Event> {
    vec![
        Event::TextDelta(answer.to_string()),
        Event::Usage(Usage {
            input: 900,
            output: 160,
            ..Usage::default()
        }),
        Event::Stop(StopReason::End),
    ]
}

#[test]
fn the_request_forces_the_structure_shape_and_carries_only_the_task() {
    let (input, answer) = task_and_answer();
    let mut c = call();
    let req = c.request(&input).unwrap();
    let body = parse(req.body.as_bytes()).unwrap();
    assert_eq!(
        body.get("model").and_then(Value::str),
        Some("claude-sonnet-5-6")
    );
    let fmt = json(body.get("output_config").unwrap());
    assert!(
        fmt.contains("\"proposals\"") && !fmt.contains("level"),
        "{fmt}"
    );
    // the data block is the task as the user read it; the system text is the role's prompt
    assert!(req.body.contains("Feature 7: m/z 95.0491"));
    assert!(req.body.contains("You propose candidate structures"));
    assert!(!req
        .headers
        .iter()
        .any(|(k, _)| k.eq_ignore_ascii_case("x-api-key")));
    // the recording the page replays STRICT: the same request bytes give this line
    expect_file(
        "structures.jsonl",
        &(record_line(0, &req, &events(&answer)) + "\n"),
    );
}

#[test]
fn the_recording_answers_the_request_and_every_event_enters_the_log() {
    let (input, answer) = task_and_answer();
    let mut c = call();
    c.load(&read("structures.jsonl"), true).unwrap();
    assert!(c.replaying());
    c.request(&input).unwrap();
    let got = c.replayed().unwrap();
    assert_eq!(got, events(&answer));
    for e in &got {
        c.event(e).unwrap();
    }
    let log: Vec<&str> = c.log().lines().collect();
    assert_eq!(log.len(), 4);
    assert!(
        log[0].contains("\"ev\":\"sub\"")
            && log[0].contains("\"role\":\"structures\"")
            && log[0].contains("request_sha256")
    );
    assert!(log.iter().all(|l| l.contains("\"schema\":\"llmlog/1\"")));
    // a second click is a second request: the recording has no turn left for it
    c.request(&input).unwrap();
    assert_eq!(c.replayed().unwrap_err().key, "err.llm.replay.exhausted");
}

#[test]
fn a_changed_card_is_refused_by_a_strict_recording_and_an_unknown_role_is_an_error() {
    let (input, _) = task_and_answer();
    let mut c = call();
    c.load(&read("structures.jsonl"), true).unwrap();
    let other = parse(json(&input).replace("95.0491", "95.0492").as_bytes()).unwrap();
    c.request(&other).unwrap();
    assert_eq!(c.replayed().unwrap_err().key, "err.llm.replay.mismatch");
    let prompts = with_prompts(&[("09_structures.md", PROMPT)]);
    let e = OneCall::new(provider("anthropic"), ROLES, &prompts, "nobody")
        .err()
        .unwrap();
    assert_eq!(e.key, "err.llm.assist.call");
}
