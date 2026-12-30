//! Hardening found in the security review: the server's own files cannot be written by a tool, a flag value that is a path is kept inside the
//! root even when the usage line does not declare it, and a line that is not UTF-8 does not end the server.

use mzlab_core::json::Value;

use super::tests::{call, exit_of, server, text_of};
use super::{serve, Share};

#[test]
fn a_tool_cannot_overwrite_the_log_or_the_review_records() {
    let mut s = server("guard_own", Share::Summary);
    std::fs::create_dir_all(s.root.join("reviews")).unwrap();
    for target in [
        "mcp-log.jsonl",
        "reviews/forged.json",
        "./reviews/../mcp-log.jsonl",
    ] {
        let args = format!(r#"{{"args":["x.mzML"],"flags":{{"format":"csv","out":"{target}"}}}}"#);
        let r = call(&mut s, "spectrum_list", &args);
        assert_eq!(r.get("isError").unwrap().bool(), Some(true), "{target}");
        assert!(text_of(&r).contains("err.mcp.path.outside"), "{target}");
    }
    assert!(!s.root.join("reviews/forged.json").exists());
}

#[test]
fn an_undeclared_flag_value_that_looks_like_a_path_is_confined() {
    let mut s = server("guard_flag", Share::Summary);
    for v in ["../x", "./../x", "a\\\\..\\\\x"] {
        let args = format!(r#"{{"args":["plan.json"],"flags":{{"no-such-flag":"{v}"}}}}"#);
        let r = call(&mut s, "flow_check", &args);
        assert!(text_of(&r).contains("err.mcp.path.outside"), "{v}");
    }
}

#[test]
fn a_line_that_is_not_utf8_gets_a_parse_error_and_the_server_goes_on() {
    let mut s = server("guard_utf8", Share::Summary);
    let mut input = br#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#.to_vec();
    input.extend_from_slice(b"\n\xff\xfe\n");
    input.extend_from_slice(br#"{"jsonrpc":"2.0","id":2,"method":"ping"}"#);
    input.push(b'\n');
    let mut out = Vec::new();
    serve(&mut s, std::io::Cursor::new(input), &mut out).unwrap();
    let out = String::from_utf8(out).unwrap();
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 3, "{out}");
    assert!(lines[1].contains("-32700"));
    assert!(lines[2].contains(r#""id":2"#));
}

#[test]
fn a_request_line_over_the_limit_is_refused_and_the_server_goes_on() {
    let mut s = server("guard_long", Share::Summary);
    let mut input = vec![b'x'; super::MAX_LINE as usize + 10];
    input.push(b'\n');
    input.extend_from_slice(br#"{"jsonrpc":"2.0","id":2,"method":"ping"}"#);
    input.push(b'\n');
    let mut out = Vec::new();
    serve(&mut s, std::io::Cursor::new(input), &mut out).unwrap();
    let out = String::from_utf8(out).unwrap();
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 2, "{out}");
    assert!(lines[0].contains("too large"));
    assert!(lines[1].contains(r#""id":2"#));
}

#[cfg(unix)]
#[test]
fn a_symlink_in_an_input_folder_that_leaves_the_root_is_refused() {
    let mut s = server("guard_link", Share::Summary);
    let outside = std::env::temp_dir().join(format!("mzlab_mcp_lk_{}", std::process::id()));
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(outside.join("secret.csv"), "a\n1\n").unwrap();
    let dir = s.root.join("inputs");
    std::fs::create_dir_all(&dir).unwrap();
    std::os::unix::fs::symlink(outside.join("secret.csv"), dir.join("s.csv")).unwrap();
    let plan = r#"{"name":"p","plan":{"schema":"mzflow/2","steps":[]}}"#;
    call(&mut s, "plan_propose", plan);
    let r = call(&mut s, "plan_review", r#"{"name":"p","inputs":["inputs"]}"#);
    assert!(
        text_of(&r).contains("err.mcp.path.outside"),
        "{}",
        text_of(&r)
    );
}

/// A folder that holds a link out of the root (to a file, to a folder, behind a link that stays inside) and the `.wiff.scan` the reader opens by
/// itself: no tool follows them. Links that stay in the root, also in a circle, are fine.
#[cfg(unix)]
#[test]
fn no_tool_follows_a_link_out_of_the_root_in_the_folder_it_walks() {
    use std::os::unix::fs::symlink;
    let mut s = server("guard_walk", Share::Tables);
    let outside = std::env::temp_dir().join(format!("mzlab_mcp_wk_{}", std::process::id()));
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(outside.join("secret.mzML"), "<mzML/>").unwrap();
    std::fs::write(outside.join("a.wiff.scan"), "x").unwrap();
    for d in ["file/x", "folder", "real/y", "behind", "good/sub", "pair"] {
        std::fs::create_dir_all(s.root.join(d)).unwrap();
    }
    symlink(outside.join("secret.mzML"), s.root.join("file/x/l.mzML")).unwrap();
    symlink(&outside, s.root.join("folder/l")).unwrap();
    symlink(&outside, s.root.join("real/y/l")).unwrap();
    symlink(s.root.join("real"), s.root.join("behind/l")).unwrap();
    symlink("..", s.root.join("good/sub/up")).unwrap();
    std::fs::write(s.root.join("pair/a.wiff"), "x").unwrap();
    symlink(outside.join("a.wiff.scan"), s.root.join("pair/a.wiff.scan")).unwrap();
    for (dir, link) in [
        ("file", "file/x/l.mzML"),
        ("folder", "folder/l"),
        ("behind", "real/y/l"),
        ("pair/a.wiff", "pair/a.wiff.scan"),
    ] {
        for tool in ["file_convert", "file_list", "llm_inspect"] {
            let out = if tool == "file_convert" {
                r#","flags":{"out":"cv"}"#
            } else {
                ""
            };
            let r = call(&mut s, tool, &format!(r#"{{"args":["{dir}"]{out}}}"#));
            let t = text_of(&r);
            assert!(
                t.contains("err.mcp.path.outside") && t.contains(link),
                "{tool} {dir}: {t}"
            );
        }
    }
    let r = call(&mut s, "file_list", r#"{"args":["good"]}"#);
    assert_eq!(exit_of(&r), 0.0, "{}", text_of(&r));
    let _ = std::fs::remove_dir_all(&outside);
}

#[test]
fn a_names_file_that_is_xml_or_binary_is_refused() {
    let mut s = server("guard_names", Share::Summary);
    std::fs::write(
        s.root.join("run.mzML"),
        "<?xml version=\"1.0\"?>\n<mzML/>\n",
    )
    .unwrap();
    std::fs::write(s.root.join("bin.dat"), b"ab\0cd\n").unwrap();
    std::fs::write(s.root.join("ok.txt"), "A_1\nB_2\n").unwrap();
    for f in ["run.mzML", "bin.dat"] {
        let args = format!(r#"{{"flags":{{"names":"{f}"}}}}"#);
        let r = call(&mut s, "sample_vars", &args);
        assert_eq!(r.get("isError").unwrap().bool(), Some(true), "{f}");
        assert!(text_of(&r).contains("err.mcp.names.kind"), "{f}");
    }
    let r = call(&mut s, "sample_vars", r#"{"flags":{"names":"ok.txt"}}"#);
    assert!(!text_of(&r).contains("err.mcp.names.kind"));
}

#[test]
fn a_names_file_is_checked_past_its_first_block_and_through_args() {
    let mut s = server("guard_names_far", Share::Summary);
    let mut late = " ".repeat(100_000);
    late.push_str("<mzML/>");
    std::fs::write(s.root.join("late.txt"), late).unwrap();
    let mut nul = b"A_1\n".repeat(30_000);
    nul.push(0);
    std::fs::write(s.root.join("nul.txt"), nul).unwrap();
    for f in ["late.txt", "nul.txt"] {
        let args = format!(r#"{{"flags":{{"names":"{f}"}}}}"#);
        let r = call(&mut s, "sample_vars", &args);
        assert!(text_of(&r).contains("err.mcp.names.kind"), "{f}");
    }
    // a short XML names file at an absolute path: only the guard stops it
    let xml = s.root.join("names.xml");
    std::fs::write(&xml, "<mzML/>").unwrap();
    // backslashes of a Windows path are escaped for the JSON text
    let abs = xml.display().to_string().replace('\\', "\\\\");
    for word in [
        format!(r#"["--names","{abs}"]"#),
        format!(r#"["--names={abs}"]"#),
    ] {
        let r = call(&mut s, "sample_vars", &format!(r#"{{"args":{word}}}"#));
        assert_eq!(r.get("isError").unwrap().bool(), Some(true));
        assert!(text_of(&r).contains("err.mcp.names.positional"), "{word}");
    }
}

#[cfg(unix)]
#[test]
fn a_names_path_that_is_not_a_regular_file_is_refused_without_opening_it() {
    let mut s = server("guard_names_fifo", Share::Summary);
    let fifo = s.root.join("names.fifo");
    let made = std::process::Command::new("mkfifo").arg(&fifo).status();
    assert!(made.is_ok_and(|st| st.success()), "mkfifo failed");
    // no writer: an open would block here forever
    let args = r#"{"flags":{"names":"names.fifo"}}"#;
    let r = call(&mut s, "sample_vars", args);
    assert!(
        text_of(&r).contains("err.mcp.names.kind"),
        "{}",
        text_of(&r)
    );
}

#[test]
fn a_names_path_that_is_a_folder_is_refused() {
    let mut s = server("guard_names_dir", Share::Summary);
    std::fs::create_dir_all(s.root.join("a_folder")).unwrap();
    let r = call(&mut s, "sample_vars", r#"{"flags":{"names":"a_folder"}}"#);
    assert!(
        text_of(&r).contains("err.mcp.names.kind"),
        "{}",
        text_of(&r)
    );
}

/// A folder beside the root with a table, a peaks file and an mzML that no tool may read.
fn beside(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("mzlab_mcp_out_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("other.csv"), "id,smiles\n1,CCO\n").unwrap();
    std::fs::write(d.join("other.mzML"), "<mzML/>").unwrap();
    d.canonicalize().unwrap()
}

fn json_path(p: &std::path::Path) -> String {
    p.display().to_string().replace('\\', "\\\\")
}

#[test]
fn a_value_that_names_a_file_out_of_the_root_is_refused_whatever_the_flag() {
    let mut s = server("guard_value", Share::Summary);
    let out = beside("value");
    std::fs::write(s.root.join("in.csv"), "id,smiles\n1,CCO\n").unwrap();
    let (file, new) = (
        json_path(&out.join("other.csv")),
        json_path(&out.join("new.csv")),
    );
    for (tool, args) in [
        (
            "table_compare",
            format!(r#"{{"args":["in.csv"],"flags":{{"index":"a,{file}"}}}}"#),
        ),
        (
            "table_diff",
            format!(r#"{{"args":["in.csv","in.csv"],"flags":{{"set":"x={file}"}}}}"#),
        ),
        ("file_unpack", format!(r#"{{"args":["{file}"]}}"#)),
        ("msn_lib_build", format!(r#"{{"args":["{file}"]}}"#)),
        ("ion_match", format!(r#"{{"args":["@{file}"]}}"#)),
        (
            "table_card",
            format!(r#"{{"args":["in.csv"],"flags":{{"links":"{new}"}}}}"#),
        ),
        (
            "table_card",
            r#"{"args":["in.csv"],"flags":{"links":"sub/../../x.json"}}"#.to_string(),
        ),
    ] {
        let r = call(&mut s, tool, &args);
        assert!(
            text_of(&r).contains("err.mcp.path.outside"),
            "{tool} {args}: {}",
            text_of(&r)
        );
    }
    std::fs::remove_dir_all(&out).unwrap();
}

#[test]
fn a_structure_or_a_unit_with_slashes_is_no_path() {
    let mut s = server("guard_smiles", Share::Summary);
    for spec in ["C/C=C/C", "/C=C/Cl", "C(=O)(O)c1ccccc1"] {
        let r = call(&mut s, "mol_draw", &format!(r#"{{"args":["{spec}"]}}"#));
        assert!(
            !text_of(&r).contains("err.mcp.path.outside"),
            "{spec}: {}",
            text_of(&r)
        );
    }
}

#[test]
fn a_plan_or_a_manifest_that_names_a_file_out_of_the_root_does_not_reach_it() {
    let mut s = server("guard_plan", Share::Summary);
    let out = beside("plan");
    let file = json_path(&out.join("other.mzML"));
    let plan = format!(
        r#"{{"name":"p","plan":{{"format":"mzflow/2","inputs":[{{"name":"{file}","type":"raw"}}],"steps":[{{"id":"idx","step":"index.mzidx@1","in":{{"source":["file:{file}"]}}}}]}}}}"#
    );
    call(&mut s, "plan_propose", &plan);
    let r = call(&mut s, "plan_review", r#"{"name":"p"}"#);
    assert!(
        text_of(&r).contains("err.cli.input.missing"),
        "{}",
        text_of(&r)
    );
    assert!(!text_of(&r).contains("sha256"), "{}", text_of(&r));

    let row = format!(
        "id\tfile\tneutral_formula\texpected_adduct\nA\t{}\tC2H6O\t[M+H]+\n",
        out.join("other.mzML").display()
    );
    std::fs::write(s.root.join("list.tsv"), row).unwrap();
    let list = json_path(&s.root.join("list.tsv"));
    let r = call(
        &mut s,
        "msn_lib_build",
        &format!(r#"{{"args":["{list}"],"flags":{{"dry-run":true}}}}"#),
    );
    assert!(
        text_of(&r).contains("err.mcp.path.outside"),
        "{}",
        text_of(&r)
    );
    std::fs::remove_dir_all(&out).unwrap();
}

/// The blocks of an answer after the first one.
fn after_first(r: &Value) -> Vec<String> {
    let c = r.get("content").unwrap().arr();
    c.iter()
        .skip(1)
        .map(|b| b.get("text").and_then(Value::str).unwrap().to_string())
        .collect()
}

#[test]
fn what_a_command_says_beside_its_answer_reaches_the_client() {
    let mrm = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../mzlab/web/esempi/MRM-Sample-0min.mzML"
    );
    for (tag, share) in [("said", Share::Summary), ("said_none", Share::None)] {
        let mut s = server(tag, share);
        std::fs::copy(mrm, s.root.join("secretname.mzML")).unwrap();
        let r = call(&mut s, "features", r#"{"args":["secretname.mzML"]}"#);
        assert_eq!(r.get("isError"), Some(&Value::Bool(false)), "{r:?}");
        let b = after_first(&r);
        assert_eq!(b.len(), 1, "{r:?}");
        if share == Share::None {
            assert!(
                b[0].contains("not shown") && !b[0].contains("secretname"),
                "{}",
                b[0]
            );
        } else {
            assert!(b[0].contains("no MS1 scan"), "{}", b[0]);
            assert!(b[0].contains("no feature was found"), "{}", b[0]);
            assert!(b[0].lines().all(|l| !l.starts_with("recipe")), "{}", b[0]);
        }
        // a command with nothing to say answers as before, and a failure is one `error/1`
        assert!(after_first(&call(&mut s, "commands", "{}")).is_empty());
        let bad = call(&mut s, "file_info", r#"{"args":["absent.mzML"]}"#);
        assert!(after_first(&bad).is_empty(), "{bad:?}");
    }
}

#[test]
fn a_command_gets_the_everyday_form_of_a_windows_path() {
    use super::paths::everyday;
    for (path, want) in [
        (r"\\?\C:\runs\out", r"C:\runs\out"),
        (r"\\?\UNC\server\share\out", r"\\server\share\out"),
        (r"C:\runs\out", r"C:\runs\out"),
        ("/runs/out", "/runs/out"),
        ("C/C=C/C", "C/C=C/C"),
    ] {
        assert_eq!(everyday(path), want);
    }
}

#[test]
fn lib_import_reports_mixed_sources_without_spectra() {
    let mut s = server("mixed_libraries", Share::Summary);
    let fixtures = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/data/attributio/librerie_sintetiche");
    std::fs::create_dir(s.root.join("data")).unwrap();
    std::fs::create_dir(s.root.join("out")).unwrap();
    std::fs::copy(fixtures.join("lib.msp"), s.root.join("data/a.msp")).unwrap();
    std::fs::copy(fixtures.join("lib.mgf"), s.root.join("b.mgf")).unwrap();
    std::fs::write(s.root.join("data/bad.mzlib"), b"broken").unwrap();
    let args = r#"{"args":["data","b.mgf","data/a.msp"],"flags":{"dir":"out"}}"#;
    let r = call(&mut s, "lib_import", args);
    let body = text_of(&r);
    assert_eq!(exit_of(&r), 0., "{body}");
    let doc: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(doc["schema"], "lib-import/1");
    assert_eq!(doc["imported"], 2, "{body}");
    assert_eq!(doc["skipped"], 1);
    assert_eq!(doc["duplicates"], 1);
    let rows = &doc["files"];
    assert_eq!(rows[0]["format"], "msp");
    assert_eq!(rows[1]["status"], "skipped");
    assert_eq!(rows[2]["format"], "mgf");
    assert_eq!(rows[2]["source"], 1);
    assert_eq!(rows[3]["first"], 0);
    for i in [0, 2] {
        assert!(rows[i]["stats"]["read"].is_number());
        assert!(rows[i]["spectra"].is_number());
        let bytes = std::fs::read(rows[i]["output"].as_str().unwrap()).unwrap();
        let lib =
            mzlab_lib::read::Library::open(bytes.as_slice(), mzlab_lib::read::CACHE_BYTES).unwrap();
        assert!(lib.is_indexed());
        lib.verify().unwrap();
    }
    for key in ["peaks", "mz", "intensity", "precursor_mz"] {
        assert!(!body.contains(&format!("\"{key}\"")));
    }
    let root = std::path::PathBuf::from(super::everyday(s.root.to_str().unwrap()));
    let output = root.join("out");
    for i in [0, 2] {
        std::fs::remove_file(rows[i]["output"].as_str().unwrap()).unwrap();
    }
    let cli = crate::extract::tests::run(&[
        "lib",
        "import",
        root.join("data").to_str().unwrap(),
        root.join("b.mgf").to_str().unwrap(),
        root.join("data/a.msp").to_str().unwrap(),
        "--dir",
        output.to_str().unwrap(),
        "--json",
    ]);
    assert_eq!(cli.code, 0, "{}", cli.stderr);
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&cli.stdout).unwrap(),
        doc
    );
    s.share = Share::None;
    let hidden = text_of(&call(&mut s, "lib_import", args));
    assert!(!hidden.contains("a.msp"));
    assert!(hidden.contains("skipped"));
}

#[test]
fn lib_import_rejects_reserved_descendants_before_publication() {
    let mut s = server("mixed_guard", Share::Summary);
    std::fs::create_dir(s.root.join("reviews")).unwrap();
    std::fs::create_dir(s.root.join("out")).unwrap();
    std::fs::copy(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/data/attributio/librerie_sintetiche/lib.msp"),
        s.root.join("a.msp"),
    )
    .unwrap();
    for args in [
        r#"{"args":["a.msp","."],"flags":{"dir":"out"}}"#,
        r#"{"args":["a.msp","../outside"],"flags":{"dir":"out"}}"#,
        r#"{"args":["a.msp"],"flags":{"dir":"reviews"}}"#,
        r#"{"args":["a.msp"],"flags":{"dir":"../outside"}}"#,
    ] {
        let r = call(&mut s, "lib_import", args);
        assert!(
            text_of(&r).contains("err.mcp.path.outside"),
            "{args}: {}",
            text_of(&r)
        );
    }
    assert_eq!(std::fs::read_dir(s.root.join("out")).unwrap().count(), 0);
}
