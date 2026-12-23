//! The synthetic SCIEX `.wiff` of the CI (written by `tools/cfb_write.py`, invented numbers): DAD matrix and its header check, MRM parameters,
//! LC gradients, device channels, DDE precursors in cycle order, TOF calibration, `Itc` and the TDC block decoder. Needs python3.

#![allow(clippy::disallowed_methods)]

use std::path::{Path, PathBuf};

use mzlab_core::methodinfo::{method_of_sample, Kind};
use mzlab_core::ole::Ole;
use mzlab_core::wiff::dad::{
    dde_records, decode_tof_block, device_channels, DadData, TofSampleData,
};
use mzlab_core::wiff::{container, Wiff};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn write_synthetic_ci_wiff(out: &Path) {
    let script = concat!(
        "import struct, sys\n",
        "from pathlib import Path\n",
        "sys.path.insert(0, str(Path(sys.argv[1]) / 'tools'))\n",
        "import cfb_write\n",
        "out = Path(sys.argv[2])\n",
        "dad_hdr = bytearray(86); struct.pack_into('<I', dad_hdr, 4, 4); struct.pack_into('<II', dad_hdr, 34, 3, 5); struct.pack_into('<ffff', dad_hdr, 46, 0.012, 200.0, 208.0, 2.0)\n",
        "rows = [[1.0, 2.0, 3.0, 4.0, 5.0], [0.5, 1.5, 2.5, 3.5, 4.5], [2.0, 4.0, 6.0, 8.0, 10.0]]\n",
        "dad_idx = bytearray(32) + b''.join(struct.pack('<ff', (i+1)*0.004, sum(r)) for i, r in enumerate(rows))\n",
        "dad_rtd = bytearray(32) + b''.join(struct.pack('<5f', *r) for r in rows)\n",
        "exp_hdr = bytearray(180); struct.pack_into('<I', exp_hdr, 4, 5); struct.pack_into('<I', exp_hdr, 122, 4); struct.pack_into('<I', exp_hdr, 176, 2)\n",
        "par = lambda n, v: struct.pack('<H', len(n)*2) + n.encode('utf-16le') + struct.pack('<fff', v, v, 0.0)\n",
        "ent = lambda q1, q3, dw, lb, dp, ep, cep, ce, cxp: struct.pack('<ffffIH', q1, 0.0, q3, dw, 0, len(lb)*2) + lb.encode('utf-16le') + par('DP', dp) + par('EP', ep) + par('CEP', cep) + par('CE', ce) + par('CXP', cxp)\n",
        "mrex = bytearray(32) + struct.pack('<II', 2, 5) + ent(364.1, 194.1, 25.0, 'Quant', 50.0, 10.0, 22.11, 20.0, 3.0) + ent(364.1, 152.1, 25.0, 'Qual', 50.0, 10.0, 22.11, 28.0, 4.0)\n",
        "smrm = bytearray(52); struct.pack_into('<I', smrm, 28, 30); struct.pack_into('<II', smrm, 36, 0, 60); struct.pack_into('<d', smrm, 44, 1.0)\n",
        "vam_shim = bytearray(612) + b'<?xml version=\"1.0\"?><SCIEX_ANALYST_ACQUISITION_METHOD><Category><Title>Pumps</Title><Parameter><Name>Total Flow</Name><Value>0.25</Value></Parameter><Parameter><Name>B Concentration</Name><Value>5.0</Value></Parameter></Category><Category><Title>Oven</Title><Parameter><Name>Temperature</Name><Value>40.0</Value></Parameter></Category><Category><Title>System Controller</Title><Table><Name>Time Program</Name><row><Field1>Time</Field1><Field2>Module</Field2><Field3>0</Field3><Field4>Parameter</Field4><Field5>Value</Field5></row><row><Field1>10.0</Field1><Field2>Pumps</Field2><Field3>0</Field3><Field4>Pump B Conc.</Field4><Field5>95.0</Field5></row><row><Field1>22.0</Field1><Field2>Controller</Field2><Field3>0</Field3><Field4>Stop</Field4><Field5>0</Field5></row></Table></Category></SCIEX_ANALYST_ACQUISITION_METHOD>'\n",
        "vam_acq = bytearray(612) + b'<?xml version=\"1.0\"?><SCIEX_ANALYST_ACQUISITION_METHOD><Category><Title>ACQUITY BSM Method</Title><Table><Name>Gradient Table</Name><row><Field1>Time</Field1><Field2>Flow Rate</Field2><Field3>%A</Field3><Field4>%B</Field4></row><row><Field1>Initial</Field1><Field2>0.300</Field2><Field3>90.0</Field3><Field4>10.0</Field4></row><row><Field1>8.00</Field1><Field2>0.300</Field2><Field3>5.0</Field3><Field4>95.0</Field4></row></Table></Category><Category><Title>ACQUITY SM Method</Title><Parameter><Name>Target Column Temperature</Name><Value>35.0</Value></Parameter></Category></SCIEX_ANALYST_ACQUISITION_METHOD>'\n",
        "step = lambda t, fl, a, b: bytes(36) + struct.pack('<H', 16) + 'New step'.encode('utf-16le') + struct.pack('<fffff', t, fl, 0.0, a, b) + bytes(16)\n",
        "cn, cu = 'Column Pressure'.encode('utf-16le'), '(psi)'.encode('utf-16le')\n",
        "ch_s = bytes(36) + struct.pack('<HIH', 1, 1, len(cn)) + cn + struct.pack('<H', len(cu)) + cu + struct.pack('<dHffI', 6.0, 0, 0.0, 5000.0, 0xffffffff)\n",
        "w2 = bytearray(126); struct.pack_into('<I', w2, 32, 1); struct.pack_into('<H', w2, 52, 56); w2[54:110] = b'01234567-89ab-cdef-0123-456789abcdef_0000000000000001234'\n",
        "dde = bytearray(32) + b''.join(struct.pack('<dddHHi', mz, 0.0, 1540.0, 1, 0, 0) for mz in (413.266, 520.1, 610.2))\n",
        "dad_off = bytearray(dad_hdr); struct.pack_into('<f', dad_off, 54, 210.0)\n",
        "tdc = bytearray(72); struct.pack_into('<d', tdc, 32, 1.0 / 38.4)\n",
        "tcal = bytearray(32) + struct.pack('<ddII', 0.001, 100.0, 0, 2) + struct.pack('<ddI', 0.001, 100.0, 0) + struct.pack('<ddI', float('nan'), 0.0, 0)\n",
        "idx1 = bytearray(32) + struct.pack('<IId', 0, 8, 6000.0) + b'\\x01\\x00' + struct.pack('<dd', 1500.0, 0.0) + bytes(20)\n",
        "tbl = bytearray(32) + b''.join(struct.pack('<II', s, 20) + bytes(8) for s in (1, 2, 3))\n",
        "cfb_write.write({\n",
        "  'SampleSubtree/SampleIdxTable': bytes(tbl),\n",
        "  'SampleSubtree/Sample1/Idx': bytes(idx1),\n",
        "  'SampleSubtree/Sample1/Devices/Device_1/DAD/DADSampleHeader': bytes(dad_hdr),\n",
        "  'SampleSubtree/Sample1/Devices/Device_1/DAD/DADIdx': bytes(dad_idx),\n",
        "  'SampleSubtree/Sample1/Devices/Device_1/DAD/DADRealTimeData': bytes(dad_rtd),\n",
        "  'SampleSubtree/Sample1/Devices/Device_2/Channel': ch_s,\n",
        "  'SampleSubtree/Sample1/Devices/Device_2/DevRealTimeHeader': bytes(32) + struct.pack('<I', 3),\n",
        "  'SampleSubtree/Sample1/Devices/Device_2/DevData': bytes(32) + struct.pack('<3d', 1200.0, 1250.0, 1210.0),\n",
        "  'SampleSubtree/Sample1/Wiff2SampleInfo': bytes(w2),\n",
        "  'SampleSubtree/Sample1/DDERealTimeData': bytes(dde),\n",
        "  'SampleSubtree/Sample1/TDCInfo': bytes(tdc),\n",
        "  'SampleSubtree/Sample1/TOFCalibrationData': bytes(tcal),\n",
        "  'SampleSubtree/Sample1/Itc': bytes(32) + struct.pack('<d', 0.5),\n",
        "  'SampleSubtree/Sample1/TDCStatistics': bytes(32) + struct.pack('<I', 1) + bytes(20),\n",
        "  'MethodSubtree/Method1/DeviceMethod0/Period0/Experiment0/ExperimentHeader': bytes(exp_hdr),\n",
        "  'MethodSubtree/Method1/DeviceMethod0/Period0/Experiment0/MassRangeEx/MassRangeEx': bytes(mrex),\n",
        "  'MethodSubtree/Method1/DeviceMethod0/Period0/Experiment0/sMRM': bytes(smrm),\n",
        "  'MethodSubtree/Method1/DeviceMethod1/VendorAppMethod': bytes(vam_shim),\n",
        "  'SampleSubtree/Sample2/Idx': bytes(idx1),\n",
        "  'SampleSubtree/Sample2/Devices/Device_1/DAD/DADSampleHeader': bytes(dad_off),\n",
        "  'SampleSubtree/Sample2/Devices/Device_1/DAD/DADIdx': bytes(dad_idx),\n",
        "  'SampleSubtree/Sample2/Devices/Device_1/DAD/DADRealTimeData': bytes(dad_rtd),\n",
        "  'MethodSubtree/Method2/DeviceMethod0/Period0/Experiment0/ExperimentHeader': bytes(exp_hdr),\n",
        "  'MethodSubtree/Method2/DeviceMethod1/VendorAppMethod': bytes(vam_acq),\n",
        "  'SampleSubtree/Sample3/Idx': bytes(idx1),\n",
        "  'MethodSubtree/Method3/DeviceMethod0/Period0/Experiment0/ExperimentHeader': bytes(exp_hdr),\n",
        "  'MethodSubtree/Method3/DeviceMethod1/LCPumpStep0/LCPumpStep': step(0.0, 400.0, 95.0, 5.0),\n",
        "  'MethodSubtree/Method3/DeviceMethod1/LCPumpStep1/LCPumpStep': step(12.0, 400.0, 10.0, 90.0),\n",
        "}, out / 'ci.wiff')\n",
        "(out / 'ci.wiff.scan').write_bytes(bytes(44) + struct.pack('<2f', 1000.0, 500.0))\n",
    );
    let st = std::process::Command::new("python3")
        .arg("-c")
        .arg(script)
        .arg(root())
        .arg(out)
        .status()
        .unwrap();
    assert!(st.success(), "synthetic CI wiff generator failed");
}

