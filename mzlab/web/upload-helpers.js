// @ts-strict
// @ts-noany
// Upload helpers split out of shell.js (classic script, shared globals): file kind, sessionStorage-backed "seen groups", duplicate filter.
function fileKind(/** @type {string} */ name){const n=name.toLowerCase();if(/\.(mzml|dam)$/.test(n))return null;const M=window.LETTORI_MOD;if(M&&M.extensions().some((/** @type {string} */ e)=>n.endsWith(e)))return null;return window.FORMATI_NOTI.classify(n)||"other"}
function ssGet(/** @type {string} */ k){try{return sessionStorage.getItem(k)}catch(e){return null}}
function ssSet(/** @type {string} */ k,/** @type {string} */ v){try{sessionStorage.setItem(k,v)}catch(e){}}
const SEEN_GROUPS=new Set();
function groupHash(/** @type {{ name: string, size: number }[]} */ files){const s=files.map(f=>f.name+":"+f.size).sort().join("|");let h=5381;for(let i=0;i<s.length;i++)h=(h*33^s.charCodeAt(i))>>>0;return h+"."+files.length}
function groupSeen(/** @type {string} */ h){let a=[];try{a=JSON.parse(ssGet(NOMI.KEY("unopen"))||"[]")}catch(e){}return SEEN_GROUPS.has(h)||a.includes(h)}
function groupMark(/** @type {string} */ h){SEEN_GROUPS.add(h);try{const a=JSON.parse(ssGet(NOMI.KEY("unopen"))||"[]");a.push(h);ssSet(NOMI.KEY("unopen"),JSON.stringify(a.slice(-50)))}catch(e){}}
function namesCut(/** @type {string[]} */ a,/** @type {number} */ max){return a.slice(0,max).map(esc).join(", ")+(a.length>max?"…":"")}
// ONE notice for the whole loading: files that cannot be opened in the browser (count + collapsible list), unknown formats and read errors, one line per kind
const closeUnopen = (() => {
  /** @type {HTMLElement | null} */ let previous = null;
  const notice = typeof document === "undefined" ? null : document.getElementById("unopen");
  notice?.addEventListener("focusin", e => {
    const from = e.relatedTarget;
    if (from instanceof Node && notice.contains(from)) return;
    previous = from instanceof HTMLElement ? from : null;
  });
  return () => {
    const u = $("#unopen");
    const target = u.contains(document.activeElement) ? previous : null;
    previous = null;
    u.hidden = true;
    u.textContent = "";
    if (target?.isConnected) target.focus();
  };
})();
// Tablets, phones and narrow windows hide the file list, the only place that marks a file read in part: the end of a loading says it in the notice too
function cutNotice() {
  const cut = CONVROWS.rows.filter((/** @type {ConvRow} */ r) => r.state === "done" && (r.missing || CONV_NOTES.includes(r.note || "")));
  // under 1100 px the panel hides by itself once the charts are drawn (AUTO_W of barra.js): the width says it before the layout does
  if (!cut.length || document.getElementById("flst")?.offsetParent && !matchMedia("(max-width: 1099.98px)").matches) return;
  const u = $("#unopen"), html = cut.map((/** @type {ConvRow} */ r) => h`<p data-cut><b>${r.name}</b>: ${CONVROWS.label(r)}</p>`).join("");
  if (u.hidden) { u.innerHTML = h`${raw(html)}<div class="row"><button type="button" class="sec" data-a="close">${I18N.t("common.close")}</button></div>`; u.querySelector("[data-a=close]").onclick = closeUnopen; u.hidden = false; }
  else u.querySelector(".row")?.insertAdjacentHTML("beforebegin", html);
}
/** @typedef {{msg: string, names: string[], why: string}} LoadFailure */
// Keep the original names on the notice rows. Display text may be translated or truncated.
const loadFailureRows = /** @type {WeakMap<Element, LoadFailure>} */ (new WeakMap());
function showLoadFailure(/** @type {Element} */ row, /** @type {LoadFailure} */ failure) {
  const {msg, names, why} = failure, message = esc(msg);
  const line = names.length === 1
    ? (msg.includes(names[0]) ? message : I18N.t("unopen.err.one", {name: esc(names[0]), message}))
    : I18N.t("unopen.err.many", {n: names.length, names: namesCut(names, 3), message});
  const text = row.querySelector("p");
  if (text) text.innerHTML = line + esc(why);
}
function bindLoadFailures(/** @type {HTMLElement} */ notice, /** @type {LoadFailure[]} */ failures) {
  notice.querySelectorAll(":scope > .fail").forEach((row, i) => {
    loadFailureRows.set(row, failures[i]);
    showLoadFailure(row, failures[i]);
  });
}
function clearLoadFailure(/** @type {string} */ name) {
  const notice = document.getElementById("unopen");
  if (!notice || notice.hidden) return;
  notice.querySelectorAll(":scope > .fail").forEach(row => {
    const failure = loadFailureRows.get(row);
    if (!failure?.names.includes(name)) return;
    failure.names = failure.names.filter(n => n !== name);
    if (failure.names.length) return showLoadFailure(row, failure);
    if (notice.querySelectorAll(":scope > :not(.row)").length === 1) return closeUnopen();
    if (row.contains(document.activeElement)) notice.querySelector("[data-a=close]")?.closest("button")?.focus();
    row.remove();
  });
}
/** An mzML of the list with spectra missing (cut, or opened while it was still being copied: the copy may hold its final size from the start) is read again when it is given again: it may be whole now. */
const readInPart=(/** @type {string} */ name)=>/\.mzml(\.gz)?$/i.test(name)&&(/** @type {any} */ (window).MZLAB_LR?.missing?.get(name)||0)>0;
/** The rows of the list that given mzML files are: file -> name of its row, null when it is none of them; a file with nothing to compare is not in the map. A row is the file when it has
 * the same size, a name the file could have got in the list (its own, «x_2», «x (folder)») and the same first and last 64 KB (`lr_same`, the `probe` of its index): two runs of one method can
 * have one name and one size, and a folder given again must not enter a second time under its folder names. */
