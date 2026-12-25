// @ts-check
// Copy, cut, paste and "select molecule" of the Draw editor for a finger (Ketcher in the iframe `d`; page only: no Rust, no CLI route).
// Reuses Ketcher: its own copy / cut buttons fill the system clipboard AND an internal clipboard here (the same KET + molfile, so atoms, bonds, charges, stereo,
// isotopes, labels and annotations survive even when the browser refuses the system clipboard); paste feeds Ketcher's paste handler (a synthetic `paste`
// event, because its toolbar button refuses to read the clipboard) and its paste tool shows the structure on the cursor until the drop. On a touch screen a
// copy "arms" the paste: the next tap drops the structure centred on the finger, a drag adjusts it before the release.
const CANVAS = '[class*="StructEditor-module_canvas"]';
const wait = (/** @type {number} */ ms) => new Promise(r => setTimeout(r, ms));
const CHIP = "tp-paste-chip";
/** @type {((e: KeyboardEvent) => void) | null} the page-level Esc of the latest mount: the next mount replaces it, never adds to it */
let docEsc = null;

/** state shared by the pieces below: the internal clipboard, a counter of the copies kept, one of the copies begun, the write the system clipboard has not finished yet,
 * the paste-feed flag, the click-swallow deadline
 * @typedef {{ clip: Record<string, string> | null, stamp: number, begun: number, lastWrite: number, writing: Promise<void> | null, feeding: boolean, holdClick: number }} AppState */
/** Ketcher hands every type of a copy ("web chemical/...") to the constructor of the clipboard item, and may then write the molfile alone: it does so in every browser with a
 * `presentationStyle`. So the types are read here and `keep` gets all of them for the internal clipboard. An older Firefox refuses the custom types (the constructor throws, so
 * nothing was copied and a cut lost the structure): there the item is made of the types the browser takes. Firefox 153 takes them here and refuses them in `write`.
 * @param {any} w  @param {() => (((t: Record<string, string>) => void) | null)} begin  a copy begins: gives its `keep`, or null for the item of our own paste
 * @returns {WeakSet<object>} the items whose types are all kept: the plain text read from one of them must not take their place */
export function plainItems(w, begin) {
  const whole = new WeakSet();
  const Item = w.ClipboardItem, custom = (/** @type {string} */ ty) => ty.startsWith("web ");
  if (!Item) return whole;
  let refused = false;
  try { new Item({ "web chemical/x-mdl-molfile": new w.Blob([""]) }); } catch (_) { refused = true; }
  // a Proxy, not a subclass: the items the browser reads from the clipboard must stay `instanceof ClipboardItem` for Ketcher's paste
  w.ClipboardItem = new Proxy(Item, { construct(T, [data, ...a]) {
    const e = Object.entries(data), few = e.filter(([ty]) => !custom(ty));
    if (!few.length || few.length === e.length) return new T(data, ...a);
    const item = new T(refused ? Object.fromEntries(few) : data, ...a);
    const keep = begin();
    if (keep) Promise.all(e.map(async ([ty, v]) => [ty, await new w.Response(await v).text()])).then(t => { whole.add(item); keep(Object.fromEntries(t)); }, () => {});
    return item;
  } });
  return whole;
}

/** Ketcher copies with the async clipboard API (or a copy event for Ctrl+C): both are seen here before the browser may refuse them
 * @param {any} w  @param {AppState} S */
