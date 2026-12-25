//! The mzTab-M export read back by a small reader written here: sections, columns of every line against its header, the values against the table.

use std::collections::HashMap;

use mzlab_feat::export::Ctx;
use mzlab_feat::export_mztab::{mztab, mztab_with};
use mzlab_feat::samples::{propose, Sample};
use mzlab_feat::table::{Aligned, RowIdent, CELL_ABSENT, CELL_DETECTED, CELL_FILLED};

fn table() -> Aligned {
    let rows: [(f64, f64, [f64; 3], [u8; 3]); 2] = [
        (
            317.1642,
            5.5,
            [1e6, 2e6, 3e6],
            [CELL_DETECTED, CELL_FILLED, CELL_DETECTED],
        ),
        (
            300.2,
            7.0,
            [0.0, 0.0, 4e5],
            [CELL_ABSENT, CELL_ABSENT, CELL_DETECTED],
        ),
    ];
    let mut t = Aligned::with_capacity(3, 2);
    for (mz, rt, areas, states) in rows {
        t.mz.push(mz);
        t.rt.push(rt);
        for (a, s) in areas.iter().zip(states) {
            t.area.push(*a);
            t.height.push((*a / 10.0) as f32);
            t.apex_rt.push(rt as f32);
            t.width.push(0.1);
            t.state.push(s);
        }
    }
    t
}

fn samples() -> Vec<Sample> {
    let f: Vec<(String, String)> = ["blank 1.mzML", "t10.mzML", "t20.mzML"]
        .iter()
        .map(|n| (n.to_string(), "00".repeat(32)))
        .collect();
    propose(&f)
}

/// The sections of a file: `MTD` key → value, and for each of SML, SMF, SME the rows keyed by the header names.
struct Read {
    mtd: HashMap<String, String>,
    sml: Vec<HashMap<String, String>>,
    smf: Vec<HashMap<String, String>>,
    sme: Vec<HashMap<String, String>>,
}

fn read(text: &str) -> Read {
    let mut r = Read {
        mtd: HashMap::new(),
        sml: vec![],
        smf: vec![],
        sme: vec![],
    };
    let mut heads: HashMap<&str, Vec<&str>> = HashMap::new();
    for l in text.lines().filter(|l| !l.is_empty()) {
        let f: Vec<&str> = l.split('\t').collect();
        match f[0] {
            "COM" => assert_eq!(
                f[1],
                "This file carries quantification only; identification columns are not scored."
            ),
            "MTD" => {
                assert_eq!(f.len(), 3, "{l}");
                r.mtd.insert(f[1].to_string(), f[2].to_string());
            }
            h @ ("SMH" | "SFH" | "SEH") => {
                heads.insert(&h[..2], f);
            }
            k @ ("SML" | "SMF" | "SME") => {
                let key = if k == "SML" {
                    "SM"
                } else if k == "SMF" {
                    "SF"
                } else {
                    "SE"
                };
                let h = &heads[key];
                assert_eq!(f.len(), h.len(), "columns of {l}");
                let row: HashMap<String, String> = h
                    .iter()
                    .zip(&f)
                    .map(|(a, b)| (a.to_string(), b.to_string()))
                    .collect();
                match k {
                    "SML" => r.sml.push(row),
                    "SMF" => r.smf.push(row),
                    _ => r.sme.push(row),
                }
            }
            other => panic!("unknown line {other}"),
        }
    }
    r
}

