// @ts-strict
// A saved work opens and some of its files are missing or unreadable (moved, deleted, a damaged index): what belongs to the files that are here opens as usual,
// the rest waits aside in the notebook (NB.ui.away) with a notice, and comes back when the files are opened again. The integrations drawn on a panel that stays
// open wait on that panel (file-index.js). Page only: no engine route, no CLI command. Loaded by explore.js the first time a file is missing.
/** @typedef {Record<string, any>} Bag */
/** @typedef {{ files: Bag[], panels: Bag[], session: Bag[], idle: boolean, ref?: Bag[] }} Away  panels: the records of explore.js panelRec, their links are the objects themselves (`to`); idle: none of its files is here, so no panel opens on the files of another work */
const W = /** @type {any} */ (window), REL = ["link", "src", "dda", "dock", "duo"];
let away = /** @type {Away | null} */ (null), box = /** @type {HTMLElement | null} */ (null);
let known = /** @type {Set<string>} */ (new Set());
const ident = (/** @type {any} */ f) => `${f.file}|${f.sha256 || ""}`;
const isHere = (/** @type {string} */ name) => E.files.some((/** @type {any} */ f) => f.file === name && !f.gone);
/** The panel can open: its file is here (for a chromatogram, which names none: a file of its own work), and so is a file of its tab. @param {Bag} sp */
const canOpen = sp => (sp.k ? isHere(sp.k) : !sp.names || sp.names.some(isHere)) && (!sp.tab || E.files.some((/** @type {any} */ f) => !f.gone && f.kind === sp.tab));

const anyHere = (/** @type {Bag[]} */ files) => files.some(f => !f.gone && isHere(f.file));

