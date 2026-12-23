//! What the mzML of a `.raw` says of a scan besides its points: precursor chain, activation, the maker's totals, injection time, FAIMS and the trailer.

use opentfraw::extra::scan_extras_with;
use opentfraw::mzml::scan_metadata_with;
use opentfraw::{Activation, ExtraFields, ScanParams};

use super::{header_fields, raw_error, Field, RawReader, Stream};
use crate::error::Result;
use crate::mzml::{Extra, Spectrum};
use crate::mzmlwrite::{CvPar, Precursore, SpectrumExtra};
use crate::readers::ScanEntry;
use opentfraw::RawFileReader;

/// The dissociation terms the Thermo activation maps to, the same as the mzML writer of `opentfraw` (`to_msc_record`): CID is ion-trap CID on any
/// analyzer, since `ScanEvent::activation` already names the beam-type collisions HCD; none for the ones PSI-MS has no term for.
fn activation_terms(a: Activation) -> Vec<(String, String)> {
    const BEAM: (&str, &str) = ("MS:1000422", "beam-type collision-induced dissociation");
    const ETD: (&str, &str) = ("MS:1000598", "electron transfer dissociation");
    let t: &[(&str, &str)] = match a {
        Activation::HCD => &[BEAM],
        Activation::ETD => &[ETD],
        Activation::EThcD => &[
            ETD,
            (
                "MS:1002631",
                "electron-transfer/higher-energy collision dissociation",
            ),
        ],
        Activation::CID => &[("MS:1000133", "collision-induced dissociation")],
        Activation::MPID => &[("MS:1000435", "photodissociation")],
        Activation::ECD => &[("MS:1000250", "electron capture dissociation")],
        Activation::IRMPD => &[("MS:1000262", "infrared multiphoton dissociation")],
        Activation::PQD => &[("MS:1000599", "pulsed q dissociation")],
        Activation::UVPD => &[("MS:1003246", "ultraviolet photodissociation")],
        Activation::SID => &[("MS:1000136", "surface-induced dissociation")],
        Activation::NETD => &[("MS:1003247", "negative electron transfer dissociation")],
        // msconvert writes an empty activation for these (PSI-MS has proton transfer only as an ionization)
        Activation::PD | Activation::PTR | Activation::NPTR => &[],
    };
    t.iter()
        .map(|(a, n)| (a.to_string(), n.to_string()))
        .collect()
}

/// The energy of a step as msconvert writes it: `MS:1000045` collision energy, also when Thermo gives it normalized (owner's choice, 9 Dec 2026: the
/// tools that read Thermo mzML expect the term msconvert uses).
fn energy_term(v: f64) -> (String, f64) {
    ("MS:1000045".to_string(), v)
}

/// The precursor of one reaction: its m/z is the target, the selected ion the step's own when known (else the target), its window, activation and
/// energy its own (absent when the file does not give them for this step).
fn reaction_precursor(r: &opentfraw::ReactionInfo, spectrum_ref: Option<String>) -> Precursore {
    let half = r.isolation_width.map(|w| w / 2.0);
    Precursore {
        selected_mz: r.selected_mz.or(Some(r.precursor_mz)),
        charge: r.charge.filter(|&z| z > 0),
        intensity: None,
        iso_target: Some(r.precursor_mz),
        iso_lower: half,
        iso_upper: half,
        activation: r.activation.map(activation_terms).unwrap_or_default(),
        energy: r.energy.map(energy_term),
        spectrum_ref,
        ms_level: None,
    }
}

/// How far the two-decimal SPS list of the trailer can sit from the final target it repeats.
const SPS_ROUNDING: f64 = 0.006;

