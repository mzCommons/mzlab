//! What a file holds, as PSI-MS terms: the kind of each chromatogram and the `fileContent` of a conversion.

use super::{cv, Header};
use crate::mzml::ChromKind;
use crate::readers::{ChromatogramEntry, ScanEntry};

type Term = (&'static str, &'static str);

const MS1: &str = "MS:1000579";
const CENTROID: Term = ("MS:1000127", "centroid spectrum");
const PROFILE: Term = ("MS:1000128", "profile spectrum");

/// The PSI-MS term of a trace. One of the device (pump, oven, detector) is a temperature or a flow rate when its name or its unit says so, else
/// `chromatogram type`: the vocabulary has no term for the others.
fn kind(k: ChromKind, id: &str, unit: &str) -> Term {
    match k {
        ChromKind::Tic => ("MS:1000235", "total ion current chromatogram"),
        ChromKind::Bpc => ("MS:1000628", "basepeak chromatogram"),
        ChromKind::Srm => ("MS:1001473", "selected reaction monitoring chromatogram"),
        ChromKind::Sic => ("MS:1000627", "selected ion current chromatogram"),
        ChromKind::Pda => ("MS:1000812", "absorption chromatogram"),
        ChromKind::Pressure => ("MS:1003019", "pressure chromatogram"),
        ChromKind::Analog | ChromKind::Other => {
            let name = id.to_ascii_lowercase();
            if name.contains("temperature") || matches!(unit, "°C" | "degree Celsius" | "kelvin") {
                ("MS:1002715", "temperature chromatogram")
            } else if name.contains("flow rate") || name.contains("flowrate") {
                ("MS:1003020", "flow rate chromatogram")
            } else {
                ("MS:1000626", "chromatogram type")
            }
        }
    }
}

/// The cvParam of a trace (`kind`).
pub(super) fn kind_term(k: ChromKind, id: &str, unit: &str) -> String {
    let (acc, name) = kind(k, id, unit);
    cv(acc, name, "")
}

