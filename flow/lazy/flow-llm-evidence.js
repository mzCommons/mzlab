// @ts-check
// Flow (administrator mode): the evidence of the rows for the assistant. `row_evidence` gives what mzLab knows of a row in one short record; `row_shortlist` proposes the rows to look at
// first with a card that keeps every row left out, in groups with the reason, each with «Put back». The join is the engine's (`row-evidence/1`, `mzlab-cli table evidence`): the products of
// the table, the library matches and the formulas of the last run. Nothing is deleted or saved; what the user puts back stays for the session. Loaded before flow-llm-results.js. English only.
(() => {
  "use strict";
  const G = /** @type {any} */ (globalThis), F = /** @type {any} */ (globalThis).FLOW;
  const bad = (/** @type {string} */ key, /** @type {any} */ params) => ({ ok: false, content: { error_key: key, params: params || {} } });
  /** the rows of one answer for the model, the ones of each group it sees, and the ones a group of the card draws before «Show all» */
  const KEPT = 50, FEW = 8, DRAWN = 100;
  /** the steps whose documents are joined, with the key of the request @type {[RegExp, string, string][]} */
  const READS = [[/^table\.match(@|$)/, "candidates", "candidates/1"], [/^formula\.ms[12](@|$)/, "formulas", "formulas/1"]];
  const TITLES = /** @type {Record<string, string>} */ ({
    in_source: "Fragment made in the source", blank: "Present in the blank", dark: "Forms in the dark too", t0: "Present at time 0", no_evidence: "No product, library match or formula",
    formula_far: "Formula far from the parent", same_ion: "Same ion at another time",
  });

  /** a file of the run this browser keeps (`mzlab/flow/<name>`), null when it is not there @param {string} name @returns {Promise<File | null>} */
  const kept = async name => {
    try { let d = await navigator.storage.getDirectory(); for (const s of ["mzlab", "flow"]) d = await d.getDirectoryHandle(s); return await (await d.getFileHandle(name)).getFile(); } catch (_) { return null; }
  };
  /** the text of a step of the last run: the file this browser kept, unless it is older than the table (a run before, with other rows), else the item of the Results @param {any} S @param {string} id @param {File | null} table */
  const textOf = async (S, id, table) => {
    const own = G.MZLAB_DESKTOP ? null : await kept(id + ".json");
    if (own) return table && own.lastModified < table.lastModified ? "" : own.text();
    const item = ((S.results || {})[id] || []).findLast((/** @type {any} */ r) => /\.json$/i.test(r.label || "") && r.text);
    return item ? item.text() : "";
  };
  /** the documents of the plan to join, as the engine takes them @param {any} S */
  const documents = async S => {
    const out = /** @type {any} */ ({ candidates: [], formulas: [] }), table = G.MZLAB_DESKTOP ? null : await kept("series.mzfeat");
    for (const inst of S.plan.steps) {
      const r = READS.find(x => x[0].test(String(inst.step))); if (!r) continue;
      try { const doc = JSON.parse(await textOf(S, inst.id, table)); if (doc.format === r[2]) out[r[1]].push({ name: inst.id, doc }); } catch (_) { /* no such file: the source is not in `sources` */ }
    }
    for (const c of out.candidates) for (const h of [...(c.doc.libraries || []), ...(c.doc.hits || []).map((/** @type {any} */ x) => x.library_file)]) if (h && F.llmLibraryNames) F.llmLibraryNames.add(h);
    return out;
  };

  const place = (/** @type {any} */ r) => `Row ${r.id}, m/z ${r.mz}, ${r.rt} min`;
  /** the detail of a row left out @param {any} r */
  const detail = r => (r.kept_id !== undefined ? `, same ion as row ${r.kept_id}` : r.formula ? `, ${r.formula}` : typeof r.ratio === "number" ? `, ${+(100 * r.ratio).toPrecision(3)} % of the sample` : "");

  /** the card of a shortlist; `move(id, back)` puts a row back, or out again, and draws the new answer @param {any} q @param {(id: number) => Promise<any>} open @param {(id: number, back: boolean) => Promise<any>} move */
  const card = (q, open, move) => {
    const { el } = F, box = el("div", { class: "flx-llm-card", role: "group", "aria-label": "Shortlist" }), say = el("span", { role: "status" });
    const opened = new Set(), whole = new Set();
    /** @param {string} text @param {string} name @param {() => void} act */
    const button = (text, name, act) => { const b = el("button", { type: "button", class: "btn", text, "aria-label": F.ariaName(`${text} ${name}`, text) }); b.addEventListener("click", act); return b; };
    /** a row that cannot be shown says why @param {Promise<any>} p */
    const told = async p => { const r = await p.catch(() => bad("err.llm.tool.failed")); say.textContent = r.ok ? "" : F.message({ key: r.content.error_key, params: r.content.params }); };
    /** @param {any} r @param {string} more @param {boolean} [back] true: it can come back; false: the user put it back */
    const line = (r, more, back) => el("li", {}, el("span", { text: place(r) + more + " " }), button("Show", `row ${r.id}`, () => told(open(r.id))),
      ...(back === undefined ? [] : [" ", button(back ? "Put back" : "Leave out", `row ${r.id}`, async () => {
        const at = [...box.querySelectorAll("button")].indexOf(/** @type {any} */ (document.activeElement));
        try { draw((await move(r.id, back)).shortlist); say.textContent = `Row ${r.id} ${back ? "is back in the shortlist" : "is left out"}.`; }
        catch (e) { const x = /** @type {any} */ (e); say.textContent = F.message({ key: x && x.key || "err.llm.tool.failed", params: x && x.params || {} }); return; }
        const all = box.querySelectorAll("button, summary"), next = /** @type {HTMLElement | undefined} */ (all[Math.min(Math.max(at, 0), all.length - 1)]); if (next) next.focus({ preventScroll: true });
      })]));
    const draw = (/** @type {any} */ s) => {
      const out = s.left_out.reduce((/** @type {number} */ n, /** @type {any} */ g) => n + g.rows.length, 0);
      /** a closed group with its rows @param {string} key @param {string} title @param {any[]} rows @param {(r: any) => any} one */
      const group = (key, title, rows, one) => {
        const d = /** @type {HTMLDetailsElement} */ (el("details", {}, el("summary", { text: `${title}: ${rows.length}` }))), ul = el("ul", {});
        const fill = () => { const part = whole.has(key) ? rows : rows.slice(0, DRAWN); ul.replaceChildren(...part.map(one), ...(part.length < rows.length ? [el("li", {}, button("Show all", title, () => { whole.add(key); fill(); }))] : [])); };
        d.open = opened.has(key); if (d.open) fill();
        d.addEventListener("toggle", () => { if (d.open) { opened.add(key); if (!ul.childElementCount) fill(); } else opened.delete(key); });
        d.append(ul); return d;
      };
      box.replaceChildren(el("strong", { text: `Shortlist: ${s.kept.length} of ${s.considered} rows` }), el("span", { text: `${out} left out, each with its reason. Nothing is deleted.` }),
        group("kept", "In the shortlist", s.kept, r => line(r, [r.library, r.formula].filter(Boolean).map(t => `, ${t}`).join("") + (r.put_back ? `, put back (${TITLES[r.put_back].toLowerCase()})` : ""), r.put_back ? false : undefined)),
        ...s.left_out.map((/** @type {any} */ g) => group(g.reason, TITLES[g.reason] || g.reason, g.rows, r => line(r, detail(r), true))), say);
    };
    opened.add("kept"); draw(q.shortlist);
    return box;
  };

  /** the two tools; `m` gives the helpers of flow-llm-results.js (`lastTable`, `hasRow`, `session`, `none`), `ctx.put` a card in the conversation @param {any} ctx @param {any} m */
  F.llmEvidence = (ctx, m) => {
    /** the rows the user put back, for each table of the session @type {WeakMap<any, Set<number>>} */ const back = new WeakMap();
    /** the last table, its page session and the documents, or the error to give back @param {any[]} ids @param {(last: any, t: any, docs: any) => Promise<any>} f */
    const on = async (ids, f) => {
      const last = await m.lastTable(); if (!last) return m.none();
      if (!(await ctx.rows())) return bad("err.llm.rows.consent");
      for (const id of ids) if (!(await m.hasRow(last.item, id))) return bad("err.llm.show.row", { row: id, table: last.id });
      return f(last, (await m.session(last.item)).t, await documents(ctx.S));
    };
    const show = (/** @type {any} */ last, /** @type {number} */ row) => ({ show: "show_row", args: { table: last.id, row } });
    return {
      row_evidence: (/** @type {any} */ a) => on(a.ids, async (last, t, docs) => {
        const q = await t.evidence({ ids: a.ids, ...docs });
        return { ok: true, content: { instance: last.id, ...q, rows: q.rows.map((/** @type {any} */ r) => ({ ...r, show: show(last, r.id) })) } };
      }),
      row_shortlist: (/** @type {any} */ a) => on([...(a.ids || []), ...(a.keep || [])], async (last, t, docs) => {
        const mine = back.get(t) || new Set(); back.set(t, mine);
        for (const id of a.keep || []) mine.add(id);
        const ask = () => t.evidence({ ids: a.ids || [], shortlist: true, keep: [...mine], ...docs });
        const q = await ask(), s = q.shortlist;
        const page = { S: ctx.S, results: { tableOf: async () => last, hasRow: m.hasRow } };
        ctx.put(card(q, id => F.llmShow(page, show(last, id)), (id, yes) => { if (yes) mine.add(id); else mine.delete(id); return ask(); }));
        const few = (/** @type {any} */ g) => ({ reason: g.reason, count: g.rows.length, rows: g.rows.slice(0, FEW) });
        return { ok: true, content: { instance: last.id, sources: q.sources, shown: true, considered: s.considered, limits: s.limits, kept_count: s.kept.length, kept: s.kept.slice(0, KEPT), left_out: s.left_out.map(few) } };
      }),
    };
  };
})();
