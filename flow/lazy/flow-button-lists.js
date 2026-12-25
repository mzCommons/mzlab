// @ts-check
// The regulatory lists of the Identify step (`flow batch --lists`, the step annot.regulatory): the ones ticked in the Library window and the ones the user imported. A compound that a library
// names is looked up in them by its InChIKey (reg.json); a mass alone never puts a signal on a list.
(() => {
  "use strict";
  const G = /** @type {any} */ (window), U = G.QTOOLS.guided;
  const { node, button } = U;
  const t = (/** @type {string} */ key, /** @type {any} */ params) => I18N.t(`flow.lists.${key}`, params);
  const STEP = "annot.regulatory@";

  /** A binary list as the request of a batch takes it. @param {string} name @param {Uint8Array} bytes @param {string} [sha256] */
  async function file(name, bytes, sha256) {
    const sha = sha256 || Array.from(new Uint8Array(await crypto.subtle.digest("SHA-256", /** @type {BufferSource} */ (bytes))), b => b.toString(16).padStart(2, "0")).join("");
    let text = "";
    for (let i = 0; i < bytes.length; i += 0x8000) text += String.fromCharCode.apply(null, Array.from(bytes.subarray(i, i + 0x8000)));
    return { name, bytes: bytes.length, sha256: sha, text: "b64:" + btoa(text), kind: "lists" };
  }
  /** The package first, then the imported lists; [] when this browser or app has no package. @param {any} lib libreria-normative.js */
  async function read(lib) {
    await lib.prepare().catch(() => { /* packageFile says it */ });
    const own = await lib.packageFile();
    if (!own) return [];
    const all = [await file(own.name, own.bytes, own.sha256)];
    for (const { id } of await lib.importedLists()) {
      const bytes = await lib.importedBytes(id);
      if (bytes) all.push(await file(`imported-${id}.mzsus`, bytes));
    }
    return all;
  }

  /** The tick, on until the user clears it. @param {() => void} changed */
  function picker(changed) {
    const box = node("div"), label = node("label"), tick = document.createElement("input"), word = node("span", t("tick"));
    let on = true, why = "";
    /** @type {Promise<{ files: any[], set: any }> | null} */ let known = null;
    tick.type = "checkbox";
    tick.oninput = () => { on = tick.checked; };      // the settings hear the same event and ask for the plan
    label.className = "flow-check";
    label.append(tick, word);
    const choose = button(t("choose"), async () => {
      await G.LIB.open();
      document.getElementById("libdlg")?.addEventListener("close", () => { known = null; changed(); }, { once: true });
    });
    box.className = "flow-lists";
    box.append(label, choose);
    const load = async () => {
      const lib = await import(/* webpackIgnore: true */ new URL("libreria-normative.js", G.QTOOLS.ctx?.base || document.baseURI).href);
      return { files: await read(lib), set: lib.selection() };
    };
    return {
      box,
      /** The lists of a request and the settings of their step. @param {any[]} files @param {string} preset @param {number} libraries how many name the compounds @param {Map<string, string>} sets */
      async ask(files, preset, libraries, sets) {
        const accurate = files.filter(f => f.resolution === "hr"), none = { lists: [], lines: [] };
        why = !accurate.length || !["auto", "hrms", "dia"].includes(preset) ? I18N.t("flow.formulas.none") : !accurate.some(U.hasMs2) ? I18N.t("flow.libs.noMs2") : libraries ? "" : t("none");
        let got = null;
        if (!why && on) {
          known ||= load();
          got = await known.catch(() => null);
          if (!got?.files.length) { known = null; why = t("failed"); }
        }
        if (!got || why) {
          for (const k of [...sets.keys()]) if (k.startsWith("reg.")) sets.delete(k);      // the settings of a step that is not in the plan would stop it
          return none;
        }
        const lines = ["lists", "include"].filter(k => got.set?.[k] && !sets.has("reg." + k)).map(k => "reg." + k + "=" + got.set[k]);
        return { lists: got.files, lines };
      },
      show() {
        tick.disabled = !!why;
        tick.checked = on && !why;
        label.title = why || t("tip");
      },
      forget() { known = null; },
      keep: () => on,
      restore(/** @type {boolean} */ was) { on = was; },
      reset() { on = true; },
    };
  }

  /** @param {any} f an output */
  const listed = f => f.text.includes(`"regulatory":{"step":"${STEP}`);
  /** What the lists say of a row: `{ name, citation, jurisdiction, entry, value }` for each one that holds its compound. The search for products numbers the rows again: the name must be the
   * same too, and one compound has it. @param {any[]} files of the group @returns {(row: any) => any[]} */
  function found(files) {
    const text = files.find(listed)?.text, doc = text ? JSON.parse(text) : { rows: [] }, about = new Map(), named = new Map();
    for (const l of [doc.regulatory, ...(doc.regulatory?.imported || [])].flatMap(x => x?.lists || [])) about.set(l.id, l.tags || {});
    for (const r of doc.rows) if (r.regulatory?.length) named.set(r.name, [...(named.get(r.name) || []), r]);
    return row => {
      const all = U.steps.named(row) && named.get(row.name) || [], one = new Set(all.map((/** @type {any} */ r) => r.entry)).size === 1;
      const hit = all.find((/** @type {any} */ r) => String(r.id) === String(row.id)) || (one ? all[0] : null);
      return (hit?.regulatory || []).map((/** @type {any} */ { membership: m }) => { const tags = about.get(m.list) || {}; return { name: tags.instrument || m.list, citation: tags.citation || "", jurisdiction: tags.jurisdiction || "", entry: m.entry_ref || "", value: m.attr || "" }; });
    };
  }
  /** The line under the name of a row. @param {any[]} hits */
  function line(hits) {
    const names = [...new Set(hits.map(h => h.name))];
    return Object.assign(node("small", names.length === 1 ? names[0] : t("on", { n: names.length })), { title: names.length === 1 ? hits[0].citation : names.join(", ") });
  }
  /** One list, in the page of the compound. @param {any} h */
  const one = h => Object.assign(node("span", [h.name, h.jurisdiction, h.entry, h.value].filter(Boolean).join(", ")), { title: h.citation });
  U.lists = { picker, found, line, one, listed, STEP };
})();
