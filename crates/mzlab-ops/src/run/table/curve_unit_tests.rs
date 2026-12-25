//! Standards, QCs and samples written in more than one concentration unit.

use super::{close, line, log_has, run};

/// A dilution series named in ppb and ppm: the unit most standards have, each conversion in the log; a QC in a third unit has its accuracy.
#[test]
fn standards_in_several_mass_units_make_one_line() {
    let r = "sample,name,area\ns1,A,50\ns2,A,100\ns3,A,500\nq,A,200\nu,A,300\n";
    let head = "sample;level;concentration;unit;role\n";
    let rest = "s2;;1;ppm;standard\ns3;;5;ppm;standard\n";
    let mixed = format!("{head}s1;;500;ppb;standard\n{rest}q;;2000;\u{b5}g/L;qc\n");
    let plain = format!("{head}s1;;0.5;ppm;standard\n{rest}q;;2;ppm;qc\n");
    let ((doc, csv, warn), (one, want, _)) = (run(&[], r, &mixed), run(&[], r, &plain));
    assert_eq!(csv, want);
    assert_eq!(doc.get("curves"), one.get("curves"));
    assert!(log_has(
        &doc,
        "applied",
        "unit_converted",
        "500 ppb -> 0.5 ppm"
    ));
    let q: Vec<&str> = line(&csv, "A,q,").split(',').collect();
    close(q[9].parse().unwrap(), 100.0);
    // the QC is still told: its amount is not in the unit it was written in
    assert!(
        warn.contains(&"warn.flow.curve.unit".to_string()),
        "{warn:?}"
    );
}