/// The precursors of a scan. Several isolated together (MSX, multi-band): one per reaction, each with its own target, window and energy. An MSn
/// chain, laid out as msconvert does: the SPS ions of the final step from the last the trailer lists to the first, the final step, then the earlier
/// steps back to the MS2 precursor, each with the level it was isolated at (`ms level`) and its own width; the trailer's selected ion and charge
/// on the step they belong to, never on the other SPS ions. The SPS ion that is the final target itself is written once, as the final step with the target's own digits (msconvert drops the first of
/// the list instead, which loses an ion when the list is sorted by m/z). A single step: the trailer's selected ion (`fallback`: the spectrum's own
/// when the trailer gives none).
fn precursors(
    p: &opentfraw::PrecursorInfo,
    fallback: Option<f64>,
    spectrum_ref: Option<String>,
) -> Vec<Precursore> {
    if p.reactions.iter().any(|r| r.multiple) {
        return p
            .reactions
            .iter()
            .map(|r| reaction_precursor(r, spectrum_ref.clone()))
            .collect();
    }
    if let [earlier @ .., last] = p.reactions.as_slice()
        && !earlier.is_empty()
    {
        let step = |r: &opentfraw::ReactionInfo, i: usize, from: Option<String>| Precursore {
            ms_level: u8::try_from(i + 1).ok(),
            ..reaction_precursor(r, from)
        };
        let end = step(last, earlier.len(), spectrum_ref);
        let own = p
            .sps_mz
            .iter()
            .position(|&mz| (mz - last.precursor_mz).abs() <= SPS_ROUNDING);
        let mut out = Vec::with_capacity(p.sps_mz.len() + p.reactions.len());
        for (i, &mz) in p.sps_mz.iter().enumerate().rev() {
            if Some(i) != own {
                out.push(Precursore {
                    selected_mz: Some(mz),
                    iso_target: Some(mz),
                    charge: None,
                    ..end.clone()
                });
            }
        }
        out.push(end);
        out.extend(
            earlier
                .iter()
                .enumerate()
                .rev()
                .map(|(i, r)| step(r, i, None)),
        );
        return out;
    }
    let half = p.isolation_width.map(|w| w / 2.0);
    vec![Precursore {
        selected_mz: p.selected_mz.or(p.target_mz).or(fallback),
        charge: p.charge.filter(|&z| z > 0),
        intensity: None,
        iso_target: p.target_mz,
        iso_lower: half,
        iso_upper: half,
        activation: p.activation.map(activation_terms).unwrap_or_default(),
        energy: p.collision_energy.map(energy_term),
        spectrum_ref,
        ms_level: None,
    }]
}

/// A header field of a scan.
pub(super) fn field(
    name: &str,
    value: impl ToString,
    unita: Option<&str>,
    cv: Option<&str>,
) -> Field {
    Field {
        name: name.into(),
        valore: value.to_string(),
        unita: unita.map(str::to_string),
        cv: cv.map(str::to_string),
    }
}

/// `Lettore::scan_extra` of the `.raw`: nothing when the sample cannot be opened, the plain precursor of the spectrum when the scan cannot be read.
/// `row`: `Lettore::row_extra`, the same without the userParams no row of the scan table reads.
pub(super) fn di_scansione(
    l: &mut RawReader,
    c: usize,
    k: usize,
    s: &Spectrum,
    row: bool,
) -> SpectrumExtra {
    if l.one(c).is_err() {
        return SpectrumExtra::default();
    }
    scan_extra(l, k, s, row).unwrap_or_default()
}

/// The trailer labels past which a row is read from the whole header: `spechead` keeps a bounded number of terms, so a header that long could lose
/// a term the row reads, and only the whole of it says which.
const ROW_TRAILER_MAX: usize = 1024;

/// The userParams of a scan. For a row of the scan table (`row`) only the one a row reads, `opentfraw.resolution`, from the trailer value
/// `scan_extras_with` takes it from: the trailer of an Orbitrap scan has dozens of labels, each a text built and never read.
fn user_params(
    raw: &RawFileReader,
    params: Option<ScanParams<'_>>,
    m: &opentfraw::mzml::ScanMetadata,
    row: bool,
) -> Vec<(String, String)> {
    let short = params
        .as_ref()
        .is_none_or(|p| p.record().values.len() <= ROW_TRAILER_MAX);
    if row && short {
        // a row reads one value, but a junk float among the fields it did read (`scan_params_known`) still says the trailer of this scan is damaged
        let bad = params.as_ref().map(damaged_known).unwrap_or_default();
        let mut out: Vec<(String, String)> = params
            .and_then(|p| p.orbitrap_resolution())
            .map(|v| ("opentfraw.resolution".to_string(), v.to_string()))
            .into_iter()
            .collect();
        if !bad.is_empty() {
            out.push((DAMAGED_HEADER.to_string(), bad.join(",")));
        }
        return out;
    }
    let empty = params.as_ref().map(empty_fields).unwrap_or_default();
    let all = scan_extras_with(raw, params, m, &ExtraFields::All);
    screen(all.into_iter().filter(|(k, _)| {
        !k.strip_prefix("opentfraw.")
            .is_some_and(|n| empty.iter().any(|e| e == n))
    }))
}

