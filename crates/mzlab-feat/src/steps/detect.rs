//! `features.estimate`, `features.detect` and `features.ms2_link`: the parameters of `trace::Params`, `params::estimate` and `ms2::Ms2Params`.

use mzlab_core::step::{
    Algorithm, Applicability, DataType, Facets, Param, Port, Reference, RunsIn, Status, Step,
};

use mzlab_core::json::Value;

use super::detect_presets::{grid_touch_param, presets};
use super::{FEAT_CEILING, FEAT_WASM};

fn feat_runs_in() -> RunsIn {
    RunsIn {
        wasm: Some(FEAT_WASM),
        wasm_ceiling_bytes: Some(FEAT_CEILING),
        native: true,
    }
}

fn ms1() -> Facets {
    Facets {
        ms_levels: vec![1],
        ..Facets::default()
    }
}

fn polarity() -> Param {
    Param::choice_num("polarity", "Polarity", &[1.0, -1.0, 0.0])
        .default_num(1.0)
        .doc("1 positive, -1 negative, 0 all MS1 scans")
}

fn axis() -> Param {
    Param::choice("axis", "m/z axis", &["ppm", "Da"])
        .default_str("ppm")
        .advanced()
}

pub(super) fn estimate() -> Step {
    Step {
        ins: vec![Port::new("index", DataType::Mzidx, "Scan index")
            .many()
            .requires(ms1())],
        outs: vec![Port::new("estimates", DataType::Qc, "Measured parameters and their proofs").many()],
        params: vec![
            polarity(),
            axis(),
            Param::number("hint_between", "Nominal hint: rows between heights")
                .min(0.0)
                .max(1.0)
                .default_num(crate::nominal_hint::CUT_BETWEEN)
                .doc("Unit axis only: names the nominal profile when this share of rows lies between the two heights.")
                .advanced(),
            Param::number("hint_split", "Nominal hint: ions split across grids")
                .min(0.0)
                .max(1.0)
                .default_num(crate::nominal_hint::CUT_SPLIT)
                .doc("Unit axis only: names the nominal profile when this share of rows is one ion split across the two grids.")
                .advanced(),
            Param::number("band_width", "Blank bands: width (Da)")
                .min(0.0)
                .max(1000.0)
                .default_num(0.0)
                .doc("Width of the m/z bands of the bands member (median feature height per band); 0 writes no bands.")
                .advanced(),
        ],
        runs_in: feat_runs_in(),
        errors: vec!["error.memoryBudget", "err.file.index"],
        per_item: true,
        ..Step::core(
            "features.estimate",
            "Estimate parameters",
            "Measures the noise floor, the m/z tolerance, the peak width and the dead time of each file from its own data and writes the proofs; it proposes values, the next step decides.",
        )
    }
}

/// The switch of the profile guard (`lrscreen`, unit and high resolution).
fn centroid_param() -> Param {
    Param::choice("centroid", "Centroid profile scans", &["auto", "on", "off"])
        .default_str("auto")
        .doc("auto centroids a file whose MS1 scans are mostly profile mode (the engine of spectra.centroid) before detecting, at unit and at high resolution; on does it for every file with profile scans; off detects the profile points as they are")
        .tip("auto centroids mostly-profile files before detecting; on forces it, off keeps profile points.")
        .advanced()
}

/// `err.flow.detect.polarity`: polarity 0 on a file that switches polarity (`nature::one_polarity`).
const DETECT_ERRORS: [&str; 4] = [
    "error.memoryBudget",
    "err.file.index",
    "error.badRecipe",
    "err.flow.detect.polarity",
];

/// The levels and the m/z tolerance: left empty, each file gives its own.
fn levels() -> Vec<Param> {
    vec![
        Param::number("floor", "Noise floor")
            .min(0.0)
            .default_num(20_000.0)
            .unit("counts")
            .estimate()
            .doc("Points below are ignored; left empty, it is estimated from the intensity histogram"),
        Param::number("min_height", "Minimum height")
            .min(0.0)
            .default_num(200_000.0)
            .unit("counts")
            .estimate(),
        Param::number("mz_tol", "m/z tolerance")
            .min(1.0)
            .max(100.0)
            .default_num(crate::recipe::MZ_TOL)
            .unit("ppm")
            .estimate()
            .doc("High resolution: half window of the trace of an ion"),
    ]
}

