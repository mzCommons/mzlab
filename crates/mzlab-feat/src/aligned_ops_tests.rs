//! Old (rebuilding / linear) versions of `append_unheld`, `retain_rows` and `sort_rows` against the new ones on random tables, and the scale counters.

use super::*;
use crate::aligned::RowMeta;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0 >> 33
    }
    fn f(&mut self) -> f64 {
        self.next() as f64 / (1u64 << 31) as f64
    }
}

/// Random table: few distinct m/z (duplicates), some NaN RT, optional members, q3 and summaries.
fn table(g: &mut Rng, rows: usize, nf: usize, members: bool, q3: bool, meta: bool) -> Aligned {
    let mut t = Aligned::with_capacity(nf, rows);
    if members {
        t.member_start.push(0);
    }
    for r in 0..rows {
        t.mz.push(
            100.0
                + (g.next() % 40) as f64 * 0.001
                + if g.next().is_multiple_of(9) {
                    f64::NAN
                } else {
                    0.0
                },
        );
        t.rt.push(if g.next().is_multiple_of(7) {
            f64::NAN
        } else {
            g.f() * 3.0
        });
        if q3 {
            t.q3.push((g.next() % 3) as f64);
        }
        for _ in 0..nf {
            t.area.push(g.f());
            t.height.push(g.f() as f32);
            t.apex_rt.push(g.f() as f32);
            t.width.push(g.f() as f32);
            t.state.push((g.next() % 5) as u8);
        }
        if meta {
            t.meta.push(&RowQ {
                rt_lo: r as f32,
                ms2_file: r as u32,
                ..RowQ::NONE
            });
        }
        if members {
            for _ in 0..g.next() % 3 {
                t.member_mz.push(100.0 + (g.next() % 40) as f64 * 0.001);
                t.member_rt.push(g.f() as f32);
                t.member_role.push((g.next() % 3) as u8);
            }
            t.member_start.push(t.member_mz.len() as u32);
        }
    }
    t
}

/// Byte equality (NaN-safe) of every column the table writes, plus Q3 and the lengths of the dropped marks.
fn same(a: &Aligned, b: &Aligned, case: usize) {
    assert_eq!(a.to_bytes(), b.to_bytes(), "case {case}");
    assert_eq!(a.q3, b.q3, "case {case}");
    assert_eq!(
        (a.n_files, a.ident.len(), a.iso.group.len()),
        (b.n_files, 0, 0),
        "case {case}"
    );
}

fn old_cells(out: &mut Aligned, src: &Aligned, r: usize) {
    out.push_cells(src, r);
}

fn old_rebuild(t: &Aligned, rows: &[u32]) -> Aligned {
    let mut out = Aligned {
        n_files: t.n_files,
        ..Aligned::default()
    };
    let had = !t.member_start.is_empty();
    if had {
        out.member_start.push(0);
    }
    for &r in rows {
        let r = r as usize;
        out.mz.push(t.mz[r]);
        out.rt.push(t.rt[r]);
        old_cells(&mut out, t, r);
        if !t.meta.is_empty() {
            out.meta.push(&t.meta.get(r));
        }
        for m in t.members(r) {
            out.member_mz.push(t.member_mz[m]);
            out.member_rt.push(t.member_rt[m]);
            out.member_role.push(t.member_role[m]);
        }
        if had {
            out.member_start.push(out.member_mz.len() as u32);
        }
    }
    out
}

fn old_holds(t: &Aligned, mz: f64, rt: f64, ppm: f64, tol: f64) -> bool {
    t.rows_near(mz, ppm)
        .iter()
        .any(|&i| (t.rt[i] - rt).abs() <= tol)
}

fn old_append_unheld(t: &mut Aligned, other: &Aligned, ppm: f64, rt_tol: f64) -> usize {
    let new: Vec<usize> = (0..other.len())
        .filter(|&r| !old_holds(t, other.mz[r], other.rt[r], ppm, rt_tol))
        .collect();
    for &r in &new {
        t.mz.push(other.mz[r]);
        t.rt.push(other.rt[r]);
        t.push_cells(other, r);
        if !t.meta.is_empty() {
            t.meta.push(&if other.meta.len() == other.len() {
                other.meta.get(r)
            } else {
                RowQ::NONE
            });
        }
        if !t.member_start.is_empty() {
            t.member_mz.push(other.mz[r]);
            t.member_rt.push(other.rt[r] as f32);
            t.member_role.push(ROLE_M);
            t.member_start.push(t.member_mz.len() as u32);
        }
    }
    new.len()
}

