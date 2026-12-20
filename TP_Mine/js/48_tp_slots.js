// @ts-check
// TPMINE-PRIVATE  TPSLOTS: the «Slots» tab of an open row of a Tabui table. The slots and their states come from `feature-slots/1` (Rust, `table slots`); this file only lays them out
// in a fixed grid (structure, XIC, kinetics, MS2, isotopes, UV-Vis, SIM; three columns, one under 600 px), then the line of the link to the parent (the pillars of tp.pillars) and reuses the parts of TPRIGA for the charts. A slot without evidence says which
// step or command fills it; it never shows a made-up value. State is a word and a mark, never colour alone. Texts in English; colours only from CSS variables.
(() => {
  "use strict";
  const G = /** @type {any} */ (window);

  /** @typedef {{ name: string, sha256: string }} SlotFile
   * @typedef {{ slot: string, state: "filled" | "empty" | "na", reason: string | null, evidence: any, source: { output: string | null, step: string | null, files: SlotFile[] } | null, fill: { step: string | null, command: string | null } | null }} Slot
   * @typedef {{ schema: string, id: number, slots: Slot[], kin?: any }} Slots */

  const CSS = `
.tp .tpsl{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:10px;align-items:start}
@media(max-width:600px){.tp .tpsl{grid-template-columns:minmax(0,1fr)}}
.tp .tpsl-card{min-width:0;border:1px solid var(--line);border-radius:6px;padding:6px 8px;background:var(--panel)}
.tp .tpsl-card h4{display:flex;flex-wrap:wrap;gap:2px 8px;align-items:baseline;justify-content:space-between;margin:0 0 4px;font-size:12px;font-weight:600}
.tp .tpsl-st{font-size:11px;font-weight:400;color:var(--muted)}.tp .tpsl-card[data-state=filled] .tpsl-st{color:var(--ok)}
.tp .tpsl-p{margin:2px 0;font-size:12px;overflow-wrap:anywhere}.tp .tpsl-p.m{color:var(--muted)}.tp .tpsl-p code{font-size:11px}
.tp .tpsl-card details{margin:4px 0 0;font-size:11px;color:var(--muted)}.tp .tpsl-card summary{cursor:pointer;min-height:24px;display:flex;align-items:center}
.tp .tpsl-card ul{margin:2px 0;padding:0 0 0 16px}.tp .tpsl-bar{display:flex;gap:8px;align-items:center;margin:0 0 6px}
.tp .tpsl-card[data-slot=link]{grid-column:1/-1}.tp .tpsl-pil{display:flex;flex-wrap:wrap;gap:4px 8px;margin:2px 0;font-size:12px}.tp .tpsl-pil>span{border:1px solid var(--line);border-radius:6px;padding:1px 6px;overflow-wrap:anywhere}
.tp .tpsl-card .tpr-ch svg{max-height:150px}
.tp .tpsl-acc{margin:6px 0 0;padding:6px 0 0;border-top:1px solid var(--line)}.tp .tpsl-acc svg{max-width:100%;max-height:140px}.tp .tpsl-acc button{min-height:24px;border-radius:6px}.tp .tpsl-acc .tpsl-bar{flex-wrap:wrap;margin:4px 0 0}
@media(pointer:coarse){.tp .tpsl-acc button{min-height:40px}}
@media(pointer:coarse){.tp .tpsl-card summary{min-height:40px}}
.tp .tpsl-uv{display:flex;flex-wrap:wrap;gap:4px 6px;align-items:center;margin:4px 0;font-size:12px}.tp .tpsl-uv select,.tp .tpsl-uv input{min-height:24px;max-width:100%;font-size:12px}.tp .tpsl-uv input{width:7em}.tp [data-uv=panel]{min-height:24px;margin:4px 0 0}
.tp .tpsl-uvc svg{width:100%;max-height:150px}.tp .tpsl-uvc .ax{stroke:var(--muted);fill:none}.tp .tpsl-uvc .a{stroke:var(--fg);fill:none;stroke-width:1.2}.tp .tpsl-uvc .d{stroke:var(--muted);fill:none;stroke-dasharray:4 3}
.tp .tpsl-uvc .lm{stroke:var(--ok);stroke-dasharray:2 2}.tp .tpsl-uvc text{fill:var(--muted);font-size:9px}`;

  const TITLE = /** @type {Record<string, string>} */ ({ structure: "Structure", xic: "Peak / XIC", kinetics: "Kinetics", ms2: "MS2", isotopes: "Isotopes / adducts", uv: "UV-Vis", sim: "SIM / MRM", link: "Link to parent", semi: "Semi-quantitative estimate" });
  const STATE = /** @type {Record<string, string>} */ ({ filled: "✓ filled", empty: "○ empty", na: "– not applicable" });
  const WHY = /** @type {Record<string, string>} */ ({
    no_identity: "this table holds no identity", files_do_not_cover: "no file covers this feature", no_time_axis: "the files have no time axis (two or more times are needed)",
    not_a_transition_table: "this is not a transition table", not_linked: "tp.link did not interpret this row (the parent itself, or a row it left out)",
    no_standards: "no standards were given, so there is no estimate", no_area: "this feature has no peak area to estimate from", is_standard: "this feature is a standard itself", not_estimated: "the estimate table has no line for this feature",
  });
  const esc = (/** @type {any} */ s) => String(s ?? "").replace(/[&<>"]/g, c => /** @type {any} */ ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
  const num = (/** @type {any} */ v, /** @type {number} */ d) => (typeof v === "number" && Number.isFinite(v) ? v.toFixed(d) : "–");
  const p = (/** @type {string} */ html, /** @type {string} */ cls = "") => `<p class="tpsl-p ${cls}">${html}</p>`;

  /** the facts of a filled slot, as text (every number is the engine's, none is computed here) */
  function facts(/** @type {Slot} */ s) {
    const e = s.evidence || {};
    if (s.slot === "structure") return p(`Neutral mass ${num(e.neutral, 4)}${e.adduct ? ` · ${esc(e.adduct)}` : ""}${e.sources && e.sources.length ? ` · from ${esc(e.sources.join(", "))}` : ""}`);
    if (s.slot === "xic") return p(`${e.files} files: ${e.detected} detected, ${e.filled} filled, ${e.targeted} targeted, ${e.absent} absent, ${e.na} not acquired`) + p(`Peak edges ${num(e.rt_lo, 2)}–${num(e.rt_hi, 2)} min`, "m");
    if (s.slot === "kinetics") return p(`${e.points} points at ${esc((e.times_min || []).join(", "))} min`);
    if (s.slot === "ms2") return (e.file ? p(`File ${esc(e.file)}${typeof e.purity === "number" ? ` · precursor purity ${num(e.purity, 2)}` : ""}`) : "") + links(e.links);
    if (s.slot === "isotopes") return p(`M+1/M ${num(e.iso_m1, 3)}${e.adduct ? ` · ${esc(e.adduct)}` : ""}${e.family_size ? ` · ${e.family_size} ions in the family` : ""}`);
    if (s.slot === "sim") return p(`Q1 ${num(e.q1, 3)} → Q3 ${num(e.q3, 3)}`);
    if (s.slot === "link") return pillars(e);
    if (s.slot === "semi") return p(`About ${num(e.estimate, 3)} ${esc(e.unit)} (90 % interval ${num(e.low, 3)}–${num(e.high, 3)}, ×${num(e.factor, 2)}) · ${esc(e.model)} model, ${esc(e.domain)} the standards' retention range · not calibrated`);
    return "";
  }

  // the words of the pillars/1 that tp.pillars writes: a mark and a word for each sign, never colour alone
  const MARK = /** @type {Record<string, string>} */ ({ supports: "✓ supports", against: "✗ against", no_data: "– no data" });
  const SIDE = /** @type {Record<string, string>} */ ({ more_polar: "more polar", less_polar: "less polar", free: "free" });
  const PWHY = /** @type {Record<string, string>} */ ({ no_ms2: "no MS2", not_compared: "not compared", no_rule: "no rule", rule_free: "the rules give no side",
    within_margin: "shift within the margin", parent_not_decaying: "the parent does not decay", no_time_course: "no time course" });
  /** one pillar: its name, mark and word, then the numbers tp.pillars wrote (or why there are none) @param {string} name @param {string} kind @param {any} q */
  function pillar(name, kind, q) {
    const head = `${name} ${MARK[q.sign] || esc(q.sign)}`;
    if (q.sign === "no_data") return `<span data-pillar="${kind}">${head} (${esc(PWHY[q.reason] || q.reason)})</span>`;
    const n = kind === "ms2" ? `cosine ${num(q.cos_mod, 2)} · ${q.equal} equal, ${q.shifted} shifted, ${q.losses} common losses`
      : kind === "rt" ? `${num(q.shift_min, 2)} min · ${esc(SIDE[q.observed] || q.observed)}, rules expect ${esc(SIDE[q.expected] || q.expected || "none")}`
        : `${esc(q.class)} (parent ${esc(q.parent_class)}) · t max ${num(q.t_max_min, 1)} min · parent t½ ${num(q.parent_t_half_min, 1)} min`;
    return `<span data-pillar="${kind}">${head}: ${n}</span>`;
  }

  /** the line of screen D: «Link to parent: [MS2] [RT shift] [kinetics]», with the parent and how many pillars support (counted by tp.pillars, never here) */
  function pillars(/** @type {any} */ e) {
    const par = e.parent ? `parent #${e.parent.id} m/z ${num(e.parent.mz, 4)} at ${num(e.parent.rt_min, 2)} min` : "parent";
    return p(`Link to ${par}${e.delta ? ` · change ${esc(e.delta)}` : ""} · ${e.n_supports} of 3 pillars support`)
      + `<div class="tpsl-pil" role="list" aria-label="Pillars of the link to the parent">${[pillar("MS2", "ms2", e.ms2 || {}), pillar("RT shift", "rt", e.rt || {}), pillar("Kinetics", "kinetics", e.kinetics || {})].map(x => x.replace("<span", '<span role="listitem"')).join("")}</div>`;
  }

  /** the MS2 links of the row (features.ms2_link), one line each with its provenance; nothing when no ms2links/1 was given */
  function links(/** @type {any[] | undefined} */ ls) {
    if (!ls) return "";
    if (!ls.length) return p("No MS2 link for this row", "m");
    return ls.map(k => p(`${esc(k.file)} · CE ${num(k.ce, 1)} · apex ${num(k.apex_rt, 2)} min · ${k.n_scans} scan${k.n_scans === 1 ? "" : "s"} · precursor ${num(k.precursor, 4)} · ${esc(k.ion)} N ${esc(k.n_parity)} · ${k.by === "user" ? "linked by the user" : "automatic"}`)
      + (k.sha256 ? p(`Index <code>${esc(k.sha256)}</code>`, "m") : "")).join("");
  }

  /** where a filled slot comes from: output, step, and the input files with their SHA-256 */
  function source(/** @type {Slot} */ s) {
    const o = s.source;
    if (!o) return "";
    const fs = o.files.map(f => `<li>${esc(f.name)} <code>${esc(f.sha256)}</code></li>`).join("");
    return p(`Source: ${esc(o.output || "this table")}${o.step ? ` · step <code>${esc(o.step)}</code>` : ""}`, "m") + (fs ? `<details><summary>${o.files.length} input file${o.files.length === 1 ? "" : "s"}</summary><ul>${fs}</ul></details>` : "");
  }

  /** what an empty or n/a slot says: why, then the step and the command that fill it */
  function missing(/** @type {Slot} */ s) {
    const f = s.fill || { step: null, command: null }, why = s.state === "na" ? WHY[s.reason || ""] || s.reason || "not applicable" : (s.reason && WHY[s.reason]) || "nothing in this table yet";
    const how = [f.step ? `step <code>${esc(f.step)}</code>` : "", f.command ? `<code>${esc(f.command)}</code>` : ""].filter(Boolean).join(" or ");
    return p(`${esc(why[0].toUpperCase() + why.slice(1))}.`) + (s.state === "empty" && how ? p(`Fill it with ${how}.`, "m") : "");
  }

  /** a chart of TPRIGA in its own box (`kind`: xic, spec, spec2) */
  function chart(/** @type {HTMLElement} */ body, /** @type {any} */ parts, /** @type {string} */ kind, /** @type {any} */ m) {
    const box = document.createElement("div"); box.className = "tpr-ch"; body.appendChild(box);
    if (!parts) return;
    if (kind === "xic") parts.xic(box, m); else parts.spec(box, m, kind === "spec2");
  }


  /** the line chart of a spectrum (nm against mAU) and, dashed, the difference against the blank; the dotted vertical line is the lambda max (the engine's) */
  function uvChart(/** @type {any} */ d) {
    const W = 340, H = 150, M = { l: 40, r: 8, t: 8, b: 22 }, a = d.spectrum, b = d.diff && d.diff.spectrum, nm = a.nm;
    if (!nm.length) return "";
    const all = [...a.mau, ...(b ? b.mau : [])], lo = Math.min(0, ...all), hi = Math.max(...all, 1e-9), n0 = nm[0], n1 = nm[nm.length - 1] > n0 ? nm[nm.length - 1] : n0 + 1;
    const X = (/** @type {number} */ v) => M.l + (v - n0) / (n1 - n0) * (W - M.l - M.r), Y = (/** @type {number} */ v) => H - M.b - (v - lo) / (hi - lo) * (H - M.t - M.b);
    const line = (/** @type {number[]} */ ys, /** @type {string} */ c) => `<path class="${c}" d="${ys.map((y, i) => (i ? "L" : "M") + X(nm[i]).toFixed(1) + "," + Y(y).toFixed(1)).join("")}"/>`;
    const lm = d.lambda_max ? `<line class="lm" x1="${X(d.lambda_max.nm).toFixed(1)}" x2="${X(d.lambda_max.nm).toFixed(1)}" y1="${M.t}" y2="${H - M.b}"/>` : "";
    return `<svg viewBox="0 0 ${W} ${H}" role="img" aria-label="UV-Vis spectrum at the apex${b ? " and its difference against the blank" : ""}"><path class="ax" d="M${M.l},${M.t}V${H - M.b}H${W - M.r}"/>${lm}${line(a.mau, "a")}${b ? line(b.mau, "d") : ""}<text x="${M.l}" y="${H - 8}">${esc(n0.toFixed(0))}</text><text x="${W - M.r}" y="${H - 8}" text-anchor="end">${esc(n1.toFixed(0))} nm</text><text x="${M.l - 3}" y="${M.t + 8}" text-anchor="end">${esc(hi.toFixed(1))}</text><text x="${M.l - 3}" y="${H - M.b}" text-anchor="end">${esc(lo.toFixed(1))} mAU</text></svg>`;
  }

  /** what `feature-uv/1` says, as text: the delay and where it comes from, the lambda max and its basis, the UV peak, the rows inside it (listed, never decided) */
  function uvFacts(/** @type {any} */ d) {
    const dl = d.delay, lm = d.lambda_max, pk = d.peak, co = d.coeluting || [], SRC = /** @type {Record<string, string>} */ ({ auto: "estimated", user: "given", none: "no UV peak matched the TIC, 0 used" });
    const BASIS = /** @type {Record<string, string>} */ ({ difference: "difference against the blank", peak_edges: "apex less the peak edges", apex: "apex spectrum" });
    let h = p(`UV time ${num(d.rt_uv, 3)} min = MS time ${num(d.rt_ms, 3)} − delay ${num(dl.min, 3)} min (${esc(SRC[dl.source] || dl.source)}, <code>${esc(dl.source)}</code>)`, "m");
    h += lm ? p(`λ max ${num(lm.nm, 1)} nm · ${num(lm.mau, 2)} mAU · ${esc(BASIS[lm.basis] || lm.basis)}`) : p("λ max: none");
    h += pk ? p(`UV peak ${num(pk.left, 2)}–${num(pk.right, 2)} min · height ${num(pk.height, 2)} mAU · S/N ${num(pk.snr, 1)}`, "m") : p("No UV peak at this time.", "m");
    h += co.length ? p(`Other rows inside the UV peak (possible co-elution): ${co.map((/** @type {any} */ r) => `#${r.id} m/z ${num(r.mz, 4)} at ${num(r.rt_ms, 2)} min`).map(esc).join("; ")}`) : pk ? p("No other row inside the UV peak.", "m") : "";
    return h;
  }

  /** the stem of a file name, as the Data view and the table name the same run (S01.mzML, S01.wiff) */
  const stem = (/** @type {string} */ n) => (String(n || "").split(/[\\/]/).pop() || "").replace(/\.(mzml|mzxml|mzidx|raw|wiff|d)$/i, "").toLowerCase();
  /** the slot's spectrum in the UV panel of the Data view (`uv-spettro.js` `openSlot`): the file open there with the same name, at `rt_uv`; '' when opened, else why not
   * @param {string} file @param {string} blank @param {any} j the `feature-uv/1` answer @param {number} id @returns {Promise<string>} */
  async function toPanel(file, blank, j, id) {
    const fs = typeof E !== "undefined" ? /** @type {any[]} */ (E.files) : [], at = (/** @type {string} */ n) => n ? fs.findIndex(f => f && !f.gone && stem(f.name || f.file) === stem(n)) : -1;
    const k = at(file);
    if (k < 0) return `Open ${file} in the Data view first: the UV panel reads its DAD there.`;
    try {
      if (typeof G.uvMod !== "function") return "The Data view is not ready.";
      const U = await G.uvMod();
      const p = await U.openSlot(k, j.rt_uv, { id, ms: j.rt_ms, d: j.delay.min, src: j.delay.source, blank: at(blank) < 0 ? null : at(blank), diff: j.diff && j.diff.spectrum || null });
      return p ? "" : "This file has no DAD matrix for the UV panel.";
    } catch (e) { return String(e && /** @type {any} */ (e).message || e); }
  }

  /** the UV-Vis card: the file with the DAD, the blank or T0 run and the delay are the chemist's choices; «Show» asks the engine (`api/pdauv`, `feature-uv/1`) and draws what it answers
   * @param {HTMLElement} body @param {{ query: () => Promise<string>, files: string[] }} uv @param {number} id the row @param {{ uv: string }} held the last answer, which the «Card» button puts in the page */
  function uvCard(body, uv, id, held) {
    const opt = (/** @type {string} */ v, /** @type {string} */ t) => `<option value="${esc(v)}">${esc(t)}</option>`;
    const f = document.createElement("div"); f.className = "tpsl-uv";
    f.innerHTML = `<label>DAD file <select data-uv="file">${uv.files.map(n => opt(n, n)).join("")}</select></label><label>Blank or T0 <select data-uv="blank">${opt("", "none")}${uv.files.map(n => opt(n, n)).join("")}</select></label>`
      + `<label>Delay (min) <input data-uv="delay" inputmode="decimal" placeholder="auto" aria-label="DAD to MS delay in minutes, empty for the estimate"></label><button type="button" data-uv="go">Show</button>`;
    const out = document.createElement("div"); out.setAttribute("aria-live", "polite"); body.append(f, out);
    const val = (/** @type {string} */ k) => /** @type {HTMLInputElement} */ (f.querySelector(`[data-uv="${k}"]`)).value;
    /** @type {HTMLButtonElement} */ (f.querySelector('[data-uv="go"]')).onclick = async () => {
      out.textContent = "Reading the DAD…"; held.uv = "";
      try {
        const delay = val("delay").trim() === "" ? null : Number(val("delay"));
        if (delay !== null && !Number.isFinite(delay)) { out.textContent = "The delay is a number of minutes, or empty for the estimate."; return; }
        const r = await fetch("api/pdauv", { method: "POST", body: JSON.stringify({ file: val("file"), blank: val("blank"), query: await uv.query(), delay }) }), text = await r.text(), j = JSON.parse(text);
        if (j.error) { out.textContent = `${j.error}`; return; }
        held.uv = text.trim();
        out.innerHTML = `<div class="tpsl-uvc">${uvChart(j)}</div>${uvFacts(j)}`;
        const b = document.createElement("button"); b.type = "button"; b.dataset.uv = "panel"; b.textContent = "Open in the UV panel";
        b.title = "Open this spectrum in a UV panel of the Data view";
        const say = document.createElement("p"); say.className = "tpsl-p m"; say.setAttribute("aria-live", "polite");
        b.onclick = () => toPanel(val("file"), val("blank"), j, id).then(t => { say.textContent = t; });
        out.append(b, say);
      } catch (e) { out.textContent = String(e && /** @type {any} */ (e).message || e); }
    };
  }

  /** the user's side of the card (`feature-decisions/1`): the level and the note of TPDEC (by the user), the drawing of `interp/1` on the parent and the structure the
   * chemist accepted (`accepted`, only when there is one: without it the text is the one of before); '' when there is none.
   * Only gathered here: the engine checks it and draws the structures (`card_decisions` of molkit, natively in the app)
   * @param {number} id @param {any} m the model of the row (TPRIGA) */
  function decisionsOf(id, m) {
    const at = G.TPDEC && m && m.decide ? m.decide : null, d = at ? G.TPDEC.get(at.series, at.key) : null, a = at ? G.TPDEC.structure(at.series, at.key) : null, it = m && m.interp;
    const structure = it && it.drawing && it.parent && it.parent.smiles ? { smiles: it.parent.smiles, drawing: it.drawing, by: "structure.render" } : null;
    if (!d && !structure && !a) return "";
    return JSON.stringify({ schema: "feature-decisions/1", id, level: d ? d.level : "", note: d ? d.note : "", by: "user", structure, ...(a ? { accepted: { smiles: a.smiles, name: a.name, by: a.by, from: a.from } } : {}) });
  }

  /** the «Card» button: one HTML page of the row (slots, SVG charts, provenance, citation), written by the engine and downloaded as feature_<id>.html; after
   * Show in the UV-Vis slot the page holds that answer too, and the level, note and structures of `decisionsOf`
   * @param {HTMLElement} panel @param {number} id @param {(uv: string, dec: string) => Promise<string>} card @param {{ uv: string }} held @param {any} m */
  function cardButton(panel, id, card, held, m) {
    const bar = document.createElement("div"); bar.className = "tpsl-bar";
    const b = document.createElement("button"); b.type = "button"; b.dataset.slots = "card"; b.textContent = "Card";
    b.title = "Download one HTML page of this feature: its slots with charts and the source files with SHA-256 (print it to PDF from the browser)";
    const say = document.createElement("span"); say.className = "tpsl-p m"; say.setAttribute("aria-live", "polite");
    b.onclick = async () => {
      say.textContent = "Writing the card…";
      try { await G.dl(`feature_${id}.html`, await card(held.uv, decisionsOf(id, m)), "text/html;charset=utf-8"); say.textContent = ""; } catch (e) { say.textContent = String(e && /** @type {any} */ (e).message || e); }
    };
    bar.append(b, say); panel.appendChild(bar);
  }

  /** the structure the chemist accepted for the row (`TPDEC.structure`, kept in the browser), shown without the assistant: picture (`TPMOL.svg`), name, SMILES, who accepted it and its origin,
   * and «Remove». «Keep the Draw drawing» writes the drawing of Draw as the row's structure (`from: "user"`); one already there is replaced only by a second click. Both are the user's
   * actions in the operation log; the level and the note are never touched. With an accepted structure the slot reads «filled», as on the card (`card/section.rs`). Follows `tpdec`
   * @param {HTMLElement} card the slot @param {HTMLElement} body @param {Slot} s @param {number} id @param {{ series: any, key: string }} at the row in TPDEC */
  function accepted(card, body, s, id, at) {
    const D = G.TPDEC, box = document.createElement("div"); box.className = "tpsl-acc"; box.dataset.slots = "accepted";
    const view = document.createElement("div"), bar = document.createElement("div"); bar.className = "tpsl-bar";
    const keep = document.createElement("button"); keep.type = "button"; keep.dataset.slots = "keep-draw";
    keep.title = "Keep the structure drawn in Draw as your structure for this row; the level stays yours";
    const rm = document.createElement("button"); rm.type = "button"; rm.dataset.slots = "remove"; rm.textContent = "Remove"; rm.title = "Remove the accepted structure of this row; the level and the note stay";
    const say = document.createElement("p"); say.className = "tpsl-p m"; say.setAttribute("role", "status");
    const hint = /** @type {HTMLElement | null} */ (body.querySelector("[data-slots=hint]")), word = /** @type {HTMLElement} */ (card.querySelector(".tpsl-st"));
    const log = (/** @type {string} */ op, /** @type {any} */ d) => { if (G.WORKFLOW && G.WORKFLOW.logOp) G.WORKFLOW.logOp(op, { id, ...d }, "user"); };
    let replace = false;
    const show = () => {
      const a = D.structure(at.series, at.key), state = a ? "filled" : s.state;
      replace = false; keep.textContent = "Keep the Draw drawing"; say.textContent = "";
      card.dataset.state = state; word.textContent = STATE[state] || state; rm.hidden = !a; if (hint) hint.hidden = !!a;
      view.innerHTML = a ? `<div data-slots="accepted-pic"></div>${p(`Accepted structure: <b>${esc(a.name || "unnamed")}</b> · <code>${esc(a.smiles)}</code>`)}${p(`Accepted by the user · origin <code>${esc(a.from || "user")}</code>`, "m")}` : "";
      if (!a) return;
      const pic = /** @type {HTMLElement} */ (view.firstElementChild), none = () => { pic.outerHTML = p("No picture: this SMILES could not be drawn.", "m"); };
      if (G.TPMOL) G.TPMOL.svg(a.smiles, { mode: "plain", delta: "", label: `Accepted structure ${a.name || a.smiles}` }).then((/** @type {string | null} */ svg) => { if (svg) pic.innerHTML = svg; else none(); }).catch(none); else none();
    };
    rm.onclick = () => {
      const a = D.structure(at.series, at.key); if (!a) return;
      D.setStructure(at.series, at.key, null); log("structure_remove", { smiles: a.smiles, name: a.name, from: a.from });
      say.textContent = "The accepted structure was removed. The level and the note are unchanged."; keep.focus();
    };
    keep.onclick = async () => {
      const T = G.TPDraw; /** @type {any} */ let d = null;
      if (!T || !T.ready || !T.ready()) { say.textContent = "Draw is not open yet: open Draw, draw the structure, then press this again."; return; }
      try { d = await T.partial(); } catch (e) { say.textContent = `Draw could not give its drawing: ${String(e && /** @type {any} */ (e).message || e)}`; return; }
      const smi = d && d.smiles || "";
      if (!smi) { say.textContent = "Draw is empty: nothing was kept."; return; }
      if (d.level) { say.textContent = "The drawing has an open part (a change in brackets or a bond from a ring centre), which one SMILES cannot hold: nothing was kept. Draw the whole structure to keep it."; return; }
      if (smi.length > D.SMILES_MAX) { say.textContent = `The SMILES of the drawing is ${smi.length} characters long (at most ${D.SMILES_MAX} are kept): nothing was kept.`; return; }
      if (!D.setStructure(at.series, at.key, { smiles: smi, name: "", from: "user" }, replace)) {
        replace = true; keep.textContent = "Replace with the drawing"; say.textContent = "A structure is already accepted for this row: press «Replace with the drawing» to put the drawing in its place."; return;
      }
      log("structure_accept", { smiles: smi, name: "", from: "user" });
      say.textContent = "The drawing is now your structure for this row. The level and the note are unchanged.";
    };
    const sync = (/** @type {Event} */ e) => { if (!box.isConnected) { window.removeEventListener(D.EVENT, sync); return; } const d = /** @type {CustomEvent} */ (e).detail; if (d && d.fp === D.key(at.series) && d.rowKey === at.key) show(); };
    window.addEventListener(D.EVENT, sync);
    bar.append(rm, keep); box.append(view, bar, say); body.appendChild(box); show();
  }

  /** whether the assistant is switched on (the panel checks the profile and the consent again before it shows anything) */
  const llmOn = () => { try { return JSON.parse(localStorage.getItem("mzlab.llm") || "{}").on === true; } catch (_) { return false; } };

  /** draws the slots of `doc` (`feature-slots/1`) into `panel`, with the model `m` of the row (TPRIGA) for the charts and the drawing
   * @param {HTMLElement} panel @param {Slots} doc @param {any} m @param {{ query: () => Promise<string>, files: string[] } | null} [uv] the table's side of the UV-Vis slot (`uvQuery` of the session) and its files
   * @param {((uv: string, dec: string) => Promise<string>) | null} [card] the `feature-card/1` page of the row (`card` of the session) with the `feature-uv/1` of Show ('' before it) and the `feature-decisions/1` ('' none), downloaded by the «Card» button
   * @param {{ docs: () => Promise<string>, structure: (kind: string, req: string) => Promise<string> } | null} [ai] the card's docs and the structure task of the session, for «Propose structures» (TP_Mine/lazy/struct-ai.js, only with the assistant on) */
  function fill(panel, doc, m, uv = /** @type {any} */ (null), card = /** @type {any} */ (null), ai = /** @type {any} */ (null)) {
    panel.innerHTML = "";
    const held = { uv: "" };
    if (card) cardButton(panel, doc.id, card, held, m);
    const grid = document.createElement("div"); grid.className = "tpsl"; grid.setAttribute("role", "list"); panel.appendChild(grid);
    const parts = G.TPRIGA && G.TPRIGA.parts;
    for (const s of doc.slots) {
      const card = document.createElement("section"); card.className = "tpsl-card"; card.dataset.slot = s.slot; card.dataset.state = s.state; card.setAttribute("role", "listitem");
      card.innerHTML = `<h4><span>${esc(TITLE[s.slot] || s.slot)}</span><span class="tpsl-st">${esc(STATE[s.state] || s.state)}</span></h4>`;
      const body = document.createElement("div"); card.appendChild(body);
      if (s.state === "filled") {
        body.insertAdjacentHTML("beforeend", facts(s));
        if (s.slot === "xic") chart(body, parts, "xic", m);
        else if (s.slot === "kinetics" && G.TPKIN && doc.kin) { const b = document.createElement("div"); body.appendChild(b); G.TPKIN.draw(b, doc.kin); }
        else if (s.slot === "isotopes") chart(body, parts, "spec", m);
        else if (s.slot === "ms2") chart(body, parts, "spec2", m);
        else if (s.slot === "structure" && G.TPSTRUCT && m.interp) { const b = document.createElement("div"); body.appendChild(b); G.TPSTRUCT.fill(b, m.interp, m.missing && m.missing.structure); }
        body.insertAdjacentHTML("beforeend", source(s));
      } else body.insertAdjacentHTML("beforeend", `<div data-slots="hint">${missing(s)}</div>`);
      if (s.slot === "uv" && uv) uvCard(body, uv, doc.id, held);
      if (s.slot === "structure" && G.TPDEC && m && m.decide && m.decide.key) accepted(card, body, s, doc.id, m.decide);
      if (s.slot === "structure" && ai && llmOn() && G.TPLAZY) {
        const it = m && m.interp, c = { id: doc.id, parent: it && it.parent && it.parent.smiles || null, docs: ai.docs, structure: ai.structure, series: m && m.decide ? m.decide.series : null, rk: m && m.decide ? m.decide.key : "" };
        G.TPLAZY.load("struct-ai.js").then(() => G.TPSTRUCTAI.mount(body, c)).catch(() => undefined);
      }
      grid.appendChild(card);
    }
  }

  if (!document.getElementById("tpsl-css")) { const s = document.createElement("style"); s.id = "tpsl-css"; s.textContent = CSS; document.head.appendChild(s); }
  G.TPSLOTS = { fill };
})();
