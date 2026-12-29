//! `tp.scheme@1` on a `.mzfeat` with the blocks `tp/2` and `interp/1` written by the real store on invented rows: every product has one main arc, a reaction from
//! the parent goes before the network, a product seen only through another one is a step further and dashed, two rules in a row count two steps, a product no
//! rule explains stays apart, and the table keeps the arcs the figure leaves out.

use mzlab_core::json::Value;
use mzlab_core::jsonb::text;
use mzlab_feat::flow_scheme::{scheme_texts, Made, COLUMNS};
use mzlab_feat::interp::store::append;
use mzlab_feat::recipe::Recipe;
use mzlab_feat::store::{write_table, Origin, Slice};
use mzlab_feat::table::{Aligned, CELL_DETECTED};
use mzlab_feat::tp::{TpBlock, ST_PARENT, ST_TP};

const RULES: &[u8] = include_bytes!("../../../TP_Mine/data/regole_tp_3.json");

/// m/z, RT, neutral formula (empty: no change found) and the source of the change.
const ROWS: [(f64, f64, &str, &str); 7] = [
    (317.1642, 5.0, "C13H24N4O3S", ""),
    (333.1591, 4.5, "C13H24N4O4S", "rule"),
    (333.1591, 4.1, "C13H24N4O4S", "rule"),
    (289.1329, 3.9, "C11H20N4O3S", "rule"),
    (305.1278, 3.2, "C11H20N4O4S", "rule"),
    (319.1071, 3.0, "C11H18N4O5S", "network"),
    (401.2000, 6.0, "", ""),
];

fn table(interp: bool) -> Vec<u8> {
    let mut t = Aligned::with_capacity(1, ROWS.len());
    for (mz, rt, ..) in ROWS {
        t.mz.push(mz);
        t.rt.push(rt);
        t.area.push(1e5);
        t.height.push(1e4);
        t.apex_rt.push(rt as f32);
        t.width.push(0.1);
        t.state.push(CELL_DETECTED);
    }
    let mut status = vec![ST_TP; ROWS.len()];
    status[0] = ST_PARENT;
    t.tp = TpBlock {
        status,
        notes: vec![0; ROWS.len()],
        via: vec![0; ROWS.len()],
        kinship: vec![0; ROWS.len()],
        parent_row: 0,
        ..TpBlock::default()
    };
    let inputs = vec![("X_TiO2_t010min.mzML".to_string(), String::new())];
    let bytes = write_table(
        &t,
        &Recipe::default(),
        &Origin {
            inputs,
            ..Origin::default()
        },
    );
    if !interp {
        return bytes;
    }
    let rows: Vec<(u32, String)> = ROWS
        .iter()
        .enumerate()
        .skip(1)
        .map(|(i, (_, _, neutral, source))| {
            let id = i as u32 + 1;
            let change = if neutral.is_empty() {
                "null".to_string()
            } else {
                // one more H in the ion, as a protonated molecule
                let (c, rest) = neutral.split_once('H').unwrap();
                let (h, tail) = rest.split_once('N').unwrap();
                let ion = format!("{c}H{}N{tail}", h.parse::<u32>().unwrap() + 1);
                let from = if *source == "network" { ",\"from\":5,\"rule\":\"oxidation_to_carbonyl\"" } else { "" };
                format!("{{\"delta\":\"d\",\"neutral_formula\":\"{neutral}\",\"ion_formula\":\"{ion}\",\"ppm\":0.3,\"source\":\"{source}\"{from},\"alternatives\":[]}}")
            };
            (id, format!("{{\"id\":{id},\"change\":{change},\"hidden\":null}}"))
        })
        .collect();
    let meta = "{\"version\":1,\"parent\":{\"ion_formula\":\"C13H25N4O3S\",\"mz\":317.1642}}";
    let mut out = Vec::new();
    append(
        &mut Slice(&bytes),
        bytes.len() as u64,
        &mut out,
        meta,
        &rows,
    )
    .unwrap();
    out
}

