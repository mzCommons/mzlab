//! The isotope pattern of `formula.ms1` is compared at the resolving power the scan declares: at 15,000 the 34S and 13C2 peaks of an M+2 are one, at 240,000 two.

use super::*;
use mzlab_core::composition::format_formula;
use mzlab_core::isoscore::{fine_pattern, merge_res};
use mzlab_core::mzmlwrite::{Header, MzmlWriter};

/// The ion of an invented C12H14N2O4S2, protonated.
const ION: [(&str, i64); 5] = [("C", 12), ("H", 15), ("N", 2), ("O", 4), ("S", 2)];

/// One MS1 scan of the ion as an instrument of resolving power `r` shows it, which the scan declares when `said`.
fn mzml(r: f64, said: bool) -> (f64, Vec<u8>) {
    let ion: Vec<(String, i64)> = ION.iter().map(|(e, n)| (e.to_string(), *n)).collect();
    let peaks = merge_res(fine_pattern(&ion, 1, 0.001).unwrap(), r);
    let peaks: Vec<_> = peaks.iter().filter(|p| p.rel > 0.3).collect();
    let mut w = MzmlWriter::new(Vec::new(), &Header::default()).unwrap();
    w.open_spectra(1).unwrap();
    w.spectrum(&Spectrum {
        index: 0,
        id: "scan=1".into(),
        level: 1,
        rt: 1.0,
        polarity: 1,
        profile: false,
        filter: String::new(),
        precursor: None,
        mz: peaks.iter().map(|p| p.mz).collect(),
        intensity: peaks.iter().map(|p| (p.rel * 1e5) as f32).collect(),
        wide: None,
    })
    .unwrap();
    w.close_spectra().unwrap();
    let mut text = String::from_utf8(w.finish().unwrap()).unwrap();
    if said {
        let tag = format!(
            "<cvParam cvRef=\"MS\" accession=\"MS:1000800\" name=\"mass resolving power\" value=\"{r}\"/></scan>"
        );
        assert!(text.contains("</scan>"), "{text}");
        text = text.replace("</scan>", &tag);
    }
    (peaks[0].mz, text.into_bytes())
}

fn row(r: f64, said: bool) -> Value {
    let (mz, file) = mzml(r, said);
    let table = format!("id,mz,rt,a\n1,{mz},1.0,1000\n");
    let params = crate::flow_ms2::json_params(
        r#"{"ion":"[M+H]+","z":1,"tol_ppm":5,"rdb_min":-0.5,"max_results":50,"max_charge":1,"elements":"C:0-30,H:0-60,N:0-6,O:0-10,S:0-3"}"#,
    )
    .unwrap();
    let text = ms1_text(&params, table.as_bytes(), &[("a.mzML", &file)], usize::MAX).unwrap();
    let v = mzlab_core::json::parse(text.as_bytes()).unwrap();
    v.get("features").unwrap().arr()[0].clone()
}

fn iso_of_true(row: &Value) -> f64 {
    let ion: Vec<(String, i64)> = ION.iter().map(|(e, n)| (e.to_string(), *n)).collect();
    let want = format_formula(&ion);
    let c = row.get("result").unwrap().get("candidates").unwrap().arr();
    let c = c
        .iter()
        .find(|c| c.get("formula").and_then(Value::str) == Some(want.as_str()))
        .unwrap_or_else(|| panic!("{want} is not among the candidates"));
    c.get("terms")
        .and_then(|t| t.get("isotopes"))
        .and_then(Value::f64)
        .unwrap()
}

#[test]
fn the_pattern_is_compared_at_the_resolving_power_the_scan_declares() {
    for r in [15_000.0, 240_000.0] {
        let (said, silent) = (row(r, true), row(r, false));
        assert_eq!(said.get("r200").and_then(Value::f64), Some(r));
        assert!(silent.get("r200").is_none());
        let (a, b) = (iso_of_true(&said), iso_of_true(&silent));
        assert!(a > 0.9 && a > b + 0.05, "R {r}: {a} declared, {b} not");
    }
}
