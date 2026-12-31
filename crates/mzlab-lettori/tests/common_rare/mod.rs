//! Writers of the files of rare instruments with invented numbers (docs/agenti/rare.md).
#![allow(dead_code)]
pub mod advion;

/// The masses of the ions of `ions`; the last one has none.
pub const IONS: [f32; 5] = [14.003, 27.977, 14.006, 28.4, 0.0];

/// An atom probe file with records of `record` bytes (44 `.epos`, 16 `.pos`).
pub fn ions(record: usize) -> Vec<u8> {
    let one = |(k, m): (usize, &f32)| {
        let mut r = Vec::new();
        for v in [k as f32 * 0.5, -1.0, 2.0, *m] {
            r.extend(v.to_be_bytes());
        }
        r.resize(record, 0);
        r
    };
    IONS.iter().enumerate().flat_map(one).collect()
}

/// A member of a ROOT object: its size, its version, its bytes.
fn member(version: u16, body: &[u8]) -> Vec<u8> {
    let mut b = (0x4000_0000 | (body.len() as u32 + 2))
        .to_be_bytes()
        .to_vec();
    // the size counts the version too
    b.extend(version.to_be_bytes());
    b.extend(body);
    b
}

/// The histogram `pMass`: 40 bins from 0 to 20 m/z, 3 ions in bin 27, 2 in bin 28, 7 above the axis.
fn mass_histogram() -> Vec<u8> {
    let mut axis = [member(1, b"\x05xaxis"), member(4, &[0; 8])].concat();
    axis.extend(40u32.to_be_bytes());
    axis.extend([0f64, 20.0].iter().flat_map(|v| v.to_be_bytes()));
    let mut base = member(1, b"\x05pMass\x04mass");
    for _ in 0..3 {
        base.extend(member(2, &[0; 6]));
    }
    base.extend(42u32.to_be_bytes());
    base.extend(member(9, &axis));
    let mut counts = [0f32; 42];
    (counts[28], counts[29], counts[41]) = (3.0, 2.0, 7.0);
    let mut all = member(7, &base);
    all.extend(42u32.to_be_bytes());
    all.extend(counts.iter().flat_map(|v| v.to_be_bytes()));
    member(2, &all)
}

/// A key of a ROOT file with its object, deflated when `pack`; `alone`: the copy in the list of the folder.
fn root_key(class: &str, name: &str, at: u32, object: &[u8], pack: bool, alone: bool) -> Vec<u8> {
    let mut body = object.to_vec();
    if pack {
        let z = zlib(object);
        let size = |n: usize| (n as u32).to_le_bytes()[..3].to_vec();
        body = [b"ZL\x08".to_vec(), size(z.len()), size(object.len()), z].concat();
    }
    let head = 26 + 3 + class.len() + name.len();
    let mut b = ((head + body.len()) as u32).to_be_bytes().to_vec();
    b.extend(4u16.to_be_bytes());
    b.extend((object.len() as u32).to_be_bytes());
    b.extend([0; 4]);
    b.extend((head as u16).to_be_bytes());
    b.extend(1u16.to_be_bytes());
    b.extend(at.to_be_bytes());
    b.extend(100u32.to_be_bytes());
    for s in [class, name, ""] {
        b.push(s.len() as u8);
        b.extend(s.as_bytes());
    }
    if !alone {
        b.extend(body);
    }
    b
}

fn zlib(b: &[u8]) -> Vec<u8> {
    use std::io::Write;
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    z.write_all(b).unwrap();
    z.finish().unwrap()
}

/// The hits of an atom probe in a ROOT file: an object of another kind, then the mass spectrum; `closed` with the list of its keys.
pub fn rhit(closed: bool) -> Vec<u8> {
    let mut b = b"root".to_vec();
    let folder = root_key("TFile", "a", 100, &[0; 40], false, false);
    let after = folder.len() as u32 - 40;
    for v in [53401u32, 100, 0, 0, 0, 0, after] {
        b.extend(v.to_be_bytes());
    }
    b.resize(100, 0);
    b.extend(&folder);
    b.extend(root_key(
        "CRunHeader",
        "CRunHeader",
        b.len() as u32,
        b"invented",
        false,
        false,
    ));
    let at = b.len() as u32;
    let mass = mass_histogram();
    b.extend(root_key("TH1F", "pMass", at, &mass, true, false));
    if closed {
        let list = b.len() as u32;
        let one = root_key("TH1F", "pMass", at, &mass, true, true);
        let keys = [1u32.to_be_bytes().to_vec(), one].concat();
        b.extend(root_key("TFile", "a", list, &keys, false, false));
        let place = (100 + after + 2 + 16 + 8) as usize;
        b[place..place + 4].copy_from_slice(&list.to_be_bytes());
    }
    b
}

