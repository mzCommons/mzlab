//! The regulatory-list package in the desktop app: the same package as the site (`static/normative/`, written by `mzlab-cli db normative pack`), kept as
//! `normative.mzsus` in the folder of the libraries (`libraries.rs`) with its catalogue in `.mzlab/normative.catalogo.json`. First use fetches it from the site
//! (pieces checked one by one with their SHA-256, the inflated file checked as a whole) or takes a package folder or `.mzsus` the user picked; after that
//! it is read from disk, offline. Routes `normative/*` in `protocol.rs`. Every error is a key `normative.dl.err.*` of `lang/`.

use std::io::Read;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use mzlab_feat::suspects::Suspects;
use serde::{Deserialize, Serialize};

use crate::libraries::Folder;
use crate::update::{sha256_hex, Source};

pub const CATALOG: &str = "static/normative/catalogo.json";
const PIECES: &str = "static/normative/";
pub const FORMAT: &str = "normative/1";
/// The package inside the folder of the libraries, and the catalogue it was installed from.
pub const FILE: &str = "normative.mzsus";
pub const META_FILE: &str = ".mzlab/normative.catalogo.json";
/// An inflated package above this many bytes is refused (the real one is under 1 MB).
const MAX_RAW: u64 = 256 << 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormError {
    pub key: &'static str,
    pub detail: String,
}

