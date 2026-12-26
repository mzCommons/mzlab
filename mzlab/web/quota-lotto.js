// @ts-check
// Room for a batch of files in the browser's storage, loaded on first use by shell.js upload0. The browser copies every file, with its index, into the
// share of free disk it gives this site (about ROOM times the file while it loads; not the RAM; a plain mzML that does not fit is read in place, its index alone): a batch bigger than that asks once before copying
// (`prima`), and the files refused for lack of room make ONE message with the count loaded / not loaded, «Retry remaining files» and «Free space» (`nota`, `wire`, `libera`).
const ROOM = 1.8, MB = 1048576;
const W = /** @type {any} */ (window);
/** @type {{ files: any[], into: string | undefined }} */
let last = { files: [], into: undefined };
const human = (/** @type {number} */ b) => b >= 1024 * MB ? `${(b / 1024 / MB).toFixed(1)} GB` : `${Math.ceil(b / MB)} MB`;
const isData = (/** @type {any} */ f) => !isMethodFile(f.name) && !fileKind(f.name) && !CartCarica.byproduct(f.name);
// a plain mzML with no room for its copy is read in place from the disk (rust-sul-posto.js): only its index takes room
const inPlace = (/** @type {any} */ f) => /\.mzml$/i.test(f.name) && !f.mzlabGz && !f.mzlabNat && f instanceof File && f.size >= 50 * MB;
async function room() {
  try { const e = await navigator.storage.estimate(); return e.quota ? Math.max(0, e.quota - (e.usage || 0)) : Infinity; } catch (_) { return Infinity; }
}
// Firefox gives a site at most 10 GB (or a tenth of the disk) until the user lets it keep more, then half of the disk: asked only for a batch that may not fit. MOST = the copy with the index
// and the scratch file of an uncompressed profile file, per byte of file. The browser asks in its own window: the loading waits for the answer, not for ever. Others answer alone, at once
const MOST = 3.5, ANSWER_MS = 20000;
/** whether the browser was asked to let this site keep more */
async function askMore() {
  const s = navigator.storage;
  try {
    if (!s || !s.persist || await s.persisted()) return false;
    const answer = (await import("./archivio.js")).persistOnce(true), late = (/** @type {number} */ ms) => new Promise(r => setTimeout(() => r(null), ms));
    if (await Promise.race([answer, late(400)]) === null) { W.MZLAB_NOTE?.("load.quota.browserAsks"); await Promise.race([answer, late(ANSWER_MS)]); }
    return true;
  } catch (_) { return false; }
}
/** the dialog of the question, made once */
function dialog() {
  let d = /** @type {HTMLDialogElement | null} */ (document.getElementById("quotadlg"));
  if (d) return d;
  d = document.createElement("dialog"); d.id = "quotadlg"; d.setAttribute("aria-labelledby", "quotatxt");
  d.innerHTML = `<p id="quotatxt"></p><p class="muted" id="quotawhy"></p><div class="row"><button type="button" class="sec" data-q="cancel"></button><button type="button" class="sec" data-q="all"></button><button type="button" class="go" data-q="first"></button></div>`;
  document.body.appendChild(d);
  return d;
}
/** before copying: the files of this batch that go ahead (all, the first ones that fit, or none); the data files left out go to rep.quota.left */
async function prima(/** @type {any[]} */ files, /** @type {CaricaRep} */ rep, /** @type {string | undefined} */ into) {
  const data = files.filter(isData); let free = await room();
  if (data.reduce((s, f) => s + NATIVO.size(f) * MOST, 0) > free && await askMore()) free = await room();
  const need = data.reduce((s, f) => s + NATIVO.size(f) * ROOM, 0);
  if (need <= free) return files;
  const share = (/** @type {any} */ f) => NATIVO.size(f) * (inPlace(f) ? ROOM - 1 : ROOM);
  const least = data.reduce((s, f) => s + share(f), 0);
  if (least <= free) return files;
  let k = 0, s = 0;
  for (const f of data) { s += share(f); if (s > free) break; k++; }
  const T = I18N.t, d = dialog(), b = (/** @type {string} */ q) => /** @type {HTMLButtonElement} */ (d.querySelector(`[data-q=${q}]`));
  /** @type {HTMLElement} */ (d.querySelector("#quotatxt")).textContent = T("load.quota.ask", { n: data.length, serve: human(least), libero: human(free), k });
  /** @type {HTMLElement} */ (d.querySelector("#quotawhy")).textContent = T("load.quota.why");
  b("cancel").textContent = T("common.cancel"); b("all").textContent = T("load.quota.all"); b("first").textContent = T("load.quota.first", { k });
  b("first").hidden = k === 0;
  const pick = await new Promise(res => {
    const done = (/** @type {string} */ v) => { d.oncancel = null; d.close(); res(v); };
    for (const q of ["cancel", "all", "first"]) b(q).onclick = () => done(q);
    d.oncancel = ev => { ev.preventDefault(); done("cancel"); };
    d.showModal(); (k ? b("first") : b("cancel")).focus();
  });
  if (pick === "all") return files;
  if (pick === "cancel") return [];
  const out = data.slice(k);
  rep.quota = { ok: 0, left: out, into };
  return files.filter(f => !out.includes(f));
}
/** a file refused for lack of room while it loaded: no error of its own, it counts in the one message of the batch; `msg` (the MB written, needed and free) is shown when it is the only one */
function refused(/** @type {CaricaRep} */ rep, /** @type {any} */ f, /** @type {string | undefined} */ into, /** @type {string} */ key, /** @type {string} */ msg) {
  const q = rep.quota || (rep.quota = { ok: 0, left: [], into });
  q.left.push(f); q.msg = msg; if (key === "error.quotaWrite") q.write = true;
}
/** the message of a batch that ran out of room (HTML for reportLoad) */
function nota(/** @type {CaricaRep} */ rep, /** @type {(s: string) => string} */ esc) {
  const T = I18N.t, q = rep.quota, names = q.left.map((/** @type {any} */ f) => f.name);
  last = { files: q.left, into: q.into };
  return `<div class="quota-note" role="status"><p><b>${esc(T("load.quota.note", { ok: rep.ok || 0, no: names.length }))}</b> ${esc(names.length === 1 && q.msg ? q.msg : T(q.write ? "load.quota.write" : "load.quota.why"))}</p>`
    + `<details class="unopen-names"><summary>${esc(T("unopen.names"))}</summary><ul>${names.slice(0, 5).map((/** @type {string} */ n) => `<li>${esc(n)}</li>`).join("")}${names.length > 5 ? `<li class="muted">${esc(T("unopen.more", { n: names.length - 5 }))}</li>` : ""}</ul></details>`
    + `<div class="row"><button type="button" class="sec" data-a="quota-free">${esc(T("load.space.open"))}</button><button type="button" class="sec" data-a="quota-retry">${esc(T("load.quota.retry"))}</button></div></div>`;
}
/** «Retry remaining files»: the files left out go in again (after the student removed some, the question tells how many fit now) */
function wire(/** @type {HTMLElement} */ u) {
  const x = /** @type {HTMLElement | null} */ (u.querySelector("[data-a=quota-retry]"));
  if (x) x.onclick = () => { const { files, into } = last; closeUnopen(); upload(files, into); };
  const y = /** @type {HTMLElement | null} */ (u.querySelector("[data-a=quota-free]"));
  if (y) y.onclick = () => libera();
}
const SMALL = 2048 * MB;      // a quota under 2 GB: what a private window gives (a normal one gives a share of the free disk, usually far more)
const spazio = async (/** @type {string} */ q = "", post = false) => /** @type {any} */ (await (await fetch("api/spazio" + q, post ? { method: "POST" } : {})).json());
/** «Free space»: what the site keeps in the browser (granted, used, files, leftovers of removed files) and the two ways to give it back */
async function libera() {
  let d = /** @type {HTMLDialogElement | null} */ (document.getElementById("spaziodlg"));
  if (!d) {
    d = document.createElement("dialog"); d.id = "spaziodlg"; d.setAttribute("aria-labelledby", "spaziotit");
    d.innerHTML = `<h2 id="spaziotit"></h2><p id="spaziouso" role="status"></p><ul id="spaziovoci"></ul><p class="muted" id="spaziopriv"></p><div class="row"><button type="button" class="sec" data-s="close"></button><button type="button" class="sec" data-s="all"></button><button type="button" class="go" data-s="rest"></button></div>`;
    document.body.appendChild(d);
  }
  const dl = d, T = I18N.t, b = (/** @type {string} */ k) => /** @type {HTMLButtonElement} */ (dl.querySelector(`[data-s=${k}]`));
  const show = async (/** @type {any} */ j) => {
    /** @type {HTMLElement} */ (dl.querySelector("#spaziotit")).textContent = T("load.space.title");
    /** @type {HTMLElement} */ (dl.querySelector("#spaziouso")).textContent = j.quota ? T("load.space.use", { concesso: human(j.quota), usato: human(j.usage || 0) }) : T("load.space.unknown");
    const n = ST.files.length, rest = j.idx_removed || 0;
    /** @type {HTMLElement} */ (dl.querySelector("#spaziovoci")).innerHTML = [T("load.space.files", { n, size: human(j.files || 0) }), T("load.space.idx", { size: human(Math.max(0, (j.idx || 0) - rest) + (j.feat || 0)) }), T("load.space.rest", { n: j.n_removed || 0, size: human(rest) })]
      .map(t => `<li>${t.replace(/[&<>]/g, c => c === "&" ? "&amp;" : c === "<" ? "&lt;" : "&gt;")}</li>`).join("");
    /** @type {HTMLElement} */ (dl.querySelector("#spaziopriv")).textContent = j.quota && j.quota < SMALL ? T("load.space.private", { concesso: human(j.quota) }) : "";
    b("close").textContent = T("common.close"); b("all").textContent = T("load.space.all"); b("rest").textContent = T("load.space.restGo");
    b("all").hidden = n === 0; b("rest").hidden = !(j.n_removed > 0);
  };
  b("close").onclick = () => dl.close();
  b("rest").onclick = async () => show(await spazio("", true));
  b("all").onclick = async () => { removeAllFiles(); dl.close(); };
  await show(await spazio());
  if (!dl.open) dl.showModal();
  (b("rest").hidden ? b("close") : b("rest")).focus();
}
/** @type {any} */ (window).QUOTALOTTO = { prima, refused, nota, wire, libera };
