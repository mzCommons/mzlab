// @ts-check
// Flow (administrator mode): plain-English texts of the errors that stop the assistant (provider, key, limits, level). Without them the panel would show the raw key.
// Extends F.message; loaded by flow-shell.js with flow-llm.js. English only.
(() => {
  "use strict";
  const F = /** @type {any} */ (globalThis).FLOW;
  /** @type {Record<string, (q: any) => string>} */
  const MSG = {
    "err.llm.auth": () => "The provider refused the key. Check it in Settings, Assistant.",
    "err.llm.rate": () => "The provider is busy or its limit is reached. Try again later.",
    "err.llm.context": () => "The conversation is too long for this model.",
    "err.llm.network": q => `The provider cannot be reached or the answer was cut off${q.reason ? ` (${q.reason})` : ""}.`,
    "err.llm.bad_response": () => "The provider answered with something the program cannot read.",
    "err.llm.aborted": () => "Stopped.",
    "err.llm.provider": () => "No provider is available here. Choose one in Settings, Assistant.",
    "err.llm.consent": () => "The consent for this provider is gone or the assistant is switched off: nothing was sent.",
    "err.llm.key.missing": () => "The provider's key is missing: set it in Settings, Assistant. Nothing was sent.",
    "err.llm.module": () => "The assistant module did not load: reload the page and try again.",
    "err.llm.limit.workspace": () => "The provider's workspace usage limit is reached: nothing more can be sent until it resets.",
    "err.llm.limit.spend": q => `A spending limit is reached${q.limit ? ` (${q.limit})` : ""}, or you chose not to go on: the assistant stops.`,
    "err.llm.proxy.closed": () => "The public demo of the assistant is closed for now: only its owner can use it, with the owner passphrase.",
    "err.llm.proxy.off": () => "The public demo of the assistant is switched off.",
    "err.llm.proxy.budget": () => "The free assistant has used up its budget for now. The daily budget renews at midnight UTC, the monthly one on the 1st. Your files and results are untouched, and everything else in mzLab still works.",
    "err.llm.proxy.body": q => `The relay of the demo refused the request${q.field ? ` (${q.field})` : ""}.`,
    "err.llm.proxy.origin": () => "The relay of the demo does not accept requests from this address.",
    "err.llm.proxy.region": () => "The free assistant cannot answer in your country or region: its provider does not offer the service there.",
    "err.llm.limit.calls": () => "The assistant reached the maximum number of actions for one request.",
    "err.llm.plan.tries": () => "The assistant could not produce a valid plan after several tries.",
    "err.llm.profile.course": () => "The assistant is not available in this profile.",
    "err.llm.tool.args": q => `The assistant asked for something that is not there${q.field ? ` (${q.field})` : ""}.`,
    "err.llm.tool.failed": () => "The action did not work.",
    "err.llm.peaks.consent": () => "You did not agree to send the MS2 peaks of a row: nothing was sent.",
    "err.methods.numbers": (/** @type {any} */ q) => `A number of the methods text is not in the record of the run (${q.count} in all, the first is ${q.first}): the text was not shown.`,
    "err.llm.rows.consent": () => "You did not agree to send the rows of your tables: nothing was sent.",
    "err.llm.tool.unavailable": () => "The part of the program that reads the results is not loaded. Reload the page.",
    "err.llm.limit.edits": q => `The assistant reached the limit of changes for one request${q.max ? ` (${q.max})` : ""}.`,
    "err.llm.level.denied": () => "This action is not allowed at the chosen level.",
    "err.llm.result.none": () => "There is no result to read yet: run the plan first.",
    "err.llm.show.files": () => "No file is open in Data: there is nothing to show.",
    "err.llm.show.scans": () => "The open files hold transitions only, so they have no XIC of an m/z and no spectrum.",
    "err.llm.show.chrom": () => "No chromatogram is open in Data: the spectrum has no place to appear.",
    "err.llm.show.rt": q => `The chromatogram goes from ${q.from} to ${q.to} min.`,
    "err.llm.show.row": q => `The table of ${q.table} has no row ${q.row}.`,
    "err.llm.tool.declined": () => "You did not allow it: nothing was done.",
    "err.llm.ui.unknown": q => `There is no command ${q.id}.`,
    "err.llm.ui.off": q => `${q.id} does not work now: ${q.why}.`,
    "err.llm.ui.panel": q => `There is no panel ${q.panel}.`,
    "err.llm.ui.window": q => `A window is open (${q.window}): answer it or close it first.`,
    "err.llm.lib.ms2": q => (q.files ? "The open files have no MS2 spectra, so a spectral library has nothing to match: nothing was downloaded." : "No file is open: nothing was downloaded."),
    "err.llm.lib.own": q => `A file of your own has the name of the package ${q.id}. Replace it yourself in Libraries: nothing was downloaded.`,
    "err.llm.lib.download": q => `The library was not installed: ${q.why}`,
    "err.llm.lib.none": q => `No library for ESI${q.ion_mode === "neg" ? "−" : "+"} is installed.`,
    "err.llm.context.budget": () => "The data to send do not fit in the context limit.",
  };
  const prev = F.message;
  F.message = (/** @type {any} */ p) => (MSG[p.key] ? MSG[p.key](p.params || {}) : prev(p));
})();
