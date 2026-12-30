//! The peptide search (`lr_pepsearch`, `peptide-search/1`) in the app: the bytes of the core function the CLI uses, on the invented run of
//! `tests/data/pepsearch`. The `.wasm` of the site is held to the CLI by `tests/test_pepsearch_wasm.py`.
use std::path::Path;

use mzlab_core::pepsearch::route::Proteins;
use mzlab_core::routes::Query;
use mzlab_desktop::rpc::Answer;
use mzlab_desktop::State;
use serde_json::json;

const QUERIES: [&str; 7] = [
    "",
    "variable=Phospho@S,T;Oxidation@M&maxvar=1&decoys=1&q=0.5",
    "format=csv",
    "format=csv&table=peptides&enzyme=lys-c&q=1",
    "q=7",
    "of=glycopeptides&motif=N&q=1",
    "of=glycopeptides&glycans=Nope3",
];

const GLYCO: [&str; 3] = [
    "of=glycopeptides",
    "of=glycopeptides&glycans=Hex5HexNAc2%0AHex5HexNAc4NeuAc2&decoys=1&q=0.5",
    "of=glycopeptides&format=csv&table=glycopeptides",
];

#[test]
fn the_app_gives_the_answer_of_the_core() {
    same("pepsearch", &QUERIES, ["", "spectra", "peptides"]);
}

#[test]
fn the_app_gives_the_glycopeptides_of_the_core() {
    let tables = ["of=glycopeptides", "spectra", "glycopeptides"];
    same("glycopepsearch", &GLYCO, tables);
}

/// `tables`: a search, then the tables of its answer.
fn same(folder: &str, queries: &[&str], [asked, first, second]: [&str; 3]) {
    let dir = std::env::temp_dir().join(format!("mzlab_{folder}_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let data = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/data")
        .join(folder);
    let st = State::new();
    st.set_index_folder(dir.join("idx")).unwrap();
    st.set_data_folder(dir.join("store"));
    let pick = |name: &str| st.pick(data.join(name)).unwrap().0;
    let (run, fasta) = (pick("run.mzML"), pick("proteins.fasta"));
    let put = json!({"name": "run.mzML", "fid": run});
    st.rpc("lr_put", &put, &[]).unwrap();
    st.rpc("lr_index", &json!({"name": "run.mzML"}), &[])
        .unwrap();
    let mzidx = std::fs::read(dir.join("idx").join("run.mzML.mzidx")).unwrap();
    let size = mzidx.len() as u64;
    let open = mzlab_core::idxread::Index::open(mzidx, size).unwrap();
    let mut core = mzlab_core::routes::Routes::new(open);
    let bytes = std::fs::read(data.join("proteins.fasta")).unwrap();
    let proteins = Proteins {
        name: "proteins.fasta",
        bytes: &bytes,
    };
    for q in queries {
        let want = core.peptide_search(&Query::parse(q), &proteins, 1, &mut |_, _| true);
        let ask = json!({"name": "run.mzML", "fid": fasta, "query": q});
        let got = match st.rpc("lr_pepsearch", &ask, &[]) {
            Ok(Answer::Text(t)) => Ok(t),
            Ok(Answer::Bytes(_)) => panic!("bytes"),
            Err(e) => Err(e.key),
        };
        assert_eq!(got, want.map_err(|e| e.key), "{q}");
    }
    // the page saves the tables of the answer it has: the bytes of a search asked as CSV
    let mut told = |q: &str| core.peptide_search(&Query::parse(q), &proteins, 1, &mut |_, _| true);
    let answer = told(asked).unwrap();
    for table in [first, second] {
        let want = told(&format!("{asked}&format=csv&table={table}")).unwrap();
        let ask = json!({"body": answer, "table": table});
        match st.rpc("lr_pepsearch_csv", &ask, &[]).unwrap() {
            Answer::Text(got) => assert_eq!(got, want, "{table}"),
            Answer::Bytes(_) => panic!("bytes"),
        }
    }
    let none = json!({"name": "other.mzML", "fid": fasta, "query": ""});
    let missing = st.rpc("lr_pepsearch", &none, &[]).err().unwrap();
    assert_eq!(missing.key, "err.engine.index");
    std::fs::remove_dir_all(&dir).ok();
}
