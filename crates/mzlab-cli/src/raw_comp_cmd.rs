//! `mzlab-cli raw companions FILE... --mz M --rt A,B` (`raw-companions/1`, `docs/agenti/raw-access.md`): which other whole masses rise and fall with M?
//! The members and the `result` come from `mzlab_core::rawcomp` (the `/api/rawcomp` route the app and the site answer), so their bytes are the route's;
//! this file reads the flags and the `--list`, opens the samples, adds the cross-file table (`across`), the warnings and the `provenance`.

use std::path::{Path, PathBuf};

use mzlab_core::error::{Error, Result};
use mzlab_core::json::{parse, Out};
use mzlab_core::massdiff;
use mzlab_core::rawcomp::Ask;
use mzlab_core::rawcomp_found::{across, Nets};
use mzlab_core::routes::Query;

use crate::extract::{self, jstr, Parsed};
use crate::raw_cmd::{
    choice, error_entry, missing, partial_warnings, prov_file, provenance, warnings_of, whole_run,
};
use crate::raw_plan::plan_of;
use crate::raw_xic_ask::enc;
use crate::raw_xic_cmd::{choices_of, entry_json};
use crate::Outcome;

pub const COMP_HELP: &str = "mzlab-cli raw companions: which other masses rise and fall with this one? For every whole mass of the range (default M - 100 to
2M + 50) the trace over the peak region of M is correlated with M's (pointwise Pearson r), its apex compared with M's (scans) and its net ion counts tested
against the Currie L_D (the sides subtracted, as raw xic). JSON (raw-companions/1): per file a `result` with the kept rows: `companion` (r >= min_r, apex
within max_shift_scans, net >= L_D), `weak` (r >= weak_r, apex within the limit, net > 0); every other bin is dropped and counted. Each row names every
relation of the mass-difference table that fits (`relation_set`: isotopes, adducts of [M+H]+, dimers, in-source losses; `relation` is the one name, or
ambiguous, or unknown). An ion at M+1 under iso_min_corr is never an isotope. With several files `across`: per kept mass the Pearson of its net counts
with M's over the files where M is a peak (at least 3). Nothing is merged or removed.

usage: mzlab-cli raw companions FILE... --mz M --rt A,B [--mz-range LO,HI] [--list PATH] [--ms-level N] [--polarity +|-]
                                [--mz-offset DA|auto:MZ[@RT]] [--set NAME=VALUE,...] [--sample ID] [--limit N] [--dry-run] [--out PATH]

  --mz M      the ion; its bin is round(M), each bin +-0.5 Da   --rt A,B  the window, min; the peak of M inside it is the region
  --mz-range  the whole masses searched (at most 1500)          --limit N rows per file (default 50, 0 = all; `n_rows`, `truncated`)
  --list PATH a liste/1 of kind transformations (JSON or CSV: name;delta, a formula change; a negative change is a loss): it replaces the adducts and
              losses of the table (isotopes and dimers stay). The ESI- table (Cl, formate, acetate, 2M+1) is used with
              --polarity -, or when every scan is negative. An EI file (GC-MS, by its scan filters) has isotopes and losses only
  --set       min_r=0.8, weak_r=0.6, max_shift_scans=1, iso_min_corr=0.5, min_sn, min_points, alpha, side_min, gap_min (as raw xic)
  --dry-run   the resolved query and each file with its cache status (raw-plan/1); reads no peak
exit 0 answered (any verdict), 1 a file could not be read (its entry has `error`), 2 usage, 4 a file is missing, 5 unknown sample, 6 --out not writable";

const SET_KEYS: &[&str] = &[
    "min_r",
    "weak_r",
    "max_shift_scans",
    "iso_min_corr",
    "min_sn",
    "min_points",
    "alpha",
    "side_min",
    "gap_min",
];

pub(crate) struct CompAsk {
    files: Vec<PathBuf>,
    ask: Ask,
    pol: Option<i8>,
    /// The `--list` path and the SHA-256 of its bytes.
    list: Option<(String, String)>,
}