/// Name of the userParam that lists the fields of a scan whose trailer value no instrument writes (`SILENT-DAMAGE-CHECKS`).
pub(super) const DAMAGED_HEADER: &str = "mzLab damaged header";

/// Smallest nonzero magnitude a trailer value can have. A real Orbitrap, ion trap or TSQ trailer gave 4e-6 at the lowest over 54 files from every
/// family; junk bytes read as a 4-byte float give 1e-12 (a repeated 0xAB) or a power of two anywhere in the range, so this one limit finds about
/// half of the junk floats of a record, and a record has dozens (`SILENT-DAMAGE-CHECKS`, `tools/recovery_cases.py` case J1).
const TRAILER_MIN: f64 = 1e-9;

/// The step of a 64-bit `(a / b - 1) * 1e6` around zero. A Fusion trailer holds such a rounding residue in a ppm correction that is zero.
const PPM_STEP: f64 = f64::EPSILON / 2.0 * 1e6;

/// A number no instrument writes in a trailer: not finite, above 1e30 in magnitude, or nonzero below `TRAILER_MIN` and no whole number of `PPM_STEP`.
fn impossible_number(v: f64) -> bool {
    !v.is_finite()
        || v.abs() > 1e30
        || (v != 0.0 && v.abs() < TRAILER_MIN && (v / PPM_STEP).fract() != 0.0)
}

/// `impossible_number` of a trailer value written as text (text that is no number is not judged).
pub(super) fn impossible(text: &str) -> bool {
    text.parse::<f64>().is_ok_and(impossible_number)
}

/// The NaN a processor makes for a division that has no result, of either sign. An Astral Zoom writes it in `Pre-Accumulation Time (ms)` of a scan that has none:
/// the field is empty, not damaged. Junk bytes give another of the 16 million NaN.
fn is_empty(v: &opentfraw::generic_data::GenericValue) -> bool {
    use opentfraw::generic_data::GenericValue::{Float32, Float64};
    match v {
        Float32(x) => x.to_bits() << 1 == f32::NAN.to_bits() << 1,
        Float64(x) => x.to_bits() << 1 == f64::NAN.to_bits() << 1,
        _ => false,
    }
}

/// The name a trailer field has among the userParams (`trailer_extras_of`), without `opentfraw.`.
fn param_name(label: &str) -> String {
    let words: Vec<&str> = label
        .trim()
        .trim_end_matches(':')
        .split_whitespace()
        .collect();
    format!("trailer.{}", words.join("_"))
}

/// The names of the trailer fields the instrument left empty (`is_empty`): they say nothing, so the scan does without them.
fn empty_fields(p: &ScanParams<'_>) -> Vec<String> {
    p.record()
        .values
        .iter()
        .filter(|(_, v)| is_empty(v))
        .map(|(label, _)| param_name(label))
        .collect()
}

/// The labels, in file order, of the float fields of the trailer fields a row reads (`scan_params_known`) that hold a value no instrument writes.
fn damaged_known(p: &ScanParams<'_>) -> Vec<String> {
    use opentfraw::generic_data::GenericValue::{Float32, Float64};
    p.record()
        .values
        .iter()
        .filter(|(_, v)| !is_empty(v))
        .filter(|(_, v)| match v {
            Float32(x) => impossible_number(f64::from(*x)),
            Float64(x) => impossible_number(*x),
            _ => false,
        })
        .map(|(label, _)| param_name(label))
        .collect()
}

