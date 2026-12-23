//! The sentence templates of `report.methods@1`: one entry per step (and per algorithm where the method differs), the only place that holds the words.
//! `{name}` is a parameter of the step as it ran; `{algorithm}` and `{preset}` are the choices of the instance. A step without an entry gets the generic sentence of `render`.

/// `(step id, algorithm id or "" for any, sentence)`. The lookup tries the algorithm first.
pub(super) const TEMPLATES: &[(&str, &str, &str)] = &[
    ("import.raw", "", "Vendor files were recognised and checked against the limits of the platform, without any change."),
    ("convert.mzml", "", "Vendor files were converted to mzML (peaks: {peaks}, zlib level {zlib_level}, Numpress {numpress}, diode-array traces {dad})."),
    ("index.mzidx", "", "Each mzML file was indexed for random access (memory budget {budget} bytes)."),
    ("spectra.centroid", "", "Profile spectra were centroided (FWHM {fwhm}, threshold {threshold})."),
    ("features.estimate", "", "The detection parameters were estimated from the data (polarity {polarity}, mass axis {axis})."),
    ("features.detect", "centwave", "Features were detected with the centWave algorithm (polarity {polarity}, mass axis {axis}, intensity floor {floor}, minimum height {min_height}, minimum width {min_width}, minimum S/N {min_snr}, minimum points {min_points})."),
    ("features.detect", "masstrace", "Features were detected by building mass traces (polarity {polarity}, mass axis {axis}, intensity floor {floor}, minimum height {min_height}, minimum points {min_points}, maximum missed scans between two points of a trace {max_gap})."),
    ("features.detect", "adap_localmin", "Features were detected as in mzmine 3: ADAP chromatograms (m/z tolerance {ppm} ppm, noise {floor}, factor of lowest signal {noise_factor}, minimum height {min_height}, minimum consecutive scans {min_points}), Savitzky-Golay smoothing window {smooth_window} scans and the local-minimum resolver (chromatographic threshold {chrom_threshold}, search range {search_rt} min, top/edge ratio {min_ratio})."),
    ("features.detect", "threshold", "Features were detected by intensity thresholding (polarity {polarity}, mass axis {axis}, intensity floor {floor}, minimum height {min_height})."),
    ("features.detect", "", "Features were detected (polarity {polarity}, mass axis {axis}, intensity floor {floor}, minimum height {min_height}, minimum points {min_points})."),
    ("features.align", "join", "Features were aligned across the files with the join aligner of mzmine 3, one row per ion (m/z tolerance {ppm} ppm or {abs_da} Da, RT tolerance {rt_tol} min, m/z weight {mz_weight}, RT weight {rt_weight})."),
    ("features.align", "", "Features were aligned across the files in {mode} mode (m/z tolerance {ppm} ppm, RT gap {rt_gap} min, RT warping {rt_warp})."),
    ("features.gapfill", "peak_finder", "Missing values were filled with the peak finder of mzmine 3 (noise {floor}, m/z tolerance {ppm} ppm or {abs_da} Da, RT tolerance {rt_tol} min, intensity tolerance {intensity_tol}, minimum points {min_points})."),
    ("features.gapfill", "", "Missing values were filled from the raw data (intensity floor {floor}, m/z tolerance {ppm} ppm, RT tolerance {rt_tol} min, minimum points {min_points})."),
    ("features.group", "", "Isotopes, adducts and in-source losses of one compound were grouped by their peak apex, their m/z differences and the correlation of their heights across the files (m/z tolerance {ppm} ppm, RT tolerance {rt_tol} min, minimum correlation {min_corr}, charges up to {max_charge})."),
    ("features.ms2_link", "", "Each MS2 scan was linked to the feature its precursor came from (m/z tolerance {tol_ppm} ppm, RT tolerance {rt_window} min)."),
    ("table.filter", "", "The feature table was filtered (minimum detections {min_detected}, minimum area {min_area}, blank ratio {blank_ratio}, maximum QC CV {qc_cv_max}, normalisation {normalize})."),
    ("table.drift", "", "The drift of the areas was corrected on the QC injections of each batch with a {method} curve (LOESS span {span})."),
    ("table.stats", "", "Per-feature statistics were computed (floor {floor}, pseudocount {pseudocount})."),
    ("table.pca", "", "A principal component analysis was run ({ncomp} components, {transform} transform, {scaling} scaling, minimum detections {min_detect})."),
    ("table.kmd", "", "Series of the {unit} unit were searched on the Kendrick mass defect (tolerance {tol_mda} mDa, at least {min_members} members)."),
    ("table.halogen", "", "Chlorine and bromine groups and {series} homologous series were searched (tolerance {ppm} ppm, ratio tolerance {ratio_tol}, at least {min_members} members)."),
    ("table.compare", "", "Each feature was compared with the reference and the blank columns (factor {factor}, pseudocount {pseudocount})."),
    ("table.plausible", "", "Plausibility checks were applied to the features (m/z {mz_min} to {mz_max}, RT up to {rt_max}, width up to {width_max}, ppm up to {ppm_max})."),
    ("spectra.ms2", "", "MS2 spectra were collected (minimum intensity {min_intensity}, m/z tolerance {tol_da} Da, RT tolerance {rt_tol} min)."),
    ("formula.ms1", "", "Formula candidates were listed from the MS1 data (ion {ion}, tolerance {tol_ppm} ppm, at most {max_results} candidates, ring and double bond equivalents at least {rdb_min})."),
    ("formula.ms2", "", "Fragment formulas were assigned from the MS2 data (precursor tolerance {ppm_ion} ppm, fragment tolerance {ppm_frag} ppm)."),
    ("spectra.match", "", "Spectra were matched against the library with the {algorithm} score (fragment tolerance {tol_da} Da, precursor tolerance {precursor_ppm} ppm, top {top_n} hits per spectrum)."),
    ("table.match", "", "The MS2 spectra of the features were matched against the library with the {algorithm} score (fragment tolerance {tol_da} Da, precursor tolerance {precursor_ppm} ppm, top {top_n} hits per feature)."),
    ("annot.level", "", "Identification levels were proposed by the cascade rules (minimum spectral similarity {spec_sim_min}, minimum matched peaks {spec_peaks_min})."),
    ("screen.suspects", "", "The features were screened against the suspect list (tolerance {ppm} ppm, adducts {adducts})."),
    ("qc.mass_accuracy", "", "The mass accuracy was checked on reference ions (search window {search_ppm} ppm, minimum intensity {min_intensity}, minimum references {min_refs})."),
    ("qc.run_order", "", "The injection sequence was checked (at most {qc_every_max} injections between QC injections, at least {std_levels_min} standard levels, blank in every batch: {blank_per_batch})."),
    ("export.table_csv", "", "The feature table was exported as a CSV file ({kind} layout)."),
    ("export.annotations", "", "The candidates of each feature, with their scores, were exported as a CSV file (at most {top_per_method} for each method)."),
    ("export.mztab", "", "The feature table was exported as mzTab-M 2.0."),
    ("report.methods", "", "This methods text was written from the record of the run."),
];

