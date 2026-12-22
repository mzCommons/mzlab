//! `Item.info()` of `mzlab/explore.py`: what the page learns about an open file (counts, ranges, polarity, experiments, mass profile,
//! acquisition scheme), worked out from the scan table and the `.mzidx` alone. The few facts that only the mzML header and its chromatograms
//! hold come in through `Facts`.

use crate::error::Result;
use crate::idxread::{Index, ReadAt, Scan};
use crate::json::{round, Out};

/// What only the mzML header / chromatogram list say.
#[derive(Debug, Clone, Default)]
pub struct Facts {
    pub instrument: String,
    pub n_chromatograms: i64,
    pub srm: usize,
    pub pda: bool,
    /// (first, last time, points) of the PDA trace; `None` without a PDA.
    pub pda_rt: Option<(f64, f64, i64)>,
    /// "positive" | "negative" | "mixed" | "unknown", read from the header (used when a file has no scans).
    pub header_polarity: String,
    /// (min, max) retention time over the SRM chromatograms.
    pub srm_rt: Option<(f64, f64)>,
    /// The non-MS traces that are not the PDA (pressure, flow...): chromatogram index, kind, id, unit, first and last time, points.
    pub analog: Vec<Analog>,
    /// Number of non-MS / additional PDA channels dropped because decoding failed.
    pub analog_skipped: usize,
    /// The `.raw` method the file carries (`method/1` in the `<run>` of a converted `.raw`) has an LC part (`None`: no `.raw` method).
    pub lc: Option<bool>,
    /// The unit (`k0`, `ms` or ``) of the ion mobility arrays of the first spectrum, when it has any (`Mzml::mobility_kind`).
    pub ims: Option<&'static str>,
}

#[derive(Debug, Clone, Default)]
pub struct Analog {
    pub i: i64,
    pub kind: String,
    pub id: String,
    pub unit: String,
    pub t0: f64,
    pub t1: f64,
    pub n: i64,
}

/// The sample-table fields of an item (they come from the session, not from the file).
#[derive(Debug, Clone, Default)]
pub struct Meta {
    pub file: String,
    pub label: String,
    pub sha256: String,
    pub time: Option<f64>,
    pub typ: String,
    pub conc: Option<f64>,
    pub cunit: Option<String>,
    pub rep: Option<String>,
}

/// One experiment of a MIXED file.
#[derive(Debug, Clone)]
pub struct Part {
    pub mode: &'static str, // "ms1" | "ms2" | "mrm"
    pub pol: Option<i8>,
    pub tag: String,
    /// The scan type of the MS2 scans of this part (`PREC`, `NL`, `NG`, `EMC`, `TDF`, `ER`), `None` for the ordinary ones.
    pub kind: Option<&'static str>,
    /// The MSn level of this part when the file holds product scans of more than one level (MS2 and MS3 apart), `None` otherwise.
    pub level: Option<u8>,
}

/// The scan types in the order they are listed, with the name shown for each.
const KINDS: [(&str, &str); 7] = [
    ("PREC", "Precursor ion"),
    ("NL", "Neutral loss"),
    ("NG", "Neutral gain"),
    ("EMC", "EMC"),
    ("TDF", "TDF"),
    ("ER", "ER"),
    (crate::idxread::LOCK, "Lock mass"),
];

fn kind_name(k: &str) -> &'static str {
    KINDS
        .iter()
        .find(|(c, _)| *c == k)
        .map_or("MS2", |(_, n)| n)
}

/// The polarities a group of scans is split in: one `None` when the file has a single polarity, else the ones present (positive first).
fn polarities(sel: &[&Scan], split: bool) -> Vec<Option<i8>> {
    if !split {
        return vec![None];
    }
    let mut v: Vec<i8> = sel.iter().map(|s| s.polarity).filter(|p| *p == 1 || *p == -1).collect();
    crate::sortc::slice_ord(&mut v);
    v.dedup();
    v.reverse();
    v.into_iter().map(Some).collect()
}

