//! `cargo run --release -p mzlab-lib --example build -- IN.(msp|mgf|json|txt)[@N] OUT.mzlib [SCRATCH] [--dedup] [--near] [--slim] [--also FILE[@N]]...`
//! Builds a library from a file read in blocks (the scratch space is a temporary file) and prints time, size and memory.
//! `--dedup` leaves out repeated spectra (`BuildOpts::dedup`), as the public packages of `tools/librerie_pacchetti.py` do; `--near` also the near-repeats of
//! one compound and precursor (`near_dup`); `--slim` writes no Flash index (`slim`, `complete` adds it). `--also` adds files in the order given (the first
//! one stays when they repeat each other); `@N` after a file keeps only its N highest peaks per spectrum (the packages cut GNPS to 30). `--report FILE`
//! writes a JSON of what each input gave (`kept`, after the repeats left out) the licence texts of the
//! spectra of the result and at how many collision energies they were taken (`energies`).
use mzlab_lib::build::{BuildOpts, Builder};
use mzlab_lib::io::FileIo;
use mzlab_lib::parse::{detect, Format, Parser};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};

fn rss_mb() -> f64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines().find(|l| l.starts_with("VmHWM:")).and_then(|l| {
                l.split_whitespace()
                    .nth(1)
                    .and_then(|v| v.parse::<f64>().ok())
            })
        })
        .map_or(0.0, |kb| kb / 1024.0)
}

struct Args {
    inputs: Vec<(String, Option<usize>)>,
    output: String,
    scratch: String,
    dedup: bool,
    near: bool,
    slim: bool,
    report: Option<String>,
}

/// `PATH` or `PATH@N` (a trailing `@` and digits is the peak cap).
fn with_cap(a: &str) -> (String, Option<usize>) {
    match a.rsplit_once('@') {
        Some((p, n)) if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) => {
            (p.to_string(), n.parse().ok())
        }
        _ => (a.to_string(), None),
    }
}

fn args() -> Args {
    let mut it = std::env::args().skip(1);
    let (mut pos, mut more) = (Vec::new(), Vec::new());
    let (mut dedup, mut near, mut slim) = (false, false, false);
    let mut report = None;
    while let Some(a) = it.next() {
        match a.as_str() {
            "--dedup" => dedup = true,
            "--near" => near = true,
            "--slim" => slim = true,
            "--also" => more.push(with_cap(&it.next().expect("--also needs a file"))),
            "--report" => report = Some(it.next().expect("--report needs a file")),
            _ => pos.push(a),
        }
    }
    let output = pos[1].clone();
    let scratch = pos
        .get(2)
        .cloned()
        .unwrap_or_else(|| format!("{output}.scratch"));
    let mut inputs = vec![with_cap(&pos[0])];
    inputs.extend(more);
    Args {
        inputs,
        output,
        scratch,
        dedup,
        near,
        slim,
        report,
    }
}

/// The JSON of `--report`: the spectra each input kept and how many were left out as repeats, and the count of each licence text in the result.
fn write_report(path: &str, built: &str, inputs: &[(String, u64)], merged: u64) {
    use mzlab_lib::read::{Library, CACHE_BYTES};
    let lib = Library::open(FileIo::new(File::open(built).unwrap()), CACHE_BYTES).unwrap();
    let mut lic: std::collections::BTreeMap<String, u64> = Default::default();
    let mut energies = mzlab_lib::energy::EnergyCounts::default();
    for i in 0..lib.n_spectra() {
        let meta = lib.meta(i).unwrap();
        energies.add(&meta.ce);
        *lic.entry(meta.license).or_default() += 1;
    }
    let v = serde_json::json!({
        "inputs": inputs.iter().map(|(f, k)| serde_json::json!({"file": f, "kept": k})).collect::<Vec<_>>(),
        "merged": merged, "spectra": lib.n_spectra(), "licenses": lic, "energies": energies.to_value(),
    });
    std::fs::write(path, v.to_string()).unwrap();
}

/// Feeds one input file to the builder (its peaks capped at `cap`); returns the format, the spectra dropped and the ones cut at the raw peak limit.
fn feed(b: &mut Builder<FileIo>, input: &str, cap: Option<usize>) -> (Format, u64, u64) {
    let mut f = File::open(input).unwrap();
    let mut head = vec![0u8; 8192];
    let n = f.read(&mut head).unwrap();
    head.truncate(n);
    let fmt = detect(input, &head).unwrap();
    f.seek(SeekFrom::Start(0)).unwrap();
    b.set_max_peaks(cap.unwrap_or(mzlab_lib::clean::MAX_PEAKS));
    let mut err = None;
    let mut p = Parser::new(fmt, |s| {
        if let Err(e) = b.add(&s) {
            err = Some(e);
        }
    });
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf).unwrap();
        if n == 0 {
            break;
        }
        p.push(&buf[..n]);
    }
    p.end();
    let st = p.stats;
    drop(p);
    if let Some(e) = err {
        panic!("{e}");
    }
    (fmt, st.dropped as u64, st.cut as u64)
}

fn main() {
    let Args {
        inputs,
        output,
        scratch,
        dedup,
        near,
        slim,
        report,
    } = args();
    let output = &output;
    let t0 = std::time::Instant::now();
    let sc = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(true)
        .open(&scratch)
        .unwrap();
    let mut b = Builder::new(
        FileIo::new(sc),
        BuildOpts {
            dedup: dedup || near,
            near_dup: near,
            slim,
            ..BuildOpts::default()
        },
    );
    let (mut dropped, mut cut, mut in_len) = (0u64, 0u64, 0u64);
    let mut fmts = Vec::new();
    let mut per_input: Vec<(String, u64)> = Vec::new();
    for (input, cap) in &inputs {
        let before = b.len() as u64;
        let (fmt, d, c) = feed(&mut b, input, *cap);
        fmts.push(fmt);
        (dropped, cut) = (dropped + d, cut + c);
        in_len += std::fs::metadata(input).unwrap().len();
        per_input.push((input.clone(), b.len() as u64 - before));
    }
    let t_parse = t0.elapsed();
    let out = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(true)
        .open(output)
        .unwrap();
    let mut sink = FileIo::new(out);
    let merged = b.merged();
    let info = b.finish(&mut sink).unwrap();
    if let Some(path) = &report {
        write_report(path, output, &per_input, merged);
    }
    let total = t0.elapsed();
    let _ = std::fs::remove_file(&scratch);
    println!(
        "{:?}: {} spectra ({} dropped, {} emptied, {} merged, {} cut at {} peaks), {} peaks; {:.1} MB -> {:.1} MB ({:.1}x); parse+clean {:.1}s, total {:.1}s; peak RSS {:.0} MB",
        fmts,
        info.n_spectra,
        dropped,
        info.emptied,
        merged,
        cut,
        mzlab_lib::spec::MAX_RAW_PEAKS,
        info.n_peaks,
        in_len as f64 / 1e6,
        info.bytes as f64 / 1e6,
        in_len as f64 / info.bytes as f64,
        t_parse.as_secs_f64(),
        total.as_secs_f64(),
        rss_mb()
    );
}
