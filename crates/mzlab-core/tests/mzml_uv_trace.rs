//! An mzML with the UV spectra of a diode array and no absorption chromatogram, as msconvert writes a run of such a detector: the index gives it the row
//! of the total trace, so the open routes say `pda`, the trace is the sum of each spectrum, and opening does not read the spectra. Synthetic data.
#![allow(clippy::unwrap_used)]

use base64::Engine;
use mzlab_core::idxread::{Index, ReadAt};
use mzlab_core::itemroutes::{item_method, pda_trace};
use mzlab_core::json::{parse, Value};
use mzlab_core::lr::{file_entry, open_items, Sample};
use mzlab_core::mzidx::build_mzml_to_vec;
use mzlab_core::mzmlhead::Mzml;
use mzlab_core::upload::prepare_in;

/// The file, with the bytes read from it.
struct Counting(Vec<u8>, u64);
impl ReadAt for Counting {
    fn read_at(&mut self, off: u64, out: &mut [u8]) -> mzlab_core::Result<()> {
        self.1 += out.len() as u64;
        self.0.read_at(off, out)
    }
}

fn array(term: &str, v: &[f64]) -> String {
    let raw: Vec<u8> = v.iter().flat_map(|x| x.to_le_bytes()).collect();
    let text = base64::engine::general_purpose::STANDARD.encode(raw);
    format!(
        "<binaryDataArray encodedLength=\"{}\"><cvParam accession=\"MS:1000523\" name=\"64-bit float\"/><cvParam accession=\"{term}\" name=\"x\"/><binary>{text}</binary></binaryDataArray>",
        text.len()
    )
}

fn spectrum(i: usize, kind: &str, rt: f64, arrays: &[String]) -> String {
    format!(
        "<spectrum index=\"{i}\" id=\"s={i}\" defaultArrayLength=\"200\">{kind}<scanList count=\"1\"><scan><cvParam accession=\"MS:1000016\" name=\"scan start time\" value=\"{rt}\" unitName=\"minute\"/></scan></scanList><binaryDataArrayList count=\"{}\">{}</binaryDataArrayList></spectrum>\n",
        arrays.len(),
        arrays.concat()
    )
}

const UV: &str = "<cvParam accession=\"MS:1000804\" name=\"electromagnetic radiation spectrum\"/>";
const MS1: &str = "<cvParam accession=\"MS:1000511\" name=\"ms level\" value=\"1\"/>";

/// `uv` optical spectra of 200 wavelengths, a scan before each of the first `scans`, and the chromatograms `chroms`. The spectrum `k` is `k + 1` everywhere.
fn mzml(uv: usize, scans: usize, chroms: &str) -> Vec<u8> {
    let nm: Vec<f64> = (0..200).map(|k| 210.0 + k as f64).collect();
    let mut s = format!(
        "<?xml version=\"1.0\"?><mzML><run id=\"r\"><spectrumList count=\"{}\">\n",
        uv + scans
    );
    let mut i = 0;
    for k in 0..uv {
        let rt = k as f64 * 0.01;
        if k < scans {
            s += &spectrum(i, MS1, rt, &[]);
            i += 1;
        }
        let ab = vec![(k + 1) as f64; nm.len()];
        let arrays = [array("MS:1000617", &nm), array("MS:1000515", &ab)];
        s += &spectrum(i, UV, rt + 0.002, &arrays);
        i += 1;
    }
    s += "</spectrumList>";
    s += chroms;
    s += "</run></mzML>\n";
    s.into_bytes()
}

fn open(data: &[u8]) -> (Index<Vec<u8>>, Mzml<Counting>) {
    let mut data = data.to_vec();
    let size = data.len() as u64;
    let p = prepare_in(&mut data, size, "uv.mzML", None, None).unwrap();
    let (idx, _) = build_mzml_to_vec(&p.table, &data, 64 << 20).unwrap();
    let n = idx.len() as u64;
    (
        Index::open(idx, n).unwrap(),
        Mzml::new(Counting(data, 0), size),
    )
}

fn json(s: &str) -> Value {
    parse(s.as_bytes()).unwrap()
}

fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::str).unwrap()
}

fn numbers(v: &Value, k: &str) -> Vec<f64> {
    v.get(k)
        .unwrap()
        .arr()
        .iter()
        .filter_map(Value::f64)
        .collect()
}

/// The checks both files share, and the bytes the open routes read: `kind` is the kind of the item, `chromatograms` what the file declares.
fn check(data: &[u8], uv: usize, kind: &str, chromatograms: f64) -> u64 {
    let (mut idx, mut m) = open(data);
    file_entry(&mut idx, &mut m, "uv.mzML", data.len() as u64).unwrap();
    let items = open_items(&mut idx, &mut m, "uv.mzML", &Sample::default()).unwrap();
    let info = json(&items[0].info);
    let method = json(&item_method(&idx, &mut m, "uv.mzML").unwrap());
    let read = m.r.1;
    for v in [&info, &method] {
        assert_eq!(v.get("pda").and_then(Value::bool), Some(true));
    }
    assert_eq!((text(&info, "kind"), text(&method, "kind")), (kind, kind));
    let declared = info.get("chromatograms").and_then(Value::f64);
    assert_eq!(
        declared,
        Some(chromatograms),
        "the row is not one of the file"
    );

    let end = idx.scans.last().map_or(0, |s| s.end);
    let chroms = idx.layout.chromatograms(&mut m, end).unwrap();
    let facts = idx.layout.facts(&mut m, end, 0, false).unwrap();
    let last = ((uv - 1) as f64 * 0.01 + 0.002) * 1e4;
    assert_eq!(facts.pda_rt, Some((0.002, last.round() / 1e4, uv as i64)));
    let t = json(&pda_trace(&mut m, &chroms).unwrap());
    let (rt, y) = (numbers(&t, "rt"), numbers(&t, "y"));
    assert_eq!((rt.len(), rt[0], rt[1]), (uv, 0.002, 0.012));
    let want: Vec<f64> = (1..=uv).map(|k| 200.0 * k as f64).collect();
    assert_eq!(y, want, "each point is the sum of its spectrum");
    read
}

#[test]
fn uv_spectra_among_the_scans_give_the_total_trace() {
    let data = mzml(1500, 40, "");
    let read = check(&data, 1500, "full", 0.0);
    assert!(
        read < data.len() as u64 / 2,
        "opening read {read} bytes of {}",
        data.len()
    );
}

#[test]
fn a_file_of_uv_spectra_alone_is_not_empty() {
    check(&mzml(300, 0, ""), 300, "pda", 0.0);
}

#[test]
fn a_file_with_a_trace_of_its_own_keeps_it() {
    let own = format!(
        "<chromatogramList count=\"1\"><chromatogram index=\"0\" id=\"TWC\" defaultArrayLength=\"2\"><cvParam accession=\"MS:1000813\" name=\"x\"/><binaryDataArrayList count=\"2\">{}{}</binaryDataArrayList></chromatogram></chromatogramList>",
        array("MS:1000595", &[0.5, 1.5]),
        array("MS:1000515", &[7.0, 9.0])
    );
    let (idx, mut m) = open(&mzml(5, 5, &own));
    let end = idx.scans.last().map_or(0, |s| s.end);
    let chroms = idx.layout.chromatograms(&mut m, end).unwrap();
    assert_eq!(chroms.len(), 1);
    let t = json(&pda_trace(&mut m, &chroms).unwrap());
    assert_eq!(numbers(&t, "y"), [7.0, 9.0]);
}
