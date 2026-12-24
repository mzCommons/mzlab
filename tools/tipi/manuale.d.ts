// Hand-written declarations for tsc (job «tipi»): typed globals that no classic script declares as a top-level name, and worker-only API.
// Everything else (window.X assignments, names of the files that tsc reads as CommonJS, names for the module and worker projects) is generated
// into globali.d.ts and globali-nomi.d.ts by genera_globali.py.
declare var APP_NAME: string;
declare var MZLAB_VERSION: string;
declare var MZLAB_BUILD: string;
declare var MZLAB_COMMIT: string;
declare var canvasScale: (w: number, h: number, s: number) => number;
declare var MZLAB_PHONE: boolean;
declare var MZLAB_DESKTOP: boolean;
declare var MZLAB_NO_AUTO_UPD: boolean | undefined;
declare var TOURCARICA: any;
declare var SPIDENT: any;      // spettro-ident.js (an ES module that sets window.SPIDENT)
declare var SITO_PUBBLICO: { readonly scaricaApp: boolean; readonly docs: boolean };
declare var MZLAB_TOFILE: ((f: { id: number; name: string; size: number }) => File) | undefined;
declare var __TAURI__: any;
// compat.js: a copy handed to the clipboard inside the click, its content still to come (Safari)
declare var clipboardCopy: (parts: Record<string, string | Blob | Promise<string | Blob>>) => Promise<void>;
declare class FileReaderSync { readAsArrayBuffer(blob: Blob): ArrayBuffer; }
// Browser API not yet in lib.dom (File System Observer) and globals of the TP_Mine scripts, which load lazily after the page.
declare var FileSystemObserver: any;
declare var IMPCOMP: any;

/** An entry of the loading table (ST.files) as ruoli-*.js reads it: `role`/`sub` are samples/1 `kind` and `blank_kind`, `time` is in minutes, `gR`, `gT` = role and time proposed from the name (until the student edits them). */
type Voce = { name: string; kind?: string; use: boolean; type: string; role?: string; sub?: string | null; time: number | null; gR?: boolean; gT?: boolean; conc?: number | null; prop?: number; ed?: number };

/** What a `catch` of the page receives: an Error, an `api/` answer `{error, error_key, params}` or `{json}` of a failed fetch; `message` is typed as present (as on an Error), the other fields are optional and the code checks what it reads. */
type Lanciato = { message: string; name?: string; key?: string; fatal?: boolean; stack?: string; error?: string; error_key?: string; params?: any; json?: any; [k: string]: any };

/** An element found by a selector on `[data-x]` attributes: the `dataset` keys are there because the selector asked for them. */
type ElementoDati = HTMLElement & { dataset: Record<string, string> };
type CampoDati = HTMLInputElement & { dataset: Record<string, string> };

