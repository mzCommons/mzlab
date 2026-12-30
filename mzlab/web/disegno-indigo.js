// @ts-check
// One queue for every Ketcher conversion (Indigo): its structure service never answers when two calls overlap. `indigo` orders the calls
// of draw.js (SMILES of a piece, getSmiles, partial export, image export); `oneAtATime` orders the ones Ketcher starts by itself (getMolfile, setMolecule).
import { drawableTexts } from "./disegno-testo.js";
import { hideEndLabels, pictureEnds, starEnds } from "./disegno-open-ends.js";
import { joinSteps } from "./disegno-steps-arrow.js";
let indigoQ = /** @type {Promise<any>} */ (Promise.resolve());
/**
 * Runs `fn` after the calls queued before it. A slot is released after 20 s at most, so a call that never answers cannot block the ones behind it.
 * Never call `indigo()` from inside another `indigo()` callback: it would wait for itself.
 * @template T @param {() => Promise<T>} fn @returns {Promise<T>}
 */
export function indigo(fn) {
  const run = indigoQ.then(fn), slot = Promise.race([run.then(() => {}, () => {}), new Promise(ok => setTimeout(ok, 20000))]);
  indigoQ = slot; return run;
}
const CALLS = ["convert", "layout", "clean", "aromatize", "dearomatize", "calculateCip", "automap", "check", "calculate", "recognize", "generateImageAsBase64", "getInChIKey", "toggleExplicitHydrogens", "calculateMacromoleculeProperties"];
/**
 * Puts every call of Ketcher's structure service in its own queue, under `indigo`: a call made inside an `indigo()` callback never waits for itself.
 * @template {{structService?: any}} T @param {T} ketcher @returns {T}
 */
export function oneAtATime(ketcher) {
  const service = ketcher?.structService;
  if (!service || service.mzlabQueue) return ketcher;
  hideEndLabels(ketcher); joinSteps(ketcher);
  service.mzlabQueue = true;
  let queue = Promise.resolve();
  for (const name of CALLS) {
    const call = service[name];
    if (typeof call !== "function") continue;
    service[name] = (/** @type {any[]} */ ...args) => {
      let finish = (/** @type {any} */ answer) => answer;
      if (name === "generateImageAsBase64") {                                      // every picture: export, copy and Ketcher's own window
        const svg = args[1]?.outputFormat === "svg", ends = pictureEnds(drawableTexts(args[0]), svg);
        args[0] = ends.ket; if (svg) finish = data => btoa(ends.finish(atob(data)));
      } else if (name === "convert" && !/ket/.test(args[0]?.output_format)) args[0] = { ...args[0], struct: starEnds(args[0].struct) };
      const run = queue.then(() => call.apply(service, args)).then(finish);
      queue = Promise.race([run.then(() => {}, () => {}), new Promise(ok => setTimeout(ok, 20000))]);
      return run;
    };
  }
  return ketcher;
}
