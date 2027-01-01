//! The table of the step `features.mrm@1`: the MRM files of a series (mzML, or the chromatograms a reader took out of a vendor file) to one `.mzfeat`, with no list of transitions asked: the
//! transitions are the ones the files hold. `flow run` and the browser module `flowtab` both call `mrm_table`, so they write the same bytes.
//!
//! Transitions are matched by Q1 and Q3 (`key`). A method can acquire the same Q1 > Q3 twice (two collision energies, two time segments, both
//! polarities): each acquisition is a layer of its own (`layers`), aligned and filled apart, so its peaks are never merged into the row of another.

use std::collections::BTreeMap;

use mzlab_core::budget::sha256_hex_at;
use mzlab_core::error::{Error, Result};
use mzlab_core::json::Value;
use mzlab_core::mzml_estimate;

use super::{align, detect, fill_file, key, recipe, MrmParams, Srm};
use crate::aligned::{Aligned, CELL_NA};
use crate::flow_src::{Data, Source};
use crate::sortc::SortC;
use crate::store::{write_table_to, Origin};
use crate::transitions::{channels_of, Channel};

/// A file of the series has no chromatogram with a Q3: its cells are all absent.
pub const WARN_NO_TRANSITIONS: &str = "warn.flow.mrm.noTransitions";
/// A file acquired the same Q1 > Q3 more than once in one polarity: each acquisition has its rows.
pub const WARN_REPEATED: &str = "warn.flow.mrm.repeated";

/// A file ends before its last tag: the transitions after the cut are lost, so its cells of transitions it does not show are "not measured".
pub const WARN_CUT: &str = "warn.flow.mrm.cut";

/// What the step makes: the bytes of the `.mzfeat` and the `warn.*` keys of the record.
#[derive(Debug, Clone, PartialEq)]
pub struct Tabled {
    pub table: Vec<u8>,
    pub warnings: Vec<String>,
}

/// What the caller knows of a file whose bytes are not the file itself: the chromatograms a reader wrote as mzML (`readers_mzml::guscio`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Shell {
    /// SHA-256 of the dataset the user chose.
    pub sha256: String,
    /// The reader could not read all of it: a transition it does not show is "not measured", not absent.
    pub cut: bool,
}

impl MrmParams {
    /// The parameters of a job; an absent one keeps its default.
    pub fn of(params: &[(String, Value)]) -> MrmParams {
        let d = MrmParams::default();
        let get = |k: &str| params.iter().find(|(n, _)| n == k).map(|(_, v)| v);
        let num = |k: &str, v: f64| get(k).and_then(Value::f64).unwrap_or(v);
        MrmParams {
            snr: num("snr", d.snr),
            min_height: num("min_height", d.min_height),
            min_width_s: num("min_width", d.min_width_s),
            rt_gap: num("rt_gap", d.rt_gap),
            fill_tol: num("fill_tol", d.fill_tol),
            fill: match get("fill") {
                Some(Value::Bool(b)) => *b,
                _ => d.fill,
            },
        }
    }
}

/// A layer: the polarity (0 where it does not tell two channels apart) and which acquisition of the transition in its file it is.
type LayerId = (i8, usize);

type Signs = BTreeMap<(i64, i64), (i8, bool)>;

fn transition_signs(files: &[Vec<Channel>]) -> Signs {
    // the first polarity of a transition, and whether it has another one
    let mut signs: Signs = BTreeMap::new();
    for c in files.iter().flatten() {
        if let (Some(q3), Some(p)) = (c.q3, c.polarity) {
            let sign = signs.entry((key(c.q1), key(q3))).or_insert((p, false));
            sign.1 |= sign.0 != p;
        }
    }
    signs
}

