// Gate of the library worker (libreria-package.js hold): searches share it, a replace is alone and goes first. Prints the event order as JSON.
"use strict";
global.CARTELLA = {};
const LIBPKG = require("../mzlab/web/libreria-package.js");
const log = [], tick = (ms) => new Promise(r => setTimeout(r, ms));
const job = (name, ms) => async () => { log.push(name + ":start"); await tick(ms); log.push(name + ":end"); };
(async () => {
  const a = LIBPKG.hold(false, job("s1", 30)), b = LIBPKG.hold(false, job("s2", 30));   // two searches run together
  await tick(5);
  const w = LIBPKG.hold(true, job("replace", 10));                                      // waits for both
  const c = LIBPKG.hold(false, job("s3", 5));                                           // a later search waits for the replace
  await Promise.all([a, b, w, c]);
  let failed = false; await LIBPKG.hold(true, async () => { throw new Error("x"); }).catch(() => { failed = true; });
  await LIBPKG.hold(false, job("after-error", 1));                                      // a failed replace frees the gate
  console.log(JSON.stringify({ log, failed }));
})();
