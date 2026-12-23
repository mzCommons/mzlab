//! The result that the browser test of the report tables draws is what the engine gives for its request (invented values).
use mzlab_feat::flow_reports::{run, with_payloads};

#[test]
fn the_fixture_of_the_page_is_the_answer_of_the_engine() {
    let request = include_bytes!("../../../tests/data/flow_reports/request.json");
    let result = include_str!("../../../tests/data/flow_reports/result.json");
    let fresh = with_payloads(&run(request).unwrap()).unwrap();
    assert_eq!(fresh.trim_end(), result.trim_end());
}
