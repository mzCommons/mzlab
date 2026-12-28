// The start check on macOS (`smoke.rs`, only with MZLAB_SMOKE): the three window buttons against the controls of the header, after each thing that
// lays the title bar out again. One entry for each: where the lights are (x and y of each) and the line and the first control they are compared with.
(async () => {
  const T = window.__TAURI__, W = T.window.getCurrentWindow(), root = document.documentElement, header = document.querySelector("header");
  const { line } = await import("./static/mac-lights.js"), rest = ms => new Promise(r => setTimeout(r, ms)), out = state.lights = [];
  const look = async name => {
    const l = await T.core.invoke("smoke_lights"), xs = [...header.querySelectorAll("button")].map(b => b.getBoundingClientRect()).filter(r => r.width);
    return { name, at: l && l.at, zoom: l && l.zoom, moves: l && l.moves, line: line(header), first: Math.min(...xs.map(r => r.left)), height: header.offsetHeight, full: await W.isFullscreen() };
  };
  const level = l => l.at && l.at.every(p => Math.abs(p[1] - l.line) <= 1);
  const step = async (name, act) => {
    try { await act(); } catch (e) { out.push({ name, error: String(e && e.message || e) }); return; }
    await rest(700);
    let l = await look(name);
    for (let i = 0; i < 40 && !level(l); i++) { await rest(100); l = await look(name); }
    await rest(300);      // and there they stay
    out.push(await look(name));
  };
  const zoom = action => T.core.invoke("ui_zoom", { action }), title = document.title;
  const full = async on => { await W.setFullscreen(on); for (let i = 0; i < 80 && await W.isFullscreen() !== on; i++) await rest(100); await rest(1200); };
  await step("start", async () => {});
  await step("title", () => W.setTitle("mzLab lights"));
  await step("dark", () => T.core.invoke("window_look", { css: "rgb(20, 22, 26)" }));
  await step("light", () => T.core.invoke("window_look", { css: "rgb(255, 255, 255)" }));
  await step("other size", () => W.toggleMaximize());
  await step("size back", () => W.toggleMaximize());
  await step("zoom in", async () => { await zoom("in"); await zoom("in"); });
  await step("zoom out", async () => { for (let i = 0; i < 4; i++) await zoom("out"); });
  await step("zoom reset", () => zoom("reset"));
  await step("tall header", async () => { header.style.paddingTop = "34px"; });
  await step("header back", async () => { header.style.paddingTop = ""; });
  await step("full screen and back", async () => { await full(true); out.push({ ...await look("full screen"), skip: true }); await full(false); });
  await step("title after full screen", () => W.setTitle(title));
  const before = await look("still"); await rest(2000);
  out.push({ ...await look("still"), before: before.moves });
})().catch(e => { state.lightsError = String(e && e.message || e); }).then(send);
return;
