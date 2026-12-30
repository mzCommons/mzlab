//! Writes the seeds of the fuzz targets of the readers modules (`semi.sh` of tests/fuzz/): the synthetic runs of the reader tests, and the SCIEX pairs of a folder.
//! A test tool: it never enters a `.wasm`.
//!   fuzz_seeds CORPUS PAIRS     PAIRS: a folder of `NAME.wiff` with `NAME.wiff.scan`
use std::path::Path;

#[path = "../../mzlab-core/tests/agilent_synth/mod.rs"]
mod agilent_synth;
#[path = "../tests/common/mod.rs"]
mod common;
#[path = "../tests/common_axima/mod.rs"]
mod common_axima;
#[path = "../tests/common_baf/mod.rs"]
mod common_baf;
#[path = "../tests/common_element/mod.rs"]
mod common_element;
#[path = "../tests/common_exchange/mod.rs"]
mod common_exchange;
#[path = "../tests/common_fastflight/mod.rs"]
mod common_fastflight;
#[path = "../tests/common_flex/mod.rs"]
mod common_flex;
#[path = "../tests/common_ftms/mod.rs"]
mod common_ftms;
#[path = "../tests/common_iarc/mod.rs"]
mod common_iarc;
#[path = "../tests/common_ims/mod.rs"]
mod common_ims;
#[path = "../tests/common_imzml/mod.rs"]
mod common_imzml;
#[path = "../tests/common_iontof/mod.rs"]
mod common_iontof;
#[path = "../tests/common_isodat/mod.rs"]
mod common_isodat;
#[path = "../tests/common_jcamp/mod.rs"]
mod common_jcamp;
#[path = "../tests/common_leco/mod.rs"]
mod common_leco;
#[path = "../tests/common_peak_text/mod.rs"]
mod common_peak_text;
#[path = "../tests/common_rare/mod.rs"]
mod common_rare;
#[path = "../tests/common_seeds/mod.rs"]
mod common_seeds;
#[path = "../tests/common_sqlite/mod.rs"]
mod common_sqlite;
#[path = "../tests/common_t2d/mod.rs"]
mod common_t2d;
#[path = "../tests/common_thermo_multi_uv/mod.rs"]
mod common_thermo_multi_uv;
#[path = "../tests/common_traces/mod.rs"]
mod common_traces;
#[path = "../tests/common_uep/mod.rs"]
mod common_uep;
#[path = "../tests/common_uimf/mod.rs"]
mod common_uimf;
#[path = "../tests/common_waters/mod.rs"]
mod common_waters;
#[path = "../tests/common_xms/mod.rs"]
mod common_xms;
#[path = "../tests/common_yep/mod.rs"]
mod common_yep;
#[path = "../../../tests/fuzz/ingressi_lettori.rs"]
#[allow(dead_code)]
mod ingressi_lettori;

/// libFuzzer takes the largest seed as the length of its inputs: a pair above this would slow down every run of the target.
const LARGEST_PAIR: usize = 64 << 10;

fn main() {
    let mut a = std::env::args().skip(1);
    let (Some(corpus), Some(pairs)) = (a.next(), a.next()) else {
        panic!("usage: fuzz_seeds CORPUS PAIRS");
    };
    let write = |family: &str, name: &str, b: &[u8]| {
        let d = Path::new(&corpus).join(format!("lettori_{family}"));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join(name), b).unwrap();
    };
    for (family, name, b) in common_seeds::all() {
        write(family, name, &b);
    }
    for e in std::fs::read_dir(&pairs).unwrap().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let scan = e.path().with_file_name(format!("{name}.scan"));
        if !name.ends_with(".wiff") || !scan.is_file() {
            continue;
        }
        let files = [(e.path(), "x.wiff"), (scan, "x.wiff.scan")]
            .map(|(p, n)| (n.to_string(), std::fs::read(p).unwrap()));
        let b = ingressi_lettori::pack(ingressi_lettori::SCIEX, &files);
        if b.len() <= LARGEST_PAIR {
            write("sciex", &name, &b);
        }
    }
}
