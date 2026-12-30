window.__UPD = { check: {status: "uptodate", version: "x"}, calls: [], progress: [], restarted: false, listeners: [], delay: 0 };
window.MZLAB_NO_AUTO_UPD = true;       // the silent start check stays out of the way: the steps drive it
try { if (!window.__NEWRUN && !sessionStorage.getItem("mzlab.run")) sessionStorage.setItem("mzlab.run", "1"); } catch (_) {}    // a running app (the cold start has its own steps)
window.__TAURI__ = { core: { invoke: async (cmd, a) => {
    if (cmd === "pick_files") return a.dam ? [] : (window.__PICK || __LR_PICK__);
    (window.__CALLS = window.__CALLS || []).push(cmd);
    if (cmd === "menu_keys") return window.__MENU_KEYS || [];
    if (cmd === "menu_ids") return window.__MENU_IDS || [];
    if (cmd === "menu_state") { for (const [id, on] of a.states) (window.__MENU_STATE = window.__MENU_STATE || {})[id] = on; return null; }
    if (cmd === "help_keys") return window.__HELP_KEYS || [];
    if (cmd === "selfupdate_check") return JSON.stringify(window.__SELF || { status: "none" });      // the program: nothing newer
    if (cmd === "update_check") { window.__UPD.calls.push(cmd); if (window.__UPD.delay) await new Promise(r => setTimeout(r, window.__UPD.delay)); return JSON.stringify(window.__UPD.check); }
    if (cmd === "update_apply") {
      window.__UPD.calls.push(cmd);
      for (let i = 1; i <= 3; i++) for (const f of window.__UPD.listeners) f({ payload: { done: i, total: 3, bytes: i * 1e6, total_bytes: 3e6 } });
      await new Promise(r => setTimeout(r, 50));
      return JSON.stringify({ status: "ready", files: 3 });
    }
    if (cmd === "update_restart") { window.__UPD.restarted = true; return null; }
    if (cmd === "window_look") { (window.__LOOK = window.__LOOK || []).push(a.css); return null; }
    if (cmd === "register_paths") return window.__DROPPED || [];
    if (cmd === "public_list") { if (a.link === "bad") throw JSON.stringify({ error_key: "err.publink.unread", params: { text: "bad" } }); return JSON.stringify(window.__PUBLIC); }
    if (cmd === "public_look") return JSON.stringify(window.__PUBLIC_INSIDE);
    if (cmd === "public_open") { window.__PUBLIC_ASKED = a.asked; return window.__PUBLIC_FILES; }
    if (cmd === "recent_list") return window.__RECENT || [];
    if (cmd === "session_last") return window.__SESSION || { n: 0, missing: [] };
    if (cmd === "session_reopen") return window.__REOPENED || { files: [], missing: [] };
    if (cmd === "recent_open") { window.__RECENT_I = a.i; if ((window.__RECENT || [])[a.i] && window.__RECENT[a.i].missing) throw "missing"; return window.__RECENT_FILES || []; }
    if (cmd === "recent_clear") { window.__RECENT = []; return null; }
    if (cmd === "forget_settings") return null;
    if (cmd === "session_forget") { window.__SESSION = { n: 0, missing: [] }; return null; }
    return [];
  } },
  event: { listen: async (name, f) => { if (name === "update-progress") window.__UPD.listeners.push(f); if (name === "tauri://drag-drop") window.__DROP = f; (window.__LISTEN = window.__LISTEN || {})[name] = f; return () => {}; } },
  window: { getCurrentWindow: () => ({ setTitle: () => {}, isFullscreen: async () => !!window.__FS, setFullscreen: async on => { window.__FS = on; }, close: async () => { window.__CLOSED = (window.__CLOSED || 0) + 1; } }) } };
