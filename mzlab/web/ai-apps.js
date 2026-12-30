// @ts-strict
// @ts-check
// Lazy (loadScript("ai-apps.js")) from the settings, desktop app only: the window «Use mzLab in an AI app». One folder, one row per AI app with its state and
// one button. The native side does the work (mcp_cmd.rs, the same as `mzlab-cli mcp --connect`); this file shows what it says.
window.AIAPPS = (() => {
  /** @typedef {{id: string, name: string, found: boolean, connected: boolean | null, args: string[], last_used: number | null, problem: string}} App */
  /** @typedef {{root: string | null, apps: App[]}} State */
  const t = (/** @type {string} */ k, /** @type {any} */ p = undefined) => I18N.t(k, p);
  const el = (/** @type {string} */ tag, /** @type {Record<string, string>} */ a = {}, /** @type {(Node | string)[]} */ ...kids) => { const e = document.createElement(tag); for (const k in a) e.setAttribute(k, a[k]); e.append(...kids); return e; };
  const CSS = `#aiapps{width:min(520px,calc(100vw - 32px));box-sizing:border-box;background:var(--panel);color:var(--ink);border:1px solid var(--line);border-radius:10px;padding:16px 18px;overscroll-behavior:contain}
#aiapps h3{margin:0 0 8px}#aiapps p{margin:0 0 12px;line-height:1.45}#aiapps ul{list-style:none;margin:0;padding:0;border-top:1px solid var(--line)}
#aiapps .r{display:flex;gap:12px;align-items:center;justify-content:space-between;padding:10px 0;border-bottom:1px solid var(--line)}#aiapps .r>div{min-width:0}#aiapps .r small{display:block;color:var(--muted);overflow-wrap:anywhere}
#aiapps button{flex:none;min-height:32px;touch-action:manipulation}#aiapps .end{display:flex;justify-content:flex-end;margin-top:14px}#aiapps [role=status]{min-height:1.45em;margin:12px 0 0}
@media (pointer:coarse){#aiapps button{min-height:44px}}`;
  const when = (/** @type {number} */ s) => new Date(s * 1000).toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" });

  /** what is known of an app, in one line @param {App} a @param {string | null} root */
  function stateOf(a, root) {
    if (a.problem) return a.problem;
    if (!a.found) return t("aiapps.state.missing");
    if (a.connected === null) return a.last_used ? t("aiapps.state.claude.used", { date: when(a.last_used) }) : t("aiapps.state.claude");
    if (!a.connected) return t("aiapps.state.off");
    const at = a.args.indexOf("--root"), own = at < 0 ? "" : a.args[at + 1];
    if (own && root && own !== root) return t("aiapps.state.other", { folder: own });
    return a.last_used ? t("aiapps.state.used", { date: when(a.last_used) }) : t("aiapps.state.on");
  }

  function open() {
    const core = window.__TAURI__ && window.__TAURI__.core;
    if (!window.MZLAB_DESKTOP || !core || document.getElementById("aiapps")) return;
    const back = /** @type {HTMLElement | null} */ (document.activeElement);
    const folder = el("small"), list = el("ul"), said = el("p", { role: "status", "aria-live": "polite" });
    const button = (/** @type {string} */ text, /** @type {string} */ name, /** @type {() => void} */ fn) => { const b = /** @type {HTMLButtonElement} */ (el("button", { type: "button", "aria-label": name }, text)); b.onclick = fn; return b; };
    const choose = button(t("aiapps.folder.choose"), t("aiapps.folder.choose"), () => ask("mcp_choose_dir", {}, ""));
    const close = button(t("aiapps.close"), t("aiapps.close"), () => d.close());
    const d = /** @type {HTMLDialogElement} */ (el("dialog", { id: "aiapps", "aria-labelledby": "aiapps-t", "aria-describedby": "aiapps-d" }, el("style", {}, CSS), el("h3", { id: "aiapps-t" }, t("aiapps.title")), el("p", { id: "aiapps-d" }, t("aiapps.text")),
      el("div", { class: "r" }, el("div", {}, t("aiapps.folder"), folder), choose), list, said, el("div", { class: "end" }, close)));

    /** @param {State} s */
    const draw = s => {
      folder.textContent = s.root || t("aiapps.folder.none");
      list.replaceChildren(...s.apps.map(a => {
        const off = a.connected === true, go = off ? button(t("aiapps.disconnect"), t("aiapps.disconnect.aria", { app: a.name }), () => ask("mcp_connect", { id: a.id, on: false }, t("aiapps.done.off", { app: a.name })))
          : button(t("aiapps.connect"), t("aiapps.connect.aria", { app: a.name }), () => ask("mcp_connect", { id: a.id, on: true }, a.connected === null ? t("aiapps.done.claude") : t("aiapps.done.on", { app: a.name })));
        go.dataset.app = a.id; go.disabled = !a.found || !!a.problem || (!off && !s.root);
        return el("li", { class: "r" }, el("div", {}, a.name, el("small", {}, stateOf(a, s.root))), go);
      }));
    };
    /** one request at a time; the focus stays on the button of the same app after the redraw @param {string} cmd @param {any} args @param {string} done */
    async function ask(cmd, args, done) {
      const was = /** @type {HTMLElement | null} */ (document.activeElement), app = was && was.dataset ? was.dataset.app : "";
      d.querySelectorAll("button").forEach(b => { b.disabled = b !== close; });
      try { draw(await core.invoke(cmd, args)); said.textContent = done; }
      catch (e) {
        const x = /** @type {any} */ (e); said.textContent = x && x.key ? t(x.key, x.params) : String(x);
        try { draw(await core.invoke("mcp_apps")); } catch (_) { /* the message above says why */ }
      }
      choose.disabled = false;
      const b = /** @type {HTMLButtonElement | null} */ (app ? list.querySelector(`button[data-app="${app}"]`) : null);
      (b && !b.disabled ? b : was && was.isConnected && was !== document.body ? was : choose).focus();
    }
    d.addEventListener("keydown", e => { if (e.key === "Escape") e.stopPropagation(); });      // Esc closes this window only, not the settings under it
    d.addEventListener("close", () => { d.remove(); if (back && back.isConnected) back.focus(); });
    document.body.append(d); d.showModal(); choose.focus();
    ask("mcp_apps", {}, "");
  }
  return { open };
})();