fn old_sort(t: &Aligned) -> Aligned {
    let mut order: Vec<u32> = (0..t.len() as u32).collect();
    order.sort_by(|&a, &b| {
        let (a, b) = (a as usize, b as usize);
        let q3 = |i: usize| t.q3.get(i).copied().unwrap_or(0.0);
        t.mz[a]
            .total_cmp(&t.mz[b])
            .then(q3(a).total_cmp(&q3(b)))
            .then(t.rt[a].total_cmp(&t.rt[b]))
    });
    old_rebuild(t, &order)
}

#[test]
fn sort_rows_matches_the_rebuilt_table() {
    let mut g = Rng(7);
    for case in 0..300 {
        let (rows, nf) = ([0, 1, 2, 5, 60][case % 5], 1 + case % 4);
        let t = table(
            &mut g,
            rows,
            nf,
            case.is_multiple_of(2),
            case % 3 == 0,
            case % 4 < 2,
        );
        let want = if t.is_id_ordered() {
            t.clone()
        } else {
            old_sort(&t)
        };
        let mut got = t.clone();
        got.sort_rows();
        same(&got, &want, case);
    }
}

#[test]
fn retain_rows_matches_the_rebuilt_table() {
    let mut g = Rng(11);
    for case in 0..300 {
        let (rows, nf) = ([0, 1, 3, 50][case % 4], 1 + case % 3);
        let t = table(
            &mut g,
            rows,
            nf,
            case.is_multiple_of(2),
            case % 3 == 0,
            case % 4 < 2,
        );
        let keep: Vec<u32> = (0..rows as u32)
            .filter(|_| !g.next().is_multiple_of(3))
            .collect();
        let want = old_rebuild(&t, &keep);
        let mut got = t.clone();
        got.retain_rows(|_, r| keep.contains(&(r as u32)));
        same(&got, &want, case);
    }
}

#[test]
fn append_unheld_matches_the_linear_scan() {
    let mut g = Rng(3);
    for case in 0..300 {
        let nf = 1 + case % 3;
        let base = table(
            &mut g,
            [0, 1, 40][case % 3],
            nf,
            case.is_multiple_of(2),
            false,
            case % 4 < 2,
        );
        let other = table(&mut g, [0, 1, 60][(case / 3) % 3], nf, false, false, false);
        for ppm in [5.0, 300.0, -0.002] {
            let (mut a, mut b) = (base.clone(), base.clone());
            let (na, nb) = (
                a.append_unheld(&other, ppm, 0.3),
                old_append_unheld(&mut b, &other, ppm, 0.3),
            );
            assert_eq!(na, nb, "case {case} ppm {ppm}");
            same(&a, &b, case);
        }
    }
}

#[test]
fn an_ion_held_only_by_an_ion_appended_in_the_call_is_still_appended() {
    let mut t = Aligned::with_capacity(1, 1);
    let mut other = Aligned::with_capacity(1, 2);
    for r in 0..2 {
        other.mz.push(200.0 + r as f64 * 1e-5);
        other.rt.push(1.0);
        other.area.push(1.0);
        other.height.push(1.0);
        other.apex_rt.push(1.0);
        other.width.push(1.0);
        other.state.push(0);
    }
    t.mz.push(500.0);
    t.rt.push(1.0);
    t.push_cells(&other, 0);
    assert_eq!(t.append_unheld(&other, 5.0, 0.1), 2);
}

#[test]
fn the_window_holds_a_few_entries_not_all_rows() {
    let mut t = Aligned::with_capacity(1, 2000);
    for r in 0..2000 {
        t.mz.push(100.0 + r as f64 * 0.01);
        t.rt.push(1.0);
        t.push_cells(
            &Aligned {
                n_files: 1,
                area: vec![1.0],
                height: vec![1.0],
                apex_rt: vec![1.0],
                width: vec![1.0],
                state: vec![0],
                ..Aligned::default()
            },
            0,
        );
    }
    let index = MzIndex::new(&t);
    let tol = half(500.0, 5.0);
    assert!(index.window(500.0, tol).len() <= 1);
    assert!(index.holds(&t, 500.0, 1.0, 5.0, 0.1) == t.holds(500.0, 1.0, 5.0, 0.1));
}

