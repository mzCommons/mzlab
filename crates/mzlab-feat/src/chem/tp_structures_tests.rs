//! `tp-structures/1` on invented spectra: masses computed from the pieces of two small structures.

use super::*;
use crate::chem::tp_loss::loss_groups_json;

const PARENT: &str = "O=C(c1ccccc1)NCc1ccncc1";
const PARENT_MS2: &str = "[[105.0335,100],[93.0573,40],[77.0386,60],[92.0495,30]]";
const MOVED: &str = "[[121.0284,100],[93.0335,50],[93.0573,40],[92.0495,30]]";

fn ask(rest: &str) -> Value {
    let t = structures_json(&format!("{{\"smiles\":\"{PARENT}\",{rest}}}")).unwrap();
    json::parse(t.as_bytes()).unwrap()
}

fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::str).unwrap()
}

#[test]
fn the_change_and_the_formula_ask_the_same_thing() {
    let rest = format!("\"ms2\":{MOVED},\"parent_ms2\":{PARENT_MS2}");
    let a = ask(&format!("\"change\":\"+O\",{rest}"));
    let b = ask(&format!("\"product\":\"C13H12N2O2\",{rest}"));
    assert_eq!(a, b);
    assert_eq!(text(&a, "answer"), "zone");
    let zone = a.get("zone").unwrap();
    assert!(zone.get("probability").and_then(Value::f64).unwrap() >= 0.9);
    let p: Vec<f64> = a
        .get("structures")
        .unwrap()
        .arr()
        .iter()
        .map(|s| s.get("probability").and_then(Value::f64).unwrap())
        .collect();
    assert!(p.windows(2).all(|w| w[0] >= w[1]));
    assert!((p.iter().sum::<f64>() - 1.0).abs() < 1e-3);
}

#[test]
fn the_evidence_names_the_peak_that_moved() {
    let a = ask(&format!(
        "\"change\":\"+O\",\"ms2\":{MOVED},\"parent_ms2\":{PARENT_MS2}"
    ));
    let e = a.get("evidence").unwrap().arr();
    assert!(!e.is_empty() && e.len() <= EVIDENCE);
    let mz = |x: &Value| x.get("mz").and_then(Value::f64).unwrap();
    let shifted = e.iter().find(|x| mz(x) == 121.0284).unwrap();
    assert_eq!(text(shifted, "of"), "product");
    assert!(shifted.get("log_odds").and_then(Value::f64).unwrap() > 0.0);
}

#[test]
fn without_spectra_the_list_is_there_and_nothing_is_said() {
    let a = ask("\"change\":\"+O\"");
    assert_eq!(text(&a, "answer"), "open");
    assert!(a.get("structures").unwrap().arr().len() > 5);
    assert!(a.get("evidence").unwrap().arr().is_empty());
}

#[test]
fn a_change_with_no_structure_says_why() {
    let a = ask("\"change\":\"+C9H9\"");
    assert_eq!((text(&a, "answer"), text(&a, "reason")), ("none", "change"));
    let b = ask("\"product\":\"C12H10N2O\"");
    assert_eq!((text(&b, "answer"), text(&b, "reason")), ("none", "site"));
}

#[test]
fn a_request_that_cannot_be_read_is_refused() {
    let key = |t: &str| structures_json(t).unwrap_err().key;
    for t in [
        "{",
        "{}",
        r#"{"smiles":"CCO"}"#,
        r#"{"smiles":"CCO","change":"+O","product":"C2H6O2"}"#,
        r#"{"smiles":"CCO","change":"+O","ms2":[[1]]}"#,
        r#"{"smiles":"CCO","change":"+O","ms2":5}"#,
        r#"{"smiles":"CCO","change":"+O","resolution":"low"}"#,
        r#"{"smiles":"CCO","change":"+O","positive":"yes"}"#,
    ] {
        assert_eq!(key(t), "error.tpStructures.request", "{t}");
    }
    assert_eq!(
        key(r#"{"smiles":"C(","change":"+O"}"#),
        "err.mol.draw.smiles"
    );
    assert_eq!(
        key(r#"{"smiles":"CCO","change":"-N"}"#),
        "error.grafo.delta.neg"
    );
    let big = format!(
        "{{\"smiles\":\"{}\",\"change\":\"+O\"}}",
        "C".repeat(MAX_ATOMS + 1)
    );
    assert_eq!(key(&big), "error.grafo.tooBig");
}

fn next<'a>(a: &'a Value, what: &str) -> Option<&'a Value> {
    let all = a.get("next").unwrap().arr();
    all.iter().find(|n| text(n, "do") == what)
}

