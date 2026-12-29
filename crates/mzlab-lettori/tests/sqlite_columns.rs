//! `Sqlite::righe_cols` against `righe`: the same values for every choice of columns, over a rowid alias, a WITHOUT ROWID table and a tree with an overflow chain; and the timing of a 10^6-row scan.
#![cfg(feature = "bruker")]

mod common_sqlite;

use common_sqlite::*;
use mzlab_lettori::bruker::sqlite_min::{Sqlite, Val};

fn blob_v(b: &[u8]) -> Vec<u8> {
    // serial type 12 + 2 * len: a blob
    let mut t = varint(12 + 2 * b.len() as u64);
    let mut r = vec![];
    r.append(&mut t);
    r
}

/// A record with a blob among its values (the builder above has no blob).
fn record_blob(text: &str, blob: &[u8], n: i64) -> Vec<u8> {
    let kinds: Vec<u8> = [
        vec![0u8],
        varint(13 + 2 * text.len() as u64),
        blob_v(blob),
        vec![6u8],
    ]
    .concat();
    let mut o = vec![(kinds.len() + 1) as u8];
    o.extend(kinds);
    o.extend(text.as_bytes());
    o.extend(blob);
    o.extend(n.to_be_bytes());
    o
}

/// Table pages: an interior page (root), two leaves and an overflow page, the whole tree placed after the earlier tables.
fn tree(first_one: u32) -> Vec<u8> {
    let large = "x".repeat(6000 - 40);
    let mut rec = record_blob(&large, &[1, 2, 3], -9);
    // tot = payload size, local part by the rules of the file format (usable 4096)
    let tot = rec.len() as u64;
    let (u, x) = (4096usize, 4096usize - 35);
    let m = (u - 12) * 32 / 255 - 23;
    let k = m + (tot as usize - m) % (u - 4);
    let local = if tot as usize <= x {
        tot as usize
    } else if k <= x {
        k
    } else {
        m
    };
    assert!(tot as usize > x, "the payload must overflow");
    let remainder = rec.split_off(local);
    let mut cell = varint(tot);
    cell.extend(varint(5));
    cell.extend(&rec);
    cell.extend((first_one + 3).to_be_bytes());
    let l1 = page(
        13,
        0,
        &[
            leaf_cell(1, &record_blob("uno", &[9, 9], 10)),
            leaf_cell(2, &record_blob("due", &[], 20)),
        ],
        0,
    );
    let l2 = page(
        13,
        0,
        &[
            leaf_cell(3, &record(&[V::N, V::T("tre"), V::N, V::I(30)])),
            leaf_cell(4, &record(&[V::N])),
            cell,
        ],
        0,
    );
    let mut cel_int = (first_one + 1).to_be_bytes().to_vec();
    cel_int.extend(varint(2));
    let int = page(5, 0, &[cel_int], first_one + 2);
    let mut ov = vec![0u8; PAG];
    ov[4..4 + remainder.len()].copy_from_slice(&remainder);
    [int, l1, l2, ov].concat()
}

/// Tables `A` (rowid alias), `W` (WITHOUT ROWID) and `T` (two leaves, an overflow chain).
fn three_tables() -> Sqlite {
    let a = leaf(&[
        vec![V::N, V::T("a"), V::R(1.5), V::I(7)],
        vec![V::I(40), V::T("bé"), V::N],
        vec![V::N, V::T("corta")],
    ]);
    // WITHOUT ROWID: the record is (b, a)
    let cell_list: Vec<Vec<u8>> = [("x", 1), ("y", 2)]
        .iter()
        .map(|(b, a)| {
            let r = record(&[V::T(b), V::I(*a)]);
            let mut c = varint(r.len() as u64);
            c.extend(r);
            c
        })
        .collect();
    let w = page(10, 0, &cell_list, 0);
    open_db(
        db(&[
            (
                "A",
                "CREATE TABLE A (Id INTEGER PRIMARY KEY, Nome TEXT, X REAL, Y)",
                a,
            ),
            (
                "W",
                "CREATE TABLE W (a INTEGER, b TEXT, PRIMARY KEY (b)) WITHOUT ROWID",
                w,
            ),
            (
                "T",
                "CREATE TABLE T (Id INTEGER PRIMARY KEY, Testo TEXT, Blob BLOB, N INTEGER)",
                tree(4),
            ),
        ]),
        None,
    )
    .unwrap()
}

