//! Small invented cases whose answer follows from the masses of the pieces.

use super::super::tp_products::{kinds_of, products};
use super::*;
use mzlab_mol::Mol as Record;

struct Case {
    parent: Mol,
    list: Vec<Product>,
}

fn case(parent: &str, product: &str) -> Case {
    let rec = Record::from_smiles(parent).unwrap();
    let graph = |s: &str| Mol::from_record(&Record::from_smiles(s).unwrap(), true).unwrap();
    let kinds = kinds_of(&graph(parent).formula(), &graph(product).formula()).unwrap();
    Case {
        parent: graph(parent),
        list: products(&rec, kinds),
    }
}

fn spectra<'a>(product: &'a [(f64, f64)], parent: &'a [(f64, f64)]) -> Spectra<'a> {
    Spectra {
        product,
        parent,
        positive: true,
        resolution: Resolution::High,
    }
}

/// Two rings joined by an amide. The benzoyl ion is 105.0335, with an oxygen 121.0284.
const PARENT: &str = "O=C(c1ccccc1)NCc1ccncc1";
const PRODUCT: &str = "O=C(c1ccc(O)cc1)NCc1ccncc1";

#[test]
fn an_empty_spectrum_leaves_only_the_mark_of_the_unstable_ones() {
    let c = case(PARENT, PRODUCT);
    let p = probabilities(&c.list, &c.parent, &spectra(&[], &[]));
    assert!((p.iter().sum::<f64>() - 1.0).abs() < 1e-12);
    let stable: Vec<f64> = c
        .list
        .iter()
        .zip(&p)
        .filter(|x| !x.0.unstable)
        .map(|x| *x.1)
        .collect();
    assert!(stable.iter().all(|x| (x - stable[0]).abs() < 1e-12));
}

#[test]
fn a_shifted_piece_puts_the_change_on_its_side() {
    let c = case(PARENT, PRODUCT);
    let parent = [
        (105.0335, 100.0),
        (93.0573, 40.0),
        (77.0386, 60.0),
        (92.0495, 30.0),
    ];
    let moved = [
        (121.0284, 100.0),
        (93.0335, 50.0),
        (93.0573, 40.0),
        (92.0495, 30.0),
    ];
    let still = [
        (105.0335, 100.0),
        (77.0386, 60.0),
        (109.0522, 40.0),
        (108.0444, 30.0),
    ];
    let zone = |s: &[(f64, f64)]| {
        let p = probabilities(&c.list, &c.parent, &spectra(s, &parent));
        answer(&c.list, &c.parent, &p, Resolution::High).unwrap()
    };
    // atoms 2 to 7 are the benzoyl ring, 10 to 15 the pyridine
    let (a, b) = (zone(&moved), zone(&still));
    assert!(a.zone.contains(&3) && !a.zone.contains(&11), "{a:?}");
    assert!(b.zone.contains(&11) && !b.zone.contains(&3), "{b:?}");
    // the CH2 next to the pyridine is in every piece that moved, so the second spectrum cannot leave it out
    assert_eq!((a.says, b.says), ("zone", "open"), "{a:?} {b:?}");
}

#[test]
fn unit_resolution_never_names_one_structure() {
    let c = case("COc1ccc(CCN(C)C)cc1", "Oc1ccc(CCN(C)C)cc1");
    let p = vec![0.99, 0.01];
    assert_eq!(c.list.len(), 2);
    let says = |r| answer(&c.list, &c.parent, &p, r).unwrap().says;
    assert_eq!(says(Resolution::High), "structure");
    assert_eq!(says(Resolution::Unit), "zone");
}

#[test]
fn the_kept_structures_hold_the_share_and_their_ties() {
    let c = case("Cc1ccccc1", "OCc1ccccc1");
    let kept = |p: &[f64]| {
        answer(&c.list, &c.parent, p, Resolution::High)
            .unwrap()
            .kept
    };
    assert_eq!(kept(&[0.6, 0.36, 0.03, 0.01]), [true, true, false, false]);
    assert_eq!(kept(&[0.6, 0.3, 0.05, 0.05]), [true, true, true, true]);
    assert!(answer(&[], &c.parent, &[], Resolution::High).is_none());
}

#[test]
fn close_peaks_are_one_and_the_precursor_is_out() {
    let s = [
        (200.0, 50.0),
        (100.0010, 10.0),
        (100.0, 10.0),
        (150.0, 0.4),
        (99.0, 40.0),
    ];
    let u = used(&s, 200.2, Resolution::High);
    assert_eq!(u.len(), 2);
    assert!((u[0].0 - 99.0).abs() < 1e-9 && (u[0].1 - 0.8).abs() < 1e-9);
    assert!((u[1].0 - 100.0005).abs() < 1e-9 && (u[1].1 - 0.2).abs() < 1e-9);
    assert_eq!(used(&[], 200.0, Resolution::Unit), []);
}
