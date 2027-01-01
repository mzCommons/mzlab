//! Long runs in a zstd frame: the decoder (crates/vendor/ruzstd) copies an overlapping match in doubling chunks, and gives the same bytes.
//! Invented data: periods from 1 to 13 bytes, short literals between the runs, more than one window so that the ring buffer wraps.

#![cfg(feature = "zstd")]
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use std::io::Read;

use ruzstd::decoding::StreamingDecoder;
use ruzstd::encoding::{compress_to_vec, CompressionLevel};

fn runs() -> Vec<u8> {
    let (mut out, mut seed) = (Vec::new(), 7u32);
    let mut next = move || {
        seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        (seed >> 16) as usize
    };
    while out.len() < 3 << 20 {
        let period = [1, 1, 1, 2, 3, 4, 7, 13][next() % 8];
        let unit: Vec<u8> = (0..period).map(|_| next() as u8).collect();
        let length = next() % 40_000 + 1;
        out.extend(unit.iter().cycle().take(length));
        out.extend((0..next() % 20).map(|_| next() as u8));
    }
    out
}

#[test]
fn long_runs_decode_to_the_same_bytes() {
    let data = runs();
    let packed = compress_to_vec(&data[..], CompressionLevel::Fastest);
    assert!(packed.len() < data.len() / 20, "the runs are matches");
    // read in small pieces: the window drains and the ring buffer wraps
    for piece in [1 << 10, 70_001, data.len()] {
        let mut decoder = StreamingDecoder::new(&packed[..]).unwrap();
        let (mut got, mut buf) = (Vec::new(), vec![0u8; piece]);
        loop {
            let n = decoder.read(&mut buf).unwrap();
            if n == 0 {
                break;
            }
            got.extend_from_slice(&buf[..n]);
        }
        assert_eq!(got.len(), data.len(), "piece {piece}");
        assert!(got == data, "piece {piece}");
    }
}
