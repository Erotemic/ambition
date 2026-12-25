"""An owner tool's server starts on request, is linked when already running, and
stops with the editor that started it."""
import json
import socket
import sys
import threading
from http.server import ThreadingHTTPServer
from pathlib import Path
from urllib.request import Request, urlopen

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from asset_index import server, services


def _free_port():
    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        return probe.getsockname()[1]


def test_a_service_starts_on_request_and_stops_with_the_editor(tmp_path, monkeypatch):
    # A stand-in owner launcher: the editor passes --host and --port through to it.
    launcher = tmp_path / "fake_owner_server.py"
    launcher.write_text("import sys, http.server\n"
                        "host, port = sys.argv[sys.argv.index('--host') + 1], int(sys.argv[sys.argv.index('--port') + 1])\n"
                        "http.server.ThreadingHTTPServer((host, port), http.server.SimpleHTTPRequestHandler).serve_forever()\n")
    port = _free_port()
    monkeypatch.setitem(services.SERVICES, "fake", services.Service(
        title="Fake tool", argv=(sys.executable, str(launcher)), port=port, marker="fake_owner_server", data="data.json"))
    started = services.Services(tmp_path, "127.0.0.1", tmp_path / "out")
    with ThreadingHTTPServer(("127.0.0.1", 0), server.make_handler(tmp_path, {}, services=started)) as http:
        thread = threading.Thread(target=http.serve_forever)
        thread.start()
        base = f"http://127.0.0.1:{http.server_port}"
        try:
            with urlopen(f"{base}/api/services/fake", timeout=2) as response:
                before = json.load(response)
            assert not before["running"] and before["data_built"] is None
            start = Request(f"{base}/api/services/fake/start", data=b"{}", method="POST",
                            headers={"Content-Type": "application/json"})
            with urlopen(start, timeout=35) as response:
                after = json.load(response)
            assert after["running"] and after["ours"] and after["started_here"]
            with urlopen(f"http://127.0.0.1:{port}/", timeout=2) as response:
                assert response.status == 200
            with urlopen(start, timeout=5) as response:  # a second click links to the same server
                assert json.load(response)["running"]
            assert len(started.started) == 1
        finally:
            started.stop_started()
            http.shutdown()
            thread.join()
    import time
    deadline = time.monotonic() + 5
    while time.monotonic() < deadline and server._listener(port) is not None:
        time.sleep(0.1)
    assert server._listener(port) is None


def test_an_unknown_service_is_refused(tmp_path):
    with ThreadingHTTPServer(("127.0.0.1", 0), server.make_handler(
            tmp_path, {}, services=services.Services(tmp_path, "127.0.0.1", tmp_path))) as http:
        thread = threading.Thread(target=http.serve_forever)
        thread.start()
        try:
            urlopen(f"http://127.0.0.1:{http.server_port}/api/services/nope", timeout=2)
            raise AssertionError("expected 404")
        except Exception as error:
            assert getattr(error, "code", None) == 404
        finally:
            http.shutdown()
            thread.join()
