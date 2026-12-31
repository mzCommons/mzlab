//! Writes the synthetic Thermo, Bruker and ANDI datasets of the reader tests (invented numbers, no lab data) to a folder, so that
//! tests/test_lettori_parita.py can feed the same bytes to the .wasm modules and to `mzlab-cli file convert`. A test tool: it never enters a .wasm.
//!   sintetici OUTDIR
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
#[path = "../src/hiden/fixture.rs"]
mod common_hiden;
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
#[path = "../tests/common_mcf/mod.rs"]
mod common_mcf;
#[path = "../tests/common_minitdf/mod.rs"]
mod common_minitdf;
#[path = "../tests/common_peak_text/mod.rs"]
mod common_peak_text;
#[path = "../tests/common_rare/mod.rs"]
mod common_rare;
#[path = "../tests/common_sqlite/mod.rs"]
mod common_sqlite;
#[path = "../tests/common_t2d/mod.rs"]
mod common_t2d;
#[path = "../tests/common_traces/mod.rs"]
mod common_traces;
#[path = "../tests/common_uep/mod.rs"]
mod common_uep;
#[path = "../tests/common_uimf/mod.rs"]
mod common_uimf;
#[path = "../tests/common_xms/mod.rs"]
mod common_xms;
#[path = "../tests/common_yep/mod.rs"]
mod common_yep;

fn main() {
    let out = std::env::args().nth(1).expect("usage: sintetici OUTDIR");
    let out = Path::new(&out);
    let w = |rel: &str, b: Vec<u8>| {
        let p = out.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, b).unwrap();
    };
    w("thermo/synt.raw", common::thermo::Raw::tsq(63, 12).bytes());
    // one of every damaged unit: a controller before the MS one and an analog one that cannot be read, a scan pointing past the end, a record that does
    // not decode; every other scan and the sound analog channel are read
    let mut d = common::thermo::Raw::tsq(63, 12);
    (d.stray_first, d.analog) = (true, vec![true, false]);
    (d.entry_past_the_end, d.entry_too_big) = (Some(4), Some(7));
    w("thermo_damaged/damaged.raw", d.bytes());
    // the error log of the instrument: a level, an untagged text, a character past ASCII (`raw events`)
    let mut e = common::thermo::Raw::tsq(63, 12);
    e.errors = vec![
        (0.25, "Warning: spray unstable".into()),
        (0.75, "Reagent vial 1 at 40 °C".into()),
    ];
    w("thermo_events/events.raw", e.bytes());
    let tdf = common_sqlite::db(&common_sqlite::with_errors(common_sqlite::tdf_tables(
        &[0],
        3,
        &[1],
    )));
    w("bruker_events/events.d/analysis.tdf", tdf);
    w(
        "bruker_events/events.d/analysis.tdf_bin",
        common_sqlite::block2(),
    );
    // a run with the optical matrix of its diode array
    let pda = common::shimadzu_pda::pda(5);
    w(
        "shimadzu_pda/pda.lcd",
        common::shimadzu::lcd2020_with(2, pda),
    );
    w("bruker/synt.d/analysis.tdf", common_sqlite::minimal_tdf(3));
    w("bruker/synt.d/analysis.tdf_bin", common_sqlite::block2());
    tims_folders(&w);
    // a miniTDF export: one survey frame and one product spectrum
    for (name, bytes) in common_minitdf::folder(0) {
        w(&format!("bruker_mini/synt.d/{name}"), bytes);
    }
    // five frames, the copy of `tdf_bin` cut inside the fourth block: three spectra read, two counted as missing
    let b = common_sqlite::block2();
    let n = b.len() as i64;
    let tdf = common_sqlite::tdf_frames(&[0, n, 2 * n, 3 * n, 4 * n], 3);
    w("bruker_tagliato/tagliato.d/analysis.tdf", tdf);
    let bin: Vec<u8> = b.iter().copied().cycle().take(3 * b.len() + 9).collect();
    w("bruker_tagliato/tagliato.d/analysis.tdf_bin", bin);
    // three frames, the middle one naming a calibration that is not there: its spectrum is left out and counted, the other two are read
    let tdf = common_sqlite::db(&common_sqlite::tdf_tables(&[0, n, 2 * n], 3, &[1, 7, 1]));
    w("bruker_damaged/damaged.d/analysis.tdf", tdf);
    w(
        "bruker_damaged/damaged.d/analysis.tdf_bin",
        b.iter().copied().cycle().take(3 * b.len()).collect(),
    );
    whole_folders(&w);
    baf_folders(&w);
    // a numpress mzML with its terms in param groups, and the mzML the native reader writes from it (the module must write the same bytes)
    let grouped = common::np_groups::twins(mzlab_core::numpress::Np::Slof, true).1;
    let mut l = common::open(grouped.clone());
    w("numpress_groups/grouped.mzML", grouped);
    // the conversion the module's `to_mzml` runs (indexed mzML, standard compression, optical matrix on)
    let opz = mzlab_core::mzmlwrite::compression_options("standard").expect("standard");
    let conv = mzlab_core::readers_mzml::Conversion {
        steps: Some(&[]),
        opz: mzlab_core::mzmlwrite::Options { dad: true, ..opz },
        ..Default::default()
    };
    let native = conv.write(l.as_mut(), 0, Vec::new(), &mut |_, _| {});
    w("numpress_groups/native.mzML", native.expect("native write"));
    w(
        "andi/synt.cdf",
        common::andi::andi_ms(&common::andi::FLAT_RUN),
    );
}

