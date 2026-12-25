//! Download of the spectral-library packages into the folder of the libraries (`libraries.rs`), only on a click of the user.
//! Packages of the site (`static/librerie/catalogo.json`): pieces of 4 MiB checked one by one with their SHA-256, resumed from the first piece that is missing
//! or wrong, assembled into `.mzlab/<id>.new`, checked as a whole (size, SHA-256, header of the format) and only then swapped for the old `<id>.mzlib` in one rename
//! (the old one stays until the new one is verified). External sources (the `external` list of the catalog, e.g. GNPS): ONLY with the switch «Download public libraries
//! from external sources» on (`Config::esterne`, off by default), only from the hosts of an allow-list over HTTPS, one plain GET with no data of the user.
//! Every error is a key of `lang/` (`lib.dl.err.*`) plus a detail for the log.

use std::fs;
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::download_sources::CatalogSource;
use crate::libraries::{Folder, META};
use crate::update::{sha256_hex, Source};

pub mod auto;
mod external;
mod index;
mod pieces;
mod progress;
mod record;
mod transport;
pub use transport::Transport;
mod zip_source;
pub use external::{download_external, Policy, ALLOWED_HOSTS};
pub use index::Full;
use progress::Prepare;
pub use progress::Progress;
pub use zip_source::{install_zip, ZipSource};

/// The highest `.mzlib` version this app reads (`mzlab_lib::format::VERSION`; a test keeps them equal).
pub const READER: u16 = 3;
pub const CATALOG: &str = "static/librerie/catalogo.json";
const LIBS_DIR: &str = "static/librerie/";
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DlError {
    pub key: &'static str,
    pub detail: String,
}

