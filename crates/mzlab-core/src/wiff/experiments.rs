//! The experiments of a sample read from the method (`ExperimentHeader`): scan-type code, level, precursor, polarity, and the activation values
//! (collision energy, isolation window) that the method lists for each scan experiment; `dependent_scans` drops the header mass of IDA experiments.
use super::{modes, tof, Experiment, SAMPLES};
use crate::methodinfo::{self, Method};
use crate::ole::Ole;
use modes::CODE_PRODUCT;

/// Offsets inside `ExperimentHeader`: the precursor m/z (f64), the scan-type code (u32) and the polarity (u32).
pub(super) const HEADER_PRECURSOR: usize = 42;
const HEADER_CODE: usize = 122;
const HEADER_POLARITY: usize = 86;

/// Half of the 0.7 m/z (FWHM) that Q1 transmits at unit resolution, the only setting the method is assumed to hold (the resolution is not read per experiment).
const UNIT_HALF_WIDTH: f64 = 0.35;

pub(super) fn experiments(ole: &Ole, sample: u32) -> Vec<Experiment> {
    let mut out = Vec::new();
    while let Some(d) = ole.read(&format!(
        "MethodSubtree/Method{sample}/DeviceMethod0/Period0/Experiment{}/ExperimentHeader",
        out.len()
    )) {
        let code = d
            .get(HEADER_CODE..HEADER_CODE + 4)
            .and_then(|b| <[u8; 4]>::try_from(b).ok())
            .map(u32::from_le_bytes);
        let prec = d
            .get(HEADER_PRECURSOR..HEADER_PRECURSOR + 8)
            .map(|b| f64::from_le_bytes(b.try_into().unwrap_or([0; 8])))
            .filter(|p| p.is_finite() && *p > 0.0);
        let product = code == Some(CODE_PRODUCT);
        out.push(Experiment {
            code,
            level: if product { 2 } else { 1 },
            precursor: if product { prec } else { None },
            parent: None,
            fixed: None,
            ce: None,
            ces: None,
            dp: None,
            iso_half: None,
            range: None,
            window_s: None,
            acquired: Vec::new(),
            fill: None,
            polarity: d
                .get(HEADER_POLARITY..HEADER_POLARITY + 4)
                .and_then(|b| <[u8; 4]>::try_from(b).ok())
                .and_then(|b| match u32::from_le_bytes(b) {
                    0 => Some(1),
                    1 => Some(-1),
                    _ => None,
                }),
        });
    }
    out
}

/// The product-ion experiments of a sample acquired by IDA (it has a `DDERealTimeData` stream) are dependent scans: the survey picks their precursor at
/// every cycle, and the mass of their header is only the value the method was saved with: the header mass is dropped here and `Wiff::precursor_of` reads the
/// real one from that stream (level 2 stays; the channels group them as `dd:2:EPI`). True for such a sample: its index rows hold no point count at +26.
pub(super) fn dependent_scans(ole: &Ole, sample: u32, experiments: &mut [Experiment]) -> bool {
    if !ole.has(&format!("{SAMPLES}Sample{sample}/DDERealTimeData")) {
        return false;
    }
    experiments
        .iter_mut()
        .filter(|e| e.code == Some(CODE_PRODUCT))
        .for_each(|e| e.precursor = None);
    true
}

/// The scanned m/z range of every scan experiment, and the collision energy and the isolation window of the MS2 experiments: the method lists the energies of each scan experiment, and one value is the energy.
/// The spread (`CES`) of a product-ion experiment and the declustering potential of any scan experiment follow the same rule.
pub(super) fn activation(experiments: &mut [Experiment], method: &Option<Method>) {
    let Some(m) = method else { return };
    let one = |v: &[f64]| match v {
        [x] => Some(*x),
        _ => None,
    };
    for (i, e) in experiments.iter_mut().enumerate() {
        // a SWATH window is the method's (7.5 to 16 m/z, set by `extended::refine`); any other TOF MS/MS has ProteoWizard's half width
        match (e.code, e.level >= 2) {
            (Some(modes::CODE_TOF_MSMS), _) => {
                e.iso_half.get_or_insert(tof::HALF_WIDTH);
            }
            (_, true) => e.iso_half = Some(UNIT_HALF_WIDTH),
            _ => {}
        }
        let Some(x) = m.experiments.iter().find(|x| x.index == i) else {
            continue;
        };
        let methodinfo::Kind::Scan {
            range, ce, ces, dp, ..
        } = &x.kind
        else {
            continue;
        };
        e.fill = x.fill;
        e.range = *range;
        e.dp = one(dp);
        if e.level >= 2 {
            e.ce = one(ce);
            e.ces = one(ces);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scan_experiment_takes_the_range_of_its_method_and_an_mrm_one_none() {
        let experiment = |index, kind| methodinfo::Experiment {
            index,
            kind,
            damaged: Vec::new(),
            fill: None,
        };
        let scan = methodinfo::Kind::Scan {
            range: Some([110.0, 640.5]),
            ce: vec![25.0],
            ces: Vec::new(),
            dp: Vec::new(),
            precursor: None,
            code: None,
        };
        let method = Method {
            experiments: vec![
                experiment(0, scan),
                experiment(1, methodinfo::Kind::Mrm(Vec::new())),
            ],
            ..Method::default()
        };
        let mut all = vec![Experiment::default(); 2];
        activation(&mut all, &Some(method));
        let ranges: Vec<_> = all.iter().map(|e| e.range).collect();
        assert_eq!(ranges, [Some([110.0, 640.5]), None]);
    }
}
