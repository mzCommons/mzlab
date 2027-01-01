// @ts-check
// «Open link» on the start page (docs/agenti/public-link.md): a dialog that takes the address, the DOI, the accession or the USI of a public record, lists the files mzLab opens and gives the
// chosen ones to the page as if they had been dropped. Nothing is asked of an archive before the button is pressed, and the requests hold the public code only. On the site the
// worker public-link-worker.js downloads into the browser storage; in the app the engine does (`MZLAB_PUBLIC` of desktop-shim.js). «Look inside» reads
// the list of a .zip without the archive, so one file of it can be taken. A USI goes on to its scan. Loaded by shell.js at the first click, or for an address with ?open=.
import { ZIPOPEN } from "./zip-open.js";

const W = /** @type {any} */ (window);
/** @typedef {{ name: string, known: boolean, bytes: number | null, files: { path: string, url: string, bytes: number | null }[] }} PubRun */
/** @typedef {{ archive: string, id: string, page: string, title: string, license: string, wanted: string | null, scan: number | null, runs: PubRun[] }} PubDoc */
/** a run of the list; `zip`: the archive of the record it lies in @typedef {PubRun & { zip?: string }} Row */
/** `look` is missing in an app older than this page @typedef {{ list(link: string): Promise<PubDoc>, look?(zip: string): Promise<PubDoc>, get(runs: Row[], on: (got: number) => void): Promise<File[]>, stop(): void }} Source */

const T = (/** @type {string} */ k, /** @type {Record<string, any>} */ p = {}) => I18N.t(k, p);
const size = (/** @type {number} */ b) => b >= 1e9 ? `${(b / 1e9).toFixed(1)} GB` : `${(b / 1e6).toFixed(b < 1e7 ? 1 : 0)} MB`;

/** the site: one worker for the list and the download, closed to stop @returns {Source} */
function site() {
  /** @type {Worker | null} */ let w = null;
  /** @type {((e: any) => void) | null} */ let halt = null;
  const call = (/** @type {any} */ m, /** @type {(got: number) => void} */ on = () => {}) => new Promise((ok, no) => {
    w ||= new Worker(new URL("public-link-worker.js", import.meta.url), { type: "module" });
    halt = no;
    w.onmessage = e => { if (e.data.got) on(e.data.got); else if (e.data.error) no(e.data.error); else ok(e.data); };
    w.onerror = e => no({ error_key: "err.run.input", params: { detail: e.message || "the link worker failed" } });
    w.postMessage(m);
  });
  return {
    async list(link) { return JSON.parse((await call({ op: "list", link })).doc); },
    async look(name) { return JSON.parse((await call({ op: "look", name })).doc); },
    async get(runs, on) {
      const files = runs.flatMap(r => r.zip ? [{ path: r.name, url: "", zip: r.zip, bytes: r.bytes || 0 }] : r.files.map(({ path, url }) => ({ path, url }))), tag = ZIPOPEN.tag();
      ZIPOPEN.adopt(files.map((_, i) => `gz~${tag}~${i}.zip`));
      const r = await call({ op: "get", files, tag }, on);
      return r.files.map((/** @type {[string, File]} */ [path, file], /** @type {number} */ i) => {
        const cut = path.lastIndexOf("/") + 1;
        // a run out of an archive comes as a .zip of its own: the page unpacks it like a dropped one
        if ("zip" in files[i]) return new File([file], path.slice(cut) + ".zip");
        return CartCarica.setDir(new File([file], path.slice(cut)), path.slice(0, cut));
      });
    },
    stop() {
      w?.terminate(); w = null; halt?.(null); halt = null;
      // the handles of a closed worker are free a moment later
      setTimeout(() => { if (!UPBUSY) ZIPOPEN.sweep(); }, 500);
    },
  };
}

/** @type {Source} */ const from = W.MZLAB_PUBLIC || site();
/** @type {PubDoc | null} */ let doc = null;
/** what the boxes of the list stand for, by their value @type {Row[]} */ let rows = [];
/** a list or a download under way; a new one, or Cancel, makes the old one stale */
let turn = 0, busy = false;
/** the control that had the keyboard when the work began @type {HTMLElement | null} */ let held = null;
/** nothing in the dialog has the keyboard: a disabled button lets it go @param {HTMLElement} d */
const dropped = d => !document.activeElement || document.activeElement === document.body || document.activeElement === d;

