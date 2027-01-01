//! The interpretation of the rows (`interp/1`) over the synthetic identity series (invented molecules, `tools/feat_synthetic.py`): the block is written
//! into the `.mzfeat`, read back by row, the table still reads, and the MS2 scans of a product are linked with their purity. Skipped without python3 and
//! numpy (`MZLAB_GOLDEN_STRICT=1` fails instead).

use std::path::{Path, PathBuf};
use std::process::Command;

use mzlab_core::error::Result;
use mzlab_core::idxread::Index;
use mzlab_core::json::{parse, Value};
use mzlab_feat::export_inclusion_tp::inclusion_csv_of;
use mzlab_feat::famalign::align_families;
use mzlab_feat::family::{analyse_families, FamParams};
use mzlab_feat::finder_base::series;
use mzlab_feat::interp::refilter::{refilter, FilterParams};
use mzlab_feat::interp::{run::run_to, store};
use mzlab_feat::interp_read::changes;
use mzlab_feat::pipeline::{analyse, Steps};
use mzlab_feat::recipe::Recipe;
use mzlab_feat::samples::Sample;
use mzlab_feat::store::{read_table, write_table, Origin, Slice};
use mzlab_feat::table::{Aligned, ROLE_ADDUCT, ROLE_ISOTOPE};

use mzlab_feat::tp::{table_json_with, NetworkLink, TpBlock, NO_PARENT, ST_PARENT, ST_TP, VIA_MS2};
use mzlab_feat::trace::Params;

const PARENT: &str = r#"{"neutral":"C22H31N3O4S"}"#;
// the product +3C of the parent of the synthetic series, as the registry of hypotheses would hold it
const REGISTRY: &str = r#"{"format":"hypotheses/3","hypotheses":[{"id":1,"label":"x","formula":"C25H31N3O4S","mz":470.210804,"level":3,"sources":["rule"]}]}"#;

