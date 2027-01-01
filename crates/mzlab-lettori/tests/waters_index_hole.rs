#![cfg(feature = "waters")]
//! A `_FUNCnnn.IDX` with a damaged block (zeros, or other bytes) at the start, in the middle and at the end: the scans around it are the ones of the
//! whole folder, the others are counted (`warn.waters.damaged`), and nothing of them is in the traces. In both row layouts.
mod common_waters;
use common_waters::*;
use mzlab_core::readers::{Limits, Losses, Reader, WATERS_DAMAGED};

type Files = Vec<(String, Vec<u8>)>;

/// Scans of each function: no multiple of the rows that fit both layouts.
const SCANS: usize = 40;

/// A row of 22 bytes, or of 30 when `wide`.
fn row(wide: bool, offset: usize, count: u32, tic: f32, rt: f32) -> Vec<u8> {
    let mut r = idx_row(offset as u32, count, tic, rt);
    if wide {
        r[0..4].fill(0);
        r.extend([0u8; 8]);
        r[22..30].copy_from_slice(&(offset as u64).to_le_bytes());
    }
    r
}

/// Function 1 scans (three 8-byte records; every seventh scan found nothing), function 2 is MRM with two channels; only one of them when `only` says so.
fn folder(wide: bool, only: Option<usize>) -> Files {
    let (mut d1, mut i1, mut d2, mut i2) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for k in 0..SCANS {
        let rt = 0.5 + 0.1 * k as f32;
        let v = if k % 7 == 3 {
            Vec::new()
        } else {
            peaks(k as u32)
        };
        let tic = v.iter().map(|p| p.1).sum::<u32>() as f32;
        i1.extend(row(wide, d1.len(), v.len() as u32, tic, rt));
        for (mz, i) in v {
            d1.extend(word_int(i).to_le_bytes());
            d1.extend(word_mz(mz).to_le_bytes());
        }
        let c = mrm_channels(k as u32);
        i2.extend(row(wide, d2.len(), 2, (c[0] + c[1]) as f32, rt + 0.01));
        for x in c {
            d2.extend(((21u32 << 22) | x).to_le_bytes());
        }
    }
    let scan = function_record(0x12, 0x25, 1.0, &[(100.0, 1000.0, 0.0)]);
    let mrm = function_record(0x29, 1, 1.0, &[(200.1, 100.2, 0.05), (300.3, 150.4, 0.05)]);
    let parts = [(scan, d1, i1), (mrm, d2, i2)];
    let kept = parts
        .into_iter()
        .enumerate()
        .filter(|(k, _)| only.is_none_or(|o| o == *k));
    let mut inf = Vec::new();
    let mut f: Files = Vec::new();
    for (k, (_, (rec, dat, idx))) in kept.enumerate() {
        inf.extend(rec);
        f.push((format!("_FUNC{:03}.DAT", k + 1), dat));
        f.push((format!("_FUNC{:03}.IDX", k + 1), idx));
    }
    let head = "$$ Acquired Name: HOLE_001\r\n$$ Cal Function 1: 0,1,T1\r\n";
    f.push(("_FUNCTNS.INF".into(), inf));
    f.push(("_HEADER.TXT".into(), head.into()));
    f
}

struct Read {
    scans: Vec<(String, f64, Vec<f64>, Vec<f32>)>,
    traces: Vec<(String, Vec<(f64, f64)>)>,
    losses: Losses,
    method: String,
}

fn read(f: Files) -> Read {
    let mut l: Box<dyn Reader> = mzlab_lettori::open_bare(file_set(f), &Limits::sito())
        .unwrap_or_else(|e| panic!("{}", e.key));
    let n = l.index(0).unwrap().len();
    let scan = |k| {
        let s = l.scan(0, k).unwrap();
        (s.id, s.rt, s.mz, s.intensity)
    };
    let scans = (0..n).map(scan).collect();
    let ids: Vec<String> = l
        .chromatograms(0)
        .unwrap()
        .into_iter()
        .map(|c| c.id)
        .collect();
    let traces = ids
        .into_iter()
        .map(|id| {
            let c = l.chromatogram(0, &id).unwrap();
            let points = c.time.iter().copied().zip(c.intensity.iter().copied());
            (id, points.collect())
        })
        .collect();
    Read {
        scans,
        traces,
        losses: l.losses(0).unwrap(),
        method: l.method(0).unwrap(),
    }
}

/// `f` with bytes `from..to` of its index of function 1 set to `with`.
fn holed(f: &Files, from: usize, to: usize, with: u8) -> Files {
    let mut f = f.clone();
    let idx = f.iter_mut().find(|x| x.0 == "_FUNC001.IDX").unwrap();
    idx.1[from..to].fill(with);
    f
}

/// What `r` holds is of `whole`, and its losses are the rest; the scans or cycles read.
fn is_part(r: &Read, whole: &Read, what: &str) -> usize {
    for s in &r.scans {
        assert!(whole.scans.contains(s), "{what}: {} is another scan", s.0);
    }
    for (id, points) in &r.traces {
        let w = &whole.traces.iter().find(|w| &w.0 == id).unwrap().1;
        assert!(points.iter().all(|p| w.contains(p)), "{what}: trace {id}");
    }
    assert_eq!(r.losses.cause, WATERS_DAMAGED, "{what}");
    assert!(r.losses.lost() > 0, "{what}");
    r.losses.read
}