async function givenRows(/** @type {FileCarica[]} */ files){const known=new Map(),rb=ST.files.length?window.MZLAB_RUST:null;if(!rb||!rb.rpc)return known;
  const part=(/** @type {string} */ n)=>/^(.*?)(\.mzml)$/i.exec(n),bySize=new Map();ST.files.forEach((/** @type {FileRiga} */ g)=>{bySize.has(g.size)||bySize.set(g.size,[]);bySize.get(g.size).push(g)});
  for(const f of files){const p=f.mzlabNat||f.mzlabModulo||f.mzlabGz?null:part(plainName(f.name));if(!p)continue;
    const like=(bySize.get(f.size)||[]).filter((/** @type {FileRiga} */ g)=>{const q=part(g.name);return q&&q[1].startsWith(p[1])&&/^(_\d+| \(.*\))?$/.test(q[1].slice(p[1].length))});
    if(!like.length)continue;known.set(f,null);
    for(const g of like.sort((/** @type {FileRiga} */ a,/** @type {FileRiga} */ b)=>a.name.length-b.name.length))try{if(JSON.parse((await rb.rpc({op:"lr_same",name:g.name,blob:f})).info).same){known.set(f,g.name);break}}catch(_){known.delete(f);break}}      // no index to compare with: name and size decide, as for any other file
  return known}
/** A row whose copy in the browser is cut (rust-carica.js storedCut) takes back the file its index was built from, when that file is given again: it then needs no loading. The files left to load. */
async function restoreCopies(/** @type {FileCarica[]} */ files){const lr=/** @type {any} */ (window).MZLAB_LR,left=/** @type {FileCarica[]} */ ([]);
  for(const f of files){const n=f.mzlabNat||f.mzlabModulo||f.mzlabGz?"":plainName(f.name);let done=false;
    if(lr?.cut?.has(n))try{done=await lr.restore(n,f)}catch(e){/* no room, or in use: the file goes the usual way */}
    if(!done)left.push(f)}
  if(left.length<files.length){renderFileList();renderFiles()}
  return left}
