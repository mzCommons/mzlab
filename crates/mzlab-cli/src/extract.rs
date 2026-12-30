//! What `trace`, `spectrum` and `file info` share: opening one sample of a file as the site does (index, chromatogram headers, channels), a small
//! argument reader, and the helpers that turn a route's `{"rt":[..],"y":[..]}` text into a `trace/1`-style document or a 2-column CSV without
//! touching the number tokens (the bytes of the route are the bytes of the CLI).

use std::fs::File;
use std::path::{Path, PathBuf};

use mzlab_core::error::{Error, Result};
use mzlab_core::idxread::ReadAt;
use mzlab_core::iteminfo::Facts;
use mzlab_core::mzmlhead::{Chrom, Mzml};
use mzlab_core::routes::Routes;

/// One sample of a file, open the way the page opens it: its routes, and the mzML (the file itself, or the shell the reader builds for a vendor sample).
pub(crate) struct Sample {
    pub name: String,
    /// The id of the sample read (`None` for an mzML, which holds one).
    pub sample: Option<u32>,
    /// `Format::id` of the reader (`mzml`, `thermo-raw`, ...), and (id, name, scans) of every sample the reader lists (none for an mzML).
    pub container: String,
    pub listing: Vec<(u32, String, usize)>,
    /// A line for stderr when the file has several samples and none was asked for.
    pub note: String,
    /// The precursor a window of product-ion scans is narrowed to (`--precursor`).
    pub precursor: Option<f64>,
    pub routes: Routes<File>,
    pub mzml: Mzml<Box<dyn ReadAt>>,
    pub chroms: Vec<Chrom>,
    /// Numpress: the shell decodes chromatograms but contains no optical spectra.
    pub optical: Option<Mzml<Box<dyn ReadAt>>>,
}

pub(crate) fn is_mzml(file: &Path) -> bool {
    file.to_string_lossy().to_lowercase().ends_with(".mzml")
}

pub(crate) fn io(e: std::io::Error) -> Error {
    Error::new("err.file.index").with("detail", e)
}

/// `f` with a scratch folder for the index, removed afterwards.
pub(crate) fn with_tmp<T>(tag: &str, f: impl FnOnce(&Path) -> Result<T>) -> Result<T> {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let k = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tmp = std::env::temp_dir().join(format!("mzlab-cli-{}-{tag}{k}", std::process::id()));
    let r = std::fs::create_dir_all(&tmp)
        .map_err(io)
        .and_then(|_| f(&tmp));
    let _ = std::fs::remove_dir_all(&tmp);
    r
}

/// The shell of a reader's sample with the reader behind it, so that `Scansioni` reads the peaks of a row from the reader (`ReadAt::reader`).
struct Shell {
    bytes: Vec<u8>,
    l: Box<dyn mzlab_core::readers::Reader>,
    k: usize,
}

impl ReadAt for Shell {
    fn read_at(&mut self, off: u64, buf: &mut [u8]) -> Result<()> {
        self.bytes.read_at(off, buf)
    }
    fn reader(&mut self) -> Option<(&mut dyn mzlab_core::readers::Reader, usize)> {
        Some((self.l.as_mut(), self.k))
    }
}

/// The shell of sample `k` of `l`, with the reader behind it.
pub(crate) fn shell_of(
    mut l: Box<dyn mzlab_core::readers::Reader>,
    k: usize,
) -> Result<Mzml<Box<dyn ReadAt>>> {
    let bytes = mzlab_core::readers_mzml::guscio(l.as_mut(), k)?;
    let size = bytes.len() as u64;
    Ok(Mzml::new(Box::new(Shell { bytes, l, k }), size))
}

