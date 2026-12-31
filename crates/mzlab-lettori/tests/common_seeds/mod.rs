//! The seeds of the fuzz targets of the readers modules: the synthetic runs of the reader tests (invented numbers) in the form each target takes
//! (`tests/fuzz/ingressi_lettori.rs`). `examples/fuzz_seeds.rs` writes them for `semi.sh` of tests/fuzz/; `fuzz_readers.rs` checks that every one opens.
//! The crate that includes this module declares the `common*` modules, `agilent_synth` and `ingressi_lettori` at its root.
use crate::agilent_synth::{self, datams::encode_data_ms, lc};
use crate::common::andi::{andi_chromatogram, andi_ms, Run, FLAT_RUN};
use crate::common::mzxml::{mzxml, nest, run, FLAT};
use crate::common::shimadzu::*;
use crate::common::shimadzu_pda::pda;
use crate::common::shimadzu_qtof::{lcd_qtof_run, lcd_qtof_with, RUN};
use crate::common::{b64, mzml_di, scans, thermo::Raw, Cod};
use crate::ingressi_lettori::{
    pack, AGILENT, AXIMA, BRUKER, BRUKER_BAF, BRUKER_FLEX, BRUKER_FTMS, BRUKER_YEP, FASTFLIGHT,
    IMZML, WATERS,
};
use crate::{
    common_axima, common_baf, common_element, common_exchange, common_fastflight, common_flex,
    common_ftms, common_iarc, common_ims, common_imzml, common_iontof, common_isodat, common_jcamp,
    common_leco, common_peak_text, common_rare, common_sqlite, common_t2d,
    common_thermo_multi_uv as multi, common_traces, common_uep, common_uimf, common_waters,
    common_xms, common_yep,
};
use mzlab_core::numpress::Np;

/// The family (`lettori_<family>`), the name of the seed and its bytes.
pub type Seed = (&'static str, &'static str, Vec<u8>);

pub fn all() -> Vec<Seed> {
    let mut v = Vec::new();
    for (family, seeds) in [
        ("aperti", open_formats()),
        ("imzml", imzml()),
        ("andi", andi()),
        ("thermo", thermo()),
        ("agilent", agilent()),
        ("waters", waters()),
        ("shimadzu", shimadzu()),
        ("bruker", bruker()),
        ("brukerbaf", baf()),
        ("brukerflex", flex()),
        ("brukeryep", yep()),
        ("uimf", uimf()),
        ("hdf5", hdf5()),
        ("t2d", t2d()),
        ("isodat", isodat()),
        ("element", element()),
        ("xms", xms()),
        ("leco", leco()),
        ("uep", uep()),
        ("iontof", common_iontof::all()),
        ("rare", common_rare::all()),
        ("traces", traces()),
        ("jcamp", common_jcamp::files()),
        (
            "fastflight",
            vec![("run", pack(FASTFLIGHT, &common_fastflight::set("x")))],
        ),
        (
            "axima",
            vec![("spot", pack(AXIMA, &common_axima::set("x")))],
        ),
        (
            "brukerftms",
            vec![("signal", pack(BRUKER_FTMS, &common_ftms::folder("x.d", 2)))],
        ),
        ("exchange", common_exchange::files()),
        ("exchange", common_peak_text::files()),
    ] {
        v.extend(seeds.into_iter().map(|(name, b)| (family, name, b)));
    }
    v
}

type Named = Vec<(&'static str, Vec<u8>)>;

fn open_formats() -> Named {
    let few = &scans()[..4];
    let np = |intensities, zlib| mzml_di(few, Cod::Np { intensities, zlib }, None);
    let gz = {
        use std::io::Write;
        let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        e.write_all(&mzml_di(few, Cod::Nudo, None)).unwrap();
        e.finish().unwrap()
    };
    vec![
        ("zstd.mzML", mzml_di(few, Cod::Zstd, None)),
        ("slof.mzML", np(Np::Slof, false)),
        ("pic_zlib.mzML", np(Np::Pic, true)),
        ("plain.mzML.gz", gz),
        ("flat.mzXML", mzxml(&run(), FLAT)),
        (
            "nested.mzXML",
            mzxml(
                &nest(&run()),
                crate::common::mzxml::Opz {
                    nested: true,
                    ..FLAT
                },
            ),
        ),
        ("one.mzData", mzdata()),
    ]
}

fn mzdata() -> Vec<u8> {
    let array = |tag: &str, v: [f64; 3]| {
        let bytes: Vec<u8> = v.iter().flat_map(|x| x.to_le_bytes()).collect();
        format!(
            "<{tag}><data precision=\"64\" endian=\"little\" length=\"3\">{}</data></{tag}>",
            b64(&bytes)
        )
    };
    let arrays = array("mzArrayBinary", [100.25, 200.5, 300.75])
        + &array("intenArrayBinary", [10.0, 20.0, 30.0]);
    format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?><mzData version=\"1.05\"><description><admin><sampleName>one</sampleName></admin></description><spectrumList count=\"1\"><spectrum id=\"1\"><spectrumDesc><spectrumSettings><spectrumInstrument msLevel=\"1\" mzRangeStart=\"50\" mzRangeStop=\"500\"><cvParam cvLabel=\"psi\" accession=\"PSI:1000038\" name=\"TimeInMinutes\" value=\"0.1\"/><cvParam cvLabel=\"psi\" accession=\"PSI:1000037\" name=\"Polarity\" value=\"Positive\"/></spectrumInstrument></spectrumSettings></spectrumDesc>{arrays}</spectrum></spectrumList></mzData>").into_bytes()
}

