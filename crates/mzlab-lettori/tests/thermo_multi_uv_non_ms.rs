#![cfg(feature = "thermo")]
//! Multi-UV (`UV_VIS_1`, `UV_VIS_2`), multi-pressure (`Pump_A`, `Pump_B`), and 0-MS non-MS Thermo `.raw` files
//! (`#4932`): native `RawReader`, `open_bare`, `ExternalReader` + WASM `Sessions` parity, indexed mzML conversion &
//! validation, `.mzidx` + `lr::open_items` + `Channels::da` + `channels_uv::trace`. Pure-Rust synthetic `.raw` only.
#![allow(clippy::indexing_slicing, clippy::unwrap_used)]

use std::io::Cursor;

use mzlab_core::channels::Channels;
use mzlab_core::channels_uv;
use mzlab_core::idxread::Index;
use mzlab_core::lr::{self, Sample};
use mzlab_core::mzidx;
use mzlab_core::mzml::ChromKind;
use mzlab_core::mzmlhead::Mzml;
use mzlab_core::mzmlwrite::Options;
use mzlab_core::readers::{FileSet, Limits, Member, Reader};
use mzlab_core::readers_mzml::{self, Conversion};
use mzlab_core::upload;
use mzlab_lettori_wasm::session::Sessions;
use mzlab_wasm::external::{ExternalReader, Module};
use opentfraw::RawFileReader;

mod common_thermo_multi_uv;
use common_thermo_multi_uv::{build_raw, AnalogSpec};

struct ViaSession {
    s: Sessions,
    h: u32,
}

#[rustfmt::skip]
impl Module for ViaSession {
    fn samples(&mut self) -> mzlab_core::Result<String> { self.s.samples(self.h) }
    fn protocol(&mut self) -> mzlab_core::Result<u32> { Ok(mzlab_core::transport::PROTOCOLLO) }
    fn index(&mut self, c: usize) -> mzlab_core::Result<Vec<u8>> { self.s.index(self.h, c) }
    fn scan(&mut self, c: usize, k: usize) -> mzlab_core::Result<Vec<u8>> { self.s.scan(self.h, c, k) }
    fn scan_extra(&mut self, c: usize, k: usize) -> mzlab_core::Result<Vec<u8>> { self.s.scan_extra(self.h, c, k) }
    fn row_extra(&mut self, c: usize, k: usize) -> mzlab_core::Result<Vec<u8>> { self.s.row_extra(self.h, c, k) }
    fn scan_header(&mut self, c: usize, k: usize) -> mzlab_core::Result<String> { self.s.scan_header(self.h, c, k) }
    fn chromatograms(&mut self, c: usize) -> mzlab_core::Result<String> { self.s.chromatograms(self.h, c) }
    fn chromatogram(&mut self, c: usize, id: &str) -> mzlab_core::Result<String> { self.s.chromatogram(self.h, c, id) }
    fn method(&mut self, c: usize) -> mzlab_core::Result<String> { self.s.method(self.h, c) }
    fn file_header(&mut self, c: usize) -> mzlab_core::Result<String> { self.s.file_header(self.h, c) }
}

fn set(name: &str, b: Vec<u8>) -> FileSet {
    FileSet {
        members: vec![Member {
            name: name.into(),
            dim: b.len() as u64,
            data: Box::new(b),
            sha1: None,
        }],
    }
}

fn open_ext(name: &str, b: Vec<u8>) -> Box<dyn Reader> {
    let mut sess = Sessions::default();
    let h = sess.insert(mzlab_lettori::open_bare(set(name, b), &Limits::sito()).unwrap());
    Box::new(ExternalReader::new(ViaSession { s: sess, h }).unwrap())
}

