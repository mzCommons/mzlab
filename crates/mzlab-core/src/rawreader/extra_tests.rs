//! Tests of the precursors of a `.raw` scan in mzML (`precursors`): simultaneous, MSn chain with SPS, single step, built from hand-made
//! `PrecursorInfo` values rather than from the reader.
use super::*;
use opentfraw::{PrecursorInfo, ReactionInfo};

fn rx(mz: f64, energy: Option<f64>, width: Option<f64>, multiple: bool) -> ReactionInfo {
    ReactionInfo {
        precursor_mz: mz,
        isolation_width: width,
        activation: Some(Activation::HCD),
        energy,
        multiple,
        ..Default::default()
    }
}

#[test]
fn precursors_isolated_together_are_one_each_with_their_own_window_and_energy() {
    let p = PrecursorInfo {
        target_mz: Some(700.0),
        selected_mz: Some(700.0),
        isolation_width: Some(2.0),
        collision_energy: Some(30.0),
        reactions: vec![
            rx(400.2, Some(25.0), Some(2.0), true),
            rx(550.3, Some(28.0), Some(2.0), true),
            rx(700.0, Some(30.0), Some(2.0), true),
        ],
        ..Default::default()
    };
    let v = precursors(&p, None, Some("scan=1".into()));
    assert_eq!(v.len(), 3);
    let mz: Vec<_> = v.iter().map(|q| q.selected_mz).collect();
    assert_eq!(mz, [Some(400.2), Some(550.3), Some(700.0)]);
    assert_eq!(v[0].iso_target, Some(400.2));
    // each window around its own target, not one window around the last
    assert!(v.iter().all(|q| q.iso_lower == Some(1.0)));
    assert_eq!(v[1].energy.as_ref().map(|e| e.1), Some(28.0));
    assert!(v
        .iter()
        .all(|q| q.spectrum_ref.as_deref() == Some("scan=1")));
}

#[test]
fn an_msn_chain_gives_one_precursor_per_step_with_the_trailer_ion_on_the_first() {
    let mut first = rx(800.0, Some(35.0), None, false);
    first.selected_mz = Some(799.9);
    first.charge = Some(2);
    let p = PrecursorInfo {
        target_mz: Some(500.0),
        selected_mz: Some(500.0),
        isolation_width: Some(1.0),
        reactions: vec![first, rx(500.0, Some(27.0), Some(1.0), false)],
        ..Default::default()
    };
    let v = precursors(&p, None, Some("scan=2".into()));
    assert_eq!(v.len(), 2);
    // the final step first, with its own energy and window and no charge of another step
    assert_eq!((v[0].selected_mz, v[0].charge), (Some(500.0), None));
    assert_eq!(v[0].energy.as_ref().map(|e| e.1), Some(27.0));
    assert_eq!(v[0].iso_lower, Some(0.5));
    assert_eq!(v[0].spectrum_ref.as_deref(), Some("scan=2"));
    assert_eq!((v[1].selected_mz, v[1].charge), (Some(799.9), Some(2)));
    assert_eq!(v[1].iso_target, Some(800.0));
    assert_eq!(v[1].energy.as_ref().map(|e| e.1), Some(35.0));
    assert!(v[1].spectrum_ref.is_none());
    // each step says the level it was isolated at
    assert_eq!((v[0].ms_level, v[1].ms_level), (Some(2), Some(1)));
}

/// The layout msconvert gives an SPS-MS3: the SPS ions from the last of the list to the first, the final step, the MS2 precursor.
#[test]
fn the_sps_ions_the_final_step_and_the_ms2_precursor_are_written_in_that_order() {
    let mut last = rx(520.3344, Some(33.0), Some(2.0), false);
    last.charge = Some(1);
    let p = PrecursorInfo {
        target_mz: Some(520.3344),
        reactions: vec![rx(599.8, Some(27.0), None, false), last],
        // sorted by m/z, as the newer instruments list them: the final target is not the first
        sps_mz: vec![410.2, 520.33, 633.4],
        ..Default::default()
    };
    let v = precursors(&p, None, Some("scan=7".into()));
    let mz: Vec<_> = v.iter().map(|q| q.iso_target).collect();
    // the ion that is the final target is written once, with the target's own digits, and no ion of the list is lost
    assert_eq!(mz, [Some(633.4), Some(410.2), Some(520.3344), Some(599.8)]);
    let levels: Vec<_> = v.iter().map(|q| q.ms_level).collect();
    assert_eq!(levels, [Some(2), Some(2), Some(2), Some(1)]);
    // what was isolated from the MS2 shares the final step's window, energy and parent scan; the MS2 precursor has none of them
    assert!(v[..3].iter().all(|q| q.iso_lower == Some(1.0)
        && q.energy.as_ref().map(|e| e.1) == Some(33.0)
        && q.spectrum_ref.as_deref() == Some("scan=7")));
    assert_eq!(v[0].selected_mz, Some(633.4));
    // the trailer's charge is of the final target, not of the other SPS ions
    let charges: Vec<_> = v.iter().map(|q| q.charge).collect();
    assert_eq!(charges, [None, None, Some(1), None]);
    assert_eq!((v[3].iso_lower, v[3].spectrum_ref.as_deref()), (None, None));
    assert_eq!(v[3].energy.as_ref().map(|e| e.1), Some(27.0));
}

