//! The cache of the engine has a ceiling in the app too: the maps of many files do not pile up, and a file whose cache went answers the same.
#![allow(clippy::unwrap_used)]

use super::{cap_of, MB};
use crate::rpc::Answer;
use crate::State;
use mzlab_core::routes::cache_bytes;
use serde_json::json;

const FILES: u32 = 5;
const NAME: &str = "FullScan-10min.mzML";

/// The app with the example file open in `FILES` slots.
fn app(dir: &std::path::Path) -> State {
    let ex = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../mzlab/web/esempi");
    let st = State::new();
    st.set_data_folder(dir.join("app"));
    st.set_index_folder(dir.join("idx")).unwrap();
    let (fid, _) = st.pick(ex.join(NAME)).unwrap();
    let r = |op: &str, p: serde_json::Value| st.rpc(op, &p, &[]).map(|_| ()).unwrap();
    r("lr_put", json!({"name": NAME, "fid": fid}));
    r("lr_index", json!({"name": NAME}));
    for slot in 0..FILES {
        r("idxopen", json!({"slot": slot, "name": NAME}));
    }
    st
}

fn map(st: &State, slot: u32) -> String {
    let items: Vec<_> = (0..FILES)
        .map(|k| json!({"slot": k, "label": format!("f{k}"), "time": 0, "full": true}))
        .collect();
    let p = json!({"path": "/api/map", "items": json!(items).to_string(), "query": format!("?k={slot}&level=1")});
    match st.rpc("map", &p, &[]).unwrap() {
        Answer::Text(t) => t,
        Answer::Bytes(_) => String::new(),
    }
}

fn held(st: &State) -> usize {
    cache_bytes(&st.eng.lock().unwrap().idx)
}

#[test]
fn the_maps_of_many_files_stay_under_the_ceiling_with_the_same_answers() {
    let dir = tempfile::tempdir().unwrap();
    let st = app(dir.path());
    st.eng.lock().unwrap().cache_cap = Some(usize::MAX);
    let first = map(&st, 0);
    let one = held(&st);
    assert!(first.len() > 1000 && one > 0, "{} {one}", first.len());
    for slot in 1..FILES {
        map(&st, slot);
    }
    assert!(
        held(&st) >= one * 3,
        "the files pile up: {one} then {}",
        held(&st)
    );

    let cap = one * 2;
    st.eng.lock().unwrap().cache_cap = Some(cap);
    for slot in (0..FILES).chain(0..FILES) {
        assert_eq!(map(&st, slot), map(&st, slot));
        assert!(held(&st) <= cap, "{} over {cap}", held(&st));
    }
    assert_eq!(map(&st, 0), first);
}

#[test]
fn the_ceiling_follows_the_memory_of_the_computer() {
    let mb = |auto: f64| cap_of(auto) as f64 / MB;
    assert_eq!(mb(512.0), 256.0);
    assert_eq!(mb(1600.0), 400.0);
    assert_eq!(mb(2048.0), 512.0);
    assert_eq!(mb(16384.0), 512.0);
}
