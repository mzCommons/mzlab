//! A SCIEX profile run whose index would be too large is indexed as centroids (`readers_heavy`, issue 9661): with the limit lowered, the index the CLI
//! makes of each synthetic pair of `tools/wiff_riferimento.py` (invented numbers) holds the points the centroid index holds; with the limit as it is, no
//! byte changes. Needs python3 (`MZLAB_GOLDEN_STRICT=1` fails instead of skipping).

use std::path::{Path, PathBuf};

use mzlab_core::idxread::Index;
use mzlab_core::readers::{FileSet, Limits, Member, Reader, PROFILE_REDUCED};
use mzlab_core::readers_centroids::Centroidato;
use mzlab_core::{readers_heavy, upload};

fn open(p: &Path) -> mzlab_core::Result<Box<dyn Reader>> {
    let member = |p: PathBuf| {
        let data = std::fs::read(&p).unwrap_or_default();
        Member {
            name: p.file_name().unwrap().to_string_lossy().into_owned(),
            dim: data.len() as u64,
            data: Box::new(data),
            sha1: None,
        }
    };
    let members = vec![member(p.into()), member(p.with_extension("wiff.scan"))];
    mzlab_lettori::open_sample(FileSet { members }, &Limits::desktop(), None)
}

/// Every profile scan as centroids, with the threshold of a too large run.
fn centroids(p: &Path) -> Box<dyn Reader> {
    Box::new(Centroidato::with(
        open(p).unwrap(),
        readers_heavy::picking(),
    ))
}

fn index(mut l: Box<dyn Reader>, c: usize) -> mzlab_core::Result<(Vec<u8>, bool)> {
    let mut out = std::io::Cursor::new(Vec::new());
    upload::index_reader(&mut *l, c, &[], "x", &mut out, 1 << 24, &mut |_| {})?;
    let reduced = l.losses(c)?.reduced;
    Ok((out.into_inner(), reduced))
}

/// The index `mzlab-cli file index` makes of sample `id` of `p` in a new cache, and whether `file info` says its profile was read as centroids.
fn of_the_cli(p: &Path, id: u32, dir: &Path, threads: &str) -> (Vec<u8>, bool) {
    let cache = dir.join("cache");
    let _ = std::fs::remove_dir_all(&cache);
    let run = |a: &[&str]| {
        let mut args = vec!["--cache", cache.to_str().unwrap()];
        args.extend(a);
        let o = mzlab_cli::execute(&args.iter().map(|x| (*x).to_string()).collect::<Vec<_>>());
        assert_eq!(o.code, 0, "{a:?}: {}", o.stderr);
        String::from_utf8_lossy(&o.stdout).into_owned()
    };
    let (file, id) = (p.to_str().unwrap(), id.to_string());
    let built = run(&[
        "file",
        "index",
        file,
        "--sample",
        &id,
        "--threads",
        threads,
        "--json",
    ]);
    let v: serde_json::Value = serde_json::from_str(&built).unwrap();
    let key = v["files"][0]["key"].as_str().unwrap();
    let said = run(&["file", "info", file, "--sample", &id, "--json"]).contains(PROFILE_REDUCED);
    (std::fs::read(cache.join(key)).unwrap(), said)
}

/// The peaks of each section, and the note of the peak picking (its parameters and how many centroids it flagged).
fn peaks(b: Vec<u8>) -> (Vec<u64>, String) {
    let n = b.len() as u64;
    let i = Index::open(b, n).unwrap();
    let noted = i
        .source
        .get("centroids")
        .map_or(String::new(), |v| format!("{v:?}"));
    (i.sections.iter().map(|s| s.n_peaks).collect(), noted)
}

#[test]
fn a_heavy_profile_run_is_indexed_as_centroids() {
    let dir = std::env::temp_dir().join(format!("mzlab_wiff_heavy_{}", std::process::id()));
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/wiff_riferimento.py");
    let made = std::process::Command::new("python3")
        .arg(script)
        .arg(&dir)
        .output();
    if !made.is_ok_and(|o| o.status.success()) {
        assert!(
            std::env::var("MZLAB_GOLDEN_STRICT").is_err(),
            "python3 not available"
        );
        eprintln!("SKIP wiff_heavy_index: python3 not available");
        return;
    }
    let mut seen = 0;
    for name in ["one.wiff", "variante.wiff"] {
        let p = dir.join(name);
        let ids: Vec<u32> = open(&p).unwrap().samples().iter().map(|s| s.id).collect();
        for (c, id) in ids.into_iter().enumerate() {
            let Ok((plain, _)) = index(open(&p).unwrap(), c) else {
                continue;
            };
            let (cen, _) = index(centroids(&p), c).unwrap();
            // a small run: the bytes of always, nothing said
            let (kept, reduced) = index(readers_heavy::fitted(open(&p).unwrap()), c).unwrap();
            assert!(
                kept == plain && !reduced,
                "{name} {id}: a small run changed"
            );
            assert!(!of_the_cli(&p, id, &dir, "1").1);
            // the same run over the limit: the centroid index, and the read says why
            readers_heavy::set_most(0);
            let heavy = index(readers_heavy::fitted(open(&p).unwrap()), c);
            let (cli, said) = of_the_cli(&p, id, &dir, "1");
            let (threads, _) = of_the_cli(&p, id, &dir, "6");
            readers_heavy::set_most(readers_heavy::MOST);
            let (heavy, reduced) = heavy.unwrap();
            assert!(heavy == cen, "{name} {id}: not the centroid index");
            let fewer = peaks(cen.clone()) != peaks(plain);
            assert_eq!((reduced, said), (fewer, fewer), "{name} {id}");
            assert!(
                cli == threads,
                "{name} {id}: other bytes on several threads"
            );
            assert_eq!(peaks(cli), peaks(cen), "{name} {id}: the index of the CLI");
            seen += usize::from(fewer);
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(seen > 0, "no profile sample was tried");
}
