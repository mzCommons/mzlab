// @ts-check
// Flow (administrator mode): the assistant uses the program. `ui_state` says as text what is on screen, `ui_commands` lists what can be done, `ui_run` does one thing. Nothing is listed here:
// the commands are those of the bar and of Search (BARRA.commands), the panel actions those of the menus (AZIONI), the views the buttons of the header; a new one is there by itself, with its
// own reason when it cannot work. A command that deletes for good or sends data says so in its registry (`asks`): then the user is asked. Loaded with flow-llm-tools.js. English only.
(() => {
  "use strict";
  const F = /** @type {any} */ (globalThis).FLOW, G = /** @type {any} */ (globalThis);
  const bad = (/** @type {string} */ key, /** @type {any} */ params) => ({ ok: false, content: { error_key: key, params: params || {} } });
  const good = (/** @type {any} */ content) => ({ ok: true, content });
  /** how long a command may take before the answer says what is there so far, in ms */
  const WAIT = 8000;
  /** the most files, panels and characters of a name in the state: it must stay short, it goes with every command */
  const FILES = 12, PANELS = 10, NAME = 60;
  // E, S, BARRA, AZIONI, HISTORY are `const` of the page's scripts: in scope here, but not properties of window
  const app = () => (typeof E === "undefined" ? { files: [], panels: [], active: null, cur: -1 } : /** @type {any} */ (E));
  const page = () => (typeof S === "undefined" ? {} : /** @type {any} */ (S));
  const plain = (/** @type {any} */ t) => String(t ?? "").replace(/<[^>]*>/g, "").replace(/&#?\w+;/g, " ").replace(/\s+/g, " ").trim().slice(0, NAME);
  /** a hook of a registry that may throw outside its own place @template T @param {() => T} fn @param {T} no @returns {T} */
  const safe = (fn, no) => { try { return fn(); } catch (_) { return no; } };
  const nums = (/** @type {any} */ z) => (Array.isArray(z) && z.length === 2 && z.every(Number.isFinite) ? z.map(v => +(+v).toPrecision(6)) : undefined);
  /** the modal window that is open, the newest; a dialog that is a part of its page is not one @returns {HTMLDialogElement | undefined} */
  const windowOpen = () => [.../** @type {NodeListOf<HTMLDialogElement>} */ (document.querySelectorAll("dialog[open]:not([data-page])"))].filter(d => d.matches(":modal")).pop();
  const titleOf = (/** @type {Element} */ d) => plain(d.getAttribute("aria-label") || (d.getAttribute("aria-labelledby") ? document.getElementById(d.getAttribute("aria-labelledby") || "") : d.querySelector("h1,h2,h3"))?.textContent) || "window";

  const panelState = (/** @type {any} */ p) => ({ id: p.id, type: p.type, title: plain(safe(() => ptitle(p.title), p.title)), ...(p === app().active ? { active: true } : {}), ...(nums(p.zoom) ? { zoom: nums(p.zoom) } : {}) });
  /** what is on screen, short; the machine hides the names (names.rs) @param {any} ctx */
  const state = ctx => {
    const A = app(), by = new Map();
    // a file with two kinds of scan is two entries of the list: one line here
    for (const f of A.files) if (!f.gone) { const n = String(f.file).split("#")[0]; by.set(n, by.get(n) || !!f.vis); }
    const names = [...by.keys()], cur = A.files[A.cur], w = windowOpen(), M = G.FEATMAP, P = ctx.S.plan || {};
    const row = M && safe(() => M.alive(), false) ? safe(() => M.openId(), null) : null;
    const side = typeof BARRA === "undefined" ? null : safe(() => (BARRA.isOpen() ? BARRA.curTab : null), null);
    const job = ctx.runs.running ? { flow_run: ctx.runs.states } : page().opening ? "opening files" : null;
    return {
      view: page().view || "flow",
      files: { open: names.length, names: names.slice(0, FILES), ...(cur && !cur.gone ? { current: String(cur.file).split("#")[0] } : {}), ...(names.some(n => !by.get(n)) ? { unticked: names.filter(n => !by.get(n)).slice(0, FILES) } : {}) },
      panels: A.panels.slice(0, PANELS).map(panelState), ...(A.panels.length > PANELS ? { more_panels: A.panels.length - PANELS } : {}),
      flow: { steps: (P.steps || []).length, problems: (ctx.S.problems || []).length },
      ...(side ? { side_panel: side } : {}), ...(row != null ? { selected_row: row } : {}), ...(w ? { window: titleOf(w) } : {}), ...(job ? { job } : {}),
    };
  };

  /** one thing that can be done: `off` = why not now, `hidden` = it does not belong to what is on screen @typedef {{id: string, name: string, off?: string, hidden?: boolean, asks?: string, run: () => any}} Item */
  const NOTHING = "nothing to act on now";
  /** @returns {Item[]} */
  const views = () => /** @type {HTMLElement[]} */ ([...document.querySelectorAll("#nav button[data-v]")]).filter(b => !b.hidden).map(b => ({ id: "view." + b.dataset.v, name: "Go to " + plain(b.textContent), run: () => G.setView(b.dataset.v) }));
  /** the commands of the program: the bar, Search and the actions of no panel @returns {Item[]} */
  const commands = () => {
    const out = views(), w = windowOpen(), seen = new Set();
    if (w) out.push({ id: "window.close", name: "Close window: " + titleOf(w), run: () => (typeof CLOSABLE === "undefined" ? w.close() : CLOSABLE.closeDialog(w)) });
    if (typeof BARRA !== "undefined") for (const c of BARRA.commands) {
      if (!c.run || c.items || c.id === "search") continue;
      if (c.azione) seen.add(c.azione);
      out.push({ id: c.id, name: plain(BARRA.name(c)), hidden: !safe(() => BARRA.visible(c, true), false), off: safe(() => BARRA.why(c), ""), asks: c.asks || (c.link ? "send" : ""), run: c.run });
    }
    const c = { view: page().view || "data", p: app().active };
    if (typeof AZIONI !== "undefined") for (const a of AZIONI.actions) {
      if (!a.run || !(a.id.startsWith("app.") || a.views.includes("data")) || seen.has(a.id) || a.id === "app.esc" || out.some(o => o.id === a.id)) continue;
      out.push({ ...one(a, c), hidden: !safe(() => AZIONI.shown(a, c), false) });
    }
    return out;
  };
  /** an action of a registry in the context `c` @param {any} a @param {any} c @returns {Item} */
  const one = (a, c) => {
    const why = safe(() => AZIONI.why(a, c), "") || "", now = safe(() => AZIONI.ready(a, c), false) && !safe(() => !!(a.gone && a.gone(c)) || !!(a.dis && a.dis(c)), false);
    return { id: a.id, name: plain(safe(() => (a.name ? a.name(c) : a.id), a.id)) || a.id, off: plain(why) || (now ? "" : NOTHING), asks: a.asks || "", run: () => AZIONI.run(a.id, c) };
  };
  /** the actions of a panel, as its menus and its bar have them; an entry with rows or a submenu is one item per row, `id/name of the row` @param {any} p @param {number | undefined} at @returns {Item[]} */
  const actions = (p, at) => {
    const base = /** @type {any} */ (AZIONI.chartContext(p, null)), out = /** @type {Item[]} */ ([]);
    if (at !== undefined && base.a && base.a.X) {
      base.x = at; base.px = base.a.X(at);
      if (p.type === "spec") { const m = typeof specPick === "function" ? specPick(p, base.px, base.py) : at; base.m = m ?? at; base.has = m != null; base.lab = base.m.toFixed(typeof mzd === "function" ? mzd(p, p.level) : 2); }
      else if (typeof nearestFile === "function") base.k = nearestFile(p, at);
    }
    for (const a of AZIONI.actions) {
      if (a.group === "disp" || a.id.startsWith("app.") || a.tag === "select" || a.id === "pbar.focus" || !safe(() => AZIONI.shown(a, base), false)) continue;
      // the bar gives its actions the button and the event: a menu opens beside it
      const b = AZIONI.btn && a.bid ? AZIONI.btn(p, a.bid) : null, c = a.barra ? { ...base, b: b || p.el, e: { currentTarget: b || p.el, target: b || p.el, preventDefault() {}, stopPropagation() {}, shiftKey: false, kbd: true, detail: 0 } } : base;
      const it = one(a, c), many = a.rows ? safe(() => a.rows(c), []) : a.submenu ? safe(() => a.submenu(c), []) : null;
      if (!many) { if (a.run) out.push(it); continue; }
      for (const r of many) {
        const name = plain(r.name || r.label), run = r.run || r.fn;
        if (r !== "-" && name && run && !r.info) out.push({ id: `${a.id}/${name}`, name: a.submenu ? `${it.name}: ${name}` : name, off: it.off || (r.dim || r.off ? plain(r.tip) || NOTHING : ""), asks: r.asks || a.asks || "", run });
      }
    }
    return out;
  };
  /** @param {any} a the arguments of a call @returns {Promise<{list: Item[], p?: any} | {no: any}>} */
  const items = async a => {
    if (a.panel === undefined) return { list: commands() };
    const p = app().panels.find((/** @type {any} */ q) => q.id === a.panel);
    if (!p) return { no: bad("err.llm.ui.panel", { panel: a.panel, panels: app().panels.map((/** @type {any} */ q) => q.id) }) };
    if (page().view !== "data") return { no: bad("err.llm.ui.off", { id: a.id || "panel", why: "the panels are in the Data view: run view.data first" }) };
    if (!G.PANELMENU && typeof loadScript === "function") await loadScript("panel-menu.js");
    return { list: actions(p, a.at), p };
  };

  /** the last step of the undo of the Data view, by its number (history.js, arrange.js) */
  const steps = () => (typeof HISTORY === "undefined" || !HISTORY ? [] : HISTORY.stack.v);
  const last = () => Math.max(0, ...steps().slice(-1).map((/** @type {any} */ e) => e.n), G.ARRANGE ? G.ARRANGE.last() : 0);
  /** the steps recorded after `n` become one, so one undo takes the command back; null when it recorded none @param {number} n @returns {{can: () => boolean, undo: () => void} | null} */
  const undoOf = n => {
    const mine = steps().filter((/** @type {any} */ e) => e.n > n), top = last();
    if (top <= n) return null;
    if (mine.length > 1) for (const e of mine) e.g = "assistant" + n;
    return { can: () => last() === top, undo: () => HISTORY.undo() };
  };
  const settled = async () => {
    const t0 = performance.now(), busy = () => page().opening || app().panels.some((/** @type {any} */ p) => p.el && !p._a && p.el.offsetParent);
    await new Promise(r => setTimeout(r, 60));
    while (busy() && performance.now() - t0 < WAIT) await new Promise(r => setTimeout(r, 60));
  };

  /** the line that follows the user to another view while the assistant works there (the conversation is on the Flow page): what it does, Stop, and the way back to the chat
   * @param {{stop: () => void, open: () => void, running: () => boolean}} act */
  F.llmAway = act => {
    const { el, btn } = F, text = el("span", { role: "status", "aria-live": "polite" });
    const stop = btn("stop", "Stop assistant", () => act.stop(), "Stop"), open = btn("chat", "Open chat with assistant", () => { G.setView("flow"); act.open(); }, "Open chat");
    const bar = el("div", { class: "flx-llm-away", id: "flx-llm-away", role: "group", "aria-label": "Assistant", hidden: true }, text, stop, open);
    document.body.append(bar);
    let fresh = false;
    const sync = () => { const on = act.running(); if (page().view === "flow") fresh = false; bar.hidden = page().view === "flow" || !(on || fresh); stop.hidden = !on; };
    document.addEventListener("tpview", () => setTimeout(sync, 0));
    return { say: (/** @type {string} */ t) => { text.textContent = t; fresh = true; sync(); }, sync, remove: () => bar.remove() };
  };
  /** the chat in front for a card that waits for the user; the answer brings back the view of before @template T @param {() => Promise<T>} card @returns {Promise<T>} */
  F.llmFront = async card => {
    const was = page().view;
    if (was && was !== "flow") G.setView("flow");
    try { return await card(); } finally { if (was && was !== "flow" && page().view === "flow") { G.setView(was); await settled(); } }
  };

  /** a command in the words of its button or menu @param {string} id @param {number} [panel] @returns {string} */
  F.llmCommandName = (id, panel) => {
    const p = panel === undefined ? null : app().panels.find((/** @type {any} */ q) => q.id === panel);
    return safe(() => (p ? actions(p, undefined) : commands()).find(i => i.id === id)?.name, "") || id;
  };
  /** @param {(...a: any[]) => Promise<any>} f a card of the chat @returns {(...a: any[]) => Promise<any>} the same, with the chat in front */
  F.llmInFront = f => (...a) => F.llmFront(() => f(...a));
  /** the question before a command that its registry marks: it deletes for good, or it sends data to another site @param {(...a: any[]) => Promise<string>} card */
  F.llmMay = card => async (/** @type {string} */ name, /** @type {string} */ kind) => {
    const why = kind === "send" ? "It opens or sends something to a site outside mzLab." : "It cannot be undone.";
    return (await F.llmFront(() => card(`Allow «${name}»?`, [why], [{ label: "Allow action", name: "Allow", icon: "ok" }, { label: "Deny action", name: "Deny", icon: "x" }]))) === "Allow";
  };

  /** @param {any} ctx the page of flow-llm-tools.js, with `confirm(name, kind)` and `did(name, undo)` */
  F.llmUi = ctx => /** @type {Record<string, (a: any) => any>} */ ({
    ui_state: () => good(state(ctx)),
    ui_commands: async a => {
      const r = await items(a); if ("no" in r) return r.no;
      const on = r.list.filter(i => !i.hidden && !i.off), off = r.list.filter(i => !i.hidden && i.off), far = r.list.filter(i => i.hidden), why = /** @type {Record<string, string[]>} */ ({});
      for (const i of off) (why[/** @type {string} */ (i.off)] ||= []).push(i.id);
      return good({ ready: Object.fromEntries(on.map(i => [i.id, i.name])), not_now: why, ...(far.length ? { not_in_this_view: far.map(i => i.id) } : {}) });
    },
    ui_run: async a => {
      const r = await items(a); if ("no" in r) return r.no;
      const i = r.list.find(x => x.id === a.id), w = windowOpen();
      if (!i) return bad("err.llm.ui.unknown", { id: a.id });
      if (w && i.id !== "window.close") return bad("err.llm.ui.window", { window: titleOf(w) });
      if (i.hidden || i.off) return bad("err.llm.ui.off", { id: i.id, why: i.off || (page().view === "data" ? NOTHING : "not in this view: run view.data first") });
      if (i.asks && !(await ctx.confirm(i.name, i.asks))) return bad("err.llm.tool.declined", {});
      if (ctx.stopped()) return bad("err.llm.aborted", {});
      const n = last(), note = document.getElementById("qnote"), said = note && !note.hidden ? note.textContent : "";
      if (r.p && typeof setActive === "function") setActive(r.p);
      await Promise.race([Promise.resolve(i.run()), new Promise(ok => setTimeout(ok, WAIT))]);
      await settled();
      ctx.did(i.name, undoOf(n));
      const q = document.getElementById("qnote"), says = q && !q.hidden && q.textContent !== said ? plain(q.textContent) : "";
      return good({ ran: i.id, ...(says ? { program_says: says } : {}), state: state(ctx) });
    },
  });
})();
