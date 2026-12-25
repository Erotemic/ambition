"""The page's own files: its HTML, scripts and styles, as opposed to the catalog
a build writes. They change only with the inspector's code, so they are copied
in a moment, and `serve` copies them before it shows a previous index: an old
page against a new server asks for routes the server no longer has."""

from __future__ import annotations

import json
import shutil
from pathlib import Path

from .paths import replace_generated_file

WEB = Path(__file__).resolve().parents[1] / "web"
FILES = ("index.html", "catalog-loader.js", "app.js", "app.css", "inventory.js", "characters.js", "table_sort.js", "recency.js", "reviews.js", "items.js", "edits.js", "services.js",
         "preflight.html", "scene.html", "scene_gl.js", "scene.js", "scene.css",
         "dress.html", "dress.js", "dress.css")


def copy(out: Path, preflight_context: dict | None = None) -> None:
    """Write the page's files from `web/` into the index at `out`."""
    for name in FILES:
        if name == "preflight.html":
            context = json.dumps(preflight_context).replace("<", "\\u003c")
            html = (WEB / name).read_text().replace("<!-- asset preflight context -->", context)
            replace_generated_file(out / name, html.encode())
        else:
            shutil.copyfile(WEB / name, out / name)
