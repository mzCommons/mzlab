//! A `.wiff` pair cut short at every length (`one` and `two` of `tools/wiff_riferimento.py`) gives either one keyed error or the scans it holds whole:
//! a block cut by the end of the `.wiff.scan` is counted by `missing`, never read short, and the engine (`Wiff::run`) gives the same spectra as the reader.
//! Skipped without python3 (`MZLAB_GOLDEN_STRICT=1` fails instead).

use std::path::{Path, PathBuf};
use std::process::Command;

use mzlab_core::mzml::Spectrum;
use mzlab_core::readers::{self, FileSet, Limits, Member};

/// One folder per test: the tests run in parallel and the script rewrites its folder.
fn reference(tag: &str) -> Option<PathBuf> {
    let out =
        std::env::temp_dir().join(format!("mzlab_wiff_truncated_{}_{tag}", std::process::id()));
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/wiff_riferimento.py");
    let ok = Command::new("python3")
        .arg(script)
        .arg(&out)
        .output()
        .ok()
        .filter(|o| o.status.success());
    if ok.is_none() {
        assert!(
            std::env::var("MZLAB_GOLDEN_STRICT").is_err(),
            "python3 not available"
        );
        eprintln!("SKIP wiff_truncated: python3 not available");
        return None;
    }
    Some(out)
}

fn pair(wiff: &[u8], scan: &[u8]) -> FileSet {
    let member = |name: &str, b: &[u8]| Member {
        name: name.into(),
        dim: b.len() as u64,
        data: Box::new(b.to_vec()),
        sha1: None,
    };
    FileSet {
        members: vec![member("x.wiff", wiff), member("x.wiff.scan", scan)],
    }
}

/// The scans of every sample (`Err` = the key of the error at open) and how many blocks each sample misses.
fn read(wiff: &[u8], scan: &[u8]) -> Result<Vec<(Vec<Spectrum>, usize)>, &'static str> {
    let mut l = readers::open(pair(wiff, scan), &Limits::sito()).map_err(|e| e.key)?;
    let mut out = Vec::new();
    for c in 0..l.samples().len() {
        let n = l.index(c).map_err(|e| e.key)?.len();
        let scans = (0..n)
            .map(|k| l.scan(c, k))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.key)?;
        out.push((scans, l.missing(c)));
    }
    Ok(out)
}

/// The spectra of the engine route for every sample.
fn engine(wiff: &[u8], scan: &[u8]) -> Vec<Vec<Spectrum>> {
    let ole = mzlab_core::wiff::container(wiff.to_vec(), "x.wiff").unwrap();
    let mut scan = scan.to_vec();
    let len = scan.len() as u64;
    mzlab_core::wiff::samples(&ole)
        .into_iter()
        .map(|s| {
            mzlab_core::wiff::Wiff::open(&ole, "x.wiff", Some(len), s)
                .unwrap()
                .run(&mut scan)
                .unwrap()
                .spectra
        })
        .collect()
}

fn same(a: &Spectrum, b: &Spectrum) -> bool {
    a.id == b.id && a.mz == b.mz && a.intensity == b.intensity
}

#[test]
fn a_pair_cut_short_gives_a_keyed_error_or_whole_scans_and_the_missing_count() {
    let Some(dir) = reference("scan") else { return };
    for name in ["one", "two"] {
        let wiff = std::fs::read(dir.join(format!("{name}.wiff"))).unwrap();
        let scan = std::fs::read(dir.join(format!("{name}.wiff.scan"))).unwrap();
        let full = read(&wiff, &scan).unwrap();
        assert!(
            full.iter().all(|(_, m)| *m == 0),
            "{name}: the whole pair misses nothing"
        );
        for cut in 0..scan.len() {
            let got = read(&wiff, &scan[..cut]);
            let Ok(got) = got else {
                let key = got.unwrap_err();
                assert!(
                    key.starts_with("err."),
                    "{name}.wiff.scan cut at {cut}: {key}"
                );
                continue;
            };
            assert_eq!(
                got.len(),
                full.len(),
                "{name}.wiff.scan cut at {cut}: samples"
            );
            for (c, ((have, missing), (want, _))) in got.iter().zip(&full).enumerate() {
                // every scan given is whole and in place; a scan left out is counted
                assert!(have.len() <= want.len());
                assert!(
                    have.iter().zip(want).all(|(a, b)| same(a, b)),
                    "{name} cut at {cut}: sample {c} has a scan read short"
                );
                assert!(
                    have.len() == want.len() || *missing > 0,
                    "{name} cut at {cut}: sample {c} lost a scan unsaid"
                );
            }
            let eng = engine(&wiff, &scan[..cut]);
            for (c, (e, (have, _))) in eng.iter().zip(&got).enumerate() {
                assert!(
                    e.len() == have.len() && e.iter().zip(have).all(|(a, b)| same(a, b)),
                    "{name} cut at {cut}: engine and reader differ on sample {c}"
                );
            }
        }
    }
}

