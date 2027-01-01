//! `quant.targets` on synthetic indexes: a clean peak is detected, a noise-only target and a small peak are reported but flagged, an apex on the
//! window edge is flagged, `offset = auto` finds a +0.3 Da shift on the standard row, a peak seen in a blank flags the samples, every area is the
//! one `xic_sweep` into `lr_auto_integrate` gives with the step's settings (S/N 0, 2 points; the CLI test runs the `trace xic` and `peak auto-lr`
//! commands themselves), polarity groups read only their own scans, and an empty group or file gives `no_scans` rows.

use mzlab_core::idxread::Index;
use mzlab_core::json::Value;
use mzlab_core::mzidx::build_mzml_to_vec;
use mzlab_core::peakq_lrauto::{lr_auto_integrate, LrAutoParams, Split};
use mzlab_core::routes::Routes;
use mzlab_core::upload::prepare;
use mzlab_feat::quant_targets::{self, plan, run, FilePass, Outcome, HEADER};

mod common_quant;
use common_quant::{mzml, mzml_of, mzml_pol, sample, sparse, Ion, SCANS, STEP, TARGETS};

/// The index of the synthetic file.
fn index_of(ions: &[Ion], seed: u64) -> Index<Vec<u8>> {
    index_bytes(mzml(ions, seed))
}

fn index_bytes(mzml: Vec<u8>) -> Index<Vec<u8>> {
    let mut src = mzml.clone();
    let p = prepare(&mut src, mzml.len() as u64, "x.mzML").unwrap();
    let bytes = build_mzml_to_vec(&p.table, &mzml, 64 << 20).unwrap().0;
    let n = bytes.len() as u64;
    Index::open(bytes, n).unwrap()
}

fn params(list: &[(&str, &str)]) -> Vec<(String, Value)> {
    list.iter()
        .map(|(k, v)| (k.to_string(), Value::Str(v.to_string())))
        .collect()
}

/// The cells of one CSV line, quoted cells read back (`"a, ""b"""` is `a, "b"`).
fn cells(l: &str) -> Vec<String> {
    let (mut out, mut cur, mut q, mut ch) =
        (Vec::new(), String::new(), false, l.chars().peekable());
    while let Some(c) = ch.next() {
        match (c, q) {
            ('"', true) if ch.peek() == Some(&'"') => {
                cur.push('"');
                ch.next();
            }
            ('"', _) => q = !q,
            (',', false) => out.push(std::mem::take(&mut cur)),
            _ => cur.push(c),
        }
    }
    out.push(cur);
    out
}

/// The rows of the long table as cells, keyed by `file|id`.
fn rows(csv: &str) -> Vec<(String, Vec<String>)> {
    let mut lines = csv.lines();
    assert_eq!(lines.next(), Some(HEADER));
    lines
        .map(|l| {
            let c = cells(l);
            assert_eq!(c.len(), 15, "{l}");
            (format!("{}|{}", c[0], c[1]), c)
        })
        .collect()
}

/// The run, and the same with the pass of each file written as bytes and read back in another order, as the workers of the page do it: one answer.
fn run_both(
    open: &mut dyn FnMut(usize) -> mzlab_core::error::Result<Index<Vec<u8>>>,
    names: &[String],
    targets: &str,
    p: &[(String, Value)],
) -> Outcome {
    let whole = run(open, names, targets.as_bytes(), p).unwrap();
    let job = || quant_targets::prepare(names, targets.as_bytes(), p).unwrap();
    let mut parts: Vec<Vec<u8>> = (0..names.len())
        .rev()
        .map(|k| {
            let pass = job().with_workers(3).file(k, open(k).unwrap()).unwrap();
            pass.to_bytes()
        })
        .collect();
    parts.reverse();
    for b in &parts {
        assert!(FilePass::from_bytes(&b[..b.len() - 1]).is_err());
        assert!(FilePass::from_bytes(&[&b[..], &[0]].concat()).is_err());
    }
    let passes = parts.iter().map(|b| FilePass::from_bytes(b).unwrap());
    assert_eq!(job().finish(passes.collect()), whole);
    whole
}

