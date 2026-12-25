//! The writer (`write`) read back by the reader of this crate: nested lists, nulls, empty lists, several pages and row groups, minimum and maximum. With `MZLAB_PARQUET_OUT=<folder>`
//! the files stay there, for a check with another program such as pyarrow.
#![cfg(feature = "write")]
use mzlab_parquet::write::{Coding, Kind, Node, TableWriter, Val};
use mzlab_parquet::{Column, Limits, ParquetFile, Phys};

fn keep(name: &str, b: &[u8]) {
    if let Ok(d) = std::env::var("MZLAB_PARQUET_OUT") {
        std::fs::write(format!("{d}/{name}.parquet"), b).unwrap();
    }
}

fn open(b: Vec<u8>) -> ParquetFile<Vec<u8>> {
    ParquetFile::open(b, Limits::default()).unwrap_or_else(|e| panic!("{e}"))
}

fn floats(c: &Column) -> Vec<Option<f64>> {
    let v = c.dense_f64().unwrap();
    v.into_iter().map(|v| (!v.is_nan()).then_some(v)).collect()
}

fn text(s: &str) -> Val {
    Val::Text(s.into())
}

fn nested() -> Vec<Node> {
    let param = Node::group(
        "",
        vec![
            Node::group(
                "value",
                vec![
                    Node::leaf("integer", Kind::I64),
                    Node::leaf("string", Kind::Text),
                ],
            ),
            Node::leaf("name", Kind::Text),
        ],
    );
    vec![
        Node::coded("index", Kind::U64, Coding::Delta).required(),
        Node::leaf("id", Kind::Text),
        Node::leaf("flag", Kind::Bool),
        Node::leaf("polarity", Kind::I8),
        Node::list("parameters", param),
        Node::list("data", Node::leaf("", Kind::U8).required()),
        Node::group("window", vec![Node::leaf("target", Kind::F64)]),
    ]
}

fn nested_row(k: i64) -> Vec<Val> {
    let p = |i: i64| {
        let v = if i % 2 == 0 {
            vec![Val::Int(i), Val::Null]
        } else {
            vec![Val::Null, text(&format!("v{i}"))]
        };
        Val::Group(vec![Val::Group(v), text(&format!("name {i}"))])
    };
    vec![
        Val::Int(k),
        if k % 5 == 0 {
            Val::Null
        } else {
            text(&format!("scan={k}"))
        },
        if k % 3 == 0 {
            Val::Null
        } else {
            Val::Bool(k % 2 == 0)
        },
        Val::Int(if k % 2 == 0 { 1 } else { -1 }),
        if k % 7 == 0 {
            Val::Null
        } else {
            Val::List((0..k % 4).map(p).collect())
        },
        Val::Bytes((0..k % 6).map(|b| b as u8 + 250).collect()),
        if k % 4 == 0 {
            Val::Null
        } else {
            Val::Group(vec![Val::Float(k as f64 / 8.0)])
        },
    ]
}

#[test]
fn nested_rows_come_back() {
    let mut w = TableWriter::new(nested());
    let mut b = Vec::new();
    for k in 0..3000 {
        w.row(&mut b, &nested_row(k)).unwrap();
    }
    w.finish(&mut b, &[("key", "value")]).unwrap();
    keep("nested", &b);
    let mut f = open(b);
    assert_eq!((f.meta.num_rows, f.kv("key")), (3000, Some("value")));
    let read = |f: &mut ParquetFile<Vec<u8>>, p: &str| {
        let l = f.leaf(p).unwrap_or_else(|| panic!("no {p}"));
        f.read_all(l).unwrap_or_else(|e| panic!("{p}: {e}"))
    };
    let index = read(&mut f, "index").ints().unwrap();
    assert_eq!(index, (0..3000).map(Some).collect::<Vec<_>>());
    let target = floats(&read(&mut f, "window.target"));
    assert_eq!(
        (target[0], target[1], target[2999]),
        (None, Some(0.125), Some(374.875))
    );
    let names = read(&mut f, "parameters.list.item.name");
    let (mut lists, mut items) = (0, 0);
    for (d, r) in names.def.iter().zip(&names.rep) {
        lists += usize::from(*r == 0);
        items += usize::from(*d == names.max_def);
    }
    let want: i64 = (0..3000).filter(|k| k % 7 != 0).map(|k| k % 4).sum();
    assert_eq!((lists, items as i64), (3000, want));
    assert_eq!(
        f.meta.leaves[f.leaf("data.list.item").unwrap()].converted,
        Some(11)
    );
}

#[test]
fn points_fill_pages_and_row_groups() {
    let schema = vec![Node::group(
        "point",
        vec![
            Node::coded("spectrum_index", Kind::U64, Coding::Delta).required(),
            Node::coded("mz", Kind::F64, Coding::Split),
            Node::coded("intensity", Kind::F32, Coding::Split),
        ],
    )
    .required()];
    let mut w = TableWriter::new(schema);
    let mut b = Vec::new();
    let n = 1000usize;
    for k in 0..2500u64 {
        let mz: Vec<u8> = (0..n)
            .flat_map(|i| (100.0 + i as f64 * 0.37 + k as f64 * 1e-6).to_le_bytes())
            .collect();
        let y: Vec<u8> = (0..n)
            .flat_map(|i| ((i % 17) as f32).to_le_bytes())
            .collect();
        let y = (k % 10 != 3).then_some(&y[..]);
        w.points(&mut b, k, n, &[Some(&mz), y]).unwrap();
    }
    w.finish(&mut b, &[]).unwrap();
    keep("points", &b);
    let mut f = open(b);
    assert_eq!(f.meta.num_rows, 2_500_000);
    assert_eq!(f.meta.row_groups.len(), 3);
    assert_eq!(f.meta.leaves[1].phys, Phys::Double);
    let mz = floats(&f.read_all(1).unwrap());
    assert_eq!(mz[2_499_999], Some(100.0 + 999.0 * 0.37 + 2499.0 * 1e-6));
    let y = floats(&f.read_all(2).unwrap());
    assert_eq!(
        (y[3000], y[4001], y.iter().filter(|v| v.is_none()).count()),
        (None, Some(1.0), 250_000)
    );
    let s = &f.meta.row_groups[0].columns[0].stats;
    assert_eq!(s.min.as_deref(), Some(&0u64.to_le_bytes()[..]));
}

#[test]
fn a_table_without_rows_is_a_file() {
    let mut b = Vec::new();
    TableWriter::new(nested()).finish(&mut b, &[]).unwrap();
    keep("empty", &b);
    let f = open(b);
    assert_eq!((f.meta.num_rows, f.meta.leaves.len()), (0, 9));
}