#[test]
fn round_trip_of_the_table() {
    let (mut t, s) = (table(), samples());
    t.ident = RowIdent {
        neutral: vec![316.1569, 0.0],
        ion: vec![1, 1],
        src: vec![3, 1],
    };
    let c = Ctx {
        table: &t,
        samples: &s,
        view: None,
        table_sha256: "abcdef0123456789ff",
        polarity: 1,
    };
    let text = mztab(&c);
    // `MZLAB_MZTAB_OUT=<path>` keeps the synthetic file for the official validator (run by hand).
    if let Ok(path) = std::env::var("MZLAB_MZTAB_OUT") {
        std::fs::write(path, &text).unwrap();
    }
    let r = read(&text);

    assert_eq!(r.mtd["mzTab-version"], "2.0.0-M");
    assert_eq!(r.mtd["ms_run[1]-location"], "file:///blank%201.mzML");
    assert_eq!(
        r.mtd["ms_run[3]-scan_polarity[1]"],
        "[MS, MS:1000130, positive scan, ]"
    );
    assert_eq!(r.mtd["assay[2]-ms_run_ref"], "ms_run[2]");
    assert!(r.mtd["study_variable[1]-assay_refs"].starts_with("assay[1]"));

    assert_eq!((r.sml.len(), r.smf.len(), r.sme.len()), (2, 2, 0));
    // Areas: absent cells are NaN, never zero.
    assert_eq!(r.sml[0]["abundance_assay[1]"], "1000000");
    assert_eq!(r.sml[1]["abundance_assay[1]"], "NaN");
    assert_eq!(r.sml[1]["abundance_assay[3]"], "400000");
    // Retention time in seconds, m/z, charge.
    assert_eq!(r.smf[0]["exp_mass_to_charge"], "317.1642");
    assert_eq!(r.smf[0]["retention_time_in_seconds"], "330");
    assert_eq!(r.smf[1]["retention_time_in_seconds"], "420");
    assert_eq!(r.smf[0]["charge"], "1");
    // A named row carries only its adduct: no identity, no neutral mass without a database, no level raised.
    assert_eq!(r.smf[0]["adduct_ion"], "[M+H]+");
    assert_eq!(r.smf[1]["adduct_ion"], "null");
    assert_eq!(r.sml[0]["adduct_ions"], "[M+H]+");
    assert_eq!(r.sml[0]["theoretical_neutral_mass"], "null");
    assert_eq!(r.sml[0]["chemical_name"], "null");
    assert!(r.smf.iter().all(|m| m["SME_ID_REFS"] == "null"));
    assert!(r.sml.iter().all(|m| m["reliability"] == "4"));
    assert_eq!(r.sml[1]["adduct_ions"], "null");
    // The scheme of the reliability is declared (the validator asks for it); the unit is a term of the PSI-MS CV.
    assert_eq!(
        r.mtd["small_molecule-identification_reliability"],
        "[MS, MS:1002896, compound identification confidence level, ]"
    );
    assert_eq!(
        r.mtd["small_molecule-quantification_unit"],
        "[MS, MS:1001844, MS1 feature area, ]"
    );
    // No empty cell and no scientific notation anywhere in a table line.
    for l in text
        .lines()
        .filter(|l| l.starts_with("SM") || l.starts_with("SF"))
    {
        assert!(l.split('\t').all(|f| !f.is_empty()), "{l}");
        assert!(
            !l.split('\t')
                .skip(1)
                .any(|f| f.parse::<f64>().is_ok() && f.contains(['e', 'E'])),
            "{l}"
        );
    }
}

#[test]
fn same_bytes_every_time_and_negative_polarity() {
    let (t, s) = (table(), samples());
    let c = Ctx {
        table: &t,
        samples: &s,
        view: None,
        table_sha256: "ab",
        polarity: -1,
    };
    assert_eq!(mztab(&c), mztab(&c));
    let r = read(&mztab(&c));
    assert_eq!(
        r.mtd["ms_run[1]-scan_polarity[1]"],
        "[MS, MS:1000129, negative scan, ]"
    );
    assert_eq!(
        r.smf[0]["charge"], "1",
        "positive in both polarities (mzTab-M 2.0)"
    );
    assert!(r.sme.is_empty());
}

/// Opt-in state columns: off is the default bytes; on only appends `opt_assay[n]_cell_state` to the SML and SMF lines, with the words of the cells.
#[test]
fn cell_state_is_opt_in_and_appends_the_words() {
    let (mut t, s) = (table(), samples());
    t.state[1] = mzlab_feat::table::CELL_NA;
    let c = Ctx {
        table: &t,
        samples: &s,
        view: None,
        table_sha256: "ab",
        polarity: 1,
    };
    let off = mztab(&c);
    assert_eq!(off, mztab_with(&c, false));
    assert!(!off.contains("opt_"));
    let on = mztab_with(&c, true);
    let strip = |l: &str| {
        l.split('\t')
            .take(l.split('\t').count() - 3)
            .collect::<Vec<_>>()
            .join("\t")
    };
    let rows = |text: &str, tag: &str| -> Vec<String> {
        text.lines()
            .filter(|l| l.starts_with(tag))
            .map(String::from)
            .collect()
    };
    for tag in ["SMH\t", "SML\t", "SFH\t", "SMF\t"] {
        let (a, b) = (rows(&off, tag), rows(&on, tag));
        assert_eq!(a.len(), b.len());
        for (x, y) in a.iter().zip(&b) {
            assert_eq!(*x, strip(y), "{tag}");
        }
    }
    let smf = rows(&on, "SMF\t");
    assert!(smf[0].ends_with("\tdetected\tna\tdetected"), "{}", smf[0]);
    assert!(smf[1].ends_with("\tabsent\tabsent\tdetected"), "{}", smf[1]);
    assert!(rows(&on, "SMH\t")[0]
        .ends_with("opt_assay[1]_cell_state\topt_assay[2]_cell_state\topt_assay[3]_cell_state"));
}

