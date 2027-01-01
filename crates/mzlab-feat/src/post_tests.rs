use super::*;

fn row(grid: u8, lo: u32, hi: u32, apex: u32) -> Row {
    let rt = |s: u32| s as f64 * 0.02;
    Row {
        mz: 400.0,
        rt: rt(apex),
        n: hi - lo + 1,
        height: 1e6,
        area: 1.0,
        apex,
        lo,
        hi,
        left: rt(lo),
        right: rt(hi),
        long: false,
        broad: false,
        grid,
    }
}

// Same ion on both grids, apexes 0.4 min apart and edges that do not contain each other: the old test keeps both.
fn pair() -> Vec<Row> {
    vec![row(0, 100, 160, 110), row(1, 130, 190, 150)]
}

#[test]
fn overlapping_scans_merge_only_when_asked() {
    let kept = |overlap| {
        let keep = merge_grids(&pair(), MassAxis::Ppm, overlap, 1.0).unwrap();
        keep.iter().filter(|k| **k).count()
    };
    assert_eq!(kept(0.0), 2);
    // 31 of the 61 scans of the shorter trace are shared
    assert_eq!(kept(0.5), 1);
    assert_eq!(kept(0.9), 2);
}

#[test]
fn the_slope_of_a_strong_peak_is_no_row() {
    let big = Row {
        height: 5e7,
        ..row(0, 100, 160, 120)
    };
    let kept = |ppm: f64, r: Row| {
        let r = Row {
            mz: 400.0 * (1.0 + ppm * 1e-6),
            ..r
        };
        let mut keep = vec![true; 2];
        drop_slopes(&[big, r], 1.0, &mut keep).unwrap();
        assert!(keep[0], "the strong row stays");
        keep[1]
    };
    // falling after the apex, inside the peak and just after it, and rising before it
    assert!(!kept(-6.0, row(0, 135, 165, 135)));
    assert!(!kept(6.0, row(0, 161, 180, 161)));
    assert!(!kept(-6.0, row(0, 90, 105, 105)));
    // a top of its own, a slope that faces the other way, another ion, a peak apart
    assert!(kept(-6.0, row(0, 130, 165, 140)));
    assert!(kept(-6.0, row(0, 135, 155, 155)));
    assert!(kept(-14.0, row(0, 135, 165, 135)));
    assert!(kept(-6.0, row(0, 170, 190, 170)));
    // not far below the strong row: two isomers with a valley between them
    let close = Row {
        height: 8e6,
        ..row(0, 135, 165, 135)
    };
    assert!(kept(-6.0, close));
}

/// An index of 60 MS1 scans with a filter naming `analyzer`: a tall ion at `tall` m/z and a weak co-eluter at `tall + d`, 1/200 of its height, both
/// Gaussian over the scans with the same apex. Invented values.
fn pair_index(analyzer: &str, tall: f64, d: f64) -> mzlab_core::idxread::Index<Vec<u8>> {
    use mzlab_core::mzml::Spectrum;
    use mzlab_core::mzmlwrite::{Header, MzmlWriter};
    let mut w = MzmlWriter::new(Vec::new(), &Header::default()).unwrap();
    let n = 60;
    w.open_spectra(n).unwrap();
    for s in 0..n {
        let g = (-((s as f64 - 30.0) / 6.0).powi(2) / 2.0).exp();
        let mut mz = vec![tall, tall + d, 150.0, 650.0];
        let mut it = vec![(2e8 * g) as f32, (1e6 * g) as f32, 10.0, 10.0];
        let mut o: Vec<usize> = (0..mz.len()).collect();
        o.sort_by(|&a, &b| mz[a].total_cmp(&mz[b]));
        mz = o.iter().map(|&i| mz[i]).collect();
        it = o.iter().map(|&i| it[i]).collect();
        w.spectrum(&Spectrum {
            index: s,
            id: format!("scan={}", s + 1),
            level: 1,
            rt: s as f64 * 0.01,
            polarity: 1,
            filter: format!("{analyzer} + c ESI Full ms [100.0000-1000.0000]"),
            mz,
            intensity: it,
            ..Default::default()
        })
        .unwrap();
    }
    w.close_spectra().unwrap();
    let b = w.finish().unwrap();
    let mut src = b.clone();
    let p = mzlab_core::upload::prepare(&mut src, b.len() as u64, "r.mzML").unwrap();
    let idx = mzlab_core::mzidx::build_mzml_to_vec(&p.table, &b, 64 << 20)
        .unwrap()
        .0;
    let len = idx.len() as u64;
    mzlab_core::idxread::Index::open(idx, len).unwrap()
}

/// (rows found near `weak`, whether that row is marked as a side lobe).
fn weak_row(analyzer: &str, tall: f64, d: f64) -> (usize, bool) {
    let mut ix = pair_index(analyzer, tall, d);
    let f = crate::trace::detect(&mut ix, &crate::trace::Params::default()).unwrap();
    let weak = tall + d;
    let near: Vec<usize> = (0..f.len())
        .filter(|&i| (f.mz[i] - weak).abs() < weak * 3e-6)
        .collect();
    let lobe = near.iter().any(|&i| f.flags[i] & FLAG_FT_LOBE != 0);
    (near.len(), lobe)
}

#[test]
fn a_real_lobe_pattern_on_an_orbitrap_file_is_still_marked() {
    // 100 ppm above the tall ion, same apex, 200 times weaker
    assert_eq!(weak_row("FTMS", 200.0, 0.02), (1, true));
}

#[test]
fn a_time_of_flight_file_keeps_the_weak_co_eluter() {
    assert_eq!(weak_row("TOFMS", 200.0, 0.02), (1, false));
}