pub(super) fn detect() -> Step {
    let mut params = vec![polarity()];
    params.extend(levels());
    params.extend([
        axis(),
        Param::pair("rt_range", "RT range", 0.0)
            .unit("min")
            .doc("Optional [min, max]: only rows eluting inside are kept, for every file; left empty, all rows"),
        Param::number("mass_defect", "Mass defect")
            .unit("Da")
            .estimate()
            .doc("Unit axis only: fractional part of m/z where the strong peaks pile up; measured on the file when left empty")
            .advanced(),
        Param::integer("min_points", "Minimum points")
            .min(2.0)
            .default_num(5.0)
            .advanced(),
        Param::integer("max_gap", "Maximum gap")
            .min(0.0)
            .default_num(1.0)
            .unit("scans")
            .doc("Scans a trace may miss between two of its points; 0 = consecutive scans")
            .advanced(),
        Param::integer("long_trace", "Long trace")
            .min(1.0)
            .default_num(400.0)
            .unit("scans")
            .doc("A trace longer than this is background and is not taken")
            .advanced(),
        Param::number("merge_overlap", "Merge overlap")
            .min(0.0)
            .max(1.0)
            .default_num(0.0)
            .doc("Rows within the mass tolerance are one ion when their scans overlap by this share of the shorter trace")
            .advanced(),
        Param::integer("budget", "Working memory")
            .min(1.0)
            .default_num(96_000_000.0)
            .unit("bytes")
            .noresult()
            .advanced(),
    ]);
    params.extend(trace_choices());
    params.extend(noise_gates());
    params.push(centroid_param());
    params.extend(isotope_params());
    Step {
        // 2: `max_gap` counts the missed scans (1 counted the scan distance); `flow::migrate` converts a saved @1
        version: 3,
        cv: Some("MS:1000035"),
        ins: vec![Port::new("index", DataType::Mzidx, "Scan index")
            .many()
            .requires(ms1())],
        outs: vec![Port::new("peaks", DataType::Peaks, "Features of each file").many()],
        params,
        runs_in: feat_runs_in(),
        errors: DETECT_ERRORS.to_vec(),
        algorithms: algorithms(),
        default_algorithm: Some("masstrace"),
        per_item: true,
        presets: presets(),
        default_preset: Some("hr"),
        ..Step::core(
            "features.detect",
            "Detect features",
            "Finds the chromatographic peaks of the MS1 scans of each file, with their quality, isotopologues and families. The parameters are common to every algorithm; each algorithm adds its own.",
        )
    }
}