fn andi() -> Named {
    let scaled = Run {
        v2: true,
        kind_mz: 3,
        mz_scale: Some(0.05),
        time_scale: Some((0.5, 1.0)),
        ..FLAT_RUN
    };
    vec![
        ("ms.cdf", andi_ms(&FLAT_RUN)),
        ("scaled.cdf", andi_ms(&scaled)),
        ("chromatogram.cdf", andi_chromatogram(40)),
    ]
}

fn thermo() -> Named {
    let tsq = |version| Raw::tsq(version, 6);
    let mut full = tsq(63);
    full.analog = vec![true, false];
    full.errors = vec![(0.25, "Warning: spray unstable".into())];
    full.trailer = (0..6).map(|k| (1.5 + k as f32, 1)).collect();
    let points = [(0.1, 5.0), (0.2, 7.0), (0.3, 6.0)];
    let analogs =
        [("UV_VIS_1", "mAU", true), ("Pump_A", "bar", false)].map(|(name, unit, stride_16)| {
            multi::AnalogSpec {
                name,
                unit,
                stride_16,
                points: &points,
            }
        });
    vec![
        ("tsq57.raw", tsq(57).bytes()),
        ("tsq60.raw", tsq(60).bytes()),
        ("tsq62.raw", tsq(62).bytes()),
        ("tsq63.raw", tsq(63).bytes()),
        ("logs_and_analog.raw", full.bytes()),
        ("orbitrap_uv.raw", multi::build_raw(4, &analogs, false)),
        ("two_ms.raw", multi::build_raw_two_ms(3, 2)),
        (
            "srm.meth",
            crate::common::ole::ole(&[("Dev/Text", method())]),
        ),
    ]
}

/// The text of an SRM method with one transition.
fn method() -> Vec<u8> {
    let mut b = b"Experiment Type: SRM\nCycle Time (sec): 0.600\nCompound Name | Start Time (min) | End Time (min) | Polarity | Precursor (m/z) | Product (m/z) | Collision Energy (V) | \n  Alpha | 1.000 | 2.800 | Positive | 200.100 | 90.200 | 12.500 | \n".to_vec();
    // past the size under which a stream lives in the mini stream
    b.resize(4100, b'\n');
    b
}

/// The files of an Agilent folder below `AcqData`.
fn acq_data(files: Vec<(&str, Vec<u8>)>) -> Vec<u8> {
    let named = |(n, b): (&str, Vec<u8>)| (format!("x.D/AcqData/{n}"), b);
    pack(AGILENT, &files.into_iter().map(named).collect::<Vec<_>>())
}

fn agilent() -> Named {
    let (scan, peak) = agilent_synth::encode(&agilent_synth::sample());
    let (scan32, peak32) = agilent_synth::encode_f32(&agilent_synth::sample());
    let ms = |t| {
        encode_data_ms(&[
            (t, vec![(2000, 10), (2020, 11)]),
            (t + 600, vec![(2040, 12)]),
        ])
    };
    vec![
        (
            "gcms",
            acq_data(vec![("MSScan.bin", scan), ("MSPeak.bin", peak)]),
        ),
        (
            "gcms_f32",
            acq_data(vec![("MSScan.bin", scan32), ("MSPeak.bin", peak32)]),
        ),
        ("lcms", lcms()),
        (
            "ims",
            pack(AGILENT, &common_ims::folder(&common_ims::frames(), 1)),
        ),
        (
            "chemstation",
            pack(
                AGILENT,
                &[
                    ("x.D/data.ms".into(), ms(60_000)),
                    ("x.D/dataSim.ms".into(), ms(60_300)),
                ],
            ),
        ),
        ("msd", pack(AGILENT, &[("x.D/MSD1.MS".into(), ms(60_000))])),
    ]
}

