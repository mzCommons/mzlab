//! `mzml_rewrite` on real files: `cargo run --release --example mzml_rewrite --features tutte -- OUT FILE...` writes each file again, and says what changed, how
//! long it took and what the validator finds before and after; a second rewrite must give the same bytes.
use std::fs::File;
use std::io::{BufReader, BufWriter, Write};

use mzlab_core::mzml_validate::{validate, Report};
use mzlab_lettori::mzml_rewrite::write;

fn told(r: Report) -> String {
    let mut codes: Vec<String> = Vec::new();
    for p in r.problems.iter() {
        let c = format!("{}:{}", p.severity.as_str(), p.code);
        if !codes.contains(&c) {
            codes.push(c);
        }
    }
    format!("{} errors {} warnings {codes:?}", r.errors(), r.warnings())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let out = args.next().ok_or("OUT FILE...")?;
    for f in args {
        let mut src = File::open(&f)?;
        let size = src.metadata()?.len();
        let to = format!("{out}/{}.mzML", std::process::id());
        let mut w = BufWriter::with_capacity(1 << 20, File::create(&to)?);
        let t = std::time::Instant::now();
        let r = write(&mut src, size, &mut w, &mut |_| {});
        w.flush()?;
        let secs = t.elapsed().as_secs_f64();
        match r {
            Err(e) => println!("{f}\n  refused {e}"),
            Ok(s) => {
                let mut again = Vec::new();
                let mut made = File::open(&to)?;
                write(&mut made, s.bytes, &mut again, &mut |_| {})?;
                let same = again == std::fs::read(&to)?;
                let before = told(validate(BufReader::new(File::open(&f)?))?);
                let after = told(validate(&again[..])?);
                println!("{f}\n  {s:?} {secs:.2} s same again: {same}\n  before {before}\n  after  {after}");
            }
        }
        std::fs::remove_file(&to)?;
    }
    Ok(())
}
