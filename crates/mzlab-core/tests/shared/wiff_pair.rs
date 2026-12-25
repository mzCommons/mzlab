//! Shared: a synthetic `.wiff` with its `.wiff.scan` as the files of one sample, and what a refusal says.
#![allow(dead_code)]

use std::path::Path;

use mzlab_core::readers::{FileSet, Member};

pub fn set(dir: &Path, name: &str) -> FileSet {
    let member = |file: String| {
        let bytes = std::fs::read(dir.join(&file)).unwrap();
        Member {
            name: file,
            dim: bytes.len() as u64,
            data: Box::new(bytes),
            sha1: None,
        }
    };
    FileSet {
        members: vec![
            member(format!("{name}.wiff")),
            member(format!("{name}.wiff.scan")),
        ],
    }
}

/// The cause of a refusal as one text: the keys of the readers module (`wiffScanType`, `wiffPeriods`, `wiffNeeds2`) spelled as the reference writes them, else `detail`.
pub fn detail(e: &mzlab_core::error::Error) -> String {
    let p = |n: &str| {
        e.params
            .iter()
            .find(|(k, _)| *k == n)
            .map(|(_, v)| v.clone())
            .unwrap_or_default()
    };
    match e.key {
        "err.file.wiffScanType" => format!(
            "scan type code {} (experiment {})",
            p("code"),
            p("experiment")
        ),
        "err.file.wiffPeriods" => format!("periods={}", p("periods")),
        "err.file.wiffNeeds2" => "wiff2".into(),
        k => {
            assert_eq!(k, "err.file.wiff");
            p("detail")
        }
    }
}
