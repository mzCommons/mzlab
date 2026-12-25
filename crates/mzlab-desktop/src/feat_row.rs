//! `feat/table` `row`, `slots`, `card`, `card_docs`, `row_traces` and `row_traces_set`: the `row/2`, the `feature-slots/1` and the traces of the held table, the bytes of the site (`table_row`,
//! `table_slots`, `table_row_traces`, `table_row_traces_set`) and of the CLI.

use mzlab_core::error::Result;
use mzlab_core::idxread::{Index, ReadAt};
use mzlab_ops::run::table::core as t;
use serde_json::Value;

/// `kind` is `row`, `slots`, `tags` (the user tags of the rows: `request`, the JSON of `mzlab_feat::tags::route`), `mobility` (`request`, the JSON of `mzlab_feat::row_mobility::route`), `kinetics`, `uv_query` (the table's side of the UV-Vis slot), `card` (the `feature-card/1` page) or `card_docs` (its
/// `feature-card-docs/1`, the `table_card_docs` of the site, which the assistant's structure task reads); `p` carries `samples`, `id`,
/// for `slots`, `kinetics` and `card` the `output` name of the table, for `row`, `slots` and `card` `links` (the `ms2links/1` text), for `slots` `pillars`
/// (the `pillars/1` text of `tp.pillars`) and for `card` `traces` (the `row_traces/2` of the row, empty: none), `uv` (its `feature-uv/1`, empty: none), `decisions` (the user's `feature-decisions/1`, drawn here; empty: none) and `table_sha256` (of the table's file).
pub(crate) fn text<R: ReadAt>(kind: &str, at: &mut R, size: u64, p: &Value) -> Result<String> {
    let samples = p["samples"].as_str().unwrap_or("");
    let id = p["id"].as_u64().unwrap_or(0) as u32;
    // the `ms2links/1` of `features.ms2_link` beside the table (absent: none)
    let links = p["links"].as_str().unwrap_or("");
    if kind == "card" {
        return t::card_html(
            at,
            size,
            samples,
            id,
            p["output"].as_str().unwrap_or(""),
            links,
            p["traces"].as_str().unwrap_or(""),
            p["uv"].as_str().unwrap_or(""),
            &mzlab_feat::chem::card_draw::drawn(p["decisions"].as_str().unwrap_or(""))?,
            p["table_sha256"].as_str().unwrap_or(""),
            &crate::release::build(),
        );
    }
    if kind == "card_docs" {
        return t::card_docs(
            at,
            size,
            samples,
            id,
            p["output"].as_str().unwrap_or(""),
            links,
        );
    }
    if kind == "find_mass" {
        use mzlab_ops::run::table::find_mass::{default_ppm, search, Query};
        let number = |key: &str| {
            p[key]
                .as_f64()
                .ok_or_else(|| mzlab_core::error::Error::new("error.badView"))
        };
        let mz = number("mz")?;
        let ppm = if p["ppm"].is_null() {
            default_ppm(at, size, mz)
        } else {
            number("ppm")?
        };
        let rt = (!p["rt"].is_null()).then(|| number("rt")).transpose()?;
        return search(at, size, Query { mz, ppm, rt });
    }
    if kind == "attrib" {
        return t::attrib_json(at, size, samples, p["request"].as_str().unwrap_or(""));
    }
    if kind == "mobility" {
        return t::mobility_json(at, size, samples, p["request"].as_str().unwrap_or(""));
    }
    if kind == "tags" {
        return t::tags_json(at, size, samples, p["request"].as_str().unwrap_or(""));
    }
    if kind == "slots" {
        t::slots_json(
            at,
            size,
            samples,
            id,
            p["output"].as_str().unwrap_or(""),
            links,
            p["pillars"].as_str().unwrap_or(""),
            p["semi"].as_str().unwrap_or(""),
        )
    } else if kind == "kinetics" {
        t::kinetics_json(at, size, samples, id, p["output"].as_str().unwrap_or(""))
    } else if kind == "uv_query" {
        mzlab_ops::run::table::uv::uv_query_json(at, size, samples, id)
    } else {
        t::row_json(at, size, samples, id, links)
    }
}

/// `kind` is `row_traces` (`id`), `row_traces_set` or `row_iso_spectra` (`ids`, empty = every row); `p` carries `samples` and `ppm`; `open(k)` gives the index of file `k`.
pub(crate) fn traces<R: ReadAt, I: ReadAt>(
    kind: &str,
    at: &mut R,
    size: u64,
    p: &Value,
    open: impl FnMut(usize) -> Result<Index<I>>,
) -> Result<String> {
    let samples = p["samples"].as_str().unwrap_or("");
    let ppm = p["ppm"].as_f64().unwrap_or(0.0);
    if kind == "row_traces" {
        let id = p["id"].as_u64().unwrap_or(0) as u32;
        return t::row_traces_json(at, size, samples, id, ppm, open);
    }
    let ids: Vec<u32> = p["ids"].as_array().map_or(Vec::new(), |a| {
        a.iter()
            .filter_map(|v| v.as_u64())
            .map(|v| v as u32)
            .collect()
    });
    if kind == "row_iso_spectra" {
        return mzlab_ops::run::table::iso::row_iso_spectra_text(at, size, samples, &ids, open);
    }
    t::row_traces_set_text(at, size, samples, &ids, ppm, open)
}

#[test]
fn desktop_finds_a_member_with_the_shared_defaults() {
    use mzlab_feat::recipe::Recipe;
    use mzlab_feat::store::{write_table, Origin, Slice};
    use mzlab_feat::table::{Aligned, CELL_DETECTED, ROLE_ISF, ROLE_M};
    use mzlab_ops::run::table::find_mass::{search, Query};
    let t = Aligned {
        n_files: 1,
        mz: vec![500.0],
        rt: vec![2.0],
        area: vec![200.0],
        height: vec![20.0],
        apex_rt: vec![2.0],
        width: vec![0.1],
        state: vec![CELL_DETECTED],
        member_start: vec![0, 2],
        member_mz: vec![500.0, 250.001],
        member_rt: vec![2.0, 2.0],
        member_role: vec![ROLE_M, ROLE_ISF],
        ..Default::default()
    };
    let data = write_table(&t, &Recipe::default(), &Origin::default());
    let size = data.len() as u64;
    let args = serde_json::json!({"mz":250.0,"rt":2.0});
    let got = text("find_mass", &mut Slice(&data), size, &args).unwrap();
    assert!(got.contains("in_source_fragment"));
    let query = Query {
        mz: 250.0,
        ppm: 5.0,
        rt: Some(2.0),
    };
    assert_eq!(got, search(&mut Slice(&data), size, query).unwrap());
}
