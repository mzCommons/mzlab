//! The assistant in the app: the routes `llm/*`. The key lives in `llm-chiavi.json` (mode 0600) and only this file reads it; `llm/send` opens the
//! request with `ureq` on a thread and `llm/poll` hands the normalized events to the page, like `flow/progress` does for a plan. The demo provider
//! (`mzlab-demo`, mzLab's proxy) needs no key: it gets the demo catalog and, at `llm/send`, the proxy host and session of the page; its stored «key» is
//! the owner passphrase (`x-mzlab-owner`), and `llm/poll` hands over the spend the proxy reports (`x-mzlab-spend`).

use std::collections::HashMap;
use std::io::Read;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use mzlab_core::{Error, Result};
use mzlab_llm::assist::DEMO_PROVIDER;
use mzlab_llm::conv::Conversation;
use mzlab_llm::event::Event;
use mzlab_llm::provider::{self, demo, Provider, Request, Stream, ToolMode};
use mzlab_llm::tools::{catalog, demo_catalog, Tool, UI_TOOLS};
use serde_json::{json, Value};

use crate::engine::State;
use crate::rpc::{text, Answer};

const KEYS_FILE: &str = "llm-chiavi.json";
/// The one constant of the proxy host, the same file the site reads (`PROXY_HOST` of `llm/proxy-host.js`): the page does not choose where the demo's owner passphrase goes.
const PROXY_HOST_JS: &str = include_str!("../../../mzlab/web/llm/proxy-host.js");

/// `PROXY_HOST` of `proxy-host.js` when it is a checked host, else "" (nothing of the demo leaves).
pub(crate) fn proxy_host() -> &'static str {
    PROXY_HOST_JS
        .lines()
        .find_map(|l| {
            l.strip_prefix("export const PROXY_HOST = \"")?
                .strip_suffix("\";")
        })
        .filter(|h| demo::host_ok(h))
        .unwrap_or("")
}

impl State {
    fn keys_path(&self) -> Result<PathBuf> {
        Ok(self
            .store
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .data_dir()?
            .join(KEYS_FILE))
    }

    /// `llm/providers`, `llm/request`, `llm/send`, `llm/poll`, `llm/abort`, `llm/key/set`, `llm/key/forget`: see `docs/agenti/llm.md`.
    pub(crate) fn op_llm(&self, op: &str, p: &Value) -> Result<Answer> {
        let s = |k: &str| p[k].as_str().unwrap_or("");
        match op {
            "llm/providers" => {
                let keys = read_keys(&self.keys_path()?);
                let has: HashMap<String, bool> = provider::builtin()
                    .iter()
                    .map(|x| (x.id.clone(), keys.contains_key(&x.id)))
                    .collect();
                text(json!({ "providers": provider::BUILTIN_JSON, "has_key": has }).to_string())
            }
            "llm/request" => text(build(s("conv"))?.2.to_json()),
            "llm/send" => self.llm_send(p, proxy_host()),
            "llm/poll" => poll(s("id")),
            "llm/abort" => {
                if let Ok(id) = s("id").parse::<u64>() {
                    with_jobs(|_, m| {
                        if let Some(j) = m.get(&id) {
                            j.abort.store(true, Ordering::Relaxed);
                        }
                    });
                }
                text("{}")
            }
            "llm/key/set" | "llm/key/forget" => key_route(&self.keys_path()?, op, p),
            _ => Err(Error::new("rpc.unknown")),
        }
    }

