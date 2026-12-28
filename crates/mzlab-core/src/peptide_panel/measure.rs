//! One run measured with a panel: the peak of each peptide, then every transition between the same two times.

use super::pick::{pick, reach, Read};
use super::shares::{areas, judge};
use super::{
    Assigned, ChannelResult, Group, GroupFlag, GroupResult, IonFlag, Measured, Panel, Params, Peak,
    Ratio, Shares, State,
};
use crate::baseline::integrate;
use crate::srm::Trace;

/// A second peak with this part of the score of the first is worth a look.
const NEARLY: f64 = 0.8;
/// A peak still this part of its height at an end of the trace is cut.
const STILL_HIGH: f64 = 0.1;

/// The points of a trace between two times, both ends within half a step.
fn between(r: &Read, lo: f64, hi: f64) -> Option<(usize, usize)> {
    let (t, half) = (&r.trace.t, 0.5 * r.step);
    let a = t.partition_point(|x| *x < lo - half);
    let b = t.partition_point(|x| *x <= hi + half);
    let covered = *t.first()? <= lo + r.step && *t.last()? >= hi - r.step;
    (covered && b >= a + 2).then(|| (a, b - 1))
}

/// The value of a trace at any time, on the line between its points.
fn at(t: &Trace, x: f64) -> f64 {
    let i = t.t.partition_point(|v| *v < x);
    match (i.checked_sub(1), t.t.get(i)) {
        (Some(a), Some(b)) => {
            let part = (x - t.t[a]) / (b - t.t[a]);
            t.y[a] + (t.y[i] - t.y[a]) * part
        }
        (None, Some(_)) => t.y[i],
        _ => t.y.last().copied().unwrap_or(0.0),
    }
}

fn correlation(a: &[f64], b: &[f64]) -> Option<f64> {
    let n = a.len() as f64;
    let (ma, mb) = (a.iter().sum::<f64>() / n, b.iter().sum::<f64>() / n);
    let (mut ab, mut aa, mut bb) = (0.0, 0.0, 0.0);
    for (x, y) in a.iter().zip(b) {
        let (x, y) = (x - ma, y - mb);
        ab += x * y;
        aa += x * x;
        bb += y * y;
    }
    (aa > 0.0 && bb > 0.0).then(|| ab / (aa * bb).sqrt())
}

fn nothing(trace: Option<usize>) -> Measured {
    Measured {
        state: State::NotMeasured,
        trace,
        area: 0.0,
        height: 0.0,
        sn: 0.0,
        rt: 0.0,
        points: 0,
        r: None,
        deviation: None,
        flags: vec![],
    }
}

fn one(r: &Read, trace: Option<usize>, leader: &Read, peak: &Peak, p: &Params) -> Measured {
    let Some((a, b)) = between(r, peak.lo, peak.hi) else {
        return nothing(trace);
    };
    let (t, y) = (&r.trace.t, &r.trace.y);
    // a straight line between the background at the two ends, never over the trace there
    let floor = crate::baseline::floor(y);
    let (y0, y1) = (
        r.level[a].min(y[a]).max(floor),
        r.level[b].min(y[b]).max(floor),
    );
    let line = |x: f64| y0 + (y1 - y0) * (x - t[a]) / (t[b] - t[a]);
    let i = integrate(t, y, a, b, line);
    let height = i.height.max(0.0);
    let mut m = Measured {
        state: State::Low,
        area: (i.area + i.below).max(0.0) * 60.0,
        height,
        sn: height / r.noise,
        rt: t[i.apex],
        points: b - a + 1,
        ..nothing(trace)
    };
    if m.sn < p.min_sn {
        return m;
    }
    m.state = State::Detected;
    if std::ptr::eq(r, leader) {
        return m;
    }
    let other: Vec<f64> = t[a..=b].iter().map(|x| at(leader.trace, *x)).collect();
    m.r = correlation(&y[a..=b], &other);
    if m.sn < 2.0 * p.min_sn {
        return m;
    }
    if m.r.is_none_or(|r| r < p.min_r) {
        m.flags.push(IonFlag::Shape);
    }
    if (m.rt - peak.rt).abs() > reach(peak.width, r.step) {
        m.flags.push(IonFlag::Shifted);
    }
    m
}

fn ratio(g: &Group, channel: usize, standard: usize, all: &[ChannelResult]) -> Option<Ratio> {
    let named = g
        .channels
        .iter()
        .flat_map(|c| c.transitions.iter().flatten())
        .any(|t| t.quantifier);
    let wanted = |i: usize| {
        !named
            || (g.channels.iter()).any(|c| c.transitions[i].as_ref().is_some_and(|t| t.quantifier))
    };
    let pairs: Vec<(f64, f64, bool)> = (all[channel].ions.iter().zip(&all[standard].ions))
        .enumerate()
        .filter(|(i, _)| wanted(*i))
        .filter_map(|(_, (a, s))| Some((a.as_ref()?, s.as_ref()?)))
        .filter(|(a, s)| a.state == State::Detected && s.state == State::Detected && s.area > 0.0)
        .map(|(a, s)| (a.area, s.area, a.flags.is_empty() && s.flags.is_empty()))
        .collect();
    let over = |v: &[&(f64, f64, bool)]| {
        let (a, s) = v.iter().fold((0.0, 0.0), |(a, s), x| (a + x.0, s + x.1));
        (s > 0.0).then_some(a / s)
    };
    let value = over(&pairs.iter().collect::<Vec<_>>())?;
    let good: Vec<_> = pairs.iter().filter(|x| x.2).collect();
    Some(Ratio {
        value,
        ions: pairs.len(),
        clean: (good.len() < pairs.len()).then(|| over(&good)).flatten(),
        amount: g.channels[standard].amount.map(|a| a * value),
    })
}

