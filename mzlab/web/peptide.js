// @ts-check
// @ts-strict
"use strict";
// «Peptide» in the reference window (tables.js, QQQRef.open("pep")): a peptide in ProForma gives its masses, isotopes and expected fragments. Everything is computed by the
// engine (`peptide/1`, route api/peptide = `mzlab-cli ion peptide`, docs/agenti/peptide.md); this file only asks and draws. Loaded when the window first opens.
/** @typedef {{ series: string, number: number, z: number, loss: string | null, mz: number, forms: number[] | null }} PepIon */
/** @typedef {{ from: number, to: number, mod: string }} PepSite */
/** @typedef {{ formula: string | null, mass: number, ions: { z: number, mz: number }[], isotopes: { mz: number, rel: number }[] | null }} PepMolecule */
/** @typedef {{ text: string, sequence: string, charge: number, molecules: PepMolecule[], forms: { text: string, sites: PepSite[] }[], fragments: { max_charge: number, ions: PepIon[] } }} PepDoc */
/** @typedef {{ label: string, first: boolean, at: Map<number, PepIon> }} PepColumn */
/** @typedef {{ seq: string, z: string, frag: string, fz: string, loss: string }} PepAsked */
/** the markup: the fields, the masses, the ladder of one form */
const PEPTIDE_VIEW = (() => {
  const t = (/** @type {string} */ k, /** @type {Record<string, any>} */ p = {}) => I18N.t(k, p);
  const WAYS = { cid: "pep.way.cid", hcd: "pep.way.hcd", etd: "pep.way.etd", ethcd: "pep.way.ethcd", all: "pep.way.all" }, FIRST = "abc";
  const charge = (/** @type {number} */ z) => (z > 1 ? `<sup>${z}+</sup>` : "");
  const lost = (/** @type {string | null} */ l) => (l ? "−" + EH(l).replace(/(\d+)/g, "<sub>$1</sub>") : "");
  const name = (/** @type {PepIon} */ i) => i.series.replace(".", "•") + (i.loss ? "−" + i.loss : "") + (i.z > 1 ? ` ${i.z}+` : "");

  /** the ions of the form shown, one column for each series, charge and loss @param {PepDoc} d @param {number} form @returns {PepColumn[]} */
  function columns(d, form) {
    /** @type {Map<string, PepColumn>} */ const all = new Map();
    for (const i of d.fragments.ions) {
      if (i.forms && !i.forms.includes(form)) continue;
      const key = `${i.series}|${i.loss || ""}|${i.z}`;
      let c = all.get(key);
      if (!c) all.set(key, c = { label: name(i), first: FIRST.includes(i.series), at: new Map() });
      c.at.set(i.number, i);
    }
    return [...all.values()];
  }

  /** the residues stay in sight while the series scroll past them on either side */
  const STUCK = "position:sticky;left:0;right:0;background:var(--panel);white-space:nowrap";

  /** the residue with what it carries: the short name beside it, the whole one in the tooltip @param {string} aa @param {PepSite[]} sites */
  function residue(aa, sites) {
    const mods = sites.map(s => s.mod).join(", ");
    return `<th scope="row" class="pep-r" style="${STUCK}"${mods ? ` title="${EH(mods)}"` : ""}>${aa}${mods ? ` <small>${EH(mods)}</small>` : ""}</th>`;
  }

  /** @param {PepDoc} d @param {number} form */
  function ladder(d, form) {
    const cols = columns(d, form), left = cols.filter(c => c.first), right = cols.filter(c => !c.first), n = d.sequence.length, sites = d.forms[form].sites;
    const head = (/** @type {PepColumn[]} */ v) => v.map(c => `<th scope="col" class="num">${EH(c.label)}</th>`).join("");
    const cells = (/** @type {PepColumn[]} */ v, /** @type {number} */ k) => v.map(c => {
      const i = c.at.get(k);
      return !i ? "<td></td>" : `<td class="num"${i.forms ? ` title="${EH(t("pep.tells"))}"` : ""}>${i.forms ? `<b>${i.mz.toFixed(4)}</b>` : i.mz.toFixed(4)}</td>`;
    }).join("");
    const rows = [...d.sequence].map((aa, i) => {
      const k = i + 1;
      // what the two ends carry is written beside the first and the last residue
      const on = sites.filter(s => (s.from <= k && k <= s.to) || (k === 1 && s.to === 0) || (k === n && s.from > n));
      return `<tr><td class="num">${k}</td>${cells(left, k)}${residue(aa, on)}${cells(right, n - i)}<td class="num">${n - i}</td></tr>`;
    }).join("");
    return `<table class="sm" id="pep-ions"><caption class="sr-only">${EH(t("pep.ions"))}</caption><thead><tr><th scope="col" class="num">#</th>${head(left)}<th scope="col" style="${STUCK}">${EH(t("pep.residue"))}</th>${head(right)}<th scope="col" class="num">#</th></tr></thead><tbody>${rows}</tbody></table>`;
  }

  /** @param {PepMolecule} m @param {number} z */
  function molecule(m, z) {
    const f = m.formula === null ? EH(t("pep.noFormula")) : EH(m.formula).replace(/\[(\d+)([A-Z][a-z]?)\]/g, "<sup>$1</sup>$2").replace(/([A-Za-z])(\d+)/g, "$1<sub>$2</sub>");
    const ions = m.ions.map(i => `<tr><th scope="row">[M+${i.z > 1 ? i.z : ""}H]${charge(i.z) || "<sup>+</sup>"}</th><td class="num">${i.mz.toFixed(4)}</td></tr>`).join("");
    const iso = m.isotopes && m.isotopes.map(p => `<tr><td class="num">${p.mz.toFixed(4)}</td><td class="num">${p.rel.toFixed(1)}</td></tr>`).join("");
    return `<div><p>${f}<br>${EH(t("pep.mass"))} <b>${m.mass.toFixed(4)}</b></p><table class="sm"><thead><tr><th scope="col">${EH(t("pep.ion"))}</th><th scope="col" class="num">m/z</th></tr></thead><tbody>${ions}</tbody></table>
      ${iso ? `<h4>${EH(t("pep.isotopes", { z }))}</h4><table class="sm"><thead><tr><th scope="col" class="num">m/z</th><th scope="col" class="num">%</th></tr></thead><tbody>${iso}</tbody></table>` : ""}</div>`;
  }

  /** @param {PepDoc} d @param {number} form */
  function result(d, form) {
    const many = d.forms.length > 1, n = d.forms.length;
    const pick = !many ? "" : `<p><label>${EH(t("pep.form", { n }))} <select id="pep-form" style="max-width:100%">${d.forms.map((f, k) => `<option value="${k}"${k === form ? " selected" : ""}>${EH(f.text)}</option>`).join("")}</select></label> <span class="muted">${EH(t("pep.bold"))}</span></p>`;
    return `<div style="display:flex;flex-wrap:wrap;gap:12px 24px;align-items:flex-start"><div style="flex:0 1 auto">${d.molecules.map(m => molecule(m, d.charge)).join("")}</div>
      <div style="flex:1 1 360px;min-width:0">${pick}<div id="pep-scroll" role="region" tabindex="0" aria-label="${EH(t("pep.ions"))}" style="overflow:auto;max-height:56vh">${ladder(d, form)}</div></div></div>`;
  }

  /** @param {PepAsked} asked */
  function fields(asked) {
    const way = Object.entries(WAYS).map(([w, k]) => `<option value="${w}"${w === asked.frag ? " selected" : ""}>${EH(t(k))}</option>`).join("");
    return `<div><input id="pep-seq" data-k="seq" aria-label="${EH(t("pep.seq"))}" style="width:100%" autocomplete="off" autocapitalize="off" spellcheck="false" aria-describedby="pep-msg" title="${EH(t("pep.seq.tip"))}"></div>
      <div class="row" style="justify-content:flex-start;align-items:center;margin-top:8px"><label>${EH(t("pep.z"))} <input data-k="z" inputmode="numeric" autocomplete="off" style="width:56px"></label>
      <label>${EH(t("pep.way"))} <select data-k="frag">${way}</select></label>
      <label title="${EH(t("pep.fz.tip"))}">${EH(t("pep.fz"))} <input data-k="fz" inputmode="numeric" autocomplete="off" placeholder="${EH(t("pep.auto"))}" style="width:56px"></label>
      <label title="${EH(t("pep.loss.tip"))}"><input type="checkbox" data-k="loss"> ${EH(t("pep.loss"))}</label>
      <button type="button" id="pep-copy" title="${EH(t("pep.copy.tip"))}">${EH(t("pep.copy"))}</button><button type="button" id="pep-csv" title="${EH(t("pep.csv.tip"))}">CSV</button></div>
      <p id="pep-msg" role="status" style="color:var(--bad);margin:4px 0"></p><div id="pep-out"></div>`;
  }
  return { fields, result };
})();
const PEPTIDE = (() => {
  /** what was typed, kept while the page is open */
  const asked = { seq: "PEPT[Phospho]IDEK", z: "2", frag: "hcd", fz: "", loss: "0" };
  /** @type {PepDoc | null} */ let doc = null;
  let form = 0, turn = 0;

  const body = (/** @type {Record<string, string>} */ more = {}) => {
    // isotope peaks under 1 % are fine structure that few instruments separate: they are left to the command
    const b = /** @type {Record<string, string>} */ ({ ...asked, iso: "1", ...more });
    // an empty field is the choice of the engine
    for (const k of Object.keys(b)) if (b[k] === "" && k !== "seq") delete b[k];
    return JSON.stringify(b);
  };
  const ask = (/** @type {string} */ b) => fetch("api/peptide", { method: "POST", body: b });

  /** @param {HTMLElement} root */
  function draw(root) {
    const out = /** @type {HTMLElement} */ (root.querySelector("#pep-out")), d = doc;
    for (const b of root.querySelectorAll("#pep-copy,#pep-csv")) /** @type {HTMLButtonElement} */ (b).disabled = !d;
    if (!d) { out.innerHTML = ""; return; }
    out.innerHTML = PEPTIDE_VIEW.result(d, form);
    const sel = /** @type {HTMLSelectElement | null} */ (out.querySelector("#pep-form"));
    if (sel) sel.onchange = () => { form = +sel.value; draw(root); /** @type {HTMLElement} */ (root.querySelector("#pep-form")).focus(); };
  }

  /** @param {HTMLElement} root */
  async function run(root) {
    const mine = ++turn, msg = /** @type {HTMLElement} */ (root.querySelector("#pep-msg")), box = /** @type {HTMLElement} */ (root.querySelector("#pep-seq"));
    let say = "", got = null;
    if (asked.seq.trim()) {
      try { const r = await ask(body()), j = await r.json(); if (j.error || j.error_key) throw I18N.err(j); got = j; }
      catch (e) { say = /** @type {Error} */ (e).message; }
    }
    if (mine !== turn || !root.contains(msg)) return;          // a newer text, or the window shows something else
    doc = got; form = 0; msg.textContent = say;
    if (say) box.setAttribute("aria-invalid", "true"); else box.removeAttribute("aria-invalid");
    draw(root);
  }

  /** @param {HTMLElement} root */
  function bind(root) {
    /** @type {ReturnType<typeof setTimeout> | undefined} */ let wait;
    root.querySelectorAll("[data-k]").forEach(e => {
      const i = /** @type {HTMLInputElement} */ (e), k = /** @type {keyof typeof asked} */ (i.dataset.k), box = i.type === "checkbox";
      if (box) i.checked = asked[k] === "1"; else i.value = asked[k];
      i.oninput = () => { asked[k] = box ? (i.checked ? "1" : "0") : i.value.trim(); clearTimeout(wait); wait = setTimeout(() => run(root), 200); };
    });
    /** @type {HTMLElement} */ (root.querySelector("#pep-copy")).onclick = async () => {
      const rows = [...root.querySelectorAll("#pep-ions tr")].map(r => [...r.children].map(c => c.textContent).join("\t")).join("\n");
      let ok = true; try { await navigator.clipboard.writeText(rows); } catch { ok = false; }
      if (window.toast) window.toast(I18N.t(ok ? "draw.copy.done" : "draw.copy.fail"));
    };
    /** @type {HTMLElement} */ (root.querySelector("#pep-csv")).onclick = async () => {
      const sequence = doc?.sequence;
      try {
        const r = await ask(body({ format: "csv" })), text = await r.text();
        if (text.trimStart().startsWith("{")) {
          const error = JSON.parse(text);
          if (error.error || error.error_key) return window.toast?.(I18N.err(error).message);
        }
        if (r.status !== 200 || !/^series,number,charge,loss,mz,forms\r?\n/.test(text)) throw new Error();
        saveBlob(new Blob([text], { type: "text/csv" }), `peptide-${(sequence || "").slice(0, 40)}.csv`);
      } catch { window.toast?.(I18N.t("pep.csv.failed")); }
    };
    run(root);
  }
  return { html: () => PEPTIDE_VIEW.fields(asked), bind };
})();
/** @type {any} */ (window).PEPTIDE = PEPTIDE;
