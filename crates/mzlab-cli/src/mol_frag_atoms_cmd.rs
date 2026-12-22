//! `mzlab-cli mol frag-atoms REQUEST.json|- [--out PATH]`: the `frag-atoms/1` of a structure and the peaks of its MS2 spectrum, byte for byte what the
//! Libraries tab shows on the page and in the app.

use crate::Outcome;

pub const HELP: &str = "mzlab-cli mol frag-atoms: the atoms of a structure that explain each MS2 peak, as JSON (frag-atoms/1).

usage: mzlab-cli mol frag-atoms REQUEST.json|- [--out PATH]

  REQUEST.json  {\"smiles\": \"...\", \"polarity\": 1|-1, \"ppm\": 10, \"peaks\": [{\"mz\": 91.054, \"kind\": \"direct\"|\"shifted\"}]};
                - reads the standard input
  --out PATH    write there instead of the standard output

The m/z are those of the spectrum of the structure itself (for an analog, the library side of each pair). Each peak lists every explanation:
a piece from one cut acyclic single bond, or the uncut molecule (bond null), with its atoms (from 0, in the order of the SMILES), ion form
and ppm error. An empty list means no single cut explains the peak. With shifted peaks, regions splits the atoms into kept, changed (where
the mass difference may sit) and undecided. warnings: mixture, charged (not cut), conflict. Hypotheses, never an assignment.";

pub fn run(args: Vec<String>) -> Outcome {
    crate::emit::request(args, HELP, "mol frag-atoms", |text| {
        mzlab_feat::chem::peak_atoms::frag_atoms_json(text).map_err(|e| Outcome::fail_error(&e))
    })
}

#[cfg(test)]
mod tests {
    use crate::execute;

    fn run(a: &[&str]) -> crate::Outcome {
        execute(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn the_command_prints_the_fixture_of_the_site_and_the_app() {
        // the same fixture checks the `.wasm` (tests/test_msngrafo_wasm.py) and the app (rpc_peaks_tests.rs)
        let fx: serde_json::Value =
            serde_json::from_str(include_str!("../../../tests/data/frag_atoms/analog.json"))
                .unwrap();
        let p = std::env::temp_dir().join(format!("frag_atoms_{}.json", std::process::id()));
        std::fs::write(&p, fx["request"].to_string()).unwrap();
        let o = run(&["mol", "frag-atoms", p.to_str().unwrap()]);
        std::fs::remove_file(&p).ok();
        assert_eq!(o.code, 0, "{}", o.stderr);
        assert_eq!(
            String::from_utf8(o.stdout).unwrap(),
            format!("{}\n", fx["answer"].as_str().unwrap())
        );
    }

    #[test]
    fn exit_codes_are_distinct() {
        let p = std::env::temp_dir().join(format!("frag_atoms_bad_{}.json", std::process::id()));
        for (text, code) in [
            ("not json", 4),
            ("{\"smiles\":\"CC\",\"polarity\":1}", 4),
            (
                "{\"smiles\":\"[Xx]C\",\"polarity\":1,\"peaks\":[{\"mz\":50}]}",
                1,
            ),
        ] {
            std::fs::write(&p, text).unwrap();
            let o = run(&["mol", "frag-atoms", p.to_str().unwrap()]);
            assert_eq!(o.code, code, "{text}: {}", o.stderr);
        }
        std::fs::remove_file(&p).ok();
        assert_eq!(run(&["mol", "frag-atoms"]).code, 2);
        assert_eq!(run(&["mol", "frag-atoms", "--help"]).code, 0);
    }
}
