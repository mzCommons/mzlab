//! Which records are GC-EI spectra, and their retention index: read from the ionisation, the comments, the catalogue fields of the GC-MS programs or the
//! index itself. An EI record has no precursor; `rec::finish` keeps it with precursor 0.

use super::rec::{Rec, K};
use super::*;

/// The retention index of a record: `RI`, `RetentionIndex`, `Kovats`, MassBank `KOVATS_RTI` and `RETENTION_INDEX`; a plausible positive number only.
/// A value given per column type (`SemiStdNP=1200/3/15 StdNP=1190/…`, NIST exports) counts for the non-polar columns only, semi-standard first:
/// an index of a polar column is on another scale and would give a false difference. The same for a record that names a more polar column.
pub(super) fn ri_of(
    c: &Rec,
    mode: CommaMode,
    ev: &mut CommaEvidence,
    stats: &mut Stats,
) -> Option<f64> {
    if c.get(&[K::ColumnName]).is_some_and(is_polar_column) {
        return None;
    }
    let raw = stated_index(c)?;
    let of = |col: &str| {
        raw.split_whitespace().find_map(|t| {
            let (k, v) = t.split_once('=')?;
            k.eq_ignore_ascii_case(col).then_some(v)
        })
    };
    let chosen = of("SemiStdNP").or_else(|| of("StdNP")).unwrap_or(raw);
    let v = parse_float_noted(chosen, mode, ev, stats);
    (v.is_finite() && v > 0.0 && v < 20_000.0).then_some(v)
}

/// The retention index field of a record, as written.
fn stated_index(c: &Rec) -> Option<&str> {
    c.get(&[
        K::Ri,
        K::RetentionIndex,
        K::Kovats,
        K::KovatsRi,
        K::KovatsRetentionIndex,
    ])
}

/// An index above zero on any column, polar ones too: only GC has one, so it says what the record is even when the index cannot be compared.
pub(super) fn has_index(c: &Rec, mode: CommaMode) -> bool {
    stated_index(c).is_some_and(|raw| {
        raw.split_whitespace().any(|t| {
            let v = parse_float_with(t.rsplit('=').next().unwrap_or(t), mode).0;
            v > 0.0 && v < 20_000.0
        })
    })
}

/// The record says its compound has no retention time (`RETENTIONTIME: -1`): an index next to it is an estimate, not a measure. Most records of the MS-DIAL
/// GC-MS kit are so, and their n-alkanes, 100 times the carbon number by definition, are 150 to 310 units off (#7490).
pub(super) fn never_timed(c: &Rec, mode: CommaMode) -> bool {
    c.get(&[K::RetentionTime, K::Rt, K::RtInMinutes, K::RetentionTimeMin])
        .is_some_and(|v| parse_float_with(v, mode).0 < 0.0)
}

/// A GC column more polar than the 5 % phenyl ones, by its name: a wax, or the phase number that comes first («DB-17MS», «Rtx-1701», «HP-88»).
/// A name that says neither counts as non-polar, like a record that names no column.
fn is_polar_column(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    let number = name
        .split(|c: char| !c.is_ascii_digit())
        .find(|n| !n.is_empty());
    ["wax", "ffap", "peg"].iter().any(|w| name.contains(w))
        || matches!(
            number,
            Some(
                "17" | "23"
                    | "35"
                    | "50"
                    | "65"
                    | "88"
                    | "200"
                    | "210"
                    | "225"
                    | "502"
                    | "608"
                    | "624"
                    | "1301"
                    | "1701"
                    | "2330"
                    | "2340"
                    | "2380"
                    | "2560"
            )
        )
}

