//! The text of `spectra.match@1` and `table.match@1`: the query spectra (MGF/MSP/MassBank/JSON) scored against a library (the same formats, or a `.mzlib`) with
//! the engine of this crate (`search::identity`, `search::analogs`, `scores`), as the Library tab does. The `candidates` file it writes is JSON. One implementation
//! for `flow run` (`mzlab-cli`, which wraps it with files and a `Job`) and for the browser (`mzlab-lib-wasm`); behind the feature `flow` (it needs `mzlab-core`).

mod analogue;
mod evidence;
pub mod few;
mod filter;
pub mod installed;
mod ion;
mod json;
mod lookup;
mod query;
pub mod resolution;
mod rival;
mod scope;
mod set;

use self::analogue::analogues;
use self::evidence::{self as ev, Pair};
use self::filter::Filters;
pub use self::json::{error_json, match_json, match_json_set, params_of_json};
pub use self::lookup::{lookup_json, lookup_text};
pub use self::query::query_id;
use self::query::query_of;
pub use self::resolution::HR_FRAG_DA;
use self::set::Libs;
use crate::build::{build_in_memory, complete_bytes, BuildOpts};
use crate::contrib::{cosine_contributions, entropy_contributions, modified_cosine_contributions};
use crate::decoy::{
    fdr_note, is_decoy, lib_fdr, with_decoys, Best, DecoyKind, LibFdr, DEFAULT_SEED,
};
use crate::frag_tol::FragTol;
use crate::libset::Keep;
use crate::matchres::delta;
use crate::parse::{detect, parse_all};
use crate::read::{Library, CACHE_BYTES};
use crate::scores::modified_cosine;
use crate::search::{IdentityOpts, Query, Tol};
use crate::spec::Spectrum;
use mzlab_core::error::{Error, Result};
use mzlab_core::json::{Out, Value};
use mzlab_core::score_terms::ScoreTerms;

pub(crate) type Lib = Library<Vec<u8>>;

/// What the step says to the matcher: its id (`spectra.match`, `table.match`), the algorithm and the resolved parameters (defaults of the descriptor included).
pub struct MatchJob<'a> {
    pub step: &'a str,
    pub algorithm: Option<&'a str>,
    pub params: &'a [(String, Value)],
}

/// A file the executors read: its name (the format is told from it and the content) and its bytes.
pub type Named<'a> = (&'a str, &'a [u8]);

/// The spectra of a text file in any of the library formats.
pub fn read_spectra((name, bytes): Named) -> Result<Vec<Spectrum>> {
    let fmt = detect(name, &bytes[..bytes.len().min(4096)])
        .map_err(|_| Error::new("err.flow.match.format").with("file", name))?;
    Ok(parse_all(fmt, bytes).0)
}

/// The target spectra of the library file of a step, whichever its format.
pub fn library_spectra(file: Named) -> Result<Vec<Spectrum>> {
    if file.0.ends_with(".mzlib") {
        let lib = Library::open(file.1.to_vec(), CACHE_BYTES).map_err(bad)?;
        lib_spectra(&lib).map_err(bad)
    } else {
        read_spectra(file)
    }
}

/// The library of the step; with `decoys` every entry gets a decoy beside it (text libraries only: an `.mzlib` is read as it is).
fn bad<E>(_: E) -> Error {
    Error::new("err.flow.match.library")
}

fn open_library(file: Named, decoys: bool) -> Result<Lib> {
    let bytes = if file.0.ends_with(".mzlib") {
        if !decoys {
            // a slim package (no Flash index yet) is completed in memory first
            complete_bytes(file.1.to_vec()).map_err(bad)?
        } else {
            // an `.mzlib` is read back to spectra, so the decoys are made as for a text library
            let lib = Library::open(file.1.to_vec(), CACHE_BYTES).map_err(bad)?;
            let spectra = lib_spectra(&lib).map_err(bad)?;
            let spectra = with_decoys(&spectra, DecoyKind::Fragments, DEFAULT_SEED);
            build_in_memory(&spectra, BuildOpts::default())
                .map_err(bad)?
                .0
        }
    } else {
        let mut spectra = read_spectra(file)?;
        if decoys {
            spectra = with_decoys(&spectra, DecoyKind::Fragments, DEFAULT_SEED);
        }
        build_in_memory(&spectra, BuildOpts::default())
            .map_err(bad)?
            .0
    };
    Library::open(bytes, CACHE_BYTES).map_err(bad)
}