/// The levels the product scans are split in: product scans of two levels (MS2 and MS3) are two experiments; one level keeps one part unnamed by level.
fn product_levels(sel: &[&Scan], level2: bool) -> Vec<Option<u8>> {
    let mut levels: Vec<u8> = sel.iter().map(|s| s.level).collect();
    crate::sortc::slice_ord(&mut levels);
    levels.dedup();
    if level2 && levels.len() > 1 {
        levels.into_iter().map(Some).collect()
    } else {
        vec![None]
    }
}

/// The experiments of a mixed file (survey + product ions, MRM + EPI, positive + negative), or empty when the file has only one.
pub fn file_parts(scans: &[Scan], has_srm: bool) -> Vec<Part> {
    let pols: Vec<i8> = {
        let mut v: Vec<i8> = scans
            .iter()
            .map(|s| s.polarity)
            .filter(|p| *p == 1 || *p == -1)
            .collect();
        crate::sortc::slice_ord(&mut v);
        v.dedup();
        v
    };
    let split = pols.len() > 1;
    let mut parts = vec![];
    for (mode, name, level2) in [("ms1", "MS1", false), ("ms2", "MS2", true)] {
        let sel: Vec<&Scan> = scans
            .iter()
            .filter(|s| (s.level >= 2) == level2 && (level2 || s.level == 1))
            .collect();
        if sel.is_empty() {
            continue;
        }
        for level in product_levels(&sel, level2) {
            let sel: Vec<&Scan> = sel
                .iter()
                .copied()
                .filter(|s| level.is_none_or(|l| s.level == l))
                .collect();
            let lname = level.map(|l| format!("MS{l}"));
            // the ordinary scans first, then one part per scan type present
            let kinds: Vec<Option<&'static str>> = std::iter::once(None)
                .chain(KINDS.iter().map(|(c, _)| Some(*c)))
                .filter(|k| (level2 || k.is_none()) && sel.iter().any(|s| s.kind_name() == *k))
                .collect();
            for kind in kinds {
                let sel: Vec<&Scan> = sel
                    .iter()
                    .copied()
                    .filter(|s| s.kind_name() == kind)
                    .collect();
                let name = kind.or(lname.as_deref()).unwrap_or(name);
                let list = polarities(&sel, split);
                for pol in list {
                    let suffix = match (split, pol) {
                        (false, _) => "",
                        (_, Some(1)) => " pos",
                        _ => " neg",
                    };
                    parts.push(Part {
                        mode,
                        pol,
                        tag: format!("{name}{suffix}"),
                        kind,
                        level,
                    });
                }
            }
        }
    }
    if has_srm {
        parts.push(Part {
            mode: "mrm",
            pol: None,
            tag: "MRM".into(),
            kind: None,
            level: None,
        });
    }
    if parts.len() > 1 {
        parts
    } else {
        vec![]
    }
}

/// The name shown for a part of a mixed file: Full Scan, DDA (MS2 scans all tied to a precursor survey), MS2 or MRM, with the polarity suffix of the key.
pub fn part_label(part: &Part, scans: &[Scan]) -> String {
    // the same answer as the item's `dda` flag (a DIA or PRM run is tied to its survey too, and is not DDA)
    let (p1, p2): (Vec<&Scan>, Vec<&Scan>) = scans.iter().partition(|s| s.level == 1);
    let dda = crate::acquisition::of_file(&p1, &p2).1;
    let (name, head) = match part.mode {
        "ms1" => ("Full Scan", "MS1"),
        "mrm" => ("MRM", "MRM"),
        _ if part.kind.is_some() => (kind_name(part.kind.unwrap_or("")), part.kind.unwrap_or("")),
        _ if part.level.is_some() => {
            let l = format!("MS{}", part.level.unwrap_or(2));
            return format!("{l}{}", part.tag.strip_prefix(l.as_str()).unwrap_or(""));
        }
        _ if dda => ("DDA", "MS2"),
        _ => ("MS2", "MS2"),
    };
    format!("{name}{}", part.tag.strip_prefix(head).unwrap_or(""))
}

