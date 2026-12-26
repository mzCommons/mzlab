//! The citation of mzLab, written ONCE: `--help`, `--version`, `steps --json`, `llm tools` and the `prov.json` of a run all take it from here.
//! The URL, the DOI and the line itself live in `mzlab_core::cite` (the feature card of the site and the app prints the same line): the DOI is the Zenodo concept DOI,
//! the same as `doi` in `CITATION.cff`.

pub use mzlab_core::cite::{DOI, URL};

/// The licence of mzLab and the page of the legal notes (`LEGAL.md`: intended use, no warranty, trademarks). The address is on the site, not in the repository,
/// so an installed version keeps a working link when the file moves; the About box shows the same one (`tests/test_public_site.py`).
pub const LICENSE: &str = "MIT";
pub const LEGAL: &str = "https://mzcommons.github.io/mzlab/legal/";

/// The version of this build.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The full commit this binary was built from (`build.rs`: `MZLAB_COMMIT`, else git); `None` when the build knew neither.
pub fn commit() -> Option<&'static str> {
    Some(env!("MZLAB_CLI_COMMIT")).filter(|c| !c.is_empty())
}

/// The first 7 characters of the commit, as `git rev-parse --short` writes it.
pub fn commit_short() -> Option<&'static str> {
    commit().map(|c| &c[..7.min(c.len())])
}

/// Is this a release build? `release.yml` sets `MZLAB_RELEASE` when it compiles the binaries it publishes (`build.rs`).
pub fn is_release() -> bool {
    env!("MZLAB_CLI_RELEASE") == "1"
}

/// The version this build prints for citation: `X.Y.Z` for a release, else `X.Y.Z+<7 hex commit>` (`X.Y.Z+dev` without a commit).
pub fn build() -> String {
    mzlab_core::cite::build_version(commit(), is_release())
}

/// The answer of `--version`: the display version and the commit, so a build can be told from another with the same version. There is no build date:
/// a date would make two builds of one commit differ.
pub fn version_line() -> String {
    format!(
        "mzlab-cli {} (commit {})",
        build(),
        commit_short().unwrap_or("unknown")
    )
}

/// The legal line of `--version`: licence, intended use and where the notes are.
pub fn legal_line() -> String {
    format!("Licence {LICENSE}; research and teaching software, not for diagnostic or clinical use: {LEGAL}")
}

/// `--version --json` (`version/1`): the same facts with stable keys (`version` is the plain `X.Y.Z`, `build` the display version, `release` whether it is a
/// release build); `commit` and `commit_short` are `null` for a build that knew no commit.
pub fn version_json() -> String {
    let mut o = mzlab_core::json::Out::default();
    o.raw("{\"schema\":\"version/1\",\"name\":\"mzlab-cli\",\"version\":")
        .str(VERSION);
    o.raw(",\"build\":").str(&build());
    o.raw(&format!(",\"release\":{}", is_release()));
    for (key, v) in [("commit", commit()), ("commit_short", commit_short())] {
        o.raw(&format!(",\"{key}\":"));
        match v {
            Some(v) => o.str(v),
            None => o.raw("null"),
        };
    }
    o.raw(",\"license\":").str(LICENSE);
    o.raw(",\"legal\":").str(LEGAL);
    o.raw(",").raw(&member()).raw("}\n");
    o.0
}

/// `mzLab 1.2.3+abc1234, https://github.com/mzCommons/mzlab, DOI: 10.5281/zenodo.24946752` (the display version of this build). The catalogs (`commands`, `flow steps`,
/// `llm tools`) carry the plain `mzlab_core::cite::text()`: they describe the program, so their bytes do not change with the commit.
pub fn text() -> String {
    mzlab_core::cite::text_for(&build())
}

/// The reminder line of `--help` and the usage errors: the plain version, so the help text (and its snapshot) does not change with the commit.
pub fn reminder() -> String {
    format!(
        "If you use mzLab, please cite it: {}",
        mzlab_core::cite::text()
    )
}

/// The reminder line of `--version`: the display version of this build.
pub fn reminder_build() -> String {
    format!("If you use mzLab, please cite it: {}", text())
}

/// `"citation":"..."` as a JSON member (no leading comma).
pub fn member() -> String {
    let mut o = mzlab_core::json::Out::default();
    o.raw("\"citation\":").str(&text());
    o.0
}

/// The member of the catalogs (`flow steps`, `flow defaults`, `llm tools`): the plain version, so that their bytes do not change with the commit.
pub fn member_plain() -> String {
    let mut o = mzlab_core::json::Out::default();
    o.raw("\"citation\":").str(&mzlab_core::cite::text());
    o.0
}

/// `json` with the `"citation"` member inserted right after the first `anchor` (which must end with a comma), for the CLI-only outputs;
/// `json` unchanged when the anchor is missing.
pub fn after(json: &str, anchor: &str, indent: &str) -> String {
    match json.split_once(anchor) {
        Some((head, tail)) => format!("{head}{anchor}{indent}{},{tail}", member()),
        None => json.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use crate::execute;

    fn run(a: &[&str]) -> String {
        let o = execute(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(o.code, 0, "{a:?}");
        String::from_utf8(o.stdout).unwrap()
    }

    #[test]
    fn version_names_the_build_in_text_and_in_json() {
        let text = run(&["--version"]);
        let first = text.lines().next().unwrap();
        assert!(
            first.starts_with(&format!("mzlab-cli {} (commit ", super::build())),
            "{first}"
        );
        let v: serde_json::Value = serde_json::from_str(&run(&["--version", "--json"])).unwrap();
        assert_eq!(v["schema"], "version/1");
        assert_eq!(v["name"], "mzlab-cli");
        assert_eq!(v["version"], super::VERSION);
        assert_eq!(v["build"], super::build());
        assert_eq!(v["release"], super::is_release());
        // a build that is not a release names its commit; the citation line carries the same string
        assert!(
            super::is_release()
                || v["build"]
                    .as_str()
                    .unwrap()
                    .starts_with(&format!("{}+", super::VERSION))
        );
        assert!(super::text().starts_with(&format!("mzLab {},", super::build())));
        assert_eq!(v["citation"], super::text());
        assert_eq!(v["license"], "MIT");
        assert!(v["legal"].as_str().unwrap().ends_with("/legal/"));
        assert_eq!(text.lines().nth(2).unwrap(), super::legal_line());
        // the keys are the ones of the schema, and the commit is the one the line shows
        let schema: serde_json::Value =
            serde_json::from_str(&run(&["schema", "version/1"])).unwrap();
        let mut keys: Vec<&String> = v.as_object().unwrap().keys().collect();
        let mut want: Vec<String> = schema["required"]
            .as_array()
            .unwrap()
            .iter()
            .map(|k| k.as_str().unwrap().to_string())
            .collect();
        keys.sort();
        want.sort();
        assert_eq!(keys, want.iter().collect::<Vec<_>>());
        match super::commit() {
            Some(c) => {
                assert_eq!(c.len(), 40);
                assert_eq!(v["commit"], c);
                assert_eq!(v["commit_short"], &c[..7]);
                assert!(first.ends_with(&format!("(commit {})", &c[..7])));
            }
            None => {
                assert!(v["commit"].is_null() && v["commit_short"].is_null());
                assert!(first.ends_with("(commit unknown)"));
            }
        }
        // two runs of one binary answer alike: no date, no clock
        assert_eq!(run(&["--version"]), text);
        assert_eq!(run(&["-V", "--json"]), run(&["--version", "--json"]));
    }
}
