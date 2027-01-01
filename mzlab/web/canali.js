// @ts-check
"use strict";
// Channels of the files (api/channels, data-channels.md): the cache of the channels of a file, the trace of a channel, the same channel across files (group),
// the tree selector of the chromatogram and MRM panels and the default channel of an experiment type. Only glue: every number comes from the engine.
// Classic helpers used by name: E, I18N, EH, J, memo, getMrm, PAL, fwidth, shownFor, tabFiles, ESC, COMMANDS, ctl, draw, uiSave, CAL, ESP.
(() => {
  /** @param {string} k @param {any} [v] */
  const T = (k, v) => I18N.t(k, v);
  /** @typedef {{ id: string, family: string, generator: number | null, ms_level: number, polarity: number, code: string | null, label: string, group: string, n_points: number, rt_start_min: number, rt_end_min: number, has_spectra: boolean }} Canale */
  /** @typedef {{ schema: string, kind: { proposed: string, reason: string }, channels: Canale[] }} Canali */
  /** @type {Map<string, Canali>} */ const DONE = new Map();
  /** @type {Map<string, Promise<Canali>>} */ const WAIT = new Map();
  const keyOf = (/** @type {number} */ k) => String(FILEMEM.id(E.files[k]));

  /** the channels of file k, asked once @param {number} k @returns {Promise<Canali>} */
  function canali(k) {
    if (E.files[k]?._pre) return Promise.reject(new Error("pre"));      // a file still being indexed: asked again once it is open, never kept
    const key = keyOf(k);
    let w = WAIT.get(key);
    if (!w) {
      w = J(`api/channels?k=${k}`).then((/** @type {Canali} */ j) => { if (WAIT.get(key) === w) DONE.set(key, j); return j; });
      w.catch(() => { if (WAIT.get(key) === w) WAIT.delete(key); });
      WAIT.set(key, w);
    }
    return w;
  }
  /** the channels already read (null: not yet) @param {number} k @returns {Canali | null} */
  const cached = k => DONE.get(keyOf(k)) || null;
  /** @param {number} k @param {string} group @returns {Canale | null} */
  const find = (k, group) => { const c = cached(k); return c && c.channels.find(x => x.group === group) || null; };

  /** transition key of an srm channel, «q1>q3» or «q1>q3 #2» (trKey of the MRM panel; its group ends with the number) @param {Canale} c */
  const srmKey = c => c.family === "sim" || c.id.startsWith("sim:") ? SIMUI.chKey(c.id) : c.id.slice(4).replace(/[@#].*$/, "") + (/#\d+$/.exec(c.group || "")?.[0].replace("#", " #") || "");
  /** a row of the MRM picker: a transition (srm) or a SIM ion (sim) @param {Nodo} n */
  const isTr = n => n.family === "srm" || n.family === "sim";
  /** the MRM transition of the file that an srm channel names @param {Canale} c @param {any} t */
  const srmIs = (c, t) => trKey(t) === srmKey(c) && (!/@/.test(c.id) || Math.abs(+c.id.split("@")[1] - (t.ce ?? 0)) < 0.5);

  /** the trace of channel c of file k: { rt, y }, or null for a channel the engine has no trace for @param {number} k @param {Canale} c @param {{ kind?: string, ms1?: boolean, mz0?: number | null, mz1?: number | null }} [o] */
  async function traccia(k, c, o = {}) {
    if (c.family === "srm") {
      const t = (await getMrm(k)).find((/** @type {any} */ x) => srmIs(c, x));
      return t ? { rt: t.rt, y: t.y, intensityUnit: t.intensity_unit } : null;
    }
    if (!["tic", "bpc", "ms", "dd"].includes(c.family)) return null;
    const kind = c.family === "bpc" || o.kind === "bpc" ? "bpc" : "tic";
    // a base peak chromatogram beside other traces is the one drawn alone: the MS¹ scans
    const from = c.family === "bpc" && o.ms1 ? "level=1" : `channel=${encodeURIComponent(c.id)}`, url = `api/chrom?k=${k}&${from}&kind=${kind}` + (o.mz0 != null ? `&mz0=${o.mz0}` : "") + (o.mz1 != null ? `&mz1=${o.mz1}` : "");
    const d = await memo(`can${k}|${from}|${kind}|${o.mz0 ?? ""}|${o.mz1 ?? ""}`, () => J(url));
    return { rt: d.rt, y: d.y };
  }

  /** for each file its channel with this group (null: the file has none) @param {any[]} files @param {string} group */
  async function byGroup(files, group) {
    return Promise.all(files.map(async f => { const c = await canali(f.k).catch(() => null); return { f, c: c && c.channels.find(x => x.group === group) || null }; }));
  }

  // ---------------------------------------------------------------- the selector
  /** @typedef {{ group: string, label: string, code: string, family: string, level: number, up: string | null, polarity: number, scans: boolean | null, n: number, rt_start_min: number, rt_end_min: number, ids: string[], files: number, kids: string[] }} Nodo */
  /** The channels of the files merged by group, as a tree (parents before children) @param {any[]} files @returns {Nodo[]} */
  function albero(files) {
    /** @type {Map<string, Nodo>} */ const m = new Map();
    files.forEach(f => {
      const c = cached(f.k); if (!c) return;
      // channels/1 gives TIC no spectra even when it covers all scans. BPC and level rows only exist for scan data.
      const scanFile = c.channels.some(x => ["ms", "dd", "bpc"].includes(x.family));
      c.channels.forEach(x => {
        const scans = x.family === "tic" ? scanFile : ["ms", "dd", "bpc"].includes(x.family);
        const up = x.generator != null && c.channels[x.generator] ? c.channels[x.generator].group : null;
        let n = m.get(x.group);
        if (!n) { n = { group: x.group, label: x.label, code: x.code || "", family: x.family, level: x.ms_level, polarity: x.polarity, scans, up, n: 0, rt_start_min: Infinity, rt_end_min: -Infinity, ids: [], files: 0, kids: [] }; m.set(x.group, n); }
        if (n.scans !== scans) n.scans = null;
        if (n.polarity !== x.polarity) n.polarity = 0;
        n.n += n.scans !== null && Number.isFinite(x.n_points) ? x.n_points : NaN;
        n.files++;
        if (x.n_points !== 0 && Number.isFinite(x.rt_start_min) && Number.isFinite(x.rt_end_min)) { n.rt_start_min = Math.min(n.rt_start_min, x.rt_start_min); n.rt_end_min = Math.max(n.rt_end_min, x.rt_end_min); }
        if (!n.ids.includes(x.id)) n.ids.push(x.id);
      });
    });
    m.forEach(n => { if (n.up && m.has(n.up)) /** @type {Nodo} */ (m.get(n.up)).kids.push(n.group); else n.up = null; });
    /** @type {Nodo[]} */ const out = [];
    const visit = (/** @type {Nodo} */ n) => { out.push(n); n.kids.forEach(o => visit(/** @type {Nodo} */ (m.get(o)))); };
    [...m.values()].filter(n => !n.up).forEach(visit);
    return out;
  }
  /** the byGroup a panel plots: its own list, or the channel its kind stands for @param {any} p */
  const chosen = p => p.channels && p.channels.length ? p.channels : [p.kind === "bpc" ? "bpc" : "tic"];
  /** a chromatogram panel that plots channels (and not one of its kinds: PDA, pressure, log of the instrument) @param {any} p */
  const on = p => p.type === "chrom" && Array.isArray(p.channels) && p.channels.length > 0 && !isOther(p);

  /** the files whose channels the selector of a panel lists @param {any} p */
  const filesOf = p => { const t = p.tab || E.tab, s = shownFor(p); return (s.length ? s : tabFiles(t)).filter((/** @type {any} */ f) => !f.gone); };
  /** loads the channels of the files of the panel; the controls are drawn again once when they arrive @param {any} p */
  function ensure(p) {
    const fl = filesOf(p).filter((/** @type {any} */ f) => !f._pre && !cached(f.k));
    if (!fl.length || p._canLoading) return;
    p._canLoading = true;
    Promise.all(fl.map((/** @type {any} */ f) => canali(f.k).catch(() => null))).then(() => { p._canLoading = false; if (p.el && p.el.isConnected) { ctl(p); } });
  }

  /** @typedef {{ hasScan: boolean, hasPda: boolean, an: [string, any][], reg: boolean, events?: number, regTemps?: { id: string, name: string, group?: string, unit?: string }[], ms2?: boolean }} Ctx what the files of the tab have besides mass spectra */
  /** "press" draws the first pressure of each file (`analogOf`). The list of the tab names that of a second file "an:<id>": the same curves, so the row is not
   * repeated and a panel saved on it plots "press" @param {string} kind @param {any[]} files */
  const pressKind = (kind, files) => {
    const l = isAnalog(kind) && kind.startsWith("an:") ? files.filter(f => analogOf(f, kind)) : [];
    return l.length && l.every(f => analogOf(f, kind) === analogOf(f, "press")) ? "press" : kind;
  };
  /** the kinds that are not channels of scans: [value, label, title] by group @param {Ctx} cx @returns {[string, string, string, string?][][]} */
  const others = cx => {
    /** @type {[string, string, string, string?][]} */ const uv = [];
    /** @type {[string, string, string, string?][]} */ const det = [];
    /** @type {[string, string, string, string?][]} */ const log = [];
    /** @type {[string, string, string, string?][]} */ const temps = [];
    const pumps = cx.an.filter(([, a]) => a.kind === "pressure").length > 1;      // several pumps: every row says which one
    if (cx.hasPda) uv.push(["pda", T("ctl.kind.pda"), T("ctl.kind.pda.title")]);
    cx.an.forEach(([v, a]) => {
      const many = pumps && a.kind === "pressure" && !!a.id, name = many ? T("canali.pump", { name: a.id }) : v === "press" ? T("ctl.kind.press") : anName(a.id);
      if (!name) return;
      const source = a.id && a.id !== name && !many ? a.id : "";
      (a.kind === "pda" ? uv : det).push([v, name, a.id || "", [source, a.kind === "pressure" && a.unit ? pressUnit(a.unit) : unit(a.unit)].filter(Boolean).join(" · ")]);
    });
    // the temperatures the status log holds (value "reg:<series id>"), under Instrument; where they come from stays in the detail
    (cx.regTemps || []).forEach(v => temps.push(["reg:" + v.id, v.name, [v.group, v.name].filter(Boolean).join(" · "), T("canali.det.log", { group: v.group || T("reg.group.none"), unit: v.unit || "" })]));
    if (cx.reg) log.push(["reg", T("ctl.kind.reg"), T("ctl.kind.reg.title")]);
    // the events of the error log are a list, not a trace: the row opens it (value "events", never a kind of the panel)
    if (cx.events) log.push(["events", T("ctl.kind.events"), T("ctl.kind.events.title"), T("canali.row.events", { n: cx.events })]);
    return [uv, det, log, temps];
  };
  /** readable name of a detector trace the vendor names in code (CC_Temp = column compartment temperature); the original name stays in the hover text @param {string} id */
  // the short symbol of a unit an mzML names in full (`degree Celsius`), so an axis title is not cut
  const SYMBOL = /** @type {Record<string, string>} */ ({ "degree Celsius": "°C", "absorbance unit": "AU", "milliabsorbance unit": "mAU", "milliliter per minute": "mL/min", "microliter per minute": "µL/min", "percent": "%", "number of detector counts": "" });      // an mzML must name a unit: counts say that the file has none
  const unit = (/** @type {string | undefined} */ u) => SYMBOL[u || ""] ?? (u || "");
  // An absent detector unit keeps the traditional axis. Mixed units belong on individual readings.
  const traceUnit = (/** @type {Bag} */ s) => {
    const u = (s.intensityUnit ?? s.unit)?.trim();
    if (!u || u === "number of detector counts") return "";
    return u === "counts per second" ? "cps" : unit(u);
  };
  const displayUnit = (/** @type {Bag} */ s) => traceUnit(s) || ("unit" in s ? "" : "cps");
  const commonUnit = (/** @type {Bag[]} */ sr) => {
    const first = displayUnit(sr[0]);
    return sr.every(s => displayUnit(s) === first) ? first : null;
  };
  const signalLabel = (/** @type {string | null} */ u) => T("tdati.col.int") + (u ? ` (${u})` : "");
  const yTitleI = (/** @type {Bag[]} */ sr) => {
    const b = sr.some(s => s.cb), f = sr.some(s => s.cf), unit = commonUnit(sr);
    if (b || f) return I18N.t(b && f ? "axis.sampBlankFondo" : b ? "axis.sampBlank" : "axis.intFondo", { suffix: unit ? ` (${unit})` : "" });
    return unit === "cps" ? T("axis.intensity") : signalLabel(unit);
  };
  const valueLabel = (/** @type {Bag[]} */ sr) => {
    const mixed = commonUnit(sr) === null;
    return (/** @type {Bag} */ s, /** @type {number | null} */ v) => {
      const u = mixed ? displayUnit(s) : traceUnit(s);
      return v == null ? "–" : fmtA(v) + (u ? " " + u : "");
    };
  };
  const columnTitle = (/** @type {Bag} */ s, /** @type {string} */ fallback) => traceUnit(s) ? signalLabel(traceUnit(s)) : fallback;
  /** a pressure is drawn in bar whatever pressure unit the file declares (`pressure_to_bar` of the engine) @param {string} u */
  const pressUnit = u => /^\s*((mega|kilo)?pascal|[mk]?pa|psi|pounds? per square inch|millibar|mbar|bar)\s*$/i.test(u) ? "bar" : unit(u);
  // a channel whose peaks have an area (UV, CAD, fluorescence...): every analog trace that is not a reading of a device (pressure, temperature, flow, composition)
  const READING = /^(degree.*|°c|kelvin|percent|%|bar|(milli|micro)?bar|psi|pounds? per.*|.*pascal|[mk]pa|.*per minute|.*\/min)$/i;
  const signalTrace = (/** @type {any} */ a) => a.kind !== "pressure" && (a.kind === "pda" || !READING.test(a.unit || "") && !/temp|press|flow/i.test(a.id));
  const isSignal = (/** @type {any} */ p) => isAnalog(p.kind) && p.kind !== "press" && p.kind !== "reg" && E.files.some(f => { const a = analogOf(f, p.kind); return a && signalTrace(a); });
  /** the unit of the area of a trace of a panel (an analog channel has its own) @param {any} p @param {any} [s] */
  const areaUnitOf = (p, s) => p.kind === "pda" ? "mAU·s" : isAnalog(p.kind) ? `${unit((s || p._a?.sr?.[0] || {}).unit) || "counts"}·s` : "counts x s";
  const anName = id => /^cc_temp$/i.test(id) ? I18N.t("ctl.an.cc_temp") : String(id || "");
  /** a panel that plots a kind that is not a channel of scans (PDA, pressure, log of the instrument) @param {any} p */
  const isOther = p => ["pda", "press", "reg"].includes(p.kind) || (typeof p.kind === "string" && p.kind.startsWith("an:"));
  /** Separate the aggregate signals for display only. Preserve real precursor parents and the engine groups used in saved panels.
   * @param {Nodo[]} tree @returns {Nodo[]} */
  function msTree(tree) {
    const l = tree.filter(n => ["tic", "bpc", "ms", "dd", "srm"].includes(n.family))
      .map(n => n.group === "tic" ? { ...n, kids: [] } : n.up === "tic" ? { ...n, up: null } : n);
    // MS¹ first, the sums of all levels after the levels; in a long list (DIA windows, precursors) the sums follow MS¹, in sight (an MS¹ row with rows under it keeps them, after the sums)
    const levels = l.filter(isLevel), sums = l.filter(n => n.group === "tic" || n.group === "bpc");
    const first = levels.length > 6 ? levels.filter(n => n.level === 1 && !n.kids.length) : levels, head = [...first, ...sums];
    return [...head, ...l.filter(n => !head.includes(n))];
  }
  /** a row of the scans of one level @param {Nodo} n */
  const isLevel = n => n.family === "ms" || n.family === "dd";
  /** «MS¹ + MS²», «MS¹–MS⁴»: the levels a sum adds; "" with fewer than two @param {Nodo[]} tree */
  function levelsOf(tree) {
    const l = [...new Set(tree.filter(n => isLevel(n) && n.level > 0).map(n => n.level))].sort((a, b) => a - b).map(v => "MS" + [...String(v)].map(d => "⁰¹²³⁴⁵⁶⁷⁸⁹"[+d]).join(""));
    return l.length > 2 ? `${l[0]}–${l[l.length - 1]}` : l.length === 2 ? l.join(" + ") : "";
  }
  // A panel with no list of channels plots the MS¹ scans (`rawSeries` asks for the level of the file), not the sum of the levels: the rows say so.
  const ALL1 = "@ms1";      // the row of that trace when the MS¹ scans have several rows (two polarities, functions, FAIMS voltages); of the page only, never saved
  /** the MS¹ rows whose sum is the trace of a panel with no list; [] when the files have one level or the panel is of another level @param {any} p @param {Nodo[]} tree */
  const plainRows = (p, tree) => !ESP.mrm(p) && filesOf(p).every((/** @type {any} */ f) => (p.flv ?? f.lv ?? 1) === 1) && tree.some(n => isLevel(n) && n.level > 1) ? tree.filter(n => isLevel(n) && n.level === 1) : [];
  /** the tree of a chromatogram panel: Base Peak counts the MS¹ scans it draws, and several MS¹ rows get the row of their sum @param {any} p @param {Nodo[]} raw @returns {Nodo[]} */
  function panelTree(p, raw) {
    const tree = msTree(raw), l = plainRows(p, tree); if (!l.length) return tree;
    const sum = { n: l.reduce((a, n) => a + n.n, 0), rt_start_min: minOf(l.map(n => n.rt_start_min)), rt_end_min: maxOf(l.map(n => n.rt_end_min)) };
    const out = tree.map(n => n.group === "bpc" ? { ...n, ...sum, level: 1 } : n);
    if (l.length > 1) out.unshift({ ...l[0], ...sum, group: ALL1, family: "ms", label: "MS¹", code: "", polarity: 0, files: maxOf(l.map(n => n.files)), ids: [], kids: [], up: null });
    return out;
  }
  /** the ticked rows of a panel that plots scans @param {any} p @param {Nodo[]} tree @returns {string[]} */
  function picked(p, tree) {
    const l = p.channels && p.channels.length || p.kind === "bpc" ? [] : plainRows(p, tree.filter(n => n.group !== ALL1));
    return l.length ? [l.length > 1 ? ALL1 : l[0].group] : chosen(p);
  }
  /** the one row of scans that is the whole of TIC (one level, same points and span), so «all scans» and that row would draw the same line; null otherwise @param {Nodo[]} tree @returns {Nodo | null} */
  function soleLevel(tree) {
    const t = tree.find(n => n.group === "tic"), l = tree.filter(n => (n.family === "ms" || n.family === "dd") && !isTr(n)), k = l[0];
    return t && t.scans && l.length === 1 && t.n === k.n && t.rt_start_min === k.rt_start_min && t.rt_end_min === k.rt_end_min ? k : null;
  }
  /** the row's name: «TIC, MS¹ + MS²» for the sum of the levels beside it, plain «TIC» when it stands alone; a level row says what its scans are,
   * unless they have a precursor or are neither full scans nor fragment scans (precursor ion, neutral loss, lock mass) @param {Nodo} n @param {Nodo[]} tree @param {boolean} [plain] */
  function signal(n, tree, plain = false) {
    if (n.group === ALL1) return T("canali.level", { name: T("canali.allFull", { name: n.label }) });
    if (n.group === "bpc" && n.level === 1) return T("canali.allLevels", { name: label(n), levels: "MS¹" });
    if (n.group === "tic" || n.group === "bpc") return n.scans && !plain ? T("canali.allLevels", { name: label(n), levels: levelsOf(tree) || T("canali.allScans") }) : label(n);
    if (!isLevel(n)) return label(n);
    const pol = n.polarity > 0 ? " (+)" : n.polarity < 0 ? " (−)" : "", name = bare(n), known = /^MS[⁰¹²³⁴⁵⁶⁷⁸⁹]+$/.test(name) && !["PREC", "NL", "NG", "LOCK"].includes(n.code);
    return T("canali.level", { name: (known ? T(n.level > 1 ? "canali.fragScans" : "canali.fullScans", { name }) : name) + pol });
  }
  /** the label of a row: the engine's name, with TIC and BPC in the words of the page; the scan mode (EMS, EPI…) has its own column, so it leaves the name @param {Nodo} n */
  const label = n => n.group === "tic" ? T("ctl.kind.tic") : n.group === "bpc" ? T("ctl.kind.bpc") : n.family === "srm" ? srmLabel(n.label) : n.family === "sim" ? bare(n).replace(/^#(\d+)/, (_, d) => T("canali.sim.ion", { n: d })) : bare(n);
  /** a SIM ion as the picker names it: the m/z (or «ion N» without Q1), with the polarity only when the files hold both; dwell, mode and name stay in the hover text
   * @param {Nodo} n @param {boolean} mixed */
  const simShort = (n, mixed) => { const m = simParts(n); if (!m) return label(n); const ion = m[1].startsWith("#") ? T("canali.sim.ion", { n: m[1].slice(1) }) : m[1]; return mixed && m[2] ? `${ion} (${m[2]})` : ion; };
  /** m/z (or «#N») and polarity sign of the engine's SIM name «SIM 223.1 (+) 100 ms «name»» @param {Nodo} n */
  const simParts = n => /^(#\d+|[\d.]+)(?:\s+\(([+−])\))?/.exec(bare(n));
  /** true when the SIM ions of the tree come in both polarities @param {Nodo[]} tree */
  const mixedPol = tree => new Set(tree.filter(n => n.family === "sim").map(n => (simParts(n) || [])[2] || "")).size > 1;
  /** the engine's name without the scan-mode word that the «Acquisition mode» column already shows («MS¹ EMS» → «MS¹») @param {Nodo} n */
  const bare = n => n.code ? n.label.split(" ").filter(w => w !== n.code).join(" ") || n.label : n.label;
  /** a transition in the notation of the legend, «precursor>product role», from the engine's «MRM q1→q3 @CE «role»» @param {string} et */
  const srmLabel = et => { const m = /^MRM\s+([\d.]+)→([\d.]+(?:\s#\d+)?)(?:\s+@[\d.]+)?(?:\s+«(.*)»)?\s*$/.exec(et); return m ? `${m[1]}>${m[2]}${m[3] ? " " + m[3] : ""}` : et; };
  /** the text of the button: what the panel plots, «TIC + 1» for several channels @param {any} p @param {Nodo[]} tree @param {Ctx} cx */
  function summary(p, tree, cx) {
    if (p.kind === "pda" && p.mz0 != null && window.TITOLI) return TITOLI.di({ type: "chrom", kind: "pda", mz0: p.mz0, mz1: p.mz1, _a: p._a });      // one wavelength band: its nm, not the name of the total trace
    if (isOther(p)) { const all = others(cx).flat(), r = (p.kind === "reg" && all.find(x => x[0] === "reg:" + p.reg)) || all.find(x => x[0] === p.kind); return r ? r[1] : String(p.kind); }
    const ids = chosen(p), one = (/** @type {string} */ o) => { const n = tree.find(x => x.group === o); return n ? (ids === p.channels ? signal(n, tree, !!soleLevel(tree)) : label(n)) : o === "bpc" ? T("ctl.kind.bpc") : o === "tic" ? T("ctl.kind.tic") : tree.length && filesOf(p).every((/** @type {any} */ f) => cached(f.k)) ? T("canali.gone") : T("canali.btn"); };      // a saved channel these files do not have never shows its engine id
    return ids.length > 1 ? `${one(ids[0])} + ${ids.length - 1}` : one(ids[0]);
  }
  /** the hover text of a row: what the channel is (time range and points have their own columns) @param {Nodo} n */
  const tip = n => n.family === "dd" ? T(n.code === "DDA" ? "canali.tip.dd" : "canali.tip.many") : n.family === "ms" ? T("canali.tip.level", { name: bare(n) }) : n.group === "tic" && n.scans ? T("canali.tip.tic") : n.group === "bpc" ? T("ctl.kind.bpc.title") : "";
  /** @param {Nodo} n */
  const hasTime = n => Number.isFinite(n.rt_start_min) && Number.isFinite(n.rt_end_min);
  /** @param {Nodo} n */
  const description = n => [
    n.code && sgShort(n.code),
    Number.isFinite(n.n) && T(n.scans ? "canali.row.scans" : "canali.row.points", { n: n.n }),
    hasTime(n) && T("canali.row.time", { a: +n.rt_start_min.toFixed(2), b: +n.rt_end_min.toFixed(2) }),
  ].filter(Boolean).join(", ");
  /** the key a row has in p._look and on its trace (tk): a transition / SIM ion its own key, any other channel its group @param {Nodo} n @param {any} [_o] */
  const key = (/** @type {Nodo} */ n, /** @type {boolean} */ _o) => isTr(n) ? nodeKey(n) : n.group;
  /** the rows of the tree (a collapsed parent hides its descendants); a SIM picker (sim) shows the m/z alone, the rest in the hover text
   * @param {any} p @param {Nodo[]} tree @param {Set<string>} sel @param {boolean} onlySrm @param {number} nfiles @param {boolean} [sim] */
  function rows(p, tree, sel, onlySrm, nfiles, sim = false) {
    const col = /** @type {Set<string>} */ (p._canCol || (p._canCol = new Set()));
    const byO = new Map(tree.map(x => [x.group, x]));
    const depth = (/** @type {Nodo} */ n) => { let d = 1, u = n.up; while (u) { d++; u = (byO.get(u) || { up: null }).up; } return d; };
    const hidden = new Set(), many = nfiles > 1, mixed = sim && mixedPol(tree);
    tree.forEach(n => { if (n.up && (col.has(n.up) || hidden.has(n.up))) hidden.add(n.group); });
    // one level only: TIC already is that row, so it shows once (carrying the scan mode); a saved choice of the hidden row keeps it on screen
    const sole = onlySrm ? null : soleLevel(tree), plain = !!sole;
    const vis = tree.filter(n => !hidden.has(n.group) && (!onlySrm || isTr(n)) && !(sole && n === sole && !sel.has(n.group))).map(n => sole && n.group === "tic" ? { ...n, code: sole.code } : n);
    const mode = vis.some(n => n.code), time = vis.some(hasTime);
    const scans = vis.some(n => n.scans && Number.isFinite(n.n)), points = vis.some(n => !n.scans && Number.isFinite(n.n));
    const cols = [mode && 106, scans && 58, points && 58, time && 90, many && 34].filter(Boolean);
    const headings = [T("canali.col.canale"), mode && T("canali.col.sigla"), scans && T("canali.col.scans"), points && T("canali.col.n"), time && T("canali.col.rt"), many && T("canali.col.file")];
    const header = sim || !cols.length ? "" : `<div class="can-hd" aria-hidden="true">${headings.filter(Boolean).map(h => `<span>${EH(h)}</span>`).join("")}</div>`;
    const body = vis.map(n => {
      const lv = onlySrm ? 1 : depth(n), has = n.kids.length > 0 && !onlySrm, open = has && !col.has(n.group), et = sim && n.family === "sim" ? simShort(n, mixed) : signal(n, tree, plain);
      const desc = description(n), t = sim ? [n.label, desc].filter(Boolean).join(", ") : tip(n) || n.label;
      const ck = onlySrm ? `<span class="can-hit" aria-hidden="true" title="${EH(T("canali.pick.ck", { et }))}"><span class="can-ck"${SIMUI.ckLook(p, key(n, onlySrm))}></span></span>` : `<span class="can-ck" aria-hidden="true"${SIMUI.ckLook(p, key(n, onlySrm))}></span>`;
      const head = `<div class="can-row" role="treeitem" aria-level="${lv}" aria-selected="${sel.has(n.group)}"${has ? ` aria-expanded="${open}"` : ""} tabindex="-1" data-group="${EH(n.group)}"${desc ? ` aria-description="${EH(desc)}"` : ""}${t ? ` title="${EH(t)}"` : ""}>` +
        `<span class="can-in" style="padding-left:${(lv - 1) * 14}px"><span class="can-car" aria-hidden="true">${has ? (open ? "▾" : "▸") : ""}</span>${ck}<span class="can-et">${EH(et)}</span></span>`;
      if (sim) return head + `</div>`;
      const count = (/** @type {boolean} */ scan) => `<span class="can-n" aria-hidden="true">${n.scans === scan && Number.isFinite(n.n) ? n.n : ""}</span>`;
      return head + (mode ? `<span class="can-sg" aria-hidden="true"${sgTitle(n.code)}>${EH(sgShort(n.code))}</span>` : "") +
        (scans ? count(true) : "") + (points ? count(false) : "") +
        (time ? `<span class="can-rt" aria-hidden="true">${hasTime(n) ? `${+n.rt_start_min.toFixed(1)}–${+n.rt_end_min.toFixed(1)}` : ""}</span>` : "") +
        (many ? `<span class="can-fl" aria-hidden="true" title="${EH(T("canali.files.title"))}">${n.files}</span>` : "") + `</div>`;
    }).join("");
    return { header, body, columns: sim ? "" : cols.map(w => `calc(${w}px * var(--tz,1))`).join(" ") };
  }
  // scan-type codes of the engine (PREC, NL, NG...) are shown by name, never raw; unknown codes stay as they come
  const SG = () => /** @type {Record<string, [string, string]>} */ ({
    PREC: [T("canali.sg.PREC"), T("canali.sgl.PREC")], NL: [T("canali.sg.NL"), T("canali.sgl.NL")], NG: [T("canali.sg.NG"), T("canali.sgl.NG")],
    EMC: [T("canali.sg.EMC"), T("canali.sgl.EMC")], TDF: [T("canali.sg.TDF"), T("canali.sgl.TDF")], ER: [T("canali.sg.ER"), T("canali.sgl.ER")], LOCK: [T("canali.sg.LOCK"), T("canali.sgl.LOCK")],
    EPI: [T("canali.sg.EPI"), T("canali.sgl.EPI")], PI: [T("canali.sg.PI"), T("canali.sgl.PI")], EMS: [T("canali.sg.EMS"), T("canali.sgl.EMS")], Q1: [T("canali.sg.Q1"), T("canali.sgl.Q1")],
  });
  const sgShort = (/** @type {string} */ g) => SG()[g] ? SG()[g][0] : g;
  const sgTitle = (/** @type {string} */ g) => SG()[g] ? ` title="${EH(SG()[g][1])}"` : "";
  /** the rows of the other kinds (one at a time, a round mark) @param {any} p @param {[string, string, string, string?][]} list */
  const kindRows = (p, list, cur = p.kind, temps = /** @type {string[]} */ ([]), level = 1) => list.map(([v, et, t, detail]) =>
    `<div class="can-row" role="treeitem" aria-level="${level}" aria-selected="${v.startsWith("reg:") ? cur === "reg" && v === "reg:" + p.reg : v === "reg" ? cur === "reg" && !temps.includes(p.reg) : cur === v}" tabindex="-1" data-kind="${EH(v)}" aria-label="${EH(et)}"${detail ? ` aria-description="${EH(detail)}"` : ""}${t ? ` title="${EH(t)}"` : ""}><span class="can-in"${level > 1 ? ' style="padding-left:14px"' : ""}><span class="can-car" aria-hidden="true"></span>${v === "events" ? '<span class="can-ev" aria-hidden="true">≡</span>' : '<span class="can-ck can-rd" aria-hidden="true"></span>'}<span class="can-et">${EH(et)}</span>${detail ? `<span class="can-detail">${EH(detail)}</span>` : ""}</span></div>`).join("");
  /** true when the temperatures of the status log are listed: opened by hand, or one of them is plotted @param {any} p */
  const tempsOpen = p => p._canTemps ?? (p.kind === "reg" && filesOf(p).length > 0 && !!window.REGISTRO?.temps(filesOf(p)).some((/** @type {any} */ v) => v.id === p.reg));
  /** the temperatures of the status log: diagnostics, so two or more sit behind one closed row @param {any} p @param {[string, string, string, string?][]} list @param {string} cur */
  function tempRows(p, list, cur) {
    if (list.length < 2) return kindRows(p, list, cur);
    const open = tempsOpen(p), n = T("canali.temps.n", { n: list.length });
    return `<div class="can-row" role="treeitem" aria-level="1" aria-expanded="${open}" tabindex="-1" data-kind="temps" aria-label="${EH(T("canali.temps"))}" aria-description="${EH(n)}" title="${EH(T("canali.temps.title"))}"><span class="can-in"><span class="can-car" aria-hidden="true">${open ? "▾" : "▸"}</span><span class="can-et">${EH(T("canali.temps"))}</span><span class="can-detail">${EH(n)}</span></span></div>` + (open ? kindRows(p, list, cur, [], 2) : "");
  }
  /** transition key of a merged srm row @param {Nodo} n */
  const nodeKey = n => srmKey(/** @type {any} */ ({ id: n.ids[0], group: n.group }));
  /** the byGroup that the panel shows as ticked @param {any} p @param {Nodo[]} tree */
  function ticked(p, tree) {
    if (!ESP.mrm(p)) return isOther(p) ? new Set() : new Set(picked(p, tree));
    const tr = mrmSel(p.tr, tree.filter(isTr).map(nodeKey)), all = !tr, want = new Set(Array.isArray(tr) ? tr : [tr]);
    return new Set(tree.filter(n => isTr(n) && (all || want.has(nodeKey(n)))).map(n => n.group));
  }
  /** the control of a panel: a button with what is plotted and the popover with the channels in groups. The chromatogram passes what its files have (cx); the MRM panel
   * lists only its transitions ("" while nothing is known about the files) @param {any} p @param {Ctx} [cx] */
  function html(p, cx) {
    ensure(p);
    const files = filesOf(p);
    if (cx) { p.kind = pressKind(p.kind, files); cx = { ...cx, an: cx.an.filter(([v]) => pressKind(v, files) === v) }; }
    const only = ESP.mrm(p), raw = albero(files), ms2 = !!(cx && cx.ms2);
    if (only && !raw.some(isTr)) return "";
    const tree = only ? raw : panelTree(p, raw), sel = ticked(p, tree), open = !!p._canOpen, sim = only && isSim(tree);
    // the how-to reaches screen readers (aria-describedby) and the hover text of the list; on screen the rows speak for themselves
    const hint = `can-hint-${EH(String(p.id))}`, nTr = tree.filter(isTr).length;
    // All / None: one slim row between the trees (buttons are not tree children), with the name of the ion group at its left when other kinds (PDA, DAD) stand above it
    const tools = (/** @type {string} */ name) => only ? `<div class="can-tb${name ? " can-dv" : ""}">${name ? `<span class="can-gh" aria-hidden="true">${EH(name)}</span>` : ""}<span class="can-hint sr-only" id="${hint}">${EH(T("canali.pick.hint"))}</span><button type="button" class="sec sm can-all" aria-label="${EH(T("canali.pick.all.aria"))}" aria-pressed="${sel.size === nTr}">${EH(T("canali.pick.all"))}</button><button type="button" class="sec sm can-none" aria-label="${EH(T("canali.pick.none.aria"))}" aria-pressed="${!sel.size}">${EH(T("canali.pick.none"))}</button></div>` : "";
    const grp = (/** @type {string} */ name, /** @type {string} */ body) => body ? `<div role="group" aria-label="${EH(name)}"><div class="can-gh" aria-hidden="true">${EH(name)}</div>${body}</div>` : "";
    // a transition / SIM picker names its groups for screen readers only: no header row on screen
    const quiet = (/** @type {string} */ name, /** @type {string} */ body) => body ? `<div role="group" aria-label="${EH(name)}">${body}</div>` : "";
    const [uv, det, log, hot] = cx ? others(cx) : [[], [], [], []], c0 = ms2 ? "ms2" : p.kind, sec = only ? quiet : grp, temps = (cx?.regTemps || []).map(v => v.id), kinds = sec(T("canali.grp.uv"), kindRows(p, uv, c0)) + sec(T("canali.grp.det"), kindRows(p, det, c0, temps) + tempRows(p, hot, c0));
    const { header, columns, body: ms } = ms2 ? { header: "", columns: "", body: kindRows(p, [["ms2", T("ctl.ms2scans"), T("ctl.noMs2")]], c0) } : rows(p, tree, sel, only, files.length, sim);
    if (!ms && !kinds && !log.length) return "";
    // PDA / DAD and the detectors first (one tree, one choice), then the ions under a slim divider that carries All / None (a second tree, many choices)
    const tree1 = (/** @type {string} */ b, /** @type {string} */ more = " aria-multiselectable=\"true\"") => `<div role="tree" aria-label="${EH(T("canali.btn"))}"${more} class="can-tree">${b}</div>`;
    const ions = tree1(kinds ? quiet(T("canali.grp.ms"), ms) : ms, ` aria-multiselectable="true" aria-describedby="${hint}" title="${EH(T("canali.pick.hint"))}"`);
    const pop = only ? (kinds ? tree1(kinds, "") + tools(T("canali.grp.ms")) + ions : tools("") + ions) : tree1(grp(T("canali.grp.ms"), ms) + kinds + grp(T("canali.grp.log"), kindRows(p, log, c0, temps)));
    const txt = ms2 ? T("ctl.ms2scans") : only ? onlyText(tree, sel, sim) : !ms && !isOther(p) ? T("canali.btn") : summary(p, tree, /** @type {Ctx} */ (cx)), aria = only ? T("canali.btn.aria", { n: sel.size, v: txt }) : T("canali.kind.aria", { v: txt });
    return `<span class="can"><button class="bt canb" type="button" data-o="${only ? "canali" : "kind"}" aria-haspopup="tree" aria-expanded="${open}" title="${EH(T(only ? "canali.btn.title" : "ctl.kind.title"))}" aria-label="${EH(aria)}"><span class="can-bt">${EH(txt)}</span><span class="can-dn" aria-hidden="true">▾</span></button>` +
      `<div class="sp-pop can-pop${sim ? " can-sim" : ""}" ${open ? "" : "hidden"}${columns ? ` style="--can-cols:${columns}"` : ""}>${header}${pop}</div></span>`;
  }

  /** a picker of SIM ions only (no MRM transition) @param {Nodo[]} tree */
  const isSim = tree => tree.some(n => n.family === "sim") && !tree.some(n => n.family === "srm");
  /** the button of a transition / SIM picker: «Ions», with the one ion plotted or how many of them @param {Nodo[]} tree @param {Set<string>} sel @param {boolean} sim */
  function onlyText(tree, sel, sim) {
    const tr = tree.filter(isTr), base = T(sim ? "canali.sim.btn" : "canali.btn.mrm");
    if (sel.size === 1 && tr.length > 1) { const n = /** @type {Nodo} */ (tr.find(x => sel.has(x.group))); return `${base}: ${sim ? simShort(n, mixedPol(tree)) : label(n)}`; }
    return sel.size < tr.length ? `${base} (${sel.size}/${tr.length})` : base;
  }

  /** the channels ticked in the picker: one channel of scans that is TIC or BPC is the kind, anything else a list @param {any} p @param {string[]} order @param {Nodo[]} tree */
  function setMs(p, order, tree) {
    const l = plainRows(p, tree), one = order.length === 1 ? order[0] : "";
    // the MS¹ row alone is the plain TIC of the panel (background, m/z of the base peak and MS² marks work on it); the sum of the levels is a list of its own
    if (l.length === 1 && one === l[0].group) { p.kind = "tic"; p.channels = undefined; return; }
    if ((one === "tic" && !l.length) || one === "bpc") { p.kind = order[0]; p.channels = undefined; } else { p.kind = "tic"; p.channels = order; }
  }
  /** a click on a row of scans: the channel is ticked or not (the first click after another kind starts again from that channel); in a transition / SIM picker
   * solo plots that channel alone, and the last ticked channel cannot be unticked (an empty choice would plot them all) @param {any} p @param {string} group @param {Nodo[]} tree @param {boolean} [solo] */
  function toggle(p, group, tree, solo = false) {
    if (ESP.mrm(p)) {
      const srm = tree.filter(isTr), cur = solo ? new Set() : new Set(ticked(p, tree));
      if (cur.has(group)) cur.delete(group); else cur.add(group);
      const pick = srm.filter(n => cur.has(n.group)).map(nodeKey);
      if (pick.length) { COMMANDS.run("panel.source", p, () => { p.tr = pick.length === srm.length ? "" : pick; }); ctl(p); draw(p); uiSave(); }
      return;
    }
    COMMANDS.run("panel.source", p, () => {
      if (group === ALL1) { p.kind = "tic"; p.channels = undefined; return; }
      const cur = new Set(isOther(p) ? [] : picked(p, tree)); cur.delete(ALL1); if (cur.has(group)) cur.delete(group); else cur.add(group);
      const order = tree.map(n => n.group).filter(o => cur.has(o));
      if (order.length) setMs(p, order, tree.filter(n => n.group !== ALL1));
    });
    ctl(p); draw(p); uiSave();
    window.PBAR?.sync();   // the chip of the panel bar names what the panel plots now (TIC → Base peak)
  }
  /** «All» of a transition / SIM picker: every channel is plotted @param {any} p */
  function pickAll(p) {
    COMMANDS.run("panel.source", p, () => { p.tr = ""; });
    ctl(p); draw(p); uiSave();
    const b = /** @type {HTMLElement | null} */ (p.el.querySelector(".can-all")); if (b) b.focus();
  }
  /** «None»: no channel is plotted (p.tr = [], the chart says so); a click on a channel then starts again from it @param {any} p */
  function pickNone(p) {
    COMMANDS.run("panel.source", p, () => { p.tr = []; });
    ctl(p); draw(p); uiSave();
    const b = /** @type {HTMLElement | null} */ (p.el.querySelector(".can-none")); if (b) b.focus();
  }
  /** a click on a row of another kind (PDA, a detector, the log): the panel plots that and nothing else @param {any} p @param {string} v */
  function pickKind(p, v) {
    if (v === "temps") { p._canTemps = !tempsOpen(p); ctl(p); return; }
    if (v === "events") { p._canOpen = false; ctl(p); const f = filesOf(p); return void (window.REGISTRO && REGISTRO.events(f)); }
    if (ESP.mrm(p) || ms2Chrom(p)) { p._canOpen = false; ctl(p); return void loadScript("canali-uv.js").then(() => CANALIUV(p, v)); }
    // a temperature of the status log is the kind «reg» with that series
    COMMANDS.run("panel.source", p, () => { if (v.startsWith("reg:")) { p.kind = "reg"; p.reg = v.slice(4); } else p.kind = v; p.channels = undefined; });
    p._canOpen = false; ctl(p); draw(p); uiSave(); window.PBAR?.sync();
    const b = /** @type {HTMLElement | null} */ (p.el.querySelector('[data-o="kind"]')); if (b) b.focus();
  }
  /** the focus moves among the visible rows @param {HTMLElement} row @param {number} d */
  function moveFocus(row, d) {
    const all = [...(row.closest(".can-pop") || document).querySelectorAll(".can-row")], i = all.indexOf(row), t = /** @type {HTMLElement | undefined} */ (all[Math.max(0, Math.min(all.length - 1, i + d))]);
    if (t) { all.forEach(r => r.setAttribute("tabindex", "-1")); t.setAttribute("tabindex", "0"); t.focus(); }
  }
  /** the events of the control of a panel (after ctl() wrote it) @param {any} p @param {HTMLElement} c */
  function wire(p, c) {
    // the older selectors (precursor, transition) and the channels say the same thing: the last choice wins
    const cc = /** @type {any} */ (c);
    if (!cc._canR) { cc._canR = true; c.addEventListener("change", e => { if (/^(prec|tr)$/.test((/** @type {HTMLElement} */ (e.target)).dataset?.o || "")) p.channels = undefined; }, true); }
    const b = /** @type {HTMLElement | null} */ (c.querySelector('[data-o="canali"],[data-o="kind"]')), pop = /** @type {HTMLElement | null} */ (c.querySelector(".can-pop"));
    if (!b || !pop) return;
    // a transition / SIM panel lists its own rows (msTree keeps only the families the chromatogram draws, no SIM ion)
    const only = ESP.mrm(p), tree = only ? albero(filesOf(p)) : panelTree(p, albero(filesOf(p)));
    [[".can-all", pickAll], [".can-none", pickNone]].forEach(([q, f]) => { const x = /** @type {HTMLElement | null} */ (pop.querySelector(/** @type {string} */ (q))); if (x) { x.onclick = () => /** @type {Function} */ (f)(p); x.onkeydown = e => { if (e.key === " " || e.key === "Enter") e.stopPropagation(); }; } });
    const place = () => { if (pop.hidden) return; const op = /** @type {HTMLElement} */ (pop.offsetParent || p.el), pr = op.getBoundingClientRect(), br = b.getBoundingClientRect(); const vw = document.documentElement.clientWidth, l = br.left - pr.left; /* then inside the screen too (phone): shift left, never past its left edge */ pop.style.left = Math.max(4 - pr.left, Math.min(l, vw - 4 - pop.offsetWidth - pr.left)) + "px"; pop.style.top = br.bottom - pr.top + 4 + "px"; };
    const rowsOf = () => [...pop.querySelectorAll(".can-row")].filter(x => /** @type {HTMLElement} */ (x).offsetParent);
    const focusRow = (/** @type {Element | null | undefined} */ r) => {
      if (!r) return;
      pop.querySelectorAll(".can-row").forEach(x => x.setAttribute("tabindex", "-1"));
      r.setAttribute("tabindex", "0");
      /** @type {HTMLElement} */ (r).focus({ preventScroll: true });
      // Rebuilding the list resets its scroll. Reveal the row without moving the surrounding page.
      const row = r.getBoundingClientRect(), top = pop.getBoundingClientRect().top + pop.clientTop, bottom = top + pop.clientHeight;
      if (row.top < top) pop.scrollTop += Math.floor(row.top - top);
      else if (row.bottom > bottom) pop.scrollTop += Math.ceil(row.bottom - bottom);
    };
    const set = (/** @type {boolean} */ v) => { p._canOpen = v; pop.hidden = !v; b.setAttribute("aria-expanded", String(v)); if (v) { place(); focusRow(pop.querySelector(".can-row[aria-selected=true]") || pop.querySelector(".can-row")); } };
    b.onclick = () => set(!p._canOpen);
    b.onkeydown = e => { if (e.key === "ArrowDown" && !p._canOpen) { e.preventDefault(); set(true); } };
    if (p._canOpen) { place(); FRAME.next(() => FRAME.next(place)); }      // again two frames on: the panel bar takes the other controls of this row in the next frame and the button moves
    pop.querySelectorAll(".can-row").forEach(el => {
      const row = /** @type {HTMLElement} */ (el), group = row.dataset.group || "", kind = row.dataset.kind || "";
      const act = (/** @type {boolean} */ solo) => { if (kind) pickKind(p, kind); else toggle(p, group, tree, solo); };
      row.onclick = e => {
        if ((/** @type {HTMLElement} */ (e.target)).closest(".can-car") && group && row.hasAttribute("aria-expanded")) { const col = /** @type {Set<string>} */ (p._canCol ||= new Set()); if (col.has(group)) col.delete(group); else col.add(group); p._canFocus = group; ctl(p); return; }
        // transitions / SIM ions: a click on the name plots that one alone, the box (or Ctrl/⌘) adds or removes it
        p._canFocus = group || kind;
        act(only && !(/** @type {HTMLElement} */ (e.target)).closest(".can-hit") && !e.ctrlKey && !e.metaKey);
      };
      // the row under the mouse or the focus: its trace is drawn on, the others fade (a row of another kind has no trace here)
      const node = tree.find(n => n.group === group), hk = node && window.SIMUI ? key(node, only) : null;
      if (hk != null) { row.onpointerenter = () => SIMUI.lit(p, hk); row.onfocus = () => { if (row.matches(":focus-visible")) SIMUI.lit(p, hk); }; row.onpointerleave = row.onblur = () => SIMUI.lit(p, null); }
      row.onkeydown = e => {
        // the tree owns its keys: the page-wide handlers (Space = play the scans, arrows = step them) must not see them
        if (/^(Arrow(Up|Down|Left|Right)|Home|End| |Enter)$/.test(e.key)) e.stopPropagation();
        const col = /** @type {Set<string>} */ (p._canCol ||= new Set());
        if (e.key === "ArrowDown") { e.preventDefault(); moveFocus(row, 1); }
        else if (e.key === "ArrowUp") { e.preventDefault(); moveFocus(row, -1); }
        else if (e.key === "Home") { e.preventDefault(); moveFocus(row, -1e6); }
        else if (e.key === "End") { e.preventDefault(); moveFocus(row, 1e6); }
        else if (kind === "temps" && row.getAttribute("aria-expanded") === (e.key === "ArrowRight" ? "false" : e.key === "ArrowLeft" ? "true" : "")) { e.preventDefault(); p._canFocus = kind; act(false); }
        else if (e.key === "ArrowRight") { e.preventDefault(); if (row.getAttribute("aria-expanded") === "false") { col.delete(group); p._canFocus = group; ctl(p); } else if (row.hasAttribute("aria-expanded")) moveFocus(row, 1); }
        else if (e.key === "ArrowLeft") {
          e.preventDefault();
          if (row.getAttribute("aria-expanded") === "true") { col.add(group); p._canFocus = group; ctl(p); }
          else { const lv = +(row.getAttribute("aria-level") || 1), all = rowsOf(), i = all.indexOf(row); for (let j = i - 1; j >= 0; j--) if (+(all[j].getAttribute("aria-level") || 1) < lv) { moveFocus(row, j - i); break; } }
        }
        else if (e.key === " " || e.key === "Enter") { e.preventDefault(); p._canFocus = group || kind; act(only && e.key === "Enter"); }
      };
    });
    if (p._canFocus) { const key = p._canFocus, r = [...pop.querySelectorAll(".can-row")].find(x => /** @type {HTMLElement} */ (x).dataset.group === key || /** @type {HTMLElement} */ (x).dataset.kind === key); p._canFocus = null; if (r && p._canOpen) focusRow(r); }
    if (!p._canAway) { p._canAway = (/** @type {Event} */ e) => { if (p._canOpen && p.el.isConnected && !(/** @type {HTMLElement} */ (e.target)).closest(".can")) { p._canOpen = false; const q = p.el.querySelector(".can-pop"); if (q) { /** @type {HTMLElement} */ (q).hidden = true; } const bb = p.el.querySelector('[data-o="canali"],[data-o="kind"]'); if (bb) bb.setAttribute("aria-expanded", "false"); } }; document.addEventListener("pointerdown", p._canAway, { capture: true, signal: p._ac && p._ac.signal }); }
  }
  ESC.registra({ id: "canali", prio: 27, aperto: () => E.panels.some(/** @param {any} p */ p => p._canOpen && p.el.isConnected), chiudi: () => {
    const p = E.panels.find(/** @param {any} q */ q => q._canOpen && q.el.isConnected); if (!p) return;
    p._canOpen = false; const q = /** @type {HTMLElement | null} */ (p.el.querySelector(".can-pop")); if (q) q.hidden = true;
    const bb = /** @type {HTMLElement | null} */ (p.el.querySelector('[data-o="canali"],[data-o="kind"]')); if (bb) { bb.setAttribute("aria-expanded", "false"); bb.focus(); }
  } });

  // ---------------------------------------------------------------- the traces of a panel
  /** the traces of the channels a panel plots, one per file and channel; a file without the channel is kept in p._canMiss for the legend @param {any} p @param {any[]} files */
  async function series(p, files) {
    const list = chosen(p).filter((/** @type {string} */ o) => !(p.kind === "bpc" && o === "tic")), miss = [];
    await Promise.all(files.map((/** @type {any} */ f) => canali(f.k).catch(() => null)));
    const one = list.length === 1, out = [], sims = window.SIMUI ? SIMUI : null, all = albero(files), tr = all.filter(isTr), ms1 = plainRows(p, msTree(all)).length > 0, grpKey = new Map(tr.map(n => [n.group, nodeKey(n)])), allSr = tr.map(nodeKey);
    // SIM / SRM: the line comes from SIMUI.style with the place of the ion among ALL the ions of the panel (one sample: colour = ion; several: colour = sample); the other channels keep a slot of the panel (the first ticked takes the first colour)
    const ions = sims ? sims.ions(p).map((/** @type {any} */ x) => x.key) : [], keys = ions.length && allSr.every(k => ions.includes(k)) ? ions : allSr, nOn = sims ? sims.inPlay(keys.length, files.length, list.length) : keys.length;
    const slots = /** @type {Map<string, number>} */ (p._slot ||= new Map()), slot = (/** @type {string} */ g) => { if (!slots.has(g)) slots.set(g, slots.size); return /** @type {number} */ (slots.get(g)); };
    const sty = (/** @type {any} */ f, /** @type {number} */ fi, /** @type {string} */ g, /** @type {number | undefined} */ rank = undefined) => {
      const k = grpKey.get(g);
      if (k != null && sims) return sims.style(f, keys.indexOf(k), list.includes(g) ? nOn : keys.length, rank, files.length);
      return { color: one ? f.color : PAL[slot(g) % PAL.length], dash: [], w: one ? fwidth(f) : !sims ? 1 : sims.WIDTHS[fi % 4] };
    };
    // the line of every row of the picker, written once here from the same call as the traces (the swatches of the rows read it)
    const look = /** @type {Record<string, any>} */ ({}), first = files[0];
    if (first && sims) [...new Set([...tr.map(n => n.group), ...list, ...slots.keys()])].forEach(g => { look[grpKey.get(g) ?? g] = sims.lookOf(sty(first, 0, g, 0), grpKey.has(g) ? (list.includes(g) ? nOn : keys.length) : one ? 1 : 2, files.length); });
    for (let ci = 0; ci < list.length; ci++) {
      const group = list[ci];
      const got = await Promise.all(files.map(async (/** @type {any} */ f, /** @type {number} */ fi) => {
        const c = find(f.k, group);
        if (!c) { miss.push({ f, group }); return null; }
        const t = await traccia(f.k, c, { ms1, kind: p.kind, mz0: p.mz0, mz1: p.mz1 }); if (!t || !t.rt.length) return null;
        const et = c.label, sr = c.family === "sim" || c.family === "srm", st = sty(f, fi, group);
        return { x: t.rt, y: t.y, intensityUnit: t.intensityUnit, k: f.k, key: `c|${f.k}|can|${group}`, ion: et, tk: grpKey.get(group) ?? group, time: f.time, color: st.color, dash: st.dash, w: st.w, name: one ? f.label : files.length > 1 ? (sr ? `${f.label} · ${et}` : `${et} · ${f.label}`) : et, tid_label: et };
      }));
      got.forEach(s => { if (s) out.push(s); });
    }
    if (sims && sims.keep(p, look)) ctl(p);
    p._canMiss = miss.map(m => ({ f: m.f, label: (albero(files).find(n => n.group === m.group) || { label: m.group }).label, one }));
    return out;
  }
  /** the entries «—» of the legend: the files that have not a channel the panel plots @param {any} p */
  const legend = p => (p._canMiss || []).map((/** @type {any} */ m) => `<span class="tg off" title="${EH(T("canali.miss.title"))}"><i style="background:${m.f.color}"></i>${EH(m.one ? m.f.label : `${m.label} · ${m.f.label}`)} —</span>`).join("");

  // ---------------------------------------------------------------- default channel of an experiment type
  /** the channel an experiment type starts on in the file (esperimenti.js says which kind of channel) @param {any} f @returns {Promise<Canale | null>} */
  async function iniziale(f) {
    const c = await canali(f.k).catch(() => null); if (!c) return null;
    const v = c.channels, pick = ESP.scegli(c.kind.proposed, v, (/** @type {any} */ x) => srmKey(x) === (CAL.quant || ""));
    return pick || v.find(x => x.family === "tic") || null;
  }
  /** the type of experiment the engine proposes for a file (null until its channels are known) @param {any} f */
  const tipo = f => {
    if (!f) return null;
    const c = cached(f.k);
    if (!c) canali(f.k).catch(() => null);        // read now: the next drawing knows it
    return c ? c.kind.proposed : null;
  };
  /** the group of the channel the linked chromatogram of a spectrum plots in file f, if it is a channel of scans of the level of the file (null: the whole level) @param {any} p @param {any} f */
  function xicGroup(p, f) {
    const q = p && p.link ? E.panels.find((/** @type {any} */ x) => x.id === p.link) : null;
    if (!q || !f || !on(q)) return null;
    for (const o of q.channels) { const c = find(f.k, o); if (c && (c.family === "ms" || c.family === "dd") && c.ms_level === (f.lv || 1)) return o; }
    return null;
  }
  /** the id of the channel with this group in file f (null: none, or no group; the scans of a precursor, "ms2:229.1", are the same words in every file) @param {any} f @param {string | null | undefined} group */
  const idOf = (f, group) => { if (group && group.startsWith("ms2:")) return group; const c = group && f ? find(f.k, group) : null; return c ? c.id : null; };
  /** @type {any} */ (window).CANALI = { canali, cached, find, traccia, byGroup, albero, on, html, wire, series, legend, iniziale, tipo, xicGroup, idOf, ensure, chosen, anName, unit, displayUnit, commonUnit, yTitleI, valueLabel, columnTitle, isSignal, signalTrace, areaUnitOf, clear: () => { DONE.clear(); WAIT.clear(); } };
})();
