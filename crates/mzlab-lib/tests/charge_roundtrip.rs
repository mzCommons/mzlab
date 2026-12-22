//! Synthetic MGF and MSP round trips through the installed library format.
#![cfg(feature = "flow")]
use mzlab_lib::build::{build_in_memory, BuildOpts};
use mzlab_lib::find::{find_request, Catalog};
use mzlab_lib::parse::{parse_all, Format};
use mzlab_lib::read::{Library, CACHE_BYTES};
use mzlab_lib::specexport::export_text;
use serde_json::{json, Value};

fn export(kind: &str, z: i32, ion: &str) -> Value {
    let s = json!({"mz":[70,80],"it":[4,3],"prec":200,"rt":2,"polarity":z.signum(),"charge":z.abs(),"file":"sample","sid":1});
    let p = json!({"adduct":ion});
    serde_json::from_str(&export_text(kind, &p.to_string(), &s.to_string()).unwrap()).unwrap()
}

#[test]
fn signed_charge_survives_mgf_and_library_storage() {
    for (z, ion) in [
        (1, "[M+Na]+"),
        (2, "[M+2H]2+"),
        (-1, "[M-H]-"),
        (-3, "[M-3H]3-"),
    ] {
        for a in ["", ion] {
            let first = export("mgf", z, a);
            let (spectra, stats) =
                parse_all(Format::Mgf, first["text"].as_str().unwrap().as_bytes());
            assert_eq!(stats.read, 1);
            let bytes = build_in_memory(&spectra, BuildOpts::default()).unwrap().0;
            let lib = Library::open(bytes, CACHE_BYTES).unwrap();
            let cat = Catalog::from_lib("synthetic", &lib).unwrap();
            let d: Value = serde_json::from_str(
                &find_request(r#"{"value":"200","by":"mz"}"#, &[cat]).unwrap(),
            )
            .unwrap();
            let hit = &d["hits"][0];
            assert_eq!(hit["charge"], z);
            assert_eq!(hit["adduct"], a);
            assert_eq!(hit["polarity"], z.signum());
            let again = export(
                "mgf",
                hit["charge"].as_i64().unwrap() as i32,
                hit["adduct"].as_str().unwrap(),
            );
            assert_eq!(again["text"], first["text"]);
        }
    }
}

#[test]
fn explicit_conflict_is_visible_and_the_adduct_stays() {
    for kind in ["mgf", "msp"] {
        let d = export(kind, 2, "[M+Na]+");
        assert!(d["text"].as_str().unwrap().contains("[M+Na]+"));
        assert_eq!(d["warnings"][0]["key"], "warn.export.chargeMismatch");
        assert_eq!(export(kind, 2, "[M+2H]2+")["warnings"], json!([]));
    }
}

#[test]
fn orphan_end_counts_one_record_but_global_settings_are_allowed() {
    let good = "BEGIN IONS\nPEPMASS=200\n70 4\nEND IONS\n";
    for (prefix, n) in [
        ("COM=run\n", 0),
        ("!EGIN IONS\nPEPMASS=201\n70 5\nEND IONS\n", 1),
    ] {
        let (v, s) = parse_all(Format::Mgf, format!("{prefix}{good}").as_bytes());
        assert_eq!((v.len(), s.dropped, s.broken), (1, n, n));
    }
}

#[test]
fn msp_charge_comes_from_the_ion_and_mgf_does_not_guess_a_list() {
    for z in [1, 2, -1, -3] {
        let first = export("msp", z, "");
        let (spectra, _) = parse_all(Format::Msp, first["text"].as_str().unwrap().as_bytes());
        let meta = &spectra[0].meta;
        assert_eq!(i32::from(meta.charge), z);
        let again = export("msp", i32::from(meta.charge), &meta.adduct);
        assert!(again["text"]
            .as_str()
            .unwrap()
            .contains(&format!("PRECURSORTYPE: {}", meta.adduct)));
    }
    let (spectra, _) = parse_all(
        Format::Mgf,
        b"BEGIN IONS\nPEPMASS=200\nCHARGE=2+ and 3+\n70 4\nEND IONS\n",
    );
    assert_eq!(spectra[0].meta.charge, 0);
}

#[test]
fn distinct_charges_are_not_collapsed_during_package_builds() {
    let source = "BEGIN IONS\nTITLE=A\nPEPMASS=200\nCHARGE=2+\n70 4\nEND IONS\n";
    let (spectra, _) = parse_all(
        Format::Mgf,
        format!("{source}{source}{}", source.replace("2+", "1+")).as_bytes(),
    );
    for near_dup in [false, true] {
        let opts = BuildOpts {
            dedup: true,
            near_dup,
            ..BuildOpts::default()
        };
        let (_, stats) = build_in_memory(&spectra, opts).unwrap();
        assert_eq!(stats.n_spectra, 2);
    }
}