/** Splits NB.ui before it is restored. The links of the records are places in the list `panels` followed by `away.panels`, before and after. */
export function part() {
  const u = NB.ui && typeof NB.ui === "object" ? NB.ui : {}, old = u.away && typeof u.away === "object" ? u.away : {};
  const uFiles = Array.isArray(u.files) ? u.files : [], uPanels = Array.isArray(u.panels) ? u.panels : [];
  const oldFiles = Array.isArray(old.files) ? old.files : [], oldPanels = Array.isArray(old.panels) ? old.panels : [], oldSession = Array.isArray(old.session) ? old.session : [];
  const files = [...uFiles, ...oldFiles], names = uFiles.map((/** @type {Bag} */ f) => f.file), entries = [...(Array.isArray(NB.session) ? NB.session : []), ...oldSession],
    session = entries.filter((e, i) => entries.findIndex(x => ident(x) === ident(e)) === i);      // one entry per file: the open one before the one that waited
  LAYOUT.under(oldPanels, uPanels);
  const all = [...uPanels, ...oldPanels].map(sp => ({ names, ...sp })), oldIdle = !!old.idle && !anyHere(oldFiles), idle = !anyHere(uFiles),
    open = all.filter((sp, i) => canOpen(sp) && !(i < uPanels.length ? idle : oldIdle)), wait = all.filter(sp => !open.includes(sp)), order = [...open, ...wait];
  for (const sp of all) for (const r of REL) if (sp[r] >= 0) sp[r] = order.indexOf(all[sp[r]]);
  const stay = files.filter(f => f.gone || isHere(f.file)), missing = files.filter(f => !stay.includes(f));
  const ref = u.ref && u.ref.k !== "auto" ? u.ref.k : old.ref?.[0]?.k;
  away = missing.length || wait.length ? { files: missing, panels: wait, session: session.filter(s => missing.some(f => f.file === s.file)), idle: idle || oldIdle, ref: ref && !isHere(ref) ? [{ k: ref }] : undefined } : null;
  W.SAMPLES.restore(session.filter(s => isHere(s.file)));
  known = new Set(E.files.map(ident));
  const cur = stay.findIndex(f => f.file === names[u.cur || 0]);
  NB.ui = { ...u, ref: ref && isHere(ref) ? { ...u.ref, k: ref } : u.ref, files: stay, cur: Math.max(0, cur), panels: open, away: away || undefined };
  notice();
}
/** The panels just opened, in the order of NB.ui.panels: from here the links of the waiting records are objects. @param {any[]} made */
export function bind(made) {
  if (!away) return;
  const order = [...made, ...away.panels];
  for (const sp of away.panels) sp.to = Object.fromEntries(REL.filter(r => sp[r] >= 0).map(r => [r, order[sp[r]]]));
}
/** The waiting part for the notebook, or undefined. */
export function save() {
  if (!away) return undefined;
  const order = [...E.panels.filter((/** @type {any} */ p) => !p._pre), ...away.panels];
  return { ...away, panels: away.panels.map(({ to, ...sp }) => ({ ...sp, ...Object.fromEntries(REL.filter(r => sp[r] != null).map(r => [r, order.indexOf(to?.[r])])) })) };
}
/** Files were added to the list: what waits takes the names of now, by content, before anything looks for its file by name (FILEIDX.follow). Only a file that was not here can be a waiting one. */
export function rename() {
  if (!away) return;
  SAVEDNAMES.follow(E.files.filter((/** @type {any} */ f) => !known.has(ident(f))), away.session, [away.files, away.panels, away.ref, E.panels.map((/** @type {any} */ p) => p.away), HIDDEN.all(), ST.order, FOLDERS.m]);
  known = new Set(E.files.map(ident));
}
/** The part that waited for the added files opens. */
export function back() {
  const a = away; if (!a) return;
  const here = a.files.filter(f => isHere(f.file)), ready = a.idle && !here.length ? [] : a.panels.filter(canOpen); if (!here.length && !ready.length) return;
  // the reference file of the work, unless the person chose another meanwhile
  const ref = E.files.findIndex((/** @type {any} */ f) => f.file === a.ref?.[0]?.k && !f.gone); if (ref >= 0) { if (/** @type {unknown} */ (S.ref.k) === "auto") /** @type {any} */ (S.ref).k = ref; delete a.ref; }
  a.idle = false; W.SAMPLES.restore(a.session.filter(s => isHere(s.file)));
  for (const sf of here) {
    const f = E.files.find((/** @type {any} */ x) => x.file === sf.file);
    Object.assign(f, { vis: sf.vis !== false, label: sf.label || f.label }, sf.ugrp ? { ugrp: sf.ugrp } : {}, sf.place >= 0 ? { place: sf.place } : {}, /^#[0-9a-f]{6}$/i.test(sf.color || "") ? { color: sf.color, colorSet: true } : {});
  }
  if (here.some(sf => sf.ugrp)) loadScript("groups.js").then(() => GROUPS.rowsFrom(here));
  W.syncBrowse?.();      // before the panels are drawn: the list is painted later, and with one file back they still followed the current one
  a.files = a.files.filter(f => !here.includes(f)); a.session = a.session.filter(s => !isHere(s.file)); a.panels = a.panels.filter(sp => !ready.includes(sp));
  const others = E.panels.slice(), made = new Map(ready.map(sp => [sp, reopenPanel(NBP.restoreSpectrum(sp))]));
  for (const [sp, p] of made) for (const r of REL) { const q = made.get(sp.to?.[r]) || sp.to?.[r]; p[r] = E.panels.includes(q) ? q.id : null; }
  if (made.size) { LAYOUT.under([...made.values()], others); fitWidth(); relayout(); }
  made.forEach(p => { if (p.type === "spec" && p.link) ctl(p); });
  if (!a.files.length && !a.panels.length) away = null;
  notice();
}
/** The list is another one: nothing waits. */
export function clear() { away = null; notice(); }

/** Names the files that are not here; a list still being opened file by file has nothing to say yet. @param {boolean} [rows] the sample table is complete: after a reload it is made after the list, and the saved list of the files left unticked there speaks for it until then */
export function notice(rows) {
  if (away && W.OPENNOW?.busy() > 0) { W.OPENNOW.idle().then(() => notice(rows)); return; }
  // one name for the parts of a file (Full Scan + MS2); a file not ticked in the sample table is not missing: its box, or the switch of resolution there, opens it
  const aside = new Set(rows || ST.files.length ? ST.files.filter((/** @type {any} */ f) => f.kind in GORD && !f.use).map((/** @type {any} */ f) => f.name) : NB.ui?.aside);
  const names = [...new Set((away?.files || []).map(f => fileBase(f.file)))].filter(n => !aside.has(n)).map(n => SAVEDNAMES.shown(n));
  box?.remove(); box = null; if (!names.length) return;
  const d = box = document.createElement("div"); d.id = "session-away"; d.setAttribute("role", "status");
  d.style.cssText = "position:fixed;right:12px;bottom:12px;z-index:6900;max-width:320px;background:var(--panel);color:var(--ink);border:1px solid var(--line);border-radius:6px;padding:8px 10px;box-shadow:0 2px 8px rgba(0,0,0,.2);overflow-wrap:anywhere";
  const msg = document.createElement("div"), bar = document.createElement("div"), close = document.createElement("button");
  const more = names.length - 5; msg.textContent = I18N.t("session.away", { files: names.slice(0, 5).join(", ") + (more > 0 ? ` (+${more})` : "") });
  bar.style.cssText = "display:flex;margin-top:6px;justify-content:flex-end"; close.type = "button"; close.textContent = I18N.t("update.close"); close.onclick = () => { d.remove(); if (box === d) box = null; };
  bar.append(close); d.append(msg, bar); document.body.appendChild(d);
}