/// The channels with a Q3 of each file, by layer: `out[layer][file]`, each file's transitions by Q1 then Q3. The polarity separates only the transitions
/// the series holds in both, so a file that does not write it still meets the others.
fn layers(files: Vec<Vec<Channel>>, signs: &Signs) -> BTreeMap<LayerId, Vec<Vec<Srm>>> {
    let n = files.len();
    let mut out: BTreeMap<LayerId, Vec<Vec<Srm>>> = BTreeMap::new();
    for (k, channels) in files.into_iter().enumerate() {
        let mut seen: BTreeMap<(i64, i64, i8), usize> = BTreeMap::new();
        for c in channels {
            let Some(q3) = c.q3 else {
                continue;
            };
            let id = (key(c.q1), key(q3));
            let both = signs.get(&id).is_some_and(|s| s.1);
            let sign = if both { c.polarity.unwrap_or(0) } else { 0 };
            let times = seen.entry((id.0, id.1, sign)).or_insert(0);
            let layer = out
                .entry((sign, *times))
                .or_insert_with(|| vec![Vec::new(); n]);
            *times += 1;
            layer[k].push(Srm {
                q1: c.q1,
                q3,
                name: String::new(),
                t: c.t,
                y: c.y,
            });
        }
    }
    for traces in out.values_mut().flatten() {
        traces.sortc_by(|a, b| a.q1.total_cmp(&b.q1).then(a.q3.total_cmp(&b.q3)));
    }
    out
}

/// The rows of one layer: its peaks, aligned, and the cells without a peak integrated; `cut` = the files that end early.
fn layer_table(files: &[Vec<Srm>], cut: &[bool], p: &MrmParams) -> Aligned {
    let found: Vec<_> = files.iter().map(|f| detect(f, p)).collect();
    let mut t = align(&found.iter().collect::<Vec<_>>(), p);
    if p.fill {
        for (k, f) in files.iter().enumerate() {
            fill_file(&mut t, k, f, &found[k], p);
        }
    }
    for k in (0..files.len()).filter(|&k| cut[k]) {
        let mut has: Vec<_> = files[k].iter().map(|s| (key(s.q1), key(s.q3))).collect();
        has.sortc();
        let known = |r: usize| has.binary_search(&(key(t.mz[r]), key(t.q3[r]))).is_ok();
        let missing: Vec<usize> = (0..t.len()).filter(|&r| !known(r)).collect();
        for r in missing {
            let cell = t.cell(r, k);
            t.area[cell] = f64::NAN;
            t.state[cell] = CELL_NA;
        }
    }
    t
}

/// Up to `n` bytes of `data` from `at`, as text.
fn bytes_at(data: &mut Data, at: u64, n: u64) -> Result<String> {
    let mut b = vec![0; n.min(data.len() as u64 - at) as usize];
    data.at().read_at(at, &mut b)?;
    Ok(String::from_utf8_lossy(&b).into_owned())
}

/// The shells of a browser manifest: an entry with `sha256` is a maker's file written as mzML for this run, and the table records that dataset, the one its
/// sample list names, not the bytes of the temporary mzML.
pub fn manifest_shells(manifest: &str) -> Vec<Option<Shell>> {
    let shell = |f: &Value| {
        let sha = f.get("sha256").and_then(Value::str)?;
        (!sha.is_empty()).then(|| Shell {
            sha256: sha.to_string(),
            cut: false,
        })
    };
    mzlab_core::json::parse(manifest.as_bytes())
        .map(|m| m.arr().iter().map(shell).collect())
        .unwrap_or_default()
}

/// The one polarity all the transitions write, `None` when they disagree or do not write it.
fn polarity_of(files: &[Vec<Channel>]) -> Option<i8> {
    let mut all = files.iter().flatten().filter(|c| c.q3.is_some());
    let first = all.next()?.polarity?;
    all.all(|c| c.polarity == Some(first)).then_some(first)
}

