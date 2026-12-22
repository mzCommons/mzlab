//! `mzlab-cli table card` on a table of two synthetic mzML files (indexes on disk): the page is the bytes of the engine function the app and the site call, with and
//! without traces, `--out --json` reports what it wrote, `--decisions` is drawn as the site draws it, `--uv` fills the UV-Vis slot, and the exit codes (2, 3, 4, 5, 6) are pinned. Synthetic data only.

use std::path::PathBuf;

use mzlab_core::mzidx::build_mzml_to_vec;
use mzlab_core::upload::prepare;
use mzlab_feat::store::Slice;
use mzlab_ops::run::table::core;

use crate::execute;
use crate::tests::{mzml, page_table};

fn run(args: &[&str]) -> (u8, String, String) {
    let all: Vec<String> = ["table", "card"]
        .iter()
        .chain(args)
        .map(|s| s.to_string())
        .collect();
    let o = execute(&all);
    (o.code, String::from_utf8(o.stdout).unwrap(), o.stderr)
}

struct Case {
    dir: PathBuf,
    table: Vec<u8>,
    samples: String,
}

const NAMES: [&str; 2] = ["s_t0", "s_t10"];

fn case(tag: &str) -> Case {
    let dir = std::env::temp_dir().join(format!("mzlab_cli_card_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("idx")).unwrap();
    let files: Vec<(String, Vec<u8>)> = NAMES
        .iter()
        .zip([0.0, 10.0])
        .map(|(n, t)| (format!("{n}.mzML"), mzml(t)))
        .collect();
    for (n, b) in &files {
        let mut src = b.clone();
        let p = prepare(&mut src, b.len() as u64, n).unwrap();
        let idx = build_mzml_to_vec(&p.table, b, 64 << 20).unwrap().0;
        std::fs::write(dir.join("idx").join(n.replace(".mzML", ".mzidx")), idx).unwrap();
    }
    let (table, inputs) = page_table(&files, "");
    std::fs::write(dir.join("t.mzfeat"), &table).unwrap();
    let list = inputs
        .iter()
        .map(|(n, s)| format!("{{\"name\":\"{n}\",\"sha256\":\"{s}\"}}"))
        .collect::<Vec<_>>()
        .join(",");
    let samples = core::samples_json(&format!("{{\"files\":[{list}]}}")).unwrap();
    std::fs::write(dir.join("samples.json"), &samples).unwrap();
    Case {
        dir,
        table,
        samples,
    }
}

fn p(c: &Case, f: &str) -> String {
    c.dir.join(f).to_string_lossy().into_owned()
}

fn first_id(c: &Case) -> u32 {
    let v = mzlab_core::json::parse(
        core::view_json(&mut Slice(&c.table), c.table.len() as u64, &c.samples, "")
            .unwrap()
            .as_bytes(),
    )
    .unwrap();
    v.get("rows").unwrap().arr()[0].f64().unwrap() as u32
}

#[test]
fn the_page_is_the_bytes_of_the_engine_with_and_without_traces() {
    let c = case("bytes");
    let id = first_id(&c);
    let size = c.table.len() as u64;
    let (t, s) = (p(&c, "t.mzfeat"), p(&c, "samples.json"));
    let sha = mzlab_core::budget::sha256_hex(&c.table);
    let want = core::card_html(
        &mut Slice(&c.table),
        size,
        &c.samples,
        id,
        "t.mzfeat",
        "",
        "",
        "",
        "",
        &sha,
        &crate::citation::build(),
    )
    .unwrap();
    let (code, out, err) = run(&[&t, "--id", &id.to_string(), "--samples", &s]);
    assert_eq!((code, &out), (0, &want), "{err}");
    assert_eq!(err, "");
    assert!(out.contains("the .mzidx of the files were not read"));
    let idx = |k: usize| {
        let f = std::fs::read(c.dir.join("idx").join(format!("{}.mzidx", NAMES[k]))).unwrap();
        mzlab_core::idxread::Index::open(f.clone(), f.len() as u64)
    };
    let traces =
        core::row_traces_json(&mut Slice(&c.table), size, &c.samples, id, 0.0, idx).unwrap();
    let want = core::card_html(
        &mut Slice(&c.table),
        size,
        &c.samples,
        id,
        "t.mzfeat",
        "",
        &traces,
        "",
        "",
        &sha,
        &crate::citation::build(),
    )
    .unwrap();
    let (code, out, err) = run(&[
        &t,
        "--id",
        &id.to_string(),
        "--samples",
        &s,
        "--index",
        &p(&c, "idx"),
    ]);
    assert_eq!((code, &out), (0, &want), "{err}");
    assert!(out.contains("XIC of every file on one intensity scale"));
    assert!(out.contains(&crate::citation::text()));
    let _ = std::fs::remove_dir_all(&c.dir);
}

#[test]
fn out_with_json_reports_the_file_it_wrote() {
    let c = case("json");
    let id = first_id(&c).to_string();
    let (t, html) = (p(&c, "t.mzfeat"), p(&c, "card.html"));
    let (code, out, err) = run(&[&t, "--id", &id, "--out", &html, "--json"]);
    assert_eq!(code, 0, "{err}");
    assert!(err.starts_with("note.table.card.samples:"), "{err}");
    let page = std::fs::read(&html).unwrap();
    let v = mzlab_core::json::parse(out.as_bytes()).unwrap();
    let keys: Vec<&str> = v.entries().iter().map(|e| e.0.as_str()).collect();
    assert_eq!(
        keys,
        ["schema", "id", "file", "bytes", "sha256", "traces", "html"]
    );
    assert!(v.get("html").unwrap().is_null());
    assert_eq!(v.get("bytes").unwrap().f64(), Some(page.len() as f64));
    assert_eq!(
        v.get("sha256").unwrap().str(),
        Some(mzlab_core::budget::sha256_hex(&page).as_str())
    );
    let schema = mzlab_core::json::parse(
        include_str!("../../../docs/schemi/feature_card-1.json").as_bytes(),
    )
    .unwrap();
    let props: Vec<&str> = schema
        .get("properties")
        .unwrap()
        .entries()
        .iter()
        .map(|e| e.0.as_str())
        .collect();
    assert_eq!(keys, props);
    let (code, out, _) = run(&[&t, "--id", &id, "--out", &html]);
    assert_eq!((code, out.as_str()), (0, ""));
    // without --out the page rides in `html`, the same bytes
    let (code, out, _) = run(&[&t, "--id", &id, "--json"]);
    let v = mzlab_core::json::parse(out.as_bytes()).unwrap();
    assert_eq!(
        (code, v.get("html").unwrap().str()),
        (0, std::str::from_utf8(&page).ok())
    );
    assert!(v.get("file").unwrap().is_null());
    let _ = std::fs::remove_dir_all(&c.dir);
}

#[test]
fn the_exit_codes_are_pinned() {
    let c = case("exit");
    let t = p(&c, "t.mzfeat");
    let (code, out, err) = run(&[&t, "--id", "4000000"]);
    assert_eq!((code, out.as_str()), (5, ""), "{err}");
    assert!(err.contains("(error.rowNotFound)"), "{err}");
    let id = first_id(&c).to_string();
    for args in [
        vec![t.as_str()],
        vec![&t, "--id", "x"],
        vec!["--id", "1"],
        vec![&t, "--id", &id, "--ppm", "5"],
    ] {
        assert_eq!(run(&args).0, 2, "{args:?}");
    }
    assert_eq!(run(&[&p(&c, "none.mzfeat"), "--id", "1"]).0, 4);
    assert_eq!(run(&[&t, "--id", &id, "--index", &p(&c, "nothing")]).0, 4);
    assert_eq!(
        run(&[&t, "--id", &id, "--out", &p(&c, "no/such/card.html")]).0,
        6
    );
    let _ = std::fs::remove_dir_all(&c.dir);
}

#[test]
fn decisions_are_drawn_natively_and_checked() {
    let c = case("decisions");
    let (t, id) = (p(&c, "t.mzfeat"), first_id(&c));
    let doc = format!(
        r#"{{"schema":"feature-decisions/1","id":{id},"level":"3a","note":"isomer open","structure":{{"smiles":"Oc1ccccc1","drawing":{{"mode":"structure","atoms":[0],"lost":[],"label":"+O","uncertainty":"none"}}}}}}"#
    );
    let f = p(&c, "dec.json");
    std::fs::write(&f, &doc).unwrap();
    let ids = id.to_string();
    let (code, page, err) = run(&[
        &t,
        "--id",
        &ids,
        "--samples",
        &p(&c, "samples.json"),
        "--decisions",
        &f,
    ]);
    assert_eq!(code, 0, "{err}");
    let want = core::card_html(
        &mut Slice(&c.table),
        c.table.len() as u64,
        &c.samples,
        id,
        "t.mzfeat",
        "",
        "",
        "",
        &mzlab_feat::chem::card_draw::drawn(&doc).unwrap(),
        &mzlab_core::budget::sha256_hex(&c.table),
        &crate::citation::build(),
    )
    .unwrap();
    assert_eq!(page, want);
    assert!(
        page.contains("Decided level: <b>L3a</b>") && page.contains("position: the marked atom")
    );
    // the structure the user accepted: drawn natively too, beside the level it never writes; without it the page above
    let acc = format!(
        r#"{},"accepted":{{"smiles":"Oc1ccccc1O","name":"a catechol","from":"assistant"}}}}"#,
        &doc[..doc.len() - 1]
    );
    std::fs::write(&f, &acc).unwrap();
    let (code, with, err) = run(&[
        &t,
        "--id",
        &ids,
        "--samples",
        &p(&c, "samples.json"),
        "--decisions",
        &f,
    ]);
    assert_eq!(code, 0, "{err}");
    let line = "<p>Accepted structure: <b>a catechol</b> · <code>Oc1ccccc1O</code> · accepted by the user · origin <code>assistant</code></p>";
    assert!(with.contains(line) && with.contains("C6H6O2, monoisotopic mass 110.0368"));
    assert!(with.contains("Decided level: <b>L3a</b>") && !page.contains("ccepted"));
    assert!(with
        .replace(line, "")
        .starts_with(&page[..page.find("</header>").unwrap()]));
    // another row's document is exit 3, a missing file exit 4
    std::fs::write(&f, doc.replace(&format!("\"id\":{id}"), "\"id\":4000000")).unwrap();
    let (code, _, err) = run(&[&t, "--id", &ids, "--decisions", &f]);
    assert_eq!(code, 3, "{err}");
    assert!(err.contains("err.card.decisions"), "{err}");
    assert_eq!(
        run(&[&t, "--id", &ids, "--decisions", &p(&c, "none.json")]).0,
        4
    );
    let _ = std::fs::remove_dir_all(&c.dir);
}

#[test]
fn uv_fills_the_uv_slot_and_is_checked() {
    let c = case("uv");
    let (t, id) = (p(&c, "t.mzfeat"), first_id(&c));
    let doc = format!(
        r#"{{"schema":"feature-uv/1","id":{id},"rt_ms":5.4,"rt_uv":5.3,"delay":{{"min":0.1,"source":"auto"}},"spectrum":{{"nm":[220,254,280],"mau":[2,9,3],"rt0":5.3,"rt1":5.3,"unit":"mAU"}},"diff":null,"lambda_max":{{"nm":254,"mau":9,"basis":"peak_edges"}},"peak":{{"rt_uv":5.3,"left":5.2,"right":5.4,"height":9,"snr":30}},"coeluting":[],"warnings":[]}}"#
    );
    let f = p(&c, "uv.json");
    std::fs::write(&f, &doc).unwrap();
    let ids = id.to_string();
    let (code, page, err) = run(&[
        &t,
        "--id",
        &ids,
        "--samples",
        &p(&c, "samples.json"),
        "--uv",
        &f,
    ]);
    assert_eq!(code, 0, "{err}");
    let want = core::card_html(
        &mut Slice(&c.table),
        c.table.len() as u64,
        &c.samples,
        id,
        "t.mzfeat",
        "",
        "",
        &doc,
        "",
        &mzlab_core::budget::sha256_hex(&c.table),
        &crate::citation::build(),
    )
    .unwrap();
    assert_eq!(page, want);
    assert!(
        page.contains(r#"data-slot="uv" data-state="filled""#),
        "{page}"
    );
    // another row's answer or another document is exit 3, a missing file exit 4
    for bad in [
        doc.replace(&format!("\"id\":{id},"), "\"id\":4000000,"),
        "{\"schema\":\"row/2\"}".to_string(),
    ] {
        std::fs::write(&f, bad).unwrap();
        let (code, _, err) = run(&[&t, "--id", &ids, "--uv", &f]);
        assert_eq!(code, 3, "{err}");
        assert!(err.contains("err.card.uv"), "{err}");
    }
    assert_eq!(run(&[&t, "--id", &ids, "--uv", &p(&c, "none.json")]).0, 4);
    let _ = std::fs::remove_dir_all(&c.dir);
}

#[test]
fn the_task_words_find_the_command() {
    for q in [
        "export a feature card",
        "one html page per feature with charts",
        "print one feature to pdf with provenance",
        "put my decided level and note on the feature card",
        "uv card",
        "put the uv-vis spectrum on the feature card",
    ] {
        let o = execute(&["commands", "--find", q, "--json"].map(String::from));
        let v = mzlab_core::json::parse(&o.stdout).unwrap();
        let top: Vec<&str> = v
            .get("matches")
            .unwrap()
            .arr()
            .iter()
            .take(3)
            .filter_map(|m| m.get("name").and_then(|n| n.str()))
            .collect();
        assert!(top.contains(&"table card"), "{q:?}: {top:?}");
    }
}
