//! The site takes the SHA-1 of every part of a folder while it copies it (`Member::sha1`): the readers of folders use it and do not read the parts again.
//! Invented runs only.
#![cfg(all(
    feature = "agilent",
    feature = "bruker",
    feature = "brukerbaf",
    feature = "waters"
))]

mod common_baf;
mod common_ims;
mod common_sqlite;
mod common_waters;

use mzlab_core::method::sha1_hex_bytes;
use mzlab_core::readers::{FileSet, Limits, Member};

type Members = Vec<(String, Vec<u8>)>;

fn mzml(m: &Members, sha1: impl Fn(&[u8]) -> Option<String>) -> String {
    let members = m.iter().map(|(name, b)| Member {
        name: name.clone(),
        dim: b.len() as u64,
        data: Box::new(b.clone()),
        sha1: sha1(b),
    });
    let fs = FileSet {
        members: members.collect(),
    };
    let mut l =
        mzlab_lettori::open_bare(fs, &Limits::desktop()).unwrap_or_else(|e| panic!("{}", e.key));
    let mut out = Vec::new();
    mzlab_core::readers_mzml::write(&mut *l, 0, &mut out, &mut |_, _| {}).unwrap();
    String::from_utf8(out).unwrap()
}

#[test]
fn the_sha1_of_the_copy_is_the_one_written_and_changes_nothing_else() {
    let baf = vec![(
        "x.d/analysis.baf".to_string(),
        common_baf::every_kind().bytes(),
    )];
    let (tdf, bin) = common_sqlite::pasef::folder(1, 200, 100);
    let tdf = vec![
        ("x.d/analysis.tdf".to_string(), tdf),
        ("x.d/analysis.tdf_bin".to_string(), bin),
    ];
    let ims = common_ims::folder(&common_ims::frames(), 1);
    // with the ending of the files that hold the points: the small tables are in memory anyway
    for (label, m, points) in [
        ("baf", baf, ".baf"),
        ("tdf", tdf, ".tdf_bin"),
        ("agilent", ims, "Profile.bin"),
        ("waters", common_waters::folder_file(), ".DAT"),
    ] {
        let own = mzml(&m, |_| None);
        assert!(mzml(&m, |b| Some(sha1_hex_bytes(b))) == own, "{label}");
        // one that is not of the bytes tells which of the two was written
        let told = mzml(&m, |_| Some("ab".repeat(20)));
        assert!(told.contains(&"ab".repeat(20)), "{label}");
        let big: Vec<_> = m.iter().filter(|p| p.0.ends_with(points)).collect();
        assert!(!big.is_empty(), "{label}");
        for (name, b) in big {
            assert!(
                !told.contains(&sha1_hex_bytes(b)),
                "{label}: {name} read again"
            );
        }
    }
}
