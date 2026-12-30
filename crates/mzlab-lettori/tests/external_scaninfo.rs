#![cfg(feature = "thermo")]
//! Parity of `Routes::scaninfo` (`/api/scaninfo`) over a native `RawReader` vs an `ExternalReader` + `Sessions` (WASM path):
//! both must produce byte-for-byte identical JSON and carry Thermo-native `thermo:noise*` and `opentfraw.reaction.*` fields (`#4932`).
#![allow(clippy::indexing_slicing, clippy::unwrap_used)]

use mzlab_core::idxread::{Index, ReadAt};
use mzlab_core::json::{self, Value};
use mzlab_core::mzidx;
use mzlab_core::readers::{FileSet, Limits, Member, Reader};
use mzlab_core::readers_mzml;
use mzlab_core::routes::Routes;
use mzlab_core::upload;
use mzlab_lettori_wasm::session::Sessions;
use mzlab_wasm::external::{ExternalReader, Module};

mod common_thermo_hr;

struct ViaSession {
    s: Sessions,
    h: u32,
}

#[rustfmt::skip]
impl Module for ViaSession {
    fn samples(&mut self) -> mzlab_core::Result<String> { self.s.samples(self.h) }
    fn protocol(&mut self) -> mzlab_core::Result<u32> { Ok(mzlab_core::transport::PROTOCOLLO) }
    fn index(&mut self, c: usize) -> mzlab_core::Result<Vec<u8>> { self.s.index(self.h, c) }
    fn scan(&mut self, c: usize, k: usize) -> mzlab_core::Result<Vec<u8>> { self.s.scan(self.h, c, k) }
    fn scan_extra(&mut self, c: usize, k: usize) -> mzlab_core::Result<Vec<u8>> { self.s.scan_extra(self.h, c, k) }
    fn row_extra(&mut self, c: usize, k: usize) -> mzlab_core::Result<Vec<u8>> { self.s.row_extra(self.h, c, k) }
    fn scan_header(&mut self, c: usize, k: usize) -> mzlab_core::Result<String> { self.s.scan_header(self.h, c, k) }
    fn chromatograms(&mut self, c: usize) -> mzlab_core::Result<String> { self.s.chromatograms(self.h, c) }
    fn chromatogram(&mut self, c: usize, id: &str) -> mzlab_core::Result<String> { self.s.chromatogram(self.h, c, id) }
    fn method(&mut self, c: usize) -> mzlab_core::Result<String> { self.s.method(self.h, c) }
    fn file_header(&mut self, c: usize) -> mzlab_core::Result<String> { self.s.file_header(self.h, c) }
}

struct Nativo {
    g: Vec<u8>,
    l: Box<dyn Reader>,
}

impl ReadAt for Nativo {
    fn read_at(&mut self, off: u64, buf: &mut [u8]) -> mzlab_core::Result<()> {
        self.g.read_at(off, buf)
    }
    fn reader(&mut self) -> Option<(&mut dyn Reader, usize)> {
        Some((&mut *self.l, 0))
    }
}

fn set(b: &[u8]) -> FileSet {
    FileSet {
        members: vec![Member {
            name: "hr.raw".into(),
            dim: b.len() as u64,
            data: Box::new(b.to_vec()),
            sha1: None,
        }],
    }
}

fn routes_and_src(mut l: Box<dyn Reader>, raw: &[u8]) -> (Routes<Vec<u8>>, Nativo) {
    let g = readers_mzml::guscio(&mut *l, 0).unwrap();
    let mut fs = set(raw);
    let members = upload::impronte(&mut fs).unwrap();
    let prep = upload::prepare_reader(&mut *l, 0, &members, "hr.raw").unwrap();
    let mut cur = std::io::Cursor::new(Vec::new());
    mzidx::build_reader(&prep.table, &mut *l, 0, &mut cur, 1 << 20).unwrap();
    let idx_bytes = cur.into_inner();
    let len = idx_bytes.len() as u64;
    let r = Routes::new(Index::open(idx_bytes, len).unwrap());
    r.idx.scans.iter().for_each(|s| assert!(s.k.is_some()));
    (r, Nativo { g, l })
}

#[test]
fn external_and_native_scaninfo_match_byte_for_byte_and_keep_native_fields() {
    let d = common_thermo_hr::folder("ext_scaninfo");
    let f = d.join("hr.raw");
    common_thermo_hr::generate(
        &f,
        &[
            "--scans",
            "6",
            "--peaks",
            "20",
            "--ms2",
            "2",
            "--ms2-peaks",
            "8",
            "--trailer",
            "30",
            "--dda",
            "--seed",
            "11",
        ],
    );
    let bytes = std::fs::read(&f).unwrap();
    let _ = std::fs::remove_dir_all(&d);

    let direct = mzlab_lettori::open_bare(set(&bytes), &Limits::sito()).unwrap();
    let mut sess = Sessions::default();
    let h = sess.insert(mzlab_lettori::open_bare(set(&bytes), &Limits::sito()).unwrap());
    let ext: Box<dyn Reader> = Box::new(ExternalReader::new(ViaSession { s: sess, h }).unwrap());

    let (mut rd, mut sd) = routes_and_src(direct, &bytes);
    let (mut re, mut se) = routes_and_src(ext, &bytes);

    for sid in [0usize, 1, 2] {
        let a = rd.scaninfo(sid, &mut sd).unwrap();
        let b = re.scaninfo(sid, &mut se).unwrap();
        assert_eq!(a, b, "scan {sid}");
        let v = json::parse(a.as_bytes()).unwrap();
        let pairs = v.get("pairs").unwrap().arr();
        let has = |prefix: &str| {
            pairs.iter().any(|p| {
                p.get("name")
                    .and_then(Value::str)
                    .is_some_and(|n| n.starts_with(prefix))
            })
        };
        assert!(
            has("thermo:noise"),
            "scan {sid} should keep thermo:noise*: {a}"
        );
        assert!(has("opentfraw."), "scan {sid} should keep opentfraw.*: {a}");
    }
}
