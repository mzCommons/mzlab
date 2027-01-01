// @ts-check
// Save and apply a panel layout (`layout/1`, docs/agenti/layout.md). The page writes the arrangement of the Data panels as a small JSON file and reads it back on the current file or on
// every open file of the tab. The engine checks the file (route `lr_layout_check`: the same bytes as `mzlab-cli layout check --data`), the page only turns panels into the
// document and the document into panels. A panel a file cannot show is skipped and listed in a notice, never an error. Lazy (loadScript("m:view-layout.js")).
const W = /** @type {any} */ (window);
const t = (/** @type {string} */ k, /** @type {any} */ p = {}) => I18N.t(k, p);

/** the kinds of panel a layout holds */
const TYPES = ["chrom", "spec", "xic", "mrm", "map"];
/** recent layouts kept in the browser (name and text); a layout is a few hundred bytes */
const RECENT_MAX = 8, MAX_BYTES = 1 << 20;
const recentKey = () => NOMI.KEY("layout.recent");

/** @returns {{ name: string, text: string }[]} */
function recentList() {
  try {
    const a = JSON.parse(localStorage.getItem(recentKey()) || "[]");
    return Array.isArray(a) ? a.filter(x => x && typeof x.name === "string" && typeof x.text === "string").slice(0, RECENT_MAX) : [];
  } catch (_) { return []; }
}
function remember(/** @type {string} */ name, /** @type {string} */ text) {
  const list = [{ name, text }, ...recentList().filter(x => x.text !== text)].slice(0, RECENT_MAX);
  try { localStorage.setItem(recentKey(), JSON.stringify(list)); } catch (_) { /* optional: no storage, no recent list */ }
}

/** a number the panel holds as the text of a range end: the text the page would show, never re-rounded */
const txt = (/** @type {unknown} */ v) => (typeof v === "number" && isFinite(v) ? String(v) : "");
const range = (/** @type {unknown} */ a) => (Array.isArray(a) && a.length === 2 && typeof a[0] === "number" && typeof a[1] === "number" ? [txt(a[0]), txt(a[1])] : undefined);
/** keeps only the members that are set */
const clean = (/** @type {Record<string, any>} */ o) => Object.fromEntries(Object.entries(o).filter(([, v]) => v !== undefined && v !== null && v !== ""));

const polarity = (/** @type {unknown} */ v) => v === "positive" || v === "negative" ? v : null;

/** one panel of the page as a `layout/1` panel (a panel of another kind, a UV or detector trace, or a UV map is left out: `layout/1` holds mass spectra only) */
function fromPanel(/** @type {any} */ p) {
  if (!TYPES.includes(p.type) || p._pre || p.uv || p.mapKind === "pda" || /^(pda|press|reg|an:)/.test(String(p.kind || ""))) return null;
  const row = p.full && Number.isInteger(p.riga) && p.riga >= 0 ? p.riga : undefined;
  const o = { type: p.type, title: typeof p.title === "string" ? p.title : undefined, row };
  switch (p.type) {
  case "chrom": return clean({ ...o, trace: p.kind, rt_range: range(p.zoom), display: clean({ smooth: p.smooth || undefined, log: p.log || undefined, mode: p.mode }) });
  case "xic": {
    const traces = p.traces || [];
    // Windows can share a mass. Keep their order, including unsigned slots.
    const polarities = traces.map((/** @type {any} */ x) => polarity(x.polarity));
    return clean({ ...o, mz: traces.map((/** @type {any} */ x) => String(x.mz)).join(" "), tol: String(p.tol ?? ""), rt_range: range(p.zoom),
      display: clean({ polarities: polarities.some(Boolean) ? polarities : undefined, smooth: p.smooth || undefined, log: p.log || undefined, mode: p.mode }) });
  }
  case "mrm": return clean({ ...o, rt_range: range(p.zoom), display: clean({ transitions: p.tr?.length ? [p.tr].flat() : undefined, smooth: p.smooth || undefined, log: p.log || undefined, mode: p.mode, area: p.area === false ? false : undefined }) });
  case "spec": return clean({ ...o, level: p.level, rt_range: p.r0 != null && p.r1 != null ? [txt(p.r0), txt(p.r1)] : undefined, mz_range: range(p.zoom), display: clean({ rel: p.rel ?? undefined, sticks: p.sticks || undefined, dots: p.dots || undefined, nlab: p.nlab, thr: p.thr }) });
  default: return clean({ ...o, rt_range: range(p.zoom), mz_range: range(p.zoomY), display: clean({ scale: p.scale, norm: p.norm }) });
  }
}

