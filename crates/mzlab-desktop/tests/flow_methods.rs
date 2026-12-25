//! `flow/methods` of the app gives the bytes of the engine: the workbook of `flow report --sheet` and the JSON of `flow report --tables`.
use mzlab_core::samples::{propose, to_json};
use mzlab_core::zip::pack;
use mzlab_desktop::State;
use mzlab_feat::methods::sheets::{methods_tables, methods_workbook};
use mzlab_feat::recipe::Recipe;
use mzlab_feat::store::{write_table, Origin, Slice};
use mzlab_feat::table::{Aligned, CELL_ABSENT, CELL_DETECTED};
use mzlab_feat::tp::{TpBlock, ST_PARENT, ST_TP};
use mzlab_ops::run::table::core::tp_table_json;

const RUN: &str = r#"{"schema":"run-report/2","engine":{"name":"mzLab","version":"0.0.0"},"inputs":[{"name":"a.mzML","sha256":"11","type":"mzml"}],
 "steps":[{"instance":"det","step":"features.detect@2","status":"ok","params":[{"name":"snr","value":4,"state":"fixed"}]}]}"#;
const SAMPLES: &str =
    r#"{"schema":"samples/1","samples":[{"file":"a.mzML","sha256":"11","kind":"sample"}]}"#;
/// The table a `tp.link` left, on invented values: the parent and one product in a t0 and in two series of two times.
fn linked() -> (Vec<u8>, String) {
    let names = ["t0", "Fe_10min", "Fe_30min", "Cu_10min", "Cu_30min"].map(|n| format!("{n}.mzML"));
    let rows = [
        (301.2, 5.0, [9e6, 7e6, 3e6, 8e6, 6e6]),
        (317.2, 4.0, [0.0, 2e5, 6e5, 1e5, 3e5]),
    ];
    let mut a = Aligned::with_capacity(names.len(), rows.len());
    for (mz, rt, areas) in rows {
        a.mz.push(mz);
        a.rt.push(rt);
        for v in areas {
            a.area.push(v);
            a.height.push((v / 10.0) as f32);
            a.apex_rt.push(rt as f32);
            a.width.push(0.1);
            a.state
                .push(if v > 0.0 { CELL_DETECTED } else { CELL_ABSENT });
        }
    }
    a.tp = TpBlock {
        status: vec![ST_PARENT, ST_TP],
        notes: vec![0; 2],
        via: vec![0; 2],
        kinship: vec![0; 2],
        parent_row: 0,
        ..TpBlock::default()
    };
    let origin = Origin {
        inputs: names.iter().map(|n| (n.clone(), String::new())).collect(),
        ..Origin::default()
    };
    let files: Vec<_> = names
        .into_iter()
        .map(|n| (n, String::new(), String::new()))
        .collect();
    (
        write_table(&a, &Recipe::default(), &origin),
        to_json(&propose(&files)),
    )
}

#[test]
fn the_app_gives_the_sheets_of_the_engine() {
    let state = State::new();
    let get = |op: &str, files: &[(&str, &[u8])]| {
        let q = format!("op={op}");
        mzlab_desktop::protocol::handle_body(&state, "flow/methods", &q, &pack(files))
    };
    let registry = mzlab_core::step::json::registry_json(&mzlab_cli::flow::steps());
    let (run, registry) = (RUN.as_bytes(), Some(registry.as_bytes()));
    let (table, series) = linked();
    let found = tp_table_json(&mut Slice(&table), table.len() as u64, &series, "").unwrap();
    // a table without products, or cut short, leaves the methods alone
    for (samples, table, products) in [
        (None, None, None),
        (Some(SAMPLES), None, None),
        (
            Some(series.as_str()),
            Some(&table[..]),
            Some(found.as_bytes()),
        ),
        (Some(series.as_str()), Some(&table[..40]), None),
    ] {
        let samples = samples.map(str::as_bytes);
        let mut files = vec![("report.json", run)];
        files.extend(samples.map(|s| ("samples.json", s)));
        files.extend(table.map(|t| ("table.mzfeat", t)));
        let sheet = get("sheet", &files);
        assert_eq!(sheet.status, 200);
        assert_eq!(
            sheet.body,
            methods_workbook(run, samples, registry, products).unwrap()
        );
        let tables = methods_tables(run, samples, registry, products).unwrap();
        assert_eq!(get("tables", &files).body, tables.clone().into_bytes());
        // the two sheets of the results are there only when the page sends the table with the products of the run
        assert_eq!(tables.contains("Kinetics (areas)"), products.is_some());
        assert_eq!(tables.contains("t = 10 min, Cu"), products.is_some());
    }
    assert_ne!(get("sheet", &[]).status, 200);
}
