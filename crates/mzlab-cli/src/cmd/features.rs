//! `features`: the feature table of LC-MS files as CSV; the arguments are parsed here.

use super::Entry;
use crate::{features_full, features_plan_of, Outcome};
use std::path::PathBuf;

// declared here, not in lib.rs, which is at its line limit
#[path = "../features_params_check.rs"]
mod params_check;
#[path = "../table_card_cmd.rs"]
mod table_card_cmd;
pub(crate) use table_card_cmd::card_docs_of;
#[path = "../table_attrib_cmd.rs"]
mod table_attrib_cmd;
#[path = "../table_diff_cmd.rs"]
mod table_diff_cmd;
#[path = "../table_evidence_cmd.rs"]
mod table_evidence_cmd;
#[path = "../table_kinetics_cmd.rs"]
mod table_kinetics_cmd;
#[path = "../table_long_cmd.rs"]
mod table_long_cmd;
#[path = "../table_mobility_cmd.rs"]
mod table_mobility_cmd;
#[path = "../table_parent_msn_cmd.rs"]
mod table_parent_msn_cmd;
#[path = "../table_polpair_cmd.rs"]
mod table_polpair_cmd;
#[path = "../table_products_cmd.rs"]
mod table_products_cmd;
#[path = "../table_qc_cmd.rs"]
mod table_qc_cmd;
#[path = "../table_row_cmd.rs"]
mod table_row_cmd;
pub(crate) use table_products_cmd::answer as products_answer;
pub(crate) use table_row_cmd::samples_of;
#[path = "../table_slots_cmd.rs"]
mod table_slots_cmd;
#[path = "../table_spectra_cmd.rs"]
mod table_spectra_cmd;
#[path = "../table_tag_cmd.rs"]
mod table_tag_cmd;
#[path = "../table_uv_cmd.rs"]
mod table_uv_cmd;

struct Args {
    files: Vec<PathBuf>,
    out: Option<PathBuf>,
    /// `--notes`: where `features-notes/1` goes; without it, beside `--out`
    notes: Option<PathBuf>,
    params: String,
    /// `--sample`: the ids to take of every file with several samples
    sample: Option<Vec<u32>>,
    /// `--centroid auto|on|off`: whether profile scans at unit resolution are centroided before detection
    centroid: Option<String>,
    /// `--mz-offset DA|auto:MZ[@RT]`: the instrument's m/z offset, applied per file before the grouping (`mz_offset` of `features.align`)
    mz_offset: Option<String>,
    /// `--rt-ref MZ@RT[:S]`: the internal reference ion whose apex shifts each file's RT before the grouping (`rt_ref` of `features.align`)
    rt_ref: Option<String>,
    /// `--report`: where `features-report/1` goes
    report: Option<PathBuf>,
    /// `--dry-run`: print `features-plan/1`, detect nothing, write nothing
    dry_run: bool,
}

fn parse(mut a: impl Iterator<Item = String>) -> std::result::Result<Option<Args>, String> {
    let mut r = Args {
        files: Vec::new(),
        out: None,
        notes: None,
        params: String::new(),
        sample: None,
        centroid: None,
        mz_offset: None,
        rt_ref: None,
        report: None,
        dry_run: false,
    };
    let mut set = false;
    while let Some(x) = a.next() {
        let mut value = |what: &str| a.next().ok_or(format!("{x} needs {what}"));
        match x.as_str() {
            "--help" | "-h" => return Ok(None),
            "--out" => r.out = Some(value("a path")?.into()),
            "--notes" => r.notes = Some(value("a path")?.into()),
            "--report" => r.report = Some(value("a path")?.into()),
            "--dry-run" => r.dry_run = true,
            "--centroid" => {
                r.centroid = match value("auto, on or off")?.as_str() {
                    m @ ("auto" | "on" | "off") => Some(m.to_string()),
                    m => return Err(format!("unknown --centroid mode {m}: use auto, on or off")),
                }
            }
            "--mz-offset" => {
                let t = value("DA or auto:MZ[@RT]")?;
                crate::mz_offset::check(&t)?;
                r.mz_offset = Some(t);
            }
            "--rt-ref" => {
                let t = value("MZ@RT[:S]")?;
                mzlab_core::rtref::Spec::parse(&t)
                    .map_err(|e| crate::error_text::human_error(&e))?;
                r.rt_ref = Some(t);
            }
            "--preset" | "--params" if set => {
                return Err("use --preset or --params, not both".into())
            }
            "--preset" => {
                r.params = match value("auto, pos or neg")?.as_str() {
                    "auto" => String::new(),
                    "pos" => "{\"polarity\":1}".into(),
                    "neg" => "{\"polarity\":-1}".into(),
                    p => return Err(format!("unknown preset {p}")),
                };
                set = true;
            }
            "--sample" => {
                r.sample = Some(
                    crate::sample_select::parse(&value("a list such as 1,3,5")?)
                        .map_err(|e| crate::error_text::human_error(&e))?,
                )
            }
            "--params" => {
                let p = value("a JSON file")?;
                r.params = std::fs::read_to_string(&p).map_err(|e| format!("{p}: {e}"))?;
                crate::error_text::refuse_blank(&p, &r.params)?;
                params_check::check(&p, &r.params)?;
                set = true;
            }
            s if s.starts_with("--") => return Err(format!("unknown option {s}")),
            _ => r.files.push(x.into()),
        }
    }
    if r.files.is_empty() {
        return Err("no input file".into());
    }
    Ok(Some(r))
}

