//! The optical detector (DAD) in the desktop engine: the ops `lr_pda`, `lr_pda_map`, `lr_pda_spectrum`, `lr_pda_wavelength` and `lr_pda_propose` answer, for a demo mzML with the
//! matrix and for a synthetic `.wiff` + `.wiff.scan` pair with a DAD, the very strings of the routes of `mzlab-core` that the wasm engine runs on the same file.
//! The pair is written by `tools/wiff_riferimento.py` (no binary in the repository); the wiff cases are skipped when python3 is not there.
#[path = "shared/answer.rs"]
mod answer;

use answer::text;
use mzlab_core::idxread::ReadAt;
use mzlab_core::mzmlhead::Mzml;
use mzlab_core::readers::{FileSet, Limits, Member, Reader};
use mzlab_core::{itemroutes, readers_mzml};
use mzlab_desktop::State;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const PEAK_NM: f64 = 260.0;
const PEAK_RT: f64 = 1.0;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// `uv.wiff` (DAD with a peak at 260 nm, 1.0 min) and `plain.wiff` (no detector) in `dir`; false when python3 cannot write them.
fn write_pairs(dir: &Path) -> bool {
    let script = r#"
import sys, math
sys.path.insert(0, sys.argv[1] + "/tools")
from pathlib import Path
import wiff_riferimento as wr
out = Path(sys.argv[2])
blocks = [("scan", [(100 + 7 * j, 50 + k + (500 if j == 5 else 0)) for j in range(12)], 1000.0 * k, 50.0 + k) for k in range(40)]
ts = [0.05 * k for k in range(40)]
rows = [[10 + 400 * math.exp(-((j - 60) / 12) ** 2) * math.exp(-((t - 1.0) / 0.2) ** 2) for j in range(201)] for t in ts]
meth = {"Experiment0/ExperimentHeader": wr.header(15, 30.0)}
w = wr.Writer(); w.sample(1, blocks, meth, dad=(ts, 200.0, 1.0, rows)); w.save(out, "uv")
w = wr.Writer(); w.sample(1, blocks, meth); w.save(out, "plain")
"#;
    std::process::Command::new("python3")
        .args(["-I", "-c", script])
        .arg(root())
        .arg(dir)
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn state(dir: &Path) -> State {
    let st = State::new();
    st.set_data_folder(dir.join("app"));
    st.set_index_folder(dir.join("idx")).unwrap();
    st
}

/// What the routes read for a native sample: its `guscio` and its reader, as `Src::Nat` of the engines.
struct Shell {
    g: Vec<u8>,
    l: Box<dyn Reader>,
}

impl ReadAt for Shell {
    fn read_at(&mut self, off: u64, buf: &mut [u8]) -> mzlab_core::Result<()> {
        self.g.read_at(off, buf)
    }
    fn reader(&mut self) -> Option<(&mut dyn Reader, usize)> {
        Some((&mut *self.l, 0))
    }
}

/// The mzML of the sample 0 of a `.wiff` pair, opened as the wasm engine does.
fn reference_wiff(wiff: &Path) -> Mzml<Shell> {
    let member = |name: &str, p: PathBuf| {
        let bytes = std::fs::read(p).unwrap();
        Member {
            name: name.to_string(),
            dim: bytes.len() as u64,
            data: Box::new(bytes),
            sha1: None,
        }
    };
    let n = wiff.file_name().unwrap().to_str().unwrap();
    let mut scan = wiff.as_os_str().to_owned();
    scan.push(".scan");
    let set = FileSet {
        members: vec![
            member(n, wiff.to_path_buf()),
            member(&format!("{n}.scan"), scan.into()),
        ],
    };
    let mut l = mzlab_lettori::open(set, &Limits::desktop()).unwrap();
    let g = readers_mzml::guscio(&mut *l, 0).unwrap();
    let size = g.len() as u64;
    Mzml::new(Shell { g, l }, size)
}

fn register_wiff(st: &State, wiff: &Path) -> String {
    register_wiff_as(st, wiff, false)
}

/// `centroid` is the attach flag: true wraps the reader in `Centroidato`.
fn register_wiff_as(st: &State, wiff: &Path, centroid: bool) -> String {
    let n = wiff.file_name().unwrap().to_str().unwrap().to_string();
    let scan = PathBuf::from(format!("{}.scan", wiff.display()));
    let mut members = Vec::new();
    for (name, p) in [(n.clone(), wiff.to_path_buf()), (format!("{n}.scan"), scan)] {
        let (fid, _) = st.pick(p).unwrap();
        members.push(json!({"name": name, "fid": fid}));
    }
    let nat = json!({"key": n, "c": 0, "id": 0, "centroid": centroid, "members": members});
    st.rpc("lr_put", &json!({"name": n, "nat": nat}), &[])
        .unwrap();
    st.rpc("lr_index", &json!({"name": n}), &[]).unwrap();
    n
}

const FIT: (&str, f64, bool) = ("fit", 0.1, false);

type Pair = (&'static str, Result<String, String>, Result<String, String>);

/// The file minus itself shifted by 0.1 min and scaled by a fit, through `lr_pda_sub` and through the core route: the report is part of the answer.
fn sub_answers<R: ReadAt>(st: &State, name: &str, m: &mut Mzml<R>) -> Vec<Pair> {
    let e = |r: mzlab_core::Result<String>| r.map_err(|e| e.key.to_string());
    let me = itemroutes::pda_dad(m);
    let mut core = |view: &str, a: f64, b: f64, (scale, shift, auto): (&str, f64, bool)| {
        let (o, v) = itemroutes::pda_sub_args(view, a, b, scale, shift, auto).unwrap();
        match &me {
            Ok(d) => e(itemroutes::pda_subtract(m, d, &o, v)),
            Err(x) => Err(x.key.to_string()),
        }
    };
    let app = |view: &str, a: f64, b: f64| {
        let p = json!({"name": name, "ref": name, "view": view, "a": a, "b": b, "scale": "fit", "shift": 0.1});
        st.rpc("lr_pda_sub", &p, &[])
            .map(text)
            .map_err(|e| e.key.to_string())
    };
    let (lo, hi) = (PEAK_NM - 2.0, PEAK_NM + 2.0);
    // the shift estimated from the two runs (`auto`), with the window of the spectrum
    let auto_app = st
        .rpc("lr_pda_sub", &json!({"name": name, "ref": name, "view": "spectrum", "a": 0.9, "b": 1.1, "scale": "none", "shift": 0, "auto": true}), &[])
        .map(text)
        .map_err(|e| e.key.to_string());
    vec![
        (
            "subtracted spectrum with the shift estimated",
            auto_app,
            core("spectrum", 0.9, 1.1, ("none", 0.0, true)),
        ),
        (
            "subtracted map",
            app("map", 0.0, 0.0),
            core("map", 0.0, 0.0, FIT),
        ),
        (
            "subtracted spectrum",
            app("spectrum", 0.9, 1.1),
            core("spectrum", 0.9, 1.1, FIT),
        ),
        (
            "subtracted trace",
            app("trace", lo, hi),
            core("trace", lo, hi, FIT),
        ),
    ]
}

/// The four routes of the detector through `State::rpc`, each as `(desktop, core)`; the spectrum twice (one time, an interval).
fn answers<R: ReadAt>(st: &State, name: &str, m: &mut Mzml<R>) -> Vec<Pair> {
    let nat = |op: &str, p: Value| st.rpc(op, &p, &[]).map(text).map_err(|e| e.key.to_string());
    let chroms = m.chromatograms(0).unwrap();
    let e = |r: mzlab_core::Result<String>| r.map_err(|e| e.key.to_string());
    let mut v = sub_answers(st, name, m);
    v.extend(vec![
        (
            "map",
            nat("lr_pda_map", json!({"name": name})),
            e(itemroutes::pda_map(m)),
        ),
        (
            "spectrum at a time",
            nat(
                "lr_pda_spectrum",
                json!({"name": name, "rt0": PEAK_RT, "rt1": PEAK_RT}),
            ),
            e(itemroutes::pda_spectrum(m, PEAK_RT, PEAK_RT)),
        ),
        (
            "spectrum over an interval",
            nat(
                "lr_pda_spectrum",
                json!({"name": name, "rt0": 0.9, "rt1": 1.1}),
            ),
            e(itemroutes::pda_spectrum(m, 0.9, 1.1)),
        ),
        (
            "wavelength trace",
            nat(
                "lr_pda_wavelength",
                json!({"name": name, "nm0": PEAK_NM - 2.0, "nm1": PEAK_NM + 2.0}),
            ),
            e(itemroutes::pda_wavelength(m, PEAK_NM - 2.0, PEAK_NM + 2.0)),
        ),
        (
            "trace",
            nat("lr_pda", json!({"name": name})),
            e(itemroutes::pda_trace(m, &chroms)),
        ),
        (
            "proposed band",
            nat("lr_pda_propose", json!({"name": name})),
            e(itemroutes::pda_propose(m, f64::NAN, f64::NAN)),
        ),
        (
            "proposed band in a window",
            nat(
                "lr_pda_propose",
                json!({"name": name, "rt0": 0.9, "rt1": 1.1}),
            ),
            e(itemroutes::pda_propose(m, 0.9, 1.1)),
        ),
    ]);
    v
}

#[test]
fn a_demo_mzml_with_the_matrix_answers_as_the_core() {
    let ex = root().join("mzlab/web/esempi/FullScan-10min.mzML");
    let dir = tempfile::tempdir().unwrap();
    let st = state(dir.path());
    let (id, _) = st.pick(ex.clone()).unwrap();
    let name = "FullScan-10min.mzML";
    st.rpc("lr_put", &json!({"name": name, "fid": id}), &[])
        .unwrap();
    st.rpc("lr_index", &json!({"name": name}), &[]).unwrap();
    let size = std::fs::metadata(&ex).unwrap().len();
    let mut m = Mzml::new(std::fs::File::open(&ex).unwrap(), size);
    for (what, got, want) in answers(&st, name, &mut m) {
        assert!(want.is_ok(), "{what}: the demo has the matrix: {want:?}");
        assert_eq!(got, want, "{what}");
    }
}

#[test]
fn a_wiff_with_a_dad_answers_as_the_core_with_the_peak_at_260_nm() {
    let dir = tempfile::tempdir().unwrap();
    if !write_pairs(dir.path()) {
        eprintln!("SKIP: python3 cannot write the synthetic .wiff pair");
        return;
    }
    let st = state(dir.path());
    let name = register_wiff(&st, &dir.path().join("uv.wiff"));
    let mut m = reference_wiff(&dir.path().join("uv.wiff"));
    for (what, got, want) in answers(&st, &name, &mut m) {
        assert!(
            want.is_ok(),
            "{what}: the wiff has the detector: core {want:?}, desktop {got:?}"
        );
        assert_eq!(got, want, "{what}");
    }
    let spec: Value = serde_json::from_str(&text(
        st.rpc(
            "lr_pda_spectrum",
            &json!({"name": name, "rt0": PEAK_RT, "rt1": PEAK_RT}),
            &[],
        )
        .unwrap(),
    ))
    .unwrap();
    let col = |k: &str| {
        spec[k]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap())
            .collect::<Vec<_>>()
    };
    let (nm, mau) = (col("nm"), col("mau"));
    let top = (0..mau.len())
        .max_by(|&a, &b| mau[a].total_cmp(&mau[b]))
        .unwrap();
    assert_eq!(
        nm[top], PEAK_NM,
        "the UV spectrum at the peak has its maximum at 260 nm"
    );
    let band: Value = serde_json::from_str(&text(
        st.rpc("lr_pda_propose", &json!({"name": name}), &[])
            .unwrap(),
    ))
    .unwrap();
    assert_eq!(
        (band["nm"].as_f64(), band["bw"].as_f64()),
        (Some(PEAK_NM), Some(4.0)),
        "the proposed XWC band is 260 ± 2 nm: {band}"
    );
}

#[test]
fn a_wiff_attached_with_centroids_keeps_its_dad_map() {
    let dir = tempfile::tempdir().unwrap();
    if !write_pairs(dir.path()) {
        eprintln!("SKIP: python3 cannot write the synthetic .wiff pair");
        return;
    }
    let st = state(dir.path());
    let wiff = dir.path().join("uv.wiff");
    let plain = register_wiff_as(&st, &wiff, false);
    let want = text(st.rpc("lr_pda_map", &json!({"name": plain}), &[]).unwrap());
    // A second key so both attachments live side by side.
    let copy = dir.path().join("uv2.wiff");
    std::fs::copy(&wiff, &copy).unwrap();
    std::fs::copy(
        format!("{}.scan", wiff.display()),
        format!("{}.scan", copy.display()),
    )
    .unwrap();
    let cen = register_wiff_as(&st, &copy, true);
    let got = text(st.rpc("lr_pda_map", &json!({"name": cen}), &[]).unwrap());
    assert_eq!(got, want, "centroiding must not hide the DAD map");
}

#[test]
fn a_wiff_without_a_dad_has_no_pda_in_the_desktop_and_in_the_core() {
    let dir = tempfile::tempdir().unwrap();
    if !write_pairs(dir.path()) {
        eprintln!("SKIP: python3 cannot write the synthetic .wiff pair");
        return;
    }
    let st = state(dir.path());
    let name = register_wiff(&st, &dir.path().join("plain.wiff"));
    let mut m = reference_wiff(&dir.path().join("plain.wiff"));
    for (what, got, want) in answers(&st, &name, &mut m) {
        if what == "trace" {
            assert_eq!(got, want, "{what}: an empty trace in both");
        } else {
            assert_eq!(want, Err("err.pda.none".to_string()), "{what}");
            assert_eq!(got, want, "{what}");
        }
    }
}

/// `dadmrm.wiff` and `dadsim.wiff` (no scans, a DAD with bands at 274 and 230 nm) and their `dadmrm.json` in `dir`, by `tools/wiff_dad_mrm.py`.
fn write_no_scan_pairs(dir: &Path) -> Option<Value> {
    let ok = std::process::Command::new("python3")
        .arg("-I")
        .arg(root().join("tools/wiff_dad_mrm.py"))
        .arg(dir)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    ok.then(|| {
        serde_json::from_str(&std::fs::read_to_string(dir.join("dadmrm.json")).unwrap()).unwrap()
    })
}

fn max_of(json: &str) -> f64 {
    let v: Value = serde_json::from_str(json).unwrap();
    v["y"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_f64)
        .fold(f64::MIN, f64::max)
}

/// An MRM or SIM file has no scans: its `api/chrom?kind=pda&mz0&mz1` must be the wavelength trace of the DAD (op `lr_pda_wavelength`, the bytes of
/// `pda_wavelength`), never `mrm_chrom`, which knows only the chromatograms of the mzML and answers the TWC for `pda` whatever the wavelengths.
#[test]
fn a_file_with_no_scans_and_a_dad_answers_the_wavelength_trace_not_the_twc() {
    let dir = tempfile::tempdir().unwrap();
    let Some(want) = write_no_scan_pairs(dir.path()) else {
        eprintln!("SKIP: python3 cannot write the synthetic .wiff pairs");
        return;
    };
    let st = state(dir.path());
    for file in ["dadmrm.wiff", "dadsim.wiff"] {
        let name = register_wiff(&st, &dir.path().join(file));
        let mut m = reference_wiff(&dir.path().join(file));
        let chroms = m.chromatograms(0).unwrap();
        for band in ["a", "b"] {
            let (nm0, nm1) = (
                want[band]["nm0"].as_f64().unwrap(),
                want[band]["nm1"].as_f64().unwrap(),
            );
            let got = text(
                st.rpc(
                    "lr_pda_wavelength",
                    &json!({"name": name, "nm0": nm0, "nm1": nm1}),
                    &[],
                )
                .unwrap(),
            );
            assert_eq!(
                got,
                itemroutes::pda_wavelength(&mut m, nm0, nm1).unwrap(),
                "{file} {band}: desktop and core"
            );
            let v: Value = serde_json::from_str(&got).unwrap();
            assert_eq!(
                (v["nm0"].as_f64(), v["nm1"].as_f64()),
                (Some(nm0), Some(nm1)),
                "{file} {band}: the band answered"
            );
            let top = want[band]["max"].as_f64().unwrap();
            assert!(
                (max_of(&got) - top).abs() < 0.01 * top,
                "{file} {band}: max {} vs {top}",
                max_of(&got)
            );
            let twc = itemroutes::mrm_chrom(&mut m, &chroms, "pda").unwrap();
            assert!(
                max_of(&twc) > 10.0 * max_of(&got),
                "{file} {band}: mrm_chrom answers the TWC, not the band"
            );
        }
        let twc = text(st.rpc("lr_pda", &json!({"name": name}), &[]).unwrap());
        assert_eq!(
            twc,
            itemroutes::pda_trace(&mut m, &chroms).unwrap(),
            "{file}: the TWC, desktop and core"
        );
    }
}

/// Three optical spectra among the scans and no total trace, as msconvert writes them: the app and the CLI give the same trace, the sum of each one.
#[test]
fn uv_spectra_without_a_total_trace_give_their_sum_in_the_app_and_the_cli() {
    use base64::Engine;
    let array = |term: &str, v: [f64; 3]| {
        let raw: Vec<u8> = v.iter().flat_map(|x| x.to_le_bytes()).collect();
        let b = base64::engine::general_purpose::STANDARD.encode(raw);
        format!("<binaryDataArray encodedLength=\"32\"><cvParam accession=\"MS:1000523\" name=\"64-bit float\"/><cvParam accession=\"{term}\" name=\"x\"/><binary>{b}</binary></binaryDataArray>")
    };
    let spectrum = |i: usize, term: &str, arrays: String| {
        format!("<spectrum index=\"{i}\" id=\"scan={}\" defaultArrayLength=\"3\">{term}<scanList count=\"1\"><scan><cvParam accession=\"MS:1000016\" name=\"scan start time\" value=\"{}\" unitName=\"minute\"/></scan></scanList><binaryDataArrayList count=\"2\">{arrays}</binaryDataArrayList></spectrum>", i + 1, i as f64 * 0.5)
    };
    let mut list = String::new();
    for i in 0..3 {
        let mz = array("MS:1000514", [100.0, 150.0, 200.0]) + &array("MS:1000515", [1.0; 3]);
        let ms = "<cvParam accession=\"MS:1000511\" name=\"ms level\" value=\"1\"/>";
        list += &spectrum(2 * i, ms, mz);
        let row = [1.0, 2.0 + i as f64, 4.0];
        let uv = array("MS:1000617", [250.0, 254.0, 258.0]) + &array("MS:1000515", row);
        let term =
            "<cvParam accession=\"MS:1000804\" name=\"electromagnetic radiation spectrum\"/>";
        list += &spectrum(2 * i + 1, term, uv);
    }
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("uvs.mzML");
    std::fs::write(&file, format!("<?xml version=\"1.0\"?><mzML xmlns=\"http://psi.hupo.org/ms/mzml\" version=\"1.1.0\"><run id=\"r\"><spectrumList count=\"6\">{list}</spectrumList></run></mzML>")).unwrap();
    let st = state(dir.path());
    let (id, _) = st.pick(file.clone()).unwrap();
    st.rpc("lr_put", &json!({"name": "uvs.mzML", "fid": id}), &[])
        .unwrap();
    st.rpc("lr_index", &json!({"name": "uvs.mzML"}), &[])
        .unwrap();
    let app = text(st.rpc("lr_pda", &json!({"name": "uvs.mzML"}), &[]).unwrap());
    let app: Value = serde_json::from_str(&app).unwrap();
    assert_eq!(app, json!({"rt": [0.5, 1.5, 2.5], "y": [7, 8, 9]}));
    let args = ["trace", "chrom", &file.to_string_lossy(), "--id", "uv:twc"].map(String::from);
    let cli = mzlab_cli::execute(&args);
    let cli: Value = serde_json::from_slice(&cli.stdout).unwrap();
    assert_eq!(
        cli["points"],
        json!([[0.5, 7], [1.5, 8], [2.5, 9]]),
        "{cli}"
    );
}
