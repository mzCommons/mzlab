// @ts-strict
// «Report a bug» and «Suggest an improvement» groups of the About panel (help.js loads this module when a group is opened; `mount(host, kind)`, kind «bug» or «suggestion»).
// The description stays local until confirmation. Share only explicitly selected diagnostics.
// GitHub links contain fixed template metadata. Copy uses the full report.
// Keyboard and focus are those of the About panel.
import { campiDiagnostica, groupFields, righe, rapporto, titolo, urlIssue, TIPI, FEEDBACK_URL, FEEDBACK_MAX } from "./bug-report-testo.js";
import { istantanea, nomi } from "./bug-report-dati.js";

/** @type {any} */
const W = window;
const glob = (/** @type {() => any} */ f) => { try { return f(); } catch (_) { return undefined; } };
const DG = () => glob(() => DIAG);
const t = (/** @type {string} */ k) => (W.I18N ? W.I18N.t(k) : k);
const STYLE_ID = "bug-style";
const CSS = `#feedback-preview{max-height:40vh;overflow:auto;white-space:pre-wrap;overflow-wrap:anywhere;font-size:1rem}
#helppop .bg-box{display:flex;flex-direction:column;gap:8px}
#helppop .bg-box textarea{font:inherit;color:var(--ink);background:var(--bg);border:1px solid var(--line);border-radius:6px;padding:6px 8px;resize:vertical;min-height:88px;width:100%;box-sizing:border-box}
#helppop .bg-box .bg-priv{color:var(--accent)}
#helppop .bg-box pre{margin:4px 0 0;font:12px/1.4 ui-monospace,Menlo,Consolas,monospace;white-space:pre-wrap;color:var(--ink)}
#helppop .bg-box summary{cursor:pointer;min-height:24px;font-size:.8125rem;color:var(--muted)}
#helppop .bg-act{display:flex;flex-wrap:wrap;gap:8px;align-items:center}
#helppop .bg-act>*{min-height:32px;display:inline-flex;align-items:center;gap:6px;padding:0 12px;border-radius:6px;border:1px solid var(--line);background:var(--panel);color:var(--ink);font:inherit;font-weight:600;cursor:pointer;text-decoration:none}
#helppop .bg-act .bg-go{background:var(--accent);border-color:var(--accent);color:var(--bg)}
#helppop .bg-box :is(button,a,textarea,summary,input):focus-visible{outline:2px solid var(--accent);outline-offset:2px}
#helppop .bg-st{min-height:1.2em;font-size:.8125rem}
#helppop .bg-f{display:flex;gap:6px;align-items:center;font-size:.8125rem;min-height:24px}
#helppop .bg-f input{margin:0}
#helppop .bg-f.off+pre{opacity:.45;text-decoration:line-through}
@media (pointer:coarse){#helppop .bg-act>*{min-height:40px}}`;


/** the groups of the diagnostics and the All / None row; no host prefix, so the form looks the same wherever it is mounted */
const CSS_GROUPS = `.bg-box .bg-g summary input{margin:0}
.bg-box .bg-all{display:flex;gap:4px;align-items:center;font-size:.8125rem;color:var(--muted)}
.bg-box .bg-all button{font:inherit;color:var(--accent);background:none;border:0;border-radius:4px;padding:2px 6px;min-height:24px;cursor:pointer}
.bg-box .bg-all button:disabled{color:var(--muted);cursor:default}
.bg-box .bg-g>summary{display:flex;gap:6px;align-items:center;min-height:28px}
.bg-box .bg-g>summary>span{color:var(--ink)}
.bg-box .bg-g>div{margin-inline-start:22px}`;


/** one form per kind: its host, the fields, the keys unticked by the user and the text as it is now (for «Copy»)
 * @typedef {{host: HTMLElement, p: string, fields: ReturnType<typeof campiDiagnostica>, off: Set<string>, corpo: string}} Form */
const forms = /** @type {Record<string, Form>} */ ({});
/** the catalog keys of each kind (written whole, so the i18n check sees them) */
const KEYS = { bug: { what: "bug.what", tip: "bug.what.tip", empty: "bug.title.empty" }, suggestion: { what: "sug.what", tip: "sug.what.tip", empty: "sug.title.empty" } };
/** the group names (keys written whole, so the i18n check sees them) */
const GNAMES = { app: "bug.grp.app", system: "bug.grp.system", engine: "bug.grp.engine", state: "bug.grp.state", other: "bug.grp.other" };
const ICO = {
  gh: '<svg width="16" height="16" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M8 4H4.5v11.5H16V12M11 4h5v5M16 4l-7 7"/></svg>',
  send: '<svg width="16" height="16" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M17 3 8.5 11.5M17 3l-5.5 14-3-5.5L3 8.5z"/></svg>',
  copy: '<svg width="16" height="16" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="7" y="7" width="9" height="9" rx="1.5"/><path d="M4 12V4.5A1.5 1.5 0 0 1 5.5 3H12"/></svg>',
};

/** @param {Form} f @param {string} s */
const q = (f, s) => /** @type {any} */ (f.host).querySelector(s);

