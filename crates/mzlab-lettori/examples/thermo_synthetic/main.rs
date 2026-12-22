//! A synthetic Orbitrap `.raw` (format v66, invented numbers) of any size, for the speed benches of the Thermo reader: MS1 scans in profile with the
//! centroid list, resolutions and noise nodes (`FTMS + p`), each followed by `--ms2` dependent HCD scans with centroids only (`FTMS + c`), a scan trailer
//! of `--trailer` bytes per scan; with `--dda` the precursors are the most intense centroids of the survey scan (top N), else random m/z. The layout (uniform events of 288 bytes,
//! the head checksum) is the one of `mzlab-rawsynth`; this example only makes the scans. Written as a stream (memory grows with the scan count only).
//! `cargo run --profile cli -p mzlab-lettori --features thermo --example thermo_synthetic -- OUT.raw [--scans N] [--peaks P] [--bins B] [--ms2 K] [--ms2-peaks Q] [--trailer T] [--seed S] [--dda] [--all-ms2] [--charges]` (`--all-ms2`: every scan an MS2, no MS1 at all; `--charges`: the peaks of an MS2 carry the charges 0, 1, 2, 3, 0, ... of the instrument)

use mzlab_rawsynth::{Checksum, Event, IndexRow, Instrument, MsTail, RawWriter};
use std::fs::OpenOptions;

/// m/z = B / f² (Orbitrap coefficients 5: A, B, C at 2..4).
const B_COEF: f64 = 4.0e12;
const LOW: f64 = 100.0;
const HIGH: f64 = 1500.0;
/// Frequency step of a profile bin (Hz): about 0.0005 m/z at m/z 200.
const DF: f64 = 0.177;

mod packets;
use packets::{ms1, ms2, Rng};

struct Opt {
    out: String,
    scans: u32,
    peaks: u32,
    bins: u32,
    ms2: u32,
    ms2_peaks: u32,
    trailer: u32,
    seed: u64,
    dda: bool,
    all_ms2: bool,
    charges: bool,
}

fn args() -> Opt {
    let mut a = std::env::args().skip(1);
    let mut o = Opt {
        out: String::new(),
        scans: 2000,
        peaks: 2000,
        bins: 16,
        ms2: 0,
        ms2_peaks: 200,
        trailer: 600,
        seed: 1,
        dda: false,
        all_ms2: false,
        charges: false,
    };
    while let Some(x) = a.next() {
        let mut num = || {
            a.next()
                .and_then(|v| v.parse::<u64>().ok())
                .expect("number after the option")
        };
        match x.as_str() {
            "--scans" => o.scans = num() as u32,
            "--peaks" => o.peaks = num() as u32,
            "--bins" => o.bins = num() as u32,
            "--ms2" => o.ms2 = num() as u32,
            "--ms2-peaks" => o.ms2_peaks = num() as u32,
            "--trailer" => o.trailer = num() as u32,
            "--seed" => o.seed = num(),
            "--dda" => o.dda = true,
            "--all-ms2" => o.all_ms2 = true,
            "--charges" => o.charges = true,
            _ if !x.starts_with("--") => o.out = x,
            _ => panic!("unknown option {x}"),
        }
    }
    assert!(
        !o.out.is_empty(),
        "usage: thermo_synthetic OUT.raw [--scans N] ..."
    );
    o
}

/// The trailer schema: the fields the reader names, then Float32 fillers up to `size` bytes per record.
fn trailer_fields(size: u32) -> Vec<(u32, &'static str, String)> {
    let mut f: Vec<(u32, &'static str, String)> = vec![
        (0x8, "", "Charge State:".into()),
        (0xB, "", "Monoisotopic M/Z:".into()),
        (0xA, "", "Ion Injection Time (ms):".into()),
        (0x8, "", "Master Scan Number:".into()),
        (0xA, "", "MS2 Isolation Width:".into()),
        (0x8, "", "FT Resolution:".into()),
        (0xA, "", "Elapsed Scan Time (sec):".into()),
    ];
    let used: u32 = 4 + 8 + 4 + 4 + 4 + 4 + 4;
    for k in 0..size.saturating_sub(used) / 4 {
        f.push((0xA, "", format!("Filler {k}:")));
    }
    f
}

/// What the events and the trailer need of a written scan.
struct Row {
    ms2: bool,
    precursor: f64,
}

