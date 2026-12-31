//! When a spectrum holds the chains of a candidate (#10135): invented peaks placed at the ions of each rule, and head-group-only controls.

use super::*;

/// A spectrum with a head-group base peak and `peaks` at 20 %.
fn holds(name: &str, pol: i8, prec: f64, adduct: &str, peaks: &[f64]) -> bool {
    let mut mz = vec![184.0733];
    mz.extend_from_slice(peaks);
    let mut it = vec![100.0];
    it.extend(peaks.iter().map(|_| 20.0));
    let ions = Ions {
        mz: &mz,
        it: &it,
        prec,
        pol,
        adduct,
        frag: FragTol::ppm(10.0),
    };
    proven(name, &ions)
}

const PALMITIC: f64 = 256.240_23;
const OLEIC: f64 = 282.255_88;

#[test]
fn one_carboxylate_fixes_both_chains_of_a_phospholipid() {
    for name in ["PC 16:0_18:1", "PC(16:0/18:1(9Z))", "PE O-16:0_18:1"] {
        assert!(holds(name, -1, 744.55, "[M-H]-", &[281.2486]), "{name}");
        assert!(!holds(name, -1, 744.55, "[M-H]-", &[]), "{name}");
    }
}

#[test]
fn a_positive_phospholipid_needs_a_chain_loss() {
    let prec = 760.5851;
    assert!(!holds("PC 16:0_18:1", 1, prec, "[M+H]+", &[]));
    for peak in [prec - PALMITIC, prec - OLEIC + 18.010_565] {
        assert!(holds("PC 16:0_18:1", 1, prec, "[M+H]+", &[peak]), "{peak}");
    }
}

#[test]
fn a_triacylglycerol_needs_all_but_one_of_its_chains() {
    let prec = 874.786;
    let loss = |acid: f64| prec - 17.026_549 - acid;
    let name = "TG 16:0_18:1_18:2";
    let oleic = loss(OLEIC);
    assert!(!holds(name, 1, prec, "[M+NH4]+", &[oleic]));
    assert!(holds(name, 1, prec, "[M+NH4]+", &[oleic, loss(PALMITIC)]));
}

#[test]
fn a_sphingoid_base_must_be_the_strongest() {
    let d181 = [282.279, 264.2686];
    assert!(holds("Cer d18:1/16:0", 1, 538.52, "[M+H]+", &d181));
    assert!(holds("SM d18:1_16:0", 1, 703.57, "[M+H]+", &[264.2686]));
    for name in ["Cer 18:1;2O/16:0", "Cer 18:1;O2/16:0"] {
        assert!(holds(name, 1, 538.52, "[M+H]+", &d181), "{name}");
    }
    assert!(!holds("Cer d18:0/16:0", 1, 540.53, "[M+H]+", &[]));
    for no in ["Cer t18:0/16:0", "Cer 34:1;O2", "CL 72:8", "Caffeine"] {
        assert!(!holds(no, 1, 538.52, "[M+H]+", &d181), "{no}");
    }
    assert!(!holds("Cer d18:1/16:0", -1, 536.5, "[M-H]-", &d181));
}