/// The userParams of a scan without the values that cannot be real: each such field is left out and the scan carries `mzLab damaged header` with
/// the names of the fields (in the key order of the map they come from, `opentfraw.` removed), so a damaged trailer is no longer read as true.
fn screen(all: impl Iterator<Item = (String, String)>) -> Vec<(String, String)> {
    let (mut kept, mut bad) = (Vec::new(), Vec::new());
    for (k, v) in all {
        if impossible(&v) {
            bad.push(k.trim_start_matches("opentfraw.").to_string());
        } else {
            kept.push((k, v));
        }
    }
    if !bad.is_empty() {
        kept.push((DAMAGED_HEADER.to_string(), bad.join(",")));
    }
    kept
}

/// The row of the parent of every row: the last row before it whose level is one below (none for level 1 or when no such row came before). One pass,
/// the last row seen per level, so the lookup costs nothing per scan even on a run with no scan of the level above.
pub(super) fn parents(index: &[ScanEntry]) -> Vec<Option<u32>> {
    let mut last = [None::<u32>; 256];
    index
        .iter()
        .enumerate()
        .map(|(k, r)| {
            let p = (r.livello >= 2)
                .then(|| last[usize::from(r.livello) - 1])
                .flatten();
            last[usize::from(r.livello)] = Some(k as u32);
            p
        })
        .collect()
}

/// The cvParams of `<scan>` msconvert writes for a Thermo scan: the resolving power the trailer gives (an FT scan; none for an ion trap), the scan
/// event of the method (`preset scan configuration`, one-based; none when the scan has no readable event or the index stores 0xFFFF, where msconvert
/// writes 0 on some files and nothing on others), the injection time, the FAIMS voltage and the source fragmentation voltage.
fn scan_terms(
    resolution: Option<i32>,
    event: Option<u16>,
    injection_ms: Option<f64>,
    faims_cv: Option<f64>,
    source_offset: Option<f64>,
) -> Vec<CvPar> {
    let mut out = Vec::new();
    if let Some(r) = resolution.filter(|&r| r > 0) {
        out.push(CvPar::new("MS:1000800", "mass resolving power", r));
    }
    if let Some(e) = event.filter(|&e| e != u16::MAX) {
        out.push(CvPar::new(
            "MS:1000616",
            "preset scan configuration",
            u32::from(e) + 1,
        ));
    }
    if let Some(v) = injection_ms {
        out.push(
            CvPar::new("MS:1000927", "ion injection time", v)
                .with_unit("UO:0000028", "millisecond"),
        );
    }
    if let Some(v) = faims_cv {
        out.push(
            CvPar::new("MS:1001581", "FAIMS compensation voltage", v)
                .with_unit("UO:0000218", "volt"),
        );
    }
    if let Some(v) = source_offset {
        out.push(
            CvPar::new("MS:1001879", "source offset voltage", v).with_unit("UO:0000218", "volt"),
        );
    }
    out
}

/// The row of the scan the trailer of row `k` names as its master (`master`, a scan number; `first` is the number of row 0): only an earlier row of
/// a lower level, else none (the number is absent, zero on a scan with no master, or names a scan that cannot be a parent).
pub(super) fn named_parent(
    index: &[ScanEntry],
    k: usize,
    master: Option<i32>,
    first: u32,
) -> Option<usize> {
    usize::try_from(i64::from(master?) - i64::from(first))
        .ok()
        .filter(|&j| j < k && index[j].livello < index[k].livello)
}

/// Half the window msconvert sums the parent scan over for the intensity of a selected ion (`MS:1000042`), whatever the isolation window says
/// (checked against its output on ion trap and Orbitrap files, profile and centroid parents).
const PRECURSOR_SUM_HALF: f64 = 1.5;