#[test]
fn a_resolved_fine_structure_row_on_an_orbitrap_file_is_not_a_lobe() {
    // 15N against 13C: 6.32 mDa below the tall row, 31.6 ppm at m/z 200
    assert_eq!(weak_row("FTMS", 200.0, -0.006_320), (1, false));
    // 34S against 13C2, 54.6 ppm
    assert_eq!(weak_row("FTMS", 200.0, -0.010_914), (1, false));
    // a lobe 4 mDa off any fine-structure step is still marked
    assert_eq!(weak_row("FTMS", 200.0, -0.015_000), (1, true));
}

fn at(mz: f64, height: f64) -> Row {
    Row {
        mz,
        height,
        ..row(0, 100, 160, 110)
    }
}

#[test]
fn a_real_side_lobe_is_marked_but_a_fine_structure_step_is_not() {
    let tall = at(400.0, 1e8);
    // 50 ppm away: a lobe
    let lobe = at(400.0 * (1.0 + 50e-6), 1e5);
    let on = fourier_artefacts(&[tall, lobe]).unwrap();
    assert_eq!(on, vec![false, true]);
    // 200 ppm window at m/z 300: 20 ppm = 6 mDa, the 15N-13C step 6.326 mDa falls inside it
    let tall = at(300.0, 1e8);
    let n15 = at(300.0 + 0.006326, 1e5);
    assert!(((n15.mz - tall.mz) / tall.mz * 1e6) > 20.0);
    assert_eq!(fourier_artefacts(&[tall, n15]).unwrap(), vec![false, false]);
}

#[test]
fn fine_structure_steps_of_the_isotopes_are_recognised_by_charge() {
    assert!(fine_structure(0.006326, 300.0));
    assert!(fine_structure(-0.003968, 300.0));
    assert!(fine_structure(0.010914 / 2.0, 300.0));
    assert!(!fine_structure(0.0125, 300.0));
}

#[test]
fn a_tail_with_more_points_does_not_replace_the_top() {
    // one grid has the top with fewer points, the other starts after it and is longer (invented)
    let top = Row {
        height: 8e4,
        ..row(0, 100, 108, 103)
    };
    let tail = Row {
        height: 6e3,
        ..row(1, 105, 116, 105)
    };
    let kept = |tail: Row| merge_grids(&[top, tail], MassAxis::Ppm, 0.0, 1.0).unwrap();
    assert_eq!(kept(tail), [true, false]);
    // a longer row with a top of its own is the one that stays, as before
    assert_eq!(
        kept(Row {
            apex: 110,
            rt: top.rt,
            ..tail
        }),
        [false, true]
    );
}

#[test]
fn a_copy_far_away_in_mz_order_comes_out_once() {
    // ten other ions of about the same mass stand between the two cuts of one peak (invented)
    let cut = |grid, lo, hi, apex, mz| Row {
        mz,
        ..row(grid, lo, hi, apex)
    };
    let mut rows = vec![cut(0, 100, 109, 100, 400.0)];
    for i in 0..10u32 {
        let at = 300 + 20 * i;
        rows.push(cut(0, at, at + 9, at + 4, 400.0 + 1e-5 * (i + 1) as f64));
    }
    rows.push(cut(1, 101, 109, 108, 400.001));
    let n = rows.len();
    let mut keep = vec![true; n];
    drop_copies(&mut rows, 1.0, &mut keep).unwrap();
    assert_eq!(keep.iter().filter(|k| **k).count(), n - 1);
    assert!(keep[0] && !keep[n - 1]);
}

#[test]
fn the_row_that_stays_keeps_the_higher_top_of_its_copy() {
    // the longer cut holds the shorter, taller one with the same top scan: one row, with that height (invented)
    let mut rows = [
        Row {
            area: 20.0,
            ..row(0, 100, 140, 110)
        },
        Row {
            height: 2e6,
            area: 10.0,
            ..row(1, 106, 124, 110)
        },
    ];
    let mut keep = vec![true; 2];
    drop_copies(&mut rows, 1.0, &mut keep).unwrap();
    assert_eq!(keep, [true, false]);
    assert_eq!(rows[0].height, 2e6);
}

#[test]
fn only_a_row_whose_points_are_held_by_another_is_a_copy() {
    let kept = |a: Row, b: Row| {
        let mut keep = vec![true; 2];
        drop_copies(&mut [a, b], 1.0, &mut keep).unwrap();
        keep
    };
    let tall = Row {
        height: 2e6,
        area: 100.0,
        ..row(0, 100, 140, 110)
    };
    let like = |r: Row| Row { area: 90.0, ..r };
    // the same scans and area with the tops 0.6 min apart: one peak, the taller row stays
    assert_eq!(kept(tall, like(row(1, 102, 140, 140))), [true, false]);
    assert_eq!(kept(like(row(1, 102, 140, 140)), tall), [false, true]);
    // a short cut around the same top
    assert_eq!(kept(tall, row(1, 104, 116, 111)), [true, false]);
    // a second compound: a top of its own inside a long row, or beside it with the edges shared
    assert_eq!(kept(tall, like(row(1, 128, 140, 134))), [true, true]);
    assert_eq!(kept(tall, like(row(1, 130, 170, 150))), [true, true]);
    // a long row is not dropped for the short taller one it contains
    let short = Row {
        height: 2e6,
        ..row(1, 104, 116, 110)
    };
    let long = Row {
        area: 100.0,
        ..row(0, 100, 200, 110)
    };
    assert_eq!(kept(long, short), [true, false]);
    // a background row does not take the place of a peak
    let background = Row {
        long: true,
        area: 100.0,
        ..row(0, 100, 200, 110)
    };
    assert_eq!(kept(background, short), [true, true]);
    // rows of one grid are never compared: each grid saw them apart
    assert_eq!(kept(tall, like(row(0, 102, 140, 140))), [true, true]);
}
