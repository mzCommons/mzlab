use std::io::Read;

use super::*;

/// Streams of zlib (`tests/test_app_web_file.py` makes them and says of what), each after its length (u32, little endian).
#[test]
fn the_bytes_are_those_of_zlib() {
    let mut b = &include_bytes!("../tests/data/zlib_six.bin")[..];
    let mut n = 0;
    while let Some((len, rest)) = b.split_first_chunk::<4>() {
        let (stream, rest) = rest.split_at(u32::from_le_bytes(*len) as usize);
        let mut data = Vec::new();
        flate2::read::ZlibDecoder::new(stream)
            .read_to_end(&mut data)
            .unwrap();
        assert!(
            compress(&data) == stream,
            "stream {n}, {} bytes",
            data.len()
        );
        (b, n) = (rest, n + 1);
    }
    assert_eq!(n, 9);
}