/// `righe_cols` gives, for every choice of columns, what `righe` gives for them.
fn compare(s: &mut Sqlite, name: &str) {
    let t = s.table(name).unwrap().clone();
    let mut all_rows: Vec<Vec<Val>> = Vec::new();
    s.rows(&t, |r| {
        all_rows.push(r.to_vec());
        Ok(true)
    })
    .unwrap();
    assert!(all_rows.len() >= 2, "{name}");
    let n = t.colonne.len();
    // every subset of the columns in table order, in reverse order, and with a missing one and a repeated one
    let mut choices: Vec<Vec<Option<usize>>> = Vec::new();
    for m in 0u32..(1 << n) {
        let v: Vec<Option<usize>> = (0..n).filter(|i| m >> i & 1 == 1).map(Some).collect();
        choices.push(v.iter().rev().copied().collect());
        choices.push(v);
    }
    choices.push(vec![Some(0), None, Some(0), Some(n - 1), Some(n + 3)]);
    for idx in choices {
        let expected: Vec<Vec<Val>> = all_rows
            .iter()
            .map(|r| {
                idx.iter()
                    .map(|i| i.and_then(|i| r.get(i).cloned()).unwrap_or(Val::Null))
                    .collect()
            })
            .collect();
        let mut had: Vec<Vec<Val>> = Vec::new();
        s.rows_cols(&t, &idx, |r| {
            had.push(r.to_vec());
            Ok(true)
        })
        .unwrap();
        assert_eq!(had, expected, "{name} {idx:?}");
    }
}

#[test]
fn rows_cols_gives_the_same_values_as_rows() {
    let mut s = three_tables();
    for name in ["A", "W", "T"] {
        compare(&mut s, name);
    }
    // the tree really was walked: interior page, both leaves and the overflow chain
    let t = s.table("T").unwrap().clone();
    let mut seen = Vec::new();
    s.rows_cols(&t, &[Some(0), Some(1), Some(3)], |r| {
        seen.push((r[0].i64().unwrap(), r[1].text().map(str::len), r[2].i64()));
        Ok(true)
    })
    .unwrap();
    assert_eq!(
        seen,
        vec![
            (1, Some(3), Some(10)),
            (2, Some(3), Some(20)),
            (3, Some(3), Some(30)),
            (4, None, None),
            (5, Some(5960), Some(-9))
        ]
    );
}

/// A WITHOUT ROWID table of two levels: the root is an interior index page whose one cell holds a key between its two leaves; the keys come in order.
#[test]
fn a_two_level_without_rowid_table_gives_its_keys_in_order() {
    let cell = |b: &str, a: i64| {
        let r = record(&[V::T(b), V::I(a)]);
        let mut c = varint(r.len() as u64);
        c.extend(r);
        c
    };
    // root page 2: left child 3, key ("m", 5), right-most child 4
    let mut root = 3u32.to_be_bytes().to_vec();
    root.extend(cell("m", 5));
    let pages = [
        page(2, 0, &[root], 4),
        page(10, 0, &[cell("a", 1), cell("b", 2)], 0),
        page(10, 0, &[cell("x", 3)], 0),
    ]
    .concat();
    let sql = "CREATE TABLE W (a INTEGER, b TEXT, PRIMARY KEY (b)) WITHOUT ROWID";
    let mut s = open_db(db(&[("W", sql, pages)]), None).unwrap();
    let t = s.table("W").unwrap().clone();
    let mut seen = Vec::new();
    s.rows(&t, |r| {
        seen.push(r.iter().find_map(|v| v.text().map(str::to_string)));
        Ok(true)
    })
    .unwrap();
    let keys: Vec<Option<String>> = ["a", "b", "m", "x"]
        .iter()
        .map(|k| Some(k.to_string()))
        .collect();
    assert_eq!(seen, keys);
}

/// Integers stored in fewer than 8 bytes keep their sign in both readers (serial types 1 and 2: one and two bytes).
#[test]
fn short_negative_integers_keep_their_sign() {
    // record header (3 bytes: its length, types 1 and 2), then -5 in one byte and -300 in two
    let rec = [3u8, 1, 2, 0xfb, 0xfe, 0xd4];
    let pages = page(13, 0, &[leaf_cell(1, &rec), leaf_cell(2, &rec)], 0);
    let sql = "CREATE TABLE N (a INTEGER, b INTEGER)";
    let mut s = open_db(db(&[("N", sql, pages)]), None).unwrap();
    let t = s.table("N").unwrap().clone();
    let mut all = Vec::new();
    s.rows_cols(&t, &[Some(0), Some(1)], |r| {
        all.push((r[0].i64(), r[1].i64()));
        Ok(true)
    })
    .unwrap();
    assert_eq!(all, vec![(Some(-5), Some(-300)); 2]);
    compare(&mut s, "N");
}

