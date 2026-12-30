//! `ion_evidence` of `tp-structures/1`: each ion of the parent MS2 told as kept (retained), moved by the change of formula (shifted) or not seen in the
//! product MS2, with the reason it could be missed. The two scans are only called comparable when what was measured is given for both (#8985); without it
//! the answer says «unassessable» and names what is missing. Nothing here changes a probability or a structure.

use super::tp_rank::Resolution;
use crate::comparability::{
    assess_comparability, compare_pair, AbsenceCause, AcquiredSpectrum, Comparability,
    CompareParams, EnergyUnit, FragPeak, FragmentOutcome, Reason, SpectrumMeta,
};
use crate::sortc::SortC;
use mzlab_core::error::{Error, Result};
use mzlab_core::json::{round, Out, Value};

/// Parent ions told: the strongest ones, none under `LEAST_REL` per cent of the base peak.
const MAX_IONS: usize = 30;
const LEAST_REL: f64 = 2.0;

/// What is known of how one spectrum was measured; every field may be missing.
#[derive(Default)]
pub struct Scan {
    method: String,
    instrument: String,
    energy: Option<f64>,
    unit: Option<EnergyUnit>,
    purity: Option<f64>,
    mz_low: Option<f64>,
    mz_high: Option<f64>,
    min_rel: Option<f64>,
    id: String,
}

/// What `"ion_evidence"` asked for: the two scans' acquisition, which may be empty (`true`).
pub struct Request {
    parent: Scan,
    product: Scan,
}

fn bad() -> Error {
    Error::new("error.tpStructures.request")
}

fn scan(v: Option<&Value>) -> Result<Scan> {
    let Some(v) = v.filter(|v| !v.is_null()) else {
        return Ok(Scan::default());
    };
    let text = |k: &str| match v.get(k) {
        None | Some(Value::Null) => Ok(String::new()),
        Some(x) => x.str().map(|s| s.trim().to_string()).ok_or_else(bad),
    };
    let number = |k: &str| match v.get(k) {
        None | Some(Value::Null) => Ok(None),
        Some(x) => x.f64().filter(|n| n.is_finite()).map(Some).ok_or_else(bad),
    };
    let unit = match text("energy_unit")?.to_ascii_lowercase().as_str() {
        "" => None,
        "ev" => Some(EnergyUnit::Ev),
        "nce" => Some(EnergyUnit::Nce),
        _ => return Err(bad()),
    };
    Ok(Scan {
        method: text("method")?,
        instrument: text("instrument")?,
        energy: number("energy")?,
        unit,
        purity: number("purity")?,
        mz_low: number("mz_low")?,
        mz_high: number("mz_high")?,
        min_rel: number("min_rel")?,
        id: text("scan")?,
    })
}

impl Request {
    /// Nothing known of either scan (what `"ion_evidence": true` reads).
    pub fn blank() -> Request {
        Request {
            parent: Scan::default(),
            product: Scan::default(),
        }
    }
}

/// `"ion_evidence": true` or `{"parent": {...}, "product": {...}}` (each: method, instrument, energy, energy_unit `ev`|`nce`, purity 0..1, mz_low,
/// mz_high, min_rel in per cent, scan); `None` when it is absent or false.
pub fn read(v: Option<&Value>) -> Result<Option<Request>> {
    match v {
        None | Some(Value::Null) => Ok(None),
        Some(x) if x.bool() == Some(false) => Ok(None),
        Some(x) if x.bool() == Some(true) => Ok(Some(Request {
            parent: Scan::default(),
            product: Scan::default(),
        })),
        Some(x @ Value::Obj(_)) => Ok(Some(Request {
            parent: scan(x.get("parent"))?,
            product: scan(x.get("product"))?,
        })),
        Some(_) => Err(bad()),
    }
}

