//! `table.background@1`: tags the rows of a feature table that match a known background ion of the built-in lists (`contaminanti.json`: Keller 2008, additives,
//! environment). A row is matched on its m/z and the polarity of the table; the blank fold of the table (without a blank, an area constant across the files) and a
//! homologous series that continues in the table raise the level; an identity of the row is never overridden (`identity.rs`). Nothing is removed, reordered or renamed: the verdict, the numbers and the rule go in the row (`background/1`, `text.rs`).

pub mod constant;
mod fragments;
mod identity;
mod ms2;
mod text;

use crate::aligned::Aligned;
use crate::blank_fold::{roles, BlankCheck};
use crate::recipe::{is_unit_text, polarity_text};
use crate::sortc::SortC;
use crate::store::{origin_from_meta, read_table};
use constant::Constant;
use mzlab_core::error::{Error, Result};
use mzlab_core::json::{parse, Value};

pub use ms2::Ms2;
pub use text::{to_json, Notes, SCHEMA};

/// Default blank fold: a row whose best sample area is under this many times its blank level is background.
pub const DEFAULT_FOLD: f64 = 3.0;
/// Default window of a high-resolution table (ppm) and of a unit-resolution one (Da).
pub const DEFAULT_PPM: f64 = 5.0;
pub const DEFAULT_DA: f64 = 0.5;
/// What the reason says about an ion that is a predicted adduct (the same words as the lists).
pub const PREDICTED_NOTE: &str =
    "predicted adduct (computed from the formula, not observed in a paper)";
/// Members a homologous series needs in the table to count as a ladder.
pub const DEFAULT_MIN_SERIES: usize = 3;
/// Default cut of the spectrum level: the entropy similarity and the shared peaks of the best library hit (the cut of `libmatch/1` `contaminant.level`).
pub const DEFAULT_MS2_ENTROPY: f64 = 0.75;
pub const DEFAULT_MS2_PEAKS: usize = 3;

/// The parameters of the step (descriptor `steps::background`).
#[derive(Debug, Clone)]
pub struct Params {
    pub ppm: f64,
    pub da: f64,
    /// 1, -1, or 0 = the polarity of the table, else both.
    pub polarity: i8,
    pub blank_fold: f64,
    pub min_series: usize,
    pub ms2_entropy: f64,
    pub ms2_peaks: usize,
    /// List ids; empty = every list of the file. A list marked `background: false` (pesticides: a residue, not a background) is never searched, chosen or not.
    pub lists: Vec<String>,
}

fn num(params: &[(String, Value)], k: &str, d: f64) -> f64 {
    let found = params.iter().find(|(n, _)| n == k);
    found.and_then(|(_, v)| v.f64()).unwrap_or(d)
}

fn bad(name: &str, value: &str) -> Error {
    Error::new("error.stats.param")
        .with("name", name)
        .with("value", value)
}

/// The parameters from the canonical parameters of the plan; an unknown `polarity` is `error.stats.param`.
pub fn params_of(params: &[(String, Value)]) -> Result<Params> {
    let text = |k: &str| {
        let found = params.iter().find(|(n, _)| n == k);
        found.and_then(|(_, v)| v.str()).unwrap_or("").to_string()
    };
    let polarity = match text("polarity").as_str() {
        "" | "auto" => 0,
        "pos" => 1,
        "neg" => -1,
        other => return Err(bad("polarity", other)),
    };
    Ok(Params {
        ppm: num(params, "ppm", DEFAULT_PPM).max(0.0),
        da: num(params, "da", DEFAULT_DA).max(0.0),
        polarity,
        blank_fold: num(params, "blank_fold", DEFAULT_FOLD).max(1.0),
        min_series: num(params, "min_series", DEFAULT_MIN_SERIES as f64).max(2.0) as usize,
        ms2_entropy: num(params, "ms2_entropy", DEFAULT_MS2_ENTROPY).clamp(0.0, 1.0),
        ms2_peaks: num(params, "ms2_peaks", DEFAULT_MS2_PEAKS as f64).max(1.0) as usize,
        lists: text("lists")
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from)
            .collect(),
    })
}

