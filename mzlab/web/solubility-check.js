// @ts-check
// When the OpenChemLib logS estimate (log10 mol/L of the neutral form) is physically impossible, so the page shows a dash instead of a number.
// The increment system has no contribution for some rings and then adds large positive terms: every nitrogen of a 1,2,5-thiadiazole adds +2.9,
// which gives timolol logS +1.53, that is 34 mol/L. Two bounds, both on the estimate alone, no network and no engine call.
// Used by the Drawing panel and by the candidate card of the library window, so the same structure gets the same answer in both.

/** Pure water is 55 mol/L: nothing dissolves in water past that. */
export const WATER_LOG_S = 1.74;
/** How far above the ceiling of the general solubility equation an estimate may still sit (Jain and Yalkowsky 2001: logS = 0.5 - 0.01 (mp - 25) - logP). */
export const SLACK = 1.5;

/** True when the estimate cannot be right and must not be shown as a number.
 * @param {number|null|undefined} logS the OpenChemLib estimate, log10 mol/L
 * @param {number|null|undefined} logP logP of the same neutral graph (engine or OpenChemLib)
 * @returns {boolean} */
export function logSImpossible(logS, logP) {
  if (!Number.isFinite(logS)) return false;                       // no estimate at all: the caller already shows a dash
  const s = Number(logS);
  if (s > WATER_LOG_S) return true;
  if (!Number.isFinite(logP)) return false;                       // without logP only the water bound applies
  return s > 0.5 - Number(logP) + SLACK;                          // a compound melting at 25 °C or below is the most soluble case of the equation
}
