//! `mzlab-cli raw ms2 list|spectrum|xic FILE`, `find FILE...` (`raw-ms2/1`, `docs/agenti/raw-ms2.md`): which precursors were fragmented, the mean product spectrum of
//! one, the product traces of one with their verdicts. The members, the summary and the rows come from `mzlab_core::rawms2` (the `/api/rawms2` route the
//! app and the site answer), so their bytes are the route's; this file reads the flags, opens the sample, caps the rows and adds the `provenance`.

use std::path::{Path, PathBuf};

use mzlab_core::error::{Error, Result};
use mzlab_core::json::{parse, Out};
use mzlab_core::rawms2::Ask;
use mzlab_core::routes::Query;

use crate::extract::{self, jstr, Parsed};
use crate::raw_cmd::{
    choice, error_entry, missing, partial_warnings, prov_file, provenance, warnings_of, whole_run,
};
use crate::raw_plan::plan_of;
use crate::raw_xic_ask::enc;
use crate::raw_xic_cmd::{choices_of, entry_json};
use crate::Outcome;

// `raw where` shares the route of `raw ms2` (`op=where`); declared here so that the crate root and `raw_cmd.rs` keep their line counts
#[path = "raw_ms2_asked.rs"]
mod asked;
#[path = "raw_mdf_cmd.rs"]
pub(crate) mod mdf;
#[path = "raw_ms2_union.rs"]
mod union;
#[path = "raw_where_cmd.rs"]
pub(crate) mod whr;

pub const MS2_HELP: &str = "mzlab-cli raw ms2: the product-ion (MS2) scans of a file, by precursor. JSON (raw-ms2/1).
  list      the precursors fragmented: m/z (median, min, max), channel, code (EPI, MS2, ...), dd, CE, scans, rt range, median TIC
  spectrum  the mean product spectrum of one precursor's scans only, per bin, highest first: share of the base peak, loss from the precursor
            with its name (17 NH3, 18 H2O, 28 CO, 42 C2H2O, 44 CO2, 46 HCOOH), scans holding the bin, ion counts; `sum_evidence` is spectrum get --sum's
  xic       the trace of each product inside the precursor's scans, judged as raw xic does (peak, trace, nothing), with r_to_precursor (Pearson with
            the MS1 trace of the precursor over --rt, null without MS1 scans, under 3 points or for a DIA window without --ion)
  find      the MS2 scans that hold a fragment (--product) and/or lose a neutral mass (--loss): a peak within the tolerance, at least min_rel % of
            the scan's base peak; every target must be in the scan; rows by their weakest peak, highest first, with the error in Da and ppm;
            several files: their rows one after the other, in the order given (each row tagged with its file and sample)
  parent    the ions of a parent (--parent MZ --ions LIST) looked for in every MS2 scan of a high-resolution run: kept (same m/z) or shifted (same loss);
            3 ions or more with a chance under --alpha (1e-6) make a scan found; found scans of one ion are a group; `control` is what the same rule finds
            with every ion moved by 15 offsets that mean nothing (a chance level for this run); --reference FILE leaves out the scans it already has
  checks    two checks on one precursor, read from the MS1 scan before its MS2 scans: purity (share of the ion current of the isolation window that
            lies on the precursor; chimeric under 0.8) and, per ion formula, the isotope fit of its pattern to the MS1 peaks (high resolution only)

