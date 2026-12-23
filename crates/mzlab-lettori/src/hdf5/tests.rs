use super::filter::*;
use super::*;

#[test]
fn the_cursor_stops_at_the_end_instead_of_panicking() {
    let mut c = Cur::new(&[1, 2, 3]);
    assert_eq!(c.uint(2).unwrap(), 0x0201);
    assert!(c.u16().is_err());
    assert_eq!(c.u8().unwrap(), 3);
    assert!(Cur::new(&[]).take(usize::MAX).is_err());
}

#[test]
fn a_file_without_a_superblock_is_refused() {
    let l = Limits::sito();
    assert!(File::open(Box::new(vec![0u8; 100]), 100, &l).is_err());
    assert!(File::open(Box::new(MAGIC.to_vec()), 8, &l).is_err());
    let mut cut = MAGIC.to_vec();
    cut.extend_from_slice(&[0u8; 20]);
    assert!(
        File::open(Box::new(cut), 28, &l).is_err(),
        "version 0 with zero sizes of address"
    );
}

#[test]
fn shuffle_puts_each_byte_plane_back() {
    // two 4-byte elements 01 02 03 04 and 05 06 07 08, shuffled to the planes 01 05, 02 06, 03 07, 04 08
    assert_eq!(
        unshuffle(&[1, 5, 2, 6, 3, 7, 4, 8], 4),
        [1, 2, 3, 4, 5, 6, 7, 8]
    );
    // a tail that is not a whole element is kept as it is
    assert_eq!(unshuffle(&[1, 3, 2, 4, 9], 2), [1, 2, 3, 4, 9]);
    assert_eq!(unshuffle(&[7, 8, 9], 1), [7, 8, 9]);
}

#[test]
fn an_inflated_chunk_cannot_be_larger_than_its_size() {
    use std::io::Write;
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
    z.write_all(&[0u8; 4096]).unwrap();
    let packed = z.finish().unwrap();
    assert_eq!(inflate(&packed, 4096).unwrap().len(), 4096);
    assert!(inflate(&packed, 100).is_err());
    assert!(
        inflate(&packed[..packed.len() / 2], 4096).is_err()
            || inflate(&packed[..packed.len() / 2], 4096).unwrap().len() < 4096
    );
}

#[test]
fn a_chunk_that_fails_its_checksum_is_an_error() {
    // known sums of the algorithm, by hand: words 0x0102 0x0304, then with the odd byte 05 as the word 0x0500
    assert_eq!(fletcher32(&[1, 2, 3, 4]), 0x0508_0406);
    assert_eq!(fletcher32(&[1, 2, 3, 4, 5]), 0x0e0e_0906);
    for n in [0usize, 1, 7, 720, 721, 5000] {
        let data: Vec<u8> = (0..n).map(|i| (i * 37 % 251) as u8).collect();
        let sum = fletcher32(&data).to_le_bytes();
        let good = [&data[..], &sum].concat();
        assert_eq!(verified(good.clone()).unwrap(), data, "{n} bytes");
        let swapped = [&data[..], &[sum[1], sum[0], sum[3], sum[2]]].concat();
        assert_eq!(verified(swapped).unwrap(), data, "old library, {n} bytes");
        for at in [0, n / 2, n, n + 3] {
            let mut b = good.clone();
            b[at] ^= 0x10;
            assert_eq!(verified(b).unwrap_err().key, "err.file.zlib", "{n}, {at}");
        }
    }
    assert!(verified(vec![0; 3]).is_err());
}

/// The records of a damaged mz5 name rows that are not there; the reader used to count to the end they name, up to billions of rows.
#[test]
fn a_range_of_a_table_stops_at_its_end() {
    use super::mz5::part;
    use super::value::Val;
    let rows: Vec<Val> = (0..4).map(Val::U).collect();
    let read = |a: u64, b: u64| -> Vec<u64> {
        let p = Val::R(vec![("a".into(), Val::U(a)), ("b".into(), Val::U(b))]);
        part(&rows, &p, "a", "b").iter().map(Val::u).collect()
    };
    assert_eq!(read(1, 3), [1, 2]);
    assert_eq!(read(2, u64::MAX), [2, 3]);
    assert!(read(3, 1).is_empty() && read(9, u64::MAX).is_empty());
}

#[test]
fn a_datatype_of_size_zero_is_refused() {
    use super::value::parse_type;
    let int = |size: u8| [0x10, 8, 0, 0, size, 0, 0, 0, 0, 0, 8, 0];
    assert!(parse_type(&int(1), 8, 0).is_ok());
    assert!(parse_type(&int(0), 8, 0).is_err());
}
