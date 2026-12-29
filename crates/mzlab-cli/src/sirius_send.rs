//! Hands spectra to the SIRIUS 6 that is open on this computer, over its local REST service. The input is the text of a `.ms` file, the one mzLab already
//! writes for one spectrum and for a feature table, so nothing is chosen or changed here. mzLab only delivers: it starts no computation, and a search that
//! uses a server of SIRIUS is a click of the user inside SIRIUS. No account name or password is read, asked for or kept. The site cannot do this: SIRIUS
//! answers only to pages of the same computer (403 to every other origin), so there the `.ms` file stays the way.

use mzlab_core::error::{Error, Result};
use mzlab_core::json::{parse, Out, Value};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The project that is opened, or made, when SIRIUS has none or several open and the user names none.
pub const PROJECT: &str = "mzLab";
const TIMEOUT: Duration = Duration::from_secs(30);

/// One compound of a `.ms` text.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Compound {
    pub name: String,
    pub mz: f64,
    pub ion: String,
    pub rt_s: Option<f64>,
    pub ms1: Vec<(f64, f64)>,
    pub ms2: Vec<Ms2>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Ms2 {
    pub collision: Option<String>,
    pub peaks: Vec<(f64, f64)>,
}

/// What a `.ms` text holds: the compounds that can be sent, and the names of the ones that cannot (multiply charged, or with no MS2 peak).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Compounds {
    pub ready: Vec<Compound>,
    pub skipped: Vec<String>,
}

/// Which list of peaks the lines that follow belong to.
enum Block {
    None,
    Ms1,
    Ms2,
}

/// The compounds of a `.ms` text, in file order.
pub fn compounds(text: &str) -> Result<Compounds> {
    let mut all: Vec<Compound> = Vec::new();
    let mut out = Compounds::default();
    let mut block = Block::None;
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        let bad = || Error::new("err.sirius.ms").with("line", (n + 1).to_string());
        if let Some(name) = line.strip_prefix("# >compound ") {
            // mzLab leaves an ion that SIRIUS cannot read as a comment
            out.skipped.push(name.trim().to_string());
        } else if line.is_empty() || line.starts_with('#') {
        } else if let Some(field) = line.strip_prefix('>') {
            let (key, value) = field.split_once(' ').unwrap_or((field, ""));
            let value = value.trim();
            if key == "compound" {
                all.push(Compound {
                    name: value.to_string(),
                    ..Compound::default()
                });
                block = Block::None;
                continue;
            }
            let c = all.last_mut().ok_or_else(bad)?;
            block = match key {
                "parentmass" => {
                    c.mz = value.parse().map_err(|_| bad())?;
                    Block::None
                }
                "ionization" => {
                    c.ion = value.to_string();
                    Block::None
                }
                "rt" => {
                    c.rt_s = Some(value.trim_end_matches('s').parse().map_err(|_| bad())?);
                    Block::None
                }
                "ms1" => Block::Ms1,
                "ms2" | "collision" => {
                    c.ms2.push(Ms2 {
                        collision: (!value.is_empty()).then(|| value.to_string()),
                        peaks: Vec::new(),
                    });
                    Block::Ms2
                }
                _ => Block::None,
            };
        } else {
            let mut two = line.split_whitespace().map(str::parse::<f64>);
            let (Some(Ok(mz)), Some(Ok(it))) = (two.next(), two.next()) else {
                return Err(bad());
            };
            let c = all.last_mut().ok_or_else(bad)?;
            match block {
                Block::Ms1 => c.ms1.push((mz, it)),
                Block::Ms2 => c.ms2.last_mut().ok_or_else(bad)?.peaks.push((mz, it)),
                Block::None => return Err(bad()),
            }
        }
    }
    for mut c in all {
        c.ms2.retain(|s| !s.peaks.is_empty());
        if c.ms2.is_empty() || c.mz <= 0.0 {
            out.skipped.push(c.name);
        } else {
            out.ready.push(c);
        }
    }
    if out.ready.is_empty() {
        return Err(Error::new("err.sirius.empty"));
    }
    Ok(out)
}

