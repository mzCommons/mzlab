// @ts-check
// @ts-strict
"use strict";
// The labelled samples of the window «Proteins» (protein-quant.js, which loads this file first): which reagents, what is in each channel, the certificate of the lot. The page only
// writes the two tables the engine reads (`design`, `impurities` of `mzlab-cli quant proteins`, docs/agenti/proteins.md).
/** @typedef {{ name: string, role: string }} ProtChannel */
/** @typedef {{ name: string, text: string }} ProtFile */
const PROT_SIX = ["126", "127", "128", "129", "130", "131"], PROT_LONG = ["126", ...[127, 128, 129, 130, 131, 132, 133, 134].flatMap(n => [`${n}N`, `${n}C`]), "135N"];
/** the reagents by the name the engine gives them: the name on screen, the channels @type {Record<string, [string, string[]]>} */
const PROT_LABELS = {
  tmt6: ["TMT 6", PROT_SIX], tmt10: ["TMT 10", PROT_LONG.slice(0, 10)], tmt11: ["TMT 11", PROT_LONG.slice(0, 11)], tmtpro16: ["TMTpro 16", PROT_LONG.slice(0, 16)], tmtpro18: ["TMTpro 18", PROT_LONG],
  itraq4: ["iTRAQ 4", ["114", "115", "116", "117"]], itraq8: ["iTRAQ 8", ["113", "114", "115", "116", "117", "118", "119", "121"]],
  "silac:K8+R10": ["SILAC K8 R10", ["light", "K8+R10"]], "silac:K6+R6": ["SILAC K6 R6", ["light", "K6+R6"]], "silac:K8": ["SILAC K8", ["light", "K8"]],
  "silac:K4+R6,K8+R10": ["SILAC K4 R6, K8 R10", ["light", "K4+R6", "K8+R10"]], "silac:K4,K8": ["SILAC K4, K8", ["light", "K4", "K8"]],
};
/** the table of the channels: one mixture, or one for each run with the same places @param {string[]} names the channels @param {ProtChannel[]} mine @param {string[]} runs one mixture when empty */
function protDesign(names, mine, runs) {
  const cell = (/** @type {string} */ v) => /[",\n\r]/.test(v) ? `"${v.replace(/"/g, '""')}"` : v;
  const stem = (/** @type {string} */ n) => n.replace(/\.[^.]*$/, ""), used = mine.map((c, i) => ({ ...c, channel: names[i] })).filter(c => c.role !== "none");
  const lines = (runs.length ? runs : [""]).flatMap(run => used.map(c => [c.channel, `${run ? `${stem(run)} ` : ""}${c.name.trim() || c.channel}`, run, c.role].map(cell).join(",")));
  return ["channel,sample,file,role", ...lines].join("\n") + "\n";
}
const PROT_LABEL = (() => {
  const t = (/** @type {string} */ k, /** @type {Record<string, any>} */ p = {}) => I18N.t(k, p);
  const { label, box, ROW } = PSEA_VIEW;
  const ROLES = ["sample", "bridge", "blank", "none"];
  const asked = PSEA_ASK.asked.peptides;
  asked.label ||= ""; asked.purity ||= ""; asked.reference ||= "";
  /** what the user wrote for the channels of each label @type {Record<string, ProtChannel[]>} */ const written = {};
  /** @type {{ design: ProtFile | null, impurities: ProtFile | null }} */ const files = { design: null, impurities: null };
  let fractions = false;
  const reporters = () => !!asked.label && !asked.label.startsWith("silac");
  const channels = () => {
    const names = PROT_LABELS[asked.label][1];
    return written[asked.label] ||= names.map(name => ({ name, role: "sample" }));
  };

  const head = () => {
    const all = Object.entries(PROT_LABELS).map(([v, [n]]) => `<option value="${v}">${n}</option>`).join("");
    return `<div style="${ROW}">${label("prot.label", `<select data-s="label"><option value="">${EH(t("prot.label.none"))}</option>${all}</select>`, "prot.label.tip")}</div><div id="prot-mix"></div>`;
  };
  /** the settings beside the ones of the search */
  const more = () => `${label("prot.reference", box("reference", "8em"), "prot.reference.tip")}${label("prot.purity", box("purity", "4em", t("psea.auto")), "prot.purity.tip")}`;

  /** @param {number} runs how many are ticked */
  function mix(runs) {
    if (!asked.label) return "";
    const names = PROT_LABELS[asked.label][1], mine = channels();
    const row = (/** @type {string} */ c, /** @type {number} */ i) => `<tr><th scope="row" style="text-align:left;font-weight:400">${EH(c)}</th><td><input data-c="${i}" value="${EH(mine[i].name)}" aria-label="${EH(t("prot.sample.of", { name: c }))}" autocomplete="off" spellcheck="false" style="margin:0;width:16ch"></td>
      <td><select data-r="${i}" aria-label="${EH(t("prot.role.of", { name: c }))}">${ROLES.map(r => `<option value="${r}"${r === mine[i].role ? " selected" : ""}>${EH(t(`prot.role.${r}`))}</option>`).join("")}</select></td></tr>`;
    const file = (/** @type {"design" | "impurities"} */ k) => {
      const f = files[k];
      return `<span><button type="button" data-pick="${k}" title="${EH(t(`prot.${k}.tip`))}">${EH(t(`prot.${k}`))}</button> <span class="muted">${EH(f ? f.name : k === "impurities" && asked.label.startsWith("itraq") ? t("prot.impurities.maker") : k === "impurities" ? t("prot.impurities.none") : "")}</span>${f ? ` <button type="button" class="link" data-drop="${k}">${EH(t("prot.file.drop"))}</button>` : ""}<input type="file" data-file="${k}" accept=".csv,.tsv,.txt" hidden></span>`;
    };
    const table = files.design ? "" : `<div role="region" tabindex="0" aria-label="${EH(t("prot.channels"))}" style="overflow:auto;max-height:28vh"><table class="sm"><thead><tr><th scope="col">${EH(t("prot.channel"))}</th><th scope="col">${EH(t("prot.sample"))}</th><th scope="col" title="${EH(t("prot.role.tip"))}">${EH(t("prot.role"))}</th></tr></thead><tbody>${names.map(row).join("")}</tbody></table></div>`;
    const joined = runs > 1 && !files.design ? `<label title="${EH(t("prot.fractions.tip"))}"><input type="checkbox" id="prot-fractions" style="margin:0 6px 0 0"${fractions ? " checked" : ""}>${EH(t("prot.fractions"))}</label>` : "";
    return `<fieldset style="margin:8px 0;padding:4px 10px 8px;border:1px solid var(--line);min-width:0"><legend>${EH(t("prot.channels"))}</legend>${table}<div style="${ROW}">${joined}${file("design")}${reporters() ? file("impurities") : ""}</div></fieldset>`;
  }

  /** what the search needs beside its own settings @param {URLSearchParams} q @param {string[]} runs */
  function put(q, runs) {
    if (!asked.label) { q.delete("purity"); return; }
    const own = asked.purity.trim();
    if (own) q.set("purity", String(+own.replace(",", ".") / 100));
    q.set("design", files.design ? files.design.text : protDesign(PROT_LABELS[asked.label][1], channels(), runs.length > 1 && !fractions ? runs : []));
    if (reporters() && files.impurities) q.set("impurities", files.impurities.text);
  }

  /** @param {HTMLElement} root @param {() => string[]} runs the runs that are ticked */
  function bind(root, runs) {
    const place = /** @type {HTMLElement} */ (root.querySelector("#prot-mix"));
    /** draws the part again and gives the focus back to what replaced `focus` @param {string} [focus] */
    function draw(focus) {
      place.innerHTML = mix(runs().length);
      for (const e of place.querySelectorAll("[data-c]")) { const i = /** @type {HTMLInputElement} */ (e); i.oninput = () => { channels()[+(i.dataset.c || 0)].name = i.value; }; }
      for (const e of place.querySelectorAll("[data-r]")) { const i = /** @type {HTMLSelectElement} */ (e); i.onchange = () => { channels()[+(i.dataset.r || 0)].role = i.value; }; }
      const joined = /** @type {HTMLInputElement | null} */ (place.querySelector("#prot-fractions"));
      if (joined) joined.onchange = () => { fractions = joined.checked; };
      for (const k of /** @type {("design" | "impurities")[]} */ (["design", "impurities"])) {
        const pick = /** @type {HTMLButtonElement | null} */ (place.querySelector(`[data-pick="${k}"]`)), input = /** @type {HTMLInputElement | null} */ (place.querySelector(`[data-file="${k}"]`)), drop = /** @type {HTMLButtonElement | null} */ (place.querySelector(`[data-drop="${k}"]`));
        if (!pick || !input) continue;
        pick.onclick = () => input.click();
        input.onchange = async () => {
          const f = input.files && input.files[0];
          if (!f) return;
          files[k] = { name: f.name, text: await FILESICURI.readText(f) };
          draw(`[data-pick="${k}"]`);
        };
        if (drop) drop.onclick = () => { files[k] = null; draw(`[data-pick="${k}"]`); };
      }
      if (focus) /** @type {HTMLElement | null} */ (place.querySelector(focus))?.focus();
    }
    /** @type {HTMLSelectElement} */ (root.querySelector('[data-s="label"]')).onchange = () => { files.design = files.impurities = null; draw(); };
    draw();
    return draw;
  }
  return { head, more, bind, put };
})();
