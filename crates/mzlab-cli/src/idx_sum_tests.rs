//! The checksum of a cached index: the same on any number of threads, and it finds every kind of damage.

use super::*;

fn bytes(n: usize) -> Vec<u8> {
    (0..n).map(|i| (i * 31 + i / 253) as u8).collect()
}

/// Gives its bytes a few at a time, as a disk may, and then an error when it is told to.
struct Slow<'a>(&'a [u8], usize, bool);
impl Read for Slow<'_> {
    fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
        if self.0.is_empty() && self.2 {
            return Err(std::io::Error::other("the disk is gone"));
        }
        let n = self.0.len().min(buf.len()).min(self.1);
        buf[..n].copy_from_slice(&self.0[..n]);
        self.0 = &self.0[n..];
        Ok(n)
    }
}

#[test]
fn the_checksum_is_the_same_on_any_number_of_threads_and_however_the_bytes_come() {
    const P: usize = 1000;
    for n in [0, 1, P - 1, P, P + 1, 97 * P + 77] {
        let b = bytes(n);
        let one = sum_on(&b[..], P, 1).unwrap();
        assert!(one.starts_with(TAG) && one.len() == TAG.len() + 64);
        for t in [2, 3, 8] {
            let many = sum_on(&b[..], P, t).unwrap();
            assert_eq!(many, one, "{n} bytes, {t} threads");
        }
        assert_eq!(sum_on(Slow(&b, 33, false), P, 3).unwrap(), one, "{n}");
    }
}

#[test]
fn the_checksum_is_the_one_its_name_tells() {
    let b = bytes(PIECE + 5);
    let mut list = (b.len() as u64).to_le_bytes().to_vec();
    list.extend(sha256(&b[..PIECE]));
    list.extend(sha256(&b[PIECE..]));
    let want = format!("{TAG}{}", sha256_hex(&list));
    assert_eq!(sum(&b[..]).unwrap(), want);
    assert!(holds(&b[..], &format!("{want}\n")).unwrap());
}

#[test]
fn a_changed_cut_longer_or_shuffled_file_has_another_checksum() {
    const P: usize = 1000;
    let b = bytes(2 * P + 500);
    let of = |b: &[u8]| sum_on(b, P, 3).unwrap();
    let want = of(&b);
    for at in [0, P - 1, P, b.len() - 1] {
        let mut d = b.clone();
        d[at] ^= 1;
        assert_ne!(of(&d), want, "byte {at}");
    }
    assert_ne!(of(&b[..b.len() - 1]), want);
    assert_ne!(of(&b[..2 * P]), want);
    assert_ne!(of(&[&b[..], &[0]].concat()), want);
    assert_ne!(of(&[&b[P..2 * P], &b[..P], &b[2 * P..]].concat()), want);
    assert!(!holds(&b[..], &want[TAG.len()..]).unwrap());
    assert!(!holds(&b[..], "").unwrap());
}

#[test]
fn a_checksum_of_an_earlier_version_still_holds() {
    let b = bytes(5009);
    let old = sha256_hex(&b);
    assert!(holds(&b[..], &old).unwrap());
    assert!(!holds(&b[1..], &old).unwrap());
}

#[test]
fn a_read_that_fails_is_an_error_on_every_thread() {
    let b = bytes(5009);
    for t in [1, 4] {
        assert!(sum_on(Slow(&b, 700, true), 1000, t).is_err());
    }
}

#[test]
fn copy_and_sum_matches_sum_and_copies_every_byte() {
    for n in [0, 1, PIECE - 1, PIECE, PIECE + 5, 2 * PIECE + 77] {
        let b = bytes(n);
        let mut out = Vec::new();
        let got = copy_and_sum(Slow(&b, (PIECE / 3).max(1), false), &mut out).unwrap();
        assert_eq!(out, b, "copied bytes differ for {n}");
        assert_eq!(got, sum(&b[..]).unwrap(), "checksum differs for {n}");
    }
    let b = bytes(PIECE + 17);
    let mut out = Vec::new();
    assert!(copy_and_sum(Slow(&b, 1024, true), &mut out).is_err());
}
