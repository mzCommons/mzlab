//! `feature-slots/1`: the fixed slots of one row are filled from what the table holds, empty with the step that fills them, or na; never a made-up value.

use mzlab_core::json::{parse, Value};
use mzlab_feat::samples::{propose, Sample};
use mzlab_feat::slots::{slots, slots_with, SLOTS};
use mzlab_feat::table::{
    Aligned, RowIdent, RowQ, CELL_ABSENT, CELL_DETECTED, CELL_FILLED, CELL_TARGETED,
};
/// The recipe text of a run (any non-JSON text: the `Recipe` of the pipeline).
const RUN: &str = "mzlab-feat 1\nmode=Ion";
const STATES: [u8; 3] = [CELL_DETECTED, CELL_FILLED, CELL_TARGETED];

fn table() -> Aligned {
    let mut t = Aligned::with_capacity(3, 5);
    for r in 0..5usize {
        let (mz, rt) = (200.0 + 12.5 * r as f64, 3.0 + r as f64);
        t.mz.push(mz);
        t.rt.push(rt);
        for k in 0..3usize {
            let absent = (r + k) % 4 == 3;
            t.area.push(if absent {
                0.0
            } else {
                1e5 * (1 + r + 2 * k) as f64
            });
            t.height.push(1e4 * (1 + r) as f32);
            t.apex_rt.push((rt + 0.01 * k as f64) as f32);
            t.width.push(0.1 + 0.01 * k as f32);
            t.state.push(if absent {
                CELL_ABSENT
            } else {
                STATES[(r + k) % 3]
            });
        }
        let q = if r == 4 {
            RowQ {
                rt_lo: (rt - 0.1) as f32,
                rt_hi: (rt + 0.1) as f32,
                ..RowQ::NONE
            }
        } else {
            RowQ {
                rt_lo: (rt - 0.1) as f32,
                rt_hi: (rt + 0.2) as f32,
                charge: 1,
                q_shape: 0.9,
                q_snr: 12.5,
                q_fwhm: 6.0,
                qreason: if r == 2 { 5 } else { 0 },
                iso_m1: 0.25,
                ms2_file: (r % 3) as u32,
                ms2_purity: 0.75,
            }
        };
        t.meta.push(&q);
    }
    t.ident = RowIdent {
        neutral: (0..5).map(|r| 199.0 + 12.5 * r as f64).collect(),
        ion: vec![1, 1, 2, 0, 1],
        src: vec![1, 3, 5, 0, 1],
    };
    t
}

fn samples() -> Vec<Sample> {
    let f: Vec<(String, String)> = ["blank.mzML", "t10.mzML", "t20.mzML"]
        .iter()
        .map(|n| (n.to_string(), "00".repeat(32)))
        .collect();
    propose(&f)
}

fn slot<'a>(v: &'a Value, name: &str) -> &'a Value {
    v.get("slots")
        .unwrap()
        .arr()
        .iter()
        .find(|s| s.get("slot").unwrap().str() == Some(name))
        .unwrap()
}

fn state(v: &Value, name: &str) -> String {
    slot(v, name)
        .get("state")
        .unwrap()
        .str()
        .unwrap()
        .to_string()
}

fn of(t: &Aligned, id: u32) -> Value {
    parse(
        slots(t, &samples(), id, "t.mzfeat", RUN)
            .unwrap()
            .as_bytes(),
    )
    .unwrap()
}