fn arc(from: u32, to: u32, rule: &str, kinetic: &str) -> String {
    format!("{{\"from\":{from},\"to\":{to},\"rule\":\"{rule}\",\"scope\":\"class\",\"delta\":\"d\",\"dm\":1,\"ppm\":1,\"delta_rt\":0,\"kinetic\":\"{kinetic}\",\"ms2\":null,\"reason\":\"\"}}")
}

fn network() -> String {
    let arcs = [
        arc(1, 2, "hydroxylation", "consistent"),
        arc(4, 5, "hydroxylation", "consistent"),
        arc(2, 5, "dealkylation_c2h4", "against"),
    ];
    format!("{{\"schema\":\"rete/1\",\"arcs\":[{}]}}", arcs.join(","))
}

fn run(params: &[(String, Value)], net: Option<&str>, levels: Option<&str>) -> Made {
    scheme_texts(
        params,
        &table(true),
        net.map(str::as_bytes),
        levels.map(str::as_bytes),
        RULES,
        None,
    )
    .unwrap()
}

/// The lines of the table as cells by column name.
fn cell<'a>(csv: &'a str, from: &str, to: &str, name: &str) -> &'a str {
    let k = COLUMNS.split(',').position(|c| c == name).unwrap();
    csv.lines()
        .map(|l| l.split(',').collect::<Vec<_>>())
        .find(|l| l[0] == from && l[1] == to)
        .unwrap_or_else(|| panic!("no arc {from} -> {to} in\n{csv}"))[k]
}

#[test]
fn every_product_has_one_main_arc_and_its_column() {
    let m = run(&[], Some(&network()), None);
    assert_eq!(m.csv.lines().next(), Some(COLUMNS));
    // isomers in the order of RT, and the reaction in words
    assert_eq!(cell(&m.csv, "Parent", "TP 333 A", "to_row"), "3");
    let b = |k| cell(&m.csv, "Parent", "TP 333 B", k);
    assert!(
        b("reaction").starts_with("hydroxylation"),
        "{}",
        b("reaction")
    );
    assert_eq!((b("delta_formula"), b("delta_mass")), ("'+O", "15.99491"));
    assert_eq!(
        (b("source"), b("generation"), b("main")),
        ("rule+network", "1", "yes")
    );
    assert_eq!(cell(&m.csv, "Parent", "TP 333 A", "source"), "rule");
    // the same product straight from the parent takes two reactions: the network says through which one it passes
    assert_eq!(cell(&m.csv, "TP 289", "TP 305", "source"), "network");
    assert_eq!(cell(&m.csv, "TP 289", "TP 305", "main"), "yes");
    assert_eq!(cell(&m.csv, "TP 289", "TP 305", "generation"), "2");
    assert_eq!(cell(&m.csv, "Parent", "TP 305", "main"), "no");
    assert_eq!(cell(&m.csv, "TP 333 B", "TP 305", "main"), "no");
    assert_eq!(cell(&m.csv, "TP 305", "TP 319", "generation"), "3");
    // a product no rule explains is in the table too, with no arc
    assert_eq!(cell(&m.csv, "", "TP 401", "to_row"), "7");
    let mains = m.csv.lines().filter(|l| l.ends_with(",yes")).count();
    assert_eq!(mains, 5);
}

#[test]
fn without_the_network_two_reactions_in_a_row_are_two_steps() {
    let m = run(&[], None, None);
    let c = |k| cell(&m.csv, "Parent", "TP 305", k);
    assert_eq!(
        (c("source"), c("generation"), c("main")),
        ("rule", "2", "yes")
    );
    assert!(c("reaction").contains(" + "), "{}", c("reaction"));
}