pub fn matches(s: &Scan, part: Option<&Part>) -> bool {
    let Some(p) = part else { return true };
    if p.mode == "mrm"
        || (p.pol.is_some_and(|pp| pp != 0) && s.polarity != p.pol.unwrap() && s.polarity != 0)
    {
        return false;
    }
    if p.mode == "ms1" {
        s.level == 1
    } else {
        s.level >= 2 && s.kind_name() == p.kind && p.level.is_none_or(|l| s.level == l)
    }
}

struct Profile {
    hr: bool,
    an: String,
    dec: i64,
    tol: f64,
    unit: &'static str,
}

/// `reader.profile.mass_profile`: how precisely m/z values are read, from the analyzer and resolving power of a group of scans.
fn mass_profile(scans: &[&Scan]) -> Profile {
    let low = |an: &str| Profile {
        hr: false,
        an: an.to_string(),
        dec: 1,
        tol: 0.5,
        unit: "Da",
    };
    if scans.is_empty() {
        return low("?");
    }
    let mut counts: Vec<(&str, usize)> = vec![];
    for s in scans {
        let a = s.an.as_deref().filter(|a| !a.is_empty()).unwrap_or("?");
        match counts.iter_mut().find(|(k, _)| *k == a) {
            Some(c) => c.1 += 1,
            None => counts.push((a, 1)),
        }
    }
    let mut best = 0;
    for (i, c) in counts.iter().enumerate() {
        if c.1 > counts[best].1 {
            best = i;
        }
    }
    let an = counts[best].0.to_string();
    match an.as_str() {
        "FTMS" => {
            return Profile {
                hr: true,
                an,
                dec: 4,
                tol: 5.0,
                unit: "ppm",
            }
        }
        "TOFMS" | "ASTMS" | crate::scantable::FROM_DATA => {
            return Profile {
                hr: true,
                an,
                dec: 4,
                tol: 10.0,
                unit: "ppm",
            }
        }
        "ITMS" => {
            return Profile {
                hr: false,
                an,
                dec: 2,
                tol: 0.5,
                unit: "Da",
            }
        }
        _ => {}
    }
    if an == "?" {
        let mut res: Vec<f64> = scans
            .iter()
            .filter_map(|s| s.res)
            .filter(|r| *r != 0.0)
            .collect();
        crate::sortc::by(&mut res, f64::total_cmp);
        if !res.is_empty() && res[res.len() / 2] >= 10000.0 {
            return Profile {
                hr: true,
                an,
                dec: 4,
                tol: 10.0,
                unit: "ppm",
            };
        }
    }
    low(&an)
}

/// True when the scans of the survey (`survey`) or of the product ions are read as high resolution (`Item.profile(level)["hr"]`).
/// The analyzer `Item.profile(level)["an"]` of the survey or of the product-ion scans (the most frequent one, `?` when unknown).
pub fn group_an(scans: &[Scan], survey: bool) -> String {
    let g: Vec<&Scan> = scans.iter().filter(|s| (s.level == 1) == survey).collect();
    mass_profile(&g).an
}

pub fn group_is_hr(scans: &[Scan], survey: bool) -> bool {
    let g: Vec<&Scan> = scans.iter().filter(|s| (s.level == 1) == survey).collect();
    mass_profile(&g).hr
}

/// `Item.profile(level, hr)` of the survey scans (`survey`) or of the product ions: whether they are read as high resolution (`on`), the decimals
/// of their m/z and the tolerance in ppm. `hr` = false (the page switched high resolution off) gives the low-resolution profile.
pub struct HrProfile {
    pub on: bool,
    pub dec: usize,
    pub ppm: f64,
}

pub fn hr_profile(scans: &[Scan], survey: bool, hr: bool) -> HrProfile {
    let g: Vec<&Scan> = scans.iter().filter(|s| (s.level == 1) == survey).collect();
    let p = if hr {
        mass_profile(&g)
    } else {
        mass_profile(&[])
    };
    HrProfile {
        on: p.hr,
        dec: p.dec as usize,
        ppm: if p.unit == "ppm" { p.tol } else { 0.0 },
    }
}

pub(crate) fn median(v: &mut [f64]) -> Option<f64> {
    (!v.is_empty()).then(|| crate::signal::median_or_in(v, f64::NAN))
}

