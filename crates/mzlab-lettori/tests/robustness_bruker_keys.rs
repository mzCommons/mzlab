//! The Bruker timsTOF reader (TDF with MS1 and PASEF frames, TSF line spectra), the ones of `analysis.baf` and `analysis.yep`, the one of the flex samples and the one of `.uimf` files (the same SQLite reader) against the mutations of the shared bench of `mzlab-core`: no panic, hang or
//! allocation out of proportion to the folder, and every error a key of the catalogue whose text does not show the reader's raw detail (it stays after the key
//! for scripts). Synthetic folders only.
#![cfg(all(
    feature = "bruker",
    feature = "brukerbaf",
    feature = "brukerflex",
    feature = "brukeryep",
    feature = "uimf"
))]

mod common_baf;
mod common_flex;
mod common_mcf;
mod common_sqlite;
mod common_uimf;
mod common_yep;
#[path = "../../mzlab-core/tests/robustness/mod.rs"]
mod robustness;

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Mutex, OnceLock};

use common_sqlite::*;
use mzlab_core::error::{Error, Result};
use mzlab_core::readers::Limits;
use robustness::*;

#[global_allocator]
static ALLOCATORE: Counter = Counter;

type Members = Vec<(String, Vec<u8>)>;

/// Every key met by the cases of the running hunt, with one full error as an example.
static MET: Mutex<BTreeMap<String, String>> = Mutex::new(BTreeMap::new());

fn keep<T>(r: Result<T>, keys: &mut Vec<String>) -> Option<T> {
    r.map_err(|e: Error| {
        MET.lock()
            .unwrap()
            .entry(e.key.to_string())
            .or_insert_with(|| e.to_string());
        keys.push(e.key.to_string());
    })
    .ok()
}

/// Open, index, three spectra and their headers, the first trace, the mzML writer.
fn read_all(m: &[(String, Vec<u8>)]) -> Vec<String> {
    let mut k = Vec::new();
    let Some(mut l) = keep(mzlab_lettori::open(fileset(m), &Limits::sito()), &mut k) else {
        return k;
    };
    if let Some(ix) = keep(l.index(0), &mut k).map(<[_]>::to_vec) {
        for j in [0, ix.len() / 2, ix.len().saturating_sub(1)] {
            if j < ix.len() {
                keep(l.scan(0, j), &mut k);
                keep(l.scan_header(0, j), &mut k);
            }
        }
    }
    if let Some(cr) = keep(l.chromatograms(0), &mut k)
        && let Some(v) = cr.first()
    {
        keep(l.chromatogram(0, &v.id), &mut k);
    }
    keep(
        mzlab_core::readers_mzml::write(l.as_mut(), 0, Vec::new(), &mut |_, _| {}),
        &mut k,
    );
    k
}

/// The English text of `key` in the catalogue of the page, if it has one.
fn catalogue_text(key: &str) -> Option<String> {
    static CAT: OnceLock<String> = OnceLock::new();
    let cat = CAT.get_or_init(|| {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join("mzlab/web/lang/en");
        let mut names: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.file_name()
                    .is_some_and(|n| n.to_string_lossy().starts_with("errors-"))
            })
            .collect();
        names.sort();
        names
            .iter()
            .map(|p| std::fs::read_to_string(p).unwrap_or_default())
            .collect::<Vec<_>>()
            .join("\n")
    });
    let at = cat.find(&format!("\"{key}\":"))? + key.len() + 3;
    let rest = cat[at..].trim_start().strip_prefix('"')?;
    Some(rest[..rest.find("\",\n").or_else(|| rest.find("\"\n"))?].to_string())
}

fn hunt(name: &str, seed: &Members) {
    // one hunt at a time: `MET` is shared by the tests, which run in parallel
    static ONE: Mutex<()> = Mutex::new(());
    let _g = ONE.lock().unwrap_or_else(|p| p.into_inner());
    MET.lock().unwrap().clear();
    let (cases, mut failures) = corri(seed, &vec![false; seed.len()], read_all);
    let met = std::mem::take(&mut *MET.lock().unwrap());
    for (key, example) in &met {
        match catalogue_text(key) {
            None => failures.push(format!(
                "{name}: {key} has no text in the catalogue ({example})"
            )),
            Some(t) if t.contains("{message}") || t.contains("{detail}") => failures.push(format!(
                "{name}: {key} shows the reader's raw detail to the user ({example})"
            )),
            Some(_) => {}
        }
    }
    eprintln!("{name}: keys met {met:?}");
    verify(name, cases, &failures);
}

