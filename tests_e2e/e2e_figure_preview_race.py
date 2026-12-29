"""Delay real PNG encoding and decoding while removing identifiers or reopening the preview."""
# covers: mzlab/web/figure-preview.js
from lib import Run, frames, free_port, sync_playwright, wait_for_js


SETUP = """async () => {
    const {openFigure} = await import('/static/figure-preview.js');
    const cv = document.createElement('canvas');
    cv.width = 381; cv.height = 123;
    cv.getContext('2d').fillRect(20, 10, 2, 90);
    const labels = {file:'private-file', sample:'private-sample'};
    const saved = [], pending = {};
    let pause;
    const encode = HTMLCanvasElement.prototype.toBlob;
    HTMLCanvasElement.prototype.toBlob = function(cb, ...args) {
        if (pause !== 'encode' || this.width !== cv.width) return encode.call(this, cb, ...args);
        pause = null;
        encode.call(this, blob => { pending.encode = () => cb(blob); }, ...args);
    };
    const decode = HTMLImageElement.prototype.decode;
    HTMLImageElement.prototype.decode = async function() {
        if (pause !== 'decode' || !this.closest('.figure-preview')) return decode.call(this);
        pause = null;
        await decode.call(this);
        await new Promise(resolve => { pending.decode = resolve; });
    };
    window.race = {
        saved, pending, hold(stage) { pause = stage; },
        open(vectorOnly = false) {
            const d = openFigure({cv}, labels, (blob, name) => saved.push({blob, name}), this.source, vectorOnly);
            this.save = d.querySelector('button[type=button]');
        }
    };
    race.open();
}"""


def desktop_case(page, dialog, press, ready, save, image):
    # An older app lacks the RPC. Only an anonymous line may reach it.
    page.evaluate("""() => {
        window.MZLAB_DESKTOP = true;
        race.source = {width:381, height:123, extra:0, primitives:[],
            title:{at:[2,10],text:'axis',size:10,color:[0,0,0]}};
        const web = window.fetch;
        race.calls = [];
        window.fetch = async (url, init) => {
            if (!String(url).endsWith('/rpc')) return web(url,init);
            race.calls.push(JSON.parse(init.body));
            if (!race.native) return new Response('{}', {status:400});
            if (race.fail) return new Response('broken');
            if (race.holdRpc) {
                race.signal = init.signal;
                await new Promise(resolve => { race.resume = resolve; });
            }
            return new Response('<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"/>',
                {headers:{'Content-Type':'application/octet-stream'}});
        };
        race.open();
    }""")
    ready()
    assert not dialog.locator("[name=format]").count()
    assert page.evaluate("race.calls.length === 1 && !race.calls[0].body.includes('axis')")
    press(dialog.locator("button[value=cancel]"))
    dialog.wait_for(state="hidden")
    # A stack may contain labels on the canvas. No raster fallback after a failed probe.
    page.evaluate("race.calls.length = 0; race.open(true)")
    wait_for_js(page, "race.calls.length > 0")
    frames(page, 5)
    dialog.locator("[name=scale]").select_option("2")
    frames(page, 8)
    assert save.is_disabled() and image.is_hidden() and not image.get_attribute("src")
    assert page.evaluate("race.calls.length === 1 && !race.calls[0].body.includes('axis')")
    assert "Vector export" in dialog.locator("output").inner_text()
    paper = dialog.locator(".figure-paper")
    dialog.locator("[name=scale]").press("Shift+Tab")
    assert not paper.evaluate("el => el === document.activeElement"), "Empty preview took keyboard focus"
    assert save.inner_text() == "Save SVG"
    assert dialog.locator(".figure-copy").is_hidden()
    press(dialog.locator("button[value=cancel]"))
    dialog.wait_for(state="hidden")
    page.evaluate("race.native = true; race.open(true)")
    ready()
    assert dialog.locator("[name=format]").input_value() == "svg"
    dialog.locator("[name=format]").press("Shift+Tab")
    assert paper.evaluate("el => el === document.activeElement"), "Ready preview lost keyboard access"
    assert not dialog.locator("option[value=png]").count()
    press(dialog.locator("button[value=cancel]"))
    dialog.wait_for(state="hidden")
    page.evaluate("race.native = true; race.open()")
    fmt = dialog.locator("[name=format]")
    fmt.wait_for()
    page.evaluate("race.holdRpc = true")
    fmt.select_option("svg")
    wait_for_js(page, "!!race.resume")
    fmt.select_option("png")
    ready()
    assert page.evaluate("race.signal.aborted")
    clean = image.get_attribute("src")
    page.evaluate("race.holdRpc = false; race.resume()")
    frames(page, 2)
    assert image.get_attribute("src") == clean
    page.evaluate("race.fail = true")
    fmt.select_option("svg")
    assert save.is_disabled() and image.is_hidden()
    fmt.select_option("png")
    ready()
    press(save)
    assert page.evaluate("race.saved[2].name === 'figure.png'")


