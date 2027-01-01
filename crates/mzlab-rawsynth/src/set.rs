//! A set of small synthetic `.raw` files, one per layout the writer knows, for the comparison with other readers (msconvert on the owner's Mac,
//! `tools/rawsynth_msconvert.py`) and for a test that opens each of them. Invented numbers; each file holds a few scans of every kind it shows.
use crate::channel::{Analog, Pda};
use crate::checksum::Checksum;
use crate::event::{Event, Precursor};
use crate::index::FlatPeaks;
use crate::logs::{logs, trailer_record, TRAILER};
use crate::packet::{FtPacket, Orbitrap, Profile, Window, LAYOUT};
use crate::writer::{IndexRow, Instrument, MsTail, RawWriter, NO_METHOD_EVENT};
use std::io::Cursor;

/// One file of the set.
pub struct SetFile {
    pub name: &'static str,
    /// What the file shows, in one line.
    pub what: &'static str,
    /// The MS level of each scan of its (first) MS run.
    pub levels: Vec<u8>,
    pub bytes: Vec<u8>,
}

const LOW: f64 = 100.0;
const HIGH: f64 = 1500.0;
const CAL: Orbitrap = Orbitrap {
    a: 0.0,
    b: 4.0e12,
    c: 1.0e15,
};
const LUMOS: Instrument<'static> = Instrument::Ms([
    "Orbitrap Fusion Lumos",
    "Orbitrap Fusion Lumos",
    "SN00001",
    "3.4",
    "1.0",
]);
const ECLIPSE: Instrument<'static> = Instrument::Ms([
    "Orbitrap Eclipse",
    "Orbitrap Eclipse",
    "SN00002",
    "4.0",
    "1.0",
]);
const ASTRAL: Instrument<'static> = Instrument::Ms([
    "Orbitrap Astral",
    "Orbitrap Astral",
    "SN00003",
    "1.0",
    "1.0",
]);

/// How the scan events of a run are written.
#[derive(Clone, Copy)]
enum Events {
    V64,
    Fixed,
    Counted,
    Described,
}

/// Centroids `(m/z, intensity)` of a scan: `n` peaks from `from`, 1.25 apart.
fn centroids(from: f32, n: usize) -> Vec<(f32, f32)> {
    (0..n)
        .map(|i| (from + 1.25 * i as f32, 1000.0 + 250.0 * i as f32))
        .collect()
}

fn noise() -> Vec<[f32; 3]> {
    vec![[200.0, 50.0, 5.0], [800.0, 60.0, 6.0], [1400.0, 70.0, 7.0]]
}

fn centroided(low: f64, high: f64, peaks: Vec<(f32, f32)>) -> FtPacket {
    FtPacket {
        low: low as f32,
        high: high as f32,
        resolutions: vec![30_000.0; peaks.len()],
        centroids: peaks,
        noise: noise(),
        ..FtPacket::default()
    }
}

/// A profile full scan: three peaks of five points with their apex at an exact m/z, and the centroids at the apexes.
fn profile_scan(shift: f64) -> FtPacket {
    let grid = Profile {
        first: CAL.freq(LOW),
        step: -0.2,
        bins: 1_000_000,
        layout: LAYOUT,
        chunks: Vec::new(),
    };
    let apex = [
        212.345_678 + shift,
        456.789_012 + shift,
        987.654_321 + shift,
    ];
    let shape = vec![10.0, 400.0, 1000.0, 400.0, 10.0];
    let chunks = apex
        .iter()
        .map(|&m| grid.chunk_at(&CAL, m, 2, shape.clone()))
        .collect();
    FtPacket {
        low: LOW as f32,
        high: HIGH as f32,
        profile: Some(Profile { chunks, ..grid }),
        centroids: apex.iter().map(|&m| (m as f32, 1000.0)).collect(),
        resolutions: vec![60_000.0; 3],
        noise: noise(),
        ..FtPacket::default()
    }
}

/// An ion-trap full scan whose profile stores its zeros, over several disk blocks (packet kind 19): a healthy run with zeroed blocks.
pub fn long_trap_profile() -> SetFile {
    let mut long = profile_scan(0.0);
    (long.centroids, long.resolutions, long.noise) = (Vec::new(), Vec::new(), Vec::new());
    if let Some(p) = &mut long.profile {
        p.chunks = vec![p.chunk_at(&CAL, 300.0, 3000, vec![0.0; 6000])];
    }
    let scans = [(long, full(true)), (profile_scan(0.5), full(true))];
    file("long_trap.raw", "a trap profile", EXPLORIS, &scans, |_| {})
}