fn spectrum(o: &mut Out, level: i64, peaks: &[(f64, f64)], c: &Compound, energy: Option<&str>) {
    o.raw("{\"msLevel\":").int(level);
    if level > 1 {
        o.raw(",\"precursorMz\":").num(c.mz);
    }
    if let Some(e) = energy {
        o.raw(",\"collisionEnergy\":").str(e);
    }
    o.raw(",\"cosineQuery\":false,\"peaks\":[");
    for (i, (mz, it)) in peaks.iter().enumerate() {
        o.raw(if i > 0 { ",{\"mz\":" } else { "{\"mz\":" }).num(*mz);
        o.raw(",\"intensity\":").num(*it).raw("}");
    }
    o.raw("]}");
}

/// The body of `POST /api/projects/{id}/aligned-features`: one `FeatureImport` per compound, whose external id is the name mzLab gave it.
pub fn body(list: &[Compound]) -> String {
    let mut o = Out::default();
    o.raw("[");
    for (i, c) in list.iter().enumerate() {
        o.raw(if i > 0 { ",{\"name\":" } else { "{\"name\":" });
        o.str(&c.name).raw(",\"externalFeatureId\":").str(&c.name);
        o.raw(",\"ionMass\":").num(c.mz);
        o.raw(",\"charge\":");
        o.int(if c.ion.ends_with('-') { -1 } else { 1 });
        if !c.ion.is_empty() {
            o.raw(",\"detectedAdducts\":[").str(&c.ion).raw("]");
        }
        if let Some(rt) = c.rt_s {
            for k in ["rtStartSeconds", "rtEndSeconds", "rtApexSeconds"] {
                o.raw(",").str(k).raw(":").num(rt);
            }
        }
        if !c.ms1.is_empty() {
            o.raw(",\"mergedMs1\":");
            spectrum(&mut o, 1, &c.ms1, c, None);
        }
        o.raw(",\"ms2Spectra\":[");
        for (k, s) in c.ms2.iter().enumerate() {
            o.raw(if k > 0 { "," } else { "" });
            spectrum(&mut o, 2, &s.peaks, c, s.collision.as_deref());
        }
        o.raw("]}");
    }
    o.raw("]");
    o.0
}

/// The file where a running SIRIUS 6 writes the port of its service.
pub fn port_file() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))?;
    Some(Path::new(&home).join(".sirius").join("sirius-6.port"))
}

/// The service of the SIRIUS that is open on this computer.
pub struct Service {
    base: String,
    agent: ureq::Agent,
}

/// An answer that is not a success.
enum Refusal {
    Closed,
    Status(u16, String),
}

impl Service {
    /// The service on `port`, else on the port the file names. A file left by a SIRIUS that was closed is found out by `ready`.
    pub fn find(port: Option<u16>, file: Option<&Path>) -> Result<Service> {
        let port = port.or_else(|| {
            let text = std::fs::read_to_string(file?).ok()?;
            text.trim().parse().ok()
        });
        let port = port.ok_or_else(|| Error::new("err.sirius.closed"))?;
        let base = format!("http://127.0.0.1:{port}/api");
        Ok(Service {
            // never through a proxy, never to another address: the spectra stay on this computer
            agent: crate::network::agent(&base)
                .timeout_connect(Duration::from_secs(3))
                .timeout(TIMEOUT)
                .redirects(0)
                .build(),
            base,
        })
    }

    fn call(
        &self,
        verb: &str,
        path: &str,
        body: Option<&str>,
    ) -> std::result::Result<String, Refusal> {
        let r = self.agent.request(verb, &format!("{}{path}", self.base));
        let sent = match body {
            Some(b) => r.set("Content-Type", "application/json").send_string(b),
            None => r.call(),
        };
        match sent {
            Ok(a) => a.into_string().map_err(|_| Refusal::Closed),
            Err(ureq::Error::Status(code, a)) => {
                Err(Refusal::Status(code, a.into_string().unwrap_or_default()))
            }
            Err(ureq::Error::Transport(_)) => Err(Refusal::Closed),
        }
    }

