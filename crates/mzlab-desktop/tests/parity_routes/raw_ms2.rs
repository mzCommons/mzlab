//! `raw ms2` on a file with an MS1 scan and two product-ion scans per cycle (two precursors), in the app and in the `.wasm`: the list, a spectrum, a product
//! XIC with its correlation to the precursor, a window and CE filter, and a precursor that matches no group must give the same bytes (or error key) in both.
//! The shared example has no MS2 scan, so this is the fixture that makes the `/api/rawms2` steps mean something.
use crate::{compare, from_wasm, run_wasm, Got};
use mzlab_desktop::State;
use serde_json::{json, Value};

const MS2: &str = "ms2.mzML";

/// 100 cycles, 1.2 s apart: an MS1 scan with the precursor 250.3 peaking at 3.0 min, its product 232.3 (loss of water) following it, and a steady
/// product 302.1 of the precursor 320.1.
fn ms2_mzml() -> Vec<u8> {
    use mzlab_core::mzml::Spectrum;
    use mzlab_core::mzmlwrite::{Header, MzmlWriter};
    let h = Header {
        run: "ms2".into(),
        sources: vec![MS2.into()],
        software: ("mzLab".into(), "0".into()),
        ..Default::default()
    };
    let mut w = MzmlWriter::new(Vec::new(), &h).unwrap();
    w.open_spectra(300).unwrap();
    let mut k = 0;
    for t in 0..100usize {
        let rt = 2.0 + t as f64 * 0.02;
        let d = (rt - 3.0) / 0.1;
        // whole ion counts (libm: the same bits on every platform)
        let ions = libm::round(30.0 * libm::exp(-0.5 * d * d)) as f32 * 200.0;
        for (level, prec, mz, intensity) in [
            (1u8, None, vec![150.0, 250.3], vec![200.0, 2.0 * ions]),
            (2, Some(250.3), vec![206.3, 232.3], vec![0.5 * ions, ions]),
            (2, Some(320.1), vec![302.1], vec![400.0]),
        ] {
            let s = Spectrum {
                index: k,
                id: format!("scan={}", k + 1),
                level,
                rt: rt + 0.005 * f64::from(level),
                polarity: 1,
                precursor: prec,
                mz,
                intensity,
                ..Default::default()
            };
            w.spectrum(&s).unwrap();
            k += 1;
        }
    }
    w.close_spectra().unwrap();
    w.finish().unwrap()
}

#[test]
fn raw_ms2_gives_the_same_list_spectrum_and_xic_in_the_app_and_in_the_wasm() {
    let Ok(pkg) = std::env::var("MZLAB_WASM_PKG") else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join(MS2);
    std::fs::write(&file, ms2_mzml()).unwrap();
    let st = State::new();
    st.set_data_folder(dir.path().join("app"));
    st.set_index_folder(dir.path().join("idx")).unwrap();
    let (fid, _) = st.pick(file.clone()).unwrap();
    st.rpc("lr_put", &json!({"name": MS2, "fid": fid}), &[])
        .unwrap();
    st.rpc("lr_index", &json!({"name": MS2}), &[]).unwrap();
    let route = |q: &str| json!({"op": "route", "slot": 0, "path": "/api/rawms2", "query": q});
    let route_checks =
        |q: &str| json!({"op": "route", "slot": 0, "path": "/api/rawchecks", "query": q});
    let plan: Vec<Value> = vec![
        json!({"op": "idxopen", "slot": 0, "name": MS2, "pol": 0}),
        route("?op=list"),
        route("?op=list&tol=0.05&rt=2.5,3.5"),
        route("?op=spectrum&precursor=250.3&rt=2.8,3.2"),
        route("?op=spectrum&precursor=320.1&bin=0.1&top=0&ce=10"),
        route("?op=xic&precursor=250.3&product=232.3,302.1&rt=2.8,3.2&min_sn=2"),
        route("?op=xic&precursor=250.3&product=232.3&rt=2.8,3.2&points=1&ion=250.3"),
        route("?op=spectrum&precursor=400"),
        route("?op=where&mz=250.3"),
        route("?op=where&mz=320.1&tol=0.05"),
        route("?op=where&mz=900&ppm=5"),
        route("?op=find&frag=232.3&rt=2.8,3.2"),
        route("?op=find&frag=232.3&loss=18&min_rel=1&limit=0"),
        route("?op=find&q=frag%20232.3%20loss%2018&limit=3"),
        route("?op=find&frag=91.0542"),
        route("?op=parent&parent=250.3&ions=232.3,302.1,91.0542"),
        route_checks("?precursor=250.3&rt=2.8,3.2"),
        route_checks("?precursor=250.3&ppm=5&formula=C10H15N2O,C10H15Cl2N2O"),
        route_checks("?precursor=250.3&rt=2.8,3.2&at=3.01"),
    ];
    let idx = dir.path().join("idx").join(format!("{MS2}.mzidx"));
    let wasm = run_wasm(&pkg, dir.path(), &idx, &file, &plan);
    compare(
        &st,
        fid,
        &plan,
        &wasm,
        &[1, 2, 3, 4, 5, 6, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17],
    );
    let text = |k: usize| match from_wasm(&wasm[k]) {
        Got::Text(t) => t,
        other => panic!("step {k}: {other:?}"),
    };
    // the check that the equality is not between two empty answers
    assert!(text(1).contains("\"n_precursors\":2"), "{}", text(1));
    assert!(text(3).contains("\"loss_name\":\"H2O\""), "{}", text(3));
    assert!(text(5).contains("\"verdict\":\"peak\""), "{}", text(5));
    assert!(text(8).contains("\"op\":\"where\""), "{}", text(8));
    assert!(text(9).contains("\"ms2_count\":100"), "{}", text(9));
    // `checks`: purity is given at unit resolution, the isotope fit only with a ppm tolerance
    assert!(
        text(15).contains("\"isotope_status\":\"no_formula\"")
            || text(15).contains("\"low_resolution\""),
        "{}",
        text(15)
    );
    assert!(
        text(16).contains("\"isotope_status\":\"ok\""),
        "{}",
        text(16)
    );
    assert!(text(17).contains("\"isolated\":"), "{}", text(17));
    // `find`: the planted product is found (not an empty equality), a loss of water is the same peak, and an ion no scan holds lists nothing
    assert!(text(11).contains("\"kind\":\"frag\""), "{}", text(11));
    assert!(text(12).contains("\"kind\":\"loss\""), "{}", text(12));
    assert!(text(13).contains("\"n_shown\":3"), "{}", text(13));
    assert!(text(14).contains("\"n_matches\":0"), "{}", text(14));
}

