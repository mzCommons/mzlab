//! RAW-OPEN-PREVIEW: the provisional TIC of a Thermo `.raw` read from its scan index and scan events alone (`rawreader::early_tic`) is the TIC the
//! reader's index gives (`readers::tic_ms1`), bit for bit, on every `.raw` of the data repository; it reads at most half the distinct bytes of the
//! reader's opening on a file with scan events, and opentfraw asks no byte outside the file's head (before the scan data), the run headers, the scan
//! index and the scan event table. The rule over rows (`tic_ms1_rows`) is checked on the made-up reader, and the whole check on the synthetic TSQ
//! `.raw` of the readers tests (both layouts, the verified versions 57 and 63, a scan past the end), in every run; the real files need the private data
//! repository (`MZLAB_DATI`), and a missing one skips them.
use std::cell::RefCell;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use mzlab_core::idxread::ReadAt;
use mzlab_core::rawreader::early_tic;
use mzlab_core::readers::{self, tic_ms1, tic_ms1_rows, FileSet, Limits, Member, Reader};

#[path = "../../../tools/dati_percorsi.rs"]
mod dati_percorsi;
mod fake_reader;
#[path = "../../mzlab-lettori/tests/common/thermo.rs"]
mod thermo;

/// The distinct 4 KB pages a reader fetched.
type Pages = Rc<RefCell<std::collections::BTreeSet<u64>>>;

struct Counted {
    f: std::fs::File,
    pages: Pages,
}

impl ReadAt for Counted {
    fn read_at(&mut self, off: u64, buf: &mut [u8]) -> mzlab_core::Result<()> {
        let end = off + buf.len() as u64;
        self.pages
            .borrow_mut()
            .extend(off / 4096..end.div_ceil(4096));
        self.f.read_at(off, buf)
    }
}

fn set(path: &Path, pages: &Pages) -> FileSet {
    FileSet {
        members: vec![Member {
            name: path.file_name().unwrap().to_string_lossy().into_owned(),
            dim: std::fs::metadata(path).unwrap().len(),
            data: Box::new(Counted {
                f: std::fs::File::open(path).unwrap(),
                pages: pages.clone(),
            }),
            sha1: None,
        }],
    }
}

/// Every `.raw` of the data repository (the formats folder and the HRMS examples).
fn raws() -> Vec<PathBuf> {
    let Some(root) = dati_percorsi::radice() else {
        return Vec::new();
    };
    // a set: the paths in order without a sort (the sort of std is disallowed in this crate)
    let mut out = std::collections::BTreeSet::new();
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
    out.into_iter().collect()
}

fn bits(v: &(Vec<f64>, Vec<f64>)) -> Vec<(u64, u64)> {
    v.0.iter()
        .zip(&v.1)
        .map(|(a, b)| (a.to_bits(), b.to_bits()))
        .collect()
}

#[test]
fn the_rule_over_rows_is_the_rule_over_the_index() {
    let mut l = fake_reader::Finto::vario(200, 5, 7);
    let idx = l.index(0).unwrap().to_vec();
    let rows = tic_ms1_rows(idx.iter().map(|v| (v.rt, v.tic, v.livello)));
    assert_eq!(bits(&rows), bits(&tic_ms1(&idx)));
    // no MS1 scan: every scan, as tic_ms1
    let none: Vec<_> = idx.iter().map(|v| (v.rt, v.tic, 2u8)).collect();
    assert_eq!(tic_ms1_rows(none.iter().copied()).0.len(), idx.len());
}

#[test]
fn the_early_tic_of_every_raw_is_the_index_tic_and_reads_half_the_bytes() {
    let files = raws();
    if files.is_empty() {
        eprintln!("SKIP: no data repository");
        return;
    }
    let mut checked = 0;
    for p in &files {
        let name = p.file_name().unwrap().to_string_lossy().into_owned();
        let (early_pages, open_pages): (Pages, Pages) = Default::default();
        let mut fs = set(p, &early_pages);
        let early = early_tic(&mut fs);
        let Ok(mut l) = readers::open(set(p, &open_pages), &Limits::sito()) else {
            assert!(
                early.is_none(),
                "{name}: an early TIC for a file the reader refuses"
            );
            continue;
        };
        let want = tic_ms1(l.index(0).unwrap());
        let Some(early) = early else {
            eprintln!("{name}: no early TIC (the head cannot say it)");
            continue;
        };
        assert_eq!(
            bits(&early),
            bits(&want),
            "{name}: early TIC differs from the index TIC"
        );
        let raw = opentfraw::RawFileReader::open_path(p).unwrap();
        let (e, o) = (early_pages.borrow().len(), open_pages.borrow().len());
        eprintln!(
            "{name}: {} scans, early {} KB, open {} KB",
            raw.num_scans,
            e * 4,
            o * 4
        );
        if !raw.flat_peaks && !raw.scan_events.is_empty() && raw.num_scans >= 500 {
            assert!(
                2 * e <= o,
                "{name}: early TIC reads {e} pages, the opening {o}"
            );
        }
        checked += 1;
    }
    assert!(checked > 0);
}