    pub(super) fn json(&self, verb: &str, path: &str, body: Option<&str>) -> Result<Value> {
        let text = self.call(verb, path, body).map_err(|r| match r {
            Refusal::Closed => Error::new("err.sirius.closed"),
            Refusal::Status(401 | 403, _) => Error::new("err.sirius.api"),
            Refusal::Status(code, text) => Error::new("err.sirius.refused")
                .with("status", code.to_string())
                .with("detail", detail(&text)),
        })?;
        parse(text.as_bytes()).map_err(|_| Error::new("err.sirius.other"))
    }

    /// The version of a SIRIUS that can take spectra; else the error that says what is missing: open it, log in to it, or an account with the API.
    pub fn ready(&self) -> Result<String> {
        let info = self.json("GET", "/info", None)?;
        let version = info.get("siriusVersion").and_then(Value::str);
        let version = version.ok_or_else(|| Error::new("err.sirius.other"))?;
        if self.json("GET", "/account/isLoggedIn", None)?.bool() != Some(true) {
            return Err(Error::new("err.sirius.login"));
        }
        // an account that says nothing about the API is let through: the project routes have the last word
        let account = self.json("GET", "/account/", None);
        if account.is_ok_and(|a| api_allowed(&a) == Some(false)) {
            return Err(Error::new("err.sirius.api"));
        }
        Ok(version.to_string())
    }

    /// The names of the open projects.
    pub fn projects(&self) -> Result<Vec<String>> {
        let v = self.json("GET", "/projects", None)?;
        let name = |p: &Value| p.get("projectId").and_then(Value::str).map(str::to_string);
        Ok(v.arr().iter().filter_map(name).collect())
    }

    /// The project the features go to: the one asked for, else the only one open, else `PROJECT`. One that is not open is opened, or made.
    fn project(&self, asked: Option<&str>) -> Result<String> {
        let open = self.projects()?;
        let name = match (asked, open.as_slice()) {
            (Some(n), _) => n,
            (None, [only]) => only,
            (None, _) => PROJECT,
        };
        if !open.iter().any(|p| p == name) {
            let path = format!("/projects/{name}");
            if self.json("PUT", &path, None).is_err() {
                self.json("POST", &path, None)?;
            }
        }
        Ok(name.to_string())
    }

    /// Adds the compounds to a project. With `show`, SIRIUS brings its window to the front.
    pub fn send(&self, list: Compounds, project: Option<&str>, show: bool) -> Result<Sent> {
        if project.is_some_and(|p| !plain(p)) {
            return Err(Error::new("err.sirius.project"));
        }
        let version = self.ready()?;
        let project = self.project(project)?;
        let path = format!("/projects/{project}/aligned-features");
        let made = self.json("POST", &path, Some(&body(&list.ready)))?;
        if show {
            // the features are in the project: a window that does not open is not a failure of the delivery
            let _ = self.call("POST", &format!("/projects/{project}/gui"), None);
        }
        let text = |f: &Value, k: &str| f.get(k).and_then(Value::str).map(str::to_string);
        let mut features = Vec::new();
        for (f, c) in made.arr().iter().zip(&list.ready) {
            let name = text(f, "externalFeatureId").unwrap_or_else(|| c.name.clone());
            features.push((name, text(f, "alignedFeatureId").unwrap_or_default()));
        }
        if features.len() != list.ready.len() {
            return Err(Error::new("err.sirius.count")
                .with("sent", list.ready.len().to_string())
                .with("kept", features.len().to_string()));
        }
        Ok(Sent {
            version,
            project,
            features,
            skipped: list.skipped,
        })
    }
}

