//! The result that the browser test of the report tables draws is what the engine gives for its request (invented values).
use mzlab_feat::flow_reports::{run, with_payloads};

fn same(request: &[u8], result: &str) {
    let fresh = with_payloads(&run(request).unwrap()).unwrap();
    assert_eq!(fresh.trim_end(), result.trim_end());
}

#[test]
fn the_fixtures_of_the_page_are_the_answers_of_the_engine() {
    same(
        include_bytes!("../../../tests/data/flow_reports/request.json"),
        include_str!("../../../tests/data/flow_reports/result.json"),
    );
    same(
        include_bytes!("../../../tests/data/flow_reports/studies_request.json"),
        include_str!("../../../tests/data/flow_reports/studies_result.json"),
    );
    same(
        include_bytes!("../../../tests/data/flow_reports/joined_request.json"),
        include_str!("../../../tests/data/flow_reports/joined_result.json"),
    );
    same(
        include_bytes!("../../../tests/data/flow_reports/counts_request.json"),
        include_str!("../../../tests/data/flow_reports/counts_result.json"),
    );
}
