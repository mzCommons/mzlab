//! The entry points of the fuzz targets of the files that are not spectra (`tests/fuzz/ingressi_text.rs`) in the ordinary tests: small invented files, the same
//! files cut and with changed bytes, and the stored crashes (`tests/fuzz/regressioni/<target>/*`) must return, never panic.

#[path = "../../../tests/fuzz/ingressi_text.rs"]
mod ingressi_text;

use std::path::Path;

type Entry = fn(&[u8]);

const ENTRIES: [(&str, Entry); 4] = [
    ("archives", ingressi_text::archives),
    ("structures", ingressi_text::structures),
    ("tables", ingressi_text::tables),
    ("plans", ingressi_text::plans),
];

const MOL: &str = "\n  test\n\n  2  1  0  0  0  0  0  0  0  0999 V2000\n    0.0000    0.0000    0.0000 C   0  0\n    1.5000    0.0000    0.0000 O   0  0\n  1  2  1  0\nM  END\n";
const PLAN: &str = r#"{"format":"mzflow/2","inputs":[{"name":"a.mzML","type":"raw"}],"steps":[{"id":"idx","step":"index.mzidx@1","in":{"source":["file:a.mzML"]}}]}"#;
const QUANT: &str =
    "row ID,row m/z,row retention time,a.mzML Peak area\n1,100.5,1.25,2000\n2,200.25,2.5,3000\n";
const MGF: &str = "BEGIN IONS\nFEATURE_ID=1\nPEPMASS=100.5\n50 10\n60 20\nEND IONS\n";

/// Every reader of every target gets every seed, cut at each tenth and with one byte changed.
#[test]
fn every_entry_point_survives_the_seeds_and_degenerate_inputs() {
    let zip = b"PK\x05\x06\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0";
    let seeds: [&[u8]; 9] = [
        MOL.as_bytes(),
        PLAN.as_bytes(),
        QUANT.as_bytes(),
        MGF.as_bytes(),
        b"CC(=O)Oc1ccccc1C(=O)O",
        zip,
        b"",
        b"[[[[{\"a\":[",
        &[0xFF; 64],
    ];
    for (name, f) in ENTRIES {
        for reader in 0..10u8 {
            for seed in seeds {
                let whole = [&[reader], seed].concat();
                for k in 0..=10 {
                    f(&whole[..whole.len() * k / 10]);
                }
                for at in (1..whole.len()).step_by(7) {
                    for v in [0, b'9', b'-', 0xFF] {
                        let mut m = whole.clone();
                        m[at] = v;
                        f(&m);
                    }
                }
            }
        }
        eprintln!("{name}: ok");
    }
}

#[test]
fn the_stored_crashes_no_longer_crash() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fuzz/regressioni");
    for (name, f) in ENTRIES {
        let Ok(dir) = std::fs::read_dir(root.join(name)) else {
            continue;
        };
        for e in dir.flatten() {
            f(&std::fs::read(e.path()).unwrap());
        }
    }
}
