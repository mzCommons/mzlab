//! The route `feat/interp/fukui_sites` gives the bytes of `tests/dati/fukui_sites.json`, which `mzlab-cli mol fukui-sites`
//! (crates/mzlab-cli/src/mol_fukui_sites_cmd_tests.rs) and the interp `.wasm` (tests/test_fukui_sites_wasm.py) give too.

use mzlab_desktop::rpc::Answer;
use mzlab_desktop::State;
use serde_json::json;

fn read(rel: &str) -> String {
    std::fs::read_to_string(format!("{}/../../{rel}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

fn ask(sites: &str, reatt: &str, csv: bool) -> String {
    match State::new().rpc(
        "feat/interp/fukui_sites",
        &json!({"sites": sites, "reactivity": reatt, "csv": csv}),
        &[],
    ) {
        Ok(Answer::Text(t)) => t,
        Ok(Answer::Bytes(_)) => panic!("bytes"),
        Err(e) => panic!("{}", e.key),
    }
}

#[test]
fn the_route_gives_the_bytes_of_the_fixture() {
    let fx: serde_json::Value =
        serde_json::from_str(include_str!("../../../tests/dati/fukui_sites.json")).unwrap();
    let sites = read(fx["sites"].as_str().unwrap());
    let reatt = read(fx["reactivity"].as_str().unwrap());
    assert_eq!(ask(&sites, &reatt, false), fx["json"].as_str().unwrap());
    assert_eq!(ask(&sites, &reatt, true), fx["table"].as_str().unwrap());
}
