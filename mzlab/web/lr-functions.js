// @ts-strict
// `api/functions` of the browser version and of the app: how each function of a Waters file is read (lock mass or MS2) and the user's correction of it, written in the
// index of the file by the engine (ops lr_functions, lr_functions_set); `api/lock-mass`: the lock mass correction of a reader, left out or back. The items of the file are made again in their place, since its parts change name (#LOCK, #MS2).
/** @typedef {(m: any) => Promise<any>} Rpc */

const unknown = () => ({ status: 400, text: JSON.stringify({ error: "file not found", error_key: "err.session.fileNotFound", params: {} }) });

/** The `functions/1` of the file. @param {Rpc} rpc @param {string | null} name */
export const functionsGet = async (rpc, name) => name ? { status: 200, text: (await rpc({ op: "lr_functions", name })).info } : unknown();

/** @typedef {{ rpc: Rpc, files: Map<string, any>, items: () => any[] | null, take: (items: any[]) => void }} Env */

/** `set` (`2=ms2`, "": the automatic reading) becomes the correction of the file. @param {string | null} name @param {string} set @param {Env} env */
export async function functionsSet(name, set, env) {
  if (!name || !env.files.has(name)) return unknown();
  return again(name, (await env.rpc({ op: "lr_functions_set", name, set })).info, env);
}

/** The m/z of a maker's file as measured (`off`), or with the lock mass correction of its reader: the index is made again. @param {string | null} name @param {boolean} off @param {Env} env */
export async function lockMassSet(name, off, env) {
  if (!name || !env.files.has(name)) return unknown();
  await env.rpc({ op: "lr_lock_mass_set", name, off });
  await env.rpc({ op: "lr_index", name });
  return again(name, "{}", env);
}

/** The entry and the items of a file whose index changed, in their place; answers `text`. @param {string} name @param {string} text @param {Env} env */
async function again(name, text, { rpc, files, items, take }) {
  files.set(name, JSON.parse((await rpc({ op: "lr_entry", name })).info));
  const list = items() || [], own = list.filter(it => it.file.split("#")[0] === name), one = own[0];
  // the slots of the session were closed: they open again also when the file is not in it
  if (!one) { if (list.length) take(list); return { status: 200, text }; }
  const { type, time, conc, cunit, rep, sha256 } = one;
  const made = JSON.parse((await rpc({ op: "lr_items", name, sample: { label: own.length > 1 ? null : one.label, type, time, conc, cunit, rep, sha256 } })).info).map((/** @type {any} */ it) => {
    const was = own.find(o => o.file === it.info.file) || one;
    return { ...it.info, ...Object.fromEntries(["role", "sub", "tconf"].filter(k => k in was).map(k => [k, was[k]])) };
  });
  const at = list.indexOf(one);
  take([...list.slice(0, at), ...made, ...list.slice(at).filter(it => !own.includes(it))]);
  return { status: 200, text };
}
