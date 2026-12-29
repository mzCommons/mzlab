//! Searching a library: identity (precursor window, every candidate scored on its peaks) and Flash-style open / neutral-loss / hybrid searches
//! over the fragment and neutral-loss indexes (Li & Fiehn, Nat. Methods 2023), used for the analogues.

use crate::clean::{clean, CleanOpts};
use crate::error::Result;
pub use crate::flash::{flash_scores, flash_scores_with, FlashMode, FlashScore};
use crate::flash::{flash_top, FlashAcc};
use crate::frag_tol::FragTol;
use crate::io::Source;
use crate::isofold::{join, Isolation, Isotopes};
use crate::prep::{entropy_denoised, Scorer};
use crate::read::Library;
use crate::scores::{
    common_losses_with, modified_cosine, pair_scores, MatchScratch, ModCosine, Spec,
};
use mzlab_picchi::sortc;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Tol {
    Ppm(f64),
    Da(f64),
}

impl Tol {
    pub fn window(&self, at: f64) -> f64 {
        match *self {
            Tol::Ppm(p) => at * p * 1e-6,
            Tol::Da(d) => d,
        }
    }
}

/// A query spectrum cleaned like the library spectra (precursor region, noise, centroiding), intensities with maximum 1.
#[derive(Debug, Clone)]
pub struct Query {
    pub prec: f64,
    pub pol: i8,
    pub spec: Spec,
    /// A search over a window of precursors: the peaks as read (m/z and intensity, by m/z), cleaned again for each candidate (`part`).
    pub wide: Option<Spec>,
    /// The scan isolated an isotope peak of its precursor: `spec` has the isotope peaks of each fragment joined (`isofold.rs`), this has them as measured.
    pub measured: Option<(Spec, Isotopes)>,
    /// The m/z range the scan recorded, when it is known: a library peak outside it could not be seen, so it is left out of the comparison.
    pub recorded: Option<(f64, f64)>,
}

impl Query {
    /// `None` when nothing is left after the cleaning (or there is no peak).
    pub fn new(prec: f64, pol: i8, mz: &[f64], it: &[f64]) -> Option<Query> {
        let (m, i) = clean(prec, mz, it, &CleanOpts::default());
        let mx = i.iter().copied().fold(0.0, f64::max);
        if m.is_empty() || mx <= 0.0 {
            return None;
        }
        Some(Query {
            prec,
            pol,
            spec: Spec {
                mz: m,
                it: i.iter().map(|v| v / mx).collect(),
                prec,
            },
            wide: None,
            measured: None,
            recorded: None,
        })
    }

    /// `within`, with the isotope peaks of the fragments joined when the isolation window of the scan holds an isotope peak of its precursor. A search over a
    /// window of precursors has no isotope pattern to go by and is left alone.
    pub fn of_scan(
        prec: f64,
        w: f64,
        pol: i8,
        (mz, it): (&[f64], &[f64]),
        (scan, frag): (Option<Isolation>, FragTol),
    ) -> Option<Query> {
        let plain = Query::within(prec, w, pol, mz, it)?;
        if plain.wide.is_some() {
            return Some(plain);
        }
        let joined = scan.and_then(|s| join(mz, it, s, frag));
        let Some((m, i, found)) = joined.filter(|j| j.2.joined > 0.0 || !j.2.mono) else {
            return Some(plain);
        };
        let mut q = Query::new(prec, pol, &m, &i)?;
        q.measured = Some((plain.spec, found));
        Some(q)
    }

