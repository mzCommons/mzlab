//! `table.background`: the descriptor of the background-ion tag of a feature table (`background`). The defaults are a choice for UHPLC data; the lists are the
//! built-in ones (`contaminanti.json`), the same file the site and the app serve.

use mzlab_core::step::{DataType, Param, Port, RunsIn, Step};

fn params() -> Vec<Param> {
    vec![
        Param::number("ppm", "Mass tolerance")
            .min(0.0)
            .default_num(super::super::background::DEFAULT_PPM)
            .unit("ppm")
            .doc("Window around a listed ion for a high-resolution table"),
        Param::number("da", "Mass tolerance, unit resolution")
            .min(0.0)
            .default_num(super::super::background::DEFAULT_DA)
            .unit("Da")
            .doc("Window around a listed ion for a unit-resolution table; an m/z hit alone gives no verdict there")
            .advanced(),
        Param::choice("polarity", "Polarity", &["auto", "pos", "neg"])
            .default_str("auto")
            .doc("Polarity of the listed ions searched; auto reads it from the table and searches both when the table does not say")
            .tip("Which listed ions are searched: auto reads the polarity of the table."),
        Param::number("blank_fold", "Blank fold")
            .min(1.0)
            .default_num(super::super::background::DEFAULT_FOLD)
            .doc("A matched row whose best sample area is under this many times its blank level is likely background"),
        Param::integer("min_series", "Series members")
            .min(2.0)
            .default_num(super::super::background::DEFAULT_MIN_SERIES as f64)
            .doc("Members of one homologous series (PEG, PPG, siloxane, surfactant) that must be in the table for the ladder to count")
            .advanced(),
        Param::number("ms2_entropy", "MS2 entropy")
            .min(0.0)
            .max(1.0)
            .default_num(super::super::background::DEFAULT_MS2_ENTROPY)
            .doc("With library hits: the entropy similarity the best hit needs for the spectrum to match a known contaminant")
            .advanced(),
        Param::integer("ms2_peaks", "MS2 shared peaks")
            .min(1.0)
            .default_num(super::super::background::DEFAULT_MS2_PEAKS as f64)
            .doc("With library hits: the shared peaks the best hit needs for the spectrum to match a known contaminant")
            .advanced(),
        Param::text("lists", "Lists")
            .advanced()
            .doc("Comma list of built-in list ids to search; empty = every background list"),
    ]
}

pub(super) fn background() -> Step {
    let mut samples = Port::new(
        "samples",
        DataType::Samples,
        "Roles of the files (blank files give the blank fold)",
    );
    samples.optional = true;
    let mut hits = Port::new(
        "hits",
        DataType::Candidates,
        "Library candidates per row (table.match, scored by entropy); with keys, the spectrum evidence",
    );
    hits.optional = true;
    let mut keys = Port::new(
        "keys",
        DataType::Report,
        "The known-contaminant InChIKey set (contaminants/1, the site's chiavi.json)",
    )
    .formats(&["contaminants/1"]);
    keys.optional = true;
    let mut levels = Port::new(
        "levels",
        DataType::Annot,
        "Identification levels by row id (annot/1); a named row shows both names",
    );
    levels.optional = true;
    let mut spectra = Port::new(
        "spectra",
        DataType::Spectra,
        "MS2 spectra of the run (spectra.ms2): the published fragments of a listed compound are looked up in them",
    );
    spectra.optional = true;
    Step {
        ins: vec![Port::new("table", DataType::Table, "Feature table"), samples, hits, keys, levels, spectra],
        outs: vec![Port::new("report", DataType::Report, "Rows that match a known background ion, with level and reason").format("background/1")],
        params: params(),
        runs_in: RunsIn {
            wasm: Some("flowtab"),
            wasm_ceiling_bytes: Some(super::FEAT_CEILING),
            native: true,
        },
        errors: vec!["error.badStatInput", "error.stats.param", "error.badSamples"],
        ..Step::core(
            "table.background",
            "Background ions",
            "Tags the rows that match an ion of the built-in background lists (solvent clusters, PEG, PPG, surfactants, plasticisers, personal care) from the m/z and the polarity, and raises the level with the blank fold (an area constant across the files when there is no blank), a homologous series in the table or, with the library hits of table.match and the contaminant set, a matching MS2 spectrum. Every row stays, and each tag gives its reason.",
        )
    }
}