#[test]
fn an_open_answer_says_which_ions_and_hydrogens_would_part_the_structures() {
    let a = ask(
        "\"change\":\"+O\",\"ms2\":[[51.0229,100]],\"parent_ms2\":[[105.0335,100],[93.0573,40]]",
    );
    let named = |x: &Value| -> Vec<String> {
        let s = a.get("structures").unwrap().arr();
        let at = x.get("structures").unwrap().arr().iter();
        at.map(|i| text(&s[i.f64().unwrap() as usize], "smiles").to_string())
            .collect()
    };
    let ions = next(&a, "look_for_ions").unwrap().get("ions").unwrap();
    // the benzoyl with one oxygen more is given by the three phenols alone
    let acyl = ions
        .arr()
        .iter()
        .find(|x| x.get("mz").and_then(Value::f64) == Some(121.0284));
    assert_eq!(named(acyl.unwrap()).len(), 3);
    let groups = next(&a, "deuterium_exchange")
        .unwrap()
        .get("groups")
        .unwrap();
    let one = &groups.arr()[0];
    assert_eq!(one.get("hydrogens").and_then(Value::f64), Some(1.0));
    // the N-oxide and the N-hydroxy amide keep one exchangeable hydrogen, the alcohols and phenols have two
    assert!(named(one)
        .iter()
        .all(|s| s.contains("[O-]") || s.contains("N(CC")));
    assert!(next(&a, "parent_ms2").is_none() && next(&a, "standard").is_some());
}

