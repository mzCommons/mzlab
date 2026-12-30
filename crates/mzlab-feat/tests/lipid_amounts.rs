//! `lipid-amounts/1` on an invented mixture: the areas are made from known amounts, a response per class and a drift per sample, over two batches.
use mzlab_feat::import::flow::{lipids, route};
use serde_json::Value;

const SAMPLES: [&str; 4] = ["A1", "A2", "B1", "B2"];
/// The signal of each injection. Batch B sees a third of batch A.
const DRIFT: [f64; 4] = [1.0, 0.8, 0.3, 0.25];

struct Row {
    id: &'static str,
    mz: f64,
    /// Area per unit of amount, and the amount in each sample.
    response: f64,
    amount: [f64; 4],
    /// `(name, adduct)` of each annotation.
    names: &'static [(&'static str, &'static str)],
}

const fn row(
    id: &'static str,
    mz: f64,
    response: f64,
    amount: [f64; 4],
    names: &'static [(&'static str, &'static str)],
) -> Row {
    Row {
        id,
        mz,
        response,
        amount,
        names,
    }
}

const H: &str = "[M+H]+";
const NH4: &str = "[M+NH4]+";

fn mixture() -> Vec<Row> {
    vec![
        // The standards: 10 and 5 nM of PC, 2 and 4 nM of TG, by batch.
        row("1", 700.0, 100.0, [10.0, 10.0, 5.0, 5.0], &[]),
        row("2", 800.0, 40.0, [2.0, 2.0, 4.0, 4.0], &[]),
        row("3", 760.5, 100.0, [3.0, 4.0, 5.0, 6.0], &[("PC 34:1", H)]),
        // The same lipid under two names of one sum: one line, counted once.
        row(
            "4",
            786.5,
            100.0,
            [1.0, 1.0, 2.0, 2.0],
            &[("PC 16:0_20:2", H), ("PC 18:1_18:1", H)],
        ),
        // The sodium adduct of row 3: its signal is not another lipid.
        row(
            "5",
            782.5,
            20.0,
            [3.0, 4.0, 5.0, 6.0],
            &[("PC 34:1", "[M+Na]+")],
        ),
        // An isomer at another time: another signal of the same sum.
        row("6", 760.6, 100.0, [0.5, 0.0, 0.5, 0.5], &[("PC 34:1", H)]),
        row("7", 850.8, 40.0, [7.0, 7.0, 7.0, 7.0], &[("TG 52:2", NH4)]),
        row(
            "8",
            540.5,
            60.0,
            [1.0, 2.0, 3.0, 4.0],
            &[("Cer d18:1/16:0", H)],
        ),
        // Two classes for one signal, and a name nobody can read.
        row(
            "9",
            720.5,
            90.0,
            [1.0; 4],
            &[("PC 32:0", H), ("PE 35:0", H)],
        ),
        row("10", 900.5, 90.0, [1.0; 4], &[("Mystery 7", H)]),
    ]
}

