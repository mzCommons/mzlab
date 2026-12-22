//! What the mzML says of a spectrum of a `.wiff` besides its points (vendor TIC, collision energy, isolation window, scan-type term): read from the sample
//! and experiment named in the spectrum id.

use super::reader::WiffReader;
use crate::mzml::Spectrum;

/// userParam of a product-ion spectrum: the collision energy spread (eV) of its experiment (`CES`), which no PSI-MS term covers.
pub const CES_PARAM: &str = "collision energy spread (eV)";
/// The userParam of an MS3 spectrum that holds the m/z of its first precursor (`Spectrum::precursor` is the second).
pub const PARENT_PARAM: &str = "ms3 first precursor m/z";

/// The number after `key` in a spectrum id (`sample=2 ... experiment=1`).
fn id_field(id: &str, key: &str) -> Option<usize> {
    id.split_whitespace()
        .find_map(|w| w.strip_prefix(key))
        .and_then(|v| v.parse::<usize>().ok())
}

/// The TIC the index of the file holds for the block of `s`, when the block is where the spectrum number says and the value is usable.
fn header_tic(l: &WiffReader, s: &Spectrum) -> Option<f64> {
    let p = l
        .parts
        .iter()
        .find(|p| Some(p.w.sample as usize) == id_field(&s.id, "sample="))?;
    let r = p.w.records.get(*p.scans.get(s.index)?)?;
    let same = id_field(&s.id, "cycle=") == Some(r.cycle + 1)
        && id_field(&s.id, "experiment=") == Some(r.experiment + 1);
    (same && r.tic.is_finite() && r.tic > 0.0).then_some(r.tic)
}

/// The method stores the energy of a negative-mode experiment with a minus sign; the mzML term is the energy in eV, so its magnitude (as msconvert writes it).
pub(super) fn energy_magnitude(ce: f64) -> f64 {
    ce.abs()
}

/// What the mzML says of a spectrum besides its points: the collision energy and isolation window of its experiment, and (readers module) the spectrum
/// type (CV term) of precursor-ion and neutral-loss scans.
pub(super) fn extra_of(l: &WiffReader, s: &Spectrum) -> crate::mzmlwrite::SpectrumExtra {
    let e = id_field(&s.id, "sample=")
        .and_then(|n| l.parts.iter().find(|p| p.w.sample as usize == n))
        .zip(id_field(&s.id, "experiment="))
        .and_then(|(p, e)| p.w.experiments.get(e.wrapping_sub(1)));
    // the vendor TIC of the block in every build: the engine (no `estesi`) writes the same mzML and index as the CLI and the app
    let mut extra = crate::mzmlwrite::SpectrumExtra {
        tic: header_tic(l, s),
        ..Default::default()
    };
    let Some(e) = e else { return extra };
    (extra.ce, extra.iso_half) = (e.ce.map(energy_magnitude), e.iso_half);
    extra.window = e.range.map(|[a, b]| (a, b));
    extra.beam = super::modes::beam_type(e.code);
    if let Some(v) = e.ces {
        extra.params.push((CES_PARAM.into(), v.to_string()));
    }
    // no CV term for a spread (the PSI-MS ramp terms are another thing); the declustering potential has one (`MS:1000875`, written in every build)
    extra.declustering = e.dp;
    if let Some(p) = e.parent {
        extra.params.push((PARENT_PARAM.into(), p.to_string()));
    }
    if e.code == Some(super::modes::CODE_PRECURSOR_ION) {
        // Q3 stays on a product and Q1 is scanned: the fixed mass is no precursor (`Wiff::precursor_of`), as ProteoWizard writes it
        (extra.product, extra.product_half) = (e.precursor, extra.iso_half.take());
    }
    // no precursor, so no `<activation>` for the energy
    if let (Some(super::modes::CODE_PRECURSOR_ION | super::modes::CODE_NEUTRAL_LOSS), Some(ce)) =
        (e.code, e.ce)
    {
        extra.ce = None;
        let ce = energy_magnitude(ce).to_string();
        extra.params.push((super::modes::CE_PARAM.into(), ce));
    }
    if let (Some(super::modes::CODE_NEUTRAL_LOSS), Some(l)) = (e.code, e.fixed) {
        extra.no_window = true;
        extra
            .params
            .push((super::modes::LOSS_PARAM.into(), l.to_string()));
    }
    if let Some(sg) = super::modes::tag(e.code) {
        extra
            .params
            .push((super::modes::SCAN_TYPE_PARAM.into(), sg.into()));
    }
    #[cfg(feature = "estesi")]
    if let Some((acc, name)) = super::extended::spectrum_term(e.code) {
        extra.params.push((format!("cv:{acc}"), name.to_string()));
    }
    extra
}

#[cfg(test)]
mod tests {
    use super::energy_magnitude;

    #[test]
    fn the_energy_of_a_negative_mode_experiment_has_no_minus_sign() {
        assert_eq!(energy_magnitude(-35.0), 35.0);
        assert_eq!(energy_magnitude(35.0), 35.0);
    }
}
