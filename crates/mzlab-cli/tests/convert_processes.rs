//! `file convert` run by several processes into one `--out` folder at once (`xargs -P`): every mzML is written and no process fails.

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const BIN: &str = env!("CARGO_BIN_EXE_mzlab-cli");
const PROCESSES: usize = 3;
const EACH: usize = 4;

/// A one-scan centroid mzXML (invented numbers): one peak, m/z 100 with intensity 1000 + `k`.
fn mzxml(k: usize) -> String {
    let pair: Vec<u8> = [100f32, 1000.0 + k as f32]
        .iter()
        .flat_map(|v| v.to_be_bytes())
        .collect();
    format!(
        "<?xml version=\"1.0\"?>\n<mzXML><msRun scanCount=\"1\"><scan num=\"1\" msLevel=\"1\" peaksCount=\"1\" polarity=\"+\" \
         centroided=\"1\" retentionTime=\"PT1S\"><peaks precision=\"32\" byteOrder=\"network\" contentType=\"m/z-int\">{}</peaks></scan></msRun></mzXML>\n",
        b64(&pair)
    )
}

fn b64(b: &[u8]) -> String {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::new();
    for c in b.chunks(3) {
        let n = c
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, x)| n | u32::from(*x) << (16 - 8 * i));
        for i in 0..=c.len() {
            s.push(A[(n >> (18 - 6 * i) & 63) as usize] as char);
        }
        s.push_str(&"==="[..3 - c.len()]);
    }
    s
}

fn inputs(dir: &Path) -> Vec<Vec<PathBuf>> {
    (0..PROCESSES)
        .map(|p| {
            (0..EACH)
                .map(|i| {
                    let f = dir.join(format!("run{p}_{i}.mzXML"));
                    std::fs::write(&f, mzxml(p * EACH + i)).unwrap();
                    f
                })
                .collect()
        })
        .collect()
}

#[test]
fn processes_that_share_an_output_folder_lose_no_file() {
    let dir = std::env::temp_dir().join(format!("mzlab-cli-{}-convert-procs", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let sets = inputs(&dir);
    let out = dir.join("out");
    let spawn = |files: &[PathBuf]| {
        Command::new(BIN)
            .args(["file", "convert", "--out"])
            .arg(&out)
            .args(files)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap()
    };
    let all_well = |c: std::process::Child| {
        let o = c.wait_with_output().unwrap();
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    };
    let running: Vec<_> = sets.iter().map(|set| spawn(set)).collect();
    running.into_iter().for_each(all_well);
    for f in sets.iter().flatten() {
        let made = out.join(f.with_extension("mzML").file_name().unwrap());
        assert!(made.is_file(), "{} is missing", made.display());
    }
    // the record of what the folder holds is whole: a run over all the inputs is accepted, not refused as someone else's files
    all_well(spawn(&sets.concat()));
    let _ = std::fs::remove_dir_all(&dir);
}

/// The race itself depends on timing: here the folder is held, and a run started meanwhile waits for it instead of writing beside the holder.
#[test]
fn a_run_waits_while_another_holds_the_output_folder() {
    let dir = std::env::temp_dir().join(format!("mzlab-cli-{}-convert-wait", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let out = dir.join("out");
    std::fs::create_dir_all(out.join(".convert")).unwrap();
    let input = dir.join("a.mzXML");
    std::fs::write(&input, mzxml(0)).unwrap();
    let held = std::fs::File::create(out.join(".convert").join("lock")).unwrap();
    held.lock().unwrap();
    let mut child = Command::new(BIN)
        .args(["file", "convert", "--out"])
        .arg(&out)
        .arg(&input)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut lines = BufReader::new(child.stderr.take().unwrap()).lines();
    let told = lines
        .by_ref()
        .map_while(Result::ok)
        .any(|l| l.contains("waiting for another conversion"));
    assert!(told, "the run did not say that it waits");
    assert!(!out.join("a.mzML").exists() && child.try_wait().unwrap().is_none());
    drop(held);
    let rest: Vec<String> = lines.map_while(Result::ok).collect();
    assert!(child.wait().unwrap().success(), "{rest:?}");
    assert!(out.join("a.mzML").is_file());
    let _ = std::fs::remove_dir_all(&dir);
}