/// The target spectra of a built library (decoys it may already hold are dropped, to be made again).
fn lib_spectra(lib: &Lib) -> crate::error::Result<Vec<Spectrum>> {
    let mut out = Vec::new();
    for i in 0..lib.n_spectra() {
        let meta = lib.meta(i)?;
        if is_decoy(&meta.accession) {
            continue;
        }
        let (mz, it) = lib.peaks(i)?;
        let rec = lib.rec(i)?;
        out.push(Spectrum {
            prec: rec.prec,
            pol: rec.pol,
            mz,
            it,
            meta,
            rt: rec.rt_min(),
            ri: rec.ri_val(),
            ei: false,
            isolation: None,
        });
    }
    Ok(out)
}

/// The precursor window of the step: `precursor_da` when set (low resolution), else `ppm_name` in ppm.
fn prec_tol(job: &MatchJob, ppm_name: &str) -> Tol {
    match num(job, "precursor_da") {
        da if da > 0.0 => Tol::Da(da),
        _ => Tol::Ppm(num(job, ppm_name)),
    }
}

/// The precursor error in ppm, whichever unit the window had (`Hit.dprec` is in the unit of the window); `prec` is the library (theoretical) value.
fn dprec_ppm(tol: Tol, d: f64, prec: f64) -> f64 {
    match tol {
        Tol::Ppm(_) => d,
        Tol::Da(_) => d / prec * 1e6,
    }
}

pub fn text_param<'a>(job: &'a MatchJob, name: &str) -> &'a str {
    let found = job.params.iter().find(|(k, _)| k == name);
    found.and_then(|(_, v)| v.str()).unwrap_or("")
}

pub fn num(job: &MatchJob, name: &str) -> f64 {
    job.params
        .iter()
        .find(|(k, _)| k == name)
        .and_then(|(_, v)| v.f64())
        .unwrap_or(0.0)
}

/// One candidate of the `candidates` record: the hit of a library spectrum with its score.
pub(crate) struct Cand {
    /// the library of the set it comes from, and the mask of the libraries that hold the same spectrum (itself alone without duplicates)
    pub(crate) lib: u16,
    pub(crate) libs: u16,
    pub(crate) index: u32,
    pub(crate) score: f64,
    pub(crate) shared: usize,
    pub(crate) mass_ppm: f64,
    pub(crate) delta: f64,
    pub(crate) delta_formula: Option<delta::DeltaHit>,
    pub(crate) explained: Vec<f64>,
    pub(crate) explained_share: Option<f64>,
    /// `score` without the weak unmatched query peaks; only for the entropy algorithm
    pub(crate) entropy_denoised: Option<f64>,
    /// the score of the algorithm before the isotope peaks of the query were joined, when they were
    pub(crate) measured: Option<f64>,
    /// the matched peaks on both sides, when the step is asked for them (`matched_peaks`)
    pub(crate) matched: Option<Vec<Pair>>,
    /// the score as a sum of terms, when the step is asked for it (`score_terms`)
    pub(crate) terms: Option<ScoreTerms>,
    /// the best hit of another compound that `top_n` cut away (`rival.rs`)
    pub(crate) rival: Option<rival::Rival>,
    /// the position of its query in the file: the queries of one row are ranked together (`ion.rs`)
    pub(crate) query: usize,
}

/// Pairs named one by one in the terms of a score.
const TERMS_SHOWN: usize = 6;

fn mod_terms(m: &crate::scores::ModCosine) -> ScoreTerms {
    let c = modified_cosine_contributions(m);
    ScoreTerms::over_pairs(
        "modified_cosine",
        m.cosine,
        c,
        TERMS_SHOWN,
        "score/modified-cosine",
    )
}

