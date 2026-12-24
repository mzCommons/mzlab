//! The mzXML index is built from a few large reads of the file, not one per scan (a read is a call into JS in the browser), and gives the same rows as before.
#![cfg(feature = "aperti")]

mod common;

use common::mzxml::*;
use mzlab_core::error::Result;
use mzlab_core::idxread::ReadAt;
use std::cell::Cell;
use std::rc::Rc;

/// The bytes, the reads made of them and the bytes those reads took.
struct Counted(Vec<u8>, Rc<Cell<usize>>, Rc<Cell<usize>>);

impl ReadAt for Counted {
    fn read_at(&mut self, off: u64, buf: &mut [u8]) -> Result<()> {
        self.1.set(self.1.get() + 1);
        self.2.set(self.2.get() + buf.len());
        self.0.read_at(off, buf)
    }
}

fn long_run(n: u32) -> Vec<Sc> {
    (1..=n)
        .map(|i| {
            sc(
                i,
                if i % 3 == 1 { 1 } else { 2 },
                f64::from(i),
                20,
                (i % 3 != 1).then_some(400.5),
            )
        })
        .collect()
}

#[test]
fn the_index_of_many_scans_takes_few_reads_and_the_same_rows() {
    let scan = long_run(900);
    for attributes in [true, false] {
        let byte = mzxml(&scan, Opz { attributes, ..FLAT });
        let calls = Rc::new(Cell::new(0));
        let mut fs = common::file_set("campione.mzXML", Vec::new());
        fs.members[0].dim = byte.len() as u64;
        fs.members[0].data = Box::new(Counted(byte.clone(), calls.clone(), Rc::default()));
        let mut l = mzlab_lettori::open(fs, &mzlab_core::readers::Limits::sito()).unwrap();
        // opening: the header, the pass over the file for the starts of the scans, the windows of the index
        assert!(calls.get() < scan.len() / 10, "{} reads", calls.get());
        let mut r = open_mzxml(byte);
        let (a, b) = (l.index(0).unwrap().to_vec(), r.index(0).unwrap().to_vec());
        assert_eq!(a, b);
        assert_eq!(a.len(), scan.len());
        for (v, x) in a.iter().zip(&scan) {
            assert!((v.tic - x.it.iter().sum::<f64>()).abs() < 1e-6);
            assert_eq!(v.precursore, x.prec);
        }
    }
}

#[test]
fn the_index_of_long_scans_does_not_read_the_file_a_second_time() {
    let scan: Vec<Sc> = (1..=12)
        .map(|i| sc(i, 1, f64::from(i), 40_000, None))
        .collect();
    let byte = mzxml(
        &scan,
        Opz {
            zlib: false,
            ..FLAT
        },
    );
    assert!(byte.len() / scan.len() > 200_000, "{} bytes", byte.len());
    let taken = Rc::new(Cell::new(0));
    let mut fs = common::file_set("campione.mzXML", Vec::new());
    fs.members[0].dim = byte.len() as u64;
    fs.members[0].data = Box::new(Counted(byte.clone(), Rc::default(), taken.clone()));
    let l = mzlab_lettori::open(fs, &mzlab_core::readers::Limits::sito());
    assert!(l.is_ok());
    // the pass that finds the scans, then a few KB of each
    assert!(
        taken.get() < byte.len() + byte.len() / 5,
        "{} bytes read of {}",
        taken.get(),
        byte.len()
    );
}

#[test]
fn a_sha1_the_caller_knows_is_not_read_from_the_file_again() {
    let byte = mzxml(&long_run(30), FLAT);
    let taken = Rc::new(Cell::new(0));
    let mut fs = common::file_set("campione.mzXML", Vec::new());
    fs.members[0].dim = byte.len() as u64;
    fs.members[0].sha1 = Some("ab".repeat(20));
    fs.members[0].data = Box::new(Counted(byte.clone(), Rc::default(), taken.clone()));
    let mut l = mzlab_lettori::open(fs, &mzlab_core::readers::Limits::sito()).unwrap();
    taken.set(0);
    // the header asks for the same document
    assert!(l.mzml_header(0).unwrap().is_some());
    assert!(l.method(0).unwrap().contains(&"ab".repeat(20)));
    assert_eq!(taken.get(), 0);
    // unknown: the one of the bytes, as always
    let own = mzlab_core::method::sha1_hex_bytes(&byte);
    assert!(open_mzxml(byte).method(0).unwrap().contains(&own));
}

