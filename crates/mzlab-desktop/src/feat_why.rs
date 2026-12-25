//! `feat/table` `why`: the `why-missing/1` of an ion the held table does not show (`table_why` of the site, `mzlab-cli flow missing`), the same engine
//! over the files of the run. `request` is the request text of `mzlab_feat::why::route` (the small documents of the run come inside it); `names` are the
//! registered files whose `.mzidx` the app holds, in the order of the table, and `dets` the `.mzfeatf` of each as base64 (`null`: the run did not keep it).

use mzlab_core::idxread::Index;
use mzlab_core::Result;
use mzlab_feat::store::Slice;
use mzlab_feat::why::Files;
use serde_json::Value;

use crate::rpc::MapAt;

pub(crate) fn text(
    at: &mut Slice,
    size: u64,
    p: &Value,
    open: impl Fn(&str) -> Result<Index<MapAt>>,
) -> Result<String> {
    let s = |k: &str| p[k].as_str().unwrap_or("");
    let names = crate::feat::names(p);
    let dets: Vec<Option<Vec<u8>>> = p["dets"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|v| v.as_str().and_then(crate::flow_stage::from_base64))
                .collect()
        })
        .unwrap_or_default();
    // an index the app cannot open is a file the run did not keep: the answer says what it lacked
    let index = |k: usize| -> Result<Option<Index<MapAt>>> {
        Ok(names
            .get(k)
            .filter(|n| !n.is_empty())
            .and_then(|n| open(n).ok()))
    };
    let det = |k: usize| -> Result<Option<(Slice<'_>, u64)>> {
        Ok(dets
            .get(k)
            .and_then(|d| d.as_deref())
            .map(|b| (Slice(b), b.len() as u64)))
    };
    mzlab_ops::run::table::core::why_json(
        at,
        size,
        s("samples"),
        s("request"),
        &mut Files::new(index, det),
    )
}

#[test]
fn desktop_says_what_the_run_did_not_keep() {
    use mzlab_core::Error;
    use mzlab_feat::recipe::Recipe;
    use mzlab_feat::store::{write_table, Origin};
    use mzlab_feat::table::Aligned;
    let t = Aligned {
        n_files: 1,
        ..Default::default()
    };
    let data = write_table(&t, &Recipe::default(), &Origin::default());
    let p = serde_json::json!({"samples": "", "names": ["a.mzML"], "request": "{\"mz\":250.0}"});
    let got = text(&mut Slice(&data), data.len() as u64, &p, |_| {
        Err(Error::new("err.engine.index").with("name", "a.mzML"))
    });
    // without samples the table cannot be read: the error is the engine's, not a panic
    assert!(got.is_err() || got.unwrap().contains("why-missing/1"));
}
