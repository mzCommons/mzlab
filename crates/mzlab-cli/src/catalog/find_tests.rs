//! `commands --find`: the tasks of the agent audit (a low-resolution LC-MS campaign) find the command or step that does them among the
//! first three, every command and step has a summary the search matches, and every row of `related_rows.rs` names something that exists.
use super::{items, search, words};
use crate::catalog::related::RELATED;

/// (task as an agent would say it, the command or step that does it): the audit of the PR that added the search.
pub(crate) const TASKS: &[(&str, &str)] = &[
    ("tag rows of the feature table as check or internal standard", "table tag"),
    ("put a tag on a row of the feature table", "table tag"),
    ("connect mzlab to claude desktop without a shell", "mcp"),
    ("register the mzlab server in claude code", "mcp"),
    ("serve the site on this computer", "serve"),
    ("version commit of this build to cite", "--version"),
    ("every point of a long trace without the cap", "trace chrom"),
    ("stop a long run after a time limit", "flow run"),
    ("maximum runtime of a batch run", "flow run"),
    ("inventory of a folder of raw files", "file list"),
    ("tic of a thermo raw at once without an index", "raw info"),
    (
        "one zip of the run to keep with my thesis, readable without mzlab",
        "flow archive",
    ),
    (
        "put the structure the chemist accepted on the feature card",
        "table card",
    ),
    (
        "accepted smiles from the assistant proposals beside the decided level",
        "table card",
    ),
    (
        "save a level 2b decision of the assistant in feature_decisions.csv",
        "campaign decide",
    ),
    (
        "collision energy spread and declustering potential of a tandem file",
        "file method",
    ),
    ("sample name differs from the method precursor", "file method"),
    (
        "list the vials and raw file names of a Thermo sequence sld file",
        "file sequence",
    ),
    (
        "convert wiff files to mzML with their sample names",
        "file convert",
    ),
    (
        "assign roles blank qc standard to the samples",
        "sample table",
    ),
    (
        "dark control not recognised in the transformation product screening",
        "sample table",
    ),
    ("which file is which: the dark control, blank, standard", "sample table"),
    (
        "our lab names its dark controls dc: give file name words a role",
        "sample table",
    ),
    (
        "tp.dig_lr fails when the plan contains a standard: set the roles from a csv",
        "sample import",
    ),
    (
        "preview which files are left out and which get a role from their name, check the roles of a table before the run",
        "sample pair",
    ),
    (
        "what are the default parameters of a flow step",
        "flow defaults",
    ),
    ("which noise floor and tolerances fit my files", "estimate"),
    (
        "ask the assistant to propose candidate structures smiles for one feature",
        "llm context",
    ),
    (
        "rule proposals for the plan parameters of a folder with the measured estimate quoted next to them",
        "llm params",
    ),
    (
        "import sample names and roles from a csv metadata table",
        "sample import",
    ),
    ("non-targeted feature table of all files", "features"),
    (
        "the same peak appears as two duplicate rows, a shoulder merged",
        "features.gapfill",
    ),
    (
        "one target list from the feature tables of several series",
        "quant union",
    ),
    (
        "integrate a target list of SIM ions in many files",
        "chrom.transitions",
    ),
    (
        "S/N of every SIM channel of every file",
        "chrom.transitions",
    ),
    (
        "noise blips of SRM transitions in blanks: shape gate, keep them forced",
        "chrom.transitions",
    ),
    (
        "integrate all peaks of all traces of many files at once",
        "peak table",
    ),
    ("extract ion chromatograms of a list of m/z", "trace xic"),
    ("plot the time course of a mass per series as a figure", "raw profile"),
    ("sum the scans of an MS2 window and count the ions it rests on", "spectrum get"),
    ("spectrum of a product-ion peak, background of both sides off", "spectrum get"),
    ("deconvolve the charge states of a spectrum to neutral masses", "spectrum get"),
    ("subtract the background spectrum before and after the peak", "spectrum get"),
    ("net high-resolution or profile spectrum of a product-ion peak, ppm match against the sides", "spectrum get"),
    (
        "blank subtraction threshold on the feature table",
        "table.filter",
    ),
    (
        "group correlated ions and isotopes of one compound",
        "features.group",
    ),
    ("find adducts and in-source fragments that co-elute at unit mass", "features.companions"),
    ("find chlorine and bromine rows in a feature table", "table.halogen"),
    ("find CF2 or CH2 homologous series in the feature table", "table.halogen"),
    ("are two runs identical, same output digest", "flow verify"),
    ("group M+1 and M+2 isotopes, flag Q1 spill-over at unit mass", "features.companions"),
    ("keep only tp hypotheses reachable from the parent that fit M+2", "tp.generate"),
    ("use the observed parent M+2/M of raw isotopes as the formula filter reference", "tp.generate"),
    (
        "join the feature tables of several series into one target list",
        "features.union",
    ),
    ("flag contaminants on the target list", "quant union"),
    (
        "kinetics dig of the transformation products at unit resolution",
        "tp.dig_lr",
    ),
    (
        "generate hypotheses of the transformation products",
        "tp.generate",
    ),
    ("ready plan template for a transformation product study of one parent", "tp.generate"),
    ("draw a structure from SMILES as SVG PNG or CDXML", "mol draw"),
    ("card of the parent compound with adducts and logP", "mol parent"),
    ("draw the pathway network of the products", "tp.network"),
    (
        "is this product linked to the parent: ms2, rt shift and kinetics side by side",
        "tp.pillars",
    ),
    ("transformation scheme of the products as a figure", "tp.scheme"),
    ("centroid profile spectra", "spectra.centroid"),
    ("export the feature table as CSV", "export.table_csv"),
    ("NA for a cell the file did not measure in the table CSV", "export.table_csv"),
    ("QC RSD columns of every feature", "export.table_csv"),
    ("try parameter variants and score the tables", "estimate"),
    ("record the provenance of a run", "flow record"),
    ("list the feature tables a run made", "flow tables"),
    ("calibration curve with LOD and LOQ", "quant.curve"),
    ("first order rate constant of a time series", "quant.kinetics"),
    ("decay constant of a product that forms from the parent and then decays", "quant.kinetics"),
    (
        "what is in the spectrum of a time window that is not in the background",
        "raw scan",
    ),
    (
        "mean spectrum of a window minus its sides per m/z bin",
        "raw scan",
    ),
    ("which precursors were fragmented", "raw ms2"),
    ("ms2 spectrum of one precursor only with neutral losses", "raw ms2"),
    ("does a product ion trace follow its precursor", "raw ms2"),
    ("which ms2 scans contain this fragment ion", "raw ms2"),
    ("does M+1 and M+2 fit this formula within counting error", "raw isotopes"),
    ("which other masses rise and fall with this one in the raw file", "raw companions"),
    ("is this ion a sodium adduct or an in-source loss of my peak", "raw companions"),
    ("is the plus one bin spill over of the instrument or an isotope", "raw isotopes"),
    (
        "weak noise peaks forced into blanks and matrix: S/N and peak shape gates of a target list",
        "quant targets",
    ),
    (
        "retention times drift between batches, align on an internal standard",
        "quant targets",
    ),
    (
        "mass offset differs by polarity, measure it on the parent",
        "quant targets",
    ),
    (
        "one m/z offset for the positive scans and one for the negative",
        "trace xic",
    ),
    ("feature table with an m/z offset per polarity", "features"),
    ("delay of the uv detector against the ms", "dad delay"),
    ("is this uv peak pure or does it hide a co-eluting compound", "dad purity"),
    ("ccs of every row of the feature table", "table mobility"),
    ("ms2 of a feature table for sirius", "table spectra"),
    ("ion mobility of a timstof run", "trace mobility"),
    ("separate two isomers by drift time", "trace mobility"),
    ("maldi image of an m/z", "trace image"),
    ("which ion makes this tic peak", "trace tic-ion"),
    ("where is this ion in the tissue section", "trace image"),
    ("sim snr", "peak table"),
    ("integrate peaks", "peak table"),
    ("peak table in one call", "peak table"),
    (
        "convert cps to ions with the dwell or fill time of the scan type read from the method of the file",
        "raw xic",
    ),
    (
        "remove ions that are also in the blank sample",
        "table.filter",
    ),
    (
        "background ions and carryover in the matrix blank",
        "table.filter",
    ),
    ("contaminant ions of the matrix blank", "table compare"),
    ("perfluoroalkyl fragments and CF2 ladder in the MS2", "table pfas"),
    ("BP4NTA reporting sheet for a journal", "flow bp4nta"),
    ("PFAS confidence level Charbonnet", "flow bp4nta"),
    ("subtract the blank spectrum from a sample", "spectrum get"),
    // the words of a user who does not know the measured-parameters, union and verdict commands exist
    ("which parameters", "estimate"),
    ("do my files drift in retention time", "estimate"),
    ("noise floor", "estimate"),
    ("blank level per mass band", "estimate"),
    ("noisy low mass region in the blank", "estimate"),
    ("what threshold", "estimate"),
    ("ppm", "estimate"),
    ("what ppm tolerance fits my files", "estimate"),
    ("what peak width for centwave", "estimate"),
    ("where does the dead time end", "estimate"),
    ("targets from many series", "quant union"),
    ("targets from many series", "features.union"),
    ("union of suspects and a table of the other polarity", "features.union"),
    ("is there a peak at this mass", "raw xic"),
    ("how many ions", "raw xic"),
    ("sum a split profile fragment into one nominal mass bin", "spectrum get"),
    ("a click on a trace, the junk window is refused", "peak edges"),
    ("isotope pattern fit spectrum", "ion fit"),
    ("does the measured spectrum fit the isotope pattern of this formula", "ion fit"),
    ("isotope pattern of many formulas against a spectrum as excel", "ion fit"),
    ("figure svg of the isotope pattern fit", "ion fit"),
    ("b and y ions of a phosphorylated peptide", "ion peptide"),
    ("mass of a peptide with oxidation", "ion peptide"),
    ("light to heavy ratio of peptides in srm runs", "quant peptides"),
    ("prm peptide panel with a calibration curve", "quant peptides"),
    ("peptides of a swath run with a spectral library", "quant dia"),
    ("search a fasta database of proteins", "search peptides"),
    ("identify peptides in a dda run", "search peptides"),
    ("identify n-glycopeptides and their site", "search glyco"),
    ("label free protein quantification of several runs", "quant proteins"),
    ("write mzidentml protein groups", "quant proteins"),
    ("tmt reporter ion protein quantification", "quant proteins"),
    ("silac heavy light protein ratios", "quant proteins"),
    ("cosine of two ms2 spectra", "spectrum compare"),
    ("compare ms2 spectra from different calibrations", "spectrum compare"),
    ("link the ms2 of a separate injection file to the feature rows", "features.ms2_link"),
    ("this ms2 belongs to another row: unlink it by hand", "spectrum link"),
    ("replay a run", "flow record"),
    ("replay a run", "flow verify"),
    ("replay a run", "flow command"),
    ("excel", "export.table_csv"),
    ("xlsx", "export.table_csv"),
    ("make a plan", "flow recipe"),
    ("rank the features that rise or fall over time", "table.trend"),
    ("features only in the treated samples and not in the control", "table.conditions"),
    ("correlate features with pH across independent reactors", "table.covariate"),
    ("how much of each feature was removed in the dark and under light", "table.removal"),
    ("prioritise features by trend intensity and level", "table.trend"),
    ("turn the parameter proposals into set lines for my plan", "llm params"),
    ("how many side lobes did the alignment drop", "features.align"),
    ("what changed between two feature tables of the same files", "table diff"),
    ("which rows were lost or split after a parameter change", "table diff"),
];