/// The `rel=` text of a `--list` file: a `liste/1` JSON, or a CSV of kind transformations read by the list reader of the site.
fn list_rel(path: &str) -> std::result::Result<(String, String), Error> {
    let bytes =
        std::fs::read(path).map_err(|_| Error::new("err.cli.rawcomp.list").with("path", path))?;
    let text = String::from_utf8_lossy(&bytes).to_string();
    let json = if text.trim_start().starts_with('{') {
        text
    } else {
        let l = mzlab_feat::lists::from_csv(mzlab_feat::lists::Kind::Transformations, &text)
            .map_err(|e| {
                Error::new("err.raw.companions.list").with(
                    "item",
                    e.first()
                        .map_or(String::new(), |r| format!("line {}: {}", r.line, r.detail)),
                )
            })?;
        mzlab_feat::lists::to_json(&l)
    };
    let rels = massdiff::from_liste(&json)?;
    Ok((
        massdiff::rel_text(&rels),
        mzlab_core::budget::sha256_hex(&bytes),
    ))
}

fn comp_ask_of(p: &Parsed) -> std::result::Result<CompAsk, Error> {
    let files: Vec<PathBuf> = p.pos.iter().map(PathBuf::from).collect();
    if files.is_empty() {
        return Err(Error::new("err.cli.rawcomp.needsFile"));
    }
    let mz = p
        .get("--mz")
        .ok_or_else(|| Error::new("err.cli.rawcomp.needsMz"))?;
    let rt = p
        .get("--rt")
        .ok_or_else(|| Error::new("err.cli.rawcomp.needsRt"))?;
    let mut query = format!("mz={}&rt={}", enc(mz), enc(rt));
    for (flag, key) in [
        ("--mz-range", "mz_range"),
        ("--ms-level", "ms_level"),
        ("--mz-offset", "mz_offset"),
    ] {
        if let Some(v) = p.get(flag) {
            query += &format!("&{key}={}", enc(v));
        }
    }
    let list = match p.get("--list") {
        Some(path) => {
            let (rel, sha) = list_rel(path)?;
            query += &format!("&rel={}", enc(&rel));
            Some((path.to_string(), sha))
        }
        None => None,
    };
    for (k, v) in crate::raw_plan::set_of(p, "err.cli.rawcomp.set", SET_KEYS, Vec::new())? {
        query += &format!("&{k}={}", enc(&v));
    }
    let pol = match p.get("--polarity") {
        None => None,
        Some("+") => Some(1),
        Some("-") => Some(-1),
        Some(v) => return Err(Error::new("err.cli.rawcomp.polarity").with("value", v)),
    };
    if let Some(v) = p.get("--limit") {
        v.parse::<usize>()
            .map_err(|_| Error::new("err.cli.rawcomp.limit").with("value", v))?;
        query += &format!("&limit={v}");
    }
    // the route reads the same text, so a value the site would refuse is refused here before any file is opened
    let ask = Ask::of(&Query::parse(&query))?;
    Ok(CompAsk {
        files,
        ask,
        pol,
        list,
    })
}

struct Answer {
    entry: String,
    result: String,
    prov: String,
    warnings: Vec<String>,
    choices: Vec<String>,
    nets: Nets,
    kept: Vec<i64>,
}

/// `{"file":..,"sample":..,` in front of the members of `obj` (a JSON object): the bytes after it are the route's.
fn tagged(name: &str, sid: &str, obj: &str) -> String {
    format!("{{\"file\":{},\"sample\":{sid},{}", jstr(name), &obj[1..])
}