def check_pending_decode(page, dialog):
    wait_for_js(page, "!!race.pending.decode")
    assert dialog.locator(".figure-paper").evaluate("el => el.tabIndex < 0"), "Pending preview kept a tab stop"


def race_case(pw, width, touch):
    run = Run(port=free_port(), wd="/tmp/wd_figure_race")
    try:
        page = run.page(pw, flow_hidden=True, touch=touch, viewport={"width": width, "height": 940})
        page.evaluate(SETUP)
        dialog = page.locator("dialog.figure-preview[open]")
        save = dialog.locator("button[type=button]")
        image = dialog.locator("img")

        def press(control):
            control.tap() if touch else control.click()

        def ready():
            image.wait_for()
            assert save.is_enabled()

        ready()
        press(dialog.locator("summary"))
        press(dialog.locator("[name=file]"))
        ready()
        assert "private-file" in image.get_attribute("alt")
        page.evaluate("race.hold('encode')")
        press(dialog.locator("[name=sample]"))
        wait_for_js(page, "!!race.pending.encode")
        page.evaluate("race.hold('decode')")
        press(dialog.locator("[name=file]"))
        check_pending_decode(page, dialog)
        assert save.is_disabled()
        press(dialog.locator("[name=sample]"))
        ready()
        clean = image.get_attribute("src")
        page.evaluate("race.pending.decode(); race.pending.encode()")
        frames(page, 3)
        assert image.get_attribute("src") == clean
        assert "private-" not in image.get_attribute("alt")
        press(save)
        assert page.evaluate("""async () => {
            const [file] = race.saved;
            return race.saved.length === 1 && file.name === 'figure.png' &&
                !(await file.blob.text()).includes('private-') &&
                (await createImageBitmap(file.blob)).height === 123;
        }""")

        page.evaluate("race.open()")
        ready()
        press(dialog.locator("summary"))
        press(dialog.locator("[name=file]"))
        ready()
        note = dialog.locator("textarea")
        note.fill("private-note")
        ready()
        assert "private-note" in image.get_attribute("alt")
        assert note.evaluate("""node => {
            node.value = '';
            node.dispatchEvent(new Event('input', {bubbles:true}));
            const img = node.closest('dialog').querySelector('img');
            return img.hidden && !img.alt && !img.hasAttribute('src') && race.save.disabled;
        }"""), "Removing a note must discard its previous PNG before the debounce"
        ready()
        page.evaluate("race.old = race.save")
        page.keyboard.press("Escape")
        dialog.wait_for(state="hidden")
        page.evaluate("race.open()")
        ready()
        page.evaluate("race.old.click()")
        assert page.evaluate("race.saved.length") == 1, "Closed preview saved an old identifier"
        press(dialog.locator("summary"))
        page.evaluate("delete race.pending.decode; race.hold('decode')")
        press(dialog.locator("[name=file]"))
        check_pending_decode(page, dialog)
        press(dialog.locator("button[value=cancel]"))
        dialog.wait_for(state="hidden")
        page.evaluate("race.open()")
        ready()
        page.evaluate("race.pending.decode()")
        frames(page, 2)
        assert "private-" not in image.get_attribute("alt")
        press(save)
        assert page.evaluate("race.saved.length === 2 && race.saved[1].blob.text().then(s => !s.includes('private-'))")
        desktop_case(page, dialog, press, ready, save, image)
        assert not [e for e in run.errs if e[0] in ("pageerror", "console.error")], run.errs
        print("OK preview races", width)
    finally:
        run.close()


with sync_playwright() as pw:
    race_case(pw, 1440, False)
    race_case(pw, 820, True)