#[test]
fn peaks_broken_over_lines_give_the_values_of_one_line() {
    for zlib in [true, false] {
        let byte = mzxml(&long_run(6), Opz { zlib, ..FLAT });
        let text = String::from_utf8(byte.clone()).unwrap();
        let mut broken = String::new();
        for part in text.split_inclusive('>') {
            // the text of an element: a line of 60 characters at a time, as some converters write it
            match part.split_once("</peaks") {
                Some((body, end)) => {
                    for line in body.as_bytes().chunks(60) {
                        broken.push_str(std::str::from_utf8(line).unwrap());
                        broken.push_str("\r\n  ");
                    }
                    broken.push_str("</peaks");
                    broken.push_str(end);
                }
                None => broken.push_str(part),
            }
        }
        assert!(broken.len() > text.len());
        let (mut a, mut b) = (open_mzxml(byte), open_mzxml(broken.into_bytes()));
        for k in 0..6 {
            let (x, y) = (a.scan(0, k).unwrap(), b.scan(0, k).unwrap());
            assert!(!x.mz.is_empty());
            assert_eq!((x.mz, x.intensity), (y.mz, y.intensity));
        }
    }
}

/// Track the actual byte ranges requested through the browser/desktop boundary.
/// A warm index must not fetch peak arrays again, even without header totals.
struct Ranges(Vec<u8>, Rc<std::cell::RefCell<Vec<(u64, usize)>>>);

impl ReadAt for Ranges {
    fn read_at(&mut self, off: u64, buf: &mut [u8]) -> Result<()> {
        self.1.borrow_mut().push((off, buf.len()));
        self.0.read_at(off, buf)
    }
}

#[test]
fn first_trace_then_out_of_order_clicks_use_only_the_requested_scans() {
    use mzlab_core::readers::{tic_ms1, Limits};
    let mut scans = long_run(90);
    // Equal times, a stronger product and a second survey at the same time.
    scans[1].rt_s = scans[0].rt_s;
    scans[1].it.fill(8192.);
    scans[2].rt_s = scans[0].rt_s;
    scans[3].rt_s = scans[0].rt_s;
    scans[3].pol = "-";
    let survey: Vec<_> = scans.iter().filter(|s| s.level == 1).collect();
    for attributes in [true, false] {
        let bytes = mzxml(&scans, Opz { attributes, ..FLAT });
        let size = bytes.len();
        let log = Rc::new(std::cell::RefCell::new(Vec::new()));
        let mut fs = common::file_set("synthetic.mzXML", Vec::new());
        fs.members[0].dim = size as u64;
        fs.members[0].data = Box::new(Ranges(bytes, log.clone()));
        let mut reader = mzlab_lettori::open(fs, &Limits::sito()).unwrap();
        let (times, totals) = tic_ms1(reader.index(0).unwrap());
        assert_eq!(times.len(), survey.len());
        for (i, s) in survey.iter().enumerate() {
            assert!((times[i] - s.rt_s / 60.).abs() < 1e-10);
            assert!((totals[i] - s.it.iter().sum::<f64>()).abs() < 1e-6);
        }
        let cold: usize = log.borrow().iter().map(|r| r.1).sum();
        log.borrow_mut().clear();
        assert_eq!(tic_ms1(reader.index(0).unwrap()), (times, totals));
        assert!(log.borrow().is_empty());
        let mut clicked = 0;
        for k in [87, 3, 1, 0, 3] {
            let s = reader.scan(0, k).unwrap();
            let reads = log.take();
            assert_eq!(reads.len(), 1);
            assert!(reads[0].1 < size / 10);
            clicked += reads[0].1;
            assert_eq!(s.level, scans[k].level);
            assert_eq!(s.polarity, if scans[k].pol == "-" { -1 } else { 1 });
            assert_eq!(s.mz, scans[k].mz);
            for (j, &intensity) in scans[k].it.iter().enumerate() {
                assert_eq!(s.intensity_f64(j), intensity);
            }
        }
        eprintln!("header_totals={attributes} bytes={size} cold={cold} warm=0 clicks={clicked}");
    }
}
