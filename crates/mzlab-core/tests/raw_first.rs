//! RAW-FIRST-ONE-READ: the first window on a Thermo `.raw` from one reading of its head (`rawreader::first`) is what the reader behind the index
//! gives, byte for byte: the TIC of `early_tic`, and the scan at the apex, at a time or by number as `early_scan::bytes` of the reader. Checked on
//! the synthetic TSQ `.raw` of the readers tests in every run, on every `.raw` of the data repository (`MZLAB_DATI`, skipped when missing) and on
//! the files named in `MZLAB_RAW_FIRST` (paths separated by `:`, the large files of the reference library).
use std::path::{Path, PathBuf};

use mzlab_core::early_scan;
use mzlab_core::rawreader::{early_tic, first, Warm, Which};
use mzlab_core::readers::{self, tic_ms1, FileSet, Limits, Member, Reader};

#[path = "../../../tools/dati_percorsi.rs"]
mod dati_percorsi;
#[path = "../../mzlab-lettori/tests/common/thermo.rs"]
mod thermo;

fn file_set(p: &Path) -> FileSet {
    FileSet {
        members: vec![Member {
            name: p.file_name().unwrap().to_string_lossy().into_owned(),
            dim: std::fs::metadata(p).unwrap().len(),
            data: Box::new(std::fs::File::open(p).unwrap()),
            sha1: None,
        }],
    }
}

fn raws() -> Vec<PathBuf> {
    let mut out = std::collections::BTreeSet::new();
    if let Some(root) = dati_percorsi::radice() {
        for dir in ["dati/formati/thermo/raw", "dati/HRMS"] {
            let mut stack = vec![root.join(dir)];
            while let Some(d) = stack.pop() {
                for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
                    let p = e.path();
                    if p.is_dir() {
                        stack.push(p);
                    } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("raw")) {
                        out.insert(p);
                    }
                }
            }
        }
    }
    let extra = std::env::var("MZLAB_RAW_FIRST").unwrap_or_default();
    out.extend(
        extra
            .split(':')
            .filter(|s| !s.is_empty())
            .map(PathBuf::from),
    );
    out.into_iter().collect()
}

/// Checks one file; `true` when the fast path gave its scans (a file whose head cannot say them goes the reader's way, also checked).
fn check(name: &str, fs: &dyn Fn() -> FileSet) -> bool {
    let Ok(mut l) = readers::open(fs(), &Limits::sito()) else {
        assert!(
            first(&mut fs(), Which::Apex, &mut |_, _| {}).is_none_or(|f| f.scan.is_none()),
            "{name}: a scan of a file the reader refuses"
        );
        return false;
    };
    let index = l.index(0).unwrap().to_vec();
    let Some(got) = first(&mut fs(), Which::Apex, &mut |_, _| {}) else {
        assert!(
            early_tic(&mut fs()).is_none(),
            "{name}: an early TIC but no first window"
        );
        return false;
    };
    let want_tic = tic_ms1(&index);
    assert_eq!(
        (&got.rt, &got.tic),
        (&want_tic.0, &want_tic.1),
        "{name}: TIC"
    );
    let Some(apex) = got.scan else { return false };
    // the apex as the page asks it: the first highest point of the TIC, then the scan nearest to its time
    let mut b = 0;
    (1..want_tic.1.len()).for_each(|i| {
        if want_tic.1[i] > want_tic.1[b] {
            b = i
        }
    });
    let k = early_scan::nearest(&index, want_tic.0[b]).unwrap();
    assert_eq!(
        apex,
        early_scan::bytes(&mut *l, 0, k).unwrap(),
        "{name}: apex scan {k}"
    );
    let n = index.len();
    let picks: Vec<usize> = (0..n).step_by((n / 25).max(1)).chain([n - 1]).collect();
    for &k in &picks {
        // a scan this path cannot read as the reader does (damaged: the reader gives its row with no points) is left to the reader
        if let Some(s) = first(&mut fs(), Which::K(k), &mut |_, _| {}).unwrap().scan {
            assert_eq!(
                s,
                early_scan::bytes(&mut *l, 0, k).unwrap(),
                "{name}: scan {k}"
            );
        }
        let t = index[k].rt + 0.001;
        let want = early_scan::nearest(&index, t).unwrap();
        if let Some(s) = first(&mut fs(), Which::Rt(t), &mut |_, _| {}).unwrap().scan {
            assert_eq!(
                s,
                early_scan::bytes(&mut *l, 0, want).unwrap(),
                "{name}: time {t}"
            );
        }
    }
    warm(name, fs, &want_tic, &index, &picks);
    // past the index: no scan, the TIC still
    assert!(
        first(&mut fs(), Which::K(n), &mut |_, _| {})
            .unwrap()
            .scan
            .is_none(),
        "{name}: a scan past the index"
    );
    true
}