#[test]
fn uimf_runs_in_both_layouts() {
    for old in [false, true] {
        let mut run = common_uimf::run();
        run.old = old;
        // long enough for the pages its scan overflows to, short enough for the bench
        run.scans[2].points.truncate(1200);
        let seed = vec![("x.uimf".to_string(), common_uimf::file(&run))];
        hunt(if old { "uimf columns" } else { "uimf rows" }, &seed);
    }
}

fn tdf_seed() -> Members {
    vec![
        ("x.d/analysis.tdf".into(), minimal_tdf(3)),
        ("x.d/analysis.tdf_bin".into(), block2()),
    ]
}

fn pasef_seed() -> Members {
    let (tdf, bin) = pasef::folder(2, 6, 3);
    vec![
        ("x.d/analysis.tdf".into(), tdf),
        ("x.d/analysis.tdf_bin".into(), bin),
    ]
}

/// Two TSF frames of three lines each: `u32` block length (header included), `u32` line size, then the zstd of three `f64` TOF positions and three `f32` intensities.
fn tsf_seed() -> Members {
    let mut bin = Vec::new();
    let mut at = Vec::new();
    for f in 0..2u32 {
        at.push(bin.len() as i64);
        let mut lines = Vec::new();
        for t in [20_000.0f64, 30_000.0, 40_000.0] {
            lines.extend((t + f64::from(f)).to_le_bytes());
        }
        for y in [10.0f32, 500.0, 40.0] {
            lines.extend((y * (f + 1) as f32).to_le_bytes());
        }
        let z = raw_zstd(&lines);
        bin.extend((8 + z.len() as u32).to_le_bytes());
        bin.extend((z.len() as u32).to_le_bytes());
        bin.extend(z);
    }
    vec![
        ("x.d/analysis.tsf".into(), tdf_frames(&at, 3)),
        ("x.d/analysis.tsf_bin".into(), bin),
    ]
}

/// A BAF with a spectrum of each kind and coding, and its recalibration.
fn baf_seed() -> Members {
    let mut run = common_baf::every_kind();
    for s in &mut run.spectra {
        // short profiles: the bench flips every part of the file
        if let Some((y, _)) = &mut s.profile {
            y.drain(..1980);
        }
    }
    let ami = common_baf::ami(&common_baf::tof10(common_baf::EASY, 0.0, None));
    vec![
        ("x.d/analysis.baf".into(), run.bytes()),
        ("x.d/Calibrator.ami".into(), ami),
    ]
}

/// The MS and LIFT spectra of a flex sample, cut short: the bench flips every part of the files.
fn flex_seed() -> Members {
    let mut shots = common_flex::plate();
    for s in &mut shots {
        s.counts.truncate(100);
    }
    shots.iter().flat_map(|s| s.files("x")).collect()
}

/// Two pixels of an image in its containers, with few samples.
fn image_seed() -> Members {
    let mut pixels = common_mcf::image();
    pixels.truncate(2);
    for p in &mut pixels {
        p.counts.truncate(210);
    }
    common_mcf::run("x.d", &pixels)
}

/// Profiles, lines and every stage of isolation of an ion trap.
fn yep_seed() -> Members {
    common_yep::members("x.d", common_yep::file(&common_yep::run()))
}

#[test]
fn the_seeds_read_whole() {
    for (name, seed) in [
        ("tdf", tdf_seed()),
        ("pasef", pasef_seed()),
        ("tsf", tsf_seed()),
        ("baf", baf_seed()),
        ("flex", flex_seed()),
        ("image", image_seed()),
        ("yep", yep_seed()),
    ] {
        MET.lock().unwrap().clear();
        assert!(
            read_all(&seed).is_empty(),
            "{name}: {:?}",
            MET.lock().unwrap()
        );
        let mut l = mzlab_lettori::open(fileset(&seed), &Limits::sito()).unwrap();
        assert!(!l.scan(0, 0).unwrap().mz.is_empty(), "{name}");
    }
}

#[test]
fn tdf_mutated() {
    hunt("bruker tdf", &tdf_seed());
}

#[test]
fn pasef_mutated() {
    hunt("bruker pasef", &pasef_seed());
}

#[test]
fn tsf_mutated() {
    hunt("bruker tsf", &tsf_seed());
}

#[test]
fn baf_mutated() {
    hunt("bruker baf", &baf_seed());
}

#[test]
fn flex_mutated() {
    hunt("bruker flex", &flex_seed());
}

#[test]
fn image_mutated() {
    hunt("bruker flex image", &image_seed());
}

#[test]
fn yep_mutated() {
    hunt("bruker yep", &yep_seed());
}
