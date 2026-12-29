// @ts-check
// Flow (administrator mode): two tools of the assistant on the last run. `series_qc` gives the quality of the series file by file (`series-qc/1`) with the plots that show it;
// `methods_text` gives the facts of the run, or checks a methods text against them and shows it with a Save button. Every number is of the engine (`mzlab-cli table qc --series`,
// `flow report --facts`, `--check`): a text with a number the run does not have is refused, never shown as good. Loaded before flow-llm-results.js. English only.
(() => {
  "use strict";
  const G = /** @type {any} */ (globalThis), F = /** @type {any} */ (globalThis).FLOW, enc = new TextEncoder();
  const bad = (/** @type {string} */ key, /** @type {any} */ params) => ({ ok: false, content: { error_key: key, params: params || {} } });

  /** files in one buffer, as `zip::unpack` of the app reads them: u16 name length, u32 size, name, bytes @param {[string, Uint8Array][]} files */
  const pack = files => new Blob(files.flatMap(([name, bytes]) => {
    const n = enc.encode(name), head = new DataView(new ArrayBuffer(6));
    head.setUint16(0, n.length, true); head.setUint32(2, bytes.length, true);
    return /** @type {any[]} */ ([head, n, bytes]);
  })).arrayBuffer().then(b => new Uint8Array(b));

  /** the engine on the record of the run: the native route in the app, the `flowtab` module on the site @param {"facts" | "check"} op @param {string} run @param {string} samples @param {string} written @returns {Promise<string>} */
  const methods = async (op, run, samples, written) => {
    if (G.MZLAB_DESKTOP) return new TextDecoder().decode(await F.desktopRaw("flow/methods?op=" + op, await pack([["report.json", enc.encode(run)], ["samples.json", enc.encode(samples)], ["text.md", enc.encode(written)]])));
    const p = await F.runners.web.kit.getPool(), m = { run: enc.encode(run), samples: enc.encode(samples), written };
    return op === "facts" ? p.ident("flowtab", "flow_methods_facts", m) : p.ident("flowtab", "flow_methods_check", m);
  };

  /** the methods text in the conversation, with its file to save @param {string} text */
  const card = text => {
    const { el, btn } = F;
    const save = btn("export", "Save methods text", () => {
      const url = URL.createObjectURL(new Blob([text], { type: "text/markdown" }));
      el("a", { href: url, download: "methods.md" }).click(); setTimeout(() => URL.revokeObjectURL(url), 1000);
    }, "Save .md");
    return el("div", { class: "flx-llm-card", role: "group", "aria-label": "Methods text" }, el("strong", { text: "Methods text" }),
      el("span", { text: "Each number is in the record of the run. Check that each one stands beside the right parameter." }), el("pre", { text, tabindex: "0", "aria-label": "Methods text" }), el("div", { class: "row" }, save));
  };

  /** what `ui_show` opens for the parts of a `series-qc/1`: the row of the standard and the rows as intense in the blank @param {string} table @param {any} q */
  const plots = (table, q) => {
    const row = (/** @type {number} */ id) => ({ show: "show_row", args: { table, row: id } });
    return { ...(q.control ? { control: row(q.control.id) } : {}), blanks: q.blanks.rows.slice(0, 3).map(row) };
  };

  /** the two tools; `m` gives the helpers of flow-llm-results.js (`lastTable`, `hasRow`, `session`, `none`) and `ctx.put` a card in the conversation @param {any} ctx @param {any} m */
  F.llmQuality = (ctx, m) => ({
    series_qc: async (/** @type {any} */ a) => {
      const last = await m.lastTable(); if (!last) return m.none();
      const own = a.control !== undefined;
      if (own && !(await ctx.rows())) return bad("err.llm.rows.consent");
      if (own && !(await m.hasRow(last.item, a.control))) return bad("err.llm.show.row", { row: a.control, table: last.id });
      const q = await (await m.session(last.item)).t.seriesQc({ control: a.control, control_change: a.control_change });
      return { ok: true, content: { instance: last.id, ...q, show: plots(last.id, q) } };
    },
    methods_text: async (/** @type {any} */ a) => {
      const item = await F.lastRunReport().catch(() => null), run = item && await item.text();
      if (!run) return bad("err.llm.result.none");
      const last = await m.lastTable(), samples = last ? (await m.session(last.item)).t.samples : "";
      const text = String(a.text || "").trim();
      if (!text) return { ok: true, content: { facts: await methods("facts", run, samples, "") } };
      const c = JSON.parse(await methods("check", run, samples, text));
      if (!c.ok) return bad("err.methods.numbers", { count: c.unknown_total, first: c.unknown[0].value, unknown: c.unknown });
      ctx.put(card(text));
      return { ok: true, content: { shown: true, numbers: c.numbers } };
    },
  });
})();