/// What the file is, from its scans: MS1, SIM, DDA / DIA / AIF / PRM, MSn.
fn acq(sc1: &[&Scan], sc2: &[&Scan]) -> Vec<&'static str> {
    let mut out = vec![];
    if !sc1.is_empty() {
        out.push("MS1");
    }
    if sc1.iter().any(|s| {
        s.filter
            .split_whitespace()
            .any(|w| w.eq_ignore_ascii_case("sim"))
    }) {
        out.push("SIM");
    }
    if sc2.is_empty() {
        return out;
    }
    // the scan types (precursor ion, neutral loss/gain, EPI) outrank the generic MS2; the ordinary scans left over are classified as before
    for (code, _) in KINDS {
        if sc2.iter().any(|s| s.kind_name() == Some(code)) {
            out.push(code);
        }
    }
    let plain: Vec<&Scan> = sc2.iter().copied().filter(|s| crate::acquisition::is_plain(s)).collect();
    if plain.is_empty() {
        return out;
    }
    let sc2 = &plain[..];
    if sc2.iter().map(|s| s.level).max().unwrap() >= 3 {
        out.push("MSn");
        return out;
    }
    out.push(match crate::acquisition::classify(!sc1.is_empty(), sc2) {
        Some((mode, _)) => mode,
        None => "AIF",
    });
    out
}

/// A (precursor, CE) key of `ms2_exps` and its count.
type KeyCount = ((Option<f64>, Option<f64>), usize);

/// The bits of a key of `ms2_exps` that are equal exactly when the values are `==`: -0.0 is 0.0; `None` for a NaN, which equals nothing.
fn same_key((p, ce): (Option<f64>, Option<f64>)) -> Option<(Option<u64>, Option<u64>)> {
    let b = |x: Option<f64>| match x {
        Some(v) if v.is_nan() => None,
        Some(v) => Some(Some(if v == 0.0 { 0 } else { v.to_bits() })),
        None => Some(None),
    };
    Some((b(p)?, b(ce)?))
}

/// The (precursor, CE) keys of the MS2 scans and their counts, in the order each key is first seen; a map finds the key (a DDA run has thousands of
/// precursors: a scan of the list for each was quadratic).
fn count_keys(ms2: &[&Scan]) -> Vec<KeyCount> {
    let mut cnt: Vec<KeyCount> = vec![];
    let mut at: std::collections::HashMap<(Option<u64>, Option<u64>), usize> =
        std::collections::HashMap::new();
    for s in ms2 {
        let k = (
            s.precursor.filter(|p| *p != 0.0).map(|p| round(p, 1)),
            s.collision_energy,
        );
        match same_key(k).and_then(|b| at.get(&b).copied()) {
            Some(i) => cnt[i].1 += 1,
            None => {
                if let Some(b) = same_key(k) {
                    at.insert(b, cnt.len());
                }
                cnt.push((k, 1));
            }
        }
    }
    cnt
}

pub(crate) fn ms2_exps(ms2: &[&Scan]) -> Vec<(Option<f64>, Option<f64>, usize)> {
    let mut cnt = count_keys(ms2);
    let key = |k: &(Option<f64>, Option<f64>)| (k.0.unwrap_or(0.0), k.1.unwrap_or(0.0));
    crate::sortc::slice_by(&mut cnt, |a, b| {
        key(&a.0)
            .0
            .total_cmp(&key(&b.0).0)
            .then(key(&a.0).1.total_cmp(&key(&b.0).1))
    });
    let mut precs: Vec<Option<u64>> = cnt.iter().map(|(k, _)| k.0.map(f64::to_bits)).collect();
    crate::sortc::slice_ord(&mut precs);
    precs.dedup();
    if precs.len() <= 8 {
        return cnt.into_iter().map(|((p, ce), n)| (p, ce, n)).collect();
    }
    struct G {
        lo: Option<f64>,
        ce: Option<f64>,
        n: usize,
        votes: Vec<(Option<f64>, usize)>,
    }
    let mut groups: Vec<G> = vec![];
    for ((pr, ce), n) in cnt {
        match groups.last_mut() {
            Some(g)
                if pr.is_some()
                    && g.lo.is_some()
                    && pr.unwrap() - g.lo.unwrap() <= 0.5
                    && g.ce == ce =>
            {
                g.n += n;
                match g.votes.iter_mut().find(|v| v.0 == pr) {
                    Some(v) => v.1 += n,
                    None => g.votes.push((pr, n)),
                }
            }
            _ => groups.push(G {
                lo: pr,
                ce,
                n,
                votes: vec![(pr, n)],
            }),
        }
    }
    groups
        .into_iter()
        .map(|g| {
            let mut b = 0;
            for (i, v) in g.votes.iter().enumerate() {
                if v.1 > g.votes[b].1 {
                    b = i;
                }
            }
            (g.votes[b].0, g.ce, g.n)
        })
        .collect()
}

