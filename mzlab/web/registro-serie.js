// @ts-strict
// The instrument parameters of a Thermo .raw as chromatogram kind «Instrument parameters» (p.kind = "reg", p.reg = id of the series): what the status log sampled over time (temperatures,
// voltages, spray current, vacuum, gas) and the numeric fields of the scan trailer that change (injection time, AGC, lock mass), each one drawn like an analog trace. The events the instrument
// reported (error log: warnings, errors, calibrations) are a list, not a trace: `events` opens it. Loaded as a module after the classic scripts; pannelli.js and grafici.js use window.REGISTRO.
// The list of the series comes in `method/1.log_series` (api/metodo), the events in `method/1.log`; the points are asked one series at a time (api/registro, engine worker `natregistro`).
// A file with no such list (an mzML, a .wiff) has no entry: the kind is offered only when a file of the tab has series.

/** @typedef {{ id: string, group?: string, name: string, unit?: string, n: number, min: number, max: number }} Voce */

// files of a tab asked for their list (the others are mzML or other makers' files with no log)
const MAX_FILES = 8;
const MAX_POINTS = 2000;                               // min/max pairs kept per series on screen
/** @type {WeakMap<object, Voce[] | null | undefined>} file object (names can repeat) -> its list (null: none; undefined: being asked) */
const LISTS = new WeakMap();
/** @typedef {{ t_min: number, text: string, level?: string }} Evento */
/** @type {WeakMap<object, Evento[]>} file object -> the entries of its error log that have a time (the instrument's events); absent until the file is asked */
const EVENTS = new WeakMap();

/** @typedef {{ list: Voce[] | null, events: Evento[] }} Letto what the engine says about the log of a file */
/** @type {WeakMap<object, Letto>} the settled requests of CACHE -> their answer, so the next object of the same file takes it at once */
const READ = new WeakMap();
const keyOf = (/** @type {{ k: number }} */ f) => `reglist|${f.k}`;

/** The log of file `f`, asked once per index: every file added to the list makes new file objects, and CACHE keeps the answers by index as long as the
 *  indexes hold (explore.js bootSession0), else opening N files one by one asks N times. A failed read is not kept. @param {{ k: number, file: string }} f */
function read(f) {
  const pr = /** @type {Promise<Letto>} */ (memo(keyOf(f), async () => {
    const d = ((await J(`api/metodo?k=${f.k}`)) || {}).method;
    const events = (d && Array.isArray(d.log) ? d.log : []).filter((/** @type {Evento} */ x) => typeof x.t_min === "number" && x.text);
    const l = d && Array.isArray(d.log_series) ? d.log_series : [];
    // the list is in the document of any file that came from a .raw; the series are served only when the file is read by the engine as such: one request tells
    const served = l.length && await J(`api/registro?k=${f.k}&id=${encodeURIComponent(l[0].id)}`).then(() => true, () => false);
    return { list: served ? l : null, events };
  }));
  pr.then(r => READ.set(pr, r), () => {});
  return pr;
}

/** @param {{ k: number, file: string }} f */
async function ask(f) {
  LISTS.set(f, undefined);
  await CHROM1.ready;
  /** @type {Letto} */ let r = { list: null, events: [] };
  try { r = await read(f); } catch (_) { /* not readable: no list */ }
  EVENTS.set(f, r.events); LISTS.set(f, r.list);
  for (const p of E.panels) if (p.type === "chrom" && p.el && p.el.isConnected) { ctl(p); if (p.kind === "reg") draw(p); }
}

/** what is known of a file now, nothing asked: its own list, or the answer an earlier object of the same file got (`undefined`: not known yet) @param {any} f */
const known = f => {
  const pr = LISTS.has(f) ? null : CACHE.get(keyOf(f)), r = pr && READ.get(pr);
  if (r) { EVENTS.set(f, r.events); LISTS.set(f, r.list); }
  return LISTS.get(f);
};

/** the list of a file when it is known, `undefined` while it is asked for (and starts asking) */
const listOf = (/** @type {any} */ f) => {
  const l = known(f);
  if (!LISTS.has(f)) ask(f);
  return l;
};

/** how many events the error logs of the files of a tab hold (0 while they are still being asked: the selector is drawn again when they arrive) @param {any[]} files */
const eventCount = files => files.slice(0, MAX_FILES).reduce((n, f) => (listOf(f), n + (EVENTS.get(f) || []).length), 0);

/** the events of the files of a tab as a table per file in the big dialog (registro-eventi.js, loaded on the first click) @param {any[]} files */
const events = files => {
  const s = files.slice(0, MAX_FILES).map(f => [f, EVENTS.get(f) || []]).filter(x => x[1].length);
  if (s.length) Promise.all([loadScript("m:metodo-registro.js"), loadScript("registro-eventi.js")]).then(() => /** @type {any} */ (window).REGISTRO_EVENTI(s));
};

/** true: some file of `files` has series; false: none has; undefined: some are still being asked */
function has(/** @type {any[]} */ files) {
  let waiting = false;
  for (const f of files.slice(0, MAX_FILES)) {
    const l = listOf(f);
    if (l && l.length) return true;
    if (l === undefined) waiting = true;
  }
  return waiting ? undefined : false;
}

/** the series of the files of a tab, once each id, in the order of the files */
function union(/** @type {any[]} */ files) {
  /** @type {Map<string, Voce>} */ const m = new Map();
  for (const f of files.slice(0, MAX_FILES)) for (const v of known(f) || []) if (!m.has(v.id)) m.set(v.id, v);
  return [...m.values()];
}

