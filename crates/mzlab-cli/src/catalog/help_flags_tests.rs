//! CATALOG-PATH-FLAGS: `commands --json PATH` names every flag of the command's own `--help` usage block, and a flag is `required` exactly when
//! every usage form writes it outside `[ ]` and `( )` (`catalog/full.rs`). The help is read here without the catalog's reader of it.

use std::collections::BTreeMap;

use crate::cmd::entries;

/// The flags of one usage form, found without the catalog's parser: every `--word`, required when no bracket or parenthesis is open around it.
fn form_flags(form: &str) -> BTreeMap<String, bool> {
    let (mut out, mut depth, mut word) = (BTreeMap::new(), 0i32, String::new());
    for ch in form.chars().chain(std::iter::once(' ')) {
        if ch.is_whitespace() || "[]()|".contains(ch) {
            if word.starts_with("--") {
                out.entry(std::mem::take(&mut word)).or_insert(depth == 0);
            }
            word.clear();
            match ch {
                '[' | '(' => depth += 1,
                ']' | ')' => depth -= 1,
                _ => {}
            }
        } else {
            word.push(ch);
        }
    }
    out.remove("--help");
    out
}

#[test]
fn the_detail_form_names_every_flag_of_the_help_with_its_brackets() {
    let (mut added, mut wrong) = (0, Vec::new());
    for e in entries() {
        let forms: Vec<BTreeMap<String, bool>> = crate::catalog::full::help_forms(e)
            .iter()
            .map(|f| form_flags(f))
            .collect();
        if forms.is_empty() {
            continue;
        }
        let mut path = vec!["commands".to_string(), "--json".to_string()];
        path.extend(e.name.split(' ').map(String::from));
        let o = crate::execute(&path);
        let doc: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
        let c = &doc["commands"][0];
        assert_eq!(c["path"], e.name);
        let listed: BTreeMap<String, bool> = c["flags"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|f| {
                let name = f["name"].as_str().unwrap().to_string();
                (name, f.get("required").is_some())
            })
            .collect();
        for name in forms.iter().flat_map(|f| f.keys()) {
            let required = forms.iter().all(|f| f.get(name) == Some(&true));
            if listed.get(name) != Some(&required) {
                wrong.push(format!(
                    "{} {name}: listed {:?}, required in every usage form {required}",
                    e.name,
                    listed.get(name)
                ));
            }
            added += usize::from(!e.help.contains(name.as_str()));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    // `flow run --workers`, `file convert --compression`, ...: well over a hundred flags the table line does not write
    assert!(added > 100, "only {added} flags beyond the table lines");
}

#[test]
fn the_usage_forms_are_the_lines_of_the_command_only() {
    let e = entries().find(|e| e.name == "msn graph").unwrap();
    let forms = crate::catalog::full::help_forms(e);
    assert!(
        !forms.is_empty() && forms.iter().all(|f| f.starts_with("msn graph ")),
        "{forms:?}"
    );
    for option in ["--precursor-tol", "--merge-energies"] {
        assert!(e.help.contains(option));
        assert!(forms.iter().all(|form| form.contains(option)));
    }
    let e = entries().find(|e| e.name == "raw ms2").unwrap();
    // the `common: [...]` line of the help belongs to the forms
    assert!(
        crate::catalog::full::help_forms(e)
            .iter()
            .any(|f| f.contains("--polarity")),
        "raw ms2"
    );
}
