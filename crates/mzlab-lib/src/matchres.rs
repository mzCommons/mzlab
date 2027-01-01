//! The compound-centric result of a library match (`libmatch/1`, docs/schemi/libmatch-1.json): the hits of identity and analogue searches over a `LibSet`
//! grouped by compound (first InChIKey block, else the normalised name), with badge, evidence and the peak pairs a mirror plot draws. Built here once for the
//! Flow, the side panel and the CLI. The confidence level is not computed: the field stays null for the cascade, which reads `experimental`, `hr`, scores and peaks.

use crate::error::Result;
use crate::evidence_scope::Scope;
use crate::frag_tol::FragTol;
use crate::io::Source;
use crate::isofold::Isotopes;
use crate::libinfo::Kind;
use crate::libset::LibSet;
use crate::search::{AnalogHit, AnalogOpts, Hit, IdentityOpts, Measured, Query, Tol};
use crate::spec::Meta;
mod chains;
mod specific;
use analog::analog_match;
pub use chains::ChainEvidence;
use damaged::{in_lib, no_hits_of, without_damaged};
use group::{analog_hits, group_by_compound, identity_hits};
use mzlab_picchi::sortc::SortC;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Badge {
    Exact,
    Analog,
    InSilico,
}

impl Badge {
    pub fn as_str(self) -> &'static str {
        match self {
            Badge::Exact => "exact",
            Badge::Analog => "analog",
            Badge::InSilico => "in_silico",
        }
    }
    fn rank(self) -> u8 {
        self as u8
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PairKind {
    Direct,
    Shifted,
    Loss,
}

impl PairKind {
    fn as_str(self) -> &'static str {
        match self {
            PairKind::Direct => "direct",
            PairKind::Shifted => "shifted",
            PairKind::Loss => "loss",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PeakPair {
    pub query_mz: f64,
    pub library_mz: f64,
    pub kind: PairKind,
    /// Share of the searched spectra with a peak at `library_mz`: the lower, the more diagnostic (`specific.rs`; direct pairs only, else `None`).
    pub frag_df: Option<f64>,
}

/// Indices into this spectrum's pairs and library arrays, in their original order.
#[derive(Debug, Clone, PartialEq)]
pub struct FragmentEvidence {
    pub library_polarity: i8,
    pub supporting_pairs: Vec<usize>,
    pub contradictory_absent: Vec<usize>,
    /// The fatty acyl chains the name declares, each with its carboxylate (`chains.rs`); empty outside negative glycerophospholipids.
    pub chains: Vec<ChainEvidence>,
}

/// One library spectrum matched to the query. `delta_mz` is query minus library precursor (the modification of an analogue), `delta_ppm` that over the
/// library precursor; `of` is the number of query peaks compared (the 32 strongest for analogues).
#[derive(Debug, Clone, PartialEq)]
pub struct SpectrumMatch {
    pub lib: u16,
    pub index: u32,
    pub accession: String,
    /// The full InChIKey of this library spectrum (the compound's own is its first block): the tab links PubChem and CompTox with it.
    pub inchikey: String,
    /// Original name and SMILES of this exact library spectrum, paired with `inchikey` (never borrowed across grouped hits).
    pub name: String,
    pub smiles: String,
    /// How far this match supports that structure, whatever its score.
    pub scope: Scope,
    /// Reference from this spectrum's own name, before compounds are grouped.
    pub(crate) reference_ccs: Option<f64>,
    pub ccs_delta_pct: Option<f64>,
    pub score: f64,
    pub score_kind: &'static str,
    pub reverse: f64,
    pub explained: f64,
    pub matched: usize,
    pub of: usize,
    pub direct: usize,
    pub shifted: usize,
    pub delta_ppm: f64,
    pub delta_mz: f64,
    /// The shift of an analogue named as a formula difference (`+O`, `-CH2`), empty for an identity hit or a shift no rule names (`delta::annotate_delta`, 5 mDa).
    pub delta_formula: String,
    pub adduct: String,
    pub charge: charge::Evidence,
    pub ce: String,
    pub instrument: String,
    pub licence: String,
    /// Mask of the libraries (within the search mask) that hold this same spectrum.
    pub libs: u16,
    pub pairs: Vec<PeakPair>,
    /// Direct identity evidence for this reference only. Absent peaks are counterevidence, never exclusions.
    pub fragment_evidence: Option<FragmentEvidence>,
    /// Direct pairs with `frag_df` at most `specific::RARE`; `None` when not computed.
    pub specific: Option<usize>,
    /// Spectral entropy and cosine of the pair (identity); for an analogue the hybrid entropy and the modified cosine. The tab shows both side by side.
    pub entropy: f64,
    pub cosine: f64,
    /// The entropy without the weak unmatched peaks of the query (`prep::entropy_denoised`), evidence for the levels; only in an identity search.
    pub entropy_denoised: Option<f64>,
    /// The scores before the isotope peaks of the fragments were joined (`isofold.rs`); only when they were.
    pub measured: Option<Measured>,
    /// Precursor and peaks of the library spectrum (intensities with maximum 1, as the query's): what the mirror plot draws.
    pub library_prec: f64,
    pub library_mz: Vec<f64>,
    pub library_it: Vec<f64>,
    /// Retention time of the query minus that of the library spectrum (minutes); only when the library states the chromatography of the query (`rthint`).
    pub drt: Option<f64>,
    /// What the retention index did to the score; only in an EI search.
    pub ri: Option<ei::RiEvidence>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Compound {
    pub inchikey14: String,
    pub name: String,
    pub formula: String,
    pub smiles: String,
    pub badge: Badge,
    pub experimental: bool,
    /// Set when the compound's InChIKey14 is in the contaminant set of the request (`contam.rs`): its classes and, in identity mode, the level of its best spectrum. Only a flag: nothing is hidden or demoted.
    pub contaminant: Option<contam::Flag>,
    /// The spectra: those of the exact window first, then the analogues (their scores are not comparable), each best score first; the first is the best one.
    pub spectra: Vec<SpectrumMatch>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LibRef {
    pub index: u16,
    pub name: String,
    pub kind: &'static str,
    /// What the library says about itself (`SEC_LIBINFO`): where it comes from, its version and the SHA-256 of the file it was built from; empty when it does not say.
    /// Recorded in the result so an annotation can be reproduced.
    pub source: String,
    pub version: String,
    pub sha256: String,
    /// The chromatography the library states for its retention times, and what that means for this query: `comparable`, `different`, `library_unstated` or
    /// `query_unstated` (no retention time or no chromatography given with the query).
    pub chrom: String,
    pub rt_hint: &'static str,
}

#[derive(Debug, Clone)]
pub struct MatchParams {
    /// Precursor window of an exact match: ppm (high resolution) or Da.
    pub exact: Tol,
    pub frag: FragTol,
    /// Polarity of the libraries searched, 0 = the query's.
    pub pol: i8,
    pub mask: u16,
    pub top_compounds: usize,
    /// Search the identity window (`false` in the analogue mode: only the shifted spectra are looked for).
    pub identity: bool,
    pub analogs: bool,
    pub analog_max_delta: f64,
    pub min_matched: usize,
    /// Identity hits normally need a shared peak and a best score of at least 0.1. Set to 0 to keep weak hits too.
    pub min_shared: usize,
    pub lib_names: Vec<String>,
    /// Retention time (minutes) and chromatography of the query: they only give a retention hint, never a filter.
    pub rt: Option<f64>,
    pub chrom: String,
}

impl MatchParams {
    pub fn new(exact: Tol, frag: FragTol, mask: u16) -> MatchParams {
        MatchParams {
            exact,
            frag,
            pol: 0,
            mask,
            top_compounds: 10,
            identity: true,
            analogs: true,
            analog_max_delta: 200.0,
            min_matched: 4,
            min_shared: 1,
            lib_names: Vec::new(),
            rt: None,
            chrom: String::new(),
        }
    }
}

/// What a search left out because the file was damaged (dropped, counted, reported: never silent). `libraries` are the indices of the libraries whose
/// search failed with a damaged block, `entries` the EI entries whose record or peaks could not be read.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Skipped {
    pub libraries: Vec<u16>,
    pub entries: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatchResult {
    pub hr: bool,
    pub mask: u16,
    pub top_compounds: usize,
    pub libraries: Vec<LibRef>,
    pub skipped: Skipped,
    pub compounds: Vec<Compound>,
    /// The query as the engine cleaned it (peaks with maximum 1): the other half of the mirror plot.
    pub query_mz: Vec<f64>,
    pub query_it: Vec<f64>,
    /// What the isolation window held, when the isotope peaks of the fragments were joined.
    pub isotopes: Option<Isotopes>,
    /// The polymer series of the query when the request asked for it (`polymer.rs`).
    pub polymer: Option<polymer::Series>,
    /// What tells the compounds named in `compare` apart (`compare.rs`).
    pub compare: Option<compare::Compare>,
    /// Warning flags under the best compound when the request asked (`flags.rs`).
    pub flags: Option<flags::Flags>,
}

impl MatchResult {
    /// The document of a query with nothing to compare (no usable peak): no compound, the libraries and the mask as asked.
    pub fn empty(p: &MatchParams) -> MatchResult {
        MatchResult {
            hr: matches!(p.exact, Tol::Ppm(_)),
            mask: p.mask,
            top_compounds: p.top_compounds.max(1),
            libraries: Vec::new(),
            skipped: Skipped::default(),
            compounds: Vec::new(),
            query_mz: Vec::new(),
            query_it: Vec::new(),
            isotopes: None,
            polymer: None,
            compare: None,
            flags: None,
        }
    }
}

/// The [CCS=...] annotation retained in library names (also recognised by Attributio).
pub fn reference_ccs(name: &str) -> Option<f64> {
    let (_, tail) = name.split_once("[CCS=")?;
    let (value, rest) = tail.split_once(']')?;
    if rest.contains("[CCS=") {
        return None;
    }
    ccs_value(value)
}

pub(crate) fn ccs_value(value: &str) -> Option<f64> {
    let value = value.trim();
    let n = value
        .strip_suffix("Å²")
        .unwrap_or(value)
        .trim()
        .parse::<f64>()
        .ok()?;
    (n.is_finite() && n > 0.0).then_some(n)
}

/// Signed error relative to the library value. Only evidence, never a ranking term.
pub fn ccs_delta_pct(observed: f64, reference: f64) -> Option<f64> {
    let delta = (observed - reference) / reference * 100.0;
    (observed > 0.0 && reference > 0.0 && delta.is_finite()).then_some(delta)
}

fn spectrum_of(lib: u16, index: u32, libs: u16, meta: &Meta) -> SpectrumMatch {
    SpectrumMatch {
        lib,
        index,
        accession: meta.accession.clone(),
        inchikey: meta.inchikey.clone(),
        name: meta.name.clone(),
        smiles: meta.smiles.clone(),
        scope: Scope::ei(), // `match_query` states its own
        reference_ccs: reference_ccs(&meta.name),
        ccs_delta_pct: None,
        score: 0.0,
        score_kind: "",
        reverse: 0.0,
        explained: 0.0,
        matched: 0,
        of: 0,
        direct: 0,
        shifted: 0,
        delta_ppm: 0.0,
        delta_mz: 0.0,
        delta_formula: String::new(),
        adduct: meta.adduct.clone(),
        charge: charge::Evidence::of(meta),
        ce: meta.ce.clone(),
        instrument: meta.instrument.clone(),
        licence: meta.license.clone(),
        libs,
        pairs: Vec::new(),
        fragment_evidence: None,
        specific: None,
        entropy: 0.0,
        cosine: 0.0,
        entropy_denoised: None,
        measured: None,
        library_prec: 0.0,
        library_mz: Vec::new(),
        library_it: Vec::new(),
        drt: None,
        ri: None,
    }
}

fn identity_match(q: &Query, h: &Hit, frag: FragTol, mut m: SpectrumMatch) -> SpectrumMatch {
    m.score = h.entropy;
    m.entropy = h.entropy;
    m.entropy_denoised = Some(h.entropy_denoised);
    m.measured = h.measured;
    m.cosine = h.cosine;
    m.library_prec = h.prec;
    m.library_mz = h.spec.mz.clone();
    m.library_it = h.spec.it.clone();
    m.score_kind = "entropy";
    m.reverse = h.reverse;
    m.explained = h.explained;
    m.matched = h.pairs.len();
    let part = q.part(h.prec);
    let query = part.as_ref().unwrap_or(&q.spec);
    m.of = query.mz.len();
    m.direct = h.pairs.len();
    m.delta_mz = q.prec - h.prec;
    m.delta_ppm = m.delta_mz / h.prec * 1e6;
    m.pairs = h
        .pairs
        .iter()
        .map(|&(i, j)| PeakPair {
            query_mz: q.spec.mz[i],
            library_mz: h.spec.mz[j],
            kind: PairKind::Direct,
            frag_df: None,
        })
        .collect();
    m.fragment_evidence = Some(FragmentEvidence {
        library_polarity: h.pol,
        supporting_pairs: (0..m.pairs.len()).collect(),
        contradictory_absent: compare::absent(&m, &query.mz, frag),
        chains: chains::evidence(&m.name, &m, &query.mz, &query.it, h.pol, frag),
    });
    m
}

fn lib_kind<S: Source>(set: &LibSet<S>, k: u16) -> Kind {
    set.lib(k as usize)
        .and_then(|l| l.info().kind)
        .unwrap_or(Kind::Experimental)
}

/// Searches the libraries of `p.mask` (identity in the exact window, then analogues) and groups the spectra by compound: exact first, then analogues,
/// then in silico, each by best score; keep all compounds tied at the requested rank.
pub fn match_query<S: Source>(set: &LibSet<S>, q: &Query, p: &MatchParams) -> Result<MatchResult> {
    without_damaged(set, p.mask, &|mask| {
        query_once(set, q, &MatchParams { mask, ..p.clone() })
    })
}

fn query_once<S: Source>(set: &LibSet<S>, q: &Query, p: &MatchParams) -> Result<MatchResult> {
    let pol = if p.pol != 0 { p.pol } else { q.pol };
    let per = p.top_compounds.max(1) * 3;
    let io = IdentityOpts {
        prec_tol: p.exact,
        frag_da: 0.0,
        pol,
        top: per,
    };
    let hints: Vec<&'static str> = lib_refs(set, p).iter().map(|l| l.rt_hint).collect();
    let mut found: Vec<(Badge, SpectrumMatch, Meta)> = Vec::new();
    let mut add = |set: &LibSet<S>,
                   lib: u16,
                   index: u32,
                   libs: u16,
                   analog: bool,
                   f: &dyn Fn(SpectrumMatch) -> SpectrumMatch|
     -> Result<()> {
        let read = set.lib(lib as usize).map(|l| l.meta(index));
        let meta = in_lib(lib, read.transpose())?.unwrap_or_default();
        let kind = lib_kind(set, lib);
        let badge = if kind == Kind::InSilico {
            Badge::InSilico
        } else if analog {
            Badge::Analog
        } else {
            Badge::Exact
        };
        let mut base = spectrum_of(lib, index, libs, &meta);
        base.scope = Scope::ms2(&meta.name, &meta.inchikey, analog, Some(kind), p.exact);
        base.drt = rthint::delta(set, p, &hints, lib, index);
        found.push((badge, f(base), meta));
        Ok(())
    };
    let mut damaged: Vec<u16> = Vec::new();
    let hits = identity_hits(set, q, &io, p, &mut damaged)?;
    for h in hits {
        if h.hit.pairs.len() < p.min_shared {
            continue;
        }
        add(set, h.lib, h.index, h.libs, false, &|m| {
            identity_match(q, &h.hit, p.frag, m)
        })?;
    }
    if p.analogs {
        for h in analog_hits(set, q, p, (pol, per), &mut damaged)? {
            add(set, h.lib, h.index, h.libs, true, &|m| {
                analog_match(q, &h.hit, m)
            })?;
        }
    }
    no_hits_of(&damaged, found.iter().map(|f| f.1.lib))?;
    let mut compounds = group_by_compound(set, found);
    group::limit(&mut compounds, p.top_compounds.max(1));
    specific::fill(set, p, pol, &mut compounds)?;
    let libraries = lib_refs(set, p);
    damaged.sortc_by(|a, b| a.cmp(b));
    damaged.dedup();
    Ok(MatchResult {
        hr: matches!(p.exact, Tol::Ppm(_)),
        mask: p.mask,
        top_compounds: p.top_compounds.max(1),
        libraries,
        skipped: Skipped {
            libraries: damaged,
            entries: 0,
        },
        compounds,
        query_mz: q.spec.mz.clone(),
        query_it: q.spec.it.clone(),
        isotopes: q.measured.as_ref().map(|m| m.1),
        polymer: None,
        compare: None,
        flags: None,
    })
}

/// The libraries of the set as the result lists them, with what each states about itself.
fn lib_refs<S: Source>(set: &LibSet<S>, p: &MatchParams) -> Vec<LibRef> {
    (0..set.len() as u16)
        .map(|k| {
            let info = set.lib(k as usize).map(|l| l.info());
            LibRef {
                index: k,
                name: p.lib_names.get(k as usize).cloned().unwrap_or_default(),
                kind: lib_kind(set, k).as_str(),
                source: info.map(|i| i.source.clone()).unwrap_or_default(),
                version: info.map(|i| i.version.clone()).unwrap_or_default(),
                sha256: info.map(|i| i.sha256.clone()).unwrap_or_default(),
                chrom: info.map(|i| i.chrom.clone()).unwrap_or_default(),
                rt_hint: rthint::status(p.rt, &p.chrom, info.map_or("", |i| i.chrom.as_str())),
            }
        })
        .collect()
}

#[cfg(feature = "flow")]
pub mod adduct;
mod analog;
pub mod charge;
pub(crate) mod compare;
pub(crate) mod contam;
mod damaged;
pub(crate) mod delta;
mod ei;
pub(crate) mod flags;
mod group;
mod json;
pub(crate) mod polymer;
mod rthint;
pub use ei::{match_ei, EiParams};