/// Short queries where a one-at-a-time command scores the same as the one call for many: the one call comes first.
const BULK_FIRST: &[&str] = &["sim snr", "integrate peaks"];

fn top(q: &str, n: usize) -> Vec<String> {
    search(&words(q))
        .into_iter()
        .take(n)
        .map(|(it, _, _)| it.name)
        .collect()
}

#[test]
fn every_audit_task_finds_its_command_or_step_among_the_first_three() {
    for (task, want) in TASKS {
        let got = top(task, 3);
        assert!(
            got.iter().any(|g| g == want),
            "{task:?}: {want} not in {got:?}"
        );
    }
}

#[test]
fn the_bare_word_blank_lists_the_blank_filter_and_the_blank_ratio() {
    let got = top("blank", 5);
    for want in ["table.filter", "table compare"] {
        assert!(got.iter().any(|g| g == want), "{want} not in {got:?}");
    }
}

#[test]
fn on_equal_scores_the_one_call_for_many_comes_first() {
    for q in BULK_FIRST {
        let got = top(q, 5);
        assert_eq!(
            got.first().map(String::as_str),
            Some("peak table"),
            "{q:?}: {got:?}"
        );
        let lr = got.iter().position(|g| g == "peak auto-lr");
        assert!(lr.is_some_and(|i| i > 0), "{q:?}: {got:?}");
    }
}

