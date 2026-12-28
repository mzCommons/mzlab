//! `file fetch --in`: one file out of an invented `.zip`, how much of the archive is asked, a lost connection, a server that sends only whole files.
use super::*;
use std::io::Write;

/// An archive of 4 MB on a server that takes ranges; every read is counted.
struct Far {
    zip: Vec<u8>,
    sized: bool,
    ranges: bool,
    /// The bytes the first long connection gives before it is lost.
    drop_at: RefCell<Option<usize>>,
    asked: RefCell<Vec<u64>>,
}

fn stored(z: &mut Vec<u8>, dir: &mut Vec<u8>, name: &str, d: &[u8]) {
    let at = z.len() as u32;
    let mut h = mzlab_core::zip::crc32(d).to_le_bytes().to_vec();
    h.extend((d.len() as u32).to_le_bytes());
    h.extend((d.len() as u32).to_le_bytes());
    h.extend((name.len() as u16).to_le_bytes());
    h.extend([0, 0]);
    z.extend([0x50, 0x4B, 3, 4, 20, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    z.extend(&h);
    z.extend(name.as_bytes());
    z.extend(d);
    dir.extend([0x50, 0x4B, 1, 2, 20, 0, 20, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    dir.extend(&h);
    dir.extend([0; 10]);
    dir.extend(at.to_le_bytes());
    dir.extend(name.as_bytes());
}

fn far() -> Far {
    let (mut zip, mut dir) = (Vec::new(), Vec::new());
    stored(&mut zip, &mut dir, "x/big.raw", &vec![7; 4 << 20]);
    stored(&mut zip, &mut dir, "x/S.wiff", b"ab");
    stored(&mut zip, &mut dir, "x/S.wiff.scan", &vec![9; 200_000]);
    let (size, at) = (dir.len() as u32, zip.len() as u32);
    zip.extend(dir);
    zip.write_all(&[0x50, 0x4B, 5, 6, 0, 0, 0, 0, 3, 0, 3, 0])
        .unwrap();
    zip.extend(size.to_le_bytes());
    zip.extend(at.to_le_bytes());
    zip.extend([0, 0]);
    Far {
        zip,
        sized: true,
        ranges: true,
        drop_at: RefCell::new(None),
        asked: RefCell::default(),
    }
}

impl Net for Far {
    fn get(&self, _: &str) -> Result<Box<dyn Read>> {
        let size = if self.sized {
            format!(r#","size":{}"#, self.zip.len())
        } else {
            String::new()
        };
        let list = format!(
            r#"{{"id":7,"metadata":{{"title":"Invented"}},"files":[{{"key":"A.zip"{size}}}]}}"#
        );
        Ok(Box::new(Cursor::new(list.into_bytes())))
    }
    fn from(&self, _: &str, from: u64) -> Result<Box<dyn Read>> {
        self.asked.borrow_mut().push(from);
        if !self.ranges {
            return Err(Error::new("err.publink.whole").with("host", "zenodo.org"));
        }
        let rest = self.zip[from as usize..].to_vec();
        // a read of more than the list is lost once
        let long = rest.len() > 100_000;
        let cut = self.drop_at.borrow_mut().take_if(|_| long);
        let n = cut.unwrap_or(rest.len());
        Ok(Box::new(Cursor::new(rest[..n].to_vec())))
    }
    fn size(&self, _: &str) -> Result<Option<u64>> {
        Ok(Some(self.zip.len() as u64))
    }
}

fn run_in(net: &Far, more: &[&str]) -> (u8, String, String) {
    let mut a = vec!["zenodo:7", "--in", "A.zip"];
    a.extend(more);
    let o = run_with(a.iter().map(|s| s.to_string()).collect(), net);
    let err = format!("{:?}", o.error);
    (o.code, String::from_utf8(o.stdout).unwrap(), err)
}

#[test]
fn the_inside_is_listed_and_one_run_is_taken_out() {
    for sized in [true, false] {
        let ((d, out), net) = (dir(&format!("in-{sized}")), Far { sized, ..far() });
        let (code, doc, err) = run_in(&net, &["--dry-run", "--json"]);
        assert_eq!(code, 0, "{err}");
        assert!(doc.contains(r#""inside":"A.zip""#), "{doc}");
        assert!(doc.contains(r#"{"name":"x/S.wiff","known":true,"bytes":200002"#));
        assert_eq!(net.asked.borrow().len(), 1);
        *net.drop_at.borrow_mut() = Some(100_000);
        let (code, _, err) = run_in(&net, &["--file", "S.wiff", "--out", &out]);
        assert_eq!(code, 0, "{err}");
        assert_eq!(std::fs::read(d.join("x/S.wiff")).unwrap(), b"ab");
        let scan = std::fs::read(d.join("x/S.wiff.scan")).unwrap();
        assert_eq!(scan, vec![9; 200_000]);
        // the big file before them is never asked; the lost connection is taken up where it stopped
        let asked = net.asked.borrow();
        assert_eq!(asked.len(), 4, "{asked:?}");
        assert!(asked[2..].iter().all(|&n| n > 4 << 20), "{asked:?}");
        std::fs::remove_dir_all(d).unwrap();
    }
}

#[test]
fn what_cannot_be_taken_out_says_why() {
    let (net, dry) = (far(), "--dry-run");
    assert_eq!(run_in(&net, &[dry, "--file", "none.raw"]).0, 5);
    let o = |a: &[&str]| run_with(a.iter().map(|s| s.to_string()).collect(), &net).code;
    assert_eq!(o(&["zenodo:7", "--in", "B.zip", dry]), 5);
    let whole = Far {
        ranges: false,
        ..far()
    };
    let (code, _, err) = run_in(&whole, &[dry]);
    assert!(code == 6 && err.contains("zenodo.org"), "{code} {err}");
}