/// The button of the app: the text of a `.ms` file to the open SIRIUS, whose window comes to the front; the `sirius-send/1` document.
pub fn deliver(ms: &str) -> Result<String> {
    let list = compounds(ms)?;
    let service = Service::find(None, port_file().as_deref())?;
    Ok(service.send(list, None, true)?.json())
}

/// Whether the active subscription of an account gives access to the API; `None` when the answer does not say.
fn api_allowed(account: &Value) -> Option<bool> {
    let active = account.get("activeSubscriptionId").and_then(Value::str)?;
    let all = account.get("subscriptions")?.arr();
    let one = all
        .iter()
        .find(|s| s.get("sid").and_then(Value::str) == Some(active))?;
    one.get("allowedFeatures")?.get("api")?.bool()
}

/// The reason in an error answer of SIRIUS (`detail` or `message` of its JSON), cut short.
fn detail(text: &str) -> String {
    let v = parse(text.as_bytes()).ok();
    let field = |k: &str| v.as_ref()?.get(k)?.str().map(str::to_string);
    let full = field("detail").or_else(|| field("message"));
    full.unwrap_or_default().chars().take(200).collect()
}

/// A project name SIRIUS accepts; it is a part of the address.
pub(crate) fn plain(name: &str) -> bool {
    let ok = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b == b'-';
    !name.is_empty() && name.bytes().all(ok)
}

/// What was delivered: the name of each compound with the id SIRIUS gave it.
#[derive(Debug, Clone, PartialEq)]
pub struct Sent {
    pub version: String,
    pub project: String,
    pub features: Vec<(String, String)>,
    pub skipped: Vec<String>,
}

impl Sent {
    /// The `sirius-send/1` document.
    pub fn json(&self) -> String {
        let mut o = Out::default();
        o.raw("{\"schema\":\"sirius-send/1\",\"sirius\":")
            .str(&self.version);
        o.raw(",\"project\":").str(&self.project);
        o.raw(",\"features\":[");
        for (i, (name, id)) in self.features.iter().enumerate() {
            o.raw(if i > 0 { ",{\"name\":" } else { "{\"name\":" })
                .str(name);
            o.raw(",\"feature_id\":").str(id).raw("}");
        }
        names(&mut o, "],\"skipped\":[", &self.skipped);
        o.0
    }
}

/// The `sirius-send/1` document of a dry run: what a delivery would add, with the counts of the peaks and never the peaks.
pub fn plan_json(list: &Compounds) -> String {
    let mut o = Out::default();
    o.raw("{\"schema\":\"sirius-send/1\",\"dry_run\":true,\"features\":[");
    for (i, c) in list.ready.iter().enumerate() {
        o.raw(if i > 0 { ",{\"name\":" } else { "{\"name\":" })
            .str(&c.name);
        o.raw(",\"mz\":").num(c.mz).raw(",\"ion\":").str(&c.ion);
        o.raw(",\"ms1_peaks\":").int(c.ms1.len() as i64);
        o.raw(",\"ms2_spectra\":").int(c.ms2.len() as i64);
        let peaks: usize = c.ms2.iter().map(|s| s.peaks.len()).sum();
        o.raw(",\"ms2_peaks\":").int(peaks as i64).raw("}");
    }
    names(&mut o, "],\"skipped\":[", &list.skipped);
    o.0
}

/// `head`, the quoted names and the end of the document.
fn names(o: &mut Out, head: &str, list: &[String]) {
    o.raw(head);
    for (i, name) in list.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" }).str(name);
    }
    o.raw("]}");
}

/// The `sirius-status/1` document of a SIRIUS that is ready.
pub fn status_json(version: &str, projects: &[String]) -> String {
    let mut o = Out::default();
    o.raw("{\"schema\":\"sirius-status/1\",\"sirius\":")
        .str(version);
    names(&mut o, ",\"projects\":[", projects);
    o.0
}

#[cfg(test)]
#[path = "sirius_send_tests.rs"]
pub(super) mod tests;
