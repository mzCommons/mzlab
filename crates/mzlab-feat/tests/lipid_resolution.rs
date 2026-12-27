//! Structural support is separate from confidence in a library match.
use mzlab_core::json::{parse, Value};
use mzlab_feat::flow_level::level_text;

const U: &str = "PC 16:0_18:1";
const S: &str = "PC 16:0/18:1";
const R: &str = "PC 18:1/16:0";
const A: &str = "AAAAAAAAAAAAAA-BBBBBBBBBB-C";
const B: &str = "AAAAAAAAAAAAAA-DDDDDDDDDD-E";

fn row(records: &[(&str, &str, &str)]) -> Value {
    let hits = records.iter().enumerate().map(|(i,(name,key,support))| {
        format!(r#"{{"query":"q","name":"{name}","inchikey":"{key}","id":"ref{i}","smiles":"CC","algorithm":"spectral_entropy","score":0.99,"shared":10,"library_peaks":10,"mass_ppm":0,"explained_share":1,"lipid_support":{{{support}}}}}"#)
    }).collect::<Vec<_>>().join(",");
    let file = format!(r#"{{"format":"candidates/1","hits":[{hits}]}}"#);
    let output = level_text(&[file.as_bytes()], &[]).unwrap();
    parse(output.as_bytes()).unwrap().get("rows").unwrap().arr()[0].clone()
}

#[test]
fn lipid_alternatives_survive_in_both_orders() {
    for (a, b) in [
        ((U, "", ""), (S, "", "")),
        ((S, A, ""), (R, B, "")),
        ((S, A, ""), (S, B, "")),
    ] {
        for pair in [[a, b], [b, a]] {
            let r = row(&pair);
            assert_eq!(r.get("level").unwrap().str(), Some("3a"));
            assert_eq!(r.get("rivals").unwrap().arr().len(), 1);
            assert!(r.get("name").is_none());
            assert_eq!(r.get("lipid_evidence").unwrap().arr().len(), 2);
        }
    }
}

fn proof(tier: &str, label: &str) -> String {
    format!(r#""{tier}":{{"reference":"synthetic-{tier}","label":"{label}"}}"#)
}

#[test]
fn reporting_stops_at_the_last_common_supported_tier() {
    let mut proofs = Vec::new();
    let label = "PC 16:0/18:1(9Z)[R]";
    let unsupported = row(&[(label, A, "")]);
    assert_eq!(unsupported.get("level").unwrap().str(), Some("2a"));
    assert!(unsupported.get("name").is_none());
    for (tier, name) in [
        ("class", "PC"),
        ("sum", "PC 34:1"),
        ("chains", U),
        ("sn", S),
        ("positions", "PC 16:0/18:1(9)"),
        ("geometry", "PC 16:0/18:1(9Z)"),
        ("configuration", label),
    ] {
        proofs.push(proof(tier, name));
        let r = row(&[(label, A, &proofs.join(","))]);
        assert_eq!(r.get("name").unwrap().str(), Some(name));
        assert_eq!(r.get("lipid_resolution").unwrap().str(), Some(tier));
        assert!(r.get("entry").is_none());
        let original = &r.get("lipid_evidence").unwrap().arr()[0];
        assert_eq!(original.get("name").unwrap().str(), Some(label));
        assert_eq!(original.get("inchikey").unwrap().str(), Some(A));
        assert_eq!(original.get("smiles").unwrap().str(), Some("CC"));
    }
    let left = proofs.join(",");
    proofs[3] = proof("sn", R);
    let right = proofs[..4].join(",");
    assert_eq!(
        row(&[(label, A, &left), (R, B, &right)])
            .get("name")
            .unwrap()
            .str(),
        Some(U)
    );
    proofs[2] = proof("chains", "PC 14:0_20:1");
    assert_eq!(
        row(&[(label, A, &left), ("PC 14:0/20:1", B, &proofs.join(","))])
            .get("name")
            .unwrap()
            .str(),
        Some("PC 34:1")
    );
    let gap = format!("{},{}", proofs[0], proofs[3]);
    assert_eq!(
        row(&[(label, A, &gap)]).get("name").unwrap().str(),
        Some("PC")
    );
}

#[test]
fn duplicate_records_are_evidence_but_not_rivals() {
    let r = row(&[(S, A, ""), (S, A, "")]);
    assert_eq!(r.get("lipid_evidence").unwrap().arr().len(), 2);
    assert!(r.get("rivals").is_none());
    let ordinary = row(&[("Alpha", A, ""), ("Beta", B, "")]);
    assert!(ordinary.get("lipid_evidence").is_none());
    assert!(ordinary.get("rivals").is_none());
}

#[test]
fn conflicting_totals_and_unreferenced_claims_cannot_raise_resolution() {
    let invalid = [
        proof("class", "PC"),
        proof("sum", "PC 34:1"),
        proof("chains", "PC 16:0_20:1"),
    ]
    .join(",");
    let r = row(&[(S, A, &invalid)]);
    assert_eq!(r.get("name").unwrap().str(), Some("PC 34:1"));
    let unsupported = r#""class":{"label":"PC","reference":" "}"#;
    assert!(row(&[(S, A, unsupported)]).get("name").is_none());
}

#[test]
fn one_key_does_not_merge_ordered_and_unordered_evidence() {
    let class = proof("class", "PC");
    let a = (U, A, class.as_str());
    let b = (S, A, class.as_str());
    for records in [[a, b, a], [b, a, a]] {
        let r = row(&records);
        assert_eq!(r.get("level").unwrap().str(), Some("3a"));
        assert_eq!(r.get("name").unwrap().str(), Some("PC"));
        assert_eq!(r.get("lipid_resolution").unwrap().str(), Some("class"));
        assert_eq!(r.get("rivals").unwrap().arr().len(), 1);
        assert_eq!(r.get("lipid_evidence").unwrap().arr().len(), 3);
    }
}

#[test]
fn geometry_requires_independent_position_support() {
    let label = "PC 16:0/18:1(9Z)";
    let mut tiers = vec![
        proof("class", "PC"),
        proof("sum", "PC 34:1"),
        proof("chains", U),
        proof("sn", S),
        proof("geometry", label),
    ];
    for (position, expected) in [
        (proof("positions", "PC 16:0/18:1(9)"), label),
        (r#""positions":{"label":"PC 16:0/18:1(9)"}"#.to_owned(), S),
        (String::new(), S),
    ] {
        if !position.is_empty() {
            tiers.push(position);
        }
        let r = row(&[(label, A, &tiers.join(","))]);
        assert_eq!(r.get("name").unwrap().str(), Some(expected));
        tiers.truncate(5);
    }
}
