//! Parity of the `rpc` op `peaks`, `msncomplete` and the `zip`/`unzip` routes with the bodies in `mzlab_core` (APP-ENGINE-WASM-GAP).

use super::*;
use serde_json::json;

/// An invented trace: two Gaussian peaks on a small baseline.
fn trace() -> (Vec<f64>, Vec<f64>) {
    let rt: Vec<f64> = (0..200).map(|i| f64::from(i) * 0.01).collect();
    let g = |t: f64, c: f64, h: f64| h * (-(t - c).powi(2) / (2.0 * 0.03f64.powi(2))).exp();
    let y = rt
        .iter()
        .map(|&t| 50.0 + g(t, 0.6, 4000.0) + g(t, 1.3, 1500.0) + f64::from((t * 977.0) as u32 % 7))
        .collect();
    (rt, y)
}

fn le(b: &[u8]) -> Vec<u64> {
    b.chunks(8)
        .map(|c| u64::from_le_bytes(c.try_into().unwrap()))
        .collect()
}

fn bits(v: &[f64]) -> Vec<u64> {
    v.iter().map(|x| x.to_bits()).collect()
}

fn ask(f: &str, a: Value, out: usize) -> Answer {
    run(&json!({ "fn": f, "a": a, "out": out })).unwrap()
}

#[test]
fn every_out_kernel_answers_the_bits_of_the_core_body() {
    let (rt, y) = trace();
    let mut out = vec![0.0; 640];
    let r = k::detect_peaks(&rt, &y, 0, &mut out);
    let Answer::Bytes(b) = ask("detect_peaks", json!([rt, y, 0]), 640) else {
        panic!()
    };
    assert_eq!(
        le(&b),
        bits(&std::iter::once(f64::from(r)).chain(out).collect::<Vec<_>>())
    );
    assert!(r >= 2, "both invented peaks found");

    let mut out = vec![0.0; 3];
    let r = k::peak_quality(&rt, &y, 45, 75, &mut out);
    let Answer::Bytes(b) = ask("peak_quality", json!([rt, y, 45, 75]), 3) else {
        panic!()
    };
    assert_eq!(le(&b), bits(&[f64::from(r), out[0], out[1], out[2]]));

    // NaN and -0 travel as text and reach the kernel with their bits.
    let params = [3.0, f64::NAN, -0.0, 0.5, 10.0, 7.0, f64::NAN];
    let mut out = vec![0.0; 8 + y.len()];
    let r = k::trace_fondo(&rt, &y, &params, &mut out);
    let wire = json!([rt, y, [3.0, "NaN", "-0", 0.5, 10.0, 7.0, "NaN"]]);
    let Answer::Bytes(b) = ask("trace_fondo", wire, 8 + y.len()) else {
        panic!()
    };
    assert_eq!(
        le(&b),
        bits(&std::iter::once(f64::from(r)).chain(out).collect::<Vec<_>>())
    );

    let mut out = vec![0.0; 256];
    let r = k::label_peaks(&rt, &y, 64, 0.05, 3.0, false, &mut out);
    let Answer::Bytes(b) = ask("label_peaks", json!([rt, y, 64, 0.05, 3.0, false]), 256) else {
        panic!()
    };
    assert_eq!(
        le(&b),
        bits(&std::iter::once(f64::from(r)).chain(out).collect::<Vec<_>>())
    );
}

#[test]
fn text_kernels_answer_the_core_text() {
    let (rt, y) = trace();
    let Answer::Text(s) = ask("peak_area", json!([rt, y, 0.5, 0.7, 1, []]), 0) else {
        panic!()
    };
    assert_eq!(s, t::peak_area(&rt, &y, 0.5, 0.7, 1, &[]));
    assert!(!s.is_empty());
    let names = "s\u{1f}b";
    let Answer::Text(s) = ask(
        "blank_ratio",
        json!([rt, y, [0.5, 0.7, 1], rt, y, [rt.len()], names]),
        0,
    ) else {
        panic!()
    };
    assert_eq!(
        s,
        t::blank_ratio(
            &rt,
            &y,
            &[0.5, 0.7, 1.0],
            &rt,
            &y,
            &[rt.len() as f64],
            names
        )
    );
    assert!(s.contains("\"ratio\":1"), "{s}");
    let ask_ = [f64::NAN, f64::NAN, 0.5, 0.7];
    let Answer::Text(s) = ask(
        "noise_floor",
        json!([rt, y, ["NaN", "NaN", 0.5, 0.7], ["NaN"]]),
        0,
    ) else {
        panic!()
    };
    assert_eq!(s, t::noise_floor(&rt, &y, &ask_, &[f64::NAN]));
    assert!(run(&json!({ "fn": "nope", "a": [] })).is_err());
}

#[test]
fn zip_and_unzip_are_the_core_writer_and_reader() {
    let name = b"a/b.txt";
    let data = b"invented bytes";
    let mut packed = Vec::new();
    packed.extend((name.len() as u16).to_le_bytes());
    packed.extend((data.len() as u32).to_le_bytes());
    packed.extend(name);
    packed.extend(data);
    let z = zip("zip", &packed).unwrap();
    assert_eq!(z, mzlab_core::zip::zip_packed(&packed).unwrap());
    assert_eq!(zip("unzip", &z).unwrap(), packed);
    assert!(zip("unzip", b"not a zip").is_err());
}

#[test]
fn msn_complete_is_the_core_completion() {
    let small = r#"{"schema":"msn-graph/1","nodes":[],"edges":[]}"#;
    for g in [small, "{", ""] {
        let ours = match msn_complete(&json!({ "json": g })) {
            Ok(Answer::Text(t)) => Ok(t),
            Ok(Answer::Bytes(_)) => panic!("text expected"),
            Err(e) => Err(e.to_json()),
        };
        assert_eq!(
            ours,
            mzlab_core::msngraph::completa(g).map_err(|e| e.to_json())
        );
    }
}

#[test]
fn the_atoms_behind_the_peaks_are_those_of_the_site_and_the_command_line() {
    let fx: serde_json::Value =
        serde_json::from_str(include_str!("../../../tests/data/frag_atoms/analog.json")).unwrap();
    let Ok(Answer::Text(t)) = frag_atoms(&json!({ "request": fx["request"].to_string() })) else {
        panic!("text expected")
    };
    assert_eq!(t, fx["answer"].as_str().unwrap());
    assert!(frag_atoms(&json!({ "request": "{" })).is_err());
}