fn files(rows: &[Row]) -> [(&'static str, Vec<u8>); 2] {
    let mut table = String::from("id,mz,rt");
    for s in SAMPLES {
        table += &format!(",datafile:{s}.mzML:feature_state,datafile:{s}.mzML:area");
    }
    let mut names = String::from("id,compound_name,method,adduct\n");
    for (k, r) in rows.iter().enumerate() {
        table += &format!("\n{},{},{}", r.id, r.mz, 5.0 + k as f64 / 10.0);
        for (amount, drift) in r.amount.iter().zip(DRIFT) {
            let area = amount * r.response * drift;
            let state = if area > 0.0 { "DETECTED" } else { "UNKNOWN" };
            table += &format!(",{state},{area}");
        }
        for (name, adduct) in r.names {
            names += &format!("{},\"{name}\",matchedlipid,{adduct}\n", r.id);
        }
    }
    [
        ("table.csv", (table + "\n").into_bytes()),
        ("names.csv", names.into_bytes()),
    ]
}

const STANDARDS: &str = "id,class,conc,unit,sample
1,PC,10,nM,A1.mzML
1,PC,0.01,µmol/L,A2
1,PC,5,nM,B1
1,PC,5,nM,B2
2,TG,2,nM,
2,TG,4,nM,B1
2,TG,4,nM,B2
";

fn run(rows: &[Row], standards: &str) -> Value {
    let f = files(rows);
    let f: Vec<(&str, &[u8])> = f.iter().map(|x| (x.0, &x.1[..])).collect();
    serde_json::from_str(&lipids(&f, "positive", standards.as_bytes()).unwrap().0).unwrap()
}

fn error(standards: &str) -> String {
    let f = files(&mixture());
    let f: Vec<(&str, &[u8])> = f.iter().map(|x| (x.0, &x.1[..])).collect();
    let e = lipids(&f, "positive", standards.as_bytes()).unwrap_err();
    assert_eq!(e.key, "err.lipid.standards");
    e.to_json()
}

fn class<'a>(v: &'a Value, name: &str) -> &'a Value {
    let all = v["classes"].as_array().unwrap();
    all.iter().find(|c| c["class"] == name).unwrap()
}

/// The values of a class or a lipid against the known amounts.
fn near(values: &Value, truth: [f64; 4]) {
    for (v, t) in values.as_array().unwrap().iter().zip(truth) {
        let got = v["value"].as_f64().unwrap();
        assert!((got / t - 1.0).abs() < 1e-9, "{got} is not {t}");
    }
}

fn reason<'a>(v: &'a Value, id: &str) -> &'a str {
    let all = v["excluded"].as_array().unwrap();
    all.iter().find(|e| e["id"] == id).unwrap()["reason"]
        .as_str()
        .unwrap()
}

fn warned(v: &Value, key: &str) -> bool {
    v["warnings"].as_array().unwrap().iter().any(|w| w == key)
}

#[test]
fn a_known_mixture_comes_back_over_two_batches() {
    let v = run(&mixture(), STANDARDS);
    assert_eq!(v["schema"], "lipid-amounts/1");
    assert_eq!(v["validation"], "synthetic mixture only");
    let pc = class(&v, "PC");
    assert_eq!(
        (&pc["result"], &pc["unit"], &pc["adduct"]),
        (&"absolute".into(), &"nM".into(), &H.into())
    );
    // Row 3 + row 6, then row 4 once under the sum its two names share.
    near(&pc["totals"], [4.5, 5.0, 7.5, 8.5]);
    let lipid = |k: usize| &pc["lipids"][k];
    assert_eq!(lipid(0)["shorthand"], "PC 34:1");
    assert_eq!(lipid(0)["rows"], serde_json::json!(["3", "6"]));
    near(&lipid(0)["values"], [3.5, 4.0, 5.5, 6.5]);
    assert_eq!(lipid(1)["shorthand"], "PC 36:2");
    assert_eq!(
        lipid(1)["alternatives"],
        serde_json::json!(["PC 16:0_20:2", "PC 18:1_18:1"])
    );
    near(&lipid(1)["values"], [1.0, 1.0, 2.0, 2.0]);
    near(&class(&v, "TG")["totals"], [7.0; 4]);
    assert_eq!(reason(&v, "5"), "other_adduct");
    assert_eq!(reason(&v, "9"), "competing_classes");
    assert_eq!(reason(&v, "10"), "name_not_read");
    assert!(warned(&v, "warn.lipid.excluded"));
}

#[test]
fn a_class_total_is_the_sum_of_its_lipids() {
    let v = run(&mixture(), STANDARDS);
    for c in v["classes"].as_array().unwrap() {
        for k in 0..SAMPLES.len() {
            let sum = |key: &str| -> f64 {
                let all = c["lipids"].as_array().unwrap();
                all.iter()
                    .filter_map(|l| l["values"][k][key].as_f64())
                    .sum()
            };
            for key in ["area", "value"] {
                let total = c["totals"][k][key].as_f64().unwrap();
                assert!((sum(key) / total - 1.0).abs() < 1e-12);
            }
        }
    }
}

