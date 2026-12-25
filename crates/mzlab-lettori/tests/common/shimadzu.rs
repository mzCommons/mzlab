//! Synthetic Shimadzu containers for the tests: invented numbers, written the way the real files lay them out (docs/agenti/shimadzu.md).
#![allow(dead_code)]

use super::ole::ole;
use std::io::Write;

fn u16s(v: &[u16]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}
fn u32s(v: &[u32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}
fn u64s(v: &[u64]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

/// A `File Property` of a `.qgd` with invented text; `operator` is a made-up identity the tests look for.
pub fn file_property() -> Vec<u8> {
    let mut b = vec![0u8; 2000];
    let mut put = |at: usize, s: &str| b[at..at + s.len()].copy_from_slice(s.as_bytes());
    put(4, "1.0");
    put(20, "operatorXyz");
    put(148, "4.53");
    put(204, "sample A");
    put(300, "operatorXyz");
    put(580, "C:\\Users\\personQ\\data\\run1.qgd");
    // 2021-03-04T05:06:07
    let ft = (1_614_834_367u64 + 11_644_473_600) * 10_000_000;
    b[52..60].copy_from_slice(&ft.to_le_bytes());
    b[508..516].copy_from_slice(&ft.to_le_bytes());
    b
}

/// A `.qgd` record: width of an intensity, SIM, points.
type GcRecord<'a> = (u16, bool, &'a [(u16, u64)]);

/// The records as the stream and its index: `kind` and the point count are at 20 in a full scan and at 24 in a SIM record.
fn scans(weights: &[GcRecord]) -> (Vec<u8>, Vec<u32>) {
    let mut raw = Vec::new();
    let mut off = Vec::new();
    for (w, sim, pts) in weights {
        off.push(raw.len() as u32);
        let mut r = vec![0u8; 32];
        let at = if *sim { 24 } else { 20 };
        r[at..at + 2].copy_from_slice(&w.to_le_bytes());
        r[at + 2..at + 4].copy_from_slice(&(pts.len() as u16).to_le_bytes());
        for (mz, y) in *pts {
            r.extend_from_slice(&mz.to_le_bytes());
            r.extend_from_slice(&y.to_le_bytes()[..usize::from(*w)]);
        }
        raw.extend(r);
    }
    (raw, off)
}

/// A `.qgd` of `n` EI scans of m/z 50–51 (x20 in the file) and a SIM of three ions repeated in the last five.
pub fn qgd(n: usize) -> Vec<u8> {
    qgd_with(n, false)
}

/// `qgd` with the raw stream written after the index streams (`raw_last`): a copy cut inside the raw stream keeps its index.
pub fn qgd_with(n: usize, raw_last: bool) -> Vec<u8> {
    qgd_order(n, if raw_last { 2 } else { 0 })
}

/// `qgd` with `Spectrum Index` written after the raw stream, the times and the TIC (`index_last`): a copy cut inside it keeps every record.
pub fn qgd_index_last(n: usize) -> Vec<u8> {
    qgd_order(n, 1)
}

/// The layout: 0 raw before the index streams, 1 index after all others, 2 raw after the index streams.
fn qgd_order(n: usize, layout: u8) -> Vec<u8> {
    let sim: &[(u16, u64)] = &[(1000, 10), (1500, 20), (2000, 30)];
    let spec: Vec<Vec<(u16, u64)>> = (0..n)
        .map(|i| {
            vec![
                (1000, 100 + i as u64),
                (1020, 7),
                (1100, 3000 + i as u64),
                (1200 + i as u16, 1),
            ]
        })
        .collect();
    let mut def: Vec<GcRecord> = spec.iter().map(|s| (2u16, false, s.as_slice())).collect();
    def.extend((0..5).map(|_| (2u16, true, sim)));
    let (raw, off) = scans(&def);
    let tic: Vec<u64> = spec
        .iter()
        .map(|s| s.iter().map(|p| p.1).sum())
        .chain((0..5).map(|_| 60))
        .collect();
    let m = def.len();
    let mut streams = vec![
        ("File Property", file_property()),
        (
            "GCMS Configuration/System",
            b"Shimadzu GCMS-QP2010 Ultra\0".to_vec(),
        ),
        ("GCMS Raw Data/Spectrum Index", u32s(&off)),
        (
            "GCMS Raw Data/Retention Time",
            u32s(&(0..m as u32).map(|i| 1000 + 500 * i).collect::<Vec<_>>()),
        ),
        ("GCMS Raw Data/TIC Data", u64s(&tic)),
    ];
    let at = if layout == 2 { streams.len() } else { 2 };
    streams.insert(at, ("GCMS Raw Data/MS Raw Data", raw));
    if layout == 1 {
        let i = streams.remove(
            streams
                .iter()
                .position(|s| s.0.ends_with("Spectrum Index"))
                .unwrap(),
        );
        streams.push(i);
    }
    ole(&streams)
}

/// A `.qgd` with a firmware in `Status` and, where given, an instrument name in a stream of `GCMS Configuration`.
pub fn qgd_named(configuration: Option<(&str, &str)>, firmware: &str) -> Vec<u8> {
    let scan: &[(u16, u64)] = &[(1010, 40), (1230, 700)];
    let (raw, off) = scans(&[(2u16, false, scan)]);
    let text = |t: &str| [&[1u8, 0, 2, 0][..], t.as_bytes(), &[0; 8]].concat();
    let stream = configuration.map(|(s, _)| format!("GCMS Configuration/{s}"));
    let mut streams = vec![
        ("GCMS Raw Data/MS Raw Data", raw),
        ("GCMS Raw Data/Status", text(firmware)),
        ("GCMS Raw Data/Spectrum Index", u32s(&off)),
        ("GCMS Raw Data/Retention Time", u32s(&[1000])),
        ("GCMS Raw Data/TIC Data", u64s(&[740])),
    ];
    if let (Some(name), Some((_, model))) = (&stream, configuration) {
        streams.push((name, text(model)));
    }
    ole(&streams)
}

/// A `.qgd` of a Scan/SIM method: `n` times a full scan and a SIM record at the same time, the scans of few ions with one m/z list. The SIM record has an unused
/// channel (m/z 0).
pub fn qgd_scan_sim(n: usize) -> Vec<u8> {
    let full: &[(u16, u64)] = &[(1010, 40), (1230, 700), (1810, 5)];
    let sim: &[(u16, u64)] = &[(0, 0), (1230, 900), (1810, 8)];
    let def: Vec<_> = (0..n)
        .flat_map(|_| [(2u16, false, full), (2u16, true, sim)])
        .collect();
    let (raw, off) = scans(&def);
    let m = 2 * n as u32;
    ole(&[
        ("GCMS Raw Data/MS Raw Data", raw),
        ("GCMS Raw Data/Spectrum Index", u32s(&off)),
        (
            "GCMS Raw Data/Retention Time",
            u32s(&(0..m).map(|i| 1000 + 500 * (i / 2)).collect::<Vec<_>>()),
        ),
        (
            "GCMS Raw Data/TIC Data",
            u64s(
                &(0..m)
                    .map(|i| [745, 908][i as usize % 2])
                    .collect::<Vec<_>>(),
            ),
        ),
    ])
}

/// A `.qgd` of MRM records (kind 101: 4-byte intensities whose top bit is a mark): one transition of 70,000 counts in each of `n` records.
pub fn qgd_mrm_wide(n: usize) -> Vec<u8> {
    let mut r = vec![0u8; 32];
    r[24..26].copy_from_slice(&101u16.to_le_bytes());
    r[26..28].copy_from_slice(&1u16.to_le_bytes());
    r.extend(u16s(&[4000, 2000]));
    r.extend((70_000u32 | 1 << 31).to_le_bytes());
    let off: Vec<u32> = (0..n).map(|i| (i * r.len()) as u32).collect();
    ole(&[
        ("GCMS Raw Data/MS Raw Data", r.repeat(n)),
        ("GCMS Raw Data/Spectrum Index", u32s(&off)),
        (
            "GCMS Raw Data/Retention Time",
            u32s(&(0..n as u32).map(|i| 600 * i).collect::<Vec<_>>()),
        ),
        ("GCMS Raw Data/TIC Data", u64s(&vec![70_000; n])),
    ])
}

/// A `.qgd` of MRM records (kind 102): two transitions in each of `n` records.
pub fn qgd_mrm(n: usize) -> Vec<u8> {
    let mut raw = Vec::new();
    let mut off = Vec::new();
    for i in 0..n {
        off.push(raw.len() as u32);
        let mut r = vec![0u8; 32];
        r[24..26].copy_from_slice(&102u16.to_le_bytes());
        r[26..28].copy_from_slice(&2u16.to_le_bytes());
        for (q1, q3, y) in [(4000u16, 2000u16, 10 + i as u16), (4000, 2400, 20)] {
            r.extend(u16s(&[q1, q3, y]));
        }
        raw.extend(r);
    }
    let tic = vec![30u64; n];
    ole(&[
        ("GCMS Raw Data/MS Raw Data", raw),
        ("GCMS Raw Data/Spectrum Index", u32s(&off)),
        (
            "GCMS Raw Data/Retention Time",
            u32s(&(0..n as u32).map(|i| 600 * i).collect::<Vec<_>>()),
        ),
        ("GCMS Raw Data/TIC Data", u64s(&tic)),
    ])
}

/// An LCMS-2020 `.lcd`: `n` scans of event 0 (a scan) then `n` of event 1 (three ions, SIM).
pub fn lcd2020(n: usize) -> Vec<u8> {
    lcd2020_with(n, Vec::new())
}

/// The same run with more streams.
pub fn lcd2020_with(n: usize, more: Vec<(&str, Vec<u8>)>) -> Vec<u8> {
    let mut raw = Vec::new();
    let mut off = Vec::new();
    let mut tic = Vec::new();
    for i in 0..2 * n {
        off.push(raw.len() as u32);
        let sim = i >= n;
        let pts: Vec<(u16, u32)> = if sim {
            vec![(6000, 5), (6400, 6), (7000, 7)]
        } else {
            (0..8)
                .map(|j| (2000 + 100 * j, 10 * (j as u32 + 1) + i as u32))
                .collect()
        };
        let mut r = vec![0u8; 64];
        r[8..10].copy_from_slice(&u16::from(sim).to_le_bytes());
        r[52..54].copy_from_slice(&4u16.to_le_bytes());
        r[54..56].copy_from_slice(&(pts.len() as u16).to_le_bytes());
        for (mz, y) in &pts {
            r.extend(u16s(&[*mz]));
            r.extend(y.to_le_bytes());
        }
        tic.push(pts.iter().map(|p| u64::from(p.1)).sum::<u64>());
        raw.extend(r);
    }
    let m = 2 * n as u32;
    let mut all = vec![
        ("Mass Raw Data/MS Raw Data", raw),
        ("Mass Raw Data/Spectrum Index", u32s(&off)),
        (
            "Mass Raw Data/Retention Time",
            u32s(&(0..m).map(|i| 300 * i).collect::<Vec<_>>()),
        ),
        ("Mass Raw Data/TIC Data", u64s(&tic)),
        ("LSS Raw Data/x", vec![1, 2, 3]),
    ];
    all.extend(more);
    ole(&all)
}

fn tlm_record(event: u32, neg: bool, pts: &[(u32, u32, u32)]) -> Vec<u8> {
    let mut r = vec![0u8; 44];
    r[8..12].copy_from_slice(&event.to_le_bytes());
    // the byte at 33 is set on both polarities in some files
    r[33] = 0xc0;
    r[36] = u8::from(neg);
    r[40..44].copy_from_slice(&(pts.len() as u32).to_le_bytes());
    for (a, b, y) in pts {
        r.extend(u32s(&[*a, *b, *y]));
    }
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
    z.write_all(&r).unwrap();
    let z = z.finish().unwrap();
    let mut out = u32s(&[0xffff_ffff, r.len() as u32, z.len() as u32]);
    out.extend(z);
    out
}

/// A triple-quadrupole `.lcd`: `n` records with two MRM transitions (m/z 176.1 > 159.1 and 200.5 > 100.2).
pub fn lcd_tlm(n: usize) -> Vec<u8> {
    lcd_tlm_more(n, &[])
}

/// The same with the configuration of an LCMS-8040: the family in `GUM.CONFIG`, `port` as the name of what is on the USB port.
pub fn lcd_tlm_named(port: &str) -> Vec<u8> {
    let wide = |t: &str| {
        t.encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect::<Vec<u8>>()
    };
    let system = format!(
        "<IN>LCMS-8000-lab</IN>&lt;USBSN&gt;1&lt;/USBSN&gt;&lt;USBPN&gt;{port}&lt;/USBPN&gt;"
    );
    lcd_tlm_more(
        2,
        &[
            (
                "GUMM_Information/ShimadzuLCMS3030.1/GUM.CONFIG",
                wide("<SN>LCMS-3030</SN>"),
            ),
            (
                "GUMM_Information/GUMMSubStg/SystemInformation",
                wide(&system),
            ),
        ],
    )
}

fn lcd_tlm_more(n: usize, more: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut raw = Vec::new();
    let mut idx = Vec::new();
    for i in 0..n {
        idx.extend(u32s(&[0, i as u32, raw.len() as u32, 0, 0, 0]));
        raw.extend(tlm_record(
            1,
            false,
            &[(17610, 15910, 50 + i as u32), (20050, 10020, 7)],
        ));
    }
    let mut streams = vec![
        ("TLM Raw Data/MS Raw Data", raw),
        ("TLM Raw Data/Spectrum Index", idx),
        (
            "TLM Raw Data/Retention Time",
            u32s(&(0..n as u32).map(|i| 600 * i).collect::<Vec<_>>()),
        ),
        ("TLM Raw Data/TIC Data", u64s(&vec![57u64; n])),
    ];
    streams.extend(more.iter().cloned());
    ole(&streams)
}

/// A triple-quadrupole `.lcd` of three records with two transitions, the second record at the ceiling of the detector: the instrument sets the top bit of
/// the counts and the top bit of the TIC.
pub fn lcd_tlm_marked() -> Vec<u8> {
    let (mut raw, mut idx) = (Vec::new(), Vec::new());
    for (i, y) in [900u32, 5000 | 1 << 31, 1100].into_iter().enumerate() {
        idx.extend(u32s(&[0, i as u32, raw.len() as u32, 0, 0, 0]));
        raw.extend(tlm_record(
            1,
            false,
            &[(17610, 15910, y), (20050, 10020, 7)],
        ));
    }
    ole(&[
        ("TLM Raw Data/MS Raw Data", raw),
        ("TLM Raw Data/Spectrum Index", idx),
        ("TLM Raw Data/Retention Time", u32s(&[0, 600, 1200])),
        ("TLM Raw Data/TIC Data", u64s(&[907, 5007 | 1 << 63, 1107])),
    ])
}

/// A triple-quadrupole `.lcd` of `n` cycles of three events that measure one transition (300.1 > 150.2): events 1 and 2 positive (event 1 has it twice, at two
/// collision energies), event 3 negative.
pub fn lcd_tlm_events(n: usize) -> Vec<u8> {
    lcd_tlm_with(n, None)
}

/// The run of `lcd_tlm_events` with the method it was acquired with: the compound of each event, and of each transition (Q3 in ten-thousandths, energy in mV); every dwell time is 12.5 ms.
pub fn lcd_tlm_method(n: usize, events: &[(&str, &[(u32, i32)])]) -> Vec<u8> {
    let block = |size: usize, fields: &[(usize, &[u8])]| {
        let mut b = vec![0u8; size];
        b[..4].copy_from_slice(&(size as u32).to_le_bytes());
        for (at, v) in fields {
            b[*at..*at + v.len()].copy_from_slice(v);
        }
        b
    };
    let mut part = vec![0u8; 260];
    part[254] = events.len() as u8;
    for (name, rows) in events {
        part.extend(block(156, &[(12, name.as_bytes()), (148, &[15])]));
        for (q3, ce) in *rows {
            let ions = u32s(&[3_001_000, *q3]);
            let (dwell, ce) = (u32s(&[125]), ce.to_le_bytes());
            part.extend(block(110, &[(6, &ions), (18, &dwell), (98, &ce)]));
        }
        part.extend(block(16, &[]));
    }
    // the last event leaves out the end of its closing block
    part.truncate(part.len() - 12);
    let hex: String = part.iter().map(|b| format!("{b:02X}")).collect();
    let xml = format!("<UPD ID=\"Mass\"><Val>{}\t1\t{hex}</Val></UPD>", part.len());
    lcd_tlm_with(
        n,
        Some(xml.encode_utf16().flat_map(u16::to_le_bytes).collect()),
    )
}

fn lcd_tlm_with(n: usize, method: Option<Vec<u8>>) -> Vec<u8> {
    let mut raw = Vec::new();
    let mut idx = Vec::new();
    for i in 0..n as u32 {
        let y = |k: u32| 1000 * k + i;
        let one = |k: u32| (30010, 15020, y(k));
        let cycle = [
            tlm_record(1, false, &[one(1), one(2)]),
            tlm_record(2, false, &[one(3)]),
            tlm_record(3, true, &[one(4)]),
        ];
        for r in cycle {
            idx.extend(u32s(&[0, i, raw.len() as u32, 0, 0, 0]));
            raw.extend(r);
        }
    }
    let m = 3 * n;
    let mut members = vec![
        ("TLM Raw Data/MS Raw Data", raw),
        ("TLM Raw Data/Spectrum Index", idx),
        (
            "TLM Raw Data/Retention Time",
            u32s(&(0..m as u32).map(|i| 200 * i).collect::<Vec<_>>()),
        ),
        ("TLM Raw Data/TIC Data", u64s(&vec![9u64; m])),
    ];
    if let Some(m) = method {
        members.push(("GUMM_Information/ShimadzuLCMS3030.1/GUM.METHOD", m));
    }
    ole(&members)
}

/// An LCMS-2020 `.lcd` of four records: a positive scan, a negative one, one whose intensities need 4 bytes (width code 1), and a profile scan.
pub fn lcd2020_kinds() -> Vec<u8> {
    let head = |flags: u8, code: u16, npk: u16, samples: u32| {
        let mut r = vec![0u8; 64];
        r[44] = flags;
        r[52..54].copy_from_slice(&code.to_le_bytes());
        r[54..56].copy_from_slice(&npk.to_le_bytes());
        r[60..64].copy_from_slice(&samples.to_le_bytes());
        r
    };
    let mut raw = Vec::new();
    let mut off = Vec::new();
    for (flags, code, y) in [
        (0x41u8, 2u16, 700u32),
        (0x45, 2, 800),
        (0x41, 1, 90_000_000),
    ] {
        off.push(raw.len() as u32);
        raw.extend(head(flags, code, 2, 0));
        for mz in [4000u16, 5000] {
            raw.extend(u16s(&[mz]));
            raw.extend(&y.to_le_bytes()[..if code == 1 { 4 } else { 2 }]);
        }
    }
    off.push(raw.len() as u32);
    raw.extend(head(0x51, 0, 0, 100));
    raw.extend(vec![1u8; 200]);
    ole(&[
        ("Mass Raw Data/MS Raw Data", raw),
        ("Mass Raw Data/Spectrum Index", u32s(&off)),
        ("Mass Raw Data/Retention Time", u32s(&[0, 300, 600, 900])),
        (
            "Mass Raw Data/TIC Data",
            u64s(&[1400, 1600, 180_000_000, 257]),
        ),
    ])
}

/// The decompressed body `r` as a record of `TLM Raw Data`.
fn tlm_packed(r: &[u8]) -> Vec<u8> {
    let mut e = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    e.write_all(r).unwrap();
    let z = e.finish().unwrap();
    let mut out = u32s(&[0xffff_ffff, r.len() as u32, z.len() as u32]);
    out.extend(z);
    out
}

/// A triple-quadrupole `.lcd` of `n` cycles, each an MRM record and a scan record of type `kind` (14: product ions of m/z 300.5, Q3 from 49.0 to 50.0, 10 samples).
pub fn lcd_tlm_product(n: usize, kind: u16) -> Vec<u8> {
    let (mut raw, mut idx) = (Vec::new(), Vec::new());
    for i in 0..2 * n as u32 {
        idx.extend(u32s(&[0, i + 1, raw.len() as u32, 0, 0, 0]));
        if i % 2 == 0 {
            raw.extend(tlm_record(1, false, &[(17610, 15910, 50 + i)]));
            continue;
        }
        let mut r = u32s(&[
            0,
            0,
            2,
            i / 2 + 1,
            i,
            0x1_0000 | u32::from(kind),
            0,
            0,
            0,
            1,
        ]);
        r.extend(u32s(&[10, 30050, 30050, 4900, 5000]));
        r.extend(u32s(&[0, 0, 3, 40 + i, 3, 0, 0, 0, 0, 0]));
        raw.extend(tlm_packed(&r));
    }
    let n = 2 * n as u32;
    ole(&[
        ("TLM Raw Data/MS Raw Data", raw),
        ("TLM Raw Data/Spectrum Index", idx),
        (
            "TLM Raw Data/Retention Time",
            u32s(&(0..n).map(|i| 600 * i).collect::<Vec<_>>()),
        ),
        (
            "TLM Raw Data/TIC Data",
            u64s(&(0..n).map(|i| u64::from(46 + i)).collect::<Vec<_>>()),
        ),
    ])
}

/// A triple-quadrupole `.lcd` of `n` index entries: entry 0 has a record of its own after the shared one, every other entry names the same record at offset 0.
pub fn lcd_tlm_shared(n: usize) -> Vec<u8> {
    let mut raw = tlm_record(1, false, &[(17610, 15910, 7)]);
    let own = raw.len() as u32;
    raw.extend(tlm_record(1, false, &[(17610, 15910, 50)]));
    let mut idx = u32s(&[0, 0, own, 0, 0, 0]);
    for i in 1..n {
        idx.extend(u32s(&[0, i as u32, 0, 0, 0, 0]));
    }
    ole(&[
        ("TLM Raw Data/MS Raw Data", raw),
        ("TLM Raw Data/Spectrum Index", idx),
        (
            "TLM Raw Data/Retention Time",
            u32s(&(0..n as u32).map(|i| 600 * i).collect::<Vec<_>>()),
        ),
        ("TLM Raw Data/TIC Data", u64s(&vec![57u64; n])),
    ])
}

/// A Q-TOF `.lcd` (only its storage name matters) and a container with only the PDA part.
pub fn lcd_qtof() -> Vec<u8> {
    ole(&[("QTFL RawData/MS Raw Data", vec![1, 2, 3, 4])])
}
/// A Q-TOF `.lcd` as the instrument writes it: the storages of the other families are there and empty, the spectra are in `QTFL RawData/Profile Data`.
pub fn lcd_qtof_real_layout() -> Vec<u8> {
    ole(&[
        ("Mass Raw Data/MS Raw Data", Vec::new()),
        ("TLM Raw Data/MS Raw Data", Vec::new()),
        ("QTFL RawData/Profile Data", vec![1, 2, 3, 4, 5, 6, 7, 8]),
        ("QTFL RawData/Retention Time", vec![0; 12]),
    ])
}
pub fn lcd_pda_only() -> Vec<u8> {
    ole(&[("LSS Raw Data/x", vec![1, 2, 3])])
}
