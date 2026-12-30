//! `file unzip`: the mass-spectrometry files inside a `.zip` written to a folder (docs/agenti/zip-open.md). The reading, the plan and the checks are
//! `mzlab_core::zipread`, which the page runs too; this file reads the archive from disk, writes the files and turns the result into exit codes and the log.

use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;

use mzlab_core::error::Error;
use mzlab_core::idxread::ReadAt;
use mzlab_core::zipread::{self, Limit};

use crate::extract;
use crate::pack_cmd::{done_json_or_text, flags, out_err, with_log};
use crate::pack_read_cmd::DirFiles;
use crate::Outcome;

pub const UNZIP_HELP: &str = "mzlab-cli file unzip: the mass-spectrometry files of a .zip written to a folder, each checked against its CRC-32.

usage: mzlab-cli file unzip FILE.zip --out DIR [--max-bytes SIZE] [--dry-run] [--force] [--json]

  --out DIR      where the files go, at their paths in the archive (created if missing); an existing file is never replaced without --force (then nothing is written)
  --max-bytes    the most the kept files may inflate to; default 64GiB; K, M, G (KB, MB, GB) are decimal, KiB, MiB, GiB binary. Without it, files that inflate to more than 4 GiB and 250 times their packed size are refused
  --dry-run      list the files that would be written (unzip-run/1) and write nothing
kept: mzML, mzXML (also .gz), mzData, mzMLb, mz5, mzPeak, .raw, .meth, .wiff + .wiff.scan, .imzML + .ibd, .cdf, .lcd, .qgd, .uimf, .mbi, .h5, .iarc, .t2d, .peg, .smp, .uep, .xms, .sms, .itm, .ita, .itmx, .itax, .epos, .pos, .rhit, .mcd, .im, .sac, .icp, .datx, .op, .bin, .jpf, .jsp, .jdx, .jcamp, .spc, .gaml, .animl, .mea (also .gz), .qmp, .FFC + .FFT + .mzcal, .mzDB, .run + .raw + .cal, .gcd, .unt, .u2, .arw, .cmbx, .ch, .uv, .dx (with its .MSScan.bin and .MSPeak.bin), .prm, .dat, .asc, .res, .result, .dxf, .cf, .did, .caf, .scn, .dam, .exp, .lcm, and every file inside a .d or .raw folder; the rest is left out and counted. A result UNICORN exported as a .zip is one run: the archive itself is written as .Result.
refused: a name that leaves the folder, an encrypted entry or a method other than stored and deflate, a bad CRC, too little free disk space (checked first, not on Windows), an entry that inflates beyond its declared size (a bomb).
exit: 0 done; 1 no file mzLab reads in the archive, or over --max-bytes; 2 usage; 3 damaged or unsafe archive; 4 archive not found; 6 an output exists (no --force) or cannot be written";

struct Disk {
    f: File,
}

impl ReadAt for Disk {
    fn read_at(&mut self, off: u64, buf: &mut [u8]) -> Result<(), Error> {
        let io = |e: std::io::Error| Error::new("err.run.input").with("detail", e);
        self.f.seek(SeekFrom::Start(off)).map_err(io)?;
        self.f.read_exact(buf).map_err(io)
    }
}

fn size_of(text: &str) -> Result<u64, String> {
    let t = text.trim();
    let at = t.find(|c: char| !c.is_ascii_digit()).unwrap_or(t.len());
    let (n, unit) = t.split_at(at);
    let n: u64 = n
        .parse()
        .map_err(|_| format!("--max-bytes {text}: a number and a unit, like 8GB"))?;
    let mul: u64 = match unit.to_ascii_lowercase().as_str() {
        "" | "b" => 1,
        "k" | "kb" => 1_000,
        "m" | "mb" => 1_000_000,
        "g" | "gb" => 1_000_000_000,
        "kib" => 1 << 10,
        "mib" => 1 << 20,
        "gib" => 1 << 30,
        _ => {
            return Err(format!(
                "--max-bytes {text}: unit {unit} is not K, M, G, KiB, MiB or GiB"
            ))
        }
    };
    n.checked_mul(mul)
        .ok_or_else(|| "--max-bytes is too large".into())
}

pub fn unzip_run(args: Vec<String>) -> Outcome {
    let json = flags(&args);
    let p = match extract::parse(args, &["--out", "--max-bytes"], &["--dry-run", "--force"]) {
        Ok(Some(p)) => p,
        Ok(None) => return Outcome::ok(format!("{UNZIP_HELP}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    let [zip] = p.pos.as_slice() else {
        return Outcome::fail("file unzip needs one .zip file");
    };
    let Some(out) = p.get("--out").map(PathBuf::from) else {
        return Outcome::fail("file unzip needs --out DIR");
    };
    let max = match p.get("--max-bytes") {
        Some(t) => match size_of(t) {
            Ok(v) => Limit::Asked(v),
            Err(m) => return Outcome::fail(&m),
        },
        None => Limit::Usual(64 << 30),
    };
    let dry = p.flag("--dry-run");
    let mut log = String::new();
    if p.get("--max-bytes").is_none() {
        log.push_str("--max-bytes: 64GiB by default\n");
    }
    let (Ok(f), Ok(meta)) = (File::open(zip), fs::metadata(zip)) else {
        return Outcome::fail_error(&Error::new("err.cli.file").with("path", zip));
    };
    let len = meta.len();
    let mut src = Disk { f };
    let fail = |e: Error, log: String| with_log(Outcome::fail_error(&e), log);
    if !dry && let Err(e) = fs::create_dir_all(&out) {
        return fail(out_err(format!("{}: {e}", out.display())), log);
    }
    let mut sink = DirFiles {
        root: out,
        cur: None,
    };
    let (entries, plan) =
        match zipread::unzip(&mut src, len, zip, &mut sink, max, p.flag("--force"), dry) {
            Ok(v) => v,
            Err(e) => return fail(e, log),
        };
    log.push_str(&format!(
        "{} of {} entries {} ({} bytes), {} left out: not files mzLab reads\n",
        plan.keep.len(),
        entries.len(),
        if dry { "ready" } else { "written" },
        plan.bytes,
        plan.ignored
    ));
    let text = format!(
        "{} files {}\n",
        plan.keep.len(),
        if dry { "ready" } else { "written" }
    );
    with_log(
        Outcome::ok(done_json_or_text(
            json,
            zipread::run_json(&entries, &plan, dry),
            text,
        )),
        log,
    )
}
