//! What goes into the archive of a run folder: the run's own files, every plan input as indexed mzML (converted, given an index, or kept as it is),
//! the feature tables as CSV and mzTab-M and the JSON schemas; each thing left out with its reason. The ZIP, the README and the hashes are
//! `archive_cmd.rs`; nothing here writes outside the work folder.

use std::path::{Path, PathBuf};

use mzlab_core::json::Value;

/// Where the bytes of a member come from.
pub(crate) enum Body {
    File(PathBuf),
    Mem(Vec<u8>),
}

/// One file of the archive; `size` is None only in a dry run, for a file not made yet.
pub(crate) struct Member {
    pub path: String,
    pub kind: &'static str,
    pub body: Body,
    pub size: Option<u64>,
    pub from: Option<String>,
    pub note: Option<&'static str>,
}

/// Something the archive does not hold, and why (`reason` is a stable code).
pub(crate) struct Left {
    pub path: String,
    pub reason: &'static str,
    pub detail: String,
}

/// A left-out thing that makes the archive partial (exit 1): a lost input or table, not a working folder of the run.
pub(crate) fn partial(l: &Left) -> bool {
    l.reason.starts_with("input.") || l.reason.starts_with("table.")
}

pub(crate) struct Gather<'a> {
    pub dir: &'a Path,
    pub ins: Vec<PathBuf>,
    pub work: PathBuf,
    pub skip: Option<PathBuf>,
    pub dry: bool,
    pub vendor: bool,
    pub members: Vec<Member>,
    pub left: Vec<Left>,
    pub log: String,
}

fn file(path: String, kind: &'static str, p: PathBuf) -> Member {
    let size = std::fs::metadata(&p).ok().map(|m| m.len());
    Member {
        path,
        kind,
        body: Body::File(p),
        size,
        from: None,
        note: None,
    }
}

fn ext_is(p: &Path, e: &str) -> bool {
    p.extension().is_some_and(|x| x.eq_ignore_ascii_case(e))
}