/// The files and the labels of the series (`sample_members`): with `--sample`, one member per chosen sample of a file with several; without it, a file with several
/// samples is its first sample and the output says how to choose.
fn expand(a: &Args) -> mzlab_core::error::Result<(Vec<PathBuf>, Vec<String>, String)> {
    let Some(want) = &a.sample else {
        let notes = a
            .files
            .iter()
            .map(|f| {
                crate::sample_select::members::first_sample_note(f, "note.features.firstSample")
            })
            .collect();
        return Ok(twins(
            a.files.clone(),
            vec![String::new(); a.files.len()],
            notes,
        ));
    };
    let m = crate::sample_select::members::expand(&a.files, want)?;
    let notes = crate::sample_select::members::notes(&m);
    Ok(twins(
        m.iter().map(|x| x.path.clone()).collect(),
        m.into_iter().map(|x| x.label).collect(),
        notes,
    ))
}

/// Files of one name in different folders: every later one gets a label with its folder (`members::told_apart`) and a note, so no two columns share a name.
fn twins(
    files: Vec<PathBuf>,
    mut labels: Vec<String>,
    mut notes: String,
) -> (Vec<PathBuf>, Vec<String>, String) {
    let named: Vec<String> = files
        .iter()
        .zip(&labels)
        .map(|(f, l)| match crate::flow_set::split_sample(l) {
            (column, Some(_)) => column.to_string(),
            _ => f
                .file_name()
                .map_or(String::new(), |n| n.to_string_lossy().into_owned()),
        })
        .collect();
    let apart = crate::sample_select::members::told_apart(&files, named.clone());
    for (k, (new, old)) in apart.into_iter().zip(named).enumerate() {
        if new == old || !labels[k].is_empty() {
            continue;
        }
        let said = crate::convert::Notice {
            key: "note.features.columnTwin",
            params: vec![
                ("column", new.clone()),
                ("file", files[k].display().to_string()),
            ],
        };
        notes += &format!("note: {}\n", crate::error_text::warning(&said));
        labels[k] = new;
    }
    (files, labels, notes)
}

/// `params` (the JSON text of the recipe, empty for the defaults) with the string key `key` set to `mode` (`--centroid`, `--mz-offset`).
fn with_key(params: &str, key: &str, mode: Option<&str>) -> String {
    use mzlab_core::json::{parse, Value};
    let Some(mode) = mode else {
        return params.to_string();
    };
    let mut fields = match parse(params.as_bytes()) {
        Ok(Value::Obj(f)) => f,
        _ => Vec::new(),
    };
    fields.retain(|(k, _)| k != key);
    fields.push((key.into(), Value::Str(mode.into())));
    mzlab_core::flow::value_text(&Value::Obj(fields))
}

/// Where `features-notes/1` goes: the `--notes` path, else beside `--out`: `features-notes.json` in a folder, `NAME.notes.json` beside `NAME.csv`.
fn notes_target(a: &Args) -> Option<PathBuf> {
    if let Some(n) = &a.notes {
        return Some(n.clone());
    }
    let out = a.out.as_ref()?;
    Some(if out.is_dir() {
        out.join("features-notes.json")
    } else {
        out.with_extension("notes.json")
    })
}

