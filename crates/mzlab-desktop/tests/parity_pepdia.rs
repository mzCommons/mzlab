//! The peptides of DIA runs (`lr_dia`, `peptide-dia/1`) in the app: the bytes of the core function the CLI uses, on the two invented runs of
//! `tests/data/pepdia`. The `.wasm` of the site is held to the CLI by `tests/test_pepdia_wasm.py`.
use std::path::Path;

use mzlab_core::idxread::Index;
use mzlab_core::pepdia::route::{extraction, Run};
use mzlab_core::pepdia::table;
use mzlab_core::pepsearch::route::Proteins;
use mzlab_core::routes::{Query, Routes};
use mzlab_desktop::rpc::Answer;
use mzlab_desktop::State;
use serde_json::{json, Value};

const NAMES: [&str; 2] = ["run_a.mzML", "run_b.mzML"];

#[test]
fn the_app_gives_the_answer_of_the_core() {
    let dir = std::env::temp_dir().join(format!("mzlab_pepdia_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/data/pepdia");
    let st = State::new();
    st.set_index_folder(dir.join("idx")).unwrap();
    st.set_data_folder(dir.join("store"));
    let ask = |op: &str, p: Value| match st.rpc(op, &p, &[]) {
        Ok(Answer::Text(t)) => Ok(t),
        Ok(Answer::Bytes(_)) => panic!("bytes"),
        Err(e) => Err(e.key),
    };
    for name in NAMES {
        let fid = st.pick(data.join(name)).unwrap().0;
        ask("lr_put", json!({"name": name, "fid": fid})).unwrap();
        ask("lr_index", json!({"name": name})).unwrap();
    }
    for (file, q) in [
        ("library.tsv", "q=0.05"),
        ("proteins.fasta", "variable=none"),
    ] {
        let bytes = std::fs::read(data.join(file)).unwrap();
        let fid = st.pick(data.join(file)).unwrap().0;
        let known = Proteins {
            name: file,
            bytes: &bytes,
        };
        let mut runs: Vec<_> = (NAMES.iter())
            .map(|name| {
                let index = std::fs::read(dir.join("idx").join(format!("{name}.mzidx"))).unwrap();
                let size = index.len() as u64;
                Run {
                    name: (*name).into(),
                    routes: Routes::new(Index::open(index, size).unwrap()),
                }
            })
            .collect();
        let want = extraction(&mut runs, &Query::parse(q), &known, 1, &mut |_| true).unwrap();
        let got = ask("lr_dia", json!({"names": NAMES, "fid": fid, "query": q})).unwrap();
        assert_eq!(got, want, "{file}");
        for name in ["precursors", "proteins", "runs", "library"] {
            let csv = ask("lr_dia_csv", json!({"body": got, "table": name})).unwrap();
            assert_eq!(csv, table::csv(&got, name).unwrap(), "{file} {name}");
        }
    }
    let library = st.pick(data.join("library.tsv")).unwrap().0;
    let refused = |names: &[&str], q: &str| {
        let p = json!({"names": names, "fid": library, "query": q});
        ask("lr_dia", p).err().unwrap()
    };
    assert_eq!(refused(&["other.mzML"], ""), "err.engine.index");
    assert_eq!(refused(&[], ""), "err.pepdia.noDia");
    assert_eq!(refused(&NAMES, "enzyme=trypsin"), "err.request.badValue");
    std::fs::remove_dir_all(&dir).ok();
}