/// The isotope grouping of each file: the averagine grouping by default, or the isotope grouper of mzmine with the `iso_*` settings.
fn isotope_params() -> Vec<Param> {
    vec![
        Param::choice("isotopes", "Isotope grouping", &["averagine", "grouper", "finder"])
            .default_str("averagine")
            .doc("averagine tests natural ratios; grouper (mzmine) groups by m/z and RT; finder (mzmine) reads each apex spectrum")
            .advanced(),
        Param::number("iso_ppm", "Isotope m/z tolerance")
            .min(0.0)
            .default_num(5.0)
            .unit("ppm")
            .doc("grouper only: m/z tolerance of an isotope step, the larger of this and the absolute one")
            .advanced(),
        Param::number("iso_abs_da", "Isotope absolute tolerance")
            .min(0.0)
            .default_num(0.0015)
            .unit("Da")
            .doc("grouper only: absolute lower bound of the m/z tolerance")
            .advanced(),
        Param::number("iso_rt_tol", "Isotope RT tolerance")
            .min(0.0)
            .default_num(0.05)
            .unit("min")
            .doc("grouper only: largest RT distance of an isotopologue to the start row")
            .advanced(),
        Param::integer("iso_max_charge", "Isotope largest charge")
            .min(1.0)
            .max(3.0)
            .default_num(2.0)
            .doc("grouper only: the charges tried, from 1 up to this")
            .advanced(),
        Param::boolean("iso_monotonic", "Only heavier isotopes")
            .default_bool(false)
            .doc("grouper only: look only above the start row")
            .advanced(),
        Param::choice("iso_representative", "Group representative", &["most_intense", "lowest_mz"])
            .default_str("most_intense")
            .doc("grouper only: the row of a group that is not marked as an isotopologue")
            .advanced(),
        Param::number("finder_ppm", "Finder m/z tolerance")
            .min(0.0)
            .default_num(15.0)
            .unit("ppm")
            .doc("finder only: m/z tolerance in the spectrum, the larger of this and the absolute one")
            .advanced(),
        Param::number("finder_abs_da", "Finder absolute tolerance")
            .min(0.0)
            .default_num(0.005)
            .unit("Da")
            .doc("finder only: absolute lower bound of the m/z tolerance")
            .advanced(),
        Param::integer("finder_max_charge", "Finder largest charge")
            .min(1.0)
            .max(5.0)
            .default_num(3.0)
            .doc("finder only: the charges tried, from 1 up to this")
            .advanced(),
        Param::text("finder_elements", "Finder elements")
            .default_str("H,C,N,O,S")
            .doc("finder only: comma-separated elements whose isotopes are looked for")
            .advanced(),
        Param::boolean("finder_require_c13", "Require a 13C peak")
            .default_bool(true)
            .doc("finder only: a charge counts only with a 13C peak")
            .advanced(),
        Param::boolean("finder_auto", "Heavy elements from the spectrum")
            .default_bool(true)
            .doc("finder only: Cl, Br, S and Si seen in the spectrum widen the expected pattern")
            .advanced(),
    ]
}

/// How the pieces of a trace are joined and where the area of a row comes from: `window` and `wide` at high resolution, `channel` and `strict` in the unit preset.
fn trace_choices() -> Vec<Param> {
    vec![
        Param::choice("area_from", "Area from", &["channel", "window", "xic"])
            .default_str("xic")
            .doc("Xic integrates the quality trace of the row by trapezoid on the real retention times, so scans spaced unevenly by MS2 events keep their weight; an area from the foot is always this one; window (the former default) sums every point of the quality window over the row's scans.")
            .tip("Xic integrates the quality trace by trapezoid on the real retention times; window sums it over the row.")
            .advanced(),
        Param::choice("area_base", "Area base", &["foot", "zero"])
            .default_str("foot")
            .doc("Foot measures each peak above the line between its two feet: the median of the 10 scans beyond each side, with the limits drawn in to where the signal meets it. Zero counts everything down to zero, background included, with the area of area_from.")
            .tip("Foot takes the background under each peak out of its area; zero counts everything down to zero.")
            .advanced(),
        Param::choice("stitch", "Stitch", &["strict", "wide"])
            .default_str("wide")
            .doc("Wide also joins touching low pieces of neighbouring channels, so an ion whose m/z wanders ±3 ppm stays one row.")
            .tip("Wide (default at high resolution) joins touching low pieces of neighbouring channels so a wandering ion stays one row.")
            .advanced(),
    ]
}

/// The two gates against noise rows (`lrnoise`), the S/N gate on by default only in the unit profile, and the reach of the unit-axis grid merge.
fn noise_gates() -> Vec<Param> {
    vec![
        Param::number("min_width", "Minimum width")
            .min(0.0)
            .default_num(0.0)
            .doc("Drops features narrower than this share of the typical peak width of the file; 0 = off")
            .advanced(),
        Param::number("min_snr", "Minimum S/N")
            .min(0.0)
            .default_num(0.0)
            .doc("A feature whose apex is below this many times the noise of its flanks is dropped; 0 = off")
            .tip("Drops features below this S/N (apex over the flank median, divided by 1.4826 MAD of the raw flanks).")
            .advanced(),
        Param::number("min_sigma", "Minimum significance")
            .min(0.0)
            .estimate()
            .doc("A feature whose ions, without its highest scan, rise less than this many sigmas over the background beside it is dropped; 0 = off; left empty, 5 where the levels of a unit-resolution file are measured, else 0")
            .tip("Drops features that random noise can make; left empty, 5 on unit-resolution data and 0 at high resolution.")
            .advanced(),
        grid_touch_param(),
    ]
}

