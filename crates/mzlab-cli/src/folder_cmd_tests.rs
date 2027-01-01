use super::*;
use serde_json::Value;

fn tree(files: &[&str]) -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    for f in files {
        let p = d.path().join(f);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, b"xy").unwrap();
    }
    d
}

fn rows(d: &Path) -> Vec<String> {
    list(d)
        .into_iter()
        .map(|i| format!("{}:{}:{}", i.path, i.kind, i.bundle.unwrap_or("-")))
        .collect()
}

#[test]
fn a_folder_that_is_itself_a_run_is_listed_as_that_run() {
    let d = tree(&[
        "batch.D/Alpha.D/AcqData/MSScan.bin",
        "batch.D/Bravo.raw/_FUNC001.DAT",
    ]);
    for (name, kind) in [("Alpha.D", "d"), ("Bravo.raw", "waters-raw")] {
        assert_eq!(
            rows(&d.path().join("batch.D").join(name)),
            [format!(".:data:{kind}")]
        );
    }
    // a folder of runs named like one lists the runs
    assert_eq!(
        rows(&d.path().join("batch.D")),
        ["Alpha.D:data:d", "Bravo.raw:data:waters-raw"]
    );
}

#[test]
fn kinds() {
    assert_eq!(kind_of("A.MZML"), Some("data"));
    assert_eq!(kind_of("s.wiff.scan"), Some("scan"));
    assert_eq!(kind_of("s.imzML"), Some("data"));
    assert_eq!(kind_of("s.IBD"), Some("scan"));
    assert_eq!(kind_of("m.DAM"), Some("method"));
    assert_eq!(kind_of("m.EXP"), Some("method"));
    assert_eq!(kind_of("m.lcm"), Some("method"));
    assert_eq!(kind_of("notes.txt"), None);
}

#[test]
fn list_is_recursive_skips_hidden_and_enters_no_bundle() {
    let d = tree(&[
        "a.mzML",
        "note.txt",
        "sub/w.wiff",
        "sub/w.wiff.scan",
        "sub/.git/x.mzML",
        "a/b/c/d/deep.mzML",
        "gc/x.D/data.ms",
        "gc/x.D/AcqData/Contents.xml",
        "gc/x.D/AcqData/hidden.mzML",
        "lc/Y.d/analysis.tdf",
        "lc/Y.d/analysis.tdf_bin",
        "wat/z.raw/_FUNC001.DAT",
        "wat/z.raw/_extern.inf",
        "notwaters/q.raw/readme.csv",
        "empty.D/x.txt",
    ]);
    assert_eq!(
        rows(d.path()),
        [
            "a.mzML:data:-",
            "empty.D:data:d",
            "gc/x.D:data:d",
            "lc/Y.d:data:d",
            "notwaters/q.raw/readme.csv:table:-",
            "sub/w.wiff:data:-",
            "sub/w.wiff.scan:scan:-",
            "wat/z.raw:data:waters-raw",
        ]
    );
    let gc = list(d.path())
        .into_iter()
        .find(|i| i.name == "x.D")
        .unwrap();
    assert_eq!((gc.members, gc.size, gc.dir.as_str()), (Some(3), 6, "gc/"));
}

/// A ChemStation run whose folder lost its `.D`, and its file copied out under another name; the text SIRIUS reads has the same extension.
#[test]
fn a_chemstation_file_is_told_from_a_text_of_its_extension() {
    let d = tree(&["QC/DATA.MS", "QC/acqmeth.txt", "sirius.ms", "blank.MS"]);
    std::fs::write(d.path().join("blank.MS"), [1, 0x32, 0, 0]).unwrap();
    std::fs::write(d.path().join("sirius.ms"), ">compound x").unwrap();
    assert_eq!(rows(d.path()), ["QC:data:d", "blank.MS:data:-"]);
}

