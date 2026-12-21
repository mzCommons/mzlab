//! The reader against Parquet files written by pyarrow (`tests/mzpeak_fixtures.py parquet`, values by formula): each codec, dictionary pages, data pages v2 and the
//! delta and byte-stream-split encodings, read back value by value. The files hold 1000 rows in row groups of 400.
use mzlab_parquet::{Column, Limits, ParquetFile, Values};

fn open(name: &str) -> ParquetFile<Vec<u8>> {
    let path = format!("{}/tests/data/{name}.parquet", env!("CARGO_MANIFEST_DIR"));
    ParquetFile::open(std::fs::read(path).unwrap(), Limits::default())
        .unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn column(f: &mut ParquetFile<Vec<u8>>, path: &str) -> Column {
    let l = f.leaf(path).unwrap_or_else(|| panic!("no column {path}"));
    f.read_all(l).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn ints() -> Vec<i64> {
    (0..1000).map(|k| (k * 37) % 1000 - 500).collect()
}

fn texts(c: &Column) -> Vec<String> {
    let Values::Bytes(b) = &c.values else {
        panic!("not text")
    };
    (0..b.len())
        .map(|i| String::from_utf8(b.get(i).to_vec()).unwrap())
        .collect()
}

#[test]
fn every_codec_gives_the_same_columns() {
    for codec in ["none", "snappy", "gzip", "zstd", "lz4"] {
        let mut f = open(&format!("plain_{codec}"));
        assert_eq!(f.meta.num_rows, 1000, "{codec}");
        assert_eq!(f.meta.row_groups.len(), 3, "{codec}");
        let i: Vec<Option<i64>> = column(&mut f, "i").ints().unwrap();
        assert_eq!(
            i,
            ints().into_iter().map(Some).collect::<Vec<_>>(),
            "{codec}"
        );
        let x = column(&mut f, "x").dense_f64().unwrap();
        assert!(
            x.iter()
                .enumerate()
                .all(|(k, v)| *v == 100.0 + 0.125 * k as f64),
            "{codec}"
        );
        let s = texts(&column(&mut f, "s"));
        assert_eq!(s[18], "row-1-1", "{codec}");
        let n = column(&mut f, "n").ints().unwrap();
        assert!(
            n.iter()
                .enumerate()
                .all(|(k, v)| *v == (k % 7 != 0).then_some(k as i64)),
            "{codec}"
        );
    }
}

#[test]
fn dictionary_and_v2_pages_read_like_plain_ones() {
    for name in ["dictionary", "page_v2"] {
        let mut f = open(name);
        let i = column(&mut f, "i").ints().unwrap();
        assert_eq!(
            i,
            ints().into_iter().map(Some).collect::<Vec<_>>(),
            "{name}"
        );
        assert_eq!(
            texts(&column(&mut f, "s"))[999],
            format!("row-{}-{}", 999 % 17, 999 / 17),
            "{name}"
        );
    }
}

#[test]
fn delta_and_byte_stream_split_encodings() {
    let mut f = open("delta_binary");
    assert_eq!(
        column(&mut f, "i").ints().unwrap(),
        ints().into_iter().map(Some).collect::<Vec<_>>()
    );
    let n = column(&mut f, "n").ints().unwrap();
    assert!(n
        .iter()
        .enumerate()
        .all(|(k, v)| *v == (k % 7 != 0).then_some(k as i64)));
    for name in ["delta_bytes", "delta_length"] {
        let mut f = open(name);
        let s = texts(&column(&mut f, "s"));
        assert!(
            s.iter()
                .enumerate()
                .all(|(k, v)| *v == format!("row-{}-{}", k % 17, k / 17)),
            "{name}"
        );
    }
    let mut f = open("stream_split");
    let x = column(&mut f, "x").dense_f64().unwrap();
    assert!(x
        .iter()
        .enumerate()
        .all(|(k, v)| *v == 100.0 + 0.125 * k as f64));
}

#[test]
fn lists_keep_their_rows() {
    let mut f = open("plain_none");
    let c = column(&mut f, "l.list.element");
    let spans = c.row_spans();
    assert_eq!(spans.len(), 1000);
    assert_eq!(spans[0].len(), 0);
    assert_eq!(spans[1].len(), 2);
    // 800 rows of two elements; each of the 200 empty lists is one entry without an element
    assert_eq!(spans.iter().map(|s| s.len()).sum::<usize>(), 1600);
    assert_eq!(c.ints().unwrap().len(), 1800);
}

#[test]
fn a_file_cut_or_changed_is_an_error_not_a_panic() {
    let whole = std::fs::read(format!(
        "{}/tests/data/plain_zstd.parquet",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap();
    let lim = Limits {
        page: 1 << 20,
        values: 1 << 20,
        footer: 1 << 20,
    };
    for len in (0..whole.len()).step_by(61) {
        if let Ok(mut f) = ParquetFile::open(whole[..len].to_vec(), lim) {
            for l in 0..f.meta.leaves.len() {
                let _ = f.read_all(l);
            }
        }
    }
    for at in (0..whole.len()).step_by(17) {
        let mut b = whole.clone();
        b[at] ^= 0x5A;
        if let Ok(mut f) = ParquetFile::open(b, lim) {
            for l in 0..f.meta.leaves.len() {
                let _ = f.read_all(l);
            }
        }
    }
}
