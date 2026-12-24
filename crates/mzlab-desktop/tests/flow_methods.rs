//! `flow/methods` of the app gives the bytes of the engine: the workbook of `flow report --sheet` and the JSON of `flow report --tables`.
use mzlab_core::zip::pack;
use mzlab_desktop::State;
use mzlab_feat::methods::sheets::{methods_tables, methods_workbook};

const RUN: &str = r#"{"schema":"run-report/2","engine":{"name":"mzLab","version":"0.0.0"},"inputs":[{"name":"a.mzML","sha256":"11","type":"mzml"}],
 "steps":[{"instance":"det","step":"features.detect@2","status":"ok","params":[{"name":"snr","value":4,"state":"fixed"}]}]}"#;
const SAMPLES: &str =
    r#"{"schema":"samples/1","samples":[{"file":"a.mzML","sha256":"11","kind":"sample"}]}"#;

#[test]
fn the_app_gives_the_sheets_of_the_engine() {
    let state = State::new();
    let get = |op: &str, files: &[(&str, &[u8])]| {
        let q = format!("op={op}");
        mzlab_desktop::protocol::handle_body(&state, "flow/methods", &q, &pack(files))
    };
    let registry = mzlab_core::step::json::registry_json(&mzlab_cli::flow::steps());
    let (run, registry) = (RUN.as_bytes(), Some(registry.as_bytes()));
    for samples in [None, Some(SAMPLES.as_bytes())] {
        let mut files = vec![("report.json", run)];
        files.extend(samples.map(|s| ("samples.json", s)));
        let sheet = get("sheet", &files);
        assert_eq!(sheet.status, 200);
        assert_eq!(
            sheet.body,
            methods_workbook(run, samples, registry).unwrap()
        );
        let tables = methods_tables(run, samples, registry).unwrap();
        assert_eq!(get("tables", &files).body, tables.into_bytes());
    }
    assert_ne!(get("sheet", &[]).status, 200);
}
