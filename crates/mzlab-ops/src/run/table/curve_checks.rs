//! What says whether a batch of `quant.curve@1` can be trusted, as numbers beside each line: standards and QCs that come back near their nominal
//! concentration, the blank against the lowest standard, how steady the internal standard is, and the QCs of several batches together. The distances
//! (15 %, 20 % at the lowest standard) are those of ICH M10; nothing here changes a line or hides a concentration.

use super::*;

/// ICH M10 (2022) §3.2.4, §3.2.5.2, §3.3.2: a back-calculated value within 15 % of the nominal one, 20 % at the lowest standard.
const TOL: f64 = 15.0;
const TOL_LLOQ: f64 = 20.0;

/// One QC of one analyte: its nominal concentration in the unit of the line and what the line gives (`None`: no value, or left out by the user).
pub(super) struct Qc<'a> {
    analyte: &'a str,
    batch: &'a str,
    x: f64,
    back: Option<f64>,
}

/// The same concentration, whatever unit it was converted from.
fn same(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * a.abs().max(b.abs())
}

/// The largest distance from the nominal value, in percent.
fn tolerance(x: f64, lloq: f64) -> f64 {
    if x < lloq || same(x, lloq) {
        TOL_LLOQ
    } else {
        TOL
    }
}

fn within(back: f64, x: f64, tol: f64) -> bool {
    (accuracy(back, x) - 100.0).abs() <= tol + 1e-9
}

fn mean(v: &[f64]) -> Option<f64> {
    (!v.is_empty()).then(|| v.iter().sum::<f64>() / v.len() as f64)
}

/// The sum of the squared distances from the mean.
fn squares(v: &[f64]) -> f64 {
    let m = mean(v).unwrap_or(0.0);
    v.iter().map(|x| (x - m) * (x - m)).sum()
}

/// The coefficient of variation in percent (n − 1), from two values on.
fn cv(v: &[f64]) -> Option<f64> {
    let m = mean(v).filter(|m| *m > 0.0 && v.len() > 1)?;
    Some(100.0 * (squares(v) / (v.len() - 1) as f64).sqrt() / m)
}

fn median(mut v: Vec<f64>) -> Option<f64> {
    v.sort_by(f64::total_cmp);
    let hi = *v.get(v.len() / 2)?;
    let lo = *v.get((v.len() - 1) / 2)?;
    Some((lo + hi) / 2.0)
}

/// The variation inside the batches and in total (inside and between), in percent of the mean: one-way analysis of variance, also with batches of
/// different size. Without a batch of two values the first is unknown and the second is the plain variation of all of them.
fn precision(groups: &[Vec<f64>]) -> (Option<f64>, Option<f64>) {
    let all: Vec<f64> = groups.iter().flatten().copied().collect();
    let (n, k) = (all.len(), groups.len());
    let Some(m) = mean(&all).filter(|m| *m > 0.0 && k > 1) else {
        return (None, None);
    };
    if n == k {
        return (None, cv(&all));
    }
    let inside: f64 = groups.iter().map(|g| squares(g)).sum();
    let ms_in = inside / (n - k) as f64;
    let ms_between = (squares(&all) - inside).max(0.0) / (k - 1) as f64;
    let sq: f64 = groups.iter().map(|g| (g.len() * g.len()) as f64).sum();
    let size = (n as f64 - sq / n as f64) / (k - 1) as f64;
    let between = ((ms_between - ms_in) / size).max(0.0);
    let pct = |v: f64| Some(100.0 * v.sqrt() / m);
    (pct(ms_in), pct(ms_in + between))
}