fn meta(s: &Scan, positive: bool, empty: bool, fallback: &str) -> SpectrumMeta {
    SpectrumMeta {
        scan_id: if s.id.is_empty() {
            fallback.into()
        } else {
            s.id.clone()
        },
        method: s.method.clone(),
        instrument: s.instrument.clone(),
        energy_unit: s.unit.unwrap_or(EnergyUnit::Unknown),
        energy_value: s.energy,
        polarity: Some(if positive { 1 } else { -1 }),
        precursor_mz: None,
        // the precursors of this command are [M+H]+ or [M-H]-
        precursor_charge: Some(1),
        isolation_purity: s.purity,
        mz_low: s.mz_low,
        mz_high: s.mz_high,
        min_rel_detectable: s.min_rel,
        filtered: false,
        missing_scan: empty,
    }
}

/// The peaks as per cent of the base peak, strongest first when `top` is given.
fn rel_peaks(list: &[(f64, f64)], top: Option<usize>) -> Vec<FragPeak> {
    let base = list.iter().map(|p| p.1).fold(0.0, f64::max);
    if base <= 0.0 {
        return vec![];
    }
    let mut v: Vec<FragPeak> = list
        .iter()
        .map(|&(mz, y)| FragPeak {
            mz,
            rel: y / base * 100.0,
            charge: None,
            corr_group: None,
        })
        .filter(|p| top.is_none() || p.rel >= LEAST_REL)
        .collect();
    if let Some(n) = top {
        v.sortc_by(|a, b| b.rel.total_cmp(&a.rel).then(a.mz.total_cmp(&b.mz)));
        v.truncate(n);
        v.sortc_by(|a, b| a.mz.total_cmp(&b.mz));
    }
    v
}

fn reason(r: Reason) -> &'static str {
    match r {
        Reason::MissingScan => "missing_scan",
        Reason::MissingMethod => "missing_method",
        Reason::MissingInstrument => "missing_instrument",
        Reason::MissingEnergy => "missing_energy",
        Reason::MissingPolarity => "missing_polarity",
        Reason::MissingCharge => "missing_charge",
        Reason::MissingIsolationPurity => "missing_isolation_purity",
        Reason::MissingScanRange => "missing_scan_range",
        Reason::UnknownDetectability => "unknown_detectability",
        Reason::MethodMismatch => "method_mismatch",
        Reason::InstrumentMismatch => "instrument_mismatch",
        Reason::EnergyUnitMismatch => "energy_unit_mismatch",
        Reason::EnergyMismatch => "energy_mismatch",
        Reason::PolarityMismatch => "polarity_mismatch",
        Reason::ChargeMismatch => "charge_mismatch",
        Reason::MixedPrecursor => "mixed_precursor",
        Reason::FilteredSpectrum => "filtered_spectrum",
    }
}

fn cause(c: AbsenceCause) -> &'static str {
    match c {
        AbsenceCause::MissingScan => "missing_scan",
        AbsenceCause::FilteredSpectrum => "filtered_spectrum",
        AbsenceCause::MixedPrecursor => "mixed_precursor",
        AbsenceCause::IncomparableAcquisition => "incomparable_acquisition",
        AbsenceCause::UnassessableAcquisition => "unassessable_acquisition",
        AbsenceCause::LowMassCutoff => "low_mass_cutoff",
        AbsenceCause::OutOfWindow => "out_of_window",
        AbsenceCause::LowSignal => "low_signal",
        AbsenceCause::UnknownDetectability => "unknown_detectability",
        AbsenceCause::CompetingExplanation => "competing_explanation",
        AbsenceCause::DiagnosticAbsent => "diagnostic_absent",
    }
}

fn write_ion(o: &mut Out, x: &FragmentOutcome) {
    let (kind, parent, product, ppm, shift, competing) = match x {
        FragmentOutcome::Retained {
            parent_mz,
            tp_mz,
            ppm_err,
            competing,
            ..
        } => (
            "retained",
            *parent_mz,
            Some(*tp_mz),
            Some(*ppm_err),
            None,
            *competing,
        ),
        FragmentOutcome::Shifted {
            parent_mz,
            tp_mz,
            ppm_err,
            delta_mz,
            competing,
            ..
        } => (
            "shifted",
            *parent_mz,
            Some(*tp_mz),
            Some(*ppm_err),
            Some(*delta_mz),
            *competing,
        ),
        FragmentOutcome::Unobserved { parent_mz, .. } => {
            ("unobserved", *parent_mz, None, None, None, 0)
        }
    };
    o.raw("{\"parent_mz\":")
        .num(round(parent, 4))
        .raw(",\"outcome\":")
        .str(kind);
    if let (Some(p), Some(e)) = (product, ppm) {
        o.raw(",\"product_mz\":")
            .num(round(p, 4))
            .raw(",\"ppm\":")
            .num(round(e, 1));
    }
    if let Some(d) = shift {
        o.raw(",\"shift\":").num(round(d, 4));
    }
    if let FragmentOutcome::Unobserved { cause: c, .. } = x {
        o.raw(",\"cause\":").str(cause(*c));
    } else if competing > 0 {
        o.raw(",\"competing\":").int(competing as i64);
    }
    o.raw("}");
}

