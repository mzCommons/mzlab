//! What an item says about the whole file, the same for each part of a mixed one: worked out once for all of them, since a run can hold a million scans.

use super::parts::KINDS;
use super::{mass_profile, median, Facts, Profile};
use crate::idxread::{Scan, LOCK};
use crate::infusion::Infusione;

pub(crate) struct Whole {
    /// The number of MS1 scans, and of all the others.
    pub surveys: usize,
    pub more: usize,
    pub msn: Option<Infusione>,
    /// The mass profile and the median resolving power of the MS1 scans and of the product ions.
    pub(super) p1: Profile,
    pub(super) p2: Profile,
    pub res1: Option<f64>,
    pub res2: Option<f64>,
    /// `acquisition::of_file`.
    pub why: Option<(&'static str, &'static str)>,
    pub dda: bool,
    pub modes: Vec<&'static str>,
    pub sim_only: bool,
    pub max_level: i64,
    /// Ion mobility: a scan attribute in the scan table (its unit, range and number of scans), or mobility arrays in the first spectrum (the unit only).
    pub ims_unit: Option<&'static str>,
    pub mobility: (f64, f64),
    pub mobs: usize,
    /// `profile` or `centroid`, of the first MS1 scans and of the first product ions.
    pub mode1: Option<&'static str>,
    pub mode2: Option<&'static str>,
}

fn is_sim(s: &Scan) -> bool {
    s.filter
        .split_whitespace()
        .any(|w| w.eq_ignore_ascii_case("sim"))
}

fn resolution(v: &[&Scan]) -> Option<f64> {
    let mut r: Vec<f64> = v
        .iter()
        .filter_map(|s| s.res)
        .filter(|r| *r != 0.0)
        .collect();
    median(&mut r)
}

fn spectrum_mode(v: &[&Scan]) -> Option<&'static str> {
    if v.iter().take(50).any(|s| s.profile) {
        Some("profile")
    } else if !v.is_empty() {
        Some("centroid")
    } else {
        None
    }
}

/// What the file is, from its scans: MS1, SIM, DDA / DIA / AIF / PRM, MSn. `why` = the rule `acquisition::of_file` found for the same scans.
fn acq(sc1: &[&Scan], sc2: &[&Scan], why: Option<&'static str>) -> Vec<&'static str> {
    let mut out = vec![];
    if !sc1.is_empty() {
        out.push("MS1");
    }
    if sc1.iter().any(|s| is_sim(s)) {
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
    // a rule of the file was found on these same ordinary MS2 scans
    if let Some(mode) = why.filter(|w| *w != LOCK) {
        out.push(mode);
        return out;
    }
    let plain: Vec<&Scan> = sc2
        .iter()
        .copied()
        .filter(|s| crate::acquisition::is_plain(s))
        .collect();
    let Some(level) = plain.iter().map(|s| s.level).max() else {
        return out;
    };
    if level >= 3 {
        out.push("MSn");
        return out;
    }
    out.push(
        match crate::acquisition::classify(!sc1.is_empty(), &plain) {
            Some((mode, _)) => mode,
            None => "AIF",
        },
    );
    out
}

impl Whole {
    /// `name` = the name of the file (a part's `name#tag` says the same).
    pub fn of(scans: &[Scan], facts: &Facts, name: &str) -> Whole {
        let one: Vec<&Scan> = scans.iter().filter(|s| s.level == 1).collect();
        let two: Vec<&Scan> = scans.iter().filter(|s| s.level > 1).collect();
        let (why, dda) = crate::acquisition::of_file(&one, &two);
        let (mut unit, mut mobility, mut mobs) = (None, (f64::INFINITY, f64::NEG_INFINITY), 0);
        for (v, u) in scans.iter().filter_map(Scan::mobility) {
            unit = unit.or(Some(u));
            mobility = (mobility.0.min(v), mobility.1.max(v));
            mobs += 1;
        }
        let ims_unit = unit.or(facts.ims);
        let mut modes = acq(&one, &two, why.map(|w| w.0));
        if ims_unit.is_some() {
            modes.push("IMS");
        }
        Whole {
            surveys: one.len(),
            more: scans.len() - one.len(),
            msn: crate::infusion::infusione(scans, facts.lc, name),
            p1: mass_profile(&one),
            p2: mass_profile(&two),
            res1: resolution(&one),
            res2: resolution(&two),
            why,
            dda,
            modes,
            sim_only: !one.is_empty() && one.iter().all(|s| is_sim(s)),
            max_level: scans.iter().map(|s| i64::from(s.level)).max().unwrap_or(1),
            ims_unit,
            mobility,
            mobs,
            mode1: spectrum_mode(&one),
            mode2: spectrum_mode(&two),
        }
    }

    /// The file is one item of kind `infusion`, also when it has more than one part.
    pub fn infusion(&self) -> bool {
        self.more > 0 && self.msn.as_ref().is_some_and(|m| m.reason != "constant_rt")
    }

    /// The survey or the product ions are read as high resolution.
    pub fn hr(&self) -> bool {
        self.p1.hr || self.p2.hr
    }
}
