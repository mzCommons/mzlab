// @ts-check
// Flow (administrator mode): the panel of the assistant, to the right of the canvas. It shows the conversation, the level, the estimated cost, what will be sent, and the cards where the user
// decides (L0 «Apply»/«Discard» of a proposed plan, L1 «Allow»/«Deny», L2 a register of the edits with «Undo»). The loop is llm/llm-agente.js (the state machine is Rust); the tools are flow-llm-tools.js.
// Loaded by flow-shell.js when the assistant is on (profile «research», switched on in the settings, consent given), or after «Try assistant» in the profile «demo» (fixed settings
// of llm/llm-demo.js, two script chips whose sent text is fixed so that a strict recording replays it in any language). English only, but for the chip labels (lang/ keys).
(() => {
  "use strict";
  const F = /** @type {any} */ (globalThis).FLOW;
  const CSS = `
.flx .flx-body.flx-llm-on{grid-template-columns:minmax(0,1fr) 340px var(--llmw,360px)}
.flx .flx-llm{display:flex;flex-direction:column;gap:6px;min-width:0;border:1px solid var(--line);border-radius:8px;background:var(--panel);color:var(--ink);padding:8px;max-height:70vh;position:relative}
.flx .flx-llm[hidden]{display:none}.flx .flx-llm h3{margin:0;font-size:14px}.flx .flx-llm-head{display:flex;flex-wrap:wrap;gap:6px;align-items:center}
.flx .flx-llm-level{border:1px solid var(--accent);color:var(--accent);border-radius:6px;padding:1px 8px;font-weight:600}.flx .flx-llm-cost{color:var(--muted);font-size:12px}
.flx .flx-llm button,.flx .flx-llm summary{min-height:24px;min-width:24px;cursor:pointer}.flx .flx-llm button:focus-visible,.flx .flx-llm summary:focus-visible,.flx .flx-llm textarea:focus-visible,.flx .flx-llm-grip:focus-visible{outline:2px solid var(--accent);outline-offset:2px}
@media (pointer:coarse){.flx .flx-llm button,.flx .flx-llm summary{min-height:40px;min-width:40px}}
.flx .flx-llm-log{flex:1;overflow:auto;display:flex;flex-direction:column;gap:6px;min-height:120px}.flx .flx-llm-msg{border-radius:6px;padding:4px 8px;background:var(--soft);white-space:pre-wrap;overflow-wrap:anywhere}
.flx .flx-llm-msg.me{background:var(--sel);align-self:flex-end}.flx .flx-llm-msg.err{border:1px solid var(--bad);color:var(--bad)}
.flx .flx-llm-card{border:1px solid var(--line);border-left:4px solid var(--accent);border-radius:6px;padding:6px 8px;display:flex;flex-direction:column;gap:4px;background:var(--panel)}
.flx .flx-llm-card.bad{border-left-color:var(--bad)}.flx .flx-llm-card ul{margin:0;padding-left:18px}.flx .flx-llm-card li.add::marker{color:var(--ok)}.flx .flx-llm-card li.remove::marker{color:var(--bad)}
.flx .flx-llm-card fieldset{border:0;margin:0;padding:0;min-width:0}.flx .flx-llm-card legend{padding:0;font-weight:600;overflow-wrap:anywhere}.flx .flx-llm-card label{display:flex;gap:6px;align-items:center;min-height:24px;cursor:pointer;overflow-wrap:anywhere}
@media (pointer:coarse){.flx .flx-llm-card label{min-height:40px}}
.flx .flx-llm-card .row{display:flex;flex-wrap:wrap;gap:6px}.flx .flx-llm-done{opacity:.7}
.flx .flx-llm-reg{margin:0;padding:0;list-style:none;display:flex;flex-direction:column;gap:2px;font-size:12px}.flx .flx-llm-reg li{display:flex;gap:6px;align-items:center;justify-content:space-between}
.flx .flx-llm pre{margin:0;max-height:160px;overflow:auto;font-size:11px;white-space:pre-wrap;overflow-wrap:anywhere;background:var(--soft);padding:4px;border-radius:4px}
.flx .flx-llm textarea{width:100%;min-height:48px;resize:vertical;background:var(--bg);color:var(--ink);border:1px solid var(--line);border-radius:6px;padding:4px 6px}
.flx .flx-llm-chips{display:flex;flex-wrap:wrap;gap:6px}.flx .flx-llm-demo{color:var(--muted);font-size:12px}
.flx .flx-llm-grip{display:flex;gap:4px;align-items:center;color:var(--muted);font-size:12px}
.flx-llm-away{position:fixed;z-index:9000;left:50%;bottom:max(12px,env(safe-area-inset-bottom,0px));transform:translateX(-50%);display:flex;gap:8px;align-items:center;max-width:min(640px,calc(100vw - 24px));padding:6px 8px 6px 12px;border:1px solid var(--line);border-radius:10px;background:var(--panel);color:var(--ink);box-shadow:0 4px 16px rgb(0 0 0/.18);font-size:13px}
@media (max-width:900px){.flx-llm-away{left:auto;right:12px;transform:none}}
.flx-llm-away[hidden],.flx-llm-away button[hidden]{display:none}.flx-llm-away>span{overflow:hidden;text-overflow:ellipsis;white-space:nowrap;min-width:0}
.flx-llm-away button{display:inline-flex;gap:6px;align-items:center;flex:none;min-height:28px;padding:2px 10px;border:1px solid var(--line);border-radius:6px;background:var(--bg);color:var(--ink);font:inherit;cursor:pointer}.flx-llm-away button:focus-visible{outline:2px solid var(--accent);outline-offset:2px}
@media (pointer:coarse){.flx-llm-away button{min-height:44px}}
@media (max-width:900px){.flx .flx-body.flx-llm-on{grid-template-columns:minmax(0,1fr)}}
@media (prefers-reduced-motion:reduce){.flx .flx-llm,.flx .flx-llm *{transition:none!important;animation:none!important;scroll-behavior:auto!important}}
`;
  const EDITS = new Set(["flow_add_step", "flow_set_param", "flow_remove_step", "flow_propose_plan", "library_use"]);
  const DEMO = "mzlab-demo";
  /** the ends of a demo turn after which the proxy is not usable (spent, off, closed, unreachable): one notice, then rules only, no retry */
  const UNAVAILABLE = new Set(["err.llm.proxy.off", "err.llm.proxy.budget", "err.llm.proxy.closed", "err.llm.proxy.origin", "err.llm.proxy.region", "err.llm.limit.spend", "err.llm.network"]);

  /** a call in words, for the question «may it?» and the line on another view @type {Record<string, (a: any) => string>} */
  const WORDS = {
    flow_add_step: a => `Add the step ${String(a.step).split("@")[0]} to the plan`, flow_remove_step: a => `Remove ${a.instance} from the plan`, flow_run: () => "Run the plan",
    flow_set_param: a => `Set ${a.name} of ${a.instance} to ${JSON.stringify(a.value)}`, ui_run: a => F.llmCommandName(a.id, a.panel), ui_show: () => "Show a part of the data",
    library_download: () => "Download spectral libraries", library_use: a => `Search the installed libraries in ${a.instance}`,
  };
  const words = (/** @type {string} */ name, /** @type {any} */ a) => (WORDS[name] ? WORDS[name](a || {}).slice(0, 200) : name.replace(/_/g, " "));

  /** @param {string} text */
  const sha256 = async text => Array.from(new Uint8Array(await crypto.subtle.digest("SHA-256", new TextEncoder().encode(text)))).map(b => b.toString(16).padStart(2, "0")).join("");

  /** the button and the panel of the assistant, in the bar and beside the canvas; `act`: {submit, stop, close, toggle, resize}, filled by the mount @param {any} ctx @param {string} level @param {any} act */
  const buildPanel = (ctx, level, act) => {
    const { el, btn } = F, I = /** @type {any} */ (globalThis).I18N;
    const log = el("div", { class: "flx-llm-log", id: "flx-llm-log", role: "log", "aria-live": "polite", "aria-label": "Conversation with the assistant" });
    const cost = el("span", { class: "flx-llm-cost", id: "flx-llm-cost", text: "Estimated cost: unknown" });
    const sent = el("pre", { id: "flx-llm-sent", tabindex: "0", "aria-label": "Text that will be sent" });
    const sentBox = el("details", { class: "flx-llm-sent" }, el("summary", { text: "What will be sent" }), sent);
    const regList = el("ul", { class: "flx-llm-reg", "aria-label": "Edits made by the assistant" });
    const input = /** @type {HTMLTextAreaElement} */ (el("textarea", { id: "flx-llm-input", "aria-label": "Message to the assistant", placeholder: "Ask for a plan or a change…", rows: "2" }));
    const send = btn("run", "Send message", () => act.submit(), "Send");
    const stop = btn("stop", "Stop assistant", () => { act.stop(); }, "Stop"); stop.id = "flx-llm-stop"; stop.hidden = true;
    const closeBtn = btn("x", "Close assistant", () => act.close(), "Close");
    const grow = btn("plus", "Make panel wider", () => act.resize(40), ""), shrink = btn("minus", "Make panel narrower", () => act.resize(-40), "");
    const grip = el("div", { class: "flx-llm-grip", role: "group", "aria-label": "Width of the panel" }, shrink, grow, el("span", { text: "Width" }));
    const chips = ctx.demo ? el("div", { class: "flx-llm-chips", role: "group", "aria-label": "Ready questions" }, ...ctx.demo.chips.map((/** @type {string[]} */ [k, text]) => {
      const label = I ? I.t(k) : text, b = btn("chat", label, () => act.chip(text), label); b.dataset.chip = k; return b;
    })) : null;
    const note = ctx.demo ? el("p", { class: "flx-llm-demo", id: "flx-llm-demo", text: "Free assistant (AI, can be wrong): asks once before it changes something, file names hidden, spending limit 1 USD." }) : null;
    const spend = el("span", { class: "flx-llm-cost", id: "flx-llm-spend", hidden: true });
    const panel = el("aside", { class: "flx-llm", id: "flx-llm", "aria-label": "Assistant", hidden: true, tabindex: "-1" },
      el("div", { class: "flx-llm-head" }, el("h3", { text: "Assistant" }), el("span", { class: "flx-llm-level", id: "flx-llm-level", text: level, title: level === "L0" ? "L0: proposes, never edits" : level === "L1" ? "L1: asks once, then does the whole request" : "L2: edits by itself within limits" }), closeBtn), note, cost, spend,
      log, regList, sentBox, chips, input, el("div", { class: "row" }, send, stop), grip);
    const open = btn("chat", "Open assistant", () => act.toggle(), "Assistant"); open.id = "flx-assistant"; open.setAttribute("aria-expanded", "false");
    const hold = ctx.bar.querySelector(".flx-asst-slot");
    if (hold) hold.replaceWith(open); else ctx.bar.insertBefore(open, ctx.bar.querySelector(".flx-run"));
    ctx.body.append(panel);
    return { log, cost, spend, sent, regList, input, send, stop, panel, open, chips };
  };

  /** the messages and cards of the conversation log @param {HTMLElement} log */
  const logKit = log => {
    const { el, btn } = F;
    let asked = 0;
    /** closes the card that waits for the user, as «no» or with the answers given so far; Stop calls it, or the turn would wait for a click */
    let drop = () => {};
    /** @param {string} text @param {string} [cls] */
    const say = (text, cls = "") => { const m = el("div", { class: "flx-llm-msg " + cls, text }); log.append(m); log.scrollTop = log.scrollHeight; return m; };
    /** @param {HTMLElement} card */
    const put = card => { log.append(card); log.scrollTop = log.scrollHeight; };
    /** a card with buttons that resolves with the label of the one pressed @param {string} title @param {string[]} lines @param {{label: string, name: string, icon: string}[]} buttons @param {string} [cls] @returns {Promise<string>} */
    const card = (title, lines, buttons, cls = "") => new Promise(done => {
      const ul = el("ul", {}, ...lines.map(t => { const kind = /^Add/.test(t) ? "add" : /^Remove/.test(t) ? "remove" : "change"; return el("li", { class: kind, text: t }); }));
      const row = el("div", { class: "row" });
      const c = el("div", { class: "flx-llm-card " + cls, role: "group", "aria-label": title }, el("strong", { text: title }), lines.length ? ul : null, row);
      const end = (/** @type {string} */ name) => { drop = () => {}; row.remove(); c.classList.add("flx-llm-done"); c.append(el("em", { text: name + "." })); done(name); };
      for (const b of buttons) row.append(btn(b.icon, b.label, () => end(b.name), b.name));
      drop = () => end("Stopped");
      put(c);
      const first = row.querySelector("button"); if (first) /** @type {HTMLElement} */ (first).focus();
    });
    /** the closed questions of the assistant (`ask_user`): one group of choices each. «Answer» works once every question has one; «Skip» gives the answers chosen so far @param {{id: string, text: string, options: string[]}[]} qs @returns {Promise<{answers: Record<string, string>, skipped?: boolean}>} */
    const questions = qs => new Promise(done => {
      const n = ++asked, answers = /** @type {Record<string, string>} */ ({}), row = el("div", { class: "row" });
      const groups = qs.map((q, k) => el("fieldset", {}, el("legend", { text: q.text }), ...q.options.map(o => el("label", {}, el("input", { type: "radio", name: `flx-llm-q${n}-${k}`, value: o, onchange: () => { answers[q.id] = o; go.disabled = qs.some(x => !(x.id in answers)); } }), o))));
      const c = el("div", { class: "flx-llm-card", role: "group", "aria-label": "Questions of the assistant" }, el("strong", { text: qs.length > 1 ? "The assistant has some questions" : "The assistant has a question" }), ...groups, row);
      const end = (/** @type {string} */ word, /** @type {any} */ r) => { drop = () => {}; row.remove(); groups.forEach(g => { /** @type {HTMLFieldSetElement} */ (g).disabled = true; }); c.classList.add("flx-llm-done"); c.append(el("em", { text: word })); done(r); };
      const go = btn("ok", "Answer questions", () => end("Answered.", { answers }), "Answer"); go.disabled = true;
      row.append(go, btn("x", "Skip questions", () => end("Skipped.", { answers, skipped: true }), "Skip"));
      drop = () => end("Stopped.", { answers, skipped: true });
      put(c);
      const first = c.querySelector("input"); if (first) first.focus();
    });
    return { say, put, card, questions, drop: () => drop() };
  };

  /** the register of the edits made by the assistant and the proposal of a plan @param {any} ctx @param {any} kit @param {HTMLElement} regList @param {any[]} reg */
  const planKit = (ctx, kit, regList, reg) => {
    const { el, btn } = F, S = ctx.S, { card } = kit;
    const sync = () => { for (const r of reg) r.undo.disabled = !(S.history.length === r.depth && S.snap === r.snap); };
    ctx.root.addEventListener("flow:changed", sync);
    // the operation log of the session (workflow.js, oplog/2): the edit is the agent's, its Undo the user's
    const oplog = (/** @type {string} */ op, /** @type {string} */ label, /** @type {string} */ actor) => { const W = /** @type {any} */ (window).WORKFLOW; if (W && W.logOp) W.logOp(op, { label }, actor); };
    /** an edit of the plan made by the assistant: one entry of S.undo, a line of the register and of the operation log @param {string} label */
    const edited = label => {
      const r = /** @type {any} */ ({ label: label + " (by assistant)", actor: "agent", depth: S.history.length, snap: S.snap });
      oplog("flow_edit", label, "agent");
      r.undo = btn("undo", "Undo: " + r.label, () => { S.undo(); oplog("flow_undo", label, "user"); r.row.classList.add("flx-llm-done"); r.undo.disabled = true; r.depth = -1; sync(); }, "Undo");
      r.row = el("li", {}, el("span", { text: r.label }), r.undo);
      reg.push(r); regList.append(r.row); sync();
    };

    /** the plan proposed by the model: the difference, then «Apply» (an entry of S.undo) or «Discard» @param {any} plan @param {string} note */
    const propose = async (plan, note) => {
      const diff = F.llmDiff(S.plan, plan);
      const pick = await card("Proposed plan" + (note ? ": " + note : ""), diff.length ? diff.map((/** @type {any} */ d) => d.text) : ["No change to the plan."], [{ label: "Apply plan to canvas", name: "Apply", icon: "ok" }, { label: "Discard proposed plan", name: "Discard", icon: "x" }]);
      if (pick !== "Apply") return false;
      S.plan = plan; S.refresh(null); ctx.redraw(); edited("Applied plan");
      return true;
    };
    /** a command of the program that the assistant ran: a line of the register, with its undo when the Data view can take it back @param {string} name @param {{can: () => boolean, undo: () => void} | null} back */
    const did = (name, back) => {
      oplog("assistant_command", name, "agent");
      const row = el("li", {}, el("span", { text: name + " (by assistant)" }));
      if (back) {
        const b = btn("undo", "Undo: " + name, () => { b.disabled = true; if (!back.can()) { row.append(el("em", { text: "Changed since: use Undo in Data." })); return; } back.undo(); oplog("assistant_undo", name, "user"); row.classList.add("flx-llm-done"); }, "Undo");
        row.append(b);
      }
      regList.append(row);
    };
    return { edited, propose, did };
  };

  /** what the model may know of the page, the reference of a run in `prov/1` and the estimated cost @param {any} S @param {any} runs @param {any} st @param {HTMLElement} cost */
  const dataKit = (S, runs, st, cost) => {
    const sources = async () => ({
      profile: "research", hide_names: !!(st.agent && st.agent.hideNames),
      plan: { sha256: S.snap ? await sha256(S.snap) : "", instances: S.plan.steps.map((/** @type {any} */ i) => ({ id: i.id, step: i.step, params: i.params })), problems: S.problems.map((/** @type {any} */ p) => ({ error_key: p.key, instance: p.instance, port: p.port })) },
      run: { steps: S.plan.steps.filter((/** @type {any} */ i) => runs.states[i.id]).map((/** @type {any} */ i) => ({ instance: i.id, step: i.step, status: runs.states[i.id] })) },
    });
    const context = async () => (st.agent ? st.agent.context(JSON.stringify(await sources())) : "{}");
    /** the summary of a CSV of the run (`features` of `context/1`: rows, range of each column, first rows); the caller cuts it, so the budget here is wide @param {string} text */
    const csv = async text => JSON.parse(await (await st.ensure()).context(JSON.stringify({ profile: "research", features_csv: text }), 1e6)).features;
    /** what the charts can show: the TIC and BPC of the open files (`F.chartSources` of flow-llm-facts.js, a value or a promise) */
    const chartSources = async () => JSON.stringify(typeof F.chartSources === "function" ? await F.chartSources() : {});
    /** a specification of the model, checked by Rust: {ok, chart} or {ok: false, key, params} @param {any} spec */
    const chart = async spec => {
      try { return { ok: true, chart: await (await st.ensure()).chartMake(JSON.stringify(spec), await chartSources()) }; } catch (e) { const x = /** @type {any} */ (e); return { ok: false, key: x && x.key || "err.llm.module", params: x && x.params || {} }; }
    };
    const chartViews = async () => (await st.ensure()).chartViews(await chartSources());
    const chartPresets = async () => (await st.ensure()).chartPresets(await chartSources());
    const llmRef = async () => ({ log_sha256: await sha256(st.agent ? await st.agent.log() : ""), turn: st.agent ? st.agent.turns : 0, provider: st.settings.provider, model: st.settings.model, level: st.level });

        const money = () => {
      const u = st.agent ? st.agent.usage : [0, 0];
      const tok = `${u[0]} in / ${u[1]} out tokens`;
      cost.textContent = st.price && st.price.in && st.price.out ? `Estimated cost: ${((u[0] * st.price.in + u[1] * st.price.out) / 1e6).toFixed(4)} ${st.price.currency || "USD"} (${tok})` : `Estimated cost: unknown (${tok})`;
    };
    return { context, csv, llmRef, money, chart, chartViews, chartPresets };
  };

  /** what the page does for the machine of the agent: show text, call a tool, ask for a confirmation, close the turn @param {any} kit @param {any} ui @param {any} st */
  const makeHost = (kit, ui, st) => {
    const { el } = F;
    const rd = F.llmReaders.make(kit.put);
    /** @type {any} */
    const host = {
      show: (/** @type {string} */ t) => { if (!host.cur) host.cur = kit.say("", ""); host.cur.textContent += t; ui.log.scrollTop = ui.log.scrollHeight; },
      log: (/** @type {any} */ line) => {
        let l = line; try { if (typeof l === "string") l = JSON.parse(l); } catch (_) { return; }
        if (l && l.ev === "decision" && l.decision === "deny") kit.say(`${l.tool} was refused (${l.key}).`, "err");
      },
      sending: (/** @type {any} */ r) => {
        host.cur = null;
        const body = r && r.body !== undefined ? r.body : r;
        ui.sent.textContent = `${r && r.url || ""}\n` + (typeof body === "string" ? body : JSON.stringify(body, null, 1));   // whole: the messages come after the catalog
        st.money();
      },
      // the name a user gave to a file in the list may be on screen (the title of a panel) without its file name
      names: async () => { const n = await F.llmFacts.names(st.S), own = typeof E === "undefined" ? [] : E.files.map((/** @type {any} */ f) => String(f.label || "")).filter(Boolean); return { ...n, inputs: [...n.inputs, ...own, ...(st.results ? st.results.names() : []), ...F.llmLibraryNames] }; },
      readerInput: (/** @type {string} */ role) => (F.llmFacts ? F.llmFacts.readerInput(st.S, role, st.agent.hideNames) : null),
      readerStage: (/** @type {string} */ role, /** @type {string} */ stage) => { host.cur = null; if (stage === "queued") rd.queued(role); else rd.stage(role, stage); },
      reader: (/** @type {any} */ info) => { host.cur = null; rd.verdict(info); },
      call: async (/** @type {string} */ _id, /** @type {string} */ name, /** @type {any} */ args) => {
        host.cur = null;
        if (EDITS.has(name) && name !== "flow_propose_plan" && st.level === "L2" && ++st.edits > st.l2max) return { ok: false, content: { error_key: "err.llm.limit.edits", params: { max: st.l2max } } };
        if (!/^(flow_(list|describe|get|check|status|read)|ui_(state|commands)|data_|table_|library_list)/.test(name)) ui.away.say("Assistant: " + words(name, args));
        const r = await st.tools.call(name, args);
        if (name === "flow_propose_plan" && !r.ok && r.content && r.content.problems) {
          kit.put(el("div", { class: "flx-llm-card bad", role: "group", "aria-label": "The proposed plan has problems" }, el("strong", { text: "The proposed plan has problems and cannot be applied" }),
            el("ul", {}, ...r.content.problems.map((/** @type {any} */ p) => el("li", { text: F.message({ key: p.error_key, params: p.params, instance: p.instance }) })))));
        }
        if (!r.ok && !(r.content && (r.content.problems || r.content.shown))) kit.say(`${name} failed: ${F.message({ key: r.content && r.content.error_key, params: r.content && r.content.params }) || r.content && r.content.error_key} ${JSON.stringify(r.content && r.content.params || {})}`, "err");
        return r;
      },
      ask: async (/** @type {string} */ _id, /** @type {string} */ summary, /** @type {string} */ name, /** @type {any} */ args) => {
        host.cur = null;
        // the machine says a call as `name {arguments}`; a question of the page (the tokens used so far) is a sentence
        const m = /^(\w+) (\{.*)$/s.exec(summary); if (m) { name = m[1]; args = JSON.parse(m[2]); }
        const lines = [m ? words(name, args) : summary];
        if (name === "flow_run" && F.runners.web && F.runners.web.available()) {
          try { const p = await F.runners.web.preflight(st.S); lines.push("Estimate: " + (p ? JSON.stringify(p).slice(0, 300) : "not available before the run")); } catch (_) { lines.push("Estimate: not available"); }
        }
        if (m) lines.push("Then it goes on by itself until this request is done. You can stop it, and undo each change.");
        const pick = await F.llmFront(() => kit.card("The assistant asks to " + (m ? "work on this request" : name || "act"), lines, [{ label: "Allow action", name: "Allow", icon: "ok" }, { label: "Deny action", name: "Deny", icon: "x" }]));
        return pick === "Allow";
      },
      done: (/** @type {string} */ outcome) => {
        host.cur = null; ui.stop.hidden = true; ui.send.disabled = false; ui.input.disabled = false; st.money();
        const key = outcome.startsWith("error:") ? outcome.slice(6) : "";
        if (key && st.settings.provider === DEMO && UNAVAILABLE.has(key)) ui.unavailable(key);
        else if (key) kit.say(F.message({ key, params: {} }) || "The assistant stopped: " + key, "err");
        else if (outcome === "stopped") kit.say("Stopped.", "");
        else if (outcome === "refusal") kit.say("The model declined to answer this. Your plan and results are unchanged: ask in other words, or go on without it.", "err");
        else if (outcome === "length") kit.say("The answer was cut at its length limit. Ask to go on.", "");
        // the machine closes the turn after this call
        setTimeout(() => ui.away.say(outcome === "stopped" ? "Assistant: stopped" : key ? "Assistant: stopped, see the chat" : "Assistant: the answer is in the chat"), 0);
      },
    };
    return host;
  };

  /** the ends of the public demo: the proxy closed, off, spent or unreachable, and its spend counter @param {any} ui @param {any} kit @param {any} st @param {Record<string, string>} W the lang/ keys */
  const demoKit = (ui, kit, st, W) => {
    const { panel, input, send, chips, spend } = ui;
    const I = /** @type {any} */ (globalThis).I18N, T = (/** @type {string} */ k, /** @type {any} */ p) => (I ? I.t(k, p) : k);
    /** a «closed» demo (403) shows the owner passphrase field (the transport document) and keeps the input; any other end says «Assistant not available» once and
     * leaves only the parts that need no model (facts card, preset charts), with no further request @param {string} key */
    const unavailable = key => {
      if (key === "err.llm.proxy.closed") {
        const box = document.getElementById("llm-owner-box");
        if (box) { box.hidden = false; panel.insertBefore(box, input); }
        kit.say(F.message({ key, params: {} }) || key, "err");
        return;
      }
      if (st.unavailable) return;
      st.unavailable = true;
      kit.put(F.el("div", { class: "flx-llm-card bad", id: "flx-llm-unavail", role: "status" }, F.el("strong", { text: T(W.unavailable) }), F.el("span", { text: F.message({ key, params: {} }) || "" }), F.el("span", { text: T(W.rules) })));
      input.hidden = send.hidden = true; if (chips) chips.hidden = true;
    };
    /** the spend of the demo session as the proxy reports it: spent / cap in $, and one notice past the soft mark @param {{spent: number, cap: number, soft: boolean}} s */
    const onSpend = s => {
      spend.hidden = false;
      spend.textContent = T(W.spend, { spent: (s.spent / 1e6).toFixed(2), cap: (s.cap / 1e6).toFixed(2) });
      if (s.soft && !st.softSaid) { st.softSaid = true; kit.say(T(W.soft), ""); }
    };
    return { unavailable, onSpend };
  };

  /** mounts the button and the panel; `ctx`: {S, bar, body, say, redraw, select, setTab, demo?, opener?} (`demo`: the profile «demo», after «Try assistant») */
  const llmMount = async ctx => {
    const S = ctx.S;
    // served from static/mzfinder/lazy/, the module from static/llm/ (a variable: the source tree has another layout)
    const where = "../../llm/llm-agente.js", mod = /** @type {any} */ (await import(where));
    if (ctx.demo && !(await mod.demoOpen(ctx.opener || null))) return null;
    if (!mod.assistantOn()) return null;
    const css = document.createElement("style"); css.textContent = CSS; document.head.append(css);
    const settings = ctx.demo ? { ...mod.demoActive() } : JSON.parse(localStorage.getItem("mzlab.llm") || "{}");
    const level = ["L0", "L1", "L2"].includes(settings.level) ? settings.level : "L1";
    const l2max = Math.min(50, Math.max(1, Math.round(+settings.l2max || 20)));
    let width = 360;
    /** @type {any} */ const st = { S, settings, level, l2max, edits: 0, agent: null, price: null, tools: null, money: null };
    /** @type {{label: string, actor: string, depth: number, snap: string, undo: HTMLButtonElement, row: HTMLElement}[]} */ const reg = [];
    const runs = { running: false, states: /** @type {Record<string, string>} */ ({}) };

    /** @type {any} */ const act = {};
    const { log, cost, spend, sent, regList, input, send, stop, panel, open, chips } = buildPanel({ ...ctx, demo: ctx.demo ? { chips: mod.DEMO_CHIPS } : null }, level, act);
    /** @param {number} d */
    const resize = d => { width = Math.max(260, Math.min(720, width + d)); ctx.body.style.setProperty("--llmw", width + "px"); };
    function show() { ctx.setTab("canvas"); panel.hidden = false; ctx.body.classList.add("flx-llm-on"); open.setAttribute("aria-expanded", "true"); input.focus(); }
    function close() { panel.hidden = true; ctx.body.classList.remove("flx-llm-on"); open.setAttribute("aria-expanded", "false"); open.focus(); }
    panel.addEventListener("keydown", e => {
      if (e.key === "Escape") { e.stopPropagation(); close(); }
      else if (e.altKey && e.key === "ArrowLeft") { e.preventDefault(); resize(40); } else if (e.altKey && e.key === "ArrowRight") { e.preventDefault(); resize(-40); }
    });
    input.addEventListener("keydown", e => { if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) { e.preventDefault(); submit(); } });
    Object.assign(act, { submit, resize, close, chip: (/** @type {string} */ text) => { input.value = text; submit(); }, stop: () => { if (st.agent) st.agent.stop(); kit.drop(); }, toggle: () => (panel.hidden ? show() : close()) });

    const kit = logKit(log); const { say, put, card } = kit;

    const { edited, propose, did } = planKit(ctx, kit, regList, reg);
    /** the rest of the work is the tools */
    const { context, csv, llmRef, money, chart, chartViews, chartPresets } = dataKit(S, runs, st, cost); st.money = money;
    const showChart = (/** @type {any} */ c) => put(c.error === "no_view" ? F.llmChart.noView(c) : F.llmChart.figure(c));
    /** the consent for one more class of data («peaks»: the MS2 peaks of a row; «rows»: the rows of a table, for the demo): asked the first time a tool needs it; true when it is there or the user gives it @param {string} cls */
    const agree = async cls => {
      const p = settings.provider; if (!p) return false;
      const where = "../../llm/llm-consenso.js", cm = /** @type {any} */ (await import(where));
      if (cm.hasConsent(p, [cls])) return true;
      const info = (await (/** @type {any} */ (window).MZLAB_LLM && window.MZLAB_LLM.client ? window.MZLAB_LLM.client.providers() : [])).find((/** @type {any} */ x) => x.id === p) || { models: [] }, m = info.models.find((/** @type {any} */ x) => x.id === settings.model) || {};
      const I = /** @type {any} */ (globalThis).I18N, T = (/** @type {string} */ k, /** @type {any} */ q) => I.t(k, q || {});
      let h = info.base_url || ""; try { h = new URL(h).host; } catch (_) { /* the text is shown as it is */ }
      return cm.askConsent({ provider: p, host: h, model: settings.model, local: !!info.local, cost: cm.costLine(m, T), classes: [cls], T });
    };
    const results = st.results = F.llmResults.make({ S, runs, csv, put, peaks: () => agree("peaks"), rows: async () => settings.provider !== DEMO || agree("rows") });
    F.tabcheckSource = results.source;
    st.tools = F.llmTools({ S, runs, put, select: ctx.select, propose: F.llmInFront(propose), edited, did, confirm: F.llmMay(card), stopped: () => !!(st.agent && st.agent.stopped), askUser: F.llmInFront(kit.questions), results, llmRef: () => llmRef(), chart, chartViews, showChart, facts: () => F.llmFacts.facts(S, st.agent.hideNames) });
    panel.insertBefore(F.llmChart.presetMenu(chartPresets, put), input);

    const { unavailable, onSpend } = demoKit({ panel, input, send, chips, spend }, kit, st, mod.DEMO_WORDS);
    const away = F.llmAway({ stop: () => act.stop(), open: show, running: () => !!(st.agent && st.agent.running) });
    const host = makeHost(kit, { log, sent, stop, send, input, unavailable, away }, st);

    /** the conversation (one worker), opened on first use by a message or by a chart @returns {Promise<any>} */
    st.ensure = async () => {
      if (st.agent) return st.agent;
      st.agent = new mod.AgentRun(host, {});
      st.agent.onSpend = onSpend;
      await st.agent.open(true);
      // the proxy of the demo refuses more output than its demo_* limits: they come with the subagents (enable_assist)
      if (settings.provider === DEMO) await st.agent.enableAssist(ctx.S.reg.steps);
      try { const p = await (/** @type {any} */ (window).MZLAB_LLM && window.MZLAB_LLM.client ? window.MZLAB_LLM.client.providers() : []); const m = (p.find((/** @type {any} */ x) => x.id === settings.provider) || { models: [] }).models.find((/** @type {any} */ x) => x.id === settings.model); st.price = m && (m.price || m.price_per_mtok) || null; } catch (_) { /* no price: «unknown» */ }
      return st.agent;
    };

    async function submit() {
      const text = input.value.trim();
      if (!text || st.unavailable || (st.agent && st.agent.running)) return;
      input.value = ""; say(text, "me"); st.edits = 0;
      stop.hidden = false; send.disabled = true;
      try {
        await st.ensure();
        await st.agent.user(text, await context());
      } catch (e) { host.done("error:" + (/** @type {any} */ (e) && /** @type {any} */ (e).key || "err.llm.module")); }
    }

    ctx.root.addEventListener("mzlab:llm-close", () => { away.remove(); if (st.agent) st.agent.close(); });
    return { open: show, close, panel, button: open };
  };
  F.llmMount = llmMount;
})();
