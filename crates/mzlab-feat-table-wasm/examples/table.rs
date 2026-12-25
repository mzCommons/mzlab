//! Native reference of the bridge: writes the views, the report and the files of a table to a directory and prints `name sha256` of each. The same bytes
//! must come from the `.wasm` (`tests/test_feat_table_wasm.py`).
//! usage: table <out dir> <table.mzfeat> <samples.json> <spec.json|-> <polarity> [<file.mzidx>...]
use std::fs::File;
use std::path::Path;

use mzlab_core::budget::sha256_hex;
use mzlab_core::idxread::Index;
use mzlab_feat::store::Slice;
use mzlab_ops::run::table::core;

/// The step the entry names (the Node script passes the same text, the CLI test writes it as a `prov.json` and a `plan.json` that marks it final).
const MADE: &str = r#"{"instance":"series","step":"features.gapfill@1","status":"ok","ms":12.34,"warnings":0,"final":true}"#;

/// The `tables/1` entry of the table, as the page asks the wasm for it.
fn entry(table: &[u8], size: u64) -> String {
    let made = mzlab_core::json::parse(MADE.as_bytes()).expect("made");
    let made = mzlab_feat::tables::Made::from_json(&made);
    mzlab_feat::tables::entry("series.mzfeat", &mut Slice(table), size, made.as_ref())
        .expect("entry")
}

/// The row of `row.json` and `row_traces.json`: MZLAB_ROW_ID, default 3. Their window is 0, the one of the table, as `table row --traces` takes without `--ppm`.
fn row_id() -> u32 {
    std::env::var("MZLAB_ROW_ID").map_or(3, |v| v.parse().expect("MZLAB_ROW_ID"))
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (out, table, samples) = (
        Path::new(&a[0]),
        std::fs::read(&a[1]).expect("table"),
        std::fs::read_to_string(&a[2]).expect("samples"),
    );
    let spec = if a[3] == "-" {
        String::new()
    } else {
        std::fs::read_to_string(&a[3]).expect("spec")
    };
    let (pol, size, sha) = (
        a[4].parse::<i32>().expect("polarity"),
        table.len() as u64,
        sha256_hex(&table),
    );
    let put = |name: &str, text: String| {
        std::fs::write(out.join(name), &text).expect("write");
        println!("{name} {}", sha256_hex(text.as_bytes()));
    };
    let r = || Slice(&table);
    put(
        "view.json",
        core::view_json(&mut r(), size, &samples, &spec).expect("view"),
    );
    put(
        "report.json",
        core::report_json(&mut r(), size, &samples, &spec, &sha).expect("report"),
    );
    put(
        "qc.json",
        core::qc_json(&mut r(), size, &samples, &spec).expect("qc"),
    );
    put(
        "check.json",
        core::tabcheck_json(&mut r(), size, &samples, &spec, pol, "").expect("check"),
    );
    put(
        "plausible.json",
        core::plausible_json(&mut r(), size, "").expect("plausible"),
    );
    for (name, kind) in [
        ("full.csv", "full"),
        ("full_mzmine.csv", "full_mzmine"),
        ("full_na.csv", "full_na"),
        ("full_mzmine_na.csv", "full_mzmine_na"),
        ("full_fold.csv", "full_fold"),
        ("full_qc.csv", "full_qc"),
        ("quant.csv", "quant"),
        ("features.csv", "csv_semicolon"),
        ("features.rows.json", "xlsx_rows"),
        ("features.rows_qc.json", "xlsx_rows_qc"),
        ("export.mzTab", "mztab"),
        ("export_state.mzTab", "mztab_state"),
    ] {
        put(
            name,
            core::table_file(&mut r(), size, &samples, &spec, &sha, pol, kind).expect("file"),
        );
    }
    // a table with no index files (the unscaled-factor test) stops here: the MS2 and trace files need the indexes
    if std::env::var("MZLAB_TABLES_ONLY").is_ok() {
        return;
    }
    index_files(&a, (&table, &samples, &spec), (&sha, pol), &put);
}

/// The files that read the index files of the series (MS2, traces).
fn index_files(
    a: &[String],
    (table, samples, spec): (&[u8], &str, &str),
    (sha, pol): (&str, i32),
    put: &dyn Fn(&str, String),
) {
    let (size, samples, spec) = (table.len() as u64, samples.to_string(), spec.to_string());
    let r = || Slice(table);
    let open = |k: usize| {
        let f = File::open(&a[5 + k]).expect("index");
        let n = f.metadata().expect("size").len();
        Index::open(f, n)
    };
    for (name, kind) in [("ms2.mgf", "mgf"), ("sirius.ms", "sirius")] {
        put(
            name,
            core::ms2_file(&mut r(), size, &samples, &spec, sha, pol, kind, open).expect("ms2"),
        );
    }
    put("entry.json", entry(table, size));
    put(
        "row.json",
        core::row_json(&mut r(), size, &samples, row_id(), "").expect("row"),
    );
    put(
        "row_traces.json",
        core::row_traces_json(&mut r(), size, &samples, row_id(), 0.0, open).expect("traces"),
    );
    for (name, text) in sets(table, size, &samples, open) {
        put(name, text);
    }
    put("why.json", why(table, size, &samples, open));
}

/// The `why-missing/1` of an ion with an index of every file and no detections or documents of a run (`table_why` of the Node script).
fn why(
    table: &[u8],
    size: u64,
    samples: &str,
    open: impl Fn(usize) -> mzlab_core::error::Result<Index<File>>,
) -> String {
    use mzlab_feat::why::Files;
    let index = |k: usize| open(k).map(Some);
    let det = |_: usize| Ok(None::<(Slice<'_>, u64)>);
    core::why_json(
        &mut Slice(table),
        size,
        samples,
        r#"{"mz":1234.5678}"#,
        &mut Files::new(index, det),
    )
    .expect("why")
}

/// The file of a phone: three rows in the order asked, and every row (`--id all`).
fn sets(
    table: &[u8],
    size: u64,
    samples: &str,
    open: impl Fn(usize) -> mzlab_core::error::Result<Index<File>> + Copy,
) -> Vec<(&'static str, String)> {
    let ids: [(&str, Vec<u32>); 2] = [
        ("row_traces_set.mztraces", vec![3, 1, 2]),
        ("row_traces_all.mztraces", vec![]),
    ];
    let mut out: Vec<(&'static str, String)> = ids
        .into_iter()
        .map(|(name, ids)| {
            let text = core::row_traces_set_text(&mut Slice(table), size, samples, &ids, 0.0, open)
                .expect("set");
            (name, text)
        })
        .collect();
    // the spectra of an isotope batch over the same rows (`table row --traces --iso`)
    let iso = mzlab_ops::run::table::iso::row_iso_spectra_text(
        &mut Slice(table),
        size,
        samples,
        &[3, 1, 2],
        open,
    )
    .expect("iso spectra");
    out.push(("row_iso_spectra.json", iso));
    out
}
