//! `raw ms2 spectrum` and `raw ms2 xic` (`rawms2`): the precursor asked is matched to one group of product-ion scans, and only those scans are read.
//! The spectrum is the mean per bin over the group's scans (nothing subtracted), each bin with its loss from the precursor named from `rawloss`; its
//! `sum_evidence` is the evidence of `spectrum get --sum` (`specsum`) for the same window and precursor. The XIC is the trace of each product inside the
//! group's scans, judged by the `raw xic` judge, with its correlation to the MS1 trace of the precursor.

use std::collections::{BTreeMap, BTreeSet};

use crate::error::{Error, Result};
use crate::idxread::ReadAt;
use crate::json::{round, Out};
use crate::rawms2::{ce_of, members_head, Ask, Group, Groups, CE_TOL, LEVEL};
use crate::rawscan::ScanOut;
use crate::routes::Routes;

/// The group of `p`: the one whose precursors span `p`, else the one whose median is nearest, within the tolerance at `p`; else `err.raw.ms2.precursor`
/// naming the nearest three.
fn pick(g: &Groups, p: f64) -> Result<&Group> {
    // a precursor as `list` prints it, 4 decimals, is inside its own group
    if let Some(b) = g.v.iter().find(|b| p >= b.lo - 5e-5 && p <= b.hi + 5e-5) {
        return Ok(b);
    }
    let mut by: Vec<&Group> = g.v.iter().collect();
    crate::sortc::slice_by(&mut by, |a, b| {
        (a.mz - p)
            .abs()
            .total_cmp(&(b.mz - p).abs())
            .then(a.mz.total_cmp(&b.mz))
    });
    match by.first() {
        Some(b) if (b.mz - p).abs() <= g.tol.tol.at(p) => Ok(b),
        _ => {
            let near: Vec<String> = by
                .iter()
                .take(3)
                .map(|x| round(x.mz, 4).to_string())
                .collect();
            Err(Error::new("err.raw.ms2.precursor")
                .with("precursor", p)
                .with(
                    "nearest",
                    if near.is_empty() {
                        "none".into()
                    } else {
                        near.join(", ")
                    },
                ))
        }
    }
}

/// The `precursor` asked and the `match` found: the group's m/z, its spread, the distance and the channel-free count of its scans.
fn match_json(o: &mut Out, p: f64, grp: &Group) {
    o.raw(",\"precursor\":").num(p);
    o.raw(",\"match\":{\"precursor_mz\":")
        .num(round(grp.mz, 4))
        .raw(",\"precursor_min\":")
        .num(round(grp.lo, 4))
        .raw(",\"precursor_max\":")
        .num(round(grp.hi, 4));
    o.raw(",\"delta\":")
        .num(round(grp.mz - p, 4))
        .raw(",\"n_scans\":")
        .int(grp.pos.len() as i64)
        .raw("}");
}

/// Pearson's r of two equal-length series; `None` under 3 points or for a flat series.
fn pearson(x: &[f64], y: &[f64]) -> Option<f64> {
    let n = x.len() as f64;
    if x.len() < 3 {
        return None;
    }
    let (mx, my) = (x.iter().sum::<f64>() / n, y.iter().sum::<f64>() / n);
    let (mut sxy, mut sxx, mut syy) = (0.0, 0.0, 0.0);
    for (a, b) in x.iter().zip(y) {
        sxy += (a - mx) * (b - my);
        sxx += (a - mx) * (a - mx);
        syy += (b - my) * (b - my);
    }
    (sxx > 0.0 && syy > 0.0).then(|| sxy / (sxx * syy).sqrt())
}

/// `y` of the trace (`t`, `y`) at `at` by straight lines, `None` outside its first and last point.
fn interp(t: &[f64], y: &[f64], at: f64) -> Option<f64> {
    let k = t.partition_point(|&x| x < at);
    if k < t.len() && t[k] == at {
        return Some(y[k]);
    }
    if k == 0 || k >= t.len() {
        return None;
    }
    let f = (at - t[k - 1]) / (t[k] - t[k - 1]);
    Some(y[k - 1] + f * (y[k] - y[k - 1]))
}

/// The bins of a spectrum: the sum of each bin over the scans and the scans that hold it.
struct Bins {
    sums: BTreeMap<i64, f64>,
    present: BTreeMap<i64, usize>,
}