/// `MS:1000042` of the plain MS2 scan `k`: the sum of the intensities of the points of its parent survey scan `j` within 1.5 m/z of the isolation `target`,
/// as msconvert writes it; not of the selected ion, the monoisotopic peak of the trailer, which can lie an isotope or more below. The last parent read is
/// kept: the MS2 scans of one cycle share it. `None` for a parent that is not a survey scan or cannot be read.
fn precursor_intensity(l: &mut RawReader, j: usize, k: usize, target: Option<f64>) -> Option<f64> {
    let mz = target?;
    if l.indice.get(j)?.livello != 1 || l.indice.get(k)?.livello != 2 || l.damaged.contains(&j) {
        return None;
    }
    if l.parent_points.as_ref().is_none_or(|(row, ..)| *row != j) {
        let idx = l.row(j).ok()?;
        let (x, y, _) = opentfraw::mzml::extract_arrays(&l.raw, &mut l.src, idx)?;
        l.parent_points = Some((j, x, y));
    }
    let (_, x, y) = l.parent_points.as_ref()?;
    window_sum(x, y, mz)
}

/// The intensities of the points of an ascending m/z array within `PRECURSOR_SUM_HALF` of `mz` (both ends included), added;
/// `None` when there is no signal there (the parent shows nothing of the ion), where msconvert writes no peak intensity.
fn window_sum(x: &[f64], y: &[f32], mz: f64) -> Option<f64> {
    let lo = x.partition_point(|&v| v < mz - PRECURSOR_SUM_HALF);
    let sum: f64 = x[lo..]
        .iter()
        .zip(&y[lo..])
        .take_while(|(v, _)| **v <= mz + PRECURSOR_SUM_HALF)
        .map(|(_, &i)| f64::from(i))
        .sum();
    (sum > 0.0).then_some(sum)
}

#[cfg(test)]
mod window_tests {
    use super::window_sum;

    #[test]
    fn the_window_is_1_5_each_side_ends_included() {
        let x = [99.0, 100.0, 101.0, 101.5, 101.75, 150.0];
        let y = [1.0, 2.0, 4.0, 8.0, 16.0, 32.0];
        // 100.0 and 101.0 and 101.5 lie within 1.5 of 100.0; 98.5 .. 101.5
        assert_eq!(window_sum(&x, &y, 100.0), Some(1.0 + 2.0 + 4.0 + 8.0));
        assert_eq!(window_sum(&x, &y, 120.0), None);
        assert_eq!(window_sum(&[], &[], 100.0), None);
    }
}

/// What the mzML says of scan `k` besides its points. The parent of an MSn scan is the scan its trailer names ("Master Scan Number", when that is an
/// earlier scan of a lower level), else the last scan of the level above that came before it (the "Master Index" of older trailers is not a scan
/// number). `None` when the scan cannot be read: the writer then falls back to the plain precursor of the spectrum.
fn scan_extra(l: &mut RawReader, k: usize, s: &Spectrum, row: bool) -> Option<SpectrumExtra> {
    let idx = l.row(k).ok()?;
    let first = l.raw.run_header.sample_info.first_scan_number;
    // a scan table decodes the scan just before: its metadata are taken as they are, and the trailer fields they read are all a row reads unless the
    // trailer is too long for the short way of `user_params`; the mzML lists the whole trailer
    let kept = l.kept.take().filter(|(j, _)| *j == k).map(|(_, x)| x);
    let (m, params) = match kept {
        Some((m, p)) if row && l.raw.scan_parameters.width() <= ROW_TRAILER_MAX => (m, p),
        Some((m, _)) => (m, l.raw.scan_params(&mut l.src, first + idx)),
        None => {
            let p = l.raw.scan_params(&mut l.src, first + idx);
            (
                scan_metadata_with(&l.raw, idx, p.as_ref().map(|p| p.borrowed()))?,
                p,
            )
        }
    };
    let mut e = SpectrumExtra {
        tic: Some(m.total_ion_current),
        base_peak: Some((m.base_peak_mz, m.base_peak_intensity)),
        window: (m.high_mz > m.low_mz).then_some((m.low_mz, m.high_mz)),
        observed: true,
        ..SpectrumExtra::default()
    };
    // from the metadata: the site hands over a scan without its filter (`scan_data`)
    e.ic = super::header::config_of(l, m.filter.as_deref().unwrap_or(&s.filter));
    e.scan_params = scan_terms(
        params.as_ref().and_then(|p| p.orbitrap_resolution()),
        m.has_event.then_some(m.scan_event),
        m.ion_injection_time_ms,
        m.faims_cv,
        m.source_offset,
    );
    if let Some(p) = &m.precursor {
        let master = params
            .as_ref()
            .and_then(|t| t.0.get_i32("Master Scan Number:"));
        let parent_row =
            named_parent(&l.indice, k, master, first).or(l.parents.get(k)?.map(|j| j as usize));
        let parent = parent_row.map(|j| l.indice[j].id.clone());
        e.precursors = precursors(p, s.precursor, parent);
        if let (Some(j), [one]) = (parent_row, e.precursors.as_mut_slice()) {
            one.intensity = precursor_intensity(l, j, k, one.iso_target.or(one.selected_mz));
        }
    }
    e.params = user_params(&l.raw, params, &m, row);
    if !row && !s.profile {
        e.arrays.extend(charges(l, first + idx, s.mz.len()));
    }
    if e.params.iter().any(|(n, _)| n == DAMAGED_HEADER) {
        l.headers.insert(k);
    }
    Some(e)
}

