//! The chromatogram list of a sample, the same for the engine (`run.rs`) and the readers module (`run_extended.rs`, `mzlab-cli file convert`), in the order of
//! ProteoWizard: one `TIC` and one `BPC` for the whole sample, with a point for every index row of the experiments that give a TIC (the index TIC of the
//! row, and for a row that holds no scan a zero), then one SRM / SIM chromatogram per transition, the device traces (`devices.rs`) and the DAD TWC.
use super::modes::{
    self, CODE_FULL, CODE_MRM, CODE_MS3, CODE_NEUTRAL_LOSS, CODE_PRECURSOR_ION, CODE_PRODUCT,
    CODE_Q1,
};
use super::{Record, Wiff};
use crate::mzml::{ChromKind, Chromatogram};

impl Wiff {
    fn code(&self, e: usize) -> Option<u32> {
        self.experiments.get(e).and_then(|x| x.code)
    }

    /// True when the spectra of experiment `e` give rows of the TIC, as in ProteoWizard: full scan (EMS or Q1), precursor-ion, neutral-loss, MS3, enhanced
    /// product ion (EPI) and the TOF scans; the product-ion scans (code 6) give none. The MRM blocks always do.
    pub(crate) fn has_tic(&self, e: usize) -> bool {
        self.has_bpc(e) || self.code(e) == Some(CODE_MS3)
    }

    /// True when the spectra of experiment `e` also give rows of the BPC: the experiments with a TIC but MS3.
    pub(crate) fn has_bpc(&self, e: usize) -> bool {
        self.is_tof(e)
            || matches!(
                self.code(e),
                Some(CODE_FULL | CODE_Q1 | CODE_PRECURSOR_ION | CODE_NEUTRAL_LOSS | CODE_PRODUCT)
            )
    }

    /// True when experiment `e` is a TOF scan type (TOF MS or TOF MS/MS).
    pub(crate) fn is_tof(&self, e: usize) -> bool {
        self.code(e).is_some_and(modes::is_tof)
    }

    /// True when a row of experiment `e` that holds no block (a cycle that acquired nothing) is a point of the TIC: the experiments that give rows of it and the
    /// MRM ones (an experiment that acquires nothing in a cycle is a zero, as in ProteoWizard).
    pub(crate) fn gives_rows(&self, e: usize) -> bool {
        self.has_tic(e) || !self.scan_experiment(e)
    }

    /// True when the sample has a BPC: an MRM or other BPC experiment, and no experiment that gives rows of the TIC lacks one (a sample with an MS3 scan has
    /// none, nor one of SIM scans only).
    fn lists_bpc(&self) -> bool {
        let all = 0..self.experiments.len();
        all.clone()
            .any(|e| self.has_bpc(e) || self.code(e) == Some(CODE_MRM))
            && all.into_iter().all(|e| !self.has_tic(e) || self.has_bpc(e))
    }

    /// The `TIC` and `BPC` of the sample (one point for each row of `blocks`), one SRM chromatogram per transition that was acquired at least once, the device
    /// traces and the DAD TWC. With `trim_scheduled`, a scheduled transition keeps only the points within its window around the target RT, as msconvert does.
    /// The BPC of the scan rows is known only when the scans were decoded: when it is not (`RowBase::later`), it is left out and the indexes after the TIC
    /// leave room for the reader that adds it once it has seen every scan (`WiffReader::list_bpc`).
    pub(super) fn chromatograms_of(&self, blocks: Blocks) -> (Vec<Chromatogram>, RowBase) {
        let unit = "number of detector counts";
        let mut chroms = Vec::new();
        let Rows {
            rec,
            time,
            tic,
            bpc,
        } = blocks.rows;
        let full = bpc.iter().all(Option::is_some);
        let mut base = RowBase {
            rec,
            bpc: bpc.clone(),
            later: false,
        };
        if !time.is_empty() {
            let known: Vec<f64> = bpc.iter().map(|b| b.unwrap_or(0.0)).collect();
            chroms.push(total(0, "TIC".into(), ChromKind::Tic, time.clone(), tic));
            if self.lists_bpc() && full {
                chroms.push(total(1, "BPC".into(), ChromKind::Bpc, time, known));
            } else if self.lists_bpc() {
                base.later = true;
            }
        }
        let later = base.later as usize;
        for (e, ex) in blocks.experiments.into_iter().enumerate() {
            let known = self.mrm_transitions(e);
            let window = self.experiments.get(e).and_then(|x| x.window_s);
            for (j, (mut time, mut intensity)) in ex
                .cols
                .into_iter()
                .enumerate()
                .filter(|(_, c)| !c.0.is_empty())
            {
                let t = known.get(j);
                if let (true, Some(t), Some(w)) = (self.trim_scheduled, t, window) {
                    let half = f64::from(w) / 120.0;
                    let keep: Vec<bool> =
                        time.iter().map(|x| (x - t.dwell).abs() <= half).collect();
                    let mut k = keep.iter();
                    time.retain(|_| *k.next().unwrap_or(&true));
                    let mut k = keep.iter();
                    intensity.retain(|_| *k.next().unwrap_or(&true));
                    if time.is_empty() {
                        continue;
                    }
                }
                let (id, kind, q1, q3) = self.trace_of(e, j, t);
                chroms.push(Chromatogram {
                    index: chroms.len() + later,
                    id,
                    kind,
                    q1,
                    q3,
                    unit: unit.into(),
                    time,
                    intensity,
                });
            }
        }
        for d in &self.devices {
            chroms.push(Chromatogram {
                index: chroms.len() + later,
                ..d.clone()
            });
        }
        if let Some(dad) = &self.dad {
            chroms.push(dad.twc_chromatogram(chroms.len() + later));
        }
        (chroms, base)
    }
}