    /// `llm/send`. `proxy_host` is the host of mzLab's proxy as the binary knows it (`proxy_host()`); the page's own `proxy_host` field is never read.
    pub(crate) fn llm_send(&self, p: &Value, proxy_host: &str) -> Result<Answer> {
        let s = |k: &str| p[k].as_str().unwrap_or("");
        // a call of a subagent comes as a request already built by Rust (`request`) and has no tool call to read from the text
        let (prov, prompted, req) = match p["request"].as_str() {
            Some(r) => {
                let prov = find(s("provider"))?;
                let v = mzlab_core::json::parse(r.as_bytes())?;
                // only the body is the page's: URL, headers and key slot are the provider's own (`pin::page_request`)
                let req = provider::pin::page_request(&prov, provider::Request::from_value(&v)?)?;
                (prov, false, req)
            }
            None => {
                let (prov, conv, req) = build(s("conv"))?;
                let prompted = prov
                    .model(&conv.model)
                    .is_some_and(|m| m.tools == ToolMode::Prompted);
                (prov, prompted, req)
            }
        };
        // the key only goes where the provider lives: a request the page hands over is checked against the provider's own origin
        if !demo::url_belongs(&prov, &req.url, proxy_host) {
            return Err(err("err.llm.network", "reason", "url"));
        }
        // the demo provider: the host of `llm/proxy-host.js` and the session of the panel, as in the site (`demo_send` of the .wasm); the owner
        // passphrase is the stored «key» of the demo, read only here (the page never holds it)
        let key = read_keys(&self.keys_path()?).remove(&prov.id);
        let owner = match &key {
            Some(k) if prov.id == DEMO_PROVIDER => k.as_str(),
            _ => "",
        };
        let req = demo::for_send(&prov, req, proxy_host, s("session"), owner)?;
        // and again as it leaves: the proxy host has replaced the placeholder, the origin must still be the provider's
        if !demo::url_belongs(&prov, &req.url, proxy_host) {
            return Err(err("err.llm.network", "reason", "url"));
        }
        let abort = Arc::new(AtomicBool::new(false));
        let id = with_jobs(|n, m| {
            *n += 1;
            m.insert(
                *n,
                Job {
                    abort: abort.clone(),
                    ..Job::default()
                },
            );
            *n
        });
        std::thread::spawn(move || run(id, prov, prompted, req, key, abort));
        text(json!({ "id": id.to_string() }).to_string())
    }
}

/// `llm/poll`: the events so far, whether the job is over, and the spend the proxy reported (`demo::spend_json`, "" when none).
fn poll(id: &str) -> Result<Answer> {
    let id: u64 = id
        .parse()
        .map_err(|_| err("err.llm.conversation", "field", "id"))?;
    let (events, done, spend) = with_jobs(|_, m| match m.get_mut(&id) {
        Some(j) => {
            let ev = std::mem::take(&mut j.events);
            let spend = std::mem::take(&mut j.spend);
            let done = j.done;
            if done {
                m.remove(&id);
            }
            (ev, done, spend)
        }
        None => (Vec::new(), true, String::new()),
    });
    text(json!({ "events": events, "done": done, "spend": spend }).to_string())
}

/// Keeps the spend of the demo session from the headers of a 2xx answer of the proxy.
fn keep_spend(id: u64, resp: &ureq::Response) {
    let Some(v) = resp
        .header("x-mzlab-spend")
        .and_then(|h| demo::spend_json(h, resp.header("x-mzlab-soft").is_some()))
    else {
        return;
    };
    with_jobs(|_, m| {
        if let Some(j) = m.get_mut(&id) {
            j.spend = v;
        }
    });
}

#[derive(Default)]
struct Job {
    events: Vec<String>,
    done: bool,
    /// `demo::spend_json` of the last answer of the proxy, "" when it reported none
    spend: String,
    abort: Arc<AtomicBool>,
}

static JOBS: Mutex<Option<(u64, HashMap<u64, Job>)>> = Mutex::new(None);

fn with_jobs<R>(f: impl FnOnce(&mut u64, &mut HashMap<u64, Job>) -> R) -> R {
    let mut g = JOBS.lock().unwrap_or_else(|e| e.into_inner());
    let (n, m) = g.get_or_insert_with(|| (0, HashMap::new()));
    f(n, m)
}

fn err(key: &'static str, name: &'static str, v: &str) -> Error {
    Error::new(key).with(name, v)
}

fn read_keys(path: &PathBuf) -> HashMap<String, String> {
    std::fs::read(path)
        .ok()
        .and_then(|b| serde_json::from_slice::<HashMap<String, String>>(&b).ok())
        .unwrap_or_default()
}

fn write_keys(path: &PathBuf, keys: &HashMap<String, String>) -> Result<()> {
    let body = serde_json::to_vec(keys).map_err(|_| err("err.llm.network", "reason", "keys"))?;
    let tmp = path.with_extension("tmp");
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&tmp);
        if let Ok(f) = f.as_mut() {
            f.write_all(&body)
                .map_err(|_| err("err.llm.network", "reason", "keys"))?;
        } else {
            return Err(err("err.llm.network", "reason", "keys"));
        }
    }
    #[cfg(not(unix))]
    std::fs::write(&tmp, &body).map_err(|_| err("err.llm.network", "reason", "keys"))?;
    std::fs::rename(&tmp, path).map_err(|_| err("err.llm.network", "reason", "keys"))
}

fn find(id: &str) -> Result<Provider> {
    provider::builtin()
        .into_iter()
        .find(|p| p.id == id)
        .ok_or_else(|| err("err.llm.conversation", "field", "provider"))
}

