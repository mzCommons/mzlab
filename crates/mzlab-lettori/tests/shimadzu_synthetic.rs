#![cfg(feature = "shimadzu")]
//! The Shimadzu module on containers built here (invented numbers): scans, SIM, MRM as SRM chromatograms, polarity, the method without identity, and the refusals.
mod common;
#[path = "shared/via_session.rs"]
mod via_session;

use common::shimadzu::*;
use common::shimadzu_profile::lcd2020_profiles;
use mzlab_core::mzml::ChromKind;
use mzlab_core::readers::{
    FileSet, Limits, Member, Reader, NO_ROOM, SHIMADZU_PROFILE, SPECTRUM_DAMAGED,
};

fn open(name: &str, b: Vec<u8>) -> mzlab_core::error::Result<Box<dyn Reader>> {
    mzlab_lettori::open_bare(
        FileSet {
            members: vec![Member {
                name: name.into(),
                dim: b.len() as u64,
                data: Box::new(b),
                sha1: None,
            }],
        },
        &Limits::sito(),
    )
}

#[test]
fn qgd_scans_sim_and_tic() {
    let mut l = open("a.qgd", qgd(6)).unwrap();
    let ix = l.index(0).unwrap().to_vec();
    assert_eq!(ix.len(), 11);
    assert_eq!(ix[0].id, "scan=1");
    assert!(ix[0].filtro.contains("EI scan"));
    assert!(ix[10].filtro.contains("EI SIM"), "{}", ix[10].filtro);
    assert!((ix[2].rt - 2000.0 / 60_000.0).abs() < 1e-12);
    let s = l.scan(0, 1).unwrap();
    assert_eq!(s.mz, vec![50.0, 51.0, 55.0, 60.05]);
    assert_eq!(s.intensity, vec![101.0, 7.0, 3001.0, 1.0]);
    assert_eq!(s.intensity.iter().sum::<f32>() as f64, ix[1].tic);
    let c = l.chromatograms(0).unwrap();
    assert_eq!(c[0].id, "TIC");
    assert_eq!(l.chromatogram(0, "TIC").unwrap().time.len(), 11);
}

#[test]
fn qgd_mrm_gives_srm_chromatograms() {
    let mut l = open("m.qgd", qgd_mrm(4)).unwrap();
    assert!(l.index(0).unwrap().is_empty());
    let c = l.chromatograms(0).unwrap();
    let srm: Vec<_> = c.iter().filter(|v| v.tipo == ChromKind::Srm).collect();
    assert_eq!(srm.len(), 2);
    let a = l.chromatogram(0, &srm[0].id).unwrap();
    assert_eq!((a.q1, a.q3), (Some(200.0), Some(100.0)));
    assert_eq!(a.intensity, vec![10.0, 11.0, 12.0, 13.0]);
}

#[test]
fn lcd2020_scans_and_sim_by_event() {
    let mut l = open("a.lcd", lcd2020(3)).unwrap();
    let ix = l.index(0).unwrap().to_vec();
    assert_eq!(ix.len(), 6);
    assert!(ix[0].filtro.starts_with("Q1 event 1"));
    assert!(ix[5].filtro.starts_with("Q1 event 2"));
    let s = l.scan(0, 0).unwrap();
    assert_eq!(s.mz.len(), 8);
    assert_eq!(s.mz[0], 100.0);
    assert_eq!(s.intensity.iter().sum::<f32>() as f64, ix[0].tic);
}

#[test]
fn lcd_tlm_srm_chromatograms() {
    let mut l = open("q.lcd", lcd_tlm(5)).unwrap();
    let c = l.chromatograms(0).unwrap();
    let srm: Vec<_> = c.iter().filter(|v| v.tipo == ChromKind::Srm).collect();
    assert_eq!(srm.len(), 2);
    assert!(srm[0]
        .id
        .starts_with("SRM SIC Q1=176.1 Q3=159.1 sample=1 period=1 experiment=1 transition=0"));
    let a = l.chromatogram(0, &srm[0].id).unwrap();
    assert_eq!(a.intensity, vec![50.0, 51.0, 52.0, 53.0, 54.0]);
}

