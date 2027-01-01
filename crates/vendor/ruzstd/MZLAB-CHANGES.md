# ruzstd 0.9.1, changed for mzLab

A copy of ruzstd 0.9.1 (Moritz Borcherding, MIT, https://github.com/KillingSpark/zstd-rs).

- `src/decoding/decode_buffer.rs` (`repeat_in_chunks`): an overlapping match is copied in runs that double, not in chunks of `offset` bytes. A run of zeros (offset 1) was copied one byte at a time, which made the profile blocks of a Bruker TSF several times slower to decode (#10500). The decoded bytes are the same; `crates/mzlab-lettori/tests/zstd_long_runs.rs` checks them.
- Examples, benches, tests and dev-dependencies are left out.

Drop the copy when a release of ruzstd copies overlapping matches this way.