impl Gather<'_> {
    pub(crate) fn leave(&mut self, path: String, reason: &'static str, detail: impl ToString) {
        let detail = detail.to_string();
        self.log += &format!("left out {path}: {reason} ({detail})\n");
        self.left.push(Left {
            path,
            reason,
            detail,
        });
    }

    /// The regular files at the top of the run folder, by name; folders (the step cache) and hidden or temporary files are named as left out.
    pub fn run_files(&mut self) -> Result<Vec<PathBuf>, String> {
        let rd = std::fs::read_dir(self.dir).map_err(|e| format!("{}: {e}", self.dir.display()))?;
        let mut all: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
        all.sort();
        let mut kept = Vec::new();
        for p in all {
            let name = p
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            let path = format!("run/{name}");
            if self
                .skip
                .as_ref()
                .is_some_and(|s| p.canonicalize().is_ok_and(|c| &c == s))
            {
                self.log += &format!("skipped {path}: it is the archive being written\n");
            } else if name.starts_with('.') || name.ends_with(".part") {
                self.leave(path, "run.temporary", "a hidden or unfinished file");
            } else if p.is_dir() {
                self.leave(
                    path,
                    "run.folder",
                    "a working folder of the run, made again by a new run",
                );
            } else if p.is_file() {
                kept.push(p.clone());
                self.members.push(file(path, "run", p));
            }
        }
        Ok(kept)
    }

    /// The file or folder of a plan input: in the `--in` paths, else beside the run folder.
    fn locate(&self, name: &str) -> Vec<PathBuf> {
        let parent = self.dir.parent().map(Path::to_path_buf).unwrap_or_default();
        let places = if self.ins.is_empty() {
            vec![parent]
        } else {
            self.ins.clone()
        };
        let mut hits: Vec<PathBuf> = Vec::new();
        for p in places {
            if let Some(h) = crate::flow_set::given(&p, name).filter(|h| !hits.contains(h)) {
                hits.push(h);
            }
        }
        hits
    }

    /// Every input of the plan once (the samples `NAME@ID` of one dataset are one file); answers the samples file of the plan, if one was found.
    pub fn inputs(&mut self, plan: &Value) -> Option<PathBuf> {
        let mut seen: Vec<String> = Vec::new();
        let mut samples = None;
        for f in plan.get("inputs").map_or(&[][..], Value::arr) {
            let field = |k| f.get(k).and_then(Value::str).unwrap_or("").to_string();
            let name = crate::flow_set::dataset_name(&field("name")).to_string();
            if name.is_empty() || seen.contains(&name) {
                continue;
            }
            seen.push(name.clone());
            let path = format!("inputs/{name}");
            let hits = self.locate(&name);
            let [p] = &hits[..] else {
                let (reason, detail) = if hits.is_empty() {
                    (
                        "input.missing",
                        "not found; pass its file or folder with --in".to_string(),
                    )
                } else {
                    for h in &hits {
                        self.log += &format!("note: {name} found at {}\n", h.display());
                    }
                    (
                        "input.twice",
                        format!(
                            "found {} times; pass the one the run read with --in",
                            hits.len()
                        ),
                    )
                };
                self.leave(path, reason, detail);
                continue;
            };
            let want = field("sha256");
            match crate::flow_set::digest_for(p, false) {
                Ok((_, sha))
                    if crate::flow_set::kept_sha(p, &field("name"), &want, &sha).is_some() => {}
                Ok((_, sha)) => {
                    self.leave(
                        path,
                        "input.sha256",
                        format!("the file found has SHA-256 {sha}, the run read {want}"),
                    );
                    continue;
                }
                Err(e) => {
                    self.leave(path, "input.unreadable", e.key);
                    continue;
                }
            }
            if field("type") == "samples" {
                samples = Some(p.clone());
            }
            self.input(&name, p.clone());
        }
        samples
    }

    fn input(&mut self, name: &str, p: PathBuf) {
        let path = format!("inputs/{name}");
        let scan = p.is_dir()
            || mzlab_lettori::found_in_folders()
                .iter()
                .any(|e| name.to_ascii_lowercase().ends_with(e));
        if p.is_file() && name.to_ascii_lowercase().ends_with(".mzml.gz") {
            self.gz(name, p);
        } else if p.is_file() && crate::extract::is_mzml(&p) {
            self.mzml(name, path, p);
        } else if scan {
            if self.vendor {
                self.originals(name, &p);
            }
            self.convert(name, p);
        } else {
            let mut m = file(path, "input", p);
            m.from = Some(name.to_string());
            m.note = Some("kept as it is");
            self.members.push(m);
        }
    }

    /// An mzML input: kept as it is when its index is right, else written again with an index (`mzmlwrite::reindex`, the `<mzML>` element unchanged).
    pub(crate) fn mzml(&mut self, name: &str, path: String, p: PathBuf) {
        let good = std::fs::File::open(&p)
            .ok()
            .and_then(|f| mzlab_core::mzml_validate::validate(f).ok())
            .is_some_and(|r| r.indexed && r.is_valid());
        let mut m = file(path.clone(), "input", p.clone());
        m.from = Some(name.to_string());
        if good {
            m.note = Some("indexed mzML, kept as it is");
            self.members.push(m);
            return;
        }
        m.note = Some("index added by mzLab, the mzML element unchanged");
        if self.dry {
            m.size = None;
            self.members.push(m);
            return;
        }
        let to = self.work.join(format!("idx-{}", self.members.len()));
        match reindex(&p, &to) {
            Ok(size) => {
                (m.body, m.size) = (Body::File(to), Some(size));
                self.log += &format!(
                    "note: {path}: the input had no valid index; written again with one\n"
                );
            }
            Err(e) => {
                // the input itself is kept: losing it would be worse than an mzML without an index
                m.note = Some("kept as it is: no index could be added");
                self.leave(format!("{path} (indexed)"), "input.index", e);
            }
        }
        self.members.push(m);
    }

    /// A vendor file or folder: indexed mzML from the one converter (`file convert`, its default settings); several samples give several files.
    fn convert(&mut self, name: &str, p: PathBuf) {
        let base = format!("inputs/{name}");
        if self.dry {
            self.members.push(Member {
                path: format!("{base}.mzML"),
                kind: "input",
                body: Body::Mem(Vec::new()),
                size: None,
                from: Some(name.to_string()),
                note: Some("converted to indexed mzML by mzLab"),
            });
            return;
        }
        let out = self.work.join(format!("conv-{}", self.members.len()));
        let args: Vec<String> = [
            "file",
            "convert",
            &p.to_string_lossy(),
            "--out",
            &out.to_string_lossy(),
        ]
        .map(str::to_string)
        .to_vec();
        let o = crate::execute(&args);
        self.log += &o.stderr;
        let mut made: Vec<PathBuf> = std::fs::read_dir(&out)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|q| q.is_file() && ext_is(q, "mzML"))
            .collect();
        made.sort();
        if o.code != 0 || made.is_empty() {
            // the converter's own words are in the log above; the archive names no path of this machine
            let why = format!(
                "file convert ended with exit {} and wrote {} mzML",
                o.code,
                made.len()
            );
            self.leave(format!("{base}.mzML"), "input.convert", why);
            return;
        }
        let one = made.len() == 1;
        for q in made {
            let leaf = q
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            let path = if one {
                format!("{base}.mzML")
            } else {
                format!("{base}/{leaf}")
            };
            let mut m = file(path, "input", q);
            m.from = Some(name.to_string());
            m.note = Some("converted to indexed mzML by mzLab");
            self.members.push(m);
        }
    }

    /// Each feature table of the run (`*.mzfeat`) as the page's CSV and mzTab-M (`flow_export::export_file`), with the plan's samples file.
    pub fn tables(&mut self, run: &[PathBuf], samples: Option<&Path>) {
        let idx: Vec<PathBuf> = run.iter().filter(|p| ext_is(p, "mzidx")).cloned().collect();
        let given = samples.and_then(|p| std::fs::read(p).ok());
        if given.is_none() {
            self.log += "note: the plan has no samples file: the roles of the tables are proposed from the file names, as the page does\n";
        }
        for t in run.iter().filter(|p| ext_is(p, "mzfeat")) {
            let stem = t
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            // a list of ions to look for (`tp.suspects`) has no files, so no areas to export: it is whole in `run/`
            if std::fs::read(t).is_ok_and(|b| no_files(&b)) {
                let path = format!("run/{stem}.mzfeat");
                for m in self.members.iter_mut().filter(|m| m.path == path) {
                    m.note = Some("a list of ions to look for, without areas");
                }
                continue;
            }
            for (kind, ext) in [("full", "csv"), ("mztab", "mzTab")] {
                let path = format!("tables/{stem}.{ext}");
                let from = Some(format!("run/{stem}.mzfeat"));
                if self.dry {
                    let body = Body::Mem(Vec::new());
                    self.members.push(Member {
                        path,
                        kind: "table",
                        body,
                        size: None,
                        from,
                        note: None,
                    });
                    continue;
                }
                let out = self.work.join(format!("{stem}.{ext}"));
                let made = std::fs::read(t).map_err(|e| e.to_string()).and_then(|b| {
                    let roles = given
                        .clone()
                        .map_or_else(|| proposed(&b), Ok)
                        .map_err(|e| e.to_string())?;
                    crate::flow_export::export_file(&b, &roles, kind, &idx, "", &out)
                        .map_err(|e| e.to_string())
                });
                match made {
                    Ok((size, _)) => self.members.push(Member {
                        path,
                        kind: "table",
                        body: Body::File(out),
                        size: Some(size),
                        from,
                        note: None,
                    }),
                    Err(e) => self.leave(path, "table.export", e),
                }
            }
        }
    }

    /// Every JSON schema the program knows (`mzlab-cli schema --list`): the key to each saved format.
    pub fn schemas(&mut self) {
        for (name, text) in crate::schema_cmd::FILES {
            self.members.push(Member {
                path: format!("schemas/{name}"),
                kind: "schema",
                size: Some(text.len() as u64),
                body: Body::Mem(text.as_bytes().to_vec()),
                from: None,
                note: None,
            });
        }
    }
}