fn check_parity(name: &str, raw: &[u8]) {
    let mut nat = mzlab_lettori::open(set(name, raw.to_vec()), &Limits::sito()).unwrap();
    let mut bare = mzlab_lettori::open_bare(set(name, raw.to_vec()), &Limits::sito()).unwrap();
    let mut ext = open_ext(name, raw.to_vec());
    let list_n = nat.chromatograms(0).unwrap();
    assert_eq!(list_n, bare.chromatograms(0).unwrap());
    assert_eq!(list_n, ext.chromatograms(0).unwrap());
    for c in &list_n {
        let tn = nat.chromatogram(0, &c.id).unwrap();
        let tb = bare.chromatogram(0, &c.id).unwrap();
        let te = ext.chromatogram(0, &c.id).unwrap();
        assert_eq!(tn.kind, tb.kind, "{}", c.id);
        assert_eq!(tn.kind, te.kind, "{}", c.id);
        assert_eq!(tn.unit, tb.unit, "{}", c.id);
        assert_eq!(tn.unit, te.unit, "{}", c.id);
        assert_eq!(tn.time, tb.time, "{}", c.id);
        assert_eq!(tn.time, te.time, "{}", c.id);
        assert_eq!(tn.intensity, tb.intensity, "{}", c.id);
        assert_eq!(tn.intensity, te.intensity, "{}", c.id);
    }
}

fn open_channels_and_items(
    name: &str,
    raw: &[u8],
) -> (
    serde_json::Value,
    serde_json::Value,
    Vec<mzlab_core::mzmlhead::Chrom>,
    Mzml<Vec<u8>>,
) {
    let mut fs = set(name, raw.to_vec());
    let members = upload::impronte(&mut fs).unwrap();
    let mut r = mzlab_lettori::open(fs, &Limits::desktop()).unwrap();
    let prep = upload::prepare_reader(&mut *r, 0, &members, name).unwrap();
    let mut idx_cur = Cursor::new(Vec::new());
    mzidx::build_reader(&prep.table, &mut *r, 0, &mut idx_cur, 16 << 20).unwrap();
    let idx_bytes = idx_cur.into_inner();
    let mut idx = Index::open(idx_bytes.clone(), idx_bytes.len() as u64).unwrap();
    let shell = readers_mzml::guscio(&mut *r, 0).unwrap();
    let shell_len = shell.len() as u64;
    let mut mz = Mzml::new(shell, shell_len);
    let items = lr::open_items(&mut idx, &mut mz, name, &Sample::default()).unwrap();
    assert_eq!(items.len(), 1);
    let item_info: serde_json::Value = serde_json::from_str(&items[0].info).unwrap();
    let end = idx.scans.last().map_or(0, |s| s.end);
    let chroms = idx.layout.chromatograms(&mut mz, end).unwrap();
    let facts = idx
        .layout
        .facts(&mut mz, end, chroms.len() as i64, idx.scans.is_empty())
        .unwrap();
    let ch = Channels::da(&idx.scans, &chroms, &facts, name);
    let ch_json: serde_json::Value = serde_json::from_str(&ch.json()).unwrap();
    (item_info, ch_json, chroms.to_vec(), mz)
}

fn nums(v: &serde_json::Value) -> Vec<f64> {
    v["y"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_f64().unwrap())
        .collect()
}

fn multi_uv_pressure_raw() -> Vec<u8> {
    build_raw(
        3,
        &[
            AnalogSpec {
                name: "UV_VIS_1",
                unit: "mAU",
                stride_16: true,
                points: &[(0.1, 10.0), (0.5, 42.0), (1.0, 15.0)],
            },
            AnalogSpec {
                name: "UV_VIS_2",
                unit: "mAU",
                stride_16: true,
                points: &[(0.2, 5.0), (0.6, 88.0), (1.1, 12.0)],
            },
            AnalogSpec {
                name: "Pump_A",
                unit: "bar",
                stride_16: false,
                points: &[(0.0, 210.0), (0.6, 225.0), (1.2, 215.0)],
            },
            AnalogSpec {
                name: "Pump_B",
                unit: "psi",
                stride_16: false,
                points: &[(0.0, 1450.377), (0.6, 2900.754), (1.2, 1450.377)],
            },
        ],
        false,
    )
}

fn uv_only_raw() -> Vec<u8> {
    // Also place one corrupt non-MS controller first to verify Warning::Skipped is preserved.
    build_raw(
        0,
        &[
            AnalogSpec {
                name: "UV_VIS_1",
                unit: "mAU",
                stride_16: true,
                points: &[(0.5, 11.0), (2.0, 55.0), (4.5, 13.0)],
            },
            AnalogSpec {
                name: "UV_VIS_2",
                unit: "",
                stride_16: true,
                points: &[(0.5, 21.0), (2.5, 99.0), (4.5, 24.0)],
            },
        ],
        true,
    )
}