/// The notes of the series (`features-notes/1`, kept in `tmp` next to the first index) are copied to `--notes` or beside `--out`; with neither they
/// stay on stderr.
fn keep_notes(a: &Args, tmp: &std::path::Path) -> std::result::Result<(), Outcome> {
    let Some(to) = notes_target(a) else {
        return Ok(());
    };
    // written by `features_note::report` next to `0.mzidx`; a run that failed has none and reports its own error
    match std::fs::read(tmp.join("0.notes.json")).and_then(|b| crate::emit::write_whole(&to, &b)) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(out_failure(&to, &e)),
    }
}

/// `--out results/` names a folder: made before the work, so a path that cannot be used fails at once.
fn make_folder(a: &Args) -> std::result::Result<(), Outcome> {
    match &a.out {
        Some(p) if !a.dry_run && p.to_string_lossy().ends_with(std::path::is_separator) => {
            std::fs::create_dir_all(p).map_err(|e| out_failure(p, &e))
        }
        _ => Ok(()),
    }
}

/// `mzlab-cli features ...`: the feature table in CSV on the standard output or at `--out`.
fn run(args: Vec<String>) -> Outcome {
    let a = match parse(args.into_iter()) {
        Ok(Some(a)) => a,
        Ok(None) => return super::features_help(),
        Err(e) => return Outcome::fail(&e),
    };
    if let Err(o) = make_folder(&a) {
        return o;
    }
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let k = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tmp = std::env::temp_dir().join(format!("mzlab-cli-{}-feat{k}", std::process::id()));
    let mut said = String::new();
    let r = std::fs::create_dir_all(&tmp)
        .map_err(crate::io)
        .and_then(|_| expand(&a))
        .and_then(|(files, labels, notes)| {
            said = notes;
            let params = with_key(&a.params, "centroid", a.centroid.as_deref());
            let params = with_key(&params, "mz_offset", a.mz_offset.as_deref());
            let params = with_key(&params, "rt_ref", a.rt_ref.as_deref());
            if a.dry_run {
                return features_plan_of(&files, &labels, &params, &tmp)
                    .map(|p| (p, String::new()));
            }
            features_full(&files, &labels, &params, &tmp)
        });
    let notes = keep_notes(&a, &tmp);
    let _ = std::fs::remove_dir_all(&tmp);
    let (csv, report) = match r {
        Ok(c) => c,
        Err(e) if e.key.starts_with("err.sample.") => return crate::sample_select::fail(&e),
        // a file that cannot be listed is a data error (1) with its own message, not a usage error
        Err(e) => return Outcome::fail_error(&e),
    };
    if a.dry_run {
        // the plan is the only output: nothing is written, not even the notes of the indexes
        let mut plan = Outcome::ok(csv.into_bytes());
        plan.stderr += &said;
        return plan;
    }
    if let Err(o) = notes {
        return o;
    }
    // the CSV first, then the report: a report that cannot be written (exit 6) leaves the CSV where `--out` or the standard output put it
    if csv.lines().nth(1).is_none() {
        said += "note: no feature was found: the table has a header and no rows\n";
    }
    let mut done = match &a.out {
        None => Outcome::ok(csv.into_bytes()),
        Some(p) => {
            let to = if p.is_dir() {
                p.join("features.csv")
            } else {
                p.clone()
            };
            if let Err(e) = crate::emit::write_whole(&to, csv.as_bytes()) {
                return out_failure(&to, &e);
            }
            Outcome::ok(Vec::new())
        }
    };
    done.stderr += &said;
    if let Some(p) = &a.report {
        let to = if p.is_dir() {
            p.join("features-report.json")
        } else {
            p.clone()
        };
        if let Err(e) = crate::emit::write_whole(&to, report.as_bytes()) {
            let mut failed = out_failure(&to, &e);
            failed.stdout = std::mem::take(&mut done.stdout);
            return failed;
        }
    }
    done
}

/// A file that cannot be written: `err.cli.out`, exit 6.
fn out_failure(to: &std::path::Path, e: &std::io::Error) -> Outcome {
    Outcome::fail_error(
        &mzlab_core::error::Error::new("err.cli.out")
            .with("path", to.display())
            .with("detail", e),
    )
}