usage: mzlab-cli raw ms2 list FILE [--rt A,B] [--tol DA | --ppm P] [common]
       mzlab-cli raw ms2 spectrum FILE --precursor P [--rt A,B] [--ce E] [--top N] [--bin nominal|0.1] [--tol DA | --ppm P] [common]
       mzlab-cli raw ms2 xic FILE --precursor P --product Q[,Q...] --rt A,B [--da D] [--ion M] [--points] [--set NAME=VALUE,...] [--tol DA | --ppm P] [common]
       mzlab-cli raw ms2 checks FILE --precursor P [--rt A,B] [--formula LIST] [--at RT] [--tol DA | --ppm P] [common]
       mzlab-cli raw ms2 find FILE... [--product LIST] [--loss LIST] [--set min_rel=P] [--rt A,B] [--tol DA | --ppm P] [common]
       mzlab-cli raw ms2 parent FILE... --parent MZ --ions LIST [--alpha P] [--min-rel P] [--reference FILE] [--rt A,B] [common]
  common: [--polarity +|-] [--sample ID] [--limit N] [--dry-run] [--out PATH]

  --loss LIST   find: neutral losses; --product the fragments, at least one of the two, every target must be in the scan; numbers (Da, m/z)
  --parent MZ   parent: its precursor m/z (1 to 100000)   --ions LIST  3 to 60 different fragment m/z, each below --parent
  --alpha P     parent: 1e-12 to 1 (default 1e-6)   --min-rel P  parent: 0 to 100, the least % of the base peak (default 2)
  --tol, --ppm  precursor tolerance (for find: the fragment window); default 0.5 Da, or 10 ppm when the analyzer of the scans is high resolution (logged in `tolerance.source`)
  --formula LIST  checks: ion formulas (adduct atoms included, `C10H15N2O,C10H15Cl2N2O`) whose isotope pattern is scored, charge 1 of the polarity
                  a --ppm tolerance says the data are high resolution; without it the analyzer of the MS1 scans decides, and unit resolution answers `low_resolution`
  --at RT       checks: the scan at RT (min): `isolated` says which isotope peak of the precursor it isolated (0 is M, 1 is M+1) and, when that is not M,
                `better`, the scan of the same chromatographic peak that isolated M
  --ce E        only the scans at this collision energy (within 0.5)   --top N  bins kept, highest first (default 20; 0 keeps every bin)
  --da D        product window, Da (default 0.5; 10 ppm at high resolution, as raw xic)   --set  min_sn=3, min_points=3, alpha=0.05, side_min=0.3, gap_min=0.05 (as raw xic); find: min_rel=5, the least % of the base peak
  --ion M       xic: the ion whose MS1 trace the products are compared with (default: the precursor)   --points  xic: the points of every trace too
  --limit N     most rows printed (default 50); `n_total`, `truncated` say what was cut
exit 0 answered, 1 a file could not be read (its entry has `error`), 2 usage, 4 the file is missing, 5 unknown sample or a precursor that matches
no group (the hint names the nearest three), 6 --out not writable";

const LIMIT: usize = 50;
const SET_KEYS: &[&str] = &[
    "min_sn",
    "min_points",
    "alpha",
    "side_min",
    "gap_min",
    "min_rel",
];

#[derive(Clone)]
struct Ms2Ask {
    /// one file, or several for `find` and `parent`
    files: Vec<PathBuf>,
    ask: Ask,
    limit: usize,
    pol: Option<i8>,
    /// `parent`: a run whose fragmented ions are not searched (`--reference`)
    reference: Option<PathBuf>,
}

fn usage(key: &'static str) -> Error {
    Error::new(key)
}

/// The flags of each operation besides the common ones.
fn own_flags(op: &str) -> &'static [&'static str] {
    match op {
        "list" => &["--rt", "--tol", "--ppm"],
        "spectrum" => &[
            "--precursor",
            "--rt",
            "--ce",
            "--top",
            "--bin",
            "--tol",
            "--ppm",
        ],
        "xic" => &[
            "--precursor",
            "--product",
            "--rt",
            "--da",
            "--ion",
            "--points",
            "--set",
            "--tol",
            "--ppm",
        ],
        "checks" => &["--precursor", "--rt", "--formula", "--at", "--tol", "--ppm"],
        "parent" => &[
            "--parent",
            "--ions",
            "--alpha",
            "--min-rel",
            "--reference",
            "--rt",
        ],
        _ => &["--product", "--loss", "--set", "--rt", "--tol", "--ppm"],
    }
}

/// A flag that belongs to another operation is refused: it would change nothing.
fn check_flags(op: &str, p: &Parsed) -> std::result::Result<(), String> {
    let own = own_flags(op);
    for op2 in ["spectrum", "xic", "checks", "find", "parent"] {
        for f in own_flags(op2).iter().filter(|f| !own.contains(f)) {
            if p.get(f).is_some() || p.flag(f) {
                return Err(format!("{f} is for raw ms2 {op2}, not {op}"));
            }
        }
    }
    Ok(())
}

