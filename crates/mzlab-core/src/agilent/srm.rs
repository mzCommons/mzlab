//! The SRM chromatograms of an LC/MS run, one per transition, read from its MRM visits.

use std::collections::BTreeMap;

use super::lcmethod::LcMethod;
use super::scan::ScanRec;
use super::AgilentD;
use crate::error::Result;
use crate::idxread::ReadAt;
use crate::mzml::{ChromKind, Chromatogram};

impl Srm {
    /// `polarity` is +1, -1 or 0 (the file does not say): it is part of the trace, so the two polarities of one transition stay two chromatograms.
    /// `ce` is the collision energy of a product of the visit.
    pub(crate) fn add(
        &mut self,
        r: &ScanRec,
        polarity: i8,
        mz: &[f64],
        it: &[f64],
        ce: &dyn Fn(f64) -> Option<f64>,
    ) {
        for (&q3, &y) in mz.iter().zip(it) {
            let key = (
                thousandths(r.mz_of_interest),
                thousandths(q3),
                r.method_id,
                polarity,
            );
            let key = self.known(key, r.time_min);
            let ce = ce(q3);
            let trace = self.traces.entry(key).or_insert_with(|| Trace {
                ce,
                ..Trace::default()
            });
            trace.time.push(r.time_min);
            trace.intensity.push(y);
            // an energy that changes along the trace is not one energy of the transition
            trace.ce = trace.ce.filter(|_| trace.ce == ce);
        }
    }

    /// The trace a point of `key` at `time` goes on with: its own, else the one of the same Q1, method and polarity whose Q3 is nearest within `Q3_JITTER`
    /// and that has no point of this visit yet, else a new one. The stored Q3 of one transition moves by a few thousandths between the visits of a run.
    fn known(&self, key: Key, time: f64) -> Key {
        if self.traces.contains_key(&key) {
            return key;
        }
        let (q1, q3, method, pol) = key;
        // a damaged Q3 can lie at the end of the integers
        let (lo, hi) = (q3.saturating_sub(Q3_JITTER), q3.saturating_add(Q3_JITTER));
        self.traces
            .range((q1, lo, i32::MIN, i8::MIN)..=(q1, hi, i32::MAX, i8::MAX))
            .filter(|(k, t)| {
                (k.2, k.3) == (method, pol) && t.time.last().is_some_and(|l| *l < time)
            })
            .min_by_key(|(k, _)| (k.1 - q3).abs())
            .map_or(key, |(k, _)| *k)
    }

    /// The chromatograms, numbered from `first`; the id is `SRM SIC Q1=<q1> Q3=<q3>`, with ` method=<n>` added when two rows of the method share both, ` ce=<eV>`
    /// and ` polarity=positive|negative` when the visits say them.
    pub(crate) fn finish(self, first: usize) -> Vec<Chromatogram> {
        let mut shared: BTreeMap<(i64, i64, i8), usize> = BTreeMap::new();
        for (q1, q3, _, pol) in self.traces.keys() {
            *shared.entry((*q1, *q3, *pol)).or_default() += 1;
        }
        self.traces
            .into_iter()
            .enumerate()
            .map(|(k, ((q1, q3, method, pol), t))| {
                let mut id = format!("SRM SIC Q1={} Q3={}", plain(q1), plain(q3));
                if shared.get(&(q1, q3, pol)).is_some_and(|n| *n > 1) {
                    id += &format!(" method={method}");
                }
                if let Some(ce) = t.ce {
                    id += &format!(" ce={ce}");
                }
                // the polarity as the `.wiff` ids spell it: the mzML writer turns it into the scan polarity term
                id += match pol {
                    1 => " polarity=positive",
                    -1 => " polarity=negative",
                    _ => "",
                };
                Chromatogram {
                    index: first + k,
                    id,
                    kind: ChromKind::Srm,
                    q1: Some(q1 as f64 / 1000.0),
                    q3: Some(q3 as f64 / 1000.0),
                    unit: "number of detector counts".into(),
                    time: t.time,
                    intensity: t.intensity,
                }
            })
            .collect()
    }
}

/// A transition of the method: Q1 and Q3 (thousandths), polarity (0: the row does not say), collision energy.
type Row = (i64, i64, i8, f64);

