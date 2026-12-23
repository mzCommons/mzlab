//! `known` on an invented file: the second ask reads no peak, another file is measured, and a worker takes the numbers of another one.

use std::cell::Cell;
use std::rc::Rc;

use mzlab_core::idxread::Index;

use super::*;
use crate::mzscatter::tests::index_of;
use crate::recipe::Recipe;

/// A reader that counts the bytes it gives.
struct Counted(Vec<u8>, Rc<Cell<usize>>);

impl ReadAt for Counted {
    fn read_at(&mut self, off: u64, buf: &mut [u8]) -> Result<()> {
        self.1.set(self.1.get() + buf.len());
        self.0.read_at(off, buf)
    }
}

/// The recipe of the file `bytes` and the bytes read to make it.
fn recipe(bytes: &[u8]) -> (String, usize) {
    let n = Rc::new(Cell::new(0));
    let len = bytes.len() as u64;
    let mut ix = Index::open(Counted(bytes.to_vec(), n.clone()), len).unwrap();
    n.set(0);
    let r = Recipe::for_index_estimated_measured_in(&mut ix, None).unwrap();
    (format!("{r:?}"), n.get())
}

/// The answers of `take` or of the store about the file `bytes`.
fn about(bytes: &[u8], from: &[f64]) -> Vec<f64> {
    let mut ix = Index::open(bytes.to_vec(), bytes.len() as u64).unwrap();
    let si = ix.survey_of(None).unwrap();
    let sums = ix.whole_sums(si).unwrap();
    from.chunks(WIDTH)
        .filter(|k| k[1..11] == sums)
        .flatten()
        .copied()
        .collect()
}

#[test]
fn a_file_is_measured_once_and_its_numbers_go_to_another_worker() {
    let (a, b) = (
        index_of(120, |_| (12.0, 1e5)),
        index_of(120, |_| (15.0, 1.1e5)),
    );
    let (first, read) = recipe(&a);
    assert!(read > 0);
    assert_eq!(recipe(&a), (first.clone(), 0), "the same file again");
    let (other, read) = recipe(&b);
    assert!(read > 0, "another file is measured");
    assert_ne!(first, other);

    let told = take();
    let told = about(&a, &told);
    assert!(!told.is_empty() && told.len().is_multiple_of(WIDTH));
    // the store of a worker that has seen nothing
    let mut s = store();
    let sums = told[1..11].to_vec();
    s.all.retain(|k| k[1..11] != sums[..]);
    drop(s);
    put(&told);
    put(&told);
    let kept = store().all.iter().filter(|k| k[1..11] == sums[..]).count();
    assert_eq!(kept * WIDTH, told.len(), "each answer once");
    assert_eq!(recipe(&a), (first, 0), "told by another worker");
    assert!(about(&a, &take()).is_empty(), "nothing measured here");
}

#[test]
fn a_section_with_no_answer_is_asked_once() {
    let bytes = index_of(40, |_| (9.0, 1.2e5));
    let mut ix = Index::open(bytes.clone(), bytes.len() as u64).unwrap();
    let si = ix.survey_of(None).unwrap();
    assert!(ix.whole_sums(si).is_some());
    assert!(ix.whole_sums(ix.sections.len()).is_none());
    let asked = Cell::new(0);
    for _ in 0..2 {
        let x = or_measure(&mut ix, si, (99.0, 0.0), |_| {
            asked.set(asked.get() + 1);
            Ok(None)
        });
        assert_eq!(x.unwrap(), None);
    }
    assert_eq!(asked.get(), 1);
}
