//! A metadata pass per dataset, never per scan. Re-list the dataset to catch
//! added and removed companions as well as replacements under the same name.
use mzlab_core::error::Result;
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime};

#[derive(PartialEq)]
struct Stamp {
    path: PathBuf,
    len: u64,
    modified: SystemTime,
    #[cfg(unix)]
    identity: (u64, u64, i64, i64),
    #[cfg(windows)]
    created: u64,
}

fn stamps(path: &Path) -> Result<Vec<Stamp>> {
    crate::flow_set::members(path)?
        .into_iter()
        .map(|(_, path)| {
            #[cfg(unix)]
            use std::os::unix::fs::MetadataExt;
            #[cfg(windows)]
            use std::os::windows::fs::MetadataExt;
            let m = path.metadata().map_err(crate::flow::io)?;
            Ok(Stamp {
                path,
                len: m.len(),
                modified: m.modified().map_err(crate::flow::io)?,
                #[cfg(unix)]
                identity: (m.dev(), m.ino(), m.ctime(), m.ctime_nsec()),
                #[cfg(windows)]
                created: m.creation_time(),
            })
        })
        .collect()
}

pub(crate) struct Source<'a> {
    pub(crate) path: &'a Path,
    before: Vec<Stamp>,
    opened: Instant,
}

impl<'a> Source<'a> {
    pub(crate) fn open(path: &'a Path) -> Result<Self> {
        Ok(Self {
            path,
            before: stamps(path)?,
            opened: Instant::now(),
        })
    }

    /// `err.file.wiffGrowing` (exit 8) when a member is longer than at the start: a program is still writing it. Else `check`.
    pub(crate) fn check_grown(&self) -> Result<()> {
        let grown = stamps(self.path).ok().and_then(|now| {
            let mut pairs = self.before.iter().zip(now);
            pairs.find(|(b, n)| b.path == n.path && n.len > b.len)
        });
        let Some((before, now)) = grown else {
            return self.check();
        };
        Err(mzlab_core::Error::new("err.file.wiffGrowing")
            .with(
                "name",
                now.path.file_name().unwrap_or_default().to_string_lossy(),
            )
            .with("from", before.len)
            .with("to", now.len)
            .with("ms", self.opened.elapsed().as_millis()))
    }

    pub(crate) fn check(&self) -> Result<()> {
        if stamps(self.path).is_ok_and(|now| now == self.before) {
            return Ok(());
        }
        Err(mzlab_core::Error::new("err.file.gone").with(
            "name",
            self.path.file_name().unwrap_or_default().to_string_lossy(),
        ))
    }
}

#[test]
fn a_member_of_a_vendor_folder_changes_or_disappears() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("data.d");
    let nested = root.join("AcqData");
    std::fs::create_dir_all(&nested).unwrap();
    let member = nested.join("MSScan.bin");
    std::fs::write(&member, b"data").unwrap();
    let source = Source::open(&root).unwrap();
    source.check().unwrap();
    std::fs::write(&member, b"data plus more").unwrap();
    assert_eq!(source.check().unwrap_err().key, "err.file.gone");
    let grown = source.check_grown().unwrap_err();
    assert_eq!(grown.key, "err.file.wiffGrowing");
    assert!(grown.to_string().contains("MSScan.bin"), "{grown}");
    let next = Source::open(&root).unwrap();
    std::fs::remove_file(&member).unwrap();
    assert_eq!(next.check().unwrap_err().key, "err.file.gone");
    assert_eq!(next.check_grown().unwrap_err().key, "err.file.gone");
}