export function capture(w, S) {
  const remember = (/** @type {Record<string, string>} */ t) => { if (t && Object.keys(t).length) { S.clip = t; S.stamp++; } };
  const cb = w.navigator && w.navigator.clipboard;
  // the types are read later than the copy: an older copy that ends last must not take the place of a newer one
  const latest = () => { const n = S.begun; return () => S.begun === n; };
  const whole = plainItems(w, () => {
    if (S.feeding) return null;
    S.begun++; const mine = latest();
    return t => { if (!mine()) return; S.lastWrite = Date.now(); remember(t); };
  });
  if (cb) {
    const ow = cb.write && cb.write.bind(cb), ot = cb.writeText && cb.writeText.bind(cb);
    const write = async (/** @type {any[]} */ items) => {
      const mine = latest();
      try { const t = /** @type {Record<string, string>} */ ({}); for (const it of items) for (const ty of it.types) t[ty] = await (await it.getType(ty)).text(); if (mine()) { S.lastWrite = Date.now(); if (!items.some(it => whole.has(it))) remember(t); } } catch (_) { /* the system clipboard still gets it */ }
      return ow(items);
    };
    if (ow) cb.write = (/** @type {any[]} */ items) => {
      const done = write(items), mine = done.then(() => {}, () => {}).then(() => { if (S.writing === mine) S.writing = null; });
      S.writing = mine;
      return done;
    };
    // Ketcher's paste reads the clipboard through the async API (a `paste` event alone is not enough): while a paste of ours runs, it is given the internal clipboard.
    // So is a Ctrl+V pressed before the copy just made has reached the system clipboard: read there, it was empty (nothing pasted, a cut lost) or still held an older copy
    const or = cb.read && cb.read.bind(cb), ort = cb.readText && cb.readText.bind(cb);
    const own = () => {
      const was = S.feeding; S.feeding = true;          // an item made here is not a copy
      try { return [new w.ClipboardItem(Object.fromEntries(Object.entries(S.clip || {}).map(([k, v]) => [k, new Blob([v], { type: k.replace(/^web /, "") })])))]; } finally { S.feeding = was; }
    };
    if (or) cb.read = async (/** @type {any[]} */ ...a) => { if (S.feeding && S.clip) return own(); if (!S.writing) return or(...a); await S.writing; return S.clip ? own() : or(...a); };
    if (ort) cb.readText = async (/** @type {any[]} */ ...a) => { if (S.feeding && S.clip) return S.clip["text/plain"] || ""; if (!S.writing) return ort(...a); await S.writing; return S.clip ? S.clip["text/plain"] || "" : ort(...a); };
    if (ot) cb.writeText = async (/** @type {string} */ s) => { if (Date.now() - S.lastWrite > 500) remember({ "text/plain": s }); return ot(s); };   // a plain copy right after a typed one never downgrades it
  }
  for (const t of ["copy", "cut"]) w.addEventListener(t, (/** @type {ClipboardEvent} */ e) => {
    const cd = e.clipboardData; if (!cd || !cd.types || !cd.types.length) return;
    /** @type {Record<string, string>} */ const o = {}; for (const ty of cd.types) { try { o[ty] = cd.getData(ty); } catch (_) { /* not readable */ } } S.begun++; S.lastWrite = Date.now(); remember(o);
  });
}

/** touch: armed paste (a tap drops, a drag adjusts)
 * @param {Document} d  @param {any} w  @param {HTMLIFrameElement} fr  @param {AppState} S
 * @param {() => Promise<boolean>} startPaste  @param {(t: string, x: number, y: number) => void} fire */
function touchPaste(d, w, fr, S, startPaste, fire) {
  let armed = false;
  /** @type {{ id: number, x: number, y: number, ready: Promise<boolean> } | null} */
  let g = null;
  let chip = /** @type {HTMLElement | null} */ (null);
  document.getElementById(CHIP)?.remove();                  // a «Try again» mounts this again: the chip of the old frame goes, so there is one
  if (docEsc) document.removeEventListener("keydown", docEsc, true);
  const W = /** @type {any} */ (window), tr = (/** @type {string} */ k) => (W.I18N ? W.I18N.t(k) : k);
  function showChip() {
    if (!chip) {
      chip = document.createElement("div"); chip.id = CHIP; chip.setAttribute("role", "status");
      const sp = document.createElement("span"), b = document.createElement("button"); b.type = "button";
      b.addEventListener("click", () => disarm()); chip.append(sp, b); document.body.appendChild(chip);
    }
    const sp = /** @type {HTMLElement} */ (chip.firstElementChild), b = /** @type {HTMLElement} */ (chip.lastElementChild);
    sp.textContent = tr("draw.paste.armed"); b.textContent = tr("draw.paste.cancel"); b.title = tr("draw.paste.cancel.title");
    const r = fr.getBoundingClientRect(); chip.style.top = Math.max(8, r.top + 12) + "px"; chip.style.left = r.left + r.width / 2 + "px"; chip.hidden = false;
  }
  function disarm() { armed = false; if (chip) chip.hidden = true; }
  function arm() { if (!S.clip) return false; armed = true; showChip(); return true; }

  w.addEventListener("pointerdown", (/** @type {PointerEvent} */ e) => {
    if (!armed || e.pointerType === "mouse" || !e.isTrusted || g) return;
    const el = /** @type {Element | null} */ (e.target); if (!el || !el.closest || !el.closest(CANVAS)) return;
    e.preventDefault(); e.stopImmediatePropagation(); disarm(); S.holdClick = Date.now() + 60000;
    g = { id: e.pointerId, x: e.clientX, y: e.clientY, ready: startPaste() };
    const mine = g; mine.ready.then(ok => { if (ok && g === mine) { fire("mousemove", mine.x, mine.y); fire("mousemove", mine.x, mine.y); } });
  }, true);
  w.addEventListener("pointermove", (/** @type {PointerEvent} */ e) => {
    if (!g || e.pointerId !== g.id) return;
    const mine = g; mine.x = e.clientX; mine.y = e.clientY; e.preventDefault(); mine.ready.then(ok => { if (ok && g === mine) fire("mousemove", mine.x, mine.y); });
  }, true);
  const end = async (/** @type {PointerEvent} */ e) => {
    if (!g || e.pointerId !== g.id) return;
    const mine = g; g = null; mine.x = e.clientX || mine.x; mine.y = e.clientY || mine.y;
    if (await mine.ready) { fire("mousemove", mine.x, mine.y); await wait(20); fire("mousedown", mine.x, mine.y); fire("mouseup", mine.x, mine.y); }
    else if (W.toast) W.toast(tr("draw.paste.fail"));
    S.holdClick = Date.now() + 700;
  };
  w.addEventListener("pointerup", end, true); w.addEventListener("pointercancel", end, true);
  // the browser's own click after the lift would select or clear what the drop has just placed
  w.addEventListener("click", (/** @type {Event} */ e) => { if (Date.now() < S.holdClick) { e.stopImmediatePropagation(); e.preventDefault(); } }, true);
  d.addEventListener("keydown", (/** @type {KeyboardEvent} */ e) => { if (e.key === "Escape") disarm(); }, true);
  docEsc = (/** @type {KeyboardEvent} */ e) => { if (e.key === "Escape" && armed) disarm(); };
  document.addEventListener("keydown", docEsc, true);
  return { armed: () => armed, arm, disarm };
}