fn opt_str(o: &mut Out, v: &Option<String>) {
    match v {
        Some(s) => o.str(s),
        None => o.raw("null"),
    };
}

/// The JSON of one item as `Session.info()` lists it.
pub fn item_info<R: ReadAt>(
    idx: &mut Index<R>,
    facts: &Facts,
    meta: &Meta,
    part: Option<&Part>,
) -> Result<String> {
    let has1 = idx.scans.iter().any(|s| matches(s, part) && s.level == 1);
    // the MSn level the page shows: MS2 when the file has it, else the first deeper level (an MS3-only file has no MS2 scans)
    let msn_level = idx.scans.iter().filter(|s| matches(s, part) && s.level >= 2).map(|s| s.level).min();
    let pol = part.and_then(|p| p.pol).filter(|p| *p == 1 || *p == -1);
    let mut ranges = [None, None];
    for (i, (level, present)) in [(1u8, has1), (msn_level.unwrap_or(2), msn_level.is_some())].into_iter().enumerate() {
        if present
            && let Some(si) = idx.section_of(level, pol) {
                ranges[i] = idx.mz_range(si)?;
            }
    }
    let (r1, r2) = (ranges[0], ranges[1]);
    let all: Vec<&Scan> = idx.scans.iter().collect();
    let sc: Vec<&Scan> = all.iter().copied().filter(|s| matches(s, part)).collect();
    let ms1: Vec<&Scan> = sc.iter().copied().filter(|s| s.level == 1).collect();
    let ms2: Vec<&Scan> = sc.iter().copied().filter(|s| s.level >= 2).collect();
    let mut rt_min = sc.iter().map(|s| s.rt).fold(f64::INFINITY, f64::min);
    let mut rt_max = sc.iter().map(|s| s.rt).fold(f64::NEG_INFINITY, f64::max);
    if sc.is_empty() {
        rt_min = 0.0;
        rt_max = 0.0;
    }
    let mut pols: Vec<i8> = sc.iter().map(|s| s.polarity).filter(|p| *p != 0).collect();
    crate::sortc::slice_ord(&mut pols);
    pols.dedup();
    let mut polarity = match pols.as_slice() {
        [1] => "positive",
        [-1] => "negative",
        [] => "unknown",
        _ => "mixed",
    }
    .to_string();
    let mut precs: Vec<f64> = ms2
        .iter()
        .filter_map(|s| s.precursor.filter(|p| *p != 0.0))
        .map(|p| round(p, 1))
        .collect();
    crate::sortc::by(&mut precs, f64::total_cmp);
    precs.dedup();
    let nprof = sc.iter().filter(|s| s.profile).count();
    let mode = if !sc.is_empty() && nprof == sc.len() {
        "profile"
    } else if nprof == 0 {
        "centroid"
    } else {
        "mixed"
    };
    let n1 = all.iter().filter(|s| s.level == 1).count();
    let msn = crate::infusion::infusione(&idx.scans, facts.lc, &meta.file);
    let kind = match part {
        Some(p) => match p.mode {
            "ms1" => "full",
            "ms2" => "ms2",
            _ => "mrm",
        },
        None if all.len() > n1 && msn.as_ref().is_some_and(|m| m.reason != "constant_rt") => {
            "infusion"
        }
        None if all.len() - n1 > 0 => "ms2",
        None if n1 > 0 => "full",
        None if facts.srm > 0 => "mrm",
        None if facts.pda => "pda",
        None if !facts.analog.is_empty() => "analog",
        None => "empty",
    };
    let phys1: Vec<&Scan> = all.iter().copied().filter(|s| s.level == 1).collect();
    let phys2: Vec<&Scan> = all.iter().copied().filter(|s| s.level > 1).collect();
    let (p1, p2) = (mass_profile(&phys1), mass_profile(&phys2));
    let res = |v: &[&Scan]| {
        median(
            &mut v
                .iter()
                .filter_map(|s| s.res)
                .filter(|r| *r != 0.0)
                .collect::<Vec<_>>(),
        )
    };
    let (why, dda) = crate::acquisition::of_file(&phys1, &phys2);
    let mode_of = |v: &[&Scan]| {
        if v.iter().take(50).any(|s| s.profile) {
            Some("profile")
        } else if !v.is_empty() {
            Some("centroid")
        } else {
            None
        }
    };
    let mut o = Out::default();
    o.raw("{\"file\":")
        .str(&meta.file)
        .raw(",\"label\":")
        .str(&meta.label)
        .raw(",\"sha256\":")
        .str(&meta.sha256)
        .raw(",\"time\":")
        .opt(meta.time);
    o.raw(",\"type\":")
        .str(&meta.typ)
        .raw(",\"conc\":")
        .opt(meta.conc)
        .raw(",\"cunit\":");
    opt_str(&mut o, &meta.cunit);
    o.raw(",\"rep\":");
    opt_str(&mut o, &meta.rep);
    o.raw(",\"scans\":")
        .int(sc.len() as i64)
        .raw(",\"ms1\":")
        .int(ms1.len() as i64)
        .raw(",\"ms2\":")
        .int(ms2.len() as i64);
    if sc.is_empty() {
        if let Some((a, b)) = facts.srm_rt.or_else(|| crate::itemroutes::chrom_rt(facts)) {
            rt_min = a;
            rt_max = b;
        }
        polarity = facts.header_polarity.clone();
    }
    o.raw(",\"rt_min\":")
        .num(rt_min)
        .raw(",\"rt_max\":")
        .num(rt_max);
    o.raw(",\"mz_min\":")
        .opt(r1.map(|r| r.0))
        .raw(",\"mz_max\":")
        .opt(r1.map(|r| r.1))
        .raw(",\"mz2_min\":")
        .opt(r2.map(|r| r.0))
        .raw(",\"mz2_max\":")
        .opt(r2.map(|r| r.1));
    o.raw(",\"polarity\":")
        .str(&polarity)
        .raw(",\"precursors\":")
        .floats(&precs)
        .raw(",\"spectrum_mode\":")
        .str(mode)
        .raw(",\"ms2_exps\":[");
    crate::cespread::write_ms2_exps(&mut o, &ms2);
    o.raw("],\"chromatograms\":")
        .int(facts.n_chromatograms)
        .raw(",\"kind\":")
        .str(kind)
        .raw(",\"scan_names\":[");
    // the maker's names of the experiment (EMS, Q1 MS, Full ms2...): of the level the kind is about, none for MRM
    let (lo, hi) = match kind { "full" => (1, 1), "mrm" | "pda" | "analog" | "empty" => (1, 0), _ => (2, u8::MAX) };
    let named = crate::scanname::names(sc.iter().copied().filter(|s| (lo..=hi).contains(&s.level)));
    for (i, n) in named.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" }).str(n);
    }
    o.raw("],\"msn_level\":")
        .raw(&msn_level.map_or("null".into(), |l| l.to_string()))
        .raw(",\"srm\":")
        .int(facts.srm as i64)
        .raw(",\"pda\":")
        .raw(if facts.pda { "true" } else { "false" });
    crate::itemroutes::write_analog_json(&mut o, facts);
    let prof = |o: &mut Out, p: &Profile| {
        o.raw("{\"hr\":")
            .raw(if p.hr { "true" } else { "false" })
            .raw(",\"an\":")
            .str(&p.an)
            .raw(",\"dec\":")
            .int(p.dec)
            .raw(",\"tol\":")
            .num(p.tol)
            .raw(",\"unit\":")
            .str(p.unit)
            .raw(if p.an == crate::scantable::FROM_DATA { ",\"from\":\"data\"}" } else { "}" });
    };
    o.raw(",\"prof1\":");
    prof(&mut o, &p1);
    o.raw(",\"prof2\":");
    prof(&mut o, &p2);
    o.raw(",\"instrument\":")
        .str(&facts.instrument)
        .raw(",\"res1\":")
        .opt(res(&phys1))
        .raw(",\"res2\":")
        .opt(res(&phys2));
    o.raw(",\"nce\":").raw(
        if idx.run.get("nce").and_then(|v| v.bool()).unwrap_or(false) {
            "true"
        } else {
            "false"
        },
    );
    o.raw(",\"dda\":")
        .raw(if dda { "true" } else { "false" })
        .raw(",\"infusion\":")
        .raw(if msn.is_some() { "true" } else { "false" });
    crate::infusion::json(&mut o, msn.as_ref());
    o.raw(",\"max_level\":")
        .int(all.iter().map(|s| s.level as i64).max().unwrap_or(1))
        .raw(",\"acq\":[");
    // ion mobility: a scan attribute in the scan table, or mobility arrays in the first spectrum
    let mobs: Vec<(f64, &str)> = all.iter().filter_map(|s| s.mobility()).collect();
    let ims_unit = mobs.first().map(|m| m.1).or(facts.ims);
    let mut modes = acq(&phys1, &phys2);
    if ims_unit.is_some() {
        modes.push("IMS");
    }
    for (i, a) in modes.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" }).str(a);
    }
    o.raw("]");
    // one word for the acquisition mode, the same for every maker (the group of the side list)
    let sim_only = !phys1.is_empty()
        && phys1.iter().all(|s| s.filter.split_whitespace().any(|w| w.eq_ignore_ascii_case("sim")));
    o.raw(",\"mode\":")
        .str(match part.and_then(|p| p.kind) {
            Some(crate::idxread::LOCK) => "scan",
            _ => crate::acquisition::mode(kind, dda, &modes, sim_only, p2.hr),
        });
    crate::acquisition::why_json(&mut o, why);
    if let Some(u) = ims_unit {
        o.raw(",\"ims\":{\"unit\":").str(u);
        if !mobs.is_empty() {
            let lo = mobs.iter().map(|m| m.0).fold(f64::INFINITY, f64::min);
            let hi = mobs.iter().map(|m| m.0).fold(f64::NEG_INFINITY, f64::max);
            o.raw(",\"min\":").num(round(lo, 6)).raw(",\"max\":").num(round(hi, 6)).raw(",\"n\":").int(mobs.len() as i64);
        }
        o.raw("}");
    }
    o.raw(",\"mode1\":");
    match mode_of(&phys1) {
        Some(m) => o.str(m),
        None => o.raw("null"),
    };
    o.raw(",\"mode2\":");
    match mode_of(&phys2) {
        Some(m) => o.str(m),
        None => o.raw("null"),
    };
    if let Some(p) = part {
        o.raw(",\"part\":").str(&p.tag);
        if p.mode == "ms2" {
            o.raw(",\"ms2_events\":[");
            for (i, s) in ms2.iter().enumerate() {
                o.raw(if i > 0 { "," } else { "" })
                    .raw("[")
                    .num(round(s.rt, 4))
                    .raw(",")
                    .opt(s.precursor.filter(|p| *p != 0.0).map(|p| round(p, 1)))
                    .raw("]");
            }
            o.raw("]");
        }
    }
    o.raw("}");
    Ok(o.0)
}

