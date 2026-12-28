//! The traces of a PRM run: from each MS2 scan, the intensity of every product ion of the peptides whose precursor lies in the isolation window.

use super::{Assigned, Panel};
use crate::srm::Trace;

/// One transition, with a trace for each isolation target that holds its precursor.
struct Slot {
    group: usize,
    channel: usize,
    ion: usize,
    precursor: f64,
    product: f64,
    found: Vec<(f64, Trace)>,
}

/// Takes the MS2 scans of a run in time order and gives its traces.
pub struct Collector {
    slots: Vec<Slot>,
    /// The empty answer, with the shape of the panel.
    places: Assigned,
    /// Width of the extraction on each side of a product ion, ppm.
    ppm: f64,
}

/// Two isolation targets this near are one.
const SAME_TARGET: f64 = 0.005;
/// Half the isolation width taken when a file does not say it.
const HALF: f64 = 0.5;

impl Collector {
    pub fn new(panel: &Panel, ppm: f64) -> Collector {
        let mut slots = vec![];
        let mut places = Assigned::default();
        for (group, g) in panel.groups.iter().enumerate() {
            for (channel, c) in g.channels.iter().enumerate() {
                let rows = c.transitions.iter().enumerate();
                slots.extend(rows.filter_map(|(ion, t)| {
                    Some(Slot {
                        group,
                        channel,
                        ion,
                        precursor: c.mz,
                        product: t.as_ref()?.mz,
                        found: vec![],
                    })
                }));
            }
            let empty = vec![None; g.ions.len()];
            places.traces.push(vec![empty; g.channels.len()]);
            places.several.push(false);
        }
        Collector { slots, places, ppm }
    }

    /// One centroided MS2 scan: its time (min), isolation target, half the isolation width when known, and its peaks by m/z.
    pub fn scan(&mut self, rt: f64, target: f64, half: Option<f64>, mz: &[f64], y: &[f64]) {
        let half = half.filter(|h| *h > 0.0).unwrap_or(HALF);
        for s in &mut self.slots {
            if (s.precursor - target).abs() > half {
                continue;
            }
            let tol = s.product * self.ppm * 1e-6;
            let a = mz.partition_point(|m| *m < s.product - tol);
            let b = mz.partition_point(|m| *m <= s.product + tol).min(y.len());
            // the tallest peak: a sum would add the noise beside it
            let v = y
                .get(a..b)
                .unwrap_or(&[])
                .iter()
                .copied()
                .fold(0.0, f64::max);
            let near = |f: &(f64, Trace)| (f.0 - target).abs() <= SAME_TARGET;
            let k = s.found.iter().position(near).unwrap_or_else(|| {
                let t = Trace {
                    q1: target,
                    q3: s.product,
                    ..Trace::default()
                };
                s.found.push((target, t));
                s.found.len() - 1
            });
            let t = &mut s.found[k].1;
            t.t.push(rt);
            t.y.push(v);
        }
    }

    /// The traces, and the place of each transition among them: of several isolation targets, the one nearest to the precursor.
    pub fn finish(self) -> (Vec<Trace>, Assigned) {
        let (mut traces, mut places) = (vec![], self.places);
        for s in self.slots {
            let far = |f: &(f64, Trace)| (f.0 - s.precursor).abs();
            places.several[s.group] |= s.found.len() > 1;
            let best = s.found.into_iter().min_by(|a, b| far(a).total_cmp(&far(b)));
            if let Some((_, t)) = best {
                places.traces[s.group][s.channel][s.ion] = Some(traces.len());
                traces.push(t);
            }
        }
        (traces, places)
    }
}