/// What the run and the peak say as a whole.
fn flags(
    g: &Group,
    reads: &[Read],
    leader: Option<&Read>,
    peak: Option<&Peak>,
    p: &Params,
) -> Vec<GroupFlag> {
    let mut out = vec![];
    let (lo, hi) = g.times();
    let ends = |r: &Read| Some((*r.trace.t.first()?, *r.trace.t.last()?, r.step));
    if lo.is_finite()
        && (reads.iter().filter_map(ends)).any(|(a, b, s)| a > lo.max(0.0) + s || b < hi - s)
    {
        out.push(GroupFlag::WindowCut);
    }
    let (Some(peak), Some(leader)) = (peak, leader) else {
        out.push(if reads.is_empty() {
            GroupFlag::NotInRun
        } else {
            GroupFlag::NoPeak
        });
        return out;
    };
    if let Some((a, b)) = between(leader, peak.lo, peak.hi) {
        let y = &leader.trace.y;
        let over = |i: usize| y[i] - leader.level[i];
        let top = (a..=b).map(over).fold(0.0, f64::max);
        let last = y.len() - 1;
        if (a == 0 && over(0) > STILL_HIGH * top) || (b == last && over(last) > STILL_HIGH * top) {
            out.push(GroupFlag::PeakCut);
        }
        if b - a + 1 < p.min_points {
            out.push(GroupFlag::FewPoints);
        }
    }
    if peak
        .second
        .is_some_and(|(_, score)| score >= NEARLY * peak.score)
    {
        out.push(GroupFlag::SecondPeak);
    }
    out
}

fn group(
    g: &Group,
    at: usize,
    run: &[Trace],
    places: &Assigned,
    reference: Option<&Shares>,
    p: &Params,
) -> GroupResult {
    let traces = &places.traces[at];
    let mut reads = vec![];
    for (c, ions) in traces.iter().enumerate() {
        for (i, k) in ions.iter().enumerate() {
            let read = k
                .and_then(|k| run.get(k))
                .and_then(|t| Read::of(c, i, t, p.min_sn));
            reads.extend(read);
        }
    }
    let read = |c: usize, i: usize| reads.iter().find(|r| (r.channel, r.ion) == (c, i));
    let standard = g.standard();
    let peak = pick(&reads, standard, g.times());
    let leader = peak.as_ref().and_then(|k| read(k.leader.0, k.leader.1));
    let measured = |c: usize, i: usize| match (&peak, leader, read(c, i)) {
        (Some(peak), Some(leader), Some(r)) => one(r, traces[c][i], leader, peak, p),
        _ => nothing(traces[c][i]),
    };
    let mut channels: Vec<ChannelResult> = (g.channels.iter().enumerate())
        .map(|(c, ch)| ChannelResult {
            ions: (ch.transitions.iter().enumerate())
                .map(|(i, t)| t.as_ref().map(|_| measured(c, i)))
                .collect(),
            ratio: None,
        })
        .collect();
    let beside = standard.map(|s| areas(&channels[s].ions));
    for (c, ch) in channels.iter_mut().enumerate() {
        let partner = beside.as_deref().filter(|_| standard != Some(c));
        let Some(r) = partner.or_else(|| reference?.get(at, c)) else {
            continue;
        };
        let noise: Vec<f64> = (0..ch.ions.len())
            .map(|i| read(c, i).map_or(f64::INFINITY, |r| r.noise))
            .collect();
        judge(&mut ch.ions, r, &noise, p);
    }
    let mut flags = flags(g, &reads, leader, peak.as_ref(), p);
    if let Some(s) = standard {
        for c in (0..channels.len()).filter(|c| *c != s) {
            channels[c].ratio = ratio(g, c, s, &channels);
        }
        let seen = |m: &Measured| m.state == State::Detected;
        if peak.is_some() && !channels[s].ions.iter().flatten().any(seen) {
            flags.push(GroupFlag::StandardLow);
        }
    }
    if places.several[at] {
        flags.push(GroupFlag::SeveralTraces);
    }
    GroupResult {
        peak,
        channels,
        flags,
    }
}

/// One result for each group of the panel. `reference` gives the shares of a pure standard, asked where a channel has no labelled partner.
pub fn measure(
    panel: &Panel,
    run: &[Trace],
    places: &Assigned,
    reference: Option<&Shares>,
    p: &Params,
) -> Vec<GroupResult> {
    let labelled = panel.labelled();
    (panel.groups.iter().enumerate())
        .map(|(k, g)| {
            let mut r = group(g, k, run, places, reference, p);
            if labelled && g.standard().is_none() {
                r.flags.push(GroupFlag::NoStandard);
            }
            r
        })
        .collect()
}
