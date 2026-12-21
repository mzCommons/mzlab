// @ts-check
// @ts-strict
"use strict";
// Header calculator (block 4.2): the field takes an EXPRESSION or a chemical formula. The page does not decide which: the one reader (read/1, Rust,
// route api/read; `textread/expr.rs` holds the grammar) reads the text and this file only turns its answer into what the calculator shows.

// short messages of the calculator for the error keys of read/1 ("" = the expression is only unfinished: the keypad stays, no message)
const CALC_ERR = /** @type {Record<string, string>} */ ({
  "err.read.exprUnfinished": "", "err.read.exprSign": "calc.err.sign", "err.read.exprClose": "calc.err.closeParen",
  "err.read.divZero": "calc.err.divZero", "err.read.exprTooBig": "calc.err.tooBig",
});
/**
 * Reads the text of the field; ans = last result (for "Ans"). `expr` = a calculation (a result `v`, or an `err` message, "" while unfinished); `formula` = anything else the field takes.
 * @param {string} text @param {number} [ans]
 * @returns {Promise<{ kind: "none" | "expr" | "formula", v?: number, err?: string }>}
 */
async function calcRead(text, ans = 0) {
  const t = String(text || "").trim();
  if (!t) return { kind: "none" };
  let a;
  try { a = await (await fetch("api/read", { method: "POST", body: JSON.stringify({ text: t, ans, want: ["expr", "number", "formula"] }) })).json(); }
  catch (_) { return { kind: "none" }; }                                                         // the reader is not there (yet): the field stays as it was
  const r = (a.readings || [])[0];
  if (r && (r.kind === "expr" || r.kind === "number")) return { kind: "expr", v: r.value };
  if (r) return { kind: "formula" };
  const key = a.error && a.error.key;
  return key && key in CALC_ERR ? { kind: "expr", err: CALC_ERR[key] ? I18N.t(CALC_ERR[key]) : "" } : { kind: "formula" };
}
// 4 decimals at most, trailing zeros removed, never scientific notation for normal numbers
function calcFmt(v) {
  if (!isFinite(v)) return "";
  const a = Math.abs(v);
  if (a >= 1e15) return String(v);
  let t = v.toFixed(4).replace(/(\.\d*?)0+$/, "$1").replace(/\.$/, "");
  if (t === "-0") t = "0";
  return t;
}
// the expression as shown in the tape: × and ÷ signs, spaces around the operators
function calcPretty(t) { return String(t || "").replace(/\s+/g, "").replace(/\*|x|X|×/g, " × ").replace(/\//g, " ÷ ").replace(/(?<=[0-9.,)])\+/g, " + ").replace(/(?<=[0-9.,)])[-−]/g, " − ").trim(); }
if (typeof module !== "undefined") module.exports = { calcRead, calcFmt, calcPretty };
