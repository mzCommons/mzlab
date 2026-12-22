//! The pipeline of the bridge on files, natively (the recipe fits the first index: high or unit resolution, as the site chooses it): the reference of the byte-for-byte test against the `.wasm` (`tests/test_feat_wasm.py`).
//!
//!     cargo run --release -p mzlab-feat-wasm --example native -- OUT_DIR file.mzidx... [--recipe JSON] [--budget-mb N] [--notes]
//!
//! With `--budget-mb` the steps run as the browser runs them under that memory budget: outputs written at offsets to files (hashed on the way), the series
//! read file by file, slabs and streams when the budget asks for them. The lines printed are the same as without it.
//!
//! Writes `<name>.mzfeatf` for every file and `series.mzfeat`, and prints the SHA-256 of each; `--parent FORMULA [--smiles SMILES] --rules regole_tp_3.json` adds the
//! hypotheses and the graph of the proofs (`series_evid.mzfeat`; times from `tNNNmin` in the name, `--parent-mz M --parent-rt R` for the parent row).

use std::fs::File;
use std::path::Path;
use std::time::Instant;

use mzlab_core::budget::{Hashing, MemBudget, WriteAt};
use mzlab_core::idxread::Index;
use mzlab_feat_wasm::run;
use sha2::{Digest, Sha256};