/// The `.mzfeat` of the mzML `files` (name, data) in their order, and its warnings. Before each file is read its decoding (`mzml_estimate`, with the
/// files held and the chromatograms already read) must fit in `cap` bytes, else `error.memoryBudget`. An error of one file names it (`file`);
/// `err.flow.mrm.noTransitions` when no file has a transition.
pub fn mrm_table(params: &[(String, Value)], files: &mut [Source], cap: usize) -> Result<Tabled> {
    mrm_table_of(params, files, &[], cap)
}

/// `mrm_table` where `shells[k]`, when there is one, says of which dataset the bytes of file `k` are.
pub fn mrm_table_of(
    params: &[(String, Value)],
    files: &mut [Source],
    shells: &[Option<Shell>],
    cap: usize,
) -> Result<Tabled> {
    let p = MrmParams::of(params);
    let held: usize = files.iter().map(|(_, d)| d.len()).sum();
    let (mut read, mut kept, mut inputs) = (Vec::new(), 0usize, Vec::new());
    let mut cut = Vec::new();
    for (k, (name, data)) in files.iter_mut().enumerate() {
        let shell = shells.get(k).and_then(Option::as_ref);
        let of = |e: Error| e.with("file", &name);
        let x = data.inputs().map_err(of)?;
        mzml_estimate::check(mzml_estimate::bytes(&x, held + data.len() + kept), cap)?;
        let size = data.len() as u64;
        let c = channels_of(data.at(), size).map_err(of)?;
        if c.is_empty() && !bytes_at(data, 0, 4096).map_err(of)?.contains("mzML") {
            let key = if size == 0 {
                "err.file.empty"
            } else {
                "err.file.notMzml"
            };
            return Err(of(Error::new(key).with("name", &name)));
        }
        // `</mzML>` or `</indexedmzML>`
        let end = bytes_at(data, size.saturating_sub(256), 256).map_err(of)?;
        cut.push(!end.contains("mzML>") || shell.is_some_and(|s| s.cut));
        kept += c.iter().map(|c| 16 * c.t.len()).sum::<usize>();
        read.push(c);
        let sha = match shell {
            Some(s) => s.sha256.clone(),
            None => sha256_hex_at(&mut *data.at(), size).map_err(of)?,
        };
        inputs.push((name.to_string(), sha));
    }
    let with_q3 = |c: &Vec<Channel>| c.iter().any(|c| c.q3.is_some());
    if !read.iter().any(with_q3) {
        return Err(Error::new("err.flow.mrm.noTransitions"));
    }
    let mut warnings = Vec::new();
    if cut.contains(&true) {
        warnings.push(WARN_CUT.to_string());
    }
    if read.iter().zip(&cut).any(|(c, cut)| !cut && !with_q3(c)) {
        warnings.push(WARN_NO_TRANSITIONS.to_string());
    }
    let mut r = recipe(&p);
    r.detect.polarity = polarity_of(&read);
    let signs = transition_signs(&read);
    let layers = layers(read, &signs);
    if layers.keys().any(|l| l.1 > 0) {
        warnings.push(WARN_REPEATED.to_string());
    }
    let mut t = Aligned::with_capacity(inputs.len(), 0);
    for (&(sign, _), l) in &layers {
        let mut layer = layer_table(l, &cut, &p);
        set_signs(&mut layer, sign, &signs);
        t.append(&layer);
    }
    t.sort_rows();
    let o = Origin {
        inputs,
        ..Origin::default()
    };
    let mut table = Vec::new();
    write_table_to(&mut table, &t, &r, &o, &mut (&[][..]))?;
    Ok(Tabled { table, warnings })
}

#[cfg(test)]
#[path = "step_tests.rs"]
mod tests;

fn set_signs(layer: &mut Aligned, sign: i8, signs: &Signs) {
    layer.transition_polarity = layer
        .mz
        .iter()
        .zip(&layer.q3)
        .map(|(&q1, &q3)| {
            if sign != 0 {
                sign
            } else {
                signs
                    .get(&(key(q1), key(q3)))
                    .filter(|s| !s.1)
                    .map_or(0, |s| s.0)
            }
        })
        .collect();
}