// Shapes shared by libreria-cartella.js, libreria-scarica.js and libreria-worker.js (they are modules for tsc, so their own typedefs would not be global; the page loads them too).
type LibBlob = { size: number, arrayBuffer: () => Promise<ArrayBuffer>, text: () => Promise<string> };
type LibFile = { name: string, size: number, lastModified: number, slice: (a: number, b: number) => LibBlob, text: () => Promise<string> };  // a File, or the wrapper of a native file
type LibNative = LibFile & { readSync: (off: number, len: number) => Uint8Array };
type LibEnt = { name: string, size: number, mtime: number };
type LibInfo = { n: number, pos: number, neg: number, dropped: number, peaks: number, date?: number };
type LibVoce = { nome: string, tipo: string, id: string, size: number, mtime: number, stato: string, info?: any, versione?: string, nuova?: string };
type LibQuery = Record<string, string | number>;
type LibDir = { kind: string, name: string, list(sub?: string): Promise<LibEnt[]>, file(rel: string): Promise<LibFile>, write(rel: string, data: string | Blob | Uint8Array): Promise<void>, remove(rel: string): Promise<void>, replace(tmp: string, rel: string): Promise<void>, reader(file: LibFile): (off: number, len: number) => Uint8Array };  // same interface for handles and for the native folder
type LibPiece = { file: string, size: number, sha256: string };
type LibDownloadEngine = { wasm: () => Promise<any>, needWasm: () => Error, probeOpfs: () => Promise<boolean>, openSyncFile: (name: string) => Promise<LibSync>, memFile: () => LibMem, root: () => Promise<FileSystemDirectoryHandle> };
type LibSync = { read(off: number, len: number): Uint8Array, write(off: number, data: Uint8Array): void, size(): number, close(remove?: boolean): Promise<void> };
type LibMem = LibSync & { blob(): Blob };
type LibPkg = { transport?: { format: string, size: number, sha256: string, pieces: LibPiece[] }, id: string, version: string, sha256: string, size: number, pieces: LibPiece[], reader_min?: number, spectra?: number, peaks?: number, polarity?: number, index?: string, full?: { size: number, sha256: string } };  // an entry of the catalog (`index: "rebuild"`: slim download, `full` = the file once the index is added)
type LibCatalog = { format: string, libraries: LibPkg[], external?: { id: string, url: string }[], sources?: { id: string, mode: string }[] };
type LibErr = Error & { key: string, params: Record<string, unknown> };
type LibComplete = (dir: LibDir, rel: string, pkg: LibPkg, lenient?: boolean, onFrac?: (f: number) => void) => Promise<void>;
type LibNetJob = { fetchFn: LibFetch, base: string, list: LibPiece[], signal?: AbortSignal, kept: (i: number) => Promise<boolean>, save: (i: number, b: Uint8Array<ArrayBuffer>) => Promise<unknown>, onBytes: (bytes: number, done: number, waiting: boolean) => void };
type LibNet = { fetchPiece: (f: LibFetch, url: string, pc: LibPiece, signal?: AbortSignal, onBytes?: (n: number, waiting?: boolean) => void) => Promise<Uint8Array<ArrayBuffer>>, fetchAll: (o: LibNetJob) => Promise<void>, sha256: (b: Uint8Array<ArrayBuffer>) => Promise<string> };
type LibFetch = (url: string, opts?: RequestInit) => Promise<Response>;
// File System Access API members the bundled libs do not have (libreria-cartella.js reads and writes the folders with them).
interface FileSystemFileHandle { move(name: string): Promise<void>; move(dir: FileSystemDirectoryHandle, name: string): Promise<void>; createSyncAccessHandle(): Promise<FileSystemSyncAccessHandle> }
interface FileSystemDirectoryHandle { entries(): AsyncIterableIterator<[string, FileSystemHandle]> }
interface FileSystemSyncAccessHandle { close(): void; flush(): void; getSize(): number; truncate(size: number): void; read(buffer: ArrayBufferView | ArrayBuffer, options?: { at?: number }): number; write(buffer: ArrayBufferView | ArrayBuffer, options?: { at?: number }): number }
type DrawKet = any;  // Ketcher editor object or one of its parts (vendor bundle, untyped)
type DrawLine = [string | number, string][];  // one line of a drawing label: pieces [text, "sub" | "sup" | "it" | ""]
type DrawStruct = { formula: string, text: string, mass: number, nominal: number, mz: number | null, q: number, unpaired?: number, odd?: boolean, kind?: string, error?: string, cx: number, y: number, x0: number, x1: number, y0: number, y1: number };  // a connected structure of the drawing (numbers from `label/1`)
/** A file of the loading table / of ST.files as the engine reports it (shell.js, explore.js): the fields differ by experiment, so only `name` is fixed. */
type FileRiga = { name: string; [k: string]: any };
/** A file open in the session (E.files): `file` is its name in the session, `gone` marks one taken away. */
type FileAperto = { file: string; label?: string; gone?: boolean; color?: string; [k: string]: any };
/** A file still to be opened one by one (E.pending). */
type Pendiente = { file: string; label: string; state: string; msg?: string };
/** A file as the loading code handles it: the File of the picker or of a converter, plus the records that makers (Rust engine, readers module) attach. */
type FileCarica = File & { mzlabNat?: { members: { name: string; blob: Blob; gz?: boolean }[]; probed?: { reasons: string[] }; c?: number; [k: string]: any }; mzlabModulo?: { fam: string; members?: { name: string; blob: Blob }[]; c?: number; [k: string]: any }; mzlabGz?: { name: string; size: number }; mzlabTemp?: string; mzlabZipError?: string };
/** What one loading collects for the notice after it (shell.js reportLoad). */
type CaricaRep = { unopen: { name: string; ext: string; label: string; st: string }[]; other: string[]; errs: Record<string, string[]>; moved: { dam: string[]; data: string[] }; notes: string[]; diag?: Record<string, any>; [k: string]: any };