/** @param {string} kind */
async function raccogli(kind) {
  const f = forms[kind], names = nomi(), pul = DG() ? (/** @type {string} */ s) => DG().pulisci(s, 400) : undefined;
  f.fields = campiDiagnostica(await istantanea(kind === "suggestion"), names, pul, TIPI[/** @type {keyof typeof TIPI} */ (kind)].keys);
  f.off = new Set(f.fields.map(fl => fl.key));
  const box = q(f, "#" + f.p + "-diagtxt");
  box.textContent = "";
  const groups = groupFields(f.fields), boxes = /** @type {Map<string, HTMLInputElement>} */ (new Map()), rows = /** @type {Array<{k: string, cb: HTMLInputElement, row: HTMLElement}>} */ ([]);
  /** ticks or unticks the given keys, then redraws the group boxes and the text */
  const set = (/** @type {string[]} */ keys, /** @type {boolean} */ on) => {
    for (const r of rows) if (keys.includes(r.k)) { r.cb.checked = on; r.row.classList.toggle("off", !on); if (on) f.off.delete(r.k); else f.off.add(r.k); }
    sync(); aggiorna(kind);
  };
  const sync = () => {
    for (const g of groups) { const cb = boxes.get(g.id); if (!cb) continue; const n = g.fields.filter(fl => !f.off.has(fl.key)).length; cb.checked = n === g.fields.length; cb.indeterminate = n > 0 && n < g.fields.length; }
    if (all) { all.firstElementChild.disabled = f.off.size === 0; all.lastElementChild.disabled = f.off.size === f.fields.length; }
  };
  /** @type {any} */
  let all = null;
  if (groups.length > 1) {
    all = document.createElement("div"); all.className = "bg-all";
    for (const { id, on } of [{ id: "all", on: true }, { id: "none", on: false }]) {
      const b = document.createElement("button"); b.type = "button"; b.id = `${f.p}-${id}`; b.textContent = t(on ? "bug.all" : "bug.none"); b.title = t(on ? "bug.all.tip" : "bug.none.tip");
      b.addEventListener("click", () => set(f.fields.map(fl => fl.key), on)); all.append(b);
    }
    box.append(all);
  }
  for (const g of groups) {
    let into = box;
    if (g.id) {
      const det = document.createElement("details"), sum = document.createElement("summary"), gcb = document.createElement("input"), nm = document.createElement("span"), body = document.createElement("div");
      det.className = "bg-g"; gcb.type = "checkbox"; gcb.dataset.g = g.id; nm.textContent = t(/** @type {any} */ (GNAMES)[g.id]); gcb.setAttribute("aria-label", nm.textContent); gcb.title = t("bug.grp.tip");
      gcb.addEventListener("change", () => set(g.fields.map(fl => fl.key), gcb.checked));
      sum.title = t("bug.info.tip");
      sum.append(gcb, nm); det.append(sum, body); box.append(det); boxes.set(g.id, gcb); into = body;
    }
    for (const fl of g.fields) {
      const row = document.createElement("label"), cb = document.createElement("input"), nm = document.createElement("span"), pre = document.createElement("pre");
      row.className = "bg-f off"; cb.type = "checkbox"; cb.dataset.k = fl.key; nm.textContent = fl.label; cb.title = t("bug.field.tip");
      cb.addEventListener("change", () => set([fl.key], cb.checked));
      row.append(cb, nm); pre.textContent = fl.lines.join("\n"); into.append(row, pre); rows.push({ k: fl.key, cb, row });
    }
  }
  sync();
}

/** Fills `host` (the body of the contact section) with the fields, the diagnostics list and the actions.
 * @param {HTMLElement} host @param {string} [kind] "bug" (default) or "suggestion" */
