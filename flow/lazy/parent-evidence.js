// @ts-check
/**
 * Read optional evidence from one group's producing scheme step. The caller
 * binds the reader to that step; neither filenames nor row IDs are global.
 * Leave the signal table alone if the sidecar cannot be trusted. Keep the
 * producer's alternatives intact, without inferring atom positions.
 *
 * @param {number} parentId
 * @param {(name: string) => Promise<string | null | undefined>} readStepFile
 */
export async function loadParentEvidence(parentId, readStepFile) {
  if (!Number.isSafeInteger(parentId) || parentId < 0) return null;
  let doc;
  try {
    const text = await readStepFile("tp-evidence.json");
    if (!text) return null;
    doc = JSON.parse(text);
  } catch {
    // Missing or unreadable optional files are normal for older results.
    return null;
  }
  if (doc?.schema !== "tp-evidence/1" || doc.parent_row !== parentId || !Array.isArray(doc.rows)) return null;

  const rows = new Map();
  for (const row of doc.rows) {
    const id = row?.id;
    if (!Number.isSafeInteger(id) || id < 0 || id === parentId || rows.has(id)) return null;
    if (!Number.isFinite(row.observed_delta_mz)) return null;
    rows.set(id, row);
  }
  return rows;
}
