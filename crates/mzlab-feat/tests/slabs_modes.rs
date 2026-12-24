//! A stored series aligned in slabs of m/z gives the table of the alignment in memory with the options that move the m/z or the RT the grouping reads
//! (`mz_offset`, `rt_warp`), on the unit axis and per family. The files are invented ions close enough in m/z that most cuts fall next to a group.

use mzlab_core::budget::MemBudget;
use mzlab_core::error::Result;
use mzlab_core::idxread::Index;
use mzlab_core::mzcal::Spec;
use mzlab_feat::recipe::{Mode, Recipe};
use mzlab_feat::rtwarp::{Method, WarpParams};
use mzlab_feat::slabs::align_and_fill_stored;
use mzlab_feat::store::{write_file, write_table_to, Origin};
use mzlab_feat::table::FileFeatures;

const FILES: usize = 6;
const IONS: usize = 500;

/// Deterministic noise in [0, 1).
fn unit(state: &mut u64) -> f64 {
    *state = state
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    (*state >> 33) as f64 / (1u64 << 31) as f64
}

/// File `k`: one feature an ion, `step` Da apart, moved by up to `jitter` Da and by `late` minutes a file; every fifth ion has its isotopologue.
fn file(k: usize, step: f64, jitter: f64, late: f64) -> FileFeatures {
    let mut s = 31 + k as u64;
    // (m/z, RT, ion, isotopologue)
    let mut rows = Vec::new();
    for c in 0..IONS {
        if unit(&mut s) < 0.1 {
            continue;
        }
        let mz = 120.0 + c as f64 * step + (unit(&mut s) - 0.5) * jitter;
        let rt = 2.0 + (c % 40) as f64 * 0.45 + late * k as f64 + unit(&mut s) * 0.03;
        rows.push((mz, rt, c, false));
        if c % 5 == 0 {
            rows.push((mz + 1.00335, rt, c, true));
        }
    }
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut f = FileFeatures {
        dt: 1.5,
        ..Default::default()
    };
    for &(mz, rt, c, iso) in &rows {
        let root = rows.iter().position(|r| r.2 == c && !r.3).unwrap() as u32;
        f.mz.push(mz);
        f.rt.push(rt as f32);
        f.left.push(rt as f32 - 0.05);
        f.right.push(rt as f32 + 0.05);
        f.apex.push(c as u32);
        f.scan_lo.push(0);
        f.scan_hi.push(1);
        f.area.push(1e6 * (1.0 + unit(&mut s)));
        f.height.push(1e6);
        f.npts.push(9);
        f.flags.push(16);
        f.iso_group.push(0);
        f.charge.push(1);
        for v in [
            &mut f.shape,
            &mut f.snr,
            &mut f.fwhm,
            &mut f.asym,
            &mut f.purity,
        ] {
            v.push(0.5);
        }
        f.gaps.push(0);
        f.qreason.push(0);
        f.ms2_n.push(0);
        f.area_win.push(1.0);
        f.family_id.push(if iso { root + 1 } else { 0 });
        f.role.push(if iso { 2 } else { 1 });
        f.alt.push(0);
    }
    f
}

/// The table of `files` aligned under `mb` MB; `None` when the budget is refused.
fn aligned(files: &[Vec<u8>], mb: f64, r: &Recipe) -> Option<Vec<u8>> {
    let open = |_: usize| -> Result<Index<Vec<u8>>> { unreachable!("nothing reads the scans") };
    let t = match align_and_fill_stored(&mut files.to_vec(), &MemBudget::mb(mb), r, open) {
        Ok((t, _)) => t,
        Err(e) if e.key == "error.memoryBudget" => return None,
        Err(e) => panic!("{mb} MB: {e:?}"),
    };
    let mut out = Vec::new();
    write_table_to(&mut out, &t, r, &Origin::default(), &mut (&[][..])).unwrap();
    Some(out)
}

/// The table of `r` in memory equals the one in slabs under several small budgets.
fn same_in_slabs(tag: &str, r: &Recipe, (step, jitter, late): (f64, f64, f64)) {
    let files: Vec<Vec<u8>> = (0..FILES)
        .map(|k| {
            write_file(
                &file(k, step, jitter, late),
                &Recipe::default(),
                &Origin::default(),
            )
        })
        .collect();
    let whole = aligned(&files, 1024.0, r).unwrap();
    let rows = |b: &[u8]| mzlab_feat::store::read_table(b).unwrap().0.len();
    let mut ran = 0;
    // from the smallest budget the series completes in: the more cuts the better
    for step in 0..30 {
        let mb = 0.12 + 0.01 * f64::from(step);
        let Some(got) = aligned(&files, mb, r) else {
            continue;
        };
        ran += 1;
        assert!(
            got == whole,
            "{tag}, {mb} MB: {} rows, {} in memory",
            rows(&got),
            rows(&whole)
        );
        if ran == 4 {
            return;
        }
    }
    panic!("{tag}: {ran} budgets completed in slabs");
}

fn recipe(mode: Mode) -> Recipe {
    let mut r = Recipe {
        mode,
        weak_files: 0,
        fill_gaps: false,
        ..Recipe::default()
    };
    r.rt.min_height = 1e4;
    r.align.rt.min_height = 1e4;
    r
}

const HR: (f64, f64, f64) = (0.37, 0.0004, 0.0);

#[test]
fn an_offset_of_mz_moves_no_feature_across_a_cut() {
    for mode in [Mode::Ion, Mode::Family] {
        for da in [0.1, -0.1, 0.37, -0.213, 0.0137] {
            let mut r = recipe(mode);
            r.screen.mz_offset = Spec::Fixed(da);
            same_in_slabs(&format!("{mode:?} offset {da}"), &r, HR);
        }
    }
}

#[test]
fn the_rt_correction_is_the_same_per_family() {
    for method in [Method::Loess, Method::Piecewise, Method::Ransac] {
        for mode in [Mode::Ion, Mode::Family] {
            let mut r = recipe(mode);
            r.align.warp = WarpParams {
                method,
                coarse_gap: 0.4,
                ..Default::default()
            };
            same_in_slabs(&format!("{mode:?} {method:?}"), &r, (0.37, 0.0004, 0.05));
        }
    }
}

#[test]
fn the_unit_axis_and_the_snr_of_the_cells_are_the_same() {
    for mode in [Mode::Ion, Mode::Family] {
        let mut r = recipe(mode);
        r.align.ion.cell_snr = true;
        same_in_slabs(&format!("{mode:?} snr"), &r, HR);
        r.align.ion.ppm = -0.35;
        r.align.ion.max_ppm_span = -0.5;
        r.align.ion.split_gap = Some(0.05);
        same_in_slabs(&format!("{mode:?} unit"), &r, (1.0, 0.3, 0.0));
    }
}