impl<'a> Run<'a> {
    /// The batch of a sample: the first one its rows of the standards table give, empty when none does.
    fn batch_of(&self, s: &str) -> &'a str {
        let stds = self.stds;
        let mut rows = stds.iter().filter(|t| t.sample == s);
        rows.find(|t| !t.batch.is_empty())
            .map_or("", |t| t.batch.as_str())
    }

    /// The batches in the order met; the samples without one make a group of their own (empty name).
    pub(super) fn batches(&self) -> Vec<&'a str> {
        let mut out: Vec<&str> = Vec::new();
        for s in &self.samples {
            let b = self.batch_of(s);
            if !out.contains(&b) {
                out.push(b);
            }
        }
        out
    }

    /// The lines to fit for an analyte: one for each batch, or one for all the samples (`None`).
    pub(super) fn lines(&self) -> Vec<Option<&'a str>> {
        if self.set.by_batch {
            self.batches().into_iter().map(Some).collect()
        } else {
            vec![None]
        }
    }

    /// Ends a row of the CSV, with its batch when each has its own line.
    pub(super) fn end_row(&self, csv: &mut String) {
        if let Some(b) = self.batch {
            csv.push(',');
            csv.push_str(&quoted(b));
        }
        csv.push('\n');
    }

    /// The samples the line of now is for: all, or those of its batch.
    pub(super) fn here(&self) -> Vec<&'a str> {
        let mine = |s: &&str| self.batch.is_none_or(|b| self.batch_of(s) == b);
        self.samples.iter().copied().filter(mine).collect()
    }

    /// Standards of several batches on one line, or samples no batch claims when each has its own: both go in the log.
    pub(super) fn note_batches(&mut self) {
        let names = self.batches();
        if self.set.by_batch {
            let loose = self.samples.iter().copied();
            let loose: Vec<&str> = loose.filter(|s| self.batch_of(s).is_empty()).collect();
            for s in loose.into_iter().filter(|_| names.len() > 1) {
                self.note("", s, "kept", "no_batch", "");
            }
            return;
        }
        let holds = |b: &&&str| {
            let mut stds = self.stds.iter().filter(|t| t.role == "standard");
            !b.is_empty() && stds.any(|t| self.batch_of(&t.sample) == **b)
        };
        let with: Vec<&str> = names.iter().filter(holds).copied().collect();
        if with.len() > 1 {
            self.note("", "", "kept", "batches_together", &with.join(", "));
        }
    }

    /// Keeps what a QC with a nominal concentration came back as.
    pub(super) fn note_qc(
        &mut self,
        a: &'a str,
        s: &str,
        (t, unit): (&Std, &str),
        back: Option<f64>,
    ) {
        let x = known(t, unit).filter(|_| t.role == "qc");
        if let Some(x) = x {
            let batch = self.batch_of(s);
            self.qcs.push(Qc {
                analyte: a,
                batch,
                x,
                back,
            });
        }
    }

    /// The `checks` of a line: `standards`, `qc` by level, `blanks`, `istd`. `first` = the first QC of this line in `qcs`.
    pub(super) fn write_checks(
        &self,
        o: &mut Out,
        (a, istd): (&str, Option<&str>),
        (f, range, points): (Option<&Fit>, (f64, f64), &[Point]),
        first: usize,
    ) {
        // a standard left out counts among all of them: a line that passes only without its bad points must say how many it lost
        let above: Vec<&Point> = points.iter().filter(|p| p.x > 0.0).collect();
        let good = above.iter().filter(|p| {
            let back = (f.zip(p.y).filter(|_| p.out.is_none()))
                .and_then(|(f, y)| f.inverse_on(y, range.0, range.1));
            back.is_some_and(|b| within(b, p.x, tolerance(p.x, range.0)))
        });
        o.raw(",\"checks\":{\"standards\":{\"n\":")
            .int(above.len() as i64);
        o.raw(",\"within\":").int(good.count() as i64);
        o.raw("},\"qc\":[");
        write_levels(o, &self.qcs[first..], range.0);
        o.raw("],\"blanks\":[");
        let signal = |a: &str, s: &str| self.peak(a, s).and_then(|r| r.signal);
        let role = |s: &str| self.info(a, s).role;
        let low: Vec<f64> = (points.iter())
            .filter(|p| p.out.is_none() && same(p.x, range.0))
            .filter_map(|p| signal(a, &p.std.sample))
            .collect();
        let low = mean(&low).filter(|v| *v > 0.0);
        let is_of = |s: &str| {
            let is = istd.filter(|is| self.set.user_excluded(is, s).is_none())?;
            signal(is, s).filter(|v| *v > 0.0)
        };
        let here = self.here();
        let known: Vec<f64> = (here.iter())
            .filter(|s| matches!(role(s), "standard" | "qc"))
            .filter_map(|s| is_of(s))
            .collect();
        let mid = median(known.clone());
        let pct = |v: Option<f64>, of: Option<f64>| v.zip(of).map(|(v, of)| 100.0 * v / of);
        for (k, s) in here.iter().filter(|s| role(s) == "blank").enumerate() {
            o.raw(if k > 0 {
                ",{\"sample\":"
            } else {
                "{\"sample\":"
            })
            .str(s);
            o.raw(",\"lloq_pct\":").opt(pct(signal(a, s), low));
            o.raw(",\"istd_pct\":").opt(pct(is_of(s), mid)).raw("}");
        }
        o.raw("],\"istd\":");
        if istd.is_none() {
            o.raw("null}");
            return;
        }
        let used: Vec<&str> = here.into_iter().filter(|s| role(s) != "blank").collect();
        let seen: Vec<(&str, f64)> = used.iter().filter_map(|s| Some((*s, is_of(s)?))).collect();
        o.raw("{\"n\":").int(used.len() as i64);
        o.raw(",\"missing\":").int((used.len() - seen.len()) as i64);
        o.raw(",\"cv_pct\":").opt(cv(&known));
        let by = |a: &&(&str, f64), b: &&(&str, f64)| a.1.total_cmp(&b.1);
        for (key, hit) in [
            ("lowest", seen.iter().min_by(by)),
            ("highest", seen.iter().max_by(by)),
        ] {
            o.raw(",\"").raw(key).raw("\":");
            match hit {
                Some((s, v)) => {
                    o.raw("{\"sample\":").str(s);
                    o.raw(",\"pct\":").opt(pct(Some(*v), mid)).raw("}")
                }
                None => o.raw("null"),
            };
        }
        o.raw("}}");
    }

    /// `qc_batches`: the QC levels measured in two batches or more, with the variation inside the batches and in total. Absent without any.
    pub(super) fn write_qc_batches(&self, o: &mut Out) -> Result<()> {
        let mut first = true;
        for a in &self.analytes {
            let mine: Vec<&Qc> = self.qcs.iter().filter(|q| q.analyte == *a).collect();
            for x in levels(mine.iter().copied()) {
                let mut groups: Vec<(&str, Vec<f64>)> = Vec::new();
                for q in mine.iter().filter(|q| same(q.x, x) && !q.batch.is_empty()) {
                    let Some(b) = q.back else { continue };
                    match groups.iter_mut().find(|g| g.0 == q.batch) {
                        Some(g) => g.1.push(b),
                        None => groups.push((q.batch, vec![b])),
                    }
                }
                if groups.len() < 2 {
                    continue;
                }
                let groups: Vec<Vec<f64>> = groups.into_iter().map(|g| g.1).collect();
                let all: Vec<f64> = groups.iter().flatten().copied().collect();
                let (inside, total) = precision(&groups);
                o.raw(if first { ",\"qc_batches\":[" } else { "," });
                first = false;
                o.raw("{\"analyte\":").str(a).raw(",\"x\":").num(x);
                o.raw(",\"unit\":").str(&self.unit(a)?);
                o.raw(",\"batches\":").int(groups.len() as i64);
                o.raw(",\"n\":").int(all.len() as i64);
                o.raw(",\"mean\":").opt(mean(&all));
                o.raw(",\"bias_pct\":")
                    .opt(mean(&all).map(|m| accuracy(m, x) - 100.0));
                o.raw(",\"cv_within_pct\":").opt(inside);
                o.raw(",\"cv_total_pct\":").opt(total).raw("}");
            }
        }
        if !first {
            o.raw("]");
        }
        Ok(())
    }
}