#[test]
fn the_slots_come_in_a_fixed_order_and_each_says_what_fills_it_or_where_it_came_from() {
    let t = table();
    for id in 1..=5 {
        let v = of(&t, id);
        assert_eq!(v.get("schema").unwrap().str(), Some("feature-slots/1"));
        let names: Vec<&str> = v
            .get("slots")
            .unwrap()
            .arr()
            .iter()
            .map(|s| s.get("slot").unwrap().str().unwrap())
            .collect();
        assert_eq!(names, SLOTS.iter().map(|s| s.0).collect::<Vec<_>>());
        for s in v.get("slots").unwrap().arr() {
            let filled = s.get("state").unwrap().str() == Some("filled");
            assert_eq!(
                !s.get("evidence").unwrap().is_null(),
                filled,
                "evidence only when filled: {s:?}"
            );
            assert_eq!(!s.get("source").unwrap().is_null(), filled);
            assert_eq!(
                !s.get("fill").unwrap().is_null(),
                !filled,
                "a slot without evidence names what fills it"
            );
            if filled {
                let src = s.get("source").unwrap();
                assert_eq!(src.get("output").unwrap().str(), Some("t.mzfeat"));
                for f in src.get("files").unwrap().arr() {
                    assert_eq!(
                        f.get("sha256").unwrap().str(),
                        Some("00".repeat(32).as_str())
                    );
                }
            }
        }
    }
}

#[test]
fn a_row_with_peaks_in_timed_files_fills_xic_and_kinetics_with_the_files_behind_them() {
    let v = of(&table(), 1);
    assert_eq!(state(&v, "xic"), "filled");
    let xic = slot(&v, "xic");
    assert_eq!(
        xic.get("evidence").unwrap().get("files").unwrap().f64(),
        Some(3.0)
    );
    assert_eq!(
        xic.get("source").unwrap().get("files").unwrap().arr().len(),
        3
    );
    assert_eq!(state(&v, "kinetics"), "filled");
    let kin = slot(&v, "kinetics").get("evidence").unwrap();
    assert_eq!(
        kin.get("times_min")
            .unwrap()
            .arr()
            .iter()
            .map(|x| x.f64().unwrap())
            .collect::<Vec<_>>(),
        vec![10.0, 20.0]
    );
}

#[test]
fn kinetics_is_empty_with_one_timed_point_and_na_without_a_time_axis() {
    // Row 2 is absent in the last file: only the t10 file has a time and an area.
    assert_eq!(state(&of(&table(), 2), "kinetics"), "empty");
    let t = table();
    let mut s = samples();
    for x in &mut s {
        x.time_min = None;
    }
    let v = parse(slots(&t, &s, 1, "", RUN).unwrap().as_bytes()).unwrap();
    let k = slot(&v, "kinetics");
    assert_eq!(k.get("state").unwrap().str(), Some("na"));
    assert_eq!(k.get("reason").unwrap().str(), Some("no_time_axis"));
    assert!(v.get("output").unwrap().is_null());
}

#[test]
fn ms2_isotopes_and_structure_follow_the_summaries_and_the_identity_of_the_row() {
    let t = table();
    let v = of(&t, 2);
    assert_eq!(state(&v, "ms2"), "filled");
    assert_eq!(
        slot(&v, "ms2")
            .get("source")
            .unwrap()
            .get("files")
            .unwrap()
            .arr()
            .len(),
        1
    );
    assert_eq!(state(&v, "isotopes"), "filled");
    assert_eq!(
        state(&v, "structure"),
        "filled",
        "source 3 carries a hypothesis"
    );
    // Row 1: detected only, no hypothesis. Row 5: no summaries at all.
    assert_eq!(state(&of(&t, 1), "structure"), "empty");
    let last = of(&t, 5);
    assert_eq!(state(&last, "ms2"), "empty");
    assert_eq!(
        slot(&last, "ms2")
            .get("fill")
            .unwrap()
            .get("step")
            .unwrap()
            .str(),
        Some("features.ms2_link")
    );
    assert_eq!(state(&last, "isotopes"), "filled", "its adduct is known");
}

#[test]
fn uv_is_empty_and_sim_is_na_for_a_table_of_ions() {
    let v = of(&table(), 1);
    let uv = slot(&v, "uv");
    assert_eq!(uv.get("state").unwrap().str(), Some("empty"));
    assert_eq!(
        uv.get("fill").unwrap().get("command").unwrap().str(),
        Some("mzlab-cli table uv")
    );
    assert_eq!(
        slot(&v, "sim").get("reason").unwrap().str(),
        Some("not_a_transition_table")
    );
}

