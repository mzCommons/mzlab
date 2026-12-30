use super::*;

fn ask() -> Ask {
    Ask {
        root: "/data/my work".into(),
        share: "summary".into(),
        peaks: false,
    }
}

/// A home folder with these files in it.
fn home_with(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let h = std::env::temp_dir().join(format!("mzlab-apps-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&h);
    for (f, t) in files {
        std::fs::create_dir_all(h.join(f).parent().unwrap()).unwrap();
        std::fs::write(h.join(f), t).unwrap();
    }
    std::fs::create_dir_all(&h).unwrap();
    h
}

fn row(h: &Path, id: &str) -> App {
    list(h, None).into_iter().find(|a| a.id == id).unwrap()
}

const CODEX: &str = "# my notes\nmodel = \"x\"\n\n[mcp_servers.other]\ncommand = \"o\"\n\n[mcp_servers.other.env]\nA = \"1\"\n";
const LM: &str = "{\"mcpServers\":{\"other\":{\"url\":\"https://example.org\"}},\"z\":[1,2]}";

#[test]
fn a_connection_keeps_the_rest_and_a_disconnection_gives_it_back() {
    let h = home_with(
        "both",
        &[(".codex/config.toml", CODEX), (".lmstudio/mcp.json", LM)],
    );
    for id in ["codex", "lmstudio"] {
        assert_eq!(row(&h, id).connected, Some(false));
        let d = connect(&h, id, &ask(), &h, false).unwrap();
        assert!(d.changed && d.copy.as_ref().is_some_and(|c| c.is_file()));
        let r = row(&h, id);
        assert_eq!(r.connected, Some(true));
        assert_eq!(root_of(&r.args).unwrap(), "/data/my work", "{id}");
        // twice is once
        assert!(!connect(&h, id, &ask(), &h, false).unwrap().changed);
        assert!(disconnect(&h, id, false).unwrap().changed);
        assert!(!disconnect(&h, id, false).unwrap().changed);
        assert_eq!(row(&h, id).connected, Some(false));
    }
    assert_eq!(
        std::fs::read_to_string(h.join(".codex/config.toml")).unwrap(),
        CODEX
    );
    let t = std::fs::read_to_string(h.join(".lmstudio/mcp.json")).unwrap();
    let v = |t: &str| mzlab_core::json::parse(t.as_bytes()).unwrap();
    assert_eq!(format!("{:?}", v(&t)), format!("{:?}", v(LM)));
    let _ = std::fs::remove_dir_all(h);
}

#[test]
fn a_file_that_cannot_be_read_is_left_alone() {
    for (id, f, t) in [
        ("lmstudio", ".lmstudio/mcp.json", "{ // mine\n}"),
        ("lmstudio", ".lmstudio/mcp.json", "{\"mcpServers\": []}"),
        (
            "codex",
            ".codex/config.toml",
            "mcp_servers = { a = { command = \"b\" } }\n",
        ),
        (
            "codex",
            ".codex/config.toml",
            "[mcp_servers]\nmzlab = { command = \"b\" }\n",
        ),
    ] {
        let h = home_with("bad", &[(f, t)]);
        let e = connect(&h, id, &ask(), &h, false).err().unwrap();
        assert_eq!(e.key, "err.mcp.apps.file", "{t}");
        assert!(!row(&h, id).problem.is_empty());
        assert!(disconnect(&h, id, false).is_err());
        assert_eq!(std::fs::read_to_string(h.join(f)).unwrap(), t);
        let _ = std::fs::remove_dir_all(h);
    }
}

#[test]
fn toml_our_table_wherever_it_is_and_only_that_one() {
    let t = "[mcp_servers.\"mzlab\"]\ncommand = \"old\"\n[mcp_servers.mzlab.env]\nA = \"1\"\n[mcp_servers.mzlab2]\ncommand = \"k\"\nnote = \"\"\"\n[mcp_servers.mzlab]\n\"\"\"\n";
    let left = toml::without(t);
    assert!(left.starts_with("[mcp_servers.mzlab2]") && left.contains("\n[mcp_servers.mzlab]\n"));
    let new = toml::with(t, "C:\\mz Lab\\mzlab.exe", &["mcp".into()]).unwrap();
    assert!(new.ends_with(
        "\n[mcp_servers.mzlab]\ncommand = \"C:\\\\mz Lab\\\\mzlab.exe\"\nargs = [\"mcp\"]\n"
    ));
    assert_eq!(toml::args(&new).unwrap().unwrap(), ["mcp"]);
}

#[test]
fn an_app_that_is_not_here_and_a_dry_run_write_nothing() {
    let h = home_with("none", &[]);
    let e = connect(&h, "codex", &ask(), &h, false).err().unwrap();
    assert_eq!(e.key, "err.mcp.apps.missing");
    assert!(!h.join(".codex").exists() && !row(&h, "codex").found);
    std::fs::create_dir_all(h.join(".codex")).unwrap();
    let d = connect(&h, "codex", &ask(), &h, true).unwrap();
    assert!(d.changed && d.text.contains("[mcp_servers.mzlab]"));
    assert!(!h.join(".codex/config.toml").exists());
    assert_eq!(
        connect(&h, "nope", &ask(), &h, false).err().unwrap().key,
        "err.mcp.apps.unknown"
    );
    let _ = std::fs::remove_dir_all(h);
}

#[test]
fn claude_gets_an_extension_that_starts_this_program() {
    let h = home_with("claude", &[("Library/Application Support/Claude/x", "")]);
    assert!(row(&h, "claude").found && row(&h, "claude").connected.is_none());
    let d = connect(&h, "claude", &ask(), &h.join("out"), false).unwrap();
    let z = mzlab_core::zip::unzip_stored(&std::fs::read(&d.file).unwrap()).unwrap();
    let m = mzlab_core::json::parse(&z[0].1).unwrap();
    let c = m.get("server").and_then(|s| s.get("mcp_config")).unwrap();
    assert_eq!(z[0].0, "manifest.json");
    assert!(Path::new(c.get("command").unwrap().str().unwrap()).is_file());
    assert_eq!(
        c.get("args").unwrap().at(2).unwrap().str(),
        Some("/data/my work")
    );
    let entry = m.get("server").unwrap().get("entry_point").unwrap();
    assert!(z.iter().any(|f| Some(f.0.as_str()) == entry.str()));
    assert_eq!(
        disconnect(&h, "claude", false).err().unwrap().key,
        "err.mcp.apps.claude_off"
    );
    std::fs::write(h.join(LOG_FILE), "x").unwrap();
    assert!(list(&h, h.to_str())[0].used.is_some());
    let _ = std::fs::remove_dir_all(h);
}