/// The precursor window of the exact search: `exact_ppm` for the modified cosine (the analogues cover the rest), else `precursor_ppm`.
fn exact_tol(job: &MatchJob, alg: &str) -> Tol {
    prec_tol(
        job,
        if alg == "modified_cosine" {
            "exact_ppm"
        } else {
            "precursor_ppm"
        },
    )
}

/// The options of the identity search of the step: every hit of the window.
fn every_hit(job: &MatchJob, tol: Tol, q: &Query) -> IdentityOpts {
    IdentityOpts {
        prec_tol: tol,
        frag_da: num(job, "tol_da"),
        pol: q.pol,
        top: usize::MAX,
    }
}

fn exact(
    set: &Libs,
    q: &Query,
    job: &MatchJob,
    alg: &str,
    terms: bool,
    keep: Keep,
) -> Result<Vec<Cand>> {
    let tol = exact_tol(job, alg);
    let o = every_hit(job, tol, q);
    let frag = frag_tol(job);
    let peaks = want_peaks(job);
    let (min_score, min_shared) = (num(job, "min_score"), num(job, "min_shared"));
    let hits = set
        .set
        .identity_where(q, &o, frag, set.set.all(), keep)
        .map_err(|_| Error::new("err.flow.match.library"))?;
    let mut out = Vec::new();
    for sh in hits {
        let h = sh.hit;
        // the pairs of the modified cosine are listed from the very alignment that scored them
        let mut matched = None;
        let (score, shared, pairs, t) = match alg {
            "cosine" => (
                h.cosine,
                h.shared,
                h.pairs.clone(),
                terms.then(|| {
                    let c = cosine_contributions(&q.spec, &h.spec, &h.pairs);
                    ScoreTerms::over_pairs("cosine", h.cosine, c, TERMS_SHOWN, "score/cosine")
                }),
            ),
            "modified_cosine" => {
                let m = modified_cosine(&q.spec, &h.spec, frag);
                let p = m.pairs.iter().map(|&(i, j, _)| (i, j)).collect();
                matched = peaks.then(|| ev::from_modified(&m));
                (m.cosine, m.matched, p, terms.then(|| mod_terms(&m)))
            }
            _ => (
                h.entropy,
                h.shared,
                h.pairs.clone(),
                terms.then(|| {
                    let c = entropy_contributions(&q.spec, &h.spec, &h.pairs);
                    let n = "entropy_similarity";
                    ScoreTerms::over_pairs(n, h.entropy, c, TERMS_SHOWN, "score/entropy-similarity")
                }),
            ),
        };
        // the gates of the entropy algorithm; the other two rank everything inside the precursor window. A short record is left to the levels
        let explained_share = ev::share_of(&q.spec.it, pairs.iter().map(|&(i, _)| i));
        if alg == "spectral_entropy" && score < min_score {
            continue;
        }
        if alg == "spectral_entropy" && (shared as f64) < min_shared {
            let lib = set.lib(sh.lib).peaks(h.index);
            let nlib = lib
                .map_err(|_| Error::new("err.flow.match.library"))?
                .0
                .len();
            let ppm = dprec_ppm(tol, h.dprec, h.prec);
            if !(few::applies(q.pol, min_shared) && few::holds(nlib, shared, explained_share, ppm))
            {
                continue;
            }
        }
        let matched = matched.or_else(|| peaks.then(|| ev::from_pairs(&q.spec, &h.spec, &h.pairs)));
        out.push(Cand {
            lib: sh.lib,
            libs: sh.libs,
            index: h.index,
            score,
            shared,
            mass_ppm: dprec_ppm(tol, h.dprec, h.prec),
            delta: 0.0,
            delta_formula: None,
            explained: pairs
                .iter()
                .filter_map(|&(i, _)| q.spec.mz.get(i).copied())
                .collect(),
            explained_share,
            entropy_denoised: (alg == "spectral_entropy").then_some(h.entropy_denoised),
            measured: query::measured(alg, q, &h, frag),
            matched,
            terms: t,
            rival: None,
            query: 0,
        });
    }
    Ok(out)
}

/// The fragment tolerance of the step: `tol_ppm` when above 0, else `tol_da`.
fn frag_tol(job: &MatchJob) -> FragTol {
    FragTol::from_params(num(job, "tol_da"), num(job, "tol_ppm"))
}

