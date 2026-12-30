// @ts-check
// @ts-strict
// The worker of «Open from a link» on the site (public-link.js is the client; docs/agenti/public-link.md): the .wasm `publink` (crates/mzlab-publink-wasm, `mzlab_core::publink`)
// reads the link and names the addresses, this file asks them and writes each file into OPFS (mzlab/conv/gz~<tag>~<n>.zip) block by block while its size and MD5 are checked.
// Only GET requests to the hosts of `public_host`, with no cookie and no referrer. Messages: {op: "list", link} -> {doc} (public-files/1);
// {op: "look", name} -> {doc} of what is inside a .zip of that list, read from its directory alone; {op: "get", files: [{path, url} or {path, zip, bytes}], tag} -> {got} while it
// goes, then {files: [[path, File]]}, where a run taken out of an archive (`zip`) is a small .zip of its own that zip-open.js unpacks; a failure -> {error: {error_key, params}}. Closing the worker stops the download.
import { load } from "./rust-msngrafo.js";

/** Waits in seconds before a request is made again, as in the command line (fetch_net.rs). */
const WAITS = [2, 8, 30];
/** @type {any} */ let record = null;
/** the inside of each archive looked into, by its name @type {Map<string, { record: any, url: string }>} */ const inner = new Map();

/** @param {string} key @param {Record<string, any>} params */
const failure = (key, params) => JSON.stringify({ error_key: key, params });

/** The answer of `url`, or of its bytes [from, to). @param {any} mod @param {string} url @param {[number, number] | null} [range] @returns {Promise<Response>} */
async function ask(mod, url, range = null) {
  const host = new URL(url).host;
  if (!mod.public_host(url)) throw failure("err.publink.host", { host });
  for (let i = 0; ; i++) {
    let err = "", again = true, wait = 0;
    try {
      const r = await fetch(url, { credentials: "omit", referrerPolicy: "no-referrer", cache: "no-store", headers: range ? { Range: `bytes=${range[0]}-${range[1] - 1}` } : {} });
      if (!mod.public_host(r.url || url)) { r.body?.cancel(); throw failure("err.publink.host", { host: new URL(r.url).host }); }
      if (r.ok && range && r.status !== 206) { r.body?.cancel(); throw failure("err.publink.whole", { host }); }
      if (r.ok) return r;
      r.body?.cancel();
      if ([400, 401, 404, 410].includes(r.status)) throw failure("err.publink.missing", { host });
      again = r.status >= 500 || r.status === 429;
      wait = +(r.headers.get("retry-after") || 0) || 0;
      err = r.status === 429 || r.status === 503 ? failure("err.publink.busy", { host }) : failure("err.publink.net", { host, detail: "HTTP " + r.status });
    } catch (e) {
      if (typeof e === "string") throw e;
      err = failure("err.publink.net", { host, detail: String(/** @type {any} */ (e)?.message ?? e) });
    }
    if (!again || i >= WAITS.length) throw err;
    await new Promise(ok => setTimeout(ok, 1000 * Math.min(60, Math.max(WAITS[i], wait))));
  }
}

/** @param {any} ah @param {Uint8Array} b @param {number} at */
function writeAll(ah, b, at) {
  for (let done = 0; done < b.length;) {
    const n = ah.write(b.subarray(done), { at: at + done });
    if (!Number.isInteger(n) || n <= 0 || n > b.length - done) throw new Error("storage full");
    done += n;
  }
}

/** One file of the list into `ah`. @param {any} mod @param {{ path: string, url: string }} f @param {any} ah @param {(n: number) => void} on */
async function one(mod, f, ah, on) {
  const body = (await ask(mod, f.url)).body?.getReader(), check = record.check(f.url);
  if (!body || !check) throw failure("err.publink.damaged", { name: f.path });
  let at = 0;
  ah.truncate(0);
  for (;;) {
    /** @type {any} */ let part;
    try { part = await body.read(); } catch (e) { throw failure("err.publink.net", { host: new URL(f.url).host, detail: String(/** @type {any} */ (e)?.message ?? e) }); }
    if (part.done) break;
    check.add(part.value);
    writeAll(ah, part.value, at);
    at += part.value.length;
    on(part.value.length);
  }
  check.end();
  ah.flush();
  if (ah.getSize() !== at) throw new Error("storage full");
}

