//! Native reference of the bridge: prints the `feature-slots/1` of one row of a table, the same bytes the `.wasm` gives (`tests/test_feat_slots_wasm.py`).
//! usage: slots <table.mzfeat> <samples.json> <id> <output name> [uv_query | links LINKS.json | row LINKS.json | pillars PILLARS.json | card TRACES.json [UV.json] | card_docs]
//! (`uv_query`: the table's side of the UV-Vis slot, `table_uv_query`; `links`: the slots with an `ms2links/1`; `row`: the `row/2` with it, `table_row`;
//! `pillars`: the slots with a `pillars/1` of `tp.pillars`; `card`: the `feature-card/1` page with a `row_traces/2` (`-`: none) and a `feature-uv/1` (absent: none), the app's `feat/table` `card`;
//! `card_docs`: its `feature-card-docs/1`, `table_card_docs`; `tags REQUEST.json`: the `tags/1` after one edit, `table_tags`, the app's `feat/table` `tags`; `attrib REQUEST.json`: the `attrib/1`, `table_attrib`, `feat/table` `attrib`;
//! `mobility REQUEST.json`: the `row-mobility/1` or what to ask for it, `table_mobility`, `feat/table` `mobility`)
use mzlab_feat::store::Slice;
use mzlab_ops::run::table::core;

/// `card TRACES.json [UV.json]`: the `feature-card/1` page, as the app's `feat/table` `card` writes it.
fn card(a: &[String], table: &[u8], samples: &str, id: u32) -> String {
    let traces = match a.get(5).map(String::as_str) {
        None | Some("-") => String::new(),
        Some(p) => std::fs::read_to_string(p).expect("traces"),
    };
    let uv = a
        .get(6)
        .map(|p| std::fs::read_to_string(p).expect("uv"))
        .unwrap_or_default();
    core::card_html(
        &mut Slice(table),
        table.len() as u64,
        samples,
        id,
        &a[3],
        "",
        traces.trim_end(),
        uv.trim_end(),
        "",
        &mzlab_core::budget::sha256_hex(table),
        // the display version of the build the test compares with (empty: the plain version)
        &std::env::var("MZLAB_TEST_BUILD").unwrap_or_default(),
    )
    .expect("card")
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let table = std::fs::read(&a[0]).expect("table");
    let samples = std::fs::read_to_string(&a[1]).expect("samples");
    let id: u32 = a[2].parse().expect("id");
    if a.get(4).is_some_and(|k| k == "uv_query") {
        print!(
            "{}",
            mzlab_ops::run::table::uv::uv_query_json(
                &mut Slice(&table),
                table.len() as u64,
                &samples,
                id
            )
            .expect("uv query")
        );
        return;
    }
    if a.get(4).is_some_and(|k| k == "attrib") {
        let request = std::fs::read_to_string(&a[5]).expect("request");
        let out = core::attrib_json(&mut Slice(&table), table.len() as u64, &samples, &request);
        print!("{}", out.expect("attrib"));
        return;
    }
    if a.get(4).is_some_and(|k| k == "mobility") {
        let request = std::fs::read_to_string(&a[5]).expect("request");
        let out = core::mobility_json(&mut Slice(&table), table.len() as u64, &samples, &request);
        print!("{}", out.expect("mobility"));
        return;
    }
    if a.get(4).is_some_and(|k| k == "tags") {
        let request = std::fs::read_to_string(&a[5]).expect("request");
        let out = core::tags_json(&mut Slice(&table), table.len() as u64, &samples, &request);
        print!("{}", out.expect("tags"));
        return;
    }
    if a.get(4).is_some_and(|k| k == "card_docs") {
        let out = core::card_docs(
            &mut Slice(&table),
            table.len() as u64,
            &samples,
            id,
            &a[3],
            "",
        );
        print!("{}", out.expect("card docs"));
        return;
    }
    if a.get(4).is_some_and(|k| k == "card") {
        print!("{}", card(&a, &table, &samples, id));
        return;
    }
    let file = a
        .get(5)
        .map(|p| std::fs::read_to_string(p).expect("links or pillars"))
        .unwrap_or_default();
    let kind = a.get(4).map_or("", String::as_str);
    let (mut links, mut pillars, mut semi) = (String::new(), String::new(), String::new());
    match kind {
        "pillars" => pillars = file,
        "semi" => semi = file,
        _ => links = file,
    }
    if a.get(4).is_some_and(|k| k == "row") {
        let out = core::row_json(&mut Slice(&table), table.len() as u64, &samples, id, &links);
        print!("{}", out.expect("row"));
        return;
    }
    let out = core::slots_json(
        &mut Slice(&table),
        table.len() as u64,
        &samples,
        id,
        &a[3],
        &links,
        &pillars,
        &semi,
    )
    .expect("slots");
    print!("{out}");
}