/// Whether the step lists the matched peaks of each candidate (`matched_peaks`).
fn want_peaks(job: &MatchJob) -> bool {
    flag(job, "matched_peaks", |v| v.bool() == Some(true))
}

/// The target-decoy numbers of one query: its best target and decoy and the q-value of the best target within the batch.
pub(crate) struct Fdr {
    pub(crate) best: Best,
    pub(crate) fdr: LibFdr,
}

/// The identity search of every query of the batch against the library with decoys (the score of the algorithm, entropy as `decoy::search_fdr`), one `Fdr` per query.
fn batch_fdr(set: &Libs, queries: &[Option<Query>], job: &MatchJob, alg: &str) -> Result<Vec<Fdr>> {
    let mut best = Vec::with_capacity(queries.len());
    // the window of the candidates the q-values are read on
    let tol = exact_tol(job, alg);
    for q in queries {
        best.push(match q {
            Some(q) => {
                let o = every_hit(job, tol, q);
                let frag = frag_tol(job);
                set.best(q, &o, frag, |h| match alg {
                    "cosine" => h.cosine,
                    "modified_cosine" => modified_cosine(&q.spec, &h.spec, frag).cosine,
                    _ => h.entropy,
                })?
            }
            None => Best::default(),
        });
    }
    let target = |b: &Best| {
        if b.index.is_some() {
            b.target
        } else {
            f32::NAN
        }
    };
    let t: Vec<f32> = best.iter().map(target).collect();
    let d: Vec<f32> = best.iter().map(|b| b.decoy).collect();
    let f = lib_fdr(&t, &d, DecoyKind::Fragments);
    Ok(best
        .into_iter()
        .zip(f)
        .map(|(best, fdr)| Fdr { best, fdr })
        .collect())
}

/// Tolerance (`delta_formula_mda`) for annotating `modified_cosine` analogue shifts; defaults to 5.0 mDa and clamps to `0.0..=50.0`.
fn delta_tol_mda(job: &MatchJob) -> f64 {
    let raw = job
        .params
        .iter()
        .find(|(k, _)| k == "delta_formula_mda")
        .and_then(|(_, v)| v.f64())
        .unwrap_or(5.0);
    if raw.is_finite() {
        raw.clamp(0.0, 50.0)
    } else {
        0.0
    }
}

/// Populates `delta_formula` and `delta_formula_err_mda` on surviving `modified_cosine` analogue hits.
fn annotate_deltas(job: &MatchJob, alg: &str, cands: &mut [Cand]) {
    let tol = delta_tol_mda(job);
    if alg != "modified_cosine" || tol <= 0.0 {
        return;
    }
    let min_shift = num(job, "analog_min_shift_da").max(0.0);
    for h in cands {
        if h.delta != 0.0 && h.delta.abs() >= min_shift {
            h.delta_formula = delta::annotate_delta(h.delta, tol);
        }
    }
}

/// Whether the parameter `name` of the job has a value that `is` accepts.
fn flag(job: &MatchJob, name: &str, is: fn(&Value) -> bool) -> bool {
    job.params.iter().any(|(k, v)| k == name && is(v))
}

/// Runs the step of `job` on the query and library files and returns the text of the `candidates` file: one object per candidate, queries in file order,
/// each query's candidates best score first, at most `top_n` of them.
pub fn match_text(job: &MatchJob, query: Named, library: Named) -> Result<String> {
    match_text_set(job, query, &[library])
}

/// The retention time difference of a hit: query, library, entry.
type RtDeltas = std::collections::HashMap<(usize, u16, u32), f64>;

