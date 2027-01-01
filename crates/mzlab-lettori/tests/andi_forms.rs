//! The other forms of an ANDI file: netCDF in the 64-bit data format and netCDF-4 (`data/andi`, written by the netCDF4 library of Unidata with
//! invented values), a spectral library without times, copies cut short and the draft of the standard that calls the points `raw_data`.
#![allow(clippy::unwrap_used)]

mod common;

use common::andi::*;
use mzlab_core::readers::{Limits, Reader};

fn open(name: &str, bytes: Vec<u8>) -> Box<dyn Reader> {
    mzlab_lettori::open(common::file_set(name, bytes), &Limits::sito()).unwrap()
}

fn fixture(name: &str) -> Box<dyn Reader> {
    let p = format!("{}/tests/data/andi/{name}", env!("CARGO_MANIFEST_DIR"));
    open(name, std::fs::read(p).unwrap())
}

#[test]
fn cdf5_and_netcdf4_read_like_netcdf3() {
    for name in ["ms_cdf5.cdf", "ms_nc4.cdf"] {
        let mut l = fixture(name);
        let rt: Vec<f64> = l.index(0).unwrap().iter().map(|s| s.rt).collect();
        assert_eq!(rt, [1.0, 2.0, 3.0], "{name}");
        let s = l.scan(0, 2).unwrap();
        assert_eq!(s.mz, [100.5, 200.25], "{name}");
        assert_eq!(s.intensity, [50.0, 60.0], "{name}");
    }
}

/// Compressed as `nccopy -d` or a program with compression writes it: deflate with shuffle, and Fletcher-32, which netCDF-4 puts before the deflate.
#[test]
fn a_compressed_netcdf4_with_checksums_opens() {
    let mut l = fixture("ms_nc4_filters.cdf");
    let rt: Vec<f64> = l.index(0).unwrap().iter().map(|s| s.rt).collect();
    assert_eq!(rt, [1.0, 2.0, 3.0]);
    let s = l.scan(0, 2).unwrap();
    assert_eq!(s.mz, [100.5, 200.25]);
    assert_eq!(s.intensity, [50.0, 60.0]);
}

#[test]
fn a_netcdf4_chromatogram_opens() {
    let mut l = fixture("chrom_nc4.cdf");
    let c = l.chromatogram(0, "UV").unwrap();
    assert_eq!(c.time, [0.0, 0.5, 1.0, 1.5]);
    assert_eq!(c.intensity, [1.0, 2.0, 3.0, 4.0]);
    assert_eq!(c.unit, "mAU");
}

fn library(kind: &str, extra: Vec<Vb>) -> Vec<u8> {
    let mut vars = vec![
        var("scan_index", &[0], 4, vec![0.0, 1.0]),
        var("point_count", &[0], 4, vec![1.0, 1.0]),
        var("mass_values", &[1], 5, vec![100.0, 200.0]),
        var("intensity_values", &[1], 5, vec![5.0, 7.0]),
    ];
    vars.extend(extra);
    let dims = [("scan_number", 2), ("point_number", 2)];
    let g = vec![("experiment_type".to_string(), t(kind))];
    cdf(false, &dims, &g, &vars, 0)
}

#[test]
fn a_library_without_times_opens_and_says_so() {
    let mut l = open("a.cdf", library("Library Mass Spectrum", Vec::new()));
    assert!(l.losses(0).unwrap().no_times);
    assert_eq!(l.scan(0, 1).unwrap().mz, [200.0]);
    // the variable of the times, all of them fills, says the same
    let never = var("scan_acquisition_time", &[0], 6, vec![-9999.0; 2]);
    let mut l = open("a.cdf", library("", vec![never]));
    assert!(l.losses(0).unwrap().no_times);
    // a run that is no library and has no variable of the times lost it
    let e = mzlab_lettori::open(
        common::file_set("a.cdf", library("", Vec::new())),
        &Limits::sito(),
    );
    assert_eq!(e.err().unwrap().key, "err.file.cdfDamaged");
}

#[test]
fn a_time_that_only_some_scans_lack_is_damage() {
    let some = var("scan_acquisition_time", &[0], 6, vec![1.0, -9999.0]);
    let file = common::file_set("a.cdf", library("", vec![some]));
    let e = mzlab_lettori::open(file, &Limits::sito());
    assert_eq!(e.err().unwrap().key, "err.file.cdfDamaged");
}

fn chromatogram(points: &str, scaled: bool) -> Vec<u8> {
    let mut y = var(points, &[0], 5, (1..=100).map(f64::from).collect());
    if scaled {
        y.att = vec![
            ("ordinate_scale_factor".into(), At::N(6, vec![2.0])),
            ("ordinate_offset".into(), At::N(6, vec![1.0])),
        ];
    }
    let vars = vec![var("actual_sampling_interval", &[], 5, vec![60.0]), y];
    let g = vec![("detector_name".to_string(), t("UV"))];
    cdf(false, &[("point_number", 100)], &g, &vars, 0)
}

#[test]
fn a_cut_chromatogram_gives_the_points_it_holds_and_says_it_is_cut() {
    let mut whole = chromatogram("ordinate_values", false);
    whole.truncate(whole.len() - 200);
    let mut l = open("a.cdf", whole);
    let c = l.chromatogram(0, "UV").unwrap();
    assert_eq!(c.intensity.len(), 50);
    assert_eq!(c.time.last(), Some(&49.0));
    assert!(l.losses(0).unwrap().partial());
}