/// The container of the synthetic file, written to its own folder for each test (`tag`), and the length of its `.wiff.scan`.
fn synthetic(tag: &str) -> (Ole, u64) {
    let out = std::env::temp_dir().join(format!("mzlab_wiff_ci_{tag}_{}", std::process::id()));
    std::fs::create_dir_all(&out).unwrap();
    write_synthetic_ci_wiff(&out);
    let wiff_bytes = std::fs::read(out.join("ci.wiff")).unwrap();
    let scan_len = std::fs::metadata(out.join("ci.wiff.scan")).unwrap().len();
    let _ = std::fs::remove_dir_all(&out);
    (container(wiff_bytes, "ci.wiff").unwrap(), scan_len)
}

#[test]
fn synthetic_ci_dad_mrm_and_gradient() {
    let (ole, scan_len) = synthetic("dad");
    let w = Wiff::open(&ole, "ci.wiff", Some(scan_len), 1).unwrap();

    let dad = w.dad.as_ref().expect("synthetic DAD");
    assert_eq!((dad.points(), dad.channels()), (3, 5));
    assert_eq!(dad.wavelengths_nm, vec![200.0, 202.0, 204.0, 206.0, 208.0]);
    // a stop wavelength one step past the channels (210 for 5 channels of 2 nm from 200) is a header that does not add up: no DAD
    assert!(DadData::read(&ole, 2).is_none());
    assert_eq!(dad.twc_chromatogram(0).intensity, vec![15.0, 12.5, 30.0]);
    assert_eq!(
        dad.wavelength_chromatogram(202.0, None, 0)
            .unwrap()
            .intensity,
        vec![2.0, 1.5, 4.0]
    );

    let m1 = method_of_sample(&ole, 1).unwrap();
    let Kind::Mrm(tr) = &m1.experiments[0].kind else {
        panic!("expected MRM")
    };
    assert_eq!(tr.len(), 2);
    assert_eq!(
        (tr[0].q1, tr[0].q3, tr[0].name.as_str(), tr[0].ce, tr[0].dp),
        (364.1, 194.1, "Quant", Some(20.0), Some(50.0))
    );
    assert_eq!(
        (tr[1].q1, tr[1].q3, tr[1].name.as_str(), tr[1].ce, tr[1].cxp),
        (364.1, 152.1, "Qual", Some(28.0), Some(4.0))
    );
    let lc1 = m1.lc.unwrap();
    assert_eq!(
        (lc1.flow, lc1.b0, lc1.oven, lc1.run_time),
        (Some(0.25), Some(5.0), Some(40.0), Some(22.0))
    );
    assert_eq!(lc1.gradient.len(), 2);

    let lc2 = method_of_sample(&ole, 2).unwrap().lc.unwrap();
    assert_eq!(
        (lc2.flow, lc2.b0, lc2.oven, lc2.run_time),
        (Some(0.3), Some(10.0), Some(35.0), Some(8.0))
    );
    let lc3 = method_of_sample(&ole, 3).unwrap().lc.unwrap();
    assert_eq!(
        (lc3.flow, lc3.b0, lc3.run_time),
        (Some(0.4), Some(5.0), Some(12.0))
    );
}