fn flag_warnings(file: &str, sample: Option<u32>, result: &str) -> Vec<String> {
    let Ok(v) = parse(result.as_bytes()) else {
        return Vec::new();
    };
    let flags: Vec<&str> = v
        .get("flags")
        .map(|f| f.arr().iter().filter_map(|x| x.str()).collect())
        .unwrap_or_default();
    let key = |fl: &str| match fl {
        "no_peak_region" => Some("warn.raw.companions.noPeak"),
        "continuous_signal" => Some("warn.raw.companions.continuous"),
        "m_outside_range" => Some("warn.raw.companions.mOutside"),
        _ => None,
    };
    flags
        .into_iter()
        .filter_map(key)
        .map(|k| {
            let mut o = Out::default();
            o.raw("{\"key\":")
                .str(k)
                .raw(",\"params\":{\"file\":")
                .str(file);
            o.raw(",\"sample\":")
                .raw(&sample.map_or("null".into(), |s| s.to_string()))
                .raw("}}");
            o.0
        })
        .collect()
}

fn one(f: &Path, sample: Option<u32>, a: &CompAsk) -> Result<(Answer, String)> {
    extract::with_tmp("raw", |tmp| {
        let seen = crate::partial_read::count();
        let mut s = extract::open_sample(f, sample, tmp)?;
        s.routes.pol = a.pol;
        let out = s.routes.raw_companions(&a.ask)?;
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
        warnings.extend(flag_warnings(&s.name, s.sample, &out.result));
        let choices = choices_of(
            &s.name,
            &sid,
            sample.is_none() && s.sample.is_some(),
            &out.members,
            a.ask.level,
            false,
        );
        let result = tagged(&s.name, &sid, &out.result);
        let kept = out.nets.kept.clone();
        Ok((
            Answer {
                entry,
                result,
                prov: prov_file(&s.name, &sha, size, s.sample),
                warnings,
                choices,
                nets: out.nets,
                kept,
            },
            s.note,
        ))
    })
}

/// `provenance.params`: every value of the question with its default resolved.
fn params_json(p: &Parsed, a: &CompAsk) -> String {
    let k = &a.ask;
    let t = &k.p;
    let mut o = Out::default();
    o.raw("{\"mz\":")
        .num(k.mz)
        .raw(",\"rt\":")
        .floats(&[k.rt.0, k.rt.1]);
    o.raw(",\"mz_range\":[")
        .int(k.lo)
        .raw(",")
        .int(k.hi)
        .raw("]");
    o.raw(",\"list\":");
    match &a.list {
        Some((path, sha)) => o
            .raw("{\"path\":")
            .str(path)
            .raw(",\"sha256\":")
            .str(sha)
            .raw("}"),
        None => o.raw("null"),
    };
    o.raw(",\"bin\":\"nominal\",\"ms_level\":")
        .int(i64::from(k.level));
    o.raw(",\"polarity\":").raw(
        &a.pol
            .map_or("null".into(), |p| jstr(if p > 0 { "+" } else { "-" })),
    );
    o.raw(",\"mz_offset\":")
        .raw(&k.offset.map_or("null".into(), |s| jstr(&s.to_string())));
    o.raw(",\"sample\":")
        .raw(&p.get("--sample").map_or("null".into(), jstr));
    o.raw(",\"limit\":").int(k.limit as i64);
    o.raw(",\"set\":{");
    let vals = [
        t.min_r,
        t.weak_r,
        t.max_shift as f64,
        t.iso_min_corr,
        t.x.min_sn,
        t.x.min_points as f64,
        t.x.alpha,
        t.x.side_min,
        t.x.gap_min,
    ];
    for (i, (key, v)) in SET_KEYS.iter().zip(vals).enumerate() {
        o.raw(if i > 0 { "," } else { "" }).str(key).raw(":").num(v);
    }
    o.raw("}}");
    o.0
}

#[derive(Default)]
struct Gathered {
    entries: Vec<String>,
    results: Vec<String>,
    provs: Vec<String>,
    warnings: Vec<String>,
    choices: Vec<String>,
    nets: Vec<Nets>,
    kept: Vec<i64>,
    notes: String,
    bad: bool,
}