fn ask_of(op: &str, p: &Parsed) -> std::result::Result<Ms2Ask, Error> {
    let files: Vec<PathBuf> = p.pos.iter().map(PathBuf::from).collect();
    if files.is_empty() || (files.len() > 1 && !matches!(op, "find" | "parent")) {
        return Err(usage("err.cli.rawms2.needsFile"));
    }
    let mut query = format!("op={}", enc(op));
    for (flag, key) in asked::FLAG_KEYS {
        if let Some(v) = p.get(flag) {
            // `find` looks for the products asked as fragments
            let key = if op == "find" && key == "product" {
                "frag"
            } else {
                key
            };
            // `find` reads formulas too (`--product C7H7+ --loss CO2`), as the search box does
            let v = if op == "find" && matches!(key, "frag" | "loss") {
                mzlab_core::search_box::frag::list(v, key == "loss")
            } else {
                v.to_string()
            };
            query += &format!("&{key}={}", enc(&v));
        }
    }
    for v in p.all("--set") {
        for item in v.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            let (k, val) = item
                .split_once('=')
                .filter(|(k, _)| SET_KEYS.contains(k))
                .ok_or_else(|| {
                    Error::new("err.cli.rawms2.set")
                        .with("item", item)
                        .with("names", SET_KEYS.join(", "))
                })?;
            query += &format!("&{k}={}", enc(val));
        }
    }
    if p.flag("--points") {
        query += "&points=1";
    }
    if matches!(op, "find" | "parent") {
        // every match comes back from the route; `--limit` cuts the rows and `n_total` counts them all
        query += "&limit=0";
    }
    let limit = match p.get("--limit") {
        None => LIMIT,
        Some(v) => v
            .parse::<usize>()
            .ok()
            .filter(|n| *n >= 1)
            .ok_or_else(|| Error::new("err.cli.rawms2.limit").with("value", v))?,
    };
    let pol = match p.get("--polarity") {
        None => None,
        Some("+") => Some(1),
        Some("-") => Some(-1),
        Some(v) => return Err(Error::new("err.cli.rawms2.polarity").with("value", v)),
    };
    // the route reads the same text, so a value the site would refuse is refused here before the file is opened
    let ask = Ask::of(&Query::parse(&query))?;
    Ok(Ms2Ask {
        files,
        ask,
        limit,
        pol,
        reference: p.get("--reference").map(PathBuf::from),
    })
}

/// `provenance.params`: every value of the question with its default resolved (the tolerance chosen from the data is in each file's members).
fn params_json(op: &str, p: &Parsed, a: &Ms2Ask) -> String {
    let k = &a.ask;
    let mut o = Out::default();
    o.raw("{\"op\":").str(op).raw(",\"rt\":");
    match k.rt {
        Some((x, y)) => o.floats(&[x, y]),
        None => o.raw("null"),
    };
    o.raw(",\"tolerance\":");
    match k.tol {
        Some(mzlab_core::rawms2::Tol::Da(d)) => {
            o.raw("{\"value\":").num(d).raw(",\"unit\":\"Da\"}")
        }
        Some(mzlab_core::rawms2::Tol::Ppm(d)) => {
            o.raw("{\"value\":").num(d).raw(",\"unit\":\"ppm\"}")
        }
        None => o.raw("null"),
    };
    o.raw(",\"precursor\":").opt(k.precursor);
    o.raw(",\"ce\":")
        .opt(k.ce)
        .raw(",\"top\":")
        .int(k.top as i64);
    o.raw(",\"bin\":")
        .str(if k.bin == mzlab_core::rawscan::Bin::Tenth {
            "0.1"
        } else {
            "nominal"
        });
    o.raw(",\"polarity\":").raw(
        &a.pol
            .map_or("null".into(), |p| jstr(if p > 0 { "+" } else { "-" })),
    );
    o.raw(",\"sample\":")
        .raw(&p.get("--sample").map_or("null".into(), jstr));
    o.raw(",\"xic\":");
    match &k.xic {
        Some(x) => {
            o.raw("{\"product\":")
                .floats(&x.mz)
                .raw(",\"da\":")
                .num(x.da);
            crate::raw_xic_cmd::hr_param(&mut o, x);
            o.raw(",\"ion\":").opt(k.mz).raw(if k.points {
                ",\"points\":true"
            } else {
                ",\"points\":false"
            });
            let t = &x.t;
            o.raw(",\"set\":{\"min_sn\":")
                .num(t.min_sn)
                .raw(",\"min_points\":")
                .int(t.min_points as i64)
                .raw(",\"alpha\":")
                .num(t.alpha)
                .raw(",\"side_min\":")
                .num(t.side_min)
                .raw(",\"gap_min\":")
                .num(t.gap_min)
                .raw("}}")
        }
        None => o.raw("null"),
    };
    asked::find_checks_json(&mut o, k);
    o.raw(",\"limit\":").int(a.limit as i64).raw("}");
    o.0
}