#[test]
fn without_a_standard_of_the_class_a_result_is_relative() {
    let v = run(&mixture(), STANDARDS);
    let cer = class(&v, "Cer");
    assert_eq!(
        (&cer["result"], &cer["why"], &cer["unit"]),
        (&"relative".into(), &"no_standard".into(), &"area".into())
    );
    assert_eq!(cer["totals"][0]["value"], cer["totals"][0]["area"]);
    assert!(warned(&v, "warn.lipid.relative"));
    // The standard of another class gives a ratio, never a concentration.
    let v = run(
        &mixture(),
        "id,class,conc,unit,used_for\n1,PC,10,nM,PC|Cer\n",
    );
    let cer = class(&v, "Cer");
    assert_eq!(cer["result"], "relative");
    assert_eq!(cer["why"], "standard_of_another_class");
    assert_eq!(cer["unit"], "ratio to the standard");
    near(&cer["totals"], [0.06, 0.12, 0.36, 0.48]);
    assert_eq!(class(&v, "PC")["result"], "absolute");
    assert_eq!(class(&v, "TG")["why"], "no_standard");
}

#[test]
fn an_unknown_unit_is_never_an_absolute_result() {
    let v = run(&mixture(), "id,class,conc,unit\n1,PC,10,drops\n");
    let pc = class(&v, "PC");
    assert_eq!(
        (&pc["result"], &pc["why"]),
        (&"relative".into(), &"unit_not_convertible".into())
    );
    // A mass and an amount do not meet without a molar mass.
    let v = run(
        &mixture(),
        "id,class,conc,unit,sample\n1,PC,10,nM,\n1,PC,10,ng/mL,B1\n",
    );
    assert_eq!(class(&v, "PC")["result"], "relative");
}

#[test]
fn a_standard_that_is_not_there_gives_no_value() {
    let mut rows = mixture();
    rows[0].amount[2] = 0.0;
    let v = run(&rows, STANDARDS);
    let total = &class(&v, "PC")["totals"][2];
    assert!(total["value"].is_null() && total["area"].as_f64().unwrap() > 0.0);
    assert_eq!(total["reason"], "standard_not_found_in_the_sample");
    assert!(warned(&v, "warn.lipid.standardMissing"));
    // A line for some samples only, and an id the table does not have.
    let v = run(
        &mixture(),
        "id,class,conc,unit,sample\n1,PC,10,nM,A1\n77,TG,2,nM,\n",
    );
    let pc = class(&v, "PC");
    near(&serde_json::json!([pc["totals"][0]]), [4.5, 0.0, 0.0, 0.0]);
    assert_eq!(pc["totals"][1]["reason"], "no_standard_for_the_sample");
    assert_eq!(class(&v, "TG")["why"], "standard_not_in_table");
    assert!(warned(&v, "warn.lipid.standardNotInTable"));
}

#[test]
fn dilution_and_response_factor_enter_once() {
    let v = run(
        &mixture(),
        "id;class;conc;unit;dilution;response_factor\n2;TG;2;nM;10;0,5\n",
    );
    let tg = &class(&v, "TG")["totals"];
    near(&serde_json::json!([tg[0], tg[1]]), [140.0, 140.0, 0.0, 0.0]);
}

#[test]
fn the_order_of_the_rows_changes_nothing_in_the_values() {
    let mut turned = mixture();
    turned.reverse();
    let (a, b) = (run(&mixture(), STANDARDS), run(&turned, STANDARDS));
    for name in ["PC", "TG", "Cer"] {
        for (x, y) in class(&a, name)["totals"]
            .as_array()
            .unwrap()
            .iter()
            .zip(class(&b, name)["totals"].as_array().unwrap())
        {
            let v = |t: &Value| t["value"].as_f64().unwrap();
            assert!((v(x) / v(y) - 1.0).abs() < 1e-12);
        }
    }
}