#[test]
fn a_repeated_word_counts_once() {
    let once = search(&words("sim"));
    let thrice = search(&words("sim sim sim"));
    let scores = |h: &[(super::Item, f64, Vec<String>)]| -> Vec<(String, f64)> {
        h.iter().map(|(i, s, _)| (i.name.clone(), *s)).collect()
    };
    assert_eq!(scores(&once), scores(&thrice));
    let thrice_apart = search(&["sim".to_string(), "snr".to_string(), "sim".to_string()]);
    assert_eq!(scores(&thrice_apart), scores(&search(&words("sim snr"))));
    let o =
        crate::execute(&["commands", "--find", "sim", "snr", "sim", "--json"].map(String::from));
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(v["query"], serde_json::json!(["sim", "snr"]));
}

/// The guard of new functions: a command or step without a summary (title) the search matches is not discoverable.
#[test]
fn every_command_and_step_has_a_summary_that_finds_it() {
    let all = items();
    assert!(all.iter().any(|i| i.kind == "step") && all.iter().any(|i| i.kind == "command"));
    for it in &all {
        assert!(
            !it.summary.trim().is_empty(),
            "{} {} has no one-line summary",
            it.kind,
            it.name
        );
        let q = format!("{} {}", it.name, it.summary);
        let got = top(&q, 5);
        assert!(
            got.contains(&it.name),
            "{} {}: its name and summary find {got:?}",
            it.kind,
            it.name
        );
        assert!(
            !it.example.is_empty() && it.example.starts_with("mzlab-cli "),
            "{}: example {:?}",
            it.name,
            it.example
        );
    }
}

