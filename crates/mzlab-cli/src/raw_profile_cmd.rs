//! `mzlab-cli raw profile FILE... --mz M --rt A,B --samples PATH [--quantity area|height]` (`raw-profile/1`, `docs/agenti/raw-profile.md`): how a mass
//! changes with time in each series. The rows are those of `raw xic` (its `gather`, never measured again); the order, the series and the shape
//! class come from `mzlab_core::rawprofile::profile`, the function the app (op `rawprofile`) and the lazy `.wasm` `rawprofile` call.

use mzlab_core::error::Error;
use mzlab_core::json::{parse, Out};
use mzlab_core::rawprofile::{profile, Ask, In, SCHEMA};
use mzlab_core::routes::Query;

use crate::extract::{self, jstr};
use crate::raw_cmd::{missing, provenance};
use crate::raw_plan::plan_of;
use crate::raw_xic_ask::{enc, xic_ask_of};
use crate::raw_xic_cmd::{gather, params_json};
use crate::Outcome;

pub const PROFILE_HELP: &str = "mzlab-cli raw profile: how does this mass change with time in each series? JSON (raw-profile/1): the `raw xic` row of each file
(verdict, value, sigma, upper limit of a `nothing`) ordered by the time of `samples/1`, and per series its `shape` (absent, sporadic, flat, rise,
decay, rise_fall, irregular) with the numbers and thresholds that decided it (`shape_rule`). Blanks, washes and darks are series of their own.

usage: mzlab-cli raw profile FILE... --mz M --rt A,B --samples PATH [--quantity area|height] [--da D] [--ms-level N] [--polarity +|-] [--mz-offset DA|auto:MZ[@RT]] [--set NAME=VALUE,...] [--sample ID] [--figure PATH] [--dry-run] [--out PATH]

  --mz M         one mass (the window of raw xic: +-D Da, default 0.5)
  --samples PATH a samples/1 document (sample table, sample import): role, series and time of each file; a file not in it, or
                 whose name fits several samples with no SHA-256 to tell them apart, is left out (warning)
  --quantity     area (default) or height: the value profiled; sigma (counts_sigma x ion quantum x scan time) and the upper limit are for area
  --set          the raw xic keys (min_sn, min_points, alpha, side_min, gap_min, min_half, max_fwhm, max_asym) and the shape thresholds:
                 rho_min=0.8 (|Spearman rho| of a rise or decay), end_frac=0.2 (the last value of a rise, the first of a decay, within this share of
                 the maximum), inner_frac=0.5 (both ends of a rise_fall under this share), flat_ratio=1.5 (max/min of a flat series, a peak at every point)
  --figure PATH  also write an SVG: one panel per series, the value against time with its sigma bar, the upper limit of a `nothing` as an open
                 mark, and the shape with its shape_rule as the panel title (`figure` in the answer: path, bytes, sha256)
  --dry-run      the resolved question and each file with its cache status (raw-plan/1); reads no peak
exit 0 answered, 1 a file could not be read (its entry has `error`), 2 usage, 4 a file or the samples document is missing, 5 unknown sample, 6 --out or --figure not writable";

/// The keys of `--set` that belong to the shape, not to `raw xic`.
const SHAPE_KEYS: &[&str] = &["rho_min", "end_frac", "inner_frac", "flat_ratio"];

/// The arguments of `raw xic` for the same files and mass, and the shape query (`Ask::of`).
fn split(p: &extract::Parsed, quantity: &str) -> (Vec<String>, String) {
    let mut xic: Vec<String> = p.pos.clone();
    for k in [
        "--mz",
        "--rt",
        "--da",
        "--ms-level",
        "--polarity",
        "--mz-offset",
        "--sample",
    ] {
        for v in p.all(k) {
            xic.extend([k.to_string(), v.to_string()]);
        }
    }
    let mut shape = vec![format!("quantity={}", enc(quantity))];
    for v in p.all("--set") {
        let (mine, other): (Vec<&str>, Vec<&str>) = v
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .partition(|i| {
                SHAPE_KEYS
                    .iter()
                    .any(|k| i.split_once('=').is_some_and(|(n, _)| n == *k))
            });
        shape.extend(mine.iter().map(|i| {
            let (k, v) = i.split_once('=').unwrap_or((i, ""));
            format!("{k}={}", enc(v))
        }));
        if !other.is_empty() {
            xic.extend(["--set".to_string(), other.join(",")]);
        }
    }
    (xic, shape.join("&"))
}

const VALUED: &[&str] = &[
    "--mz",
    "--rt",
    "--samples",
    "--quantity",
    "--da",
    "--ms-level",
    "--polarity",
    "--mz-offset",
    "--set",
    "--sample",
    "--figure",
    "--out",
];

/// The resolved question: the `raw xic` flags and question, the shape question, the samples and `query`.
struct Question {
    xp: extract::Parsed,
    a: crate::raw_xic_ask::XicAsk,
    ask: Ask,
    samples: Vec<mzlab_core::samples::Sample>,
    params: String,
}

