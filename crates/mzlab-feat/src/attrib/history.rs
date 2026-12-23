//! The history of the rows (FLOW-LATER #6275, point 1). A decision is tied to a `row_uid`; when a new alignment gives the table other rows, the decision no
//! longer has its row. Here it is said where its founding peaks went: one row (`same_peaks`: the same peaks, another m/z), one row with more peaks
//! (`merged`), several rows (`split`), a part of them (`partial`), none (`lost`). The link is the shared peaks (file and apex time), never the closeness
//! of m/z and RT, and nothing moves: a split or a merge is asked for review, and the decision stays where it was made.

use std::collections::BTreeMap;

use mzlab_core::json::Out;

use super::decide::Decisions;
use super::keys;
use crate::aligned::Aligned;

/// The history of the decisions whose row is not in the table (`rows_uid`), as the JSON array of `history` and the `(row_uid, kind)` of those that ask for
/// a review.
pub(crate) fn links(
    t: &Aligned,
    file_uids: &[String],
    rows_uid: &[String],
    decisions: &Decisions,
) -> (String, Vec<(String, &'static str)>) {
    let orphans: Vec<_> = decisions
        .0
        .iter()
        .filter(|d| !rows_uid.contains(&d.row_uid))
        .collect();
    let mut o = Out::default();
    let mut review = Vec::new();
    o.raw("[");
    if orphans.is_empty() {
        o.raw("]");
        return (o.0, review);
    }
    // every founding peak of the table, and the rows that hold it
    let mut holders: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    let mut size: Vec<usize> = Vec::with_capacity(t.len());
    for r in 0..t.len() {
        let p = keys::founding_peaks(t, r, file_uids);
        size.push(p.len());
        for x in p {
            holders.entry(x).or_default().push(r);
        }
    }
    for (n, d) in orphans.iter().enumerate() {
        let mut shared: BTreeMap<usize, usize> = BTreeMap::new();
        for p in &d.peaks {
            for &r in holders.get(p).map_or(&[][..], |v| v.as_slice()) {
                *shared.entry(r).or_insert(0) += 1;
            }
        }
        let kind = match shared.iter().next() {
            _ if d.peaks.is_empty() => "unknown",
            None => "lost",
            Some((&r, &k)) if shared.len() == 1 => {
                if k < d.peaks.len() {
                    "partial"
                } else if size[r] == k {
                    "same_peaks"
                } else {
                    "merged"
                }
            }
            Some(_) => "split",
        };
        if matches!(kind, "merged" | "split") {
            review.push((d.row_uid.clone(), kind));
        }
        o.raw(if n > 0 { "," } else { "" })
            .raw("{\"row_uid\":")
            .str(&d.row_uid)
            .raw(",\"kind\":")
            .str(kind)
            .raw(",\"level\":")
            .str(&d.level)
            .raw(",\"peaks\":")
            .int(d.peaks.len() as i64)
            .raw(",\"rows\":[");
        for (i, (&r, &k)) in shared.iter().enumerate() {
            o.raw(if i > 0 { "," } else { "" })
                .raw("{\"id\":")
                .int(i64::from(t.id(r)))
                .raw(",\"row_uid\":")
                .str(&rows_uid[r])
                .raw(",\"shared\":")
                .int(k as i64)
                .raw(",\"peaks\":")
                .int(size[r] as i64)
                .raw("}");
        }
        o.raw("]}");
    }
    o.raw("]");
    (o.0, review)
}
