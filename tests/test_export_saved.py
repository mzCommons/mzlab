"""The page side of the export notice of the app (crates/mzlab-desktop/shim/export-saved.js), run in node with a fake Tauri."""
import json
import subprocess
from pathlib import Path

MJS = Path(__file__).with_name("export_saved_node.mjs")


def test_the_engine_event_reaches_the_notice_and_show_in_folder_asks_the_engine():
    out = json.loads(subprocess.run(["node", str(MJS)], check=True, capture_output=True, encoding="utf-8").stdout)
    assert out["shown"] == [{"ok": True, "name": "fig.png", "folder": "Downloads", "id": 5}, {"ok": False, "name": "t.csv", "folder": "Downloads", "id": 5}]
    assert out["calls"] == [["export_reveal", 5], ["export_reveal", 5]]
    assert out["stays"] == [["status", 8000, ["export.saved", "export.saved.show"]], ["alert", 20000, ["err.export.failed"]]]