/** the series of the status logs (instrument, column oven) whose unit is a temperature (°C): what the log recorded, offered as rows of the selector; a series is chosen by its unit, never by its name, and a setpoint is never told from a reading here
 * @param {any[]} files @returns {Voce[]} */
const temps = files => union(files).filter(v => !v.id.startsWith("trailer:") && v.unit === "°C");

const groupOf = (/** @type {Voce} */ v) => (v.id.startsWith("trailer:") ? I18N.t("reg.group.trailer") : v.group || I18N.t("reg.group.none"));
const label = (/** @type {Voce} */ v) => v.name + (v.unit ? ` (${v.unit})` : "");

/** the options of the select, in a group each (`<optgroup>`) */
function options(/** @type {Voce[]} */ list, /** @type {string} */ cur) {
  /** @type {Map<string, string[]>} */ const g = new Map();
  for (const v of list) {
    if (!g.has(groupOf(v))) g.set(groupOf(v), []);
    /** @type {string[]} */ (g.get(groupOf(v))).push(`<option value="${EH(v.id)}"${v.id === cur ? " selected" : ""}>${EH(label(v))}</option>`);
  }
  return [...g].map(([name, o]) => `<optgroup label="${EH(name)}">${o.join("")}</optgroup>`).join("") || `<option value="" disabled>${EH(I18N.t("reg.none"))}</option>`;
}

/** the controls of the panel when its kind is «Registro»: a search box and the select of the channels */
function picker(/** @type {any} */ p, /** @type {any[]} */ files) {
  const list = union(files);
  if (!list.length) return "";
  if (!list.some(v => v.id === p.reg) && !(p.reg && files.slice(0, MAX_FILES).some(f => known(f) === undefined))) p.reg = list[0].id;
  const pending = !list.some(v => v.id === p.reg);
  return `<span class="regpick"><input type="search" data-regq class="mzf" style="width:9em" autocomplete="off" aria-label="${EH(I18N.t("reg.search"))}" placeholder="${EH(I18N.t("reg.search"))}">`
    + `<select data-o="reg" style="max-width:18em" aria-label="${EH(I18N.t("reg.pick"))}" title="${EH(I18N.t("reg.pick"))}">${pending ? '<option disabled selected></option>' : ""}${options(list, p.reg)}</select></span>`;
}

/** the search box filters the channels of the select without redrawing the row of controls (it would lose the focus) */
function wire(/** @type {any} */ p, /** @type {HTMLElement} */ c) {
  const q = /** @type {HTMLInputElement | null} */ (c.querySelector("[data-regq]")), s = /** @type {HTMLSelectElement | null} */ (c.querySelector('select[data-o="reg"]'));
  if (!q || !s) return;
  const list = union(tabFiles(p.tab || E.tab));
  let turn = 0;
  q.oninput = async () => {
    const mine = ++turn, { filterRows } = await import("./row-filter.js"), keep = await filterRows(q.value, list.map(v => `${groupOf(v)} ${label(v)}`));
    if (mine !== turn) return;
    s.innerHTML = options(keep ? list.filter((_, i) => keep.has(i)) : list, p.reg);
    // A filter never switches the plotted channel. The first match must remain selectable.
    if (!s.querySelector("option:checked")?.hasAttribute("selected") && s.options[0]?.value) s.selectedIndex = -1;
  };
}

/** a series cut to at most MAX_POINTS min/max pairs (the extremes are kept, as for the pressure) */
function decimate(/** @type {number[]} */ t, /** @type {number[]} */ y) {
  if (t.length <= MAX_POINTS * 2) return { t, y };
  const b = Math.ceil(t.length / MAX_POINTS), ox = [], oy = [];
  for (let i = 0; i < t.length; i += b) {
    let lo = i, hi = i;
    for (let j = i; j < Math.min(i + b, t.length); j++) { if (y[j] < y[lo]) lo = j; if (y[j] > y[hi]) hi = j; }
    for (const j of lo < hi ? [lo, hi] : [hi, lo]) { ox.push(t[j]); oy.push(y[j]); if (lo === hi) break; }
  }
  return { t: ox, y: oy };
}

/** the series of the panel for the files that have the channel (one curve per file, the colours of the files) */
async function series(/** @type {any} */ p, /** @type {any[]} */ files) {
  const list = union(files);
  if (!list.length) return [];
  // Filtering visible files must never silently change the selected physical quantity.
  const v = list.find(x => x.id === p.reg);
  if (!v) return [];
  const out = await Promise.all(files.filter(f => (known(f) || []).some(x => x.id === v.id)).map(f =>
    memo(`reg${f.k}|${v.id}`, () => J(`api/registro?k=${f.k}&id=${encodeURIComponent(v.id)}`)).then((/** @type {any} */ d) => {
      const r = decimate(d.time, d.intensity);
      return { x: r.t, y: r.y, color: f.color, dash: [], w: fwidth(f), name: f.label, k: f.k, key: `r|${f.k}|${v.id}`, ion: v.name, time: f.time, unit: d.unit || v.unit || "" };
    })));
  return out.filter(s => s.x.length);
}

/** the title of the y axis of the panel */
const title = (/** @type {any} */ p, /** @type {any[]} */ sr) => {
  const v = union(tabFiles(p.tab || E.tab)).find(x => x.id === p.reg);
  return v ? label(v) : sr[0] && sr[0].unit || "";
};

/** @type {any} */ (window).REGISTRO = { has, picker, wire, series, title, union, temps, eventCount, events };