/// The mzML of the sample read (the file itself, or the shell the reader builds for a vendor sample) and the position of that sample in `ids`.
pub(crate) fn open_mzml(
    file: &Path,
    l: Option<Box<dyn mzlab_core::readers::Reader>>,
    label: &str,
    ids: &[u32],
) -> Result<(Mzml<Box<dyn ReadAt>>, usize)> {
    let Some(mut l) = l else {
        let f = File::open(file).map_err(io)?;
        let size = f.metadata().map_err(io)?.len();
        return Ok((Mzml::new(Box::new(f), size), 0));
    };
    let k = crate::flow_set::sample_index(label, ids)?;
    // the chromatograms (SIM, SRM, UV) come from the mzML shell the site reads (`readers_mzml::guscio`)
    let mut shell = mzlab_core::readers_mzml::guscio(l.as_mut(), k)?;
    if is_mzml(file) {
        // Preserve the header in the shell itself: open_items computes Facts again.
        // Match guscio's polarity note after the arrays so their offsets stay valid.
        let (mut original, _) = open_mzml(file, None, label, ids)?;
        let cv = match original.header_polarity()?.as_str() {
            "negative" => r#" accession="MS:1000129""#,
            "positive" => r#" accession="MS:1000130""#,
            "mixed" => r#" accession="MS:1000130" accession="MS:1000129""#,
            _ => "",
        };
        if !cv.is_empty() {
            let at = shell.len().saturating_sub(b"</run>\n</mzML>\n".len());
            shell.splice(at..at, format!("<!-- scans:{cv} -->\n").bytes());
        }
    }
    let size = shell.len() as u64;
    // the rows of the index carry the scan number `k` of the reader: the peaks come from it, as the shell holds none
    Ok((Mzml::new(Box::new(Shell { bytes: shell, l, k }), size), k))
}

/// The stderr line of a file with several samples when none was asked for.
pub(crate) fn several_note(name: &str, ids: &[u32], k: usize) -> String {
    if ids.len() < 2 {
        return String::new();
    }
    let list = ids
        .iter()
        .map(|i| i.to_string())
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "note: {name} has {} samples (ids {list}): this is sample {}; --sample ID for another\n",
        ids.len(),
        ids[k]
    )
}

fn sample_routes(file: &Path, label: &str, tmp: &Path) -> Result<Routes<File>> {
    let idx = tmp.join("0.mzidx");
    crate::flow_pace::build_index_of(
        file,
        label,
        &idx,
        mzlab_core::budget_auto::native_index_budget(),
    )?;
    Ok(Routes::new(crate::open(&idx)?))
}

/// A file the reader opens is read once for its SHA-256 and SHA-1 together: the reader keeps the SHA-1 for the mzML header, the cache names its entry by the SHA-256.
fn taken_sha(file: &Path, plain_mzml: bool) -> Result<Option<String>> {
    // a file that is not there is named, whatever step would have met it first
    crate::flow_set::present(file)?;
    if plain_mzml {
        return Ok(None);
    }
    Ok(Some(crate::flow_set::digest_for(file, true)?.1))
}

/// `sample_routes` with the SHA-256 already taken (none: the cache hashes the file itself).
fn routes_taken(
    file: &Path,
    label: &str,
    tmp: &Path,
    taken: Option<String>,
) -> Result<Routes<File>> {
    match taken {
        Some(sha) => crate::idx_cache::with_taken(file, sha, || sample_routes(file, label, tmp)),
        None => sample_routes(file, label, tmp),
    }
}

/// Check isolation metadata in the same pass that finds the end of the scan data.
fn scan_bounds(routes: &Routes<File>, name: &str) -> (u64, String) {
    let (end, invalid) = routes
        .idx
        .scans
        .iter()
        .fold((0, 0_usize), |(end, n), scan| {
            (end.max(scan.end), n + usize::from(scan.invalid_isolation))
        });
    let mut note = String::new();
    if invalid > 0 {
        let warning = crate::error_text::notice_text(
            "warn.scan.invalidIsolation",
            vec![
                ("name".into(), name.into()),
                ("n".into(), invalid.to_string()),
            ],
        );
        note += &format!("warning: {warning}\n");
    }
    (end, note)
}