/// The pulses of each extraction of `mibi`: two rows of two pixels, one extraction for each.
pub const PULSES: [&[u16]; 4] = [&[4000, 6000], &[4000], &[], &[8000, 4000, 4000]];

/// A MIBIscope `.bin`: time = 1 · √m + 0 in microseconds, bins of 0.5 ns.
pub fn mibi() -> Vec<u8> {
    let run = br#"{"fov":{"name":"invented","dwellTimeMillis":2,"acquisitionStart":1577934245000,"fullTiming":{"massCalibration":{"massGain":1.0,"massOffset":0.0,"timeResolutionNanoS":0.5}}}}"#;
    let mut b = b"ADQ V2".to_vec();
    for v in [2u16, 2, 1, 1, 0, run.len() as u16 + 1] {
        b.extend(v.to_le_bytes());
    }
    b.extend(run);
    b.push(0);
    let (mut at, mut body) = (b.len() + 32, Vec::new());
    for (n, pulses) in PULSES.iter().enumerate() {
        b.extend((at as u64).to_le_bytes());
        body.extend((n as u16).to_le_bytes());
        body.extend([0; 4]);
        body.extend((pulses.len() as u16).to_le_bytes());
        for p in *pulses {
            body.extend(p.to_le_bytes());
            body.extend([3, 200, 0]);
        }
        at += 8 + 5 * pulses.len();
    }
    b.extend(body);
    b
}

/// A Hyperion `.mcd`: a region of three pixels with two channels, one that was never measured, and the text written twice.
pub fn mcd() -> Vec<u8> {
    let mut b = vec![7u8; 64];
    for (k, y) in [[1.0f32, 2.0], [0.0, 5.5], [3.0, 0.0]].iter().enumerate() {
        for v in [(k % 2) as f32, (k / 2) as f32, k as f32, y[0], y[1]] {
            b.extend(v.to_le_bytes());
        }
    }
    let end = b.len();
    let channel = |n: usize, metal: &str, label: &str| {
        format!("<AcquisitionChannel><ID>{n}</ID><ChannelName>{metal}</ChannelName><OrderNumber>{n}</OrderNumber><AcquisitionID>1</AcquisitionID><ChannelLabel>{label}</ChannelLabel></AcquisitionChannel>")
    };
    let region = |id: usize, from: usize, to: usize| {
        format!("<Acquisition><ID>{id}</ID><Description>R &amp; {id}</Description><StartTimeStamp>2020-01-02T03:04:05.6</StartTimeStamp><AblationFrequency>200</AblationFrequency><DataStartOffset>{from}</DataStartOffset><DataEndOffset>{to}</DataEndOffset><ValueBytes>4</ValueBytes></Acquisition>")
    };
    let channels = [
        ("X", "X"),
        ("Y", "Y"),
        ("Z", "Z"),
        ("Ir(191)", "DNA"),
        ("Yb(171)", "invented"),
    ];
    let channels: String = channels
        .iter()
        .enumerate()
        .map(|(n, c)| channel(n, c.0, c.1))
        .collect();
    let text = format!(
        "<MCDSchema><Slide><ID>0</ID><WidthUm>75000</WidthUm></Slide>{}{}{channels}</MCDSchema>",
        region(1, 64, end),
        region(2, 0, 0)
    );
    for t in ["<MCDSchema></MCDSchema>", text.as_str()] {
        b.extend(t.encode_utf16().flat_map(u16::to_le_bytes));
    }
    b
}

/// The counts of the four pixels of each image of `im`: plane, mass.
pub const IMAGES: [[[u16; 4]; 2]; 3] = [
    [[1, 2, 3, 4], [0, 0, 1, 0]],
    [[10, 0, 0, 0], [5, 5, 5, 5]],
    [[300, 0, 0, 1], [0, 0, 0, 0]],
];