#[test]
fn the_mark_of_a_point_at_the_detector_ceiling_is_not_counts() {
    let mut l = open("m.lcd", lcd_tlm_marked()).unwrap();
    let c = l.chromatograms(0).unwrap();
    let id = |k| c.iter().find(|v| v.tipo == k).unwrap().id.clone();
    let tic = l.chromatogram(0, &id(ChromKind::Tic)).unwrap();
    assert_eq!(tic.intensity, vec![907.0, 5007.0, 1107.0]);
    let srm = l.chromatogram(0, &id(ChromKind::Srm)).unwrap();
    assert_eq!(srm.intensity, vec![900.0, 5000.0, 1100.0]);
}

#[test]
fn the_method_keeps_the_operator_apart() {
    let mut l = open("a.qgd", qgd(3)).unwrap();
    let m = l.method(0).unwrap();
    assert!(m.contains("GCMS-QP2010"), "{m}");
    assert!(
        m.contains("operatorXyz"),
        "the reader's document holds the operator"
    );
    let h = l.mzml_header(0).unwrap().unwrap();
    let doc = format!("{:?}", h.run_params);
    assert!(
        !doc.contains("operatorXyz") && !doc.contains("personQ"),
        "{doc}"
    );
    assert!(doc.contains("2021-03-04T05:06:07"), "{doc}");
}

#[test]
fn the_configuration_names_the_model_and_the_firmware_only_its_family() {
    let (triple, single) = (
        "Shimadzu GC-MS, triple quadrupole",
        "Shimadzu GC-MS, single quadrupole",
    );
    for (configuration, firmware, name) in [
        (None, "TQ8030 9.99", triple),
        (None, "GCMS-QP20109.99", single),
        (None, "XX9999 9.99", "Shimadzu"),
        (
            Some(("DetectorMS", "GCMS-TQ8050NX")),
            "TQ8030 9.99",
            "GCMS-TQ8050NX",
        ),
        (Some(("System", "TQ-8050")), "TQ8030 9.99", "GCMS-TQ8050"),
        (Some(("System", "TQ-80501")), "TQ8030 9.99", triple),
        (
            Some(("System", "GCMS-QP2020NX")),
            "GCMS-QP20109.99",
            "GCMS-QP2020NX",
        ),
    ] {
        let mut l = open("a.qgd", qgd_named(configuration, firmware)).unwrap();
        let x = String::from_utf8(common::written_mzml(&mut l)).unwrap();
        assert!(
            x.contains(&format!("value=\"{name}\"")),
            "{configuration:?} {firmware}: {name}"
        );
        let told = l.method(0).unwrap().contains(firmware);
        assert_eq!(told, !firmware.starts_with("XX"), "{firmware}");
    }
}

#[test]
fn a_run_whose_detectors_do_not_read_is_refused_with_a_key() {
    let e = open("p.lcd", lcd_pda_only()).err().expect("refused");
    assert_eq!(e.key, "err.file.shimadzu");
}

#[test]
fn the_extension_alone_is_not_enough() {
    assert!(open("x.qgd", vec![0u8; 4000]).is_err());
}

#[test]
fn the_sample_name_has_no_folder() {
    for p in ["dir/sub/a.qgd", "dir\\sub\\a.qgd"] {
        let l = open(p, qgd(6)).unwrap();
        assert_eq!(l.samples()[0].name, "a.qgd", "{p}");
    }
}

#[test]
fn tlm_entries_that_share_one_record_are_not_inflated_again() {
    // 2 000 index entries all naming the record of the first: a record is inflated once per entry, so a 16 MB zlib record would cost 2 000 x 16 MB
    let good = lcd_tlm(3);
    let mut l = open("q.lcd", good).unwrap();
    let id = l
        .chromatograms(0)
        .unwrap()
        .into_iter()
        .find(|v| v.tipo == ChromKind::Srm)
        .unwrap()
        .id;
    assert_eq!(
        l.chromatogram(0, &id).unwrap().intensity,
        vec![50.0, 51.0, 52.0]
    );
    let mut l = open("q.lcd", lcd_tlm_shared(2000)).unwrap();
    let srm: Vec<_> = l
        .chromatograms(0)
        .unwrap()
        .into_iter()
        .filter(|v| v.tipo == ChromKind::Srm)
        .collect();
    // only the entry whose record is its own is read
    assert!(srm
        .iter()
        .all(|c| l.chromatogram(0, &c.id).unwrap().intensity.len() <= 1));
}

