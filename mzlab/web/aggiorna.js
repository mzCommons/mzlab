// @ts-strict
// @ts-check
// Desktop app only (window.MZLAB_DESKTOP, set by desktop-shim.js): the updates of the app. The native side does the work (pages: crates/mzlab-desktop/src/update.rs;
// program: selfupdate_app.rs); this file only asks and shows. In a browser nothing here runs.
// The user sees ONE update (owner, 28 Dec 2026). The pages download in silence at every start and are shown from the next one: they never open a box or restart
// the app. The program does the same and installs at close (aggiorna-app.js). Only a check by hand answers with a box, and its one restart brings both.
window.DESKUPD = (() => {
  const DAY = 864e5, REL_LATEST = "https://github.com/mzCommons/mzlab/releases/latest",
    BUILD_PAGE = "https://github.com/mzCommons/mzlab/releases/tag/app-prebuilt";
  const T = () => window.__TAURI__;
  const live = () => !!(window.MZLAB_DESKTOP && T() && T().core);
  const mb = b => I18N.fix(b / 1e6, 1);
  let box = null, store = false, ver = "", prev = "";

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
      end() { meter.remove(); pct.remove(); details.remove(); }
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
      again.onclick = () => check(false); box.lastElementChild.prepend(again);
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
  const ask = () => asking ||= invoke("update_check").then(r => { if (r.version) ver = r.version; if (r.status === "store") store = true; return r; }).finally(() => { asking = null; });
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
      if (app === "install") {      // its box speaks for both
        if (quiet(r)) stage();
        box?.remove(); box = null;
        if (held && rel) { rel.tabIndex = -1; rel.focus(); }
      } else if (r.status === "available") { rel?.remove(); await go(); }
      else if (app === "link") { box?.remove(); box = null; }
      else if (r.status === "error") await fail(r);
      else if (app === "failed" && r.status !== "store") show(EH(I18N.t("update.panel.failed")), [["again", I18N.t("update.panel.retry")], closeBtn()]);
      else if (r.status === "store") show(EH(I18N.t("update.store")), [closeBtn()]);
      else if (r.status === "newapp") show(EH(I18N.t("update.newapp", { min: r.min })), [closeBtn()]);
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
  const row = () => live() ? `<div class="imp-fld" title="${I18N.t("update.settings.title")}"><span>${I18N.t("update.settings.label")}</span><button id="uip-upd" class="imp-ib" type="button" aria-label="${I18N.t("update.settings.button")}" title="${I18N.t("update.settings.button")}">${window.IMPCOMP ? IMPCOMP.GICON.update : ""}</button></div>`
    + (window.IMPCOMP && !store ? IMPCOMP.sw(I18N.t("build.settings.label"), I18N.t("build.settings.title"), 'id="uip-build"', buildOn(), "") : "") : "";
  const bind = d => {
    const b = d.querySelector("#uip-upd"); if (b) b.onclick = () => {
      d.remove(); check(false);
      if (box?.isConnected) {
        box.setAttribute("data-from-settings", "");
        focusNotice();
      } else document.getElementById("np-set")?.focus();
    };
    const s = /** @type {HTMLInputElement | null} */ (d.querySelector("#uip-build"));
    if (s) s.onchange = () => {
      try { if (s.checked) localStorage.setItem(NOMI.KEY("build.on"), "1"); else localStorage.removeItem(NOMI.KEY("build.on")); } catch (_) { /* optional */ }
      if (typeof DESKUPDAUTO !== "undefined") DESKUPDAUTO.cancel();
      ["buildbox", "relbox", "updchip"].forEach(i => document.getElementById(i)?.remove());      // what they offer may not hold any more: asked again
      release(true);
    };
  };

  const getLink = href => { const a = document.createElement("a"); a.href = href; a.target = "_blank"; a.rel = "noopener noreferrer"; a.textContent = I18N.t("release.get"); return a; };
  // Small corner notice (release or build of main): text, download link, Close; Close remembers `seenVal` under `seenKey`.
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
    btn.onclick = () => { if (seenKey) try { localStorage.setItem(NOMI.KEY(seenKey), seenVal); } catch (_) { /* optional */ } shut(); };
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
  const daily = (k, cmd, force) => due(k, force) ? call(cmd) : Promise.resolve(null);
  const seenOf = k => { try { return localStorage.getItem(NOMI.KEY(k + ".seen")) || ""; } catch (_) { return ""; } };

  // A newer app version is always downloaded in the background, except while Light mode holds background work (leggera.js: battery,
  // data saving): then the install click downloads it. The old switch is gone: its stored value is dropped without a word.
  try { localStorage.removeItem(NOMI.KEY("bg.off")); } catch (_) { /* storage blocked */ }
  const bgOn = () => !(window.LEGGERA && LEGGERA.on());
  // Newer release of the app: aggiorna-app.js
  // The updater's own check (latest.json of the latest release, a plain download) runs at every start: a release published after the day's
  // check would otherwise wait up to 24 h. Only the fallback question to GitHub's API (rate-limited) stays once a day (`daily`).
  // Not behind SITO_PUBBLICO.scaricaApp (what the public site shows its visitors): there it was off in the app too, and no installed copy ever offered a new version.
  // The answer: "install" (its box or chip is up), "link", "failed" or "" (nothing newer).
  async function release(force, manual = false) {
    if (!live()) return "";
    const c = { call, transfer, panel, manual, corner, getLink, seenOf, pages, T, REL_LATEST, BUILD_PAGE, bgOn, builds: buildOn(), daily: due("rel", force), got: "" };
    try {
      await loadScript("aggiorna-app.js");
      const s = await DESKUPDAPP.release(c, force);
      if (!(s && s.builds)) build(force);
    } catch (_) { return "failed"; }
    return c.got;
  }

  // Opt-in (Settings switch, qqq.build.on, off by default): the builds of main of the pre-release app-prebuilt. The app installs them as it does a release
  // (selfupdate_check with `builds`); this link is for a copy that cannot: the native side (command build_check) compares the commit the binary was
  // built from with the tiny asset of that pre-release; closed = qqq.build.seen.
  const buildOn = () => { try { return localStorage.getItem(NOMI.KEY("build.on")) === "1"; } catch (_) { return false; } };
  async function build(force) {
    if (!live() || !buildOn()) return;
    const r = await daily("build", "build_check", force);
    if (!r || r.status !== "newer" || !/^[0-9a-f]{12}$/.test(r.commit || "") || r.commit === seenOf("build")) return;
    corner("buildbox", I18N.t("build.new", { commit: r.commit, date: r.date }), BUILD_PAGE, "build.seen", r.commit);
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
  return { row, bind, check, release, build, state, auto };
})();
