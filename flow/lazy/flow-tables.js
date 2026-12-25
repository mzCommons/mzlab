// @ts-check
// Flow (administrator mode): the column «Feature tables» on the right of the scheme. One button per .mzfeat the plan made: the step and the polarity,
// rows · files, the state and the time. The facts come from Rust (`tables/1`: the page's wasm `table_entry` for the tables of OPFS, the native route `flow/live/tables` for the app, the same
// bytes as `mzlab-cli flow tables`); this file only draws. A button opens the table in the Feature table view; «Open .mzfeat…» opens one from disk.
(() => {
  "use strict";
  const F = /** @type {any} */ (globalThis).FLOW;
  const OPFS = "mzlab/flow/live/", HEAD = 4 << 20;   // HEAD: the same size as `mzlab_feat::tables::HEAD`
  // the texts are plain English like those of every module of the Flow (`flow/` is outside the catalog `lang/`, as tools/controlla_i18n.py lists it)
  const T = {
    ...F.TABLES_TEXT, fail: "The tables could not be listed",   // title, empty, open: flow-shell.js keeps them, for the twin that holds the place of this column
    pick: "Choose .mzfeat file", mark: "Mark as final", marked: "Final table", markLabel: "Mark as final table:", unmarkLabel: "Final table, press to clear mark:", marksay: "Final table set by you:", clearsay: "Final table mark cleared.", pos: "ESI+", neg: "ESI−", ok: "done", cached: "up to date", fromDisk: "from disk",
    n: (/** @type {number} */ k, /** @type {string} */ w) => `${k} ${w}${k === 1 ? "" : "s"}`,
  };
  const I = /** @type {any} */ (globalThis).I18N, CLASSES = /** @type {const} */ (["bell", "rising", "decreasing", "background"]);
  /** the class counts of a table with kinetic columns, as words; they are the `kinetic` of the entry (Rust read them from the meta), nothing is counted here @param {Row} r */
  const classes = r => r.kinetic ? CLASSES.map(k => I.t("flow.card.kc.count", { name: I.t("flow.card.kc." + k), n: /** @type {any} */ (r.kinetic)[k] })).join(" · ") : "";
  const base = (/** @type {any} */ inst) => String(inst.step).split("@")[0];

  /** @typedef {{name: string, title: string, rows: number, files: number, polarity: number, status: string, ms: number, instance: string, final: boolean, kinetic: {bell: number, rising: number, decreasing: number, background: number} | null, load: () => Promise<File>}} Row */

  /** a row from a `tables/1` entry; the title is the step's name when the entry knows its step @param {any} e @param {any} S @param {() => Promise<File>} load @returns {Row} */
  const rowOf = (e, S, load) => {
    const inst = e.instance && S.plan.steps.find((/** @type {any} */ i) => i.id === e.instance);
    return { name: e.name, title: inst ? F.nameOf(base(inst))[0] : String(e.name).replace(/\.mzfeat$/i, ""), rows: e.rows, files: e.files, polarity: e.polarity || 0, status: e.status || "", ms: e.ms || 0, instance: e.instance || "", final: e.final === true, kinetic: e.kinetic || null, load };
  };

  /** the tables of the last run of the app: the native route lists the run folder @param {any} S @returns {Promise<{rows: Row[], skipped: string[]}>} */
  const fromApp = async S => {
    const doc = JSON.parse(await F.desktopPost("flow/live/tables", { final: S.plan.final_table || "" }));
    return { rows: doc.tables.map((/** @type {any} */ e) => rowOf(e, S, () => F.desktopFile(e.name))), skipped: doc.skipped.map((/** @type {any} */ s) => s.name) };
  };

  /** the tables this browser keeps in OPFS for the steps the scheduler finished: the page tells the wasm which step made each one @param {any} S @returns {Promise<{rows: Row[], skipped: string[]}>} */
  const fromBrowser = async S => {
    const R = F.runners.web, x = F.live && F.live.state && F.live.state(), none = { rows: [], skipped: [] };
    if (!R || !R.available() || !x) return none;
    if (!R.kit.poolIfAny()) return none;
    // a step is done or reused only once the pool exists, so there is nothing to list (and no pool to start) before
    const pool = R.kit.poolIfAny(), rows = /** @type {Row[]} */ ([]), skipped = /** @type {string[]} */ ([]);
    for (const inst of S.plan.steps) {
      const key = x.tableKey(inst), node = F.liveView.node(inst.id), path = OPFS + key + ".mzfeat", name = inst.id + ".mzfeat";
      if (!key || !node || (node.state !== "done" && node.state !== "reused") || !(await pool.fs.exists(path))) continue;
      const made = JSON.stringify({ instance: inst.id, step: inst.step, status: node.state === "reused" ? "cached" : "ok", ms: node.ms || 0, warnings: 0, final: S.plan.final_table === inst.id });
      try { rows.push(rowOf(JSON.parse(await pool.tableEntry({ path, name, made })), S, async () => new File([await pool.fs.read(path)], name))); } catch (_) { skipped.push(name); }
    }
    return { rows, skipped };
  };

  /** the bytes the app's route gets of a disk file: the start of it (Rust reads the header and the meta there), as base64 @param {File} f */
  const head = async f => {
    const u = new Uint8Array(await f.slice(0, HEAD).arrayBuffer());
    let t = "";
    for (let i = 0; i < u.length; i += 0x8000) t += String.fromCharCode(...u.subarray(i, i + 0x8000));
    return btoa(t);
  };

  /** the facts of a .mzfeat chosen from disk, the same Rust `entry` as for a table of a run: the app's route reads the head of the file, this browser's wasm reads it in slices; null when no side can answer
   * @param {File} f @param {any} S @returns {Promise<Row | null>} */
  const fromDisk = async (f, S) => {
    const load = async () => f;
    if (F.runners.desktop && F.runners.desktop.available()) return rowOf(JSON.parse(await F.desktopPost("flow/live/table_entry", { name: f.name, size: f.size, head: await head(f) })), S, load);
    const R = F.runners.web;
    if (!R || !R.available()) return null;
    return rowOf(JSON.parse(await (await R.kit.getPool()).tableEntry({ file: f, name: f.name })), S, load);
  };

  /** the column; `refresh()` lists again (after a run, or when the scheduler says a step changed) @param {any} S @returns {{root: HTMLElement, refresh: () => Promise<void>}} */
  F.tablesPanel = S => {
    const { el, btn } = F;
    const list = el("ul", { class: "flx-tabs-list" }), note = el("p", { class: "fl-note", role: "status" });
    const pick = el("input", { type: "file", hidden: true, accept: ".mzfeat", "aria-label": T.pick });
    const root = el("section", { class: "flx-tabs", "aria-label": T.title }, el("h3", { text: T.title }), list, note, pick,
      btn("import", T.pick, () => pick.click(), T.open));
    /** @type {{file: File, row: Row | null, bad: boolean}[]} */ const disk = [];
    /** opens a table in the Feature table view @param {string} name @param {() => Promise<File>} load */
    const open = async (name, load) => {
      try { F.openResult({ type: "table", label: name, file: await load() }); } catch (e) { note.textContent = F.message ? F.message(/** @type {any} */ (e)) : String(e); }
    };
    let said = "";   // what the last mark said: the list is drawn again after it, and the line must stay
    /** sets or clears the final table of the plan; the plan change goes through the shared refresh, so it can be undone and the list is made again @param {Row} r */
    const mark = r => {
      if (r.final) delete S.plan.final_table; else S.plan.final_table = r.instance;
      said = r.final ? T.clearsay : `${T.marksay} ${r.name}`;
      S.refresh(null);
    };
    const fact = (/** @type {Row} */ r) => `${T.n(r.rows, "row")} · ${T.n(r.files, "file")}`;
    let sig = "";
    const draw = (/** @type {Row[]} */ rows, /** @type {string[]} */ skipped) => {
      // the same list again is not drawn again: a button that has the focus keeps it
      const now = JSON.stringify([rows.map(r => [r.name, r.title, r.rows, r.files, r.polarity, r.status, r.ms, r.final, r.kinetic]), skipped, disk.map(d => [d.file.name, d.row && [d.row.rows, d.row.files, d.row.polarity, d.row.kinetic], d.bad])]);
      if (now === sig) return;
      sig = now; list.replaceChildren();
      for (const r of rows) {
        const state = [r.status ? (r.status === "cached" ? T.cached : T.ok) : "", r.ms ? `${(r.ms / 1000).toFixed(1)} s` : ""].filter(Boolean).join(" · ");
        const pol = r.polarity ? " " + (r.polarity > 0 ? T.pos : T.neg) : "";
        // the mark is the chemist's own decision, kept in the plan (`final_table`); Rust reads it back into the entry, this only toggles it
        const toggle = r.instance ? el("button", { type: "button", class: "flx-tab-final", "aria-pressed": String(r.final), "aria-label": F.ariaName(`${r.final ? T.unmarkLabel : T.markLabel} ${r.name}`, r.final ? "* " + T.marked : T.mark), onclick: () => mark(r) }, el("span", { text: r.final ? "* " + T.marked : T.mark })) : null;
        list.append(el("li", { class: r.final ? "is-final" : "" }, el("button", { type: "button", class: "flx-tab", title: `Open ${r.name}: ${fact(r)}${r.kinetic ? ` · ${classes(r)}` : ""}${r.final ? " · " + T.marked : ""}`, onclick: () => open(r.name, r.load) },
          el("strong", { text: (r.final ? "* " : "") + r.title + pol }), el("small", { text: fact(r) }), r.kinetic ? el("small", { class: "flx-tab-kin", text: classes(r) }) : null, state ? el("small", { text: state }) : null), toggle));
      }
      for (const { file: f, row: r } of disk) {
        const pol = r && r.polarity ? " " + (r.polarity > 0 ? T.pos : T.neg) : "", size = `${T.fromDisk} · ${(f.size / 1048576).toFixed(1)} MB`;
        list.append(el("li", {}, el("button", { type: "button", class: "flx-tab", title: `Open ${f.name}: ${r ? fact(r) + " · " + (r.kinetic ? classes(r) + " · " : "") : ""}${T.fromDisk}`, onclick: () => open(f.name, async () => f) },
          el("strong", { text: (r ? r.title : f.name) + pol }), r ? el("small", { text: fact(r) }) : null, r && r.kinetic ? el("small", { class: "flx-tab-kin", text: classes(r) }) : null, el("small", { text: size }))));
      }
      const odd = skipped.concat(disk.filter(d => d.bad).map(d => d.file.name));
      note.textContent = [...odd.map(n => `${n} could not be read as a feature table`), said].filter(Boolean).join(" ") || (list.children.length ? "" : T.empty);
    };
    let asked = 0;
    const refresh = async () => {
      const n = ++asked;
      try {
        const got = await (F.runners.desktop && F.runners.desktop.available() ? fromApp(S) : fromBrowser(S));
        if (n === asked) draw(got.rows, got.skipped);
      } catch (_) { if (n === asked) { draw([], []); note.textContent = T.fail; } }
    };
    pick.addEventListener("change", () => { const f = pick.files && pick.files[0]; if (!f) return; const d = { file: f, row: /** @type {Row | null} */ (null), bad: false }; disk.push(d); pick.value = "";
      // the facts come from Rust; a file the wasm cannot read as a table is named, and still offered to the Feature table view, which says why
      fromDisk(f, S).then(r => { d.row = r; }, () => { d.bad = true; }).then(refresh).then(() => open(f.name, async () => f)); });
    // the scheduler reports every change of a card; a short wait lets a burst of events make one listing
    let due = 0;
    const soon = () => { if (!root.isConnected) { document.removeEventListener("flow:live-view", soon); document.removeEventListener("flow:changed", soon); return; } clearTimeout(due); due = window.setTimeout(refresh, 300); };
    document.addEventListener("flow:live-view", soon); document.addEventListener("flow:changed", soon);
    draw([], []);
    refresh();
    return { root, refresh };
  };
})();