#[test]
fn the_draft_raw_data_is_read_with_its_scaling() {
    let mut l = open("a.cdf", chromatogram("raw_data", true));
    let c = l.chromatogram(0, "UV").unwrap();
    assert_eq!(c.intensity[..3], [3.0, 5.0, 7.0]);
    assert!(!l.losses(0).unwrap().partial());
}

#[test]
fn an_export_stopped_before_writing_numrecs_gives_the_scans_it_holds() {
    let file = andi_ms(&FLAT_RUN);
    let whole = open("a.cdf", file.clone()).index(0).unwrap().len();
    let mut stopped = file;
    stopped[4..8].fill(0);
    let mut l = open("a.cdf", stopped);
    assert_eq!(l.index(0).unwrap().len(), whole);
    assert!(l.losses(0).unwrap().partial());
}

#[test]
fn scans_left_as_fills_by_a_stopped_export_are_missing() {
    let file = andi_ms(&FLAT_RUN);
    let whole = open("a.cdf", file.clone());
    let n = whole.samples()[0].scansioni;
    let mut stopped = file;
    stopped[4..8].fill(0);
    // the records are m/z and intensity: the last one is the last point of the last scan
    let end = stopped.len();
    stopped[end - 8..].copy_from_slice(
        &[
            9.969_21e36_f32.to_be_bytes(),
            (-2_147_483_647_i32).to_be_bytes(),
        ]
        .concat(),
    );
    let mut l = open("a.cdf", stopped);
    assert!(l.index(0).unwrap().len() < n);
    assert!(l.losses(0).unwrap().partial());
}

#[test]
fn a_cut_delay_is_damage_and_never_a_delay_of_zero() {
    // the last variable of the file, cut by one byte: the points are whole, their start is not
    for name in ["actual_delay_time", "actual_sampling_interval"] {
        let other = match name {
            "actual_delay_time" => "actual_sampling_interval",
            _ => "actual_delay_time",
        };
        let vars = vec![
            var("ordinate_values", &[0], 6, vec![11.0, 22.0]),
            var(other, &[], 6, vec![60.0]),
            var(name, &[], 6, vec![60.0]),
        ];
        let mut file = cdf(false, &[("point_number", 2)], &[], &vars, 0);
        file.pop();
        let e = mzlab_lettori::open(common::file_set("a.cdf", file), &Limits::sito());
        assert_eq!(e.err().unwrap().key, "err.file.cdfDamaged", "{name}");
    }
}

/// A chromatogram with the peak table of the program that wrote it: two peaks, the second without a name and without an amount.
fn with_peaks(area_dim: usize) -> Vec<u8> {
    let mut y = var("ordinate_values", &[0], 5, vec![1.0; 10]);
    y.att = vec![("units".into(), t("mAU"))];
    let vars = vec![
        var("actual_sampling_interval", &[], 5, vec![60.0]),
        y,
        var("peak_retention_time", &[1], 5, vec![120.0, 300.0]),
        var("peak_amount", &[1], 5, vec![2.5, -9999.0]),
        car("peak_name", &[1, 2], "alpha", 16),
        var(
            "peak_area",
            &[area_dim],
            5,
            vec![10.0, 20.0, 30.0][..if area_dim == 1 { 2 } else { 3 }].to_vec(),
        ),
    ];
    let dims = [
        ("point_number", 10),
        ("peak_number", 2),
        ("other", 3),
        ("name_length", 8),
    ];
    let vars: Vec<Vb> = vars
        .into_iter()
        .map(|mut v| {
            if v.name == "peak_name" {
                v.dims = vec![1, 3];
            }
            v
        })
        .collect();
    let g = vec![("peak_amount_unit".to_string(), t("ppm"))];
    cdf(false, &dims, &g, &vars, 0)
}

fn method_of(bytes: Vec<u8>) -> String {
    open("a.cdf", bytes).method(0).unwrap()
}

#[test]
fn the_peak_table_of_the_file_is_in_its_method_document() {
    let doc = method_of(with_peaks(1));
    let table = "\"vendor_peaks\":{\"rows\":[{\"rt_min\":2,\"amount\":2.5,\"area\":10,\"name\":\"alpha\"},{\"rt_min\":5,\"area\":20}],\
                 \"rows_total\":2,\"amount_unit\":\"ppm\"}";
    assert!(doc.contains(table), "{doc}");
    assert!(!doc.contains("\"warnings\""), "{doc}");
}

#[test]
fn a_column_that_does_not_fit_or_was_cut_is_said_and_gives_no_other_values() {
    let doc = method_of(with_peaks(2));
    assert!(doc.contains("vendor_peaks.peak_area"), "{doc}");
    assert!(!doc.contains("\"area\""), "{doc}");
    let mut cut = with_peaks(1);
    cut.truncate(cut.len() - 4);
    let doc = method_of(cut);
    assert!(
        doc.contains("{\"key\":\"meta.truncated\",\"place\":\"vendor_peaks\"}"),
        "{doc}"
    );
    assert!(doc.contains("\"area\":10"), "{doc}");
    assert!(!doc.contains("\"area\":20"), "{doc}");
}
