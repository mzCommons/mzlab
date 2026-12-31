//! The score of a product on invented rows: what each part adds, the threshold, the rows it never touches.

use super::*;
use crate::aligned_meta::RowQ;
use crate::hypo::{Dir, SRC_IMPORTED, SRC_RULE};
use crate::tp::{ST_CONTROL, ST_PARENT, VIA_RULE};
use mzlab_core::elements::{ion_mz, mass};

const PARENT: &str = "C14H18N2O3S";
/// Pieces of an invented parent: the whole, an arm lost with one cut, a core left by two.
fn pieces() -> Vec<Vec<String>> {
    [&["C14H18N2O3S"][..], &["C12H13N2O2S"], &["C8H8NO"]]
        .map(|k| k.iter().map(|f| f.to_string()).collect())
        .to_vec()
}

fn mz_of(f: &str) -> f64 {
    ion_mz(mass(&parse_formula(f).unwrap()), "[M+H]+").unwrap()
}

/// A table of one file with a row per formula at its exact m/z.
fn table(rows: &[&str]) -> Aligned {
    let n = rows.len();
    Aligned {
        n_files: 1,
        mz: rows.iter().map(|f| mz_of(f)).collect(),
        rt: vec![5.0; n],
        area: vec![1e6; n],
        state: vec![crate::aligned::CELL_DETECTED; n],
        ..Aligned::default()
    }
}

fn block(status: &[u8]) -> TpBlock {
    TpBlock {
        status: status.to_vec(),
        notes: vec![0; status.len()],
        via: vec![0; status.len()],
        kinship: vec![0; status.len()],
        ..TpBlock::default()
    }
}

fn hyp(f: &str, sources: u8) -> Hypothesis {
    Hypothesis {
        id: 1,
        sources,
        label: "invented".into(),
        formula: f.into(),
        neutral: mass(&parse_formula(f).unwrap()),
        mz: mz_of(f),
        adduct: "[M+H]+",
        polarity: 1,
        steps: 1,
        level: 0,
        dir: Dir::Free,
        rt_ref: None,
        alternatives: Vec::new(),
        provenance: String::new(),
        smiles: String::new(),
    }
}

/// The MS2 of some sub-formulas of an ion.
fn spec(ions: &[&str]) -> Peaks {
    let e = mzlab_core::elements::ELECTRON;
    let mz: Vec<f64> = ions
        .iter()
        .map(|f| mass(&parse_formula(f).unwrap()) - e)
        .collect();
    Peaks {
        it: vec![100.0; mz.len()],
        mz,
    }
}

struct Case {
    table: Aligned,
    hyps: Vec<Hypothesis>,
    parent: Option<Peaks>,
    spectra: Vec<Option<Peaks>>,
    m1: Vec<Option<f64>>,
    pieces: Vec<Vec<String>>,
    family: Vec<bool>,
}

impl Case {
    fn new(rows: &[&str]) -> Case {
        Case {
            table: table(rows),
            hyps: Vec::new(),
            parent: None,
            spectra: vec![None; rows.len()],
            m1: vec![None; rows.len()],
            pieces: pieces(),
            family: Vec::new(),
        }
    }

    fn rank(&self, b: &mut TpBlock, min_score: f64) {
        self.with_support(b, min_score, None);
    }

    fn with_support(&self, b: &mut TpBlock, min_score: f64, support: Option<&[Support]>) {
        let input = Rank {
            aligned: &self.table,
            hyps: &self.hyps,
            formula: PARENT,
            mz: mz_of(PARENT),
            spec: self.parent.as_ref(),
            polarity: 1,
            pieces: &self.pieces,
            spectra: &|r| self.spectra[r].as_ref(),
            m1: &self.m1,
            min_score,
            family: &self.family,
        };
        match support {
            Some(values) => b.rank_with_support(&input, values),
            None => b.rank(&input),
        }
    }

    fn scores(&self) -> Vec<f64> {
        let mut b = block(&[ST_UNEXPLAINED].repeat(self.table.len()));
        self.rank(&mut b, 0.0);
        (0..self.table.len())
            .map(|r| b.score_of(r).unwrap())
            .collect()
    }
}

#[test]
fn a_formula_near_the_parent_scores_above_one_that_needs_cuts() {
    // the whole skeleton with an oxygen, one arm lost, the core of two cuts, heavy atoms no piece has
    let s = Case::new(&["C14H18N2O4S", "C12H14N2O2S", "C8H9NO", "C9H8N2O2"]).scores();
    assert!(s.windows(2).all(|w| w[0] > w[1]), "{s:?}");
}

