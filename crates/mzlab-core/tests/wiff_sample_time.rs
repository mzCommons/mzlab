//! Every sample of a `.wiff` has its own start time (`SampleSubtree/SampleTable`), in the mzML header and in `method/1.origin`; the creation time of the
//! file (UTC) stays `file_created` and stands in only where the table is missing. Synthetic pair written by `tools/wiff_riferimento.py` (invented values);
//! skipped without python3 (`MZLAB_GOLDEN_STRICT=1` fails instead).

use std::path::{Path, PathBuf};
use std::process::Command;

use mzlab_core::readers::{self, FileSet, Limits, Member, Reader};
use serde_json::Value;

/// Samples 1 and 2 start on 2025-03-04 at 09:10:11 and 09:34:11 of the instrument PC, one hour ahead of UTC; `plain` has no table of samples.
const PAIRS: &str = r#"
import struct, sys
sys.path.insert(0, "tools")
import wiff_riferimento as W
from pathlib import Path
FIRST = 1741079411
def pair(name, table):
    w = W.Writer()
    for n in (1, 2):
        w.sample(n, [("scan", [(100, 5), (120, 7)], 1000.0 * k, 12.0) for k in range(3)], data_name="S%d" % n)
    if table:
        b = struct.pack("<II34xH", 0, 4, 2)
        for n in (1, 2):
            b += struct.pack("<IHH10xI6xH", 0, n, 0x34, FIRST + 1440 * (n - 1), 0)
        w.streams["SampleSubtree/SampleTable"] = b
    created = (FIRST - 3600 - 1 + 11644473600) * 10**7
    w.streams["\x05SummaryInformation"] = bytes(0x2c) + struct.pack("<IIIIIIQ", 0x30, 0, 1, 12, 16, 64, created)
    w.save(Path(sys.argv[1]), name)
pair("timed", True)
pair("plain", False)
"#;

fn pairs() -> Option<PathBuf> {
    let dir = std::env::temp_dir().join(format!("mzlab_wiff_time_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let ran = Command::new("python3")
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .args(["-I", "-c", PAIRS])
        .arg(&dir)
        .output();
    match ran {
        Ok(o) => assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr)),
        Err(_) => {
            assert!(
                std::env::var("MZLAB_GOLDEN_STRICT").is_err(),
                "python3 not available"
            );
            eprintln!("SKIP wiff_sample_time: python3 not available");
            return None;
        }
    }
    Some(dir)
}

fn open(dir: &Path, name: &str) -> Box<dyn Reader> {
    let member = |file: String| {
        let b = std::fs::read(dir.join(&file)).unwrap();
        Member {
            name: file,
            dim: b.len() as u64,
            data: Box::new(b),
            sha1: None,
        }
    };
    let members = vec![
        member(format!("{name}.wiff")),
        member(format!("{name}.wiff.scan")),
    ];
    readers::open(FileSet { members }, &Limits::sito()).unwrap()
}

/// (start time of the mzML header, `acquired`, `file_created`) of sample `c`.
fn times(r: &mut dyn Reader, c: usize) -> [String; 3] {
    let header = r.mzml_header(c).unwrap().unwrap().acquired.unwrap();
    let method: Value = serde_json::from_str(&r.method(c).unwrap()).unwrap();
    let of = |k: &str| method["origin"][k].as_str().unwrap().to_string();
    [header, of("acquired"), of("file_created")]
}

#[test]
fn each_sample_carries_its_own_start_time() {
    let Some(dir) = pairs() else { return };
    let created = "2025-03-04T08:10:10Z";
    let mut r = open(&dir, "timed");
    for (c, start) in ["2025-03-04T09:10:11", "2025-03-04T09:34:11"]
        .iter()
        .enumerate()
    {
        assert_eq!(times(r.as_mut(), c), [*start, *start, created]);
    }
    let mut r = open(&dir, "plain");
    for c in 0..2 {
        assert_eq!(times(r.as_mut(), c), [created; 3]);
    }
    let _ = std::fs::remove_dir_all(&dir);
}