/// The runs of Clarity, EZChrom, Isodat and UNICORN, and the files of other programs with their endings.
#[test]
fn the_runs_of_other_programs_are_told_by_their_first_bytes() {
    let d = tree(&[]);
    let files: [(&str, &[u8]); 9] = [
        ("a.prm", b"\x5a\xa5\0"),
        ("a.dat.asc", b"Version:\t3"),
        ("a.res", b"\x11\x47\x11\x47"),
        ("a.Result", b"PK\x03\x04"),
        ("b.dxf", b"\xff\xff\x01"),
        ("plan.dxf", b"  0\r\nSECTION"),
        ("model.prm", b"param 1"),
        ("grid.asc", b"ncols 4"),
        ("solver.res", b"1 2 3"),
    ];
    for (name, b) in files {
        std::fs::write(d.path().join(name), b).unwrap();
    }
    let ours = [
        "a.Result:data:-",
        "a.dat.asc:data:-",
        "a.prm:data:-",
        "a.res:data:-",
        "b.dxf:data:-",
    ];
    assert_eq!(rows(d.path()), ours);
}

#[test]
fn the_command_prints_folder_1_and_has_exit_codes() {
    let d = tree(&["a.mzML", "r.D/data.ms"]);
    let a = |v: &[&str]| crate::execute(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    let p = d.path().to_str().unwrap();
    let o = a(&["file", "list", p, "--json"]);
    assert_eq!(o.code, 0);
    let v: Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(v["schema"], "folder/1");
    assert_eq!(v["items"][1]["bundle"], "d");
    assert_eq!(v["items"][0]["bundle"], Value::Null);
    assert_eq!(a(&["file", "list", "/nonexistent-mzlab"]).code, 4);
    assert_eq!(a(&["file", "list"]).code, 2);
    assert_eq!(a(&["file", "list", "nope", p]).code, 2);
    assert_eq!(a(&["file", "list", "--help"]).code, 0);
}

#[test]
fn resolve_refuses_escapes() {
    let r = Path::new("/data");
    assert_eq!(
        resolve(r, "sub/a.mzML"),
        Some(PathBuf::from("/data/sub/a.mzML"))
    );
    for bad in ["", "../x.mzML", "sub/../../x", "/etc/passwd"] {
        assert_eq!(resolve(r, bad), None, "{bad}");
    }
}

/// A linked file has the size of the file it leads to, and a broken link is left out.
#[cfg(unix)]
#[test]
fn a_linked_file_has_the_size_of_the_file() {
    let d = tree(&["real/a.mzML", "real/in/b.D/c.bin"]);
    std::os::unix::fs::symlink("real/in/b.D", d.path().join("k.D")).unwrap();
    std::os::unix::fs::symlink("real", d.path().join("folder")).unwrap();
    std::os::unix::fs::symlink("real/a.mzML", d.path().join("l.mzML")).unwrap();
    std::os::unix::fs::symlink("nowhere", d.path().join("broken.mzML")).unwrap();
    let sizes: Vec<_> = list(d.path())
        .into_iter()
        .map(|i| format!("{} {}", i.path, i.size))
        .collect();
    assert_eq!(
        sizes,
        ["k.D 2", "l.mzML 2", "real/a.mzML 2", "real/in/b.D 2"]
    );
}

/// A folder that cannot be read is an error, not an empty list (the superuser reads every folder: nothing to check there).
#[cfg(unix)]
#[test]
fn a_folder_that_cannot_be_read_is_an_error() {
    use std::os::unix::fs::PermissionsExt;
    let d = tree(&["shut/a.mzML"]);
    let shut = d.path().join("shut");
    fs::set_permissions(&shut, fs::Permissions::from_mode(0o000)).unwrap();
    if fs::read_dir(&shut).is_err() {
        let o = crate::execute(&["file".into(), "list".into(), shut.display().to_string()]);
        assert_eq!(o.code, 4, "{}", o.stderr);
    }
    fs::set_permissions(&shut, fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn a_path_without_a_name_gets_the_one_of_its_run() {
    let d = tree(&["Blank 1.d/AcqData/a.bin"]);
    let from = |p: &str| named_run(d.path().join(p).to_str().unwrap());
    let got = from("Blank 1.d/AcqData/..").unwrap();
    assert!(Path::new(&got).ends_with("Blank 1.d"), "{got}");
    // a folder that is no run, a path that has its name, nothing at all
    assert_eq!(from("Blank 1.d/.."), None);
    assert_eq!(from("Blank 1.d"), None);
    assert_eq!(named_run(""), None);
}

#[test]
fn batch_log_orders_sibling_runs_in_the_cli_and_mcp() {
    use crate::cmd::mcp::{
        tests::{call, server, text_of},
        Share,
    };

    let mut s = server("batch_order", Share::Tables);
    let dir = s.root.join("set.B");
    for name in ["a.d", "c.D", "d,1.d", "e.d"] {
        fs::create_dir_all(dir.join(name)).unwrap();
    }
    fs::write(dir.join("b.csv"), "notes").unwrap();
    let log = dir.join("batchLOG.CSV");
    fs::write(
        &log,
        concat!(
            "\u{feff}\"Sample\",\"fILE nAME\"\r\n",
            "\"two\r\nlines\",\"C:\\batch\\D,1.D\"\r\n",
            "missing,not-found.d\r\n",
            "second,/export/c.d\r\n",
            "duplicate,c.D\r\n",
            "not a run,b.csv\r\n"
        ),
    )
    .unwrap();
    assert_eq!(
        batch_order::logged_runs(&log),
        ["D,1.D", "not-found.d", "c.d"]
    );
    let cli = crate::execute(&[
        "file".into(),
        "list".into(),
        dir.to_string_lossy().into_owned(),
        "--json".into(),
    ]);
    assert_eq!(cli.code, 0, "{}", cli.stderr);
    let doc: Value = serde_json::from_slice(&cli.stdout).unwrap();
    let names: Vec<_> = doc["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        ["d,1.d", "b.csv", "batchLOG.CSV", "c.D", "a.d", "e.d"]
    );
    let reply = call(&mut s, "file_list", r#"{"args":["set.B"]}"#);
    let mcp: Value = serde_json::from_str(&text_of(&reply)).unwrap();
    assert_eq!(mcp["items"], doc["items"]);
}

#[test]
fn batch_log_fallback_preserves_path_order_and_stays_inside_its_batch() {
    let d = tree(&[
        "first.b/a.d/x",
        "first.b/z.d/x",
        "second.b/a.d/x",
        "second.b/z.d/x",
        "plain/a.d/x",
        "plain/z.d/x",
    ]);
    let names = || {
        list(d.path())
            .into_iter()
            .filter(|i| i.bundle.is_some())
            .map(|i| i.path)
            .collect::<Vec<_>>()
    };
    let before = names();
    let log = d.path().join("first.b/BatchLog.csv");
    for text in [
        "Sample\nz.d",
        "File Name\nunknown.d",
        &format!("File Name\nz.d\n{}", " ".repeat(2 * 1024 * 1024)),
    ] {
        fs::write(&log, text).unwrap();
        assert_eq!(names(), before);
    }
    for name in ["first.b", "plain"] {
        fs::write(d.path().join(name).join("BatchLog.csv"), "File Name\nz.d").unwrap();
    }
    assert_eq!(
        names(),
        [
            "first.b/z.d",
            "first.b/a.d",
            "plain/a.d",
            "plain/z.d",
            "second.b/a.d",
            "second.b/z.d"
        ]
    );
}

#[cfg(unix)]
#[test]
fn batch_log_never_follows_a_link() {
    let d = tree(&["set.b/a.d/x", "set.b/z.d/x"]);
    let target = d.path().join("other.csv");
    fs::write(&target, "File Name\nz.d").unwrap();
    let log = d.path().join("set.b/BatchLog.csv");
    std::os::unix::fs::symlink(target, &log).unwrap();
    assert!(batch_order::logged_runs(&log).is_empty());
}