#[test]
fn the_figure_draws_the_boxes_and_dashes_what_only_the_network_has() {
    let levels = "{\"format\":\"annot/1\",\"rows\":[{\"id\":\"2\",\"level\":\"3\"}]}";
    let (net, one) = (network(), [("arcs".to_string(), text("all"))]);
    let m = run(&[], Some(&net), Some(levels));
    assert_eq!(cell(&m.csv, "Parent", "TP 333 B", "level"), "3");
    let s = &m.svg;
    assert!(s.starts_with("<svg xmlns=") && s.contains("<metadata"));
    for want in [
        "TP 333 A",
        "TP 333 B",
        "Level 3",
        "Products with no reaction found",
        "TP 401",
        "only in the network",
    ] {
        assert_eq!(s.matches(want).count(), 1, "{want}");
    }
    assert!(!s.contains("NaN") && !s.contains("inf"));
    // the two arcs only the network has, and the key
    assert_eq!(s.matches("stroke-dasharray").count(), 3);
    let all = run(&one, Some(&net), Some(levels));
    assert_eq!(all.csv, m.csv);
    assert_eq!(all.svg.matches("<polygon").count(), 7);
    assert_eq!(s.matches("<polygon").count(), 5);
    if let Ok(p) = std::env::var("SCHEME_OUT") {
        std::fs::write(p, &all.svg).unwrap();
    }
}

#[test]
fn a_file_without_the_blocks_or_a_wrong_network_is_refused() {
    let err = |tp: &[u8], net: Option<&[u8]>, params: &[(String, Value)]| {
        scheme_texts(params, tp, net, None, RULES, None)
            .err()
            .unwrap()
            .key
    };
    assert_eq!(err(&table(false), None, &[]), "error.rete.noInterp");
    assert_eq!(err(&table(true), Some(b"{}"), &[]), "err.compare.input");
    let odd = [("arcs".to_string(), text("some"))];
    assert_eq!(err(&table(true), None, &odd), "err.compare.param");
}

#[test]
fn evidence_keeps_group_ids_and_observed_differences_even_without_a_change() {
    use mzlab_feat::flow_scheme::evidence_json;
    let tp = table(true);
    let report = evidence_json(&tp).unwrap();
    let v = mzlab_core::json::parse(report.as_bytes()).unwrap();
    assert_eq!(v.get("schema").unwrap().str(), Some("tp-evidence/1"));
    assert_eq!(v.get("parent_row").unwrap().f64(), Some(1.0));
    let rows = v.get("rows").unwrap().arr();
    assert_eq!(rows.len(), ROWS.len() - 1);
    for (i, row) in rows.iter().enumerate() {
        assert_eq!(row.get("id").unwrap().f64(), Some((i + 2) as f64));
        assert!(row.get("site").unwrap().is_null());
    }
    let network = &rows[4];
    assert_eq!(
        network
            .get("hypothesis")
            .unwrap()
            .get("from")
            .unwrap()
            .f64(),
        Some(5.0)
    );
    assert_eq!(
        network.get("observed_delta_mz").unwrap().f64(),
        Some(1.9429)
    );
    assert!(rows[5].get("hypothesis").unwrap().is_null());
    assert!(evidence_json(&table(false)).is_err());
}