/// The file mzLab writes is read back by its own import: the m/z and RT as written, the areas, the state of the cells and the groups.
#[test]
fn the_import_reads_the_file_back() {
    let (t, mut s) = (table(), samples());
    s[0].condition = "control".into();
    s[1].condition = "dose".into();
    s[2].condition = "dose".into();
    let c = Ctx {
        table: &t,
        samples: &s,
        view: None,
        table_sha256: "ab",
        polarity: -1,
    };
    let back = mzlab_feat::import::read_mztab(&mztab_with(&c, true), "x.mztab", 0).unwrap();
    assert_eq!(back.pol, -1);
    assert_eq!(back.samples, ["blank 1", "t10", "t20"]);
    let class: Vec<&str> = back.about.iter().map(|a| a.1.class.as_str()).collect();
    assert_eq!(class, ["blank, control", "dose, 10 min", "dose, 20 min"]);
    assert_eq!(back.left.unit, None, "an area");
    for (r, f) in back.features.iter().enumerate() {
        assert!((f.mz - t.mz[r]).abs() < 1e-5 && (f.rt - t.rt[r]).abs() < 1e-3);
        let areas: Vec<f64> = f.areas.iter().map(|a| a.1).collect();
        let had: Vec<f64> = t.area[r * 3..r * 3 + 3]
            .iter()
            .copied()
            .filter(|a| *a > 0.0)
            .collect();
        assert_eq!(areas, had);
    }
    let seen = back.features[0].detected.clone().unwrap();
    assert_eq!(seen, ["blank 1", "t20"], "t10 was filled");
}

/// Two times and two levels are different study variables, replicates of one are together and a file with nothing is in `all`.
#[test]
fn a_study_variable_is_one_condition() {
    let t = table();
    let names = |set: &dyn Fn(usize, &mut Sample)| {
        let mut s = samples();
        for (k, x) in s.iter_mut().enumerate() {
            x.kind = "sample".into();
            (x.group, x.time_min) = (String::new(), None);
            set(k, x);
        }
        let c = Ctx {
            table: &t,
            samples: &s,
            view: None,
            table_sha256: "abcdef0123456789ff",
            polarity: 1,
        };
        let r = read(&mztab(&c));
        (1..=3)
            .map_while(|n| {
                let k = format!("study_variable[{n}]");
                let refs = r.mtd.get(&format!("{k}-assay_refs"))?;
                Some(format!("{} = {refs}", r.mtd[&k]))
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(names(&|_, _| ()), ["all = assay[1]|assay[2]|assay[3]"]);
    let two_times = names(&|k, x| {
        x.condition = "UV".into();
        x.time_min = Some(if k < 2 { 15.0 } else { 30.0 });
    });
    assert_eq!(
        two_times,
        ["UV, 15 min = assay[1]|assay[2]", "UV, 30 min = assay[3]"]
    );
    let levels = names(&|k, x| {
        x.kind = "calibration".into();
        x.conc = Some([0.5, 5.0, 50.0][k]);
        x.unit = Some("mg/L".into());
    });
    assert_eq!(
        levels,
        [
            "calibration, 0.5 mg/L = assay[1]",
            "calibration, 5 mg/L = assay[2]",
            "calibration, 50 mg/L = assay[3]"
        ]
    );
    // the condition of a file read back from an mzTab-M: nothing is written twice, and 5 min is not taken for the end of 15 min
    let back = names(&|k, x| {
        (x.kind, x.condition, x.time_min) = match k {
            0 => ("t0".into(), "t0, UV".into(), Some(0.0)),
            1 => ("sample".into(), "UV, 15 min".into(), Some(15.0)),
            _ => ("sample".into(), "UV, 15 min".into(), Some(5.0)),
        };
    });
    assert_eq!(
        back,
        [
            "t0, UV = assay[1]",
            "UV, 15 min = assay[2]",
            "UV, 15 min, 5 min = assay[3]"
        ]
    );
}
