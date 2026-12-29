//! Label-free proteins (`lr_proteins`, `protein-quant/1`) in the app: the bytes of the core functions the CLI uses, on the two invented runs of
//! `tests/data/proteins`. The `.wasm` of the site is held to the CLI by `tests/test_proteins_wasm.py`.
use std::path::Path;

use mzlab_core::idxread::Index;
use mzlab_core::pepsearch::route::Proteins;
use mzlab_core::proteins::{table, Study};
use mzlab_core::routes::{Query, Routes};
use mzlab_desktop::rpc::Answer;
use mzlab_desktop::State;
use serde_json::{json, Value};

const NAMES: [&str; 2] = ["a.mzML", "b.mzML"];

#[test]
fn the_app_gives_the_answer_of_the_core() {
    let dir = std::env::temp_dir().join(format!("mzlab_proteins_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/data");
    let st = State::new();
    st.set_index_folder(dir.join("idx")).unwrap();
    st.set_data_folder(dir.join("store"));
    let ask = |op: &str, p: Value| match st.rpc(op, &p, &[]) {
        Ok(Answer::Text(t)) => Ok(t),
        Ok(Answer::Bytes(_)) => panic!("bytes"),
        Err(e) => Err(e.key),
    };
    for name in NAMES {
        let fid = st.pick(data.join("proteins").join(name)).unwrap().0;
        ask("lr_put", json!({"name": name, "fid": fid})).unwrap();
        ask("lr_index", json!({"name": name})).unwrap();
    }
    let file = data.join("pepsearch/proteins.fasta");
    let bytes = std::fs::read(&file).unwrap();
    let fasta = st.pick(file).unwrap().0;
    let proteins = Proteins {
        name: "proteins.fasta",
        bytes: &bytes,
    };
    for q in [
        "q=0.05&protq=0.1",
        "q=0.05&protq=0.1&normalize=none&common=2",
    ] {
        let mut study = Study::new(&Query::parse(q), &proteins).unwrap();
        for name in NAMES {
            let index = std::fs::read(dir.join("idx").join(format!("{name}.mzidx"))).unwrap();
            let size = index.len() as u64;
            let mut run = Routes::new(Index::open(index, size).unwrap());
            study.add(name, &mut run, 1, &mut |_, _| true).unwrap();
        }
        let want = study.finish().unwrap();
        let got = ask(
            "lr_proteins",
            json!({"names": NAMES, "fid": fasta, "query": q}),
        )
        .unwrap();
        assert_eq!(got, want.json(), "{q}");
        for (format, text) in [("mzid", want.mzid()), ("mztab", want.mztab())] {
            let file = ask("lr_proteins_file", json!({ "format": format })).unwrap();
            assert_eq!(file, text, "{q} {format}");
        }
        for name in ["proteins", "ions"] {
            let csv = ask("lr_proteins_csv", json!({"body": got, "table": name})).unwrap();
            assert_eq!(csv, table::csv(&got, name).unwrap(), "{q} {name}");
        }
    }
    let refused = |names: &[&str], q: &str| {
        let p = json!({"names": names, "fid": fasta, "query": q});
        ask("lr_proteins", p).err().unwrap()
    };
    assert_eq!(refused(&["other.mzML"], ""), "err.engine.index");
    assert_eq!(refused(&NAMES, "q=7"), "err.request.badValue");
    let odd = ask("lr_proteins_file", json!({"format": "odd"}));
    assert_eq!(odd.err().unwrap(), "err.request.badValue");
    std::fs::remove_dir_all(&dir).ok();
}