/// A CAMECA `.im` of 2 by 2 pixels, two masses, three planes, in the byte order asked.
pub fn im(big: bool) -> Vec<u8> {
    let flip = |mut v: Vec<u8>| {
        if big {
            v.reverse();
        }
        v
    };
    let table = 408 + 4 + 4 * 10;
    let image = table + 2 * 192;
    let mut b = vec![0u8; image + 84];
    let mut put = |at: usize, v: Vec<u8>| b[at..at + v.len()].copy_from_slice(&v);
    let word = |v: u32| flip(v.to_le_bytes().to_vec());
    put(0, word(4000));
    put(4, word(27));
    put(8, word(image as u32 + 84));
    put(28, b"invented run".to_vec());
    put(92, b"02.01.20".to_vec());
    put(108, b"03:04".to_vec());
    put(408, word(2));
    for (m, (mz, name)) in [(12.0f64, "12C"), (26.003, "12C 14N")]
        .into_iter()
        .enumerate()
    {
        let at = table + 192 * m;
        put(at + 8, flip(mz.to_le_bytes().to_vec()));
        put(at + 32, flip(0.5f64.to_le_bytes().to_vec()));
        put(at + 65, name.as_bytes().to_vec());
    }
    put(image, word(84));
    for (k, v) in [2u16, 2, 2, 2, 3].into_iter().enumerate() {
        put(image + 6 + 2 * k, flip(v.to_le_bytes().to_vec()));
    }
    put(image + 16, word(10_000));
    put(image + 20, b"grain".to_vec());
    let pixels = IMAGES.iter().flatten().flatten();
    b.extend(pixels.flat_map(|v| flip(v.to_le_bytes().to_vec())));
    b
}

/// A Quadstar `.sac`: two cycles of one range, three masses with two points each; the last value is over the full scale.
pub fn sac() -> Vec<u8> {
    let (range, first) = (0xc8 + 9, 0xc8 + 9 + 137);
    let cycle = 6 + 6 + 6 * 4;
    let mut b = vec![0u8; first];
    let mut put = |at: usize, v: &[u8]| b[at..at + v.len()].copy_from_slice(v);
    put(6, &[4, 22, 5, 4, 3, 2, 1, 120]);
    put(0x64, &2u32.to_le_bytes());
    put(0x68, &1u16.to_le_bytes());
    put(0x6a, &(cycle as u32).to_le_bytes());
    put(0xc2, &1_577_934_245u32.to_le_bytes());
    put(0xc8, &[0x11]);
    put(0xc9, &(range as u32).to_le_bytes());
    put(0xcd, &(first as u32 + 6).to_le_bytes());
    put(range + 2, b"Ion Current");
    put(range + 15, b"A");
    put(range + 122, &27.5f32.to_le_bytes());
    put(range + 126, &3u16.to_le_bytes());
    put(range + 128, &[2]);
    for (seconds, y) in [
        (0u32, [1e-9f32, 2e-9, 9e-9, 2e-9, 1e-9, 0.0]),
        (30, [0.0, 1e-9, 4e-9, 1e-9, 0.0, f32::MAX]),
    ] {
        b.extend(seconds.to_le_bytes());
        b.extend(5000u16.to_le_bytes());
        b.extend(0u32.to_le_bytes());
        b.extend((-7i16).to_le_bytes());
        b.extend(y.iter().flat_map(|v| v.to_le_bytes()));
    }
    b
}

/// The masses of `icp`, from the highest as the instrument writes them, with the element and the seconds on each.
pub const METALS: [(u16, &str, f32); 3] = [(208, "Pb", 0.1), (56, "Fe", 0.05), (9, "Be", 0.1)];
/// The bytes of a sweep of `icp`, and where the first one is.
pub const SWEEP: usize = 24 + 10 * METALS.len() + 10;
pub const FIRST_SWEEP: usize = 0x2f2 + 24 * METALS.len();

