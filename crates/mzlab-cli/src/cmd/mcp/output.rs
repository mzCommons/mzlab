//! Keep a bounded preview, but identify the complete stream in read_output.
use std::io::{self, Read};

use mzlab_core::budget::sha256_hex_read;
use mzlab_core::json::Value;
use mzlab_core::jsonb::{int, text, write, Obj};

use super::super::share::{filter_rows, SUMMARY_CAP, TABLES_CAP};
use super::super::Share;

pub(super) fn read(mut input: impl Read, share: Share, rows: usize) -> io::Result<String> {
    let mut body = Vec::new();
    input
        .by_ref()
        .take(TABLES_CAP as u64 + 1)
        .read_to_end(&mut body)?;
    if body.len() <= TABLES_CAP {
        return Ok(filter_rows(share, &body, rows));
    }

    // Count the bytes actually hashed, even if the file changed after stat.
    let mut stream = body.as_slice().chain(input).take(u64::MAX);
    let sha = sha256_hex_read(&mut stream)?;
    let size = u64::MAX - stream.limit();
    let mut doc = Obj::new()
        .put("digest", Value::Bool(true))
        .put("of", text("text"))
        .put("bytes", int(size as i64))
        .put("sha256", text(&sha))
        .put(
            "truncated",
            Obj::new()
                .put("why", text("file exceeds the 4 MiB sharing limit"))
                .done(),
        );
    let prefix = &body[..64 * 1024];
    match share {
        Share::None => {}
        Share::Tables => doc.set("preview", text(&String::from_utf8_lossy(prefix))),
        Share::Summary => {
            let shown = String::from_utf8_lossy(prefix);
            let mut head = Vec::new();
            // Leave room for the digest and account for JSON escaping.
            let mut remaining = SUMMARY_CAP - 512;
            for line in shown.lines().take(rows + 1) {
                let part = text(&line.chars().take(300).collect::<String>());
                let Some(left) = remaining.checked_sub(write(&part).len() + 1) else {
                    break;
                };
                remaining = left;
                head.push(part);
            }
            doc.set("head", Value::Arr(head));
        }
    }
    Ok(write(&doc.done()))
}

#[cfg(test)]
#[path = "output_tests.rs"]
mod tests;