/** the `layout/1` document of the panels of the tab in use */
function capture(/** @type {string} */ name) {
  const panels = E.panels.filter((/** @type {any} */ p) => p.tab === E.tab).map(fromPanel).filter(Boolean);
  const made_on = E.files.filter((/** @type {any} */ f) => f.vis && !f.gone && f.kind === E.tab).map((/** @type {any} */ f) => String(f.file));
  return { schema: "layout/1", name, made_on, panels };
}

const num = (/** @type {unknown} */ s) => { const v = typeof s === "string" && s.trim() !== "" ? Number(s.replace(",", ".")) : NaN; return isFinite(v) ? v : null; };
const pair = (/** @type {any} */ a) => { const x = Array.isArray(a) ? [num(a[0]), num(a[1])] : null; return x && x[0] != null && x[1] != null && x[0] < x[1] ? x : null; };

/** the choice of transitions of an MRM panel (p.tr): "" = automatic, one key, or a list. They are the keys of the chart, not channel ids, so they are a display option and not the trace. */
const picked = (/** @type {any} */ v) => { const a = [v ?? []].flat().filter((/** @type {any} */ x) => typeof x === "string" && x); return a.length > 1 ? a : a[0] || ""; };
/** Layouts saved before 23 Dec 2026 have those keys in `trace`, where the engine refuses a list: they open like the new ones. */
function current(/** @type {string} */ text) {
  let v; try { v = JSON.parse(text); } catch (_) { return text; }      // not JSON: the engine says so
  const old = Array.isArray(v?.panels) ? v.panels.filter((/** @type {any} */ p) => p && ESP.mrm(p) && (Array.isArray(p.trace) || /^[\d.]+(>[\d.]+)?$|^__all$/.test(p.trace || ""))) : [];
  old.forEach((/** @type {any} */ p) => { p.display = { ...p.display, transitions: [p.trace].flat() }; delete p.trace; });
  return old.length ? JSON.stringify(v) : text;
}

/** the options addPanel takes for a layout panel, for the file index `k` (null: the panels that show every ticked file) */
function toOptions(/** @type {any} */ lp, /** @type {number | null} */ k) {
  const d = lp.display || {}, o = /** @type {Record<string, any>} */ ({ title: typeof lp.title === "string" ? lp.title : undefined });
  const zoom = pair(lp.rt_range);
  switch (lp.type) {
  case "chrom": Object.assign(o, { kind: lp.trace || "tic", ks: k == null ? null : [k], zoom, smooth: !!d.smooth, log: !!d.log, mode: d.mode }); break;
  case "xic": {
    const mzs = String(lp.mz || "").split(/[\s;]+/).map(num).filter(v => v != null);
    const signs = Array.isArray(d.polarities) && d.polarities.length === mzs.length ? d.polarities : [];
    const traces = mzs.map((mz, i) => ({ id: E.seq++, mz, w: null, label: "m/z " + mz, polarity: polarity(signs[i]) ?? undefined }));
    Object.assign(o, { traces, zoom, smooth: !!d.smooth, log: !!d.log, mode: d.mode });
    const tol = num(lp.tol); if (tol != null) o.tol = tol;
    break;
  }
  case "mrm": Object.assign(o, { tr: picked(d.transitions), zoom, smooth: !!d.smooth, log: !!d.log, mode: d.mode, area: d.area !== false }); break;
  case "spec": {
    const r = pair(lp.rt_range);
    Object.assign(o, { k: k ?? 0, level: Number.isInteger(lp.level) ? lp.level : undefined, r0: r ? r[0] : null, r1: r ? r[1] : null, zoom: pair(lp.mz_range),
      rel: typeof d.rel === "boolean" ? d.rel : undefined, sticks: !!d.sticks, dots: !!d.dots, nlab: d.nlab, thr: d.thr });
    break;
  }
  default: Object.assign(o, { k: k ?? 0, zoom, zoomY: pair(lp.mz_range), scale: d.scale, norm: d.norm });
  }
  return Object.fromEntries(Object.entries(o).filter(([, v]) => v !== undefined));
}

