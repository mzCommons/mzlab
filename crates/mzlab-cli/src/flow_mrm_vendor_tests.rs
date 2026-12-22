//! `features.mrm@1` through `flow run` on datasets only the readers open: a SCIEX `.wiff` with its `.wiff.scan` (invented, from the encoders of `tools/`) gives the
//! table of its mzML, sample by sample; what the reader lost is a warning; a file with no transition has its own error.

use std::path::{Path, PathBuf};

use mzlab_core::error::Result;

/// The m/z, Q3, areas and cell states of a table.
type Cells = (Vec<f64>, Vec<f64>, Vec<f64>, Vec<u8>);

/// Two samples of one MRM method (invented): `v.wiff` with its `.wiff.scan`, written by the encoder of `tools/wiff_riferimento.py`.
pub(crate) const VENDOR: &str = "
import math, sys
sys.path.insert(0, sys.argv[1])
import wiff_riferimento as w
trs = [(300.1, 100.1, 50.0, 'a', 30.0, 10.0, 20.0, 5.0), (310.2, 120.3, 50.0, 'b', 30.0, 10.0, 20.0, 5.0)]
method = {'Experiment0/ExperimentHeader': w.header(4, 0.0), 'Experiment0/MassRangeEx/MassRangeEx': w.mrm_method(trs),
          'Experiment0/IonSourceParamsTable/Parameter0/ParameterData': w.ion_spray(5500.0)}
wr = w.Writer()
for n, peaks in ((1, ((3.0, 9e3), (5.0, 4e3))), (2, ((3.05, 5e3), (5.0, 0.0)))):
    rows = []
    for k in range(480):
        t = k / 60
        v = [round(20 + k * 7 % 5 + h * math.exp(-0.5 * ((t - rt) / 0.08) ** 2), 1) for rt, h in peaks]
        rows.append(('mrm', v, 1000.0 * k, sum(v)))
    wr.sample(n, rows, method)
from pathlib import Path
wr.save(Path(sys.argv[2]), 'v')
";

/// `features.mrm` over `inputs` (name, type) of the folder `d`: its cells and the record.
fn table_of(d: &Path, inputs: &[&str], ty: &str) -> Result<(Cells, String)> {
    let list =
        |f: &dyn Fn(&str) -> String| inputs.iter().map(|n| f(n)).collect::<Vec<_>>().join(",");
    let plan = format!(
        r#"{{"format":"mzflow/2","inputs":[{}],"steps":[{{"id":"m","step":"features.mrm@1","in":{{"source":[{}]}}}}]}}"#,
        list(&|n| format!(r#"{{"name":"{n}","type":"{ty}"}}"#)),
        list(&|n| format!(r#""file:{n}""#)),
    );
    let work = d.join("work");
    std::fs::create_dir_all(&work).unwrap();
    let ran = crate::flow::run_plan(plan.as_bytes(), d, &work, 1, None);
    let t = std::fs::read(work.join("m.mzfeat")).unwrap_or_default();
    std::fs::remove_dir_all(&work).unwrap();
    let (_, prov) = ran?;
    if t.is_empty() {
        return Ok((Default::default(), prov));
    }
    let t = mzlab_feat::store::read_table(&t).unwrap().0;
    Ok(((t.mz, t.q3, t.area, t.state), prov))
}

/// An empty folder with what `python3 ARGS FOLDER` writes; None (told) where python3 is missing.
pub(crate) fn made(tag: &str, args: &[&str]) -> Option<PathBuf> {
    let d = std::env::temp_dir().join(format!("mzlab_cli_mrm_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let o = std::process::Command::new("python3")
        .args(args)
        .arg(&d)
        .output();
    if o.is_ok_and(|o| o.status.success()) {
        return Some(d);
    }
    assert!(
        std::env::var("MZLAB_GOLDEN_STRICT").is_err(),
        "python3 not available"
    );
    eprintln!("SKIP features.mrm on a .wiff: python3 not available");
    None
}

pub(crate) const TOOLS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tools");

/// Writes the sample `id` of `v.wiff` in `d` as `sID.mzML`.
pub(crate) fn to_mzml(d: &Path, id: u32) {
    let (from, label) = (d.join("v.wiff"), format!("v.wiff@{id}"));
    let to = d.join(format!("s{id}.mzML"));
    crate::flow_base::write_mzml(
        &from,
        Some(&label),
        &to,
        Default::default(),
        Default::default(),
    )
    .unwrap();
}

#[test]
fn a_vendor_file_gives_the_table_of_its_mzml() {
    let Some(d) = made("wiff", &["-c", VENDOR, TOOLS]) else {
        return;
    };
    to_mzml(&d, 1);
    to_mzml(&d, 2);
    let (v, prov) = table_of(&d, &["v.wiff@1", "v.wiff@2"], "raw").unwrap();
    assert_eq!((v.0.len(), v.2.len()), (2, 4));
    assert!(!prov.contains("warn."), "{prov}");
    assert_eq!(v, table_of(&d, &["s1.mzML", "s2.mzML"], "mzml").unwrap().0);
    // a compressed mzML goes through the same reader
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    std::io::Write::write_all(&mut gz, &std::fs::read(d.join("s1.mzML")).unwrap()).unwrap();
    std::fs::write(d.join("s1.mzML.gz"), gz.finish().unwrap()).unwrap();
    assert_eq!(
        v,
        table_of(&d, &["s1.mzML.gz", "v.wiff@2"], "raw").unwrap().0
    );
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn what_the_reader_lost_is_a_warning() {
    let Some(d) = made("cut", &["-c", VENDOR, TOOLS]) else {
        return;
    };
    let scan = d.join("v.wiff.scan");
    let all = std::fs::read(&scan).unwrap();
    std::fs::write(&scan, &all[..all.len() * 9 / 10]).unwrap();
    let (cells, prov) = table_of(&d, &["v.wiff@1", "v.wiff@2"], "raw").unwrap();
    assert_eq!(cells.0.len(), 2);
    assert!(prov.contains("warn.flow.mrm.cut"), "{prov}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_vendor_file_with_no_transition_says_so() {
    let Some(d) = made("sim", &[&format!("{TOOLS}/wiff_sim.py")]) else {
        return;
    };
    let said = match table_of(&d, &["sim.wiff"], "raw") {
        Ok((_, prov)) => prov,
        Err(e) => e.key.to_string(),
    };
    assert!(said.contains("err.flow.mrm.noTransitions"), "{said}");
    let _ = std::fs::remove_dir_all(&d);
}
