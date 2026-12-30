// @ts-check
// Style of the «What is it?» / «Identify all the MS2» window (libreria-finestra.js), kept apart so that file stays within its line limit.
export const CSS = `#libwhat{resize:both;overflow:hidden;padding:12px 14px;box-sizing:border-box}
/* Percentages follow the zoomed containing block, including for restored sizes. */
#libwhat:not(.lw-dock){width:96%;height:92%;min-width:min(640px,96%);min-height:min(420px,92%);max-width:98%;max-height:98%}
#libwhat[open]{display:flex;flex-direction:column;gap:6px}#libwhat .lw-head{display:flex;flex-wrap:wrap;align-items:center;gap:8px 12px}#libwhat h3{margin:0;font-size:calc(16px*var(--tz,1))}
#libwhat .lw-q{flex:1;min-width:120px}#libwhat .lw-prec input{width:96px}#libwhat button,#libwhat summary,#libwhat select,#libwhat input{min-height:24px}#libwhat input{margin:0}#libwhat input[type=checkbox]{width:auto}
#libwhat .lw-pop{position:relative}#libwhat .lw-pop>summary{list-style:none;cursor:pointer;border:1px solid var(--line);border-radius:6px;padding:2px 8px;display:inline-flex;align-items:center;min-width:24px;background:var(--panel)}
#libwhat .lw-pop>summary::-webkit-details-marker{display:none}#libwhat .lw-menu{position:absolute;right:0;top:calc(100% + 4px);z-index:5;background:var(--panel);color:var(--ink);border:1px solid var(--line);border-radius:8px;padding:10px;min-width:260px;box-shadow:0 6px 20px color-mix(in srgb,var(--ink) 18%,transparent);display:flex;flex-direction:column;gap:6px;font-size:calc(12px*var(--tz,1))}
#libwhat #lw-dl .lw-menu{position:fixed;inset:auto;box-sizing:border-box;width:302px;min-width:0;max-width:calc(100vw - 16px);
  gap:0;padding:7px;border-radius:16px;font-size:calc(15px*var(--tz,1));line-height:1.35;box-shadow:0 22px 50px -14px #20152636,0 3px 9px #19132414}
#libwhat #lw-dl button{box-sizing:border-box;min-height:var(--menu-row,39px);padding:4px 11px;text-align:start;font:inherit;
  border:0;border-radius:9px;background:transparent;color:var(--ink);white-space:normal;overflow-wrap:anywhere}
#libwhat #lw-dl button:is(:hover,:focus-visible):not([aria-disabled=true]){background:var(--soft)}
#libwhat #lw-dl button:focus-visible{outline:2px solid var(--accent);outline-offset:-2px}
#libwhat #lw-dl button[aria-disabled=true]{color:var(--muted);cursor:default}
@media(pointer:coarse){#libwhat #lw-dl button,#libwhat #lw-dl summary{min-height:44px;min-width:44px}}
#libwhat .lw-menu label{display:flex;justify-content:space-between;gap:10px;align-items:center}#libwhat .lw-menu input{width:72px}#libwhat .lw-menu hr{border:0;border-top:1px solid var(--line);margin:4px 0;width:100%}
#libwhat .lw-vd{border:1px solid var(--line);border-radius:8px;padding:6px 10px;font-size:calc(13px*var(--tz,1))}#libwhat .lw-vd .lvb{font-size:calc(13px*var(--tz,1))}#libwhat .lw-vd ul{margin:4px 0;padding-left:18px}#libwhat .lw-vd summary{cursor:pointer;font-size:calc(12px*var(--tz,1));width:max-content}
#libwhat .lw-main{flex:1;min-height:0;display:grid;grid-template-columns:minmax(380px,52%) minmax(0,1fr);gap:12px}#libwhat .lw-left,#libwhat .lw-right{min-height:0;min-width:0;display:flex;flex-direction:column;gap:6px}
#libwhat .lw-right{overflow:auto}#libwhat [role=tablist]{display:flex;gap:4px;border-bottom:1px solid var(--line)}#libwhat [role=tab]{border:1px solid transparent;border-bottom:0;border-radius:6px 6px 0 0;background:none;padding:4px 12px;cursor:pointer;color:var(--muted)}
#libwhat [role=tab][aria-selected=true]{border-color:var(--line);background:var(--panel);color:var(--ink);font-weight:600;margin-bottom:-1px}#libwhat .lw-tbl{flex:1;min-height:0;overflow:auto;border:1px solid var(--line);border-radius:6px}
#libwhat table{border-collapse:collapse;width:100%}#libwhat .lw-tbl table{table-layout:fixed}#libwhat td,#libwhat th{padding:4px 8px;border-bottom:1px solid var(--line);text-align:left;font-size:calc(12px*var(--tz,1));vertical-align:top}
#libwhat .lw-tbl td{overflow:hidden;text-overflow:ellipsis;white-space:nowrap}#libwhat .lw-tbl td.nm{white-space:normal;overflow-wrap:anywhere}#libwhat .lw-tbl td.bg{white-space:normal;overflow-wrap:anywhere}#libwhat .lw-sub{display:block;color:var(--muted);font-size:.92em}#libwhat .lw-below{margin-top:4px;padding:3px 8px;border-left:3px solid var(--warn);background:var(--tint);font-size:.95em}#libwhat td.lw-int{background:linear-gradient(to left,var(--tint) var(--w),transparent var(--w))}#libwhat .lw-ic{display:inline-grid;place-items:center;min-width:28px;padding:2px 4px}#libwhat .lw-ic[aria-pressed=true]{color:var(--accent);background:var(--tint)}#libwhat .num{text-align:right;font-variant-numeric:tabular-nums;white-space:nowrap}
#libwhat .lw-tbl th{position:sticky;top:0;background:var(--panel);z-index:1;font-weight:600;vertical-align:bottom}#libwhat th button{all:unset;cursor:pointer;display:inline-block;max-width:100%;white-space:normal;min-height:24px;line-height:1.2}
#libwhat th button:focus-visible,#libwhat tr.row:focus-visible{outline:2px solid var(--accent);outline-offset:-2px}#libwhat tr.row{display:table-row;cursor:pointer}#libwhat tr.row:hover,#libwhat tr.row.sel{background:var(--sel)}
#libwhat [data-grp]{font-size:calc(11px*var(--tz,1));padding:0 6px;margin-left:4px}#libwhat .lw-id{display:flex;gap:12px;align-items:flex-start}#libwhat .lw-mol{flex:none;border-radius:8px;display:grid;place-items:center;overflow:hidden;background:var(--panel)}
#libwhat .lw-mol svg{width:100%;height:100%}#libwhat .lw-meta{min-width:0;font-size:calc(12px*var(--tz,1));display:flex;flex-direction:column;gap:2px}#libwhat .lw-meta h4{margin:0 0 2px;font-size:calc(15px*var(--tz,1));overflow-wrap:anywhere}
#libwhat .lw-plot{position:relative}#libwhat .lw-legend{display:flex;align-items:center;gap:8px;flex-wrap:wrap}#libwhat canvas{width:100%;height:clamp(300px,42vh,520px);display:block;border:1px solid var(--line);border-radius:6px}#libwhat .lw-strip{min-height:1.4em;margin-top:4px}#libwhat canvas:focus-visible{outline:2px solid var(--accent);outline-offset:2px}#libwhat .lw-pin{position:absolute;top:0;width:0;border-left:1px dashed var(--accent);pointer-events:none}#libwhat .lw-pinbox{white-space:pre-line;position:absolute;pointer-events:none;background:var(--panel);color:var(--ink);border:1px solid var(--accent);border-radius:4px;padding:2px 6px;font-size:calc(12px*var(--tz,1));max-width:min(44ch,66%);z-index:3}#libwhat .lw-band{position:absolute;top:0;background:var(--accent);opacity:.18;pointer-events:none;z-index:1}#libwhat .lw-tip{position:absolute;pointer-events:none;background:var(--panel);color:var(--ink);border:1px solid var(--line);border-radius:4px;padding:2px 6px;font-size:calc(12px*var(--tz,1));white-space:nowrap;z-index:2}
#libwhat .lw-more table{width:auto}#libwhat .lw-more dl{display:grid;grid-template-columns:max-content 1fr;gap:2px 12px;margin:4px 0}#libwhat .lw-more dt{color:var(--muted)}#libwhat .lw-more dd{margin:0;overflow-wrap:anywhere}
#libwhat .lw-more summary{cursor:pointer}@media (max-width:900px){#libwhat .lw-main{grid-template-columns:minmax(0,1fr);overflow:auto}#libwhat .lw-tbl{max-height:45vh}}
#libwhat .lw-th{display:block;width:56px;height:40px;padding:0;border:1px solid var(--line);border-radius:4px;background:var(--panel);color:var(--muted);cursor:zoom-in;overflow:hidden}#libwhat .lw-th svg{width:100%;height:100%;display:block}#libwhat td.st{padding:2px 4px}
#libwhat .lw-big{position:fixed;top:50%;left:50%;transform:translate(-50%,-50%);z-index:5;display:flex;flex-direction:column;gap:6px;align-items:flex-end;padding:10px;max-width:min(92vw,400px);background:var(--panel);color:var(--ink);border:1px solid var(--line);border-radius:8px;box-shadow:0 6px 24px rgba(0,0,0,.35)}#libwhat .lw-big .lw-bigsvg{width:360px;max-width:100%;height:260px;display:grid;place-items:center}#libwhat .lw-big svg{width:100%;height:100%}#libwhat .lw-big code{align-self:stretch;-webkit-user-select:text;user-select:text;overflow-wrap:anywhere;font-size:calc(12px*var(--tz,1))}
#libwhat .lw-fold{font-size:calc(11px*var(--tz,1));padding:0 6px;margin-left:4px}#libwhat tr.lw-fw td.nm{padding-left:22px}#libwhat tr.lw-fw{background:color-mix(in srgb,var(--tint) 35%,transparent)}
dialog.lw-ledger{color:var(--ink);background:var(--panel);max-width:92vw;max-height:85vh;border:1px solid var(--line);border-radius:8px;padding:14px}
dialog.lw-ledger h3{margin:0 0 10px}dialog.lw-ledger>*{margin:4px}dialog.lw-ledger output{display:inline-block;padding:0 6px}dialog.lw-ledger>div{overflow:auto;max-height:60vh}
dialog.lw-ledger table{border-collapse:collapse;font-size:calc(12px*var(--tz,1))}dialog.lw-ledger :is(td,th){border-bottom:1px solid var(--line);padding:6px;text-align:left;overflow-wrap:anywhere;min-width:5em}dialog.lw-ledger th{position:sticky;top:0;background:var(--panel)}
#libwhat .lw-main [hidden]{display:none}
#libwhat .lw-tools,#libwhat .lw-compare{display:flex;align-items:center;gap:6px;flex-wrap:wrap;font-size:calc(12px*var(--tz,1))}
#libwhat .lw-tools>input{flex:1;min-width:9em}
#libwhat .lw-tools output,#libwhat .lw-properties,#libwhat .lw-quality{color:var(--muted)}
#libwhat .lw-tools .lw-menu{min-width:12em;width:max-content;max-width:70vw}
#libwhat .lw-tools label{justify-content:flex-start}
#libwhat #li-tri label input:not([type=checkbox]){width:3.6em}#libwhat #li-tri output{margin-left:auto}#libwhat .lw-tri{display:inline-flex;gap:2px}#libwhat .lw-tri button{min-width:26px;padding:0 6px}
#libwhat .lw-tri button[aria-pressed=true]{background:var(--accent);color:var(--on-accent,var(--panel));border-color:var(--accent);font-weight:700}#libwhat col.lw-dec{width:100px}#libwhat td.lw-dec{padding:3px 4px}#libwhat .lw-act{display:none}#libwhat #li-tri label{display:inline-flex;align-items:center;gap:4px}
@media (max-width:900px){#libwhat:not(.lw-dock) col.lw-dec{width:38px}#libwhat:not(.lw-dock) th.lw-dec span{position:absolute;clip-path:inset(50%);width:1px;height:1px;overflow:hidden}#libwhat:not(.lw-dock) td.lw-dec .lw-tri{flex-direction:column}}
#libwhat.lw-dock .lw-act{display:inline-flex}#libwhat.lw-dock col.lw-dec{width:0}#libwhat.lw-dock td.lw-dec{position:relative;overflow:visible;padding:0;height:58px}#libwhat.lw-dock td.lw-dec .lw-tri{position:absolute;right:14px;top:31px}#libwhat.lw-dock th.lw-dec{padding:0}#libwhat.lw-dock td.lw-dec button[aria-pressed=false],#libwhat.lw-dock th.lw-dec span{display:none}
#libwhat .lw-tools .lw-menu input{width:auto}
#libwhat .lw-compare div{flex-basis:100%;overflow-wrap:anywhere}
#libwhat .lw-properties:empty{display:none}
#libwhat .lw-properties{font-variant-numeric:tabular-nums;line-height:1.55}
#libwhat .lw-quality{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:12px;border-top:1px solid var(--line);padding-top:8px;font-size:calc(11px*var(--tz,1))}
#libwhat .lw-quality figure.lw-wide{grid-column:1 / -1}
#libwhat .lw-quality figure.lw-wide canvas{height:clamp(100px,18vh,230px)}
#libwhat .lw-quality figcaption button{float:right;font-size:inherit;margin-left:4px}
#libwhat .lw-quality{max-height:36vh;overflow:auto;flex-shrink:0}
#libwhat .lw-quality:empty{display:none}
#libwhat .lw-quality figure{margin:0;min-width:0}
#libwhat .lw-quality figcaption{color:var(--ink);font-weight:500;min-height:2.6em}
#libwhat .lw-quality figure div:first-of-type{display:flex;justify-content:space-between;gap:4px;text-align:center;flex-wrap:wrap}
#libwhat .lw-quality canvas{height:clamp(50px,9vh,100px);width:100%;box-sizing:border-box;border:0;border-bottom:1px solid var(--line);border-radius:0}
#libwhat .lw-meta{flex:1}
#libwhat .lw-mol{width:min(35%,230px);height:145px;border:0}
#libwhat .lw-main .lw-plot canvas{height:clamp(245px,38vh,510px);box-sizing:border-box}
#libwhat .lw-tbl td.num{font-variant-numeric:tabular-nums}
#libwhat .lw-actions{display:flex;gap:6px 12px;flex-wrap:wrap;align-items:baseline}
#libwhat .lw-reason{font-size:calc(12px*var(--tz,1));color:var(--muted);overflow-wrap:anywhere}
@media(max-width:1100px){
#libwhat .lw-tbl table{min-width:570px}
#libwhat .lw-main{grid-template-columns:minmax(0,47%) minmax(0,1fr)}
}
@media(max-width:900px),(max-height:570px){
#libwhat[open]{overflow:auto;min-height:0}
#libwhat .lw-main{display:flex;flex-direction:column;flex:none;overflow:visible}
#libwhat .lw-left,#libwhat .lw-right{display:contents}
#libwhat .lw-tbl{flex:auto;max-height:34vh;min-height:110px}
#libwhat .lw-quality{order:6}
#libwhat .lw-id{order:4}
#libwhat .lw-more{order:5}
#libwhat .lw-main .lw-plot canvas{height:clamp(200px,38vh,375px)}
}
@media(max-width:540px){
#libwhat .lw-quality{grid-template-columns:1fr}
#libwhat .lw-id{flex-direction:column}
#libwhat .lw-mol{width:100%}
}
@media (pointer:coarse){#libwhat button,#libwhat summary,#libwhat select,#libwhat input,#libwhat tr.row td{min-height:40px}}`;