#[test]
fn one_structure_left_asks_for_nothing_more() {
    let t = structures_json(r#"{"smiles":"CCN(CC)C(=O)c1ccc(OC)cc1","change":"-CH2"}"#).unwrap();
    let a = json::parse(t.as_bytes()).unwrap();
    assert!(a.get("next").unwrap().arr().is_empty());
    assert!(a.get("same_mass").unwrap().is_null());
}

#[test]
fn unit_resolution_lists_the_changes_of_the_same_nominal_mass() {
    let a = ask("\"change\":\"+CH2\",\"resolution\":\"unit\"");
    let same = a.get("same_mass").unwrap().arr();
    assert_eq!(text(&same[0], "change"), "+O -H2");
    assert_eq!(same[0].get("steps").and_then(Value::f64), Some(1.0));
    let mz = a
        .get("product")
        .unwrap()
        .get("mz")
        .and_then(Value::f64)
        .unwrap();
    for x in same {
        assert!((x.get("mz").and_then(Value::f64).unwrap() - mz).abs() < 0.5);
    }
    assert!(next(&a, "accurate_mass").is_some());
}

#[test]
fn a_peak_names_the_piece_it_comes_from() {
    let given = format!("\"change\":\"+O\",\"ms2\":{MOVED},\"parent_ms2\":{PARENT_MS2}");
    let plain = ask(&given);
    let a = ask(&format!("{given},\"pieces\":true"));
    assert!(plain.get("spectra").is_none());
    let peaks = |of: &str| a.get("spectra").unwrap().get(of).unwrap().arr().to_vec();
    let int = |x: &Value, k: &str| x.get(k).and_then(Value::f64).unwrap() as usize;
    let mut told = 0;
    for s in a.get("structures").unwrap().arr() {
        let Some(list) = s.get("explains") else {
            assert_eq!(s.get("kept").and_then(Value::bool), Some(false));
            continue;
        };
        told += 1;
        let made = Record::from_smiles(text(s, "smiles")).unwrap();
        assert!(!s.get("change").unwrap().arr().is_empty());
        for e in list.arr() {
            let Some(formula) = e.get("formula").and_then(Value::str) else {
                assert!(e.get("atoms").is_none());
                continue;
            };
            // the ion weighs what the peak says, and its atoms are the ones of the formula
            let f = elements::parse_formula(formula).unwrap();
            let electron = 0.000_548_579_9;
            let mz = peaks(text(e, "of"))[int(e, "peak")]
                .get("mz")
                .unwrap()
                .f64();
            let error = e.get("error").and_then(Value::f64).unwrap();
            assert!((mz.unwrap() - error - (elements::mass(&f) - electron)).abs() < 2e-4);
            let atoms = e.get("atoms").unwrap().arr();
            let carbons = atoms
                .iter()
                .filter(|i| made.atoms[i.f64().unwrap() as usize].el == "C");
            let want = f.iter().find(|x| x.0 == "C").map_or(0, |x| x.1);
            assert_eq!(carbons.count() as u64, want);
        }
    }
    assert!(told > 0 && told <= EXPLAINED);
}

#[test]
fn a_peak_no_piece_explains_has_no_atoms() {
    let a = ask(&format!(
        "\"change\":\"+O\",\"ms2\":[[121.0284,100],[70.5,50]],\"parent_ms2\":{PARENT_MS2},\"pieces\":true"
    ));
    let first = &a.get("structures").unwrap().arr()[0];
    let of = |x: &&Value| text(x, "of") == "product";
    let list = first.get("explains").unwrap().arr();
    let own: Vec<_> = list.iter().filter(of).collect();
    assert_eq!(own.len(), 1);
    assert_eq!(own[0].get("peak").and_then(Value::f64), Some(1.0));
}

#[test]
fn an_ester_keeps_what_is_known_apart_from_what_has_no_rule() {
    let of = |smiles: &str, change: &str| {
        let t = structures_json(&format!(
            "{{\"smiles\":\"{smiles}\",\"change\":\"{change}\"}}"
        ));
        json::parse(t.unwrap().as_bytes()).unwrap()
    };
    // the methyl ester gives its acid, and the stereocentre of the parent is not claimed for the product
    let methyl = of("COC(=O)[C@H](F)c1ccccc1", "-CH2");
    let all = methyl.get("structures").unwrap().arr();
    assert!(!all.is_empty());
    assert!(all.iter().all(|s| !text(s, "smiles").contains('@')));
    // the propyl ester loses C3H6 as an isopropyl group would: a known change with no place here
    let propyl = of("CCCOC(=O)c1ccccc1", "-C3H6");
    assert_eq!(
        (text(&propyl, "answer"), text(&propyl, "reason")),
        ("none", "site")
    );
    // the loss of a benzyl group is not in the list
    let benzyl = of("O=C(OCc1ccccc1)c1ccccc1", "-C7H6");
    assert_eq!(
        (text(&benzyl, "answer"), text(&benzyl, "reason")),
        ("none", "change")
    );
}

fn hypothesis(rest: &str) -> Value {
    let a = ask(&format!("\"hypothesis\":true,{rest}"));
    a.get("hypothesis").unwrap().clone()
}

#[test]
fn the_hypothesis_only_adds_a_key() {
    let rest = format!("\"change\":\"+O\",\"ms2\":{MOVED},\"parent_ms2\":{PARENT_MS2}");
    let plain = structures_json(&format!("{{\"smiles\":\"{PARENT}\",{rest}}}")).unwrap();
    let with = structures_json(&format!(
        "{{\"smiles\":\"{PARENT}\",\"hypothesis\":true,{rest}}}"
    ))
    .unwrap();
    let at = with.find(",\"hypothesis\":").unwrap();
    assert_eq!(format!("{}}}", &with[..at]), plain);
    assert!(!plain.contains("hypothesis"));
}

#[test]
fn a_decided_answer_is_the_answer_tier() {
    let h = hypothesis(&format!(
        "\"change\":\"+O\",\"ms2\":{MOVED},\"parent_ms2\":{PARENT_MS2}"
    ));
    assert_eq!(text(&h, "tier"), "answer");
    assert!(h.get("zones").is_none() && !h.get("zone").unwrap().arr().is_empty());
}

#[test]
fn without_an_ms2_of_the_product_no_order_is_made_up() {
    for rest in [
        "\"change\":\"+O\"",
        "\"change\":\"+O\",\"parent_ms2\":[[105.0335,100],[93.0573,40]]",
    ] {
        let h = hypothesis(rest);
        assert_eq!(text(&h, "tier"), "none");
        assert_eq!(text(&h, "reason"), "no_ms2");
        assert_eq!(h.get("ordered").and_then(Value::bool), Some(false));
        let zones = h.get("zones").unwrap().arr();
        assert!(zones.len() > 1 && zones.iter().all(|z| z.get("rank").is_none()));
    }
}

#[test]
fn a_spectrum_that_parts_nothing_says_so() {
    // a peak no piece of any structure gives: nothing sets the structures apart
    let h = hypothesis("\"change\":\"+O\",\"ms2\":[[70.5,100]]");
    assert_eq!(text(&h, "tier"), "none");
    assert_eq!(text(&h, "reason"), "nothing_separates");
    let zones = h.get("zones").unwrap().arr();
    assert!(zones.len() > 1 && zones.iter().all(|z| z.get("rank").is_none()));
    assert!(zones
        .windows(2)
        .all(|w| w[0].get("atoms").unwrap().arr()[0].f64()
            < w[1].get("atoms").unwrap().arr()[0].f64()));
}

#[test]
fn hydration_is_never_ordered() {
    // the order of the probabilities was no better than chance for this change on the development pairs
    let t = structures_json(
        r#"{"smiles":"O=C1CCC(O1)c1ccc(cc1)C1CCC(=O)N1","change":"+H2O","ms2":[[70.5,100]],"hypothesis":true}"#,
    );
    let h = json::parse(t.unwrap().as_bytes()).unwrap();
    let h = h.get("hypothesis").unwrap();
    assert_eq!(text(h, "reason"), "change_not_ordered");
    assert!(h
        .get("zones")
        .unwrap()
        .arr()
        .iter()
        .all(|z| z.get("rank").is_none()));
}

#[test]
fn an_open_answer_gets_zones_in_order_with_the_peaks_for_and_against() {
    let rest =
        "\"change\":\"+O\",\"ms2\":[[51.0229,100]],\"parent_ms2\":[[105.0335,100],[93.0573,40]]";
    let a = ask(rest);
    assert_eq!(text(&a, "answer"), "open");
    let h = hypothesis(rest);
    assert_eq!(text(&h, "tier"), "hypothesis");
    let zones = h.get("zones").unwrap().arr();
    let rank = |z: &Value| z.get("rank").and_then(Value::f64).unwrap();
    assert_eq!(rank(&zones[0]), 1.0);
    assert!(zones.windows(2).all(|w| rank(&w[0]) <= rank(&w[1])));
    // every peak named is a peak of the answer's list, and no number of the tier is a probability
    let peak = zones[0].get("for").unwrap().arr().first().unwrap();
    assert!(peak.get("log_odds").and_then(Value::f64).unwrap() >= 0.1);
    let mut o = mzlab_core::json::Out::default();
    json::write_value(&mut o, &h);
    assert!(!o.0.contains("probability"));
}

fn spectrum(peaks: &[(f64, f64)]) -> IonSpectrum<'_> {
    IonSpectrum {
        adduct: "[M+H]+",
        own: true,
        peaks,
    }
}