/// Sample `sample` of `file` (the first when `None`), its index built in `tmp`. An id the file does not have is `err.sample.unknown` (exit 5).
pub(crate) fn open_sample(file: &Path, sample: Option<u32>, tmp: &Path) -> Result<Sample> {
    let name = file
        .file_name()
        .map_or(String::new(), |n| n.to_string_lossy().into_owned());
    let mzml = is_mzml(file);
    let label = sample.map_or(String::new(), |id| format!("{name}@{id}"));
    // the sample is checked before its index is built: the ids of the file name the others
    // an mzML with MS-Numpress arrays is read through the registry's `mzml-numpress` reader (the core reads plain arrays only), shown as an mzML
    let plain_mzml = mzml && crate::flow_pace::reads_as_mzml(file);
    let taken = taken_sha(file, plain_mzml)?;
    let l = match plain_mzml {
        true => None,
        // its scans as its index has them
        false => Some(mzlab_core::readers_heavy::fitted(
            crate::lock_mass_opt::open_sample(
                crate::flow_set::file_set(file)?,
                &mzlab_core::readers::Limits::desktop(),
                sample,
            )?,
        )),
    };
    let ids: Vec<u32> = l
        .iter()
        .flat_map(|l| l.samples().iter().map(|s| s.id))
        .collect();
    let container = match mzml {
        true => "mzml",
        false => l.as_ref().map_or("mzml", |l| l.format().id()),
    }
    .to_string();
    let listing = l
        .iter()
        .filter(|_| !mzml)
        .flat_map(|l| {
            l.samples()
                .iter()
                .map(|s| (s.id, s.name.clone(), s.scansioni))
        })
        .collect();
    if let Some(id) = sample {
        mzlab_core::readers::selection::resolve(&ids, &[id])?;
    }
    let mut routes = routes_taken(file, &label, tmp, taken)?;
    let (end, warning) = scan_bounds(&routes, &name);
    let reads = l.is_some();
    let (mut m, k) = open_mzml(file, l, &label, &ids)?;
    let (mut chroms, mut facts) = traces_of(&routes, &mut m, end, mzml && reads)?;
    let optical = if mzml && reads {
        let (mut original, _) = open_mzml(file, None, &label, &ids)?;
        if !chroms.is_empty() {
            restore_headers(&mut chroms, original.chromatograms(0)?);
        }
        // The shell contains chromatograms but no spectrum arrays.
        facts.ims = mzlab_core::mzmlhead::mobility_kind(&mut original)?;
        Some(original)
    } else {
        None
    };
    routes.pon_cromatogrammi(&name, &chroms, &facts);
    if optical.is_some() {
        routes.idx.layout = mzlab_core::layout::Layout::from_shell(facts);
    }
    let mut note = if !mzml && sample.is_none() {
        several_note(&name, &ids, k)
    } else {
        String::new()
    };
    note += &warning;
    Ok(Sample {
        name,
        sample: if mzml { None } else { Some(ids[k]) },
        container,
        listing,
        note,
        precursor: None,
        routes,
        mzml: m,
        chroms,
        optical,
    })
}

/// The arguments of a command: its positional words, the options that take a value and the switches.
pub(crate) struct Parsed {
    pub pos: Vec<String>,
    vals: Vec<(String, String)>,
    flags: Vec<String>,
}

