// @ts-check
// The installed libraries of the Identify step: which ones the run searches, with their size, and the way to the Libraries window to download more. The engine chooses the ones that serve
// the ion mode of the files (`installed-libs/1`, the rule of `mzlab-cli lib manifest --pol`); all of them are on until the user clears one.
(() => {
  "use strict";
  const G = /** @type {any} */ (window), U = G.QTOOLS.guided;
  const { node, button } = U;
  const t = (/** @type {string} */ key, /** @type {any} */ params) => I18N.t(`flow.libs.${key}`, params);
  /** How many libraries one search takes (`libset::MAX_LIBS`). */
  const MOST = 16;
  /** What a plan holds in the place of the bytes of an installed library. */
  const MARK = "installed:";

  /** @param {number} bytes */
  U.megabytes = bytes => I18N.fix(Math.max(bytes / 1e6, 0.1), 1) + I18N.t("flow.start.mb");

  /** The bytes of a library of a request: an installed one comes from the worker of the Libraries window. @param {{ text: string }} library @returns {Promise<Uint8Array>} */
  U.libraryBytes = async ({ text }) => text.startsWith(MARK) ? new Uint8Array((await G.LIB.call("flow", { what: "bytes", id: text.slice(MARK.length) })).bytes) : new TextEncoder().encode(text);

  /** The installed libraries that serve these ion modes. @param {string[]} modes pos, neg */
  async function installed(modes) {
    const found = new Map(), names = new Set();
    for (const pol of modes) {
      for (const l of JSON.parse((await G.LIB.call("flow", { what: "libs", pol })).text).libraries) {
        if (found.has(l.id)) continue;
        let name = l.name;
        for (let k = 2; names.has(name); k++) name = l.name.replace(/\.mzlib$/i, ` (${k}).mzlib`);
        names.add(name);
        found.set(l.id, { ...l, name });
      }
    }
    return [...found.values()];
  }

  /** One library of the list. @param {any} l @param {(on: boolean) => void} choose */
  function line(l, choose) {
    const label = node("label"), input = document.createElement("input"), text = node("span", l.name.replace(/\.mzlib$/i, ""));
    label.className = "flow-check";
    input.type = "checkbox";
    input.oninput = () => choose(input.checked);
    text.append(node("small", [l.version, U.megabytes(l.bytes)].filter(Boolean).join(" · ")));
    label.append(input, text);
    return label;
  }

  /** What redraws the box of the page that is open. One listener for all of them: a listener of its own would keep every page closed before in memory. @type {() => void} */
  let redraw = () => {};
  addEventListener("mzlab-libs", () => redraw());

  /** The box of the installed libraries. @param {() => void} changed called when the choice or the libraries change */
  function libraries(changed) {
    const box = node("fieldset"), list = node("div"), said = node("p");
    const off = /** @type {Set<string>} */ (new Set());
    /** @type {{ modes: string, rows: Promise<any[]> } | null} */ let known = null;
    said.setAttribute("role", "status");
    const refresh = () => {
      if (!box.isConnected) return;
      known = null;
      changed();
    };
    redraw = refresh;
    const more = button(t("more"), async () => {
      await G.LIB.open();
      document.getElementById("libdlg")?.addEventListener("close", refresh, { once: true });
    });
    box.append(node("legend", t("title")), list, said, more);

    /** @param {any[]} rows @param {number} room */
    function draw(rows, room) {
      const drawn = rows.map(l => l.id + l.sha256).join("\n");
      if (list.dataset.drawn !== drawn) {
        list.dataset.drawn = drawn;
        list.replaceChildren(...rows.map(l => line(l, on => { if (on) off.delete(l.id); else off.add(l.id); })));
      }
      list.querySelectorAll("input").forEach((input, i) => { input.checked = !off.has(rows[i].id); });
      const over = rows.filter(l => !off.has(l.id)).slice(room);
      said.textContent = !rows.length ? t("none") : over.length ? t("over", { n: MOST, names: over.map(l => l.name).join(", ") }) : "";
    }

    return {
      box,
      /** The libraries to search in these files, as the request of a batch takes them. @param {any[]} files @param {number} own how many files the user added */
      async ask(files, own) {
        const searched = files.filter(U.hasMs2), modes = ["pos", "neg"].filter(m => searched.some(f => f.polarity.some((/** @type {number} */ p) => (p < 0) === (m === "neg"))));
        const key = modes.join(" "), room = Math.max(0, MOST - own);
        if (!modes.length || !G.LIB) {
          list.replaceChildren();
          delete list.dataset.drawn;
          said.textContent = files.length ? t("noMs2") : "";
          return [];
        }
        if (known?.modes !== key) {
          if (!list.childElementCount) said.textContent = t("reading");
          known = { modes: key, rows: installed(modes) };
        }
        const mine = known;
        try {
          const rows = await mine.rows;
          if (known === mine) draw(rows, room);
          return rows.filter(l => !off.has(l.id)).slice(0, room).map(l => ({ name: l.name, bytes: l.bytes, sha256: l.sha256, text: MARK + l.id }));
        } catch (_) {
          if (known === mine) known = null;
          said.textContent = t("failed");
          return [];
        }
      },
      keep: () => [...off],
      restore(/** @type {string[]} */ ids) { off.clear(); for (const id of ids) off.add(id); },
      reset() { off.clear(); },
    };
  }
  U.libraries = libraries;
})();