/// Two cycles of an MRM visit of two transitions in `MSPeak.bin` and a profile scan in `MSProfile.bin`, with the layout and a method.
fn lcms() -> Vec<u8> {
    let [scan, peak, profile] = lc::two_cycles();
    let method = "<Report><SCICDevicesXml>&lt;SectionInfo&gt;&lt;SectionType&gt;Parameter&lt;/SectionType&gt;&lt;Name&gt;MS Min Range (m/z)&lt;/Name&gt;&lt;Value&gt;100&lt;/Value&gt;&lt;/SectionInfo&gt;</SCICDevicesXml></Report>";
    acq_data(vec![
        ("MSScan.bin", scan),
        ("MSScan.xsd", lc::xsd("DataDependentScanParamType")),
        ("MSPeak.bin", peak),
        ("MSProfile.bin", profile),
        ("AcqMethod.xml", method.into()),
    ])
}

fn waters() -> Named {
    let folder = |mut files: Vec<(String, Vec<u8>)>| {
        for (name, _) in &mut files {
            name.insert_str(0, "x.raw/");
        }
        pack(WATERS, &files)
    };
    let mut analog = common_waters::folder_file();
    let mut inf = vec![0u8; 128];
    let mut row = vec![0u8; 85];
    let text = b"Pressure A\0$CC$,1.0,0,0,100,psi";
    row[4..4 + text.len()].copy_from_slice(text);
    inf.extend(row);
    let mut trace = vec![0u8; 128];
    for i in 0..5 {
        trace.extend((i as f32 * 0.5).to_le_bytes());
        trace.extend((100.0 + i as f32).to_le_bytes());
    }
    let external = "Function Parameters - Function 1 - TOF PARENT FUNCTION\r\n[MOBILITY]\r\nMaintain Mobility Separation\t\t\tYES\r\n";
    analog.extend([
        ("_CHROMS.INF".into(), inf),
        ("_CHRO001.DAT".into(), trace),
        ("_extern.inf".into(), external.into()),
    ]);
    vec![
        ("scan_and_mrm", folder(common_waters::folder_file())),
        ("analog", folder(analog)),
        ("flags", folder(common_waters::flags_folder(0x4C))),
    ]
}

fn shimadzu() -> Named {
    vec![
        ("scan.qgd", qgd(6)),
        ("scan_sim.qgd", qgd_scan_sim(6)),
        ("mrm.qgd", qgd_mrm(6)),
        ("2020.lcd", lcd2020_with(4, pda(3))),
        ("kinds.lcd", lcd2020_kinds()),
        ("mrm.lcd", lcd_tlm_events(4)),
        ("product.lcd", lcd_tlm_product(4, 9)),
        ("qtof.lcd", lcd_qtof_run(RUN)),
        ("qtof_pda.lcd", lcd_qtof_with(RUN, pda(3))),
    ]
}

fn bruker() -> Named {
    let folder = |kind: &str, (table, bin): (Vec<u8>, Vec<u8>)| {
        let name = |end: &str| format!("x.d/analysis.{kind}{end}");
        pack(BRUKER, &[(name(""), table), (name("_bin"), bin)])
    };
    let one = (common_sqlite::minimal_tdf(3), common_sqlite::block2());
    // a negative run with the mass calibration of a new control software, recalibrated twice
    let (tdf, bin) = common_sqlite::pasef::folder_negative(1, 40, 20);
    let recal = common_sqlite::recal::file(&[0.1, 0.2], 11);
    let recal = [
        ("x.d/analysis.tdf".into(), tdf),
        ("x.d/analysis.tdf_bin".into(), bin),
        ("x.d/calibration.sqlite".into(), recal),
    ];
    vec![
        ("one.tdf", folder("tdf", one)),
        (
            "pasef.tdf",
            folder("tdf", common_sqlite::pasef::folder_mobility(1, 40, 20, 2)),
        ),
        (
            "dia.tdf",
            folder("tdf", common_sqlite::sweep::folder(20, 25.0)),
        ),
        ("recalibrated", pack(BRUKER, &recal)),
        ("lines.tsf", folder("tsf", tsf())),
    ]
}

/// Two TSF frames of three lines each.
fn tsf() -> (Vec<u8>, Vec<u8>) {
    let (mut bin, mut at) = (Vec::new(), Vec::new());
    for f in 1..3u8 {
        at.push(bin.len() as i64);
        let tof = [20_000.0f64, 30_000.0, 40_000.0];
        let counts = [10.0f32, 500.0, 40.0].map(|y| y * f32::from(f));
        let mut lines: Vec<u8> = tof.iter().flat_map(|t| t.to_le_bytes()).collect();
        lines.extend(counts.iter().flat_map(|y| y.to_le_bytes()));
        let z = common_sqlite::raw_zstd(&lines);
        bin.extend((8 + z.len() as u32).to_le_bytes());
        bin.extend((z.len() as u32).to_le_bytes());
        bin.extend(z);
    }
    (common_sqlite::tdf_frames(&at, 3), bin)
}