/// A full scan whose one profile chunk fills several disk blocks, then an ordinary one (not in [`files`]: for the tests of a zeroed block).
pub fn long_profile() -> SetFile {
    let mut long = profile_scan(0.0);
    if let Some(p) = &mut long.profile {
        let values = (0..6000).map(|i| 1.0 + (i % 97) as f32).collect();
        p.chunks = vec![p.chunk_at(&CAL, 300.0, 3000, values)];
    }
    let scans = [(long, full(true)), (profile_scan(0.5), full(true))];
    file(
        "long_profile.raw",
        "a long profile",
        EXPLORIS,
        &scans,
        |_| {},
    )
}

fn full(profile: bool) -> Event {
    let mut e = Event::ftms_full(profile, LOW, HIGH, CAL.b);
    e.coefficients = CAL.coefficients();
    e
}

fn hcd(mz: f64) -> Event {
    let mut e = Event::ftms_ms2(mz, LOW, mz + 10.0, CAL.b);
    e.coefficients = CAL.coefficients();
    e.precursors[0].flag = 11;
    e
}

/// An ion-trap scan: peaks only.
fn trap(low: f64, high: f64, peaks: Vec<(f32, f32)>) -> FtPacket {
    FtPacket {
        low: low as f32,
        high: high as f32,
        centroids: peaks,
        ..FtPacket::default()
    }
}

/// Writes one MS run of `scans`, its events written as `events`.
fn ms_run(
    f: &mut RawWriter<Cursor<Vec<u8>>>,
    instrument: Instrument<'_>,
    events: Events,
    scans: &[(FtPacket, Event)],
) {
    let mut ms = f.ms();
    logs(&mut ms);
    for (k, (p, e)) in scans.iter().enumerate() {
        let (tic, base_intensity, base_mz) = p.stats();
        let row = IndexRow {
            rt: 0.01 * (k + 1) as f64,
            tic,
            base_intensity,
            base_mz,
            low: e.low,
            high: e.high,
            event_number: NO_METHOD_EVENT,
            index_offset: None,
        };
        ms.scan(&p.bytes(), row).expect("memory");
    }
    let mut master = 0;
    let trailers: Vec<Vec<u8>> = scans
        .iter()
        .enumerate()
        .map(|(k, (_, e))| {
            if e.level <= 1 {
                master = k + 1;
            }
            trailer_record(e.level, master)
        })
        .collect();
    let schema = TRAILER.map(|(t, label)| (t, label.to_string()));
    let tail = MsTail {
        schema: &schema,
        instrument,
        times: (0.01, 0.01 * scans.len() as f64),
        mass: (LOW, HIGH),
    };
    let event = |k: usize| {
        let e = &scans[k].1;
        match events {
            Events::V64 => e.v64(),
            Events::Fixed => e.v66(),
            Events::Counted => e.v66_counted(),
            Events::Described => e.v66_described(if e.level > 1 { "target" } else { "" }),
        }
    };
    ms.finish(&tail, event, |k| trailers[k].clone())
        .expect("memory");
}