/** the whole molecule under a tap
 * @param {any} K  @param {any} ev */
function moleculeAt(K, ev) {
    const st = K.editor.struct(); /** @type {any} */ let hit = null;
    try { hit = K.editor.findItem(ev, ["atoms", "bonds"]); } catch (_) { /* no hit-test */ }
    if (!hit) return null;
    let aid = hit.id; if (hit.map === "bonds") { const b = st.bonds.get(hit.id); if (!b) return null; aid = b.begin; }
    const a = st.atoms.get(aid); if (!a) return null;
    /** @type {number[]} */ const atoms = [];
    /** @type {number[]} */ const bonds = [];
    st.atoms.forEach((/** @type {any} */ x, /** @type {number} */ id) => { if (x.fragment === a.fragment) atoms.push(id); });
    st.bonds.forEach((/** @type {any} */ b, /** @type {number} */ id) => { const A = st.atoms.get(b.begin); if (A && A.fragment === a.fragment) bonds.push(id); });
    return { atoms, bonds };
}

/** @param {Document} d  the Ketcher document
 * @param {any} K  the ketcher object
 * @param {HTMLIFrameElement} fr
 * @param {{ molfile?: (ids: number[]) => Promise<string> | string }} deps */
export function initAppunti(d, K, fr, deps = {}) {
  const w = /** @type {any} */ (d.defaultView);
  if (w.__tpAppunti) return w.__tpAppunti;
  /** @type {AppState} */ const S = { clip: null, stamp: 0, begun: 0, lastWrite: 0, writing: null, feeding: false, holdClick: 0 };
  capture(w, S);
  const remember = (/** @type {Record<string, string>} */ t) => { S.clip = t; S.stamp++; };
  const selection = () => (K.editor.selection() || {});
  const hasSel = () => Object.values(selection()).some(v => Array.isArray(v) && v.length > 0);
  const mark = () => { const st = K.editor.struct(); return `${K.editor.historyPtr}:${st.atoms.size}:${st.bonds.size}`; };
  const fire = (/** @type {string} */ type, /** @type {number} */ x, /** @type {number} */ y) => {
    const el = d.elementFromPoint(x, y) || d.body;
    el.dispatchEvent(new w.MouseEvent(type, { bubbles: true, cancelable: true, view: w, clientX: x, clientY: y, button: 0, buttons: type === "mousedown" ? 1 : 0 }));
  };
  // a toolbar button of Ketcher is enabled a moment after the selection changes
  async function press(/** @type {string} */ id) {
    for (let i = 0; i < 24; i++) { const b = /** @type {HTMLButtonElement | null} */ (d.querySelector(`[data-testid=${id}]`)); if (b && !b.disabled) { b.click(); return true; } await wait(25); }
    return false;
  }
  async function viaButton(/** @type {string} */ id) {
    if (!hasSel()) return false;
    const s0 = S.stamp; if (!(await press(id))) return false;
    for (let i = 0; i < 20 && S.stamp === s0; i++) await wait(25);
    if (S.stamp === s0 && deps.molfile) {                     // Ketcher did not hand the data over: the molfile of the selection (no annotations) is the closest copy
      const ids = [...(selection().atoms || [])]; if (ids.length) { try { remember({ "text/plain": String(await deps.molfile(ids)) }); } catch (_) { /* nothing to keep */ } }
    }
    return S.stamp !== s0;
  }

  // ---- paste: Ketcher's own paste handler, fed from the internal clipboard
  async function startPaste() {
    if (!S.clip) return false;
    const before = mark(); S.feeding = true;
    try {
      (d.querySelector(".cliparea,[data-cliparea]") || d.body).dispatchEvent(new w.ClipboardEvent("paste", { clipboardData: new w.DataTransfer(), bubbles: true, cancelable: true }));
      for (let i = 0; i < 80; i++) { if (mark() !== before) return true; await wait(25); }
      return false;
    } finally { S.feeding = false; }
  }
  // the structure follows the pointer from the first move; the drop is a click
  async function place(/** @type {number} */ x, /** @type {number} */ y, /** @type {boolean} */ drop) {
    if (!(await startPaste())) return false;
    fire("mousemove", x, y); await wait(30); fire("mousemove", x, y);
    if (drop) { await wait(30); fire("mousedown", x, y); fire("mouseup", x, y); S.holdClick = Date.now() + 700; }
    return true;
  }
  const touch = touchPaste(d, w, fr, S, startPaste, fire);
  const covers = (/** @type {{ atoms: number[] }} */ m) => { const s = new Set(selection().atoms || []); return m.atoms.every(a => s.has(a)); };
  const eraseSel = () => { if (!hasSel()) return false; K.editor.tool("eraser"); const b = /** @type {HTMLElement | null} */ (d.querySelector("[data-testid=select-rectangle]")); if (b) b.click(); else K.editor.tool("select"); return true; };
  const api = {
    has: () => !!S.clip,
    types: () => (S.clip ? Object.fromEntries(Object.entries(S.clip).map(([k, v]) => [k, v.length])) : {}),
    armed: touch.armed,
    arm: touch.arm, disarm: touch.disarm,
    copy: () => viaButton("copy-button"),
    // a cut Ketcher did not carry out (its button needs the system clipboard) still takes the molecule out: the copy above is kept, the selection is erased here
    cut: async () => {
      const ok = await viaButton("cut-button");
      for (let i = 0; i < 12 && hasSel(); i++) await wait(25);
      if (hasSel()) eraseSel();
      return ok;
    },
    // Ketcher erases the selection the moment the eraser is chosen (a keydown we dispatch is ignored), then the selection tool comes back
    del: eraseSel,
    /** drop at the point (iframe coordinates) at once */
    pasteHere: (/** @type {number} */ x, /** @type {number} */ y) => place(x, y, true),
    /** a mouse: the structure follows the cursor and a click drops it */
    pasteAttached: (/** @type {number} */ x, /** @type {number} */ y) => place(x, y, false),
    moleculeAt: (/** @type {any} */ ev) => moleculeAt(K, ev),
    selectMolecule: (/** @type {{ atoms: number[], bonds: number[] }} */ m) => { K.editor.selection({ atoms: m.atoms, bonds: m.bonds }); },
    covers,
  };
  w.__tpAppunti = api;
  return api;
}

// Copy as PNG uses the system clipboard only. It must not arm Ketcher's paste tool.
export function pngSupported() {
  return typeof ClipboardItem === "function" && typeof navigator.clipboard?.write === "function" &&
    (typeof ClipboardItem.supports !== "function" || ClipboardItem.supports("image/png"));
}

export async function copyImage(/** @type {() => Promise<Blob>} */ generate) {
  let ok = false;
  try {
    // Safari needs the write in the original tap. Pass the content as a promise.
    const png = generate().then(blob => {
      if (!blob.size || blob.type !== "image/png") throw new Error("PNG required");
      return new Blob([blob], { type: blob.type });  // the source Blob belongs to the editor iframe
    });
    await clipboardCopy({ "image/png": png });
    ok = true;
  } catch (_) { /* failed generation or refused clipboard */ }
  if (window.toast) toast(I18N.t(ok ? "draw.copy.done" : "draw.copy.fail"));
}