fn run_table(files: &[(&str, Vec<u8>)], targets: &str, p: &[(&str, &str)]) -> Outcome {
    let names: Vec<String> = files.iter().map(|f| f.0.to_string()).collect();
    let mut open = |k: usize| Ok(index_bytes(files[k].1.clone()));
    run_both(&mut open, &names, targets, &params(p))
}

fn get<'a>(r: &'a [(String, Vec<String>)], key: &str) -> &'a [String] {
    &r.iter()
        .find(|x| x.0 == key)
        .unwrap_or_else(|| panic!("no row {key}"))
        .1
}

fn run_on(files: &[(&str, Vec<Ion>, u64)], p: &[(&str, &str)]) -> Outcome {
    let names: Vec<String> = files.iter().map(|f| f.0.to_string()).collect();
    let mut open = |k: usize| Ok(index_of(&files[k].1, files[k].2));
    run_both(&mut open, &names, TARGETS, &params(p))
}

#[test]
fn flags_tell_detected_small_edge_and_empty_targets_apart() {
    let o = run_on(&[("s1.mzML", sample(), 7)], &[("da", "0.2")]);
    let r = rows(&o.csv);
    assert_eq!(r.len(), 6, "{}", o.csv);
    let clean = get(&r, "s1.mzML|clean");
    assert_eq!(
        (clean[6].as_str(), clean[7].as_str()),
        ("ok", "detected"),
        "{:?}",
        clean
    );
    assert!(clean[3].parse::<f64>().unwrap() > 100.0, "S/N {:?}", clean);
    assert!((clean[5].parse::<f64>().unwrap() - 5.0).abs() < 0.06);
    // a small peak keeps its numbers, flagged
    let small = get(&r, "s1.mzML|small");
    assert!(
        small[6].contains("below_threshold") && !small[2].is_empty() && small[7] == "forced",
        "{:?}",
        small
    );
    let edge = get(&r, "s1.mzML|edge");
    assert!(edge[6].split(';').any(|f| f == "edge"), "{:?}", edge);
    let empty = get(&r, "s1.mzML|empty");
    assert_ne!(empty[6], "ok", "{:?}", empty);
    assert_ne!(empty[7], "detected", "{:?}", empty);
    // every row has one of the three states, words of the shared evidence vocabulary (no gap filling here, so never `filled`)
    for (_, c) in &r {
        assert!(
            matches!(c[7].as_str(), "detected" | "forced" | "absent" | "na")
                && mzlab_feat::EVIDENCE.contains(&c[7].as_str()),
            "{c:?}"
        );
        assert_eq!(
            matches!(c[7].as_str(), "absent" | "na"),
            c[2].is_empty(),
            "{c:?}"
        );
    }
    // without an offset the shifted ion is outside its +-0.2 Da window
    assert_ne!(get(&r, "s1.mzML|shifted")[6], "ok");
    assert!(o.log.starts_with("{\"schema\":\"quant-targets-log/1\""));
    assert!(
        o.log.contains("\"key\":\"smooth_half\",\"value\":\"auto\""),
        "{}",
        o.log
    );
}

#[test]
fn offset_auto_is_measured_on_the_standard_row() {
    let o = run_on(
        &[("s1.mzML", sample(), 7)],
        &[("da", "0.2"), ("offset", "auto")],
    );
    let r = rows(&o.csv);
    let shifted = get(&r, "s1.mzML|shifted");
    assert_eq!(shifted[6], "ok", "{:?}\n{}", shifted, o.log);
    let off: f64 = shifted[14].parse().unwrap();
    assert!((off - 0.3).abs() < 0.02, "offset {off}");
    assert!(o.log.contains("\"reference\":\"std\""), "{}", o.log);
    assert!(
        o.log
            .contains("\"key\":\"offset_reference.+\",\"value\":\"std\""),
        "{}",
        o.log
    );
    // a fixed number does the same
    let f = run_on(
        &[("s1.mzML", sample(), 7)],
        &[("da", "0.2"), ("offset", "0.3")],
    );
    assert_eq!(get(&rows(&f.csv), "s1.mzML|shifted")[6], "ok");
}

