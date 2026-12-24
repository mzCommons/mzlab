//! `flow/methods` of the app gives the bytes of the engine: the workbook of `flow report --sheet` and the JSON of `flow report --tables`.
use mzlab_core::zip::pack;
use mzlab_desktop::State;
use mzlab_feat::methods::sheets::{methods_tables, methods_workbook};

const RUN: &str = r#"{"schema":"run-report/2","engine":{"name":"mzLab","version":"0.0.0"},"inputs":[{"name":"a.mzML","sha256":"11","type":"mzml"}],
 "steps":[{"instance":"det","step":"features.detect@2","status":"ok","params":[{"name":"snr","value":4,"state":"fixed"}]}]}"#;
const SAMPLES: &str =
    r#"{"schema":"samples/1","samples":[{"file":"a.mzML","sha256":"11","kind":"sample"}]}"#;
/// One product of a run: it adds the sheets of the products and of their areas in time.
const PRODUCTS: &str = r#"{"schema":"tptab/1","parent":1,"times":[0,10],"controls":{"t0":1,"blank":0},
 "rows":[{"row":0,"id":3,"mz":200.1,"rt":4.0,"status":0,"kinship":3,"via":1,"notes":0,"n_det":2,"max_area":500,"max_height":60,
          "tmax":10,"tmax_over_half_life":null,"in_t0":false,"in_blank":false,"t0_ratio":0,"blank_ratio":0,
          "change":{"delta":"+O","neutral_formula":"C9H13NO3","ion_formula":"C9H14NO3","ppm":0.3,"source":"rule"},
          "series":[0,500],"fit_candidates":[]}]}"#;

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
        for products in [None, Some(PRODUCTS.as_bytes())] {
            let mut files = vec![("report.json", run)];
            files.extend(samples.map(|s| ("samples.json", s)));
            files.extend(products.map(|p| ("products.json", p)));
            let sheet = get("sheet", &files);
            assert_eq!(sheet.status, 200);
            assert_eq!(
                sheet.body,
                methods_workbook(run, samples, registry, products).unwrap()
            );
            let tables = methods_tables(run, samples, registry, products).unwrap();
            assert_eq!(get("tables", &files).body, tables.clone().into_bytes());
            // the two sheets of the results are there only when the page sends the products of the run
            assert_eq!(tables.contains("Kinetics (areas)"), products.is_some());
        }
    }
    assert_ne!(get("sheet", &[]).status, 200);
}
