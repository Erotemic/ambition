"""The bundle is a cache of the composed game: re-export replaces it whole, a
failed export keeps the previous one, and the browser gets it gzipped."""

import gzip
import json
import pathlib
import sys
import threading
from functools import partial
from http.server import ThreadingHTTPServer
from urllib.request import Request, urlopen

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))

from ambition_moveset_inspector import server  # noqa: E402


def _exporter(tmp_path, body: str, exit_code: int = 0) -> pathlib.Path:
    script = tmp_path / "moveset_export"
    script.write_text(f"#!/bin/sh\n[ \"$1\" = --out ] || exit 9\nprintf '%s' '{body}' > \"$2\"\nexit {exit_code}\n")
    script.chmod(0o755)
    return script


def test_a_re_export_replaces_the_bundle_and_a_failure_keeps_it(tmp_path, monkeypatch):
    monkeypatch.setattr(server, "DATA", tmp_path)
    bundle = tmp_path / "moveset_bundle.json"
    bundle.write_text('{"characters": ["author"]}')
    monkeypatch.setenv("AMBITION_MOVESET_EXPORT", str(_exporter(tmp_path, '{"characters": ["director"]}')))
    status, doc = server.export_bundle()
    assert status == 200 and json.loads(bundle.read_text()) == {"characters": ["director"]}
    assert not (tmp_path / "moveset_bundle.json.partial").exists()

    monkeypatch.setenv("AMBITION_MOVESET_EXPORT", str(_exporter(tmp_path, '{"half', exit_code=1)))
    status, doc = server.export_bundle()
    assert status == 500 and json.loads(bundle.read_text()) == {"characters": ["director"]}
    assert not (tmp_path / "moveset_bundle.json.partial").exists()


def test_the_bundle_is_served_gzipped_and_fresh(tmp_path, monkeypatch):
    monkeypatch.setattr(server, "DATA", tmp_path)
    bundle = tmp_path / "moveset_bundle.json"
    bundle.write_text(json.dumps({"characters": ["a"] * 1000}))
    handler = partial(server.InspectorHandler, bank=server.ReviewBank(tmp_path / "reviews"))
    with ThreadingHTTPServer(("127.0.0.1", 0), handler) as http:
        thread = threading.Thread(target=http.serve_forever)
        thread.start()
        url = f"http://127.0.0.1:{http.server_port}/data/moveset_bundle.json"
        try:
            with urlopen(Request(url, headers={"Accept-Encoding": "gzip"}), timeout=5) as response:
                assert response.headers["Content-Encoding"] == "gzip"
                assert json.loads(gzip.decompress(response.read())) == {"characters": ["a"] * 1000}
            import os
            import time
            bundle.write_text(json.dumps({"characters": ["b"]}))
            future = time.time() + 5
            os.utime(bundle, (future, future))  # newer than its gzip, as after an export
            with urlopen(Request(url, headers={"Accept-Encoding": "gzip"}), timeout=5) as response:
                assert json.loads(gzip.decompress(response.read())) == {"characters": ["b"]}
            with urlopen(url, timeout=5) as response:
                assert response.headers.get("Content-Encoding") is None
                assert json.loads(response.read()) == {"characters": ["b"]}
        finally:
            http.shutdown()
            thread.join()


def test_art_is_only_the_files_the_game_resolved(tmp_path, monkeypatch):
    monkeypatch.setattr(server, "DATA", tmp_path)
    picture = tmp_path / "objects" / "abc.png"
    picture.parent.mkdir()
    picture.write_bytes(b"\x89PNG pixels")
    (tmp_path / "secret.txt").write_text("not art")
    ref = "content://lib/sprites/full/a_spritesheet.png"
    (tmp_path / "moveset_bundle.json").write_text(json.dumps({"files": {ref: str(picture)}}))
    handler = partial(server.InspectorHandler, bank=server.ReviewBank(tmp_path / "reviews"))
    with ThreadingHTTPServer(("127.0.0.1", 0), handler) as http:
        thread = threading.Thread(target=http.serve_forever)
        thread.start()
        base = f"http://127.0.0.1:{http.server_port}/api/art?ref="
        try:
            from urllib.parse import quote
            with urlopen(base + quote(ref, safe=""), timeout=5) as response:
                assert response.read() == b"\x89PNG pixels"
                assert response.headers["Content-Type"] == "image/png"
            for other in (str(tmp_path / "secret.txt"), "content://lib/absent.png"):
                try:
                    urlopen(base + quote(other, safe=""), timeout=5)
                    raise AssertionError(f"served {other}")
                except Exception as error:  # noqa: BLE001 - urllib raises HTTPError
                    assert getattr(error, "code", None) == 404
        finally:
            http.shutdown()
            thread.join()