#[test]
fn synthetic_ci_channels_dde_and_tof() {
    let (ole, _) = synthetic("tof");
    let chs = device_channels(&ole, 1);
    assert_eq!(
        (
            chs.len(),
            chs[0].name.as_str(),
            chs[0].unit.as_str(),
            chs[0].values.len()
        ),
        (1, "Column Pressure", "psi", 3)
    );
    // one survey and two dependent experiments: the records go cycle by cycle, experiments 1 and 2
    let dde = dde_records(&ole, 1, 3);
    assert_eq!(
        (dde.len(), dde[0].precursor_mz, dde[0].precursor_intensity),
        (3, 413.266, 1540.0)
    );
    let order: Vec<_> = dde.iter().map(|d| (d.cycle, d.experiment)).collect();
    assert_eq!(order, vec![(0, 1), (0, 2), (1, 1)]);
    let tof = TofSampleData::read(&ole, 1).unwrap();
    // a row that is not finite (the scan of a cycle that was never acquired) keeps its place, so the next scan has its own calibration
    assert_eq!(tof.scan_calibration.len(), 2);
    assert!(tof.scan_calibration[1].0.is_nan() && tof.scan_calibration[0].0 == 0.001);
    assert_eq!(tof.itc, vec![0.5]);
    let tof_blk = [
        0xff, 0xff, 0xff, 0xff, 100, 0, 0, 0, 0, 5, 0x82, 0x7c, 200, 0xff,
    ];
    let pts = decode_tof_block(&tof_blk, 4).unwrap();
    assert_eq!(pts, vec![(104, 5), (116, 200)]);
    let mz0 = tof.bin_to_mz(0, pts[0].0);
    // bin 104 flies for 2.7 ns, before the t0 of 100 ns of this calibration: no m/z; a later bin has one
    assert_eq!(mz0, 0.0);
    let later = tof.bin_to_mz(0, 6000);
    assert!(later > 0.0 && later.is_finite());
}