#[test]
fn an_sps_list_that_does_not_repeat_the_final_target_is_kept_whole() {
    let p = PrecursorInfo {
        target_mz: Some(700.5),
        reactions: vec![
            rx(599.8, Some(27.0), None, false),
            rx(700.5, Some(33.0), Some(2.0), false),
        ],
        sps_mz: vec![410.2, 520.33],
        ..Default::default()
    };
    let mz: Vec<_> = precursors(&p, None, None)
        .iter()
        .map(|q| q.iso_target)
        .collect();
    assert_eq!(mz, [Some(520.33), Some(410.2), Some(700.5), Some(599.8)]);
}

#[test]
fn a_single_step_is_one_precursor_and_an_unknown_activation_has_no_term() {
    let p = PrecursorInfo {
        target_mz: Some(500.0),
        isolation_width: Some(1.0),
        reactions: vec![rx(500.0, None, Some(1.0), false)],
        ..Default::default()
    };
    let v = precursors(&p, Some(499.0), None);
    assert_eq!(v.len(), 1);
    // no selected ion in the trailer: the target, not the spectrum's own guess
    assert_eq!(v[0].selected_mz, Some(500.0));
    assert!(v[0].activation.is_empty());
    assert!(v[0].energy.is_none());
}

fn row(level: u8) -> crate::readers::ScanEntry {
    crate::readers::ScanEntry {
        id: String::new(),
        rt: 0.0,
        livello: level,
        polarita: 1,
        tic: 0.0,
        base_peak: None,
        filtro: String::new(),
        precursore: None,
        position: None,
    }
}

#[test]
fn the_parent_is_the_last_row_one_level_up() {
    let levels = [1, 2, 2, 3, 2, 1, 3, 2, 0, 2];
    let rows: Vec<_> = levels.iter().map(|&l| row(l)).collect();
    // the slow rule: the last earlier row whose level is one below
    let slow: Vec<Option<u32>> = (0..rows.len())
        .map(|k| {
            (rows[k].livello >= 2)
                .then(|| {
                    (0..k)
                        .rev()
                        .find(|&j| rows[j].livello + 1 == rows[k].livello)
                })
                .flatten()
                .map(|j| j as u32)
        })
        .collect();
    assert_eq!(super::parents(&rows), slow);
    assert_eq!(slow[3], Some(2));
    assert_eq!(slow[6], Some(4));
    assert_eq!(slow[1], Some(0));
}

#[test]
fn a_run_with_no_level_above_has_no_parents_in_one_pass() {
    let rows: Vec<_> = (0..50_000).map(|_| row(2)).collect();
    assert!(super::parents(&rows).iter().all(Option::is_none));
}

#[test]
fn the_scan_terms_are_those_msconvert_writes() {
    let accs = |v: Vec<CvPar>| {
        v.into_iter()
            .map(|c| (c.accession, c.value))
            .collect::<Vec<_>>()
    };
    let all = accs(super::scan_terms(
        Some(60_000),
        Some(2),
        Some(12.5),
        Some(-45.0),
        Some(15.0),
    ));
    assert_eq!(
        all,
        [
            ("MS:1000800".to_string(), "60000".to_string()),
            ("MS:1000616".into(), "3".into()),
            ("MS:1000927".into(), "12.5".into()),
            ("MS:1001581".into(), "-45".into()),
            ("MS:1001879".into(), "15".into()),
        ]
    );
    // an ion-trap scan has no resolving power; an index without the event number, or a scan without an event, has no preset configuration
    assert!(accs(super::scan_terms(Some(0), Some(u16::MAX), None, None, None)).is_empty());
    assert!(accs(super::scan_terms(None, None, None, None, None)).is_empty());
}