/// A set file of one MS run; `then` adds controllers after it.
fn file(
    name: &'static str,
    what: &'static str,
    (version, instrument, events): (u32, Instrument<'_>, Events),
    scans: &[(FtPacket, Event)],
    then: impl FnOnce(&mut RawWriter<Cursor<Vec<u8>>>),
) -> SetFile {
    let mut f = RawWriter::memory(version, "synthetic");
    ms_run(&mut f, instrument, events, scans);
    then(&mut f);
    SetFile {
        name,
        what,
        levels: scans.iter().map(|s| s.1.level).collect(),
        bytes: f.bytes_with(None, Checksum::Right),
    }
}

const EXPLORIS: (u32, Instrument<'static>, Events) = (66, Instrument::EXPLORIS, Events::Fixed);

/// Two DDA cycles: a profile full scan and two centroided HCD MS2.
fn dda() -> Vec<(FtPacket, Event)> {
    (0..2)
        .flat_map(|c| {
            let s = c as f64 * 0.5;
            [
                (profile_scan(s), full(true)),
                (
                    centroided(LOW, 466.8, centroids(150.0, 4)),
                    hcd(456.789 + s),
                ),
                (
                    centroided(LOW, 222.4, centroids(120.0, 3)),
                    hcd(212.346 + s),
                ),
            ]
        })
        .collect()
}

fn dda_file() -> SetFile {
    let what = "profile MS1 with peaks at exact m/z, centroided HCD MS2, fixed 288-byte events";
    file("exploris_dda_v66.raw", what, EXPLORIS, &dda(), |_| ())
}

fn variants_file() -> SetFile {
    let window = |lo: f32, n: usize| Window {
        low: lo,
        high: lo + 20.0,
        centroids: centroids(lo + 1.0, n),
    };
    let first = window(300.0, 2);
    let sim = FtPacket {
        low: first.low,
        high: first.high,
        centroids: first.centroids,
        windows: vec![window(500.0, 3), window(700.0, 1)],
        ..FtPacket::default()
    };
    let wide = FtPacket {
        low: LOW as f32,
        high: 466.8,
        wide_centroids: vec![(150.123_456_789_01, 500.0), (300.987_654_321_09, 800.0)],
        resolutions: vec![30_000.0; 2],
        noise: noise(),
        ..FtPacket::default()
    };
    let empty = FtPacket {
        low: LOW as f32,
        high: 466.8,
        header_only: true,
        ..FtPacket::default()
    };
    let mut sim_event = full(false);
    sim_event.scan_type = 2;
    (sim_event.low, sim_event.high) = (300.0, 320.0);
    sim_event.more_windows = vec![(500.0, 520.0), (700.0, 720.0)];
    let s = [
        (profile_scan(0.0), full(true)),
        (sim, sim_event),
        (wide, hcd(456.789)),
        (empty, hcd(456.789)),
    ];
    let what = "SIM of three windows, f64 centroids, an MS2 with only its packet header";
    file("exploris_variants_v66.raw", what, EXPLORIS, &s, |_| ())
}

fn astral_file() -> SetFile {
    let mut astral = hcd(456.789);
    astral.analyzer = 7;
    let s = [
        (profile_scan(0.0), full(true)),
        (centroided(LOW, 466.8, centroids(150.0, 5)), astral),
    ];
    let what = "Orbitrap MS1 and an Astral (ASTMS) MS2";
    file(
        "astral_v66.raw",
        what,
        (66, ASTRAL, Events::Fixed),
        &s,
        |_| (),
    )
}

fn ms3_file() -> SetFile {
    let s = [
        (centroided(LOW, HIGH, centroids(500.0, 3)), full(false)),
        (
            trap(135.0, 1010.0, centroids(200.0, 4)),
            Event::itms_msn(&[502.5], 135.0, 1010.0),
        ),
        (
            trap(85.0, 650.0, centroids(150.0, 3)),
            Event::itms_msn(&[502.5, 320.5], 85.0, 650.0),
        ),
    ];
    let what = "ion-trap CID MS2 and MS3 chain, counted events (96 + 56 bytes per reaction)";
    file(
        "lumos_ms3_v66.raw",
        what,
        (66, LUMOS, Events::Counted),
        &s,
        |_| (),
    )
}

fn tribrid_file() -> SetFile {
    let mut ms3 = hcd(403.75);
    ms3.level = 3;
    ms3.precursors.push(Precursor {
        mz: 301.25,
        ..ms3.precursors[0]
    });
    let s = [
        (centroided(LOW, HIGH, centroids(400.0, 3)), full(false)),
        (centroided(LOW, 412.5, centroids(150.0, 3)), hcd(402.5)),
        (centroided(LOW, 413.75, centroids(160.0, 2)), ms3),
    ];
    let what = "tribrid events: 232-byte survey, 288-byte MS2, 344-byte MS3";
    file(
        "eclipse_tribrid_v66.raw",
        what,
        (66, ECLIPSE, Events::Counted),
        &s,
        |_| (),
    )
}

fn faims_file() -> SetFile {
    let faims = |mut e: Event| {
        e.voltages = vec![-45.0];
        e.compensation = true;
        e
    };
    let s = [
        (
            centroided(LOW, HIGH, centroids(450.0, 3)),
            faims(full(false)),
        ),
        (
            centroided(LOW, 462.5, centroids(150.0, 3)),
            faims(hcd(452.5)),
        ),
        (
            centroided(LOW, HIGH, centroids(450.0, 3)),
            faims(full(false)),
        ),
    ];
    let what = "FAIMS compensation voltage, described events of several lengths";
    file(
        "eclipse_faims_v66.raw",
        what,
        (66, ECLIPSE, Events::Described),
        &s,
        |_| (),
    )
}

fn v64_file() -> SetFile {
    let s: Vec<_> = dda()
        .into_iter()
        .map(|(p, mut e)| {
            e.profile = false;
            (FtPacket { profile: None, ..p }, e)
        })
        .collect();
    let what = "version 64: 80-byte index entries, events as long as they hold";
    file("fusion_v64.raw", what, (64, LUMOS, Events::V64), &s, |_| ())
}

fn uv_file() -> SetFile {
    let peak = |i: usize| (-(i as f64 - 30.0).powi(2) / 40.0).exp() * 500.0;
    let uv: Vec<(f64, f64)> = (0..60).map(|i| (0.001 * i as f64, peak(i))).collect();
    let uv2: Vec<(f64, f64)> = uv.iter().map(|&(t, y)| (t, 0.5 * y)).collect();
    file(
        "exploris_uv_v66.raw",
        "MS run and two UV channels",
        EXPLORIS,
        &dda(),
        |f| {
            for (name, label, points) in [
                ("UV_VIS_1", "UV_VIS_1 mAU", &uv),
                ("UV_VIS_2", "UV_VIS_2 mAU", &uv2),
            ] {
                let instrument =
                    Instrument::analog(name, "Thermo.Vanquish.DAD", "VF-D11-A", "SN-UV", label);
                let a = Analog {
                    points,
                    with_times: true,
                    instrument,
                    mass: (0.0, 0.0),
                };
                f.analog(&a).expect("memory");
            }
        },
    )
}

/// A band of absorbance in the middle of a small diode-array field.
fn pda_file() -> SetFile {
    let times: Vec<f64> = (0..20).map(|k| 0.003 * f64::from(k)).collect();
    let near = |i: i32, top: i32| (8 - (i - top).abs()).max(0);
    let row = |k: i32| (0..21).map(|j| 1000 * near(k, 10) * near(j, 12)).collect();
    let rows: Vec<Vec<i32>> = (0..20).map(row).collect();
    let (name, what) = ("exploris_pda_v66.raw", "MS run and a diode array");
    file(name, what, EXPLORIS, &dda(), |f| {
        let nm = (200.0, 300.0, 5.0);
        let (times, rows) = (&times, &rows);
        f.pda(&Pda { times, nm, rows }).expect("memory");
    })
}

fn two_ms_file() -> SetFile {
    let s = dda();
    file(
        "exploris_two_ms_v66.raw",
        "two MS controllers",
        EXPLORIS,
        &s,
        |f| ms_run(f, Instrument::EXPLORIS, Events::Fixed, &s),
    )
}

/// Eight SRM scans of one precursor and three products, as a TSQ Vantage writes them.
fn tsq_file() -> SetFile {
    const PRODUCTS: [f64; 3] = [152.1, 210.2, 305.3];
    let mut f = RawWriter::memory(63, "synthetic");
    let mut ms = f.ms();
    logs(&mut ms);
    let n = 8;
    for k in 0..n {
        let peaks: Vec<(f32, f32)> = PRODUCTS
            .iter()
            .enumerate()
            .map(|(i, &m)| (m as f32, (100 * (k + 1) * (i + 1)) as f32))
            .collect();
        let row = IndexRow {
            rt: 0.01 * (k + 1) as f64,
            tic: peaks.iter().map(|p| f64::from(p.1)).sum(),
            base_intensity: peaks[2].1.into(),
            base_mz: peaks[2].0.into(),
            low: PRODUCTS[0] - 0.002,
            high: PRODUCTS[2] + 0.002,
            event_number: NO_METHOD_EVENT,
            index_offset: None,
        };
        ms.flat_scan(&FlatPeaks(peaks), row).expect("memory");
    }
    let schema = [(8, "Micro Scan Count:".to_string())];
    let tail = MsTail {
        schema: &schema,
        instrument: Instrument::Ms(["TSQ", "TSQ Vantage", "SN00003", "2.3", "1.0"]),
        times: (0.01, 0.01 * n as f64),
        mass: (PRODUCTS[0], PRODUCTS[2]),
    };
    let event = Event::srm(456.7, 20.0, &PRODUCTS.map(|m| (m - 0.002, m + 0.002)));
    ms.finish(
        &tail,
        |_| event.quadrupole(63),
        |_| 1u32.to_le_bytes().to_vec(),
    )
    .expect("memory");
    SetFile {
        name: "tsq_v63.raw",
        what: "TSQ version 63: flat peak lists, one SRM event a scan",
        levels: vec![2; n],
        bytes: f.bytes_with(None, Checksum::Right),
    }
}

/// Every file of the set.
pub fn files() -> Vec<SetFile> {
    vec![
        dda_file(),
        variants_file(),
        astral_file(),
        ms3_file(),
        tribrid_file(),
        faims_file(),
        v64_file(),
        uv_file(),
        pda_file(),
        two_ms_file(),
        tsq_file(),
        crate::first::lcq_first_file(),
        crate::trap::lcq_file(47),
        crate::trap::lcq_file(62),
    ]
}