/// A `DATA01.ICP` of the ICP-MS ChemStation with `n` sweeps, 1.5 s apart: sweep `k` has 10 + k counts of lead, 20 of iron, k of beryllium.
pub fn icp(n: usize) -> Vec<u8> {
    let mut b = vec![0u8; FIRST_SWEEP];
    let word = |at: usize| (at as u32 / 2 + 1).to_le_bytes();
    let mut put = |at: usize, v: &[u8]| b[at..at + v.len()].copy_from_slice(v);
    let text = |s: &str| [&[s.len() as u8], s.as_bytes()].concat();
    put(0, &[1, 0x32]);
    put(4, &text("ICP-MS DATA 3201"));
    put(0x18, &text("invented"));
    put(0xb2, &text(" 2 Jan 2020  03:04 pm"));
    put(0xda, &text("NEB"));
    put(0x142, &text("G0000A JP00000000"));
    put(0x104, &word(FIRST_SWEEP + n * SWEEP));
    put(0x108, &word(FIRST_SWEEP));
    put(0x116, &(n as u32).to_le_bytes());
    for (k, (mass, name, _)) in METALS.iter().enumerate() {
        put(0x2f2 + 24 * k, &mass.to_le_bytes());
        put(0x2f2 + 24 * k + 3, name.as_bytes());
    }
    let seconds = |k: usize| 1.5 * (k + 1) as f64;
    for k in 0..n {
        let counts = [10.0 + k as f32, 20.0, k as f32];
        b.extend((SWEEP as u16 / 2 + 1).to_le_bytes());
        b.extend(seconds(k).to_le_bytes());
        for v in [7 + 5 * METALS.len() as u16, 1, 0, METALS.len() as u16] {
            b.extend(v.to_le_bytes());
        }
        b.extend((56u16 * 20).to_le_bytes());
        b.extend(20f32.to_le_bytes());
        for ((mass, _, dwell), y) in METALS.iter().zip(counts) {
            b.extend((mass * 20).to_le_bytes());
            b.extend(dwell.to_le_bytes());
            b.extend(y.to_le_bytes());
        }
        b.extend([5, 0, 4, 0, 0, 0]);
        b.extend(counts.iter().sum::<f32>().to_le_bytes());
    }
    for k in 0..n {
        b.extend(word(FIRST_SWEEP + k * SWEEP));
        b.extend(seconds(k).to_le_bytes());
        b.extend(0.25f32.to_le_bytes());
        b.extend((30.0 + 2.0 * k as f32).to_le_bytes());
    }
    b
}

/// A SHRIMP `.op` with two spots of two scans and two masses; the lines end with a return.
pub fn op() -> Vec<u8> {
    let spot = |name: &str, minute: u32, first: u32| {
        [
            name.to_string(),
            format!("12:{minute:02}:10 19/ 8/2018"),
            "6".into(),
            "2".into(),
            "2".into(),
            "2.000\t10.000".into(),
            "1.5\t31.5".into(),
            "4.5\t34.5".into(),
            format!("{first}\t120"),
            "7\t9".into(),
            "3000".into(),
            "5000\t5100".into(),
            "5200\t5300".into(),
        ]
        .join("\r")
    };
    format!("{}\r\r{}\r", spot("A-1.1", 5, 100), spot("B-2.1", 25, 140)).into_bytes()
}

/// A SHRIMP `.xml` with one spot of two scans and two masses, the counts in two parts.
pub fn prawn() -> Vec<u8> {
    let entry = |label: &str, amu: f64| {
        format!("<entry><par name=\"label\" value=\"{label}\"/><par name=\"amu\" value=\"{amu}\"/><par name=\"count_time_sec\" value=\"2.0\"/></entry>")
    };
    let one = |t: f64, y: &str| {
        format!("<measurement><par name=\"time_stamp_sec\" value=\"{t}\"/><data name=\"a\">{y}</data><data name=\"SBM\">500,510</data></measurement>")
    };
    format!(
        "<?xml version=\"1.0\"?>\n<prawn_file><software_version>invented 1</software_version><runs>1</runs><run>\n<par name=\"title\" value=\"C-3.1\"/><par name=\"measurements\" value=\"2\"/><par name=\"scans\" value=\"2\"/>\n<run_table entries=\"2\">{}{}</run_table>\n<set><par name=\"date\" value=\"2020-01-02\"/><par name=\"time\" value=\"03:04:05\"/><scan number=\"1\">{}{}</scan><scan number=\"2\">{}{}</scan></set></run></prawn_file>\n",
        entry("204Pb", 203.97),
        entry("206Pb", 205.97),
        one(1.5, "1,2"),
        one(4.5, "50,51"),
        one(31.5, "0,4"),
        one(34.5, "60,61")
    )
    .into_bytes()
}

/// The flight times in nanoseconds of the ions of `trift`, pass by pass. The first of the second pass has no m/z.
pub const FLIGHTS: [&[u32]; 3] = [&[3000, 2000, 3000], &[500, 4000], &[2000]];