/** `channels/1` text of a file, as the page reads it */
async function channelsText(/** @type {number} */ k) {
  const r = await fetch(`api/channels?k=${k}`);
  return r.ok ? await r.text() : "";
}

/** the engine's check of a layout text against the files: the `layout_check/1` document */
async function check(/** @type {string} */ layout, /** @type {{ name: string, channels: string }[]} */ files) {
  const r = await (await W.MZLAB_RUST_READY).rpc({ op: "lr_layout_check", body: JSON.stringify({ layout, files }) });
  return JSON.parse(r.info);
}

/**
 * Apply a layout text. `scope` is "current" (the file in use) or "all" (every file of the tab). The panels of the tab are replaced; what a file cannot show is returned in `skipped`.
 * @returns {Promise<{ made: number, skipped: { panel: number, type: string, reason: string, file: string }[], problems: number }>}
 */
async function apply(/** @type {string} */ text, /** @type {"current" | "all"} */ scope) {
  const files = /** @type {any[]} */ (scope === "all" ? tabFiles().filter((/** @type {any} */ f) => f.vis !== false) : [E.files[E.cur]].filter(Boolean));
  if (!files.length) return { made: 0, skipped: [], problems: 0 };
  text = current(text);
  const doc = await check(text, await Promise.all(files.map(async f => ({ name: String(f.file), channels: await channelsText(f.k ?? E.files.indexOf(f)) }))));
  if (!doc.ok) return { made: 0, skipped: [], problems: doc.problems.length };
  const layout = JSON.parse(text), skipped = /** @type {{ panel: number, type: string, reason: string, file: string }[]} */ ([]);
  const fits = (/** @type {number} */ i, /** @type {number} */ f) => { const row = doc.files[f].panels[i]; if (row.skipped) skipped.push({ panel: i, type: row.type, reason: row.reason, file: doc.files[f].file }); return !row.skipped; };
  const plan = /** @type {{ lp: any, k: number | null }[]} */ ([]);
  layout.panels.forEach((/** @type {any} */ lp, /** @type {number} */ i) => {
    if (["spec", "map"].includes(lp.type)) files.forEach((f, j) => { if (fits(i, j)) plan.push({ lp, k: f.k ?? E.files.indexOf(f) }); });
    else if (files.some((_, j) => doc.files[j].panels[i].skipped === false)) {
      files.forEach((_, j) => { if (doc.files[j].panels[i].skipped) fits(i, j); });
      plan.push({ lp, k: scope === "all" || !["chrom"].includes(lp.type) ? null : files[0].k ?? E.files.indexOf(files[0]) });
    } else files.forEach((_, j) => fits(i, j));
  });
  E.panels.filter((/** @type {any} */ p) => p.tab === E.tab).forEach((/** @type {any} */ p) => closePanel(p));
  for (const { lp, k } of plan) reopenOptions(lp, k);
  relayout(); fitHost(); renderFileList(); uiSave(); redrawAll();
  return { made: plan.length, skipped, problems: 0 };
}
function reopenOptions(/** @type {any} */ lp, /** @type {number | null} */ k) { return addPanel(lp.type, { ...toOptions(lp, k), tab: E.tab }); }