fn algorithms() -> Vec<Algorithm> {
    vec![masstrace(), centwave(), adap_localmin(), threshold()]
}

fn masstrace() -> Algorithm {
    Algorithm {
        id: "masstrace",
        version: 1,
        title: "Mass traces",
        doc: "Builds mass traces scan by scan and cuts them at the minima; defaults and fields of trace::Params in crates/mzlab-feat/src/trace.rs.",
        references: Vec::new(),
        applicability: Applicability {
            resolution: vec!["hr", "lr"],
            spectrum_mode: vec!["centroid", "profile"],
            ..Applicability::default()
        },
        params: Vec::new(),
        status: Status::Available,
    }
}

fn centwave() -> Algorithm {
    Algorithm {
        id: "centwave",
        version: 1,
        title: "CentWave",
        doc: "Regions of interest in m/z, then a continuous wavelet transform over the expected peak widths.",
        references: vec![Reference {
            doi: "10.1186/1471-2105-9-504",
            citation_key: "tautenhahn2008highly",
            note: "CentWave: ROI detection and the wavelet peak model",
        }],
        applicability: Applicability {
            resolution: vec!["hr"],
            spectrum_mode: vec!["centroid"],
            peak_fwhm_s: Some((2.0, 60.0)),
            note: "High resolution centroided data with a known range of peak widths",
            ..Applicability::default()
        },
        params: vec![
            Param::number("ppm", "m/z deviation").min(0.0).default_num(25.0).unit("ppm"),
            Param::pair("peak_width_s", "Peak width", 0.0)
                .default_pair(5.0, 30.0)
                .unit("s"),
            Param::number("snr", "Signal to noise").min(0.0).default_num(10.0),
            Param::boolean("broad_peaks", "Broad peaks")
                .default_bool(false)
                .doc("Also looks for bands 30-300 s wide (overloaded or interconverting compounds) that the narrow peaks leave out; a band is marked, and the filter against the blank can judge it"),
        ],
        status: Status::Available,
    }
}

/// The detection of mzmine 3 (`untargeted/`): defaults of `adap_peak::AdapPeak`; `floor`, `min_height` and `min_points` are the common parameters.
fn adap_localmin() -> Algorithm {
    Algorithm {
        id: "adap_localmin",
        version: 1,
        title: "ADAP and local minimum",
        doc: "The detection of mzmine 3: mass detection, ADAP chromatograms, optional Savitzky-Golay smoothing, then the local-minimum resolver. floor is the noise and the group intensity, min_height the highest point and the peak height, min_points the consecutive scans; the trace parameters max_gap, long_trace and merge_overlap do not apply.",
        references: vec![
            Reference {
                doi: "10.1021/acs.analchem.7b00947",
                citation_key: "myers2017one",
                note: "ADAP chromatogram builder",
            },
            Reference {
                doi: "10.1038/s41587-023-01690-2",
                citation_key: "schmid2023integrative",
                note: "MZmine 3: mass detection and the local-minimum resolver",
            },
        ],
        applicability: Applicability {
            resolution: vec!["hr"],
            spectrum_mode: vec!["centroid"],
            note: "High resolution centroided data, as mzmine expects",
            ..Applicability::default()
        },
        params: vec![
            Param::number("noise_factor", "Factor of lowest signal")
                .min(0.0)
                .default_num(0.0)
                .doc("A point below this many times the lowest signal of its scan is not taken; 0 = the noise floor"),
            Param::number("ppm", "m/z tolerance").min(0.0).default_num(5.0).unit("ppm"),
            Param::number("abs_da", "Absolute m/z tolerance")
                .min(0.0)
                .default_num(0.002)
                .unit("Da")
                .advanced(),
            Param::integer("smooth_window", "Smoothing window")
                .min(0.0)
                .default_num(0.0)
                .unit("scans")
                .doc("Savitzky-Golay window before the minimum search, 0 for none; height and area stay those of the raw trace."),
            Param::number("chrom_threshold", "Chromatographic threshold")
                .min(0.0)
                .max(1.0)
                .default_num(0.85)
                .advanced(),
            Param::number("search_rt", "Minimum search range")
                .min(0.0)
                .default_num(0.1)
                .unit("min"),
            Param::number("min_ratio", "Top/edge ratio").min(0.0).default_num(1.7),
            Param::pair("duration", "Peak duration", 0.0)
                .default_pair(0.0, 1.0)
                .unit("min")
                .advanced(),
        ],
        status: Status::Available,
    }
}