#[test]
fn a_row_of_a_transition_table_fills_sim_and_an_all_na_row_is_na() {
    let mut t = table();
    t.q3 = (0..5).map(|r| 100.0 + r as f64).collect();
    let v = of(&t, 2);
    assert_eq!(state(&v, "sim"), "filled");
    assert_eq!(
        slot(&v, "sim")
            .get("evidence")
            .unwrap()
            .get("q3")
            .unwrap()
            .f64(),
        Some(101.0)
    );
    let n = t.n_files;
    for k in 0..n {
        let c = t.cell(0, k);
        t.state[c] = mzlab_feat::table::CELL_NA;
    }
    assert_eq!(state(&of(&t, 1), "xic"), "na");
}

#[test]
fn an_unknown_id_is_row_not_found_and_the_bytes_are_stable() {
    let t = table();
    let e = slots(&t, &samples(), 99, "", RUN).unwrap_err();
    assert_eq!(e.key, "error.rowNotFound");
    assert_eq!(
        slots(&t, &samples(), 3, "t.mzfeat", RUN).unwrap(),
        slots(&t, &samples(), 3, "t.mzfeat", RUN).unwrap()
    );
}

/// An `ms2links/1` with one auto link on row 5 (no MS2 in the table) and one user link on row 2, at the m/z of the table.
fn links(mz5: f64) -> String {
    format!(
        concat!(
            "{{\"schema\":\"ms2links/1\",\"files\":[{{\"file\":\"dda.mzML\",\"sha256\":\"{sha}\",\"kind\":\"dda\",\"ms2_scans\":4,\"linked_scans\":3,\"tol\":6,\"tol_unit\":\"ppm\"}}],",
            "\"links\":[{{\"row\":2,\"mz\":212.5,\"rt\":4,\"file\":\"dda.mzML\",\"precursor\":212.50001,\"ce\":null,\"polarity\":1,\"apex_rt\":4.01,\"n_scans\":1,\"scans\":[7],",
            "\"dmz\":1e-05,\"drt\":0.01,\"ion\":\"[M+H]+\",\"nominal_mass\":211,\"n_parity\":\"odd\",\"by\":\"user\"}},",
            "{{\"row\":5,\"mz\":{mz5},\"rt\":7,\"file\":\"dda.mzML\",\"precursor\":250.00002,\"ce\":20,\"polarity\":1,\"apex_rt\":7.02,\"n_scans\":2,\"scans\":[9,11],",
            "\"dmz\":2e-05,\"drt\":0.02,\"ion\":\"[M+H]+\",\"nominal_mass\":249,\"n_parity\":\"odd\",\"by\":\"auto\"}}],\"decisions\":[],\"log\":[]}}\n"
        ),
        sha = "ab".repeat(32),
        mz5 = mz5
    )
}

#[test]
fn the_ms2_slot_lists_the_links_of_the_row_with_their_provenance() {
    let t = table();
    let l = links(250.0);
    let v = parse(
        slots_with(&t, &samples(), 5, "t.mzfeat", RUN, &l, "")
            .unwrap()
            .as_bytes(),
    )
    .unwrap();
    let ms2 = slot(&v, "ms2");
    assert_eq!(
        ms2.get("state").unwrap().str(),
        Some("filled"),
        "a link fills a slot the table leaves empty"
    );
    let e = ms2.get("evidence").unwrap();
    assert!(e.get("file").unwrap().is_null());
    let k = &e.get("links").unwrap().arr()[0];
    for (key, want) in [
        ("file", "dda.mzML"),
        ("n_parity", "odd"),
        ("by", "auto"),
        ("ion", "[M+H]+"),
    ] {
        assert_eq!(k.get(key).unwrap().str(), Some(want), "{key}");
    }
    assert_eq!(
        k.get("sha256").unwrap().str(),
        Some("ab".repeat(32).as_str())
    );
    assert_eq!(k.get("ce").unwrap().f64(), Some(20.0));
    assert_eq!(k.get("apex_rt").unwrap().f64(), Some(7.02));
    assert_eq!(k.get("n_scans").unwrap().f64(), Some(2.0));
    assert_eq!(
        ms2.get("source").unwrap().get("step").unwrap().str(),
        Some("features.ms2_link")
    );
    // row 2: the table's MS2 file and the user's link side by side
    let v = parse(
        slots_with(&t, &samples(), 2, "", RUN, &l, "")
            .unwrap()
            .as_bytes(),
    )
    .unwrap();
    let e = slot(&v, "ms2").get("evidence").unwrap();
    assert_eq!(e.get("file").unwrap().str(), Some("t10.mzML"));
    assert_eq!(
        e.get("links").unwrap().arr()[0].get("by").unwrap().str(),
        Some("user")
    );
    // row 1 has its own MS2 file and no link: an empty list, the file kept
    let v = parse(
        slots_with(&t, &samples(), 1, "", RUN, &l, "")
            .unwrap()
            .as_bytes(),
    )
    .unwrap();
    assert!(slot(&v, "ms2")
        .get("evidence")
        .unwrap()
        .get("links")
        .unwrap()
        .arr()
        .is_empty());
}

