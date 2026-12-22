"""Measure the optional report bridge in a fresh offline Chromium worker per trial."""
import argparse
import hashlib
import json
from pathlib import Path

from playwright.sync_api import sync_playwright


WORKER = """
import init, {flow_report_payloads} from 'https://reports.invalid/mzlab_feat_wasm.js';
self.onmessage = async ({data: {files, rows, block}}) => {
    const mod = await init();
    const bytes = () => mod.memory.buffer.byteLength;
    const uid = i => String(i).padStart(20, '0');
    const sources = Array.from({length:files}, (_,i) => ({file_uid:uid(i), file:'run'+i,
        sample:'s'+i, role:'sample', matrix:'water', sample_exclusion:''}));
    const cells = sources.map(f => ({file_uid:f.file_uid, acquisition:'acquired',
        signal:'detected', area:10, detection_exclusion:''}));
    const row = JSON.stringify({row_uid:uid(0), id:0, level:'L1', evidence:'synthetic', cells});
    const start = JSON.stringify({schema:'flow-reports/1', registry:[], inputs:{
        files:sources, provenance:'synthetic', quantities:{}}}).slice(0,-2) + ',"rows":[';
    const end = ']},"nodes":[{"id":"coverage","settings":{},"status":"partial"}]}';
    const render = i => row.replace(uid(0),uid(i)).replace('"id":0','"id":'+i);
    if (block) {
        const begin = performance.now();
        let output = 0, peak = bytes();
        for (let offset=0; offset<rows; offset+=block) {
            const slice = Array.from({length:Math.min(block,rows-offset)}, (_,i)=>render(offset+i));
            const result = flow_report_payloads(start + slice.join(',') + end);
            if (!result.includes('"coverage/1"')) throw Error('missing payload');
            output += result.length;
            peak = Math.max(peak,bytes());
        }
        postMessage({phase:'chunked', output, bytes:peak, ms:performance.now()-begin});
        return;
    }
    const parts = Array.from({length:rows}, (_,i)=>render(i));
    const length = start.length + end.length + parts.reduce((n,r)=>n+r.length,0) + rows-1;
    const t = performance.now();
    let phase = 'join';
    try {
        const doc = start + parts.join(',') + end;
        phase = 'engine';
        postMessage({phase, length, bytes:bytes()});
        const begin = performance.now();
        const result = flow_report_payloads(doc);
        const duration = performance.now()-begin;
        if (!result.includes('"coverage/1"')) throw Error('missing payload');
        postMessage({phase:'done', length, output:result.length, ms:duration, bytes:bytes()});
    } catch (err) {
        postMessage({phase, length, error:String(err), ms:performance.now()-t, bytes:bytes()});
    }
};
"""

TRIAL = """
async ([source,files,rows,cancel,block]) => {
    const url=URL.createObjectURL(new Blob([source], {type:'text/javascript'}));
    const worker=new Worker(url, {type:'module'});
    try {
        return await new Promise((resolve,reject) => {
            const timer=setTimeout(()=>reject(Error('timeout')),600000);
            worker.onerror=e=>{clearTimeout(timer);reject(Error(e.message))};
            worker.onmessage=({data})=>{
                if (data.phase==='engine' && !data.error) {
                    if (cancel) setTimeout(()=>{
                        const start=performance.now();
                        worker.terminate();
                        clearTimeout(timer);
                        resolve({...data,phase:'terminated',call_ms:performance.now()-start});
                    },5);
                    return;
                }
                clearTimeout(timer);
                resolve(data);
            };
            worker.postMessage({files,rows,block});
        });
    } finally {
        worker.terminate();
        URL.revokeObjectURL(url);
    }
}
"""


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--flowreports", type=Path, required=True)
    parser.add_argument("--chromium")
    parser.add_argument("--chunked", action="store_true", help="also simulate 50 independent coverage calls")
    args = parser.parse_args()
    assets = {f"https://reports.invalid/{k}": args.flowreports.resolve() / k
              for k in ("mzlab_feat_wasm.js", "mzlab_feat_wasm_bg.wasm")}

    def serve(route):
        url = route.request.url
        if url in assets:
            route.fulfill(path=assets[url])
        elif url == "https://reports.invalid/":
            route.fulfill(body="<html></html>", content_type="text/html")
        else:
            route.abort()

    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=args.chromium)
        page = browser.new_page()
        page.route("**/*", serve)
        page.goto("https://reports.invalid/")
        wasm = assets["https://reports.invalid/mzlab_feat_wasm_bg.wasm"].read_bytes()
        print(browser.version, len(wasm), hashlib.sha256(wasm).hexdigest())
        for rows, cancel in [(10, False), (100, False), (100, True), (10, False), (5000, False)]:
            result = page.evaluate(TRIAL, [WORKER, 1000, rows, cancel])
            print(json.dumps(dict(files=1000, rows=rows, cancel=cancel, **result)), flush=True)
        if args.chunked:
            result = page.evaluate(TRIAL, [WORKER, 1000, 5000, False, 100])
            print(json.dumps(dict(files=1000, rows=5000, block=100, **result)), flush=True)
        browser.close()


if __name__ == "__main__":
    main()