#[test]
fn a_wrong_standards_file_says_where() {
    for (text, part) in [
        ("", "empty"),
        ("id,class,conc\n1,PC,10\n", "no column unit"),
        ("id,class,conc,unit\n", "no standard"),
        ("id,class,conc,unit\n1,PC,0,nM\n", "line 2, conc"),
        ("id,class,conc,unit\n1,,10,nM\n", "line 2, class"),
        (
            "id,class,conc,unit\n1,PC,1,nM\n2,PC,1,nM\n",
            "line 3: a second standard for PC",
        ),
        ("id,class,conc,unit,sample\n1,PC,1,nM,Z9\n", "no sample Z9"),
        (
            "id,class,conc,unit,dilution\n1,PC,1,nM,-2\n",
            "line 2, dilution",
        ),
    ] {
        assert!(error(text).contains(part), "{part}");
    }
}

#[test]
fn the_route_gives_the_same_text_and_the_csv_says_what_each_line_is() {
    let f = files(&mixture());
    let mut parts: Vec<(&str, &[u8])> = f.iter().map(|x| (x.0, &x.1[..])).collect();
    let (json, csv) = lipids(&parts, "positive", STANDARDS.as_bytes()).unwrap();
    parts.push(("lipids/standards.csv", STANDARDS.as_bytes()));
    let body = mzlab_core::zip::pack(&parts);
    assert_eq!(route("lipids", "positive", &body).unwrap(), json.as_bytes());
    assert_eq!(
        route("lipids.csv", "positive", &body).unwrap(),
        csv.as_bytes()
    );
    for line in csv.lines().skip(1) {
        let cells: Vec<_> = line.split(',').collect();
        assert_eq!(cells.len(), 17, "{line}");
        assert!(["absolute", "relative"].contains(&cells[4]), "{line}");
    }
    assert!(csv.contains("class,TG,,B1,absolute,7,nM,84,2,standard_of_the_class"));
    let without = mzlab_core::zip::pack(&parts[..2]);
    assert!(route("lipids", "positive", &without).is_err());
}

#[test]
fn isotope_overlap_chains_and_the_stated_uncertainty_are_reported_beside_the_values() {
    let mut rows = mixture();
    // PC 34:2 at the time of PC 34:1 (row 3) and 2.01565 below it, and one lipid with its two chains.
    rows.push(row("11", 758.48435, 100.0, [6.0; 4], &[("PC 34:2", H)]));
    rows.push(row("12", 734.5, 100.0, [1.0; 4], &[("PC 16:0_16:0", H)]));
    let f = files(&rows);
    let mut table = String::from_utf8(f[0].1.clone()).unwrap();
    // The new row is put at the time of row 3.
    table = table.replace("\n11,758.48435,6,", "\n11,758.48435,5.2,");
    let f = [("table.csv", table.as_bytes()), ("names.csv", &f[1].1[..])];
    let standards = STANDARDS
        .replace("sample\n", "sample,rsd\n")
        .replace("A1.mzML\n", "A1.mzML,3\n");
    let (doc, csv) = lipids(&f, "positive", standards.as_bytes()).unwrap();
    let v: Value = serde_json::from_str(&doc).unwrap();
    let pc = class(&v, "PC");
    let lipid = |name: &str| {
        let all = pc["lipids"].as_array().unwrap();
        all.iter().find(|l| l["shorthand"] == name).unwrap()
    };
    // 42 carbons and 8 oxygens: M+2 is 11.7 % of M0; 600 units of PC 34:2 against 350 of PC 34:1 in sample A1.
    let p = lipid("PC 34:1")["m2_overlap_percent"][0].as_f64().unwrap();
    assert!((p - 100.0 * 600.0 / 350.0 * 0.1171).abs() < 0.2, "{p}");
    assert!(lipid("PC 34:2")["m2_overlap_percent"][0].is_null());
    assert!(warned(&v, "warn.lipid.isotopeOverlap"));
    let chains = pc["chains"].as_array().unwrap();
    assert_eq!(chains.len(), 1);
    assert_eq!(chains[0]["chain"], "16:0");
    let near = |v: &Value, t: f64| assert!((v.as_f64().unwrap() / t - 1.0).abs() < 1e-9);
    // Two chains in one molecule.
    near(&chains[0]["values"][0], 2.0);
    let total = pc["totals"][0]["value"].as_f64().unwrap();
    near(&pc["chains_unresolved"][0], total - 1.0);
    assert_eq!(pc["standard_rsd_percent"][0], 3.0);
    assert!(pc["standard_rsd_percent"][1].is_null());
    assert!(csv.contains("\nchain,PC,16:0,A1,"), "{csv}");
}