/// The ion scale and the RT reference fill the parts of a pass the other tests leave empty (`run_both` compares the two ways).
#[test]
fn a_pass_with_ions_and_an_rt_reference_crosses_as_bytes() {
    let files = [("s1.mzML", sample(), 7), ("blank.mzML", vec![], 8)];
    let set = [
        ("ions", "true"),
        ("scan_type", "sim"),
        ("dwell_ms", "5"),
        ("rt_ref", "auto"),
        ("offset", "auto"),
        ("blank_pattern", "blank*"),
    ];
    let out = run_on(&files, &set);
    assert!(out.csv.contains(",method,sim"), "{}", out.csv);
    assert!(out.log.contains("\"rt_ref\""), "{}", out.log);
}

#[test]
fn a_peak_in_a_blank_flags_the_samples() {
    let blank = vec![Ion(200.0, 5.0, 5000.0, 0.1), Ion(300.0, 0.0, 0.0, 0.1)];
    let files = [("s1.mzML", sample(), 7), ("Blank_01.mzML", blank, 9)];
    let o = run_on(&files, &[("da", "0.2"), ("blank_pattern", "blank*")]);
    let r = rows(&o.csv);
    assert_eq!(get(&r, "s1.mzML|clean")[6], "in_blank");
    assert_eq!(get(&r, "Blank_01.mzML|clean")[6], "ok");
    assert!(!get(&r, "s1.mzML|edge")[6].contains("in_blank"));
    assert!(
        o.log.contains("{\"file\":\"Blank_01.mzML\",\"blank\":true"),
        "{}",
        o.log
    );
    // a pattern no file matches is a warning, not an error
    let none = run_on(&[("s1.mzML", sample(), 7)], &[("blank_pattern", "qc*")]);
    // (the sample's forced row adds the hint about the shape gates)
    assert_eq!(
        none.warnings,
        vec![
            "warn.quant.targets.noBlank".to_string(),
            "warn.quant.targets.forced".to_string()
        ]
    );
}

/// The engine's own settings (S/N 0 and 2 points, then `min_sn` and the shape judge the peak), not the `peak auto-lr` defaults (S/N 5, 5 points).
#[test]
fn areas_are_those_of_xic_sweep_into_lr_auto_integrate_with_the_step_settings() {
    let o = run_on(&[("s1.mzML", sample(), 7)], &[("da", "0.2")]);
    let r = rows(&o.csv);
    let mut routes = Routes::new(index_of(&sample(), 7));
    let (rt, ys) = routes.xic_sweep(&[200.0, 240.0], 0.2, 1).unwrap();
    for (k, id) in ["clean", "edge"].iter().enumerate() {
        let p = LrAutoParams {
            half: 0,
            valley: 0.1,
            snr: 0.0,
            min_pts: 2,
            despike: true,
            split: Split::Drop,
        };
        let res = lr_auto_integrate(&rt, &ys[k], 4.0, 6.0, p);
        let best = res
            .peaks
            .iter()
            .max_by(|a, b| a.height.total_cmp(&b.height))
            .unwrap();
        let row = get(&r, &format!("s1.mzML|{id}"));
        assert_eq!(
            row[2],
            format!("{}", mzlab_core::json::round(best.area * 60.0, 1))
        );
        assert_eq!(row[5], format!("{}", rt[best.apex]));
    }
}

#[test]
fn the_same_bytes_every_run_and_a_plan_reads_no_data() {
    let a = run_on(&[("s1.mzML", sample(), 7)], &[("offset", "auto")]);
    let b = run_on(&[("s1.mzML", sample(), 7)], &[("offset", "auto")]);
    assert_eq!(a, b);
    let names = vec!["a.mzML".to_string(), "blank.mzML".to_string()];
    let pl = plan(
        &names,
        TARGETS.as_bytes(),
        &params(&[("blank_pattern", "blank*")]),
    )
    .unwrap();
    assert!(pl.starts_with("{\"schema\":\"quant-targets-plan/1\""));
    assert!(pl.contains("{\"file\":\"blank.mzML\",\"blank\":true}"));
    assert!(pl.ends_with("\"rows\":12}"));
}

