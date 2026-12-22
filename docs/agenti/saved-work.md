# Saved work: files that move, go missing or cannot be read

Test: `e2e_session_files`. The notebook itself (merge between tabs, flush at closing) is in [data-loading.md](data-loading.md).

- **One place, three uses**: the place of a file in `E.files` is also its index in the engine session (`k=` of the routes) and part of the trace keys (`m|2|tx`, `x|0|mz`). Integrations (with every version in `peakHistory`), hidden traces and undo snapshots hold it.
- **Places change** in `reindexAfterFree` (a removal without undo), `reorderFilesRaw` (drag, sort, groups, undo of the file list) and `bootSession0`. All three call `FILEIDX.follow` (`file-index.js`). A new field that names a file by place goes there, not in the callers.
- **New order**: `MZLAB_LR.reorder` puts the items of the session in the order of the page. `rb.noteOrder` opens the slots again at the next request, once for many moves. `FILEIDX.forget` empties the answers kept by place.
- **Records**: `panelRec` writes file names for `k`, `ref`, `bk`, `bg`, `ks`. The places inside `ints` and `hid` refer to `NB.ui.files` in the notebook and to `names` in an undo record. `reopenPanel` moves them to the files of now.
- **Missing file** (`session-away.js`, loaded only then): a panel of a missing file, or of a tab with no file left, waits in `NB.ui.away` with label, colour, group and sample roles. An integration of a missing file on a panel that opens waits in `p.away`. A notice names the files. Both come back when a file with that name is opened. While none of the saved files is here (`idle`) no waiting panel opens: another file gets the usual ones. A file removed on purpose (`gone`) does not wait.
- **Failed read** (`nbRead`): three tries, then `nbUnread`. While it is set nothing is written over the stored notebook and the notice of `nb-non-salvato.js` is on. "Try again" reads first, then writes. The engine worker reports a failed read of IndexedDB (`err.store.read`), it never answers "empty".
