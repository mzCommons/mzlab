//! How a match groups library spectra into compounds (MS2-ID-COMPOUNDS): names that end in «m-…», many spectra of one compound, analogues beside exact hits,
//! records whose ion mode says nothing, and the flags of an ion read as another adduct. Invented values.
#![cfg(feature = "flow")]

use mzlab_lib::build::{build_in_memory, BuildOpts};
use mzlab_lib::libmatch_req::match_text;
use mzlab_lib::libset::LibSet;
use mzlab_lib::parse::{parse_all, Format};
use mzlab_lib::read::{Library, CACHE_BYTES};
use serde_json::{json, Value};

const PEAKS: [(f64, f64); 6] = [
    (80.05, 20.0),
    (95.06, 40.0),
    (110.07, 100.0),
    (125.08, 60.0),
    (140.09, 30.0),
    (155.1, 70.0),
];

struct Rec<'a> {
    name: &'a str,
    key: char,
    adduct: &'a str,
    prec: f64,
    mode: &'a str,
    peaks: [(f64, f64); 6],
}

fn rec(name: &str, key: char) -> Rec<'_> {
    Rec {
        name,
        key,
        adduct: "[M+H]+",
        prec: 201.1,
        mode: "Positive",
        peaks: PEAKS,
    }
}

fn ask(recs: &[Rec], prec: f64, extra: Value) -> Value {
    let mut text = String::new();
    for r in recs {
        let key = r.key.to_string().repeat(14);
        // a blank key: a record that states no structure
        let ids = match r.key {
            ' ' => String::new(),
            _ => format!("InChIKey: {key}-UHFFFAOYSA-N\nFormula: C12H12N2O\nSMILES: CC\n"),
        };
        text += &format!(
            "Name: {}\nPrecursorMZ: {}\nPrecursor_type: {}\nIon_mode: {}\n{ids}Num Peaks: 6\n",
            r.name, r.prec, r.adduct, r.mode
        );
        for (m, i) in r.peaks {
            text += &format!("{m} {i}\n");
        }
        text += "\n";
    }
    let spectra = parse_all(Format::Msp, text.as_bytes()).0;
    let bytes = build_in_memory(&spectra, BuildOpts::default()).unwrap().0;
    let set = LibSet::new(vec![Library::open(bytes, CACHE_BYTES).unwrap()]).unwrap();
    let (mz, it): (Vec<f64>, Vec<f64>) = PEAKS.iter().copied().unzip();
    let mut q = json!({"prec": prec, "pol": 1, "mz": mz, "it": it});
    q.as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    serde_json::from_str(&match_text(&set, &q.to_string()).unwrap()).unwrap()
}

fn names(v: &Value) -> Vec<&str> {
    let all = v["compounds"].as_array().unwrap();
    all.iter().filter_map(|c| c["name"].as_str()).collect()
}

#[test]
fn a_name_that_ends_in_a_meta_position_is_not_cut_like_an_adduct() {
    let v = ask(
        &[rec("Methyl m-toluate", 'A'), rec("Methyl m-anisate", 'B')],
        201.1,
        json!({}),
    );
    assert_eq!(names(&v).len(), 2);
}

#[test]
fn many_spectra_of_one_compound_do_not_hide_the_next_one() {
    let mut recs = Vec::new();
    for i in 0..50 {
        let mut r = rec("Alpha", 'A');
        r.peaks[0].1 += f64::from(i) * 0.01;
        recs.push(r);
    }
    for i in 0..5 {
        let mut r = rec("Beta", 'B');
        r.peaks[1].1 = 43.0 + f64::from(i);
        recs.push(r);
    }
    let v = ask(&recs, 201.1, json!({}));
    assert_eq!(names(&v), ["Alpha", "Beta"]);
    // the shortlist (3 x 15 spectra) is as before, the missing compound brings at most three
    let n = |k: usize| v["compounds"][k]["spectra"].as_array().unwrap().len();
    assert_eq!((n(0), n(1)), (45, 3));
    assert_eq!(names(&ask(&recs, 201.1, json!({"top": 1}))), ["Alpha"]);
}

#[test]
fn an_exact_spectrum_leads_its_compound_before_a_better_scored_analogue() {
    let mut exact = rec("Gamma", 'G');
    (exact.peaks[0].1, exact.peaks[2].1) = (90.0, 30.0);
    let mut sodium = rec("Gamma", 'G');
    (sodium.adduct, sodium.prec) = ("[M+Na]+", 223.082);
    let mut other = rec("Delta", 'D');
    other.prec = 215.116;
    let v = ask(
        &[exact, sodium, other],
        201.1,
        json!({"analogs": true, "flags": true}),
    );
    let c = &v["compounds"][0];
    assert_eq!(
        (c["name"].as_str(), c["badge"].as_str()),
        (Some("Gamma"), Some("exact"))
    );
    assert_eq!(c["spectra"][0]["score_kind"], "entropy");
    assert_eq!(c["spectra"][1]["score_kind"], "modified_cosine");
    assert!(c["spectra"][1].get("fragment_evidence").is_none());
    // the next compound is only an analogue: its score is of another kind and gives no lead
    assert_eq!(v["compounds"][1]["badge"], "analog");
    assert_eq!(v["flags"]["items"], json!([]));
}