/// Every flag checked before a file is read: a usage error is exit 2, a missing file or document exit 4.
fn question(p: &extract::Parsed) -> std::result::Result<Question, Outcome> {
    let fail = |e: &Error| Outcome::fail_error(e);
    let (xic_args, shape) = split(p, p.get("--quantity").unwrap_or("area"));
    let ask = Ask::of(&Query::parse(&shape)).map_err(|e| fail(&e))?;
    if let Some(m) = p.get("--mz").filter(|m| m.contains(',')) {
        return Err(fail(
            &Error::new("err.raw.profile.param")
                .with("name", "mz")
                .with("value", m),
        ));
    }
    let xp = match extract::parse(xic_args, VALUED, &[]) {
        Ok(Some(x)) => x,
        _ => return Err(fail(&Error::new("err.cli.rawxic.needsFile"))),
    };
    let a = xic_ask_of(&xp).map_err(|e| fail(&e))?;
    let sp = p
        .get("--samples")
        .map(std::path::PathBuf::from)
        .ok_or_else(|| fail(&Error::new("err.cli.rawprofile.needsSamples")))?;
    let all: Vec<std::path::PathBuf> = a.files.iter().cloned().chain([sp.clone()]).collect();
    if let Some(e) = missing(&all) {
        return Err(crate::sample_select::fail(&e));
    }
    let samples = std::fs::read(&sp)
        .map_err(|_| Error::new("error.badSamples"))
        .and_then(|b| mzlab_core::samples::from_json(&b))
        .map_err(|e| fail(&e))?;
    let mut q = Out::default();
    q.raw("{\"raw_xic\":").raw(&params_json(&xp, &a));
    q.raw(",\"samples\":").str(&sp.to_string_lossy());
    q.raw(",\"samples_digest\":")
        .str(&mzlab_core::samples::digest(&samples));
    q.raw(",\"quantity\":")
        .str(if ask.area { "area" } else { "height" });
    q.raw(",\"set\":").raw(&ask.json()).raw("}");
    Ok(Question {
        xp,
        a,
        ask,
        samples,
        params: q.0,
    })
}

/// `--figure PATH`: writes the SVG of the profile (the bytes of the route with `figure=1`) and gives the `"figure":{path, bytes, sha256},` member;
/// nothing without the flag. A path that cannot be written is `err.cli.out`, exit 6.
fn figure_member(fig: Option<&str>, body: &str) -> std::result::Result<String, Outcome> {
    let Some(path) = fig else {
        return Ok(String::new());
    };
    let svg = mzlab_core::rawprofile_fig::figure_text(&format!("{{{body}}}"))
        .map_err(|e| Outcome::fail_error(&e))?;
    crate::emit::write_whole(std::path::Path::new(path), svg.as_bytes()).map_err(|e| {
        Outcome::fail_error(
            &Error::new("err.cli.out")
                .with("path", path)
                .with("detail", e),
        )
    })?;
    let mut o = Out::default();
    o.raw("\"figure\":{\"path\":").str(path);
    o.raw(",\"bytes\":").int(svg.len() as i64);
    o.raw(",\"sha256\":")
        .str(&mzlab_core::budget::sha256_hex(svg.as_bytes()))
        .raw("},");
    Ok(o.0)
}

/// The `raw-profile/1` document: the `raw xic` entries, the profile of their rows, the warnings of both and the provenance.
fn answer(
    q: &Question,
    command: &[String],
    out: Option<std::path::PathBuf>,
    fig: Option<&str>,
) -> Outcome {
    let g = match gather(&q.xp, &q.a) {
        Ok(g) => g,
        Err(o) => return o,
    };
    let entries: Vec<_> = g
        .entries
        .iter()
        .filter_map(|e| parse(e.as_bytes()).ok())
        .filter(|e| e.get("error").is_none())
        .collect();
    let ins: Vec<In> = entries
        .iter()
        .zip(&g.per_file)
        .filter_map(|(e, (name, rows))| {
            let members = e.get("samples")?.at(0)?;
            Some(In {
                file: name,
                sha256: e.get("sha256").and_then(|h| h.str()),
                members,
                row: rows.first()?,
            })
        })
        .collect();
    let d = profile(&ins, &q.samples, &q.ask);
    let figure = match figure_member(fig, &d.body) {
        Ok(f) => f,
        Err(o) => return o,
    };
    let warnings: Vec<String> = g.warnings.iter().cloned().chain(d.warnings).collect();
    let text = format!(
        "{{\"schema\":{},\"query\":{},\"files\":[{}],{},\"warnings\":[{}],{}{}}}\n",
        jstr(SCHEMA),
        q.params,
        g.entries.join(","),
        d.body,
        warnings.join(","),
        figure,
        provenance(command, &g.provs, &q.params, &g.choices)
    );
    let mut o = crate::emit(text, &out);
    if o.code == 0 {
        o.stderr = g.notes;
        if g.bad {
            o.code = crate::exit::DATA;
        }
    }
    o
}

pub fn profile_run(args: Vec<String>) -> Outcome {
    let command: Vec<String> = ["mzlab-cli", "raw", "profile"]
        .iter()
        .map(|s| s.to_string())
        .chain(args.iter().cloned())
        .collect();
    let p = match extract::parse(args, VALUED, &["--dry-run"]) {
        Ok(Some(p)) => p,
        Ok(None) => return Outcome::ok(format!("{PROFILE_HELP}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    let q = match question(&p) {
        Ok(q) => q,
        Err(o) => return o,
    };
    if p.flag("--dry-run") {
        return plan_of(&q.xp, &q.a.files, "raw profile", &q.params);
    }
    answer(&q, &command, p.out(), p.get("--figure"))
}

#[cfg(test)]
#[path = "raw_profile_cmd_tests.rs"]
mod tests;