fn pairs(s: &str) -> Vec<(f64, f64)> {
    peaks(Some(&json::parse(s.as_bytes()).unwrap())).unwrap()
}

#[test]
fn group_preserves_the_single_product_assessment_and_numeric_row_order() {
    let parent = pairs(PARENT_MS2);
    let mut group =
        GroupHypotheses::new(PARENT, true, Resolution::High, Some(spectrum(&parent))).unwrap();
    let moved = pairs(MOVED);
    assert!(group.add(12, "C13H12N2O2", spectrum(&moved)).unwrap());
    assert!(group.add(3, "C13H12N2O2", spectrum(&moved)).unwrap());
    assert!(group.add(3, "C13H12N2O2", spectrum(&moved)).is_err());
    let doc = json::parse(group.finish().as_bytes()).unwrap();
    assert_eq!(text(&doc, "schema"), "tp-hypotheses/1");
    let rows = doc.get("rows").unwrap();
    assert_eq!(rows.entries()[0].0, "3");
    let expected = hypothesis(&format!(
        "\"change\":\"+O\",\"ms2\":{MOVED},\"parent_ms2\":{PARENT_MS2}"
    ));
    for id in ["3", "12"] {
        assert_eq!(rows.get(id), Some(&expected));
    }
}

#[test]
fn unavailable_rows_stay_absent_and_shared_parent_peaks_are_ignored() {
    let parent = pairs(PARENT_MS2);
    let shared = IonSpectrum {
        own: false,
        ..spectrum(&parent)
    };
    let mut group = GroupHypotheses::new(PARENT, true, Resolution::High, Some(shared)).unwrap();
    let moved = pairs(MOVED);
    for ion in [
        spectrum(&[]),
        IonSpectrum {
            own: false,
            ..spectrum(&moved)
        },
        IonSpectrum {
            adduct: "[M+Na]+",
            ..spectrum(&moved)
        },
    ] {
        assert!(!group.add(4, "C13H12N2O2", ion).unwrap());
    }
    assert!(!group.add(5, "", spectrum(&moved)).unwrap());
    assert!(group.add(6, "C13H12N2O2", spectrum(&moved)).unwrap());
    let doc = json::parse(group.finish().as_bytes()).unwrap();
    let rows = doc.get("rows").unwrap();
    assert_eq!(rows.entries().len(), 1);
    assert_eq!(
        rows.get("6"),
        Some(&hypothesis(&format!("\"change\":\"+O\",\"ms2\":{MOVED}")))
    );
}

