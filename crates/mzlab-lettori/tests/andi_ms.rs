//! The family `andi` reads ANDI-MS (ASTM E2077) and ANDI-Chromatography (ASTM E1947) files, built here with an encoder in every form of the format (docs/agenti/readers-andi.md).
#![cfg(feature = "andi")]

mod common;

use common::andi::*;
use mzlab_core::mzml::ChromKind;
use mzlab_core::readers_mzml;

fn check(c: &Run) {
    let mut l = open_andi(andi_ms(c));
    assert_eq!(l.format().id(), "andi-ms");
    assert_eq!(l.samples()[0].scansioni, SCANS);
    let index = l.index(0).unwrap().to_vec();
    for (k, entry) in index.iter().enumerate() {
        let s = l.scan(0, k).unwrap();
        let p = points(k);
        assert_eq!(s.mz.len(), p.len(), "scan {k}");
        for (i, (mz, it)) in p.iter().enumerate() {
            // short m/z with a scale factor keeps the precision of the factor, the others are exact (floats within f32)
            let tol = if c.kind_mz == 3 {
                0.5 * c.mz_scale.unwrap_or(1.0)
            } else {
                1e-3
            };
            assert!(
                (s.mz[i] - mz).abs() <= tol,
                "scan {k} point {i}: {} {mz}",
                s.mz[i]
            );
            assert!((s.intensity_f64(i) - it).abs() < 1e-3, "scan {k} point {i}");
        }
        assert!((s.rt - (60.0 + 1.5 * k as f64) / 60.0).abs() < 1e-9);
        assert_eq!(s.level, 1);
        assert_eq!(s.polarity, 1);
        assert_eq!(s.profile, c.profile);
        assert!((entry.tic - p.iter().map(|x| x.1).sum::<f64>()).abs() < 1e-9);
        assert_eq!(l.extra_mzml(&s).sim, c.sim);
        assert_eq!(l.extra_mzml(&s).window, Some((40.0, 400.0)));
    }
}

#[test]
fn cdf1_and_cdf2_with_every_data_type() {
    for v2 in [false, true] {
        for (kind_mz, kind_it) in [(5, 5), (6, 4), (5, 3), (4, 6)] {
            check(&Run {
                v2,
                kind_mz,
                kind_it,
                ..FLAT_RUN
            });
        }
    }
}

#[test]
fn short_mz_with_scale_factor_sim_and_profile() {
    check(&Run {
        kind_mz: 3,
        mz_scale: Some(0.25),
        ..FLAT_RUN
    });
    check(&Run {
        sim: true,
        profile: true,
        v2: true,
        ..FLAT_RUN
    });
}

#[test]
fn negative_polarity_is_read() {
    let mut l = open_andi(andi_ms(&Run {
        polarity: "Negative Polarity",
        ..FLAT_RUN
    }));
    assert_eq!(l.scan(0, 0).unwrap().polarity, -1);
}

#[test]
fn tic_and_bpc_come_from_the_scans() {
    let mut l = open_andi(andi_ms(&FLAT_RUN));
    let ids: Vec<String> = l
        .chromatograms(0)
        .unwrap()
        .into_iter()
        .map(|c| c.id)
        .collect();
    assert_eq!(ids, ["TIC", "BPC"]);
    let tic = l.chromatogram(0, "TIC").unwrap();
    let bpc = l.chromatogram(0, "BPC").unwrap();
    assert_eq!((tic.kind, bpc.kind), (ChromKind::Tic, ChromKind::Bpc));
    for k in 0..SCANS {
        let p = points(k);
        assert!((tic.intensity[k] - p.iter().map(|x| x.1).sum::<f64>()).abs() < 1e-9);
        assert!((bpc.intensity[k] - p.iter().map(|x| x.1).fold(0.0, f64::max)).abs() < 1e-9);
        assert!((tic.time[k] - (60.0 + 1.5 * k as f64) / 60.0).abs() < 1e-9);
    }
}

#[test]
fn the_header_carries_the_scan_variables() {
    let mut l = open_andi(andi_ms(&FLAT_RUN));
    let c = l.scan_header(0, 2).unwrap();
    let v = |n: &str| c.iter().find(|x| x.name == n).map(|x| x.valore.clone());
    assert_eq!(v("scan_acquisition_time").as_deref(), Some("63"));
    assert_eq!(v("mass_range_max").as_deref(), Some("400"));
    assert_eq!(
        v("point_count").as_deref(),
        Some(points(2).len().to_string().as_str())
    );
    assert!(l.scan_header(0, SCANS).is_err());
}