#[test]
fn without_links_the_bytes_are_those_of_before_and_another_tables_links_are_refused() {
    let t = table();
    for id in 1..=5 {
        assert_eq!(
            slots_with(&t, &samples(), id, "t.mzfeat", RUN, "", "").unwrap(),
            slots(&t, &samples(), id, "t.mzfeat", RUN).unwrap()
        );
        assert_eq!(
            mzlab_feat::row::row_with(&t, &samples(), id, "").unwrap(),
            mzlab_feat::row::row(&t, &samples(), id).unwrap()
        );
    }
    let row = parse(
        mzlab_feat::row::row_with(&t, &samples(), 5, &links(250.0))
            .unwrap()
            .as_bytes(),
    )
    .unwrap();
    let ms2 = row.get("ms2").unwrap();
    assert_eq!(
        ms2.get("links").unwrap().arr()[0]
            .get("n_scans")
            .unwrap()
            .f64(),
        Some(2.0)
    );
    let field = |text: &str| {
        slots_with(&t, &samples(), 1, "", RUN, text, "")
            .unwrap_err()
            .params
            .iter()
            .find(|(k, _)| *k == "field")
            .map(|(_, v)| v.clone())
    };
    let e = slots_with(&t, &samples(), 1, "", RUN, &links(251.0), "").unwrap_err();
    assert_eq!(e.key, "err.ms2links.table");
    assert_eq!(field(&links(251.0)).as_deref(), Some("mz"));
    assert_eq!(
        field("{\"schema\":\"ms2links/1\",\"decisions\":[]}").as_deref(),
        Some("links")
    );
    assert_eq!(
        field("{\"schema\":\"samples/1\"}").as_deref(),
        Some("schema")
    );
    assert_eq!(field("not json").as_deref(), Some("text"));
    assert_eq!(
        field(&links(250.0).replace("\"row\":5", "\"row\":9")).as_deref(),
        Some("row")
    );
}

/// The CSV of `quant.semi_estimate` for the five rows of `table()`: row 1 is a standard, row 5 has no area, the rest are estimated.
fn semi_csv() -> String {
    let h = "id,mz,rt_min,area,conc_estimate,conc_estimate_low,conc_estimate_high,conc_estimate_factor,conc_estimate_model,conc_estimate_domain,conc_estimate_unit\n";
    let rows = [
        "1,200,3,3e5,,,,,standard,,ng/mL",
        "2,212.5,4,3e5,12.5,6.25,25,2,rt-line,inside,ng/mL",
        "3,225,5,5e5,30,10,90,3,rt-line,outside,ng/mL",
        "4,237.5,6,7e5,40,20,80,2,rt-line,inside,ng/mL",
        "5,250,7,7e5,,,,,,,ng/mL",
    ];
    format!("{h}{}\n", rows.join("\n"))
}

