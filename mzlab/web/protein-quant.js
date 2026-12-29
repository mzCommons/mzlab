// @ts-check
// @ts-strict
"use strict";
// «Proteins» in the reference window (tables.js, QQQRef.open("prot")): the protein groups of the open runs and how much of each there is in every run, or in every sample of a label (protein-label.js, loaded first). Everything is
// computed by the engine (`protein-quant/1`, ops lr_proteins* = `mzlab-cli quant proteins`, docs/agenti/proteins.md); this file only asks and draws. The settings of the search
// are those of «Peptide search» (peptide-search.js, loaded first).
/** @typedef {{ accessions: string[], description: string, score: number, q: number, peptides: number, own: number, coverage: number, spectra: number[], areas: number[], sum: (number | null)[], abundance: (number | null)[], explained: { accession: string }[] }} ProtGroup */
/** @typedef {{ sequence: string, variable: string[], charge: number, mz: number, q: number, groups: number, proteins: string[], spectra: number[], area: (number | null)[] }} ProtIon */
/** @typedef {{ name: string, searched: number, accepted: number, ions: number, areas?: number, shift_ppm: number, factor?: number, impure?: number, reporters?: { ms3: boolean } }} ProtRun */
/** @typedef {{ name: string, plex: string, channel: string, role: string, areas: number, signal: number | null, factor: number | null, low: boolean }} ProtSample */
/** @typedef {{ proteins_q: number, normalized: boolean, fasta: { left: { damaged: number, damaged_names: string[] } }, runs: ProtRun[], accepted: { peptides: number, proteins: number }, proteins: ProtGroup[], ions: ProtIon[], label?: { name: string, corrected: boolean, purity: number, plexes: number, bridged: boolean }, samples?: ProtSample[] }} ProtDoc */
/** @typedef {{ done: number, all: number, run?: number, runs?: number }} ProtStep */
/** @typedef {"proteins" | "ions" | "samples" | "runs"} ProtTable */
/** the markup: the fields and the three tables */
const PROT_VIEW = (() => {
  const t = (/** @type {string} */ k, /** @type {Record<string, any>} */ p = {}) => I18N.t(k, p);
  const { label, box, settings, ROW, MOST } = PSEA_VIEW;

  /** @param {{ name: string, label: string }[]} runs @param {Set<string>} out the runs not ticked */
  function fields(runs, out) {
    const one = (/** @type {{ name: string, label: string }} */ r) => `<label style="display:flex;gap:6px;align-items:center;overflow-wrap:anywhere"><input type="checkbox" data-run="${EH(r.name)}"${out.has(r.name) ? "" : " checked"} style="margin:0;flex:none"><span>${EH(r.label)}</span></label>`;
    const more = `${label("prot.q", box("protq", "4em"), "prot.q.tip")}${label("prot.common", box("common", "3em"), "prot.common.tip")}<label title="${EH(t("prot.level.tip"))}"><input type="checkbox" id="prot-level" style="margin:0 6px 0 0">${EH(t("prot.level"))}</label>${PROT_LABEL.more()}`;
    return `<fieldset style="margin:8px 0;padding:4px 10px 8px;border:1px solid var(--line);min-width:0"><legend>${EH(t("prot.runs"))} <span id="prot-n" class="muted"></span></legend>
      <div id="prot-runs" style="display:grid;grid-template-columns:repeat(auto-fill,minmax(min(28ch,100%),1fr));gap:4px 14px;max-height:18vh;overflow:auto">${runs.map(one).join("")}</div></fieldset>
      <div style="${ROW}"><button type="button" id="prot-pick" title="${EH(t("psea.fasta.tip"))}">${EH(t("psea.fasta"))}</button> <span id="prot-name" class="muted"></span><input type="file" id="prot-file" accept=".fasta,.fa,.faa,.fas,.gz" hidden></div>
      ${PROT_LABEL.head()}
      ${settings(more)}
      <div style="${ROW}"><button type="button" id="prot-go" class="pri">${EH(t("prot.go"))}</button><button type="button" id="prot-stop" hidden>${EH(t("psea.stop"))}</button><progress id="prot-bar" aria-label="${EH(t("prot.progress"))}" style="flex:0 1 220px;accent-color:var(--accent)" hidden></progress><span id="prot-say" role="status"></span></div>
      <p id="prot-msg" role="alert" style="color:var(--bad);margin:4px 0"></p><div id="prot-out"></div>`;
  }

  const rate = (/** @type {number} */ q) => (100 * q).toFixed(2);
  /** three figures; a missing amount is not a zero @param {number | null} v */
  const amount = v => v === null ? `<span class="muted" title="${EH(t("prot.missing"))}">${EH(t("prot.absent"))}</span>` : v.toExponential(2).replace("e+", "e");
  const names = (/** @type {string[]} */ p) => `<span title="${EH(p.join("\n"))}">${EH(p.slice(0, 2).join(", "))}${p.length > 2 ? ` +${p.length - 2}` : ""}</span>`;
  const short = (/** @type {string} */ s) => `<span title="${EH(s)}" style="display:block;max-width:34ch;overflow:hidden;text-overflow:ellipsis;white-space:nowrap">${EH(s)}</span>`;
  /** the head of a column that has the name of a sample, or of a run without a label @param {ProtDoc} d @param {(i: number) => (r: any) => string} cell @returns {[string, boolean, (r: any) => string, string][]} */
  const byRun = (d, cell) => /** @type {{ name: string }[]} */ (d.samples || d.runs).map((r, i) => [r.name, true, cell(i), r.name]);

  /** a column: its name, whether it holds numbers, its cell, its tooltip @param {ProtDoc} d @param {ProtTable} which @returns {[string, boolean, (r: any) => string, string][]} */
  function columns(d, which) {
    const areas = /** @type {[string, boolean, (r: any) => string, string][]} */ ([[t("prot.c.areas"), true, r => String(r.areas), t(d.label ? "prot.c.read.tip" : "prot.c.areas.tip")], [t("prot.c.factor"), true, r => r.factor === null ? "" : r.factor.toFixed(3), t("prot.c.factor.tip")]]);
    if (which === "samples") return [[t("prot.sample"), false, r => EH(r.name), ""], [t("prot.channel"), false, r => EH(r.channel), ""], [t("prot.c.plex"), false, r => short(r.plex), t("prot.c.plex.tip")], [t("prot.role"), false, r => EH(t(`prot.role.${r.role}`)), t("prot.role.tip")], [t("prot.c.signal"), true, r => `${amount(r.signal)}${r.low ? ` <strong title="${EH(t("prot.low.tip"))}">${EH(t("prot.low"))}</strong>` : ""}`, t("prot.c.signal.tip")], ...areas];
    const from = /** @type {[string, boolean, (r: any) => string, string][]} */ ([[t("prot.c.impure"), true, r => String(r.impure), t("prot.c.impure.tip")], [t("prot.c.from"), false, r => EH(t(r.reporters ? r.reporters.ms3 ? "prot.from.ms3" : "prot.from.ms2" : "prot.from.ms1")), ""]]);
    if (which === "runs") return [[t("psea.run"), false, r => EH(r.name), ""], [t("prot.c.spectra"), true, r => `${r.accepted}/${r.searched}`, t("prot.c.spectra.tip")], [t("prot.c.ions"), true, r => String(r.ions), t("prot.c.ions.tip")], ...(d.label ? from : areas),
      [t("psea.c.ppm"), true, r => r.shift_ppm.toFixed(2), t("prot.c.ppm.tip")]];
    if (which === "ions") return [[t("psea.c.peptide"), false, r => EH(r.sequence), ""], [t("prot.c.mods"), false, r => EH(r.variable.join(", ")), ""], [t("psea.c.z"), true, r => String(r.charge), ""], [t("psea.c.mz"), true, r => r.mz.toFixed(4), ""], [t("psea.c.proteins"), false, r => names(r.proteins), ""], ...byRun(d, i => r => amount(r.area[i]))];
    return [[t("prot.c.group"), false, r => names(r.accessions), t("prot.c.group.tip")], [t("prot.c.name"), false, r => short(r.description), ""], [t("prot.c.peptides"), true, r => `${r.own}/${r.peptides}`, t("prot.c.peptides.tip")], [t("prot.c.coverage"), true, r => (100 * r.coverage).toFixed(0), ""],
      [t("psea.c.q"), true, r => rate(r.q), t("prot.c.q.tip")], ...byRun(d, i => r => amount(r.abundance[i]))];
  }
  const NAMES = { proteins: "prot.proteins", ions: "prot.ions", samples: "prot.samples", runs: "prot.runs" };
  const words = (/** @type {any} */ r) => [r.sequence, r.description, r.name, r.channel, r.plex, ...(r.accessions || []), ...(r.proteins || []), ...(r.explained || []).map((/** @type {any} */ e) => e.accession)].join(" ").toLowerCase();

  /** @param {ProtDoc} d @param {ProtTable} which @param {string} find */
  function table(d, which, find) {
    const all = /** @type {any[]} */ (d[which] || []), want = find.trim().toLowerCase(), hit = want ? all.filter(r => words(r).includes(want)) : all, cols = columns(d, which);
    if (!hit.length) return `<p class="muted">${EH(t(all.length ? "psea.noRow" : "prot.none"))}</p>`;
    const head = cols.map(([name, num, , tip], i) => `<th scope="col"${num ? ' class="num"' : ""} style="position:sticky;top:0;${i ? "" : "left:0;z-index:2;"}background:var(--panel)"${tip ? ` title="${EH(tip)}"` : ""}><span style="display:block;max-width:16ch;overflow:hidden;text-overflow:ellipsis;white-space:nowrap${num ? ";margin-left:auto" : ""}">${EH(name)}</span></th>`).join("");
    const row = (/** @type {any} */ r) => `<tr>${cols.map(([, num, cell], i) => i ? `<td${num ? ' class="num"' : ""}>${cell(r)}</td>` : `<th scope="row" style="font-weight:400;text-align:left;position:sticky;left:0;z-index:1;background:var(--panel)">${cell(r)}</th>`).join("")}</tr>`;
    return `<div id="prot-scroll" role="region" tabindex="0" aria-label="${EH(t(NAMES[which]))}" style="overflow:auto;max-height:46vh"><table class="sm" id="prot-table"><thead><tr>${head}</tr></thead><tbody>${hit.slice(0, MOST).map(row).join("")}</tbody></table></div>${hit.length > MOST ? `<p class="muted">${EH(t("psea.most", { n: MOST, all: hit.length }))}</p>` : ""}`;
  }

  /** what the amounts of a label can say @param {ProtDoc} d */
  function labelled(d) {
    const l = d.label;
    if (!l) return [];
    const ms2 = d.runs.some(r => r.reporters && !r.reporters.ms3), plain = l.name.startsWith("tmt") && !l.corrected;
    return [ms2 ? t("prot.say.ms2") : "", plain ? t("prot.say.plain") : "", l.plexes > 1 && !l.bridged && !l.name.startsWith("silac") ? t("prot.say.apart") : ""];
  }
  /** what was found, in one line @param {ProtDoc} d */
  function facts(d) {
    const left = d.fasta.left;
    return [t("prot.found", { n: d.accepted.proteins, p: d.accepted.peptides, q: +(100 * d.proteins_q).toFixed(3) }), left.damaged ? t("psea.damaged", { n: left.damaged, names: left.damaged_names.slice(0, 3).join(", ") }) : "", ...labelled(d)].filter(Boolean).map(EH).join(" ");
  }

  /** @param {ProtDoc} d @param {ProtTable} which @param {string} find */
  function result(d, which, find) {
    const tab = (/** @type {ProtTable} */ id) => `<button type="button" data-t="${id}" aria-pressed="${id === which}" class="${id === which ? "on" : ""}">${EH(t(NAMES[id]))}</button>`;
    const save = (/** @type {string} */ id, /** @type {string} */ name) => `<button type="button" data-save="${id}" title="${EH(t(`prot.${id}.tip`))}">${name}</button>`;
    return `<p id="prot-facts">${facts(d)}</p><div style="${ROW}"><span class="seg">${tab("proteins")}${tab("ions")}${d.samples ? tab("samples") : ""}${tab("runs")}</span><input type="search" id="prot-find" aria-label="${EH(t("psea.find"))}" placeholder="${EH(t("psea.find"))}" value="${EH(find)}" style="margin:0;flex:0 1 24ch">
      ${save("csv", "CSV")}${save("json", "JSON")}${save("mzid", "mzIdentML")}${save("mztab", "mzTab")}</div><div id="prot-rows">${table(d, which, find)}</div>`;
  }
  return { fields, result, table };
})();
/** saves the answer or an export of the last study @param {string} what the button @param {{ text: string }} from @param {ProtTable} which the table on screen */
async function saveProteins(what, from, which) {
  if (what === "json") { saveBlob(new Blob([from.text], { type: "application/json" }), "proteins.json"); return; }
  const table = which === "ions" ? "ions" : "proteins", csv = what === "csv";
  const r = await PSEA_ASK.engine().rpc(csv ? { op: "lr_proteins_csv", body: from.text, table } : { op: "lr_proteins_file", format: what });
  if (r.info !== undefined) saveBlob(new Blob([r.info], { type: csv ? "text/csv" : what === "mzid" ? "application/xml" : "text/tab-separated-values" }), csv ? `${table}.csv` : `proteins.${what === "mzid" ? "mzid" : "mzTab"}`);
  else if (window.toast) window.toast(PSEA_ASK.failure(r));
}
const PROT = (() => {
  const t = (/** @type {string} */ k, /** @type {Record<string, any>} */ p = {}) => I18N.t(k, p);
  const { engine, runs, query, failure } = PSEA_ASK, asked = PSEA_ASK.asked.peptides;
  asked.protq ||= "1"; asked.common ||= "1";
  /** @type {File | null} */ let fasta = null;
  /** @type {{ text: string, doc: ProtDoc } | null} */ let last = null;
  /** the study that runs, with what it told last @type {{ step: ProtStep | null } | null} */ let now = null;
  /** the runs left out by hand: a run opened later is in @type {Set<string>} */ const out = new Set();
  let said = "", wrong = "", find = "", level = true, which = /** @type {ProtTable} */ ("proteins");
  /** the window on screen: a study goes on when it is closed @type {HTMLElement | null} */ let root = null;
  const at = (/** @type {string} */ id) => /** @type {any} */ (root && root.querySelector("#prot-" + id));
  // the reference window may show something else by now
  const live = () => !!at("go");
  const chosen = () => runs().map(r => r.name).filter(n => !out.has(n));

  /** what changes while a study runs */
  function state() {
    if (!live()) return;
    const picked = chosen(), why = !picked.length ? "prot.needRun" : !fasta ? "psea.needFasta" : "", bar = at("bar");
    at("go").disabled = !!now || !!why; at("go").title = why ? t(why) : ""; at("go").hidden = !!now; at("stop").hidden = !now; bar.hidden = !now;
    at("n").textContent = t("prot.picked", { n: picked.length, all: runs().length });
    at("name").textContent = fasta ? fasta.name : t("psea.noFasta");
    const s = now && now.step, of = s && s.runs ? s.runs : 1, k = s && s.run ? s.run : 0;
    // the bar goes over all the runs
    if (s && s.all) { bar.max = of; bar.value = k + s.done / s.all; } else if (!k) bar.removeAttribute("value");
    const say = !now ? said || (why ? t(why) : "") : s && s.all ? t("prot.doing", { run: k + 1, runs: of, n: s.done, all: s.all }) : t("psea.preparing");
    if (at("say").textContent !== say) at("say").textContent = say;
    if (at("msg").textContent !== wrong) at("msg").textContent = wrong;
  }

  const rows = () => { at("rows").innerHTML = last ? PROT_VIEW.table(last.doc, which, find) : ""; };
  function draw() {
    if (!live()) return;
    const box = at("out");
    if (!last) { box.innerHTML = ""; return; }
    box.innerHTML = PROT_VIEW.result(last.doc, which, find);
    for (const b of box.querySelectorAll("[data-t]")) b.onclick = () => { which = b.dataset.t; draw(); box.querySelector(`[data-t="${which}"]`).focus(); };
    for (const b of box.querySelectorAll("[data-save]")) b.onclick = () => { if (last) saveProteins(b.dataset.save, last, which); };
    /** @type {ReturnType<typeof setTimeout> | undefined} */ let wait;
    at("find").oninput = () => { find = at("find").value; clearTimeout(wait); wait = setTimeout(rows, 150); };
  }

  async function go() {
    const names = chosen();
    if (now || !fasta || !names.length) return;
    const mine = now = { step: /** @type {ProtStep | null} */ (null) };
    const q = new URLSearchParams(query());
    q.set("protq", String(+asked.protq.replace(",", ".") / 100 || asked.protq)); q.set("common", asked.common);
    if (!level) { q.set("normalize", "none"); q.delete("reference"); }
    PROT_LABEL.put(q, names);
    said = wrong = ""; last = null; draw(); state(); at("stop")?.focus();
    const r = await engine().rpc({ op: "lr_proteins", names, blob: fasta, query: q.toString() }, (/** @type {ProtStep} */ p) => { if (now === mine) { mine.step = p; state(); } });
    now = null;
    if (r.info !== undefined) { last = { text: r.info, doc: JSON.parse(r.info) }; if (which === "samples" && !last.doc.samples) which = "proteins"; said = t("psea.done"); }
    else if (String(r.error).includes("err.load.cancelled")) said = t("psea.stopped");
    else wrong = failure(r);
    const focus = live() && (document.activeElement === document.body || document.activeElement === at("stop"));
    draw(); state();
    if (focus) at("go").focus();
  }

  /** @param {HTMLElement} box */
  function bind(box) {
    root = box;
    PSEA_ASK.bind(box, go);
    const mix = PROT_LABEL.bind(box, chosen);
    for (const e of box.querySelectorAll("[data-run]")) {
      const i = /** @type {HTMLInputElement} */ (e), name = i.dataset.run || "";
      i.onchange = () => { if (i.checked) out.delete(name); else out.add(name); mix(); state(); };
    }
    at("level").checked = level;
    at("level").onchange = () => { level = at("level").checked; };
    at("pick").onclick = () => at("file").click();
    at("file").onchange = () => { fasta = at("file").files[0] || fasta; state(); };
    at("go").onclick = go;
    at("stop").onclick = () => engine().rpc({ op: "lr_pepsearch_stop" });
    /** @type {HTMLDialogElement} */ (box.closest("dialog"))?.addEventListener("close", () => { root = null; }, { once: true });
    draw(); state();
  }
  return { html: () => PROT_VIEW.fields(runs(), out), bind };
})();
/** @type {any} */ (window).PROT = PROT;