#[test]
fn a_product_spectrum_tells_its_groups_only_if_the_formula_is_the_chosen_one() {
    let ask = |extra: &str| {
        let text = format!(
            "{{\"smiles\":\"CC(O)C(=O)O\",\"product\":\"C3H6O3\",\"positive\":true,\"parent_ms2\":[],\"ms2\":[[91.0390,100],[73.0284,60],[45.0335,30]]{extra}}}"
        );
        json::parse(structures_json(&text).unwrap().as_bytes()).unwrap()
    };
    // not asked: the answer keeps its keys
    assert!(ask("").get("loss_groups").is_none());
    let said = ask(",\"loss_groups\":true");
    let set = said.get("loss_groups").unwrap();
    assert_eq!(set.get("basis").unwrap().str(), Some("assumed_formula"));
    assert_eq!(set.get("if_formula").unwrap().str(), Some("C3H6O3"));
    let arcs = set.get("arcs").unwrap().arr();
    assert_eq!(arcs.len(), 2);
    // the loss of formic acid is named by a cited rule and the water loss by two weak ones; each side lists the other ion once
    let acid = arcs
        .iter()
        .find(|a| {
            a.get("report").unwrap().get("direct").unwrap().arr()[0]
                .get("rule")
                .unwrap()
                .get("loss")
                .unwrap()
                .str()
                == Some("CH2O2")
        })
        .unwrap();
    let carboxyl = acid
        .get("support")
        .unwrap()
        .arr()
        .iter()
        .find(|g| g.get("group").unwrap().str() == Some("carboxylic_acid"))
        .unwrap();
    assert_eq!(carboxyl.get("weak_only").unwrap().bool(), Some(false));
    assert!(carboxyl.get("ions").unwrap().arr().is_empty());
    // unit resolution and an empty spectrum say why there is no list
    let unit = ask(",\"loss_groups\":true,\"resolution\":\"unit\"");
    assert_eq!(
        unit.get("loss_groups")
            .unwrap()
            .get("skipped")
            .unwrap()
            .str(),
        Some("unit")
    );
}