#[test]
fn evidence_preserves_ambiguous_sites_and_rejects_misbound_rows() {
    use mzlab_core::json::parse;
    use mzlab_feat::flow_scheme::evidence_json;
    let fixture = |id: u32| {
        let raw = table(false);
        let mut bytes = Vec::new();
        let item = r#"{"id":KEY,"parent":{"smiles":"CCC"},"change":{"alternatives":[{"delta":"a"},{"delta":"b"}]},"site":{"confidence":"uncertain","classes":[{"atoms":[0,2],"status":"supported"},{"atoms":[1],"status":"excluded"}]},"drawing":{"highlight":[1]}}"#;
        let records = [
            (2, item.replace("KEY", &id.to_string())),
            (3, r#"{"id":3,"hidden":"mass_error"}"#.to_owned()),
        ];
        append(
            &mut Slice(&raw),
            raw.len() as u64,
            &mut bytes,
            r#"{"version":1}"#,
            &records,
        )
        .unwrap();
        bytes
    };
    let data = fixture(2);
    let bytes = evidence_json(&data).unwrap();
    let doc = parse(bytes.as_bytes()).unwrap();
    let items = doc.get("rows").unwrap().arr();
    assert_eq!(items.len(), ROWS.len() - 2);
    assert_eq!(items[1].get("id").unwrap().f64(), Some(4.0));
    assert!(items[1].get("hypothesis").unwrap().is_null());
    let first = &items[0];
    assert_eq!(
        first.get("parent").unwrap().get("smiles").unwrap().str(),
        Some("CCC")
    );
    assert_eq!(
        first
            .get("hypothesis")
            .unwrap()
            .get("alternatives")
            .unwrap()
            .arr()
            .len(),
        2
    );
    let site = first.get("site").unwrap();
    assert_eq!(site.get("confidence").unwrap().str(), Some("uncertain"));
    let classes = site.get("classes").unwrap().arr();
    assert_eq!(classes[0].get("atoms").unwrap().arr().len(), 2);
    assert_eq!(classes[1].get("status").unwrap().str(), Some("excluded"));
    assert!(first.get("drawing").is_none());
    assert!(evidence_json(&fixture(4)).is_err());
}

#[test]
fn parent_mapping_keeps_symmetry_and_never_selects_a_drawing() {
    use mzlab_core::json::parse;
    use mzlab_feat::flow_scheme::evidence_json;
    let fixture = r#"{"id":2,"parent":{"smiles":"CCC","atom_count":3},"site":{"confidence":"site","informative":4,"classes":[{"atoms":[0,2],"status":"supported","n_support":2,"n_against":0},{"atoms":[1],"status":"excluded"}],"region":{"atoms":[0,1,2]}},"drawing":{"highlight":[1]}}"#;
    let mapping = |record: &str| {
        let raw = table(false);
        let mut bytes = Vec::new();
        append(
            &mut Slice(&raw),
            raw.len() as u64,
            &mut bytes,
            r#"{"version":1}"#,
            &[(2, record.to_owned())],
        )
        .unwrap();
        let report = evidence_json(&bytes).unwrap();
        let v = parse(report.as_bytes()).unwrap();
        let rows = v.get("rows").unwrap().arr();
        assert!(rows[1].get("parent_mapping").unwrap().is_null());
        let source = parse(record.as_bytes()).unwrap();
        assert_eq!(rows[0].get("site"), source.get("site"));
        rows[0].get("parent_mapping").unwrap().clone()
    };
    assert_eq!(
        mapping(fixture),
        parse(br#"{"basis":"parent.smiles","kind":"site","atoms":[0,2]}"#).unwrap()
    );
    let region = fixture
        .replace(r#""confidence":"site""#, r#""confidence":"region""#)
        .replace("excluded", "undistinguished");
    assert_eq!(
        mapping(&region),
        parse(br#"{"basis":"parent.smiles","kind":"region","atoms":[0,1,2]}"#).unwrap()
    );
    let supported = r#"{"atoms":[0,2],"status":"supported","n_support":2,"n_against":0}"#;
    for (record, status) in [(fixture, "excluded"), (region.as_str(), "undistinguished")] {
        for field in ["informative", "n_support"] {
            let key = format!(r#""{field}":"#);
            let fractional = record.replace(&key, &format!("{key}1."));
            assert!(mapping(&fractional).is_null(), "{field} in {status}");
        }
        let other = format!(r#"{{"atoms":[1],"status":"{status}"}}"#);
        let overlap = other.replace("[1]", "[1,2]");
        assert!(mapping(&record.replace(&other, &overlap)).is_null());
        let reversed = record.replace(
            &format!("{supported},{other}"),
            &format!("{overlap},{supported}"),
        );
        assert!(mapping(&reversed).is_null());
    }
    assert!(mapping(&region.replace("[0,1,2]", "[0,2]")).is_null());
    for (from, to) in [
        ("CCC", "CC"),
        ("atom_count", "missing"),
        (r#""atom_count":3"#, r#""atom_count":2"#),
        ("[0,2]", "[0,0]"),
        ("[0,2]", "[0,0.5]"),
        ("excluded", "undistinguished"),
        ("supported", "excluded"),
        ("informative\":4", "informative\":0"),
        ("n_against\":0", "n_against\":1"),
        (r#""confidence":"site""#, r#""confidence":"uncertain""#),
    ] {
        assert!(
            mapping(&fixture.replace(from, to)).is_null(),
            "{from} -> {to}"
        );
    }
}