/// The catalog of a provider: the demo gets only `DEMO_TOOLS` (the proxy refuses any other catalog).
fn tools(provider: &str) -> Vec<Tool> {
    let make = if provider == DEMO_PROVIDER {
        demo_catalog
    } else {
        catalog
    };
    make(
        &mzlab_cli::flow::steps(),
        UI_TOOLS,
        &mzlab_cli::flow::executable,
    )
}

fn build(conv: &str) -> Result<(Provider, Conversation, Request)> {
    let c = Conversation::parse(conv)?;
    let p = find(&c.provider)?;
    let r = provider::request(&p, &c, &tools(&p.id))?;
    Ok((p, c, r))
}

fn line(e: &Event) -> String {
    e.to_json()
}

fn push_events(id: u64, evs: &[Event]) {
    if evs.is_empty() {
        return;
    }
    with_jobs(|_, m| {
        if let Some(j) = m.get_mut(&id) {
            j.events.extend(evs.iter().map(line));
        }
    });
}

fn finish_job(id: u64) {
    with_jobs(|_, m| {
        if let Some(j) = m.get_mut(&id) {
            j.done = true;
        }
    });
}

fn drop_job(id: u64) {
    with_jobs(|_, m| {
        m.remove(&id);
    });
}

/// `llm/key/set` stores the key of a provider, `llm/key/forget` drops it; the file is the only place a key lives.
fn key_route(path: &PathBuf, op: &str, p: &Value) -> Result<Answer> {
    let s = |k: &str| p[k].as_str().unwrap_or("");
    let mut keys = read_keys(path);
    if op == "llm/key/set" {
        let prov = find(s("provider"))?;
        let key = s("key").trim();
        if key.is_empty() {
            return Err(err("err.llm.auth", "reason", "nokey"));
        }
        keys.insert(prov.id, key.to_string());
    } else {
        keys.remove(s("provider"));
    }
    write_keys(path, &keys)?;
    text("{}")
}

/// Feeds the bytes of an answer to the decoder of the provider until the end, an abort or a read error.
/// An abort frees the job: the page stops polling after `llm/abort`, and a late poll of a missing id already answers `done`.
fn drain(id: u64, resp: ureq::Response, mut stream: Stream, abort: &AtomicBool) {
    keep_spend(id, &resp);
    let mut rd = resp.into_reader();
    let mut buf = [0u8; 4096];
    loop {
        if abort.load(Ordering::Relaxed) {
            return drop_job(id);
        }
        match rd.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => push_events(id, &stream.push(&buf[..n])),
            Err(_) => {
                let e = Event::error("err.llm.network", &[("reason", "read".to_string())]);
                return push_events(id, &[e]);
            }
        }
    }
    push_events(id, &stream.finish());
}

/// Runs one request to its end: the bytes of the answer go through the decoder of the provider, whatever the split.
fn run(
    id: u64,
    p: Provider,
    model_prompted: bool,
    req: Request,
    key: Option<String>,
    abort: Arc<AtomicBool>,
) {
    // no redirect is followed: it would carry the key headers to another host
    let agent = mzlab_cli::network::agent(&req.url)
        .redirects(0)
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(120))
        .build();
    let mut r = agent.post(&req.url);
    for (k, v) in &req.headers {
        r = r.set(k, v);
    }
    if !req.auth.header.is_empty() {
        let Some(k) = key else {
            push_events(
                id,
                &[Event::error(
                    "err.llm.auth",
                    &[("reason", "nokey".to_string())],
                )],
            );
            return finish_job(id);
        };
        r = r.set(&req.auth.header, &format!("{}{}", req.auth.prefix, k));
    }
    let mut stream = Stream::new(p.adapter);
    if model_prompted {
        stream = stream.prompted();
    }
    match r.send_string(&req.body) {
        Ok(resp) if (300..400).contains(&resp.status()) => {
            push_events(
                id,
                &[Event::error(
                    "err.llm.network",
                    &[("reason", "redirect".to_string())],
                )],
            );
        }
        Ok(resp) => drain(id, resp, stream, &abort),
        Err(ureq::Error::Status(code, resp)) => {
            let mut body = String::new();
            let _ = resp.into_reader().take(4096).read_to_string(&mut body);
            push_events(id, &[provider::http_error(code, &body)]);
        }
        Err(_) => push_events(
            id,
            &[Event::error(
                "err.llm.network",
                &[("reason", "connect".to_string())],
            )],
        ),
    }
    finish_job(id);
}

#[cfg(test)]
#[path = "llm_tests.rs"]
mod tests;
