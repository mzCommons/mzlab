use super::*;
use mzlab_core::json::{self, Value};

/// Invented record shared with the engine, the app, the CLI and the `.wasm`: (2R,3E)-pent-3-en-2-ol, flat, without hydrogens.
const FIXTURE: &str = include_str!("../../../../tests/dati/fukui_view.json");

fn fixture(key: &str) -> String {
    let v = json::parse(FIXTURE.as_bytes()).unwrap();
    v.get(key).and_then(Value::str).unwrap().to_string()
}

fn ints(text: &str, key: &str) -> Vec<i64> {
    let v = json::parse(text.as_bytes()).unwrap();
    let list = v.get(key).unwrap().arr();
    list.iter().map(|x| x.f64().unwrap() as i64).collect()
}

fn refused(molfile: &str) -> String {
    drawn_json(molfile).unwrap_err().key.to_string()
}

/// A flat V2000 record of the given atoms and bonds (invented positions).
fn record(atoms: &[&str], bonds: &[(usize, usize, u8)], tail: &str) -> String {
    let mut s = format!(
        "t\n  t\n\n{:3}{:3}  0  0  0  0  0  0  0  0999 V2000\n",
        atoms.len(),
        bonds.len()
    );
    for (i, el) in atoms.iter().enumerate() {
        let y = if i % 2 == 0 { 0.0 } else { 0.75 };
        s += &format!(
            "{:10.4}{y:10.4}{:10.4} {el:<3} 0  0  0  0  0  0  0  0  0  0  0  0\n",
            i as f64 * 1.3,
            0.0
        );
    }
    for (a, b, o) in bonds {
        s += &format!("{a:3}{b:3}{o:3}  0\n");
    }
    s + tail + "M  END\n"
}

#[test]
fn the_drawing_of_the_fixture_gives_its_atoms_bonds_and_stereo() {
    let text = drawn_json(&fixture("molfile")).unwrap();
    assert_eq!(text, fixture("drawn"));
    // C5H10O: the six drawn atoms first, then ten hydrogens
    assert_eq!(ints(&text, "el")[..6], [6, 6, 6, 6, 8, 6]);
    assert_eq!(ints(&text, "el")[6..], [1; 10]);
    assert_eq!(ints(&text, "bonds").len(), 15 * 3);
    assert_eq!(ints(&text, "tetra").len(), 6, "one center");
    assert_eq!(ints(&text, "double")[4], 0, "one trans double bond");
    assert!(text.contains("\"open_stereo\":0"));
}

#[test]
fn stereo_that_is_not_drawn_is_counted_and_not_guessed() {
    let flat: String = fixture("molfile")
        .lines()
        .map(|l| {
            // a bond row with a wedge or a hash loses it
            let wedge = l.len() == 12 && matches!(&l[9..12], "  1" | "  6");
            (if wedge {
                format!("{}  0", &l[..9])
            } else {
                l.to_string()
            }) + "\n"
        })
        .collect();
    let text = drawn_json(&flat).unwrap();
    assert!(ints(&text, "tetra").is_empty());
    assert!(text.contains("\"open_stereo\":1"), "{text}");
}

#[test]
fn an_aromatic_ring_is_marked_with_order_4() {
    let ring: Vec<_> = (1..=6).map(|i| (i, i % 6 + 1, 1 + (i % 2) as u8)).collect();
    let text = drawn_json(&record(&["C"; 6], &ring, "")).unwrap();
    let orders: Vec<i64> = ints(&text, "bonds").chunks(3).map(|b| b[2]).collect();
    assert_eq!(orders[..6], [4; 6]);
    assert_eq!(orders[6..], [1; 6], "the C-H bonds stay single");
}

#[test]
fn what_the_engine_cannot_take_is_refused_with_the_keys_of_the_gate() {
    assert_eq!(refused("junk"), "error.fukui.parse");
    assert_eq!(
        refused(&record(&["C", "O"], &[], "")),
        "error.fukui.mixture"
    );
    let ion = record(&["C", "O"], &[(1, 2, 1)], "M  CHG  1   2  -1\n");
    assert_eq!(refused(&ion), "error.fukui.notNeutral");
    let radical = record(&["C", "O"], &[(1, 2, 1)], "M  RAD  1   2   2\n");
    assert_eq!(refused(&radical), "error.fukui.notNeutral");
    // silicon has parameters but no bond lengths for the shape
    assert_eq!(
        refused(&record(&["C", "Si"], &[(1, 2, 1)], "")),
        "error.fukui.element"
    );
    let e = drawn_json(&record(&["C", "Na"], &[(1, 2, 1)], "")).unwrap_err();
    assert_eq!(e.key, "error.fukui.element");
}
