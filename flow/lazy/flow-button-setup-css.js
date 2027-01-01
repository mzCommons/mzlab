// @ts-check
// The stylesheet of the settings of Flow: loaded with their scripts, so the start of the site does not wait for it. Colours only from the page variables.
(() => {
  "use strict";
  if (document.getElementById("flow-setup-css")) return;
  const s = document.createElement("style");
  s.id = "flow-setup-css";
  s.textContent = `
/* the settings: the steps in a row joined by arrows, the choice of a step on its card, the settings of the open one below */
#flow-review:has(.flow-setup){padding:0;border:0;background:none}
#flow-review .flow-setup{container-type:inline-size}
#flow-page .flow-setup .flow-row{position:relative;display:grid;margin-bottom:.9rem}
#flow-page .flow-setup .flow-row>*{grid-area:1/1;margin:0;display:grid;grid-template-columns:repeat(5,minmax(0,1fr));grid-auto-rows:1fr;gap:1.6rem}
#flow-page .flow-setup .flow-steps>*{min-height:7.75rem;gap:.2rem;padding:.55rem .65rem}
#flow-page .flow-setup .flow-steps span{color:var(--ink);font-size:1rem;font-weight:700}
#flow-page .flow-setup .flow-steps :is(strong,small){order:2}
#flow-page .flow-setup .flow-steps strong{margin-top:auto}
/* the choice on the card says it; the text stays for a screen reader */
#flow-page .flow-setup .flow-steps .picked :is(strong,small){position:absolute;width:1px;height:1px;overflow:hidden;clip-path:inset(50%);white-space:nowrap}
#flow-page .flow-setup .flow-steps [aria-selected=true]{background:var(--tint)}
#flow-page .flow-setup .flow-steps [aria-selected=true] span{color:var(--accent)}
#flow-page .flow-setup .flow-steps>*+*::before{right:calc(100% + .35rem);top:calc(50% - .4rem);width:.95rem;height:.8rem;border:0;background:var(--accent);clip-path:polygon(0 42%,62% 42%,42% 12%,55% 0,100% 50%,55% 100%,42% 88%,62% 58%,0 58%)}
/* the panel hangs from its card */
#flow-page .flow-setup .flow-steps [aria-selected=true]::after{content:"";position:absolute;left:calc(50% - .45rem);top:calc(100% + .55rem);width:.8rem;height:.8rem;z-index:1;transform:rotate(45deg);background:var(--panel);border:1px solid var(--accent);border-width:1px 0 0 1px}
#flow-page .flow-setup .flow-picks{pointer-events:none}
.flow-setup .flow-pick{position:relative;display:flex;align-items:flex-end;min-width:0;padding:.55rem .65rem}
.flow-setup .flow-pick>*{pointer-events:auto}
#flow-review .flow-setup .flow-pick select{width:100%;min-height:34px}
.flow-setup .flow-pick input{position:absolute;top:.6rem;inset-inline-end:.65rem;width:24px;height:24px;margin:0;accent-color:var(--accent)}
#flow-review .flow-setup>:is(.flow-panel,.flow-preview):not([hidden]){display:block;margin:0 0 .75rem;padding:.8rem 1rem;background:var(--panel);border:1px solid var(--line);border-radius:8px}
#flow-review .flow-setup>.flow-panel:not([hidden]){border-top-color:var(--accent)}
#flow-review .flow-setup h3{margin:0 0 .5rem;font-size:1rem}
/* one frame is enough: a part inside a panel has a title and a line, not a box */
#flow-review .flow-setup .flow-panel :is(fieldset,section){margin:0;padding:.5rem 0;border:0}
#flow-review .flow-setup legend{padding:0;font-weight:700}
#flow-review .flow-setup>.flow-two:not([hidden]){display:grid;grid-template-columns:minmax(0,1.15fr) minmax(0,1fr);gap:0 1rem;align-content:start}
.flow-setup .flow-two>*{grid-column:1;min-width:0}
.flow-setup .flow-two>:nth-child(2){grid-column:2;grid-row:1/span 9;border-inline-start:1px solid var(--line);padding-inline-start:1rem}
#flow-review .flow-setup .flow-goal{margin:0;padding:0;display:flex;flex-wrap:wrap;align-items:center;gap:0 .9rem}
#flow-review .flow-setup .flow-goal>legend{float:inline-start;margin-inline-end:auto}
#flow-review .flow-setup .flow-goal>.flow-check{margin:0}
.flow-setup .flow-goal>.flow-molecule{flex:1 1 100%}
#flow-review .flow-setup .flow-parent-preview img{height:5.25rem}
/* the three drawings of the Preview share one height, so five files fit a 900 px window */
.flow-setup .flow-pv-map svg{max-width:27rem}
/* the reactions on one line, what the water held on the next */
#flow-review .flow-setup .flow-profile>.flow-water{margin:0;display:flex;flex-wrap:wrap;align-items:center;gap:0 .6rem}
#flow-review .flow-setup .flow-water>legend{float:inline-start;font-size:.875rem}
#flow-review .flow-setup .flow-water>.flow-check{margin:0;font-size:.9rem}
@media not all and (pointer:coarse){#flow-review .flow-setup :is(.flow-goal,.flow-profile,.flow-water)>.flow-check{min-height:30px}}
/* the molecule: its name and ion on one line, what the engine read beside the drawing, the reactions under them */
#flow-review .flow-setup .flow-molecule:not([hidden]){grid-template-columns:minmax(0,1.3fr) minmax(0,1fr);gap:.4rem 1rem;align-items:start}
.flow-setup .flow-molecule>div:not([hidden],.flow-tp-said){display:contents}
.flow-setup .flow-molecule>div:first-of-type>:not(.flow-parent-preview){grid-area:1/1}
.flow-setup .flow-molecule>div+div>label:first-child{grid-area:1/2}
.flow-setup .flow-molecule .flow-parent-preview{grid-area:2/1}
#flow-review .flow-setup .flow-molecule>.flow-tp-said{grid-area:2/2;align-self:center}
#flow-review .flow-setup .flow-tp-said p{margin:.2rem 0}
#flow-review .flow-setup .flow-molecule :is(.flow-profile,.flow-lc,.flow-profile~label){grid-column:1/-1;margin:0}
/* the chromatography: the phase and the column name on one line */
#flow-review .flow-setup .flow-lc{display:flex;flex-wrap:wrap;align-items:center;gap:.3rem .8rem;padding:0;border:0}
#flow-review .flow-setup .flow-lc>legend{float:inline-start;padding:0;white-space:nowrap}
#flow-review .flow-setup .flow-lc>label{display:flex;align-items:center;gap:.4rem;white-space:nowrap}
#flow-review .flow-setup .flow-lc input{min-width:9rem}
#flow-review .flow-setup .flow-lc .flow-lc-read,#flow-review .flow-setup .flow-lc .flow-lc-column{color:var(--muted);font-size:.85em}#flow-review .flow-setup .flow-lc .flow-lc-column{overflow-wrap:anywhere}
#flow-review .flow-setup .flow-molecule select{width:100%}
#flow-review .flow-setup .flow-molecule>.flow-polymer:not([hidden]){grid-area:1/1/span 2;display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:.4rem .7rem;align-content:start;padding:0}
.flow-setup .flow-polymer>div:nth-of-type(3){grid-column:1/-1}
.flow-setup .flow-polymer label{display:grid;gap:.15rem;align-content:start;min-width:0}
.flow-setup .flow-polymer input{width:100%;min-width:0;min-height:34px}
.flow-setup .flow-polymer input[aria-invalid=true]{border-color:var(--bad)}
.flow-setup .flow-field-error{display:block;color:var(--bad);font-size:.85rem}
.flow-setup .flow-field-error[hidden]{display:none}
#flow-review .flow-setup .flow-rows{max-width:34rem}
/* a unit stays beside its number, however narrow the column */
#flow-review .flow-setup .flow-rows>div:not([role]){flex-wrap:nowrap}
#flow-review .flow-setup .flow-rows label{flex:1 1 0;min-width:0}
#flow-review .flow-setup .flow-rows>div:not([role])>span{flex:0 1 9rem}
#flow-review .flow-setup .fl-form{max-width:46rem}
/* beside the chromatogram the fields end at the divider */
#flow-review .flow-setup .flow-two .fl-form{max-width:none;grid-template-columns:minmax(0,1fr) auto}
#flow-review .flow-setup .flow-one-row{max-width:none}
#flow-review .flow-setup .flow-one-row>div{display:grid;grid-template-columns:minmax(0,1fr) 9rem 2.2rem;gap:.3rem}
#flow-review .flow-setup .flow-one-row input{width:100%}
/* the chromatogram beside the settings of Find */
.flow-setup .flow-figure svg{display:block;max-width:100%;font-family:inherit}
.flow-setup .flow-figure text{fill:var(--muted);font-size:12px;font-variant-numeric:tabular-nums}
.flow-setup .flow-figure text.said{fill:var(--ink)}
.flow-setup .flow-figure :is(.grid,.axis,.line,.level){fill:none}
.flow-setup .flow-figure :is(.grid,.axis){stroke:var(--line)}
.flow-setup .flow-figure .line{stroke-width:1.5;stroke-linejoin:round}
.flow-setup .flow-figure .level{stroke:var(--ink);stroke-dasharray:5 4}
#flow-review .flow-setup .flow-off>*,#flow-review .flow-setup .flow-goal:disabled{opacity:var(--off)}
#flow-review .flow-setup .flow-goal:disabled .flow-tp-said{display:none}
/* the files: their kind, role and time in three columns; a long list scrolls in its box */
#flow-review .flow-setup .flow-files{position:relative;padding:0}
#flow-review .flow-setup .flow-files>summary{font-weight:700;min-height:36px;align-content:center;width:max-content}
.flow-setup .flow-files-head{position:absolute;top:0;inset-inline-end:0;display:flex;align-items:center;gap:.5rem}
#flow-review .flow-setup .flow-files-head>*{margin:0;padding:0;flex:none;padding-inline:0}
#flow-review .flow-setup .flow-files-head button{padding-inline:.6rem}
#flow-review .flow-setup .flow-files-head select{max-width:11rem;min-height:34px}
.flow-setup .flow-file input[type=checkbox]{width:18px;height:18px}
.flow-setup .flow-files-list{max-height:min(24rem,46dvh);overflow:auto;overscroll-behavior:contain;margin:.4rem -4px 0;padding:0 4px 4px;border-top:1px solid var(--line)}
#flow-review .flow-setup .flow-files :is(.flow-file,.flow-heads){display:grid;align-items:center;grid-template-columns:auto minmax(0,1fr) 8.5rem 5rem;gap:0 .6rem;min-height:38px;border-bottom:1px solid var(--line)}
#flow-review .flow-setup .flow-files :is(.flow-file,.flow-heads)>label{padding-inline:.3rem}
#flow-review .flow-setup .flow-files .flow-heads>label{grid-column:1/3}
/* the name selects its file; the role and time for the selected ones then take the place of the head, so the list does not move */
#flow-review .flow-setup .flow-name{min-height:32px;min-width:0;margin:0 0 0 -.3rem;padding:.2rem .4rem;border:0;border-radius:6px;background:none;color:var(--ink);font:inherit;text-align:start;overflow-wrap:anywhere;line-height:1.25;cursor:pointer}
#flow-review .flow-setup .flow-name:hover{background:var(--soft)}
#flow-review .flow-setup .flow-name[aria-pressed=true]{background:var(--tint);color:var(--accent);font-weight:600;box-shadow:none}
#flow-review .flow-setup .flow-several:not([hidden]){display:grid;align-items:center;grid-template-columns:minmax(0,1fr) 8.5rem 5rem auto;gap:.4rem .6rem;margin:0;padding:0}
#flow-review .flow-setup .flow-several{position:absolute;top:0;inset-inline:0;z-index:2;min-height:38px;background:var(--panel)}
#flow-review .flow-setup .flow-files:not(:has(.flow-name[aria-pressed=true]))>.flow-several{visibility:hidden}
#flow-review .flow-setup .flow-several>*{margin:0;min-height:34px;width:100%}
.flow-setup .flow-several output{align-content:center;font-variant-numeric:tabular-nums}
#flow-review .flow-setup .flow-files .flow-heads{position:sticky;top:0;z-index:1;background:var(--soft);font-size:.9rem}
#flow-review .flow-setup .flow-heads b{font-weight:600}
#flow-review .flow-setup .flow-file>:is(select,input[type=text]){width:100%;grid-row:1;margin:0}
.flow-setup .flow-file>select{grid-column:3}
.flow-setup .flow-file>input[type=text]{grid-column:4}
/* the head of the column has the unit */
.flow-setup .flow-file>label~span{display:none}
#flow-review .flow-setup .flow-file .flow-condition{grid-row:2;grid-column:3/-1;width:100%;margin-block-end:.3rem}
#flow-review .flow-setup .flow-files~section{color:var(--muted);font-size:.9rem;padding-bottom:0}
#flow-review .flow-setup .flow-files~section :is(h3,p){margin:.15rem 0;font-size:inherit;font-weight:400}
@media(pointer:coarse){#flow-review .flow-setup :is(.flow-pick select,.flow-files-head select,.flow-name,.flow-several>*){min-height:44px}.flow-setup .flow-pick input{width:26px;height:26px}#flow-page .flow-setup .flow-steps>*{min-height:8.5rem}}
@container(max-width:1050px){#flow-review .flow-setup .flow-water>legend{width:100%}}
@container(max-width:900px){
  #flow-review .flow-setup .flow-goal>legend{width:100%}
  .flow-setup .flow-files-head{position:static;justify-content:space-between}
  #flow-review .flow-setup .flow-files :is(.flow-file,.flow-heads){grid-template-columns:auto minmax(0,1fr) 7.2rem 4.8rem}
  #flow-review .flow-setup .flow-several:not([hidden]){grid-template-columns:minmax(0,1fr) 7.2rem 4.8rem auto}
  #flow-review .flow-setup .flow-files .flow-heads>label{grid-column:1/-1}
  .flow-setup .flow-heads>label+span{grid-column:3}
  .flow-setup .flow-heads>span{white-space:nowrap}
  .flow-setup .flow-pick{padding-inline:.4rem}
  #flow-review .flow-setup .flow-pick select{padding-left:.4rem;padding-right:20px!important}
  #flow-page .flow-setup .flow-row>*{gap:1.1rem}#flow-page .flow-setup .flow-steps>*+*::before{right:calc(100% + .1rem)}}
/* narrow: the cards one under the other, each on one line with its choice; the arrows go down */
@container(max-width:720px){
  #flow-page .flow-setup .flow-row>*{grid-template-columns:minmax(0,1fr);gap:.9rem}
  #flow-page .flow-setup .flow-steps>*{min-height:56px;display:grid;grid-template-columns:minmax(0,1fr) minmax(0,11rem);align-content:center;gap:0 .75rem}
  #flow-page .flow-setup .flow-steps>*+*::before{display:block;right:auto;left:1rem;top:-.85rem;transform:rotate(90deg)}
  #flow-page .flow-setup .flow-steps [aria-selected=true]::after{display:none}
  #flow-page .flow-setup .flow-steps :is(span,em){grid-column:1}
  #flow-page .flow-setup .flow-steps :is(strong,small){grid-column:2;margin:0}
  .flow-setup .flow-pick{align-items:center;justify-content:flex-end;gap:.5rem}
  #flow-review .flow-setup .flow-pick select{width:min(11rem,37%)}
  #flow-review .flow-setup .flow-several:not([hidden]){grid-template-columns:minmax(0,1fr) 4.8rem auto}
  .flow-setup .flow-several output{grid-column:1/-1}
  .flow-setup .flow-pick input{position:static}
  #flow-review .flow-setup>.flow-two:not([hidden]){display:block}
  .flow-setup .flow-two>:nth-child(2){border:0;border-top:1px solid var(--line);padding:.75rem 0 0;margin-top:.5rem}
  .flow-setup .flow-files-head{position:static;flex-wrap:wrap}
}
/* the run: the same cards, each with what it found and how far it is; the bar of the step at work under them */
#flow-page .flow-wait .flow-steps>*{min-height:7rem;padding-bottom:.9rem}
#flow-page .flow-wait .flow-steps strong{color:var(--accent);font-variant-numeric:tabular-nums}
#flow-page .flow-wait .flow-steps [data-state=waiting] strong{color:var(--muted);font-weight:400}
#flow-page .flow-wait .flow-steps small:empty{display:none}
#flow-page .flow-wait .flow-steps i{background:var(--line)}/* the values to compare: one line for each parameter */
#flow-review .flow-setup>#flow-compare{margin:0 0 .75rem;padding:.6rem 1rem;background:var(--panel);border:1px solid var(--line);border-radius:8px}
#flow-review .flow-setup>#flow-compare>summary{font-weight:700}
#flow-review .flow-sweep>p{margin-block:.4rem}
.flow-sweep-lines{display:grid;gap:.5rem;margin-block:.5rem}
.flow-sweep-lines>div{display:grid;grid-template-columns:auto minmax(9rem,16rem) auto minmax(9rem,20rem) auto;align-items:center;justify-content:start;gap:.5rem}
#flow-review .flow-sweep :is(select,input){min-width:0;max-width:100%;min-height:34px;margin:0}
#flow-review .flow-sweep-lines :is(select,input){width:100%}
.flow-sweep [aria-invalid=true]{border-color:var(--bad,currentColor)}
@container (max-width:44rem){.flow-sweep-lines>div{grid-template-columns:auto minmax(0,1fr)}.flow-sweep-lines>div>button{grid-column:2;justify-self:start}}
/* the studies of a queue: added ones while a run goes on, and their results */
.flow-queue{margin:0 0 .75rem}
.flow-queue:has(table){padding:.6rem 1rem;background:var(--panel);border:1px solid var(--line);border-radius:8px}
.flow-queue-table table{width:auto}
.flow-queue>button{margin:0;min-height:34px}
.flow-queue>p:not(.sr-only){margin:.4rem 0 0}
.flow-queue-table :is(th,td){padding:.2rem .7rem;text-align:start}
.flow-queue-table tbody th{font-weight:400;overflow-wrap:anywhere}
.flow-queue-table td small{display:block}
.flow-queue-table button{margin:0}
`;
  document.head.append(s);
})();
