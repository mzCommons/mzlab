// @ts-strict
// @ts-noany
// Search box for a molecule (the page's combobox, combobox.js): types a name, a formula or a mass and shows the molecules of the database (the one search of the engine).
// The caller gives every text (`texts`), so a tool shows its own language; an optional «Manage» button opens the window «Molecules». Used by the tools that need a
// molecule (Tabui, Infusion MSn, ...) and by tests/e2e_molecules_ui.py.
import { search } from "./molecules-archive.js";

// the one combobox of the page (combobox.js, classic script, lazy): top-level await, so `field` stays synchronous for its callers
if (typeof window !== "undefined" && /** @type {any} */ (window).loadScript) await /** @type {any} */ (window).loadScript("combobox.js");      // not in a test of pure helpers under Node

/** @typedef {import("./molecules-archive.js").Found} Found */
/**
 * @typedef {{ label: string, placeholder?: string, none: string, count: (n: number) => string, manage?: string, levels?: { imported: string, user: string } }} FieldTexts
 * @typedef {{ texts: FieldTexts, onPick: (m: Found) => void, limit?: number, ppm?: number, wide?: boolean, prepare?: (t: string) => Promise<string>, manage?: (() => void) | null, value?: string, display?: (name: string) => string, input?: HTMLInputElement, skip?: (t: string) => Promise<boolean> }} FieldOptions
 */

const STYLE_ID = "molc-style";
const CSS = `.molc{position:relative;display:flex;flex-direction:column;gap:4px;max-width:420px}
.molc label{font-size:.875rem;font-weight:600;color:var(--ink)}
.molc input{font:inherit;color:var(--ink);background:var(--bg);border:1px solid var(--line);border-radius:6px;padding:6px 8px;min-height:32px;box-sizing:border-box;width:100%}
.molc input:focus-visible,.molc .molc-man:focus-visible{outline:2px solid var(--accent);outline-offset:2px}
.molc ul{position:absolute;top:100%;left:0;right:0;z-index:6100;margin:2px 0 0;min-width:0;box-sizing:border-box;padding:0;list-style:none;max-height:260px;overflow:auto;background:var(--panel);color:var(--ink);border:1px solid var(--line);border-radius:6px;box-shadow:0 4px 14px rgba(0,0,0,.2)}
.molc ul[hidden]{display:none}
.molc li{display:flex;flex-wrap:wrap;gap:2px 10px;align-items:baseline;padding:6px 10px;min-height:24px;cursor:pointer}
.molc .molc-n{flex:1 1 auto;min-width:0;max-width:100%;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}   /* the name comes first and is the last to be cut; mass, then formula, wrap to a second line when the row is short */
.molc li[aria-selected=true]{background:var(--sel);outline:2px solid var(--accent);outline-offset:-2px}
.molc .molc-o{order:1;font-size:.75rem;color:var(--ink);border:1px solid var(--line);border-radius:4px;padding:0 6px;white-space:nowrap}
.molc .molc-f,.molc .molc-m{color:var(--muted);font-size:.8125rem;white-space:nowrap}
.molc .molc-m{order:2;flex:none}
.molc .molc-f{order:3;min-width:0;max-width:100%;overflow:hidden;text-overflow:ellipsis}   /* the formula is the first thing to be cut */
.molc .molc-man{align-self:flex-start;background:none;border:0;padding:4px 0;min-height:24px;font:inherit;font-size:.8125rem;color:var(--accent);text-decoration:underline;cursor:pointer}
.molc .molc-sr{position:absolute;width:1px;height:1px;margin:-1px;padding:0;overflow:hidden;clip:rect(0 0 0 0);white-space:nowrap;border:0}
.molc.molc-existing{flex:1;min-width:0;max-width:none}
@media (pointer:coarse){.molc li{min-height:40px}.molc input{min-height:40px}.molc .molc-man{min-height:40px}}`;

let seq = 0;