/// The charge the instrument gave each of the `n` centroids of a scan (`MS:1000516`, 0 where it gave none); `None` when no peak has one.
fn charges(l: &mut RawReader, scan: u32, n: usize) -> Option<Extra> {
    let z = l.raw.read_scan_labels(&mut l.src, scan).ok()?.charges;
    (z.len() == n && z.iter().any(|z| *z > 0.0)).then(|| Extra {
        index: 0,
        cv: "MS:1000516".to_string(),
        name: "charge array".to_string(),
        values: z.into_iter().map(f64::from).collect(),
    })
}

fn median(mut v: Vec<f32>) -> f32 {
    // hot path: per-point/per-peak sort, std is ~2x faster than sortc (docs/agenti/wasm-caps.md, «Ordinamenti std nei percorsi caldi»)
    #[allow(clippy::disallowed_methods)]
    v.sort_by(f32::total_cmp);
    v[v.len() / 2]
}

/// The noise and the baseline an FT scan carries (a piecewise-linear function of m/z, a few dozen nodes): `thermo:noise_function` holds every node as
/// `m/z,noise,baseline` joined by `;` (nothing is lost: the value at a peak is the interpolation), `thermo:noise` and `thermo:baseline` the median of the nodes
/// for a quick read. A scan without them (ion trap, SRM) gives nothing. The peaks are not touched.
pub(super) fn noise_fields(raw: &RawFileReader, src: &mut Stream, idx: u32) -> Vec<Field> {
    let scan = raw.run_header.sample_info.first_scan_number + idx;
    let Ok(p) = raw.read_scan_labels(src, scan) else {
        return Vec::new();
    };
    let nodes = &p.noise_nodes;
    if nodes.is_empty() {
        return Vec::new();
    }
    let function = nodes
        .iter()
        .map(|n| format!("{},{},{}", n.mz, n.noise, n.baseline))
        .collect::<Vec<_>>()
        .join(";");
    vec![
        field(
            "thermo:noise",
            median(nodes.iter().map(|n| n.noise).collect()),
            None,
            None,
        ),
        field(
            "thermo:baseline",
            median(nodes.iter().map(|n| n.baseline).collect()),
            None,
            None,
        ),
        field("thermo:noise_function", function, None, None),
    ]
}

/// `Lettore::scan_header` of the `.raw`: the header fields of scan `k` and its noise nodes.
pub(super) fn scan_header(l: &mut RawReader, c: usize, k: usize) -> Result<Vec<Field>> {
    l.one(c)?;
    let idx = l.row(k)?;
    let first = l.raw.run_header.sample_info.first_scan_number;
    let params = l.raw.scan_params(&mut l.src, first + idx);
    let m = scan_metadata_with(&l.raw, idx, params.as_ref().map(|p| p.borrowed()))
        .ok_or_else(|| raw_error("scan metadata"))?;
    let mut out = header_fields(&l.raw, params, &m);
    out.extend(noise_fields(&l.raw, &mut l.src, idx));
    Ok(out)
}

#[cfg(test)]
#[path = "extra_tests.rs"]
mod tests;