#[test]
fn a_row_no_rule_explains_becomes_a_product_and_says_why() {
    let c = Case::new(&["C14H18N2O5S", "C9H8N2O2"]);
    let mut b = block(&[ST_UNEXPLAINED, ST_UNEXPLAINED]);
    c.rank(&mut b, -2.0);
    assert_eq!(b.status, [ST_TP, ST_UNEXPLAINED]);
    assert_eq!(b.via, [VIA_FORMULA, 0]);
    let best = &b.fit_of(0)[0];
    assert_eq!(best.neutral_formula, "C14H18N2O5S");
    let k = best.ranked.as_ref().unwrap();
    assert_eq!((k.cuts, k.d_o, k.d_h), (Some(0), 2, 0));
    // the row below the threshold keeps its formulas, with their score
    assert!(b.score_of(1).unwrap() < -2.0);
}

#[test]
fn a_rule_alone_is_not_enough_and_an_imported_compound_always_is() {
    let far = "C9H8N2O2";
    let mut c = Case::new(&[far, far]);
    c.hyps = vec![hyp(far, SRC_RULE | SRC_IMPORTED)];
    let mut b = block(&[ST_TP, ST_TP]);
    b.via = vec![VIA_RULE, VIA_IMPORTED];
    c.rank(&mut b, -2.0);
    assert_eq!(b.status, [ST_UNEXPLAINED, ST_TP]);
}

#[test]
fn a_conjugate_is_found_without_a_rule_and_says_which_group_it_took() {
    // the parent plus C6H8O6: more carbons than the parent has, so no formula within its elements fits
    let gluc = "C20H26N2O9S";
    let c = Case::new(&[gluc]);
    let mut b = block(&[ST_UNEXPLAINED]);
    c.rank(&mut b, -2.0);
    let best = &b.fit_of(0)[0];
    assert_eq!(best.neutral_formula, gluc);
    let k = best.ranked.as_ref().unwrap();
    assert_eq!(k.group.as_deref(), Some("glucuronide"));
    // the group itself counts as one change of the parent
    assert_eq!((k.cuts, k.d_o, k.d_h), (Some(1), 0, 0));
    assert_eq!(b.status, [ST_TP]);
}

#[test]
fn a_rule_on_a_conjugate_agrees_with_the_formula_found() {
    let gluc = "C20H26N2O9S";
    let mut c = Case::new(&[gluc]);
    c.hyps = vec![hyp(gluc, SRC_RULE)];
    let mut b = block(&[ST_UNEXPLAINED]);
    c.rank(&mut b, -2.0);
    assert_eq!(b.fit_of(0)[0].neutral_formula, gluc);
    assert_eq!(b.status, [ST_TP]);
}

#[test]
fn the_best_rows_of_a_long_run_are_shown_even_below_the_threshold() {
    // sixty rows no formula of the parent fits well: none reaches the threshold, and the run would show nothing
    let mut fs: Vec<String> = (8..=14)
        .flat_map(|c| [6, 8, 10, 12, 14, 16, 18].map(move |h| format!("C{c}H{h}N2O3")))
        .collect();
    fs.truncate(49);
    fs.push("C14H18N2O5S".into());
    let list: Vec<&str> = fs.iter().map(String::as_str).collect();
    let c = Case::new(&list);
    let mut b = block(&[ST_UNEXPLAINED].repeat(list.len()));
    c.rank(&mut b, 5.0);
    let shown = b.status.iter().filter(|&&s| s == ST_TP).count();
    assert!(shown > 0 && shown <= 20, "{shown} rows shown");
    // the one nearest the parent is among them
    assert_eq!(b.status[list.len() - 1], ST_TP);
    // with few rows there is no distribution to stand out from, so nothing is shown
    let few = Case::new(&list[..40]);
    let mut b = block(&[ST_UNEXPLAINED].repeat(40));
    few.rank(&mut b, 5.0);
    assert!(b.status.iter().all(|&s| s == ST_UNEXPLAINED));
}

