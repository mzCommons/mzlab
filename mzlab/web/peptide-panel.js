// @ts-check
// @ts-strict
"use strict";
// «Peptide panel» in the reference window (tables.js, QQQRef.open("ppan")): the peptides of a transition list measured in the SRM or PRM runs of the session.
// Everything is computed by the engine (`peptide-panel/1`, route api/peptide_panel = `mzlab-cli quant peptides`, docs/agenti/peptide-panel.md); this file only asks and
// draws: one table of versions by runs, and the ions of the cell that is open. Loaded when the window first opens.
/** @typedef {{ state: string, area: number | null, sn: number | null, r: number | null, deviation: number | null, points: number, flags: string[] }} PanIon */
/** @typedef {{ area: number | null, ratio: number | null, amount: number | null, range: string | null, ions: (PanIon | null)[] }} PanVersion */
/** @typedef {{ rt: number | null, from: number | null, to: number | null, flags: string[], versions: PanVersion[] }} PanPeptide */
/** @typedef {{ peptide: string, mz: number, standard: boolean, curve: { r2?: number | null, points?: number, from?: number, to?: number, error?: string } | null }} PanName */
/** @typedef {{ peptides: { charge: number, ions: string[], versions: PanName[] }[], standards_not_found: string[], runs: { file: string, kind: string, standard_amount: number | null, peptides: PanPeptide[] }[] }} PanDoc */
/** @typedef {{ run: number, peptide: number, version: number }} PanCell */
const PANEL_VIEW = (() => {
  const t = (/** @type {string} */ k, /** @type {Record<string, any>} */ p = {}) => I18N.t(k, p);
  /** the doubts of the engine, in words (literal keys: tools/controlla_i18n.py reads them) */
  const FLAGS = () => /** @type {Record<string, string>} */ ({
    not_in_run: t("ppan.f.not_in_run"), no_peak: t("ppan.f.no_peak"), window_cut: t("ppan.f.window_cut"), peak_cut: t("ppan.f.peak_cut"), few_points: t("ppan.f.few_points"),
    second_peak: t("ppan.f.second_peak"), no_standard: t("ppan.f.no_standard"), standard_low: t("ppan.f.standard_low"), several_traces: t("ppan.f.several_traces"),
    share_high: t("ppan.f.share_high"), share_low: t("ppan.f.share_low"), share_unclear: t("ppan.f.share_unclear"), missing: t("ppan.f.missing"), shape: t("ppan.f.shape"), shifted: t("ppan.f.shifted"),
    below: t("ppan.f.below"), above: t("ppan.f.above") });
  const say = (/** @type {string[]} */ flags) => { const W = FLAGS(); return flags.map(f => W[f] || f); };
  const four = (/** @type {number | null} */ v) => (v === null ? "–" : String(Number(v.toPrecision(4))));
  const share = (/** @type {number | null} */ v) => (v === null ? "" : `${Math.abs(v) < 0.005 ? "" : v > 0 ? "+" : "−"}${Math.abs(v * 100).toFixed(0)} %`);
  const charge = (/** @type {number} */ z) => `<sup>${z > 1 ? z : ""}+</sup>`;
  const STUCK = "position:sticky;left:0;background:var(--panel)";

  /** what the cells can show, in the order of use @param {PanDoc} d @returns {("amount" | "ratio" | "area")[]} */
  function values(d) {
    const has = (/** @type {"amount" | "ratio" | "area"} */ k) => d.runs.some(r => r.peptides.some(p => p.versions.some(v => v[k] !== null)));
    return (/** @type {("amount" | "ratio" | "area")[]} */ (["amount", "ratio", "area"])).filter(has);
  }
  /** every doubt on a version in a run @param {PanPeptide} p @param {PanVersion} v */
  const doubts = (p, v) => [...new Set([...p.flags, ...v.ions.flatMap(i => i?.flags || []), ...(v.range && v.range !== "inside" ? [v.range] : [])])];

  /** the calibration of a peptide, in one line @param {PanName} name */
  function curve(name) {
    const c = name.curve;
    return !c ? "" : c.error ? t("ppan.noCurve") : t("ppan.curve", { n: c.points, from: four(c.from ?? null), to: four(c.to ?? null), r2: c.r2 == null ? "–" : c.r2.toFixed(4) });
  }

  /** @param {PanDoc} d @param {"amount" | "ratio" | "area"} what @param {PanCell | null} open */
  function table(d, what, open) {
    const head = d.runs.map(r => `<th scope="col" class="num"${r.standard_amount === null ? "" : ` title="${EH(t("ppan.level", { n: r.standard_amount }))}"`}>${EH(r.file)}</th>`).join("");
    const rows = d.peptides.flatMap((p, k) => p.versions.map((name, v) => {
      // the labelled standard has a row of its own only where its area is shown
      if (name.standard && what !== "area" && p.versions.length > 1) return "";
      const cells = d.runs.map((r, i) => {
        const one = r.peptides[k], got = one.versions[v], bad = doubts(one, got), on = !!open && open.run === i && open.peptide === k && open.version === v;
        const label = t("ppan.cell", { peptide: name.peptide, file: r.file });
        return `<td class="num"><button type="button" class="lnk" data-cell="${i},${k},${v}" aria-pressed="${on}" aria-label="${EH(`${label}: ${four(got[what])}${bad.length ? `, ${say(bad).join(", ")}` : ""}`)}"${bad.length ? ` title="${EH(say(bad).join("\n"))}"` : ""}${on ? ' style="font-weight:700"' : ""}>${bad.length ? '<span style="color:var(--bad)">!</span> ' : ""}${four(got[what])}</button></td>`;
      }).join("");
      const tip = curve(name);
      return `<tr><th scope="row" style="${STUCK}"${tip ? ` title="${EH(tip)}"` : ""}>${EH(name.peptide)}${charge(p.charge)}</th>${cells}</tr>`;
    })).join("");
    return `<div role="region" tabindex="0" id="ppan-scroll" aria-label="${EH(t("ppan.results"))}" style="overflow:auto;max-height:44vh"><table class="sm" id="ppan-table"><caption class="sr-only">${EH(t("ppan.results"))}</caption>
      <thead><tr><th scope="col" style="${STUCK}">${EH(t("ppan.peptide"))}</th>${head}</tr></thead><tbody>${rows}</tbody></table></div>`;
  }

  /** the ions of one peptide in one run, light beside labelled @param {PanDoc} d @param {PanCell} at */
  function detail(d, at) {
    const p = d.peptides[at.peptide], r = d.runs[at.run], one = r.peptides[at.peptide], W = FLAGS(), many = p.versions.length > 1;
    const when = one.rt === null ? "" : `${EH(t("ppan.time", { rt: one.rt.toFixed(2), from: (one.from ?? 0).toFixed(2), to: (one.to ?? 0).toFixed(2) }))}`;
    const rows = p.versions.flatMap((name, v) => one.versions[v].ions.map((m, i) => (!m ? "" : `<tr><th scope="row">${EH(p.ions[i])}</th>${many ? `<td>${EH(t(name.standard ? "ppan.standard" : "ppan.light"))}</td>` : ""}
      <td class="num">${m.state === "not_measured" ? EH(t("ppan.notMeasured")) : four(m.area)}</td><td class="num">${m.sn === null ? "" : m.sn.toFixed(0)}</td><td class="num">${share(m.deviation)}</td><td>${EH(m.flags.map(f => W[f] || f).join(", "))}</td></tr>`))).join("");
    return `<h4>${EH(p.versions[at.version].peptide)}${charge(p.charge)}, ${EH(r.file)}</h4><p>${when}${one.flags.length ? ` <span style="color:var(--bad)">${EH(say(one.flags).join(", "))}</span>` : ""}${curve(p.versions[at.version]) ? `<br>${EH(curve(p.versions[at.version]))}` : ""}</p>
      <div style="overflow-x:auto" role="region" tabindex="0" aria-label="${EH(t("ppan.ions"))}"><table class="sm" id="ppan-ions"><thead><tr><th scope="col">${EH(t("ppan.ion"))}</th>${many ? `<th scope="col">${EH(t("ppan.version"))}</th>` : ""}<th scope="col" class="num" title="${EH(t("ppan.area.tip"))}">${EH(t("ppan.area"))}</th>
      <th scope="col" class="num">S/N</th><th scope="col" class="num" title="${EH(t("ppan.share.tip"))}">${EH(t("ppan.share"))}</th><th scope="col">${EH(t("ppan.doubts"))}</th></tr></thead><tbody>${rows}</tbody></table></div>`;
  }

  /** @param {{ list: { name: string } | null, levels: { name: string } | null, set: Record<string, string> }} asked @param {string[]} files @param {Set<string>} off */
  function fields(asked, files, off) {
    const pick = (/** @type {string} */ id, /** @type {string} */ text, /** @type {string} */ tip, /** @type {{ name: string } | null} */ f) => `<button type="button" id="ppan-${id}" title="${EH(tip)}">${EH(f ? f.name : text)}</button>
      <input type="file" id="ppan-${id}-file" accept=".csv,.tsv,.txt,text/csv,text/plain" hidden aria-label="${EH(text)}">`;
    const field = (/** @type {string} */ k, /** @type {string} */ text, /** @type {string} */ tip) => `<label title="${EH(tip)}">${EH(text)} <input data-k="${k}" inputmode="decimal" autocomplete="off" value="${EH(asked.set[k])}" style="width:56px"></label>`;
    const boxes = files.map(f => `<label style="display:block"><input type="checkbox" data-run="${EH(f)}"${off.has(f) ? "" : " checked"}> ${EH(f)}</label>`).join("");
    return `<div class="row" style="justify-content:flex-start;align-items:center;flex-wrap:wrap;gap:8px">${pick("list", t("ppan.list"), t("ppan.list.tip"), asked.list)}<button type="button" class="lnk" id="ppan-example" title="${EH(t("ppan.example.tip"))}">${EH(t("ppan.example"))}</button>
      ${pick("levels", t("ppan.levels"), t("ppan.levels.tip"), asked.levels)}${field("min_sn", t("ppan.sn"), t("ppan.sn.tip"))}${field("ppm", t("ppan.ppm"), t("ppan.ppm.tip"))}
      <button type="button" id="ppan-go" class="primary">${EH(t("ppan.go"))}</button><button type="button" id="ppan-csv" title="${EH(t("ppan.csv.tip"))}">CSV</button></div>
      <details style="margin-top:8px"><summary id="ppan-n"></summary><div style="max-height:20vh;overflow:auto">${boxes}</div></details>
      <p id="ppan-msg" role="status" style="margin:4px 0"></p><div id="ppan-out"></div>`;
  }
  /** @param {PanDoc} d @param {"amount" | "ratio" | "area"} what @param {PanCell | null} open */
  function result(d, what, open) {
    const names = { amount: t("ppan.v.amount"), ratio: t("ppan.v.ratio"), area: t("ppan.v.area") }, all = values(d);
    const choose = all.length < 2 ? "" : `<p><label>${EH(t("ppan.show"))} <select id="ppan-what">${all.map(v => `<option value="${v}"${v === what ? " selected" : ""}>${EH(names[v])}</option>`).join("")}</select></label></p>`;
    const lost = d.standards_not_found.length ? `<p style="color:var(--bad)">${EH(t("ppan.lost", { files: d.standards_not_found.join(", ") }))}</p>` : "";
    return `${lost}${choose}${table(d, what, open)}<div id="ppan-detail">${open ? detail(d, open) : `<p class="muted">${EH(t("ppan.hint"))}</p>`}</div>`;
  }
  return { fields, result, values };
})();
const PANEL_ASK = (() => {
  const EXAMPLE = "peptide,charge,ion,rt,window,amount\nAGLTSVEK,2,y4,10,2,\nAGLTSVEK,2,y5,10,2,\nAGLTSVEK,2,y6,10,2,\n" +
    ["y4", "y5", "y6"].map(i => `AGLTSVEK[Label:13C(6)15N(2)],2,${i},10,2,50\n`).join("");

  /** the open files, each once: a file with several items has one entry for each of them */
  const files = () => [...new Set(E.files.filter((/** @type {any} */ f) => f && !f.gone).map((/** @type {any} */ f) => String(f.file).split("#")[0]))];
  /** @param {string} b @returns {Promise<string>} the text of the answer; an error of the engine is thrown in words */
  async function ask(b, csv = false) {
    const body = csv ? JSON.stringify({ ...JSON.parse(b), format: "csv" }) : b;
    const r = await fetch("api/peptide_panel", { method: "POST", body }), text = await r.text();
    if (text.startsWith("{")) { const j = JSON.parse(text); if (j.error || j.error_key) throw I18N.err(j); }
    if (csv && (r.status !== 200 || !text.startsWith("file,peptide,charge,ion,") || !text.includes("\n"))) {
      throw new Error(I18N.t("ppan.csv.invalid"));
    }
    if (!r.ok) throw new Error(text);
    return text;
  }
  return { EXAMPLE, files, ask };
})();
const PEPTIDE_PANEL = (() => {
  const { files, ask } = PANEL_ASK;
  /** what was chosen, kept while the page is open @type {{ list: { name: string, text: string } | null, levels: { name: string, text: string } | null, set: Record<string, string> }} */
  const asked = { list: null, levels: null, set: { min_sn: "5", ppm: "10" } };
  /** the runs left out */
  const off = /** @type {Set<string>} */ (new Set());
  /** @type {PanDoc | null} */ let doc = null;
  /** @type {PanCell | null} */ let open = null;
  let what = /** @type {"amount" | "ratio" | "area"} */ ("amount"), sent = "", turn = 0;
  const body = () => JSON.stringify({ panel: asked.list?.text || "", ...(asked.levels ? { standards: asked.levels.text } : {}), set: asked.set, files: files().filter(f => !off.has(f)) });

  /** @param {HTMLElement} root */
  function draw(root) {
    const q = (/** @type {string} */ s) => /** @type {any} */ (root.querySelector(s)), n = files().filter(f => !off.has(f)).length, d = doc, out = q("#ppan-out");
    q("#ppan-n").textContent = I18N.t("ppan.runs", { n, all: files().length });
    const why = !files().length ? I18N.t("ppan.why.files") : !asked.list ? I18N.t("ppan.why.list") : !n ? I18N.t("ppan.why.run") : "";
    q("#ppan-go").disabled = !!why; q("#ppan-go").title = why;
    q("#ppan-csv").disabled = !d;
    if (!d) { out.innerHTML = ""; return; }
    const all = PANEL_VIEW.values(d); if (!all.includes(what)) what = all[0] || "amount";
    // the place where the table was scrolled stays when a cell opens
    const old = q("#ppan-scroll"), left = old?.scrollLeft || 0, top = old?.scrollTop || 0;
    out.innerHTML = PANEL_VIEW.result(d, what, open);
    q("#ppan-scroll").scrollTo(left, top);
    const sel = q("#ppan-what"); if (sel) sel.onchange = () => { what = sel.value; draw(root); q("#ppan-what").focus(); };
    q("#ppan-table").onclick = (/** @type {MouseEvent} */ ev) => {
      const b = /** @type {HTMLElement | null} */ (/** @type {HTMLElement} */ (ev.target).closest("[data-cell]")); if (!b) return;
      const at = String(b.dataset.cell), [run, peptide, version] = at.split(",").map(Number);
      open = { run, peptide, version }; draw(root); q(`[data-cell="${at}"]`).focus();
    };
  }
  /** @param {HTMLElement} root @param {string} text @param {boolean} [bad] */
  function tell(root, text, bad = false) {
    const m = /** @type {HTMLElement} */ (root.querySelector("#ppan-msg")); if (!m) return;
    m.textContent = text; m.style.color = bad ? "var(--bad)" : "";
  }
  /** a result belongs to the choices it was asked with: a new choice clears it @param {HTMLElement} root */
  function stale(root) { turn++; doc = null; open = null; tell(root, ""); draw(root); }

  /** @param {HTMLElement} root */
  async function run(root) {
    const mine = ++turn, b = body(), n = JSON.parse(b).files.length, go = /** @type {HTMLButtonElement} */ (root.querySelector("#ppan-go"));
    doc = null; open = null; draw(root); go.disabled = true; tell(root, I18N.t("ppan.busy", { n }));
    let got = null, wrong = "";
    try { got = JSON.parse(await ask(b)); } catch (e) { wrong = /** @type {Error} */ (e).message; }
    if (mine !== turn) return;                                 // a newer choice
    doc = got; sent = b;
    if (!root.contains(go)) return;                            // the window shows something else: the result waits
    tell(root, wrong, true); draw(root);
  }

  /** @param {HTMLElement} root @param {"list" | "levels"} which */
  function picker(root, which) {
    const b = /** @type {HTMLButtonElement} */ (root.querySelector(`#ppan-${which}`)), f = /** @type {HTMLInputElement} */ (root.querySelector(`#ppan-${which}-file`));
    b.onclick = () => f.click();
    f.onchange = async () => {
      const file = f.files?.[0]; if (!file) return;
      let text; try { text = await FILESICURI.readText(file); } catch (e) { tell(root, /** @type {Error} */ (e).message, true); return; }
      asked[which] = { name: file.name, text }; f.value = ""; b.textContent = file.name; stale(root);
    };
  }
  /** @param {HTMLElement} root */
  function bind(root) {
    const q = (/** @type {string} */ s) => /** @type {any} */ (root.querySelector(s));
    picker(root, "list"); picker(root, "levels");
    root.querySelectorAll("[data-k]").forEach(e => { const i = /** @type {HTMLInputElement} */ (e); i.onchange = () => { asked.set[String(i.dataset.k)] = i.value.trim().replace(",", "."); stale(root); }; });
    root.querySelectorAll("[data-run]").forEach(e => { const i = /** @type {HTMLInputElement} */ (e); i.onchange = () => { const f = String(i.dataset.run); if (i.checked) off.delete(f); else off.add(f); stale(root); }; });
    q("#ppan-example").onclick = () => saveBlob(new Blob([PANEL_ASK.EXAMPLE], { type: "text/csv" }), "peptide-list.csv");
    q("#ppan-go").onclick = () => run(root);
    q("#ppan-csv").onclick = async () => {
      tell(root, "");
      try {
        const csv = await ask(sent, true);
        saveBlob(new Blob([csv], { type: "text/csv" }), "peptide-panel.csv");
      }
      catch (e) { tell(root, /** @type {Error} */ (e).message, true); }
    };
    // the files of the session changed while the window was closed
    if (doc && sent !== body()) { doc = null; open = null; }
    draw(root);
  }
  return { html: () => PANEL_VIEW.fields(asked, files(), off), bind };
})();
/** @type {any} */ (window).PEPTIDE_PANEL = PEPTIDE_PANEL;
