// Globals that libreria-worker.js gets from importScripts("libreria-cartella.js", "libreria-rete.js", "libreria-scarica.js", "libreria-pulizia.js", "libreria-package.js").
declare var CARTELLA: any;
declare var LIBNET: any;
declare var SCARICA: any;
declare var NOMI: any;
declare var PULIZIA: any;
declare var LIBPKG: any;

// Web APIs the bundled WebWorker lib does not have yet.
interface WorkerNavigator { maxTouchPoints: number }
interface StorageManager { persist(): Promise<boolean> }

// sw-packs.js: what sw.js gives it, and what it answers.
type SwGet = (req: Request, want: string) => Promise<{ res: Response, ok: boolean }>;
type SwKit = {
  NC: RequestInit, dirDe(p: string): string, shaDe(r: Response): Promise<string>, traer: SwGet, traerFill: SwGet, guardar(c: Cache, req: Request, res: Response): Promise<void>,
  guardarFill(c: Cache, p: string, res: Response): Promise<void>, manifestoSw(): Promise<Record<string, string> | null>, previas(): Promise<string[]>, heredado(req: Request, want: string | undefined): Promise<Response | null>, quieto(): Promise<void>,
  packs(): boolean, stop(): boolean,
};
type SwPacks = { llenarPacks(c: Cache, man: Record<string, string>, have: Set<string>, todo: string[]): Promise<void>, delDraw(c: Cache, req: Request): Promise<Response | undefined>, texto(p: string, t: string): Response };

// libreria-worker.js: peaks, indexes and results. A message of the page and a result of the wasm engine (parsed JSON) have no fixed shape here, hence the index signatures.
type LibSpec = { mz: Float32Array, it: Float32Array };
type LibQ = LibSpec & { prec: number, pol: number };
type LibIdx = { n: number, prec: Float64Array, ord: Uint32Array, pol: Int8Array, off: Uint32Array, totalPeaks?: number };
type LibSpecOut = { mz: number[], it: number[] };
type LibParsed = { prec: number, pol: number, mz: Float32Array, it: Float32Array, meta: string[] };
type LibHit = { [k: string]: any };
type LibMsg = { [k: string]: any };
type LibLoaded = { info: LibMsg, idx: LibIdx, meta: string[][], file: File | null, peaks: ArrayBuffer | null, pall?: ArrayBuffer };