#[test]
fn a_row_from_a_family_is_a_product_only_from_the_threshold_and_never_takes_a_place_of_the_best() {
    let mut fs: Vec<String> = (8..=14)
        .flat_map(|c| [6, 8, 10, 12, 14, 16, 18].map(move |h| format!("C{c}H{h}N2O3")))
        .collect();
    fs.push("C13H16N2O3".into());
    fs.push("C14H18N2O5S".into());
    let list: Vec<&str> = fs.iter().map(String::as_str).collect();
    let last = list.len() - 1;
    let shown_in = |rows: &[&str], min: f64, family: bool| {
        let mut c = Case::new(rows);
        c.family = (0..rows.len())
            .map(|r| family && r == rows.len() - 1)
            .collect();
        let mut b = block(&[ST_UNEXPLAINED].repeat(rows.len()));
        c.rank(&mut b, min);
        b.status.iter().map(|&s| s == ST_TP).collect::<Vec<_>>()
    };
    let shown = |min: f64, family: bool| shown_in(&list, min, family);
    // out of reach of the threshold the best row is shown by the second arm, but not when it came from a family
    assert!(shown(5.0, false)[last]);
    let by_family = shown(5.0, true);
    assert!(!by_family[last]);
    // the others are chosen as if it were not there
    let own = shown_in(&list[..last], 5.0, false);
    assert!(own.iter().any(|&x| x));
    assert_eq!(by_family[..last], own[..]);
    // from the threshold up it is a product like any other
    assert!(shown(-2.0, true)[last]);
}

#[test]
fn fragments_in_common_with_the_parent_raise_the_score() {
    let mut c = Case::new(&["C14H18N2O4S", "C14H18N2O4S"]);
    c.parent = Some(spec(&["C8H10NO", "C6H8N"]));
    c.spectra = vec![
        Some(spec(&["C8H10NO", "C6H8N"])),
        Some(spec(&["C5H7O2", "C4H6NO"])),
    ];
    let s = c.scores();
    assert!(s[0] > s[1] + 1.0, "{s:?}");
}

#[test]
fn the_isotope_ratio_is_recorded_and_changes_nothing_today() {
    let mut c = Case::new(&["C14H18N2O4S", "C14H18N2O4S", "C14H18N2O4S"]);
    c.m1 = vec![Some(0.30), None, Some(0.04)];
    let s = c.scores();
    assert!(s[0] == s[1] && s[1] == s[2], "{s:?}");
    let seen: Vec<Option<f64>> = (0..3)
        .map(|r| {
            let mut b = block(&[ST_UNEXPLAINED; 3]);
            c.rank(&mut b, 0.0);
            b.fit_of(r)[0].ranked.as_ref().unwrap().m1
        })
        .collect();
    assert!(
        seen[0].is_some_and(|v| v > 1.0) && seen[1].is_none() && seen[2].is_some_and(|v| v < 1.0),
        "{seen:?}"
    );
}

#[test]
fn controls_and_the_parent_are_left_alone_and_a_parent_without_oxygen_can_gain_one() {
    let c = Case::new(&["C14H18N2O4S", PARENT]);
    let mut b = block(&[ST_CONTROL, ST_PARENT]);
    c.rank(&mut b, -9.0);
    assert_eq!(b.status, [ST_CONTROL, ST_PARENT]);
    assert!(b.fit_candidates.is_empty());
    let limits = limits_of(&parse_formula("C13H13N3").unwrap());
    assert!(at(&limits, "O") > 0);
}

#[test]
fn the_parts_survive_the_file() {
    let mut c = Case::new(&["C12H14N2O2S"]);
    c.m1 = vec![Some(0.14)];
    let mut b = block(&[ST_UNEXPLAINED]);
    c.rank(&mut b, -2.0);
    let v = mzlab_core::json::parse(b.meta_json().as_bytes()).unwrap();
    let back = TpBlock::from_meta(&v).fit_candidates;
    let (a, z) = (
        b.fit_of(0)[0].ranked.clone().unwrap(),
        back[0].1[0].ranked.clone().unwrap(),
    );
    assert_eq!((a.cuts, a.d_o, a.d_h), (z.cuts, z.d_o, z.d_h));
    assert!((a.score - z.score).abs() < 0.01 && z.shared.is_none());
}