fn convert_mzml(name: &str, raw: Vec<u8>) -> Vec<u8> {
    let mut nat = mzlab_lettori::open(set(name, raw), &Limits::sito()).unwrap();
    let xml = Conversion {
        steps: Some(&[]),
        opz: Options {
            thread: 1,
            ..Options::default()
        },
        ..Conversion::default()
    }
    .write(&mut *nat, 0, Vec::new(), &mut |_, _| {})
    .unwrap();
    mzlab_core::mzml_validate::check_written(&xml[..]).unwrap();
    xml
}

#[test]
fn multi_uv_and_multi_pressure_native_and_external_parity() {
    let raw = multi_uv_pressure_raw();
    check_parity("multi.raw", &raw);
    let mut nat = mzlab_lettori::open(set("multi.raw", raw.clone()), &Limits::sito()).unwrap();
    let entries = nat.chromatograms(0).unwrap();
    let ids: Vec<&str> = entries.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(ids, ["TIC", "UV_VIS_1", "UV_VIS_2", "Pump_A", "Pump_B"]);
    assert_eq!(entries[1].tipo, ChromKind::Pda);
    assert_eq!(entries[2].tipo, ChromKind::Pda);
    assert_eq!(entries[3].tipo, ChromKind::Pressure);
    assert_eq!(entries[4].tipo, ChromKind::Pressure);
    let pump_a = nat.chromatogram(0, "Pump_A").unwrap();
    assert_eq!(pump_a.unit, "pascal");
    assert!((pump_a.intensity[0] - 2.1e7).abs() < 1.0);
    convert_mzml("multi.raw", raw);
}

#[test]
fn multi_uv_and_multi_pressure_channels_and_items() {
    let raw = multi_uv_pressure_raw();
    let (info, ch_json, chroms, mut mz) = open_channels_and_items("multi.raw", &raw);
    let analog_items = info["analog"].as_array().unwrap();
    assert!(analog_items
        .iter()
        .any(|a| a["id"] == "UV_VIS_2" && a["kind"] == "pda"));
    assert!(analog_items
        .iter()
        .any(|a| a["id"] == "Pump_A" && a["kind"] == "pressure"));
    assert!(analog_items
        .iter()
        .any(|a| a["id"] == "Pump_B" && a["kind"] == "pressure"));

    let chans = ch_json["channels"].as_array().unwrap();
    assert!(!chans.iter().any(|c| c["id"] == "uv:twc"));
    let uv1 = chans.iter().find(|c| c["id"] == "an:1").unwrap();
    assert_eq!(uv1["has_spectra"], false);
    assert!(uv1["label"].as_str().unwrap().contains("UV_VIS_1"));
    assert_eq!(uv1["family"], "uv");
    assert_eq!(uv1["code"], "UV");

    let uv2_id = chans
        .iter()
        .find(|c| c["label"].as_str().is_some_and(|s| s.contains("UV_VIS_2")))
        .unwrap();
    assert_eq!(uv2_id["family"], "uv");
    assert_eq!(uv2_id["code"], "UV");
    let pa = chans
        .iter()
        .find(|c| c["label"].as_str().is_some_and(|s| s.contains("Pump_A")))
        .unwrap();
    let pb = chans
        .iter()
        .find(|c| c["label"].as_str().is_some_and(|s| s.contains("Pump_B")))
        .unwrap();
    assert_eq!(pa["family"], "an");
    assert_eq!(pb["family"], "an");

    let twc_trace: serde_json::Value =
        serde_json::from_str(&channels_uv::trace(&mut mz, &chroms, "uv:twc", 500).unwrap())
            .unwrap();
    assert_eq!(nums(&twc_trace), [10.0, 42.0, 15.0]);
    let uv2_trace: serde_json::Value = serde_json::from_str(
        &channels_uv::trace(&mut mz, &chroms, uv2_id["id"].as_str().unwrap(), 500).unwrap(),
    )
    .unwrap();
    assert_eq!(uv2_trace["unit"], "mAU");
    assert_eq!(nums(&uv2_trace), [5.0, 88.0, 12.0]);
    let pb_trace: serde_json::Value = serde_json::from_str(
        &channels_uv::trace(&mut mz, &chroms, pb["id"].as_str().unwrap(), 500).unwrap(),
    )
    .unwrap();
    assert_eq!(pb_trace["unit"], "bar");
    assert!((pb_trace["y"][1].as_f64().unwrap() - 200.0).abs() < 0.05);
}