/** The list of files in the answer of an upload, with the rows it does not know yet: two uploads that end together can be answered in the other order (seen in Firefox), and the older list
 * would take the file loaded last out of the table before it opened. */
const withLoaded=(/** @type {FileRiga[]} */ list)=>{const has=new Set(list.map(f=>f.name));return [...list,...ST.files.filter((/** @type {FileRiga} */ f)=>!has.has(f.name)&&(OPENNOW.coming(f.name)||CONVROWS.find(f.name)?.state==="done"))]};
function dropDups(/** @type {FileCarica[]} */ files,/** @type {Map<FileCarica, string | null>} */ known=new Map()){
  // a file of the table that is not open (removed, set aside) is not a duplicate: picking it again ticks it, as its box in the table would; one still on its way in (queued or opening) is a duplicate
  const row=(/** @type {FileCarica} */ f)=>{const k=known.get(f);return k===null?undefined:ST.files.find((/** @type {FileRiga} */ g)=>g.name===(k||plainName(f.name))&&g.size===f.size)},again=files.filter(f=>{const g=row(f);return !INFLIGHT.has(fkey(f))&&g&&!readInPart(g.name)&&g.kind in GORD&&!OPENNOW.isOpen(g.name)&&!OPENNOW.coming(g.name)});
  if(again.length){again.forEach(f=>OPENNOW.tick(row(f),true));renderFiles();files=files.filter(f=>!again.includes(f))}
  const dups=files.filter(f=>INFLIGHT.has(fkey(f))||(row(f)&&!readInPart(row(f).name)));if(!dups.length)return files;
  const msg=dups.length===1?I18N.t("load.dup.one",{name:dups[0].name}):I18N.t("load.dup.many",{n:dups.length});CartCarica.note(msg);setTimeout(()=>{const n=$("#cartinfo");if(n&&n.textContent===msg)CartCarica.note("")},5000);
  dups.forEach(f=>{const tr=[...document.querySelectorAll("#flist tr")].find(r=>r.querySelector(".ldname")?.getAttribute("title")===(row(f)||f).name);if(tr){tr.classList.add("dupflash");tr.scrollIntoView({block:"nearest"});setTimeout(()=>tr.classList.remove("dupflash"),1800)}});
  return files.filter(f=>!dups.includes(f))}
/** A whole mzXML, mzML or CDF under the name of another format (public archives keep some as `.raw`) takes the name of what it holds, `mzlabFrom` keeps the one given for the notice
 * and a .zip under the name of a run (`S1.raw`) goes on as `S1.zip` (`zipread::named_as_run`)
 * (`renamed.rs` of mzlab-lettori does the same in the CLI and the app, where a file of the disk is a stub with no bytes here). The data file of a Bruker run alone (`S1.yep`, `S1.baf`) is the run `S1.d`;
 * a `.raw` of TotalChrom or of a TRIFT takes the ending its module goes by. */
