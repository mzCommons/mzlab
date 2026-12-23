//! The reviewed MS2 action of the follow-up report as an inclusion list (invented values), from the request to the CSV.
use mzlab_core::json::parse;
use mzlab_feat::flow_reports::{inclusion, run, with_payloads};
use mzlab_feat::inclusion_row::INCLUSION_HEADER;

const REQUEST: &str = include_str!("../../../tests/data/flow_reports/follow_request.json");
const RESULT: &str = include_str!("../../../tests/data/flow_reports/follow_result.json");
const LIST: &str = include_str!("../../../tests/data/flow_reports/follow_msms.csv");

fn answer(request: &str) -> String {
    with_payloads(&run(request.as_bytes()).unwrap()).unwrap()
}

fn key_of(report: &str, id: &str) -> String {
    inclusion(report, id).unwrap_err().key.to_string()
}

#[test]
fn the_fixtures_of_the_page_are_the_answers_of_the_engine() {
    let fresh = answer(REQUEST);
    assert_eq!(fresh.trim_end(), RESULT.trim_end());
    assert_eq!(inclusion(&fresh, "msms").unwrap(), LIST.trim_end());
}

#[test]
fn a_list_has_the_targets_of_one_action_with_their_questions() {
    // two signals that are not products of a parent: sorted by window, then m/z
    let csv = inclusion(RESULT, "msms").unwrap();
    let lines: Vec<_> = csv.lines().collect();
    assert_eq!(
        lines,
        [
            INCLUSION_HEADER,
            r#"200.05,1,2.6,3.6,"follow-up msms: Signal A (spectrum)""#,
            r#"400.1,2,2.6,3.6,"follow-up msms: Signal B (spectrum)""#,
        ]
    );
    // the page holds the payload of the report alone: same bytes
    let doc = parse(RESULT.as_bytes()).unwrap();
    let payload = doc.get("nodes").unwrap().arr()[0].get("payload").unwrap();
    assert_eq!(
        inclusion(&mzlab_core::jsonb::write(payload), "msms").unwrap(),
        csv
    );
}

#[test]
fn only_a_recommended_ms2_action_has_a_list() {
    assert_eq!(key_of(RESULT, "solvent"), "err.flow.followUp.ms2");
    // rejected by the plan (another mode; no new question) or unknown
    for id in ["swath", "again", "nothing", ""] {
        assert_eq!(key_of(RESULT, id), "err.flow.followUp.action", "{id}");
    }
    // a readiness answer without the engine, and a report that is not the follow-up
    let ready = run(REQUEST.as_bytes()).unwrap();
    assert_eq!(key_of(&ready, "msms"), "err.flow.followUp.missing");
    assert_eq!(key_of("{}", "msms"), "err.flow.followUp.missing");
    assert!(inclusion("not json", "msms").is_err());
}

#[test]
fn a_wrong_charge_rejects_the_action() {
    for charge in ["0", "-1", "1.5", "\"2\"", "null"] {
        let bad = REQUEST.replace("\"charge\": 2", &format!("\"charge\": {charge}"));
        assert_ne!(bad, REQUEST);
        assert_eq!(
            key_of(&answer(&bad), "msms"),
            "err.flow.followUp.action",
            "{charge}"
        );
    }
}

#[test]
fn a_quote_in_a_name_stays_inside_the_note() {
    let named = REQUEST.replace("Signal A", "5\\\"-phosphate, sodium");
    let csv = inclusion(&answer(&named), "msms").unwrap();
    assert!(
        csv.contains(r#","follow-up msms: 5""-phosphate, sodium (spectrum)""#),
        "{csv}"
    );
}
