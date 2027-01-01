"""Adding a batch of pending files should build the side list once."""
# covers: mzlab/web/upload-rows.js
from lib import Run, free_port, sync_playwright


with sync_playwright() as pw:
    run = Run(port=free_port(), wd="/tmp/wd_upload_batch")
    try:
        page = run.page(pw)
        page.wait_for_function("window.qqReady === true", timeout=120000)
        result = page.evaluate("""async () => {
            const list = document.querySelector('#flst');
            let builds = 0;
            const observer = new MutationObserver(records => {
                for (const r of records) if (r.target.id === 'fl-up' && r.addedNodes.length) builds++;
            });
            observer.observe(list, {childList: true, subtree: true});
            const files = Array.from({length: 100}, (_, i) => 'file' + i + '.mzML');
            for (const file of files) CONVROWS.add(file, 'wait');
            await new Promise(requestAnimationFrame);
            observer.disconnect();
            const shown = [...list.querySelectorAll('[data-up]')].map(el => el.dataset.up);
            return {builds, ordered: JSON.stringify(files) === JSON.stringify(shown)};
        }""")
        assert result["ordered"], result
        assert result["builds"] <= 1, result
    finally:
        run.close()