/// `spectrum get --sum --id CHANNEL` (`/api/specsum?channel=`): the engine resolves the channel to scan ranges (`/api/channel_scans`) and the lazy `raw`
/// sums them, in the app and in the `.wasm`; a product-ion channel of each precursor, the survey channel, `tic`, an unknown channel.
#[test]
fn a_channel_sum_gives_the_same_bytes_in_the_app_and_in_the_wasm() {
    let Ok(pkg) = std::env::var("MZLAB_WASM_PKG") else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join(MS2);
    std::fs::write(&file, ms2_mzml()).unwrap();
    let st = State::new();
    st.set_data_folder(dir.path().join("app"));
    st.set_index_folder(dir.path().join("idx")).unwrap();
    let (fid, _) = st.pick(file.clone()).unwrap();
    st.rpc("lr_put", &json!({"name": MS2, "fid": fid}), &[])
        .unwrap();
    st.rpc("lr_index", &json!({"name": MS2}), &[]).unwrap();
    let route = |p: &str, q: &str| json!({"op": "route", "slot": 0, "path": p, "query": q});
    let plan: Vec<Value> = vec![
        json!({"op": "idxopen", "slot": 0, "name": MS2, "pol": 0}),
        route("/api/channels", ""),
        route(
            "/api/specsum",
            "?rt0=2.5&rt1=3.5&level=2&channel=ms:ms2%20250%20@cid",
        ),
        route(
            "/api/specsum",
            "?rt0=2.5&rt1=3.5&level=2&channel=ms:ms2%20320%20@cid&fill_ms=20",
        ),
        route("/api/specsum", "?rt0=2.5&rt1=3.5&channel=ms:ms1"),
        route("/api/specsum", "?rt0=2.5&rt1=3.5&level=1&channel=tic"),
        route("/api/specsum", "?rt0=2.5&rt1=3.5&level=2&channel=ms:nope"),
        route(
            "/api/channel_scans",
            "?channel=ms:ms2%20250%20@cid&rt0=2.5&rt1=3.5",
        ),
    ];
    let idx = dir.path().join("idx").join(format!("{MS2}.mzidx"));
    let wasm = run_wasm(&pkg, dir.path(), &idx, &file, &plan);
    compare(&st, fid, &plan, &wasm, &[1, 2, 3, 4, 5, 7]);
    let n = |k: usize| match from_wasm(&wasm[k]) {
        Got::Text(t) => serde_json::from_str::<Value>(&t).unwrap()["n_scans"]
            .as_u64()
            .unwrap(),
        other => panic!("step {k}: {other:?}"),
    };
    // each precursor's channel holds its half of the product-ion scans of the window, the survey channel the MS1 scans
    assert_eq!((n(2), n(3), n(4), n(5)), (50, 50, 50, 50));
    assert!(matches!(from_wasm(&wasm[6]), Got::Err(k) if k == "err.channel.unknown"));
}