/// One reader kept warm answers each scan of `picks` as a fresh first window, asked in any order (the clicks of the site, RAW-FIRST-CLICK-WARM),
/// and tells the same TIC.
fn warm(
    name: &str,
    fs: &dyn Fn() -> FileSet,
    want_tic: &(Vec<f64>, Vec<f64>),
    index: &[readers::ScanEntry],
    picks: &[usize],
) {
    let n = index.len();
    let mut heard = (Vec::new(), Vec::new());
    let mut warm = Warm::open(fs(), &mut |rt, tic| heard = (rt.to_vec(), tic.to_vec()))
        .expect("a warm reader where the first window gave a scan");
    assert_eq!(
        (&heard.0, &heard.1),
        (&want_tic.0, &want_tic.1),
        "{name}: warm TIC"
    );
    let mut asks: Vec<Which> = picks.iter().map(|&k| Which::K(k)).collect();
    asks.extend(picks.iter().rev().map(|&k| Which::Rt(index[k].rt + 0.001)));
    asks.extend([Which::Apex, Which::K(n), Which::K(0)]);
    for w in asks {
        assert_eq!(
            warm.scan(w),
            first(&mut fs(), w, &mut |_, _| {}).unwrap().scan,
            "{name}: warm"
        );
    }
}

fn dataset(data: &[u8]) -> FileSet {
    FileSet {
        members: vec![Member {
            name: "test.raw".into(),
            dim: data.len() as u64,
            data: Box::new(data.to_vec()),
            sha1: None,
        }],
    }
}

fn unpack(b: &[u8]) -> (serde_json::Value, &[u8]) {
    let n = u32::from_le_bytes(b[..4].try_into().unwrap()) as usize;
    (serde_json::from_slice(&b[4..4 + n]).unwrap(), &b[4 + n..])
}

/// `b` with another name for the trailer field that names the survey scan: the trailer says nothing of the parent.
fn without_master(b: &[u8]) -> Vec<u8> {
    let wide = |t: &str| -> Vec<u8> { t.encode_utf16().flat_map(u16::to_le_bytes).collect() };
    let (label, other) = (wide("Master Scan Number:"), wide("Another Number ...:"));
    let at = b.windows(label.len()).position(|w| w == label).unwrap();
    let mut b = b.to_vec();
    b[at..at + label.len()].copy_from_slice(&other);
    b
}

#[test]
fn first_dependent_matches_final_parent_and_points_with_and_without_a_master() {
    let data = mzlab_rawsynth::set::files()
        .into_iter()
        .find(|f| f.name == "exploris_dda_v66.raw")
        .unwrap()
        .bytes;
    first_dependents(&data, "master");
    first_dependents(&without_master(&data), "dependent");
}

