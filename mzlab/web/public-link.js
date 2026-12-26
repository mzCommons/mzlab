// @ts-check
// «Open link» on the start page (docs/agenti/public-link.md): a dialog that takes the address, the DOI, the accession or the USI of a public record, lists the files mzLab opens and gives the
// chosen ones to the page as if they had been dropped. Nothing is asked of an archive before the button is pressed, and the requests hold the public code only. On the site the
// worker public-link-worker.js downloads into the browser storage; in the app the engine does (`MZLAB_PUBLIC` of desktop-shim.js). Loaded by shell.js at the first click.
import { ZIPOPEN } from "./zip-open.js";

const W = /** @type {any} */ (window);
/** @typedef {{ name: string, known: boolean, bytes: number | null, files: { path: string, url: string, bytes: number | null }[] }} PubRun */
/** @typedef {{ archive: string, id: string, page: string, title: string, license: string, wanted: string | null, runs: PubRun[] }} PubDoc */
/** @typedef {{ list(link: string): Promise<PubDoc>, get(runs: PubRun[], on: (got: number) => void): Promise<File[]>, stop(): void }} Source */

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
    async get(runs, on) {
      const files = runs.flatMap(r => r.files), tag = ZIPOPEN.tag();
      ZIPOPEN.adopt(files.map((_, i) => `gz~${tag}~${i}.zip`));
      const r = await call({ op: "get", files: files.map(({ path, url }) => ({ path, url })), tag }, on);
      return r.files.map((/** @type {[string, File]} */ [path, file]) => {
        const cut = path.lastIndexOf("/") + 1;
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
/** a list or a download under way; a new one, or Cancel, makes the old one stale */
let turn = 0, busy = false;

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
  $("form").onsubmit = (/** @type {Event} */ e) => { e.preventDefault(); if (!busy) (doc ? open : list)(d).catch(x => tell(d, x)); };
  $("#pl-in").oninput = () => { halt(d); clear(d); };
  $("#pl-find").oninput = () => { const q = $("#pl-find").value.trim().toLowerCase(); for (const li of d.querySelectorAll("li")) /** @type {HTMLElement} */ (li).hidden = !(li.textContent || "").toLowerCase().includes(q); };
  $("#pl-list").onchange = () => button(d);
  $("#pl-no").onclick = () => d.close();
  d.addEventListener("close", () => halt(d));
  return d;
}

const part = (/** @type {HTMLElement} */ d, /** @type {string} */ id) => /** @type {any} */ (d.querySelector("#pl-" + id));
/** the runs that are ticked @param {HTMLElement} d @returns {PubRun[]} */
const ticked = d => doc ? [...d.querySelectorAll("li input:checked")].map(i => /** @type {PubDoc} */ (doc).runs[+/** @type {HTMLInputElement} */ (i).value]) : [];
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
  busy = on;
  const bar = part(d, "bar"); bar.hidden = !on; bar.removeAttribute("value");
  for (const i of d.querySelectorAll("li input")) /** @type {HTMLInputElement} */ (i).disabled = on;
  d.toggleAttribute("aria-busy", on); button(d);
}
/** @param {HTMLElement} d */
function clear(d) { doc = null; part(d, "rec").hidden = true; part(d, "msg").textContent = ""; part(d, "msg").classList.remove("bad"); part(d, "in").removeAttribute("aria-invalid"); button(d); }
/** @param {HTMLElement} d */
function halt(d) { turn++; if (busy) { from.stop(); work(d, false); clear(d); } }
/** an error of the link, the archive or the download; nothing when it was stopped @param {HTMLElement} d @param {any} e */
function tell(d, e) {
  if (!e) return;
  work(d, false);
  let j = e; if (typeof e === "string") try { j = JSON.parse(e); } catch (_) { j = { message: e }; }
  part(d, "msg").textContent = j.error_key ? I18N.err(j).message : String(j.message || j);
  part(d, "msg").classList.add("bad");
  if (!doc) { part(d, "in").setAttribute("aria-invalid", "true"); part(d, "in").focus(); }
}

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
  part(d, "find").hidden = known.length < 12; part(d, "find").value = "";
  const wanted = (/** @type {PubRun} */ r) => known.length === 1 || (!!got.wanted && (r.name === got.wanted || r.name.split("/").pop() === got.wanted.split("/").pop() || r.files.some(f => f.path === got.wanted)));
  part(d, "list").replaceChildren(...got.runs.flatMap((r, i) => {
    if (!r.known) return [];
    const li = document.createElement("li"), lb = document.createElement("label"), box = document.createElement("input"), nm = document.createElement("span"), sz = document.createElement("small");
    box.type = "checkbox"; box.value = String(i); box.checked = wanted(r);
    nm.textContent = r.name; nm.title = r.name; sz.textContent = r.bytes === null ? "" : size(r.bytes);
    lb.append(box, nm, sz); li.append(lb); return [li];
  }));
  part(d, "rec").hidden = !known.length;
  part(d, "msg").textContent = !known.length ? T("publink.none") : other ? T(other === 1 ? "publink.other.one" : "publink.other", { n: other }) : "";
  if (W.MZLAB_PUBLIC && known.length) part(d, "go").title = T("publink.where");
  button(d);
  const first = /** @type {HTMLElement | null} */ (d.querySelector("li input:checked") || d.querySelector("li input"));
  if (ticked(d).length) part(d, "go").focus(); else first?.focus();
  first?.scrollIntoView({ block: "nearest" });
}

/** downloads what is ticked and gives it to the page @param {HTMLDialogElement} d */
async function open(d) {
  const runs = ticked(d), sum = total(runs), mine = ++turn, bar = part(d, "bar"), msg = part(d, "msg");
  if (!runs.length) return;
  msg.classList.remove("bad");
  if (sum && !W.MZLAB_PUBLIC) {
    // the download and the copy the engine reads both lie in the browser storage for a while
    const e = await navigator.storage.estimate().catch(() => null), free = e?.quota ? e.quota - (e.usage || 0) : Infinity;
    if (2 * sum > free) { tell(d, { error_key: "error.quota", params: { serve_mb: Math.ceil(2 * sum / 1e6), libero_mb: Math.floor(free / 1e6) } }); return; }
  }
  work(d, true); msg.textContent = T("publink.loading", { done: size(0) });
  const files = await from.get(runs, got => {
    if (mine !== turn) return;
    if (sum) { bar.max = sum; bar.value = Math.min(got, sum); }
    msg.textContent = sum ? T("publink.loading.of", { done: size(got), total: size(sum) }) : T("publink.loading", { done: size(got) });
  });
  if (mine !== turn) return;
  work(d, false); d.close(); clear(d); part(d, "in").value = "";
  await CartCarica.give(files, "data");
}

export const PUBLINK = {
  show() { const d = dialog(); button(d); d.showModal(); part(d, "in").select(); },
};
W.PUBLINK = PUBLINK;
export default PUBLINK;