#[test]
fn wrong_tables_and_parameters_are_refused_with_their_key() {
    let mut open = |_k: usize| Ok(index_of(&sample(), 7));
    let names = vec!["a.mzML".to_string()];
    let e = run(&mut open, &names, b"id,mz,rt_min,rt_max\nx,abc,1,2\n", &[]).unwrap_err();
    assert_eq!(e.key, "err.quant.targets.table");
    let e = run(
        &mut open,
        &names,
        TARGETS.as_bytes(),
        &params(&[("da", "-1")]),
    )
    .unwrap_err();
    assert_eq!(e.key, "err.quant.targets.param");
    let e = run(&mut open, &[], TARGETS.as_bytes(), &[]).unwrap_err();
    assert_eq!(e.key, "err.quant.targets.noFiles");
}

#[test]
fn sparse_ion_counts_give_a_peak_with_its_s_n_and_stray_counts_none() {
    // whole counts, most scans empty: a weak ion (apex 12 counts) at 5 min, lone counts of 1 at 300, nothing at 220
    let bytes = sparse(&[Ion(200.0, 5.0, 12.0, 0.1)], 300.0, 3);
    let names = vec!["weak.mzML".to_string()];
    let mut open = |_k: usize| Ok(index_bytes(bytes.clone()));
    let o = run(
        &mut open,
        &names,
        TARGETS.as_bytes(),
        &params(&[("da", "0.2")]),
    )
    .unwrap();
    let r = rows(&o.csv);
    let clean = get(&r, "weak.mzML|clean");
    assert_eq!(clean[7], "detected", "{:?}\n{}", clean, o.csv);
    let sn: f64 = clean[4].parse().unwrap();
    assert!(sn.is_finite() && sn >= 3.0, "an S/N per peak: {sn}");
    assert!(
        (clean[5].parse::<f64>().unwrap() - 5.0).abs() < 0.11,
        "{:?}",
        clean
    );
    // a few stray counts are never a detected peak, and an m/z with no count at all is absent
    assert_ne!(get(&r, "weak.mzML|empty")[7], "detected");
    assert_eq!(get(&r, "weak.mzML|small")[7], "absent");
}