fn rows_of(m: &LcMethod) -> Vec<Row> {
    let tables = m.tables.iter().filter(|t| t.name == "Scan Segments");
    tables
        .flat_map(|t| {
            (0..t.rows.len()).filter_map(move |k| {
                let cell = |name: &str| t.cell(k, name).and_then(super::lcdoc::whole);
                let polarity = match t.cell(k, "Polarity") {
                    Some("Positive") => 1,
                    Some("Negative") => -1,
                    _ => 0,
                };
                let (q1, q3) = (cell("Prec Ion")?, cell("Prod Ion")?);
                Some((
                    thousandths(q1),
                    thousandths(q3),
                    polarity,
                    cell("CE (V)")?.abs(),
                ))
            })
        })
        .collect()
}

/// The energy of a transition in the method, when all its rows agree.
fn energy_in(rows: &[Row], q1: f64, q3: f64, polarity: i8) -> Option<f64> {
    let near = |a: i64, b: f64| (a - thousandths(b)).abs() <= Q3_JITTER;
    let mut found = rows
        .iter()
        .filter(|r| near(r.0, q1) && near(r.1, q3))
        .filter(|r| r.2 == 0 || polarity == 0 || r.2 == polarity)
        .map(|r| r.3);
    let first = found.next()?;
    found.all(|ce| ce == first).then_some(first)
}

impl AgilentD {
    /// The collision energy of the product `q3` of an MRM visit: the one of the record, unless its products have energies of their own
    /// (`IsCollisionEnergyDynamic`, the record then says 0). Theirs is the one of the method.
    fn srm_energy(&self, r: &ScanRec, q3: f64, polarity: i8, method: &[Row]) -> Option<f64> {
        if self.energy_varies(r) {
            energy_in(method, r.mz_of_interest, q3, polarity)
        } else {
            r.collision_energy.map(f64::abs)
        }
    }

    /// The record says that the energy changes within the scan: its `CollisionEnergy` is then no energy.
    pub(crate) fn energy_varies(&self, r: &ScanRec) -> bool {
        self.extra_of_record(r, "IsCollisionEnergyDynamic")
            .is_some_and(|v| v != 0.0)
    }

    /// All the SRM chromatograms of the run, read from the MRM visits, and how many visits were left out because their points do not decode (`err.file.*`).
    pub(crate) fn srm_chromatograms<R: ReadAt>(
        &self,
        peak: &mut R,
        first: usize,
    ) -> Result<(Vec<Chromatogram>, usize)> {
        let mut srm = Srm::default();
        let method = self.lcm.as_ref().map(rows_of).unwrap_or_default();
        let mut left_out = 0;
        for r in self
            .records
            .iter()
            .filter(|r| self.is_mrm(r) && r.points > 0)
        {
            match self.points_of(peak, r) {
                Ok((mz, it)) => {
                    let polarity = self.polarity_of(r);
                    let ce = |q3| self.srm_energy(r, q3, polarity, &method);
                    srm.add(r, polarity, &mz, &it, &ce)
                }
                Err(e) if crate::readers::damages_one(&e) => left_out += 1,
                Err(e) => return Err(e),
            }
        }
        Ok((srm.finish(first), left_out))
    }
}

fn thousandths(v: f64) -> i64 {
    (v * 1000.0).round() as i64
}

fn plain(k: i64) -> String {
    format!("{}", k as f64 / 1000.0)
}

/// How far (in thousandths of m/z) the stored Q3 of one transition may move between two visits.
const Q3_JITTER: i64 = 5;

/// Q1 and Q3 in thousandths, `ScanMethodID`, polarity.
type Key = (i64, i64, i32, i8);

/// The points of one SRM chromatogram and the collision energy of its visits, when they all have the same one.
#[derive(Default)]
struct Trace {
    time: Vec<f64>,
    intensity: Vec<f64>,
    ce: Option<f64>,
}

/// The SRM chromatograms of the MRM visits: one per (Q1, Q3, `ScanMethodID`, polarity), the Q1 being `MzOfInterest` and the Q3 the m/z of a point of the visit.
#[derive(Default)]
pub(crate) struct Srm {
    traces: BTreeMap<Key, Trace>,
}

#[cfg(test)]
#[path = "srm_tests.rs"]
mod tests;
