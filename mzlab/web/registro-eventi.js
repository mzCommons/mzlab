// @ts-nocheck
// The events of the instrument (error log of a .raw) in the big dialog: a table per file, its name above it when there are several; each time is a button that moves the cursor of the
// first chromatogram there (metodo-registro.js, the table of the Method window). Classic script, loaded on demand (loadScript) by registro-serie.js together with metodo-registro.js.
function REGISTRO_EVENTI(shown) {
  big(I18N.t("ctl.kind.events"), `<div class="muted sm" style="margin-bottom:6px">${EH(I18N.t("ctl.kind.events.title"))}</div>` + shown.map(([f, ev]) => (shown.length > 1 ? `<h4>${EH(f.label || f.file || "")}</h4>` : "") + METODO_REGISTRO.html(ev, f)).join(""));
}
