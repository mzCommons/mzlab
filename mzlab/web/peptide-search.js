// @ts-check
// @ts-strict
"use strict";
// «Peptide search» in the reference window (tables.js, QQQRef.open("psea")): the peptides of a FASTA file in the MS2 spectra of an open run. Everything is computed by the engine
// (`peptide-search/1`, ops lr_pepsearch* = `mzlab-cli search peptides`, docs/agenti/peptide-search.md); this file only asks and draws. Loaded when the window first opens.
// «Look for: N-glycopeptides» asks the same ops for `glycopeptide-search/1` (= `mzlab-cli search glyco`, docs/agenti/glycopeptide-search.md).
/** @typedef {{ mod: string, at: number, chance: number }} PseaSite */
/** @typedef {{ scan: number, rt: number, mz: number, charge: number, peptide: string, sequence: string, proteins: string[], decoy: boolean, score: number, q: number, ions: number[], ppm: number, sites: PseaSite[], ties: string[] }} PseaMatch */
/** @typedef {{ sequence: string, proteins: { accession: string, start: number }[], decoy: boolean, score: number, q: number, spectra: number, best_scan: number }} PseaPeptide */
/** @typedef {{ tol: number, unit: string, auto: boolean }} PseaTol */
/** @typedef {{ fasta: { proteins: number, peptides: number, left: { decoys: number, damaged: number, damaged_names: string[] } }, settings: { q: number, precursor: PseaTol, fragment: PseaTol }, spectra: { ms2: number, searched: number, accepted: number }, peptides: PseaPeptide[], matches: PseaMatch[], glycopeptides?: PseaGlyco[], glycans?: { compositions: number } }} PseaDoc */
/** @typedef {{ done: number, all: number }} PseaStep */
/** @typedef {"peptides" | "glycopeptides"} PseaKind */
/** @typedef {{ sequence: string, glycan: string, decoy: boolean, glycan_decoy: boolean, composition: { others: { glycan: string }[] }, site: { confidence: "rule" | "ions" | "open", at: number[], ions?: number } }} PseaGlyco */
/** the part of the N-glycopeptides: what was chosen, the cells of the composition and of the site */
const PSEA_GLYCO = (() => {
  const t = (/** @type {string} */ k, /** @type {Record<string, any>} */ p = {}) => I18N.t(k, p);
  /** `glycans` is a set of the engine, or `file` with its `list` */
  const now = { kind: /** @type {PseaKind} */ ("peptides"), glycans: "human", list: /** @type {File | null} */ (null) };
  const text = async () => now.glycans === "file" && now.list ? now.list.text() : now.glycans;
  /** where the glycan is, and what says so @param {PseaGlyco} g */
  const glycanSite = g => {
    const s = g.site, at = s.at.map(i => (g.sequence[i - 1] || "") + i).join(t("psea.or"));
    return `<span style="white-space:nowrap" title="${EH(t(`psea.site.${s.confidence}.tip`, { n: s.ions || 0 }))}">${EH(at)} <small class="muted">${EH(t(`psea.site.${s.confidence}`, { n: s.ions || 0 }))}</small></span>`;
  };
  const glycan = (/** @type {PseaGlyco} */ g) => {
    const more = g.composition.others.map(o => o.glycan), name = g.glycan_decoy ? `<i>${EH(t("psea.decoy"))}</i>` : EH(g.glycan);
    return name + (more.length ? ` <small class="muted" title="${EH(t("psea.others.tip") + "\n" + more.join("\n"))}">${EH(t("psea.others", { n: more.length }))}</small>` : "");
  };
  const at = (/** @type {HTMLElement} */ box, /** @type {string} */ id) => /** @type {any} */ (box.querySelector("#psea-" + id));
  /** @param {HTMLElement} box */
  function show(box) {
    at(box, "glyco").hidden = now.kind !== "glycopeptides"; at(box, "glycans").value = now.glycans;
    at(box, "list").textContent = now.glycans === "file" && now.list ? now.list.name : "";
  }
  /** «File…» asks for a list; without one the set stays @param {HTMLElement} box @param {() => void} changed */
  function bind(box, changed) {
    const file = at(box, "listfile"), pick = at(box, "glycans");
    at(box, "kind").onchange = () => { now.kind = at(box, "kind").value; changed(); };
    pick.onchange = () => { if (pick.value === "file") { file.value = ""; file.click(); } else now.glycans = pick.value; show(box); };
    file.onchange = () => { if (file.files[0]) { now.list = file.files[0]; now.glycans = "file"; } show(box); };
  }
  const rate = (/** @type {number} */ q) => (100 * q).toFixed(2);
  /** the three answers of a glycopeptide, side by side @type {[string, boolean, (m: any) => string][]} */
  const RATES = [["psea.c.peptideQ", true, m => rate(m.peptide_q)], ["psea.c.glycanQ", true, m => rate(m.glycan_q)]];
  /** what the columns with a hint say */
  const TIPS = /** @type {Record<string, string>} */ ({ "psea.c.score": "psea.c.score.tip", "psea.c.q": "psea.c.q.tip", "psea.c.sites": "psea.c.sites.tip", "psea.c.ions": "psea.c.ions.tip", "psea.c.ppm": "psea.c.ppm.tip", "psea.c.glycan": "psea.c.glycan.tip", "psea.c.site": "psea.c.site.tip", "psea.c.peptideQ": "psea.c.peptideQ.tip", "psea.c.glycanQ": "psea.c.glycanQ.tip", "psea.c.peptideIons": "psea.c.ions.tip", "psea.c.glycanIons": "psea.c.glycanIons.tip" });
  return { now, text, glycan, glycanSite, rate, RATES, TIPS, show, bind };
})();
/** the markup: the fields and the two tables */
const PSEA_VIEW = (() => {
  const t = (/** @type {string} */ k, /** @type {Record<string, any>} */ p = {}) => I18N.t(k, p);
  const ENZYMES = { trypsin: "Trypsin", "trypsin/p": "Trypsin/P", "lys-c": "Lys-C", "arg-c": "Arg-C", "glu-c": "Glu-C", "asp-n": "Asp-N", chymotrypsin: "Chymotrypsin" };
  /** rows drawn at most: the CSV has them all */
  const MOST = 500;
  const label = (/** @type {string} */ k, /** @type {string} */ field, tip = "") => `<label${tip ? ` title="${EH(t(tip))}"` : ""}>${EH(t(k))} ${field}</label>`;
  const box = (/** @type {string} */ k, width = "5em", hint = "") => `<input data-s="${k}" autocomplete="off" autocapitalize="off" spellcheck="false" style="margin:0;width:${width}"${hint ? ` placeholder="${EH(hint)}"` : ""}>`;
  const ROW = "display:flex;flex-wrap:wrap;gap:8px 14px;align-items:center;margin:8px 0";

  const enzymes = Object.entries(ENZYMES).map(([v, n]) => `<option value="${v}">${n}</option>`).join("");
  /** the settings of a search, the same in this window and in «Proteins» (protein-quant.js) @param {string} more markup beside the last ones */
  function settings(more = "") {
    return `<div style="${ROW}">${label("psea.enzyme", `<select data-s="enzyme">${enzymes}</select>`)}${label("psea.fixed", box("fixed", "17em"), "psea.fixed.tip")}${label("psea.variable", box("variable", "22em"), "psea.variable.tip")}</div>
      <details id="psea-more"><summary>${EH(t("psea.more"))}</summary><div style="${ROW}">${label("psea.missed", box("missed", "3em"), "psea.missed.tip")}${label("psea.maxvar", box("maxvar", "3em"), "psea.maxvar.tip")}${label("psea.prec", box("prec", "6em", t("psea.auto")), "psea.prec.tip")}${label("psea.frag", box("frag", "6em", t("psea.auto")), "psea.frag.tip")}
      ${label("psea.charges", box("charges", "4em"), "psea.charges.tip")}${label("psea.length", box("length", "5em"), "psea.length.tip")}${label("psea.series", box("series", "6em"), "psea.series.tip")}${label("psea.q", box("q", "4em"), "psea.q.tip")}${more}</div></details>`;
  }

  const choice = (/** @type {[string, string][]} */ all, /** @type {string} */ now) => all.map(([v, k]) => `<option value="${v}"${v === now ? " selected" : ""}>${EH(t(k))}</option>`).join("");

  /** @param {{ name: string, label: string }[]} runs @param {string} run @param {PseaKind} kind */
  function fields(runs, run, kind) {
    const list = runs.map(r => `<option value="${EH(r.name)}"${r.name === run ? " selected" : ""}>${EH(r.label)}</option>`).join("");
    return `<div style="${ROW}">${label("psea.kind", `<select id="psea-kind">${choice([["peptides", "psea.peptides"], ["glycopeptides", "psea.glycopeptides"]], kind)}</select>`, "psea.kind.tip")}${label("psea.run", `<select id="psea-run" style="max-width:min(46ch,70vw)">${list}</select>`)}
      <span><button type="button" id="psea-pick" title="${EH(t("psea.fasta.tip"))}">${EH(t("psea.fasta"))}</button> <span id="psea-name" class="muted"></span><input type="file" id="psea-file" accept=".fasta,.fa,.faa,.fas,.gz" hidden></span>
      <span id="psea-glyco">${label("psea.glycans", `<select id="psea-glycans">${choice([["human", "psea.g.human"], ["mammal", "psea.g.mammal"], ["file", "psea.g.file"]], "")}</select>`, "psea.glycans.tip")} <span id="psea-list" class="muted"></span><input type="file" id="psea-listfile" accept=".txt,.glyc,.csv,.tsv" hidden></span></div>
      ${settings()}
      <div style="${ROW}"><button type="button" id="psea-go" class="pri">${EH(t("psea.go"))}</button><button type="button" id="psea-stop" hidden>${EH(t("psea.stop"))}</button><progress id="psea-bar" aria-label="${EH(t("psea.progress"))}" style="flex:0 1 220px;accent-color:var(--accent)" hidden></progress><span id="psea-say" role="status"></span></div>
      <p id="psea-msg" role="alert" style="color:var(--bad);margin:4px 0"></p><div id="psea-out"></div>`;
  }

  /** «S5», or the end of the chain @param {PseaMatch} m @param {number} at */
  const place = (m, at) => at === 0 ? t("psea.nterm") : at > m.sequence.length ? t("psea.cterm") : m.sequence[at - 1] + at;
  const sites = (/** @type {PseaMatch} */ m) => m.sites.map(s => `<span style="white-space:nowrap">${EH(s.mod)} ${EH(place(m, s.at))} ${Math.round(100 * s.chance)}%</span>`).join("<br>");
  const goes = (/** @type {number} */ n) => `<button type="button" class="link" data-scan="${n}" title="${EH(t("psea.scan.tip"))}">${n}</button>`;
  /** the first two proteins, the others in the tooltip */
  const names = (/** @type {string[]} */ p) => `<span title="${EH(p.join("\n"))}">${EH(p.slice(0, 2).join(", "))}${p.length > 2 ? ` +${p.length - 2}` : ""}</span>`;
  const held = (/** @type {string[]} */ p, /** @type {boolean} */ decoy) => decoy ? `<i>${EH(t("psea.decoy"))}</i>` : names(p);
  const ties = (/** @type {PseaMatch} */ m) => m.ties.length ? ` <small class="muted" title="${EH(m.ties.join("\n"))}">${EH(t("psea.ties", { n: m.ties.length }))}</small>` : "";

  const { glycan, glycanSite, rate, RATES, TIPS } = PSEA_GLYCO;
  const holders = (/** @type {any} */ p) => held([...new Set(/** @type {string[]} */ (p.proteins.map((/** @type {{ accession: string }} */ x) => x.accession)))], p.decoy);

  /** a column: the key of its name, whether it holds numbers, its cell @type {Record<string, [string, boolean, (m: any) => string][]>} */
  const COLUMNS = {
    peptides: [["psea.c.peptide", false, p => EH(p.sequence)], ["psea.c.proteins", false, holders], ["psea.c.spectra", true, p => String(p.spectra)],
      ["psea.c.score", true, p => p.score.toFixed(1)], ["psea.c.q", true, p => rate(p.q)], ["psea.c.best", true, p => goes(p.best_scan)]],
    spectra: [["psea.c.peptide", false, m => EH(m.peptide) + ties(m)], ["psea.c.scan", true, m => goes(m.scan)], ["psea.c.rt", true, m => m.rt.toFixed(2)], ["psea.c.mz", true, m => m.mz.toFixed(4)], ["psea.c.z", true, m => String(m.charge)],
      ["psea.c.ppm", true, m => m.ppm.toFixed(1).replace(/^-(0\.0)$/, "$1")], ["psea.c.ions", true, m => m.ions.join("/")], ["psea.c.score", true, m => m.score.toFixed(1)], ["psea.c.q", true, m => rate(m.q)], ["psea.c.sites", false, sites], ["psea.c.proteins", false, m => held(m.proteins, m.decoy)]],
    glycopeptides: [["psea.c.peptide", false, p => EH(p.sequence)], ["psea.c.glycan", false, glycan], ["psea.c.site", false, glycanSite], ["psea.c.proteins", false, holders], ["psea.c.spectra", true, p => String(p.spectra)], ["psea.c.score", true, p => p.score.toFixed(1)], ...RATES, ["psea.c.best", true, p => goes(p.best_scan)]],
    glycospectra: [["psea.c.peptide", false, m => EH(m.peptide)], ["psea.c.glycan", false, glycan], ["psea.c.site", false, glycanSite], ["psea.c.scan", true, m => goes(m.scan)], ["psea.c.rt", true, m => m.rt.toFixed(2)], ["psea.c.mz", true, m => m.mz.toFixed(4)], ["psea.c.z", true, m => String(m.charge)],
      ["psea.c.ppm", true, m => m.ppm.toFixed(1).replace(/^-(0\.0)$/, "$1")], ["psea.c.peptideIons", true, m => m.peptide_ions.join("/")], ["psea.c.glycanIons", true, m => m.glycan_ions.join("/")], ["psea.c.score", true, m => m.score.toFixed(1)], ...RATES, ["psea.c.proteins", false, holders]],
  };
  const NAMES = /** @type {Record<string, string>} */ ({ peptides: "psea.peptides", glycopeptides: "psea.glycopeptides", spectra: "psea.spectra" });
  const words = (/** @type {any} */ r) => `${r.peptide || ""} ${r.sequence} ${r.glycan || ""} ${r.proteins.map((/** @type {any} */ p) => p.accession || p).join(" ")}`.toLowerCase();

  /** @param {PseaDoc} d @param {string} which @param {string} find */
  function table(d, which, find) {
    const all = /** @type {any[]} */ (which === "spectra" ? d.matches : d.glycopeptides || d.peptides), want = find.trim().toLowerCase(), hit = want ? all.filter(r => words(r).includes(want)) : all, cols = COLUMNS[which === "spectra" && d.glycopeptides ? "glycospectra" : which];
    if (!hit.length) return `<p class="muted">${EH(t(all.length ? "psea.noRow" : "psea.none"))}</p>`;
    const head = cols.map(([k, num]) => `<th scope="col"${num ? ' class="num"' : ""} style="position:sticky;top:0;background:var(--panel)"${TIPS[k] ? ` title="${EH(t(TIPS[k]))}"` : ""}>${EH(t(k))}</th>`).join("");
    const rows = hit.slice(0, MOST).map(r => `<tr>${cols.map(([, num, cell], i) => i ? `<td${num ? ' class="num"' : ""}>${cell(r)}</td>` : `<th scope="row" style="font-weight:400;text-align:left;white-space:normal;overflow-wrap:anywhere;min-width:18ch;max-width:32ch">${cell(r)}</th>`).join("")}</tr>`).join("");
    return `<div id="psea-scroll" role="region" tabindex="0" aria-label="${EH(t(NAMES[which]))}" style="overflow:auto;max-height:46vh"><table class="sm" id="psea-table"><thead><tr>${head}</tr></thead><tbody>${rows}</tbody></table></div>${hit.length > MOST ? `<p class="muted">${EH(t("psea.most", { n: MOST, all: hit.length }))}</p>` : ""}`;
  }

  /** what the engine read and chose, in one line @param {PseaDoc} d */
  function facts(d) {
    const tol = (/** @type {PseaTol} */ x) => `${x.tol} ${x.unit}`, left = d.fasta.left;
    const n = { s: d.spectra.accepted, all: d.spectra.searched, q: +(100 * d.settings.q).toFixed(3) };
    const found = d.glycopeptides ? t("psea.foundGlyco", { ...n, p: d.glycopeptides.filter(p => !p.decoy && !p.glycan_decoy).length, g: d.glycans?.compositions }) : t("psea.found", { ...n, p: d.peptides.filter(p => !p.decoy).length });
    return [found, t("psea.tols", { prec: tol(d.settings.precursor), frag: tol(d.settings.fragment) }),
      left.damaged ? t("psea.damaged", { n: left.damaged, names: left.damaged_names.slice(0, 3).join(", ") }) : "", left.decoys ? t("psea.leftDecoys", { n: left.decoys }) : ""].filter(Boolean).map(EH).join(" ");
  }

  /** @param {PseaDoc} d @param {string} which @param {string} find */
  function result(d, which, find) {
    const tab = (/** @type {string} */ id) => `<button type="button" data-t="${id}" aria-pressed="${id === which}" class="${id === which ? "on" : ""}">${EH(t(NAMES[id]))}</button>`;
    return `<p id="psea-facts">${facts(d)}</p><div style="${ROW}"><span class="seg">${tab(d.glycopeptides ? "glycopeptides" : "peptides")}${tab("spectra")}</span><input type="search" id="psea-find" aria-label="${EH(t("psea.find"))}" placeholder="${EH(t("psea.find"))}" value="${EH(find)}" style="margin:0;flex:0 1 24ch">
      <button type="button" id="psea-csv" title="${EH(t("psea.csv.tip"))}">CSV</button><button type="button" id="psea-json" title="${EH(t("psea.json.tip"))}">JSON</button></div><div id="psea-rows">${table(d, which, find)}</div>`;
  }
  return { fields, result, table, settings, enzymes, names, rate, label, box, ROW, MOST };
})();
/** what the window asks of the page and of the engine: the open runs, the settings, a scan on screen, a table */
const PSEA_ASK = (() => {
  const same = { enzyme: "trypsin", fixed: "Carbamidomethyl@C", variable: "Oxidation@M; Acetyl@protein:N-term", missed: "2", maxvar: "2", prec: "", frag: "", q: "1" };
  /** what was chosen for each search, kept while the page is open */
  const asked = /** @type {Record<PseaKind, Record<string, string>>} */ ({ peptides: { ...same, charges: "2-4", length: "7-50", series: "b,y" }, glycopeptides: { ...same, charges: "2-6", length: "6-40", series: "b,c,y,z." } });
  const base = (/** @type {any} */ f) => String(f.file || "").split("#")[0];
  const engine = () => /** @type {any} */ (window).MZLAB_RUST;
  function runs() {
    /** @type {Map<string, { name: string, label: string }>} */ const all = new Map();
    for (const f of typeof E === "undefined" ? [] : E.files) if (f && !f.gone && !f._pre && base(f) && !all.has(base(f))) all.set(base(f), { name: base(f), label: base(f) });
    return [...all.values()];
  }
  /** an empty field is the choice of the engine @param {PseaKind} kind @param {string} glycans a set, or the text of a list */
  function query(kind = "peptides", glycans = "") {
    const q = new URLSearchParams(), mine = asked[kind];
    if (kind === "glycopeptides") { q.set("of", kind); q.set("glycans", glycans); }
    for (const [k, v] of Object.entries(mine)) if (v.trim()) q.set(k, k === "q" ? String(+v.replace(",", ".") / 100) : v.trim());
    // no rule at all is a choice, not the standard of the engine
    for (const k of ["fixed", "variable"]) if (!mine[k].trim()) q.set(k, "none");
    return q.toString();
  }
  /** @param {{ error?: string }} r */
  function failure(r) {
    let j = null;
    try { j = JSON.parse(r.error || ""); } catch (_) { /* a text of the browser */ }
    return I18N.err(j || { error_key: "error.memoryBudget", params: {} }).message;
  }
  /** an MS2 scan with its Full Scan beside it in a data-dependent file, else in a panel of its own @param {number} n @param {{ doc: PseaDoc, name: string }} last */
  async function open(n, last) {
    const G = /** @type {any} */ (window), mine = E.files.filter((/** @type {any} */ f) => f && !f.gone && base(f) === last.name), m = last.doc.matches.find(x => x.scan === n);
    /** @type {HTMLDialogElement} */ (document.querySelector("#refdlg")).close();
    const trio = mine.find((/** @type {any} */ f) => G.DDA && G.DDA.trio(f)), f = mine.find((/** @type {any} */ x) => x.kind === ESP.ms2 && x.polarity !== "negative");
    if (trio || !f || !m) { if (mine.length) { await loadScript("ricerca.js"); await G.RICERCA.goScan({ n, k: E.files.indexOf(trio || mine[0]) }); } return; }
    const d = 0.001;
    reveal(openWithUndo(addPanel("spec", { k: f.k, level: 2, prec: m.mz, r0: m.rt - d, r1: m.rt + d, title: ptProduct(m.mz), tab: f.kind })));
  }
  /** @param {{ text: string, name: string, kind: PseaKind }} last @param {string} which */
  async function saveCsv(last, which) {
    const r = await engine().rpc({ op: "lr_pepsearch_csv", body: last.text, table: which });
    if (r.info !== undefined) saveBlob(new Blob([r.info], { type: "text/csv" }), `${last.name}-${last.kind === "glycopeptides" && which === "spectra" ? "glycopeptide-spectra" : which}.csv`);
    else if (window.toast) window.toast(failure(r));
  }
  /** the fields of the settings hold what was chosen; Enter starts @param {HTMLElement} box @param {() => void} go @param {Record<string, string>} [held] what was chosen */
  function bind(box, go, held = asked.peptides) {
    for (const e of box.querySelectorAll("[data-s]")) {
      const i = /** @type {HTMLInputElement} */ (e), k = i.dataset.s || "";
      i.value = held[k];
      i.oninput = () => { held[k] = i.value; };
      i.onkeydown = ev => { if (ev.key === "Enter" && i.tagName === "INPUT") go(); };
    }
  }
  return { asked, base, engine, runs, query, failure, open, saveCsv, bind };
})();
const PSEA = (() => {
  const t = (/** @type {string} */ k, /** @type {Record<string, any>} */ p = {}) => I18N.t(k, p);
  const { base, engine, runs, query, failure } = PSEA_ASK, { now: chosen } = PSEA_GLYCO;
  /** @type {File | null} */ let fasta = null;
  /** @type {{ text: string, doc: PseaDoc, name: string, kind: PseaKind } | null} */ let last = null;
  /** the search that runs, with what it told last @type {{ step: PseaStep | null } | null} */ let now = null;
  let run = "", said = "", wrong = "", find = "", which = "peptides";
  /** the window on screen: a search goes on when it is closed @type {HTMLElement | null} */ let root = null;
  const at = (/** @type {string} */ id) => /** @type {any} */ (root && root.querySelector("#psea-" + id));
  // the reference window may show something else by now
  const live = () => !!at("go");
  /** the file on screen is the one to search first */
  function first() {
    const all = runs(), shown = typeof E === "undefined" ? null : E.files[E.cur];
    if (!all.some(r => r.name === run)) run = shown && !shown.gone ? base(shown) : all[0]?.name || "";
    return all;
  }
  /** what changes while a search runs */
  function state() {
    if (!live()) return;
    const why = !run ? "psea.needRun" : !fasta ? "psea.needFasta" : "", bar = at("bar");
    at("go").disabled = !!now || !!why; at("go").title = why ? t(why) : ""; at("go").hidden = !!now; at("stop").hidden = !now; bar.hidden = !now;
    at("name").textContent = fasta ? fasta.name : t("psea.noFasta");
    if (root) PSEA_GLYCO.show(root);
    const s = now && now.step;
    if (s && s.done) { bar.max = s.all; bar.value = s.done; } else bar.removeAttribute("value");
    const say = !now ? said || (why ? t(why) : "") : s && s.done ? t("psea.doing", { n: s.done, all: s.all }) : t("psea.preparing");
    if (at("say").textContent !== say) at("say").textContent = say;
    if (at("msg").textContent !== wrong) at("msg").textContent = wrong;
  }

  function rows() {
    at("rows").innerHTML = last ? PSEA_VIEW.table(last.doc, which, find) : "";
    for (const b of root ? root.querySelectorAll("[data-scan]") : []) /** @type {HTMLElement} */ (b).onclick = () => { if (last) PSEA_ASK.open(+(/** @type {HTMLElement} */ (b).dataset.scan || 0), last); };
  }
  function draw() {
    if (!live()) return;
    const out = at("out");
    if (!last) { out.innerHTML = ""; return; }
    out.innerHTML = PSEA_VIEW.result(last.doc, which, find);
    for (const b of out.querySelectorAll("[data-t]")) b.onclick = () => { which = b.dataset.t; draw(); out.querySelector(`[data-t="${which}"]`).focus(); };
    /** @type {ReturnType<typeof setTimeout> | undefined} */ let wait;
    at("find").oninput = () => { find = at("find").value; clearTimeout(wait); wait = setTimeout(rows, 150); };
    at("csv").onclick = () => { if (last) PSEA_ASK.saveCsv(last, which); };
    at("json").onclick = () => { if (last) saveBlob(new Blob([last.text], { type: "application/json" }), `${last.name}-${last.kind}.json`); };
    rows();
  }

  async function go() {
    if (now || !fasta || !run) return;
    const mine = now = { step: /** @type {PseaStep | null} */ (null) }, name = run, of = chosen.kind;
    said = wrong = ""; last = null; draw(); state(); at("stop")?.focus();
    const r = await engine().rpc({ op: "lr_pepsearch", name, blob: fasta, query: query(of, await PSEA_GLYCO.text()) }, (/** @type {PseaStep} */ p) => { if (now === mine) { mine.step = p; state(); } });
    now = null;
    if (r.info !== undefined) { last = { text: r.info, doc: JSON.parse(r.info), name, kind: of }; if (which !== "spectra") which = of; said = t("psea.done"); }
    else if (String(r.error).includes("err.load.cancelled")) said = t("psea.stopped");
    else wrong = failure(r);
    const focus = live() && (document.activeElement === document.body || document.activeElement === at("stop"));
    draw(); state();
    if (focus) at("go").focus();
  }

  /** @param {HTMLElement} box */
  function bind(box) {
    root = box;
    const fill = () => PSEA_ASK.bind(box, go, PSEA_ASK.asked[chosen.kind]);
    fill(); PSEA_GLYCO.bind(box, () => { fill(); state(); });
    at("run").onchange = () => { run = at("run").value; state(); };
    at("pick").onclick = () => at("file").click();
    at("file").onchange = () => { fasta = at("file").files[0] || fasta; state(); };
    at("go").onclick = go;
    at("stop").onclick = () => engine().rpc({ op: "lr_pepsearch_stop" });
    /** @type {HTMLDialogElement} */ (box.closest("dialog"))?.addEventListener("close", () => { root = null; }, { once: true });
    draw(); state();
  }
  return { html: () => { const all = first(); return PSEA_VIEW.fields(all, run, chosen.kind); }, bind };
})();
/** @type {any} */ (window).PSEA = PSEA;