/// A `.wiff` with no `.wiff.scan` whose sample carries the `Wiff2SampleInfo` of SCIEX OS keeps its spectra in the encrypted `.wiff2`: it says so, not that a
/// `.wiff.scan` is missing (none exists for it). The same `.wiff` of a sample without that stream, below, stays a missing partner.
#[test]
fn a_wiff_of_sciex_os_without_its_scan_says_the_spectra_are_in_the_wiff2() {
    use mzlab_core::readers::{self, FileSet, Limits, Member};
    let out = std::env::temp_dir().join(format!("mzlab_wiff_ci_w2_{}", std::process::id()));
    std::fs::create_dir_all(&out).unwrap();
    write_synthetic_ci_wiff(&out);
    let wiff = std::fs::read(out.join("ci.wiff")).unwrap();
    let _ = std::fs::remove_dir_all(&out);
    let fs = FileSet {
        members: vec![Member {
            name: "ci.wiff".into(),
            dim: wiff.len() as u64,
            data: Box::new(wiff),
            sha1: None,
        }],
    };
    let e = readers::open(fs, &Limits::sito()).err().unwrap();
    assert_eq!(e.key, "err.file.wiffNeeds2");
}

/// The check the site and the app run on a lone `.wiff` (`spectra_in_wiff2`) agrees with the reader: true for the SCIEX OS sample, false for a container with no sample info.
#[test]
fn the_lone_wiff_check_sees_the_wiff2_sample_info() {
    let (ole, _) = synthetic("lone");
    assert!(mzlab_core::wiff::listing::spectra_in_wiff2(&ole));
}

