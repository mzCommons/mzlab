// @ts-check
// Session history. Call append only after the underlying review or assignment succeeds.
// Keep the original local notes and campaign files independent of this export.
const actions = new Set(["provisional", "reviewed", "analog", "rejected", "assigned", "cleared"]);
const fields = [
  "name", "formula", "adduct", "inchiKey", "smiles", "referenceMz", "rtMin", "precursorMz", "polarity",
  "proposedLevel", "proposalSubject", "decidedLevel", "reviewer", "note", "method", "massError", "massErrorUnit",
  "entropy", "cosine", "modifiedCosine", "shared", "shifted", "explained", "rank", "candidates", "tiedWith",
  "isolationShare", "isolationScans", "isolationChimeric", "isolationWindowAssumed", "isolationScope",
  "checks", "warnings", "thresholds", "tolerancePpm", "fragmentDa", "excludedPeaks", "propertySources", "authors", "license", "evidenceScope"
];
const columns = ["id", "previous", "revision", "updated", "status", "fileId", "file", "scan", "feature",
  "queryId", "mode", "libraryId", "library", "version", "referenceId", "accession", ...fields];

/** @param {unknown} value */
function cell(value) {
  if (value == null) return "";
  if (typeof value !== "string") return JSON.stringify(value);
  const text = value.replace(/[\t\r\n]/g, " ");
  return /^\s*[=+@-]/.test(text) ? "'" + text : text;
}

/** @param {unknown} value */
function basename(value) {
  return typeof value === "string" ? value.split(/[\\/]/).pop() || null : null;
}

/** @typedef {Record<string, any>} Row */
/** @typedef {{file: object, query: object|string, library: object|string, reference: object|string, feature?: string|null}} Scope */

// Use stable session objects or opaque IDs, never a display label. Object tokens and
// source paths stay out of the document. Reuse the same scope when revising a row.
export function createLedger() {
  /** @type {Row[]} */
  const rows = [];
  /** @type {Map<string, Row>} */
  const latest = new Map();
  /** @type {WeakMap<object, number>} */
  const objects = new WeakMap();
  /** @type {Map<string, number>} */
  const strings = new Map();
  let next = 1;

  /** @param {object|string} key */
  function token(key) {
    if (typeof key === "string" && key.trim()) {
      if (!strings.has(key)) strings.set(key, next++);
      return strings.get(key);
    }
    if (!key || typeof key !== "object") throw new TypeError("Missing session identity");
    if (!objects.has(key)) objects.set(key, next++);
    return objects.get(key);
  }

  /** @param {Scope} scope @param {Row} record */
  function append(scope, record) {
    if (!actions.has(record.status) || !["identity", "analog"].includes(record.mode)) throw new TypeError("Invalid review");
    if (record.mode === "analog" && record.status === "assigned") throw new TypeError("An analog is not an identity");
    const fileId = token(scope.file), queryId = token(scope.query);
    const libraryId = token(scope.library), referenceId = token(scope.reference);
    const scan = record.scan ?? null, feature = scope.feature ?? null;
    const version = record.version ?? null, accession = record.accession ?? null;
    const key = JSON.stringify([fileId, scan, feature, queryId, record.mode, libraryId, version, referenceId, accession]);
    const prior = latest.get(key);
    const snapshot = {
      id: rows.length + 1, previous: prior?.id ?? null, revision: (prior?.revision ?? 0) + 1,
      updated: record.updated ?? new Date().toISOString(), status: record.status,
      fileId, file: basename(record.file), scan, feature, queryId, mode: record.mode,
      libraryId, library: basename(record.library), version, referenceId, accession,
      ...Object.fromEntries(fields.map(k => [k, record[k] ?? null]))
    };
    // Snapshot only JSON evidence. Keep nested acquisition and method paths out of exports.
    const row = JSON.parse(JSON.stringify(snapshot, (key, value) => {
      if (/^(path|filePath|directory|folder|root|campaignRoot|absolutePath)$/i.test(key)) return undefined;
      if (typeof value === "string" && /^(?:file:\/\/|[a-z]:[\\/]|\\\\|\/)/i.test(value) && key !== "note") return basename(value);
      return value;
    }));
    rows.push(row);
    latest.set(key, row);
    return row.id;
  }

  /** @param {(row: Row) => boolean} [include] */
  function exportRows(include) {
    const copy = /** @type {Row[]} */ (structuredClone(rows));
    const selected = include ? copy.filter(include) : copy;
    const lines = selected.map(row => columns.map(k => cell(row[k])).join("\t"));
    return {
      count: selected.length,
      json: JSON.stringify({ format: "library-reviews/1", count: selected.length, rows: selected }),
      tsv: [columns.join("\t"), ...lines].join("\n") + "\n"
    };
  }
  return { append, exportRows };
}

// Both library entry points write to the same in-memory export.
export const sessionLedger = createLedger();