/// The `Facts` of a file, read from its mzML: instrument, chromatograms (SRM, PDA, analog traces). `need_mrm` also reads what a file without
/// scans needs (the polarity of the header and the retention-time range of the SRM chromatograms): it can mean reading a whole small file.
pub fn facts_from<M: ReadAt>(
    m: &mut crate::mzmlhead::Mzml<M>,
    scans_end: u64,
    n_chromatograms: i64,
    need_mrm: bool,
) -> Result<Facts> {
    let chroms = m.chromatograms(scans_end)?;
    facts_with(m, &chroms, scans_end, n_chromatograms, need_mrm)
}

/// `facts_from` over the chromatogram list already read.
pub(crate) fn facts_with<M: ReadAt>(
    m: &mut crate::mzmlhead::Mzml<M>,
    chroms: &[crate::mzmlhead::Chrom],
    scans_end: u64,
    n_chromatograms: i64,
    need_mrm: bool,
) -> Result<Facts> {
    use crate::json::round;
    let mut f = Facts {
        instrument: m.metadata()?.instrument,
        n_chromatograms,
        srm: chroms.iter().filter(|c| c.kind == "srm").count(),
        pda: chroms.iter().any(|c| c.kind == "pda"),
        ..Default::default()
    };
    if let Some(c) = chroms.iter().find(|c| c.kind == "pda") {
        let mut t = Vec::new();
        m.chromatograms_times(&[c], |x| t = x)?;
        if let Some((a, b)) = crate::itemroutes::rt_bounds(&t) {
            f.pda_rt = Some((round(a, 4), round(b, 4), t.len() as i64));
        }
    }
    let first_pda = chroms.iter().find(|c| c.kind == "pda").map(|c| c.index);
    for c in chroms
        .iter()
        .filter(|c| matches!(c.kind.as_str(), "pressure" | "analog") || (c.kind == "pda" && Some(c.index) != first_pda))
    {
        let (t, _) = match m.chromatogram(c) {
            Ok(p) => p,
            Err(e) if crate::readers::damages_one(&e) => {
                f.analog_skipped += 1;
                continue;
            }
            Err(e) => return Err(e),
        };
        if let Some((a, b)) = crate::itemroutes::rt_bounds(&t) {
            f.analog.push(Analog {
                i: c.index as i64,
                kind: c.kind.clone(),
                id: c.id.clone(),
                unit: m.chromatogram_unit(c)?,
                t0: round(a, 4),
                t1: round(b, 4),
                n: t.len() as i64,
            });
        }
    }
    f.lc = crate::infusion::raw_lc(m)?;
    f.ims = crate::mzmlhead::mobility_kind(m)?;
    if need_mrm {
        add_mrm(m, chroms, scans_end, &mut f)?;
    }
    Ok(f)
}