#[test]
fn the_method_carries_instrument_operator_and_every_attribute() {
    let mut l = open_andi(andi_ms(&FLAT_RUN));
    let m = l.method(0).unwrap();
    for t in [
        "\"format\":\"andi-ms\"",
        "\"file_created\":\"2019-03-12T14:11:02+01:00\"",
        "\"acquired\":\"2019-03-12T14:11:02+01:00\"",
        "\"manufacturer\":\"Testmaker\"",
        "\"model\":\"Model 7\"",
        "\"user\":\"Some Operator\"",
        "\"type\":\"Electron Impact\"",
        "\"key\":\"test_scan_function\"",
    ] {
        assert!(m.contains(t), "{t} in {m}");
    }
    // the operator and the serial number are marked as identifying
    let da = m.find("\"key\":\"operator_name\"").unwrap();
    assert!(m[da..]
        .split('}')
        .next()
        .unwrap()
        .contains("\"identity\":true"));
    let da = m.find("\"key\":\"instrument_serial_no\"").unwrap();
    assert!(m[da..]
        .split('}')
        .next()
        .unwrap()
        .contains("\"identity\":true"));
}

#[test]
fn writes_as_mzml_and_reads_back() {
    let mut l = open_andi(andi_ms(&FLAT_RUN));
    let out = readers_mzml::write(&mut *l, 0, Vec::new(), &mut |_, _| {}).unwrap();
    let text = String::from_utf8(out).unwrap();
    assert!(text.contains("<spectrum "));
    assert!(text.contains("Model 7"));
}

/// A packed scalar (the sampling interval of ANDI-Chromatography) is scaled like any variable.
#[test]
fn packed_sampling_scalars_give_the_same_times() {
    let times = |b: Vec<u8>| open_andi(b).chromatogram(0, "FID1A").unwrap().time;
    assert_eq!(
        times(andi_chromatogram_packed(8)),
        times(andi_chromatogram(8))
    );
}