#[test]
fn uv_only_zero_ms_raw_opens_and_exposes_all_uv_channels() {
    let raw = uv_only_raw();
    let parsed = RawFileReader::open(Cursor::new(&raw)).unwrap();
    assert_eq!(parsed.num_scans, 0);
    assert!(parsed.warnings.iter().any(|w| matches!(
        w,
        opentfraw::Warning::Skipped {
            stage: "RunHeader",
            ..
        }
    )));
    check_parity("uv_only.raw", &raw);
    let (info, ch_json, chroms, mut mz) = open_channels_and_items("uv_only.raw", &raw);
    assert_eq!(info["kind"], "pda");
    assert_eq!(info["rt_min"], 0.5);
    assert_eq!(info["rt_max"], 4.5);
    assert_eq!(ch_json["kind"]["proposed"], "uv-only");
    assert_eq!(ch_json["kind"]["reason"], "uv_only");
    let chans = ch_json["channels"].as_array().unwrap();
    assert!(!chans.iter().any(|c| c["id"] == "tic"));
    assert!(!chans.iter().any(|c| c["id"] == "uv:twc"));
    assert!(chans
        .iter()
        .any(|c| c["id"] == "an:0" && c["family"] == "uv" && c["has_spectra"] == false));
    let uv2 = chans
        .iter()
        .find(|c| c["id"] == "an:1" && c["family"] == "uv" && c["code"] == "UV")
        .unwrap();
    let uv2_trace: serde_json::Value = serde_json::from_str(
        &channels_uv::trace(&mut mz, &chroms, uv2["id"].as_str().unwrap(), 500).unwrap(),
    )
    .unwrap();
    assert_eq!(nums(&uv2_trace), [21.0, 99.0, 24.0]);
}

#[test]
fn uv_only_zero_ms_raw_converts_to_valid_mzml() {
    let raw = uv_only_raw();
    let mut nat = mzlab_lettori::open(set("uv_only.raw", raw.clone()), &Limits::sito()).unwrap();
    let entries = nat.chromatograms(0).unwrap();
    assert_eq!(
        entries.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(),
        ["UV_VIS_1", "UV_VIS_2"]
    );
    // the second label names no unit: a UV detector writes mAU
    assert!(entries.iter().all(|c| c.unita == "mAU"));
    assert!(nat.index(0).unwrap().is_empty());
    let xml = convert_mzml("uv_only.raw", raw);
    let report = mzlab_core::mzml_validate::validate(&xml[..]).unwrap();
    assert_eq!((report.spectra, report.chromatograms), (0, 2));
}

#[test]
fn analog_only_zero_ms_raw_opens_and_exposes_pressure_and_temp() {
    let raw = build_raw(
        0,
        &[
            AnalogSpec {
                name: "Pump_A",
                unit: "bar",
                stride_16: false,
                points: &[(0.2, 180.0), (1.2, 240.0), (2.2, 190.0)],
            },
            AnalogSpec {
                name: "Column_Oven",
                unit: "C",
                stride_16: true,
                points: &[(0.2, 39.8), (1.2, 40.0), (2.2, 40.2)],
            },
        ],
        false,
    );
    let parsed = RawFileReader::open(Cursor::new(&raw)).unwrap();
    assert_eq!(parsed.num_scans, 0);
    check_parity("analog_only.raw", &raw);
    let mut nat =
        mzlab_lettori::open(set("analog_only.raw", raw.clone()), &Limits::sito()).unwrap();
    let entries = nat.chromatograms(0).unwrap();
    assert_eq!(
        entries.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(),
        ["Pump_A", "Column_Oven"]
    );
    assert_eq!(entries[0].tipo, ChromKind::Pressure);
    assert_eq!(entries[1].tipo, ChromKind::Analog);
    convert_mzml("analog_only.raw", raw.clone());

    let (info, ch_json, chroms, mut mz) = open_channels_and_items("analog_only.raw", &raw);
    assert_eq!(info["kind"], "analog");
    assert_eq!(info["rt_min"], 0.2);
    assert_eq!(info["rt_max"], 2.2);
    assert_eq!(ch_json["kind"]["proposed"], "mixed");
    assert_eq!(ch_json["kind"]["reason"], "analog_only");
    let pa: serde_json::Value =
        serde_json::from_str(&channels_uv::trace(&mut mz, &chroms, "an:0", 500).unwrap()).unwrap();
    assert_eq!(pa["unit"], "bar");
    assert_eq!(nums(&pa), [180.0, 240.0, 190.0]);
    let oven: serde_json::Value =
        serde_json::from_str(&channels_uv::trace(&mut mz, &chroms, "an:1", 500).unwrap()).unwrap();
    assert_eq!(oven["unit"], "C");
    assert_eq!(nums(&oven), [39.8, 40.0, 40.2]);
}