/// A `.wiff` that has its `.wiff.scan` never says its spectra are in the `.wiff2`, even when a sample carries the `Wiff2SampleInfo` of SCIEX OS:
/// a scan type the reader does not know (the TOF ones) is named as such. Before, a ZenoTOF sample was sent to the encrypted `.wiff2` wrongly.
#[test]
fn a_wiff_with_its_scan_never_blames_the_wiff2() {
    use mzlab_core::readers::{self, FileSet, Limits, Member};
    let out = std::env::temp_dir().join(format!("mzlab_wiff_ci_w3_{}", std::process::id()));
    std::fs::create_dir_all(&out).unwrap();
    write_synthetic_ci_wiff(&out);
    let member = |n: &str| {
        let b = std::fs::read(out.join(n)).unwrap();
        Member {
            name: n.into(),
            dim: b.len() as u64,
            data: Box::new(b),
            sha1: None,
        }
    };
    let fs = FileSet {
        members: vec![member("ci.wiff"), member("ci.wiff.scan")],
    };
    let _ = std::fs::remove_dir_all(&out);
    if let Err(e) = readers::open(fs, &Limits::sito()) {
        assert_ne!(e.key, "err.file.wiffNeeds2");
    }
}

/// The method of a `.wiff` damaged in one byte of the directory: found again when only the length of its name is wrong, else the transitions with no masses are
/// counted and the read is partial. Before, it was a complete read with the channels `0>0`.
#[test]
fn a_damaged_method_is_found_again_or_its_transitions_are_told_unnamed() {
    use mzlab_core::readers::{
        self, FileSet, Limits, Losses, Member, WIFF_DIRECTORY, WIFF_NO_MASSES,
    };
    let out = std::env::temp_dir().join(format!("mzlab_wiff_ci_md_{}", std::process::id()));
    std::fs::create_dir_all(&out).unwrap();
    write_synthetic_ci_wiff(&out);
    let wiff = std::fs::read(out.join("ci.wiff")).unwrap();
    let scan = std::fs::read(out.join("ci.wiff.scan")).unwrap();
    let _ = std::fs::remove_dir_all(&out);
    let name: Vec<u8> = "DeviceMethod0\0"
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    let at = wiff.windows(name.len()).position(|w| w == name).unwrap();
    let read = |byte: usize, value: u8| -> (usize, usize, Losses) {
        let mut wiff = wiff.clone();
        wiff[at + byte] = value;
        let member = |name: &str, b: Vec<u8>| Member {
            name: name.into(),
            dim: b.len() as u64,
            data: Box::new(b),
            sha1: None,
        };
        let fs = FileSet {
            members: vec![
                member("ci.wiff", wiff),
                member("ci.wiff.scan", scan.clone()),
            ],
        };
        let mut l = readers::open(fs, &Limits::sito()).unwrap();
        let traces = l.chromatograms(0).unwrap();
        let srm = || {
            let kind = mzlab_core::mzml::ChromKind::Srm;
            traces.iter().filter(move |t| t.tipo == kind)
        };
        (
            srm().count(),
            srm().filter(|t| !t.id.contains("Q1=")).count(),
            l.losses(0).unwrap(),
        )
    };
    let (all, unnamed, whole) = read(0, b'D');
    assert!(all > 0 && unnamed == 0 && !whole.partial());
    // the length of the name
    let (n, unnamed, lost) = read(0x40, 3);
    assert_eq!((n, unnamed, lost.partial()), (all, 0, false));
    // a letter that is another letter, then one that is no letter
    for (byte, value, cause) in [(0, b'E', WIFF_NO_MASSES), (1, 0x21, WIFF_DIRECTORY)] {
        let (n, unnamed, lost) = read(byte, value);
        assert_eq!((n, unnamed), (all, all));
        assert!(lost.partial());
        assert_eq!((lost.cause, lost.headers), (cause, all));
    }
}