/// A TIC or BPC chromatogram (of no transition), in detector counts.
pub(super) fn total(
    index: usize,
    id: String,
    kind: ChromKind,
    time: Vec<f64>,
    intensity: Vec<f64>,
) -> Chromatogram {
    let unit = "number of detector counts".into();
    Chromatogram {
        index,
        id,
        kind,
        q1: None,
        q3: None,
        unit,
        time,
        intensity,
    }
}

/// The columns of one MRM experiment: per transition, the times and cps of the scans that acquired it.
#[derive(Default)]
pub(super) struct Experiment {
    pub(super) cols: Vec<(Vec<f64>, Vec<f64>)>,
}

/// The rows of the sample's TIC and BPC, in record order: the index of the record, its time (min) and TIC, and its base peak intensity when known (an MRM
/// block: its largest transition; an empty row: zero; a scan: its base peak when the points were decoded).
#[derive(Default)]
pub(super) struct Rows {
    pub(super) rec: Vec<usize>,
    pub(super) time: Vec<f64>,
    pub(super) tic: Vec<f64>,
    pub(super) bpc: Vec<Option<f64>>,
}

/// What a reader needs of the rows to complete the BPC once it has seen every scan: the record and the base peak (if known) of each point of the TIC,
/// and whether the BPC is still to be added.
#[derive(Default)]
pub struct RowBase {
    pub(crate) rec: Vec<usize>,
    pub(crate) bpc: Vec<Option<f64>>,
    pub(crate) later: bool,
}

/// The blocks of the sample: the rows of its TIC and BPC, and the columns of its MRM experiments.
pub(super) struct Blocks {
    pub(super) experiments: Vec<Experiment>,
    pub(super) rows: Rows,
    pub(super) cycles: Cycles,
}
/// The MRM blocks (cycles) of a sample: read, and left out as damaged (a NaN or infinite cps, a sparse block that does not add up), counted by `losses`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Cycles {
    pub read: usize,
    pub damaged: usize,
}

/// An MRM block as read: not there (past the end of the file), damaged (left out and counted, never a NaN in a trace), or its values.
pub(crate) enum Mrm<T> {
    Absent,
    Damaged,
    Read(T),
}

impl Blocks {
    pub(super) fn new(experiments: usize) -> Self {
        Blocks {
            experiments: (0..experiments).map(|_| Experiment::default()).collect(),
            rows: Rows::default(),
            cycles: Cycles::default(),
        }
    }

    /// The values of an MRM block, counted as read or damaged.
    pub(super) fn take<T>(&mut self, m: Mrm<T>) -> Option<T> {
        match m {
            Mrm::Absent => None,
            Mrm::Damaged => {
                self.cycles.damaged += 1;
                None
            }
            Mrm::Read(v) => {
                self.cycles.read += 1;
                Some(v)
            }
        }
    }

    /// A row of the TIC and BPC: record `rec` of the index, with the base peak of the block when it is known.
    pub(super) fn add_row(&mut self, rec: usize, r: &Record, base: Option<f64>) {
        let rows = &mut self.rows;
        rows.rec.push(rec);
        rows.time.push(r.time_min);
        rows.tic.push(r.tic);
        rows.bpc.push(base);
    }

    /// A row that holds no scan (a cycle with no ion): a zero in the TIC and the BPC, as ProteoWizard writes it.
    pub(super) fn add_empty(&mut self, rec: usize, r: &Record) {
        let rows = &mut self.rows;
        rows.rec.push(rec);
        rows.time.push(r.time_min);
        rows.tic.push(0.0);
        rows.bpc.push(Some(0.0));
    }
}
