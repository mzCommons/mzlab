// @ts-strict
// @ts-check
// The read-only phone view of the feature tables (PHONE-VIEWER): a list of the `.mzfeat` tables, then one feature at a time with one slot at a time behind tabs.
// An ES module, loaded by telefono-scheda.js on the first press of "View tables". It starts no run and no engine of the Flow: only the viewer modules of the package (the sample
// session PIPEQC and the Slots grid TPSLOTS) and the two small .wasm of the table (`table_entry`, `table_slots`). Every number comes from Rust (`tables/1`, `feature-slots/1`; the charts from the
// `.mztraces` file, `row_traces_set/1`, that `mzlab-cli table row --id all --traces` writes beside the table: a phone holds no .mzidx); this file only lays them out.
const G = /** @type {any} */ (window);
/** @param {string} k @param {any} [p] */
const t = (k, p) => G.I18N.t(k, p);
/** @param {string} tag @param {Record<string, any>} [attrs] @param {...(Node | string | null)} kids @returns {HTMLElement} */
const h = (tag, attrs, ...kids) => {
  const e = document.createElement(tag);
  for (const k in attrs || {}) { const v = /** @type {any} */ (attrs)[k]; if (k === "text") e.textContent = v; else if (k.startsWith("on")) e.addEventListener(k.slice(2), v); else if (v !== false && v != null) e.setAttribute(k, v === true ? "" : v); }
  for (const c of kids) if (c) e.append(c);
  return e;
};
const base = new URL("static/", document.baseURI).href;
// the viewer modules of the package, in this order (the .wasm of the table are fetched by PIPEQC, the first time a table is read)
const SCRIPTS = ["mzfinder/25_untarget.js", "mzfinder/33_pipeline_view.js", "mzfinder/36_feature_qc.js", "mzfinder/44_tp_riga.js", "mzfinder/48_tp_slots.js"];
const HEAD = 1048576;      // `tables/1` reads the meta alone: the head of the file and its size are enough
const OPFS = ["mzlab", "flow", "live"];

