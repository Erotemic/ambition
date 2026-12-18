"""Start another tool's own server when a page asks for it, never at editor startup.

The editor does not import, proxy or reimplement the tool: it runs the owner's
launcher as a separate process and links to its port. A server the editor started
stops with the editor; one that was already running is only linked to.
"""
from __future__ import annotations

import os
import signal
import subprocess
import time
from dataclasses import dataclass
from datetime import datetime
from pathlib import Path


@dataclass(frozen=True)
class Service:
    title: str
    argv: tuple[str, ...]  # the owner's launcher, run from the repository root
    port: int
    marker: str            # a word in the command line of the owner's server process
    data: str              # the file the server shows, reported with its age


SERVICES = {
    "moveset": Service(
        title="Moveset inspector",
        argv=("bash", "tools/ambition_moveset_inspector/serve_inspector.sh", "--no-export"),
        port=8777,
        marker="ambition_moveset_inspector",
        data="tools/ambition_moveset_inspector/data/moveset_bundle.json",
    ),
}


class Services:
    """The owner servers this editor may start. `host` is the editor's own bind:
    the started server answers the same machines the editor does."""

    def __init__(self, repo: Path, host: str, log_dir: Path):
        self.repo, self.host, self.log_dir = repo, host, log_dir
        self.started: dict[str, subprocess.Popen] = {}

    def state(self, name: str) -> dict:
        from .server import _command, _listener

        service = SERVICES[name]
        pid = _listener(service.port)
        child = self.started.get(name)
        data = self.repo / service.data
        result = {"name": name, "title": service.title, "port": service.port,
                  "command": " ".join(service.argv), "running": pid is not None,
                  "ours": pid is not None and service.marker in _command(pid),
                  "started_here": child is not None and child.poll() is None,
                  "data": service.data,
                  "data_built": datetime.fromtimestamp(data.stat().st_mtime).isoformat(timespec="minutes")
                  if data.is_file() else None}
        if pid is not None and not result["ours"]:
            result["error"] = f"Port {service.port} is held by another program (pid {pid})."
        return result

    def start(self, name: str, timeout: float = 30.0) -> dict:
        service = SERVICES[name]
        current = self.state(name)
        if current["running"]:
            return current
        self.log_dir.mkdir(parents=True, exist_ok=True)
        log = self.log_dir / f"{name}_server.log"
        with log.open("w") as stream:
            child = subprocess.Popen([*service.argv, "--host", self.host, "--port", str(service.port)],
                                     cwd=self.repo, stdout=stream, stderr=subprocess.STDOUT,
                                     stdin=subprocess.DEVNULL, start_new_session=True)
        self.started[name] = child
        deadline = time.monotonic() + timeout
        while time.monotonic() < deadline:
            current = self.state(name)
            if current["running"] or child.poll() is not None:
                break
            time.sleep(0.1)
        if not current["running"]:
            tail = log.read_text(errors="replace").strip().splitlines()[-6:]
            shown = log.relative_to(self.repo) if log.is_relative_to(self.repo) else log
            current["error"] = (f"{service.title} did not start (log: {shown}).\n"
                                + "\n".join(tail))
        return current

    def stop_started(self) -> None:
        """Stop the servers this editor started, with their children (uv → python)."""
        for child in self.started.values():
            if child.poll() is None:
                try:
                    os.killpg(child.pid, signal.SIGTERM)
                except OSError:
                    pass
        self.started.clear()