async function openFormats(/** @type {FileCarica[]} */ files){
  return (await Promise.all(files.map(async f=>{
    if(!(f instanceof File)||f.mzlabNat||f.mzlabModulo||f.mzlabGz||f.mzlabZipError||/\.(i?mzml|ibd|gz|zip|scan)$/i.test(f.name))return f;
    const b=/\.(yep|baf)$/i.exec(f.name),k=b&&b[1].toLowerCase(),h=k&&new Uint8Array(await f.slice(0,8).arrayBuffer().catch(()=>new ArrayBuffer(0))),name=f.name.slice(0,-4)+".d";
    if(h&&(/^application\/x-mzlab-file/.test(f.type)||(k==="yep"?[89,101,108,108,111,112]:[9,0,160,191]).every((x,i)=>h[k==="yep"?i:i+4]===x)))return AgilentD.toMzml([{name,root:CartCarica.dir(f)+name+"/",bruker:true,missing:[],found:[],files:{[/** @type {string} */ (k)]:f}}]);
    const t=await f.slice(0,4096).text().catch(()=>""),kind=/<mzXML/.test(t)?"mzXML":/<(indexed)?mzML/.test(t)?"mzML":/^CDF[\x01\x02]/.test(t)?"CDF":/^PK\x03\x04/.test(t)&&/\.(raw|d|wiff)$/i.test(f.name)?"zip":/^TITLE [^]*TYPE MASSSPEC/.test(t)?"xy":"";      // a file that cannot be read says so when it is opened
    if(t.startsWith("PENX")&&/\.raw$/i.test(f.name))return CartCarica.renamed(f,f.name.slice(0,-3)+"penx");
    if(t.startsWith("SOFH")&&/\.raw$/i.test(f.name))return CartCarica.renamed(f,f.name.slice(0,-3)+(f.name.endsWith("RAW")?"TRIFT":"trift"));
    if(!kind||f.name.toLowerCase().endsWith("."+kind.toLowerCase())||(kind==="CDF"&&/\.nc$/i.test(f.name)))return f;
    const g=/** @type {FileCarica} */ (CartCarica.renamed(f,f.name.replace(/(.)\.[^.]*$/,"$1")+"."+kind));g.mzlabFrom=f.name;return g}))).flat()}
/** A loose file with the name of a row of the list (another size, or read in part: else the same size is a duplicate, dropDups) must not replace that row and inherit its role, time and
 * type: it enters under the next free name ("x_2.mzML"), and so does a second one of the batch with a name. Names with a sign the list cannot hold (signRename) and .wiff pairs keep their own rules. */
function clashRename(/** @type {FileCarica[]} */ files,/** @type {CaricaRep} */ rep){
  const used=new Set((ST.files||[]).map((/** @type {FileRiga} */ x)=>x.name.toLowerCase()));
  return files.map(f=>{const key=f.name.toLowerCase();
    if(!(f instanceof File)||f.mzlabNat||f.mzlabModulo||plainName(f.name)!==f.name||/\.wiff(\.scan)?$/i.test(f.name)||!used.has(key)){used.add(key);return f}
    const m=/^(.*?)((?:\.mzdata)?(?:\.[A-Za-z0-9]+)?(?:\.gz)?)$/i.exec(f.name)||[f.name,f.name,""];let i=2,n=m[1]+"_2"+m[2];
    while(used.has(n.toLowerCase()))n=m[1]+"_"+(++i)+m[2];used.add(n.toLowerCase());rep.notes.push(I18N.t(readInPart(f.name)?"load.note.partAgain":"load.note.nameClash",{from:f.name,to:n}));
    return CartCarica.renamed(f,n)})}
// the members of a file without their names, for the diagnosis: ".wiff 1.2 MB + .wiff.scan 57.0 MB"
const memDesc=(/** @type {{ name: string, size: number }[]} */ fs)=>fs.map(b=>`${(String(b.name).match(/\.[^./\\]+(\.scan)?$/i)||["?"])[0]} ${(b.size/1048576).toFixed(1)} MB`).join(" + ");

// true once after × on a loading row (upload-rows.js); the file can be given again
function removedWhileLoading(/** @type {FileCarica} */ f) { if (!CONVROWS.skip.delete(f.name)) return false; INFLIGHT.delete(fkey(f)); return true; }
// read all the same: out of the engine
const unload = (/** @type {string} */ name) => freeRemoved(() => post("api/remove", { name }).then((/** @type {any} */ j) => mergeFiles(j.files || [])).catch((/** @type {any} */ e) => console.warn("remove", name, e)));
// given again after ×: a file still queued gets its row back
function regiven(/** @type {FileCarica[]} */ files) { for (const f of files) if (CONVROWS.skip.delete(f.name) && INFLIGHT.has(fkey(f))) { OPENNOW.release(f.name); CONVROWS.add(f.name, "wait"); } }
