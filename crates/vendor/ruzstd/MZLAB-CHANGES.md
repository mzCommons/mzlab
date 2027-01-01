# ruzstd 0.9.1 changed for mzLab

Source: [ruzstd](https://github.com/KillingSpark/zstd-rs) 0.9.1 (Moritz Borcherding, MIT, `LICENSE`), the crate as published on crates.io.

**Why.** A match whose offset is shorter than its length was copied `offset` bytes at a time. In a run of zeros the offset is 1: one byte per step. A TSF profile block is mostly zeros.

**What changed.**
- `src/decoding/decode_buffer.rs`, `repeat_in_chunks`: each chunk takes all the bytes already repeated, so the copy doubles. The decoded bytes are the same.
- Left out: the tests, benches and examples of the crate, and its readme in the documentation.

The root `Cargo.toml` puts this copy in place of the registry one (`[patch.crates-io]`). Test: `cargo test -p mzlab-parquet --test zstd_runs`.

**A new ruzstd version**: if it has the same fix, drop this folder and the patch. Else copy `src/` again and repeat the change.