fn baf() -> Named {
    let mut run = common_baf::every_kind();
    for s in &mut run.spectra {
        // short profiles: the fuzzer flips every part of the file
        if let Some((y, _)) = &mut s.profile {
            y.drain(..1980);
        }
    }
    let ami = common_baf::ami(&common_baf::tof10(common_baf::EASY, 0.0, None));
    let files = [
        ("x.d/analysis.baf".into(), run.bytes()),
        ("x.d/Calibrator.ami".into(), ami),
        (
            "x.d/chromatography-data.sqlite".into(),
            common_sqlite::lc::file(),
        ),
        (
            "x.d/calibration.sqlite".into(),
            common_sqlite::recal::file_of([10_000.0, 1.0, 0.0, 1e6], &[0.5], 40),
        ),
    ];
    vec![("kinds", pack(BRUKER_BAF, &files))]
}

fn flex() -> Named {
    let one = common_flex::Shot::ms("0_B1/1/1SRef", 10);
    let lift = common_flex::Shot::lift("0_B2/1/650.5.LIFT/1SRef", 40, 650.5);
    let mut big = common_flex::Shot::ms("0_B2/1/1SRef", 20);
    big.big_endian = true;
    big.calibrator = common_flex::fine();
    let short = |mut s: common_flex::Shot| {
        s.counts.truncate(600);
        s
    };
    let sample = |shots: Vec<common_flex::Shot>| {
        let shots: Vec<_> = shots.into_iter().map(short).collect();
        pack(BRUKER_FLEX, &common_flex::sample("x", &shots))
    };
    vec![
        ("one", sample(vec![one])),
        ("lift", sample(vec![lift, big])),
    ]
}

fn yep() -> Named {
    let run = common_yep::file(&common_yep::run());
    vec![("trap", pack(BRUKER_YEP, &common_yep::members("x.d", run)))]
}

fn imzml() -> Named {
    let seed = |i: common_imzml::Image| {
        let (x, b) = i.bytes();
        pack(IMZML, &[("x.imzML".into(), x), ("x.ibd".into(), b)])
    };
    vec![
        ("continuous", seed(common_imzml::Image::continuous())),
        ("processed", seed(common_imzml::Image::processed())),
    ]
}

fn t2d() -> Named {
    vec![
        ("ms.t2d", common_t2d::ms().bytes()),
        ("msms.t2d", common_t2d::msms().bytes()),
    ]
}

fn uep() -> Named {
    use common_uep::{package, pair, Ending};
    let one = [pair().remove(0)];
    vec![
        ("run.uep", package(&one, Ending::Index)),
        ("cut.uep", package(&one, Ending::Cut)),
    ]
}

fn leco() -> Named {
    let small = common_leco::Smp {
        spectra: 60,
        bins: 90,
        ..common_leco::profiles()
    };
    vec![
        ("run.peg", common_leco::peg().bytes()),
        ("inside.smp", common_leco::old().smp()),
        ("profiles.smp", small.bytes()),
    ]
}

fn isodat() -> Named {
    common_isodat::all()
}

fn element() -> Named {
    vec![("run.dat", common_element::run().bytes())]
}

fn traces() -> Named {
    let mut v = common_traces::files();
    v.push(("fid.gcd", crate::common::shimadzu_lss::gcd()));
    v
}

fn xms() -> Named {
    vec![
        ("mrm.xms", common_xms::mrm().bytes()),
        ("full.xms", common_xms::full().bytes()),
        ("kinds.xms", common_xms::kinds().bytes()),
        ("trap.sms", common_xms::sms::run()),
    ]
}

fn hdf5() -> Named {
    let run: &[u8] = include_bytes!("../data/hdf5/synth.mbi");
    let plain: &[u8] = include_bytes!("../data/hdf5/synth_plain.mbi");
    let tof: &[u8] = include_bytes!("../data/hdf5/synth.h5");
    vec![
        ("run.mbi", run.to_vec()),
        ("plain.mbi", plain.to_vec()),
        ("run.h5", tof.to_vec()),
        ("run.iarc", common_iarc::run()),
    ]
}

fn uimf() -> Named {
    let run = |old| {
        common_uimf::file(&common_uimf::Run {
            old,
            ..common_uimf::run()
        })
    };
    vec![("rows.uimf", run(false)), ("columns.uimf", run(true))]
}