// ------------------------------------------------------------------ the two windows
function dialog(/** @type {string} */ id, /** @type {string} */ html) {
  document.getElementById(id)?.remove();
  const d = document.createElement("dialog");
  d.id = id; d.setAttribute("aria-labelledby", id + "-h"); d.innerHTML = html;  // html comes from h`` (escaped)
  document.body.append(d); d.addEventListener("close", () => d.remove());
  return d;
}
const safeName = (/** @type {string} */ s) => s.trim().replace(/[\\/:*?"<>|]+/g, "-").slice(0, 60) || "layout";

/** the «Save layout» window: a name, then the file */
function save() {
  const n = capture("").panels.length;
  const d = dialog("vl-save", h`<h3 id="vl-save-h">${t("vl.save.title")}</h3>${n
    ? raw(h`<p class="sm muted" id="vl-save-n">${t("vl.save.count", { n })}</p>
      <div class="exf"><label for="vl-name">${t("vl.name")}</label><input id="vl-name" type="text" maxlength="60" autocomplete="off" value="${t("vl.name.default")}"></div>
      <div class="row"><button type="button" class="bt" id="vl-do">${t("vl.save.do")}</button></div>`)
    : raw(h`<p role="status" id="vl-save-n">${t("vl.save.none")}</p>`)}`);
  d.querySelector("#vl-do")?.addEventListener("click", () => {
    const name = /** @type {HTMLInputElement} */ (d.querySelector("#vl-name")).value.trim() || t("vl.name.default");
    const text = JSON.stringify(capture(name), null, 2) + "\n";
    remember(name, text);
    saveBlob(new Blob([text], { type: "application/json" }), safeName(name) + ".layout.json");
    d.close();
  });
  d.showModal();
  /** @type {HTMLElement | null} */ (d.querySelector("#vl-name, button"))?.focus();
}

/** the «Apply layout» window: a layout file or a recent one, then the current file or every open file */
function open() {
  const rec = recentList();
  const recent = rec.length ? raw(h`<p class="sm muted">${t("vl.recent")}</p><ul id="vl-recent" style="list-style:none;margin:0;padding:0">${rec.map((r, i) => raw(h`<li><button type="button" class="bt" data-i="${i}">${r.name}</button></li>`))}</ul>`) : "";
  const d = dialog("vl-apply", h`<h3 id="vl-apply-h">${t("vl.apply.title")}</h3>
    <fieldset class="exf"><legend class="sm">${t("vl.scope")}</legend>
      <label><input type="radio" name="vl-scope" value="current" checked> ${t("vl.scope.current")}</label>
      <label><input type="radio" name="vl-scope" value="all"> ${t("vl.scope.all")}</label></fieldset>
    <div class="row"><button type="button" class="bt" id="vl-pick">${t("vl.pick")}</button><input type="file" id="vl-file" accept=".json,application/json" hidden aria-label="${t("vl.pick")}"></div>
    ${recent}
    <p id="vl-note" role="status" class="sm" aria-live="polite"></p>`);
  const note = /** @type {HTMLElement} */ (d.querySelector("#vl-note"));
  const scope = () => /** @type {"current" | "all"} */ (/** @type {HTMLInputElement} */ (d.querySelector("input[name=vl-scope]:checked")).value);
  const run = async (/** @type {string} */ text, /** @type {string} */ name) => {
    note.textContent = t("vl.working");
    try {
      const r = await apply(text, scope());
      if (r.problems) { note.textContent = t("vl.problems", { n: r.problems }); return; }
      remember(name, text);
      const why = (/** @type {string} */ k) => k === "no_mrm" ? t("vl.why.no_mrm") : k === "no_spectra" ? t("vl.why.no_spectra") : k === "no_full_scan" ? t("vl.why.no_full_scan") : t("vl.why.no_trace");
      if (!r.skipped.length) { d.close(); W.toast?.(t("vl.done", { n: r.made })); return; }
      note.innerHTML = h`${t("vl.done.skipped", { n: r.made, m: r.skipped.length })}<ul>${r.skipped.map(x => raw(h`<li>${t("vl.skipped.row", { n: x.panel + 1, type: x.type, file: x.file, reason: why(x.reason) })}</li>`))}</ul>`;
    } catch (e) { note.textContent = t("vl.fail", { detail: String((e && /** @type {any} */ (e).message) || e) }); }
  };
  const file = /** @type {HTMLInputElement} */ (d.querySelector("#vl-file"));
  d.querySelector("#vl-pick")?.addEventListener("click", () => file.click());
  file.addEventListener("change", async () => {
    const f = file.files?.[0]; if (!f) return;
    if (f.size > MAX_BYTES) { note.textContent = t("vl.tooBig", { name: f.name }); return; }
    await run(await f.text(), f.name.replace(/\.layout\.json$|\.json$/i, ""));
  });
  d.querySelector("#vl-recent")?.addEventListener("click", ev => {
    const b = /** @type {HTMLElement} */ (ev.target).closest("button[data-i]"); if (!b) return;
    const r = rec[Number(/** @type {HTMLElement} */ (b).dataset.i)]; if (r) void run(r.text, r.name);
  });
  d.showModal();
  /** @type {HTMLElement} */ (d.querySelector("#vl-pick")).focus();
}

W.VIEWLAYOUT = { save, open, capture, apply };
