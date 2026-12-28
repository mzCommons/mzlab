//! `licenses [--json]`: the licence of mzLab, the table of the third-party material and the notices of the Rust crates compiled into mzLab
//! (the notices also hold the code copied into the repository and the npm packages inside Ketcher; `--json` lists the crates only). The texts are
//! `LICENSE` and `docs/licenses/`, embedded here, so the CLI binary carries them wherever it is copied: its archives hold nothing else.

use crate::Outcome;

const OWN: &str = include_str!("../../../../LICENSE");
const TABLE: &str = include_str!("../../../../docs/licenses/THIRD-PARTY-LICENSES.md");
/// Written by `tools/third_party_notices.py` from `Cargo.lock`.
const NOTICES: &str = include_str!("../../../../docs/licenses/THIRD-PARTY-NOTICES.txt");

/// `(name, version, licence)` of every crate named in the notices, in file order, each once.
fn crates() -> Vec<(&'static str, &'static str, &'static str)> {
    let mut out: Vec<(&str, &str, &str)> = Vec::new();
    let mut in_head = false;
    for line in NOTICES.lines() {
        // exact marker lines (`tools/third_party_notices.py` stops if a licence text holds one)
        if line == "=== mzlab:crates ===" {
            in_head = true;
        } else if line == "=== mzlab:text ===" {
            in_head = false;
        } else if in_head {
            let mut p = line.splitn(3, ' ');
            if let (Some(n), Some(v), Some(l)) = (p.next(), p.next(), p.next()) {
                let l = l.trim_start_matches('(').trim_end_matches(')');
                if !out.iter().any(|c| c.0 == n && c.1 == v) {
                    out.push((n, v, l));
                }
            }
        }
    }
    out
}

pub(crate) fn run(args: Vec<String>) -> Outcome {
    let json = args.iter().any(|a| a == "--json");
    if let Some(a) = args.iter().find(|a| *a != "--json") {
        return Outcome::fail(&format!("unknown argument {a}"));
    }
    if !json {
        return Outcome::ok([OWN, TABLE, NOTICES].join("\n").into_bytes());
    }
    let mut o = mzlab_core::json::Out::default();
    o.raw("{\"schema\":\"licenses/1\",\"crates\":[");
    for (i, (n, v, l)) in crates().into_iter().enumerate() {
        o.raw(if i == 0 { "{\"name\":" } else { ",{\"name\":" })
            .str(n);
        o.raw(",\"version\":").str(v);
        o.raw(",\"license\":").str(l);
        o.raw("}");
    }
    o.raw("]}\n");
    Outcome::ok(o.0.into_bytes())
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_list_matches_the_notices_and_names_the_crates_once() {
        let v: serde_json::Value =
            serde_json::from_slice(&super::run(vec!["--json".into()]).stdout).unwrap();
        assert_eq!(v["schema"], "licenses/1");
        let list = v["crates"].as_array().unwrap();
        assert!(list.len() > 100);
        assert!(list.iter().all(|c| ["name", "version", "license"]
            .iter()
            .all(|k| c[k].as_str().is_some_and(|s| !s.is_empty()))));
        let head = super::NOTICES
            .lines()
            .find(|l| l.starts_with("crates: "))
            .unwrap();
        assert_eq!(head, format!("crates: {}", list.len()));
        assert!(super::NOTICES.contains("Apache License"));
        let plain = super::run(vec![]);
        assert_eq!(plain.code, 0);
        let text = String::from_utf8(plain.stdout).unwrap();
        assert!(text.starts_with(super::OWN) && text.ends_with(super::NOTICES));
        // material that is no crate: the table names it, the notices hold its text
        for name in [
            "PSI-MS vocabulary",
            "NORMAN SusDat",
            "OpenReadout, BAF",
            "=== mzlab:other ===",
        ] {
            assert!(text.contains(name), "{name}");
        }
        assert_eq!(super::run(vec!["--x".into()]).code, 2);
    }
}