fn open(path: &str) -> Index<File> {
    let f = File::open(path).expect("open");
    let size = f.metadata().expect("size").len();
    Index::open(f, size).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn sha(b: &[u8]) -> String {
    Sha256::digest(b)
        .iter()
        .map(|x| format!("{x:02x}"))
        .collect()
}

fn base(path: &str) -> String {
    Path::new(path)
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

/// Minutes of `..._t030min...` (NaN for a control).
fn minutes(name: &str) -> f64 {
    name.rfind("_t")
        .and_then(|k| name[k + 2..].split("min").next()?.parse().ok())
        .unwrap_or(f64::NAN)
}

/// A file written at offsets.
struct FileSink(File);

impl WriteAt for FileSink {
    fn write_at(&mut self, off: u64, data: &[u8]) -> mzlab_core::error::Result<()> {
        use std::io::{Seek, SeekFrom, Write};
        self.0
            .seek(SeekFrom::Start(off))
            .and_then(|_| self.0.write_all(data))
            .map_err(|_| mzlab_core::error::Error::new("error.io"))
    }
}

fn sink(out: &str, name: &str) -> Hashing<FileSink> {
    Hashing::new(FileSink(
        File::create(Path::new(out).join(name)).expect("create"),
    ))
}

/// The recipe the alignment of `files` runs with: the one of the first index and, on the unit axis, the gap-filling floor each file's own recipe gives
/// (`Screen::file_floors`), as `series_recipe` of the `.wasm` does.
fn series_recipe(recipe: &str, files: &[String]) -> mzlab_feat::recipe::Recipe {
    let mut r = run::recipe_for(recipe, &mut open(&files[0])).expect("recipe");
    if r.detect.axis.is_da() || r.floor_basis.is_some() {
        let floors = files
            .iter()
            .map(|p| {
                run::recipe_for(recipe, &mut open(p))
                    .expect("recipe")
                    .fill
                    .floor
            })
            .collect();
        r.screen.set_file_floors(floors);
    }
    r
}

/// The pipeline under a budget, outputs to files; prints the same lines.
#[allow(clippy::too_many_arguments)]
fn budgeted(
    files: &[String],
    recipe: &str,
    out: &str,
    mb: f64,
    parent: &str,
    structure: &str,
    rules: &str,
    pmz: f64,
    prt: f64,
) {
    let r = series_recipe(recipe, files);
    let budget = MemBudget::mb(mb);
    for p in files {
        let mut s = sink(out, &format!("{}.mzfeatf", base(p)));
        // each file takes the recipe its own index gives, as `detect_file_to` of the `.wasm` does (the unit-resolution defect and floors are its own)
        let mut ix = open(p);
        let rf = run::recipe_for(recipe, &mut ix).expect("recipe");
        run::detect_to(&mut ix, &base(p), &rf, &mut s).expect("detect");
        println!("{}.mzfeatf {}", base(p), s.finish().2);
    }
    let mut stored: Vec<Vec<u8>> = files
        .iter()
        .map(|p| std::fs::read(Path::new(out).join(format!("{}.mzfeatf", base(p)))).expect("read"))
        .collect();
    let mut s = sink(out, "series.mzfeat");
    // the steps the page is told, at most once per 1 % as the `.wasm` hands them (`align_series_to`), on stderr
    let (mut steps, mut last) = (0, (0, 0));
    let mut tell = |d, t| {
        steps += 1;
        last = (d, t);
    };
    let mut pace = mzlab_core::pace::Pace::new(&mut tell);
    run::align_to_spilling(
        &mut stored,
        &budget,
        &r,
        None,
        |k| Ok(open(&files[k])),
        &mut s,
        None,
        None,
        &mut |d, t| pace.at(d, t),
    )
    .unwrap_or_else(|e| panic!("align: {e}"));
    eprintln!("align steps {steps} last {} of {}", last.0, last.1);
    println!("series.mzfeat {}", s.finish().2);
    if parent.is_empty() {
        return;
    }
    let mut ix: Vec<_> = files.iter().map(|p| open(p)).collect();
    let rt = prt.is_finite().then_some(prt);
    let rules = std::fs::read(rules).expect("rules");
    let h = run::hypotheses_stored(&mut ix, &mut stored, &rules, structure, parent, rt, &r)
        .expect("hypotheses");
    // the proofs run on the state as another worker would receive it
    let h = mzlab_feat_wasm::state::load(&mzlab_feat_wasm::state::dump(&h)).expect("state");
    println!(
        "hypotheses {} tried, {} found",
        h.result.tried, h.result.found
    );
    let mins: Vec<f64> = files.iter().map(|p| minutes(&base(p))).collect();
    let par = (pmz.is_finite() && prt.is_finite()).then_some((pmz, prt));
    let mut table = File::open(Path::new(out).join("series.mzfeat")).expect("table");
    let size = table.metadata().expect("size").len();
    let mut s = sink(out, "series_evid.mzfeat");
    run::evidence_to(&mut table, size, &h, &mins, par, &r, &budget, &mut s)
        .unwrap_or_else(|e| panic!("evidence: {e}"));
    println!("series_evid.mzfeat {}", s.finish().2);
}

fn main() {
    let (mut files, mut recipe, mut out) = (Vec::<String>::new(), String::new(), String::new());
    let (mut parent, mut rules, mut pmz, mut prt) =
        (String::new(), String::new(), f64::NAN, f64::NAN);
    let mut structure = String::new();
    let mut budget_mb = f64::NAN;
    let mut notes = false;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut next = || args.next().expect("value");
        match a.as_str() {
            "--recipe" => recipe = next(),
            "--parent" => parent = next(),
            "--rules" => rules = next(),
            "--smiles" => {
                structure = mzlab_feat::chem::graph::analyse_json(&next()).expect("smiles")
            }
            "--parent-mz" => pmz = next().parse().expect("number"),
            "--parent-rt" => prt = next().parse().expect("number"),
            "--budget-mb" => budget_mb = next().parse().expect("number"),
            "--notes" => notes = true,
            _ if out.is_empty() => out = a,
            _ => files.push(a),
        }
    }
    if budget_mb.is_finite() {
        return budgeted(
            &files, &recipe, &out, budget_mb, &parent, &structure, &rules, pmz, prt,
        );
    }
    let r = series_recipe(&recipe, &files);
    let t0 = Instant::now();
    let mut stored = Vec::new();
    for p in &files {
        // each file takes the recipe its own index gives, as `detect_file` of the `.wasm` does
        let mut ix = open(p);
        let rf = run::recipe_for(&recipe, &mut ix).expect("recipe");
        let b = run::detect(&mut ix, &base(p), &rf).expect("detect");
        println!("{}.mzfeatf {}", base(p), sha(&b));
        if notes {
            let n = mzlab_ops::run::feat::lr_note::note_of(&rf, &mut ix).notices;
            println!(
                "{}.notes {}",
                base(p),
                mzlab_ops::run::feat::lr_note::notices_text(&n)
            );
        }
        std::fs::write(Path::new(&out).join(format!("{}.mzfeatf", base(p))), &b).expect("write");
        stored.push(b);
    }
    eprintln!("detect: {:.2} s", t0.elapsed().as_secs_f64());
    let refs: Vec<&[u8]> = stored.iter().map(Vec::as_slice).collect();
    let (feats, origin) = run::read_files(&refs).expect("read");
    let table = run::align(&feats, &origin, &r, |k| Ok(open(&files[k]))).expect("align");
    println!("series.mzfeat {}", sha(&table));
    std::fs::write(Path::new(&out).join("series.mzfeat"), &table).expect("write");
    if parent.is_empty() {
        return;
    }
    let mut ix: Vec<_> = files.iter().map(|p| open(p)).collect();
    let fr: Vec<_> = feats.iter().collect();
    let rt = prt.is_finite().then_some(prt);
    let rules = std::fs::read(rules).expect("rules");
    let h = run::hypotheses(&mut ix, &fr, &rules, &structure, &parent, rt, &r).expect("hypotheses");
    println!(
        "hypotheses {} tried, {} found",
        h.result.tried, h.result.found
    );
    let mins: Vec<f64> = files.iter().map(|p| minutes(&base(p))).collect();
    let par = (pmz.is_finite() && prt.is_finite()).then_some((pmz, prt));
    let ev = run::evidence(&table, &h, &mins, par, &r).expect("evidence");
    println!("series_evid.mzfeat {}", sha(&ev));
    std::fs::write(Path::new(&out).join("series_evid.mzfeat"), &ev).expect("write");
}