#[test]
fn a_record_whose_ion_mode_says_nothing_is_found_by_its_adduct() {
    for mode in ["N/A", "NA", "None"] {
        let mut r = rec("Epsilon", 'E');
        r.mode = mode;
        assert_eq!(names(&ask(&[r], 201.1, json!({}))), ["Epsilon"], "{mode}");
    }
}

#[test]
fn the_companions_of_an_ion_read_as_sodium_come_from_its_own_neutral_mass() {
    let neutral = 201.1 - 1.007276;
    let sodium = neutral + 22.989218;
    let ms1 = json!({"mz": [201.1, sodium], "it": [100.0, 50.0]});
    let v = ask(
        &[rec("Zeta", 'Z')],
        sodium,
        json!({"adduct": "[M+Na]+", "flags": true, "ms1": ms1}),
    );
    let items = v["flags"]["items"].as_array().unwrap();
    let labels: Vec<_> = items.iter().filter_map(|i| i["label"].as_str()).collect();
    assert_eq!(labels, ["[M+H]+"]);
}

#[test]
fn a_compound_whose_best_spectrum_has_no_key_takes_it_from_the_next() {
    let mut keyed = rec("Epsilon", 'E');
    keyed.peaks[0].1 = 60.0;
    let v = ask(&[rec("Epsilon", ' '), keyed], 201.1, json!({}));
    assert_eq!(names(&v), ["Epsilon"]);
    let c = &v["compounds"][0];
    assert_eq!(c["spectra"][0]["inchikey"], "", "the best one states none");
    assert_eq!(c["inchikey14"], "EEEEEEEEEEEEEE");
    assert_eq!(
        (&c["formula"], &c["smiles"]),
        (&json!("C12H12N2O"), &json!("CC"))
    );
}

#[test]
fn the_result_limit_keeps_all_tied_alternatives_in_either_input_order() {
    // More than the initial shortlist, the wider search and its pruning window.
    let labels: Vec<_> = (0..120)
        .map(|i| format!("Lipid candidate {i:03}"))
        .collect();
    let mut records: Vec<_> = labels.iter().map(|name| rec(name, ' ')).collect();
    let prec = records[0].prec;
    let all = ask(&records, prec, json!({"top": 100}));
    let score = &all["compounds"][0]["spectra"][0]["score"];
    assert!(score.is_number());
    for _ in 0..2 {
        let result = ask(&records, prec, json!({"top": 1}));
        assert_eq!(names(&result), labels);
        for compound in result["compounds"].as_array().unwrap() {
            assert_eq!(&compound["spectra"][0]["score"], score);
            let evidence = &compound["spectra"][0]["fragment_evidence"];
            assert_eq!(evidence["contradictory_absent"], json!([]));
            assert_eq!(
                evidence["supporting_pairs"].as_array().unwrap().len(),
                PEAKS.len()
            );
        }
        records.reverse();
    }
}

#[test]
fn a_tie_at_the_compound_cutoff_does_not_admit_lower_scores() {
    let mut records = [
        rec("Leader", 'A'),
        rec("First", 'B'),
        rec("Second", 'C'),
        rec("Last", 'D'),
    ];
    records[1].peaks[0].1 *= 2.0;
    records[2].peaks[0].1 *= 2.0;
    records[3].peaks[0].1 *= 5.0;
    let prec = records[0].prec;
    for _ in 0..2 {
        assert_eq!(names(&ask(&records, prec, json!({"top": 1}))), ["Leader"]);
        assert_eq!(
            names(&ask(&records, prec, json!({"top": 2}))),
            ["Leader", "First", "Second"]
        );
        records.reverse();
    }
}

#[test]
fn analogue_ties_survive_the_hybrid_candidate_window() {
    let labels: Vec<_> = (0..305).map(|i| format!("Lipid analogue {i:03}")).collect();
    let mut records: Vec<_> = labels.iter().map(|name| rec(name, ' ')).collect();
    let prec = records[0].prec;
    for record in &mut records {
        record.prec += 1.0;
    }
    for _ in 0..2 {
        let result = ask(&records, prec, json!({"top": 1, "analogs": true}));
        assert_eq!(names(&result).len(), labels.len());
        assert_eq!(names(&result), labels);
        records.reverse();
    }
}

#[test]
fn equal_scores_from_different_match_kinds_do_not_extend_the_cutoff() {
    let exact = rec("Exact", 'A');
    let mut analogue = rec("Analogue", 'B');
    let prec = exact.prec;
    analogue.prec += 1.0;
    let records = [analogue, exact];
    let both = ask(&records, prec, json!({"top": 2, "analogs": true}));
    assert_eq!(names(&both), ["Exact", "Analogue"]);
    let first = ask(&records, prec, json!({"top": 1, "analogs": true}));
    assert_eq!(names(&first), ["Exact"]);
}

