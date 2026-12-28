//! The app's `feat/table` `export`: the file written in pieces and read back by ranges has the bytes of `table_file` (the text the site's `.wasm` `export_table`
//! sink writes, `tests/test_feat_table_wasm.py`, and the flow exports of the CLI, `flow_export_tests.rs`), with its size and SHA-256; a dropped part is gone.

use mzlab_feat::recipe::Recipe;
use mzlab_feat::samples::{self, propose};
use mzlab_feat::store::{write_table, Origin, Slice};
use mzlab_feat::table::{Aligned, CELL_ABSENT, CELL_DETECTED};
use mzlab_ops::run::table::core::table_file;
use serde_json::{json, Value};

use crate::engine::State;
use crate::feat::sha_hex;
use crate::rpc::Answer;

/// A table whose files pass many 64 KiB pieces.
fn big(rows: usize, files: usize) -> Vec<u8> {
    let mut t = Aligned::with_capacity(files, rows);
    for r in 0..rows {
        t.mz.push(100.0 + r as f64 * 0.0123);
        t.rt.push(1.0 + (r % 900) as f64 * 0.011);
        for k in 0..files {
            let a = if (r + k) % 5 == 0 {
                0.0
            } else {
                1e5 + (r * 7 + k) as f64 * 13.7
            };
            t.area.push(a);
            t.height.push((a / 10.0) as f32);
            t.apex_rt.push(1.0);
            t.width.push(0.1);
            t.state
                .push(if a > 0.0 { CELL_DETECTED } else { CELL_ABSENT });
        }
    }
    write_table(&t, &Recipe::default(), &Origin::default())
}

fn samples_text(files: usize) -> String {
    let n: Vec<(String, String)> = (0..files)
        .map(|i| (format!("s{i}.mzML"), "00".repeat(32)))
        .collect();
    samples::to_json(&propose(&n))
}

fn answer(st: &State, p: Value) -> Answer {
    st.op_feat("feat/table", &p).unwrap()
}

fn as_text(a: Answer) -> String {
    match a {
        Answer::Text(t) => t,
        Answer::Bytes(_) => panic!("a text"),
    }
}

/// The page's way: `export`, then ranges of `len` bytes until the size, then `export_drop`.
fn exported(st: &State, samples: &str, sha: &str, kind: &str, len: u64) -> (Value, Vec<u8>) {
    let head: Value = serde_json::from_str(&as_text(answer(
        st,
        json!({"kind": "export", "samples": samples, "spec": "", "sha256": sha, "polarity": 1, "export_kind": kind}),
    )))
    .unwrap();
    let (part, size) = (
        head["part"].as_u64().unwrap(),
        head["bytes"].as_u64().unwrap(),
    );
    let mut got = Vec::new();
    while (got.len() as u64) < size {
        match answer(
            st,
            json!({"kind": "export_bytes", "part": part, "off": got.len(), "len": len}),
        ) {
            Answer::Bytes(b) => got.extend(b),
            Answer::Text(_) => panic!("bytes"),
        }
    }
    answer(st, json!({"kind": "export_drop", "part": part}));
    (head, got)
}

#[test]
fn the_app_writes_the_bytes_of_the_site_in_pieces_and_drops_them() {
    let (table, files) = (big(4000, 3), 3);
    let (samples, sha) = (samples_text(files), sha_hex(&table));
    let st = State::new();
    st.feat_lock().table = Some(table.clone());
    for kind in [
        "full",
        "full_mzmine",
        "full_na_fold",
        "quant",
        "csv_semicolon",
        "xlsx_rows",
        "xlsx_rows_qc",
        "full_fold_qc",
        "mztab",
        "mztab_state",
    ] {
        let want = table_file(
            &mut Slice(&table),
            table.len() as u64,
            &samples,
            "",
            &sha,
            1,
            kind,
        )
        .unwrap();
        let (head, got) = exported(&st, &samples, &sha, kind, 100_000);
        assert_eq!(got, want.as_bytes(), "{kind}");
        assert_eq!(head["bytes"].as_u64(), Some(got.len() as u64), "{kind}");
        assert_eq!(
            head["sha256"].as_str(),
            Some(sha_hex(&got).as_str()),
            "{kind}"
        );
        // the dropped part is gone: a later read is the state error
        let e = st
            .op_feat(
                "feat/table",
                &json!({"kind": "export_bytes", "part": head["part"], "off": 0, "len": 10}),
            )
            .err()
            .unwrap();
        assert_eq!(e.key, "error.featState", "{kind}");
    }
    assert!(
        table_file(
            &mut Slice(&table),
            table.len() as u64,
            &samples,
            "",
            &sha,
            1,
            "full"
        )
        .unwrap()
        .len()
            > 3 * 64 * 1024
    );
}