#[test]
fn zero_ms_raw_with_unusable_analog_fails_with_no_run() {
    let raw = build_raw(
        0,
        &[AnalogSpec {
            name: "UV_VIS_1",
            unit: "mAU",
            stride_16: true,
            points: &[(f64::NAN, 10.0), (0.5, 42.0)],
        }],
        false,
    );
    assert!(matches!(
        RawFileReader::open(Cursor::new(&raw)),
        Err(opentfraw::Error::NoRun { .. })
    ));
    assert!(mzlab_lettori::open(set("empty_an.raw", raw), &Limits::sito()).is_err());
}

#[test]
fn stride8_nan_time_and_missing_inst_id_are_dropped_and_counted() {
    let uv = AnalogSpec {
        name: "UV_VIS_1",
        unit: "mAU",
        stride_16: true,
        points: &[(0.1, 10.0), (0.5, 20.0)],
    };
    let bad_s8 = build_raw(
        0,
        &[
            AnalogSpec {
                name: "Pump_A",
                unit: "bar",
                stride_16: false,
                points: &[(f64::NAN, 180.0), (1.0, 200.0)],
            },
            uv,
        ],
        false,
    );
    let r = RawFileReader::open(Cursor::new(&bad_s8)).unwrap();
    let (traces, warns) = r.analog_traces_counted(&mut Cursor::new(&bad_s8));
    assert_eq!((traces.len(), warns.len()), (1, 1));
    assert_eq!(traces[0].name, "UV_VIS_1");

    let uv2 = AnalogSpec {
        name: "UV_VIS_1",
        unit: "mAU",
        stride_16: true,
        points: &[(0.1, 10.0), (0.5, 20.0)],
    };
    let mut no_id = build_raw(
        0,
        &[
            uv2,
            AnalogSpec {
                name: "Pump_A",
                unit: "bar",
                stride_16: false,
                points: &[(0.1, 180.0), (1.0, 200.0)],
            },
        ],
        false,
    );
    let needle = b"\x06\x00\x00\x00P\x00u\x00m\x00p\x00_\x00A\x00";
    let pos = no_id
        .windows(needle.len())
        .rposition(|w| w == needle)
        .unwrap();
    no_id.truncate(pos - 12);
    let r2 = RawFileReader::open(Cursor::new(&no_id)).unwrap();
    let (t2, w2) = r2.analog_traces_counted(&mut Cursor::new(&no_id));
    assert_eq!((t2.len(), w2.len()), (1, 1));
    assert_eq!(t2[0].name, "UV_VIS_1");
}

#[test]
fn v66_uv_only_controllers_match_head_non_ms_classification() {
    let mut raw = build_raw(
        0,
        &[AnalogSpec {
            name: "UV_VIS_1",
            unit: "mAU",
            stride_16: true,
            points: &[(0.5, 11.0), (2.0, 55.0), (4.5, 13.0)],
        }],
        false,
    );
    let r0 = RawFileReader::open(Cursor::new(&raw)).unwrap();
    let rh_addr = r0.controllers(&mut Cursor::new(&raw)).unwrap()[0].run_header_addr;
    let mut pat = [0u8; 24];
    // the data address (none), then the only controller: device type (4 = UV), number, address
    pat[8] = 4;
    pat[16..24].copy_from_slice(&rh_addr.to_le_bytes());
    let slot = raw.windows(24).position(|w| w == pat).unwrap();
    let uv_data_addr = rh_addr - 3 * 16;
    raw[slot..slot + 8].copy_from_slice(&uv_data_addr.to_le_bytes());
    let r = RawFileReader::open(Cursor::new(&raw)).unwrap();
    let ctrls = r.controllers(&mut Cursor::new(&raw)).unwrap();
    assert!(
        !ctrls[0].is_ms_controller && ctrls[0].controller_type != opentfraw::ControllerType::Ms
    );
}