#[test]
fn a_row_whose_peak_is_not_a_peak_scores_below_the_same_row_with_a_good_one() {
    let mut c = Case::new(&["C12H14N2O2S", "C12H14N2O2S", "C12H14N2O2S"]);
    for shape in [0.97, 0.3] {
        c.table.meta.push(&RowQ {
            q_shape: shape,
            ..RowQ::NONE
        });
    }
    c.table.meta.push(&RowQ::NONE);
    let s = c.scores();
    assert!(s[0] > s[2] && s[2] > s[1], "{s:?}");
    let seen = |r: usize| {
        let mut b = block(&[ST_UNEXPLAINED; 3]);
        c.rank(&mut b, 0.0);
        b.fit_of(r)[0].ranked.as_ref().unwrap().shape
    };
    assert!(seen(0) == Some(f64::from(0.97_f32)) && seen(2).is_none());
}

#[test]
fn the_second_arm_takes_the_best_twentieth_of_a_run_and_never_more_than_fifty() {
    let run =
        |n: usize| -> Vec<(usize, f64)> { (0..n).map(|r| (r, -10.0 - r as f64 / 100.0)).collect() };
    // none reaches the threshold: 400 scored rows give the best twentieth, 4,000 give the cap
    let mid = shown_rows(&run(400), -1.0, &[]);
    assert!((19..=21).contains(&mid.len()), "{} rows", mid.len());
    assert_eq!(shown_rows(&run(4000), -1.0, &[]).len(), TOP_ROWS);
    // the best rows are the ones kept
    assert!(mid.contains(&0) && !mid.contains(&399));
    // the threshold still adds its rows to the shortlist
    let mut rows = run(400);
    rows[399].1 = 0.0;
    assert!(shown_rows(&rows, -1.0, &[]).contains(&399));
}

#[test]
fn a_nitrogen_oxide_lost_by_a_nitrated_formula_is_noted_and_never_scored() {
    // the parent of `Case` plus NO2 less H, then a formula without a new N-O2 group
    let noted = |row: &str, lost: &[&str]| {
        let mut c = Case::new(&[row]);
        let mut mz = vec![150.0];
        mz.extend((lost.iter()).map(|f| mz_of(row) - mass(&parse_formula(f).unwrap())));
        c.spectra = vec![Some(Peaks {
            it: vec![100.0; mz.len()],
            mz,
        })];
        c.hyps = vec![hyp(row, SRC_RULE)];
        let mut b = block(&[ST_UNEXPLAINED]);
        c.rank(&mut b, -99.0);
        let fit = b.fit_of(0);
        let k = fit.iter().find(|k| k.neutral_formula == row).unwrap();
        k.ranked.as_ref().unwrap().loss.clone()
    };
    let nitrated = "C14H17N3O5S";
    assert_eq!(noted(nitrated, &["NO"]).as_deref(), Some("NO"));
    assert_eq!(noted(nitrated, &["NO", "NO2"]).as_deref(), Some("NO2"));
    assert_eq!(noted(nitrated, &["HNO2"]).as_deref(), Some("HNO2"));
    assert_eq!(noted(nitrated, &["NO", "HNO3"]).as_deref(), Some("HNO3"));
    assert_eq!(noted(nitrated, &[]), None);
    assert_eq!(noted("C14H18N2O4S", &["NO2"]), None);
}

#[test]
fn the_loss_of_a_conjugation_group_in_the_ms2_is_noted() {
    let row = "C20H26N2O9S";
    let lose = |f: &str| mz_of(row) - mass(&parse_formula(f).unwrap());
    let loss_of = |group: &str| {
        let mut c = Case::new(&[row]);
        let peaks = vec![lose(group), 150.0];
        c.spectra = vec![Some(Peaks {
            it: vec![100.0; peaks.len()],
            mz: peaks,
        })];
        let mut b = block(&[ST_UNEXPLAINED]);
        c.rank(&mut b, -9.0);
        b.fit_of(0)[0].ranked.as_ref().unwrap().loss.clone()
    };
    assert_eq!(loss_of("C6H8O6").as_deref(), Some("glucuronide"));
    assert_eq!(loss_of("SO3").as_deref(), Some("sulfate"));
    // a loss of the mass of a group that is not shown (acetyl) is not noted
    assert_eq!(loss_of("C2H2O"), None);
    // the same row without a peak at the loss: no note
    let mut c = Case::new(&[row]);
    c.spectra = vec![Some(Peaks {
        it: vec![100.0],
        mz: vec![150.0],
    })];
    let mut b = block(&[ST_UNEXPLAINED]);
    c.rank(&mut b, -9.0);
    assert_eq!(b.fit_of(0)[0].ranked.as_ref().unwrap().loss, None);
}