#[test]
fn every_related_row_names_a_command_or_step_that_exists() {
    let names: Vec<String> = items().into_iter().map(|i| i.name).collect();
    for r in RELATED {
        assert!(names.iter().any(|n| n == r.name), "related row {}", r.name);
        assert!(!r.words.is_empty(), "{}: no task words", r.name);
        for a in r.also {
            assert!(
                names.iter().any(|n| n == a) && *a != r.name,
                "{}: see also {a}",
                r.name
            );
        }
        assert!(
            r.example.is_empty() || r.example.starts_with("mzlab-cli "),
            "{}",
            r.name
        );
    }
}

#[test]
fn the_answer_is_commands_find_1_with_examples_and_bulk_and_stable_codes() {
    let run = |a: &[&str]| crate::execute(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    let o = run(&[
        "commands",
        "--find",
        "integrate",
        "peaks",
        "of",
        "one",
        "SIM",
        "trace",
        "--json",
    ]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(o.stderr.is_empty(), "{}", o.stderr);
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(v["schema"], "commands-find/1");
    assert_eq!(
        v["query"],
        serde_json::json!(["integrate", "peak", "sim", "trace"])
    );
    let m = v["matches"].as_array().unwrap();
    assert!(!m.is_empty() && m.len() <= 5);
    for x in m {
        for k in [
            "kind", "name", "summary", "example", "score", "matched", "see_also",
        ] {
            assert!(x.get(k).is_some(), "{k} in {x}");
        }
    }
    let lr = m
        .iter()
        .find(|x| x["name"] == "peak auto-lr")
        .expect("peak auto-lr");
    assert!(lr["bulk"]
        .as_str()
        .unwrap()
        .contains("peak table FILE... --auto"));
    // the same bytes on every run
    assert_eq!(
        run(&[
            "commands",
            "--find",
            "integrate",
            "peaks",
            "of",
            "one",
            "SIM",
            "trace",
            "--json"
        ])
        .stdout,
        o.stdout
    );
    // the text form: one line per match and its example
    let t = String::from_utf8(run(&["commands", "--find", "draw", "structure"]).stdout).unwrap();
    assert!(t.starts_with("mol draw (command)"), "{t}");
    assert_eq!(
        run(&["commands", "--find", "zzqqxx", "--json"]).code,
        crate::exit::SELECTOR
    );
    let none = run(&["commands", "--find", "zzqqxx", "--json"]);
    let e: serde_json::Value = serde_json::from_slice(&none.stdout).unwrap();
    assert_eq!(e["error_key"], "err.cli.find.none");
    assert_eq!(
        run(&["commands", "--find", "--json"]).code,
        crate::exit::USAGE
    );
    assert_eq!(
        run(&["commands", "flow", "--find", "plan"]).code,
        crate::exit::USAGE
    );
}

#[test]
fn the_full_listing_of_a_command_names_its_see_also_and_bulk() {
    let o = crate::execute(&[
        "commands".into(),
        "--json".into(),
        "peak".into(),
        "auto-lr".into(),
    ]);
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    let c = &v["commands"][0];
    assert!(
        c["see_also"]
            .as_array()
            .unwrap()
            .iter()
            .any(|x| x == "peak table"),
        "{c}"
    );
    assert!(c["bulk"].as_str().is_some(), "{c}");
}

#[test]
fn the_formulas_of_an_exact_mass_from_a_raw_spectrum_are_found_from_the_task() {
    let got: Vec<String> = search(&words("which elemental composition formula candidates fit this exact mass of a high resolution raw spectrum")).into_iter().take(3).map(|(it, _, _)| it.name).collect();
    assert!(
        got.iter().any(|g| g == "ion formula"),
        "ion formula not in {got:?}"
    );
}