/// The hits of all the ions of a row (`ion::rows`), each with the position of its query, and their retention time differences.
fn hits_of_row(
    lib: &Libs,
    spectra: &[Spectrum],
    queries: &[Option<Query>],
    ions: &[ion::Ion],
    job: &MatchJob,
    alg: &str,
    filters: &Filters,
) -> Result<(Vec<Cand>, RtDeltas)> {
    let terms = flag(job, "score_terms", |v| v.bool() == Some(true));
    let (mut c, mut deltas) = (Vec::new(), RtDeltas::new());
    for ion in ions {
        let k = ion.query;
        let Some(q) = &queries[k] else {
            continue;
        };
        let rt = spectra[k].rt;
        let keep = |l, i| filters.admits(lib, l, i, rt);
        let mut mine = exact(lib, q, job, alg, terms, &keep)?;
        if alg == "modified_cosine" {
            mine.extend(analogues(lib, q, job, terms, &keep)?);
        }
        mine.retain(|h| ion.admits(lib, h, frag_tol(job)));
        let found = filters.apply(lib, &mut mine, rt);
        deltas.extend(found.into_iter().map(|((l, i), d)| ((k, l, i), d)));
        mine.iter_mut().for_each(|h| h.query = k);
        c.extend(mine);
    }
    Ok((c, deltas))
}

/// `match_text` against several libraries at once (`table.match`, at most `libset::MAX_LIBS`): the same spectrum found in more than one file is one candidate,
/// named after the first file that holds it, with the others in `also_in`. With one file the text is the one of `match_text`.
pub fn match_text_set(job: &MatchJob, query: Named, libraries: &[Named]) -> Result<String> {
    let params = resolution::follow(job.params, resolution::is_unit_query(query.1));
    let job = &MatchJob {
        params: &params,
        ..*job
    };
    let alg = job.algorithm.unwrap_or("spectral_entropy").to_string();
    let decoys = flag(job, "decoys", |v| v.str() == Some("spectrum"));
    if decoys && alg == "tree" {
        return Err(Error::new("err.flow.match.decoysAlgorithm"));
    }
    if alg == "tree" {
        // the tree search reads msn-lib/1 texts, not spectra: it is the wrapper's (`mzlab-cli`)
        return Err(Error::new("err.flow.match.algorithm"));
    }
    let lib = Libs::open(libraries, decoys)?;
    let filters = Filters::from_job(job);
    let top = num(job, "top_n").max(1.0) as usize;
    let mut o = Out::default();
    o.raw("{\"format\":\"candidates/1\",\"step\":")
        .str(&format!("{}@1", job.step));
    o.raw(",\"algorithm\":").str(&alg);
    if job.step == "table.match" {
        // the files the hits come from: a hit names its own only when there are several
        for (i, (name, _)) in libraries.iter().enumerate() {
            o.raw(if i > 0 { "," } else { ",\"libraries\":[" })
                .str(name);
        }
        o.raw("]");
    }
    if decoys {
        o.raw(",\"decoys\":\"spectrum\",\"fdr_note\":")
            .str(fdr_note());
    }
    o.raw(",\"hits\":[");
    let spectra = read_spectra(query)?;
    let queries: Vec<Option<Query>> = spectra.iter().map(|s| query_of(s, frag_tol(job))).collect();
    let fdr = if decoys {
        Some(batch_fdr(&lib, &queries, job, &alg)?)
    } else {
        None
    };
    let mut first = true;
    for (qid, ions) in ion::rows(&spectra) {
        let (mut c, rt_delta) = hits_of_row(&lib, &spectra, &queries, &ions, job, &alg, &filters)?;
        if decoys {
            // the decoys are scored to count the errors, never listed
            c.retain(|h| {
                lib.lib(h.lib)
                    .meta(h.index)
                    .is_ok_and(|m| !is_decoy(&m.accession))
            });
        }
        rival::cut(&lib, &mut c, top)?;
        annotate_deltas(job, &alg, &mut c);
        for h in &c {
            if !first {
                o.raw(",");
            }
            first = false;
            // the title of a row of `table.match` is the scans of its spectrum
            let spectrum = Some(&spectra[h.query])
                .filter(|s| job.step == "table.match" && !s.meta.name.is_empty());
            json::write_cand(
                &mut o,
                &lib,
                (&qid, spectrum),
                (&alg, prec_tol(job, "precursor_ppm")),
                h,
                fdr.as_ref().map(|f| &f[h.query]),
                rt_delta.get(&(h.query, h.lib, h.index)).copied(),
                ions.iter().find(|i| i.query == h.query),
            )?;
        }
    }
    o.raw("]}");
    Ok(o.0)
}