#[test]
fn channels_of_one_transition_in_several_events_stay_apart() {
    let mut l = open("e.lcd", lcd_tlm_events(4)).unwrap();
    let srm: Vec<_> = l
        .chromatograms(0)
        .unwrap()
        .into_iter()
        .filter(|v| v.tipo == ChromKind::Srm)
        .map(|v| v.id)
        .collect();
    let base = "SRM SIC Q1=300.1 Q3=150.2 sample=1 period=1";
    assert_eq!(
        srm,
        [
            format!("{base} experiment=1 transition=0 polarity=positive"),
            format!("{base} experiment=1 transition=1 polarity=positive"),
            format!("{base} experiment=2 transition=2 polarity=positive"),
            format!("{base} experiment=3 transition=3 polarity=negative"),
        ]
    );
    for (k, id) in srm.iter().enumerate() {
        let c = l.chromatogram(0, id).unwrap();
        let want: Vec<f64> = (0..4).map(|i| (1000 * (k + 1) + i) as f64).collect();
        assert_eq!(c.intensity, want, "{id}");
        assert!(c.time.windows(2).all(|w| w[0] < w[1]), "{id}");
    }
}

#[test]
fn the_method_of_the_run_names_its_channels() {
    let ids = |events: &[(&str, &[(u32, i32)])]| -> Vec<String> {
        let mut l = open("e.lcd", lcd_tlm_method(3, events)).unwrap();
        let c = l.chromatograms(0).unwrap();
        c.into_iter()
            .filter(|v| v.tipo == ChromKind::Srm)
            .map(|v| v.id)
            .collect()
    };
    let q3 = 1_502_000;
    let at = "sample=1 period=1";
    assert_eq!(
        ids(&[
            ("Alfa beta", &[(q3, -18_000), (q3, -27_000)]),
            ("Gamma", &[(q3, -20_000)]),
            ("Delta", &[(q3, 21_500)]),
        ]),
        [
            format!("SRM SIC Q1=300.1 Q3=150.2 ce=18 dwell=12.5 {at} experiment=1 transition=0 polarity=positive name=Alfa beta"),
            format!("SRM SIC Q1=300.1 Q3=150.2 ce=27 dwell=12.5 {at} experiment=1 transition=1 polarity=positive name=Alfa beta"),
            format!("SRM SIC Q1=300.1 Q3=150.2 ce=20 dwell=12.5 {at} experiment=2 transition=2 polarity=positive name=Gamma"),
            format!("SRM SIC Q1=300.1 Q3=150.2 ce=21.5 dwell=12.5 {at} experiment=3 transition=3 polarity=negative name=Delta"),
        ]
    );
    // a transition of other masses, or a method without the event, gives no name
    let other = ids(&[("Alfa", &[(1_602_000, -18_000)])]);
    assert!(
        other
            .iter()
            .all(|i| !i.contains("name=") && !i.contains("ce=")),
        "{other:?}"
    );
}

#[test]
fn a_single_quadrupole_says_polarity_reads_wide_scans_and_counts_profiles() {
    let mut l = open("k.lcd", lcd2020_kinds()).unwrap();
    let ix = l.index(0).unwrap().to_vec();
    assert_eq!(
        ix.iter().map(|v| v.polarita).collect::<Vec<_>>(),
        [1, -1, 1]
    );
    assert_eq!(l.scan(0, 1).unwrap().polarity, -1);
    assert_eq!(l.scan(0, 2).unwrap().intensity, vec![90_000_000.0; 2]);
    let x = l.losses(0).unwrap();
    assert_eq!((x.declared, x.read), (4, 3));
    // the file is whole: its cause is not the one of a damaged spectrum
    assert_eq!(x.cause, SHIMADZU_PROFILE);
    let m = l.method(0).unwrap();
    assert!(m.contains("1 profile scans not read"), "{m}");
    assert!(!m.contains("records not decoded"), "{m}");
}

#[test]
fn profile_scans_are_read_when_the_centroid_scans_confirm_their_axis() {
    let mut l = open("p.lcd", lcd2020_profiles(6, 0.0)).unwrap();
    let x = l.losses(0).unwrap();
    assert_eq!((x.declared, x.read, x.cause), (12, 12, ""));
    let s = l.scan(0, 1).unwrap();
    assert!(s.profile && s.polarity == 1 && s.level == 1);
    assert!(!l.scan(0, 0).unwrap().profile);
    // the margins are left out, both ends are the ones of the method
    assert_eq!((s.mz.len(), s.mz[0], s.mz[1200]), (1201, 100.0, 220.0));
    // a packed sample gives its counts
    assert_eq!((s.mz[250], s.intensity[250]), (125.0, 60_000.0));
    assert_eq!((s.mz[1050], s.intensity[1050]), (205.0, 600.0));
    assert_eq!(l.extra_mzml(&s).window, Some((100.0, 220.0)));
    let m = l.method(0).unwrap();
    assert!(m.contains("confirmed by 30 of 30 ions"), "{m}");
    assert!(!m.contains("not read"), "{m}");
}