/// Runs with the traces of an LC or a GC and no mass spectra.
fn traces(w: &dyn Fn(&str, Vec<u8>)) {
    for (name, b) in common_traces::files() {
        w(&format!("traces/{name}"), b);
    }
    w("traces/fid.gcd", common::shimadzu_lss::gcd());
    w("traces/detectors.lcd", common::shimadzu_lss::lcd());
    w("traces/lc.d/lc.unt", common_traces::unt(0.3));
    w("traces/lc.d/lc.u2", common_traces::u2());
    w("traces/gc.D/FID1A.ch", common_traces::ch());
    w("traces/gc.D/dad1.uv", common_traces::uv());
    // an injection of OpenLab with its spectra beside it
    let xsd = agilent_synth::lc::xsd("DataDependentScanParamType");
    w(
        "traces/lcms/run 1.dx",
        common_traces::dx::run(&[("MSData/MSScan.xsd", xsd)]),
    );
    for (end, b) in ["Scan", "Peak", "Profile"]
        .iter()
        .zip(agilent_synth::lc::two_cycles())
    {
        w(&format!("traces/lcms/run 1.MS{end}.bin"), b);
    }
}

/// timsTOF runs with the constants of the mobility and of the masses.
fn tims_folders(w: &dyn Fn(&str, Vec<u8>)) {
    // a PASEF cycle with the constants of the mobility ramp
    let (tdf, bin) = common_sqlite::pasef::folder_mobility(1, 400, 200, 2);
    w("bruker_mobility/ramp.d/analysis.tdf", tdf);
    w("bruker_mobility/ramp.d/analysis.tdf_bin", bin);
    // a negative run with a mass calibration of model 2, recalibrated twice after the acquisition
    let (tdf, bin) = common_sqlite::pasef::folder_negative(1, 400, 200);
    w("bruker_recal/minus.d/analysis.tdf", tdf);
    w("bruker_recal/minus.d/analysis.tdf_bin", bin);
    let recal = common_sqlite::recal::file(&[0.5, 0.25], 11);
    w("bruker_recal/minus.d/calibration.sqlite", recal);
}

/// The samples their writer gives as a list of files.
fn whole_folders(w: &dyn Fn(&str, Vec<u8>)) {
    // a flex sample: MS (one big endian, one with the high-precision correction) and LIFT spectra
    for shot in common_flex::plate() {
        for (name, bytes) in shot.files("bruker_flex/invented") {
            w(&name, bytes);
        }
    }
    // an image of the same series, its spectra in containers
    for (name, bytes) in common_mcf::run("invented.d", &common_mcf::image()) {
        w(&format!("bruker_flex_image/{name}"), bytes);
    }
    // an image of an FT-ICR in the same containers
    for (name, bytes) in common_mcf::icr::run("invented.d", &common_mcf::icr::image()) {
        w(&format!("bruker_mcf/{name}"), bytes);
    }
    // an Agilent run with ion mobility: four frames of six drift bins
    for (name, bytes) in common_ims::folder(&common_ims::frames(), 1) {
        w(&format!("agilent_ims/{name}"), bytes);
    }
    // an ion-trap run: MS, MS2 in both polarities, MS3, a spectrum of lines alone
    for (name, bytes) in common_yep::members("invented.d", common_yep::file(&common_yep::run())) {
        w(&format!("bruker_yep/{name}"), bytes);
    }
}

/// Text spectra and files of IONTOF, of the rare instruments and of TOFWERK.
fn misc_files(w: &dyn Fn(&str, Vec<u8>)) {
    // spectra saved as plain text, one for each layout
    for (name, b) in common_peak_text::files() {
        w(&format!("peak-text/{name}"), b);
    }
    // the files of the IONTOF instruments
    for (name, b) in common_iontof::all() {
        w(&format!("iontof/{name}"), b);
    }
    // the files of rare instruments
    for (name, b) in common_rare::all() {
        w(&format!("rare/{name}"), b);
    }
    for (name, b) in common_rare::nu() {
        w(&format!("rare/line/{name}"), b);
    }
    // runs of a TOFWERK instrument: spectra, segments, blocks, the sum alone, the areas alone
    for (name, b) in [
        ("run", &include_bytes!("../tests/data/hdf5/synth.h5")[..]),
        (
            "segments",
            include_bytes!("../tests/data/hdf5/synth_segments.h5"),
        ),
        (
            "blocks",
            include_bytes!("../tests/data/hdf5/synth_blocks.h5"),
        ),
        ("sum", include_bytes!("../tests/data/hdf5/synth_sum.h5")),
        ("areas", include_bytes!("../tests/data/hdf5/synth_areas.h5")),
    ] {
        w(&format!("tofwerk/{name}.h5"), b.to_vec());
    }
}