/// A method whose first experiment has no mass table (`fsmrm`): the experiment stays, said damaged and with no value, and the transitions of the one after it
/// are read. With no table after the gap (`solofs`) the method has no experiment, as before.
#[test]
fn an_experiment_without_its_mass_table_does_not_hide_the_ones_after_it() {
    use mzlab_core::methodinfo::{method_of_sample, Kind, DAMAGED_RANGE};
    let out = std::env::temp_dir().join(format!("mzlab_wiff_ci_gap_{}", std::process::id()));
    let made = std::process::Command::new("python3")
        .arg(root().join("tools/wiff_cromatogrammi.py"))
        .arg(&out)
        .status()
        .unwrap();
    assert!(made.success());
    let method = |name: &str| {
        let ole = container(std::fs::read(out.join(name)).unwrap(), name).unwrap();
        method_of_sample(&ole, 1).map_or(Vec::new(), |m| m.experiments)
    };
    let (gap, alone) = (method("fsmrm.wiff"), method("solofs.wiff"));
    let _ = std::fs::remove_dir_all(&out);
    assert_eq!(gap.len(), 2);
    assert_eq!(gap[0].damaged, [DAMAGED_RANGE]);
    assert!(matches!(&gap[0].kind, Kind::Scan { range: None, ce, .. } if ce.is_empty()));
    assert!(gap[1].damaged.is_empty());
    let Kind::Mrm(rows) = &gap[1].kind else {
        panic!("the second experiment is an MRM");
    };
    assert_eq!(
        rows.iter().map(|t| (t.q1, t.q3)).collect::<Vec<_>>(),
        [(364.5, 176.0), (364.5, 159.0), (250.25, 100.5)]
    );
    assert!(alone.is_empty());
}