export async function mount(host, kind = "bug") {
  if (!document.getElementById(STYLE_ID)) { const st = document.createElement("style"); st.id = STYLE_ID; st.textContent = CSS + "\n" + CSS_GROUPS; document.head.appendChild(st); }
  const p = kind === "suggestion" ? "sug" : "bug", K = KEYS[/** @type {keyof typeof KEYS} */ (kind)], f = (forms[kind] = { host, p, fields: [], off: new Set(), corpo: "" });
  host.innerHTML = `<div class="bg-box">
<label for="${p}-what" class="sr-only"></label>
<div><span data-i18n="bug.public"></span> <a href="https://github.com/mzCommons/mzlab/blob/main/docs/users/privacy.md" target="_blank" rel="noopener noreferrer" data-i18n="bug.privacy" data-i18n-title="bug.data.tip" class="bg-priv"></a></div>
<textarea id="${p}-what" rows="4"></textarea>
<details><summary data-i18n="bug.info.btn" data-i18n-title="bug.info.tip"></summary><div id="${p}-diagtxt"></div></details>
${FEEDBACK_URL ? `<details><summary data-i18n="bug.prev.btn" data-i18n-title="bug.prev.tip"></summary><pre id="${p}-out"></pre></details>` : ""}
<div class="bg-act">${FEEDBACK_URL ? `<button type="button" id="${p}-send" class="bg-go" data-i18n-title="bug.send.tip">${ICO.send}<span data-i18n="bug.review"></span></button>` : ""}<a id="${p}-go"${FEEDBACK_URL ? "" : ' class="bg-go"'} target="_blank" rel="noopener noreferrer" href="#" data-i18n-title="bug.open.tip">${ICO.gh}<span data-i18n="bug.open"></span></a><button type="button" id="${p}-copy" data-i18n-title="bug.copy.tip">${ICO.copy}<span data-i18n="bug.copy"></span></button></div>
<div class="bg-st" id="${p}-st" role="status" aria-live="polite"></div></div>`;
  // the keys of the kind are set here (written whole in KEYS), not in the template: the tooltip inventory reads literal keys only
  q(f, `label[for=${p}-what]`).dataset.i18n = K.what;
  Object.assign(q(f, `#${p}-what`).dataset, { i18nPlaceholder: K.what, i18nTitle: K.tip });
  if (W.I18N) W.I18N.apply(host);
  q(f, `#${p}-what`).addEventListener("input", () => aggiorna(kind));
  q(f, `#${p}-copy`).onclick = async () => {
    const st = q(f, `#${p}-st`);
    try { await clipboardCopy({ "text/plain": f.corpo }); st.textContent = t("bug.copied"); }
    catch (_) { st.textContent = t("bug.copyFail"); }
  };
  const send = q(f, `#${p}-send`);
  if (send) send.onclick = () => invia(kind);
  await raccogli(kind);
  aggiorna(kind);
}

/** the one network call of the panel: a POST of exactly the text of the preview, only after the press; offline or refused → the text stays, «Copy» and the link still work
 * @param {string} kind */
async function invia(kind) {
  const f = forms[kind], st = q(f, `#${f.p}-st`), btn = q(f, `#${f.p}-send`), what = q(f, `#${f.p}-what`).value;
  if (!what.trim()) { st.textContent = t(KEYS[/** @type {keyof typeof KEYS} */ (kind)].empty); return; }
  if (navigator.onLine === false) { st.textContent = t("bug.offline"); return; }
  const payload = carico(kind);
  const answer = W.yesno('<strong id="feedback-warning"></strong><pre id="feedback-preview" tabindex="0"></pre>');
  W.document.getElementById("feedback-warning").textContent = t("bug.confirm");
  W.document.getElementById("feedback-preview").textContent = payload.title + "\n\n" + payload.body;
  // Let Escape cancel this dialog without also dismissing About and losing the draft.
  const dialog = W.document.getElementById("askdlg");
  const stop = (/** @type {KeyboardEvent} */ e) => { if (e.key === "Escape") e.stopPropagation(); };
  dialog.addEventListener("keydown", stop);
  const confirmed = await answer;
  dialog.removeEventListener("keydown", stop);
  dialog.querySelector("#feedback-preview")?.remove();
  if (!confirmed || !f.host.isConnected) return;
  btn.disabled = true; st.textContent = t("bug.sending");
  try {
    const r = await fetch(FEEDBACK_URL, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(payload) });
    if (!r.ok) throw new Error(String(r.status));
    const j = await r.json();
    if (forms[kind] !== f || !f.host.isConnected) return;
    if (q(f, `#${f.p}-what`).value === what) q(f, `#${f.p}-what`).value = "";
    aggiorna(kind);      // aggiorna clears the status line: the thanks goes after it
    st.textContent = (W.I18N ? W.I18N.t("bug.sent", { n: j.number }) : "#" + j.number);
  } catch (_) { st.textContent = t("bug.sendFail"); }
  btn.disabled = false;
}

/** exactly what «Send» posts (and the preview shows): kind, title, body cut to what the Worker takes
 * @param {string} kind */
function carico(kind) {
  const f = forms[kind], what = q(f, `#${f.p}-what`).value, tp = TIPI[/** @type {keyof typeof TIPI} */ (kind)];
  const body = f.corpo.length > FEEDBACK_MAX ? f.corpo.slice(0, FEEDBACK_MAX - 80).replace(/[\uD800-\uDBFF]$/, "") + "\n\n" + t("bug.cut") : f.corpo;
  return { kind: tp.label, title: titolo(what, t(KEYS[/** @type {keyof typeof KEYS} */ (kind)].empty), tp.prefix), body };
}

/** @param {string} kind */
function aggiorna(kind) {
  const f = forms[kind];
  if (!f || !f.host.isConnected) return;
  const what = q(f, `#${f.p}-what`).value, body = rapporto({ what, kind, diag: righe(f.fields, f.off) }, t);
  f.corpo = body;
  const prev = q(f, `#${f.p}-out`);
  if (prev) { const c = carico(kind); prev.textContent = c.title + "\n\n" + c.body; }
  q(f, `#${f.p}-go`).href = urlIssue({ kind }).url;
  q(f, `#${f.p}-st`).textContent = "";
}

W.BUGREP = { mount, corpo: (/** @type {string} */ kind = "bug") => (forms[kind] ? forms[kind].corpo : "") };