/** the dialog, made once @returns {HTMLDialogElement} */
function dialog() {
  const old = /** @type {HTMLDialogElement | null} */ (document.getElementById("publinkdlg"));
  if (old) return old;
  const d = document.createElement("dialog");
  d.id = "publinkdlg"; d.setAttribute("aria-labelledby", "pl-h");
  d.innerHTML = `<form novalidate><h1 id="pl-h"></h1><label for="pl-in" id="pl-l"></label><input id="pl-in" type="text" inputmode="url" autocomplete="off" autocapitalize="off" spellcheck="false" aria-describedby="pl-msg" autofocus>
    <div id="pl-rec" hidden><p id="pl-title"><a target="_blank" rel="noopener noreferrer"></a></p><input id="pl-find" type="search" autocomplete="off" hidden><ul id="pl-list"></ul></div>
    <p id="pl-msg" role="status"></p><progress id="pl-bar" hidden></progress>
    <div class="row"><button type="button" class="sec" id="pl-no"></button><button type="submit" class="go" id="pl-go"></button></div></form>`;
  document.body.appendChild(d);
  const $ = (/** @type {string} */ s) => /** @type {any} */ (d.querySelector(s));
  $("#pl-h").textContent = T("publink.title"); $("#pl-l").textContent = T("publink.label"); $("#pl-in").placeholder = T("publink.example");
  $("#pl-in").title = T("publink.tip"); $("#pl-no").textContent = T("common.cancel"); $("#pl-find").placeholder = T("publink.find"); $("#pl-find").setAttribute("aria-label", T("publink.find"));
  $("#pl-list").setAttribute("aria-label", T("publink.files"));
  $("#pl-bar").setAttribute("aria-label", T("publink.progress"));
  $("form").onsubmit = (/** @type {Event} */ e) => { e.preventDefault(); if (!busy) watch(d, (doc ? open : list)(d)); };
  $("#pl-in").oninput = () => { halt(d); clear(d); };
  $("#pl-find").oninput = () => { const q = $("#pl-find").value.trim().toLowerCase(); for (const li of d.querySelectorAll("li")) /** @type {HTMLElement} */ (li).hidden = !(li.textContent || "").toLowerCase().includes(q); };
  $("#pl-list").onchange = (/** @type {Event} */ e) => {
    // the whole archive or files of it, not both
    const box = /** @type {HTMLInputElement} */ (e.target), row = rows[+box.value];
    if (box.checked) for (const i of /** @type {NodeListOf<HTMLInputElement>} */ (d.querySelectorAll("li input:checked"))) if (i !== box && (rows[+i.value].zip === row.name || row.zip === rows[+i.value].name)) i.checked = false;
    button(d);
  };
  $("#pl-list").onclick = (/** @type {Event} */ e) => { const b = /** @type {HTMLElement} */ (e.target).closest("button"); if (b && !busy) watch(d, look(d, b)); };
  $("#pl-no").onclick = () => d.close();
  d.addEventListener("close", () => {
    halt(d);
    // the address did its work: a reload does not open the dialog again
    const u = new URL(location.href);
    if (u.searchParams.has("open")) { u.searchParams.delete("open"); history.replaceState(history.state, "", u); }
  });
  return d;
}

const part = (/** @type {HTMLElement} */ d, /** @type {string} */ id) => /** @type {any} */ (d.querySelector("#pl-" + id));
/** the runs that are ticked @param {HTMLElement} d @returns {Row[]} */
const ticked = d => doc ? [...d.querySelectorAll("li input:checked")].map(i => rows[+/** @type {HTMLInputElement} */ (i).value]) : [];
/** the size of the runs, null when the archive does not tell the one of every file @param {PubRun[]} runs */
const total = runs => runs.reduce((/** @type {number | null} */ s, r) => s === null || r.bytes === null ? null : s + r.bytes, 0);

