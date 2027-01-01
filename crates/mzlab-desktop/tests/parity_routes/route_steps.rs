//! Steps of the parity plan: the statistics routes of the committed reference and the experimental design (`design/1`), which rides the `samples` route
//! (`design_*`); same bytes in the app and the .wasm.

use serde_json::{json, Value};
use std::path::Path;

/// The whole-grid map of slot 0 with `extent=1` (the head and where the file has data, no map built or sent), then the statistics routes.
pub fn map_stat_steps(name: &str) -> Vec<Value> {
    let items = json!([{"slot": 0, "label": name, "time": 0.0, "full": true}]).to_string();
    let mut out = vec![
        json!({"op": "map", "path": "/api/map", "items": items, "query": "?k=0&level=1&extent=1"}),
    ];
    out.extend(stat_steps());
    out
}

/// The number of the search box (`mz-match/1`, op `lr_ricerca`): with the page tables, with a charge (z = 2, unknown), the related ions of a spectrum, a bad
/// request, and the built-in tables the page of the spectrum asks with.
pub fn search_steps() -> Vec<Value> {
    let tables = r#""losses":[{"id":"H2O","f":"H2O"}],"adducts":[{"id":"[M+Na]+","k":1,"add":"Na","z":1}],"contam":[{"id":"peg1","mz":63.04406,"pol":1}]"#;
    let heads = [
        r#"{"x":63.0441,"hr":true,"tol_mda":3,"tol_ppm":10,"pol":"+","#,
        r#"{"x":18,"hr":false,"#,
        r#"{"x":"bad","#,
        r#"{"x":-9.0053,"hr":true,"tol_mda":3,"z":2,"#,
        r#"{"x":18.0106,"hr":true,"z":0,"#,
        r#"{"x":301.141,"hr":true,"tol_mda":3,"pol":"+","peaks":{"mz":[283.1305,301.141,323.123],"i":[40,1000,300]},"#,
        r#"{"x":301,"peaks":{"mz":[1,2],"i":[1]},"#,
    ];
    let mut out: Vec<Value> = heads
        .iter()
        .map(|h| json!({"op": "lr_ricerca", "body": format!("{h}{tables}}}")}))
        .collect();
    out.extend([
        json!({"op": "lr_ricerca", "body": r#"{"x":-43.9898,"hr":true,"tol_mda":3,"z":1}"#}),
        json!({"op": "lr_ricerca", "body": r#"{"x":301.141,"hr":true,"pol":"+","peaks":{"mz":[323.123,301.141],"i":[300,1000]}}"#}),
    ]);
    out
}

/// The experimental design (`design/1`) rides the `samples` route: proposed from a table, checked against it, canonical, digest and a bad input.
pub fn design_steps() -> Vec<Value> {
    let files: Vec<Value> = [
        "blank",
        "ref_t005min_1",
        "ref_t005min_2",
        "trt_t005min_1",
        "trt_t005min_2",
    ]
    .iter()
    .map(|n| json!({"name": n}))
    .collect();
    let step =
        |cop: &str, body: Value| json!({"op": "lr_samples", "cop": cop, "body": body.to_string()});
    let table =
        mzlab_core::samples::route_all("propose", &json!({"files": files}).to_string()).unwrap();
    let design = mzlab_core::samples::route_all("design_propose", &table).unwrap();
    let table: Value = serde_json::from_str(&table).unwrap();
    let design: Value = serde_json::from_str(&design).unwrap();
    vec![
        step("design_propose", table.clone()),
        step(
            "design_validate",
            json!({"design": design, "samples": table}),
        ),
        step("design_canonical", design.clone()),
        step("design_digest", design),
        step("design_propose", json!({"files": 1})), // not a samples/1: the same error on both sides
    ]
}

/// The first case of each statistics route of the committed reference (`tests/golden/ref/statistica.json`, invented tables): profile, blank, reference, PCA.
pub fn stat_steps() -> Vec<Value> {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden/ref/statistica.json");
    let cases: Vec<Value> = serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
    let mut seen = Vec::new();
    let mut out = Vec::new();
    for c in &cases {
        let path = c["path"].as_str().unwrap().to_string();
        if !seen.contains(&path) {
            out.push(json!({"op": "lr_stat", "path": path, "body": c["body"].to_string()}));
            seen.push(path);
        }
    }
    out
}

/// `raw isotopes` (`/api/rawiso`): the counts alone, with a formula and an adduct, changed thresholds, an offset, a mass with no peak, a question with no mass, a changed spill-over band and floor and an empty band, a refused adduct and the figure (`figure=1`: with a formula, without, a mass with no peak, and a refused value).
fn iso_steps() -> Vec<Value> {
    [
        "?mz=241&rt=2.5,3.5",
        "?mz=241&rt=2.5,3.5&formula=C6H12O6&adduct=[M%2BH]%2B",
        "?mz=241&rt=2.5,3.5&formula=C6H12O6&min_counts=50&z_ok=1.5&z_bad=4&carbon_k=3",
        "?mz=241&rt=2.5,3.5&mz_offset=0.3",
        "?mz=900&rt=2.5,3.5",
        "?rt=2.5,3.5",
        "?mz=241&rt=2.5,3.5&adduct=[M%2BH]%2B",
        "?mz=241&rt=2.5,3.5&formula=C6H12O6&figure=1",
        "?mz=241&rt=2.5,3.5&figure=1",
        "?mz=900&rt=2.5,3.5&figure=1",
        "?mz=241&rt=2.5,3.5&figure=2",
        "?mz=241&rt=2.5,3.5&spill_min=0.05&spill_max=0.2&iso_min_corr=0.3",
        "?mz=241&rt=2.5,3.5&spill_min=0.9&spill_max=0.5",
    ]
    .map(|q| json!({"op": "route", "slot": 0, "path": "/api/rawiso", "query": q}))
    .to_vec()
}

/// `raw ms2` (`/api/rawms2`): the full-scan example has no MS2 scan, so the list is empty and a precursor names no group; then refusals
fn ms2_steps() -> Vec<Value> {
    [
        "?op=list",
        "?op=list&rt=2.5,3.5&ppm=10",
        "?op=spectrum&precursor=241.3",
        "?op=xic&precursor=241.3&product=200&rt=2.5,3.5",
        "?op=xic&precursor=241.3",
        "?op=nope",
    ]
    .map(|q| json!({"op": "route", "slot": 0, "path": "/api/rawms2", "query": q}))
    .to_vec()
}

/// `raw companions` (`/api/rawcomp`): the default range, a narrow range with changed floors, a user list (`rel=`, two names for one mass), an offset, a
/// range that is too wide, a bad list item and a question with no time.
fn comp_steps() -> Vec<Value> {
    [
        "?mz=241&rt=2.5,3.5",
        "?mz=241&rt=2.5,3.5&mz_range=200,320&min_r=0.5&weak_r=0.3&max_shift_scans=3",
        "?mz=241&rt=2.5,3.5&rel=na:22,other:22,water:-18",
        "?mz=241&rt=2.5,3.5&mz_offset=0.3",
        "?mz=241&rt=2.5,3.5&mz_range=1,5000",
        "?mz=241&rt=2.5,3.5&rel=x:0",
        "?mz=241",
    ]
    .map(|q| json!({"op": "route", "slot": 0, "path": "/api/rawcomp", "query": q}))
    .to_vec()
}

/// `spectrum ions` (`/api/specions`): the whole file, a window with a floor, a list of scans, a product-ion level, a bad value, a window with no scan;
/// a background, an injection and one that is not there; and the injections (`/api/injections`)
fn ions_steps() -> Vec<Value> {
    [
        "?level=1",
        "?rt0=1&rt1=5&level=1&min_rel=5",
        "?level=1&scans=0-3",
        "?level=2&min_rel=1",
        "?level=1&min_rel=200",
        "?rt0=900&rt1=901&level=1",
    ]
    .map(|q| ("/api/specions", q))
    .into_iter()
    .chain([
        ("/api/specions", "?rt0=2&rt1=4&level=1&bg0=0&bg1=1"),
        ("/api/specions", "?level=1&injection=1"),
        ("/api/specions", "?level=1&injection=99"),
        ("/api/injections", "?level=1"),
        ("/api/injections", "?level=7"),
    ])
    .map(|(path, q)| json!({"op": "route", "slot": 0, "path": path, "query": q}))
    .collect()
}

/// `raw info`, `raw xic`, `raw scan`, `raw ms2`, `raw isotopes` and `raw companions` on the index of slot 0 (`/api/rawinfo`, `/api/rawxic`, `/api/rawscan`, `/api/rawms2`, `/api/rawiso`, `docs/agenti/raw-access.md`): a short probe, a measured offset, a probe
/// out of range; two masses (a peak and an empty one), changed thresholds, an m/z offset, a question with no time and a width out of range; then the
/// slot reopened on the negative section and back on every section. The shared example holds positive scans only, so that negative section is the empty one; a
/// file of alternating polarity (each section with its own answer) is `raw_pol.rs`. There is no `--sample` step here: a route answers over the index of one
/// sample already chosen (a multi-sample file reaches the app as one native per sample); `parity_raw_sample.rs` pins that choice against `raw xic --sample`.
pub fn raw_steps() -> Vec<Value> {
    let info = ["?probe=8", "?probe=64&offset_mz=300", "?probe=0"]
        .map(|q| json!({"op": "route", "slot": 0, "path": "/api/rawinfo", "query": q}));
    let xic = [
        "?mz=241.3,300.7&rt=2.5,3.5",
        "?mz=241.3&rt=2.5,3.5&da=0.2&min_sn=5&min_points=4&alpha=0.01",
        "?mz=241.0&rt=2.5,3.5&da=0.2&mz_offset=0.3",
        "?mz=241.3",
        "?mz=241.3&rt=2.5,3.5&da=0",
        // the opt-in ion scale: the data estimate, a method dwell for a named scan type, a type that does not exist
        "?mz=241.3&rt=2.5,3.5&ions=1",
        "?mz=241.3&rt=2.5,3.5&ions=1&scan_type=sim&dwell_ms=5",
        "?mz=241.3&rt=2.5,3.5&ions=1&scan_type=ms",
    ]
    .map(|q| json!({"op": "route", "slot": 0, "path": "/api/rawxic", "query": q}));
    // `trace xic --ions` (`/api/xicions`): the data estimate, a method dwell and a fill time for a named scan type, smoothing, an offset, a question without the opt-in
    let xicions = [
        "?mz=241.3,300.7&tol=0.5,0.5&ions=1",
        "?mz=241.3&tol=0.5&ions=1&scan_type=sim&dwell_ms=5",
        "?mz=241.3&tol=0.5&ions=1&scan_type=ems&fill_ms=5&smooth=3",
        "?mz=241.0&tol=0.2&ions=1&mz_offset=0.3",
        "?mz=241.3&tol=0.5",
    ]
    .map(|q| json!({"op": "route", "slot": 0, "path": "/api/xicions", "query": q}));
    let scan = [
        "?rt=2.5,3.5",
        "?rt=2.5,3.5&bin=0.1&top=0&min_z=2&min_net=0.5",
        "?rt=2.5,3.5&mz_range=200,300&mz_offset=0.3&side_min=0.2&gap_min=0.1",
        "?rt=2.5",
        "?rt=2.5,3.5&bin=0.2",
    ]
    .map(|q| json!({"op": "route", "slot": 0, "path": "/api/rawscan", "query": q}));
    // `spectrum get --sum` evidence (`/api/specsum`): a window, with a fill time the user states, a fill time out of range and a question with no window
    let sum = [
        "?rt0=2.5&rt1=3.5&level=1",
        "?rt0=2.5&rt1=3.5&level=1&fill_ms=20",
        "?rt0=2.5&rt1=3.5&level=1&fill_ms=0",
        "?level=1",
    ]
    .map(|q| json!({"op": "route", "slot": 0, "path": "/api/specsum", "query": q}));
    // `spectrum get --peak auto` (`/api/specpeak`): a search range, changed window factor, side width and gap, a threshold no apex reaches, a bad value and a question with no range
    let peak = [
        "?rt0=1&rt1=5&level=1",
        "?rt0=1&rt1=5&level=1&factor=3&side_min=0.2&gap_min=0.1&fill_ms=20",
        "?rt0=1&rt1=5&level=1&min_sn=1000000",
        "?rt0=1&rt1=5&level=1&factor=0",
        "?rt0=1&rt1=5&level=1&tol_ppm=10",
        "?rt0=1&rt1=5&level=1&tol_ppm=0",
        "?rt0=1&rt1=5&level=1&min_net=5",
        "?rt0=1&rt1=5&level=1&min_net=-1",
        "?level=1",
    ]
    .map(|q| json!({"op": "route", "slot": 0, "path": "/api/specpeak", "query": q}));
    let pol = |p: i32| json!({"op": "idxopen", "slot": 0, "name": super::NAME, "pol": p});
    let negative = [
        ("/api/rawinfo", "?probe=8"),
        ("/api/rawxic", "?mz=241.3&rt=2.5,3.5"),
        ("/api/xicions", "?mz=241.3&tol=0.5&ions=1"),
        ("/api/rawscan", "?rt=2.5,3.5"),
        ("/api/rawms2", "?op=list"),
        ("/api/rawiso", "?mz=241&rt=2.5,3.5"),
        ("/api/rawcomp", "?mz=241&rt=2.5,3.5&mz_range=200,320"),
        ("/api/specions", "?level=1"),
        ("/api/ionimage", "?mz=241.3"),
    ]
    .map(|(path, q)| json!({"op": "route", "slot": 0, "path": path, "query": q}));
    info.into_iter()
        .chain(xic)
        .chain(xicions.into_iter().chain(mdf_steps()))
        .chain(scan)
        .chain(ms2_steps())
        .chain(iso_steps())
        .chain(comp_steps())
        .chain(sum)
        .chain(peak)
        .chain(ions_steps())
        .chain([pol(-1)])
        .chain(negative)
        .chain([pol(0)])
        .collect()
}

/// Where two text answers first differ: the position and the text around it (a report is thousands of characters and the CI log keeps a tail).
pub fn first_difference(a: &str, w: &str) -> String {
    let at = a
        .bytes()
        .zip(w.bytes())
        .position(|(x, y)| x != y)
        .unwrap_or(a.len().min(w.len()));
    let near = |t: &str| {
        t.get(at.saturating_sub(120)..(at + 120).min(t.len()))
            .unwrap_or("?")
            .to_string()
    };
    format!(
        "  byte {at} of {} / {}\n  app:  ...{}\n  wasm: ...{}",
        a.len(),
        w.len(),
        near(a),
        near(w)
    )
}

/// The table of the `import` steps: a stem match, a case match, an unmatched row, duplicate rows, an unknown role, a wash and a name that looks like a number.
const IMPORT_CSV: &str = "file,sample name,role,group\nMQ_blk,12,wash,G1\nmq_wash_1,B,blank,G1\nghost.mzML,C,std,G2\nTW_blk,D,QC,G2\nTW_blk,E,dark,G2\nMQ_std_BTZ_1ppm,F,maybe,\n";

/// The design steps and the sample table import (`sample-import/1`): matches by name, case and stem, an unmatched row, duplicates, an unknown role, a wash, a name
/// that looks like a number, other separators, a CSV without a file column, a samples base and a bad request.
pub fn sample_steps() -> Vec<Value> {
    let files = json!([{"name": "MQ_blk.mzML"}, {"name": "MQ_wash_1.mzML"}, {"name": "TW_blk.mzML"}, {"name": "MQ_std_BTZ_1ppm.mzML"}]);
    let step = |body: Value| json!({"op": "lr_samples", "cop": "import", "body": body.to_string()});
    let mut steps = design_steps();
    steps.extend([
        step(json!({"files": files, "text": IMPORT_CSV})),
        step(json!({"files": files, "text": IMPORT_CSV.replace(',', ";")})),
        step(json!({"files": files, "text": IMPORT_CSV.replace(',', "\t")})),
        step(json!({"files": [{"name": "a.mzML"}], "text": "role\nstd\n"})),
        step(json!({"text": "file\na\n"})),
        step(json!({"files": files})),
    ]);
    // a missing value, a new column and a replicate label, then the table that the answer exports
    let noted = json!({"files": files, "name": "notes.csv", "add_columns": true,
        "text": "file,time,concentration,operator,replicate\nMQ_blk.mzML,NA,0,invented,A\n"});
    let filled: Value = serde_json::from_str(
        &mzlab_core::samples::route_all("import", &noted.to_string()).unwrap(),
    )
    .unwrap();
    steps.push(step(noted));
    steps.push(json!({"op": "lr_samples", "cop": "export", "body": json!({"samples": filled["samples"]}).to_string()}));
    // the metadata table of Flow over the open files: matches by name and stem, hours, a file that is not open, a table with no file column
    let open: Value = serde_json::from_str(
        &mzlab_core::samples::route_all("propose", &json!({"files": files}).to_string()).unwrap(),
    )
    .unwrap();
    let texts = [
        "Sample;Time (min);pH\nMQ_blk;7,5;6.5\nghost.mzML;;\n",
        "file,time,time_unit,role\nTW_blk.mzML,1.5,h,sample\n",
        "a,b\n1,2\n",
    ];
    steps.extend(texts.map(|t| {
        json!({"op": "lr_samples", "cop": "csv_over", "body": json!({"text": t, "samples": open}).to_string()})
    }));
    // the check of the design with what the headers say: another method, a copy of a file, a file with no row; then a bad request
    let said = |n: &str, m: &str| json!({"name": n, "polarity": [1], "mz_min": 100, "mz_max": 800, "instrument": "Model A", "method": m});
    let read = [
        said("MQ_blk.mzML", "scan.meth"),
        said("MQ_wash_1.mzML", "other.meth"),
        said("TW_blk.mzML", "scan.meth"),
        said("TW_blk.mzML", "scan.meth"),
        said("ghost.mzML", "scan.meth"),
    ];
    steps.extend(
        [
            json!({"samples": open, "file": read}),
            json!({"file": read}),
        ]
        .map(|b| json!({"op": "lr_samples", "cop": "check", "body": b.to_string()})),
    );
    steps
}

/// The import steps are not vacuous: five of the seven give a `sample-import/1` (the other two are the same refusal in the app and the .wasm).
pub fn check_import_answers(plan: &[Value], wasm: &[Value]) {
    let n = plan.iter().zip(wasm).filter(|(s, _)| s["cop"] == "import").filter(|(_, w)| {
        matches!(super::from_wasm(w), super::Got::Text(t) if t.contains("\"schema\":\"sample-import/1\""))
    });
    assert_eq!(n.count(), 5);
}

/// One line of the operation log with its actor (`oplog/2`, `api/oplog`): the three actors, details with numbers to canonicalise, and the refusals.
fn oplog_steps() -> Vec<Value> {
    let mut steps = Vec::new();
    for body in [
        r#"{"op":"stat_pca","t":"2026-12-05T08:00:00.000Z","actor":"user","details":{"n":3,"scaling":"pareto","w":[1.50,2e-3]}}"#,
        r#"{"op":"samples","t":"T","actor":"auto","details":null}"#,
        r#"{"op":"flow_edit","t":"T","actor":"agent","details":{"label":"Added Detect features"}}"#,
        r#"{"op":"x","t":"T","actor":"robot"}"#,
        r#"{"op":"x","t":"T","actor":"user","details":{"t":"again"}}"#,
        "{",
    ] {
        steps.push(json!({"op": "lr_oplog", "body": body}));
    }
    steps
}

/// The operation-log steps, then the samples steps.
pub fn oplog_and_sample_steps() -> Vec<Value> {
    let mut steps = oplog_steps();
    steps.extend(sample_steps());
    steps
}

/// `raw mdf` (`/api/mdf`): a window, the whole defect range with an m/z range, a level without scans and a window the route refuses.
fn mdf_steps() -> Vec<Value> {
    [
        "?md=0.2-0.4",
        "?md=0-0.999&mz0=200&mz1=300",
        "?md=0.2-0.4&ms_level=2",
        "?md=0.9-0.2",
    ]
    .map(|q| json!({"op": "route", "slot": 0, "path": "/api/mdf", "query": q}))
    .to_vec()
}