    /// The query of a search over `prec` ± `w` Da. In a window wider than the precursor region a candidate has fragments above the centre, and a peak
    /// above a candidate must not hide its weak ones: every peak that `part` keeps for some precursor of the window stays.
    pub fn within(prec: f64, w: f64, pol: i8, mz: &[f64], it: &[f64]) -> Option<Query> {
        let o = CleanOpts::default();
        if w <= o.precursor_removal_da {
            return Query::new(prec, pol, mz, it);
        }
        let all = CleanOpts {
            noise: 0.0,
            centroid_da: 0.0,
            max_peaks: usize::MAX,
            ..o
        };
        let (mz, it) = clean(prec + w, mz, it, &all);
        let low = mz.partition_point(|&m| m < prec - w - o.precursor_removal_da);
        let mut top = it[..low].iter().copied().fold(0.0, f64::max);
        let (m, i): (Vec<f64>, Vec<f64>) = mz
            .iter()
            .zip(&it)
            .filter(|p| {
                top = top.max(*p.1);
                *p.1 >= o.noise * top
            })
            .unzip();
        let seen = CleanOpts {
            centroid_da: o.centroid_da,
            ..all
        };
        let (m, i) = clean(0.0, &m, &i, &seen);
        let mx = i.iter().copied().fold(0.0, f64::max);
        (mx > 0.0).then(|| Query {
            prec,
            pol,
            spec: Spec {
                mz: m,
                it: i.iter().map(|v| v / mx).collect(),
                prec,
            },
            wide: Some(Spec { mz, it, prec }),
            measured: None,
            recorded: None,
        })
    }

    /// The number of peaks below the precursor region of a candidate: the same number, the same `part`.
    fn below(&self, prec: f64) -> usize {
        let end = prec - CleanOpts::default().precursor_removal_da;
        self.wide
            .as_ref()
            .map_or(0, |w| w.mz.partition_point(|&m| m < end))
    }

    /// In a wide search, the peaks a candidate of precursor `prec` is compared with: cleaned as `new` cleans them for that precursor.
    pub fn part(&self, prec: f64) -> Option<Spec> {
        let w = self.wide.as_ref()?;
        let (mz, it) = clean(prec, &w.mz, &w.it, &CleanOpts::default());
        Some(Spec { mz, it, prec })
    }

    /// Leaves out of a library spectrum the peaks outside the range the scan recorded; false when all are inside.
    fn cut(&self, s: &mut Spec) -> bool {
        let Some((lo, hi)) = self.recorded else {
            return false;
        };
        let to = s.mz.partition_point(|&m| m <= hi);
        let from = s.mz.partition_point(|&m| m < lo).min(to);
        let cut = to - from < s.mz.len();
        if cut {
            for v in [&mut s.mz, &mut s.it] {
                v.truncate(to);
                v.drain(..from);
            }
        }
        cut
    }

    /// The peak of `spec` nearest to `mz`.
    fn nearest(&self, mz: f64) -> usize {
        let m = &self.spec.mz;
        let k = m.partition_point(|&v| v < mz);
        if k > 0 && (k == m.len() || mz - m[k - 1] < m[k] - mz) {
            k - 1
        } else {
            k
        }
    }
}

fn spec_of<S: Source>(lib: &Library<S>, i: u32, prec: f64) -> Result<Spec> {
    let (mz, it) = lib.peaks(i)?;
    Ok(Spec { mz, it, prec })
}

#[derive(Debug, Clone)]
pub struct IdentityOpts {
    pub prec_tol: Tol,
    pub frag_da: f64,
    pub pol: i8,
    pub top: usize,
}

#[derive(Debug, Clone)]
pub struct Hit {
    pub index: u32,
    pub prec: f64,
    pub pol: i8,
    pub licence: u8,
    pub entropy: f64,
    pub cosine: f64,
    pub forward: f64,
    pub reverse: f64,
    pub shared: usize,
    pub explained: f64,
    /// `entropy` without the weak unmatched peaks of the query (`prep::entropy_denoised`).
    pub entropy_denoised: f64,
    pub nl_shared: usize,
    /// Query precursor (observed) minus library precursor (theoretical): in ppm of the library value for `Tol::Ppm`, in Da for `Tol::Da`.
    pub dprec: f64,
    pub pairs: Vec<(usize, usize)>,
    pub spec: Spec,
    /// The library spectrum with the peaks that `Query::recorded` left out of `spec`.
    pub whole: Option<Spec>,
    /// The scores of the spectrum as measured against the whole library spectrum, when either is not what the other scores compare.
    pub measured: Option<Measured>,
}