fn first_dependents(data: &[u8], source: &str) {
    let mut warm = Warm::open(dataset(data), &mut |_, _| {}).unwrap();
    let mut reader = readers::open(dataset(data), &Limits::sito()).unwrap();
    let table = mzlab_core::mzidx_reader::righe(&mut *reader, 0).unwrap();
    let rows: serde_json::Value = serde_json::from_str(&table.rows_json()).unwrap();
    for parent in [0, 3] {
        let second = warm.child_at(parent, parent + 2).unwrap();
        let (header, peaks) = unpack(&second);
        let full = early_scan::bytes(&mut *reader, 0, parent + 2).unwrap();
        assert_eq!(header["k"], parent + 2);
        assert_eq!(header["parent"], rows[parent + 2][10]);
        assert_eq!(peaks, unpack(&full).1);
        for invalid in [parent, 3, parent + 4, usize::MAX] {
            assert!(warm.child_at(parent, invalid).is_none());
        }
        let b = warm.child(parent).unwrap();
        let (h, points) = unpack(&b);
        let k = parent + 1;
        let indexed = early_scan::bytes(&mut *reader, 0, k).unwrap();
        let (orig, expected) = unpack(&indexed);
        assert_eq!(h["level"], 2);
        assert_eq!(h["k"], k);
        assert_eq!(h["parent"], parent);
        assert_eq!(h["parentSource"], source);
        assert_eq!(h["id"], orig["id"]);
        assert_eq!(h["rt"], orig["rt"]);
        assert!(!points.is_empty());
        assert_eq!(points, expected);
        // SCAN_COLUMNS: precursor, parent and isolation of the physical row of the finished index.
        assert_eq!(h["prec"], rows[k][6]);
        assert_eq!(h["parent"], rows[k][10]);
        assert_eq!(h["lo"], rows[k][11][0]);
        assert_eq!(h["hi"], rows[k][11][1]);
    }
    for p in [1, 2, 4, 5, 6, usize::MAX] {
        assert!(warm.child(p).is_none());
    }
}

// Two survey scans followed by one product: a trailer can name the earlier survey as master.
fn with_master(master: i32, positive: bool, dependent: bool) -> Vec<u8> {
    product_fixture(master, positive, dependent, [0.1, 0.2, 0.3], 1.0)
}

fn product_fixture(
    master: i32,
    positive: bool,
    dependent: bool,
    times: [f64; 3],
    width: f64,
) -> Vec<u8> {
    use mzlab_rawsynth::{Checksum, Event, FtPacket, IndexRow, Instrument, MsTail, RawWriter};
    let mut writer = RawWriter::memory(66, "synthetic");
    let mut ms = writer.ms();
    let survey = Event::ftms_full(false, 100.0, 800.0, 4.0e12);
    let mut product = Event::ftms_ms2(250.0, 100.0, 400.0, 4.0e12);
    product.precursors[0].width = width;
    product.positive = positive;
    product.dependent = dependent;
    let events = [&survey, &survey, &product];
    for (k, e) in events.iter().enumerate() {
        let packet = FtPacket {
            low: e.low as f32,
            high: e.high as f32,
            centroids: vec![(150.0, 100.0), (250.0, 200.0)],
            resolutions: vec![30_000.0; 2],
            ..FtPacket::default()
        };
        let row = IndexRow {
            rt: times[k],
            tic: 300.0,
            base_intensity: 200.0,
            base_mz: 250.0,
            low: e.low,
            high: e.high,
            event_number: u16::from(e.level),
            index_offset: None,
        };
        ms.scan(&packet.bytes(), row).unwrap();
    }
    let ty = opentfraw::GenericType::Int32 as u32;
    let tail = MsTail {
        schema: &[
            (ty, "Master Scan Number:".into()),
            (ty, "Master Index:".into()),
        ],
        instrument: Instrument::EXPLORIS,
        times: (times[0], times[2]),
        mass: (100.0, 800.0),
    };
    ms.finish(
        &tail,
        |k| events[k].v66(),
        |k| {
            let number = if k == 2 { master } else { 0 };
            [number.to_le_bytes(), 1i32.to_le_bytes()].concat()
        },
    )
    .unwrap();
    writer.bytes_with(None, Checksum::Right)
}

#[test]
fn a_different_master_polarity_or_independent_event_defers_to_the_index() {
    let open =
        |n, pol, dep| Warm::open(dataset(&with_master(n, pol, dep)), &mut |_, _| {}).unwrap();
    let mut good = open(2, true, true);
    assert!(good.child(0).is_none());
    let (h, _) = unpack(&good.child(1).unwrap());
    assert_eq!(h["parentSource"], "master");
    assert_eq!(h["parent"], 1);
    // the product recorded past the next survey belongs to the one its trailer names
    let mut late = open(1, true, true);
    assert!(late.child(1).is_none());
    let (h, _) = unpack(&late.child(0).unwrap());
    assert_eq!(
        (&h["parentSource"], &h["parent"], &h["k"]),
        (&"master".into(), &0.into(), &2.into())
    );
    assert!(open(0, true, true).child(0).is_none());
    assert!(open(2, false, true).child(1).is_none());
    assert!(open(2, true, false).child(1).is_none());
}