#[test]
fn a_wiff_cut_short_is_refused_with_its_own_notice() {
    let Some(dir) = reference("wiff") else { return };
    let wiff = std::fs::read(dir.join("one.wiff")).unwrap();
    let scan = std::fs::read(dir.join("one.wiff.scan")).unwrap();
    let mut told = 0;
    // whole sectors of the container missing, its directory too: the samples would read as none, never «not a .wiff»
    for cut in (512..wiff.len() - 512).step_by(64) {
        match read(&wiff[..cut], &scan) {
            Err("err.file.wiffTruncated") => told += 1,
            Err(key) => panic!("one.wiff cut at {cut}: {key}"),
            Ok(s) => assert!(
                !s.is_empty(),
                "one.wiff cut at {cut}: opened with no sample and no notice"
            ),
        }
    }
    assert!(told > 0, "no cut of the container told it is cut short");
}

/// The container with the first sector of its mini stream moved to the end of the file, where the program that writes these files often puts it.
fn mini_stream_at_the_end(wiff: &[u8]) -> Vec<u8> {
    let word = |b: &[u8], at: usize| u32::from_le_bytes(b[at..at + 4].try_into().unwrap());
    let ss = 1usize << u16::from_le_bytes([wiff[0x1E], wiff[0x1F]]);
    let sector = |sid: u32| ss * (sid as usize + 1);
    let mut out = wiff.to_vec();
    let last = u32::try_from(wiff.len() / ss - 1).unwrap();
    let fat = |sid: u32| {
        let of = word(wiff, 0x4C + 4 * (sid as usize / (ss / 4)));
        sector(of) + 4 * (sid as usize % (ss / 4))
    };
    let root = sector(word(wiff, 0x30)) + 0x74;
    let first = word(wiff, root);
    out.extend_from_slice(&wiff[sector(first)..sector(first) + ss]);
    out[sector(first)..sector(first) + ss].fill(0);
    let next = word(wiff, fat(first));
    out[fat(last)..fat(last) + 4].copy_from_slice(&next.to_le_bytes());
    out[fat(first)..fat(first) + 4].fill(0xFF);
    out[root..root + 4].copy_from_slice(&last.to_le_bytes());
    out
}

/// The masses of the transitions of every sample, `None` for a trace that has none.
fn transitions(wiff: &[u8], scan: &[u8]) -> Vec<Option<(f64, f64)>> {
    let mut l = readers::open(pair(wiff, scan), &Limits::sito()).unwrap();
    let mut out = Vec::new();
    for c in 0..l.samples().len() {
        for h in l.chromatograms(c).unwrap() {
            let t = l.chromatogram(c, &h.id).unwrap();
            if t.kind == mzlab_core::mzml::ChromKind::Srm {
                out.push(t.q1.zip(t.q3));
            }
        }
    }
    out
}

/// A copy that lacks its last bytes keeps every small stream (sample table, method, names) of the sectors it holds.
#[test]
fn a_wiff_that_lacks_its_last_bytes_keeps_the_tables_it_holds() {
    let Some(dir) = reference("mini") else { return };
    let files = |name: &str| {
        let wiff = std::fs::read(dir.join(format!("{name}.wiff"))).unwrap();
        let scan = std::fs::read(dir.join(format!("{name}.wiff.scan"))).unwrap();
        (mini_stream_at_the_end(&wiff), scan)
    };
    for name in ["two", "nuova"] {
        let (whole, scan) = files(name);
        let full = read(&whole, &scan).unwrap();
        let got = read(&whole[..whole.len() - 1], &scan).unwrap();
        for ((have, _), (want, _)) in got.iter().zip(&full) {
            assert_eq!(have.len(), want.len(), "{name}");
            assert!(have.iter().zip(want).all(|(a, b)| same(a, b)), "{name}");
        }
        assert_eq!(got.len(), full.len(), "{name}");
        for missing in 2..=512 {
            if let Err(key) = read(&whole[..whole.len() - missing], &scan) {
                assert_eq!(key, "err.file.wiffTruncated", "{name}: {missing} missing");
            }
        }
    }
    // the mass table is the stream the cut touches: a transition keeps its own masses or has none, never those of another
    let (whole, scan) = files("transizioni");
    let full = transitions(&whole, &scan);
    let got = transitions(&whole[..whole.len() - 1], &scan);
    assert_eq!(got.len(), full.len());
    assert!(got.iter().zip(&full).all(|(a, b)| a.is_none() || a == b));
}

/// The sample list reads only the container: a copy of the `.wiff` that lost streams says so there, and a whole one has no such key.
#[test]
fn the_sample_list_tells_a_wiff_that_is_cut_short() {
    let Some(dir) = reference("list") else { return };
    let wiff = std::fs::read(dir.join("one.wiff")).unwrap();
    let scan = std::fs::read(dir.join("one.wiff.scan")).unwrap();
    let list = |wiff: &[u8]| {
        let mut l = readers::open(pair(wiff, &scan), &Limits::sito()).ok()?;
        Some(readers::list_samples(&mut *l))
    };
    assert!(!list(&wiff).unwrap().contains("\"cut\""));
    let moved = mini_stream_at_the_end(&wiff);
    assert!(!list(&moved).unwrap().contains("\"cut\""));
    let cut = list(&moved[..moved.len() - 100]).unwrap();
    assert!(cut.contains("\"cut\":{\"lost_streams\":"), "{cut}");
}