fn gather(p: &Parsed, a: &CompAsk) -> std::result::Result<Gathered, Outcome> {
    let mut g = Gathered::default();
    for f in &a.files {
        let sample = p.sample(f).map_err(|m| Outcome::fail(&m))?;
        match one(f, sample, a) {
            Ok((ans, note)) => {
                g.entries.push(ans.entry);
                g.results.push(ans.result);
                g.provs.push(ans.prov);
                g.warnings.extend(ans.warnings);
                g.choices.extend(ans.choices);
                g.nets.push(ans.nets);
                for b in ans.kept {
                    if !g.kept.contains(&b) {
                        g.kept.push(b);
                    }
                }
                g.notes += &note;
            }
            Err(e) if whole_run(&e) => return Err(crate::sample_select::fail(&e)),
            Err(e) => {
                g.bad = true;
                g.entries.push(error_entry(f, &e, "raw companions"));
            }
        }
    }
    g.kept.sort_unstable();
    Ok(g)
}

fn render(p: &Parsed, a: &CompAsk, command: &[String], mut g: Gathered) -> Outcome {
    if a.ask.range_default {
        g.choices.push(choice(
            "mz_range",
            &format!("[{},{}]", a.ask.lo, a.ask.hi),
            if a.ask.dimers() {
                "no --mz-range was given: M - 100 to 2M + 50 (whole masses), the dimers of M included"
            } else {
                "no --mz-range was given: the 1500 whole masses from M - 100, the dimers of M are beyond them"
            },
        ));
    }
    g.choices.push(choice(
        "relations",
        &jstr(if a.list.is_some() { "list" } else { "default" }),
        "isotopes and dimers always; the adducts and losses of --list, else the default table of the polarity (ESI- with --polarity - or when every scan is negative), shared with features.companions; no adducts and no dimers when the scan filters say EI",
    ));
    g.choices.push(choice(
        "region",
        "null",
        "the peak the integrator of `quant targets` finds on the trace of M inside --rt; the window itself when there is none (flag no_peak_region). r, the apex and the counts are read over its scans, the background on both sides (as raw xic)",
    ));
    let across = mzlab_core::rawcomp_json::across_json(&across(&g.nets, &g.kept));
    let params = params_json(p, a);
    let text = format!(
        "{{\"schema\":\"raw-companions/1\",\"query\":{params},\"files\":[{}],\"results\":[{}],\"across\":{across},\"warnings\":[{}],{}}}\n",
        g.entries.join(","),
        g.results.join(","),
        g.warnings.join(","),
        provenance(command, &g.provs, &params, &g.choices)
    );
    let mut o = crate::emit(text, &p.out());
    if o.code == 0 {
        o.stderr = g.notes;
        if g.bad {
            o.code = crate::exit::DATA;
        }
    }
    o
}

pub fn comp_run(args: Vec<String>) -> Outcome {
    let command: Vec<String> = ["mzlab-cli", "raw", "companions"]
        .iter()
        .map(|s| s.to_string())
        .chain(args.iter().cloned())
        .collect();
    let valued = [
        "--mz",
        "--rt",
        "--mz-range",
        "--list",
        "--ms-level",
        "--polarity",
        "--mz-offset",
        "--set",
        "--sample",
        "--limit",
        "--out",
    ];
    let p = match extract::parse(args, &valued, &["--dry-run"]) {
        Ok(Some(p)) => p,
        Ok(None) => return Outcome::ok(format!("{COMP_HELP}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    let a = match comp_ask_of(&p) {
        Ok(a) => a,
        Err(e) => return Outcome::fail_error(&e),
    };
    if let Some(e) = missing(&a.files) {
        return crate::sample_select::fail(&e);
    }
    if p.flag("--dry-run") {
        return plan_of(&p, &a.files, "raw companions", &params_json(&p, &a));
    }
    match gather(&p, &a) {
        Ok(g) => render(&p, &a, &command, g),
        Err(o) => o,
    }
}

#[cfg(test)]
#[path = "raw_comp_cmd_tests.rs"]
mod tests;