/// The head of a TRIFT `.raw` in version `version` of the layout: √(m/z) = microseconds - 1, bins of 0.5 ns.
pub fn trift_head(version: &str) -> Vec<u8> {
    let text = format!("SOFH\r\nTechnique: +TofSIMS\r\nFileType: RDSSM\r\nSoftwareVersion: WINCADENCE V4.2\r\nAcqFilename: invented.RAW\r\nAcqFileDate:  20  1  2  3: 4: 5\r\nOperator: someone\r\nCalibrated: no\r\nMass/Time: 1.0\r\nMassOffset: -1.0\r\nSpecBinSize: 0.50000\r\nSecIonPolarity: -\r\nRawFileFormatVersion: {version}\r\nHeaderSize: 512\r\nEOFH\r\n");
    let mut b = text.into_bytes();
    b.resize(512, b' ');
    b
}

/// A block of a TRIFT `.raw`, written `ms` after the start.
fn trift_block(kind: u16, ms: u32, records: &[[u32; 2]]) -> Vec<u8> {
    let mut b = kind.to_le_bytes().to_vec();
    b.extend(ms.to_le_bytes());
    b.extend([0xad; 6]);
    b.extend((8 * records.len() as u32).to_le_bytes());
    b.extend(records.iter().flatten().flat_map(|v| v.to_le_bytes()));
    b
}

/// A `.raw` of a TRIFT: three passes in two blocks, the marks of a pass that ends between them, and the block that ends the file.
pub fn trift() -> Vec<u8> {
    let ion = |t: &u32| [(1 << 31) | (t * 1000), (3 << 11) | 7];
    let mut list: Vec<[u32; 2]> = Vec::new();
    for (k, pass) in FLIGHTS.iter().enumerate() {
        if k > 0 {
            list.push([1 << 31, 1 << 30]);
        }
        list.extend(pass.iter().map(ion));
    }
    // the second pass starts in the first block and ends in the last one
    let (a, b) = list.split_at(5);
    [
        trift_head("3.0"),
        trift_block(1, 600, a),
        trift_block(2, 900, &[]),
        trift_block(3, 900, &[]),
        trift_block(1, 1500, b),
        trift_block(0, 1800, &[]),
    ]
    .concat()
}

/// Every file above by name.
pub fn all() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        ("ions.epos", ions(44)),
        ("ions.pos", ions(16)),
        ("hits.rhit", rhit(true)),
        ("tissue.bin", mibi()),
        ("slide.mcd", mcd()),
        ("grain.im", im(false)),
        ("old.im", im(true)),
        ("gas.sac", sac()),
        ("spots.op", op()),
        ("prawn.xml", prawn()),
        ("flow.datx", advion::datx()),
        ("metals.icp", icp(6)),
        ("replicates.icp", icp(3)),
        ("surface.raw", trift()),
    ]
}

/// The peaks of each spectrum of `nu`: time in samples, area. The third spectrum is in a second file, packed.
pub const AREAS: [&[(f32, f32)]; 3] = [
    &[(200.0, 5.0), (600.0, 1000.5)],
    &[(200.0, 0.0), (600.0, 2.0)],
    &[(200.0, 7.0)],
];

/// A run of an ICP-TOF of Nu Instruments, by the files of its folder: √(m/z) = 0.5 + 0.001 · nanoseconds, 100 ns before the first sample.
pub fn nu() -> Vec<(&'static str, Vec<u8>)> {
    let settings = br#"{"SampleName":"invented","AnalysisDateTime":"2020-01-02T03:04:05.1234567+01:00","MethodFile":"C:\\lab\\x.method","MassCalCoefficients":[0.5,0.001],"SegmentInfo":[{"Num":1,"AcquisitionPeriodNs":30000.0,"AcquisitionCount":2147483647,"AcquisitionTriggerDelayNs":4100.0}],"IntegrationRegions":[{"Start":1.5}]}"#;
    let one = |k: usize| {
        let mut b = Vec::new();
        for v in [1, 1, 100 * (k as u32 + 1), AREAS[k].len() as u32] {
            b.extend(v.to_le_bytes());
        }
        for (t, y) in AREAS[k] {
            b.extend(t.to_le_bytes());
            b.extend(y.to_le_bytes());
            b.extend([0; 5]);
        }
        b
    };
    let mut packed = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    std::io::Write::write_all(&mut packed, &one(2)).unwrap();
    vec![
        ("run.info", settings.to_vec()),
        (
            "integrated.index",
            br#"[{"FileNum":1,"FirstAcqNum":100},{"FileNum":2,"FirstAcqNum":300}]"#.to_vec(),
        ),
        ("1.integ", [one(0), one(1)].concat()),
        ("2.integ", packed.finish().unwrap()),
    ]
}