/// Sentence added to the one of `features.detect` when `isotopes` is `grouper`.
pub(super) const ISO_GROUPER: &str = "Isotopologues were grouped with the isotope grouper of mzmine 3 (m/z tolerance {iso_ppm} ppm or {iso_abs_da} Da, RT tolerance {iso_rt_tol} min, charges up to {iso_max_charge}, group representative {iso_representative}).";
pub(super) const AREA_WINDOW: &str = "Feature areas were summed over every point within the m/z window of the quality measures between the edges of each feature, not over the points of the trace that found it.";
pub(super) const AREA_CHANNEL: &str = "Feature areas were summed over the points of the trace of the m/z channel that found each feature.";
pub(super) const AREA_XIC: &str = "Feature areas were integrated by the trapezoidal rule on the real retention times of the MS1 scans, over every point within the m/z window of the quality measures between the edges of each feature.";
pub(super) const STITCH_WIDE: &str = "Pieces of a trace in neighbouring m/z channels were joined when they touched, whatever their height, and pieces down to a quarter of the minimum height took part.";
pub(super) const STITCH_STRICT: &str = "Pieces of a trace in neighbouring m/z channels were joined when they overlapped by half of the shorter one, or touched and the lower exceeded 2e6.";
pub(super) const ISO_FINDER: &str = "Isotopologues were grouped with the isotope finder of mzmine 4 on the apex MS1 spectrum of each feature (m/z tolerance {finder_ppm} ppm or {finder_abs_da} Da, charges up to {finder_max_charge}, elements {finder_elements}, 13C peak requirement {finder_require_c13}, heavy elements from the spectrum {finder_auto}).";
