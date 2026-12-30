// @ts-check
// Flow (administrator mode): the spectral libraries for the assistant. `library_list` says which packages the rule of the program picks for the open files (`lib-default/1`) and what is
// installed; `library_download` gets packages with a card that shows size, licence, caution and progress, and can be stopped; `library_use` gives the installed ones to a match step, as the
// button «Use installed libraries» does. Files without MS2: nothing is downloaded. Loaded before flow-llm-tools.js is used. English only.
(() => {
  "use strict";
  const G = /** @type {any} */ (globalThis), F = /** @type {any} */ (globalThis).FLOW;
  const bad = (/** @type {string} */ key, /** @type {any} */ params) => ({ ok: false, content: { error_key: key, params: params || {} } });
  const good = (/** @type {any} */ content) => ({ ok: true, content });
  const mb = (/** @type {number} */ n) => (n > 0 ? Math.max(0.1, Math.round(n / 1e5) / 10) : 0);
  const mode = (/** @type {number} */ p) => (p === 1 ? "pos" : p === -1 ? "neg" : "both");
  const CAUTION = "With this library more of the best candidates are wrong: check each name.";
  /** the names of the libraries that the user put there: «Hide file names» covers them too (flow-llm.js, `names`) @type {Set<string>} */
  F.llmLibraryNames = new Set();

  /** a text of an error of the libraries, in the words of their window @param {string} key @param {any} params */
  const words = (key, params) => G.I18N.t(key.startsWith("lib.") ? key : "lib.dl.err.io", { detail: key, ...params });
  /** the bytes that a download moves: the compact transport where the package has one @param {any} p */
  const wire = p => (p.transport && p.transport.format === "mzlt/1" ? p.transport.size : p.size);

  /** what the program offers for the open files, once they are read @param {any} ctx */
  const offer = async ctx => {
    const opening = () => typeof S !== "undefined" && /** @type {any} */ (S).opening;
    while (opening() && !ctx.stopped()) await new Promise(r => setTimeout(r, 100));
    const o = await G.LIB.offer(), state = new Map(((o.avail || {}).avail || []).map((/** @type {any} */ a) => [a.id, a.stato]));
    const picked = new Set(o.plan ? o.plan.r.packages.map((/** @type {any} */ p) => p.id) : []), reason = o.plan ? o.plan.r.reason : "";
    const all = o.avail ? o.avail.cat.libraries : [];
    return { ...o, state, all, picked, reason, counts: o.plan && o.plan.counts, serves: !!o.plan && reason !== "no_ms2" && reason !== "no_file" };
  };
  /** @param {any} p a package of the catalogue @param {any} o */
  const line = (p, o) => ({ id: p.id, name: p.name, ion_mode: mode(p.polarity), download_mb: mb(wire(p)), state: o.state.get(p.id) || "new", ...(p.caution ? { caution: CAUTION } : {}) });

  /** the installed libraries: a package by its name in the catalogue, a file of the user by its own @param {any} o */
  const here = o => o.installed.map((/** @type {any} */ l) => {
    if (!l.catalogName) F.llmLibraryNames.add(l.name);
    return { name: l.catalogName || l.name, ...(l.versione || l.version ? { version: l.versione || l.version } : {}), size_mb: mb(l.size), ...(l.catalogName ? {} : { own_file: true }), ...(l.holds && l.holds.caution ? { caution: CAUTION } : {}) };
  });

  const list = async (/** @type {any} */ ctx) => {
    const o = await offer(ctx), told = o.all.filter((/** @type {any} */ p) => o.serves && o.picked.has(p.id));
    return good({
      ...(o.counts ? { ms2_scans: { pos: o.counts.pos, neg: o.counts.neg, unknown: o.counts.unknown }, reason: o.reason } : {}),
      ...(o.error ? { no_catalog: words(o.error.key, o.error.params) } : {}), ...(o.plan && !o.serves ? { no_ms2: F.message({ key: "err.llm.lib.ms2", params: { files: o.counts.files } }) } : {}),
      recommended: told.map((/** @type {any} */ p) => ({ ...line(p, o), spectra: p.spectra, description: p.description, license: p.license })),
      others: o.all.filter((/** @type {any} */ p) => !told.includes(p)).map((/** @type {any} */ p) => line(p, o)), installed: here(o),
    });
  };

  /** the card of a download: what comes, with size, licence and caution, the progress and Stop @param {any[]} todo @param {() => void} stop */
  const card = (todo, stop) => {
    const { el, btn } = F, say = el("span", { role: "status", text: "Starting…" }), bar = /** @type {HTMLProgressElement} */ (el("progress", { max: "1", value: "0", style: "width:100%", "aria-label": "Download of the libraries" }));
    const total = todo.reduce((n, p) => n + wire(p), 0), b = btn("stop", "Stop library download", stop, "Stop download"); b.style.alignSelf = "start";
    const box = el("div", { class: "flx-llm-card", role: "group", "aria-label": "Library download" }, el("strong", { text: `Library download, ${mb(total)} MB` }),
      el("ul", {}, ...todo.map(p => el("li", {}, el("span", { text: `${p.name}, ${mb(wire(p))} MB` }), el("br"), el("small", { text: p.license }), ...(p.caution ? [el("br"), el("small", { text: CAUTION })] : [])))), bar, say, b);
    return {
      box,
      show: (/** @type {any} */ m) => {
        const k = todo.findIndex(p => p.id === m.id); if (k < 0 || !m.total) return;
        bar.value = (todo.slice(0, k).reduce((n, p) => n + wire(p), 0) + (m.bytes / m.total) * wire(todo[k])) / total;
        const text = `${todo[k].name}: ${m.phase ? "preparing" : "downloading"} (${k + 1} of ${todo.length})`;
        if (say.textContent !== text) say.textContent = text;      // read aloud once for each library, not for each piece
      },
      end: (/** @type {string} */ text) => { if (box.contains(document.activeElement)) { box.tabIndex = -1; box.focus({ preventScroll: true }); } bar.remove(); b.remove(); say.textContent = text; },
    };
  };

  const download = async (/** @type {any} */ ctx, /** @type {any} */ a) => {
    const o = await offer(ctx);
    if (o.error) return bad("err.llm.lib.download", { why: words(o.error.key, o.error.params) });
    if (!o.serves) return bad("err.llm.lib.ms2", { files: o.counts.files });
    const ids = [...new Set(a.ids && a.ids.length ? a.ids : o.picked)], unknown = ids.filter(id => !o.all.some((/** @type {any} */ p) => p.id === id));
    if (unknown.length) return bad("err.llm.tool.args", { field: "ids", unknown });
    const own = ids.find(id => o.state.get(id) === "local");
    if (own) return bad("err.llm.lib.own", { id: own });
    const todo = o.all.filter((/** @type {any} */ p) => ids.includes(p.id) && o.state.get(p.id) !== "installed"), had = ids.filter(id => o.state.get(id) === "installed");
    if (!todo.length) return good({ downloaded: [], already_installed: had });
    const ab = new AbortController(), c = card(todo, () => ab.abort()), watch = setInterval(() => { if (ctx.stopped()) ab.abort(); }, 200);
    ctx.put(c.box);
    /** @type {any} */ let r;
    try { r = await G.LIB.take(todo.map((/** @type {any} */ p) => p.id), { show: c.show, signal: ab.signal }); }
    catch (e) { const x = /** @type {any} */ (e); r = { done: [], failed: [{ id: "", key: x && x.key || "lib.dl.err.io", params: x && x.params || { detail: String(x && x.message || x) } }] }; }
    finally { clearInterval(watch); }
    const name = (/** @type {string} */ id) => (todo.find((/** @type {any} */ p) => p.id === id) || { name: id }).name, why = r.failed.map((/** @type {any} */ f) => [name(f.id), words(f.key, f.params)].filter(Boolean).join(": "));
    c.end([r.done.length ? `Installed: ${r.done.map(name).join(", ")}.` : "No library was installed.", ...why].join(" "));
    if (why.length) return { ok: false, content: { ...bad("err.llm.lib.download", { why: why.join(" "), downloaded: r.done }).content, shown: true } };
    return good({ downloaded: r.done, already_installed: had });
  };

  const use = async (/** @type {any} */ ctx, /** @type {any} */ a) => {
    const P = ctx.S, inst = F.instanceOf(P.plan, a.instance), step = inst && P.reg.byId.get(String(inst.step).split("@")[0]);
    const reads = P.plan.steps.filter((/** @type {any} */ i) => /^(spectra|table)\.match(@|$)/.test(i.step)).map((/** @type {any} */ i) => i.id);
    if (!step || !reads.includes(a.instance)) return bad("err.llm.tool.args", { field: "instance", instances: reads });
    let pol = a.ion_mode;
    if (!pol) {
      const n = await G.LIB.counts();
      if (!n.pos === !n.neg) return bad("err.llm.tool.args", { field: "ion_mode", ms2_scans: { pos: n.pos, neg: n.neg } });
      pol = n.pos ? "pos" : "neg";
    }
    const before = P.history.length, doc = await F.installedSet(P, inst, step, pol);
    P.refresh(null);
    if (P.history.length > before) ctx.edited(`Libraries of ${inst.id}`);
    if (doc.none || !doc.libraries.length) return bad("err.llm.lib.none", { ion_mode: pol });
    for (const n of [...doc.libraries.map((/** @type {any} */ l) => l.name), ...(doc.left_out || [])]) F.llmLibraryNames.add(n);
    return good({ instance: inst.id, ion_mode: pol, libraries: doc.libraries.map((/** @type {any} */ l) => ({ name: l.name, version: l.version })), ...(doc.left_out ? { left_out: doc.left_out } : {}),
      problems: F.validate(P.plan, P.reg).filter((/** @type {any} */ p) => p.instance === inst.id).map((/** @type {any} */ p) => ({ error_key: p.key, port: p.port || "", params: p.params || {} })) });
  };

  /** @param {any} ctx the page of flow-llm-tools.js, with `put(card)`, `stopped()` and `edited(label)` */
  F.llmLibraries = ctx => /** @type {Record<string, (a: any) => any>} */ ({ library_list: () => list(ctx), library_download: a => download(ctx, a), library_use: a => use(ctx, a) });
})();
