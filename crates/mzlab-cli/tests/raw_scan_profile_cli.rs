//! `mzlab-cli file convert --peaks profile|mzlab --json` on centroid-only Thermo `.raw` and mixed centroid+profile runs (`#4932`):
//! a centroid-only `.raw` must refuse `--peaks profile` (`err.conv.noProfile`) and `--peaks mzlab` (`err.conv.mzlabNoProfile`), while a mixed run
//! starting with a centroid scan must succeed under `--peaks mzlab` and refuse under `--peaks profile`.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

#[path = "shared/cli_at.rs"]
mod cli_at;

use cli_at::cli;
use std::path::Path;
use std::process::Output;

use mzlab_core::mzml::{self, Item, Spectrum};
use mzlab_core::mzmlwrite::{Header, MzmlWriter, Options};

#[path = "../../mzlab-lettori/tests/common/thermo.rs"]
mod thermo;

fn json_out(o: &Output) -> serde_json::Value {
    serde_json::from_slice(&o.stdout)
        .unwrap_or_else(|e| panic!("{e}: {}", String::from_utf8_lossy(&o.stdout)))
}

fn mixed_numpress_mzml() -> Vec<u8> {
    let head = Header {
        run: "mixed".into(),
        ..Default::default()
    };
    let opz = Options {
        numpress: true,
        ..Options::default()
    };
    let mut w = MzmlWriter::with_options(Vec::new(), &head, opz).unwrap();
    w.open_spectra(5).unwrap();
    let cent_mz = vec![101.0, 102.5, 104.0];
    let cent_y = vec![1000.0f32, 900.0, 800.0];
    let prof_mz: Vec<f64> = (0..400).map(|i| 100.0 + f64::from(i) * 0.01).collect();
    let prof_y: Vec<f32> = prof_mz
        .iter()
        .map(|&m| {
            cent_mz
                .iter()
                .map(|&c| 1000.0 * (-((m - c) / 0.2).powi(2)).exp())
                .sum::<f64>() as f32
        })
        .collect();
    for k in 0..5 {
        let prof = k > 0;
        w.spectrum(&Spectrum {
            index: k,
            id: format!("scan={}", k + 1),
            level: 1,
            rt: 0.5 + 0.1 * k as f64,
            polarity: 1,
            profile: prof,
            filter: "+ p ESI Q1MS [100.000-105.000]".into(),
            precursor: None,
            mz: if prof {
                prof_mz.clone()
            } else {
                cent_mz.clone()
            },
            intensity: if prof { prof_y.clone() } else { cent_y.clone() },
            wide: None,
        })
        .unwrap();
    }
    w.close_spectra().unwrap();
    w.finish().unwrap()
}

fn mix_input_dir(root: &Path) -> std::path::PathBuf {
    let mix_in = root.join("mix_in");
    std::fs::create_dir_all(&mix_in).unwrap();
    std::fs::write(mix_in.join("mixed.mzML"), mixed_numpress_mzml()).unwrap();
    mix_in
}

#[test]
fn cli_convert_refuses_centroid_raw() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let raw = d.join("cent.raw");
    std::fs::write(&raw, thermo::Raw::tsq(63, 12).bytes()).unwrap();

    for (peaks, expected_cause) in [
        ("profile", "err.conv.noProfile"),
        ("mzlab", "err.conv.mzlabNoProfile"),
    ] {
        let out_dir = d.join(format!("raw_{peaks}"));
        let rep_path = d.join(format!("rep_{peaks}.json"));
        let o = cli(
            &[
                "file",
                "convert",
                raw.to_str().unwrap(),
                "--out",
                out_dir.to_str().unwrap(),
                "--report",
                rep_path.to_str().unwrap(),
                "--peaks",
                peaks,
                "--workers",
                "1",
                "--json",
            ],
            d,
        );
        let stderr = String::from_utf8_lossy(&o.stderr);
        assert_eq!(o.status.code(), Some(1), "{peaks}: {stderr}");
        assert!(stderr.contains(expected_cause), "{peaks}: {stderr}");
        let doc = json_out(&o);
        assert_eq!(
            (&doc["schema"], &doc["code"]),
            (&"error/1".into(), &1.into())
        );
        let rep: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&rep_path).unwrap()).unwrap();
        assert_eq!(rep["schema"], "convert/1");
        assert_eq!(rep["items"][0]["error"], expected_cause, "{peaks}: {rep}");
        assert!(
            rep["items"][0]["cause"]
                .as_str()
                .is_some_and(|c| c.contains(expected_cause)),
            "{peaks}: {rep}"
        );
    }
}

#[test]
fn cli_convert_mixed_run_refuses_profile() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let mix_in = mix_input_dir(d);
    let mix_prof_rep = d.join("mix_prof_rep.json");
    let o_prof = cli(
        &[
            "file",
            "convert",
            mix_in.to_str().unwrap(),
            "--out",
            d.join("mix_prof").to_str().unwrap(),
            "--report",
            mix_prof_rep.to_str().unwrap(),
            "--peaks",
            "profile",
            "--workers",
            "1",
            "--json",
        ],
        d,
    );
    let prof_err = String::from_utf8_lossy(&o_prof.stderr);
    assert_eq!(o_prof.status.code(), Some(1), "{prof_err}");
    assert!(prof_err.contains("err.conv.noProfile"), "{prof_err}");
    let doc_prof = json_out(&o_prof);
    assert_eq!(doc_prof["schema"], "error/1");
    assert_eq!(doc_prof["code"], 1);
    let rep_prof: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&mix_prof_rep).unwrap()).unwrap();
    assert_eq!(rep_prof["schema"], "convert/1");
    assert_eq!(
        rep_prof["items"][0]["error"], "err.conv.noProfile",
        "{rep_prof}"
    );
}

#[test]
fn cli_convert_mixed_run_accepts_mzlab() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let mix_in = mix_input_dir(d);
    let mix_mzlab = d.join("mix_mzlab");
    let o_mzlab = cli(
        &[
            "file",
            "convert",
            mix_in.to_str().unwrap(),
            "--out",
            mix_mzlab.to_str().unwrap(),
            "--peaks",
            "mzlab",
            "--workers",
            "1",
            "--json",
        ],
        d,
    );
    assert_eq!(
        o_mzlab.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o_mzlab.stderr)
    );
    let doc = json_out(&o_mzlab);
    assert_eq!(doc["schema"], "convert/1");
    assert_eq!(doc["items"][0]["spectra"], 5);
    assert!(
        doc["items"][0]["spectrum_type"]
            .as_str()
            .is_some_and(|s| s.contains("peaks mzlab")),
        "{doc}"
    );
    let written = std::fs::read(mix_mzlab.join("mixed.mzML")).unwrap();
    let mut spectra = Vec::new();
    mzml::parse(written.as_slice(), |it| {
        if let Item::Spectrum(s) = it {
            spectra.push(s);
        }
    })
    .unwrap();
    assert_eq!(spectra.len(), 5);
    assert!(spectra.iter().all(|s| !s.profile));
}