/** @type {Promise<void> | null} */ let loaded = null;
// the data table of each chart (TDATI, the T key) is the same module as in the Data view; it escapes with the page's `EH`, which the phone does not load
const load = () => loaded || (loaded = (async () => {
  for (const s of SCRIPTS) await G.loadScript(s);
  if (!G.EH) G.EH = (/** @type {unknown} */ x) => String(x).replace(/[&<>"]/g, c => /** @type {any} */ ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
  await G.loadScript("m:tdati.js");
})().catch(e => { loaded = null; throw e; }));

/** the files with the extension `ext` the Flow of this browser keeps in OPFS (none on a phone that never ran one) @param {RegExp} ext @returns {Promise<File[]>} */
async function fromBrowser(ext) {
  try {
    let dir = await navigator.storage.getDirectory();
    for (const p of OPFS) dir = await dir.getDirectoryHandle(p);
    /** @type {File[]} */ const out = [];
    for await (const [name, handle] of /** @type {any} */ (dir).entries()) if (ext.test(name)) out.push(await handle.getFile());
    return out;
  } catch (_) { return []; }
}

/** a `.mztraces` file (`row_traces_set/1`): its header, and where each line starts so that the `row_traces/2` of one feature is read when that feature is shown (the file can be large)
 * @param {File} f @returns {Promise<{ sha: string, name: string, get: (id: number) => Promise<any> }>} */
async function readTraces(f) {
  const starts = [0], rd = f.stream().getReader();
  for (let at = 0; ;) {
    const { done, value } = await rd.read(); if (done) break;
    for (let i = 0; i < value.length; i++) if (value[i] === 10) starts.push(at + i + 1);
    at += value.length;
  }
  const head = JSON.parse(await f.slice(0, (starts[1] || 0) - 1).text()), at = new Map(/** @type {number[]} */ (head.ids).map((id, i) => [id, i]));
  if (head.schema !== "row_traces_set/1" || head.ids.length !== starts.length - 2) throw new Error("traces");
  return { sha: head.table_sha256, name: f.name, get: async id => at.has(id) ? JSON.parse(await f.slice(starts[/** @type {number} */ (at.get(id)) + 1], starts[/** @type {number} */ (at.get(id)) + 2] - 1).text()) : null };
}

/** the `tables/1` entry of a file, by the table .wasm @param {File} f */
async function entryOf(f) {
  const m = await G.PIPEQC.engine(base, "table"), head = new Uint8Array(await f.slice(0, HEAD).arrayBuffer());
  return JSON.parse(m.table_entry((/** @type {any} */ _, /** @type {number} */ off, /** @type {number} */ len) => head.slice(off, off + len), f.size, f.name, ""));
}

/** @param {HTMLElement} root the container inside #phone */
function mount(root) {
  root.replaceChildren();
  const note = h("p", { class: "phv-note", role: "status" }), list = h("ul", { class: "phv-list" }), pick = /** @type {HTMLInputElement} */ (h("input", { type: "file", hidden: true, multiple: true, accept: ".mzfeat,.mztraces,.json", "aria-label": t("phone.tables.pick") }));
  const back = h("button", { type: "button", class: "phv-btn", text: t("phone.tables.back"), onclick: () => root.dispatchEvent(new CustomEvent("phview:close")) });
  const view = h("div", { class: "phv-table", hidden: true });
  const home = h("div", { class: "phv-home" }, h("h2", { text: t("phone.tables.title") }), h("p", { class: "phv-ro", text: t("phone.tables.readonly") }), list, note, pick,
    h("button", { type: "button", class: "phv-btn", text: t("phone.tables.open"), onclick: () => pick.click() }), back);
  root.append(home, view);
  /** @type {File[]} */ const files = [], traceFiles = [], linkFiles = [];

  /** the traces file made for this table (its header holds the SHA-256 of the table), if the phone has one @param {string} sha */
  async function tracesFor(sha) {
    for (const f of traceFiles) { try { const r = await readTraces(f); if (r.sha === sha) return r; } catch (_) { /* not a traces file: skipped */ } }
    return null;
  }

  /** @param {File} f */
  async function openTable(f) {
    note.textContent = t("phone.tables.reading");
    try {
      const bytes = new Uint8Array(await f.arrayBuffer()), data = G.PIPEV.readFeat(bytes);
      // the files and the polarity of the table, as its meta writes them (the same reading as the Feature table view of the Flow)
      const inputs = Array.isArray(data.meta && data.meta.inputs) ? data.meta.inputs : [], names = inputs.map((/** @type {any} */ i) => String((i && i.name) || "").replace(/\.(mzidx|mzml)$/i, ""));
      // no pool: the traces need the .mzidx of the series, which this phone does not hold, and the Slots grid says so
      const session = await G.PIPEQC.open({ base, bytes, names, inputs, pol: data.meta && data.meta.polarity < 0 ? -1 : 1, output: f.name, pool: async () => { throw new Error("traces"); } });
      const ids = Array.from({ length: data.rows }, (_, i) => (data.id ? data.id[i] : i));
      const links = ids.length ? [await linksFor(linkFiles, session, ids[0]), await pillarsFor(linkFiles, session, ids[0])].filter(Boolean).join(" ") : "";
      note.textContent = "";
      home.hidden = true; view.hidden = false;
      feature(view, session, ids, f.name, await tracesFor(session.sha), links, () => { view.hidden = true; home.hidden = false; });
    } catch (e) { note.textContent = fail(e); }
  }

  /** @param {File[]} fs */
  async function draw(fs) {
    list.replaceChildren(); let bad = 0;
    for (const f of fs) {
      try {
        const e = await entryOf(f), pol = e.polarity ? " " + t(e.polarity > 0 ? "phone.tables.pos" : "phone.tables.neg") : "";
        list.append(h("li", {}, h("button", { type: "button", class: "phv-item", "aria-label": t("phone.tables.openOne", { name: e.name }), onclick: () => openTable(f) },
          h("strong", { text: e.name.replace(/\.mzfeat$/i, "") + pol }), h("small", { text: t("phone.tables.facts", { rows: e.rows, files: e.files }) }))));
      } catch (_) { bad++; }
    }
    note.textContent = bad ? t("phone.tables.skipped", { n: bad }) : list.children.length ? "" : t("phone.tables.empty");
  }
  // the table and its traces can be chosen together; the first table opens, the traces are matched to it by the SHA-256 in their header
  pick.addEventListener("change", () => {
    const all = [...(pick.files || [])]; pick.value = ""; traceFiles.push(...all.filter(f => /\.mztraces$/i.test(f.name))); linkFiles.push(...all.filter(f => /\.json$/i.test(f.name)));
    const tab = all.filter(f => /\.mzfeat$/i.test(f.name)); if (!tab.length) { note.textContent = t("phone.tables.needTable"); return; }
    files.push(...tab.filter(f => !files.some(g => g.name === f.name && g.size === f.size))); draw(files); openTable(tab[0]);
  });
  note.textContent = t("phone.tables.reading");
  Promise.all([fromBrowser(/\.mztraces$/i), fromBrowser(/\.mzfeat$/i)]).then(([tr, found]) => { traceFiles.push(...tr); files.unshift(...found); return draw(files); }).catch(e => { note.textContent = fail(e); });
}

/** an error of the engine or the page as one sentence with its context @param {any} e */
const fail = e => t("phone.tables.fail") + " " + (e && e.key ? t(e.key, e.params) : String((e && e.message) || e));

/** the `schema` of a chosen .json, "" when it is not JSON @param {string} text */
const schemaOf = text => { try { return String((JSON.parse(text) || {}).schema || ""); } catch (_) { return ""; } };

/** the ms2links/1 of features.ms2_link chosen beside the tables: the first the engine accepts for this table (its row ids and m/z) goes to the MS2 slot.
 * A chosen file of another table says so (err.ms2links.table), never a silent mismatch. The line to show, empty without a links file @param {File[]} files the chosen .json @param {any} session @param {number} id */
async function linksFor(files, session, id) {
  let why = "";
  for (const f of files) {
    try {
      const text = await f.text();
      if (schemaOf(text) === "pillars/1") continue;               // a pillars file goes to the link slot (pillarsFor)
      await session.useLinks(text, id);
      return t("phone.feature.links", { name: f.name, n: (JSON.parse(text).links || []).length });
    } catch (e) { why = why || t("phone.feature.linksOther", { name: f.name }) + " " + (/** @type {any} */ (e).key ? t(/** @type {any} */ (e).key, /** @type {any} */ (e).params) : String(/** @type {any} */ (e).message || e)); }
  }
  return why;
}

/** the pillars/1 of tp.pillars chosen beside the tables: the one made for this table (its `table.sha256`, never its name) goes to the link slot, checked by the engine.
 * A pillars file of another table says so (err.pillars.table). The line to show, empty without a pillars file @param {File[]} files the chosen .json @param {any} session @param {number} id */
async function pillarsFor(files, session, id) {
  const all = [];
  for (const f of files) { const text = await f.text(); if (schemaOf(text) === "pillars/1") all.push({ f, text }); }
  const mine = (/** @type {{ text: string }} */ x) => ((JSON.parse(x.text) || {}).table || {}).sha256 === session.sha;
  all.sort((x, y) => Number(mine(y)) - Number(mine(x)));
  let why = "";
  for (const { f, text } of all) {
    try {
      await session.usePillars(text, id);
      return t("phone.feature.pillars", { name: f.name, n: (JSON.parse(text).rows || []).length });
    } catch (e) { why = why || t("phone.feature.pillarsOther", { name: f.name }) + " " + (/** @type {any} */ (e).key ? t(/** @type {any} */ (e).key, /** @type {any} */ (e).params) : String(/** @type {any} */ (e).message || e)); }
  }
  return why;
}

/** one feature at a time: the header, the tabs of the slots (one shown), previous and next; `traces` is the `.mztraces` of the table, if there is one
 * @param {HTMLElement} host @param {any} session @param {number[]} ids @param {string} name @param {{ get: (id: number) => Promise<any> } | null} traces @param {string} links the line of the MS2 links and pillars files (linksFor, pillarsFor) @param {() => void} close */
function feature(host, session, ids, name, traces, links, close) {
  host.replaceChildren();
  let at = 0, slot = "xic", seq = 0;
  const head = h("h2", { class: "phv-head" }), sub = h("p", { class: "phv-sub" }), tabs = h("div", { class: "phv-tabs", role: "tablist", "aria-label": t("phone.feature.slots") });
  const panel = h("div", { class: "tp phv-panel", role: "tabpanel", tabindex: "0" }), say = h("p", { class: "phv-note", role: "status" });
  const prev = /** @type {HTMLButtonElement} */ (h("button", { type: "button", class: "phv-btn", text: "‹", "aria-label": t("phone.feature.prev"), onclick: () => go(at - 1) }));
  const next = /** @type {HTMLButtonElement} */ (h("button", { type: "button", class: "phv-btn", text: "›", "aria-label": t("phone.feature.next"), onclick: () => go(at + 1) }));
  const pos = h("span", { class: "phv-pos", role: "status" });
  const field = /** @type {HTMLInputElement} */ (h("input", { type: "number", inputmode: "numeric", min: "0", "aria-label": t("phone.feature.id") }));
  const goto = h("button", { type: "button", class: "phv-btn", text: t("phone.feature.go"), onclick: () => { const i = ids.indexOf(Number(field.value)); if (i < 0) say.textContent = t("phone.feature.none", { id: field.value }); else go(i); } });
  field.addEventListener("keydown", e => { if (e.key === "Enter") goto.click(); });
  host.append(h("button", { type: "button", class: "phv-btn", text: t("phone.tables.back"), onclick: close }), head, sub, ...(links ? [h("p", { class: "phv-note", "data-links": "", text: links })] : []), tabs, panel, say,
    h("div", { class: "phv-nav" }, prev, pos, next), h("div", { class: "phv-find" }, field, goto));

  /** @param {number} i */
  async function go(i) {
    if (i < 0 || i >= ids.length) return;
    at = i; const mine = ++seq, id = ids[i];
    pos.textContent = t("phone.feature.of", { n: i + 1, total: ids.length }); prev.disabled = i === 0; next.disabled = i === ids.length - 1; say.textContent = "";
    head.textContent = t("phone.feature.title", { id }); sub.textContent = ""; tabs.replaceChildren(); panel.replaceChildren();
    try {
      const [doc, w, tr] = await Promise.all([session.slots(id), session.row(id), traces ? traces.get(id) : null]);
      if (mine !== seq) return;                                      // a later press already asked for another feature
      sub.textContent = t("phone.feature.facts", { mz: Number(doc.mz).toFixed(4), rt: Number(doc.rt).toFixed(2), name });
      // the charts are TPRIGA's, from the traces of Rust; a feature without them says why in the place of the chart
      const why = t(traces ? "phone.feature.notIn" : "phone.feature.traces");
      G.TPSLOTS.fill(panel, doc, tr ? { ...G.PIPEQC.traceModel(tr, w.cells, doc.mz), ...G.PIPEQC.peakOf(w), missing: { spectrum: t("phone.feature.noSpec") } } : { xic: [], missing: { xic: why, spectrum: why } });
      /** @type {HTMLElement[]} */ const cards = [...panel.querySelectorAll(".tpsl-card")];
      const pick = (/** @type {string} */ key, /** @type {boolean} */ focus) => {
        slot = key;
        for (const c of cards) c.hidden = c.dataset.slot !== key;
        for (const b of /** @type {HTMLElement[]} */ ([...tabs.children])) { const on = b.dataset.slot === key; b.setAttribute("aria-selected", String(on)); b.tabIndex = on ? 0 : -1; if (on && focus) b.focus(); }
        panel.setAttribute("aria-labelledby", "phv-tab-" + key);
      };
      if (!cards.some(c => c.dataset.slot === slot) && cards.length) slot = /** @type {string} */ (cards[0].dataset.slot);
      for (const c of cards) {
        const key = /** @type {string} */ (c.dataset.slot), label = (c.querySelector("h4 span") || {}).textContent || key;
        tabs.append(h("button", { type: "button", role: "tab", id: "phv-tab-" + key, class: "phv-tab", "data-slot": key, "data-state": c.dataset.state, text: label, onclick: () => pick(key, false) }));
      }
      tabs.addEventListener("keydown", e => {
        const bs = /** @type {HTMLElement[]} */ ([...tabs.children]), k = bs.findIndex(b => b.dataset.slot === slot), d = e.key === "ArrowRight" ? 1 : e.key === "ArrowLeft" ? -1 : e.key === "Home" ? -k : e.key === "End" ? bs.length - 1 - k : 0;
        if (d) { e.preventDefault(); pick(/** @type {string} */ (bs[(k + d + bs.length) % bs.length].dataset.slot), true); }
      }, { once: false });
      pick(slot, false);
    } catch (e) { if (mine === seq) say.textContent = fail(e); }
  }
  go(0);
}

/** the entry point of telefono-scheda.js: loads the viewer modules and shows the list into `root` @param {HTMLElement} root @returns {Promise<void>} */
G.PHONE_TABLES = { open: async (/** @type {HTMLElement} */ root) => { await load(); mount(root); } };