#[test]
fn an_andi_chromatogram_is_a_sample_with_an_analog_trace() {
    let mut l = open_andi(andi_chromatogram(40));
    assert_eq!(l.samples()[0].scansioni, 0);
    assert!(l.index(0).unwrap().is_empty());
    let entries = l.chromatograms(0).unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(
        (
            entries[0].id.as_str(),
            entries[0].tipo,
            entries[0].unita.as_str()
        ),
        ("FID1A", ChromKind::Analog, "Volts")
    );
    let c = l.chromatogram(0, "FID1A").unwrap();
    assert_eq!(c.time.len(), 40);
    assert!((c.time[2] - (30.0 + 1.0) / 60.0).abs() < 1e-12);
    assert!((c.intensity[3] - (1000.0 + 21.0)).abs() < 1e-9);
    assert!(l.chromatogram(0, "altro").is_err());
    let out = readers_mzml::write(&mut *l, 0, Vec::new(), &mut |_, _| {}).unwrap();
    let out = String::from_utf8(out).unwrap();
    assert!(out.contains("FID1A"));
    // the names a chromatography file has for the time and the sample
    assert!(out.contains("startTimeStamp=\"2021-03-04T05:06:07+01:00\""));
    let m = l.method(0).unwrap();
    assert!(
        m.contains(r#""acquired":"2021-03-04T05:06:07+01:00""#),
        "{m}"
    );
    assert!(m.contains(r#""sample":{"name":"blank"}"#), "{m}");
}

#[test]
fn recognises_ms_with_certainty_and_chromatography_with_less() {
    use mzlab_core::readers::Fiducia;
    let mut a = common::file_set("a.cdf", andi_ms(&FLAT_RUN));
    let mut b = common::file_set("b.cdf", andi_chromatogram(5));
    let mut c = common::file_set("c.cdf", b"CDF\x01\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0".to_vec());
    assert_eq!(
        (mzlab_lettori::andi::ms::ENTRY.riconosci)(&mut a),
        Fiducia::Si
    );
    assert_eq!(
        (mzlab_lettori::andi::ms::ENTRY.riconosci)(&mut b),
        Fiducia::Forse
    );
    assert_eq!(
        (mzlab_lettori::andi::ms::ENTRY.riconosci)(&mut c),
        Fiducia::No
    );
}

#[test]
fn the_header_applies_scale_factor_and_add_offset() {
    let mut l = open_andi(andi_ms(&Run {
        time_scale: Some((0.5, 10.0)),
        ..FLAT_RUN
    }));
    for k in 0..SCANS {
        let fields = l.scan_header(0, k).unwrap();
        let t = fields
            .iter()
            .find(|c| c.name == "scan_acquisition_time")
            .unwrap();
        let expected = 60.0 + 1.5 * k as f64;
        assert_eq!(t.valore.parse::<f64>().unwrap(), expected, "scan {k}");
    }
}

#[test]
fn the_index_and_the_time_axis_apply_scale_factor_and_add_offset() {
    let mut l = open_andi(andi_ms(&Run {
        time_scale: Some((0.5, 10.0)),
        ..FLAT_RUN
    }));
    let rt = |k: usize| (60.0 + 1.5 * k as f64) / 60.0;
    for (k, entry) in l.index(0).unwrap().to_vec().iter().enumerate() {
        assert!(
            (entry.rt - rt(k)).abs() < 1e-9,
            "index scan {k}: {}",
            entry.rt
        );
        assert!((l.scan(0, k).unwrap().rt - rt(k)).abs() < 1e-9);
    }
    for id in ["TIC", "BPC"] {
        let c = l.chromatogram(0, id).unwrap();
        for (k, t) in c.time.iter().enumerate() {
            assert!((t - rt(k)).abs() < 1e-9, "{id} point {k}: {t}");
        }
    }
}

#[test]
fn point_time_and_analog_retention_apply_scale_factor_and_add_offset() {
    let scale = |v: &mut Vb| {
        v.att.push(("scale_factor".into(), At::N(6, vec![0.5])));
        v.att.push(("add_offset".into(), At::N(6, vec![10.0])));
    };
    // ANDI-MS without scan_acquisition_time: the time of a scan is `time_values` at its first point
    let n = 6;
    let dims = [("point_number", 0u32), ("scan_number", n as u32)];
    let mut tv = var(
        "time_values",
        &[0],
        6,
        (0..n)
            .map(|k| (60.0 + 1.5 * k as f64 - 10.0) / 0.5)
            .collect(),
    );
    scale(&mut tv);
    let vars = vec![
        var("scan_index", &[1], 4, (0..n).map(|k| k as f64).collect()),
        var("point_count", &[1], 4, vec![1.0; n]),
        var("mass_values", &[0], 6, vec![100.0; n]),
        var("intensity_values", &[0], 6, vec![5.0; n]),
        tv,
    ];
    let mut l = open_andi(cdf(false, &dims, &globals_ms(&FLAT_RUN), &vars, n as u32));
    for (k, v) in l.index(0).unwrap().iter().enumerate() {
        assert!(
            (v.rt - (60.0 + 1.5 * k as f64) / 60.0).abs() < 1e-9,
            "time_values scan {k}: {}",
            v.rt
        );
    }
    // ANDI-Chromatography with a scaled raw_data_retention
    let m = 5;
    let dims = [("point_number", 0u32), ("_32_byte_string", 32)];
    let mut r = var(
        "raw_data_retention",
        &[0],
        6,
        (0..m).map(|i| (30.0 + i as f64 - 10.0) / 0.5).collect(),
    );
    scale(&mut r);
    let vars = vec![var("ordinate_values", &[0], 6, vec![1.0; m]), r];
    let g = vec![("detector_name".to_string(), t("FID1A"))];
    let mut l = open_andi(cdf(false, &dims, &g, &vars, m as u32));
    let c = l.chromatogram(0, "FID1A").unwrap();
    for (i, x) in c.time.iter().enumerate() {
        assert!(
            (x - (30.0 + i as f64) / 60.0).abs() < 1e-9,
            "retention point {i}: {x}"
        );
    }
}

#[test]
fn the_retention_unit_of_a_chromatogram_is_read() {
    let last = |unit: Option<&str>| {
        let mut l = open_andi(andi_chromatogram_in(101, unit));
        *l.chromatogram(0, "FID1A").unwrap().time.last().unwrap()
    };
    // delay 30, interval 0.5, 101 points: the last at 80 of the unit
    for unit in ["Minutes", "minutes", "MIN", "time in minutes"] {
        assert!((last(Some(unit)) - 80.0).abs() < 1e-9, "{unit}");
    }
    for unit in [
        None,
        Some("Seconds"),
        Some("time in seconds"),
        Some("Time-Sec"),
    ] {
        assert!((last(unit) - 80.0 / 60.0).abs() < 1e-9, "{unit:?}");
    }
}

#[test]
fn an_electron_ionisation_run_says_ei_in_its_filter() {
    let filter = |sim: bool, edit: &[(&str, &str)]| {
        let c = Run { sim, ..FLAT_RUN };
        let mut g = globals_ms(&c);
        for (name, text) in edit {
            g.retain(|a| a.0 != *name);
            g.push((name.to_string(), t(text)));
        }
        let mut l = open_andi(andi_ms_globals(&c, &g));
        l.index(0).unwrap()[0].filtro.clone()
    };
    assert_eq!(filter(false, &[]), "EI Scan");
    assert_eq!(filter(true, &[]), "EI SIM");
    let esi = ("test_ionization_mode", "Electrospray Ionization");
    assert_eq!(filter(false, &[esi]), "");
    assert_eq!(filter(true, &[esi]), "SIM");
    // the default of the template left in the export of an LC run
    let lc = (
        "test_separation_type",
        "Reversed Phase Liquid Chromatography",
    );
    assert_eq!(filter(false, &[lc]), "");
    let gc = ("test_separation_type", "Gas-Liquid Chromatography");
    assert_eq!(filter(false, &[gc]), "EI Scan");
}

/// Exporters fill the instrument variables in their own way: the model in the name, a kind of machine in the name, or bytes nobody wrote.
#[test]
fn the_model_is_the_one_the_exporter_wrote() {
    let model = |edits: &[(&str, &[u8])]| {
        let b = andi_ms_edited(&FLAT_RUN, SCANS, points, true, |vars| {
            for (name, text) in edits {
                let v = vars.iter_mut().find(|v| v.name == *name).unwrap();
                v.text = text.to_vec();
                v.text.resize(32, 0);
            }
        });
        let h = open_andi(b).mzml_header(0).unwrap().unwrap();
        h.instrument.map(|i| i.1)
    };
    let (name, model_7) = ("instrument_name", "instrument_model");
    assert_eq!(model(&[]).as_deref(), Some("Model 7"));
    let tof = [(name, &b"testTOF\0left over"[..]), (model_7, b"")];
    assert_eq!(model(&tof).as_deref(), Some("testTOF"));
    for none in [&b"Gas Chromatograph"[..], b"LCQ"] {
        assert_eq!(model(&[(name, none), (model_7, b"")]), None);
    }
    let junk = &b"\xe8\x9b\xe5\x04\xd8\x9c\xe5\x04\x94\xf8\x18"[..];
    assert_eq!(model(&[(name, junk), (model_7, junk)]), None);
    assert_eq!(
        model(&[(model_7, b"\xc5ngstr\xf6m")]).as_deref(),
        Some("Ångström")
    );
}

/// Netcdf's default fill of a float: what a variable that was declared and never written holds.
const FILL: f64 = 9.969_21e36_f32 as f64;

fn chromatogram_of(vars: Vec<Vb>, n: u32) -> mzlab_core::error::Result<(Vec<f64>, Vec<f64>)> {
    let dims = [("point_number", n)];
    let g = vec![("detector_name".to_string(), t("UV"))];
    let file = common::file_set("a.cdf", cdf(false, &dims, &g, &vars, 0));
    let mut l = (mzlab_lettori::andi::ms::ENTRY.open)(file, &mzlab_core::readers::Limits::sito())?;
    let c = l.chromatogram(0, "UV")?;
    Ok((c.time, c.intensity))
}

#[test]
fn a_retention_never_written_gives_way_to_the_sampling_interval() {
    let vars = vec![
        var("actual_delay_time", &[], 5, vec![30.0]),
        var("actual_sampling_interval", &[], 5, vec![60.0]),
        var("ordinate_values", &[0], 5, vec![1.0, 2.0, 3.0]),
        var("raw_data_retention", &[0], 5, vec![FILL; 3]),
    ];
    let (time, y) = chromatogram_of(vars, 3).unwrap();
    assert_eq!((time, y), (vec![0.5, 1.5, 2.5], vec![1.0, 2.0, 3.0]));
}

#[test]
fn a_fill_is_no_point_and_no_time() {
    let vars = vec![
        var("ordinate_values", &[0], 5, vec![1.0, -9999.0, 3.0, 4.0]),
        var(
            "raw_data_retention",
            &[0],
            5,
            vec![60.0, 120.0, FILL, 240.0],
        ),
    ];
    let (time, y) = chromatogram_of(vars, 4).unwrap();
    assert_eq!((time, y), (vec![1.0, 4.0], vec![1.0, 4.0]));
}

#[test]
fn a_chromatogram_without_a_time_base_does_not_open() {
    for interval in [None, Some(-9999.0), Some(0.0), Some(FILL)] {
        let mut vars = vec![var("ordinate_values", &[0], 5, vec![1.0; 3])];
        vars.extend(interval.map(|p| var("actual_sampling_interval", &[], 5, vec![p])));
        let e = chromatogram_of(vars, 3).err().unwrap();
        assert_eq!(e.key, "err.file.cdfNoTimes", "{interval:?}");
    }
}