impl NormError {
    pub(crate) fn new(key: &'static str, detail: impl Into<String>) -> Self {
        NormError {
            key,
            detail: detail.into(),
        }
    }
    pub(crate) fn io(e: impl std::fmt::Display) -> Self {
        NormError::new("normative.dl.err.io", e.to_string())
    }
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

/// The fields of `catalogo.json` (`normative/1`) the app needs; the rest (lists, attributions) is kept as text next to the file.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct Catalog {
    pub format: String,
    pub size: u64,
    pub size_compressed: u64,
    pub sha256: String,
    #[serde(default)]
    pub rows: u64,
    pub pieces: Vec<Piece>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Status {
    pub installed: bool,
    pub sha256: String,
    pub size: u64,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Check {
    None,
    Current,
    Update,
}

pub fn parse_catalog(bytes: &[u8]) -> Result<Catalog, NormError> {
    parse_with(bytes, FORMAT)
}

fn parse_with(bytes: &[u8], format: &str) -> Result<Catalog, NormError> {
    let bad = |d: &str| NormError::new("normative.dl.err.catalog", d);
    let c: Catalog = serde_json::from_slice(bytes).map_err(|e| bad(&e.to_string()))?;
    let plain =
        |f: &str| f.len() == 7 && f.ends_with(".bin") && f[..3].bytes().all(|b| b.is_ascii_digit());
    if c.format != format || c.sha256.len() != 64 || c.size > MAX_RAW {
        return Err(bad(&c.format));
    }
    if c.pieces
        .iter()
        .any(|p| !plain(&p.file) || p.sha256.len() != 64)
    {
        return Err(bad("piece name"));
    }
    if c.pieces.iter().map(|p| p.size).sum::<u64>() != c.size_compressed {
        return Err(bad("size"));
    }
    Ok(c)
}

fn fetch_catalog(src: &dyn Source) -> Result<(Catalog, Vec<u8>), NormError> {
    fetch_catalog_at(src, CATALOG, FORMAT)
}

/// The catalogue of a package of the site; what the network said becomes the `normative.dl.err.*` key of the page.
pub(crate) fn catalog_bytes(src: &dyn Source, path: &str) -> Result<Vec<u8>, NormError> {
    src.get(path).map_err(|e| {
        NormError::new(
            if e.key == "update.error.offline" {
                "normative.dl.err.offline"
            } else {
                "normative.dl.err.http"
            },
            e.detail,
        )
    })
}

/// One piece of a package, asked again once when it does not pass `good`.
pub(crate) fn piece(
    src: &dyn Source,
    site: &str,
    file: &str,
    cancel: &AtomicBool,
    good: &dyn Fn(&[u8]) -> bool,
) -> Result<Vec<u8>, NormError> {
    if cancel.load(Ordering::Relaxed) {
        return Err(NormError::new("normative.dl.err.cancelled", ""));
    }
    for _ in 0..2 {
        let b = src
            .get(&format!("{site}{file}"))
            .map_err(|e| NormError::new("normative.dl.err.offline", e.detail))?;
        if good(&b) {
            return Ok(b);
        }
    }
    Err(NormError::new("normative.dl.err.hash", file))
}

fn fetch_catalog_at(
    src: &dyn Source,
    path: &str,
    format: &str,
) -> Result<(Catalog, Vec<u8>), NormError> {
    let b = catalog_bytes(src, path)?;
    Ok((parse_with(&b, format)?, b))
}

/// A raw `.mzsus` that carries the `listings` extension.
fn check_raw(raw: &[u8]) -> Result<(), NormError> {
    let s = Suspects::open(raw)
        .map_err(|e| NormError::new("normative.dl.err.hash", format!("{e:?}")))?;
    s.listings()
        .map(|_| ())
        .ok_or_else(|| NormError::new("normative.dl.err.hash", "no listings extension"))
}

fn write(folder: &Folder, raw: &[u8], catalog: &[u8]) -> Result<(), NormError> {
    folder
        .put(FILE, 0, raw.len() as u64, raw)
        .map_err(NormError::io)?;
    folder
        .put(META_FILE, 0, catalog.len() as u64, catalog)
        .map_err(NormError::io)?;
    Ok(())
}

/// What is installed, read from the catalogue stored next to the file.
pub fn installed(folder: &Folder) -> Option<Catalog> {
    let st = folder.stat(META_FILE).ok()?;
    let b = folder.read(META_FILE, 0, st.size).ok()?;
    parse_catalog(&b).ok()
}

/// The installed catalogue as the site serves it (the same bytes), for the «Regulatory lists» section of the Library window.
pub fn catalog_text(folder: &Folder) -> Result<String, NormError> {
    installed(folder).ok_or_else(|| NormError::new("normative.dl.err.missing", ""))?;
    let st = folder.stat(META_FILE).map_err(NormError::io)?;
    let b = folder.read(META_FILE, 0, st.size).map_err(NormError::io)?;
    String::from_utf8(b).map_err(NormError::io)
}

pub fn status(folder: &Folder) -> Status {
    match installed(folder).zip(folder.stat(FILE).ok()) {
        Some((c, f)) => Status {
            installed: true,
            sha256: c.sha256,
            size: f.size,
        },
        None => Status {
            installed: false,
            sha256: String::new(),
            size: 0,
        },
    }
}

/// «Check for updates»: the catalogue of the site against the installed one; nothing is downloaded.
pub fn check(folder: &Folder, src: &dyn Source) -> Result<Check, NormError> {
    let (live, _) = fetch_catalog(src)?;
    Ok(match installed(folder) {
        None => Check::None,
        Some(c) if c.sha256 == live.sha256 => Check::Current,
        Some(_) => Check::Update,
    })
}

/// Downloads a package of the site (`catalog` and `pieces` under `static/`): every piece checked (size and SHA-256), the inflated file checked as a whole.
/// `progress(piece, pieces)` after each piece. Returns the raw file and the catalogue text.
fn download(
    src: &dyn Source,
    (catalog, pieces, format): (&str, &str, &str),
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(usize, usize),
) -> Result<(Vec<u8>, Vec<u8>), NormError> {
    let (cat, text) = fetch_catalog_at(src, catalog, format)?;
    let mut z = Vec::with_capacity(cat.size_compressed as usize);
    for (i, p) in cat.pieces.iter().enumerate() {
        z.extend(piece(src, pieces, &p.file, cancel, &|b| {
            b.len() as u64 == p.size && sha256_hex(b) == p.sha256
        })?);
        progress(i + 1, cat.pieces.len());
    }
    let mut raw = Vec::new();
    flate2::read::ZlibDecoder::new(&z[..])
        .take(MAX_RAW + 1)
        .read_to_end(&mut raw)
        .map_err(|e| NormError::new("normative.dl.err.hash", e.to_string()))?;
    if raw.len() as u64 != cat.size || sha256_hex(&raw) != cat.sha256 {
        return Err(NormError::new("normative.dl.err.hash", format));
    }
    Ok((raw, text))
}

/// Downloads the package of the site into the folder; the old file stays until the new one is complete.
pub fn install(
    folder: &Folder,
    src: &dyn Source,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(usize, usize),
) -> Result<Status, NormError> {
    let (raw, text) = download(src, (CATALOG, PIECES, FORMAT), cancel, progress)?;
    check_raw(&raw)?;
    write(folder, &raw, &text)?;
    Ok(status(folder))
}

/// The package the user picked: a `.mzsus`, or a package folder (`normative.mzsus` and `catalogo.json` as `mzlab-cli db normative pack` writes them).
pub fn import(folder: &Folder, from: &Path) -> Result<Status, NormError> {
    let (file, cat) = if from.is_dir() {
        (from.join(FILE), Some(from.join("catalogo.json")))
    } else {
        (from.to_path_buf(), None)
    };
    let raw = std::fs::read(&file).map_err(NormError::io)?;
    check_raw(&raw)?;
    let text = match cat.filter(|p| p.is_file()) {
        Some(p) => {
            let t = std::fs::read(p).map_err(NormError::io)?;
            let c = parse_catalog(&t)?;
            if c.sha256 != sha256_hex(&raw) {
                return Err(NormError::new("normative.dl.err.hash", FILE));
            }
            t
        }
        // a bare `.mzsus`: the catalogue is written from the file itself
        None => serde_json::to_vec(&Catalog {
            format: FORMAT.into(),
            size: raw.len() as u64,
            size_compressed: 0,
            sha256: sha256_hex(&raw),
            rows: 0,
            pieces: vec![],
        })
        .map_err(NormError::io)?,
    };
    write(folder, &raw, &text)?;
    Ok(status(folder))
}

/// The `listings` JSON of the installed package (the text of `Suspects::listings_json`, as in the `.wasm` and `mzlab-cli db normative listings`).
pub fn listings_json(folder: &Folder) -> Result<String, NormError> {
    let st = folder
        .stat(FILE)
        .map_err(|_| NormError::new("normative.dl.err.missing", FILE))?;
    let raw = folder.read(FILE, 0, st.size).map_err(NormError::io)?;
    let s = Suspects::open(&raw)
        .map_err(|e| NormError::new("normative.dl.err.hash", format!("{e:?}")))?;
    s.listings_json()
        .ok_or_else(|| NormError::new("normative.dl.err.hash", "no listings extension"))
}

/// The CAS sidecar the import reads (`mzlab-cas/1`), next to the package of the lists on the site; kept in the folder of the libraries.
const CAS_CATALOG: &str = "static/mzfinder/sospetti/cas/catalogo.json";
const CAS_PIECES: &str = "static/mzfinder/sospetti/cas/";
pub const CAS_FORMAT: &str = "mzlab-cas/1";
pub const CAS_FILE: &str = "normative-cas.tsv";
/// The lists the user imported, in the root of the folder of the libraries: `normative-imported-ID.mzsus` and `normative-imported-ID.json` (the summary of the import).
pub const IMPORT_PREFIX: &str = "normative-imported-";

fn cas_text(folder: &Folder, src: &dyn Source) -> Result<String, NormError> {
    if let Ok(st) = folder.stat(CAS_FILE) {
        let b = folder.read(CAS_FILE, 0, st.size).map_err(NormError::io)?;
        return String::from_utf8(b).map_err(NormError::io);
    }
    let never = AtomicBool::new(false);
    let (raw, _) = download(
        src,
        (CAS_CATALOG, CAS_PIECES, CAS_FORMAT),
        &never,
        &mut |_, _| {},
    )?;
    folder
        .put(CAS_FILE, 0, raw.len() as u64, &raw)
        .map_err(NormError::io)?;
    String::from_utf8(raw).map_err(NormError::io)
}

/// `normative/import-official`: the CSV the user picked becomes `normative-imported-ID.mzsus` (never uploaded); the answer is the summary JSON.
pub fn import_official(
    folder: &Folder,
    src: &dyn Source,
    (reader, file, date): (&str, &str, &str),
    csv: &[u8],
) -> Result<String, NormError> {
    let side = cas_text(folder, src)?;
    let label = serde_json::json!({"file": file, "date": date}).to_string();
    let b = mzlab_feat::normative::official::import_official(reader, csv, &side, &label)
        .map_err(|e| NormError::new("normative.import.err.parse", e.to_string()))?;
    let n = u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize;
    let (summary, raw) = (&b[4..4 + n], &b[4 + n..]);
    let id = serde_json::from_slice::<serde_json::Value>(summary)
        .ok()
        .and_then(|v| v["id"].as_str().map(str::to_string))
        .unwrap_or_default();
    for (ext, body) in [("mzsus", raw), ("json", summary)] {
        folder
            .put(
                &format!("{IMPORT_PREFIX}{id}.{ext}"),
                0,
                body.len() as u64,
                body,
            )
            .map_err(NormError::io)?;
    }
    String::from_utf8(summary.to_vec()).map_err(NormError::io)
}

/// `normative/imported`: `{"lists": [...]}` with the lists of the imported files, in the shape of the catalogue of the package (`official::lists_of`, as in the browser).
pub fn imported(folder: &Folder) -> String {
    let mut parts: Vec<String> = Vec::new();
    for e in folder.list("").unwrap_or_default() {
        if !e.name.starts_with(IMPORT_PREFIX) || !e.name.ends_with(".mzsus") {
            continue;
        }
        let Ok(raw) = folder.read(&e.name, 0, e.size) else {
            continue;
        };
        if let Some(l) = mzlab_feat::normative::official::lists_of(&raw) {
            let inner = l.trim_start_matches('[').trim_end_matches(']');
            if !inner.is_empty() {
                parts.push(inner.to_string());
            }
        }
    }
    format!("{{\"lists\":[{}]}}", parts.join(","))
}

#[cfg(test)]
#[path = "normative_tests.rs"]
mod tests;
