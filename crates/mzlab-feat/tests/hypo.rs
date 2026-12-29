//! Hypotheses of the targeted pass: with the rules file `TP_Mine/data/regole_tp_3.json` the hypotheses of the rules have the masses of the frozen
//! answers of the former Python list (golden file `ipotesi_regole.json`), the order and the ids are stable (same SHA-256 twice), and the other
//! sources work.

use std::path::{Path, PathBuf};

use mzlab_core::elements;
use mzlab_feat::hypo::*;
use mzlab_feat::suspects::Suspects;
use serde_json::Value;
use sha2::{Digest, Sha256};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn rules() -> Rules {
    Rules::parse(&std::fs::read(root().join("TP_Mine/data/regole_tp_3.json")).unwrap()).unwrap()
}

fn none<'a>() -> Inputs<'a> {
    Inputs {
        parent: "C12H17ClN2O3S",
        suspects: None,
        families: &[],
        imported: &[],
        fragments: &[],
        groups: None,
    }
}

fn sha(r: &Registry) -> String {
    Sha256::digest(r.to_json().as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

#[test]
fn rule_hypotheses_match_the_python_list() {
    let g: Value = serde_json::from_slice(
        &std::fs::read(root().join("tests/golden/feat/ipotesi_regole.json")).unwrap(),
    )
    .unwrap();
    let rules = rules();
    let p = HypoParams::default();
    for parent in g["parents"].as_array().unwrap() {
        let formula = parent["formula"].as_str().unwrap();
        let reg = generate(
            &rules,
            &Inputs {
                parent: formula,
                ..none()
            },
            &p,
        )
        .unwrap();
        let want = parent["hypotheses"].as_array().unwrap();
        assert_eq!(reg.len(), want.len(), "{formula}");
        for (h, w) in reg.hyps.iter().zip(want) {
            assert_eq!(h.formula, w["formula"].as_str().unwrap(), "{formula}");
            assert_eq!(
                h.steps as u64,
                w["steps"].as_u64().unwrap(),
                "{formula} {}",
                h.formula
            );
            assert!((h.neutral - w["mass"].as_f64().unwrap()).abs() < 1e-6);
            assert!((h.mz - w["mz"].as_f64().unwrap()).abs() < 1e-6);
            assert_eq!(h.sources, SRC_RULE);
        }
    }
}

#[test]
fn two_runs_give_the_same_registry() {
    let rules = rules();
    let fam = [FamilyBase {
        mz: 330.1,
        rt: 5.0,
        polarity: 1,
    }];
    let imp = [Imported {
        name: "lista 1".into(),
        formula: "C6H12O6".into(),
        mass: None,
        ..Imported::default()
    }];
    let inp = Inputs {
        families: &fam,
        imported: &imp,
        ..none()
    };
    let a = generate(&rules, &inp, &HypoParams::default()).unwrap();
    let b = generate(&rules, &inp, &HypoParams::default()).unwrap();
    assert_eq!(sha(&a), sha(&b));
    assert!(a.hyps.windows(2).all(|w| w[0].mz <= w[1].mz));
    assert!(a.hyps.iter().enumerate().all(|(i, h)| h.id as usize == i));
    assert_eq!(a.by_source()["family"], 5);
    assert_eq!(a.by_source()["imported"], 1);
}

#[test]
fn unknown_version_and_format_are_refused() {
    // an old file (`/1`, `/2`) or a newer one is refused, never converted; the error names the version found and the one read
    for v in [1, 2, 4] {
        let doc = format!(r#"{{"format":"regole_tp","version":{v},"profiles":{{}}}}"#);
        let e = Rules::parse(doc.as_bytes()).err().unwrap();
        assert_eq!(e.key, "error.hypo.rulesVersion");
    }
    assert_eq!(
        Rules::parse(br#"{"format":"other","version":3}"#)
            .err()
            .unwrap()
            .key,
        "error.hypo.rulesFormat"
    );
    let bad = br#"{"format":"regole_tp","version":3,"default_profile":"p","profiles":{"p":{"rules":[{"id":"x","formula_delta":"+Qq","max_steps":1,"prediction_level":4,"source":"transformation_table","rt_direction":"free"}]}}}"#;
    assert_eq!(Rules::parse(bad).err().unwrap().key, "error.hypo.rule");
}

#[test]
fn class_rules_need_the_group_and_dealkylation_is_there() {
    let rules = rules();
    let reg = generate(
        &rules,
        &Inputs {
            parent: "C9H13N3O2",
            ..none()
        },
        &HypoParams::default(),
    )
    .unwrap();
    assert!(reg
        .hyps
        .iter()
        .all(|h| !h.label.contains("dechlorination") && !h.label.contains("SO2")));
    let reg = generate(&rules, &none(), &HypoParams::default()).unwrap();
    let has = |l: &str| reg.hyps.iter().any(|h| h.label == l && h.steps == 1);
    for l in [
        "hydroxylation",
        "demethylation",
        "loss_of_c2h4",
        "loss_of_c4h8",
        "reductive_dechlorination",
        "hydrolytic_dechlorination",
        "dihydroxylation",
    ] {
        assert!(has(l), "{l}");
    }
}

#[test]
fn family_members_and_other_polarity() {
    let fam = [
        FamilyBase {
            mz: 100.0,
            rt: 3.0,
            polarity: 1,
        },
        FamilyBase {
            mz: 98.0,
            rt: 4.0,
            polarity: -1,
        },
    ];
    let r = generate(
        &rules(),
        &Inputs {
            parent: "C12H17ClN2O3S",
            families: &fam,
            ..none()
        },
        &HypoParams {
            other_polarity: true,
            ..Default::default()
        },
    )
    .unwrap();
    let f: Vec<_> = r.hyps.iter().filter(|h| h.sources == SRC_FAMILY).collect();
    assert_eq!(f.len(), 6);
    let na = f.iter().find(|h| h.adduct == "[M+Na]+").unwrap();
    assert!((na.mz - (100.0 - 1.007276 + 22.989218)).abs() < 1e-3);
    assert_eq!(na.rt_ref, Some(3.0));
    assert!(f
        .iter()
        .any(|h| h.polarity == 1 && h.adduct == "[M+H]+" && (h.mz - 101.003355).abs() < 1e-9));
}

#[test]
fn fragments_must_come_from_the_parent() {
    let rules = rules();
    let ok = generate(
        &rules,
        &Inputs {
            fragments: &["C6H9N2O".to_string()],
            ..none()
        },
        &HypoParams::default(),
    )
    .unwrap();
    assert_eq!(
        ok.hyps
            .iter()
            .filter(|h| h.sources == SRC_CLEAVAGE && h.steps == 1)
            .count(),
        1
    );
    let e = generate(
        &rules,
        &Inputs {
            fragments: &["C20H9".to_string()],
            ..none()
        },
        &HypoParams::default(),
    )
    .err()
    .unwrap();
    assert_eq!(e.key, "error.hypo.fragment");
}

#[test]
fn a_cleavage_product_takes_one_reaction_of_the_rules() {
    let rules = rules();
    let frag = ["C6H9N2O".to_string()];
    let run = |max_steps| {
        generate(
            &rules,
            &Inputs {
                fragments: &frag,
                ..none()
            },
            &HypoParams {
                max_steps,
                ..HypoParams::default()
            },
        )
        .unwrap()
    };
    let two = run(2);
    let products: Vec<_> = two
        .hyps
        .iter()
        .filter(|h| {
            h.steps == 2 && h.sources & SRC_CLEAVAGE != 0 && h.label.starts_with("cleavage+")
        })
        .collect();
    assert!(!products.is_empty());
    // the fragment plus an oxygen (hydroxylation): a product of the cleavage, never a product of the parent in one step
    let oxy = elements::mass(&elements::parse_formula("C6H9N2O2").unwrap()) + 1.007276;
    assert!(products
        .iter()
        .any(|h| (h.mz - oxy).abs() < 1e-3 && h.level >= 4));
    // one step only: the cleavage alone, no second reaction
    assert!(run(1)
        .hyps
        .iter()
        .all(|h| h.label != "cleavage" || h.steps == 1));
    assert!(run(1)
        .hyps
        .iter()
        .all(|h| !h.label.starts_with("cleavage+")));
    // same twice, byte for byte
    assert_eq!(sha(&two), sha(&run(2)));
}

fn pad8(v: &mut Vec<u8>) {
    while !v.len().is_multiple_of(8) {
        v.push(0);
    }
}

/// A `.mzsus` with the given (mass, formula, sources, pubmed) rows, ordered by mass.
fn mzsus(rows: &[(f64, &str, u8, u16)]) -> Vec<u8> {
    let (n, nf) = (rows.len(), rows.len());
    let mut v = b"MZSU".to_vec();
    for x in [1u16, 1] {
        v.extend_from_slice(&x.to_le_bytes());
    }
    for x in [n as u32, nf as u32, 0, 2, 0, 0] {
        v.extend_from_slice(&x.to_le_bytes());
    }
    let sec = |b: Vec<u8>, v: &mut Vec<u8>| {
        v.extend_from_slice(&b);
        pad8(v);
    };
    sec(b"{}".to_vec(), &mut v);
    sec(
        rows.iter().flat_map(|r| r.0.to_le_bytes()).collect(),
        &mut v,
    );
    sec(
        (0..n)
            .flat_map(|i| (0..14).map(move |k| b'A' + ((i + k) % 26) as u8))
            .collect(),
        &mut v,
    );
    sec(
        (0..n as u32).flat_map(|i| i.to_le_bytes()).collect(),
        &mut v,
    );
    sec(rows.iter().map(|r| r.2).collect(), &mut v);
    sec(
        rows.iter().flat_map(|r| r.3.to_le_bytes()).collect(),
        &mut v,
    );
    sec(vec![0u8; 2 * n], &mut v);
    sec(vec![], &mut v);
    let mut off = vec![0u32];
    for r in rows {
        off.push(off.last().unwrap() + r.1.len() as u32);
    }
    sec(off.iter().flat_map(|x| x.to_le_bytes()).collect(), &mut v);
    sec(rows.iter().flat_map(|r| r.1.bytes()).collect(), &mut v);
    v
}

#[test]
fn suspects_are_filtered_cut_and_labelled() {
    let rows = [
        (122.0, "C6H6O3", 4u8, 3u16), // oxygen not in the parent's reach? C6 O3: derivable (O <= 3+3)
        (180.0, "C6H12O6", 4, 50),    // H 12 <= 17, O 6 <= 6
        (200.0, "C10H20Br", 4, 9),    // Br the parent lacks
        (250.0, "C11H14N2O2", 1, 90), // no reaction bit
        (300.0, "C12H17ClN2O5S", 4, 20), // derivable
    ];
    let s = Suspects::open(&mzsus(&rows)).unwrap();
    let p = HypoParams {
        max_suspects: 2,
        ..Default::default()
    };
    let reg = generate(
        &rules(),
        &Inputs {
            suspects: Some(&s),
            ..none()
        },
        &p,
    )
    .unwrap();
    let sus: Vec<_> = reg
        .hyps
        .iter()
        .filter(|h| h.sources & SRC_SUSPECT != 0)
        .collect();
    assert_eq!(sus.len(), 2);
    assert_eq!(reg.suspects_cut, 1);
    assert!(
        sus.iter().any(|h| h.formula == "C6H12O6")
            && sus.iter().any(|h| h.formula == "C12H17ClN2O5S")
    );
    // C12H17ClN2O5S is also +O2 of the parent: one hypothesis, two sources
    let both = reg
        .hyps
        .iter()
        .find(|h| h.formula == "C12H17ClN2O5S")
        .unwrap();
    assert_eq!(both.sources, SRC_RULE | SRC_SUSPECT);
}

fn filtered(steps: u8, m2_ref: Option<f64>, imp: &[Imported]) -> Registry {
    let inp = Inputs {
        imported: imp,
        ..none()
    };
    let p = HypoParams {
        formula_filter: true,
        filter_steps: steps,
        m2_ref,
        ..HypoParams::default()
    };
    generate(&rules(), &inp, &p).unwrap()
}

#[test]
fn the_formula_filter_is_off_by_default_and_logs_what_it_drops() {
    let imp = [Imported {
        name: "far".into(),
        formula: "C6H12O6".into(),
        mass: None,
        ..Imported::default()
    }];
    let inp = Inputs {
        imported: &imp,
        ..none()
    };
    let off = generate(&rules(), &inp, &HypoParams::default()).unwrap();
    assert!(off.filter.is_none() && !off.to_json().contains("\"filter\""));
    let on = filtered(2, None, &imp);
    let f = on.filter.as_ref().unwrap();
    // the unrelated sugar is not reachable and has no Cl or S: it is out for both reasons, counted once as unreachable
    assert!(on.hyps.iter().all(|h| h.formula != "C6H12O6"));
    assert_eq!(f.seen, f.kept + f.unreachable + f.m2_off);
    assert_eq!(f.kept, on.len());
    assert!(f.unreachable >= 1 && f.m2_source == "parent_formula");
    assert!(on.to_json().contains("\"filter\":{\"steps\":2"));
    // fewer steps keep no more, the same bytes twice, an observed ratio is the one used
    assert!(filtered(1, None, &imp).len() <= on.len());
    assert_eq!(sha(&on), sha(&filtered(2, None, &imp)));
    let obs = filtered(2, Some(0.0), &imp);
    assert_eq!(obs.filter.as_ref().unwrap().m2_source, "observed");
    // with an observed ratio of 0 only formulas without Cl or S (M+2/M within 0.1 of 0) stay
    assert!(obs.len() < on.len());
    assert!(obs.hyps.iter().all(|h| {
        let c: Vec<(String, i64)> = elements::parse_formula(&h.formula)
            .unwrap()
            .into_iter()
            .map(|(e, n)| (e, n as i64))
            .collect();
        mzlab_core::composition::isotope_ratios(&c).1 <= 0.1
    }));
}

#[test]
fn the_formula_filter_keeps_the_products_that_lost_a_halogen() {
    let on = |parent: &'static str| {
        let inp = Inputs { parent, ..none() };
        let p = HypoParams {
            formula_filter: true,
            max_steps: 2,
            ..HypoParams::default()
        };
        generate(&rules(), &inp, &p).unwrap()
    };
    // one Cl, two Cl and one Br: replaced by H or OH, once and twice
    for (parent, products) in [
        ("C12H18ClNO", &["C12H19NO", "C12H19NO2"][..]),
        (
            "C14H11Cl2NO2",
            &["C14H12ClNO2", "C14H12ClNO3", "C14H13NO2", "C14H13NO4"],
        ),
        ("C10H12BrNO", &["C10H13NO", "C10H13NO2"]),
    ] {
        let r = on(parent);
        for f in products {
            assert!(r.hyps.iter().any(|h| h.formula == *f), "{parent}: {f}");
        }
        assert_eq!(r.filter.as_ref().unwrap().m2_off, 0, "{parent}");
    }
    // another element that moves the ratio still counts: a reference no formula of this parent has leaves nothing
    assert_eq!(filtered(2, Some(0.9), &[]).len(), 0);
}

fn gen_run(p: HypoParams) -> Registry {
    generate(&rules(), &none(), &p).unwrap()
}

#[test]
fn the_generation_log_is_off_by_default_and_changes_only_its_own_block() {
    let plain = gen_run(HypoParams::default());
    assert!(plain.generations.is_none());
    assert!(!plain.to_json().contains("\"generations\""));
    let logged = gen_run(HypoParams {
        generation_log: true,
        ..HypoParams::default()
    });
    // the hypotheses are the same, the block is the only difference
    assert_eq!(logged.hyps, plain.hyps);
    let g = logged.generations.as_ref().unwrap();
    assert_eq!(g.counts.len(), 2);
    assert!(g.counts.iter().all(|c| c.cut == 0 && c.formed > 0));
    assert!(!g.rules.is_empty() && g.cap == 0);
    assert!(logged.to_json().contains("\"generations\":{\"profile\":"));
}

#[test]
fn three_generations_add_formulas_and_keep_the_first_two_unchanged() {
    let two = gen_run(HypoParams {
        generation_log: true,
        ..HypoParams::default()
    });
    let three = gen_run(HypoParams {
        max_steps: 3,
        generation_log: true,
        ..HypoParams::default()
    });
    let (a, b) = (
        two.generations.as_ref().unwrap(),
        three.generations.as_ref().unwrap(),
    );
    assert_eq!(b.counts.len(), 3);
    assert_eq!(a.counts[..], b.counts[..2]);
    assert!(b.counts[2].formed > 0);
    assert!(three.hyps.iter().any(|h| h.steps == 3));
    assert!(three.hyps.len() > two.hyps.len());
}

#[test]
fn a_cap_keeps_the_best_level_cuts_the_rest_and_a_cut_formula_does_not_come_back() {
    let free = gen_run(HypoParams {
        max_steps: 3,
        ..HypoParams::default()
    });
    let capped = gen_run(HypoParams {
        max_steps: 3,
        max_per_generation: 5,
        ..HypoParams::default()
    });
    let g = capped.generations.as_ref().unwrap();
    assert_eq!(g.cap, 5);
    for c in &g.counts {
        assert!(c.formed - c.cut <= 5, "{c:?}");
    }
    assert!(g.counts.iter().any(|c| c.cut > 0));
    for s in 1..=3u8 {
        let kept = capped.hyps.iter().filter(|h| h.steps == s).count();
        assert!(kept <= 5, "generation {s}: {kept}");
    }
    // every kept hypothesis is one the free run had, with the same path length
    for h in &capped.hyps {
        let f = free.hyps.iter().find(|x| x.formula == h.formula).unwrap();
        assert_eq!(f.steps, h.steps);
    }
    assert!(capped.to_json().contains("\"max_per_generation\":5"));
}

/// A rule named after the atoms it loses has that change: `ring_opening_minus_co` is -CO (it was -C+O).
#[test]
fn ring_opening_minus_co_loses_co() {
    let r = rules();
    let rule = r
        .rules
        .iter()
        .find(|x| x.id == "ring_opening_minus_co")
        .unwrap();
    assert_eq!(rule.delta_text, "-CO");
}
