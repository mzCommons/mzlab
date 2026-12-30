// @ts-strict
"use strict";
// Lazy (loadScript("aggiorna-lavori.js")) from aggiorna-app.js: the question shown when «Install and relaunch» is pressed while the app converts,
// indexes or runs something (jobs from `selfupdate_busy`, crates/mzlab-desktop/src/busy.rs).
const DESKUPDBUSY = (() => {
  // «Wait and install when done» / «Install now (stops N jobs)» / «Later»: three buttons in the box until one is chosen. While it waits, «Later»
  // takes the wait back and the box counts the jobs left (event selfupdate-waiting).
  /** @param {Bag} c @param {HTMLElement} msg @param {HTMLButtonElement} go @param {Bag} busy @param {string} orig @returns {Promise<string>} the command to call, or "" for «Later» */
  const CMD = { wait: "selfupdate_install_when_idle", now: "selfupdate_install_now" };
  function choose(c, msg, go, busy, orig, /** @type {boolean} */ hadFocus) {
    return new Promise(done => {
      const back = () => { msg.textContent = orig; go.disabled = false; go.style.display = ""; };
      msg.textContent = I18N.t("selfupdate.busy", { n: busy.total, what: busy.what });
      const row = document.createElement("div"); row.style.cssText = "display:flex;gap:6px;flex-wrap:wrap;margin-top:6px";
      const mk = (/** @type {string} */ key, /** @type {string} */ val) => {
        const b = document.createElement("button"); b.type = "button"; b.textContent = key;
        b.onclick = () => {
          const focused = document.activeElement === b;
          if (val === "wait") {
            msg.textContent = I18N.t("selfupdate.waiting", { n: busy.total });
            c.T().event?.listen("selfupdate-waiting", (/** @type {Bag} */ e) => { DESKRESTART.mark(); msg.textContent = I18N.t("selfupdate.waiting", { n: (e.payload || {}).total || 0 }); });
            row.replaceChildren(later);
            if (focused) later.focus();
          } else { row.remove(); }
          if (val !== "later") { done(CMD[val]); return; }
          c.call("selfupdate_wait_cancel"); back(); if (focused) go.focus(); done("");
        };
        return b;
      };
      const later = mk(I18N.t("selfupdate.busy.later"), "later");
      const wait = mk(I18N.t("selfupdate.busy.wait"), "wait");
      row.append(wait, mk(I18N.t("selfupdate.busy.now", { n: busy.total }), "now"), later);
      msg.after(row); go.style.display = "none";
      // The user may have moved elsewhere while the app checked running jobs.
      if (hadFocus && (document.activeElement === go || document.activeElement === document.body)) wait.focus();
    });
  }
  return { choose };
})();