impl DlError {
    fn new(key: &'static str, detail: impl Into<String>) -> Self {
        DlError {
            key,
            detail: detail.into(),
        }
    }
    fn io(e: impl std::fmt::Display) -> Self {
        DlError::new("lib.dl.err.io", e.to_string())
    }
    /// `{status:"error", error_key, detail}` for the page.
    pub fn to_json(&self) -> String {
        serde_json::json!({"status": "error", "error_key": self.key, "detail": self.detail})
            .to_string()
    }
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct Piece {
    pub file: String,
    pub size: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct Package {
    pub id: String,
    #[serde(default)]
    pub name: String,
    pub version: String,
    pub sha256: String,
    pub size: u64,
    #[serde(default = "one")]
    pub reader_min: u16,
    #[serde(default)]
    pub spectra: u64,
    #[serde(default)]
    pub peaks: u64,
    #[serde(default)]
    pub polarity: i32,
    /// `"rebuild"`: the download has no Flash index, `download_package` adds it (`mzlab_lib::build::complete_index`) and checks the result against `full`.
    #[serde(default)]
    pub index: Option<String>,
    #[serde(default)]
    pub full: Option<Full>,
    pub pieces: Vec<Piece>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transport: Option<Transport>,
}

fn one() -> u16 {
    1
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct External {
    pub id: String,
    #[serde(default)]
    pub name: String,
    pub url: String,
    #[serde(default)]
    pub format: String,
    #[serde(default)]
    pub sha256: Option<String>,
    #[serde(default)]
    pub size: Option<u64>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct Catalog {
    pub format: String,
    #[serde(default)]
    pub libraries: Vec<Package>,
    #[serde(default)]
    pub external: Vec<External>,
    /// `libraries/2`: every source of the menu with its mode (empty in `libraries/2`)
    #[serde(default)]
    pub sources: Vec<CatalogSource>,
}

pub fn parse_catalog(bytes: &[u8]) -> Result<Catalog, DlError> {
    let c: Catalog = serde_json::from_slice(bytes)
        .map_err(|e| DlError::new("lib.dl.err.catalog", e.to_string()))?;
    if c.format != "libraries/2" {
        return Err(DlError::new("lib.dl.err.catalog", c.format));
    }
    // names that become file names: plain only
    for id in c
        .libraries
        .iter()
        .map(|p| &p.id)
        .chain(c.external.iter().map(|e| &e.id))
    {
        if id.is_empty()
            || !id
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
        {
            return Err(DlError::new("lib.dl.err.catalog", format!("id {id}")));
        }
    }
    if c.sources
        .iter()
        .any(|f| !["site", "external", "link"].contains(&f.mode.as_str()))
    {
        return Err(DlError::new("lib.dl.err.catalog", "sources"));
    }
    for p in &c.libraries {
        for pc in &p.pieces {
            if !pc.file.starts_with(&format!("{}/", p.id))
                || pc.file.contains("..")
                || pc.file.contains('\\')
            {
                return Err(DlError::new("lib.dl.err.catalog", pc.file.clone()));
            }
        }
        if !index::valid(p) {
            return Err(DlError::new(
                "lib.dl.err.catalog",
                format!("index of {}", p.id),
            ));
        }
        transport::selected(p)?;
        if p.pieces.iter().try_fold(0u64, |a, b| a.checked_add(b.size)) != Some(p.size) {
            return Err(DlError::new(
                "lib.dl.err.catalog",
                format!("size of {}", p.id),
            ));
        }
    }
    Ok(c)
}

/// The catalog of the site (a network call: only when the user asks for the list).
pub fn fetch_catalog(src: &dyn Source) -> Result<Catalog, DlError> {
    fetch_catalog_raw(src).map(|x| x.0)
}

/// The checked catalog and its whole JSON (the page also shows the licence text, the attribution and the source of every package).
pub fn fetch_catalog_raw(src: &dyn Source) -> Result<(Catalog, serde_json::Value), DlError> {
    let bytes = src.get(CATALOG).map_err(|e| {
        DlError::new(
            if e.key == "update.error.offline" {
                "lib.dl.err.offline"
            } else {
                "lib.dl.err.http"
            },
            e.detail,
        )
    })?;
    let cat = parse_catalog(&bytes)?;
    let raw = serde_json::from_slice(&bytes)
        .map_err(|e| DlError::new("lib.dl.err.catalog", e.to_string()))?;
    Ok((cat, raw))
}

fn piece_rel(id: &str, i: usize) -> String {
    format!("{META}/{id}.{i:03}.piece")
}

fn check_cancel(cancel: &AtomicBool) -> Result<(), DlError> {
    if cancel.load(Ordering::Relaxed) {
        Err(DlError::new("lib.dl.err.cancelled", ""))
    } else {
        Ok(())
    }
}

/// The package as it travels (size, SHA-256 and pieces of its transport); None = it has no transport this app reads.
fn as_sent(pkg: &Package) -> Result<Option<Package>, DlError> {
    Ok(transport::selected(pkg)?.map(|t| Package {
        size: t.size,
        sha256: t.sha256.clone(),
        pieces: t.pieces.clone(),
        ..pkg.clone()
    }))
}

/// The checked pieces one after the other into `new_path`: the first 36 bytes, the size and the SHA-256 of the whole.
fn assemble(
    folder: &Folder,
    pkg: &Package,
    new_path: &Path,
) -> Result<(Vec<u8>, u64, String), DlError> {
    // a disk that fills up keeps the verified pieces, not the partial file
    let full = |e: std::io::Error| {
        let _ = fs::remove_file(new_path);
        DlError::io(e)
    };
    let mut out = fs::File::create(new_path).map_err(full)?;
    let mut h = Sha256::new();
    let mut size = 0u64;
    let mut head = Vec::new();
    for (i, p) in pkg.pieces.iter().enumerate() {
        let b = folder
            .read(&piece_rel(&pkg.id, i), 0, p.size)
            .map_err(|e| DlError::io(e.key))?;
        if head.len() < 36 {
            head.extend_from_slice(&b[..b.len().min(36 - head.len())]);
        }
        h.update(&b);
        size += b.len() as u64;
        out.write_all(&b).map_err(full)?;
    }
    out.sync_all().map_err(full)?;
    let sha = h
        .finalize()
        .iter()
        .map(|x| format!("{x:02x}"))
        .collect::<String>();
    Ok((head, size, sha))
}

/// Downloads and installs one package. Pieces already in the folder and correct are not fetched again; a wrong piece is fetched once more (twice in all) before
/// the download fails with `lib.dl.err.hash`.
pub fn download_package(
    folder: &Folder,
    src: &dyn Source,
    pkg: &Package,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(Progress),
) -> Result<(), DlError> {
    if pkg.reader_min > READER {
        return Err(DlError::new(
            "lib.dl.err.version",
            format!("{}>{}", pkg.reader_min, READER),
        ));
    }
    let original = pkg;
    let wire = as_sent(pkg)?;
    let pkg = wire.as_ref().unwrap_or(pkg);
    let n = pkg.pieces.len();
    let rel = |i| piece_rel(&pkg.id, i);
    pieces::fetch_all(
        folder,
        src,
        &pkg.pieces,
        &rel,
        cancel,
        &mut |piece, bytes, waiting| {
            progress(Progress {
                id: pkg.id.clone(),
                piece,
                pieces: n,
                bytes,
                total: pkg.size,
                waiting,
                ..Default::default()
            });
        },
    )?;
    let mut prepare = Prepare::new(pkg, progress);
    if pkg.index.is_some() {
        prepare.say("unpack", 0.0);
    }
    // assemble, check as a whole
    let new_rel = format!("{META}/{}.new", pkg.id);
    let new_path = folder.resolve(&new_rel).map_err(|e| DlError::io(e.key))?;
    if let Some(parent) = new_path.parent() {
        fs::create_dir_all(parent).map_err(DlError::io)?;
    }
    let (mut head, size, sha) = assemble(folder, pkg, &new_path)?;
    let bad = |what: &str| {
        let _ = fs::remove_file(&new_path);
        for i in 0..n {
            let _ = folder.remove(&piece_rel(&pkg.id, i)); // the pieces are wrong as a set: start again
        }
        DlError::new("lib.dl.err.hash", format!("{what} of {}", pkg.id))
    };
    if size != pkg.size || sha != pkg.sha256 {
        return Err(bad("total"));
    }
    if pkg.size != original.size {
        head = transport::restore(&new_path, original, cancel, &mut |done| {
            prepare.say("unpack", 0.45 * done as f64 / original.size as f64)
        })
        .inspect_err(|_| {
            let _ = fs::remove_file(&new_path);
        })?;
    }
    if head.len() < 36 || &head[..4] != b"MZLB" {
        return Err(bad("header"));
    }
    if u16::from_le_bytes([head[6], head[7]]) > READER {
        let _ = fs::remove_file(&new_path);
        return Err(DlError::new("lib.dl.err.version", pkg.id.clone()));
    }
    let installed = index::add(folder, pkg, original.size, &new_path, cancel, &mut prepare)?;
    record::swap(folder, pkg, &new_rel, &installed)?;
    for i in 0..n {
        let _ = folder.remove(&piece_rel(&pkg.id, i));
    }
    Ok(())
}