/** The directory of the archive `name` of the list, in one or two small requests. @param {string} name */
async function look(name) {
  const mod = await load("publink"), file = JSON.parse(record.json()).runs.flatMap((/** @type {any} */ x) => x.files).find((/** @type {any} */ f) => f.path === name);
  let len = file?.bytes ?? undefined;
  if (file && len === undefined) { const r = await ask(mod, file.url); r.body?.cancel(); len = +(r.headers.get("content-length") || 0); }
  const l = record.look(name, len), url = l.url();
  for (let q; (q = l.ask()).length;) l.take(new Uint8Array(await (await ask(mod, url, [q[0], q[0] + q[1]])).arrayBuffer()));
  const r = l.record();
  inner.set(name, { record: r, url });
  return r.json();
}

/** One run of an archive into `ah`: its bytes as they lie there, then a directory of their own. @param {any} mod @param {{ path: string, zip: string }} f @param {any} ah @param {(part: number) => void} on hears the share done since the last call */
async function piece(mod, f, ah, on) {
  const z = /** @type {{ record: any, url: string }} */ (inner.get(f.zip)), cut = z.record.cut(f.path), spans = cut.spans();
  let all = 0, at = 0;
  for (let i = 0; i < spans.length; i += 2) all += spans[i + 1] - spans[i];
  ah.truncate(0);
  for (let i = 0; i < spans.length; i += 2) {
    // a connection lost in the middle is taken up again where it stopped
    for (let from = spans[i], lost = 0; from < spans[i + 1];) {
      try {
        const body = /** @type {ReadableStream<Uint8Array>} */ ((await ask(mod, z.url, [from, spans[i + 1]])).body).getReader();
        for (let part; !(part = await body.read()).done;) {
          const b = /** @type {Uint8Array} */ (part.value);
          if (from + b.length > spans[i + 1]) throw failure("err.publink.damaged", { name: f.path });
          writeAll(ah, b, at); at += b.length; from += b.length; lost = 0;
          on(b.length / all);
        }
        if (from < spans[i + 1]) throw new TypeError("the connection closed");
      } catch (e) {
        if (!(e instanceof TypeError)) throw e;
        if (++lost > WAITS.length) throw failure("err.publink.net", { host: new URL(z.url).host, detail: e.message });
      }
    }
  }
  writeAll(ah, cut.tail(), at);
  ah.flush();
}

/** @param {{ path: string, url: string, zip?: string, bytes?: number }[]} list @param {string} tag */
async function get(list, tag) {
  const mod = await load("publink"), out = [];
  const dir = await (await (await navigator.storage.getDirectory()).getDirectoryHandle("mzlab", { create: true })).getDirectoryHandle("conv", { create: true });
  let got = 0, told = 0, k = 0;
  /** @type {string[]} */ const names = [];
  try {
    for (const f of list) {
      const tmp = `gz~${tag}~${k++}.zip`, h = await dir.getFileHandle(tmp, { create: true }), ah = await /** @type {any} */ (h).createSyncAccessHandle();
      names.push(tmp);
      const on = (/** @type {number} */ n) => { got += n; if (performance.now() - told > 200) { told = performance.now(); self.postMessage({ got: Math.round(got) }); } };
      try { await (f.zip ? piece(mod, /** @type {any} */ (f), ah, p => on(p * (f.bytes || 0))) : one(mod, f, ah, on)); } finally { ah.close(); }
      out.push([f.path, await h.getFile()]);
    }
  } catch (e) {
    for (const n of names) await dir.removeEntry(n).catch(() => {});
    throw e;
  }
  return out;
}

self.onmessage = async ev => {
  const m = ev.data;
  try {
    if (m.op === "get") { self.postMessage({ files: await get(m.files, m.tag) }); return; }
    if (m.op === "look") { self.postMessage({ doc: await look(m.name) }); return; }
    const mod = await load("publink"), r = new mod.PublicRecord(m.link);
    for (let url; (url = r.ask());) r.take(new Uint8Array(await (await ask(mod, url)).arrayBuffer()));
    record = r; inner.clear();
    self.postMessage({ doc: r.json() });
  } catch (e) {
    let error = { error_key: "err.run.input", params: { detail: String(/** @type {any} */ (e)?.message ?? e) } };
    try { const j = JSON.parse(String(e)); if (j && j.error_key) error = j; } catch (_) { /* a plain error */ }
    self.postMessage({ error });
  }
};
