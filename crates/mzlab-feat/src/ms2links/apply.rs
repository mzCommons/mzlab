//! The decisions of the user applied over the automatic links, in their order: an unlink takes away the links of a row to a file (at one CE or all),
//! a link puts in their place the MS2 of that file at that precursor inside the peak or the RT window. A decision that finds nothing is kept with `applied: false`
//! and the reason, so the report shows it.

use super::decide::Decision;
use super::{ce_key, File, Link, Row};

/// A decision with its outcome.
pub(crate) struct Applied {
    pub d: Decision,
    pub applied: bool,
    pub why: &'static str,
}

fn same_ce(want: Option<f64>, got: Option<f64>) -> bool {
    want.is_none() || ce_key(want) == ce_key(got)
}

/// The scans of `f` at the precursor and CE of `d`, inside the window around the RT of the decision or, when it gives none, those the row reaches.
fn scans_for(f: &File, d: &Decision, row: &Row, rt_window: f64) -> Vec<usize> {
    let w = f.window(d.precursor);
    let near = |rt: f64| match d.rt {
        Some(centre) => (rt - centre).abs() <= rt_window,
        None => row.reaches(rt, rt_window),
    };
    (0..f.scans.len())
        .filter(|&i| {
            let s = &f.scans[i];
            (s.prec - d.precursor).abs() <= w && near(s.rt) && same_ce(d.ce, s.ce)
        })
        .collect()
}

/// Groups `scans` of file `fi` by CE into user links of `row`.
fn user_links(f: &File, fi: usize, row: usize, scans: Vec<usize>) -> Vec<Link> {
    let mut out: Vec<Link> = Vec::new();
    for i in scans {
        let ce = f.scans[i].ce;
        match out.iter_mut().find(|l| ce_key(l.ce) == ce_key(ce)) {
            Some(l) => l.scans.push(i),
            None => out.push(Link {
                row,
                file: fi,
                ce,
                scans: vec![i],
                user: true,
            }),
        }
    }
    out
}

fn one(
    rows: &[Row],
    files: &[File],
    links: &mut Vec<Link>,
    d: &Decision,
    rt_window: f64,
) -> (bool, &'static str) {
    let Some(row) = rows.iter().position(|r| i64::from(r.id) == d.row) else {
        return (false, "no such row in the table");
    };
    let Some(fi) = files.iter().position(|f| f.name == d.file) else {
        return (false, "no such file among the inputs");
    };
    let f = &files[fi];
    let hit = |l: &Link| {
        l.row == row
            && l.file == fi
            && same_ce(d.ce, l.ce)
            && (super::apex(f, l).prec - d.precursor).abs() <= f.window(d.precursor)
    };
    if d.op == "unlink" {
        let before = links.len();
        links.retain(|l| !hit(l));
        return if links.len() < before {
            (true, "unlinked")
        } else {
            (false, "no such link")
        };
    }
    let scans = scans_for(f, d, &f.row(rows, row), rt_window);
    if scans.is_empty() {
        return (
            false,
            "no MS2 scan of the file at this precursor and CE inside the RT window",
        );
    }
    // the scans now belong to this row only: any other link holding them loses them
    for l in links.iter_mut() {
        if l.file == fi {
            l.scans.retain(|i| !scans.contains(i));
        }
    }
    links.retain(|l| !l.scans.is_empty());
    links.extend(user_links(f, fi, row, scans));
    (true, "linked")
}

/// Every decision in order; `links` changes in place.
pub(crate) fn apply(
    rows: &[Row],
    files: &[File],
    links: &mut Vec<Link>,
    asked: &[Decision],
    rt_window: f64,
) -> Vec<Applied> {
    asked
        .iter()
        .map(|d| {
            let (applied, why) = one(rows, files, links, d, rt_window);
            Applied {
                d: d.clone(),
                applied,
                why,
            }
        })
        .collect()
}