/// The `fileContent` of `h` made true to what the conversion writes: the spectrum types of the levels of `scans`, the representation (`profile`: every
/// spectrum has this one; `None`: what the reader said), the optical spectra and the kinds of the ion and optical traces (the vocabulary keeps the device ones out of `fileContent`). A reader says only what it knows, and a file with no MS1 scan must not claim one.
pub(crate) fn file_content(
    h: &mut Header,
    scans: &[ScanEntry],
    profile: Option<bool>,
    optical: bool,
    traces: &[ChromatogramEntry],
) {
    // a SIM scan is no MS1 spectrum; the filter of a Thermo scan names it
    let ms1 = |v: &ScanEntry| v.livello == 1 && !v.filtro.contains(" SIM ");
    h.no_ms1 = !scans.iter().any(ms1);
    let given = std::mem::take(&mut h.content);
    let own = |a: &str| {
        given.iter().any(|(x, _)| x == a)
            && matches!(a, "MS:1000341" | "MS:1000326" | "MS:1000325" | "MS:1000583")
    };
    let mut add = |(acc, name): (&str, &str)| {
        if h.content.iter().all(|(a, _)| a != acc) {
            h.content.push((acc.into(), name.into()));
        }
    };
    if scans.iter().any(|v| v.livello == 1 && !ms1(v)) {
        add(("MS:1000582", "SIM spectrum"));
    }
    if scans.iter().any(|v| v.livello == 0) {
        add(("MS:1000294", "mass spectrum"));
    }
    if scans.iter().any(|v| v.livello > 1) && !given.iter().any(|(a, _)| own(a)) {
        add(("MS:1000580", "MSn spectrum"));
    }
    for (a, n) in &given {
        let representation = a == CENTROID.0 || a == PROFILE.0;
        let written = match a.as_str() {
            MS1 | "MS:1000580" | "MS:1000582" => false,
            _ if representation => profile.is_none() && !scans.is_empty(),
            _ => true,
        };
        if written {
            add((a, n));
        }
    }
    match profile.filter(|_| !scans.is_empty()) {
        Some(true) => add(PROFILE),
        Some(false) => add(CENTROID),
        None => {}
    }
    if optical {
        add(("MS:1000804", "electromagnetic radiation spectrum"));
    }
    let device = [ChromKind::Pressure, ChromKind::Analog, ChromKind::Other];
    for t in traces.iter().filter(|t| !device.contains(&t.tipo)) {
        add(kind(t.tipo, &t.id, &t.unita));
    }
    if h.no_ms1 && h.content.is_empty() {
        let all = ("MS:1000524".into(), "data file content".into());
        h.content.push(all);
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn scan(level: u8, filter: &str) -> ScanEntry {
        ScanEntry {
            id: "scan=1".into(),
            rt: 1.0,
            livello: level,
            polarita: 1,
            tic: 0.0,
            base_peak: None,
            filtro: filter.into(),
            precursore: None,
            position: None,
        }
    }

    fn trace(id: &str, tipo: ChromKind) -> ChromatogramEntry {
        ChromatogramEntry {
            id: id.into(),
            tipo,
            unita: String::new(),
        }
    }

    /// The accessions after the numbers they share, MS1 first when the header writes it.
    fn terms(
        given: &[&str],
        scans: &[ScanEntry],
        profile: Option<bool>,
        traces: &[ChromatogramEntry],
    ) -> Vec<String> {
        let mut h = Header {
            content: given.iter().map(|a| (a.to_string(), "x".into())).collect(),
            ..Header::default()
        };
        file_content(&mut h, scans, profile, false, traces);
        let ms1 = (!h.no_ms1).then(|| MS1.to_string());
        ms1.into_iter()
            .chain(h.content.into_iter().map(|c| c.0))
            .collect()
    }

    #[test]
    fn a_run_of_transitions_alone_claims_no_spectrum() {
        let list = [
            trace("TIC", ChromKind::Tic),
            trace("SRM SIC Q1=301.5 Q3=120.5", ChromKind::Srm),
            trace("Oven temperature", ChromKind::Analog),
            trace("% A", ChromKind::Analog),
        ];
        let got = terms(&[CENTROID.0, "MS:1000235"], &[], None, &list);
        assert_eq!(got, ["MS:1000235", "MS:1001473"]);
        // nothing to name: the parent term, no false claim
        assert_eq!(terms(&[], &[], None, &list[2..]), ["MS:1000524"]);
        assert_eq!(terms(&[], &[scan(0, "")], None, &[]), ["MS:1000294"]);
    }

    #[test]
    fn the_levels_written_are_the_ones_named() {
        let (one, two) = (scan(1, "FTMS + p ESI Full ms"), scan(2, ""));
        let both = [one.clone(), two.clone()];
        assert_eq!(terms(&[], &both, None, &[]), [MS1, "MS:1000580"]);
        assert_eq!(terms(&[], &[one], None, &[]), [MS1]);
        // a precursor-ion run names its own type, never MS1 or MSn
        let own = terms(&["MS:1000341", MS1], &[two], None, &[]);
        assert_eq!(own, ["MS:1000341"]);
        let sim = [scan(1, "+ c ESI SIM ms [300.5-301.5]")];
        assert_eq!(terms(&[], &sim, None, &[]), ["MS:1000582"]);
    }

    #[test]
    fn the_representation_is_the_one_the_conversion_writes() {
        let s = [scan(1, "")];
        assert_eq!(terms(&[PROFILE.0], &s, Some(false), &[]), [MS1, CENTROID.0]);
        assert_eq!(terms(&[PROFILE.0], &s, None, &[]), [MS1, PROFILE.0]);
    }

    #[test]
    fn a_device_trace_has_the_term_its_name_or_unit_says() {
        let acc = |id: &str, unit: &str| kind(ChromKind::Analog, id, unit).0;
        assert_eq!(acc("Column Temperature", ""), "MS:1002715");
        assert_eq!(acc("Oven", "kelvin"), "MS:1002715");
        assert_eq!(acc("Pump A Flowrate", "mL/min"), "MS:1003020");
        assert_eq!(acc("% B", "percent"), "MS:1000626");
    }
}
