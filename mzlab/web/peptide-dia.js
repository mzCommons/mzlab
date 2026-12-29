// @ts-check
// @ts-strict
"use strict";
// «DIA peptides» in the reference window (tables.js, QQQRef.open("pdia")): the peptides of a spectral library, or of a FASTA file, in data-independent runs. Everything is computed by
// the engine (`peptide-dia/1`, ops lr_dia* = `mzlab-cli quant dia`, docs/agenti/peptide-dia.md); this file only asks and draws. What it shares with «Peptide search» is in
// peptide-search.js, loaded first.
/** @typedef {{ rt: number, scan: number, q: number, quantity: number | null }} PdiaFound */
/** @typedef {{ peptide: string, sequence: string, charge: number, mz: number, proteins: string[], q: number, runs: (PdiaFound | null)[] }} PdiaRow */
/** @typedef {{ name: string, windows: number, outside: number, accepted: number, factor: number, run_like: Record<string, number> }} PdiaRun */
/** @typedef {{ accessions: string[], q: number, peptides: number, own: number, abundance: (number | null)[] }} PdiaProtein */
/** @typedef {{ source: { kind: string, entries: number, left: Record<string, number> }, settings: { q: number, protein_q: number }, runs: PdiaRun[], precursors: PdiaRow[], proteins: PdiaProtein[] }} PdiaDoc */
/** @typedef {"precursors" | "proteins" | "runs"} PdiaTable */
/** a column: its name, whether it holds numbers, its cell, its tooltip @typedef {[string, boolean, (r: any) => string, string]} PdiaColumn */
/** what was chosen, kept while the page is open */
const PDIA_ASKED = /** @type {Record<string, string>} */ ({ q: "1", protq: "1", common: "1", frag: "20", prec: "15", enzyme: "trypsin", fixed: "Carbamidomethyl@C", variable: "Oxidation@M; Acetyl@protein:N-term", missed: "1", maxvar: "1", charges: "2-3", length: "7-30" });
/** the markup: the fields and the three tables */
const PDIA_VIEW = (() => {
  const t = (/** @type {string} */ k, /** @type {Record<string, any>} */ p = {}) => I18N.t(k, p);
  const { label, box, ROW, MOST, enzymes, names, rate } = PSEA_VIEW;

  /** @param {{ name: string, label: string }[]} runs @param {Set<string>} out the runs not ticked */
  function fields(runs, out) {
    const one = (/** @type {{ name: string, label: string }} */ r) => `<label style="display:flex;gap:6px;align-items:center;overflow-wrap:anywhere"><input type="checkbox" data-run="${EH(r.name)}"${out.has(r.name) ? "" : " checked"} style="margin:0;flex:none"><span>${EH(r.label)}</span></label>`;
    return `<fieldset style="margin:8px 0;padding:4px 10px 8px;border:1px solid var(--line);min-width:0"><legend>${EH(t("pdia.runs"))} <span id="pdia-n" class="muted"></span></legend>
      <div id="pdia-runs" style="display:grid;grid-template-columns:repeat(auto-fill,minmax(min(28ch,100%),1fr));gap:4px 14px;max-height:18vh;overflow:auto">${runs.map(one).join("")}</div></fieldset>
      <div style="${ROW}"><button type="button" id="pdia-pick" title="${EH(t("pdia.pick.tip"))}">${EH(t("pdia.pick"))}</button> <span id="pdia-name" class="muted" style="overflow-wrap:anywhere"></span><input type="file" id="pdia-file" accept=".tsv,.csv,.txt,.fasta,.fa,.faa,.fas,.gz" hidden></div>
      <div id="pdia-digest" hidden><div style="${ROW}">${label("psea.enzyme", `<select data-s="enzyme">${enzymes}</select>`)}${label("psea.fixed", box("fixed", "17em"), "psea.fixed.tip")}${label("psea.variable", box("variable", "22em"), "psea.variable.tip")}</div>
      <div style="${ROW}">${label("psea.missed", box("missed", "3em"), "psea.missed.tip")}${label("psea.maxvar", box("maxvar", "3em"), "psea.maxvar.tip")}${label("psea.charges", box("charges", "4em"), "pdia.charges.tip")}${label("psea.length", box("length", "5em"), "psea.length.tip")}</div></div>
      <div style="${ROW}">${label("psea.q", box("q", "4em"), "pdia.q.tip")}${label("prot.q", box("protq", "4em"), "prot.q.tip")}${label("pdia.frag", box("frag", "4em"), "pdia.tol.tip")}${label("pdia.prec", box("prec", "4em"), "pdia.tol.tip")}
      ${label("pdia.common", box("common", "3em"), "pdia.common.tip")}<label title="${EH(t("prot.level.tip"))}"><input type="checkbox" id="pdia-level" style="margin:0 6px 0 0">${EH(t("prot.level"))}</label></div>
      <div style="${ROW}"><button type="button" id="pdia-go" class="pri">${EH(t("pdia.go"))}</button><button type="button" id="pdia-stop" hidden>${EH(t("psea.stop"))}</button><progress id="pdia-bar" aria-label="${EH(t("pdia.progress"))}" style="flex:0 1 220px;accent-color:var(--accent)" hidden></progress><span id="pdia-say" role="status"></span></div>
      <p id="pdia-msg" role="alert" style="color:var(--bad);margin:4px 0"></p><div id="pdia-out"></div>`;
  }

  /** three figures @param {number} v */
  const short = v => v.toExponential(2).replace("e+", "e");
  /** what a run lacks is not a zero @param {string} why the key of the reason */
  const absent = why => `<span class="muted" title="${EH(t(why))}">${EH(t("prot.absent"))}</span>`;
  /** the quantity in the run `i`, which opens the scan at the top of the peak @param {number} i @returns {(r: PdiaRow) => string} */
  const amount = i => r => {
    const f = r.runs[i];
    if (!f) return absent("pdia.missing");
    return `<button type="button" class="link" data-scan="${f.scan}" data-at="${i}" title="${EH(t("pdia.scan.tip", { n: f.scan, rt: f.rt.toFixed(2) }))}">${f.quantity === null ? EH(t("pdia.seen")) : short(f.quantity)}</button>`;
  };
  /** a number the first look of a run found, or nothing @param {string} k @param {number} d @returns {(r: PdiaRun) => string} */
  const like = (k, d) => r => k in r.run_like ? r.run_like[k].toFixed(d).replace(/^-(0[.]0+)$/, "$1") : "";

  /** @param {PdiaDoc} d @param {PdiaTable} which @returns {PdiaColumn[]} */
  function columns(d, which) {
    if (which === "runs") return [[t("psea.run"), false, r => EH(r.name), ""], [t("pdia.c.found"), true, r => String(r.accepted), t("pdia.c.found.tip")], [t("pdia.c.windows"), true, r => String(r.windows), ""], [t("pdia.c.outside"), true, r => String(r.outside), t("pdia.c.outside.tip")], [t("prot.c.factor"), true, r => r.factor.toFixed(3), t("prot.c.factor.tip")],
      [t("pdia.c.shift"), true, like("fragment_shift_ppm", 1), t("pdia.c.shift.tip")], [t("pdia.c.tol"), true, like("fragment_ppm", 1), t("pdia.c.tol.tip")], [t("pdia.c.width"), true, like("width_scans", 1), t("pdia.c.width.tip")]];
    if (which === "proteins") return [[t("prot.c.group"), false, r => names(r.accessions), t("prot.c.group.tip")], [t("prot.c.peptides"), true, r => `${r.own}/${r.peptides}`, t("prot.c.peptides.tip")], [t("psea.c.q"), true, r => rate(r.q), t("prot.c.q.tip")],
      ...d.runs.map((r, i) => /** @type {PdiaColumn} */ ([r.name, true, p => p.abundance[i] === null ? absent("prot.missing") : short(p.abundance[i]), r.name]))];
    return [[t("psea.c.peptide"), false, r => EH(r.peptide), ""], [t("psea.c.z"), true, r => String(r.charge), ""], [t("psea.c.mz"), true, r => r.mz.toFixed(4), ""], [t("psea.c.proteins"), false, r => names(r.proteins), ""], [t("psea.c.q"), true, r => rate(r.q), t("pdia.c.q.tip")],
      ...d.runs.map((r, i) => /** @type {PdiaColumn} */ ([r.name, true, amount(i), r.name]))];
  }
  const NAMES = { precursors: "pdia.precursors", proteins: "prot.proteins", runs: "pdia.runs" };
  const words = (/** @type {any} */ r) => [r.sequence, r.peptide, r.name, ...(r.proteins || []), ...(r.accessions || [])].join(" ").toLowerCase();

  /** @param {PdiaDoc} d @param {PdiaTable} which @param {string} find */
  function table(d, which, find) {
    const all = /** @type {any[]} */ (d[which]), want = find.trim().toLowerCase(), hit = want ? all.filter(r => words(r).includes(want)) : all, cols = columns(d, which);
    if (!hit.length) return `<p class="muted">${EH(t(all.length ? "psea.noRow" : which === "proteins" ? "prot.none" : "pdia.none"))}</p>`;
    const head = cols.map(([name, num, , tip], i) => `<th scope="col"${num ? ' class="num"' : ""} style="position:sticky;top:0;${i ? "" : "left:0;z-index:2;"}background:var(--panel)"${tip ? ` title="${EH(tip)}"` : ""}><span style="display:block;max-width:16ch;overflow:hidden;text-overflow:ellipsis;white-space:nowrap${num ? ";margin-left:auto" : ""}">${EH(name)}</span></th>`).join("");
    const row = (/** @type {any} */ r) => `<tr>${cols.map(([, num, cell], i) => i ? `<td${num ? ' class="num"' : ""}>${cell(r)}</td>` : `<th scope="row" style="font-weight:400;text-align:left;position:sticky;left:0;z-index:1;background:var(--panel);max-width:34ch;overflow-wrap:anywhere">${cell(r)}</th>`).join("")}</tr>`;
    return `<div id="pdia-scroll" role="region" tabindex="0" aria-label="${EH(t(NAMES[which]))}" style="overflow:auto;max-height:46vh"><table class="sm" id="pdia-table"><thead><tr>${head}</tr></thead><tbody>${hit.slice(0, MOST).map(row).join("")}</tbody></table></div>${hit.length > MOST ? `<p class="muted">${EH(t("psea.most", { n: MOST, all: hit.length }))}</p>` : ""}`;
  }

  /** what was found and what was left out, in one line @param {PdiaDoc} d */
  function facts(d) {
    const left = d.source.left, odd = Object.entries(left).filter(([k]) => k !== "decoys").reduce((a, [, n]) => a + n, 0);
    return [t("pdia.found", { n: d.precursors.length, p: new Set(d.precursors.map(r => r.sequence)).size, all: d.source.entries, q: +(100 * d.settings.q).toFixed(3) }), t("pdia.groups", { n: d.proteins.length, q: +(100 * d.settings.protein_q).toFixed(3) }), odd ? t("pdia.left", { n: odd }) : ""].filter(Boolean).map(EH).join(" ");
  }

  /** @param {PdiaDoc} d @param {PdiaTable} which @param {string} find */
  function result(d, which, find) {
    const tab = (/** @type {PdiaTable} */ id) => `<button type="button" data-t="${id}" aria-pressed="${id === which}" class="${id === which ? "on" : ""}">${EH(t(NAMES[id]))}</button>`;
    const save = (/** @type {string} */ id, /** @type {string} */ name) => `<button type="button" data-save="${id}" title="${EH(t(`pdia.${id}.tip`))}">${EH(name)}</button>`;
    return `<p id="pdia-facts">${facts(d)}</p><div style="${ROW}"><span class="seg">${tab("precursors")}${tab("proteins")}${tab("runs")}</span><input type="search" id="pdia-find" aria-label="${EH(t("psea.find"))}" placeholder="${EH(t("psea.find"))}" value="${EH(find)}" style="margin:0;flex:0 1 24ch">
      ${save("csv", "CSV")}${save("areas", t("pdia.areas"))}${save("library", t("pdia.library"))}${save("json", "JSON")}</div><div id="pdia-rows">${table(d, which, find)}</div>`;
  }
  return { fields, result, table };
})();
/** what the window asks of the page and of the engine */
const PDIA_ASK = (() => {
  /** whether the name is that of a FASTA file: the engine looks inside, the window only shows the fields of the digestion */
  const isFasta = (/** @type {File | null} */ f) => !!f && /[.](fasta|fa|faa|fas)([.]gz)?$/i.test(f.name);
  /** the settings that count for the file chosen; an empty field is the choice of the engine @param {boolean} fasta @param {boolean} level bring the runs to the same level */
  function query(fasta, level) {
    const q = new URLSearchParams();
    for (const k of fasta ? Object.keys(PDIA_ASKED) : ["q", "protq", "common", "frag", "prec"]) {
      const v = PDIA_ASKED[k].trim();
      if (v) q.set(k, k === "q" || k === "protq" ? String(+v.replace(",", ".") / 100 || v) : v);
      // no rule at all is a choice, not the standard of the engine
      else if (k === "fixed" || k === "variable") q.set(k, "none");
    }
    if (!level) q.set("normalize", "none");
    return q.toString();
  }
  /** the MS2 scan at the top of a peak, with its survey scan beside it where the run has them @param {string} run @param {number} n */
  async function show(run, n) {
    const G = /** @type {any} */ (window), mine = E.files.filter((/** @type {any} */ f) => f && !f.gone && PSEA_ASK.base(f) === run);
    /** @type {HTMLDialogElement} */ (document.querySelector("#refdlg")).close();
    if (!mine.length) return;
    await loadScript("ricerca.js");
    await G.RICERCA.goScan({ n, k: E.files.indexOf(mine.find((/** @type {any} */ f) => G.DDA && G.DDA.trio(f)) || mine[0]) });
  }
  /** @param {string} what the button @param {string} answer @param {PdiaTable} which the table on screen */
  async function save(what, answer, which) {
    if (what === "json") { saveBlob(new Blob([answer], { type: "application/json" }), "peptides-dia.json"); return; }
    const table = /** @type {Record<string, string>} */ ({ csv: which === "proteins" ? "proteins" : "precursors", areas: "runs" })[what] || what;
    const r = await PSEA_ASK.engine().rpc({ op: "lr_dia_csv", body: answer, table });
    if (r.info !== undefined) saveBlob(new Blob([r.info], { type: "text/csv" }), `peptides-dia-${table}.csv`);
    else if (window.toast) window.toast(PSEA_ASK.failure(r));
  }
  return { isFasta, query, show, save };
})();
const PDIA = (() => {
  const t = (/** @type {string} */ k, /** @type {Record<string, any>} */ p = {}) => I18N.t(k, p);
  const { engine, runs, failure } = PSEA_ASK;
  /** the library or the FASTA file @type {File | null} */ let known = null;
  /** @type {{ text: string, doc: PdiaDoc } | null} */ let last = null;
  /** the extraction that runs, with how far it is, 0 to 1 @type {{ done: number } | null} */ let now = null;
  /** the runs left out by hand: a run opened later is in @type {Set<string>} */ const out = new Set();
  let said = "", wrong = "", find = "", level = true, which = /** @type {PdiaTable} */ ("precursors");
  /** the window on screen: an extraction goes on when it is closed @type {HTMLElement | null} */ let root = null;
  const at = (/** @type {string} */ id) => /** @type {any} */ (root && root.querySelector("#pdia-" + id));
  // the reference window may show something else by now
  const live = () => !!at("go");
  const chosen = () => runs().map(r => r.name).filter(n => !out.has(n));

  /** what changes while an extraction runs */
  function state() {
    if (!live()) return;
    const picked = chosen(), why = !picked.length ? "pdia.needRun" : !known ? "pdia.needFile" : "", bar = at("bar");
    at("go").disabled = !!now || !!why; at("go").title = why ? t(why) : ""; at("go").hidden = !!now; at("stop").hidden = !now; bar.hidden = !now;
    at("n").textContent = t("pdia.picked", { n: picked.length, all: runs().length });
    at("name").textContent = known ? known.name : t("psea.noFasta");
    at("digest").hidden = !PDIA_ASK.isFasta(known);
    if (now && now.done) bar.value = now.done; else bar.removeAttribute("value");
    const say = !now ? said || (why ? t(why) : "") : now.done ? t("pdia.doing", { n: Math.floor(100 * now.done) }) : t("pdia.preparing");
    if (at("say").textContent !== say) at("say").textContent = say;
    if (at("msg").textContent !== wrong) at("msg").textContent = wrong;
  }

  function rows() {
    const box = at("rows"), doc = last && last.doc;
    box.innerHTML = doc ? PDIA_VIEW.table(doc, which, find) : "";
  }
  function draw() {
    if (!live()) return;
    const box = at("out");
    if (!last) { box.innerHTML = ""; return; }
    box.innerHTML = PDIA_VIEW.result(last.doc, which, find);
    for (const b of box.querySelectorAll("[data-t]")) b.onclick = () => { which = b.dataset.t; draw(); box.querySelector(`[data-t="${which}"]`).focus(); };
    for (const b of box.querySelectorAll("[data-save]")) b.onclick = () => { if (last) PDIA_ASK.save(b.dataset.save, last.text, which); };
    at("rows").onclick = (/** @type {MouseEvent} */ ev) => {
      const b = /** @type {HTMLElement} */ (ev.target).closest("[data-scan]");
      if (b instanceof HTMLElement && last) PDIA_ASK.show(last.doc.runs[Number(b.dataset.at)].name, Number(b.dataset.scan));
    };
    /** @type {ReturnType<typeof setTimeout> | undefined} */ let wait;
    at("find").oninput = () => { find = at("find").value; clearTimeout(wait); wait = setTimeout(rows, 150); };
  }

  async function go() {
    const names = chosen();
    if (now || !known || !names.length) return;
    const mine = now = { done: 0 };
    said = wrong = ""; last = null; draw(); state(); at("stop")?.focus();
    const r = await engine().rpc({ op: "lr_dia", names, blob: known, query: PDIA_ASK.query(PDIA_ASK.isFasta(known), level) }, (/** @type {{ done: number, all: number }} */ p) => { if (now === mine && p.all) { mine.done = p.done / p.all; state(); } });
    now = null;
    if (r.info !== undefined) { last = { text: r.info, doc: JSON.parse(r.info) }; said = t("psea.done"); }
    else if (String(r.error).includes("err.load.cancelled")) said = t("psea.stopped");
    else wrong = failure(r);
    const focus = live() && (document.activeElement === document.body || document.activeElement === at("stop"));
    draw(); state();
    if (focus) at("go").focus();
  }

  /** @param {HTMLElement} box */
  function bind(box) {
    root = box;
    PSEA_ASK.bind(box, go, PDIA_ASKED);
    for (const e of box.querySelectorAll("[data-run]")) {
      const i = /** @type {HTMLInputElement} */ (e), name = i.dataset.run || "";
      i.onchange = () => { if (i.checked) out.delete(name); else out.add(name); state(); };
    }
    at("level").checked = level;
    at("level").onchange = () => { level = at("level").checked; };
    at("pick").onclick = () => at("file").click();
    at("file").onchange = () => { known = at("file").files[0] || known; state(); };
    at("go").onclick = go;
    at("stop").onclick = () => engine().rpc({ op: "lr_pepsearch_stop" });
    /** @type {HTMLDialogElement} */ (box.closest("dialog"))?.addEventListener("close", () => { root = null; }, { once: true });
    draw(); state();
  }
  return { html: () => PDIA_VIEW.fields(runs(), out), bind };
})();
/** @type {any} */ (window).PDIA = PDIA;