fn write_status(o: &mut Out, status: &str, reasons: &[Reason]) {
    o.str(status).raw(",\"reasons\":[");
    for (i, r) in reasons.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" }).str(reason(*r));
    }
    o.raw("]");
}

/// `,"ion_evidence":{...}`: `status` is `comparable`, `incomparable` or `unassessable` (with `reasons`), or `no_parent_ms2`, `no_product_ms2`,
/// `unit_resolution` (a nominal-mass spectrum cannot tell a kept ion from a shifted one) when there is nothing to compare. `delta` is the change of the
/// neutral mass, in Da; each ion of the parent is `retained`, `shifted` by that change (charge one) or `unobserved` with its `cause`. Retained and
/// shifted ions are seen in the product whatever the acquisition; only the reading of a missing ion depends on it.
pub fn write(
    o: &mut Out,
    r: &Request,
    parent: &[(f64, f64)],
    product: &[(f64, f64)],
    delta: f64,
    positive: bool,
    resolution: Resolution,
) {
    o.raw(",\"ion_evidence\":{\"delta\":")
        .num(round(delta, 4))
        .raw(",\"status\":");
    let nothing = if resolution == Resolution::Unit {
        Some("unit_resolution")
    } else if parent.is_empty() {
        Some("no_parent_ms2")
    } else if product.is_empty() {
        Some("no_product_ms2")
    } else {
        None
    };
    if let Some(s) = nothing {
        o.str(s).raw(",\"reasons\":[],\"ions\":[]}");
        return;
    }
    let (p, t) = spectra(r, parent, product, positive);
    let params = CompareParams::default();
    match assess_comparability(&p.meta, &t.meta, &params) {
        Comparability::Comparable => write_status(o, "comparable", &[]),
        Comparability::Incomparable(v) => write_status(o, "incomparable", &v),
        Comparability::Unassessable(v) => write_status(o, "unassessable", &v),
    }
    o.raw(",\"ions\":[");
    for (i, x) in compare_pair(&p, &t, delta, &params)
        .outcomes
        .iter()
        .enumerate()
    {
        o.raw(if i > 0 { "," } else { "" });
        write_ion(o, x);
    }
    o.raw("]}");
}

/// The two spectra as `write` reads them.
fn spectra(
    r: &Request,
    parent: &[(f64, f64)],
    product: &[(f64, f64)],
    positive: bool,
) -> (AcquiredSpectrum, AcquiredSpectrum) {
    (
        AcquiredSpectrum {
            meta: meta(&r.parent, positive, false, "parent"),
            peaks: rel_peaks(parent, Some(MAX_IONS)),
        },
        AcquiredSpectrum {
            meta: meta(&r.product, positive, false, "product"),
            peaks: rel_peaks(product, None),
        },
    )
}

/// What became of each strong ion of the parent in the product (the `ions` of `write`); empty when there is nothing to compare.
pub fn outcomes(
    r: &Request,
    parent: &[(f64, f64)],
    product: &[(f64, f64)],
    delta: f64,
    positive: bool,
    resolution: Resolution,
) -> Vec<FragmentOutcome> {
    if resolution == Resolution::Unit || parent.is_empty() || product.is_empty() {
        return vec![];
    }
    let (p, t) = spectra(r, parent, product, positive);
    compare_pair(&p, &t, delta, &CompareParams::default()).outcomes
}

#[cfg(test)]
#[path = "tp_ion_evidence_tests.rs"]
mod tests;