#[test]
fn permute_moves_one_column_at_a_time() {
    let mut t = Aligned::with_capacity(2, 4);
    for r in [3.0, 1.0, 2.0, 0.0] {
        t.mz.push(r);
        t.rt.push(0.0);
        t.area.extend([r, r]);
        t.height.extend([0.0; 2]);
        t.apex_rt.extend([0.0; 2]);
        t.width.extend([0.0; 2]);
        t.state.extend([0; 2]);
    }
    t.sort_rows();
    assert_eq!(t.mz, [0.0, 1.0, 2.0, 3.0]);
    assert_eq!(t.area, [0.0, 0.0, 1.0, 1.0, 2.0, 2.0, 3.0, 3.0]);
    let _ = RowMeta::default();
}

/// `cargo test -p mzlab-feat --release -- --ignored --nocapture measure`: time and peak RSS at the sizes of the audit.
#[test]
#[ignore]
fn measure() {
    let hwm = || {
        let s = std::fs::read_to_string("/proc/self/status").unwrap();
        let l = s.lines().find(|l| l.starts_with("VmHWM")).unwrap();
        l.split_whitespace().nth(1).unwrap().parse::<f64>().unwrap() / 1024.0
    };
    let mut g = Rng(1);
    let mk = |g: &mut Rng, rows: usize, nf: usize| {
        let mut t = Aligned::with_capacity(nf, rows);
        for _ in 0..rows {
            t.mz.push(100.0 + g.f() * 900.0);
            t.rt.push(g.f() * 20.0);
            for _ in 0..nf {
                t.area.push(1.0);
                t.height.push(1.0);
                t.apex_rt.push(1.0);
                t.width.push(1.0);
                t.state.push(0);
            }
        }
        t
    };
    let mut a = mk(&mut g, 100_000, 50);
    let other = mk(&mut g, 100_000, 50);
    let now = std::time::Instant::now();
    let n = a.append_unheld(&other, 5.0, 0.1);
    println!(
        "append_unheld 100k+100k x50: {n} added, {:?}",
        now.elapsed()
    );
    let mut t = mk(&mut g, 100_000, 200);
    let (table_mb, before) = (t.heap_bytes() as f64 / 1048576.0, hwm());
    let now = std::time::Instant::now();
    t.sort_rows();
    println!(
        "sort_rows 100k x200: {:?}, table {table_mb:.0} MB, hwm {before:.0} -> {:.0} MB",
        now.elapsed(),
        hwm()
    );
}

/// Every state of a cell has its own answer, and only a finite area above zero counts as measured.
#[test]
fn a_cell_says_what_its_number_stands_for() {
    use crate::aligned::{Cell, CELL_ABSENT, CELL_DETECTED, CELL_FILLED, CELL_NA, CELL_TARGETED};
    let states = [
        (7.0, CELL_DETECTED, Cell::Detected(7.0)),
        (7.0, CELL_TARGETED, Cell::Targeted(7.0)),
        (7.0, CELL_FILLED, Cell::Filled(7.0)),
        (0.0, CELL_DETECTED, Cell::NoArea),
        (f64::NAN, CELL_FILLED, Cell::NoArea),
        (0.0, CELL_ABSENT, Cell::Absent),
        (f64::NAN, CELL_NA, Cell::NotMeasured),
    ];
    let t = Aligned {
        n_files: states.len(),
        mz: vec![300.0],
        rt: vec![5.0],
        area: states.iter().map(|s| s.0).collect(),
        state: states.iter().map(|s| s.1).collect(),
        ..Aligned::default()
    };
    for (k, s) in states.iter().enumerate() {
        assert_eq!(t.look(0, k), s.2);
        assert_eq!(t.measured(0, k), (k < 3).then_some(7.0));
        let point = [7.0, 7.0, 7.0, f64::NAN, f64::NAN, 0.0, f64::NAN][k];
        assert_eq!(t.point(0, k).to_bits(), point.to_bits());
    }
    assert_eq!((t.largest(0, 0..7), t.largest(0, 3..7)), (7.0, 0.0));
}
