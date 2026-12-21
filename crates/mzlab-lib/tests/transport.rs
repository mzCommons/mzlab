use mzlab_lib::error::{Error, Result};
use mzlab_lib::io::Sink;
use mzlab_lib::sha256::{hex, sha256};
use mzlab_lib::transport::restore;
use ruzstd::encoding::{compress_to_vec, CompressionLevel};

fn op(code: u8, payload: &[u8]) -> Vec<u8> {
    let mut recipe = vec![code];
    recipe.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    recipe.extend_from_slice(payload);
    recipe
}

fn hash(data: &[u8]) -> String {
    hex(&sha256(&[data]))
}

fn package(original: &[u8], frames: &[(&[u8], &[u8])]) -> Vec<u8> {
    let mut p = b"MZLT\x01\0\0\0".to_vec();
    p.extend_from_slice(&(original.len() as u32).to_le_bytes());
    p.extend_from_slice(&sha256(&[original]));
    for (recipe, raw) in frames {
        let compressed = compress_to_vec(*recipe, CompressionLevel::Fastest);
        for size in [compressed.len(), recipe.len(), raw.len()] {
            p.extend_from_slice(&(size as u32).to_le_bytes());
        }
        p.extend_from_slice(&sha256(&[raw]));
        p.extend_from_slice(&compressed);
    }
    p
}

#[test]
fn restores_tables_and_blocks_across_frames() {
    let raw = vec![42; 65536];
    let compressed = compress_to_vec(raw.as_slice(), CompressionLevel::Fastest);
    let table: Vec<u8> = (0..108).collect();
    let planes: Vec<u8> = (0..36)
        .flat_map(|i| table.iter().skip(i).step_by(36).copied())
        .collect();
    let head = [b"abc".as_slice(), table.as_slice()].concat();
    let first = [op(0, b"abc"), op(36, &planes)].concat();
    let expected = [head.as_slice(), compressed.as_slice()].concat();
    let p = package(&expected, &[(&first, &head), (&op(1, &raw), &compressed)]);
    let mut dest = Vec::new();
    restore(&p, &mut dest, expected.len() as u64, &hash(&expected)).unwrap();
    assert_eq!(dest, expected);
}

#[test]
fn rejects_broken_frames_and_wrong_target() {
    let data = b"synthetic";
    let recipe = op(0, data);
    let p = package(data, &[(&recipe, data)]);
    let fails = |b: &[u8]| restore(&b, &mut Vec::new(), data.len() as u64, &hash(data)).is_err();
    for end in 0..p.len() {
        assert!(fails(&p[..end]));
    }
    for i in [0, 4, 8, 12, 44, 48, 52, 56, 88] {
        let mut corrupt = p.clone();
        corrupt[i] ^= 128;
        assert!(fails(&corrupt));
    }
    assert!(restore(&p, &mut Vec::new(), data.len() as u64, &hash(b"other")).is_err());
    let mut extra = p.clone();
    extra.push(0);
    assert!(fails(&extra));
    for ops in [
        op(36, data),
        op(3, data),
        op(0, &[]),
        op(0, b"too many output bytes"),
        vec![0, 255, 255, 255, 255],
    ] {
        assert!(fails(&package(data, &[(&ops, data)])));
    }
}

#[test]
fn interrupted_output_stops_at_the_first_error() {
    struct Stop(u64);
    impl Sink for Stop {
        fn write_at(&mut self, offset: u64, _: &[u8]) -> Result<()> {
            assert_eq!(offset, 0);
            self.0 += 1;
            Err(Error::new("lib.err.io"))
        }
    }
    let recipe = op(0, b"x");
    let data = package(b"xx", &[(&recipe, b"x"), (&recipe, b"x")]);
    let mut stop = Stop(0);
    assert!(restore(&data, &mut stop, 2, &hash(b"xx")).is_err());
    assert_eq!(stop.0, 1);
}