#[test]
fn the_semi_slot_gives_the_estimate_with_its_interval_and_says_it_is_not_calibrated() {
    let t = table();
    let go = |id, csv: &str| {
        parse(
            mzlab_feat::slots::slots_full(&t, &samples(), id, "t.mzfeat", RUN, "", "", csv)
                .unwrap()
                .as_bytes(),
        )
        .unwrap()
    };
    let v = go(2, &semi_csv());
    let s = slot(&v, "semi");
    assert_eq!(s.get("state").unwrap().str(), Some("filled"));
    let e = s.get("evidence").unwrap();
    assert_eq!(e.get("estimate").unwrap().f64(), Some(12.5));
    assert_eq!(e.get("low").unwrap().f64(), Some(6.25));
    assert_eq!(e.get("high").unwrap().f64(), Some(25.0));
    assert_eq!(e.get("model").unwrap().str(), Some("rt-line"));
    assert_eq!(e.get("unit").unwrap().str(), Some("ng/mL"));
    assert_eq!(e.get("calibrated").unwrap().bool(), Some(false));
    assert_eq!(
        s.get("source").unwrap().get("step").unwrap().str(),
        Some("quant.semi_estimate")
    );
    let out = go(3, &semi_csv());
    assert_eq!(
        slot(&out, "semi")
            .get("evidence")
            .unwrap()
            .get("domain")
            .unwrap()
            .str(),
        Some("outside")
    );
}

#[test]
fn the_semi_slot_is_empty_with_a_reason_without_standards_or_area_and_na_for_a_standard() {
    let t = table();
    let go = |id, csv: &str| {
        parse(
            mzlab_feat::slots::slots_full(&t, &samples(), id, "t.mzfeat", RUN, "", "", csv)
                .unwrap()
                .as_bytes(),
        )
        .unwrap()
    };
    let reason = |v: &Value| {
        slot(v, "semi")
            .get("reason")
            .unwrap()
            .str()
            .map(String::from)
    };
    let none = go(2, "");
    assert_eq!(state(&none, "semi"), "empty");
    assert_eq!(reason(&none).as_deref(), Some("no_standards"));
    let fill = slot(&none, "semi").get("fill").unwrap();
    assert_eq!(fill.get("step").unwrap().str(), Some("quant.semi_estimate"));
    assert_eq!(
        fill.get("command").unwrap().str(),
        Some("mzlab-cli quant semi")
    );
    let std = go(1, &semi_csv());
    assert_eq!(state(&std, "semi"), "na");
    assert_eq!(reason(&std).as_deref(), Some("is_standard"));
    let no_area = go(5, &semi_csv());
    assert_eq!(state(&no_area, "semi"), "empty");
    assert_eq!(reason(&no_area).as_deref(), Some("no_area"));
}

#[test]
fn a_semi_csv_of_another_table_is_refused() {
    let t = table();
    let key = |csv: &str| {
        mzlab_feat::slots::slots_full(&t, &samples(), 2, "", RUN, "", "", csv)
            .unwrap_err()
            .key
            .to_string()
    };
    assert_eq!(
        key(&semi_csv().replace("212.5,4", "212.9,4")),
        "err.semi.table"
    );
    assert_eq!(
        key(&semi_csv().replace("\n5,250,7,7e5,,,,,,,ng/mL", "")),
        "err.semi.table"
    );
    assert_eq!(key("a,b\n1,2\n"), "err.semi.table");
    // The same ids and m/z but the area of an older table (100 became 200 in the table): refused.
    assert_eq!(
        key(&semi_csv().replace("3,225,5,5e5", "3,225,5,2.5e5")),
        "err.semi.table"
    );
    assert_eq!(
        key(&semi_csv().replace("3,225,5,5e5", "3,225,5.5,5e5")),
        "err.semi.table"
    );
    // Id 1 twice and id 5 missing: the count is right, the ids are not.
    let twice = semi_csv().replace(
        "\n5,250,7,7e5,,,,,,,ng/mL",
        "\n1,200,3,3e5,,,,,standard,,ng/mL",
    );
    assert_eq!(key(&twice), "err.semi.table");
}