/// An `analysis.baf` with a spectrum of each kind and coding: with its recalibration, and with a copy of it cut short.
fn baf_folders(w: &dyn Fn(&str, Vec<u8>)) {
    let mut c = common_baf::EASY;
    c[3] *= 1.0 + 20e-6;
    let ami = common_baf::ami(&common_baf::tof10(c, 0.0, None));
    let half = ami[..ami.len() / 2].to_vec();
    for (folder, ami) in [
        ("bruker_baf/invented.d", ami),
        ("bruker_baf_cut/cut.d", half),
    ] {
        w(
            &format!("{folder}/analysis.baf"),
            common_baf::every_kind().bytes(),
        );
        w(&format!("{folder}/Calibrator.ami"), ami);
    }
    // a run with what the LC measured beside it
    w(
        "bruker_lc/lc.d/analysis.baf",
        common_baf::every_kind().bytes(),
    );
    w(
        "bruker_lc/lc.d/chromatography-data.sqlite",
        common_sqlite::lc::file(),
    );
    // two images: one m/z array for every pixel, and one each
    for (name, i) in [
        ("continuous", common_imzml::Image::continuous()),
        ("processed", common_imzml::Image::processed()),
    ] {
        let (x, b) = i.bytes();
        w(&format!("imzml/{name}.imzML"), x);
        w(&format!("imzml/{name}.ibd"), b);
    }
    instrument_files(w);
}

fn instrument_files(w: &dyn Fn(&str, Vec<u8>)) {
    // one-spectrum files of a TOF/TOF, MS and MS/MS
    for (name, one) in [("ms", common_t2d::ms()), ("msms", common_t2d::msms())] {
        w(&format!("t2d/{name}.t2d"), one.bytes());
    }
    // runs of a triple quadrupole of Varian or Bruker: transitions, a full scan, every other kind of scan
    for (name, run) in [
        ("mrm", common_xms::mrm()),
        ("full", common_xms::full()),
        ("kinds", common_xms::kinds()),
    ] {
        w(&format!("xms/{name}.xms"), run.bytes());
    }
    // runs of a LECO time-of-flight: integer masses alone and inside a `.smp`, GCxGC, and the profiles of the newer files
    for (name, b) in [
        ("run.peg", common_leco::peg().bytes()),
        ("inside.smp", common_leco::gcxgc().smp()),
        ("profiles.smp", common_leco::profiles().bytes()),
    ] {
        w(&format!("leco/{name}"), b);
    }
    // a package of UNIFI with one injection, the same cut short, and one with two
    let one = [common_uep::pair().remove(1)];
    for (name, b) in [
        (
            "one.uep",
            common_uep::package(&one, common_uep::Ending::Index),
        ),
        (
            "cut.uep",
            common_uep::package(&one, common_uep::Ending::Cut),
        ),
        (
            "two.uep",
            common_uep::package(&common_uep::pair(), common_uep::Ending::Index),
        ),
    ] {
        w(&format!("uep/{name}"), b);
    }
    misc_files(w);
    // the kinds of file of an isotope-ratio instrument, and a run of a sector field ICP-MS
    for (name, b) in common_isodat::all() {
        w(&format!("isodat/{name}"), b);
    }
    w("iarc/run.iarc", common_iarc::run());
    w("element/run.dat", common_element::run().bytes());
    traces(w);
    // spectra as labelled text: a profile of JEOL, a library, the scans of a run
    w("jcamp/profile.jpf", common_jcamp::jpf());
    w("jcamp/profile.jsp", common_jcamp::jpf());
    w("jcamp/library.jdx", common_jcamp::library());
    w("jcamp/series.jdx", common_jcamp::series());
    // the other small formats: the same spectra, traces and diode array in each
    for (name, b) in common_fastflight::set("MsData") {
        w(&format!("fastflight/{name}"), b);
    }
    for (name, b) in common_axima::set("Spot0001") {
        w(&format!("axima/{name}"), b);
    }
    for (name, b) in common_hiden::experiment("gas") {
        w(&format!("hiden/{name}"), b);
    }
    for (name, b) in common_ftms::folder("run.d", 3) {
        w(&format!("ftms/{name}"), b);
    }
    for (name, b) in common_exchange::files() {
        w(&format!("exchange/{name}"), b);
    }
    w("xms/trap.sms", common_xms::sms::run());
    // two runs of a MOBILion instrument, written by h5py
    let run: &[u8] = include_bytes!("../tests/data/hdf5/synth.mbi");
    let plain: &[u8] = include_bytes!("../tests/data/hdf5/synth_plain.mbi");
    w("mbi/run.mbi", run.to_vec());
    w("mbi/plain.mbi", plain.to_vec());
    // an ion-mobility run in both layouts of the parameters
    for (name, old) in [("rows", false), ("columns", true)] {
        let run = common_uimf::Run {
            old,
            ..common_uimf::run()
        };
        w(&format!("uimf/{name}.uimf"), common_uimf::file(&run));
    }
}