/// Two ions at the same m/z, one on the positive scans (apex 5 min), one on the negative scans (apex 3 min) of a polarity-switching run.
fn switching() -> Vec<u8> {
    let mut st = 11u64;
    let mut noise = || {
        st = st
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((st >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0
    };
    let g = |rt: f64, apex: f64, h: f64| h * (-(rt - apex).powi(2) / (2.0 * 0.1 * 0.1)).exp();
    let scans: Vec<(Vec<f64>, Vec<f64>)> = (0..SCANS)
        .map(|i| {
            let rt = i as f64 * STEP;
            let y = if i % 2 == 0 {
                g(rt, 5.0, 20000.0)
            } else {
                g(rt, 3.0, 30000.0)
            };
            (vec![200.0], vec![100.0 + 20.0 * noise() + y])
        })
        .collect();
    let pols: Vec<i8> = (0..SCANS)
        .map(|i| if i % 2 == 0 { 1 } else { -1 })
        .collect();
    mzml_pol(&scans, &pols)
}

#[test]
fn polarity_groups_read_only_their_own_scans_and_share_an_m_z() {
    // the same m/z three times: `+` sees the positive ion, `-` the negative one, an empty polarity the taller of the two
    let t = "id,mz,rt_min,rt_max,polarity\npos,200,2,6,+\nneg,200,2,6,-\nany,200,2,6,\n";
    let o = run_table(&[("sw.mzML", switching())], t, &[("da", "0.2")]);
    let r = rows(&o.csv);
    let rt = |id: &str| get(&r, &format!("sw.mzML|{id}"))[5].parse::<f64>().unwrap();
    assert!((rt("pos") - 5.0).abs() < 0.11, "{}", o.csv);
    assert!((rt("neg") - 3.0).abs() < 0.11, "{}", o.csv);
    assert!((rt("any") - 3.0).abs() < 0.11, "{}", o.csv);
    for id in ["pos", "neg", "any"] {
        assert_eq!(
            get(&r, &format!("sw.mzML|{id}"))[7],
            "detected",
            "{}",
            o.csv
        );
    }
    // the row of no polarity is the negative one to the last digit, and the run says that it chose
    assert_eq!(get(&r, "sw.mzML|any")[2..], get(&r, "sw.mzML|neg")[2..]);
    assert_eq!(o.warnings, ["warn.quant.targets.bothPolarities"]);
}

#[test]
fn a_polarity_with_no_scans_and_an_empty_file_give_no_scans_rows() {
    // `-` in an all-positive run: its group has no scan
    let t = "id,mz,rt_min,rt_max,polarity\npos,200,4,6,positive\nneg,200,4,6,-\n";
    let o = run_table(&[("s1.mzML", mzml(&sample(), 7))], t, &[("da", "0.2")]);
    let r = rows(&o.csv);
    assert_eq!(get(&r, "s1.mzML|pos")[7], "detected", "{}", o.csv);
    let neg = get(&r, "s1.mzML|neg");
    assert_eq!(
        (neg[6].as_str(), neg[7].as_str(), neg[2].as_str()),
        ("no_scans", "na", ""),
        "{neg:?}"
    );
    assert_eq!(o.warnings, vec!["warn.quant.targets.noScans".to_string()]);
    // a file with no scan at all: every row `no_scans`, the other file is read as usual
    let o = run_table(
        &[("void.mzML", mzml_of(&[])), ("s1.mzML", mzml(&sample(), 7))],
        t,
        &[("da", "0.2")],
    );
    let r = rows(&o.csv);
    for id in ["pos", "neg"] {
        assert_eq!(
            get(&r, &format!("void.mzML|{id}"))[6],
            "no_scans",
            "{}",
            o.csv
        );
    }
    assert_eq!(get(&r, "s1.mzML|pos")[7], "detected");
}

#[test]
fn a_window_the_run_did_not_reach_is_not_measured_and_never_absent() {
    // the run stops at its last scan; no ion at 333 anywhere, so only the place of the window decides
    let end = (SCANS - 1) as f64 * STEP;
    let w = |a: f64, b: f64| format!("{},{}", end + a, end + b);
    let t = format!(
        "id,mz,rt_min,rt_max\ninside,333,{}\nmost_in,333,{}\nmost_out,333,{}\npast,333,{}\nion,200,4,6\n",
        w(-2.0, -1.0), w(-1.0, 0.5), w(-0.5, 1.0), w(1.0, 2.0)
    );
    let o = run_table(&[("s1.mzML", mzml(&sample(), 7))], &t, &[("da", "0.2")]);
    let r = rows(&o.csv);
    for (id, flag, state) in [
        ("inside", "no_peak", "absent"),
        ("most_in", "no_peak", "absent"),
        ("most_out", "no_scans", "na"),
        ("past", "no_scans", "na"),
        ("ion", "ok", "detected"),
    ] {
        let c = get(&r, &format!("s1.mzML|{id}"));
        assert_eq!((c[6].as_str(), c[7].as_str()), (flag, state), "{c:?}");
    }
    assert_eq!(o.warnings, vec!["warn.quant.targets.noScans".to_string()]);
    assert!(o
        .log
        .contains("\"id\":\"past\",\"state\":\"na\",\"flag\":\"no_scans\""));
}

#[test]
fn a_target_searched_in_the_whole_run_is_absent_when_no_file_has_it() {
    // a suspect with no RT of its own is asked from 0 to 60 min: a short run read all of it
    let t = "id,mz,rt_min,rt_max\nany_time,333,0,60\nlate,333,20,60\nion,200,0,60\n";
    let o = run_table(&[("s1.mzML", mzml(&sample(), 7))], t, &[("da", "0.2")]);
    let r = rows(&o.csv);
    for (id, flag, state) in [
        ("any_time", "no_peak", "absent"),
        ("late", "no_scans", "na"),
        ("ion", "ok", "detected"),
    ] {
        let c = get(&r, &format!("s1.mzML|{id}"));
        assert_eq!((c[6].as_str(), c[7].as_str()), (flag, state), "{c:?}");
    }
    let t = "id,mz,rt_min,rt_max\nany_time,333,0,60\n";
    let o = run_table(&[("s1.mzML", mzml(&sample(), 7))], t, &[("da", "0.2")]);
    assert!(o.warnings.is_empty(), "{:?}", o.warnings);
    // a run that stopped before half of the other one did not measure it
    let cut = vec![(vec![200.0], vec![100.0]); SCANS / 3];
    let files = [("cut.mzML", mzml_of(&cut)), ("s1.mzML", mzml(&sample(), 7))];
    let o = run_table(&files, t, &[("da", "0.2")]);
    let r = rows(&o.csv);
    assert_eq!(get(&r, "cut.mzML|any_time")[7], "na", "{}", o.csv);
    assert_eq!(get(&r, "s1.mzML|any_time")[7], "absent", "{}", o.csv);
    assert_eq!(o.warnings, vec!["warn.quant.targets.noScans".to_string()]);
}

#[test]
fn an_apex_on_either_window_edge_is_flagged_and_ids_are_quoted() {
    // the clean ion (apex 5.0 min) on rt_min, on rt_max, and inside; the two edge rows read the same trace and keep their own window
    let t = "id,mz,rt_min,rt_max\non_min,200,5,7\non_max,200,3,5\n\"a, \"\"b\"\"\",200,4,6\n";
    let o = run_table(&[("s1.mzML", mzml(&sample(), 7))], t, &[("da", "0.2")]);
    let r = rows(&o.csv);
    for id in ["on_min", "on_max"] {
        let c = get(&r, &format!("s1.mzML|{id}"));
        assert_eq!(c[5], "5", "{c:?}");
        assert!(c[6].split(';').any(|f| f == "edge"), "{c:?}");
    }
    let inside = get(&r, "s1.mzML|a, \"b\"");
    assert_eq!(
        (inside[5].as_str(), inside[6].as_str()),
        ("5", "ok"),
        "{inside:?}"
    );
    assert!(o.csv.contains("\ns1.mzML,\"a, \"\"b\"\"\","), "{}", o.csv);
    // the JSON form keeps the id as it is
    assert!(o.json().contains("\"id\":\"a, \\\"b\\\"\""), "{}", o.json());
}

/// Targets that share a trace (one m/z, or two with no point between them) are integrated once: each row is still the one of the target alone,
/// whatever the order of the list.
#[test]
fn targets_on_one_trace_answer_as_each_alone() {
    let lines = [
        "wide,200,0,10",
        "near,200.0001,2,6",
        "other,300,2,6",
        "narrow,200,4.5,5.5",
        "beside,200,7,9",
        "none,200,40,50",
    ];
    let files = [("s1.mzML", mzml(&sample(), 7))];
    let table = |l: &[&str]| {
        let list = format!("id,mz,rt_min,rt_max\n{}\n", l.join("\n"));
        run_table(&files, &list, &[("da", "0.2")]).csv
    };
    let alone: Vec<String> = (lines.iter())
        .map(|l| table(&[l]).lines().nth(1).unwrap().to_string())
        .collect();
    let mut all = lines.to_vec();
    assert_eq!(table(&all).lines().skip(1).collect::<Vec<_>>(), alone);
    all.reverse();
    let mut back: Vec<String> = table(&all).lines().skip(1).map(String::from).collect();
    back.reverse();
    assert_eq!(back, alone);
}

#[test]
fn high_resolution_centroids_keep_the_window_in_da_and_say_so() {
    // a time-of-flight analyzer in the header: a high-resolution centroid file
    let ions = [
        Ion(200.01234, 5.0, 20000.0, 0.1),
        Ion(340.05678, 6.0, 20000.0, 0.1),
        Ion(452.09876, 3.0, 15000.0, 0.1),
    ];
    let targets = "id,mz,rt_min,rt_max\na,200.01234,4,6\n";
    let tof = String::from_utf8(mzml(&ions, 7)).unwrap().replace(
        "<run id=\"r\">",
        "<instrumentConfigurationList count=\"1\"><instrumentConfiguration id=\"IC1\"><componentList count=\"1\"><analyzer order=\"1\">\
         <cvParam cvRef=\"MS\" accession=\"MS:1000084\" name=\"time-of-flight\"/></analyzer></componentList></instrumentConfiguration>\
         </instrumentConfigurationList><run id=\"r\">",
    );
    let files = [("s1.mzML", tof.into_bytes())];
    let auto = run_table(&files, targets, &[]);
    let asked = run_table(&files, targets, &[("da", "0.5")]);
    assert_eq!(auto.csv, asked.csv);
    assert!(
        auto.log.contains("warn.quant.targets.centroidDa"),
        "{}",
        auto.log
    );
    assert!(!asked.log.contains("centroidDa"));
}