/// One listed ion, borrowed from the parsed file.
pub struct Ion<'a> {
    pub mz: f64,
    pub pol: i8,
    pub list: &'a str,
    pub class: &'a str,
    pub name: &'a str,
    pub adduct: &'a str,
    /// The homologous series of the ion and its repeat count.
    pub series: Option<(&'a str, i64)>,
    /// An adduct computed from the formula, not observed in a paper (`"predicted": true` in the lists): it counts as evidence but is said to be predicted.
    pub predicted: bool,
    /// Published product ions of the compound (`frags` in the lists); empty for most.
    pub frags: Vec<f64>,
}

/// A list is a background list when it is not marked `background: false`; a chosen list is searched only if it is one.
fn is_background(l: &Value) -> bool {
    l.get("background").and_then(Value::bool) != Some(false)
}

fn is_wanted(l: &Value, id: &str, p: &Params) -> bool {
    is_background(l) && (p.lists.is_empty() || p.lists.iter().any(|w| w == id))
}

/// The ids of the lists the parameters chose that are not background lists, so they are left out (said in `choices`).
pub fn skipped_lists(doc: &Value, p: &Params) -> Vec<String> {
    let lists = doc.get("lists").map_or(&[][..], Value::arr);
    lists
        .iter()
        .filter_map(|l| l.get("id").and_then(Value::str))
        .filter(|id| p.lists.iter().any(|w| w == id))
        .filter(|id| {
            lists
                .iter()
                .any(|l| l.get("id").and_then(Value::str) == Some(*id) && !is_background(l))
        })
        .map(String::from)
        .collect()
}

/// The ions of the lists the parameters pick, sorted by m/z; an unreadable file is `error.badStatInput`.
pub fn ions<'a>(doc: &'a Value, p: &Params) -> Result<Vec<Ion<'a>>> {
    let lists = doc.get("lists").map_or(&[][..], Value::arr);
    if lists.is_empty() {
        return Err(Error::new("error.badStatInput").with("detail", "background lists"));
    }
    let mut out = Vec::new();
    for l in lists {
        let id = l.get("id").and_then(Value::str).unwrap_or("");
        if !is_wanted(l, id, p) {
            continue;
        }
        for i in l.get("items").map_or(&[][..], Value::arr) {
            let s = |k: &str| i.get(k).and_then(Value::str).unwrap_or("");
            let (Some(mz), Some(pol)) = (
                i.get("mz").and_then(Value::f64),
                i.get("pol").and_then(Value::f64),
            ) else {
                continue;
            };
            let series = i
                .get("series")
                .and_then(|s| Some((s.get("id")?.str()?, s.get("n")?.f64()? as i64)));
            out.push(Ion {
                mz,
                pol: if pol < 0.0 { -1 } else { 1 },
                list: id,
                class: s("cls"),
                name: s("name"),
                adduct: s("adduct"),
                series,
                predicted: i.get("predicted").and_then(Value::bool) == Some(true),
                frags: i
                    .get("frags")
                    .map_or(&[][..], Value::arr)
                    .iter()
                    .filter_map(Value::f64)
                    .collect(),
            });
        }
    }
    out.sortc_by(|a, b| a.mz.total_cmp(&b.mz));
    Ok(out)
}

/// What the lists say about one row: the nearest listed ion inside the window.
pub struct Hit<'a> {
    pub row: usize,
    pub ion: &'a Ion<'a>,
    pub ppm: f64,
    pub da: f64,
    pub level: &'static str,
    pub reason: String,
    /// The spectrum evidence of the row, when the run was given library hits (`ms2.rs`).
    pub ms2: Option<ms2::Evidence>,
    /// The published fragments seen in the MS2 spectra of the row, when the run was given them (`fragments.rs`).
    pub fragments: Option<fragments::Fragments>,
    /// The level the m/z alone gives: `mass`, or empty at unit resolution.
    pub plain: &'static str,
    /// The level comes from an area constant across the files, not from a blank.
    pub constant: bool,
    /// The name `annot.level` gave to the row, when the run was given one.
    pub identity: Option<identity::Identity>,
}