/// The scores a hit has without the joining of the isotope peaks and with every library peak. For an analogue `cosine` is the modified cosine and the others are not computed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Measured {
    pub entropy: Option<f64>,
    pub cosine: f64,
    pub explained: Option<f64>,
    pub shared: usize,
}

impl Measured {
    /// The scores of the spectrum `m`, as measured, against a library spectrum.
    fn of(m: &Spec, library: &Spec, frag: FragTol) -> Measured {
        let s = pair_scores(m, library, frag);
        Measured {
            entropy: Some(s.entropy),
            cosine: s.cosine,
            explained: Some(s.explained),
            shared: s.shared,
        }
    }
}

/// An identity hit whose best score is under this says nothing: it is not listed (measured in `docs/agenti/library-floor.md`).
pub const MIN_SCORE: f64 = 0.1;

impl Hit {
    /// No shared peak, or entropy, denoised entropy and cosine all under `MIN_SCORE`: only the precursor mass agrees.
    pub fn is_weak(&self) -> bool {
        let best = self.entropy.max(self.entropy_denoised).max(self.cosine);
        self.pairs.is_empty() || best < MIN_SCORE
    }
}

/// The spectrum, the pairs and the scores that only a listed hit needs.
fn complete<S: Source>(
    lib: &Library<S>,
    q: &Query,
    h: &mut Hit,
    frag: FragTol,
    scratch: &mut MatchScratch,
) -> Result<()> {
    h.spec = spec_of(lib, h.index, h.prec)?;
    let whole = q.recorded.map(|_| h.spec.clone());
    h.whole = whole.filter(|_| q.cut(&mut h.spec));
    // a wide search has no precursor of its own: the losses are counted from the candidate's
    let part = q.part(h.prec);
    let spec = part.as_ref().unwrap_or(&q.spec);
    h.pairs = pair_scores(spec, &h.spec, frag).pairs;
    h.entropy_denoised = entropy_denoised(&spec.it, &h.spec.it, &h.pairs);
    h.nl_shared = common_losses_with(spec, &h.spec, frag.at(spec.prec), scratch);
    if q.measured.is_some() || h.whole.is_some() {
        let own = q.measured.as_ref().map_or(spec, |m| &m.0);
        h.measured = Some(Measured::of(own, h.whole.as_ref().unwrap_or(&h.spec), frag));
    }
    if part.is_some() {
        h.pairs
            .iter_mut()
            .for_each(|p| p.0 = q.nearest(spec.mz[p.0]));
    }
    Ok(())
}

/// Every library spectrum with the query's polarity (or none known) and a precursor within the tolerance, best entropy first.
pub fn identity<S: Source>(lib: &Library<S>, q: &Query, o: &IdentityOpts) -> Result<Vec<Hit>> {
    identity_with(lib, q, o, o.frag_da)
}