#[test]
fn a_block_of_zeros_leaves_out_its_rows_only() {
    for wide in [false, true] {
        let size = if wide { 30 } else { 22 };
        for only in [0, 1] {
            let f = folder(wide, Some(only));
            let whole = read(f.clone());
            // first and last row of the block: the start, the middle and the end of the index
            for (a, b) in [(0, 1), (0, 9), (12, 13), (12, 30), (30, SCANS), (39, 40)] {
                let what = format!("wide {wide}, function kind {only}, rows {a}..{b}");
                let r = read(holed(&f, a * size, b * size, 0));
                // the row at one edge may be touched and goes with them: the one before the block, or the one after it when the offset is last
                let edge = if wide { b < SCANS } else { a > 0 };
                let lost = b - a + usize::from(edge);
                assert_eq!(is_part(&r, &whole, &what), SCANS - lost, "{what}");
                assert_eq!(r.losses.declared, SCANS, "{what}");
                let says = format!("function 1: {lost} of {SCANS} scans damaged in _FUNC001.IDX");
                assert!(r.method.contains(&says), "{what}: {}", r.method);
            }
        }
    }
}

#[test]
fn a_block_that_starts_inside_a_row_never_reads_it_wrong() {
    for wide in [false, true] {
        let size = if wide { 30 } else { 22 };
        for (only, with) in [(0, 0), (1, 0), (0, 0xFF), (1, 0xFF), (0, 0x41), (1, 0x41)] {
            let f = folder(wide, Some(only));
            let whole = read(f.clone());
            for at in 0..size {
                let (from, to) = (10 * size + at, 15 * size + at);
                let what = format!("wide {wide}, kind {only}, byte {with:#x}, from {from}");
                let r = read(holed(&f, from, to, with));
                // five rows long: at most the two at its edges are lost with the others
                let n = is_part(&r, &whole, &what);
                assert!((SCANS - 7..=SCANS - 5).contains(&n), "{what}: {n}");
            }
        }
    }
}

#[test]
fn a_block_from_the_start_that_ends_inside_a_row_is_counted() {
    for wide in [false, true] {
        let size = if wide { 30 } else { 22 };
        for only in [0, 1] {
            let f = folder(wide, Some(only));
            let whole = read(f.clone());
            for to in size..12 * size {
                let what = format!("wide {wide}, kind {only}, zeros up to {to}");
                let r = read(holed(&f, 0, to, 0));
                let n = is_part(&r, &whole, &what);
                assert_eq!(r.losses.declared, SCANS, "{what}");
                assert!(n + to.div_ceil(size) + 1 >= SCANS, "{what}: {n}");
            }
        }
    }
}

#[test]
fn the_other_functions_read_as_before() {
    let f = folder(false, None);
    let whole = read(f.clone());
    let r = read(holed(&f, 22 * 5, 22 * 8, 0));
    is_part(&r, &whole, "two functions");
    assert_eq!(r.scans.len(), SCANS - 4);
    let mrm = |r: &Read| {
        r.traces
            .iter()
            .filter(|t| t.0.contains("function=2"))
            .cloned()
            .collect::<Vec<_>>()
    };
    assert!(!mrm(&whole).is_empty());
    assert_eq!(mrm(&r), mrm(&whole));
}

#[test]
fn an_index_with_no_rows_in_a_line_is_still_refused() {
    let mut f = folder(false, Some(0));
    let idx = f.iter_mut().find(|x| x.0 == "_FUNC001.IDX").unwrap();
    // every other row is zeros: no two rows follow each other
    for r in idx.1.chunks_exact_mut(22).skip(1).step_by(2) {
        r.fill(0);
    }
    let e = mzlab_lettori::open_bare(file_set(f), &Limits::sito())
        .err()
        .expect("refused");
    assert_eq!(e.key, "err.file.indexCut");
}

/// An index of zeros alone next to data: its function is left out with its scans counted, never read as empty scans; alone it is refused.
#[test]
fn an_index_of_zeros_alone_is_not_a_function_without_data() {
    for wide in [false, true] {
        let size = if wide { 30 } else { 22 };
        let both = folder(wide, None);
        let r = read(holed(&both, 0, SCANS * size, 0));
        assert!(r.scans.is_empty(), "wide {wide}");
        is_part(&r, &read(both), "zeros alone");
        assert_eq!(
            r.traces.len(),
            3,
            "the TIC and the two channels of function 2"
        );
        assert!(r.losses.lost() >= SCANS, "{}", r.losses.lost());
        assert!(r.method.contains("does not match"), "{}", r.method);
        let alone = holed(&folder(wide, Some(0)), 0, SCANS * size, 0);
        let e = mzlab_lettori::open_bare(file_set(alone), &Limits::sito()).err();
        assert_eq!(e.map(|e| e.key), Some("err.file.indexCut".into()));
    }
}