impl Parsed {
    pub fn get(&self, k: &str) -> Option<&str> {
        self.vals
            .iter()
            .rev()
            .find(|(n, _)| n == k)
            .map(|(_, v)| v.as_str())
    }
    /// Every value of a repeated option, in the order given.
    pub fn all(&self, k: &str) -> Vec<&str> {
        self.vals
            .iter()
            .filter(|(n, _)| n == k)
            .map(|(_, v)| v.as_str())
            .collect()
    }
    pub fn flag(&self, k: &str) -> bool {
        self.flags.iter().any(|f| f == k)
    }
    pub fn num(&self, k: &str) -> std::result::Result<Option<f64>, String> {
        self.get(k)
            .map(|v| {
                v.parse::<f64>()
                    .ok()
                    .filter(|x| x.is_finite())
                    .ok_or(format!("{k} needs a number"))
            })
            .transpose()
    }
    /// `--ms-level N`: 1 when absent.
    pub fn level(&self) -> std::result::Result<u8, String> {
        match self.get("--ms-level") {
            None => Ok(1),
            Some(v) => v
                .parse::<u8>()
                .ok()
                .filter(|l| *l >= 1)
                .ok_or("--ms-level needs 1, 2, ...".into()),
        }
    }
    /// `--rt A[,B]` in minutes.
    pub fn window(&self) -> std::result::Result<Option<(f64, f64)>, String> {
        let Some(v) = self.get("--rt") else {
            return Ok(None);
        };
        let num = |x: &str| {
            x.parse::<f64>()
                .ok()
                .filter(|x| x.is_finite())
                .ok_or("--rt needs minutes: A or A,B".to_string())
        };
        let (a, b) = v.split_once(',').unwrap_or((v, v));
        let (a, b) = (num(a)?, num(b)?);
        Ok(Some((a.min(b), a.max(b))))
    }
    /// `--sample ID`: one id, never for an mzML.
    pub fn sample(&self, file: &Path) -> std::result::Result<Option<u32>, String> {
        self.sample_of("--sample", file)
    }
    /// The sample id given by `key` (`--sample`, `--minus-sample`) for `file`.
    pub fn sample_of(&self, key: &str, file: &Path) -> std::result::Result<Option<u32>, String> {
        let Some(v) = self.get(key) else {
            return Ok(None);
        };
        if is_mzml(file) {
            return Err(format!(
                "{key} is for a file of several samples (.wiff, ...), an mzML holds one"
            ));
        }
        match crate::sample_select::parse(v)
            .map_err(|e| crate::error_text::human_error(&e))?
            .as_slice()
        {
            [one] => Ok(Some(*one)),
            _ => Err(format!("{key} takes one sample id here")),
        }
    }
    pub fn out(&self) -> Option<PathBuf> {
        self.get("--out").map(PathBuf::from)
    }
    /// `--format json|csv`: whether the answer is CSV.
    pub fn csv(&self) -> std::result::Result<bool, String> {
        match self.get("--format") {
            None | Some("json") => Ok(false),
            Some("csv") => Ok(true),
            Some(_) => Err("--format takes json or csv".into()),
        }
    }
}

/// The usage text of an unknown option; one that a sibling command spells otherwise (`--channel` of `raw scan`, `--id` here) names the right flag.
fn unknown_option(o: &str, valued: &[&str]) -> String {
    match o {
        "--channel" if valued.contains(&"--id") => {
            "unknown option --channel; this command names the channel with --id (the ids are listed by `mzlab-cli file channels FILE --json`)".into()
        }
        _ => format!("unknown option {o}"),
    }
}

/// `args` split by the options that take a value (`valued`) and the switches (`flags`); `Ok(None)` for `--help`. `--json` is always accepted.
pub(crate) fn parse(
    args: Vec<String>,
    valued: &[&str],
    flags: &[&str],
) -> std::result::Result<Option<Parsed>, String> {
    let mut p = Parsed {
        pos: Vec::new(),
        vals: Vec::new(),
        flags: Vec::new(),
    };
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--help" | "-h" => return Ok(None),
            "--json" => {}
            o if valued.contains(&o) => {
                let v = it.next().ok_or(format!("{o} needs a value"))?;
                p.vals.push((a, v));
            }
            o if flags.contains(&o) => p.flags.push(a),
            o if o.starts_with("--") => return Err(unknown_option(o, valued)),
            _ => p.pos.push(a),
        }
    }
    Ok(Some(p))
}