/// `identity` with the fragment tolerance given as `FragTol` (ppm of the query peak or Da); `o.frag_da` is not read.
/// `dprec` and the neutral-loss count use the same tolerance (losses: the window of the precursor m/z).
pub fn identity_with<S: Source>(
    lib: &Library<S>,
    q: &Query,
    o: &IdentityOpts,
    frag: impl Into<FragTol>,
) -> Result<Vec<Hit>> {
    let frag = frag.into();
    let w = o.prec_tol.window(q.prec);
    let top = o.top.max(1);
    // Scores only: spectra and pairs are loaded for the winners, so a wide window over a big library stays small.
    let mut scorer = Scorer::new(&q.spec);
    let mut part: Option<(usize, Spec)> = None; // wide search: the peaks for the candidates with this many below them
    let mut light: Vec<Hit> = Vec::new();
    let mut s = Spec::default();
    let order = |a: &Hit, b: &Hit| {
        b.entropy
            .total_cmp(&a.entropy)
            .then(b.cosine.total_cmp(&a.cosine))
            .then(a.index.cmp(&b.index))
    };
    for r in lib.ranges(q.pol, q.prec - w, q.prec + w)? {
        for i in r {
            let rec = lib.rec(i)?;
            lib.peaks_into(i, &mut s.mz, &mut s.it)?;
            s.prec = rec.prec;
            q.cut(&mut s);
            let n = q.below(rec.prec);
            if q.wide.is_some() && part.as_ref().is_none_or(|p| p.0 != n) {
                part = q.part(rec.prec).map(|p| (n, p));
                scorer = Scorer::new(part.as_ref().map_or(&q.spec, |p| &p.1));
            }
            let sc = scorer.score(part.as_ref().map_or(&q.spec, |p| &p.1), &s, frag);
            // observed (query) - theoretical (library), over the library value (study item A3)
            let d = q.prec - rec.prec;
            light.push(Hit {
                index: i,
                prec: rec.prec,
                pol: rec.pol,
                licence: rec.licence,
                entropy: sc.entropy,
                cosine: sc.cosine,
                forward: sc.forward,
                reverse: sc.reverse,
                shared: sc.shared,
                explained: sc.explained,
                entropy_denoised: 0.0,
                nl_shared: 0,
                dprec: if matches!(o.prec_tol, Tol::Ppm(_)) {
                    d / rec.prec * 1e6
                } else {
                    d
                },
                pairs: Vec::new(),
                spec: Spec::default(),
                whole: None,
                measured: None,
            });
            // amortised pruning keeps at most 2 * top candidates alive
            if light.len() >= top.saturating_mul(2).saturating_add(64) {
                sortc::any_by(&mut light, order);
                light.truncate(top);
            }
        }
    }
    sortc::any_by(&mut light, order);
    light.truncate(top);
    let mut scratch = MatchScratch::default();
    for h in light.iter_mut() {
        complete(lib, q, h, frag, &mut scratch)?;
    }
    Ok(light)
}

#[derive(Debug, Clone)]
pub struct AnalogOpts {
    pub frag_da: f64,
    /// When > 0 the fragment window is this many ppm of each query peak and `frag_da` is ignored.
    pub frag_ppm: f64,
    pub pol: i8,
    pub max_delta: f64,
    pub min_delta: f64,
    /// Candidates kept after the Flash hybrid search (they get the exact modified cosine).
    pub candidates: usize,
    pub min_hybrid_pairs: u32,
    pub min_matched: usize,
    pub top: usize,
}

impl Default for AnalogOpts {
    fn default() -> Self {
        AnalogOpts {
            frag_da: 0.01,
            frag_ppm: 0.0,
            pol: 0,
            max_delta: 200.0,
            min_delta: 0.5,
            candidates: 300,
            min_hybrid_pairs: 3,
            min_matched: 4,
            top: 10,
        }
    }
}

#[derive(Debug, Clone)]
pub struct AnalogHit {
    pub index: u32,
    pub prec: f64,
    pub pol: i8,
    pub licence: u8,
    pub hybrid: f64,
    pub coinc: u32,
    pub mc: ModCosine,
    pub spec: Spec,
    pub measured: Option<Measured>,
}

/// Analogues: Flash hybrid entropy search in the precursor window picks the candidates, the modified cosine (≥ `min_matched` peaks) ranks them.
pub fn analogs<S: Source>(lib: &Library<S>, q: &Query, o: &AnalogOpts) -> Result<Vec<AnalogHit>> {
    analogs_with(lib, q, o, &mut FlashAcc::new())
}

