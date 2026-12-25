//! What the `probe` of the `sciex` module tells the page (`reasons`): a scheduled-MRM pair with no Log (`programmati` of `tools/wiff_riferimento.py`) and a pair
//! whose second sample only is a variant (`tools/wiff_mixed_pi.py`) are `"variant"`, so the page hands them to the module and the engine never reads their blocks.
//! Synthetic pairs; skipped without python3 (`MZLAB_GOLDEN_STRICT=1` fails instead).
#![cfg(feature = "sciex")]

use std::path::{Path, PathBuf};
use std::process::Command;

use mzlab_core::readers::{FileSet, Limits, Member, Reader};

fn generate(tool: &str) -> Option<PathBuf> {
    let out = std::env::temp_dir().join(format!("mzlab_sciex_sonda_{tool}_{}", std::process::id()));
    let script = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tools")
        .join(tool);
    let ok = Command::new("python3")
        .arg(script)
        .arg(&out)
        .output()
        .ok()
        .filter(|o| o.status.success());
    if ok.is_none() {
        assert!(
            std::env::var("MZLAB_GOLDEN_STRICT").is_err(),
            "python3 not available"
        );
        eprintln!("SKIP sciex_sonda: python3 not available");
        return None;
    }
    Some(out)
}

fn open(dir: &Path, stem: &str) -> Box<dyn Reader> {
    let member = |name: String| {
        let b = std::fs::read(dir.join(&name)).unwrap();
        Member {
            name,
            dim: b.len() as u64,
            data: Box::new(b),
            sha1: None,
        }
    };
    let fs = FileSet {
        members: vec![
            member(format!("{stem}.wiff")),
            member(format!("{stem}.wiff.scan")),
        ],
    };
    mzlab_lettori::open(fs, &Limits::sito()).unwrap()
}

#[test]
fn a_scheduled_mrm_pair_without_a_log_is_a_variant() {
    let Some(dir) = generate("wiff_riferimento.py") else {
        return;
    };
    let mut l = open(&dir, "programmati");
    assert!(
        l.variant(0),
        "its sparse MRM blocks are read by the module only"
    );
    assert_eq!(mzlab_lettori::reasons(&mut *l, 0), vec!["variant"]);
}

#[test]
fn a_pair_is_a_variant_when_any_of_its_samples_is() {
    let Some(dir) = generate("wiff_mixed_pi.py") else {
        return;
    };
    let mut l = open(&dir, "mistopi");
    assert_eq!(l.samples().len(), 2);
    assert!(!l.variant(0) && l.variant(1));
    assert!(mzlab_lettori::reasons(&mut *l, 0).contains(&"variant"));
}

/// A chromatogram-only MRM sample whose blocks are sparse while its method has no `sMRM` stream (the scheduling is only in the data): the block itself
/// says the engine cannot read it, so the probe answers `"variant"` and the module reads all 136 traces. A `-(k + 0.01)` token is a run of k measured
/// zeros: every trace has a point in each of the 40 cycles, as `mrmrado.json` (the generator's own counts) says.
#[test]
fn sparse_mrm_blocks_without_a_scheduled_method_are_a_variant() {
    let Some(dir) = generate("wiff_mrm_sparse.py") else {
        return;
    };
    let mut l = open(&dir, "mrmrado");
    assert!(
        l.variant(0),
        "its sparse MRM blocks are read by the module only"
    );
    assert_eq!(mzlab_lettori::reasons(&mut *l, 0), vec!["variant"]);
    let srm: Vec<String> = l
        .chromatograms(0)
        .unwrap()
        .into_iter()
        .filter(|c| c.id.starts_with("SRM SIC"))
        .map(|c| c.id)
        .collect();
    assert_eq!(srm.len(), 136);
    let want: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.join("mrmrado.json")).unwrap()).unwrap();
    for (j, id) in srm.iter().enumerate() {
        let c = l.chromatogram(0, id).unwrap();
        let num = |k: &str| -> Vec<f64> {
            want[j][k]
                .as_array()
                .unwrap()
                .iter()
                .map(|x| x.as_f64().unwrap())
                .collect()
        };
        assert_eq!(c.intensity, num("intensity"), "{id}");
        let (t, w) = (c.time, num("time"));
        assert_eq!(t.len(), w.len(), "{id}");
        assert!(t.iter().zip(&w).all(|(a, b)| (a - b).abs() < 1e-6), "{id}");
    }
}