/** The elements of the box: label, input, listbox and the status line that the screen readers hear; `-i`, `-b`, `-l` ids tie them with ARIA. */
function build(/** @type {string} */ id, /** @type {FieldTexts} */ texts, /** @type {HTMLInputElement | undefined} */ existing) {
  const el = (/** @type {string} */ tag, /** @type {Record<string, string>} */ attr) => {
    const e = document.createElement(tag);
    for (const k in attr) e.setAttribute(k, attr[k]);
    return e;
  };
  const root = el("div", { class: "molc" });
  const aria = { role: "combobox", "aria-autocomplete": "list", "aria-expanded": "false", "aria-controls": id + "-b", autocomplete: "off", spellcheck: "false" };
  const list = el("ul", { id: id + "-b", role: "listbox", ...(existing ? { "aria-label": texts.label } : { "aria-labelledby": id + "-l" }) });
  list.hidden = true;
  const status = el("span", { class: "molc-sr", role: "status", "aria-live": "polite" });
  if (existing) {                       // an input of the page (already labelled there) becomes the combobox; it keeps its id and its place
    for (const k in aria) existing.setAttribute(k, aria[/** @type {keyof typeof aria} */ (k)]);
    root.classList.add("molc-existing");
    existing.replaceWith(root);
    root.append(existing, list, status);
    return { root, input: existing, list, status };
  }
  const label = el("label", { id: id + "-l", for: id + "-i" });
  label.textContent = texts.label;
  const input = /** @type {HTMLInputElement} */ (el("input", { id: id + "-i", type: "text", ...aria }));
  if (texts.placeholder) input.placeholder = texts.placeholder;
  root.append(label, input, list, status);
  return { root, input, list, status };
}

/** The chip with the origin of a molecule the person added (imported or own); the catalogue is the default and says nothing. */
function originChip(/** @type {HTMLElement} */ li, /** @type {Found} */ m, /** @type {FieldTexts} */ texts) {
  const origin = texts.levels && (m.level === "user" || m.level === "imported") ? texts.levels[m.level] : "";
  if (!origin) return;
  const o = document.createElement("span");
  o.className = "molc-o"; o.textContent = origin;
  li.classList.add("molc-lv"); li.append(o);
}

/** The formula as html with its counts as subscripts: the page's formatter (fmtFormula, explore.js, escapes the text) when there is one. */
const subFormula = (/** @type {string} */ f) => (typeof window !== "undefined" && typeof window.fmtFormula === "function" ? window.fmtFormula(f) : String(f).replace(/[&<>"]/g, "").replace(/([A-Z][a-z]?|\))(\d+)/g, "$1<sub>$2</sub>"));
/**
 * Builds the search box inside `host`. Returns `input` (for the caller's focus), `set` (writes the text without searching) and `destroy`.
 * @param {HTMLElement} host
 * @param {FieldOptions} opts
 */
export function field(host, opts) {
  if (!document.getElementById(STYLE_ID)) { const st = document.createElement("style"); st.id = STYLE_ID; st.textContent = CSS; document.head.appendChild(st); }
  const { texts } = opts, id = "molc" + ++seq, display = opts.display || ((/** @type {string} */ n) => n);
  const { root, input, list, status } = build(id, texts, opts.input);
  if (opts.value) input.value = opts.value;
  if (opts.manage !== null && texts.manage) {
    const b = document.createElement("button");
    b.type = "button"; b.className = "molc-man"; b.textContent = texts.manage;
    b.onclick = opts.manage || (() => /** @type {any} */ (window).loadScript("m:molecules-ui.js").then(() => /** @type {any} */ (window).MOLDB.open()));
    root.appendChild(b);
  }
  if (!opts.input) host.appendChild(root);   // an input of the page is replaced in place by `build`

  // the keys, the list, the status line and the history are the page's one combobox (combobox.js); this file gives the rows and what a pick does
  const combo = /** @type {any} */ (window).COMBO.attach(input, {
    list, status, optionId: (/** @type {number} */ i) => `${id}-o${i}`, kind: "molecule", min: 2, delay: 120,
    count: texts.count, none: texts.none,
    query: async (/** @type {string} */ v) => {
      const t = v.trim();
      if (opts.skip && await opts.skip(t)) return [];
      /** @type {Found[]} */ let r;
      try { r = await search(opts.prepare ? await opts.prepare(t) : t, opts.limit || 8, opts.ppm || 10, !!opts.wide); } catch (_) { r = []; }
      return r;
    },
    render: (/** @type {Found} */ m, /** @type {HTMLElement} */ li) => {
      const n = document.createElement("span"), f = document.createElement("span"), z = document.createElement("span");
      n.textContent = display(m.name); n.className = "molc-n"; li.title = display(m.name); f.className = "molc-f"; f.innerHTML = subFormula(m.formula); f.title = m.formula; z.className = "molc-m"; z.textContent = m.mass.toFixed(4);
      li.append(n, f, z);
      originChip(li, m, texts);
    },
    text: (/** @type {Found} */ m) => display(m.name),
    pick: (/** @type {Found} */ m) => { input.value = display(m.name); opts.onPick(m); },
  });

  return {
    input,
    set: (/** @type {string} */ v) => { input.value = v; },
    destroy: () => { combo.detach(); root.remove(); },
  };
}
