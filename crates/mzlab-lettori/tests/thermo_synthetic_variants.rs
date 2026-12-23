#![cfg(feature = "thermo")]
//! The packet variants of the synthetic `.raw` writer (`mzlab-rawsynth`) read back as written: a profile peak put at an exact m/z through the inverse
//! calibration, centroids with `f64` m/z, an MS2 with only its packet header, a SIM scan of three windows and an Astral MS2 (analyzer 7). Invented numbers.
#![allow(clippy::indexing_slicing, clippy::unwrap_used)]
use mzlab_core::readers::{FileSet, Limits, Member};
use mzlab_rawsynth::{
    Checksum, Event, FtPacket, IndexRow, Instrument, MsTail, Orbitrap, Profile, RawWriter, Window,
};

const LOW: f64 = 100.0;
const HIGH: f64 = 1500.0;
const CAL: Orbitrap = Orbitrap {
    a: 0.0,
    b: 4.0e12,
    c: 1.0e15,
};
const APEX: [f64; 3] = [212.345_678_9, 456.789_012_3, 987.654_321];
const WIDE: [f64; 3] = [150.123_456_789_01, 300.987_654_321_09, 444.000_000_123_4];

fn row(k: usize, p: &FtPacket, level: u8) -> IndexRow {
    let (tic, base_intensity, base_mz) = p.stats();
    IndexRow {
        rt: 0.01 * k as f64,
        tic,
        base_intensity,
        base_mz,
        low: LOW,
        high: HIGH,
        event_number: level.into(),
        index_offset: None,
    }
}

fn noise() -> Vec<[f32; 3]> {
    vec![[200.0, 50.0, 5.0], [800.0, 60.0, 6.0]]
}

/// The packets and events of the five scans.
fn scans() -> Vec<(FtPacket, Event)> {
    let grid = Profile {
        first: CAL.freq(LOW),
        step: -0.2,
        bins: 1_000_000,
        layout: mzlab_rawsynth::LAYOUT,
        chunks: Vec::new(),
    };
    let shape = vec![10.0, 400.0, 1000.0, 400.0, 10.0];
    let chunks = APEX
        .iter()
        .map(|&m| grid.chunk_at(&CAL, m, 2, shape.clone()))
        .collect();
    let profile = FtPacket {
        low: LOW as f32,
        high: HIGH as f32,
        profile: Some(Profile { chunks, ..grid }),
        centroids: APEX.iter().map(|&m| (m as f32, 1000.0)).collect(),
        resolutions: vec![60_000.0; 3],
        noise: noise(),
        ..FtPacket::default()
    };
    let mut full = Event::ftms_full(true, LOW, HIGH, CAL.b);
    full.coefficients = CAL.coefficients();
    let ms2 = |prec: f64| Event::ftms_ms2(prec, LOW, prec + 10.0, CAL.b);
    let wide = FtPacket {
        low: LOW as f32,
        high: 600.0,
        wide_centroids: WIDE.iter().map(|&m| (m, 500.0)).collect(),
        resolutions: vec![30_000.0; 3],
        noise: noise(),
        ..FtPacket::default()
    };
    let empty = FtPacket {
        low: LOW as f32,
        high: 600.0,
        header_only: true,
        ..FtPacket::default()
    };
    let window = |lo: f32, n: usize| Window {
        low: lo,
        high: lo + 20.0,
        centroids: (0..n)
            .map(|i| (lo + 1.0 + i as f32, 100.0 * (i + 1) as f32))
            .collect(),
    };
    let first = window(300.0, 2);
    let sim = FtPacket {
        low: first.low,
        high: first.high,
        centroids: first.centroids,
        windows: vec![window(500.0, 3), window(700.0, 1)],
        resolutions: vec![70_000.0; 6],
        noise: noise(),
        ..FtPacket::default()
    };
    let mut astral = ms2(590.0);
    astral.analyzer = 7;
    let astral_packet = FtPacket {
        low: LOW as f32,
        high: 600.0,
        centroids: vec![(222.5, 80.0)],
        resolutions: vec![80_000.0],
        noise: noise(),
        ..FtPacket::default()
    };
    vec![
        (profile, full.clone()),
        (wide, ms2(590.0)),
        (empty, ms2(590.0)),
        (sim, Event::ftms_full(false, LOW, HIGH, CAL.b)),
        (astral_packet, astral),
    ]
}

fn file() -> Vec<u8> {
    file_of(&scans(), Instrument::EXPLORIS)
}