/// The nearest ion of `ions` (sorted by m/z) within `win` Da of `mz`, with the polarities in `pols`.
fn nearest<'a>(ions: &'a [Ion<'a>], mz: f64, win: f64, pols: &[i8]) -> Option<&'a Ion<'a>> {
    let lo = ions.partition_point(|i| i.mz < mz - win);
    ions[lo..]
        .iter()
        .take_while(|i| i.mz <= mz + win)
        .filter(|i| pols.contains(&i.pol))
        .min_by(|a, b| (a.mz - mz).abs().total_cmp(&(b.mz - mz).abs()))
}

/// The rows of `t` with a listed ion of the polarities `pols` in the window, not judged yet.
fn matched<'a>(
    t: &Aligned,
    ions: &'a [Ion<'a>],
    p: &Params,
    unit: bool,
    pols: &[i8],
) -> Vec<Hit<'a>> {
    let mut hits: Vec<Hit<'a>> = Vec::new();
    for row in 0..t.len() {
        let mz = t.mz[row];
        let win = if unit { p.da } else { mz * p.ppm * 1e-6 };
        let Some(ion) = nearest(ions, mz, win, pols) else {
            continue;
        };
        hits.push(Hit {
            row,
            ion,
            ppm: (mz - ion.mz) / ion.mz * 1e6,
            da: mz - ion.mz,
            level: "",
            reason: String::new(),
            ms2: None,
            fragments: None,
            plain: if unit { "" } else { "mass" },
            constant: false,
            identity: None,
        });
    }
    hits
}

/// Every row of `t` that matches a listed ion, with its level. `blank` is the blank rule of the table when it has blank files,
/// `constant` what replaces it when it has none.
pub fn find<'a>(
    t: &Aligned,
    ions: &'a [Ion<'a>],
    p: &Params,
    unit: bool,
    table_pol: Option<i8>,
    blank: Option<&BlankCheck>,
    constant: Option<&Constant>,
) -> Vec<Hit<'a>> {
    let pols: Vec<i8> = match (p.polarity, table_pol) {
        (1, _) | (0, Some(1)) => vec![1],
        (-1, _) | (0, Some(-1)) => vec![-1],
        _ => vec![1, -1],
    };
    let mut hits = matched(t, ions, p, unit, &pols);
    // a ladder is the rows that match members of one series with distinct repeat counts
    let mut ladder: Vec<(&str, i64)> = hits.iter().filter_map(|h| h.ion.series).collect();
    ladder.sortc_by(|a, b| a.cmp(b));
    ladder.dedup();
    let members = |id: &str| ladder.iter().filter(|(s, _)| *s == id).count();
    let window = if unit {
        format!("{} Da", p.da)
    } else {
        format!("{} ppm", p.ppm)
    };
    for h in &mut hits {
        let fold = blank.and_then(|b| b.fold(t, h.row));
        let ladder_n = h.ion.series.map_or(0, |(id, _)| members(id));
        let label = format!("{} {}", h.ion.list, h.ion.name);
        let base = format!("{label} {} within {window}", h.ion.adduct);
        let blank_fail = fold.is_some_and(|f| f.0 < p.blank_fold);
        let (level, why) = if blank_fail {
            let f = fold.map_or(0.0, |f| f.0);
            (
                "mass+blank",
                format!("{base}; blank fold {f:.2} < {}", p.blank_fold),
            )
        } else if ladder_n >= p.min_series {
            (
                "mass+series",
                format!("{base}; {ladder_n} members of the series in the table"),
            )
        } else if unit {
            (
                "",
                format!("{base}; unit resolution, no blank fold or series to support it"),
            )
        } else if let Some((cv, n)) = constant.and_then(|c| c.of(t, h.row)) {
            h.constant = true;
            (
                "mass+blank",
                format!(
                    "{base}; no blank file, constant across {n} files (CV {cv:.1} % <= {} %)",
                    constant::MAX_CV
                ),
            )
        } else {
            let tail = fold.map_or(String::new(), |f| {
                format!("; blank fold {:.2} >= {}", f.0, p.blank_fold)
            });
            ("mass", format!("{base}{tail}"))
        };
        h.level = level;
        h.reason = if h.ion.predicted {
            format!("{why}; {PREDICTED_NOTE}")
        } else {
            why
        };
    }
    hits
}

