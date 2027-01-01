//! The groups of `op=parent` of several files put together (`raw ms2 parent A B C`, the same files on the page): a group of one file and a group of another that
//! have the precursor within 5 ppm and the time within 0.3 min (the rule that joins scans in a file) are one product seen in both. The control joins the groups
//! the 15 moved sets find in each file the same way, so the number of products found in two files or more has its chance level beside it. Evidence only.
//! `op=union` reads the keys of the groups (`real=F:P:T:L,...`: file, precursor, time, log10 chance; `ctl=A:F:P:T,...`: offset, file, precursor, time) as the
//! members of `control.groups` and the rows of each file give them, so the command and the page hand it the same text.

use crate::error::Result;
use crate::json::{round, Out};
use crate::rawms2::bad;
use crate::rawms2_parent::{found_groups, grouped, Seen, CONTROL};
use crate::rawscan::ScanOut;
use crate::routes::Query;

/// A product put together: the files that hold it and its key `(precursor, rt, log10 chance)`, the surest of its groups.
type Joined = (Vec<usize>, (f64, f64, f64));

/// A group is in two files at least to count as found again.
pub const MIN_FILES: usize = 2;

/// The question of `op=union`: the parent m/z (for the Δm/z of the rows), the number of files, the groups found and the groups of each moved set.
#[derive(Clone, Debug, PartialEq)]
pub struct Union {
    pub parent: f64,
    pub files: usize,
    /// `(file, precursor, rt, log10 chance)` of each group found.
    pub real: Vec<(usize, f64, f64, f64)>,
    /// `(offset index, file, precursor, rt)` of each group a moved set found.
    pub control: Vec<(usize, usize, f64, f64)>,
}

fn field(t: &str, n: usize, key: &str) -> Result<Vec<f64>> {
    let v: Vec<f64> = t
        .split(':')
        .filter_map(|x| x.trim().parse::<f64>().ok().filter(|y| y.is_finite()))
        .collect();
    if v.len() == n && v.len() == t.split(':').count() {
        Ok(v)
    } else {
        Err(bad(key, t))
    }
}

impl Union {
    /// `parent=MZ&files=N&real=F:P:T:L,...&ctl=A:F:P:T,...`.
    pub fn of(q: &Query) -> Result<Union> {
        let parent = q
            .some("parent")
            .and_then(|v| v.trim().parse::<f64>().ok())
            .filter(|x| *x >= 1.0 && *x <= 1e5);
        let files = q
            .some("files")
            .and_then(|v| v.trim().parse::<usize>().ok())
            .filter(|n| (1..=1000).contains(n));
        let (parent, files) = (
            parent.ok_or_else(|| bad("parent", ""))?,
            files.ok_or_else(|| bad("files", ""))?,
        );
        let list = |key: &str| -> Vec<String> {
            q.some(key)
                .unwrap_or("")
                .split(',')
                .filter(|t| !t.trim().is_empty())
                .map(str::to_string)
                .collect()
        };
        let (mut real, mut control) = (Vec::new(), Vec::new());
        for t in list("real") {
            let v = field(&t, 4, "real")?;
            real.push((v[0] as usize, v[1], v[2], v[3]));
        }
        for t in list("ctl") {
            let v = field(&t, 4, "ctl")?;
            control.push((v[0] as usize, v[1] as usize, v[2], v[3]));
        }
        if real.iter().any(|r| r.0 >= files)
            || control.iter().any(|c| c.0 >= CONTROL.len() || c.1 >= files)
        {
            return Err(bad("real", "file out of range"));
        }
        Ok(Union {
            parent,
            files,
            real,
            control,
        })
    }
}

/// The groups of `keys` put together: the files of each, the key of the best one (the lowest chance, then the earliest time) and its chance.
fn joined(keys: &[(usize, f64, f64, f64)]) -> Vec<Joined> {
    let (gid, n) = grouped(&keys.iter().map(|k| (k.1, k.2)).collect::<Vec<_>>());
    let mut out: Vec<Joined> = vec![(Vec::new(), (0.0, 0.0, f64::INFINITY)); n];
    for (k, &g) in keys.iter().zip(&gid) {
        let o = &mut out[g];
        if !o.0.contains(&k.0) {
            o.0.push(k.0);
        }
        // the surest chance, then the earliest time, then the lowest precursor: the same key whatever the order of the files
        let order =
            k.3.total_cmp(&o.1 .2)
                .then(k.2.total_cmp(&o.1 .1))
                .then(k.1.total_cmp(&o.1 .0));
        if order.is_lt() {
            o.1 = (k.1, k.2, k.3);
        }
    }
    for o in &mut out {
        crate::sortc::slice_ord(&mut o.0);
    }
    out
}

