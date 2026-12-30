"""A room note survives a server restart and keeps its original location."""

import json
from http.server import ThreadingHTTPServer
from pathlib import Path
import sys
import threading
from urllib.request import Request, urlopen

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from asset_index import notes, server


def test_note_from_the_room_editor(tmp_path):
    with ThreadingHTTPServer(("127.0.0.1", 0), server.make_handler(tmp_path, {})) as http:
        thread = threading.Thread(target=http.serve_forever)
        thread.start()
        url = f"http://127.0.0.1:{http.server_port}/api/notes"

        def save(**fields):
            req = Request(url, data=json.dumps(fields).encode(), headers={"Content-Type": "application/json"})
            with urlopen(req) as result:
                return json.load(result)["saved"]

        try:
            first = save(room="mine", point=[10, 80], things=[{"id": "bell"}], text="Move it.")
            second = save(room="mine", rect=[0, 0, 50, 50], text="Dark area.")
            changed = save(id=first["id"], tag="depth", text="Put it behind the door.")
            assert changed["point"] == [10, 80]
            with urlopen(url + "?room=mine") as result:
                assert {n["id"] for n in json.load(result)["notes"]} == {first["id"], second["id"]}
        finally:
            http.shutdown()
            thread.join()
    key = first["id"]
    assert notes.read(tmp_path, key) == changed
    with pytest.raises(ValueError):
        notes.save(tmp_path, dict(id=key, state="declined"))
    notes.save(tmp_path, dict(id=key, state="fixed", fixed_by="3f2edc80da"))
    assert notes.opened(tmp_path) == [second]
