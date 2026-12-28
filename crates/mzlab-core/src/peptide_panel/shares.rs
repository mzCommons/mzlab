//! The share of each transition, and how far it is from a reference: the labelled standard of the same run, or the runs of a pure standard.

use super::{median, GroupResult, IonFlag, Measured, Params, State};

/// The areas of each channel relative to their sum, the median over the runs of a standard. Empty where fewer than two transitions were found in them.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Shares(pub Vec<Vec<Vec<Option<f64>>>>);

fn found(m: &Option<Measured>) -> Option<f64> {
    m.as_ref()
        .filter(|m| m.state == State::Detected && m.area > 0.0)
        .map(|m| m.area)
}

/// The shares of one channel in one run, only with every transition of the list found: a missing one would raise all the others.
fn one_run(ions: &[Option<Measured>]) -> Option<Vec<Option<f64>>> {
    let areas: Vec<Option<f64>> = ions.iter().map(found).collect();
    let whole = ions
        .iter()
        .zip(&areas)
        .all(|(m, a)| m.is_some() == a.is_some());
    let sum: f64 = areas.iter().flatten().sum();
    let n = areas.iter().flatten().count();
    (whole && n > 1).then(|| areas.iter().map(|a| a.map(|a| a / sum)).collect())
}

impl Shares {
    /// From the results of the standard runs, all measured with one panel.
    pub fn of(runs: &[&[GroupResult]]) -> Shares {
        let Some(first) = runs.first() else {
            return Shares::default();
        };
        let channel = |g: usize, c: usize, ions: usize| -> Vec<Option<f64>> {
            let all: Vec<Vec<Option<f64>>> = (runs.iter())
                .filter_map(|r| one_run(&r.get(g)?.channels.get(c)?.ions))
                .collect();
            (0..ions)
                .map(|i| median(all.iter().filter_map(|v| *v.get(i)?).collect()))
                .collect()
        };
        let groups = first.iter().enumerate().map(|(g, r)| {
            (r.channels.iter().enumerate())
                .map(|(c, ch)| channel(g, c, ch.ions.len()))
                .collect()
        });
        Shares(groups.collect())
    }

    pub(super) fn get(&self, group: usize, channel: usize) -> Option<&[Option<f64>]> {
        self.0.get(group)?.get(channel).map(Vec::as_slice)
    }
}

/// The areas found in a channel, as a reference for another.
pub(super) fn areas(ions: &[Option<Measured>]) -> Vec<Option<f64>> {
    ions.iter().map(found).collect()
}

/// Compares each transition with the reference: the scale between the two is the median over the transitions found in both, which one interference
/// among three or more does not move.
pub(super) fn judge(
    ions: &mut [Option<Measured>],
    reference: &[Option<f64>],
    noise: &[f64],
    p: &Params,
) {
    let scales: Vec<Option<f64>> = (ions.iter().zip(reference))
        .map(|(m, r)| Some(found(m)? / (*r)?))
        .collect();
    let n = scales.iter().flatten().count();
    let Some(middle) = median(scales.iter().flatten().copied().collect()) else {
        return;
    };
    // height over area is the same for every transition of one peak
    let tall = median(
        (ions.iter().flatten())
            .filter(|m| m.area > 0.0 && m.state == State::Detected)
            .map(|m| m.height / m.area)
            .collect(),
    );
    for (i, m) in ions.iter_mut().enumerate() {
        let Some(m) = m else {
            continue;
        };
        if let Some(scale) = scales.get(i).copied().flatten().filter(|_| n > 1) {
            let d = scale / middle - 1.0;
            m.deviation = Some(d);
            if d.abs() > p.share_tol {
                m.flags.push(match (n, d > 0.0) {
                    (2, _) => IonFlag::ShareUnclear,
                    (_, true) => IonFlag::ShareHigh,
                    (_, false) => IonFlag::ShareLow,
                });
            }
        } else if let (State::Low, Some(r), Some(tall)) =
            (m.state, reference.get(i).copied().flatten(), tall)
        {
            let expected = r * middle * tall;
            if noise.get(i).is_some_and(|s| expected > 2.0 * p.min_sn * s) {
                m.flags.push(IonFlag::Missing);
            }
        }
    }
}