#[test]
fn fragment_evidence_stays_with_each_reference_and_polarity() {
    let mut records = [rec("Alpha", 'A'), rec("Alpha", 'A'), rec("Beta", 'B')];
    let prec = records[0].prec;
    records[1].adduct = "[M+Na]+";
    records[1].peaks[1].0 = (PEAKS[0].0 + PEAKS[1].0) / 2.0;
    records[2].mode = "Negative";
    records[2].adduct = "[M-H]-";
    for _ in 0..2 {
        let v = ask(&records, prec, json!({}));
        assert_eq!(names(&v), ["Alpha"]);
        let spectra = v["compounds"][0]["spectra"].as_array().unwrap();
        assert_eq!(spectra.len(), 2);
        for s in spectra {
            let e = &s["fragment_evidence"];
            assert_eq!(e["library_polarity"], 1);
            let pairs = s["pairs"].as_array().unwrap();
            let indices: Vec<_> = (0..pairs.len()).collect();
            assert_eq!(e["supporting_pairs"], json!(indices));
            assert!(pairs.iter().all(|p| p["kind"] == "direct"));
            if s["adduct"] == "[M+Na]+" {
                assert_eq!(pairs.len(), PEAKS.len() - 1);
                assert_eq!(e["contradictory_absent"], json!([1]));
            } else {
                assert_eq!(s["adduct"], "[M+H]+");
                assert_eq!(pairs.len(), PEAKS.len());
                assert_eq!(e["contradictory_absent"], json!([]));
            }
        }
        let negative = ask(&records, prec, json!({"pol": -1}));
        assert_eq!(names(&negative), ["Beta"]);
        let s = &negative["compounds"][0]["spectra"][0];
        assert_eq!(s["adduct"], "[M-H]-");
        assert_eq!(s["fragment_evidence"]["library_polarity"], -1);
        records.reverse();
    }
}

#[test]
fn a_negative_glycerophospholipid_says_which_chain_the_spectrum_holds() {
    let mut r = rec("PE 16:0_18:1", 'A');
    r.mode = "Negative";
    r.adduct = "[M-H]-";
    // Above the carboxylates: the cleaning drops the peaks at and over the precursor.
    r.prec = 716.5;
    let prec = r.prec;
    r.peaks[0] = (255.233, 80.0);
    r.peaks[1] = (281.2486, 90.0);
    // The query holds palmitate and only a trace of oleate, under 1 % of the base peak.
    let v = ask(
        &[r],
        prec,
        json!({"pol": -1, "mz": [110.07, 255.2331, 281.2486], "it": [100.0, 50.0, 0.5]}),
    );
    let chains = &v["compounds"][0]["spectra"][0]["fragment_evidence"]["chains"];
    assert_eq!(chains.as_array().unwrap().len(), 2, "{v}");
    assert_eq!(chains[0]["chain"], "16:0");
    assert_eq!(chains[0]["in_query"], true);
    assert_eq!(chains[1]["chain"], "18:1");
    assert_eq!(chains[1]["in_query"], false);
    assert_eq!(chains[1]["in_library"], true);
    assert!((chains[1]["mz"].as_f64().unwrap() - 281.2486).abs() < 1e-4);
    // Positive mode, or another class: no entry rather than a guess.
    let v = ask(&[rec("PE 16:0_18:1", 'A')], 201.1, json!({}));
    let e = &v["compounds"][0]["spectra"][0]["fragment_evidence"];
    assert!(e.get("chains").is_none(), "{e}");
}

#[test]
fn an_extra_isolation_window_peak_is_not_a_contradiction() {
    let mut r = rec("Alpha", 'A');
    let prec = r.prec;
    // A weak library-only peak and an unrelated query-only peak.
    r.peaks[0] = ((PEAKS[0].0 + PEAKS[1].0) / 2.0, PEAKS[2].1 / 20.0);
    let v = ask(
        &[r],
        prec,
        json!({
            "acquisition": "DIA", "ms1_mz": prec,
            "window_lo": prec.floor(), "window_hi": prec.ceil(), "frag_ppm": 10
        }),
    );
    assert_eq!(v["isolation"]["source"], "ms1_peak");
    let s = &v["compounds"][0]["spectra"][0];
    assert_eq!(s["matched"], PEAKS.len() - 1);
    assert_eq!(v["query"]["mz"].as_array().unwrap().len(), PEAKS.len());
    assert_eq!(s["fragment_evidence"]["contradictory_absent"], json!([]));
    assert_eq!(
        s["fragment_evidence"]["supporting_pairs"]
            .as_array()
            .unwrap()
            .len(),
        PEAKS.len() - 1
    );
}