#[test]
fn profile_scans_that_the_centroid_scans_do_not_confirm_stay_unread() {
    for off in [-1.0, -0.5, 0.5, 1.0, 10.0] {
        let mut l = open("p.lcd", lcd2020_profiles(6, off)).unwrap();
        let x = l.losses(0).unwrap();
        let got = (x.declared, x.read, x.cause);
        assert_eq!(got, (12, 6, SHIMADZU_PROFILE), "{off}");
        assert!(!l.method(0).unwrap().contains("confirmed by"), "{off}");
    }
    // too few ions prove nothing
    let mut l = open("p.lcd", lcd2020_profiles(1, 0.0)).unwrap();
    assert_eq!(l.losses(0).unwrap().read, 1);
}

#[test]
fn the_profile_scans_can_be_left_out_and_are_counted() {
    let mut l = open("p.lcd", lcd2020_profiles(6, 0.0)).unwrap();
    assert_eq!(l.index(0).unwrap().len(), 12);
    assert_eq!(l.leave_profiles(), 6);
    assert_eq!(
        (l.index(0).unwrap().len(), l.samples()[0].scansioni),
        (6, 6)
    );
    for k in 0..6 {
        let s = l.scan(0, k).unwrap();
        // the ids stay the ones of the records
        assert_eq!((s.profile, s.id), (false, format!("scan={}", 2 * k + 1)));
        assert_eq!(s.mz.len(), 25);
    }
    let x = l.losses(0).unwrap();
    assert_eq!((x.declared, x.read, x.cause), (12, 6, NO_ROOM));
    // nothing more to leave, and nothing in a file with no profile scan
    assert_eq!(l.leave_profiles(), 0);
    let mut l = open("p.lcd", lcd2020_profiles(1, 0.0)).unwrap();
    assert_eq!(
        (l.leave_profiles(), l.losses(0).unwrap().cause),
        (0, SHIMADZU_PROFILE)
    );
}

#[test]
fn a_damaged_record_beside_a_profile_scan_keeps_the_cause_of_a_damaged_file() {
    let mut b = lcd2020_kinds();
    let samples = b.windows(200).position(|w| w == [1u8; 200]).unwrap();
    // the record before the profile one (64 + 12 bytes) says far more points than it holds
    let points = samples - 64 - 76 + 54;
    b[points..points + 2].copy_from_slice(&u16::MAX.to_le_bytes());
    via_session::loses_the_same(|| open("k.lcd", b.clone()).unwrap());
    let x = open("k.lcd", b).unwrap().losses(0).unwrap();
    assert_eq!((x.declared, x.read, x.cause), (4, 2, SPECTRUM_DAMAGED));
}

/// `file` with the times of its records (`step` ms apart) set to `value` from record `a` to record `b`.
fn with_times(mut file: Vec<u8>, step: u32, (a, b): (usize, usize), value: u32) -> Vec<u8> {
    let times: Vec<u8> = (0..16u32).flat_map(|i| (step * i).to_le_bytes()).collect();
    let at = file.windows(times.len()).position(|w| w == times).unwrap();
    for i in a..b {
        file[at + 4 * i..at + 4 * i + 4].copy_from_slice(&value.to_le_bytes());
    }
    file
}