/// The scans, written as they are made.
fn packets<W: std::io::Read + std::io::Write + std::io::Seek>(
    o: &Opt,
    rng: &mut Rng,
    f: &mut RawWriter<W>,
) -> std::io::Result<(Vec<Row>, u64)> {
    let mut rows: Vec<Row> = Vec::with_capacity(o.scans as usize);
    let mut ms = f.ms();
    let mut last_base = 500.0;
    let mut top: Vec<f64> = Vec::new();
    for k in 0..o.scans {
        let s = if !o.all_ms2 && k.is_multiple_of(o.ms2 + 1) {
            let s = ms1(o, rng);
            last_base = s.base_mz.max(LOW + 50.0);
            let mut c = s.cents.clone();
            c.sort_by(|a, b| b.1.total_cmp(&a.1));
            top = c.iter().map(|x| f64::from(x.0)).collect();
            s
        } else if o.dda && !top.is_empty() {
            let r = (k % (o.ms2 + 1) - 1) as usize;
            ms2(o, rng, top[r % top.len()])
        } else {
            let p = LOW + 50.0 + (last_base - LOW - 50.0) * rng.unit();
            ms2(o, rng, p.max(LOW + 50.0))
        };
        // event number in the cycle (1 = MS1)
        let cycle = if o.all_ms2 { 1 } else { k % (o.ms2 + 1) };
        let row = IndexRow {
            rt: 0.002 * f64::from(k),
            tic: s.tic,
            base_intensity: s.base_int,
            base_mz: s.base_mz,
            low: LOW,
            high: if s.ms2 { s.precursor + 10.0 } else { HIGH },
            event_number: cycle as u16 + 1,
            index_offset: None,
        };
        ms.scan(&s.bytes, row)?;
        rows.push(Row {
            ms2: s.ms2,
            precursor: s.precursor,
        });
    }
    let data_bytes = ms.data_bytes();
    let end_time = 0.002 * f64::from(o.scans.saturating_sub(1));
    let fields = trailer_fields(o.trailer);
    let schema: Vec<(u32, String)> = fields.iter().map(|(t, _, l)| (*t, l.clone())).collect();
    let rec_size = 4 + 8 + 4 + 4 + 4 + 4 + 4 + 4 * (fields.len() - 7);
    let tail = MsTail {
        schema: &schema,
        instrument: Instrument::EXPLORIS,
        times: (0.0, end_time),
        mass: (LOW, HIGH),
    };
    let event = |k: usize| {
        let e = &rows[k];
        if e.ms2 {
            Event::ftms_ms2(e.precursor, LOW, e.precursor + 10.0, B_COEF).v66()
        } else {
            Event::ftms_full(true, LOW, HIGH, B_COEF).v66()
        }
    };
    let mut master = 1u32;
    let trailer = |k: usize| {
        if !rows[k].ms2 {
            master = k as u32 + 1;
        }
        trailer_record(&rows[k], master, rec_size)
    };
    ms.finish(&tail, event, trailer)?;
    Ok((rows, data_bytes))
}

/// The trailer record of a row; `master`: the number of the MS1 it depends on.
fn trailer_record(e: &Row, master: u32, size: usize) -> Vec<u8> {
    let mut b = Vec::with_capacity(size);
    b.extend((if e.ms2 { 2u32 } else { 0 }).to_le_bytes());
    b.extend((if e.ms2 { e.precursor } else { 0.0 }).to_le_bytes());
    b.extend((if e.ms2 { 22.0f32 } else { 3.5 }).to_le_bytes());
    b.extend((if e.ms2 { master } else { 0 }).to_le_bytes());
    b.extend((if e.ms2 { 1.4f32 } else { 0.0 }).to_le_bytes());
    b.extend((if e.ms2 { 30_000u32 } else { 120_000 }).to_le_bytes());
    b.extend(0.25f32.to_le_bytes());
    b.resize(size, 0);
    b
}

fn main() -> std::io::Result<()> {
    let o = args();
    let mut rng = Rng(o.seed);
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(true)
        .open(&o.out)?;
    let mut f = RawWriter::new(file, 66, "synthetic")?;
    let (_, offset) = packets(&o, &mut rng, &mut f)?;
    let len = f.position();
    f.finish(None, Checksum::Right)?;
    println!(
        "{{\"out\":{:?},\"bytes\":{len},\"scans\":{},\"data_bytes\":{offset}}}",
        o.out, o.scans
    );
    Ok(())
}
