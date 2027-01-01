// @ts-strict
"use strict";
// Lazy (loadScript("aggiorna-app.js")) from aggiorna.js: the notice of a newer release of the desktop app. Where the binary can update itself
// (Tauri updater, our own key; crates/mzlab-desktop/src/selfupdate_app.rs) it has «Install and relaunch» and the page of what changed: the download link comes only after a failure.
// Otherwise (a build without the key, a disk that cannot be written, an older binary) only the download link, with the reason (command release_check, GitHub's
// public releases API). Closed: the self-update box collapses to a lasting chip (qqq.rel.pending = the version waiting); the plain link notice stays closed for
// a version = qqq.rel.seen. With the download ready and no file open the app relaunches by itself: aggiorna-auto.js.
// Quiet (owner, 28 Dec 2026): by itself the notice waits for the end of the download, and where closing mzLab installs it only the chip shows. The box opens by itself, once a
// week at most, only where a click is needed (a password, a move to another folder).
// The lasting chip: bottom right, a pill with the download icon and «New version available»; the click opens the box again.
/** @param {HTMLElement} host @param {() => void} onOpen */
const updChip = (host, onOpen) => {
  const b = document.createElement("button"); b.id = "updchip"; b.type = "button"; b.className = "updchip";
  b.setAttribute("aria-label", I18N.t("selfupdate.chip.aria"));
  b.style.cssText = "display:inline-flex;align-items:center;gap:6px;min-height:28px;padding:4px 10px;border:1px solid var(--line);border-radius:14px;background:var(--panel);color:var(--ink);box-shadow:0 2px 8px rgba(0,0,0,.2);cursor:pointer";
  b.innerHTML = '<svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M8 2v8M4.5 7 8 10.5 11.5 7M3 13.5h10"/></svg><span class="lb"></span>';
  /** @type {HTMLElement} */ (b.querySelector(".lb")).textContent = I18N.t("selfupdate.chip");
  b.onclick = () => {
    const held = document.activeElement === b;
    b.remove(); onOpen();
    const notice = document.getElementById("relbox");
    if (held && notice) { notice.tabIndex = -1; notice.focus(); }
  };
  host.append(b);
};
// a build of main has its time in the number (tools/note_app_main.py): that is what the user reads
const updShown = (/** @type {string} */ v) => { const m = /-main\.(\d{4})(\d\d)(\d\d)(\d\d)(\d\d)$/.exec(v); return m ? I18N.t("build.name", { date: `${m[1]}-${m[2]}-${m[3]} ${m[4]}:${m[5]}` }) : v; };
// The check, then what `offer` draws. The last check wins: neither an earlier answer that comes late nor the timer of its box draws anything
/** @param {(c: Bag, force: boolean, s: Bag | null, last: () => boolean) => Promise<void>} offer */
const updAsk = offer => {
  let turn = 0;
  return async (/** @type {Bag} */ c, /** @type {boolean} */ force) => {
    const mine = ++turn; c.shown = updShown;
    const s = await c.call("selfupdate_check", { silent: !force, builds: c.builds });
    if (mine === turn) await offer(c, force, s, () => mine === turn);
    return s;
  };
};
// The box while the version downloads: a real bar, then the words of every update; the click only installs. Closing the box
// keeps the download; retrying a failed transfer does not install it.
/** What a failed download or install says; for a full disk, what to do. @param {Bag | null | undefined} r */
const updFailed = r => r?.full ? I18N.t("selfupdate.full") : I18N.t("selfupdate.error") + (r?.detail ? ` (${r.detail})` : "");
/** @param {Bag} c @param {HTMLElement} msg @param {HTMLButtonElement} go @param {() => Promise<Bag>} fetched @param {string} version */
async function updBackground(c, msg, go, fetched, version) {
  go.disabled = true;
  const install = go.onclick;
  const meter = c.transfer(msg, version);
  const un = await c.T().event?.listen("selfupdate-progress", (/** @type {Bag} */ e) => meter.tick(e.payload.bytes, e.payload.total));
  const r = await fetched();
  if (un) un();
  meter.end();
  if (!msg.isConnected) return;
  if (r && r.status === "ready") {
    msg.textContent = I18N.t(r.at_close ? "update.ready" : "update.ready.click");
    if (go.nextElementSibling) go.nextElementSibling.textContent = I18N.t("update.panel.keep");
  } else if (!r || r.status === "error") {
    go.textContent = I18N.t("update.panel.retry");
    go.onclick = () => {
      go.onclick = install; go.textContent = I18N.t("selfupdate.install");
      updBackground(c, msg, go, fetched, version);
    };
    msg.textContent = updFailed(r);
  } else msg.textContent = I18N.t("release.new", { version });
  go.disabled = false;
}
const DESKUPDAPP = (() => {
  /** @param {Bag} c @param {boolean} force @param {Bag | null} s what the native side found @param {() => boolean} last still the last check */
  async function offer(c, force, s, last) {
    const pend = (/** @type {string} */ v) => { try { if (v) localStorage.setItem(NOMI.KEY("rel.pending"), v); else localStorage.removeItem(NOMI.KEY("rel.pending")); } catch (_) { /* optional */ } };
    if (s && (s.status === "none" || s.status === "skipped")) { pend(""); document.getElementById("updchip")?.remove(); }
    if (s && s.rolled) c.corner("rolledbox", I18N.t("selfupdate.rolled", { version: updShown(s.rolled.version), back: updShown(s.rolled.back_to) }), "", "rolled.seen", s.rolled.version);
    if (s && s.status === "newer" && s.version) {
      pend(s.version); c.got = "install";
      // Closing the box only collapses it to the chip: the version stays visible until it is installed
      const chip = () => { if (last() && !document.getElementById("updchip") && !document.getElementById("relbox")) updChip(c.panel(), open); };
      // one download per notice, whether the box is open or only the chip; a failed one is asked again when the box opens
      let /** @type {Promise<Bag> | null} */ kept = null;
      const fetched = () => kept ||= c.call("selfupdate_prefetch").then((/** @type {Bag} */ r) => {
        if (!r || r.status !== "ready") kept = null;
        else if (r.alone) loadScript("aggiorna-auto.js").then(() => DESKUPDAUTO.watch(c, s.version, chip, (msg, go) => install(c, msg, go, s.version)), () => {});
        return r;
      });
      const open = () => {
      document.getElementById("updchip")?.remove();
      const d = /** @type {HTMLElement} */ (c.corner("relbox", I18N.t("release.new", { version: updShown(s.version) }), "", "", "", chip));
      const msg = /** @type {HTMLElement} */ (d.firstChild), bar = /** @type {HTMLElement} */ (d.lastChild);
      const go = document.createElement("button"); go.type = "button"; go.textContent = I18N.t("selfupdate.install");
      go.onclick = () => install(c, msg, go, s.version);
      bar.prepend(go);
      const news = c.getLink(c.REL_LATEST); news.textContent = I18N.t("selfupdate.news", { version: updShown(s.version) });
      news.style.cssText = "display:inline-block;color:var(--muted);margin-top:4px"; bar.before(news);
      const hint = s.hint === "password" ? I18N.t("selfupdate.hint.password") : s.hint === "move" ? I18N.t("selfupdate.hint.move") : "";
      if (hint) { const h = document.createElement("div"); h.style.cssText = "color:var(--muted);margin-top:4px"; h.textContent = hint; bar.before(h); }
      if (c.bgOn()) updBackground(c, msg, go, fetched, updShown(s.version));
      };
      if (force) { open(); return; }
      if (!c.bgOn()) { chip(); return; }      // Light mode: the click downloads
      const r = await fetched();
      if (!last() || !r || r.status !== "ready" || document.getElementById("relbox")) return;      // failed: the next start asks again
      const at = NOMI.KEY("rel.box.at");
      if (r.at_close || c.seenOf("rel.box") === s.version || Date.now() - Number(localStorage.getItem(at) || 0) < 7 * 864e5) { chip(); return; }
      open();
      try { localStorage.setItem(NOMI.KEY("rel.box.seen"), s.version); localStorage.setItem(at, String(Date.now())); } catch (_) { /* optional */ }
      return;
    }
    if (s && (s.status === "none" || s.status === "skipped")) return;
    if (!c.daily) return;
    const r = await c.call("release_check");
    if (!last()) return;
    if (c.manual && (!r || r.status !== "newer") && (!s || s.status === "error" || !r || r.status === "error")) { c.got = "failed"; return; }
    if (!r || r.status !== "newer" || !r.version || !c.manual && r.version === c.seenOf("rel")) return;
    c.got = "link";
    const why = s && s.why === "readonly" ? " " + I18N.t("selfupdate.off.readonly") : s && s.why === "package" ? " " + I18N.t("selfupdate.off.package") : "";
    c.corner("relbox", I18N.t("release.new", { version: r.version }) + "." + why, c.REL_LATEST, "rel.seen", r.version);
  }
  /** @param {Bag} c @param {HTMLElement} msg @param {HTMLButtonElement} go @param {string} version */
  async function install(c, msg, go, version) {
    const orig = msg.textContent, hadFocus = document.activeElement === go; go.disabled = true;
    await loadScript("update-restart.js"); if (!(await DESKRESTART.ready())) { go.disabled = false; return; }      // unsaved work is asked about; the session comes back
    msg.textContent = I18N.t("update.checking");
    const busy = await c.call("selfupdate_busy");    // jobs running: ask before the install cuts them («Later» restores the box itself)
    const cmd = busy && busy.total > 0 ? (await loadScript("aggiorna-lavori.js"), await DESKUPDBUSY.choose(c, msg, go, busy, orig, hadFocus)) : "selfupdate_install";
    const meter = cmd && c.transfer(msg, updShown(version));
    if (cmd) await c.pages();      // the same restart shows them
    const un = cmd && await c.T().event?.listen("selfupdate-progress", (/** @type {Bag} */ e) => meter.tick(e.payload.bytes, e.payload.total));
    const r = cmd ? await c.call(cmd) : { status: "cancelled" };
    if (un) un();
    if (meter) meter.end();
    if (r && r.status === "restarting") { msg.textContent = I18N.t("selfupdate.restarting"); return; }
    DESKRESTART.unmark(); if (r && r.status === "cancelled") return;
    msg.textContent = updFailed(r);
    if (!r?.full) { go.replaceWith(c.getLink(c.REL_LATEST)); return; }
    go.disabled = false; if (hadFocus) go.focus();      // the same button tries again once there is room
  }
  return { release: updAsk(offer) };
})();
