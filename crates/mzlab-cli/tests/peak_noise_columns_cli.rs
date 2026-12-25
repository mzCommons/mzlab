//! `peak table --columns noise`: what the noise region of a window holds, as the engine says it (the page, the app and the CLI read the same table). The
//! group adds three cells, leaves every area as it is, and says why an S/N is undefined.

#[path = "shared/cli.rs"]
mod cli;

use cli::cli;
use std::sync::atomic::{AtomicUsize, Ordering};

static N: AtomicUsize = AtomicUsize::new(0);

/// A Gaussian on a wavy base, 0.01 min step, one sample file.
fn files() -> String {
    let t: Vec<f64> = (0..600).map(|i| 1.0 + i as f64 * 0.01).collect();
    let y: Vec<f64> = t
        .iter()
        .enumerate()
        .map(|(i, &x)| {
            100.0
                + 6.0 * ((i as f64) * 0.9).sin()
                + 4000.0 * (-((x - 3.0) / 0.06).powi(2) / 2.0).exp()
        })
        .collect();
    let nums = |v: &[f64]| {
        v.iter()
            .map(|x| x.to_string())
            .collect::<Vec<_>>()
            .join(",")
    };
    format!(
        "[{{\"name\":\"S_t0\",\"transitions\":[{{\"rt\":[{}],\"y\":[{}],\"label\":\"ch\"}}]}}]",
        nums(&t),
        nums(&y)
    )
}

fn table(noise: &str, columns: &str) -> serde_json::Value {
    let d = std::env::temp_dir().join(format!(
        "mzlab_noise_cols_{}_{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ));
    std::fs::create_dir_all(&d).unwrap();
    let (tr, w) = (d.join("tr.json"), d.join("w.json"));
    std::fs::write(&tr, files()).unwrap();
    let win =
        format!("[{{\"file\":0,\"tr\":0,\"a\":2.85,\"b\":3.15,\"baseline\":\"edges\"{noise}}}]");
    std::fs::write(&w, win).unwrap();
    let o = cli(&[
        "peak",
        "table",
        "--traces",
        tr.to_str().unwrap(),
        "--windows",
        w.to_str().unwrap(),
        "--columns",
        columns,
        "--json",
    ]);
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    serde_json::from_slice(&o.stdout).unwrap()
}

fn row(t: &serde_json::Value) -> &serde_json::Value {
    &t["rows"].as_array().unwrap()[0]
}

#[test]
fn a_region_gives_scans_and_sd_and_leaves_the_area() {
    let with = table(",\"noise\":[1.2,2.2]", "sn,noise");
    let r = row(&with);
    let scans: usize = r["noise_scans"].as_str().unwrap().parse().unwrap();
    assert!((100..=101).contains(&scans), "{r}");
    assert!(!r["noise_sd"].as_str().unwrap().is_empty() && r["noise_flag"] == "");
    let other = table(",\"noise\":[4.0,5.0]", "sn,noise");
    assert_eq!(
        row(&other)["area"],
        r["area"],
        "the region never moves an area"
    );
    assert_ne!(row(&other)["noise_sd"], r["noise_sd"]);
}

#[test]
fn an_undefined_sn_is_empty_and_flagged_and_no_region_is_empty() {
    let few = table(",\"noise\":[1.2,1.23]", "sn,noise");
    let r = row(&few);
    assert_eq!(
        (
            r["noise_scans"].as_str(),
            r["noise_sd"].as_str(),
            r["noise_flag"].as_str()
        ),
        (Some("4"), Some(""), Some("few_scans"))
    );
    assert_eq!(r["sn_zone"], "");
    let none = table("", "noise");
    let r = row(&none);
    assert_eq!(
        (r["noise_scans"].as_str(), r["noise_flag"].as_str()),
        (Some(""), Some(""))
    );
}