pub(crate) static TABLE: &[Entry] = &[Entry::new(
    "features",
    "mzlab-cli features FILE... [--sample LIST] [--centroid auto|on|off] [--mz-offset OFF] [--rt-ref MZ@RT[:S]] [--report PATH] [--dry-run] [--out PATH] [--notes PATH] [--preset auto|pos|neg | --params FILE.json]   feature table",
    run,
), crate::plain::table_check_cmd::ENTRY, Entry::new(
    "table compare",
    "mzlab-cli table compare TABLE [--ref SEL] [--blank SEL] [--samples S.json] [--quantity area|height] [--factor F] [--pseudocount auto|noise|median|N] [--index LIST] [--format json|csv] [--json] [--dry-run] [--out PATH]   vs reference",
    crate::table_compare_cmd::run,
)
.schema("compare/1")
.exits(&[0, 2, 4, 5, 6]),
Entry::new(
    "table pfas",
    "mzlab-cli table pfas TABLE [--ms2 FILE...] [--set N=V...] [--json] [--dry-run] [--out PATH]   PFAS evidence",
    crate::table_pfas_cmd::run,
)
.schema("pfas/1")
.exits(&[0, 1, 2, 4, 6]),
Entry::new(
    "table row",
    "mzlab-cli table row TABLE.mzfeat (--id N|LIST|all | --mz VALUE) [--rt MIN] [--samples S.json] [--links F] [--traces --index DIR] [--ppm P] [--dry-run] [--out PATH]   row, ions, XIC, MS1, MS2",
    table_row_cmd::run,
)
.schema("row/2")
.exits(&[0, 2, 3, 4, 5, 6]),
Entry::new(
    "table slots",
    "mzlab-cli table slots TABLE.mzfeat --id N [--links F] [--pillars F]   slots",
    table_slots_cmd::run,
)
.schema("feature-slots/1")
.exits(&[0, 2, 3, 4, 5, 6]),
table_card_cmd::ENTRY,
table_tag_cmd::ENTRY,
table_mobility_cmd::ENTRY,
table_attrib_cmd::ENTRY, table_spectra_cmd::ENTRY,
table_long_cmd::ENTRY, table_products_cmd::ENTRY, table_evidence_cmd::ENTRY, table_qc_cmd::ENTRY,
Entry::new(
    "table kinetics",
    "mzlab-cli table kinetics TABLE.mzfeat --id N   feature over time",
    table_kinetics_cmd::run,
)
.schema("kin-series/1")
.exits(&[0, 2, 4, 5, 6]),
Entry::new("table uv", "mzlab-cli table uv TABLE.mzfeat --id N --pda FILE [--blank FILE] [--delay MIN]   row UV spectrum", table_uv_cmd::run)
.schema("feature-uv/1").exits(&[0, 1, 2, 4, 5, 6]),
Entry::new("table pair", "mzlab-cli table pair POS.csv NEG.csv [--set N=V...] [--json] [--out PATH]   polarity pairs", crate::table_compare_cmd::pair::run_cmd).schema("pair/1").exits(&[0, 2, 3, 4, 6]),
Entry::new("table parent-msn", "mzlab-cli table parent-msn TABLE.mzfeat [--level N]   MSn spectra of the parent from its infusion files", table_parent_msn_cmd::run).schema("parentmsn/1").exits(&[0, 2, 4, 6]),
Entry::new("table polpair", "mzlab-cli table polpair POS.mzfeat NEG.mzfeat [--set N=V...]   ESI+/ESI- pairs", table_polpair_cmd::run).schema("polpair/1").exits(&[0, 1, 2, 4, 6]),
Entry::new("table diff", "mzlab-cli table diff FILE_A FILE_B [--samples F] [--set N=V...] [--format json|csv]   two tables by row", table_diff_cmd::run).schema("tablediff/1"),
Entry::new(
    "quant targets",
    "mzlab-cli quant targets --targets FILE|- INPUT... [--da D] [--min-sn N] [--offset 0|DA|auto|auto:MZ[@RT]] [--blank-pattern GLOBS] [--standards GLOBS] [--rt-ref off|auto|ID[@RT]] [--sample LIST] [--set N=V...] [--log PATH] [--format csv|json] [--json] [--dry-run] [--out PATH] [--workers N]   targets per file",
    crate::quant_targets_cmd::run,
)
.schema("quant-targets/1")
.exits(&[0, 2, 4, 6]),
Entry::new(
    "quant union",
    "mzlab-cli quant union TABLE.csv... ...   series as targets",
    crate::quant_union_cmd::run,
)
.schema("union/1")
.exits(&[0, 2, 3, 4, 6]),
Entry::new(
    "estimate",
    "mzlab-cli estimate FILE... [--axis da|ppm] [--polarity +|-] [--emit-set PLAN.json] [--out PATH]   parameters",
    crate::estimate_cmd::run,
)
.schema("estimate/1")
.exits(&[0, 1, 2, 3, 4, 5, 6])];