/// Whether a table reads well and holds no data file.
fn no_files(table: &[u8]) -> bool {
    mzlab_feat::store::table_names(&mut mzlab_feat::store::Slice(table), table.len() as u64)
        .is_ok_and(|n| n.is_empty())
}

/// The `samples/1` the page proposes for the files of a table, when the plan names none.
fn proposed(table: &[u8]) -> mzlab_core::Result<Vec<u8>> {
    let names =
        mzlab_feat::store::table_names(&mut mzlab_feat::store::Slice(table), table.len() as u64)?;
    let files: Vec<_> = names
        .into_iter()
        .map(|n| (n, String::new(), String::new()))
        .collect();
    Ok(mzlab_core::samples::to_json(&mzlab_core::samples::propose(&files)).into_bytes())
}

/// `p` written to `to` with an index, checked like every mzML the program writes; answers its size.
fn reindex(p: &Path, to: &Path) -> Result<u64, String> {
    let src = std::fs::File::open(p).map_err(|e| {
        crate::error_text::human_error(&crate::error_text::unread(&p.display().to_string(), &e))
    })?;
    let part = crate::flow_out::lock::part_of(to);
    let made = (|| {
        let mut w = std::io::BufWriter::new(
            std::fs::File::create(&part).map_err(|e| crate::emit::output_error(to, e))?,
        );
        mzlab_core::mzmlwrite::reindex::plain_to_indexed(src, &mut w)?;
        std::io::Write::flush(&mut w).map_err(|e| crate::emit::output_error(to, e))?;
        drop(w);
        let f = std::fs::File::open(&part).map_err(|e| crate::emit::output_error(to, e))?;
        mzlab_core::mzml_validate::check_written(f)?;
        std::fs::metadata(&part)
            .map(|m| m.len())
            .map_err(|e| crate::emit::output_error(to, e))
    })();
    crate::flow_out::lock::finish_part(&part, to, made)
        .map_err(|e| crate::error_text::human_error(&e))
}