/// The elements of `qc`: one for each nominal concentration of the QCs of a line.
fn write_levels(o: &mut Out, mine: &[Qc], lloq: f64) {
    for (k, x) in levels(mine).into_iter().enumerate() {
        let all: Vec<&Qc> = mine.iter().filter(|q| same(q.x, x)).collect();
        let got: Vec<f64> = all.iter().filter_map(|q| q.back).collect();
        let tol = tolerance(x, lloq);
        o.raw(if k > 0 { ",{\"x\":" } else { "{\"x\":" }).num(x);
        o.raw(",\"n\":").int(all.len() as i64);
        o.raw(",\"measured\":").int(got.len() as i64);
        o.raw(",\"within\":")
            .int(got.iter().filter(|b| within(**b, x, tol)).count() as i64);
        o.raw(",\"tol_pct\":").num(tol);
        o.raw(",\"mean\":").opt(mean(&got));
        o.raw(",\"bias_pct\":")
            .opt(mean(&got).map(|m| accuracy(m, x) - 100.0));
        o.raw(",\"cv_pct\":").opt(cv(&got)).raw("}");
    }
}

/// The nominal concentrations of some QCs, from the lowest.
fn levels<'q, 'a: 'q>(qcs: impl IntoIterator<Item = &'q Qc<'a>>) -> Vec<f64> {
    let mut out: Vec<f64> = Vec::new();
    for q in qcs {
        if !out.iter().any(|x| same(*x, q.x)) {
            out.push(q.x);
        }
    }
    out.sort_by(f64::total_cmp);
    out
}

#[cfg(test)]
#[path = "curve_checks_tests.rs"]
mod tests;