#[test]
fn the_groups_of_a_formula_alone_are_the_key_of_the_product_answer() {
    // the `msngrafo` .wasm answers this request; the key of `mol product` must carry the same bytes
    let ms2 = "[[91.0390,100],[73.0284,60],[45.0335,30]]";
    let whole = structures_json(&format!(
        "{{\"smiles\":\"CC(O)C(=O)O\",\"product\":\"C3H6O3\",\"ms2\":{ms2},\"loss_groups\":true}}"
    ))
    .unwrap();
    let alone = loss_groups_json(&format!("{{\"product\":\"C3H6O3\",\"ms2\":{ms2}}}")).unwrap();
    assert!(whole.ends_with(&format!(",\"loss_groups\":{alone}}}")));
    assert!(loss_groups_json("{\"ms2\":[]}").is_err());
}

/// The sidecar made from the input the link tells: one assessed row with the rules of its formula after the assessment, a row without a spectrum left out.
#[test]
fn the_sidecar_assesses_rows_with_a_spectrum_and_keeps_the_rules_apart() {
    let input = r#"{"schema":"tp-hypotheses-input/1","smiles":"CCOc1ccccc1","positive":true,"unit":false,"adduct":"[M+H]+","parent":[[95.0491,100],[123.0804,40]],"rows":[
{"id":7,"formula":"C8H10O2","adduct":"[M+H]+","rules":["hydroxylation"],"peaks":[[111.0441,100],[95.0491,20]]},
{"id":9,"formula":"C8H10O2","adduct":"[M+H]+","rules":["hydroxylation"],"peaks":[]}]}"#;
    let made = sidecar(input).unwrap().unwrap();
    let doc = json::parse(made.as_bytes()).unwrap();
    let rows = doc.get("rows").unwrap();
    let row = rows.get("7").expect("assessed");
    assert!(row.get("tier").is_some());
    assert_eq!(
        row.get("rules").unwrap().arr()[0].str(),
        Some("hydroxylation")
    );
    assert!(rows.get("9").is_none(), "no spectrum, not assessed");
    assert!(sidecar(&input.replace("CCOc1ccccc1", "not a molecule"))
        .unwrap()
        .is_none());
}

#[test]
fn a_reaction_claims_atoms_only_when_it_names_a_group() {
    let places = |smiles: &str, rule: &str| {
        let input = format!(
            r#"{{"schema":"tp-hypotheses-input/1","smiles":"{smiles}","positive":true,"unit":false,"adduct":"[M+H]+","parent":[],"rows":[
{{"id":1,"formula":"C8H10O2","adduct":"[M+H]+","rules":[{rule}],"peaks":[[111.0441,100]]}}]}}"#
        );
        let made = sidecar(&input).unwrap().unwrap();
        let doc = json::parse(made.as_bytes()).unwrap();
        let row = doc.get("rows").unwrap().get("1").unwrap().clone();
        row.get("rule_atoms").map(|sets| {
            sets.arr()
                .iter()
                .map(|s| s.arr().iter().map(|a| a.f64().unwrap() as u32).collect())
                .collect::<Vec<Vec<u32>>>()
        })
    };
    // CCOc1ccccc1: the ethyl on O is atoms 0 and 1.
    assert_eq!(
        places("CCOc1ccccc1", r#""dealkylation_c2h4""#),
        Some(vec![vec![0, 1]])
    );
    // Two methyls on N: two candidate places for one loss, both atoms for two losses.
    assert_eq!(
        places("CN(C)c1ccccc1", r#""n_demethylation""#),
        Some(vec![vec![0], vec![2]])
    );
    assert_eq!(
        places("CN(C)c1ccccc1", r#""n_demethylation+n_demethylation""#),
        Some(vec![vec![0, 2]])
    );
    assert_eq!(
        places("OC(=O)c1ccccc1", r#""decarboxylation""#),
        Some(vec![vec![0, 1, 2]])
    );
    assert_eq!(
        places("Clc1ccccc1", r#""hydrolytic_dechlorination""#),
        Some(vec![vec![0]])
    );
    // Any carbon can be hydroxylated, so one such way to the formula leaves no place.
    assert_eq!(places("CCOc1ccccc1", r#""hydroxylation""#), None);
    assert_eq!(
        places("CCOc1ccccc1", r#""dealkylation_c2h4","hydroxylation""#),
        None
    );
}