/// The `background/1` text of the `.mzfeat` bytes `table` under the parameters of the plan, with its `samples/1` (empty = no blank rule) and the bytes of
/// `contaminanti.json`: what `flow run` and the `flowtab` `.wasm` both call.
pub fn background_text(
    params: &[(String, Value)],
    table: &[u8],
    samples: &[u8],
    lists: &[u8],
) -> Result<String> {
    background_text_ms2(params, table, samples, lists, None, &[])
}

/// `background_text` with the spectrum evidence: `ms2` holds the `candidates/1` of `table.match` (query = row id) and the `contaminants/1` set; the rows that
/// match a listed ion by mass also say what the library found for their MS2. `levels` is the `annot/1` of `annot.level` (empty = none).
pub fn background_text_ms2(
    params: &[(String, Value)],
    table: &[u8],
    samples: &[u8],
    lists: &[u8],
    ms2: Option<Ms2>,
    levels: &[u8],
) -> Result<String> {
    background_text_full(params, table, samples, lists, ms2, levels, &[])
}

/// `background_text_ms2` with the MS2 spectra of the run (MGF of `spectra.ms2`, empty = none) for the published fragments of the listed ions.
pub fn background_text_full(
    params: &[(String, Value)],
    table: &[u8],
    samples: &[u8],
    lists: &[u8],
    ms2: Option<Ms2>,
    levels: &[u8],
    spectra: &[u8],
) -> Result<String> {
    let (t, meta) = read_table(table)?;
    let p = params_of(params)?;
    let doc = parse(lists)?;
    let ions = ions(&doc, &p)?;
    let recipe = meta.get("recipe").and_then(Value::str).unwrap_or("");
    let unit = is_unit_text(recipe);
    let (mut unmatched, mut by_name) = (0, 0);
    let mut files: Vec<usize> = (0..t.n_files).collect();
    let blank = if samples.is_empty() {
        None
    } else {
        let inputs = crate::samples::inputs_in(origin_from_meta(&meta), samples);
        if inputs.len() != t.n_files {
            return Err(Error::new("error.badSamples"));
        }
        let (blank, sample, unknown) = roles(samples, &inputs)?;
        unmatched = unknown;
        by_name = crate::blank_fold::by_name(samples, &inputs)?;
        files.clone_from(&sample);
        (!blank.is_empty()).then(|| BlankCheck::new(blank, sample))
    };
    let constant = if blank.is_none() && !unit {
        Constant::new(&t, files)
    } else {
        None
    };
    let table_pol = polarity_text(recipe);
    let mut hits = find(
        &t,
        &ions,
        &p,
        unit,
        table_pol,
        blank.as_ref(),
        constant.as_ref(),
    );
    if let Some(m) = &ms2 {
        ms2::apply(&t, &p, m, &mut hits)?;
    }
    if !spectra.is_empty() {
        fragments::apply(&t, p.ppm, p.da, unit, spectra, &mut hits)?;
    }
    if !levels.is_empty() {
        identity::apply(&t, levels, &mut hits)?;
    }
    Ok(to_json(
        &t,
        &p,
        unit,
        table_pol,
        &Notes {
            has_blank: blank.is_some(),
            constant: constant.is_some(),
            levels: !levels.is_empty(),
            unmatched,
            by_name,
            skipped: skipped_lists(&doc, &p),
            ms2: ms2.is_some(),
            spectra: !spectra.is_empty(),
        },
        ions.len(),
        &hits,
    ))
}