/// The part of `facts_from` that `need_mrm` asks for.
pub(crate) fn add_mrm<M: ReadAt>(
    m: &mut crate::mzmlhead::Mzml<M>,
    chroms: &[crate::mzmlhead::Chrom],
    scans_end: u64,
    f: &mut Facts,
) -> Result<()> {
    // The header polarity and the RT range of the SRM traces matter only for a file without scans or with SRM parts: reading a whole file (up to 256 MB) for them is
    // refused as `error.memoryBudget` for a big profile file (HRMS), and a file with scans and no SRM never shows them.
    if scans_end == 0 || f.srm > 0 {
        f.header_polarity = m.header_polarity()?;
        let (mut lo, mut hi): (Option<f64>, Option<f64>) = (None, None);
        let srm: Vec<_> = chroms.iter().filter(|c| c.kind == "srm").collect();
        m.chromatograms_times(&srm, |t| {
            if !t.is_empty() {
                // Ascending times (the norm) make the ends the extremes; anything else (descending, NaN) keeps the fold.
                let (a, b) = if t.windows(2).all(|w| w[0] <= w[1]) {
                    (t[0], t[t.len() - 1])
                } else {
                    (
                        t.iter().copied().fold(f64::INFINITY, f64::min),
                        t.iter().copied().fold(f64::NEG_INFINITY, f64::max),
                    )
                };
                lo = Some(lo.map_or(a, |x| x.min(a)));
                hi = Some(hi.map_or(b, |x| x.max(b)));
            }
        })?;
        f.srm_rt = lo.zip(hi);
    }
    Ok(())
}

#[cfg(test)]
#[path = "iteminfo_tests.rs"]
mod tests;
