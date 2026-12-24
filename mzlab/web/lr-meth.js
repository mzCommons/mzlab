// @ts-strict
// A Thermo `.meth` picked in «Load method» (`api/upload?as=method`; one dropped on the page is data, opened by the thermo reader): a method of this session. The thermo module reads
// its method/1 (rust-worker-lab.js `lr_meth_put`), compared with the open files like a .dam. `null` from both routes = not a .meth: the caller goes on with its own route.
export function createMeth({ rpc, json, list, refresh }) {
  return {
    uploadMeth: async (name, blob, reply) => {
      const n = (String(name).split(/[\\/]/).pop() || "").trim();
      if (!/\.meth$/i.test(n)) return null;
      try { await rpc({ op: "lr_meth_put", name: n, blob }); await refresh(); } catch (_) { return json({ error: "err.file.notMeth", error_key: "err.file.notMeth", params: { name: n } }, 400); }
      return reply();
    },
    removeMeth: async (name, reply) => {
      if (!/\.meth$/i.test(String(name)) || !list().some(x => x.name === name)) return null;
      await rpc({ op: "lr_meth_remove", name }); await refresh();
      return reply();
    },
  };
}