#[test]
fn a_normalized_energy_is_written_as_msconvert_writes_it() {
    let p = PrecursorInfo {
        target_mz: Some(500.0),
        collision_energy: Some(35.0),
        ce_is_nce: true,
        ..Default::default()
    };
    let v = precursors(&p, None, None);
    assert_eq!(v[0].energy, Some(("MS:1000045".to_string(), 35.0)));
}

/// Two survey scans in a row, then the scans each one triggered: the trailer names the true master, which is not the last survey scan seen.
#[test]
fn the_master_the_trailer_names_is_the_parent_when_it_can_be_one() {
    let rows: Vec<_> = [1, 1, 2, 2, 3].iter().map(|&l| row(l)).collect();
    // scan numbers start at 1: scan 3 (row 2) was triggered by scan 1 (row 0), not by the survey scan just before it
    assert_eq!(super::named_parent(&rows, 2, Some(1), 1), Some(0));
    assert_eq!(super::parents(&rows)[2], Some(1));
    assert_eq!(super::named_parent(&rows, 4, Some(4), 1), Some(3));
    // no number, zero, a later scan, a scan of the same level: the rule of the last scan one level up stays
    for master in [None, Some(0), Some(5), Some(4)] {
        assert_eq!(super::named_parent(&rows, 3, master, 1), None, "{master:?}");
    }
}

#[test]
fn a_trailer_value_no_instrument_writes_is_left_out_and_named() {
    // the fields come in the order of the map `scan_extras_with` gives (by key), which the marker keeps
    let all = [
        ("opentfraw.agc", "true"),
        ("opentfraw.trailer.Elapsed_Scan_Time_(sec)", "NaN"),
        ("opentfraw.trailer.Ion_Injection_Time_(ms)", "12.5"),
        ("opentfraw.trailer.Conversion_Parameter_B", "-3.4e38"),
        ("opentfraw.trailer.Zero", "0"),
        ("opentfraw.trailer.Tiny", "1e-45"),
    ]
    .map(|(k, v)| (k.to_string(), v.to_string()));
    let got = screen(all.into_iter());
    let keys: Vec<&str> = got.iter().map(|(k, _)| k.as_str()).collect();
    assert_eq!(
        keys,
        [
            "opentfraw.agc",
            "opentfraw.trailer.Ion_Injection_Time_(ms)",
            "opentfraw.trailer.Zero",
            DAMAGED_HEADER
        ]
    );
    assert_eq!(
        got.last().unwrap().1,
        "trailer.Elapsed_Scan_Time_(sec),trailer.Conversion_Parameter_B,trailer.Tiny"
    );
    // a clean scan gets no marker
    let clean = screen([("opentfraw.agc".to_string(), "false".to_string())].into_iter());
    assert_eq!(clean.len(), 1);
}

#[test]
fn a_float_read_from_junk_bytes_is_no_trailer_value_but_the_smallest_real_ones_are() {
    // 0xABABABAB read as a 4-byte float, written as the reader writes it
    assert!(impossible("-0.0000000000012197928"));
    assert!(impossible("1e-10"));
    // the smallest nonzero values of real Orbitrap, ion trap and TSQ trailers (4.3e-6, 8.8e-4), zero and a plain negative
    for ok in ["0.0000043", "0.00088", "0", "-0.0908626", "-1", "4.75e7"] {
        assert!(!impossible(ok), "{ok}");
    }
    // the rounding residue of a 64-bit ppm correction that is zero: (1 + 2^-52 - 1) * 1e6
    for steps in [1.0, 2.0, -2.0] {
        let v = steps * f64::EPSILON / 2.0 * 1e6;
        assert!(!impossible(&v.to_string()), "{v}");
    }
}

#[test]
fn the_nan_of_an_instrument_is_an_empty_field_and_any_other_is_damage() {
    use opentfraw::generic_data::GenericValue::{Float32, Float64};
    assert!(is_empty(&Float32(f32::NAN)) && is_empty(&Float32(-f32::NAN)));
    assert!(is_empty(&Float64(f64::NAN)) && is_empty(&Float64(-f64::NAN)));
    for bits in [0x7fc0_0001, 0xffff_ffff, 0x7fab_abab, 0x7f80_0000u32] {
        assert!(!is_empty(&Float32(f32::from_bits(bits))), "{bits:x}");
    }
    assert!(!is_empty(&Float32(0.0)));
    assert_eq!(param_name(" Wait  Time (ms):"), "trailer.Wait_Time_(ms)");
}
