// @ts-check
// Flow: the menu «Add step» of a column of the canvas. A checkbox per analysis, «Select all», and one button that adds the ticked steps together, wired and in order (F.addMany). A step the plan
// has is ticked already; one that cannot be added is grey and says what is missing (F.ready), with the button that gives it. Not modal: Escape, a click or the focus outside close it.
(() => {
  "use strict";
  const F = /** @type {any} */ (globalThis).FLOW, G = /** @type {any} */ (window);
  const MOST = 16;      // how many libraries one search takes (libset::MAX_LIBS)
  /** @typedef {{id: string, name: string, line: string, steps: string[]}} PickItem */
  /** @typedef {{item: PickItem, box: HTMLInputElement, row: HTMLElement, line: HTMLElement, give: HTMLElement}} PickRow */

  /** what a column offers: the analyses with the steps they need, then every other step @param {any} S @param {string} col @returns {{main: PickItem[], more: PickItem[]}} */
  F.pickItems = (S, col) => {
    const main = F.ADDONS.filter((/** @type {any} */ a) => F.stageOf(F.lastOf(a.steps)) === col), taken = new Set(main.flatMap((/** @type {any} */ a) => a.steps));
    const more = S.reg.steps.filter((/** @type {any} */ s) => s.id !== "meta.compare" && s.runs_in.native !== false && F.stageOf(s.id) === col && !taken.has(s.id)).map((/** @type {any} */ s) => ({ id: s.id, name: F.nameOf(s.id)[0], line: F.nameOf(s.id)[2], steps: [s.id] }));
    return main.length ? { main, more } : { main: more, more: [] };
  };

  const hex = async (/** @type {Uint8Array} */ b) => [...new Uint8Array(await crypto.subtle.digest("SHA-256", /** @type {BufferSource} */ (b)))].map(x => x.toString(16).padStart(2, "0")).join("");
  const b64 = (/** @type {Uint8Array} */ b) => "b64:" + btoa(Array.from(b, c => String.fromCharCode(c)).join(""));
  /** a file as the plan keeps it: a text as it is, anything else in base64 @param {File} f */
  const keepFile = async f => {
    const raw = new Uint8Array(await f.arrayBuffer()); let text = "";
    try { text = String.fromCharCode(...raw.slice(0, 4)) === "MZSU" ? "" : new TextDecoder("utf-8", { fatal: true }).decode(raw); } catch (_) { /* a binary file */ }
    return text ? { name: f.name, text, sha256: await hex(new TextEncoder().encode(text)) } : { name: f.name, text: b64(raw), sha256: await hex(raw) };
  };
  /** the installed spectral libraries for the polarity of the open files, both when it is not known @returns {Promise<any[]>} */
  const installedLibraries = async () => {
    const pol = F.fileNature ? F.fileNature().polarity : null, found = new Map();
    if (G.LIB) for (const p of pol === 1 ? ["pos"] : pol === -1 ? ["neg"] : ["pos", "neg"]) for (const l of JSON.parse((await G.LIB.call("flow", { what: "libs", pol: p })).text).libraries) found.set(l.id, l);
    return [...found.values()].slice(0, MOST);
  };
  /** the regulatory lists that come with mzLab @returns {Promise<any[]>} */
  const builtInLists = async () => {
    const lib = await import(/* webpackIgnore: true */ new URL("libreria-normative.js", G.QTOOLS && G.QTOOLS.ctx ? G.QTOOLS.ctx.base : document.baseURI).href), f = await lib.packageFile();
    return f ? [{ name: f.name, sha256: f.sha256, text: b64(f.bytes) }] : [];
  };

  /** under its button, or over it where the window has more room there; as tall as that room allows @param {HTMLElement} pop @param {HTMLElement} anchor @param {HTMLElement} host */
  const place = (pop, anchor, host) => {
    const r = anchor.getBoundingClientRect(), h = (/** @type {HTMLElement} */ (pop.offsetParent) || host).getBoundingClientRect(), below = innerHeight - r.bottom - 12, above = r.top - 12, up = below < 320 && above > below;
    pop.style.maxHeight = Math.max(220, Math.min(560, up ? above : below)) + "px";
    pop.style.left = Math.max(0, Math.min(r.left - h.left, h.width - pop.offsetWidth - 4)) + "px";
    pop.style.top = (up ? Math.max(4, r.top - pop.offsetHeight - 4) : r.bottom + 4) - h.top + "px";
  };

  /** what is ticked in the menu and what the steps can read: the files given in it, the installed libraries, the lists of mzLab @param {any} S @param {PickItem[]} items @param {string[]} kept */
  const choice = (S, items, kept) => {
    const c = { chosen: /** @type {Set<string>} */ (new Set(kept)), given: S.givenFiles = S.givenFiles || {}, waits: /** @type {Set<string>} */ (new Set()), libraries: /** @type {any[]} */ ([]), lists: /** @type {any[]} */ ([]), has, picked, stepsOf, options, ready, free, tick };
    /** @param {PickItem} i */
    function has(i) { return i.steps.every(id => !!F.findStep(S.plan, id)); }
    function picked() { return items.filter(i => c.chosen.has(i.id) && !has(i)); }
    function stepsOf() { return picked().flatMap(i => i.steps); }
    function options() { return { given: { ...(c.lists.length ? { lists: c.lists } : {}), ...c.given }, libraries: c.libraries, chosen: stepsOf() }; }
    /** @param {PickItem} i */
    function ready(i) { return F.ready(S, i.steps, options()); }
    /** @param {PickItem} i */
    function free(i) { return !has(i) && !ready(i).why; }
    /** ticks an item and what it needs; clears it together with what needs it @param {PickItem} item @param {boolean} on */
    function tick(item, on) {
      if (on) {
        c.chosen.add(item.id);
        const all = F.ready(S, stepsOf(), options()).order;
        for (const i of items) if (!has(i) && i.steps.every(s => all.includes(s) || F.findStep(S.plan, s))) c.chosen.add(i.id);
        return;
      }
      c.chosen.delete(item.id);
      for (let again = true; again;) { again = false; for (const i of picked()) if (ready(i).order.includes(F.lastOf(item.steps))) { c.chosen.delete(i.id); again = true; } }
    }
    return c;
  };
  /** the files an item reads itself, in words @param {any} S @param {any} c the choice @param {PickItem} item @param {string[]} uses */
  const usesText = (S, c, item, uses) => {
    const own = new Set(item.steps.flatMap(id => F.ports(S.reg.byId.get(id).in).map((/** @type {any} */ p) => F.needKey(id, p)))), n = c.libraries.length;
    return uses.filter(k => own.has(k)).map(k => (c.given[k] ? c.given[k].map((/** @type {any} */ f) => f.name).join(", ") : k === "library" ? `${n} installed librar${n === 1 ? "y" : "ies"}` : "the lists of mzLab")).join(", ");
  };
  /** the buttons that give what is missing: the molecule in its card, a library from the Libraries window, or a file @param {{key: string, many: boolean}} need
   * @param {() => void} molecule opens the card of the molecule @param {(files: any[]) => void} got the files chosen */
  const givers = (need, molecule, got) => {
    if (need.key === "structure") return [F.btn("plus", "Set parent molecule in its card", molecule, "Set molecule")];
    const { words = "file", accept } = F.NEEDS[need.key] || {};
    const pick = F.el("input", { type: "file", hidden: true, multiple: need.many, accept, "data-give": need.key, "aria-label": `Choose ${words}`, onchange: async () => { const files = [...(pick.files || [])]; if (files.length) got(await Promise.all(files.map(keepFile))); } });
    const file = F.btn("import", `Choose ${words}`, () => pick.click(), "Choose file…");
    return need.key === "library" && G.LIB ? [F.btn("export", "Libraries: download or import one", () => G.LIB.open(), "Libraries…"), file, pick] : [file, pick];
  };
  /** what the browser or the app has already: asked once the menu shows, and again when the Libraries window changes @param {any} S @param {any} c @param {PickItem[]} items @param {() => void} paint */
  const look = (S, c, items, paint) => {
    const ask = (/** @type {string} */ key, /** @type {() => Promise<any[]>} */ get, /** @type {(v: any[]) => void} */ set) => {
      if (!items.some(i => !c.has(i) && i.steps.some(id => F.ready(S, id, { given: c.given, chosen: [] }).why.includes(F.NEEDS[key].words)))) return;
      c.waits.add(key);
      get().then(set, () => {}).then(() => { c.waits.delete(key); paint(); });
    };
    ask("library", installedLibraries, v => { c.libraries = v; }); ask("lists", builtInLists, v => { c.lists = v; });
    paint();
  };

  /** draws the state of every row @param {any} S @param {any} c @param {PickRow[]} rows @param {(item: PickItem, need: any) => HTMLElement[]} buttons */
  const drawRows = (S, c, rows, buttons) => {
    const asked = new Set();
    for (const { item, box, row, line, give } of rows) {
      const here = c.has(item), r = here ? null : c.ready(item), off = here || !!r.why, wait = !!r && r.give && c.waits.has(r.give.key), uses = r && !r.why ? usesText(S, c, item, r.uses) : "";
      box.checked = here || c.chosen.has(item.id);
      if (off) box.setAttribute("aria-disabled", "true"); else box.removeAttribute("aria-disabled");
      row.classList.toggle("off", off);
      line.textContent = here ? "Already in the plan." : wait ? "Looking for the installed ones…" : r.why ? r.why + "." : item.line + (uses ? ` Reads ${uses}.` : "");
      // one button for each missing thing: the first row that needs it has it
      const key = r && r.give && !wait && !asked.has(r.give.key) ? r.give.key : ""; if (key) asked.add(key);
      if (give.dataset.key !== key) { give.dataset.key = key; give.replaceChildren(...(key ? buttons(item, r.give) : [])); }
    }
  };
  /** draws every «Select all» @param {any} c @param {{box: HTMLInputElement, of: PickItem[]}[]} alls */
  const drawAlls = (c, alls) => {
    for (const { box, of } of alls) {
      const can = of.filter(c.free), on = can.filter(i => c.chosen.has(i.id)).length;
      box.disabled = !can.length; box.checked = !!on && on === can.length; box.indeterminate = on > 0 && on < can.length;
    }
  };
  /** Escape, the arrows, and closing by a click or the focus outside @param {HTMLElement} pop @param {HTMLElement} anchor @param {HTMLElement} host @param {string} col @param {() => void} paint @param {() => void} search
   * @returns {() => void} closes it */
  const lifeOf = (pop, anchor, host, col, paint, search) => {
    const outside = (/** @type {EventTarget | null} */ t) => t instanceof Element && !pop.contains(t) && !anchor.contains(t) && !t.closest("dialog");
    const away = (/** @type {Event} */ e) => { if (outside(e.target)) shut(); }, resized = () => { if (anchor.isConnected) place(pop, anchor, host); };
    function shut() {
      pop.remove(); anchor.setAttribute("aria-expanded", "false");
      document.removeEventListener("pointerdown", away, true); removeEventListener("mzlab-libs", search); removeEventListener("resize", resized); host.removeEventListener("flow:changed", paint);
    }
    pop.addEventListener("focusout", (/** @type {FocusEvent} */ e) => { if (outside(e.relatedTarget)) shut(); });
    pop.addEventListener("keydown", (/** @type {KeyboardEvent} */ e) => {
      if (e.key === "Escape") { e.stopPropagation(); shut(); /** @type {HTMLElement | null} */ (anchor.isConnected ? anchor : host.querySelector(`[data-add="${col}"]`))?.focus({ preventScroll: true }); return; }
      if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
      const all = /** @type {HTMLElement[]} */ ([...pop.querySelectorAll("input[type=checkbox]:not(:disabled),summary")]).filter(n => n.getClientRects().length), at = all.indexOf(/** @type {HTMLElement} */ (document.activeElement));
      e.preventDefault(); all[(at + (e.key === "ArrowDown" ? 1 : -1) + all.length) % all.length].focus();
    });
    document.addEventListener("pointerdown", away, true); addEventListener("mzlab-libs", search); addEventListener("resize", resized); host.addEventListener("flow:changed", paint);
    return shut;
  };

  /** opens the menu @param {any} S @param {string} col the column (F.COLUMNS) @param {HTMLElement} anchor @param {HTMLElement} host
   * @param {{go: (fn: () => void) => void, shows: (key: string) => void, say: (text: string, undo: (() => void) | null) => void}} ui */
  F.pick = (S, col, anchor, host, ui) => {
    const { el } = F, { main, more } = F.pickItems(S, col), items = [...main, ...more], c = choice(S, items, (S.picks || {})[col] || []);
    if (S.picks) delete S.picks[col];
    host.querySelectorAll(".flx-pop,.flx-pick").forEach(n => n.remove());

    /** @type {PickRow[]} */ const rows = [];
    const rowOf = (/** @type {PickItem} */ item) => {
      const id = "flx-pick-" + item.id.replace(/\W/g, "-"), line = el("small", { id }), give = el("div", { class: "flx-pick-give" });
      const box = el("input", { type: "checkbox", "data-pick": item.id, "aria-labelledby": id + "-t", "aria-describedby": id, onclick: (/** @type {Event} */ e) => { if (box.getAttribute("aria-disabled")) e.preventDefault(); }, onchange: () => { c.tick(item, box.checked); paint(); } });
      const row = el("div", { class: "flx-pick-row" }, el("label", {}, box, el("span", {}, el("span", { class: "flx-pick-t", id: id + "-t", text: item.name }), line)), give);
      rows.push({ item, box, row, line, give });
      return row;
    };
    /** @type {{box: HTMLInputElement, of: PickItem[]}[]} */ const alls = [];
    const allOf = (/** @type {PickItem[]} */ of) => {
      if (of.length < 2) return null;
      const box = el("input", { type: "checkbox", onchange: () => { for (const i of of) if (c.free(i)) c.tick(i, box.checked); paint(); } });
      alls.push({ box, of });
      return el("label", { class: "flx-pick-all" }, box, el("span", { text: "Select all" }));
    };

    const note = el("p", { role: "status" }), addText = el("span"), add = el("button", { type: "submit", class: "fl-b" }, addText);
    const list = el("div", { class: "flx-pick-list" }, allOf(main), ...main.map(rowOf));
    if (more.length) list.append(el("details", { open: more.some(i => c.chosen.has(i.id)) }, el("summary", { text: `More steps (${more.length})` }), allOf(more), ...more.map(rowOf)));
    const pop = el("div", { class: "flx-pick", role: "dialog", "aria-label": "Add steps: " + I18N.t(F.COLUMNS.find((/** @type {string[]} */ c) => c[0] === col)[1]) },
      el("form", { onsubmit: (/** @type {Event} */ e) => { e.preventDefault(); void addAll(); } }, list, el("div", { class: "flx-pick-foot" }, note, add)));

    /** the molecule is set in its card: the ticks wait there */
    function molecule() {
      S.picks = { ...(S.picks || {}), [col]: [...c.chosen] };
      let input = S.plan.inputs.find((/** @type {any} */ f) => f.type === "structure" && !F.held(S, f.name)); shut();
      if (!input) ui.go(() => { input = F.addInput(S.plan, "structure"); });
      ui.shows("file:" + input.name); ui.say("Set the molecule, then add the steps.", null);
    }
    /** the files chosen for a missing thing: its item is ticked @param {PickItem} item @param {string} key @param {any[]} files */
    function got(item, key, files) { c.given[key] = files; if (c.free(item)) c.tick(item, true); paint(); const r = rows.find(x => x.item === item); if (r) r.box.focus(); }
    /** draws the state of every row, of «Select all» and of the button */
    const paint = () => {
      for (const i of c.picked()) if (c.ready(i).why) c.chosen.delete(i.id);
      drawRows(S, c, rows, (item, need) => givers(need, molecule, files => got(item, need.key, files))); drawAlls(c, alls);
      const order = F.ready(S, c.stepsOf(), c.options()).order, mine = new Set(c.stepsOf()), extra = order.filter((/** @type {string} */ id) => !mine.has(id));
      addText.textContent = order.length ? `Add ${order.length} step${order.length === 1 ? "" : "s"}` : "Add steps"; add.disabled = !order.length;
      const text = extra.length ? `Also adds ${extra.map((/** @type {string} */ id) => `“${F.nameOf(id)[0]}”`).join(", ")}.` : ""; if (note.textContent !== text) note.textContent = text;
    };

    /** adds the ticked steps: one change of the plan, so one Undo takes them all away */
    const addAll = async () => {
      const ids = c.stepsOf(), opt = c.options(); if (!ids.length || add.disabled) return;
      add.disabled = true;
      const samples = F.samplesReady ? await F.samplesReady().catch(() => null) : null;
      /** @type {any[]} */ let made = [];
      shut(); ui.go(() => { made = F.addMany(S, ids, { ...opt, samples }); });
      if (!made.length) return ui.say("The steps could not be added.", null);
      ui.shows(made[made.length - 1].id);
      ui.say(made.length === 1 ? `Added ${F.nameOf(made[0].step.split("@")[0])[0]}.` : `Added ${made.length} steps.`, S.undo);
    };

    const search = () => look(S, c, items, () => { if (pop.isConnected) paint(); });
    anchor.setAttribute("aria-haspopup", "dialog"); anchor.setAttribute("aria-expanded", "true");
    host.append(pop); search(); place(pop, anchor, host);
    const shut = lifeOf(pop, anchor, host, col, paint, search);
    /** @type {HTMLElement | null} */ (pop.querySelector("input[type=checkbox]:not(:disabled)"))?.focus({ preventScroll: true });
  };
})();
