//! Fixed synthetic challenges for motifs. They cannot establish lipid subclass,
//! chain position or an error rate on independent experimental standards.
use super::{run, Polarity, LITERATURE, PPM, PRECURSOR};
use mzlab_feat::flow_level::{assess, Cand, Evidence};
use mzlab_lib::build::{build_in_memory, BuildOpts};
use mzlab_lib::libmatch_req::match_text;
use mzlab_lib::libset::LibSet;
use mzlab_lib::read::{Library, CACHE_BYTES};
use mzlab_lib::spec::{Meta, Spectrum};
use serde_json::{json, Value};

fn reference(id: &str) -> f64 {
    LITERATURE.iter().find(|r| r.0 == id).unwrap().1
}

// Use the fixed literature panel, independent of the bundled rules and scores.
// The final column is a non-diagnostic fragment for the target motif.
const PANEL: &[(&str, Polarity, &str, &str)] = &[
    ("phosphocholine", Polarity::Pos, "pc_184", "pc_86"),
    ("phosphate", Polarity::Neg, "ph_h2po4", "su_hso4"),
    ("sulfate", Polarity::Neg, "su_hso4", "su_so3"),
    ("taurine", Polarity::Neg, "ta_124", "ta_80"),
    ("hexnac", Polarity::Pos, "hn_204", "hn_168"),
];

#[test]
fn diagnostic_controls_and_class_decoys() {
    for &(class, pol, marker, distractor) in PANEL {
        let other = if pol == Polarity::Pos {
            Polarity::Neg
        } else {
            Polarity::Pos
        };
        let background = reference(distractor);
        let diagnostic = reference(marker);
        let detected = |mode, shift: f64, strength| {
            let mut peaks = [
                (background, 100.0),
                (diagnostic * (1.0 + shift * 1e-6), strength),
            ];
            peaks.sort_by(|a, b| a.0.total_cmp(&b.0));
            run(&peaks, mode, PPM).iter().any(|c| c.0 == class)
        };
        for shift in [-4.0, 0.0, 4.0] {
            assert!(detected(pol, shift, 75.0), "{class} control {shift}");
        }
        assert!(!detected(other, 0.0, 75.0), "{class} polarity");
        assert!(!detected(pol, 0.0, 0.5), "{class} trace");
        for shift in [-6.0, 6.0] {
            assert!(!detected(pol, shift, 75.0), "{class} offset {shift}");
        }
        assert!(
            !run(&[(background, 100.0)], pol, PPM)
                .iter()
                .any(|c| c.0 == class),
            "{class} distractor"
        );
    }
}

fn indistinguishable(pol: Polarity, marker: &str, top: usize) -> Vec<Cand> {
    // Shared background gives enough matched peaks for the default profile.
    let mut mz = [marker, "gl_113", "gl_175", "sf_156", "sf_108", "gs_272"].map(reference);
    mz.sort_by(f64::total_cmp);
    let (mode, adduct) = if pol == Polarity::Pos {
        (1, "[M+H]+")
    } else {
        (-1, "[M-H]-")
    };
    let it = [100.0, 80.0, 90.0, 60.0, 50.0, 70.0];
    let list = ["AAAAAAAAAAAAAA", "BBBBBBBBBBBBBB"].map(|key| Spectrum {
        prec: PRECURSOR,
        pol: mode,
        mz: mz.to_vec(),
        it: it.to_vec(),
        meta: Meta {
            name: format!("Synthetic isomer {key}"),
            inchikey: format!("{key}-UHFFFAOYSA-N"),
            adduct: adduct.into(),
            ..Meta::default()
        },
        ..Spectrum::default()
    });
    let (bytes, _) = build_in_memory(&list, BuildOpts::default()).unwrap();
    let set = LibSet::new(vec![Library::open(bytes, CACHE_BYTES).unwrap()]).unwrap();
    let request =
        json!({"prec": PRECURSOR, "pol": mode, "mz": mz, "it": it, "mask": 1, "top": top});
    let doc: Value =
        serde_json::from_str(&match_text(&set, &request.to_string()).unwrap()).unwrap();
    doc["compounds"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            let hit = &c["spectra"][0];
            Cand {
                name: hit["name"].as_str().unwrap().into(),
                ik: hit["inchikey"].as_str().unwrap().into(),
                ent: hit["entropy"].as_f64(),
                shared: hit["matched"].as_f64(),
                dprec: hit["delta_ppm"].as_f64(),
                ..Cand::default()
            }
        })
        .collect()
}

#[test]
fn tied_isomers_prevent_level_two_in_either_candidate_order() {
    for &(class, pol, marker, _) in PANEL {
        // A single requested result must still expose equally ranked alternatives.
        for top in [1, 2] {
            let mut cands = indistinguishable(pol, marker, top);
            assert_eq!(cands.len(), 2, "{class}, top={top}");
            assert_ne!(cands[0].ik, cands[1].ik, "{class}, top={top}");
            assert_eq!(cands[0].ent, cands[1].ent, "{class}, top={top}");
            let evaluate = |cands| {
                assess(
                    &Evidence {
                        cands,
                        n_scans: 1.0,
                        ..Evidence::default()
                    },
                    "mzlab",
                )
                .unwrap()
            };
            for _ in 0..2 {
                assert_eq!(
                    evaluate(vec![cands[0].clone()]).level,
                    "2a",
                    "{class}, top={top}"
                );
                let tied = evaluate(cands.clone());
                assert_eq!(tied.level, "3a", "{class}, top={top}");
                let failed: Vec<_> = tied
                    .gates
                    .iter()
                    .filter(|g| !g.ok)
                    .map(|g| (g.id.as_str(), g.value))
                    .collect();
                assert_eq!(failed, [("distinct", Some(0.0))], "{class}, top={top}");
                cands.reverse();
            }
        }
    }
}