/// The series in a folder of the test `name`: the tests run side by side, each removes its own.
fn series(name: &str) -> Option<PathBuf> {
    let out = std::env::temp_dir().join(format!("mzlab_feat_{name}_{}", std::process::id()));
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let ok = Command::new("python3")
        .arg(root.join("tools/feat_synthetic.py"))
        .arg(&out)
        .args(["--only", "identita"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    if !ok {
        assert!(
            std::env::var("MZLAB_GOLDEN_STRICT").is_err(),
            "python3 or numpy missing"
        );
        eprintln!("skipped: python3/numpy not available");
    }
    ok.then_some(out)
}

/// The table of the one-file series with the block `tp/2` made by hand: every row a product but the parent; the parent and the product of the series.
fn table_of(open: &dyn Fn(usize) -> Result<Index<std::fs::File>>) -> (Aligned, usize, usize) {
    let mut ix = open(0).unwrap();
    let (mut f, links) = analyse(&mut ix, &Params::default(), &Steps::default()).unwrap();
    analyse_families(
        &mut ix,
        &mut f,
        &links,
        &Params::default(),
        &FamParams::default(),
    )
    .unwrap();
    let mut t = align_families(&[&f], &Recipe::default().align).unwrap();
    let parent = (0..t.len())
        .min_by(|&a, &b| {
            (t.mz[a] - 434.2108)
                .abs()
                .total_cmp(&(t.mz[b] - 434.2108).abs())
        })
        .unwrap();
    let product = (0..t.len())
        .find(|&r| (t.mz[r] - 470.2108).abs() < 0.005)
        .expect("the product is in the table");
    t.tp = TpBlock {
        status: vec![ST_TP; t.len()],
        notes: vec![0; t.len()],
        via: vec![0; t.len()],
        kinship: vec![0; t.len()],
        parent_row: parent as u32,
        ..TpBlock::default()
    };
    t.tp.status[parent] = ST_PARENT;
    assert_ne!(t.tp.parent_row, NO_PARENT);
    (t, parent, product)
}

/// The registry of the filters read again from the file: the stored one under the default thresholds, and F5 hides the product when the tolerance is
/// zero (its error against the calibration of the file is not exactly nothing).
fn refiltered(sink: &[u8], meta: &Value, product: u32) {
    let hyps: Vec<_> = series::registry(REGISTRY)
        .unwrap()
        .0
        .into_values()
        .collect();
    let size = sink.len() as u64;
    let reg = refilter(&mut Slice(sink), size, &hyps, &FilterParams::default()).unwrap();
    let stored = meta.get("filtri").unwrap();
    let ids = |v: &[u32]| v.iter().map(|&i| f64::from(i)).collect::<Vec<_>>();
    for (i, stage) in stored.get("stages").unwrap().arr().iter().enumerate() {
        let want: Vec<f64> = stage
            .get("ids")
            .unwrap()
            .arr()
            .iter()
            .filter_map(|x| x.f64())
            .collect();
        assert_eq!(ids(&reg.hidden[i]), want, "stage {i}");
    }
    let tight = FilterParams {
        tol_min: 0.0,
        tol_max: 0.0,
        ..FilterParams::default()
    };
    let hidden = refilter(&mut Slice(sink), size, &hyps, &tight).unwrap();
    assert!(hidden.hidden[4].len() >= reg.hidden[4].len());
    assert!(
        hidden.hidden[4].contains(&product),
        "F5 hides the product at zero tolerance"
    );
}

#[test]
fn the_block_is_built_from_the_dda_of_the_series_and_read_by_row() {
    let Some(out) = series("interp") else { return };
    let open = |_: usize| {
        let f = std::fs::File::open(out.join("identita.mzidx")).unwrap();
        let size = f.metadata().unwrap().len();
        Index::open(f, size)
    };
    let (t, parent, product) = table_of(&open);
    let bytes = write_table(&t, &Recipe::default(), &Origin::default());

    let mut sink = Vec::new();
    run_to(
        &mut Slice(&bytes),
        bytes.len() as u64,
        PARENT,
        REGISTRY,
        1,
        &mut |k| open(k),
        &mut Vec::<Index<std::fs::File>>::new(),
        Default::default(),
        &mut sink,
    )
    .unwrap();
    let (back, _) = read_table(&sink).unwrap();
    assert_eq!(back.to_bytes(), t.to_bytes(), "the table reads as before");
    let (meta, ids) = store::read_meta(&mut Slice(&sink), sink.len() as u64)
        .unwrap()
        .expect("the block is there");
    assert_eq!(meta.get("version").and_then(|v| v.f64()), Some(1.0));
    // five decoys for the one rule of the registry, none of them matched by a row that passes the filters
    let decoys = meta
        .get("filtri")
        .and_then(|f| f.get("decoys"))
        .expect("decoys");
    assert_eq!(decoys.get("rules").and_then(|v| v.f64()), Some(5.0));
    assert_eq!(decoys.get("survived").and_then(|v| v.f64()), Some(0.0));
    assert!(
        !ids.contains(&t.id(parent)),
        "the parent is not interpreted"
    );
    let text = store::read_row(&mut Slice(&sink), sink.len() as u64, t.id(product))
        .unwrap()
        .expect("the product is interpreted");
    let row = parse(text.as_bytes()).unwrap();
    assert_eq!(row.get("schema").and_then(|v| v.str()), Some("interp/1"));
    assert_eq!(
        row.get("change")
            .and_then(|c| c.get("delta"))
            .and_then(|v| v.str()),
        Some("+3C")
    );
    let scans = row
        .get("ms2")
        .and_then(|m| m.get("scans"))
        .map(|a| a.arr())
        .unwrap_or_default();
    assert!(
        !scans.is_empty()
            && scans.iter().all(|s| s
                .get("purity")
                .and_then(|p| p.f64())
                .is_some_and(|p| p > 0.9))
    );
    refiltered(&sink, &meta, t.id(product));
    // a second pass replaces the block instead of adding a second one
    let mut again = Vec::new();
    run_to(
        &mut Slice(&sink),
        sink.len() as u64,
        PARENT,
        REGISTRY,
        1,
        &mut |k| open(k),
        &mut Vec::<Index<std::fs::File>>::new(),
        Default::default(),
        &mut again,
    )
    .unwrap();
    assert_eq!(again, sink);
    let _ = std::fs::remove_dir_all(&out);
}

/// The block of the product with a parent given as `parent`, the pass run on the one-file synthetic series.
fn product_block(name: &str, parent_json: &str) -> Option<Value> {
    let out = series(name)?;
    let open = |_: usize| {
        let f = std::fs::File::open(out.join("identita.mzidx")).unwrap();
        let size = f.metadata().unwrap().len();
        Index::open(f, size)
    };
    let (t, _, product) = table_of(&open);
    let bytes = write_table(&t, &Recipe::default(), &Origin::default());
    let mut sink = Vec::new();
    run_to(
        &mut Slice(&bytes),
        bytes.len() as u64,
        parent_json,
        REGISTRY,
        1,
        &mut |k| open(k),
        &mut Vec::<Index<std::fs::File>>::new(),
        Default::default(),
        &mut sink,
    )
    .unwrap();
    let text = store::read_row(&mut Slice(&sink), sink.len() as u64, t.id(product))
        .unwrap()
        .expect("the product is interpreted");
    let _ = std::fs::remove_dir_all(&out);
    Some(parse(text.as_bytes()).unwrap())
}

#[test]
fn the_row_stores_the_logp_of_the_parent_structure_and_none_without_one() {
    // invented structure: only the Crippen logP of the SMILES is read here, the site of the change is another test
    let smiles = "CCOC(=O)c1ccccc1";
    let logp = mzlab_feat::chem::logp_pred::of(smiles).unwrap();
    let Some(with) = product_block(
        "interp_logp",
        &format!(r#"{{"neutral":"C22H31N3O4S","smiles":"{smiles}"}}"#),
    ) else {
        return;
    };
    let p = with.get("parent").expect("the parent block");
    assert_eq!(p.get("logp_pred").and_then(Value::f64), Some(logp));
    // a parent given by its formula only has no structure, so its rows keep the bytes they had
    let Some(without) = product_block("interp_nologp", PARENT) else {
        return;
    };
    assert!(without
        .get("parent")
        .expect("the parent block")
        .get("logp_pred")
        .is_none());
}

/// An ion of the row at an invented m/z, after the others.
fn add_member(t: &mut Aligned, row: usize, mz: f64, role: u8) {
    let at = t.member_start[row + 1] as usize;
    t.member_mz.insert(at, mz);
    t.member_rt.insert(at, t.rt[row] as f32);
    t.member_role.insert(at, role);
    for s in &mut t.member_start[row + 1..] {
        *s += 1;
    }
}

#[test]
fn a_product_known_by_another_ion_of_its_row_says_which() {
    let Some(out) = series("interp_ion") else {
        return;
    };
    let open = |_: usize| {
        let f = std::fs::File::open(out.join("identita.mzidx")).unwrap();
        let size = f.metadata().unwrap().len();
        Index::open(f, size)
    };
    // the only hypothesis fits no reference ion of the table
    let registry = r#"{"format":"hypotheses/3","hypotheses":[{"id":1,"label":"x","formula":"C22H31N3O7S","mz":482.19555,"level":3,"sources":["rule"]}]}"#;
    let read = |role: u8| {
        let (mut t, _, product) = table_of(&open);
        add_member(&mut t, product, 482.1956, role);
        let bytes = write_table(&t, &Recipe::default(), &Origin::default());
        let mut sink = Vec::new();
        let mut none = Vec::<Index<std::fs::File>>::new();
        let size = bytes.len() as u64;
        run_to(
            &mut Slice(&bytes),
            size,
            PARENT,
            registry,
            1,
            &mut |k| open(k),
            &mut none,
            Default::default(),
            &mut sink,
        )
        .unwrap();
        let text = store::read_row(&mut Slice(&sink), sink.len() as u64, t.id(product)).unwrap();
        (parse(text.unwrap().as_bytes()).unwrap(), sink)
    };
    let (row, sink) = read(ROLE_ADDUCT);
    let change = row.get("change").unwrap();
    let text = |k: &str| change.get(k).and_then(Value::str);
    assert_eq!(text("neutral_formula"), Some("C22H31N3O7S"));
    let on = change.get("on").unwrap();
    assert_eq!(on.get("mz").and_then(Value::f64), Some(482.1956));
    assert_eq!(on.get("role").and_then(Value::str), Some("adduct"));
    // what is measured on the reference ion is not read against the formula of another one
    for k in ["ms1", "site", "drawing", "hidden"] {
        assert!(row.get(k).unwrap().is_null(), "{k}");
    }
    // the reference ion is lighter than the neutral product: the polarity comes from the ion the formula was found on
    let list = inclusion_csv_of(&sink, None, 0.5, None).unwrap();
    assert!(list.contains("482.19"), "{list}");
    assert!(
        read(ROLE_ISOTOPE).0.get("change").unwrap().is_null(),
        "an isotope peak gives no formula"
    );
    let _ = std::fs::remove_dir_all(&out);
}

/// The table of the series with five products no hypothesis fits: one the network ties to `product`, one to the parent, one to the second, one linked by
/// its MS2 and one by nothing.
fn linked(
    open: &dyn Fn(usize) -> Result<Index<std::fs::File>>,
) -> (Aligned, usize, usize, [usize; 5]) {
    let (mut t, parent, product) = table_of(open);
    let mut free = (0..t.len()).filter(|&r| r != parent && r != product);
    let (oxide, lost, next, ms2, bare) = (
        free.next().unwrap(),
        free.next().unwrap(),
        free.next().unwrap(),
        free.next().unwrap(),
        free.next().unwrap(),
    );
    // far from the hypothesis and from each other: only the links tie them
    for (r, mz) in [
        (oxide, t.mz[product] + 15.994915),
        (lost, 700.1),
        (next, 710.2),
        (ms2, 720.3),
        (bare, 730.4),
    ] {
        t.mz[r] = mz;
        let k = t.members(r).next().unwrap();
        t.member_mz[k] = mz;
    }
    t.tp.via[ms2] = VIA_MS2;
    let link = |row: usize, from: usize, rule: &str, delta: &str| NetworkLink {
        row: row as u32,
        from: from as u32,
        rule: rule.into(),
        delta: delta.into(),
    };
    t.tp.network = vec![
        link(oxide, product, "hydroxylation", "+O"),
        // the parent holds no chlorine: no formula, and none for the row after it
        link(lost, parent, "dechlorination", "-Cl+H"),
        link(next, lost, "hydroxylation", "+O"),
    ];
    (t, parent, product, [oxide, lost, next, ms2, bare])
}

/// The table of the products (`tptab/1`) of `rows` with what the block of `sink` says of those with an id in `ids`.
fn products(t: &Aligned, sink: &[u8], rows: &[usize], ids: &[u32]) -> Value {
    let list = changes(&mut Slice(sink), sink.len() as u64, ids).unwrap();
    let samples = vec![
        Sample {
            file: "a.mzML".into(),
            sha256: String::new(),
            kind: "sample".into(),
            time_min: Some(5.0),
            replicate: 1,
            group: String::new(),
            conc: None,
            unit: None,
            order: 1,
            istd: false,
            note: String::new(),
            condition: String::new(),
            reinjection: false,
            sample_id: String::new(),
            series: String::new(),
            blank_kind: None,
        };
        t.n_files
    ];
    parse(
        table_json_with(t, &samples, Some(rows), None, &list)
            .unwrap()
            .as_bytes(),
    )
    .unwrap()
}

#[test]
fn a_product_of_the_network_says_the_row_and_the_rule_it_comes_from() {
    let Some(out) = series("interp_network") else {
        return;
    };
    let open = |_: usize| {
        let f = std::fs::File::open(out.join("identita.mzidx")).unwrap();
        let size = f.metadata().unwrap().len();
        Index::open(f, size)
    };
    let (t, parent, product, [oxide, lost, next, ms2, bare]) = linked(&open);
    let bytes = write_table(&t, &Recipe::default(), &Origin::default());
    let (back, _) = read_table(&bytes).unwrap();
    assert_eq!(back.tp.network, t.tp.network, "the links survive the file");
    let mut sink = Vec::new();
    let mut none = Vec::<Index<std::fs::File>>::new();
    run_to(
        &mut Slice(&bytes),
        bytes.len() as u64,
        PARENT,
        REGISTRY,
        1,
        &mut |k| open(k),
        &mut none,
        Default::default(),
        &mut sink,
    )
    .unwrap();
    let row = |r: usize| {
        let text = store::read_row(&mut Slice(&sink), sink.len() as u64, t.id(r)).unwrap();
        parse(text.unwrap().as_bytes()).unwrap()
    };
    let text = |v: &Value, k: &str| v.get(k).and_then(Value::str).map(str::to_string);
    let of = |r: usize| Some(f64::from(t.id(r)));
    let c = row(oxide).get("change").unwrap().clone();
    assert_eq!(text(&c, "neutral_formula").as_deref(), Some("C25H31N3O5S"));
    assert_eq!(
        (text(&c, "source").as_deref(), text(&c, "rule").as_deref()),
        (Some("network"), Some("hydroxylation"))
    );
    assert_eq!(c.get("from").and_then(Value::f64), of(product));
    assert!(c.get("ppm").and_then(Value::f64).unwrap().abs() < 5.0);
    for (r, by, from) in [
        (lost, "network", of(parent)),
        (next, "network", of(lost)),
        (ms2, "ms2", None),
        (bare, "hypothesis", None),
    ] {
        let v = row(r);
        assert!(v.get("change").unwrap().is_null());
        let why = v.get("why").unwrap();
        assert_eq!(
            (
                text(why, "by").as_deref(),
                why.get("from").and_then(Value::f64)
            ),
            (Some(by), from)
        );
    }
    // the table of the products says the same
    let ids = [t.id(oxide), t.id(ms2)];
    let table = products(&t, &sink, &[oxide, ms2, bare], &ids);
    let rows = table.get("rows").unwrap().arr();
    let in_table = rows[0].get("change").unwrap();
    for k in ["delta", "neutral_formula", "ppm", "from", "rule"] {
        assert_eq!(in_table.get(k), c.get(k), "{k}");
    }
    assert!(in_table.get("alternatives").is_none());
    assert_eq!(rows[1].get("why"), row(ms2).get("why"));
    assert!(rows[2].get("change").is_none(), "a row not in the list");
    assert!(
        row(product).get("why").is_none(),
        "a row with a formula has no reason to give"
    );
    let _ = std::fs::remove_dir_all(&out);
}