#[test]
fn the_first_window_of_the_synthetic_raw_is_the_reader_s() {
    for version in [57, 63] {
        for layout in [thermo::Layout::DataFirst, thermo::Layout::DataLast] {
            for past in [None, Some(5)] {
                let mut r = thermo::Raw::tsq(version, 40);
                r.layout = layout;
                r.entry_past_the_end = past;
                let bytes = r.bytes();
                let fs = || FileSet {
                    members: vec![Member {
                        name: "x.raw".into(),
                        dim: bytes.len() as u64,
                        data: Box::new(bytes.clone()),
                        sha1: None,
                    }],
                };
                assert!(check(
                    &format!(
                        "v{version} data first {} past {past:?}",
                        layout == thermo::Layout::DataFirst
                    ),
                    &fs
                ));
            }
        }
    }
    let mut not_raw = FileSet {
        members: vec![Member {
            name: "x.raw".into(),
            dim: 4,
            data: Box::new(vec![0u8; 4]),
            sha1: None,
        }],
    };
    assert!(first(&mut not_raw, Which::Apex, &mut |_, _| {}).is_none());
    assert!(Warm::open(not_raw, &mut |_, _| {}).is_none());
}

#[test]
fn the_first_window_of_every_raw_is_the_reader_s() {
    let files = raws();
    if files.is_empty() {
        eprintln!("SKIP: no data repository and no MZLAB_RAW_FIRST");
        return;
    }
    let mut fast = 0;
    for p in &files {
        let name = p.file_name().unwrap().to_string_lossy().into_owned();
        let ok = check(&name, &|| file_set(p));
        eprintln!("{name}: {}", if ok { "one read" } else { "reader" });
        fast += usize::from(ok);
    }
    assert!(fast > 0, "no file took the one-read path");
}

#[test]
fn equal_survey_times_do_not_override_the_physical_master() {
    let times = [0.1, 0.1, 0.2];
    let bytes = product_fixture(2, true, true, times, 1.0);
    let mut warm = Warm::open(dataset(&bytes), &mut |_, _| {}).unwrap();
    assert!(warm.child(0).is_none());
    let child = warm.child(1).unwrap();
    let (h, points) = unpack(&child);
    let mut reader = readers::open(dataset(&bytes), &Limits::sito()).unwrap();
    let table = mzlab_core::mzidx_reader::righe(&mut *reader, 0).unwrap();
    let rows: serde_json::Value = serde_json::from_str(&table.rows_json()).unwrap();
    assert_eq!(h["parent"], 1);
    assert_eq!(rows[2][10], h["parent"]);
    assert_eq!(h["k"], 2);
    assert_eq!(
        points,
        unpack(&early_scan::bytes(&mut *reader, 0, 2).unwrap()).1
    );
    let different = product_fixture(1, true, true, times, 1.0);
    let mut other = Warm::open(dataset(&different), &mut |_, _| {}).unwrap();
    assert!(other.child(1).is_none());
    let mut reader = readers::open(dataset(&different), &Limits::sito()).unwrap();
    let table = mzlab_core::mzidx_reader::righe(&mut *reader, 0).unwrap();
    let rows: serde_json::Value = serde_json::from_str(&table.rows_json()).unwrap();
    let (h, _) = unpack(&other.child(0).unwrap());
    assert_eq!(h["parent"], rows[2][10]);
}

#[test]
fn an_isolation_interval_reaching_zero_cannot_be_previewed() {
    for width in [500.0, 501.0] {
        let bytes = product_fixture(2, true, true, [0.1, 0.2, 0.3], width);
        let mut warm = Warm::open(dataset(&bytes), &mut |_, _| {}).unwrap();
        assert!(warm.child(1).is_none());
        assert!(warm.child(usize::MAX).is_none());
    }
}