/// `{"file":..,"sample":..,` in front of the members of `obj` (a JSON object).
fn tagged(name: &str, sid: &str, obj: &str) -> String {
    format!("{{\"file\":{},\"sample\":{sid},{}", jstr(name), &obj[1..])
}

/// The entry, summary, rows, provenance file, warnings, choices and the note of the sample.
type One = (
    String,
    String,
    Vec<String>,
    String,
    Vec<String>,
    Vec<String>,
    String,
);

fn one(f: &Path, sample: Option<u32>, a: &Ms2Ask) -> Result<One> {
    extract::with_tmp("raw", |tmp| {
        let seen = crate::partial_read::count();
        let mut s = extract::open_sample(f, sample, tmp)?;
        s.routes.pol = a.pol;
        let mut ask = a.clone();
        if let (Some(r), Some(pd)) = (&a.reference, ask.ask.parent.as_mut()) {
            // the scans a reference run already fragmented are not searched: what is left is new
            pd.seen = asked::reference_seen(r, a.pol)?;
        }
        let a = &ask;
        // `checks` is the route `/api/rawchecks` (the lazy `raw` module on the site), not `raw_ms2`
        let out = if a.ask.op == mzlab_core::rawms2::Op::Checks {
            s.routes.ms2_checks(&a.ask)?
        } else {
            s.routes.raw_ms2(&a.ask)?
        };
        let sha = s
            .routes
            .idx
            .source
            .get("sha256")
            .and_then(|v| v.str())
            .unwrap_or("")
            .to_string();
        let size = std::fs::metadata(f)
            .ok()
            .filter(|m| m.is_file())
            .map(|m| m.len());
        let sid = s.sample.map_or("null".into(), |i| i.to_string());
        let sname = s
            .listing
            .iter()
            .find(|l| Some(l.0) == s.sample)
            .map_or(s.name.clone(), |l| l.1.clone());
        let entry = entry_json(
            &s.name,
            &s.container,
            &sha,
            size,
            &sid,
            &sname,
            &out.members,
        );
        let mut warnings = Vec::new();
        warnings_of(&s.name, s.sample, &out.members, &mut warnings);
        partial_warnings(seen, &s.name, s.sample, &mut warnings);
        let mut choices = choices_of(
            &s.name,
            &sid,
            sample.is_none() && s.sample.is_some(),
            &out.members,
            2,
            false,
        );
        let tol = parse(format!("{{{}}}", out.members).as_bytes())
            .ok()
            .and_then(|v| {
                v.get("tolerance").map(|t| {
                    let mut o = Out::default();
                    mzlab_core::json::write_value(&mut o, t);
                    o.0
                })
            })
            .unwrap_or_else(|| "null".into());
        choices.push(choice(
            &format!("tolerance {}", s.name),
            &tol,
            "the precursor (for find, the fragment) tolerance: --tol or --ppm when given, else 10 ppm when the analyzer of the MS2 scans is high resolution (Orbitrap, FT, TOF), else 0.5 Da",
        ));
        Ok((
            entry,
            tagged(&s.name, &sid, &out.summary),
            out.rows.iter().map(|r| tagged(&s.name, &sid, r)).collect(),
            prov_file(&s.name, &sha, size, s.sample),
            warnings,
            choices,
            s.note,
        ))
    })
}

/// What the files answered, in their order: entries, summaries, rows, provenance files, warnings, choices, notes; `bad` when one could not be read.
#[derive(Default)]
struct Gathered {
    entries: Vec<String>,
    summaries: Vec<String>,
    rows: Vec<String>,
    provs: Vec<String>,
    warnings: Vec<String>,
    choices: Vec<String>,
    notes: String,
    bad: bool,
    /// The keys of the groups of each file that answered, by its place in the entries (`op=parent`).
    keys: Vec<(usize, union::Keys)>,
    /// The key `union` of the document (several files of `op=parent`), empty otherwise.
    union: String,
}