#[test]
fn two_rows_of_one_lipid_at_the_same_place_are_summed_with_a_warning() {
    let mut rows = mixture();
    assert!(!warned(&run(&rows, STANDARDS), "warn.lipid.sameSignal"));
    // A second row for row 3: same name, m/z and, once moved below, time.
    rows.push(row(
        "11",
        760.5,
        30.0,
        [3.0, 4.0, 5.0, 6.0],
        &[("PC 34:1", H)],
    ));
    let f = files(&rows);
    let table = String::from_utf8(f[0].1.clone())
        .unwrap()
        .replace("\n11,760.5,6,", "\n11,760.5,5.2,");
    let f = [("table.csv", table.as_bytes()), ("names.csv", &f[1].1[..])];
    let v: Value =
        serde_json::from_str(&lipids(&f, "positive", STANDARDS.as_bytes()).unwrap().0).unwrap();
    assert!(warned(&v, "warn.lipid.sameSignal"));
}

#[test]
fn a_standard_of_two_rows_is_the_sum_of_both_and_no_value_without_one() {
    let mut rows = mixture();
    // Row 1 in two halves, as a split peak or a second transition.
    rows[0].response = 60.0;
    rows.push(row("11", 701.0, 40.0, [10.0, 10.0, 5.0, 5.0], &[]));
    let standards = STANDARDS.replace("\n1,PC", "\n1|11,PC");
    let v = run(&rows, &standards);
    near(&class(&v, "PC")["totals"], [4.5, 5.0, 7.5, 8.5]);
    assert_eq!(v["standards"][0]["id"], "1|11");
    assert_eq!(v["standards"][0]["in_table"], true);
    rows.last_mut().unwrap().amount[1] = 0.0;
    let v = run(&rows, &standards);
    let total = &class(&v, "PC")["totals"][1];
    assert_eq!(total["reason"], "standard_row_missing");
    assert!(warned(&v, "warn.lipid.standardMissing"));
    for (id, part) in [("1|77", "no row 77"), ("1|1", "written twice")] {
        let text = format!("id,class,conc,unit\n{id},PC,1,nM\n");
        let f = files(&mixture());
        let f: Vec<(&str, &[u8])> = f.iter().map(|x| (x.0, &x.1[..])).collect();
        let e = lipids(&f, "positive", text.as_bytes()).unwrap_err();
        assert!(e.to_json().contains(part), "{}", e.to_json());
    }
}