/// What `file channels` and `file method` ask: the file, its samples and where to write.
pub(crate) struct SampleRequest {
    pub file: PathBuf,
    pub sample: Option<Vec<u32>>,
    pub out: Option<PathBuf>,
    /// The `.sld` whose row of this run goes into the answer (`file method`).
    pub sequence: Option<PathBuf>,
}

/// The arguments of the two commands that read one file and answer per sample (`cmd` names the command in the messages; `json` accepts `--json`);
/// `Ok(None)` for `--help`.
pub(crate) fn sample_request(
    args: Vec<String>,
    cmd: &str,
    json: bool,
) -> std::result::Result<Option<SampleRequest>, String> {
    let (mut file, mut out, mut sample, mut sequence) = (None, None, None, None);
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--help" | "-h" => return Ok(None),
            "--json" if json => {}
            "--out" => out = Some(PathBuf::from(it.next().ok_or("--out needs a path")?)),
            "--sequence" if cmd == "method" => {
                sequence = Some(PathBuf::from(
                    it.next().ok_or("--sequence needs a .sld file")?,
                ))
            }
            "--sample" => {
                let v = it.next().ok_or("--sample needs a sample id or list")?;
                sample = Some(
                    crate::sample_select::parse(&v)
                        .map_err(|e| crate::error_text::human_error(&e))?,
                )
            }
            o if o.starts_with("--") => return Err(format!("unknown option {o}")),
            _ if file.is_none() => file = Some(PathBuf::from(a)),
            _ => return Err(format!("{cmd} takes one file")),
        }
    }
    if sample.is_some() && file.as_ref().is_some_and(|f| is_mzml(f)) {
        return Err(
            "--sample is for a file of several samples (.wiff, ...), an mzML holds one".into(),
        );
    }
    Ok(Some(SampleRequest {
        file: file.ok_or(format!("{cmd} needs a file"))?,
        sample,
        out,
        sequence,
    }))
}

#[path = "extract_text.rs"]
mod text;
pub(crate) use text::{array_body, jnum, jstr, pairs, points_csv, points_doc, tokens};
#[cfg(test)]
#[path = "extract_tests.rs"]
pub(crate) mod tests;

/// The chromatograms and the facts of a sample. The list of the index has the total trace of UV spectra too; a `shell` of an mzML has offsets of its own,
/// never shared through the layout.
fn traces_of<R: ReadAt, M: ReadAt>(
    routes: &Routes<R>,
    m: &mut Mzml<M>,
    end: u64,
    shell: bool,
) -> Result<(Vec<Chrom>, Facts)> {
    if shell {
        let v = m.chromatograms(end)?;
        let f = mzlab_core::iteminfo::facts_from(m, end, v.len() as i64, true)?;
        return Ok((v, f));
    }
    let l = &routes.idx.layout;
    let v = l.chromatograms(m, end)?.to_vec();
    let n = v.iter().filter(|c| !c.sums_spectra()).count();
    let f = l.facts(m, end, n as i64, true)?;
    Ok((v, f))
}

fn restore_headers(chroms: &mut [Chrom], original: Vec<Chrom>) {
    let by_id: std::collections::HashMap<_, _> = original.iter().map(|c| (&c.id, c)).collect();
    for c in chroms {
        if let Some(h) = by_id.get(&c.id) {
            c.ce = h.ce.or(c.ce);
            c.dwell = h.dwell.or(c.dwell);
        }
    }
}

#[test]
fn numpress_metadata_uses_original_energy_and_shell_offsets() {
    let id = String::from("SRM SIC Q1=100 Q3=50");
    let mut shell = [Chrom {
        id: id.clone(),
        start: 20,
        ..Chrom::default()
    }];
    restore_headers(
        &mut shell,
        vec![Chrom {
            id,
            start: 40,
            ce: Some(20.0),
            ..Chrom::default()
        }],
    );
    assert_eq!((shell[0].start, shell[0].ce), (20, Some(20.0)));
}
