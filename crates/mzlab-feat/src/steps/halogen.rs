//! `table.halogen`: the descriptor of the search for chlorine and bromine groups (M+2, M+4, M+6 rows with the ratios of the isotope pattern) and for
//! homologous series (CH2, CF2 or any unit) in a high-resolution table (`halogen`). The defaults are a choice for UHPLC peaks; the isotope abundances are those of nature.

use mzlab_core::kendrick::{common_ids, ALL, MAX_CHARGE};
use mzlab_core::step::{DataType, Facets, Param, Port, RunsIn, Step};

fn params() -> Vec<Param> {
    let mut all = group_params();
    all.extend(series_params());
    all
}

fn group_params() -> Vec<Param> {
    vec![
        Param::boolean("groups", "Chlorine and bromine groups")
            .default_bool(true)
            .doc("Search the rows that carry Cl or Br from the isotope rows above them"),
        Param::formula("series", "Homologous series", {
            let mut v = vec!["both", "off", ALL];
            v.extend(common_ids());
            v
        })
        .default_str("both")
        .doc("Repeating unit of the homologous series searched: a formula such as C2H4O, both (CH2 and CF2), all (every common unit), or off")
        .tip("CH2 and CF2, every common unit, or a formula such as C2H4O."),
        Param::number("ppm", "Mass tolerance")
            .min(0.0)
            .default_num(5.0)
            .unit("ppm")
            .doc("Distance of an isotope row or a series member from its expected m/z"),
        Param::number("rt_tol", "RT tolerance")
            .min(0.0)
            .default_num(0.1)
            .unit("min")
            .doc("Largest RT distance between an isotope row and its M row"),
        Param::number("min_corr", "Height correlation")
            .min(-1.0)
            .max(1.0)
            .default_num(0.7)
            .doc("Smallest correlation of an isotope row with M over the files; an untested pair is kept as low confidence"),
        Param::integer("min_corr_samples", "Files for the correlation")
            .min(2.0)
            .default_num(3.0)
            .unit("files")
            .doc("The correlation is computed only when both rows are measured in at least this many files")
            .advanced(),
        Param::number("ratio_tol", "Ratio tolerance")
            .min(0.0)
            .default_num(0.3)
            .doc("Largest relative distance of an observed M+2, M+4 or M+6 ratio from the pattern of a (Cl, Br) count")
            .tip("How far an isotope ratio may be from the expected pattern, relative."),
        Param::integer("max_cl", "Most chlorines")
            .min(0.0)
            .max(12.0)
            .default_num(6.0)
            .doc("Largest chlorine count tried")
            .advanced(),
        Param::integer("max_br", "Most bromines")
            .min(0.0)
            .max(8.0)
            .default_num(4.0)
            .doc("Largest bromine count tried")
            .advanced(),
        Param::integer("max_charge", "Largest charge")
            .min(1.0)
            .max(4.0)
            .default_num(1.0)
            .doc("Largest charge the isotope step is read with")
            .advanced(),
        Param::number("miss_ratio", "Level that must be seen")
            .min(0.0)
            .default_num(0.2)
            .doc("A reading is dropped when a level it expects at this ratio to M or more is missing")
            .advanced(),
    ]
}

/// The rules of the series, after those of the groups.
fn series_params() -> Vec<Param> {
    vec![
        Param::number("rt_min_step", "Smallest series RT step")
            .min(0.0)
            .default_num(0.02)
            .unit("min")
            .doc("A series member elutes at least this much later than the one before")
            .advanced(),
        Param::number("rt_max_step", "Largest series RT step")
            .min(0.0)
            .default_num(3.0)
            .unit("min")
            .doc("A series member elutes at most this much later than the one before")
            .advanced(),
        Param::integer("min_members", "Minimum members")
            .min(2.0)
            .default_num(3.0)
            .doc("Rows a homologous series needs"),
        Param::integer("max_missing", "Missing members")
            .min(0.0)
            .max(3.0)
            .unit("members")
            .doc("Members that may be missing between two rows of a series; absent: 0 for CH2 and CF2, 1 for the other units")
            .tip("Empty: 0 for CH2 and CF2, 1 for the other units.")
            .advanced(),
        Param::integer("series_charge", "Charge of the series")
            .min(1.0)
            .max(MAX_CHARGE)
            .default_num(1.0)
            .doc("Charge of the ions of a series: at charge z they differ by the unit divided by z")
            .advanced(),
    ]
}

pub(super) fn halogen() -> Step {
    let hr = Facets {
        resolution: vec!["hr"],
        ..Facets::default()
    };
    Step {
        ins: vec![Port::new("table", DataType::Table, "Per-ion feature table").requires(hr)],
        outs: vec![Port::new("report", DataType::Report, "Chlorine and bromine groups and homologous series with their evidence").format("halogen/1")],
        params: params(),
        runs_in: RunsIn {
            wasm: Some("flowtab"),
            wasm_ceiling_bytes: Some(super::FEAT_CEILING),
            native: true,
        },
        errors: vec!["err.stat.kmd.unit", "error.badStatInput"],
        ..Step::core(
            "table.halogen",
            "Halogen groups",
            "Finds the rows with the isotope pattern of chlorine or bromine and the series of rows that differ by a repeating unit (CH2, CF2 or any formula), with the ratios, ppm errors and RT steps behind each. Every row stays.",
        )
    }
}
