// @ts-check
// The ion-ratio column group of the card «Manual integrations»: the labels and tooltips of its five columns (the engine's `ionratio` group,
// mzlab_core::manint), the verdict word, and the role of each open file the engine judges against (`kd` of api/manint).
/** @param {(k: string) => string} t */
export const irHeads = t => ({ ion_ratio: t("canali.manint.h.ir"), ion_ratio_ref: t("canali.manint.h.irRef"), ion_ratio_tol: t("canali.manint.h.irTol"), ion_ratio_eu: t("canali.manint.h.irEu"), ion_ratio_40: t("canali.manint.h.ir40") });
/** @param {(k: string) => string} t */
export const irTips = t => ({ ion_ratio: t("canali.manint.h.ir.tip"), ion_ratio_ref: t("canali.manint.h.irRef.tip"), ion_ratio_tol: t("canali.manint.h.irTol.tip"), ion_ratio_eu: t("canali.manint.h.irEu.tip"), ion_ratio_40: t("canali.manint.h.ir40.tip") });
/** The cells of the group the table shows only when a row has a value. */
export const IR_COLS = ["ion_ratio", "ion_ratio_ref", "ion_ratio_tol", "ion_ratio_eu", "ion_ratio_40"];
/** The verdict of the engine as shown. @param {(k: string) => string} t @param {string} v */
export const irVerdict = (t, v) => v === "pass" ? t("canali.manint.ir.pass") : v === "fail" ? t("canali.manint.ir.fail") : v;
/** The role of each file as the sample table has it (the engine judges against `std` and `calibration`). @param {number[]} ks */
export const kindsOf = ks => JSON.stringify(ks.map(k => SAMPLES_DOC.kindOf(E.files[k])));