fn file_of(scans: &[(FtPacket, Event)], instrument: Instrument<'_>) -> Vec<u8> {
    let mut f = RawWriter::memory(66, "synthetic");
    let mut ms = f.ms();
    for (k, (p, e)) in scans.iter().enumerate() {
        ms.scan(&p.bytes(), row(k, p, e.level)).unwrap();
    }
    let tail = MsTail {
        schema: &[],
        instrument,
        times: (0.0, 0.04),
        mass: (LOW, HIGH),
    };
    // a trap scan is in the layout of a hybrid, never in the fixed one of an Exploris
    let hybrid = scans.iter().any(|(_, e)| e.analyzer == 0);
    let event = |k: usize| {
        let e = &scans[k].1;
        if hybrid {
            e.v66_counted()
        } else {
            e.v66()
        }
    };
    ms.finish(&tail, event, |_| Vec::new()).unwrap();
    f.bytes_with(None, Checksum::Right)
}

#[test]
fn every_packet_variant_reads_back_as_written() {
    let b = file();
    let set = FileSet {
        members: vec![Member {
            name: "v.raw".into(),
            dim: b.len() as u64,
            data: Box::new(b),
            sha1: None,
        }],
    };
    let mut l = mzlab_lettori::open(set, &Limits::sito()).unwrap();
    assert_eq!(l.index(0).unwrap().len(), 5);

    // the apex of every profile peak at its m/z (the chunk correction is an f32: a few 1e-12 left)
    let p = l.scan_profile(0, 0).unwrap().unwrap();
    for (k, m) in APEX.iter().enumerate() {
        let apex = p.mz[5 * k + 2];
        assert!((apex - m).abs() < 1e-9, "peak {k}: {apex} for {m}");
        assert_eq!(p.intensity[5 * k + 2], 1000.0);
    }

    let wide = l.scan(0, 1).unwrap();
    assert_eq!(wide.mz, WIDE.to_vec(), "f64 m/z kept to the last bit");

    let empty = l.scan(0, 2).unwrap();
    assert_eq!((empty.level, empty.mz.len()), (2, 0));

    let sim = l.scan(0, 3).unwrap();
    assert_eq!(
        sim.mz,
        vec![301.0, 302.0, 501.0, 502.0, 503.0, 701.0],
        "the peaks of the three windows"
    );

    let astral = l.scan(0, 4).unwrap();
    assert!(astral.filter.starts_with("ASTMS"), "{}", astral.filter);
    assert_eq!(astral.mz, vec![222.5]);

    // two analyzers read the run: one instrument configuration each, and a scan names the one that read it (as msconvert writes it)
    let h = l.mzml_header(0).unwrap().unwrap();
    assert_eq!(h.configs.len(), 2);
    let kinds =
        |c: &Vec<(String, String, String)>| c.iter().map(|t| t.1.clone()).collect::<Vec<_>>();
    assert!(
        kinds(&h.configs[0]).contains(&"MS:1000484".to_string()),
        "orbitrap first"
    );
    assert!(kinds(&h.configs[1]).contains(&"MS:1003379".to_string()));
    assert!(
        kinds(&h.configs[1]).contains(&"MS:1000253".to_string()),
        "electron multiplier"
    );
    let first = l.scan(0, 0).unwrap();
    assert_eq!(l.scan_extra(0, 0, &first).ic, 1);
    assert_eq!(l.scan_extra(0, 4, &astral).ic, 2);
}

/// The FT analyzer of an LTQ FT is an ion cyclotron resonance cell, though its filters start with FTMS as those of an Orbitrap do.
#[test]
fn an_ltq_ft_names_its_cyclotron_cell() {
    let mut run = scans();
    run.truncate(2);
    let mut trap = Event::itms_msn(&[590.0], LOW, 600.0);
    trap.analyzer = 0;
    run[1].1 = trap;
    let b = file_of(
        &run,
        // this layout has the three words real files write before the model
        Instrument::Analog(["LTQ FT", "LTQ FT", "", "SN00000", "2.0", "1.0", "", "", ""]),
    );
    let set = FileSet {
        members: vec![Member {
            name: "ft.raw".into(),
            dim: b.len() as u64,
            data: Box::new(b),
            sha1: None,
        }],
    };
    let mut l = mzlab_lettori::open(set, &Limits::sito()).unwrap();
    let h = l.mzml_header(0).unwrap().unwrap();
    let kinds: Vec<Vec<&str>> = h
        .configs
        .iter()
        .map(|c| c.iter().map(|t| t.1.as_str()).collect())
        .collect();
    assert_eq!(kinds.len(), 2);
    assert!(
        kinds[0].contains(&"MS:1000079") && kinds[0].contains(&"MS:1000624"),
        "{kinds:?}"
    );
    assert!(kinds[1].contains(&"MS:1000264"));
    let first = l.scan(0, 0).unwrap();
    assert_eq!(l.scan_extra(0, 0, &first).ic, 1);
    let second = l.scan(0, 1).unwrap();
    assert_eq!(l.scan_extra(0, 1, &second).ic, 2);
}