/// `op=union`: what the question puts together (the sample is not read).
pub(crate) fn answer(ask: &crate::rawms2::Ask) -> Result<ScanOut> {
    ask.union
        .as_ref()
        .map(union_of)
        .ok_or_else(|| bad("op", "union"))
}

/// The members, summary and rows of `op=union`.
pub fn union_of(u: &Union) -> ScanOut {
    let found = joined(&u.real);
    let multi = |g: &[Joined]| g.iter().filter(|x| x.0.len() >= MIN_FILES).count();
    let (mut totals, mut in_files) = (Vec::new(), Vec::new());
    for a in 0..CONTROL.len() {
        let keys: Vec<(usize, f64, f64, f64)> = u
            .control
            .iter()
            .filter(|c| c.0 == a)
            .map(|c| (c.1, c.2, c.3, 0.0))
            .collect();
        let g = joined(&keys);
        totals.push(g.len());
        in_files.push(multi(&g));
    }
    let mean = in_files.iter().sum::<usize>() as f64 / in_files.len() as f64;
    let mut m = Out::default();
    m.raw("\"op\":\"union\",\"n_files\":").int(u.files as i64);
    m.raw(",\"min_files\":")
        .int(MIN_FILES as i64)
        .raw(",\"control\":{\"offsets\":")
        .floats(&CONTROL);
    for (key, v) in [("groups_found", &totals), ("in_files", &in_files)] {
        m.raw(",\"").raw(key).raw("\":[");
        for (i, c) in v.iter().enumerate() {
            m.raw(if i > 0 { "," } else { "" }).int(*c as i64);
        }
        m.raw("]");
    }
    m.raw(",\"mean\":").num(round(mean, 2));
    m.raw(",\"max\":")
        .int(in_files.iter().copied().max().unwrap_or(0) as i64)
        .raw("}");
    let mut rows: Vec<&Joined> = found.iter().collect();
    crate::sortc::slice_by(&mut rows, |a, b| {
        b.0.len()
            .cmp(&a.0.len())
            .then(a.1 .2.total_cmp(&b.1 .2))
            .then(a.1 .1.total_cmp(&b.1 .1))
            .then(a.1 .0.total_cmp(&b.1 .0))
    });
    let rows: Vec<String> = rows
        .iter()
        .map(|(files, (p, t, l))| {
            let mut o = Out::default();
            o.raw("{\"rt\":").num(*t).raw(",\"precursor_mz\":").num(*p);
            o.raw(",\"delta\":").num(round(p - u.parent, 4));
            o.raw(",\"n_files\":")
                .int(files.len() as i64)
                .raw(",\"files\":[");
            for (i, f) in files.iter().enumerate() {
                o.raw(if i > 0 { "," } else { "" }).int(*f as i64);
            }
            o.raw("],\"log10_p\":").num(*l).raw("}");
            o.0
        })
        .collect();
    ScanOut {
        members: m.0,
        summary: format!(
            "{{\"n_groups\":{},\"n_in_files\":{}}}",
            found.len(),
            multi(&found)
        ),
        n_bins: rows.len(),
        rows,
    }
}

/// The groups an arm finds as `[[precursor, rt], ...]`, each by its surest scan (4 decimals, as the rows): what `op=union` puts together across files.
pub(crate) fn arm_keys(seen: &[Seen], a: usize, alpha: f64) -> String {
    let p = |s: &Seen| s.arms[a].as_ref().map_or(1.0, |x| x.p);
    let mut o = Out::default();
    o.raw("[");
    for (i, gr) in found_groups(seen, a, alpha).into_iter().enumerate() {
        let best = seen
            .iter()
            .filter(|s| s.group == gr && p(s) <= alpha)
            .min_by(|x, y| p(x).total_cmp(&p(y)).then(x.rt.total_cmp(&y.rt)));
        if let Some(s) = best {
            o.raw(if i > 0 { "," } else { "" })
                .floats(&[round(s.prec, 4), round(s.rt, 4)]);
        }
    }
    o.raw("]");
    o.0
}

#[cfg(test)]
#[path = "rawms2_union_tests.rs"]
mod tests;
