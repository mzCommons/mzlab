//! The index of a reader built with its scans decoded on other threads (`mzidx_par`, INDEX-RANGES-PARALLEL) when scans are damaged: a scan whose data
//! do not decode, and a scan given with no points and counted in `losses` (a damaged Thermo packet), are left out and counted as the serial build does,
//! by the reader the caller holds. The cases of every shape of row are in `mzidx_rows_direct.rs`.
#![allow(clippy::indexing_slicing)]

mod fake_reader;
mod par_same;

use fake_reader::Finto;
use mzlab_core::mzidx_par::{self, Par};
use mzlab_core::readers::{Format, Reader};

const BUDGETS: [usize; 3] = [mzlab_core::mzidx::DEFAULT_BUDGET, 1 << 16, 1 << 12];

#[test]
fn a_scan_that_does_not_decode_is_left_out_as_in_the_serial_build() {
    let mut l = Finto::vario(300, 30, 21);
    l.broken = vec![0, 17, 18, 150, 299];
    par_same::same("broken", &l, "broken.mzML", &BUDGETS);
}

#[test]
fn a_damaged_packet_is_counted_by_the_reader_of_the_caller() {
    let mut l = Finto::vario(300, 30, 22).with_extras_in_the_trailer();
    l.bad = vec![1, 40, 41, 42, 200];
    par_same::same("bad", &l, "bad.mzML", &BUDGETS);
    // the count is there: the serial build sees the five
    let mut m = l.clone();
    let mut out = std::io::Cursor::new(Vec::new());
    mzlab_core::upload::index_reader(
        &mut m,
        0,
        &[],
        "bad.mzML",
        &mut out,
        BUDGETS[0],
        &mut |_| {},
    )
    .unwrap();
    assert_eq!(m.losses(0).unwrap().read, 295);
}

#[test]
fn every_scan_damaged_is_refused_as_in_the_serial_build() {
    let mut l = Finto::vario(40, 5, 23);
    l.broken = (0..40).collect();
    let open = || Ok(Box::new(l.clone()) as Box<dyn Reader>);
    let par = Par {
        open: &open,
        decoders: 3,
    };
    let mut m = l.clone();
    let mut out = std::io::Cursor::new(Vec::new());
    let e = mzlab_core::upload::index_reader_with(
        &mut m,
        0,
        &mut || Ok(vec![]),
        "x",
        &mut out,
        1 << 20,
        None,
        Some(&par),
        &mut |_| {},
    );
    assert_eq!(e.err().map(|e| e.key), Some("err.file.fake"));
}

#[test]
fn a_worker_whose_reader_does_not_open_leaves_its_scans_to_the_caller() {
    let l = Finto::vario(200, 20, 24);
    let serial = {
        let mut m = l.clone();
        let mut out = std::io::Cursor::new(Vec::new());
        mzlab_core::upload::index_reader(&mut m, 0, &[], "x", &mut out, 1 << 20, &mut |_| {})
            .unwrap();
        out.into_inner()
    };
    let calls = std::sync::atomic::AtomicUsize::new(0);
    let open = || {
        // the second reader asked for does not open
        match calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst) {
            1 => Err(mzlab_core::Error::new("err.file.fake")),
            _ => Ok(Box::new(l.clone()) as Box<dyn Reader>),
        }
    };
    let par = Par {
        open: &open,
        decoders: 3,
    };
    let mut m = l.clone();
    let mut out = std::io::Cursor::new(Vec::new());
    mzlab_core::upload::index_reader_with(
        &mut m,
        0,
        &mut || Ok(vec![]),
        "x",
        &mut out,
        1 << 20,
        None,
        Some(&par),
        &mut |_| {},
    )
    .unwrap();
    assert!(out.into_inner() == serial);
}

#[test]
fn only_the_thermo_raw_the_agilent_d_and_four_threads_or_more_take_the_threads() {
    assert!(mzidx_par::decodes_alone(Format::ThermoRaw));
    assert!(mzidx_par::decodes_alone(Format::AgilentD));
    for f in [
        Format::SciexWiff,
        Format::SciexDam,
        Format::Mzml,
    ] {
        assert!(!mzidx_par::decodes_alone(f), "{f:?}");
    }
    assert_eq!(
        [1, 2, 3, 4, 8].map(mzidx_par::decoders_for),
        [0, 0, 0, 2, 6]
    );
}

#[test]
fn a_cap_too_small_for_the_decoders_falls_back_to_the_serial_build_with_the_same_bytes() {
    // the admission of the apps (`fit_readers`) shrinks the decoder count with the memory left; whatever it gives, the index is the serial one
    let l = Finto::vario(300, 30, 23);
    let build = |decoders: usize, cap: usize| {
        let mut main = l.clone();
        let open = || Ok(Box::new(l.clone()) as Box<dyn Reader>);
        let mut par = Some(Par {
            open: &open,
            decoders,
        });
        let _slot = mzidx_par::fit_readers(&mut par, &mut main, 0, 0, cap, None).unwrap();
        let fitted = par.as_ref().map_or(0, |p| p.decoders);
        let mut out = std::io::Cursor::new(Vec::new());
        mzlab_core::upload::index_reader_with(
            &mut main,
            0,
            &mut || Ok(vec![]),
            "cap.mzML",
            &mut out,
            mzlab_core::mzidx::DEFAULT_BUDGET,
            None,
            par.as_ref(),
            &mut |_| {},
        )
        .unwrap();
        (fitted, out.into_inner())
    };
    let (_, serial) = build(0, usize::MAX);
    let (roomy, bytes) = build(6, usize::MAX);
    assert_eq!(roomy, 6);
    assert!(bytes == serial);
    let (none, bytes) = build(6, 1 << 20);
    assert_eq!(none, 0, "a cap below one reader's cost leaves no decoder");
    assert!(bytes == serial);
}