/** @param {HTMLElement} d */
function button(d) {
  const go = part(d, "go"), v = ticked(d), sum = total(v);
  go.textContent = !doc ? T("publink.list") : !v.length ? T("publink.open") : T(v.length === 1 ? "publink.open.one" : "publink.open.n", { n: v.length }) + (sum ? ` (${size(sum)})` : "");
  go.disabled = busy || (!!doc && !v.length);
}
/** @param {HTMLElement} d @param {boolean} on */
function work(d, on) {
  if (on) held = /** @type {HTMLElement | null} */ (document.activeElement);
  busy = on;
  const bar = part(d, "bar"); bar.hidden = !on; bar.removeAttribute("value");
  for (const i of d.querySelectorAll("li input,li button")) /** @type {HTMLInputElement} */ (i).disabled = on;
  if (on) d.setAttribute("aria-busy", "true"); else d.removeAttribute("aria-busy");
  button(d);
  if (!on && /** @type {HTMLDialogElement} */ (d).open && dropped(d)) held?.focus();
}
/** @param {HTMLElement} d */
function clear(d) { doc = null; part(d, "rec").hidden = true; part(d, "msg").textContent = ""; part(d, "msg").classList.remove("bad"); part(d, "in").removeAttribute("aria-invalid"); button(d); }
/** @param {HTMLElement} d */
function halt(d) { turn++; if (busy) { from.stop(); work(d, false); clear(d); } }
/** Capture the turn assigned synchronously before the first await. A late failure belongs to that dialog only.
 * @param {HTMLDialogElement} d @param {Promise<void>} task */
function watch(d, task) {
  const mine = turn;
  task.catch(e => { if (mine === turn && d.open) tell(d, e); });
}

/** an error of the link, the archive or the download; nothing when it was stopped @param {HTMLElement} d @param {any} e */
function tell(d, e) {
  if (!e) return;
  work(d, false);
  let j = e; if (typeof e === "string") try { j = JSON.parse(e); } catch (_) { j = { message: e }; }
  part(d, "msg").textContent = j.error_key ? I18N.err(j).message : String(j.message || j);
  part(d, "msg").classList.add("bad");
  if (!doc) {
    part(d, "in").setAttribute("aria-invalid", "true");
    if (document.activeElement !== part(d, "no")) part(d, "in").focus();      // not from «Cancel», where the reader went meanwhile
  }
}

/** the runs mzLab opens, a line each @param {Row[]} runs @param {(r: Row) => boolean} on which are ticked */
const lines = (runs, on) => runs.filter(r => r.known).map(r => {
  const li = document.createElement("li"), lb = document.createElement("label"), box = document.createElement("input"), nm = document.createElement("span"), sz = document.createElement("small");
  box.type = "checkbox"; box.value = String(rows.push(r) - 1); box.checked = on(r);
  nm.textContent = r.name; nm.title = r.name; sz.textContent = r.bytes === null ? "" : size(r.bytes);
  lb.append(box, nm, sz); li.append(lb);
  if (from.look && !r.zip && /\.zip$/i.test(r.name)) {
    const b = document.createElement("button");
    b.type = "button"; b.className = "linkbtn"; b.value = box.value; b.textContent = T("publink.look"); b.title = T("publink.look.tip"); b.setAttribute("aria-label", T("publink.look.aria", { name: r.name }));
    li.append(b);
  }
  return li;
});

/** the files inside an archive, below its line @param {HTMLElement} d @param {HTMLButtonElement} b */
async function look(d, b) {
  const zip = rows[+b.value], mine = ++turn, msg = part(d, "msg"), li = /** @type {HTMLElement} */ (b.parentElement);
  msg.classList.remove("bad"); work(d, true); msg.textContent = T("publink.listing");
  const got = await /** @type {NonNullable<Source["look"]>} */ (from.look)(zip.name);
  if (mine !== turn) return;
  work(d, false); msg.textContent = "";
  const sub = lines(got.runs.map(r => ({ ...r, zip: zip.name })), () => false);
  if (!sub.length) { msg.textContent = T("publink.look.none", { name: zip.name }); b.focus(); return; }
  const ul = document.createElement("ul"); ul.setAttribute("aria-label", zip.name); ul.append(...sub);
  b.remove(); li.append(ul); find(d);
  const whole = /** @type {HTMLInputElement} */ (li.querySelector("input")); whole.checked = false; button(d);
  /** @type {HTMLElement} */ (sub[0].querySelector("input")).focus();
}

/** the filter is there for a long list @param {HTMLElement} d */
function find(d) { part(d, "find").hidden = d.querySelectorAll("li").length < 12; }

