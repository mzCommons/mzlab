"""An upgrade of the saved-files database that another tab keeps waiting (`whenBlocked`, mzlab/web/qqq-db.js): the page is told once, by the event or, when the
browser says nothing (Chrome, a page loaded again meanwhile, #8588), by the version the database still has. An open that is only slow is not blocked."""
import json
import subprocess
from pathlib import Path

URI = (Path(__file__).resolve().parent.parent / "mzlab" / "web" / "qqq-db.js").as_uri()


def test_a_waiting_upgrade_is_told_once_and_a_slow_open_is_not():
    code = f"""
    import {{ whenBlocked, DB_NAME, DB_VER }} from {URI!r};
    const wait = ms => new Promise(r => setTimeout(r, ms));
    const told = async (version, events) => {{
      globalThis.indexedDB = {{ databases: async () => version ? [{{ name: "other", version: 1 }}, {{ name: DB_NAME, version }}] : [] }};
      const req = new EventTarget(); let n = 0;
      whenBlocked(req, () => {{ n++; }}, 20);
      for (const e of events) req.dispatchEvent(new Event(e));
      await wait(60);
      return n;
    }};
    const out = {{
      event: await told(DB_VER - 1, ["blocked"]),
      silent: await told(DB_VER - 1, []),
      upgrading: await told(DB_VER - 1, ["upgradeneeded"]),
      opened: await told(DB_VER - 1, ["success"]),
      failed: await told(DB_VER - 1, ["error"]),
      slow: await told(DB_VER, []),
      first_visit: await told(0, []),
    }};
    globalThis.indexedDB = {{}};
    const req = new EventTarget(); let old = 0;
    whenBlocked(req, () => {{ old++; }}, 5); await wait(20);
    out.no_list = old;
    console.log(JSON.stringify(out));
    """
    r = subprocess.run(["node", "--input-type=module", "-e", code], capture_output=True, text=True, encoding="utf-8")
    assert r.returncode == 0, r.stderr
    assert json.loads(r.stdout) == {"event": 1, "silent": 1, "upgrading": 0, "opened": 0, "failed": 0, "slow": 0, "first_visit": 0, "no_list": 0}