#[test]
fn records_with_a_zeroed_or_garbled_time_are_left_out_and_told() {
    // a stretch zeroed in the middle, one at the start, and garbled values far ahead or far behind, alone or in a row
    for (range, value, lost) in [
        ((5, 10), 0, 5),
        ((1, 5), 0, 5),
        ((7, 8), 900_000, 1),
        ((7, 9), 900_000, 2),
        ((10, 14), u32::MAX, 4),
        ((7, 9), 1, 2),
    ] {
        let b = with_times(lcd_tlm(20), 600, range, value);
        via_session::loses_the_same(|| open("t.lcd", b.clone()).unwrap());
        let mut l = open("t.lcd", b).unwrap();
        let x = l.losses(0).unwrap();
        assert_eq!(
            (x.declared, x.read, x.cause),
            (20, 20 - lost, SPECTRUM_DAMAGED),
            "{range:?}"
        );
        for c in l.chromatograms(0).unwrap() {
            let t = l.chromatogram(0, &c.id).unwrap().time;
            assert_eq!(t.len(), 20 - lost, "{range:?} {}", c.id);
            assert!(t.windows(2).all(|w| w[0] < w[1]), "{range:?} {}", c.id);
            assert!(t.iter().all(|&t| t < 0.2), "{range:?} {}", c.id);
        }

        let b = with_times(lcd2020(10), 300, range, value);
        let mut l = open("s.lcd", b).unwrap();
        assert_eq!(l.samples()[0].scansioni, 20 - lost, "{range:?}");
        let x = l.losses(0).unwrap();
        assert_eq!((x.declared, x.read), (20, 20 - lost), "{range:?}");
    }
}

#[test]
fn records_that_share_a_moment_are_all_kept_and_a_stream_of_zeros_is_told() {
    // two events per moment, the first one at zero
    let mut b = lcd_tlm(20);
    let times: Vec<u8> = (0..16u32).flat_map(|i| (600 * i).to_le_bytes()).collect();
    let at = b.windows(times.len()).position(|w| w == times).unwrap();
    for i in 0..20u32 {
        let o = at + 4 * i as usize;
        b[o..o + 4].copy_from_slice(&(600 * (i / 2)).to_le_bytes());
    }
    let mut l = open("t.lcd", b).unwrap();
    assert!(!l.losses(0).unwrap().partial());
    let id = l.chromatograms(0).unwrap()[0].id.clone();
    assert_eq!(l.chromatogram(0, &id).unwrap().time.len(), 20);

    let b = with_times(lcd_tlm(20), 600, (0, 20), 0);
    let x = open("t.lcd", b).unwrap().losses(0).unwrap();
    assert_eq!((x.declared, x.read, x.cause), (20, 0, SPECTRUM_DAMAGED));
}

/// A `.qgd` record head with the zero of the counts at byte 10, `kind` and point count at `at`.
fn gc_record(at: usize, kind: u16, zero: u16, points: &[&[u16]]) -> Vec<u8> {
    let mut r = vec![0u8; 32];
    r[10..12].copy_from_slice(&zero.to_le_bytes());
    r[at..at + 2].copy_from_slice(&kind.to_le_bytes());
    r[at + 2..at + 4].copy_from_slice(&(points.len() as u16).to_le_bytes());
    r.extend(points.concat().iter().flat_map(|v| v.to_le_bytes()));
    r
}

#[test]
fn the_zero_of_a_qgd_record_is_taken_off_its_counts() {
    let scan: &[&[u16]] = &[&[1000, 1470], &[1020, 470], &[1040, 400], &[1100, 3470]];
    let mrm: &[&[u16]] = &[&[4000, 2000, 970], &[4000, 2400, 450]];
    let (a, b) = (gc_record(20, 2, 470, scan), gc_record(24, 102, 470, mrm));
    let off = [0u32, a.len() as u32].map(u32::to_le_bytes).concat();
    let tic = [5810u64, 1420].map(u64::to_le_bytes).concat();
    let file = common::ole::ole(&[
        ("GCMS Raw Data/MS Raw Data", [a, b].concat()),
        ("GCMS Raw Data/Spectrum Index", off),
        (
            "GCMS Raw Data/Retention Time",
            [1000u32, 1500].map(u32::to_le_bytes).concat(),
        ),
        ("GCMS Raw Data/TIC Data", tic),
    ]);
    let mut l = open("z.qgd", file).unwrap();
    assert!(!l.losses(0).unwrap().partial());
    let s = l.scan(0, 0).unwrap();
    assert_eq!(
        (s.mz, s.intensity),
        (vec![50.0, 55.0], vec![1000.0, 3000.0])
    );
    // as the maker's export: the stored sum less the zero of every point, those under it included
    assert_eq!(l.index(0).unwrap()[0].tic, 3930.0);
    assert_eq!(l.chromatogram(0, "TIC").unwrap().intensity, [3930.0, 500.0]);
    let traces: Vec<f64> = (l.chromatograms(0).unwrap().iter())
        .filter(|c| c.tipo == ChromKind::Srm)
        .map(|c| l.chromatogram(0, &c.id).unwrap().intensity[0])
        .collect();
    assert_eq!(traces, [500.0, 0.0]);
}
