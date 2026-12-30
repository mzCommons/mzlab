// @ts-strict
// @ts-check
// Desktop app only (window.MZLAB_DESKTOP, set by desktop-shim.js): the updates of the app. The native side does the work (pages: crates/mzlab-desktop/src/update.rs;
// program: selfupdate_app.rs); this file only asks and shows. In a browser nothing here runs.
// The user sees ONE update (owner, 28 Dec 2026). The pages download in silence at every start and are shown from the next one: they never open a box or restart
// the app. The program does the same and installs at close (aggiorna-app.js). Only a check by hand answers with a box, and its one restart brings both.
window.DESKUPD = (() => {
  const DAY = 864e5, REL_LATEST = "https://github.com/mzCommons/mzlab/releases/latest";
  const T = () => window.__TAURI__;
  const live = () => !!(window.MZLAB_DESKTOP && T() && T().core);
  const mb = b => I18N.fix(b / 1e6, 1);
  let box = null, ver = "", prev = "";

  function panel() {
    let host = document.getElementById("desk-updates");
    if (!host) {
      host = document.createElement("section"); host.id = "desk-updates";
      host.setAttribute("aria-label", I18N.t("update.settings.label"));
      const heading = document.createElement("strong"); heading.textContent = I18N.t("update.settings.label");
      host.append(heading); document.body.append(host);
    }
    return host;
  }
  function mount(node) { node.classList.add("upd-section"); panel().append(node); }
  function focusSection(/** @type {HTMLElement | null} */ section) {
    if (section) { section.tabIndex = -1; section.focus(); }
  }
  // Only the phase is live. The byte counter updates in place, outside that region.
  function transfer(msg, version) {
    msg.textContent = I18N.t("update.panel.transfer");
    const meter = document.createElement("progress"), pct = document.createElement("span");
    meter.max = 100; meter.setAttribute("aria-label", msg.textContent);
    pct.className = "upd-percent"; pct.setAttribute("aria-hidden", "true");
    const details = document.createElement("details"), summary = document.createElement("summary"), size = document.createElement("div");
    summary.textContent = I18N.t("update.panel.details");
    details.append(summary, size); details.hidden = !version; size.textContent = version;
    msg.before(pct); msg.after(meter, details);
    return {
      tick(bytes, total) {
        if (Number.isFinite(total) && total > 0 && bytes >= 0 && bytes < total) {
          meter.value = Math.floor(100 * bytes / total); pct.textContent = meter.value + "%";
        } else {
          meter.removeAttribute("value"); pct.textContent = "";
        }
        details.hidden = false;
        size.textContent = [version, mb(bytes) + " MB"].filter(Boolean).join(" · ");
      },
      end() {
        const held = details.contains(document.activeElement);
        meter.remove(); pct.remove(); details.remove();
        if (held) focusSection(msg.parentElement);
      }
    };
  }

  function show(html, buttons, title) {
    if (!box || !box.isConnected) {
      box = document.createElement("div"); box.id = "updbox";
      mount(box);
    }
    const hadFocus = box.contains(document.activeElement);
    box.innerHTML = (title ? `<div style="font-weight:600;margin-bottom:4px">${title}</div>` : "") + `<div role="status">${html}</div>` +
      `<div class="upd-buttons">${buttons.map(b => `<button type="button" data-a="${b[0]}">${b[1]}</button>`).join("")}</div>`;
    box.querySelectorAll("button").forEach(b => { b.onclick = () => ACT[b.dataset.a](); });
    if (box.querySelector("[data-a=copy]")) {
      const again = document.createElement("button"); again.type = "button"; again.textContent = I18N.t("update.panel.retry");
      again.onclick = () => check(false);
      const actions = /** @type {HTMLElement} */ (box.lastElementChild);
      actions.prepend(again);
      // Only the error actions handle Escape. A retry replaces the whole row.
      actions.onkeydown = e => {
        if (e.key !== "Escape" || e.isComposing || e.defaultPrevented) return;
        e.preventDefault();
        e.stopPropagation();
        close();
      };
    }
    // Follow the manual check through redraws only while focus remains here.
    if (hadFocus) focusNotice();
    return box;
  }
  function focusNotice() {
    box.tabIndex = -1;
    (box.querySelector("[data-a=close]") || box).focus();
  }
  function close() {
    if (typeof DESKRESTART !== "undefined") DESKRESTART.cancel();
    if (!box) return;
    const restore = box.hasAttribute("data-from-settings");
    box.remove(); box = null;
    if (restore) document.getElementById("np-set")?.focus();
  }
  const closeBtn = () => ["close", I18N.t("update.close")];
  // errors: lazy (aggiorna-errore.js)
  const fail = r => loadScript("aggiorna-errore.js").then(() => DESKUPDERR.fail({ show, closeBtn, box: () => box, ver: () => ver }, r), () => show(EH(I18N.t("update.error.io")), [closeBtn()]));

  // One question and one download at a time, whoever asks: a click takes over what the silent check started.
  let asking = null, staging = null, checking = false;
  const invoke = cmd => T().core.invoke(cmd).then(JSON.parse).catch(() => ({ status: "error" }));
  const ask = () => asking ||= invoke("update_check").then(r => { if (r.version) ver = r.version; return r; }).finally(() => { asking = null; });
  const stage = () => staging ||= invoke("update_apply").finally(() => { staging = null; });
  // `stages`: this app keeps the new pages aside until the next start. An older one changes them under the page in use, so there only a click asks for them.
  const quiet = r => r.status === "available" && r.stages && !(r.version && r.version === lsGet("upd.bad"));      // failed here: only by hand
  // what the restart waits for: pages on their way come with it, but a slow line does not hold it
  const pages = () => Promise.race([staging, new Promise(r => setTimeout(r, 30000))]);

  async function check(silent) {
    if (!live()) return;
    if (silent) { const r = await ask(); if (bgOn() && quiet(r)) await stage(); return; }
    if (checking) return;
    checking = true;
    try {
      document.getElementById("relbox")?.remove(); document.getElementById("updchip")?.remove();
      if (typeof DESKUPDAUTO !== "undefined") DESKUPDAUTO.cancel();
      show(EH(I18N.t("update.checking")), []);
      const [r, app] = await Promise.all([ask(), release(true, true)]);
      const held = box?.contains(document.activeElement), rel = document.getElementById("relbox");
      if (app === "install" || (app === "link" && r.status !== "available")) {
        if (quiet(r)) stage();
        if (box?.hasAttribute("data-from-settings")) rel?.setAttribute("data-from-settings", "");
        box?.remove(); box = null;
        if (held) focusSection(rel);
      } else if (r.status === "available") { rel?.remove(); await go(); }
      else if (r.status === "error") await fail(r);
      else if (r.status === "newapp") show(EH(I18N.t("update.newapp", { min: r.min })), [closeBtn()]);
      else if (app === "failed" && r.status !== "store") show(EH(I18N.t("update.panel.failed")), [["again", I18N.t("update.panel.retry")], closeBtn()]);
      else if (r.status === "store") show(EH(I18N.t("update.store")), [closeBtn()]);
      // «Previous version» lives here, not in the settings: it is wanted only when an update works badly, right after a check by hand
      else show(EH(I18N.t("update.uptodate")), [...(prev ? [["back", I18N.t("update.back.button")]] : []), closeBtn()]);
    } finally { checking = false; }
  }

  // The pages alone, asked by hand: the bar, then the same words as for the program.
  async function go() {
    show(EH(I18N.t("update.checking")), []);
    const meter = transfer(box.firstElementChild, ver);
    const after = loadScript("update-restart.js").catch(() => {});      // before the swap of an older app: this page keeps its own version of it
    const un = await T().event?.listen("update-progress", ev => { const p = ev.payload || {}; meter.tick(p.bytes || 0, p.total_bytes); });
    const r = await stage();
    meter.end(); await after; if (un) un();
    if (r.status === "ready") show(EH(I18N.t("update.ready")), [["restart", I18N.t("selfupdate.install")], ["close", I18N.t("update.panel.keep")]]);
    else await fail(r);
  }

  // return to the previous version: lazy
  const ctx = { show, closeBtn, setPrev: v => { prev = v; } };
  const later = f => loadScript("aggiorna-indietro.js").then(() => DESKBACK[f](ctx), () => {});
  const state = () => later("state"), back = () => later("back");
  const lsGet = k => { try { return localStorage.getItem(NOMI.KEY(k)) || ""; } catch (_) { return ""; } };

  const restart = () => T().core.invoke("update_restart");
  // a click: unsaved work is asked about first, running jobs end, and the session comes back after the restart
  const askRestart = () => loadScript("update-restart.js").then(() => DESKRESTART.asked({ call, show, restart }), restart);
  const ACT = { close, back, again: () => check(false), copy: () => DESKUPDERR.copy(), restart: askRestart };

  // row of the settings popup (only in the desktop app): one line, the turning arrow checks and downloads what it finds
  const row = () => live() ? `<div class="imp-fld" title="${I18N.t("update.settings.title")}"><span>${I18N.t("update.settings.label")}</span><button id="uip-upd" class="imp-ib" type="button" aria-label="${I18N.t("update.settings.button")}" title="${I18N.t("update.settings.button")}">${window.IMPCOMP ? IMPCOMP.GICON.update : ""}</button></div>` : "";
  const bind = d => {
    const b = d.querySelector("#uip-upd"); if (b) b.onclick = () => {
      d.remove(); check(false);
      if (box?.isConnected) {
        box.setAttribute("data-from-settings", "");
        focusNotice();
      } else document.getElementById("np-set")?.focus();
    };
  };

  const getLink = href => { const a = document.createElement("a"); a.href = href; a.target = "_blank"; a.rel = "noopener noreferrer"; a.textContent = I18N.t("release.get"); return a; };
  // Small corner notice: text, download link, Close; Close remembers `seenVal` under `seenKey`.
  // seenKey "" = nothing remembered (the update box): Close only calls `onClose` with who closed it ("time" = the timer). href "" = no link.
  function corner(id, text, href, seenKey, seenVal, onClose) {
    const old = document.getElementById(id); if (old) old.remove();
    const d = document.createElement("div"); d.id = id;
    const msg = document.createElement("div"); msg.textContent = text; msg.setAttribute("role", "status");
    const bar = document.createElement("div"); bar.className = "upd-buttons";
    if (href) bar.append(getLink(href));
    const btn = document.createElement("button"); btn.type = "button"; btn.textContent = I18N.t("update.close");
    bar.append(btn); d.append(msg, bar);
    mount(d);
    // the timer (not marked as seen: it comes back at the next check) and Close both end in one close, so `onClose` runs once
    const shut = window.avvisoAuto && !onClose && id !== "relbox" ? avvisoAuto(d, { x: false }) : () => { d.remove(); if (onClose) onClose("api"); };
    btn.onclick = () => {
      if (seenKey) try { localStorage.setItem(NOMI.KEY(seenKey), seenVal); } catch (_) { /* optional */ }
      const held = id === "relbox" && d.contains(document.activeElement);
      shut();
      if (held) {
        const chip = document.getElementById("updchip");
        if (chip) chip.focus();
        else if (d.hasAttribute("data-from-settings")) document.getElementById("np-set")?.focus();
      }
    };
    return d;
  }

  // At most once a day per notice (qqq.<k>.last, written before asking)
  function due(k, force) {
    let last = 0; try { last = +(localStorage.getItem(NOMI.KEY(k + ".last")) || 0); } catch (_) { /* optional */ }
    if (!force && Date.now() - last <= DAY) return false;
    try { localStorage.setItem(NOMI.KEY(k + ".last"), String(Date.now())); } catch (_) { /* optional */ }
    return true;
  }
  // null on any error (offline, old binary): no notice
  async function call(cmd, args) { try { return JSON.parse(await T().core.invoke(cmd, args)); } catch (_) { return null; } }
  const seenOf = k => { try { return localStorage.getItem(NOMI.KEY(k + ".seen")) || ""; } catch (_) { return ""; } };

  // A newer app version is always downloaded in the background, except while Light mode holds background work (leggera.js: battery,
  // data saving): then the install click downloads it. The old switch is gone: its stored value is dropped without a word.
  // The switch «Test builds» is gone too: `builds: false` at every check turns the native side back to the releases, and the next release is newer than any build of main.
  try { [NOMI.KEY("bg.off"), NOMI.KEY("build.on"), NOMI.KEY("build.last"), NOMI.KEY("build.seen")].forEach(k => localStorage.removeItem(k)); } catch (_) { /* storage blocked */ }
  const bgOn = () => !(window.LEGGERA && LEGGERA.on());
  // Newer release of the app: aggiorna-app.js
  // The updater's own check (latest.json of the latest release, a plain download) runs at every start: a release published after the day's
  // check would otherwise wait up to 24 h. Only the fallback question to GitHub's API (rate-limited) stays once a day (`due`).
  // Not behind SITO_PUBBLICO.scaricaApp (what the public site shows its visitors): there it was off in the app too, and no installed copy ever offered a new version.
  // The answer: "install" (its box or chip is up), "link", "failed" or "" (nothing newer).
  async function release(force, manual = false) {
    if (!live()) return "";
    const c = { call, transfer, panel, manual, corner, getLink, seenOf, pages, T, REL_LATEST, bgOn, builds: false, daily: due("rel", force), got: "" };
    try {
      await loadScript("aggiorna-app.js");
      await DESKUPDAPP.release(c, force);
    } catch (_) { return "failed"; }
    return c.got;
  }

  function auto() {
    if (!live()) return;
    state();
    if (lsGet("upd.reopen")) loadScript("update-restart.js").then(() => DESKRESTART.reopen(), () => {});
    // every start (the check runs on a worker thread and never blocks; offline = silent); tests set the flag to drive the check themselves
    if (typeof MZLAB_NO_AUTO_UPD === "undefined" || !MZLAB_NO_AUTO_UPD) setTimeout(() => check(true), 1500);
    setTimeout(() => { if (!checking && !document.querySelector("#updbox, #relbox, #updchip")) release(false); }, 6000);
  }
  if (document.readyState === "complete") auto(); else addEventListener("load", auto, { once: true });      // the load event can come before this script (carica.js, slices)
  return { row, bind, check, release, state, auto };
})();
