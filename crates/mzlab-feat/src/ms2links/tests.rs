//! The links of the scans found through the rows in m/z order are those of a pass over every row and every link.

use super::*;

/// xorshift: numbers in `0..n`, the same at every run.
fn below(s: &mut u64, n: u64) -> f64 {
    *s ^= *s << 13;
    *s ^= *s >> 7;
    *s ^= *s << 17;
    (*s % n) as f64
}

fn plain(rows: &[Row], files: &[File], rt_window: f64) -> Vec<(usize, usize, Vec<usize>)> {
    let mut links: Vec<(usize, usize, Option<i64>, Vec<usize>)> = Vec::new();
    for (fi, f) in files.iter().enumerate() {
        for (si, s) in f.scans.iter().enumerate() {
            let w = f.window(s.prec);
            let near: Vec<Near> = (0..rows.len())
                .filter(|&k| (s.prec - rows[k].mz).abs() <= w)
                .map(|k| (k, f.row(rows, k)))
                .filter(|(_, r)| r.reaches(s.rt, rt_window))
                .map(|(row, r)| Near {
                    row,
                    mz: r.mz,
                    holds: r.holds(s.rt),
                    d_rt: (s.rt - r.rt).abs(),
                })
                .collect();
            let Some(row) = row_of_scan(s.prec, w, &near) else {
                continue;
            };
            let key = (row, fi, ce_key(s.ce));
            match links.iter_mut().find(|l| (l.0, l.1, l.2) == key) {
                Some(l) => l.3.push(si),
                None => links.push((row, fi, key.2, vec![si])),
            }
        }
    }
    links.into_iter().map(|l| (l.0, l.1, l.3)).collect()
}

#[test]
fn the_links_are_those_of_a_pass_over_every_row() {
    let mut s = 0x9E37_79B9_7F4A_7C15u64;
    // m/z on a coarse grid: equal values, values on the edge of a window and rows with no m/z
    let rows: Vec<Row> = (0..400)
        .map(|k| {
            let rt = below(&mut s, 100) / 10.0;
            Row {
                id: k,
                mz: match k % 50 {
                    7 => f64::NAN,
                    9 => -f64::NAN,
                    _ => 200.0 + below(&mut s, 160) / 8.0,
                },
                rt,
                edges: (rt - 0.1, rt + 0.1),
            }
        })
        .collect();
    let files: Vec<File> = [(0.5, "Da unit"), (0.125, "Da"), (6.0, "ppm")]
        .into_iter()
        .map(|tol| File {
            name: String::new(),
            sha256: String::new(),
            dda: true,
            tol,
            scans: (0..600)
                .map(|i| Ms2 {
                    number: i,
                    rt: below(&mut s, 200) / 20.0,
                    prec: 199.0 + below(&mut s, 176) / 8.0,
                    ce: [None, Some(20.0), Some(35.0)][i as usize % 3],
                    polarity: 1,
                    charge: 0,
                    tic: 1.0,
                })
                .collect(),
            source: String::new(),
            moved: (0..400).map(|_| below(&mut s, 5) / 50.0).collect(),
        })
        .collect();
    let got: Vec<_> = auto_links(&rows, &files, 0.2, Some(1))
        .into_iter()
        .map(|l| (l.row, l.file, l.scans))
        .collect();
    assert!(got.len() > 300, "{}", got.len());
    assert_eq!(got, plain(&rows, &files, 0.2));
}