fn threshold() -> Algorithm {
    Algorithm {
        id: "threshold",
        version: 1,
        title: "Threshold and derivative",
        doc: "Smooths each extracted chromatogram and keeps the apexes where the first derivative changes sign above the floor; fits unit resolution and few points per peak.",
        references: Vec::new(),
        applicability: Applicability {
            resolution: vec!["lr"],
            note: "Unit resolution full scan or MRM with few points per peak",
            ..Applicability::default()
        },
        params: vec![Param::integer("smooth", "Smoothing window")
            .min(1.0)
            .default_num(5.0)
            .unit("scans")],
        status: Status::Planned,
    }
}

/// `features.ms2_link`: the MS2 scans of DDA files and of dedicated MS2 files linked to the rows of a table (`ms2links::link_text`, executor of
/// `flow run` and of the page). `default_half_window`, `weak` and `margin_s` stay the knobs of the pass inside `features.detect` (`recipe_map`).
pub(super) fn ms2_link() -> Step {
    let ms2 = Facets {
        ms_levels: vec![2],
        ..Facets::default()
    };
    let mut decisions = Port::new(
        "decisions",
        DataType::Report,
        "Manual links and unlinks (ms2links/1)",
    )
    .formats(&["ms2links/1"]);
    decisions.optional = true;
    Step {
        ins: vec![
            Port::new("index", DataType::Mzidx, "Scan index of DDA or MS2 files").many().requires(ms2),
            Port::new("table", DataType::Table, "Feature table"),
            decisions,
        ],
        outs: vec![Port::new("links", DataType::Report, "MS2 links of the rows").format("ms2links/1")],
        params: vec![
            Param::number("default_half_window", "Default isolation half window")
                .min(0.0)
                .default_num(0.6)
                .unit("m/z")
                .doc("Used when the index records no isolation window; the peak is then marked as estimated")
                .advanced(),
            Param::number("tol_ppm", "m/z tolerance")
                .min(0.0)
                .default_num(6.0)
                .unit("ppm")
                .doc("Window of the peak in the MS1 scan of the precursor; at unit resolution the engine reads a negative value as Da"),
            super::table::tol_da(),
            Param::number("rt_window", "RT window").min(0.0).default_num(0.2).unit("min"),
            Param::number("weak", "Weak purity")
                .min(0.0)
                .max(1.0)
                .default_num(0.5)
                .unit("fraction")
                .doc("Purity below which an MS2 is weak evidence; it is not dropped"),
            Param::number("margin_s", "Trigger margin")
                .min(0.0)
                .default_num(0.0)
                .unit("s")
                .doc("Seconds added on each side of the feature RT range to pair MS2 scans, 0 meaning one MS1 cycle.")
                .advanced(),
        ],
        runs_in: feat_runs_in(),
        errors: vec!["err.ms2links.decision", "err.file.index"],
        ..Step::core(
            "features.ms2_link",
            "Link MS2 scans",
            "Links the MS2 scans of DDA and dedicated MS2 files to the table rows by precursor m/z and RT window: file, SHA-256, scans, CE, apex RT, nitrogen-rule parity. Manual links and unlinks come as decisions.",
        )
    }
}

pub(super) fn num(v: f64) -> Value {
    Value::Num(v)
}

pub(super) fn text(v: &str) -> Value {
    Value::Str(v.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Study item 9: the tip of the `min_snr` gate names its S/N estimator (the one of `quality`); the CLI help (`doc`) stays as it was.
    #[test]
    fn min_snr_names_its_estimator() {
        let gates = noise_gates();
        let p = gates.iter().find(|p| p.name == "min_snr").unwrap();
        let tip = p.tip.unwrap();
        assert!(tip.contains(crate::quality::SNR_ESTIMATOR), "{tip}");
    }
}
