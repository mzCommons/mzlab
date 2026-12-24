// @ts-strict
// «Free libraries on the web» in the Library window (libreria-corpo.js mounts it): direct links to the official download pages of the open MS2 libraries
// the engine reads (formats of parse.rs: MSP, MGF, MoNA/GNPS JSON), one line on why and the exact file to get in the tooltip. A link only opens the
// page (a new tab on the site, the system browser in the app): nothing is downloaded or fetched by mzLab. Checked against the official pages on 9 Dec 2026.

/** @typedef {{ id: string, name: string, url: string, file: string | null, key?: string, license: string }} WebLib */
/** @type {WebLib[]} */
export const LINKS = [
  { id: "massbank", name: "MassBank Europe", url: "https://github.com/MassBank/MassBank-data/releases/latest", file: "MassBank_NIST.msp", license: "CC BY (per record)" },
  { id: "msnlib", name: "MSnLib", url: "https://zenodo.org/records/11163380", file: null, key: "lib.web.get.msnlib", license: "CC BY 4.0" },
  { id: "gnps", name: "GNPS (ALL_GNPS_NO_PROPOGATED)", url: "https://external.gnps2.org/gnpslibrary", file: "ALL_GNPS_NO_PROPOGATED.mgf", license: "CC0 (most records)" },
  { id: "mona", name: "MassBank of North America (MoNA)", url: "https://mona.fiehnlab.ucdavis.edu/downloads", file: "MoNA-export-LC-MS-MS_Spectra.msp", license: "per record" },
  { id: "msdial", name: "MS-DIAL public MS/MS", url: "https://zenodo.org/records/10951913", file: null, key: "lib.web.get.msdial", license: "CC BY 4.0" }
];

const t = (/** @type {string} */ k, /** @type {Record<string, unknown>} */ p = {}) => /** @type {any} */ (globalThis).I18N.t(k, p);
const OUT = '<svg viewBox="0 0 16 16" width="14" height="14" aria-hidden="true" focusable="false" fill="none" stroke="currentColor" stroke-width="1.6"><path d="M9 3h4v4M13 3 7.5 8.5M11 9.5V13H3V5h3.5"/></svg>';

/** The libraries the site does not offer ready, as rows for the one list of the window: name, address and the lines of the tooltip (why, the exact file, licence). */
export async function rows(/** @type {string[]} */ readyIds = []) {      // a library the catalogue already offers is not repeated as a link
  return LINKS.filter(l => !readyIds.some(r => r === l.id || r.startsWith(l.id + "-"))).map(l => ({ id: l.id, name: l.name, url: l.url, out: OUT, why: t(`lib.web.why.${l.id}`), get: t(l.key || "lib.web.get", { file: l.file }), license: t("lib.cont.link.note", { license: l.license }) }));
}