/// `analogs` with the accumulators of the caller (shared by the libraries of a set and across queries).
pub fn analogs_with<S: Source>(
    lib: &Library<S>,
    q: &Query,
    o: &AnalogOpts,
    acc: &mut FlashAcc,
) -> Result<Vec<AnalogHit>> {
    analogs_kept(lib, q, o, acc, None)
}

/// `analogs_with` over the spectra `keep` admits: the `candidates` scored are taken among them, so a filter that few spectra pass never loses an analogue to
/// the ones it excludes. `keep` reads the metadata: it is asked of the first cut only, and of the whole list just when that cut was full and lost some.
pub fn analogs_kept<S: Source>(
    lib: &Library<S>,
    q: &Query,
    o: &AnalogOpts,
    acc: &mut FlashAcc,
    keep: Option<&dyn Fn(u32) -> bool>,
) -> Result<Vec<AnalogHit>> {
    analog_candidates(lib, q, o, acc, keep, false)
}

/// Compound matching needs every candidate tied at the hybrid preselection
/// boundary before it can compare modified cosine scores.
pub(crate) fn analog_candidates<S: Source>(
    lib: &Library<S>,
    q: &Query,
    o: &AnalogOpts,
    acc: &mut FlashAcc,
    keep: Option<&dyn Fn(u32) -> bool>,
    ties: bool,
) -> Result<Vec<AnalogHit>> {
    let pol = if o.pol != 0 { o.pol } else { q.pol };
    let ranges = lib.ranges(pol, q.prec - o.max_delta, q.prec + o.max_delta)?;
    let light = lib.light()?;
    let frag = FragTol::from_params(o.frag_da, o.frag_ppm);
    let pq = q.prec;
    let mut best = |cut: Option<usize>| {
        flash_top(lib, q, FlashMode::Hybrid, frag, &ranges, acc, cut, |s| {
            s.pairs >= o.min_hybrid_pairs
                && (light.recs[s.index as usize].precq as f64 / crate::clean::MZ_SCALE - pq).abs()
                    >= o.min_delta
        })
    };
    let mut sc = if ties && o.candidates > 0 {
        let mut probe = best(Some(o.candidates.saturating_add(1)))?;
        if let Some(extra) = probe.get(o.candidates).map(|s| s.score) {
            if probe[o.candidates - 1].score == extra {
                probe = best(None)?;
                let end = probe.partition_point(|s| s.score >= extra);
                probe.truncate(end);
            } else {
                probe.truncate(o.candidates);
            }
        }
        probe
    } else {
        best(Some(o.candidates))?
    };
    if let Some(keep) = keep {
        let n = sc.len();
        sc.retain(|s| keep(s.index));
        if n >= o.candidates && sc.len() < n {
            sc = best(None)?;
            sc = sc
                .into_iter()
                .filter(|s| keep(s.index))
                .take(o.candidates)
                .collect();
        }
    }
    let mut out = Vec::new();
    for s in sc {
        let rec = lib.rec(s.index)?;
        let spec = spec_of(lib, s.index, rec.prec)?;
        let mc = modified_cosine(&q.spec, &spec, frag);
        if mc.matched < o.min_matched {
            continue;
        }
        out.push(AnalogHit {
            index: s.index,
            prec: rec.prec,
            pol: rec.pol,
            licence: rec.licence,
            hybrid: s.score,
            coinc: s.pairs,
            measured: q.measured.as_ref().map(|(m, _)| {
                let s = modified_cosine(m, &spec, frag);
                Measured {
                    entropy: None,
                    cosine: s.cosine,
                    explained: None,
                    shared: s.matched,
                }
            }),
            mc,
            spec,
        });
    }
    sortc::any_by(&mut out, |a, b| {
        b.mc.cosine
            .total_cmp(&a.mc.cosine)
            .then(a.index.cmp(&b.index))
    });
    out.truncate(o.top.max(1));
    Ok(out)
}
