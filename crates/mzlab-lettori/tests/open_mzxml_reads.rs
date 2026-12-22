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