#[test]
fn an_unknown_kind_and_another_table_leave_no_part() {
    let table = big(20, 2);
    let (samples, sha) = (samples_text(2), sha_hex(&table));
    let st = State::new();
    st.feat_lock().table = Some(table);
    let ask = |sha: &str, kind: &str| {
        st.op_feat(
            "feat/table",
            &json!({"kind": "export", "samples": samples, "spec": "", "sha256": sha, "polarity": 1, "export_kind": kind}),
        )
        .err()
        .unwrap()
        .key
    };
    assert_eq!(ask(&sha, "nope"), "error.badView");
    assert_eq!(ask(&"0".repeat(64), "full"), "error.featState");
    assert!(st.feat_lock().parts.is_empty());
    // only the last few parts are kept when the page never drops them
    for _ in 0..7 {
        answer(
            &st,
            json!({"kind": "export", "samples": samples, "spec": "", "sha256": sha, "polarity": 1, "export_kind": "full"}),
        );
    }
    assert_eq!(st.feat_lock().parts.len(), 4);
}

/// Peak memory of the app route: `MZLAB_EXPORT_PEAK=string|parts cargo test -p mzlab-desktop --release -- --ignored --nocapture export_peak`
/// (one form per process: VmHWM never comes down). `string` is the former answer, one `String` sent whole; `parts` the file in pieces read by 8 MiB ranges.
#[test]
#[ignore]
fn export_peak() {
    let hwm = || -> f64 {
        let s = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
        s.lines()
            .find(|l| l.starts_with("VmHWM"))
            .and_then(|l| l.split_whitespace().nth(1))
            .and_then(|v| v.parse::<f64>().ok())
            .unwrap_or(0.0)
            / 1024.0
    };
    let (rows, files) = (100_000, 200);
    let table = big(rows, files);
    let (samples, sha) = (samples_text(files), sha_hex(&table));
    let st = State::new();
    st.feat_lock().table = Some(table.clone());
    let form = std::env::var("MZLAB_EXPORT_PEAK").unwrap_or_else(|_| "parts".into());
    let (base, t0) = (hwm(), std::time::Instant::now());
    let n = if form == "string" {
        let t = table_file(
            &mut Slice(&table),
            table.len() as u64,
            &samples,
            "",
            &sha,
            1,
            "csv_semicolon",
        )
        .unwrap();
        // the former route: `Answer::Text`, its body the bytes of that text
        t.into_bytes().len()
    } else {
        // the page's reads, each range let go before the next one
        let head: Value = serde_json::from_str(&as_text(answer(
            &st,
            json!({"kind": "export", "samples": samples, "spec": "", "sha256": sha, "polarity": 1, "export_kind": "csv_semicolon"}),
        )))
        .unwrap();
        let (part, size) = (
            head["part"].as_u64().unwrap(),
            head["bytes"].as_u64().unwrap() as usize,
        );
        let mut at = 0usize;
        while at < size {
            if let Answer::Bytes(b) = answer(
                &st,
                json!({"kind": "export_bytes", "part": part, "off": at, "len": 8 << 20}),
            ) {
                at += b.len();
            }
        }
        answer(&st, json!({"kind": "export_drop", "part": part}));
        at
    };
    eprintln!(
        "{form} {rows}x{files}: table {} MB, text {} MB, {:.1} s, peak +{:.0} MB",
        table.len() >> 20,
        n >> 20,
        t0.elapsed().as_secs_f64(),
        hwm() - base
    );
}

#[test]
fn pending_exports_are_isolated_between_states() {
    let start = |rows| {
        let table = big(rows, 2);
        let sha = sha_hex(&table);
        let st = State::new();
        st.feat_lock().table = Some(table);
        let head: Value = serde_json::from_str(&as_text(answer(
            &st,
            json!({"kind": "export", "samples": samples_text(2), "sha256": sha, "export_kind": "full"}),
        )))
        .unwrap();
        (st, head)
    };
    let check = |st: &State, head: &Value| {
        let reply = answer(
            st,
            json!({"kind": "export_bytes", "part": head["part"], "off": 0, "len": head["bytes"]}),
        );
        let Answer::Bytes(bytes) = reply else {
            panic!("expected export bytes");
        };
        assert_eq!(sha_hex(&bytes), head["sha256"]);
    };
    let (first, a) = start(12);
    let (second, b) = start(19);
    assert_ne!(a["sha256"], b["sha256"]);
    check(&first, &a);
    check(&second, &b);
    drop(first);
    check(&second, &b);
}
