"""Read previews for sprite bundles that the browser index has yet to include."""

from __future__ import annotations

import json
from pathlib import Path

from .generators import references
from .paths import relative_url, replace_generated_file


INDEXED = "indexed-sprite-bundles.json"
IMAGE_EXTENSIONS = {".png", ".webp", ".jpg", ".jpeg", ".gif", ".svg"}


def sprite_bundles(selection):
    return {unit: key for unit, key in selection["bundles"].items() if unit.startswith("target:")}


def write_indexed(out: Path, selection: dict) -> None:
    replace_generated_file(out / INDEXED, json.dumps(sprite_bundles(selection), separators=(",", ":")).encode())


def preview(store, key):
    bundle = store.bundle(key)
    folder = store.root / "bundles" / key
    review = references(bundle, folder)
    if review:
        return next((row["file"] for row in review if row["kind"] == "canonical"), review[0]["file"])
    return next((folder / row["path"] for logical, row in sorted(bundle["files"].items())
                 if row["role"] == "runtime" and row["tier"] == "full" and Path(logical).suffix.lower() in IMAGE_EXTENSIONS), None)


class LivePreviews:
    def __init__(self, store, out: Path):
        self.store = store
        self.out = out
        self.starting_bundles = None
        self.stamp = None
        self.rows = []

    def read(self, publication_stamp):
        indexed = self.out / INDEXED
        try:
            st = indexed.stat()
            indexed_stamp = (st.st_ino, st.st_mtime_ns, st.st_size)
        except FileNotFoundError:
            indexed_stamp = None
        stamp = (publication_stamp, indexed_stamp)
        if stamp == self.stamp:
            return self.rows

        live = sprite_bundles(self.store.selected(verify_identity=False))
        if self.starting_bundles is None:
            self.starting_bundles = live
        baseline = json.loads(indexed.read_text()) if indexed_stamp is not None else self.starting_bundles
        rows = []
        for unit, key in live.items():
            if key != baseline.get(unit) and (file := preview(self.store, key)) is not None:
                rows.append({"name": unit.removeprefix("target:"), "href": relative_url(file, self.out)})
        self.rows = rows
        self.stamp = stamp
        return rows