/// A file seen as `Read + Seek` that records the byte ranges opentfraw asks for.
struct Asked<R> {
    f: R,
    pos: u64,
    ranges: Vec<(u64, u64)>,
}

impl<R: Read + Seek> Read for Asked<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.f.seek(SeekFrom::Start(self.pos))?;
        let n = self.f.read(buf)?;
        if n > 0 {
            self.ranges.push((self.pos, self.pos + n as u64));
        }
        self.pos += n as u64;
        Ok(n)
    }
}

impl<R: Read + Seek> Seek for Asked<R> {
    fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
        self.pos = self.f.seek(to)?;
        Ok(self.pos)
    }
}

/// Asserts that every byte opentfraw asks of `bytes` to read the head lies in the file's head (before the scan data), a run header, the scan index, the
/// scan event table or the events of the method, as the reader opened whole locates them.
fn head_reads_inside(name: &str, bytes: &[u8]) {
    let Ok(raw) = opentfraw::RawFileReader::open(std::io::Cursor::new(bytes)) else {
        return;
    };
    let mut src = Asked {
        f: std::io::Cursor::new(bytes),
        pos: 0,
        ranges: Vec::new(),
    };
    opentfraw::RawFileReader::scan_head(&mut src).unwrap();
    let rh = &raw.run_header;
    let entry = if raw.version >= 66 {
        88
    } else if raw.version >= 64 {
        80
    } else {
        72
    };
    let mut allowed = vec![
        (0, raw.data_addr),
        (
            rh.scan_index_addr,
            rh.scan_index_addr + u64::from(raw.num_scans) * entry,
        ),
        // the event table and the u32 that starts it, also when the table is empty
        (
            rh.scan_trailer_addr,
            rh.scan_params_addr.max(rh.scan_trailer_addr + 4),
        ),
    ];
    // scans with no event of their own: the events of the method follow the error log
    if raw.method_events || raw.scan_events.is_empty() {
        allowed.push((rh.error_log_addr, rh.scan_index_addr));
    }
    // a first record under 100 bytes: its first 40 are read to tell a sparse packet from a flat TSQ record
    if let Some(e) = raw.scan_index.first().filter(|e| e.data_size < 100) {
        let at = raw.data_addr + e.offset;
        allowed.push((at, at + 40));
    }
    // a run header and its sample info (a few KB) wherever the file puts it
    for &a in &raw.raw_file_info.preamble.run_header_addrs {
        allowed.push((a, a + 8192));
    }
    for &(a, b) in &src.ranges {
        assert!(
            allowed.iter().any(|&(lo, hi)| a >= lo && b <= hi),
            "{name}: read {a}..{b} outside the head, index and events ({allowed:?})"
        );
    }
}

#[test]
fn the_head_reads_nothing_past_the_index_and_the_events() {
    for p in raws() {
        head_reads_inside(&p.display().to_string(), &std::fs::read(&p).unwrap());
    }
}

#[test]
fn the_synthetic_raw_gives_the_index_tic_from_its_head() {
    for version in [57, 63] {
        for layout in [thermo::Layout::DataFirst, thermo::Layout::DataLast] {
            for past in [None, Some(5)] {
                let mut r = thermo::Raw::tsq(version, 40);
                r.layout = layout;
                r.entry_past_the_end = past;
                let bytes = r.bytes();
                let name = format!("v{version} past {past:?}");
                let fs = || FileSet {
                    members: vec![Member {
                        name: "x.raw".into(),
                        dim: bytes.len() as u64,
                        data: Box::new(bytes.clone()),
                        sha1: None,
                    }],
                };
                let want = tic_ms1(
                    readers::open(fs(), &Limits::sito())
                        .unwrap()
                        .index(0)
                        .unwrap(),
                );
                let early = early_tic(&mut fs()).unwrap_or_else(|| panic!("{name}: no early TIC"));
                assert_eq!(bits(&early), bits(&want), "{name}");
                assert_eq!(early.0.len(), 40, "{name}");
                head_reads_inside(&name, &bytes);
            }
        }
    }
    // not a .raw: no early TIC
    let mut fs = FileSet {
        members: vec![Member {
            name: "x.raw".into(),
            dim: 4,
            data: Box::new(vec![0u8; 4]),
            sha1: None,
        }],
    };
    assert!(early_tic(&mut fs).is_none());
}
