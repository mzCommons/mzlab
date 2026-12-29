// @ts-check
// Texts of a drawing on their way to a picture. Indigo counts the styled parts of a KET 2.0 text in bytes but reads the text in characters: after a character that is
// not ASCII (•, ν, −) a subscript or superscript lands on the wrong letters, or the whole picture stops with "basic_string". The older form of the same text
// (one string with ranges in characters) is read right and draws the same picture, so these texts are handed over in that form. The drawing itself does not change.

const STYLE = /** @type {const} */ ({ bold: "BOLD", italic: "ITALIC", subscript: "SUBSCRIPT", superscript: "SUPERSCRIPT" });
const lines = (/** @type {any} */ node) => (Array.isArray(node?.paragraphs) ? node.paragraphs : []);
const words = (/** @type {any} */ line) => (Array.isArray(line?.parts) ? line.parts : []).map((/** @type {any} */ p) => String(p.text ?? "")).join("");

/** A KET 2.0 text in the older form. @param {any} node */
function inCharacters(node) {
  const blocks = lines(node).map((/** @type {any} */ line, /** @type {number} */ n) => {
    const ranges = []; let offset = 0;
    for (const part of line.parts || []) {
      const length = [...String(part.text ?? "")].length, face = { ...node, ...line, ...part };       // a part inherits from its line and from the text
      for (const [k, style] of Object.entries(STYLE)) if (face[k] && length) ranges.push({ offset, length, style });
      if (face.font?.size > 0 && length) ranges.push({ offset, length, style: `CUSTOM_FONT_SIZE_${face.font.size}px` });
      offset += length;
    }
    return { key: "t" + n, text: words(line), type: "unstyled", depth: 0, inlineStyleRanges: ranges, entityRanges: [], data: {} };
  });
  const { x, y } = node.boundingBox;
  return { type: "text", data: { content: JSON.stringify({ blocks, entityMap: {} }), position: { x, y, z: 0 }, pos: [] } };
}

/** The drawing with every text in a form that Indigo draws right; anything that is not KET comes back as it is. @param {string} ket @returns {string} */
export function drawableTexts(ket) {
  if (typeof ket !== "string" || !/^\s*\{/.test(ket) || !ket.includes('"paragraphs"')) return ket;
  let j; try { j = JSON.parse(ket); } catch (_) { return ket; }
  let changed = false;
  for (const [i, node] of (j.root?.nodes || []).entries()) {
    // eslint-disable-next-line no-control-regex
    if (node?.type !== "text" || !node.boundingBox || !lines(node).some((/** @type {any} */ l) => /[^\x00-\x7f]/.test(words(l)))) continue;
    j.root.nodes[i] = inCharacters(node); changed = true;
  }
  return changed ? JSON.stringify(j) : ket;
}

/** The SVG of a drawing. When it cannot be made and one text is the cause, the error names that text. @param {string} ket @param {(ket: string) => Promise<Blob>} draw */
export async function pictureText(ket, draw) {
  try { return await (await draw(ket)).text(); }
  catch (e) { const text = await textAtFault(ket, draw); throw text ? new Error(I18N.t("draw.export.badText", { text })) : e; }
}

/** The first text that cannot be drawn on its own, or "". @param {string} ket @param {(ket: string) => Promise<any>} draw */
async function textAtFault(ket, draw) {
  const j = JSON.parse(ket);
  for (const node of j.root?.nodes || []) if (node?.type === "text") {
    try { await draw(JSON.stringify({ ket_version: j.ket_version, root: { nodes: [node] } })); }
    catch (_) { return lines(node).map(words).join(" ").trim(); }
  }
  return "";
}