/** Loose record from the untyped engine: a panel, a session entry or a JSON reply (explore.js). */
type Bag = Record<string, any>;
/** One colour palette of explore.js PALS. */
type Palette = { seq?: string[]; seqDark?: string[]; a?: number; b?: number; aDark?: number; bDark?: number; cat: string[]; catDark: string[]; blank: string; blankDark: string; std: string; stdDark: string; dash?: boolean; plain?: boolean };
/** A (real or synthetic) event that opens the context menu of explore.js menu(). */
type CtxEv = { preventDefault: () => void, clientX: number, clientY: number, kbd?: boolean, lp?: boolean };

/** A target of the HR screening list (liste-target-core.js): a mass the list does not have is NaN/missing at run time and the core falls back from the adduct table to the monoisotopic mass. */
type TgtEntry = { id: string; name_en: string; neutral_formula: string; mz?: Record<string, number>; mz_mh: number; mz_mna: number; mz_mnh4: number; monoisotopic_mass: number; [k: string]: any };
/** A spectrum as the target core reads it: `intensity` or `y`, `precursor` or `prec` depending on the maker. */
type TgtSpec = { rt: number; level?: number; mz?: number[]; intensity?: number[]; y?: number[]; precursor?: number | null; prec?: number | null; [k: string]: any };
/** One chromatographic peak found by the target core. */
type TgtPeak = { apex_idx: number; rt_apex: number; rt_start: number; rt_end: number; height: number; area: number; sn_ratio: number; right: number };
/** The options of a target search, with the defaults applied. */
type TgtOpts = { tolerance_ppm: number; min_sn: number; min_area: number; adducts: string[] };
/** One hit of a target search (evaluatePeak). */
type TgtMatch = { id: string; name_en: string; neutral_formula: string; adduct: string; target_mz: number; observed_mz: number; ppm_error: number; rt_apex: number; rt_start: number; rt_end: number; height: number; area: number; sn_ratio: number; isotope_score: number | null; ms2_matched: boolean; proposal: string; motif: string };

/** One point of a gradient program (gradiente.js): time in min, %B and the optional flow in mL/min. */
type GradPt = { t: number; b: number; flow?: number | null };
/** A gradient model as the engine and the notebook keep it (api/gradient). */
type GradModel = { source: string; points: GradPt[]; run_time?: number; nonlinear?: boolean; [k: string]: any };
/** A row of the gradient table being edited: the cells are still text (or the numbers of the loaded model). */
type GradRow = Record<string, number | string | null>;

/** A row of the files being read, converted and indexed (CONVROWS in conversione.js). */
type ConvRow = { name: string; state: string; pc: number | null; bar?: number; floor?: number; mono?: boolean; det?: { done: number; total: number } | null; sub?: { done: number; total: number } | null; t0?: number; seen?: number; tr?: string[]; last?: string; scans?: number; kind?: string; missing?: number; note?: string; cached?: boolean; secs?: number; msg?: string; diag?: any; mem?: string };
declare var FEATMAP: any;