#[test]
fn the_set_of_weights_that_scored_the_run_is_kept_in_the_file_and_an_old_file_has_none() {
    let mut c = Case::new(&["C12H14N2O2S"]);
    let mut b = block(&[ST_UNEXPLAINED]);
    assert_eq!(b.scale, None, "nothing scored yet");
    // an invented structure (the pieces) and no MS2 of the parent: structure yes, MS2 no
    c.rank(&mut b, -2.0);
    assert_eq!(b.scale, Some((true, false)));
    let back = |b: &TpBlock| {
        TpBlock::from_meta(&mzlab_core::json::parse(b.meta_json().as_bytes()).unwrap())
    };
    assert_eq!(back(&b).scale, Some((true, false)));
    // with the MS2 of the parent and without pieces
    c.parent = Some(spec(&["C12H13N2OS"]));
    c.pieces = Vec::new();
    let mut b = block(&[ST_UNEXPLAINED]);
    c.rank(&mut b, -2.0);
    assert_eq!(b.scale, Some((false, true)));
    assert_eq!(back(&b).scale, Some((false, true)));
    // a file written before the key existed reads as none
    let mut old = b.clone();
    old.scale = None;
    assert!(!old.meta_json().contains("\"scale\""));
    assert_eq!(back(&old).scale, None);
}

#[test]
fn local_background_stays_inspectable_without_displacing_supported_rows() {
    let mut case = Case::new(&["C14H18N2O4S"; 60]);
    case.family = vec![false; 60];
    case.family[1] = true;
    for threshold in [-9., 5.] {
        let mut b = block(&[ST_UNEXPLAINED; 60]);
        b.status[2] = ST_TP;
        b.via[2] = VIA_IMPORTED;
        case.with_support(&mut b, threshold, Some(&[Support::NoProminence; 3]));
        assert_eq!(&b.status[..3], &[ST_UNEXPLAINED, ST_UNEXPLAINED, ST_TP]);
        assert_eq!(b.via[2], VIA_IMPORTED);
        assert!(b.score_of(0).is_some() && b.score_of(1).is_some());
        assert!(b.status[3..].contains(&ST_TP));
    }
}

#[test]
fn per_file_traces_preserve_transient_missing_and_imported_rows() {
    let mut case = Case::new(&["C14H18N2O4S"; 60]);
    case.table.n_files = 3;
    case.table.area.resize(180, 1e6);
    let times = [0., 1., 2., 3., 4., 5., 6., 7., 8.];
    let drift = times.map(|v| v + 2.);
    let mut peak = drift;
    peak[4] += 7.;
    peak[5] += 1.;
    let spectra = |_: usize| None;
    for min_score in [-9., 5.] {
        let input = Rank {
            aligned: &case.table,
            hyps: &case.hyps,
            formula: PARENT,
            mz: mz_of(PARENT),
            spec: None,
            polarity: 1,
            pieces: &case.pieces,
            spectra: &spectra,
            m1: &case.m1,
            min_score,
            family: &case.family,
        };
        let mut b = block(&[ST_UNEXPLAINED; 60]);
        b.status[2] = ST_TP;
        b.via[2] = VIA_IMPORTED;
        let mut seen = Vec::new();
        b.rank_with_traces(
            &input,
            &[0, 1],
            |row, file| {
                if row == 1 && file == 1 {
                    return None;
                }
                Some(LocalTrace {
                    time: &times,
                    signal: if row >= 3 && file == 0 { &peak } else { &drift },
                    centre: 4.,
                    radius: 1.,
                })
            },
            |row, file, value| seen.push((row, file, value)),
        );
        assert_eq!(seen.len(), 120);
        assert_eq!(seen[3], (1, 1, None));
        assert_eq!(seen[6].2.unwrap().support(), Support::Coherent);
        assert_eq!(seen[7].2.unwrap().support(), Support::NoProminence);
        assert_eq!(b.status[0], ST_UNEXPLAINED);
        assert_eq!(b.via[2], VIA_IMPORTED);
        assert_eq!(b.status[2], ST_TP);
        assert!(b.status[3..].contains(&ST_TP));
        if min_score < 0. {
            assert_eq!(b.status[1], ST_TP);
        }
    }
}

#[path = "score_panel_tests.rs"]
mod panel;

#[path = "score_flat_tests.rs"]
mod flat;
