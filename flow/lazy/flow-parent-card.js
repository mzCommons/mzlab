// @ts-check
// Flow (administrator mode): the card of the parent compound under the parent input. Everything on it comes from `parent/1` (the `parent` of the parentcard .wasm on the site, `feat/grafo` kind
// `parent` in the app, `mzlab-cli mol parent`: one Rust function, same bytes): formula, masses, adducts per polarity, isotope pattern, logP and pKa marked as predictions, and a reference MS2
// (file name, SHA-256 of its bytes, scan; the scan is read and shown through parentms2/1, `mzlab-cli mol parent-ms2`; an mzML, or a vendor file: a .raw, a .wiff with its
// .wiff.scan, a .D folder, whose SHA-256 is the one of the member the engine names in `source.hashed`). The card is a view of the parent that the node holds; taking the drawing, opening a .mol/.sdf file (through open/1), choosing
// the ion, the retention time or the reference MS2 keeps the card itself as the content of the input (it is also a valid old parent file: formula, smiles, adduct, rt); a card made
// from a file is made again from itself, so its source notes stay. Docs: docs/agenti/parent-card.md.
(() => {
  "use strict";
  const F = /** @type {any} */ (globalThis).FLOW, G = /** @type {any} */ (window);
  // the Flow keeps its texts here (flow/ is outside the catalogs of the page, as flow-parent.js); the engine's error texts come from the catalog
  const W = /** @type {Record<string, (p: any) => string>} */ ({
    massValue: p => `${p.mass} Da`, ion: a => `${a.adduct} ${a.mz}`, isotopes: p => `Isotope pattern of ${p.adduct}`, peak: p => `M+${p.off} ${p.mz} (${p.pct} %)`,
    logpValue: p => `${p.value} · prediction (${p.method})`, pkaGroup: p => `${p.pka}, ${p.group} · prediction (typical value of the group)`, pkaCharge: p => `Net charge at pH ${p.ph}: ${p.charge} · prediction`,
    fileLine: p => `${p.file}${p.changes ? " · " + p.changes : ""}`, charset: p => `decoded as ${p.charset}`, replaced: p => `${p.count} characters not valid in that charset became U+FFFD`,
    ms2Line: p => `${p.file} · scan ${p.scan}${p.sample != null ? " · sample " + p.sample : ""} · SHA-256 ${p.sha}…`, ms2SampleOpt: p => `${p.id}${p.name ? " (" + p.name + ")" : ""}`, ms2Big: p => `This file is over ${p.mb} MB: this version of the app does not take it from the page. Update the app, or use mzlab-cli mol parent-ms2 on the computer.`, error: p => `The card could not be made: ${p.message}`,
    ms2Error: p => `The reference MS2 was not kept: ${p.message}`, ms2Spec: p => `MS${p.level} · precursor m/z ${p.prec} · RT ${p.rt} min · ${p.n} peaks${p.warn ? " · " + p.warn : ""}`, ms2Top: p => `Most intense: ${p.list}`,
    ms2Unchecked: () => "The engine is not running: the file was hashed but its scan was not read. mzlab-cli mol parent-ms2 checks it.", reading: () => "Reading the file…",
    ms2Pair: () => "Pick the .wiff and its .wiff.scan together.", ms2NoEngine: () => "The engine is not running: a vendor file is read by the engine only. mzlab-cli mol parent-ms2 reads it.",
    ms2Source: p => `${p.format} · sample ${p.sample} of ${p.samples}${p.name ? " (" + p.name + ")" : ""} · SHA-256 of ${p.hashed}`,
  });
  const MAX_MB = 256, el = (/** @type {any[]} */ ...a) => F.el(...a);
  /** the parentms2/1 read when a reference MS2 was picked, by `sha256:scan` (`{unchecked: true}` when the engine could not read it) @type {Map<string, any>} */
  const seenMs2 = new Map();
  /** the vendor files picked in this page, by SHA-256: the name the card keeps, the members and the samples of the engine (`native_samples`) @type {Map<string, { file: string, members: { name: string, blob: File }[], samples: { id: number, name: string }[] }>} */
  const picks = new Map();
  /** the key of a read: SHA-256, scan and sample (none: the first) @param {any} m */
  const seenKey = m => `${m.sha256}:${m.scan}:${m.sample ?? ""}`;
  const NS = "http://www.w3.org/2000/svg", svgEl = (/** @type {string} */ t, /** @type {Record<string, any>} */ a) => { const e = document.createElementNS(NS, t); for (const k in a) e.setAttribute(k, String(a[k])); return e; };
  /** the spectrum of a parentms2/1 as sticks, its facts and its most intense peaks @param {any} d */
  const ms2View = d => {
    const sp = d.spectrum, mz = sp.mz, y = sp.intensity, max = y.reduce((/** @type {number} */ a, /** @type {number} */ v) => Math.max(a, v), 1e-30), lo = mz.reduce((/** @type {number} */ a, /** @type {number} */ v) => Math.min(a, v), Infinity), hi = mz.reduce((/** @type {number} */ a, /** @type {number} */ v) => Math.max(a, v), -Infinity), span = hi - lo || 1;
    const svg = svgEl("svg", { viewBox: "0 0 300 80", width: 300, height: 80, class: "flx-pcard-ms2", role: "img", "aria-label": `Reference MS2, scan ${d.scan}` });
    mz.forEach((/** @type {number} */ m, /** @type {number} */ i) => { const x = 5 + 290 * (m - lo) / span; svg.appendChild(svgEl("line", { x1: x, x2: x, y1: 78, y2: 78 - 74 * y[i] / max, stroke: "currentColor" })); });
    const fix = (/** @type {number | null} */ v, /** @type {number} */ n) => v == null ? "–" : v.toFixed(n);
    const src = d.source ? [row("Read from", W.ms2Source({ format: d.source.format, sample: d.source.sample, samples: d.source.samples, name: d.source.sample_name, hashed: d.source.hashed }))] : [];
    return [...src, row("Reference spectrum", W.ms2Spec({ level: sp.ms_level, prec: fix(sp.precursor_mz, 4), rt: fix(sp.rt_min, 2), n: sp.peaks, warn: d.warnings.map((/** @type {any} */ w) => w.value).join(" · ") })),
      ...(mz.length ? [svg, row("", W.ms2Top({ list: sp.top.map((/** @type {number[]} */ p) => `${p[0].toFixed(4)} (${Math.round(100 * p[1] / max)} %)`).join(" · ") }))] : [])];
  };
  /** the app module `name` (loaded once, the same instance as the app's) @param {string} name */
  const app = name => import(/* webpackIgnore: true */ new URL(name, G.QTOOLS && G.QTOOLS.ctx ? G.QTOOLS.ctx.base : document.baseURI).href);

  /** the JSON object a parent text holds, or null @param {string} text */
  const savedOf = text => { try { const j = JSON.parse(text); return j && typeof j === "object" && !Array.isArray(j) ? j : null; } catch (_) { return null; } };

  /** the engine's request for what the node holds: a card keeps its own settings, a saved molecule gives its SMILES, a plain text is tried as a SMILES; null when there is no structure
   * @param {string} text @returns {{ spec: string, name?: string, adduct?: string, rt?: number, ms2?: any, plain: boolean } | null} */
  const requestOf = text => {
    const t = text.trim(), j = savedOf(t);
    if (!t) return null;
    if (!j) return { spec: "smiles:" + t, plain: true };
    if (!j.smiles) return null;
    const r = /** @type {any} */ ({ spec: "smiles:" + j.smiles, plain: false });
    if (j.name) r.name = j.name;
    if (j.schema === "parent/1") { if (j.adduct) r.adduct = j.adduct; if (typeof j.rt === "number") r.rt = j.rt; if (j.ms2) r.ms2 = j.ms2; }
    return r;
  };

  /** the text of an engine error (the wasm throws `{"error_key", "params"}`, the app its error text) @param {any} e */
  const reason = e => { try { const j = JSON.parse(String(e)); return j.error_key ? G.I18N.err({ error_key: j.error_key, params: j.params || {} }).message : String(e); } catch (_) { return String(e && e.message || e); } };

  /** hex SHA-256 of the bytes of a file @param {File} file */
  const sha256 = async file => [...new Uint8Array(await crypto.subtle.digest("SHA-256", await file.arrayBuffer()))].map(b => b.toString(16).padStart(2, "0")).join("");

  /** a label and a value on one line @param {string} label @param {...(string | Node)} value */
  const row = (label, ...value) => el("div", { class: "flx-pcard-row" }, el("span", { class: "flx-pcard-k" }, label), el("span", {}, ...value));

  /** the lines of the isotope patterns, the adducts and the predictions of a card @param {any} c */
  const facts = c => {
    const out = [row("Formula", c.formula), row("Monoisotopic mass", W.massValue({ mass: c.mass })), row("Charge", String(c.charge))];
    for (const pol of ["positive", "negative"]) {
      const list = c.adducts[pol].map((/** @type {any} */ a) => W.ion(a)).join(", ");
      out.push(row((pol === "positive" ? "Positive adducts" : "Negative adducts"), list || "None: the structure is an ion."));
    }
    for (const i of c.isotopes) out.push(row(W.isotopes({ adduct: i.adduct }), i.peaks.map((/** @type {any} */ p) => W.peak(p)).join(", ")));
    out.push(row("logP", W.logpValue({ value: c.predicted.logp.value, method: c.predicted.logp.method })));
    const k = c.predicted.pka;
    if (k) {
      for (const g of k.groups) out.push(row("pKa", W.pkaGroup(g)));
      out.push(k.groups.length ? row("pKa", W.pkaCharge({ ph: k.ph, charge: k.charge })) : row("pKa", "No ionisable group in the table."));
    }
    return out;
  };

  /** the controls: the ion the steps use, the retention time and the reference MS2 @param {any} c @param {string[]} names the adducts of the engine */
  const controls = (c, names, keep) => {
    const sel = /** @type {HTMLSelectElement} */ (el("select", { "aria-label": "Ion the steps use" }, ...names.map(n => el("option", { value: n }, n))));
    sel.value = c.adduct || "[M+H]+"; sel.disabled = c.charge !== 0;
    const rt = /** @type {HTMLInputElement} */ (el("input", { type: "number", min: "0", step: "any", value: c.rt == null ? "" : String(c.rt), "aria-label": "Retention time, min" }));
    // a card made from a structure file is given back whole (request key `card`): the engine reads its SMILES and keeps its source notes (molfile_version, records)
    const source = c.input.kind === "molfile" ? { card: c } : { spec: c.input.spec.startsWith("smiles:") ? c.input.spec : "smiles:" + c.smiles };
    const again = (/** @type {any} */ extra) => keep({ ...source, ...(c.name ? { name: c.name } : {}), adduct: sel.value, ...(rt.value !== "" ? { rt: Number(rt.value) } : {}), ...(c.ms2 ? { ms2: c.ms2 } : {}), ...extra });
    sel.addEventListener("change", () => again({})); rt.addEventListener("change", () => again({}));
    const scan = /** @type {HTMLInputElement} */ (el("input", { type: "number", min: "0", step: "1", value: c.ms2 ? String(c.ms2.scan) : "", "aria-label": "Scan", class: "flx-pcard-scan" }));
    const note = el("span", { class: "fl-note", role: "status" });
    /** the reference MS2 picked: one mzML, or the members of a vendor file (several Files, or a .D folder); in the app they are files of the disk (stubs of the
     * system dialogs, read by the native engine in blocks, any size) @param {File[]} all */
    const picked = async all => {
      if (!all.length) return;
      if (scan.value === "" || !Number.isInteger(Number(scan.value)) || Number(scan.value) < 0) { note.textContent = "Write the scan number of the reference spectrum first."; return; }
      const n = Number(scan.value), path = (/** @type {File} */ f) => /** @type {any} */ (f).webkitRelativePath || f.name;
      const folder = all.length > 1 && path(all[0]).includes("/"), lead = all.find(f => /\.(raw|wiff)$/i.test(f.name));
      // an app without the disk dialogs (an older app with this page) still sends the bytes of the page, so a large file is left to the CLI there
      const vendor = folder || !!lead, size = all.reduce((a, f) => a + f.size, 0), big = size > MAX_MB * 1048576 && !all.every(f => /^application\/x-mzlab-file;/.test(f.type));
      if (big && G.MZLAB_DESKTOP) { note.textContent = W.ms2Big({ mb: MAX_MB }); return; }
      if (lead && /\.wiff$/i.test(lead.name) && !all.some(f => /\.wiff\.scan$/i.test(f.name))) { note.textContent = W.ms2Pair(); return; }
      note.textContent = W.reading();
      try {
        const f = all[0], name = folder ? path(f).split("/")[0] : (lead || f).name;
        // the engine reads the scan (an error with its key when the file has none) and hashes the file in blocks, any size
        const mod = await app("disegno-verifica.js");
        const members = folder ? all.map(x => ({ name: path(x), blob: x })) : [lead || f, ...all.filter(x => x !== (lead || f))].map(x => ({ name: x.name, blob: x }));
        const d = vendor ? await mod.parentMs2Set({ file: name, members }, n) : await mod.parentMs2(f, n);
        if (d && vendor && d.source && d.source.samples > 1) {
          // a file of several samples: the card offers them (the engine's list, as the file loader shows it); the first is read until one is chosen
          const rb = G.MZLAB_RUST_READY ? await G.MZLAB_RUST_READY : null;
          const list = rb && rb.nativeSamples ? await rb.nativeSamples(members, true).then((/** @type {any} */ j) => j.samples || [], () => []) : [];
          picks.set(d.sha256, { file: name, members, samples: list.map((/** @type {any} */ x) => ({ id: x.id, name: x.name || "" })) });
        }
        if (d) { seenMs2.set(seenKey({ sha256: d.sha256, scan: n }), d); await again({ ms2: { file: name, sha256: d.sha256, scan: n } }); }
        else if (big) note.textContent = W.ms2Big({ mb: MAX_MB });
        else if (vendor) note.textContent = W.ms2NoEngine();
        else { const sha = await sha256(f); seenMs2.set(seenKey({ sha256: sha, scan: n }), { unchecked: true }); await again({ ms2: { file: f.name, sha256: sha, scan: n } }); }
      } catch (e) { note.textContent = W.ms2Error({ message: reason(e) }); }
    };
    const fromInput = async (/** @type {HTMLInputElement} */ input) => { await picked(Array.from(input.files || [])); input.value = ""; };
    // the app: the system dialog instead of the page's chooser (the page never holds the bytes); an app without it keeps the page's chooser
    const native = (/** @type {string} */ how) => async (/** @type {Event} */ e) => {
      const ask = G[how]; if (typeof ask !== "function") return;
      e.preventDefault();
      try { await picked(await ask()); } catch (x) { note.textContent = W.ms2Error({ message: reason(x) }); }
    };
    const file = /** @type {HTMLInputElement} */ (el("input", { type: "file", multiple: true, "aria-label": "Reference MS2 file", title: "An mzML, a .raw, or a .wiff with its .wiff.scan", onclick: native("MZLAB_PICK_FILES"), onchange: () => fromInput(file) }));
    const dir = /** @type {HTMLInputElement} */ (el("input", { type: "file", webkitdirectory: true, "aria-label": "Reference MS2 folder (.D)", onclick: native("MZLAB_PICK_FOLDER"), onchange: () => fromInput(dir) }));
    const clear = el("button", { type: "button", class: "flx-btn", onclick: () => { c.ms2 = null; again({}); } }, "Remove");
    const ms2 = row("Reference MS2", c.ms2 ? W.ms2Line({ file: c.ms2.file, scan: c.ms2.scan, sample: c.ms2.sample, sha: c.ms2.sha256.slice(0, 12) }) : "None. Pick the file of a reference spectrum and the scan.");
    const seen = c.ms2 ? seenMs2.get(seenKey(c.ms2)) : null;
    const set = c.ms2 ? picks.get(c.ms2.sha256) : null, pickRow = [];
    if (set && set.samples.length > 1) {
      // choosing a sample reads its scan first (an error with its key when the sample has none), then keeps it as ms2.sample on the card
      const ss = /** @type {HTMLSelectElement} */ (el("select", { "aria-label": "Sample of the reference MS2", class: "flx-pcard-sample" }, ...set.samples.map(x => el("option", { value: String(x.id) }, W.ms2SampleOpt(x)))));
      ss.value = String(c.ms2.sample ?? set.samples[0].id);
      ss.addEventListener("change", async () => {
        const m = { ...c.ms2, sample: Number(ss.value) };
        note.textContent = W.reading();
        try {
          const d = await (await app("disegno-verifica.js")).parentMs2Set({ file: set.file, sample: m.sample, members: set.members }, m.scan);
          if (!d) { note.textContent = W.ms2NoEngine(); return; }
          seenMs2.set(seenKey(m), d); await again({ ms2: m });
        } catch (e) { note.textContent = W.ms2Error({ message: reason(e) }); ss.value = String(c.ms2.sample ?? set.samples[0].id); }
      });
      pickRow.push(row("Sample", ss));
    }
    const view = !seen ? [] : seen.unchecked ? [row("Reference spectrum", W.ms2Unchecked())] : ms2View(seen);
    return [row("Ion the steps use", sel), row("Retention time, min", rt), ms2, ...pickRow, ...view, row("Reference MS2 file", file, " ", scan, " ", ...(c.ms2 ? [clear] : [])), row("Or a .D folder", dir), note];
  };

  /** the file control: the bytes go through open/1 (the Draw route, `mzlab-cli mol open`), then the card is made of the molfile text (the engine
   * takes the first structure of an SDF and says so in the warnings); `seen` gets the file name and what open/1 changed
   * @param {any} card @param {(req: any) => Promise<void>} keep @param {(o: { file: string, changes: string }) => void} seen */
  const fileRow = (card, keep, seen) => {
    const note = el("span", { class: "fl-note", role: "status" });
    const pick = /** @type {HTMLInputElement} */ (el("input", { type: "file", accept: ".mol,.sdf,.sd,.mdl", "aria-label": "Parent structure file", onchange: async () => {
      const f = pick.files && pick.files[0]; if (!f) return;
      try {
        const dv = await app("disegno-verifica.js");
        await dv.openSize(f.size);
        const o = await dv.openFile(new Uint8Array(await f.arrayBuffer()));
        seen({ file: f.name, changes: o.changes.map((/** @type {any} */ c) => c.fix === "charset" ? W.charset(c) : c.fix === "replaced" ? W.replaced(c) : "").filter(Boolean).join(" · ") });
        await keep({ spec: "molfile:" + o.text, ...(card && card.adduct ? { adduct: card.adduct } : {}), ...(card && typeof card.rt === "number" ? { rt: card.rt } : {}) });
      } catch (e) { note.textContent = W.error({ message: reason(e) }); }
      pick.value = "";
    } }));
    return row("Structure file", pick, " ", note);
  };

  // the structure file each parent input was last made from, by plan: every kept change redraws the inspector and so makes a new card, which must still say it
  const madeFrom = /** @type {WeakMap<any, Map<string, { file: string, changes: string, smiles: string }>>} */ (new WeakMap());
  const filesOf = (/** @type {any} */ S) => { let m = madeFrom.get(S); if (!m) madeFrom.set(S, m = new Map()); return m; };

  /** @param {any} S @param {any} input the parent input of the plan @param {() => void} onStored called after the card was kept as the content of the input */
  F.parentCard = (S, input, onStored) => {
    const body = el("div", { class: "flx-pcard-body" }), box = el("section", { class: "flx-pcard", "aria-label": "Parent card" }, el("h4", {}, "Parent card"), body);
    let run = 0;

    /** keeps `req` as the card of the input and shows it @param {any} req */
    const keep = async req => {
      const card = await build(req), o = opened; opened = null;
      if (!card) return;
      if (o) filesOf(S).set(input.name, { ...o, smiles: card.smiles });
      await F.parentSet(S, input, JSON.stringify(card)); onStored();
    };
    /** the card of a request, or null with the error shown @param {any} req */
    const build = async req => {
      const { plain, ...r } = req;
      try { return JSON.parse(await (await app("disegno-verifica.js")).ask(JSON.stringify(r), "parent")); }
      catch (e) { if (!plain) body.replaceChildren(el("p", { class: "fl-note", role: "alert" }, W.error({ message: reason(e) }))); else none(); return null; }
    };
    const none = () => body.replaceChildren(el("p", { class: "fl-note", role: "status" }, "No structure yet: pick a molecule, type a SMILES, take the drawing or open a .mol or .sdf file."), drawButton(null), fileRow(null, keep, seen));
    /** @type {{ file: string, changes: string } | null} the structure file the next kept card is made from */
    let opened = null;
    const seen = (/** @type {{ file: string, changes: string }} */ o) => { opened = o; };
    /** the button that takes the structure of the Draw canvas (only when Draw is running) @param {any} card */
    const drawButton = card => {
      const b = el("button", { type: "button", class: "flx-btn", title: "Use the structure on the Draw canvas as the parent", onclick: async () => {
        try {
          const smi = await G.TPDraw.smiles();
          if (!smi) { b.title = "The Draw canvas is empty."; return; }
          await keep({ spec: "smiles:" + smi, ...(card && card.adduct ? { adduct: card.adduct } : {}), ...(card && typeof card.rt === "number" ? { rt: card.rt } : {}) });
        } catch (_) { /* Draw not ready: the button stays */ }
      } }, "Take drawing");
      b.hidden = !(G.TPDraw && G.TPDraw.ready && G.TPDraw.ready());
      return b;
    };

    /** the card of what the node holds now (a view; nothing is kept) */
    box.refresh = async () => {
      const my = ++run, text = F.parentText(S, input.name), kept = savedOf(text.trim());
      // a card made from a molfile keeps only a short form of it: it is shown as it was kept
      const fromFile = kept && kept.schema === "parent/1" && kept.input && kept.input.kind === "molfile";
      const req = fromFile ? null : requestOf(text);
      if (!req && !fromFile) { none(); return; }
      const card = fromFile ? kept : await build(req);
      if (my !== run || !card) return;
      const names = await (await app("molecules-archive.js")).adducts();
      const notes = (/** @type {string} */ title, /** @type {any[]} */ l) => l.length ? [row(title, l.map(n => `${n.key}: ${n.value}`).join(" · "))] : [];
      if (my !== run) return;
      const from = filesOf(S).get(input.name), source = fromFile && from && from.smiles === card.smiles ? [row("Made from", W.fileLine(from))] : [];
      body.replaceChildren(...source, ...facts(card), ...controls(card, names, keep), ...notes("Choices made for you", card.choices), ...notes("Warnings", card.warnings), ...(F.biotRow ? [F.biotRow(card)] : []), drawButton(card), fileRow(card, keep, seen));
    };
    return box;
  };
})();