/// Electron ionisation named by the ionisation or the spectrum type («EI», «EI-B», «EI+», «GC-EI», «electron ionization»): the word EI by itself.
/// A record with no ionisation field can say it in its comments, as MoNA does: `"ionization=Electron Impact (EI)"`.
pub(super) fn is_ei(c: &Rec) -> bool {
    let names_ei = |v: &str| {
        v.split(|c: char| !c.is_ascii_alphanumeric())
            .any(|w| w == "ei")
    };
    let field = c.get(&[
        K::Ionization,
        K::IonizationType,
        K::Ionisation,
        K::SpectrumType,
    ]);
    if field.is_some_and(|v| {
        let v = v.to_ascii_lowercase();
        v.contains("electron") || names_ei(&v)
    }) {
        return true;
    }
    if c.has(K::Ionization) || c.has(K::IonizationType) || c.has(K::Ionisation) {
        return false;
    }
    let comments = c.get(&[K::Comments]).unwrap_or("").to_ascii_lowercase();
    comments
        .split_once("\"ionization=")
        .and_then(|(_, rest)| rest.split('"').next())
        .is_some_and(|v| {
            // «electron capture» is another source, its spectra do not compare with EI ones
            v.contains("electron impact") || v.contains("electron ioni") || names_ei(v)
        })
}

/// An EI record that does not name its ionisation, as the GC-MS programs export it (NIST MSP, AMDIS `.msl`): a catalogue field of those layouts (`MW`,
/// `CAS#`, `CASNO`, `NIST#`, `FORM`) and nothing that speaks of another ionisation or of MS/MS, so an MS/MS record that lost its precursor stays out.
/// The AMDIS export of mzLab says EI in `Comments` («RT=… min; EI; …»), others in the instrument type («GC-EI-TOF»): both count as a catalogue field.
pub(super) fn is_plain_ei(c: &Rec) -> bool {
    let said = |keys: &[K]| {
        keys.iter()
            .any(|k| c.get(&[*k]).is_some_and(|v| !v.trim().is_empty()))
    };
    let instrument = c
        .get(&[K::InstrumentType, K::Instrument, K::SourceInstrument])
        .unwrap_or("")
        .to_ascii_uppercase();
    let mode = c.get(&[K::IonMode, K::Polarity, K::IonizationMode]);
    let comment = c.get(&[K::Comments]).unwrap_or("");
    let named = instrument.contains("GC-EI") || comment.split(';').any(|t| t.trim() == "EI");
    (named || said(&[K::Mw, K::Cas, K::CasNo, K::NistNo, K::Form]))
        && !said(&[
            K::PrecursorMz,
            K::Precursor,
            K::PrecursorSlash,
            K::PepMass,
            K::PrecursorType,
            K::Adduct,
            K::IonAdduct,
            K::Charge,
            K::CollisionEnergy,
            K::Ce,
            K::Ionization,
            K::IonizationType,
            K::Ionisation,
        ])
        && full_scan(c).unwrap_or(!said(&[K::SpectrumType]))
        && !["LC", "ESI", "APCI", "APPI", "MALDI"]
            .iter()
            .any(|w| instrument.contains(w))
        && mode.is_none_or(|m| !m.trim_start().starts_with(['n', 'N']))
        && pol::adduct_in_name(c.get(&[K::Name]).unwrap_or("")).is_empty()
}

/// Whether the record says it is a full scan (`Spectrum_type: MS1`, `MSLEVEL: 1`) or the fragments of a chosen ion (`MS2`, `MSLEVEL: 2`); `None` when it
/// states no MS level (`Spectrum_type: Centroid`).
pub(super) fn full_scan(c: &Rec) -> Option<bool> {
    let text = |k| c.get(&[k]).unwrap_or("").trim().to_ascii_lowercase();
    let kind = text(K::SpectrumType);
    if kind.contains("ms") {
        return Some(kind == "ms" || kind == "ms1");
    }
    let level = text(K::MsLevel);
    let level = level.strip_prefix("ms").unwrap_or(&level);
    (!is_placeholder(level)).then_some(level == "1")
}

/// The record states its molecular ion as the precursor (`[M]+`, `[M]+.`, `M+`): with no MS level it is a full EI scan.
pub(super) fn is_molecular_ion(c: &Rec) -> bool {
    c.get(&[K::PrecursorType, K::Adduct, K::IonAdduct])
        .is_some_and(|a| {
            let core: String = a.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
            core == "M" && a.contains('+')
        })
}
