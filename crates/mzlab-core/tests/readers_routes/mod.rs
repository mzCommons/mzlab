//! The routes that read a file besides its index, from the mzML and from the reader (helpers of `readers_mzidx.rs`).
use mzlab_core::idxread::{Index, ReadAt};
use mzlab_core::json::{self, Value};
use mzlab_core::mzmlhead::Mzml;
use mzlab_core::readers;
use mzlab_core::routes::{Query, Routes};
use mzlab_core::{fileroutes, itemroutes, lr, readers_mzml};

pub fn mzml_of(l: &mut dyn readers::Reader, c: usize) -> Vec<u8> {
    crate::conv_help::keep_flags()
        .write(l, c, Vec::new(), &mut |_, _| {})
        .unwrap()
}

/// A vendor file as the engine reads it: the mzML without its spectra (`readers_mzml::guscio`) and the reader for the scans.
struct Nativo<'a> {
    g: Vec<u8>,
    l: &'a mut dyn readers::Reader,
    c: usize,
}

impl ReadAt for Nativo<'_> {
    fn read_at(&mut self, off: u64, buf: &mut [u8]) -> mzlab_core::Result<()> {
        self.g.read_at(off, buf)
    }
    fn reader(&mut self) -> Option<(&mut dyn readers::Reader, usize)> {
        Some((&mut *self.l, self.c))
    }
}

/// The routes that read the file besides its index give the same JSON from the mzML (index `a`) and from the reader (index `b` + `guscio`).
pub fn same_routes(
    label: &str,
    mzml: &[u8],
    a: &[u8],
    b: &[u8],
    l: &mut dyn readers::Reader,
    c: usize,
) {
    let g = readers_mzml::guscio(l, c).unwrap();
    let (sa, sb) = (mzml.len() as u64, g.len() as u64);
    let mut ma = Mzml::new(mzml.to_vec(), sa);
    let mut mb = Mzml::new(Nativo { g, l, c }, sb);
    let mut ra = Routes::new(Index::open(a.to_vec(), a.len() as u64).unwrap());
    let mut rb = Routes::new(Index::open(b.to_vec(), b.len() as u64).unwrap());
    let name = format!("{label}.mzML");
    let sha = |v: String, r: &Routes<Vec<u8>>| {
        let s = r
            .idx
            .source
            .get("sha256")
            .and_then(Value::str)
            .unwrap_or("")
            .to_string();
        v.replace(&s, "SHA")
    };
    let ea = sha(lr::file_entry(&mut ra.idx, &mut ma, &name, 1).unwrap(), &ra);
    let eb = sha(lr::file_entry(&mut rb.idx, &mut mb, &name, 1).unwrap(), &rb);
    assert_eq!(ea, eb, "{label}: lr_entry");
    let ia = lr::open_items(&mut ra.idx, &mut ma, &name, &lr::Sample::default()).unwrap();
    let ib = lr::open_items(&mut rb.idx, &mut mb, &name, &lr::Sample::default()).unwrap();
    assert_eq!(ia.len(), ib.len(), "{label}: items");
    for (x, y) in ia.iter().zip(&ib) {
        assert_eq!(
            (sha(x.info.clone(), &ra), x.hr),
            (sha(y.info.clone(), &rb), y.hr),
            "{label}: lr_items"
        );
        let file = json::parse(x.info.as_bytes())
            .unwrap()
            .get("file")
            .and_then(Value::str)
            .unwrap_or("")
            .to_string();
        assert_eq!(
            itemroutes::item_method(&ra.idx, &mut ma, &file).unwrap(),
            itemroutes::item_method(&rb.idx, &mut mb, &file).unwrap(),
            "{label}: method {file}"
        );
    }
    let (ha, hb) = (ma.info_head().unwrap(), mb.info_head().unwrap());
    let fa = sha(
        fileroutes::fileinfo(&mut ra, &mut ma, &name, &ha).unwrap(),
        &ra,
    );
    let fb = sha(
        fileroutes::fileinfo(&mut rb, &mut mb, &name, &hb).unwrap(),
        &rb,
    );
    assert_eq!(fa, fb, "{label}: fileinfo");
    let (ca, cb) = (
        ma.chromatograms(ra.idx.scans.last().map_or(0, |s| s.end))
            .unwrap(),
        mb.chromatograms(0).unwrap(),
    );
    assert_eq!(
        fileroutes::mrm_transitions(&mut ma, &ca).unwrap(),
        fileroutes::mrm_transitions(&mut mb, &cb).unwrap(),
        "{label}: mrm"
    );
    same_scans(label, &mut ra, &mut rb, &mut ma, &mut mb);
}

/// The member `key` of the object, out of it.
fn take(v: &mut Value, key: &str) -> Option<Value> {
    let Value::Obj(o) = v else { return None };
    let at = o.iter().position(|(k, _)| k == key)?;
    Some(o.remove(at).1)
}

/// `scaninfo` and `/api/scan` of every n/10-th scan, from the mzML (`ra`, `ma`) and from the reader (`rb`, `mb`).
fn same_scans(
    label: &str,
    ra: &mut Routes<Vec<u8>>,
    rb: &mut Routes<Vec<u8>>,
    ma: &mut Mzml<Vec<u8>>,
    mb: &mut Mzml<Nativo<'_>>,
) {
    let n = ra.idx.scans.len();
    for sid in (0..n).step_by((n / 10).max(1)) {
        let a = ra.scaninfo(sid, &mut ma.r).unwrap();
        let b = rb.scaninfo(sid, &mut mb.r).unwrap();
        let mut va = json::parse(a.as_bytes()).unwrap();
        let mut vb = json::parse(b.as_bytes()).unwrap();
        let (k, c) = (rb.idx.scans[sid].k.unwrap(), mb.r.c);
        let want_pairs = mb.r.l.scan_header(c, k).unwrap();
        let want_json = mzlab_core::scaninfo::scaninfo(
            std::slice::from_ref(&rb.idx.scans[sid]),
            true,
            0,
            None,
            &mut mzlab_core::source::ReaderSource { l: &mut *mb.r.l, c },
        )
        .unwrap();
        let want_v = json::parse(want_json.as_bytes()).unwrap();
        assert_eq!(
            vb.get("pairs"),
            want_v.get("pairs"),
            "{label}: scaninfo pairs {sid} ({} fields)",
            want_pairs.len()
        );
        // resolution and flags of the peaks: the vendor file has them, the mzML has no place for them (#8655), so they are checked on their own
        for key in mzlab_core::scaninfo::PEAK_KEYS {
            let key = key.trim_matches([',', '"', ':']);
            let native = take(&mut vb, key);
            assert_eq!(native.as_ref(), want_v.get(key), "{label}: {key} {sid}");
            if let Some(m) = take(&mut va, key) {
                assert_eq!(Some(m), native, "{label}: {key} of the mzML {sid}");
            }
            if let Some(Value::Obj(lists)) = native {
                let len: Vec<usize> = lists.iter().map(|(_, v)| v.arr().len()).collect();
                assert!(
                    len.len() == 2 && len[0] == len[1] && len[0] > 0,
                    "{label}: {key} {sid}: one value for each m/z, {len:?}"
                );
            }
        }
        take(&mut va, "pairs");
        take(&mut vb, "pairs");
        assert_eq!(va, vb, "{label}: scaninfo scalars {sid}");
        let q = Query::parse(&format!("?sid={sid}"));
        assert_eq!(
            ra.mzml_route("/api/scan", &q, &mut ma.r).unwrap(),
            rb.mzml_route("/api/scan", &q, &mut mb.r).unwrap(),
            "{label}: scan {sid}"
        );
    }
}
