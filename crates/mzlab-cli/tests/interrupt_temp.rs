//! A command told to end while it writes leaves no `.part` or `.tmp` behind, ends by the signal it got, and keeps the finished files.
#![cfg(unix)]

use std::fs;
use std::io::Write;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn folder(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mzlab_interrupt_{tag}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(d.join("out")).unwrap();
    d
}

fn unfinished(dir: &Path) -> Vec<PathBuf> {
    let Ok(rd) = fs::read_dir(dir) else {
        return Vec::new();
    };
    rd.flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "tmp" || x == "part"))
        .collect()
}

/// Invented spectra, enough that the import is still writing when the signal comes.
fn library(path: &Path) {
    let mut f = std::io::BufWriter::new(fs::File::create(path).unwrap());
    for i in 0..30_000 {
        writeln!(
            f,
            "Name: c{i}\nPrecursorMZ: {}.5\nNum Peaks: 12",
            100 + i % 700
        )
        .unwrap();
        for k in 0..12 {
            writeln!(f, "{}.1 {}", 50 + 7 * k, k + 1).unwrap();
        }
        writeln!(f).unwrap();
    }
}

#[test]
fn an_interrupted_import_leaves_no_temporary_file() {
    let d = folder("lib");
    let (input, out) = (d.join("in.msp"), d.join("out"));
    library(&input);
    let finished = out.join("earlier.mzlib");
    fs::write(&finished, b"earlier run").unwrap();
    for signal in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP] {
        let mut child = Command::new(env!("CARGO_BIN_EXE_mzlab-cli"))
            .args(["lib", "import"])
            .arg(&input)
            .arg("--dir")
            .arg(&out)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let start = Instant::now();
        while unfinished(&out).is_empty() {
            assert!(child.try_wait().unwrap().is_none(), "ended too soon");
            assert!(start.elapsed() < Duration::from_secs(120));
            std::thread::sleep(Duration::from_millis(1));
        }
        // SAFETY: the child is alive or not yet waited for, so the number is still its own.
        unsafe { libc::kill(child.id() as libc::pid_t, signal) };
        let status = child.wait().unwrap();
        assert_eq!(status.signal(), Some(signal));
        assert_eq!(unfinished(&out), Vec::<PathBuf>::new(), "signal {signal}");
        assert_eq!(fs::read(&finished).unwrap(), b"earlier run");
    }
    fs::remove_dir_all(&d).unwrap();
}
