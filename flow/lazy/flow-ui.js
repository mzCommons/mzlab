// @ts-check
// Flow (administrator mode): small helpers of the page: element builder, icons, the marks of the port types (colour + shape + letter), the texts of the err.flow.*
// keys and the stylesheet. English only (Flow has no catalogue in lang/). Colours are CSS variables (Okabe-Ito); motion is off with prefers-reduced-motion.
(() => {
  "use strict";
  const F = /** @type {any} */ (globalThis).FLOW;

  /** builds an element: attrs may hold on* handlers, `class`, `text`, dataset keys as `data-x`; children are nodes or strings
   * @param {string} tag @param {Record<string, any> | null} attrs @param {...(Node | string | null | false | undefined)} kids @returns {any} */
  F.el = (tag, attrs, ...kids) => {
    const e = document.createElement(tag);
    for (const [k, v] of Object.entries(attrs || {})) {
      if (v == null || v === false) continue;
      if (k.startsWith("on")) e.addEventListener(k.slice(2), v);
      else if (k === "text") e.textContent = v;
      else if (k in e && !k.includes("-") && k !== "list") /** @type {any} */ (e)[k] = v;
      else e.setAttribute(k, v === true ? "" : String(v));
    }
    for (const c of kids) if (c) e.append(c);
    return e;
  };
  const PATHS = {
    plus: "M12 5v14M5 12h14", up: "M6 15l6-6 6 6", down: "M6 9l6 6 6-6", x: "M6 6l12 12M18 6L6 18", compare: "M8 4v16M16 4v16M3 8l5-4 5 4M11 16l5 4 5-4",
    export: "M12 4v11M7 10l5 5 5-5M5 20h14", more: "M5 12h.01M12 12h.01M19 12h.01", import: "M12 15V4M7 9l5-5 5 5M5 20h14", run: "M7 4l12 8-12 8z", undo: "M9 7L4 12l5 5M4 12h10a6 6 0 0 1 0 8", redo: "M15 7l5 5-5 5M20 12H10a6 6 0 0 0 0 8", warn: "M12 4l9 16H3zM12 10v4M12 17v.01",
    ok: "M5 12l5 5 9-10", file: "M7 3h7l4 4v14H7zM14 3v5h5", flow: "M4 6h6v4H4zM14 14h6v4h-6zM10 8h2a2 2 0 0 1 2 2v4", copy: "M9 9h10v11H9zM5 15V4h10", search: "M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM16 16l5 5",
    minus: "M5 12h14", chat: "M4 5h16v11H9l-5 4z", stop: "M7 7h10v10H7z", fit: "M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5", one: "M4 8l3-2v12M17 8l3-2v12M12 10v.01M12 15v.01", reset: "M4 12a8 8 0 1 0 2.6-5.9M4 4v5h5", info: "M12 8v.01M12 11v6M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18z",
  };
  /** an inline icon (decorative: the button around it has the name) @param {keyof typeof PATHS} name @param {number} [px] */
  F.icon = (name, px = 16) => {
    const s = document.createElementNS("http://www.w3.org/2000/svg", "svg");
    for (const [k, v] of Object.entries({ viewBox: "0 0 24 24", width: px, height: px, fill: "none", stroke: "currentColor", "stroke-width": 2, "stroke-linecap": "round", "stroke-linejoin": "round", "aria-hidden": "true" })) s.setAttribute(k, String(v));
    const p = document.createElementNS("http://www.w3.org/2000/svg", "path");
    p.setAttribute("d", PATHS[name]); s.append(p);
    return s;
  };
  /** WCAG 2.5.3 Label in Name (docs/agenti/accessibility.md): the aria-label of a control that shows `text` is kept only when it starts with
   * that text (words, text in parentheses ignored, as axe does); else null, so the text is the name and the longer `name` stays in the title
   * @param {string} name @param {any} [text] @returns {string | null} */
  F.ariaName = (name, text) => {
    const words = (/** @type {any} */ s) => { let t = String(s == null ? "" : s).normalize("NFKD").toLowerCase(), u; while ((u = t.replace(/\([^()]*\)/g, "")) !== t) t = u; return t.match(/[\p{L}\p{N}]+/gu) || []; };
    const n = words(name);
    return words(text).every((w, i) => n[i] === w) ? name : null;
  };
  /** an icon button with an accessible name and a tooltip; the click handler is `fn` @param {keyof typeof PATHS} icon @param {string} name @param {(e: Event) => void} fn @param {string} [text] */
  F.btn = (icon, name, fn, text) => F.el("button", { type: "button", class: "fl-b", title: name, "aria-label": F.ariaName(name, text), onclick: fn }, F.icon(icon), text ? F.el("span", { text }) : null);

  /** the mark of a data type: colour, shape (by family) and the letter; the name is in the title and the accessible text @param {string} type */
  F.mark = type => {
    const t = F.TYPES[type] || { family: "end", letter: "?" };
    return F.el("span", { class: `fl-mk fl-f-${t.family} fl-t-${type}`, style: `--c:var(--t-${type})`, title: type, role: "img", "aria-label": `type ${type}` }, F.el("span", { "aria-hidden": "true", text: t.letter }));
  };

  /** the text of a problem; the keys are the err.flow.* of the Rust checker (docs/agenti/rust-flow.md) @param {any} p {instance, port, key, params} */
  /** whether the assistant may exist on this page: profile «research», switched on, a consent for the provider (llm-agente.js checks again) */
  // the profile rule of uipProfile() in settings.js (not loaded yet when the Flow is built): administrator mode or the desktop app
  F.research = () => {
    const w = /** @type {any} */ (window), key = (/** @type {string} */ k) => (typeof NOMI !== "undefined" ? NOMI.KEY(k) : "mzlab." + k);
    let admin = false; try { admin = localStorage.getItem(key("admin")) === "1"; } catch (_) { /* blocked */ }
    return admin || !!w.MZLAB_DESKTOP;
  };
  /** the profile «demo» of settings.js (uipProfile): a visitor outside «research» may try the assistant of the public demo from the Flow page only */
  F.demo = () => { const u = /** @type {any} */ (globalThis).uipProfile; return !F.research() && typeof u === "function" && u() === "demo"; };
  F.llmOn = () => {
    const read = (/** @type {string} */ k) => { try { return JSON.parse(localStorage.getItem(k) || "{}") || {}; } catch (_) { return {}; } };
    const s = read("mzlab.llm");
    return F.research() && s.on === true && !!s.provider && !!read("mzlab.llm.consensus")[s.provider];
  };

  /** the refusal of a facet: the step, its input, what it needs and what the files are (`want` and `have` are lists joined by «|») */
  F.facetText = (/** @type {any} */ q, /** @type {string} */ port) => {
    const word = (/** @type {string} */ v) => q.facet === "resolution" ? ({ hr: "high resolution", lr: "unit resolution" })[v] || v
      : q.facet === "polarity" ? ({ "1": "positive", "-1": "negative", "0": "either polarity" })[v] || v : "MS" + v;
    const words = (/** @type {string} */ t) => String(t || "").split("|").filter(Boolean).map(word).join(" or ");
    if (!q.step) return `The data do not have the ${q.facet} this step needs.`;
    const where = port ? ` at its input ${port}` : "";
    return `${q.step} needs ${words(q.want)} data${where}; the files are ${words(q.have)}.`;
  };

  F.message = p => {
    const q = p.params || {};
    /** @type {Record<string, string>} */ const M = {
      "err.flow.step.unknown": `Unknown step ${q.step}.`,
      "err.flow.step.version": `Step ${q.step} has version ${q.available}, not ${q.version}.`,
      "err.flow.instance.duplicate": "Two steps have the same name.",
      "err.flow.instance.output": `${q.first} and ${q.second} would both write ${q.name}: rename one of the two steps.`,
      "err.flow.unavailable": `${q.step} cannot run on ${q.platform}.`,
      "err.flow.semi.standards": "The standards file is not usable: it needs the columns id and conc (a number above 0), and at least 2 standards that have a peak in the table.",
      "err.flow.semi.params": "The unit label is not valid: use a short text without a comma or a quote.",
      "err.flow.semi.table": "The feature table is damaged: its areas or states do not match its rows and files.",
      "err.flow.algorithm.unknown": `Unknown algorithm ${q.algorithm}.`,
      "err.flow.algorithm.unavailable": `Algorithm ${q.algorithm} is planned, not available yet.`,
      "err.flow.preset.unknown": `Unknown preset ${q.preset}.`,
      "err.flow.param.unknown": `Unknown parameter ${q.param}.`,
      "err.flow.param.type": `Parameter ${q.param} has the wrong type.`,
      "err.flow.param.range": `Parameter ${q.param} is out of range.`,
      "err.flow.param.unit": `${q.unit || "An empty text"} is not a repeating unit: write a formula, for example C2H4O.`,
      "err.flow.port.unknown": `Unknown input or output ${q.port || q.ref}.`,
      "err.flow.port.format": `${q.ref} is in the ${q.writes} format; this input reads ${q.reads}.`,
      "err.flow.port.unwritten": `${q.ref} is written only when input ${q.input} is connected${q.param ? " and " + q.param.replace("=", " is not ") : ""}.`,
      "err.flow.port.missing": `Input ${q.port} is not connected.`,
      "err.flow.lineage": `${q.step} needs a table aligned by features.align in this plan.`,
      "err.flow.input.unknown": `The plan has no input file ${q.ref}.`,
      "err.flow.ref.unknown": `Step ${String(q.ref).replace(/\.[^.]+$/, "")} is missing. Reconnect ${p.port ? "input " + p.port : "this input"} to an existing step.`,
      "err.flow.type": `A ${q.from} cannot go into a ${q.to} input.`,
      "err.flow.cardinality": q.count === "many" ? `Input ${q.port} takes one item, the source gives a list.` : `Input ${q.port} takes one source, ${q.count} are connected.`,
      "err.flow.facet": F.facetText(q, p.port || ""),
      "err.flow.cycle": "The steps depend on each other in a circle.",
      "err.flow.json": "The file is not valid JSON.",
      "err.flow.format": `Unknown file format ${q.format}; Flow reads mzflow/2.`,
      "err.flow.key.unknown": `The file has a key that is not part of the format: ${q.path}.`,
      "err.flow.shape": `The file is not valid at ${q.path}: expected ${q.expected}.`,
      "err.flow.step": `The step ${q.step} must be written id@version.`,
      "err.flow.ref": `The reference ${q.ref} must be file:NAME or step.output.`,
      "err.flow.instance": `A step has no ${q.field}.`,
      "err.flow.input": `An input file has no ${q.field}.`,
      "err.flow.compare.sameVariant": "Two variants of the comparison are identical.",
      "err.flow.msn.open": `The infusion ${q.input || "of the plan"} is not open. Add it with Add files on the Import card (or open it in the Data tab), then run again.`,
      "err.flow.tp.parent": `The parent compound ${q.input || ""} is empty: write its formula or SMILES in the input, then run again.`,
      "err.flow.msn.desktop": "This file is too big for this browser. Run the plan in the desktop app or with the command line.",
      "err.flow.msn.empty": "This file has no MSn spectra (MS2 or deeper). The plan needs an MSn infusion: open one in the Data tab.",
      "err.flow.msn.library": "The MSn library is empty. In the Data tab, open the Fragmentation graph card of a standard and add it to the library, then run again.",
      "err.flow.msn.molecule": "Give the ion of the root (for example C8H9NO2 [M+H]+): a molecule name needs the molecules list, which this browser does not read. Use the desktop app or the command line for a name.",
      "err.flow.input.missing": `${q.input ? `The file ${q.input} is not open` : "No data file is open"}. Add it with Add files on the input node (or open it in the Data tab), then run again.`,
      "err.flow.insilico.package": "The in-silico candidate package is not valid. Download it again.",
      "err.flow.insilico.piece": `A piece of the in-silico candidate package (${q.file || ""}) is missing or damaged. Download the package again.`,
      "err.flow.insilico.suspects": "The candidate structures have no usable rows (a SMILES and a mass are needed). Choose another list or download the package.",
      "normative.dl.err.offline": "The package could not be downloaded: check the connection and try again.",
      "normative.dl.err.cancelled": "The download was cancelled; nothing was changed.",
      "normative.dl.err.http": `The site answered ${q.status || "an error"}: try again later.`,
      "normative.dl.err.hash": "A downloaded piece did not pass its checksum. Try again.",
      "normative.dl.err.catalog": "The catalogue of the package is not valid.",
      "insilico.dl.err.missing": "The in-silico candidate package was removed from this browser. Download it again.",
      "err.flow.check": `The plan has problems: ${q.problems}.`,
      "err.flow.read.big": `${q.name} is too big to show here.`,
      "err.flow.run": "The run could not start.",
      "err.flow.blocked": !q.step ? "The table was not made: a step before it did not run." : `The table was not made: «${q.step}» waits${q.file ? ` (${q.file})` : ""}. ${q.why || "The file it reads is not open or not ready: open it in the Data tab, then run again"}.`.replace(/\.\.$/, "."),
      "err.scan.outside": "The file has no scan the step can read. Open an MSn infusion (MS2 or deeper) in the Data tab, wait until it is read, then run again.",
      "err.flow.compare.few": "A comparison needs at least two variants.",
      "error.featFailed": "The Tabui engine could not start (its rules or its structure module are missing). Reload the page and run again.",
      "flow.start.no.space": "The browser has no space left. Free space from the settings menu, then start a new run.",
      "error.featWorker": "A worker of the pipeline stopped working. Run again; if it happens again, close other tabs to free memory.",
      "error.featWasmHash": "The pipeline engine did not download correctly (its checksum is wrong). Reload the page.",
      "error.featNoHypotheses": "The hypotheses of the parent must be searched before the proofs are built.",
      "error.featState": "The state of the hypotheses is not valid: search the hypotheses again.",
      "error.featMemory": `Not enough memory for the «${q.fase}» phase (about ${q.stima_mb} MB needed of ${q.budget_mb} MB).`,
      "warn.flow.companions.corrFiles": "Correlating rows needs at least as many files as min_corr_samples (3 unless you change it): with fewer files no pair was tested, so there are no edges. The mass relations that fit are listed as weak, with their numbers.",
      "warn.flow.group.corrFiles": "Correlating rows needs at least as many files as min_corr_samples (3 unless you change it): with fewer files none was computed, so there are no correlation edges. Isotopes and ion species stay.",
      "warn.flow.group.corrMany": "More than 5 million pairs of rows correlate. The correlation edges are left out and counted; groups, isotopes and ion species are complete.",
      "err.flow.mrm.noTransitions": "No file of the step has an SRM transition (a chromatogram with Q1 and Q3). For SIM channels use the Transition table step.",
      "warn.flow.mrm.noTransitions": "Some files hold no SRM transition (a chromatogram with Q1 and Q3): their cells are absent.",
      "warn.flow.mrm.repeated": "Some transitions were acquired more than once in the same file (e.g. at two collision energies): each acquisition has its own row.",
      "warn.flow.mrm.cut": "Some files end early (a copy cut short): the transitions after the cut are lost, so their cells say not acquired.",
      "warn.flow.semi.leftOut": "Some standards were left out: no row of the table has that id, the row has no peak, or the id is listed twice.",
      "warn.flow.semi.few": "Fewer than 5 standards: the response is not fitted against the retention time (the median is used) and the interval is wide.",
      "warn.flow.semi.noArea": "Some features have no peak in any file: they got no estimate.",
      "warn.flow.fbmn.noSpectra": "No spectrum of the MGF belongs to a row of the table (a spectrum joins a row by its FEATURE_ID): a molecular network cannot be built without spectra. Run spectra.ms2 with the same table.",
      "warn.flow.fbmn.mgf": "A spectrum record of the MGF never ended, or began inside another: it was left out and the other spectra were kept.",
      "warn.flow.fbmn.edges": "Some ion identity edges were changed or left out: an edge with no score is written with score 0 (the pairs file needs a number), and an edge whose row is not in the table is dropped.",
    };
    // a memory refusal is told by the page's catalogue (IT+EN, the notice of its phase with the next step), as browser.js does
    const I = /** @type {any} */ (globalThis).I18N;
    if (p.key === "error.memoryBudget" && I) return I.err({ error_key: p.key, params: q }).message;
    // the other errors of the engine have their text in the page's catalogue, as the CLI says them
    if (!M[p.key] && I && /^err(or)?\./.test(p.key)) return I.err({ error_key: p.key, params: q, error: p.key }).message;
    // so have the warnings of the steps
    if (!M[p.key] && I && /^warn\./.test(p.key)) return I.t(p.key, q);
    return M[p.key] || p.key || p.message;
  };

  const CSS = `
.flw{--t-raw:#E69F00;--t-mzml:#F0B84A;--t-mzidx:#0072B2;--t-xic:#56B4E9;--t-peaks:#009E73;--t-spectra:#5DBF9C;--t-rtmap:#F0E442;--t-table:#D55E00;--t-annot:#E88A4C;--t-tp:#CC79A7;--t-library:#B4531E;--t-candidates:#C96A3A;--t-formulas:#DE9468;--t-structure:#CC79A7;--t-transform:#D9A0C0;--t-samples:#8A8F98;--t-qc:#8A8F98;--t-report:#8A8F98;--t-comparison:#8A8F98;display:grid;grid-template-columns:minmax(220px,300px) minmax(0,1fr);gap:12px;padding:10px 12px;align-items:start}
.flw *{box-sizing:border-box}.flw h2,.flw h3{margin:0;font-size:14px}.flw .fl-top{grid-column:1/-1;display:flex;flex-wrap:wrap;gap:8px;align-items:center}.flw .fl-top h2{font-size:16px;margin-right:6px}
.flw .fl-b{display:inline-flex;align-items:center;justify-content:center;gap:5px;min-width:28px;min-height:28px;padding:2px 8px;border:1px solid var(--line);border-radius:6px;background:var(--panel);color:var(--ink);cursor:pointer;font:inherit;transition:background .12s,opacity .12s}
.flw .fl-b:hover:not(:disabled){background:var(--sel)}.flw .fl-b:disabled{opacity:.4;cursor:default}.flw .fl-b:focus-visible,.flw select:focus-visible,.flw input:focus-visible,.flw summary:focus-visible{outline:2px solid var(--accent);outline-offset:1px}
.flw .fl-st{margin-left:auto;display:inline-flex;gap:6px;align-items:center;padding:3px 10px;border-radius:14px;background:var(--sel);font-weight:600}.flw .fl-st.ok{color:var(--ok)}.flw .fl-st.bad{color:var(--bad)}
.flw .fl-pal{border:1px solid var(--line);border-radius:8px;background:var(--panel);padding:8px;max-height:78vh;overflow:auto;position:sticky;top:6px}
.flw .fl-pal input[type=search]{width:100%;margin:6px 0;padding:4px 8px;min-height:28px;border:1px solid var(--line);border-radius:6px;background:var(--bg);color:var(--ink)}
.flw .fl-pal details{margin:4px 0}.flw .fl-pal summary{cursor:pointer;font-weight:600;padding:3px 0}.flw .fl-pal h4{margin:6px 0 2px;font-size:11px;text-transform:uppercase;letter-spacing:.04em;color:var(--muted)}
.flw .fl-it{display:flex;width:100%;gap:6px;align-items:center;text-align:left;min-height:28px;padding:3px 6px;border:1px solid transparent;border-radius:6px;background:transparent;color:var(--ink);cursor:pointer;font:inherit}
.flw .fl-it:hover{background:var(--sel);border-color:var(--line)}.flw .fl-it:focus-visible{outline:2px solid var(--accent)}.flw .fl-it.fl-dim{color:var(--muted)}.flw .fl-it .fl-ti{flex:1;min-width:0}.flw .fl-it small{color:var(--muted)}
.flw .fl-t-mzidx,.flw .fl-t-library{color:#fff!important}.flw .fl-mk{display:inline-grid;place-items:center;flex:none;width:18px;height:18px;background:var(--c);color:#000;font-size:10px;font-weight:700;line-height:1;border:1px solid var(--ink)}
.flw .fl-f-file{border-radius:2px}.flw .fl-f-trace{border-radius:50%}.flw .fl-f-peak{border-radius:2px;transform:rotate(45deg) scale(.78)}.flw .fl-f-peak span{transform:rotate(-45deg)}.flw .fl-f-table{clip-path:polygon(50% 0,100% 100%,0 100%);border:0;padding-top:5px}.flw .fl-f-chem{clip-path:polygon(25% 0,75% 0,100% 50%,75% 100%,25% 100%,0 50%);border:0}.flw .fl-f-end{border-radius:50%;background:transparent;color:var(--ink);border:2px solid var(--c)}
.flw .fl-main{display:flex;flex-direction:column;gap:8px;min-width:0}.flw .fl-inputs{display:flex;flex-wrap:wrap;gap:6px;align-items:center;padding:6px 8px;border:1px dashed var(--line);border-radius:8px}
.flw .fl-chip{display:inline-flex;gap:5px;align-items:center;padding:2px 4px 2px 6px;border:1px solid var(--line);border-radius:14px;background:var(--panel)}
.flw ol.fl-chain{list-style:none;margin:0;padding:0;display:flex;flex-direction:column;gap:8px}.flw .fl-card{border:1px solid var(--line);border-left:4px solid var(--accent);border-radius:8px;background:var(--panel);padding:8px 10px;animation:flIn .16s ease-out}
.flw .fl-card.bad{border-left-color:var(--bad)}.flw .fl-card.ok{border-left-color:var(--ok)}.flw .fl-hd{display:flex;gap:6px;align-items:center;flex-wrap:wrap}.flw .fl-hd .fl-ti{font-weight:700}.flw .fl-hd .fl-sp{flex:1}
.flw .fl-pk{font-size:11px;padding:0 6px;border-radius:10px;background:var(--sel);color:var(--muted)}.flw .fl-ports{display:grid;grid-template-columns:minmax(120px,max-content) minmax(0,1fr);gap:4px 10px;margin:6px 0;align-items:center}
.flw .fl-ports label,.flw .fl-ports .fl-pn{display:flex;gap:5px;align-items:center}.flw select,.flw input[type=number],.flw input[type=text]{min-height:28px;padding:2px 6px;border:1px solid var(--line);border-radius:6px;background:var(--bg);color:var(--ink);font:inherit;max-width:100%}
.flw .fl-out{display:flex;flex-wrap:wrap;gap:6px;color:var(--muted);font-size:12px}.flw .fl-probs{margin:6px 0 0;padding:0;list-style:none;color:var(--bad)}.flw .fl-probs li{display:flex;gap:5px;align-items:flex-start}.flw .fl-probs svg{flex:none;margin-top:2px}
.flw .fl-note{color:var(--muted)}.flw .fl-goal{padding:6px 10px;border-radius:8px;background:var(--sel)}.flw .fl-goal.ok{color:var(--ok)}.flw .fl-empty{padding:20px;text-align:center;color:var(--muted);border:1px dashed var(--line);border-radius:8px}
.flw .fl-form{display:grid;grid-template-columns:minmax(130px,max-content) minmax(0,1fr);gap:4px 10px;margin:6px 0;align-items:center}.flw .fl-form select,.flw .fl-form input[type=number],.flw .fl-form input[type=text]{max-width:min(420px,100%)}.flw .fl-form .fl-meta{min-width:0}.flw .fl-form .fl-tipnote{grid-column:2;font-size:12px;color:var(--muted)}.flw .fl-form .fl-tipnote[hidden]{display:none}.flw .fl-tip{min-width:24px;min-height:24px;padding:0}@media(pointer:coarse){.flw .fl-tip{min-width:40px;min-height:40px}}.flw .fl-form input[type=checkbox]{width:24px;height:24px}
.flw .fl-cli{border:1px solid var(--accent);border-radius:8px;padding:8px 10px;background:var(--panel)}.flw .fl-cli code{display:block;white-space:pre-wrap;word-break:break-all;background:var(--soft);padding:6px;border-radius:6px;margin:6px 0}
.flw details>summary{cursor:pointer;color:var(--accent);margin:4px 0;min-height:24px;line-height:24px}.flw .fl-meta{display:flex;flex-wrap:wrap;gap:6px;align-items:center}
@keyframes flIn{from{opacity:0;transform:translateY(-4px)}to{opacity:1;transform:none}}
@media (max-width:760px){.flw{grid-template-columns:minmax(0,1fr)}.flw .fl-pal{position:static;max-height:40vh}}
@media (pointer:coarse){.flw .fl-b,.flw .fl-it,.flw select,.flw input{min-height:40px;min-width:40px}}
.flw .fl-var{display:flex;gap:6px;align-items:center;margin:4px 0}.flw .fl-tols{display:flex;gap:12px;flex-wrap:wrap;margin-top:6px}.flw .fl-tol{display:flex;flex-direction:column;font-size:12px;color:var(--muted)}
@media (prefers-reduced-motion:reduce){.flw .fl-card{animation:none}.flw .fl-b{transition:none}}:root[data-a11y-reduce] .flw .fl-card{animation:none}:root[data-a11y-reduce] .flw .fl-b{transition:none}`;
  F.injectCss = () => {
    if (document.getElementById("fl-css")) return;
    const s = document.createElement("style"); s.id = "fl-css"; s.textContent = CSS; document.head.append(s);
  };
  /** the script that reruns a plan with the native runner, built by the engine (`flow::command` in Rust), never by the page @param {any} plan @returns {Promise<string>} */
  F.cliCommand = async plan => {
    const r = await fetch("api/flow/command", { method: "POST", body: F.exportText(plan) }), t = await r.text();
    if (!r.ok) throw new Error(t);
    return t;
  };

  /** an SVG element, with a hover text when `title` is given @param {string} tag @param {Record<string, any>} attrs @param {string} [title] */
  F.svgEl = (tag, attrs, title = "") => {
    const NS = "http://www.w3.org/2000/svg", e = document.createElementNS(NS, tag);
    for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, String(v));
    if (title) { const t = document.createElementNS(NS, "title"); t.textContent = title; e.append(t); }
    return e;
  };
  /** about `n` round values from `a` to `b`, for the marks of an axis @param {number} a @param {number} b @param {number} n */
  F.ticks = (a, b, n) => {
    const raw = (b - a) / Math.max(1, n), mag = 10 ** Math.floor(Math.log10(raw || 1)), step = [1, 2, 5, 10].map(m => m * mag).find(s => s >= raw) || mag, out = [];
    for (let v = Math.ceil(a / step) * step; v <= b + step * 1e-9; v += step) out.push(Math.round(v / step) * step);
    return out;
  };
  /** the SHA-256 of some bytes, in hexadecimal @param {Uint8Array} b */
  F.sha256 = async b => [...new Uint8Array(await crypto.subtle.digest("SHA-256", /** @type {BufferSource} */ (b)))].map(x => x.toString(16).padStart(2, "0")).join("");
})();
