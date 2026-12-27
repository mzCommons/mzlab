use super::*;
use mzlab_core::readers::Member;

fn fixture() -> Vec<u8> {
    let mut bytes = vec![0; HEADER];
    bytes[..MAGIC.len()].copy_from_slice(MAGIC);
    for (pair, value) in bytes[30..38].chunks_exact_mut(2).zip([1u16, 2, 1, 2]) {
        pair.copy_from_slice(&value.to_le_bytes());
    }
    bytes[38..40].copy_from_slice(b"pA");
    for (date, values) in [
        ("Feb 29, 2024 11:59:30 PM", [-0.25f32, 0.5]),
        ("Mar 01, 2024 12:00:30 AM", [-0.75, 1.25]),
    ] {
        let mut stamp = [0; DATE];
        stamp[..date.len()].copy_from_slice(date.as_bytes());
        bytes.extend(stamp);
        bytes.extend(values.into_iter().flat_map(f32::to_le_bytes));
    }
    bytes
}

fn files(name: &str, bytes: Vec<u8>) -> FileSet {
    FileSet {
        members: vec![Member {
            name: name.into(),
            dim: bytes.len() as u64,
            data: Box::new(bytes),
            sha1: None,
        }],
    }
}

#[test]
fn intact_signed_profiles_and_clock_rollover() {
    for limits in [Limits::sito(), Limits::desktop()] {
        let mut fs = files("example.ANA", fixture());
        assert!((ENTRY.riconosci)(&mut fs) == Fiducia::Si);
        let mut reader = (ENTRY.open)(fs, &limits).unwrap();
        assert!(!reader.losses(0).unwrap().partial());
        assert_eq!(reader.index(0).unwrap().len(), 2);
        let later = reader.scan(0, 1).unwrap();
        assert_eq!(later.rt, 1.);
        assert!(later.profile);
        assert_eq!(later.intensity, [-0.75, 1.25]);
        assert_eq!(later.mz.len(), 2);
        assert_eq!(later.mz[1] - later.mz[0], 1.);
        let first = reader.scan(0, 0).unwrap();
        assert_eq!(first.rt, 0.);
        assert_eq!(first.intensity, [-0.25, 0.5]);
        assert_eq!(reader.scan_header(0, 0).unwrap()[0].valore, "pA");
    }
}

#[test]
fn every_cut_in_the_second_scan_retains_only_complete_values() {
    let bytes = fixture();
    let boundary = HEADER + DATE + 8;
    for end in boundary..bytes.len() {
        let fs = files("example.ana", bytes[..end].to_vec());
        let mut reader = (ENTRY.open)(fs, &Limits::sito()).unwrap();
        let loss = reader.losses(0).unwrap();
        // ANA has no scan count. An exact boundary is also a valid shorter file.
        assert_eq!(loss.partial(), end > boundary);
        assert_eq!(loss.lost(), usize::from(end > boundary));
        assert_eq!(reader.scan(0, 0).unwrap().intensity, [-0.25, 0.5]);
        if end >= boundary + DATE + 4 {
            let scan = reader.scan(0, 1).unwrap();
            assert_eq!(scan.intensity, [-0.75]);
            assert_eq!(scan.mz.len(), 1);
            assert_eq!(scan.rt, 1.);
        } else {
            assert_eq!(reader.index(0).unwrap().len(), 1);
        }
    }
}

#[test]
fn damaged_points_do_not_shift_the_grid() {
    let mut bytes = fixture();
    let pos = HEADER + DATE;
    bytes[pos..pos + 4].copy_from_slice(&f32::NAN.to_le_bytes());
    let mut reader = (ENTRY.open)(files("example.ana", bytes), &Limits::sito()).unwrap();
    assert_eq!(reader.losses(0).unwrap().lost(), 1);
    let first = reader.scan(0, 0).unwrap();
    assert_eq!(first.intensity, [0.5]);
    assert_eq!(first.mz, [reader.scan(0, 1).unwrap().mz[1]]);
}

#[test]
fn no_scan_or_invalid_grid_and_limits_are_refused() {
    let mut bytes = fixture();
    for end in 0..HEADER + DATE + 4 {
        assert!((ENTRY.open)(files("short.ana", bytes[..end].to_vec()), &Limits::sito()).is_err());
    }
    for limits in [
        Limits {
            byte: 1,
            ..Limits::sito()
        },
        Limits {
            entries: 1,
            ..Limits::sito()
        },
    ] {
        assert!((ENTRY.open)(files("example.ana", bytes.clone()), &limits).is_err());
    }
    bytes[34..36].fill(0);
    assert!((ENTRY.open)(files("bad.ana", bytes), &Limits::sito()).is_err());
}

#[test]
fn bad_dates_and_serialized_documents() {
    assert!(timestamp(b"Feb 29, 2100 12:00:00 PM").is_none());
    assert!(timestamp(b"Jan 01, 2001 12:00:00 PM")
        .unwrap()
        .1
        .ends_with("T12:00:00"));
    let mut bytes = fixture();
    bytes[HEADER] = 0;
    let mut reader = (ENTRY.open)(files("bad.ana", bytes), &Limits::sito()).unwrap();
    assert!(reader.losses(0).unwrap().partial());
    assert_eq!(reader.scan(0, 0).unwrap().intensity, [-0.25, 0.5]);
    for mut fs in [
        files("other.rga", fixture()),
        files("other.ana", vec![0; HEADER]),
    ] {
        assert!((ENTRY.riconosci)(&mut fs) == Fiducia::No);
        assert!((ENTRY.open)(fs, &Limits::sito()).is_err());
    }
}

#[test]
fn negative_currents_keep_their_sign_and_unit_in_traces() {
    let mut bytes = fixture();
    let start = HEADER + DATE + 4;
    bytes[start..start + 4].copy_from_slice(&(-0.5f32).to_le_bytes());
    let mut reader = (ENTRY.open)(files("negative.ana", bytes), &Limits::sito()).unwrap();
    let total = reader.chromatogram(0, "TIC").unwrap();
    let base = reader.chromatogram(0, "BPC").unwrap();
    assert_eq!(total.unit, "pA");
    assert_eq!(base.unit, "pA");
    assert_eq!(total.intensity[0], -0.75);
    assert_eq!(base.intensity[0], -0.25);
}