#[test]
fn the_monoisotopic_share_gives_a_second_value_beside_the_first() {
    let text = "id,class,conc,unit,composition\n1,PC,10,nM,31:1\n";
    let v = run(&mixture(), text);
    let pc = class(&v, "PC");
    let standard = v["standards"][0]["m0_share"].as_f64().unwrap();
    assert_eq!(v["standards"][0]["composition"], "PC 31:1");
    let lipid = &pc["lipids"][0];
    let own = lipid["m0_share"].as_f64().unwrap();
    // PC 34:1 is larger than the standard, so its share is smaller and the corrected value higher.
    assert!(own < standard);
    let (value, corrected) = (&lipid["values"][0]["value"], &lipid["isotope_corrected"][0]);
    let want = value.as_f64().unwrap() * standard / own;
    assert!((corrected.as_f64().unwrap() / want - 1.0).abs() < 1e-12);
    let sum: f64 = pc["lipids"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["isotope_corrected"][0].as_f64().unwrap())
        .sum();
    assert!((pc["isotope_corrected"][0].as_f64().unwrap() / sum - 1.0).abs() < 1e-12);
    // An area alone has nothing to be corrected against, and no composition of the standard means no correction.
    assert!(class(&v, "Cer")["isotope_corrected"][0].is_null());
    let v = run(&mixture(), "id,class,conc,unit\n1,PC,10,nM\n");
    assert!(class(&v, "PC")["isotope_corrected"][0].is_null());
    assert!(v["not_checked"]
        .as_array()
        .unwrap()
        .contains(&"isotope_fraction".into()));
    assert!(error("id,class,conc,unit,composition\n1,PC,1,nM,PE 34:1\n")
        .contains("line 2, composition"));
}

#[test]
fn the_spread_of_repeated_injections_enters_the_uncertainty_only_when_the_table_says_them() {
    // Two injections of one sample and one of another: areas 100 and 120 for the lipid, 100 for the standard.
    let mztab = |refs: [&str; 3]| {
        let mut t = String::from("MTD\tmzTab-version\t2.0.0-M\n");
        for (k, r) in refs.iter().enumerate() {
            let n = k + 1;
            t += &format!("MTD\tms_run[{n}]-location\tfile:///d/{n}.mzML\n");
            t += &format!(
                "MTD\tassay[{n}]-ms_run_ref\tms_run[{n}]\nMTD\tassay[{n}]-sample_ref\t{r}\n"
            );
        }
        t += "\nSFH\tSMF_ID\texp_mass_to_charge\tretention_time_in_seconds\tabundance_assay[1]\tabundance_assay[2]\tabundance_assay[3]\n";
        t += "SMF\t1\t700\t300\t100\t100\t100\nSMF\t2\t760.5\t310\t100\t120\t130\n";
        t
    };
    let names = "id,compound_name,method,adduct\n2,PC 34:1,matchedlipid,[M+H]+\n";
    let got = |table: String| -> Value {
        let f = [
            ("t.mztab", table.as_bytes()),
            ("names.csv", names.as_bytes()),
        ];
        let text = "id,class,conc,unit,rsd\n1,PC,10,nM,3\n";
        serde_json::from_str(&lipids(&f, "positive", text.as_bytes()).unwrap().0).unwrap()
    };
    let v = got(mztab(["sample[1]", "sample[1]", "sample[2]"]));
    assert_eq!(v["repeats"][0]["injections"].as_array().unwrap().len(), 2);
    let pc = class(&v, "PC");
    // 10 and 12 nM: SD 1.414 on a mean of 11.
    let spread = 100.0 * 2f64.sqrt() / 11.0;
    let near = |v: &Value, t: f64| assert!((v.as_f64().unwrap() / t - 1.0).abs() < 1e-9, "{v}");
    near(&pc["repeat_rsd_percent"][0], spread);
    near(
        &pc["lipids"][0]["uncertainty_rsd_percent"][1],
        spread.hypot(3.0),
    );
    assert!(pc["repeat_rsd_percent"][2].is_null());
    assert!(!v["not_checked"]
        .as_array()
        .unwrap()
        .contains(&"area_uncertainty".into()));
    let v = got(mztab(["null", "null", "null"]));
    assert!(v["repeats"].as_array().unwrap().is_empty());
    assert!(class(&v, "PC")["uncertainty_rsd_percent"][0].is_null());
}