/** asks the archive for the files of the record @param {HTMLElement} d */
async function list(d) {
  const link = part(d, "in").value.trim(), mine = ++turn;
  clear(d);
  if (!link) { tell(d, { message: T("publink.empty") }); return; }
  work(d, true); part(d, "msg").textContent = T("publink.listing");
  const got = await from.list(link);
  if (mine !== turn) return;
  doc = got; work(d, false);
  const a = d.querySelector("#pl-title a"), known = got.runs.filter(r => r.known), other = got.runs.length - known.length;
  /** @type {HTMLAnchorElement} */ (a).href = got.page; /** @type {HTMLElement} */ (a).textContent = got.title || `${got.archive} ${got.id}`;
  part(d, "find").value = ""; rows = [];
  part(d, "list").replaceChildren(...lines(got.runs, r => known.length === 1 || wants(got, r)));
  find(d);
  part(d, "rec").hidden = !known.length;
  part(d, "msg").textContent = !known.length ? T("publink.none") : other ? T(other === 1 ? "publink.other.one" : "publink.other", { n: other }) : "";
  if (W.MZLAB_PUBLIC && known.length) part(d, "go").title = T("publink.where");
  button(d);
  const first = /** @type {HTMLElement | null} */ (d.querySelector("li input:checked") || d.querySelector("li input"));
  if (ticked(d).length) part(d, "go").focus(); else first?.focus();
  first?.scrollIntoView({ block: "nearest" });
}

/** is it the file that the link names? @param {PubDoc} x @param {PubRun} r */
const wants = (x, r) => !!x.wanted && (r.name === x.wanted || r.name.split("/").pop() === x.wanted.split("/").pop() || r.files.some(f => f.path === x.wanted));

/** the scan of a USI, once its file is open: the file is shown and its cursor goes there @param {number} n @param {Set<string>} before the names of the files that were open */
async function goScan(n, before) {
  const pause = () => new Promise(ok => setTimeout(ok, 200));
  /** @type {any} */ let f;
  // the file opens after it is read, which for a big one takes minutes; it is given up when nothing is being opened
  for (let idle = 0; !f && idle < 25; idle = UPBUSY || E.pending?.length ? 0 : idle + 1) { await pause(); f = E.pending?.length ? null : E.files.find((/** @type {any} */ x) => !x._pre && !x.gone && !before.has(x.file)); }
  if (!f) return;
  await loadScript("ricerca.js");
  if (!f.vis) soloFile(f);
  for (let i = 0; i < 50 && !E.panels.some((/** @type {any} */ p) => p.type === "chrom" && p._a?.sr?.length); i++) await pause();
  await W.RICERCA.goScan({ n, k: f.k });
}

/** downloads what is ticked and gives it to the page @param {HTMLDialogElement} d */
async function open(d) {
  const runs = ticked(d), sum = total(runs), mine = ++turn, bar = part(d, "bar"), msg = part(d, "msg");
  if (!runs.length) return;
  msg.classList.remove("bad");
  if (sum && !W.MZLAB_PUBLIC) {
    // the download and the copy the engine reads both lie in the browser storage for a while
    const e = await navigator.storage.estimate().catch(() => null), free = e?.quota ? e.quota - (e.usage || 0) : Infinity;
    if (mine !== turn) return;
    if (2 * sum > free) { tell(d, { error_key: "error.quota", params: { serve_mb: Math.ceil(2 * sum / 1e6), libero_mb: Math.floor(free / 1e6) } }); return; }
  }
  work(d, true); msg.textContent = T("publink.loading", { done: size(0) });
  const files = await from.get(runs, got => {
    if (mine !== turn) return;
    if (sum) { bar.max = sum; bar.value = Math.min(got, sum); }
    msg.textContent = sum ? T("publink.loading.of", { done: size(got), total: size(sum) }) : T("publink.loading", { done: size(got) });
  });
  if (mine !== turn) return;
  const scan = doc?.scan, named = runs.length === 1 && doc && wants(doc, runs[0]), before = new Set(typeof E === "undefined" ? [] : E.files.map((/** @type {any} */ f) => f.file));
  work(d, false); d.close(); clear(d); part(d, "in").value = "";
  await CartCarica.give(files, "data");
  if (scan != null && named) await goScan(scan, before);
}

export const PUBLINK = {
  /** @param {string} [text] what an address with ?open= brings: written in the field, asked only when the button is pressed */
  show(text) {
    const d = dialog();
    if (d.open) return;
    if (text) { part(d, "in").value = text; clear(d); }
    button(d); d.showModal();
    if (text) part(d, "go").focus(); else part(d, "in").select();
  },
};
W.PUBLINK = PUBLINK;
const asked = new URLSearchParams(location.search).get("open");
if (asked) PUBLINK.show(asked);
export default PUBLINK;
