//! «Hide file names» at every door of the machine: the message, the context, the state of the router, a reading, the result of a tool that worked and of one
//! that failed. No request may hold the invented word; the page gets the real names back in the calls that carry a plan.
use crate::agent::Agent;

const NAMES: &str = r#"{"files":["Quillfeather-7.mzML"],"inputs":["Quillfeather-7.mzML","quillfeather list.csv"],"samples":["Quillfeather patient"],"params":[{"ref":"quillfeather*"}]}"#;

fn read(rel: &str) -> String {
    std::fs::read_to_string(format!("{}/../../{rel}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

fn agent(level: &str) -> Agent {
    let mut a = Agent::new(
        &read("docs/schemi/tools-1.json"),
        "anthropic",
        "claude-sonnet-5-5",
        level,
        true,
    )
    .unwrap();
    a.set_names(NAMES).unwrap();
    a
}

/// The model calls `tool`; the lines the page gets.
fn calls(a: &mut Agent, tool: &str, args: &str) -> String {
    let mut j = mzlab_core::json::Out::default();
    j.raw("{\"ev\":\"tool_call_delta\",\"json\":")
        .str(args)
        .raw("}");
    let start = format!("{{\"ev\":\"tool_call_start\",\"id\":\"c1\",\"name\":\"{tool}\"}}");
    for e in [
        start.as_str(),
        &j.0,
        "{\"ev\":\"tool_call_end\",\"id\":\"c1\"}",
    ] {
        a.event(e).unwrap();
    }
    a.event("{\"ev\":\"stop\",\"reason\":\"tool\"}").unwrap()
}

#[test]
fn no_name_enters_a_request_at_any_door() {
    let mut a = agent("L1");
    let roles = read("crates/mzlab-llm/data/assist/assist-roles-1.json");
    let prompts: Vec<String> = mzlab_llm::assist::roles(&roles)
        .unwrap()
        .iter()
        .map(|r| format!("[\"{}\",\"Prompt.\"]", r.prompt_file))
        .collect();
    a.enable_assist(&roles, &format!("[{}]", prompts.join(",")), "")
        .unwrap();
    a.set_assist_state(r#"{"plan":"Quillfeather-7 only"}"#)
        .unwrap();
    a.reading(
        "metadati",
        r#"{"summary":"Quillfeather patient is positive"}"#,
    )
    .unwrap();
    let context =
        r#"{"schema":"context/1","plan":{"instances":[{"params":{"ref":"quillfeather*"}}]}}"#;
    let mut out = a.user("Is this one a blank?", context).unwrap();
    assert!(
        out.contains("Is this one a blank?") && out.contains("f1_stem only"),
        "{out}"
    );
    out += &a.sub_result("router", false, "err.llm.network");
    let plan = r#"{"plan":{"inputs":[{"name":"f1"},{"name":"in1"}],"steps":[{"id":"a","in":{"files":"file:f1"},"params":{"ref":"pattern1","blank":"f1_stem"}}]}}"#;
    let ask = calls(&mut a, "flow_check", plan);
    assert!(ask.contains(r#"{"inputs":[{"name":"Quillfeather-7.mzML"},{"name":"quillfeather list.csv"}],"steps":[{"id":"a","in":{"files":"file:Quillfeather-7.mzML"},"params":{"ref":"quillfeather*","blank":"Quillfeather-7"}}]}"#), "{ask}");
    out += &a.result("c1", true, r#"{"problems":[{"error_key":"err.flow.port.missing","params":{"file":"Quillfeather-7.mzML"}}]}"#).unwrap();
    calls(&mut a, "flow_status", "{}");
    out += &a.result("c1", false, r#"{"error_key":"err.flow.run","params":{"file":"D:\\Work\\Quillfeather\\Quillfeather-7.mzML"}}"#).unwrap();
    let sent: Vec<&str> = out
        .lines()
        .filter(|l| l.starts_with("{\"o\":\"send\"") || l.starts_with("{\"o\":\"sub\""))
        .collect();
    assert_eq!(sent.len(), 4, "{out}");
    for s in sent {
        assert!(!s.to_lowercase().contains("quillfeather"), "{s}");
    }
    assert!(!a.conversation().to_lowercase().contains("quillfeather"));
    assert_eq!(
        a.hide(r#"{"inspection/1":{"name":"Quillfeather-7.mzML"}}"#)
            .unwrap(),
        r#"{"inspection/1":{"name":"f1"}}"#
    );
}

#[test]
fn a_question_to_the_user_has_the_real_names_and_without_names_nothing_changes() {
    let mut a = agent("L1");
    a.user("go", "").unwrap();
    let ask = calls(
        &mut a,
        "flow_set_param",
        r#"{"instance":"s1","step":"table.compare@1","name":"ref","value":"f1_stem"}"#,
    );
    assert!(
        ask.contains("\"o\":\"ask\"") && ask.contains(r#"\"value\":\"Quillfeather-7\""#),
        "{ask}"
    );
    let mut b = Agent::new(
        &read("docs/schemi/tools-1.json"),
        "anthropic",
        "claude-sonnet-5-5",
        "L1",
        true,
    )
    .unwrap();
    assert!(b
        .user("open Quillfeather-7.mzML and f1", "")
        .unwrap()
        .contains("open Quillfeather-7.mzML and f1"));
    assert_eq!(b.hide(r#"{"a":"/x/y"}"#).unwrap(), r#"{"a":"/x/y"}"#);
}

/// The option goes on in the middle of a conversation: what the page said before is rewritten in every later request; what the user wrote stays.
#[test]
fn names_said_before_the_option_leave_the_conversation() {
    let mut a = Agent::new(
        &read("docs/schemi/tools-1.json"),
        "anthropic",
        "claude-sonnet-5-5",
        "L1",
        true,
    )
    .unwrap();
    let context =
        r#"{"schema":"context/1","plan":{"instances":[{"params":{"ref":"quillfeather*"}}]}}"#;
    a.user("Is Quillfeather-7 fine?", context).unwrap();
    a.event("{\"ev\":\"text_delta\",\"text\":\"I look at Quillfeather patient.\"}")
        .unwrap();
    calls(
        &mut a,
        "flow_check",
        r#"{"plan":{"inputs":[{"name":"Quillfeather-7.mzML"}]}}"#,
    );
    let before = a
        .result("c1", true, r#"{"file":"Quillfeather-7.mzML"}"#)
        .unwrap();
    assert!(before.contains("Quillfeather patient"), "{before}");
    a.set_names(NAMES).unwrap();
    let now = a.conversation();
    assert_eq!(
        now.to_lowercase().matches("quillfeather").count(),
        1,
        "{now}"
    );
    assert!(
        now.contains("Is Quillfeather-7 fine?")
            && now.contains("I look at sample1.")
            && now.contains("pattern1"),
        "{now}"
    );
    // off again: nothing new is hidden, and an alias in a call is still understood
    a.set_names("null").unwrap();
    assert_eq!(
        a.hide(r#"{"a":"Quillfeather-7.mzML"}"#).unwrap(),
        r#"{"a":"Quillfeather-7.mzML"}"#
    );
    assert!(calls(
        &mut a,
        "flow_check",
        r#"{"plan":{"inputs":[{"name":"f1"}]}}"#
    )
    .contains(r#""args":{"plan":{"inputs":[{"name":"Quillfeather-7.mzML"}]}}"#));
}