fn pair(wiff: &[u8], scan: &[u8]) -> FileSet {
    let member = |name: &str, b: &[u8]| Member {
        name: name.into(),
        dim: b.len() as u64,
        data: Box::new(b.to_vec()),
        sha1: None,
    };
    FileSet {
        members: vec![member("a.wiff", wiff), member("a.wiff.scan", scan)],
    }
}

/// What the page acts on: the samples (id and name) and `variant`, or the key of the refusal.
fn verdict(l: mzlab_core::Result<Box<dyn Reader>>) -> Result<(Vec<(u32, String)>, bool), String> {
    let mut l = l.map_err(|e| e.key.to_string())?;
    let samples: Vec<_> = l.samples().iter().map(|s| (s.id, s.name.clone())).collect();
    let variant = mzlab_lettori::reasons(&mut *l, 0).contains(&"variant");
    Ok((samples, variant))
}

/// The probe from the block heads says what the index of sample 0 says, for every synthetic pair, whole, cut and with a damaged block at the start, in every
/// block or in the ones after the first.
#[test]
fn the_probe_from_the_heads_says_what_the_index_says() {
    use mzlab_core::wiff::reader::{open_only, open_probe};
    let tools = [
        "wiff_riferimento.py",
        "wiff_mixed_pi.py",
        "wiff_mrm_sparse.py",
        "wiff_mrm_edges.py",
        "wiff_periods.py",
    ];
    let (mut pairs, mut variants, mut refused) = (0, 0, 0);
    for dir in tools.iter().filter_map(|t| generate(t)) {
        for e in std::fs::read_dir(&dir).unwrap() {
            let w = e.unwrap().path();
            let s = PathBuf::from(format!("{}.scan", w.display()));
            if w.extension().is_none_or(|x| x != "wiff") || !s.exists() {
                continue;
            }
            let (wiff, scan) = (std::fs::read(&w).unwrap(), std::fs::read(&s).unwrap());
            for damage in 0..6 {
                let bad = damaged(&scan, damage);
                let limits = Limits::sito();
                let full = verdict(open_only(pair(&wiff, &bad), &limits, Some(0)));
                let heads = verdict(open_probe(pair(&wiff, &bad), &limits));
                assert_eq!(heads, full, "{} damage {damage}", w.display());
                pairs += 1;
                match full {
                    Ok((_, v)) => variants += usize::from(v),
                    Err(_) => refused += 1,
                }
            }
        }
    }
    eprintln!("{pairs} pairs, {variants} variants, {refused} refused");
}

/// `scan` as it is (0), cut (1), or with the scan blocks changed: the stream of the first (2), of all (3), of all but the first (4), the version of all (5).
fn damaged(scan: &[u8], how: usize) -> Vec<u8> {
    let mut b = scan.to_vec();
    if how == 1 {
        b.truncate(b.len() * 2 / 3);
    }
    let heads: Vec<usize> = (0..b.len().saturating_sub(8))
        .filter(|&i| b[i..i + 4] == [0xfe, 0xff, 0xff, 0xff] && b[i + 5..i + 8] == [0; 3])
        .collect();
    for (k, &i) in heads.iter().enumerate() {
        let count = i + 8 + 32 * b[i + 4] as usize;
        match how {
            2 if k == 0 => {}
            3 => {}
            4 if k > 0 => {}
            5 => {
                b[i + 4] = 3;
                continue;
            }
            _ => continue,
        }
        if let Some(n) = b.get_mut(count) {
            *n = n.wrapping_add(1);
        }
    }
    b
}