/// Each file through `one` (several only for `find`, as `raw xic`); a file that cannot be read keeps its place with an `error` entry, a
/// whole-run failure ends the command.
fn gather(p: &Parsed, a: &Ms2Ask) -> std::result::Result<Gathered, Outcome> {
    let mut g = Gathered::default();
    for f in &a.files {
        let sample = p.sample(f).map_err(|m| Outcome::fail(&m))?;
        match one(f, sample, a) {
            Ok((e, s, r, pv, w, c, n)) => {
                union::collect(&mut g.keys, g.entries.len(), a.ask.op, &e, &r);
                g.entries.push(e);
                g.summaries.push(s);
                g.rows.extend(r);
                g.provs.push(pv);
                g.warnings.extend(w);
                g.choices.extend(c);
                g.notes += &n;
            }
            Err(e) if whole_run(&e) => return Err(crate::sample_select::fail(&e)),
            Err(e) => {
                g.bad = true;
                g.entries.push(error_entry(f, &e, "raw ms2"));
            }
        }
    }
    g.union = union::part(&a.ask, g.entries.len(), &g.keys).map_err(|e| Outcome::fail_error(&e))?;
    Ok(g)
}

fn run_op(op: &str, args: Vec<String>) -> Outcome {
    let command: Vec<String> = ["mzlab-cli", "raw", "ms2", op]
        .iter()
        .map(|s| s.to_string())
        .chain(args.iter().cloned())
        .collect();
    let valued = [
        "--rt",
        "--tol",
        "--ppm",
        "--precursor",
        "--ce",
        "--top",
        "--bin",
        "--product",
        "--da",
        "--ion",
        "--loss",
        "--formula",
        "--at",
        "--set",
        "--polarity",
        "--sample",
        "--limit",
        "--out",
        "--parent",
        "--ions",
        "--alpha",
        "--min-rel",
        "--reference",
    ];
    let p = match extract::parse(args, &valued, &["--dry-run", "--points"]) {
        Ok(Some(p)) => p,
        Ok(None) => return Outcome::ok(format!("{MS2_HELP}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    if let Err(e) = check_flags(op, &p) {
        return Outcome::fail(&e);
    }
    let a = match ask_of(op, &p) {
        Ok(a) => a,
        // the key is the one the site gives for the same question
        Err(e) if op == "xic" && p.get("--rt").is_none() => {
            return Outcome::fail_error(&e).with_hint("raw ms2 xic needs --rt A,B")
        }
        Err(e) => return Outcome::fail_error(&e),
    };
    if let Some(e) = missing(&a.files) {
        return crate::sample_select::fail(&e);
    }
    let params = params_json(op, &p, &a);
    if p.flag("--dry-run") {
        return plan_of(&p, &a.files, "raw ms2", &params);
    }
    let g = match gather(&p, &a) {
        Ok(g) => g,
        Err(o) => return o,
    };
    let (mut rows, bad) = (g.rows, g.bad);
    let n_total = rows.len();
    let truncated = n_total > a.limit;
    rows.truncate(a.limit);
    let text = format!(
        "{{\"schema\":\"raw-ms2/1\",\"query\":{params},\"files\":[{}],\"summary\":[{}],\"rows\":[{}],{}\"n_total\":{n_total},\"limit\":{},\"truncated\":{truncated},\"warnings\":[{}],{}}}\n",
        g.entries.join(","),
        g.summaries.join(","),
        rows.join(","),
        g.union,
        a.limit,
        g.warnings.join(","),
        provenance(&command, &g.provs, &params, &g.choices)
    );
    let mut o = crate::emit(text, &p.out());
    if o.code == 0 {
        o.stderr = g.notes;
        if bad {
            o.code = crate::exit::DATA;
        }
    }
    o
}

/// `raw ms2 OP FILE ...`: the operation is the first word.
pub fn ms2_run(args: Vec<String>) -> Outcome {
    match args.first().map(String::as_str) {
        Some(op @ ("list" | "spectrum" | "xic" | "find" | "checks" | "parent")) => {
            let op = op.to_string();
            run_op(&op, args[1..].to_vec())
        }
        None | Some("-h" | "--help") => Outcome::ok(format!("{MS2_HELP}\n").into_bytes()),
        Some(w) => Outcome::fail_error(&Error::new("err.cli.rawms2.op").with("value", w)),
    }
}

#[cfg(test)]
#[path = "raw_ms2_parent_cmd_tests.rs"]
pub(crate) mod parent_tests;
#[cfg(test)]
#[path = "raw_ms2_cmd_tests.rs"]
pub(crate) mod tests;