/// The rows of the spectrum (`cells` by sum, highest first, `n` scans) and the losses named among them, in mass order.
fn spectrum_rows(
    ask: &Ask,
    grp: &Group,
    cells: &[(i64, f64)],
    b: &Bins,
    n: f64,
    q: Option<f64>,
    dia: bool,
) -> (Vec<String>, Vec<&'static str>) {
    let base = cells.first().map_or(1.0, |c| c.1 / n);
    let keep = if ask.top == 0 {
        cells.len()
    } else {
        ask.top.min(cells.len())
    };
    let pc = ask.bin.centre(ask.bin.of(grp.mz));
    let nd = if ask.bin == crate::rawscan::Bin::Tenth {
        1
    } else {
        0
    };
    let mut losses: Vec<(i64, &'static str)> = Vec::new();
    let rows = cells[..keep]
        .iter()
        .map(|&(k, s)| {
            let mz = ask.bin.centre(k);
            let loss = round(pc - mz, nd);
            let name = (loss > 0.0 && !dia)
                .then(|| crate::rawloss::name_of(loss, 0.3))
                .flatten();
            if let Some(nm) = name.filter(|nm| !losses.iter().any(|l| l.1 == *nm)) {
                losses.push((loss.round() as i64, nm));
            }
            let mut o = Out::default();
            o.raw("{\"bin\":").int(k).raw(",\"mz\":").num(mz);
            o.raw(",\"mean\":").num(round(s / n, 3));
            o.raw(",\"share\":").num(round(100.0 * s / n / base, 2));
            o.raw(",\"loss_da\":")
                .opt((!dia).then_some(loss))
                .raw(",\"loss_name\":");
            match name {
                Some(nm) => o.str(nm),
                None => o.raw("null"),
            };
            o.raw(",\"n_scans_present\":")
                .int(b.present.get(&k).copied().unwrap_or(0) as i64);
            o.raw(",\"counts\":")
                .opt(q.map(|q| round(s / q, 3)))
                .raw("}");
            o.0
        })
        .collect();
    crate::sortc::slice_by(&mut losses, |a, b| a.0.cmp(&b.0));
    (rows, losses.into_iter().map(|l| l.1).collect())
}

/// The `summary` of a spectrum.
fn spectrum_summary(ask: &Ask, n_scans: usize, cells: &[(i64, f64)], losses: &[&str]) -> String {
    let mut s = Out::default();
    s.raw("{\"n_scans\":")
        .int(n_scans as i64)
        .raw(",\"base_peak\":");
    match cells.first() {
        Some(&(k, v)) => s
            .raw("{\"mz\":")
            .num(ask.bin.centre(k))
            .raw(",\"mean\":")
            .num(round(v / n_scans.max(1) as f64, 3))
            .raw("}"),
        None => s.raw("null"),
    };
    s.raw(",\"losses_found\":[");
    for (i, l) in losses.iter().enumerate() {
        s.raw(if i > 0 { "," } else { "" }).str(l);
    }
    s.raw("],\"n_bins\":").int(cells.len() as i64).raw("}");
    s.0
}

/// The members of an `xic` answer after the head and the match: the product window, the quantum and the thresholds of the judge.
fn xic_members(o: &mut Out, x: &crate::rawxic::Ask, qjson: &str) {
    o.raw(",\"da\":")
        .num(x.da)
        .raw(",\"ion_quantum\":")
        .raw(qjson);
    let t = &x.t;
    o.raw(",\"thresholds\":{\"min_sn\":")
        .num(t.min_sn)
        .raw(",\"min_points\":")
        .int(t.min_points as i64)
        .raw(",\"alpha\":")
        .num(t.alpha)
        .raw(",\"side_min\":")
        .num(t.side_min)
        .raw(",\"gap_min\":")
        .num(t.gap_min)
        .raw("}");
}

/// The correlation of a product's points inside `(a, b)` with the MS1 trace interpolated at their times, and how many points it used.
fn to_precursor(
    rt: &[f64],
    y: &[f64],
    (a, b): (f64, f64),
    ms1: Option<&(Vec<f64>, Vec<f64>)>,
) -> String {
    let (mut u, mut v) = (Vec::new(), Vec::new());
    if let Some((t1, y1)) = ms1 {
        for (i, &t) in rt.iter().enumerate().filter(|&(_, &t)| t >= a && t <= b) {
            if let Some(w) = interp(t1, y1, t) {
                u.push(y[i]);
                v.push(w);
            }
        }
    }
    let mut o = Out::default();
    o.raw(",\"r_to_precursor\":")
        .opt(pearson(&u, &v).map(|r| round(r, 3)))
        .raw(",\"r_points\":")
        .int(u.len() as i64)
        .raw("}");
    o.0
}

impl<R: ReadAt> Routes<R> {
    /// The ion quantum of the product-ion level (`raw info`'s rule) with its JSON.
    fn ms2_quantum(&mut self) -> Result<(Option<f64>, String)> {
        let probe = self.probe(LEVEL, crate::rawxic::PROBE)?;
        let q = crate::rawinfo::quantum_of(Some(&probe))
            .filter(|q| q.accepted)
            .map(|q| q.q);
        Ok((q, crate::rawinfo::quantum_json(Some(&probe))))
    }

    /// The group's scans inside the window and, with `ce`, within `CE_TOL` of it.
    fn spectrum_scans(
        &mut self,
        si: usize,
        grp: &Group,
        ask: &Ask,
        (lo, hi): (f64, f64),
    ) -> Result<Vec<usize>> {
        let (ar, scans) = self.idx.arrays_scans(si)?;
        let ce_ok = |j: usize| {
            ask.ce.is_none_or(|e| {
                scans
                    .get(ar.scan_ids[j] as usize)
                    .and_then(ce_of)
                    .is_some_and(|c| (c - e).abs() <= CE_TOL)
            })
        };
        Ok(grp
            .pos
            .iter()
            .copied()
            .filter(|&j| ar.rt[j] >= lo && ar.rt[j] <= hi && ce_ok(j))
            .collect())
    }

    /// The bins of the scans `pos` of section `si`.
    fn bins(&mut self, si: usize, pos: &[usize], bin: crate::rawscan::Bin) -> Result<Bins> {
        let mut lut = vec![u32::MAX; self.idx.arrays(si)?.rt.len()];
        for (n, &j) in pos.iter().enumerate() {
            lut[j] = n as u32;
        }
        let mut sums: BTreeMap<i64, f64> = BTreeMap::new();
        let mut seen: BTreeSet<(i64, usize)> = BTreeSet::new();
        if !pos.is_empty() {
            self.idx.each_peak_for(si, &lut, |c, mz, y| {
                let k = bin.of(mz);
                *sums.entry(k).or_default() += y;
                seen.insert((k, c));
            })?;
        }
        let mut present: BTreeMap<i64, usize> = BTreeMap::new();
        for (k, _) in &seen {
            *present.entry(*k).or_default() += 1;
        }
        Ok(Bins { sums, present })
    }

    pub(crate) fn ms2_spectrum(&mut self, ask: &Ask) -> Result<ScanOut> {
        let p = ask.precursor.unwrap_or(f64::NAN);
        let g = self.ms2_groups(ask, None)?;
        let grp = pick(&g, p)?;
        let (q, qjson) = self.ms2_quantum()?;
        let si = g.si.unwrap_or(0);
        let win = ask.rt.unwrap_or((f64::NEG_INFINITY, f64::INFINITY));
        let pos = self.spectrum_scans(si, grp, ask, win)?;
        let b = self.bins(si, &pos, ask.bin)?;
        let mut cells: Vec<(i64, f64)> = b
            .sums
            .iter()
            .map(|(&k, &s)| (k, s))
            .filter(|c| c.1 > 0.0)
            .collect();
        crate::sortc::slice_by(&mut cells, |a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        // the centre of a DIA window is no ion: no loss is counted from it
        let (ar, scans) = self.idx.arrays_scans(si)?;
        let dia = pos.iter().any(|&j| {
            let s = scans.get(ar.scan_ids[j] as usize);
            s.is_some_and(|s| s.wide_window().is_some())
        });
        let (rows, losses) = spectrum_rows(ask, grp, &cells, &b, pos.len() as f64, q, dia);
        let mut m = Out::default();
        m.raw(&members_head(ask, &g));
        match_json(&mut m, p, grp);
        m.raw(",\"bin\":")
            .str(ask.bin.name())
            .raw(",\"ce\":")
            .opt(ask.ce);
        m.raw(",\"top\":").int(ask.top as i64);
        m.raw(",\"ion_quantum\":").raw(&qjson);
        let ev = self.sum_evidence(
            LEVEL,
            win,
            (Some(grp.mz), None),
            None,
            crate::specsum::NO_BACKGROUND,
        )?;
        m.raw(",\"sum_evidence\":").raw(&ev);
        Ok(ScanOut {
            members: m.0,
            summary: spectrum_summary(ask, pos.len(), &cells, &losses),
            n_bins: cells.len(),
            rows,
        })
    }

    /// The summed intensity within `win` Da of each mass of `mzs`, per scan of `pos` (positions of section `si`, in rt order).
    fn traces(&mut self, si: usize, pos: &[usize], mzs: &[f64], win: f64) -> Result<Vec<Vec<f64>>> {
        let mut lut = vec![u32::MAX; self.idx.arrays(si)?.rt.len()];
        for (n, &j) in pos.iter().enumerate() {
            lut[j] = n as u32;
        }
        let mut y = vec![vec![0.0; pos.len()]; mzs.len()];
        if !pos.is_empty() {
            self.idx.each_peak_for(si, &lut, |c, mz, v| {
                for (k, m) in mzs.iter().enumerate() {
                    if (mz - m).abs() <= win {
                        y[k][c] += v;
                    }
                }
            })?;
        }
        Ok(y)
    }

    /// The MS1 trace of `mz` (± `da`) over the scans inside `(a, b)`: times and intensities; `None` without MS1 scans.
    pub(crate) fn ms1_trace(
        &mut self,
        mz: f64,
        da: f64,
        (a, b): (f64, f64),
    ) -> Result<Option<(Vec<f64>, Vec<f64>)>> {
        let Some(s1) = self.idx.section_of(1, self.pol) else {
            return Ok(None);
        };
        let (t1, pos1): (Vec<f64>, Vec<usize>) = {
            let ar = self.idx.arrays(s1)?;
            ar.rt
                .iter()
                .enumerate()
                .filter(|&(_, &t)| t >= a && t <= b)
                .map(|(j, &t)| (round(t, 4), j))
                .unzip()
        };
        let y1 = self.traces(s1, &pos1, &[mz], da)?.remove(0);
        Ok(Some((t1, y1)))
    }

    pub(crate) fn ms2_xic(&mut self, ask: &Ask) -> Result<ScanOut> {
        let x = ask
            .xic
            .as_ref()
            .ok_or_else(|| crate::rawms2::bad("product", ""))?;
        let p = ask.precursor.unwrap_or(f64::NAN);
        let g = self.ms2_groups(ask, None)?;
        let grp = pick(&g, p)?;
        let (q, qjson) = self.ms2_quantum()?;
        let si = g.si.unwrap_or(0);
        let rt: Vec<f64> = {
            let ar = self.idx.arrays(si)?;
            grp.pos.iter().map(|&j| round(ar.rt[j], 4)).collect()
        };
        let ys = self.traces(si, &grp.pos, &x.mz, x.da)?;
        let ms1 = self.ms1_trace(grp.mz, x.da, x.rt)?;
        let dt_s = crate::rawxic_judge::step_seconds(&rt);
        let (mut rows, mut peaks, mut traces) = (Vec::with_capacity(x.mz.len()), 0, 0);
        for (k, &m) in x.mz.iter().enumerate() {
            let y: Vec<f64> = ys[k].iter().map(|&v| round(v, 1)).collect();
            let j = crate::rawxic::judge(&rt, &y, x.rt, q, &x.t);
            peaks += usize::from(j.verdict == "peak");
            traces += usize::from(j.verdict == "trace");
            let mut row =
                crate::rawxic_json::row_json(m, x.da, x.rt, &j, (dt_s, q), false, &x.t.gates);
            row.pop();
            rows.push(row + &to_precursor(&rt, &y, x.rt, ms1.as_ref()));
        }
        let n_win = rt.iter().filter(|&&t| t >= x.rt.0 && t <= x.rt.1).count();
        let mut m = Out::default();
        m.raw(&members_head(ask, &g));
        match_json(&mut m, p, grp);
        xic_members(&mut m, x, &qjson);
        let mut s = Out::default();
        s.raw("{\"n_scans\":")
            .int(n_win as i64)
            .raw(",\"n_ms1_scans\":");
        match &ms1 {
            Some((t1, _)) => s.int(t1.len() as i64),
            None => s.raw("null"),
        };
        s.raw(",\"n_products\":").int(x.mz.len() as i64);
        s.raw(",\"products_with_peak\":").int(peaks as i64);
        s.raw(",\"products_with_trace\":")
            .int(traces as i64)
            .raw("}");
        Ok(ScanOut {
            members: m.0,
            summary: s.0,
            n_bins: rows.len(),
            rows,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{interp, pearson};

    #[test]
    fn pearson_and_interp_on_hand_numbers() {
        assert_eq!(
            pearson(&[1.0, 2.0, 3.0], &[2.0, 4.0, 6.0]).map(|r| (r * 1e9).round()),
            Some(1e9)
        );
        assert_eq!(pearson(&[1.0, 2.0], &[1.0, 2.0]), None);
        assert_eq!(pearson(&[1.0, 1.0, 1.0], &[1.0, 2.0, 3.0]), None);
        assert_eq!(interp(&[0.0, 1.0], &[0.0, 10.0], 0.25), Some(2.5));
        assert_eq!(interp(&[0.0, 1.0], &[0.0, 10.0], 1.0), Some(10.0));
        assert_eq!(interp(&[0.0, 1.0], &[0.0, 10.0], 1.5), None);
    }
}