/// Timing of a full scan of a 10^6-row table: all columns (`righe`) against the two that are needed.
/// The pages of a two-level table of `n_rows` rows: the root (page 2), then the middle pages, then the leaves.
fn large(n_rows: usize) -> (Vec<u8>, Vec<Vec<u8>>, Vec<Vec<u8>>) {
    let mut leaves: Vec<Vec<u8>> = Vec::new();
    let mut maxes: Vec<u64> = Vec::new();
    let mut cells: Vec<Vec<u8>> = Vec::new();
    let mut used = 8usize;
    let name = "sample-name-of-thirty-chars-xx";
    for i in 1..=n_rows as u64 {
        let rec = record(&[
            V::N,
            V::I(i as i64 * 7),
            V::R(i as f64 * 0.5),
            V::T(name),
            V::I(3),
        ]);
        let c = leaf_cell(i, &rec);
        if used + c.len() + 2 > PAG {
            leaves.push(page(13, 0, &cells, 0));
            maxes.push(i - 1);
            cells.clear();
            used = 8;
        }
        used += c.len() + 2;
        cells.push(c);
    }
    leaves.push(page(13, 0, &cells, 0));
    maxes.push(n_rows as u64);
    let per_mid = 400usize;
    let n_mid = leaves.len().div_ceil(per_mid);
    let first_leaf = 3 + n_mid as u32;
    let mut mids = Vec::new();
    let mut root_cells = Vec::new();
    for m in 0..n_mid {
        let lo = m * per_mid;
        let hi = ((m + 1) * per_mid).min(leaves.len());
        let mut cs = Vec::new();
        for (k, max) in maxes.iter().enumerate().take(hi - 1).skip(lo) {
            let mut c = (first_leaf + k as u32).to_be_bytes().to_vec();
            c.extend(varint(*max));
            cs.push(c);
        }
        mids.push(page(5, 0, &cs, first_leaf + hi as u32 - 1));
        if m + 1 < n_mid {
            let mut c = (3 + m as u32).to_be_bytes().to_vec();
            c.extend(varint(maxes[hi - 1]));
            root_cells.push(c);
        }
    }
    let root = page(5, 0, &root_cells, 3 + n_mid as u32 - 1);
    (root, mids, leaves)
}

#[test]
#[ignore]
fn timing_of_a_million_row_scan() {
    let n_rows = 1_000_000usize;
    let (root, mids, leaves) = large(n_rows);
    let sql = "CREATE TABLE B (Id INTEGER PRIMARY KEY, A INTEGER, X REAL, Name TEXT, Z INTEGER)";
    let mut img = db(&[("B", sql, root)]);
    for p in mids.iter().chain(leaves.iter()) {
        img.extend(p);
    }
    let mut s = open_db(img.clone(), None).unwrap();
    let t = s.table("B").unwrap().clone();
    for round in 0..3 {
        let t0 = std::time::Instant::now();
        let mut sum = 0i64;
        let mut cnt = 0usize;
        s.rows(&t, |r| {
            sum += r[1].i64().unwrap();
            cnt += r[2].f64().is_some() as usize;
            Ok(true)
        })
        .unwrap();
        let old = t0.elapsed();
        let t1 = std::time::Instant::now();
        let mut sum2 = 0i64;
        let mut cnt2 = 0usize;
        s.rows_cols(&t, &[Some(1), Some(2)], |r| {
            sum2 += r[0].i64().unwrap();
            cnt2 += r[1].f64().is_some() as usize;
            Ok(true)
        })
        .unwrap();
        let new = t1.elapsed();
        assert_eq!((sum, cnt), (sum2, cnt2));
        assert_eq!(cnt, n_rows);
        eprintln!(
            "round {round}: righe {old:?}  righe_cols {new:?}  ({} pages)",
            img.len() / PAG
        );
    }
}

/// `T (Id INTEGER PRIMARY KEY, N INTEGER, C REAL)` with one row of the serial types `kinds` and the values `body`, in a database of schema format `format`.
fn last_row(kinds: [u8; 3], body: &[u8], format: u8) -> mzlab_core::error::Result<Vec<Val>> {
    let rec = [&[4u8][..], &kinds, body].concat();
    let sql = "CREATE TABLE T (Id INTEGER PRIMARY KEY, N INTEGER, C REAL)";
    let mut file = db(&[("T", sql, page(13, 0, &[leaf_cell(1, &rec)], 0))]);
    file[47] = format;
    let mut s = open_db(file, None)?;
    let t = s.table("T").unwrap().clone();
    let mut row = Vec::new();
    s.rows(&t, |v| {
        row = v.to_vec();
        Ok(true)
    })?;
    Ok(row)
}

/// A constant of 0.0 ends the calibration of many runs: SQLite keeps its 8 bytes of zero, and they are no blank end.
#[test]
fn a_real_zero_at_the_end_is_a_value() {
    let seven = [&[7u8][..], &[0; 8]].concat();
    let row = last_row([0, 1, 7], &seven, 4).unwrap();
    assert_eq!(row, [Val::Int(1), Val::Int(7), Val::Real(0.0)]);
    // whole numbers of zero bytes were never written, also with a real after them
    assert!(last_row([0, 1, 7], &[0; 9], 4).is_err());
    assert!(last_row([0, 4, 0], &[0; 4], 4).is_err());
    // the first schema formats wrote a whole zero as a byte
    let row = last_row([0, 1, 0], &[0], 1).unwrap();
    assert_eq!(row[1], Val::Int(0));
}
