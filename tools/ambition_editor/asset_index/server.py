"""Serve the inspector and save asset reviews on the local machine."""

from __future__ import annotations

import gzip
import io
import json
import os
import re
import shutil
import subprocess
import sys
import threading
import webbrowser
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import parse_qs, urlsplit

import yaml

from . import catalog_page, edit_content, notes, page, paths, published_art, reference_art, reviews, sources, transform_gifs
from .scan import listed_files
from .services import SERVICES, Services

#: What the page says when this server runs older code than the page it serves.
RESTART = "./scripts/asset_inspector.py --kill"

#: One byte range (RFC 9110): `bytes=first-last`, `bytes=first-` or the suffix `bytes=-length`.
_RANGE = re.compile(r"bytes=(\d*)-(\d*)")
_CATALOG_CHUNK = re.compile(r"[a-f0-9]{64}\.js")


def _accepts_gzip(header):
    encodings = {}
    for entry in header.lower().split(","):
        name, *params = entry.split(";")
        quality = next((value.strip()[2:] for value in params if value.strip().startswith("q=")), "1")
        try:
            encodings[name.strip()] = 0 < float(quality) <= 1
        except ValueError:
            encodings[name.strip()] = False
    return encodings.get("gzip", encodings.get("*", False))


class _Slice:
    """The part of an open file that a range request asked for: the server copies
    from it until it reads empty, as it copies a whole file."""

    def __init__(self, file, length: int):
        self.file, self.left = file, length

    def read(self, size: int = -1) -> bytes:
        size = self.left if size < 0 else min(size, self.left)
        data = self.file.read(size) if size else b""
        self.left -= len(data)
        return data

    def close(self):
        self.file.close()


def _code_stamp() -> tuple:
    """When each source file of this server last changed. A server keeps the code it
    started with, but a build (its own refresh, or another run) writes a new page:
    a server left running across an update answers the new page with old code."""
    return tuple(sorted((path.name, path.stat().st_mtime_ns) for path in Path(__file__).parent.glob("*.py")))


def make_handler(repo: Path, catalog, status=None, landing=None, out=None, profile="ambition", preflight_context=None,
                 services=None):
    """`landing` is the page's path relative to `repo`; `/` redirects to it. `services`
    starts other tools' own servers on request (`services.Services`)."""
    lock = threading.Lock()
    gif_lock = threading.Lock()
    scene_lock = threading.Lock()
    dress_lock = threading.Lock()
    dress_answers = {}  # the last ones, by request: an editor that lost its reply asks again
    started = _code_stamp()
    from . import preflight

    context = preflight_context or preflight.Context.resolve(repo, profile=profile)
    pack = context.pack
    edits = {"/api/room-music": edit_content.room_music, "/api/character-cast": edit_content.character_cast,
             "/api/reference-art": reference_art.edit}
    def current_catalog():
        return catalog() if callable(catalog) else catalog

    class Handler(SimpleHTTPRequestHandler):
        def __init__(self, *args, **kwargs):
            super().__init__(*args, directory=str(repo), **kwargs)

        def reply(self, status: int, data: dict):
            body = json.dumps(data).encode()
            self.send_response(status)
            self.send_header("Content-Type", "application/json")
            self.send_header("Cache-Control", "no-store")
            if len(body) >= 1024:
                self.send_header("Vary", "Accept-Encoding")
                if _accepts_gzip(self.headers.get("Accept-Encoding", "")):
                    body = gzip.compress(body, compresslevel=3, mtime=0)
                    self.send_header("Content-Encoding", "gzip")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def do_GET(self):
            url = urlsplit(self.path)
            path = url.path
            if path == "/" and landing:
                # The repository root is not a page; the landing page is the inspector.
                self.send_response(302)
                self.send_header("Location", "/" + landing + "#overview")
                self.send_header("Cache-Control", "no-store")
                self.end_headers()
                return
            if path == "/api/build-status":
                return self.reply(200, dict(status() if status else {"state": "done"}, server_stale=_code_stamp() != started,
                                            restart=RESTART))
            if path.startswith("/api/services/") and services is not None:
                name = path.removeprefix("/api/services/")
                if name not in SERVICES:
                    return self.reply(404, {"error": f"No service {name!r}."})
                return self.reply(200, services.state(name))
            if path == "/api/game-goto":
                return self.reply(200, game_goto(repo, None))
            if path == "/api/room-model":
                try:
                    query = {key: values[0] for key, values in parse_qs(url.query, max_num_fields=4).items()}
                    if query.get("warm") == "1":
                        _warm_dressing(repo, query.get("room", ""))
                    return self.reply(200, room_model(repo, query.get("world", ""), query.get("room", "")))
                except (ValueError, OSError, SystemExit) as error:
                    return self.reply(400, {"error": str(error)})
            if path == "/api/room-content":
                from . import room_content
                try:
                    query = {key: values[0] for key, values in parse_qs(url.query, max_num_fields=4).items()}
                    return self.reply(200, room_content.inspect(repo, query["kind"], query["key"]))
                except (ValueError, OSError, KeyError) as error:
                    return self.reply(400, {"error": str(error)})
            if path == "/api/condition-names":
                from .flag_names import flag_names
                return self.reply(200, {"flags": flag_names(repo)})
            if path == "/api/dress-palette":
                try:
                    query = {key: values[0] for key, values in parse_qs(url.query, max_num_fields=4).items()}
                    return self.reply(200, dress_palette(repo, query.get("room", ""), query.get("cells")))
                except (ValueError, OSError, KeyError, SystemExit) as error:
                    return self.reply(400, {"error": str(error)})
            if path == "/api/dress-answer":
                request = parse_qs(url.query, max_num_fields=1).get("request", [""])[0]
                with dress_lock:  # an edit that is not finished has no answer yet
                    answer = dress_answers.get(request)
                return self.reply(200, answer) if answer else self.reply(404, {"error": "no such request"})
            if path == "/api/dress-size":
                try:
                    query = {key: values[0] for key, values in parse_qs(url.query, max_num_fields=4).items()}
                    return self.reply(200, _map_tools(repo).size_of_new(query["room"], query["sort"], query["what"]))
                except (ValueError, OSError, KeyError, SystemExit) as error:
                    return self.reply(400, {"error": str(error)})
            if path == "/api/room-entity":
                try:
                    query = {key: values[0] for key, values in parse_qs(url.query, max_num_fields=4).items()}
                    return self.reply(200, room_entity(repo, query.get("room", ""), query.get("iid", "")))
                except (ValueError, OSError, KeyError, SystemExit) as error:
                    return self.reply(400, {"error": str(error)})
            if path == "/api/notes":
                try:
                    room = parse_qs(url.query, max_num_fields=1).get("room", [None])[0]
                    return self.reply(200, {"notes": notes.opened(repo, room)})
                except (ValueError, OSError, KeyError) as error:
                    return self.reply(400, {"error": str(error)})
            if path == "/api/room-owners":
                try:
                    query = {key: values[0] for key, values in parse_qs(url.query, max_num_fields=4).items()}
                    return self.reply(200, room_owners(repo, query.get("world", ""), query.get("room", "")))
                except (ValueError, OSError, KeyError, SystemExit) as error:
                    return self.reply(400, {"error": str(error)})
            if path == "/api/transform-gifs" and out is not None:
                try:
                    character = parse_qs(url.query, max_num_fields=1).get("character", [""])[0]
                    options = transform_gifs.sequences(current_catalog(), character)
                    return self.reply(200, {"options": [{"form": choice.form, "label": choice.label,
                                                         "filename": choice.filename} for choice in options]})
                except (ValueError, OSError) as error:
                    return self.reply(400, {"error": str(error)})
            if path in edits:
                try:
                    data = {key: values[0] for key, values in parse_qs(url.query, max_num_fields=8).items()}
                    with lock:
                        result = edits[path](repo, pack, data)
                    return self.reply(200, result)
                except (ValueError, OSError, KeyError, TypeError) as error:
                    return self.reply(400, {"error": str(error)})
            if path != "/api/asset-reviews":
                return super().do_GET()
            try:
                self.reply(200, reviews.snapshot(repo, current_catalog()))
            except (ValueError, OSError, yaml.YAMLError) as error:
                self.reply(500, {"error": str(error)})

        def end_headers(self):
            if urlsplit(self.path).path.endswith("/catalog.js"):
                self.send_header("Cache-Control", "no-store")
            if self.command in ("GET", "HEAD") and not getattr(self, "catalog_response", False):
                self.send_header("Accept-Ranges", "bytes")
                if urlsplit(self.path).path.endswith(".svgz"):
                    # A vector design is stored compressed, and the browser opens it.
                    self.send_header("Content-Encoding", "gzip")
            super().end_headers()

        def send_head(self):
            """A file, or the byte range of it the request asks for. A browser seeks
            in audio by asking for the bytes at the new time: without a range
            answer it can only play from the start."""
            url = urlsplit(self.path)
            if url.path == "/api/transform-gif" and out is not None:
                return self.send_transform_gif(url.query)
            match = _RANGE.fullmatch(self.headers.get("Range", "").strip())
            path = self.translate_path(self.path)
            if out is not None:
                file = Path(path)
                if file == out / catalog_page.INDEX:
                    return self.send_catalog(file, immutable=False)
                if file.parent == out / catalog_page.CHUNKS and _CATALOG_CHUNK.fullmatch(file.name):
                    return self.send_catalog(file, immutable=True)
            if not match or not any(match.groups()) or not os.path.isfile(path):
                return super().send_head()
            size = os.path.getsize(path)
            first, last = match.groups()
            start, end = (int(first), min(int(last), size - 1) if last else size - 1) if first else (max(0, size - int(last)), size - 1)
            if start >= size or start > end:
                self.send_response(416)
                self.send_header("Content-Range", f"bytes */{size}")
                self.send_header("Content-Length", "0")
                self.end_headers()
                return None
            file = open(path, "rb")
            file.seek(start)
            self.send_response(206)
            self.send_header("Content-Type", self.guess_type(path))
            self.send_header("Content-Range", f"bytes {start}-{end}/{size}")
            self.send_header("Content-Length", str(end - start + 1))
            self.send_header("Last-Modified", self.date_time_string(os.fstat(file.fileno()).st_mtime))
            self.end_headers()
            return _Slice(file, end - start + 1)

        def send_transform_gif(self, query):
            try:
                data = parse_qs(query, keep_blank_values=True, max_num_fields=2)
                with gif_lock:
                    catalog = current_catalog()
                    choice = transform_gifs.select(catalog, data.get("character", [""])[0], data.get("form", [None])[0])
                    path = transform_gifs.cached(catalog, out, choice)
                file = path.open("rb")
            except (ValueError, OSError, ImportError, KeyError) as error:
                self.send_error(404, str(error))
                return None
            self.send_response(200)
            self.send_header("Content-Type", "image/gif")
            self.send_header("Content-Disposition", f'inline; filename="{choice.filename}"')
            self.send_header("Content-Length", str(os.fstat(file.fileno()).st_size))
            self.send_header("Cache-Control", "no-cache")
            self.end_headers()
            return file

        def send_catalog(self, path, *, immutable):
            self.catalog_response = True
            accept = _accepts_gzip(self.headers.get("Accept-Encoding", ""))
            zipped = path.with_suffix(".js.gz")
            encoded = accept and (not immutable or zipped.is_file())
            try:
                if encoded and not immutable:
                    body = gzip.compress(path.read_bytes(), compresslevel=3, mtime=0)
                    file, length = io.BytesIO(body), len(body)
                else:
                    file = (zipped if encoded else path).open("rb")
                    length = os.fstat(file.fileno()).st_size
            except OSError:
                self.send_error(404, "Catalog file not found")
                return None
            self.send_response(200)
            self.send_header("Content-Type", "text/javascript; charset=utf-8")
            self.send_header("Content-Length", str(length))
            self.send_header("Cache-Control", "private, max-age=31536000, immutable" if immutable else "no-store")
            self.send_header("Vary", "Accept-Encoding")
            if encoded:
                self.send_header("Content-Encoding", "gzip")
            self.end_headers()
            return file

        def copyfile(self, source, outputfile):
            try:
                super().copyfile(source, outputfile)
            except (BrokenPipeError, ConnectionResetError):
                pass  # a player that seeks again drops the range it no longer wants

        def mutate(self):
            try:
                origin = self.headers.get("Origin")
                if origin and origin != "http://" + self.headers.get("Host", ""):
                    return self.reply(403, {"error": "Open the inspector from this local server."})
                path = urlsplit(self.path).path
                limit = 524288 if path == "/api/scene-authoring" else 65536
                length = int(self.headers.get("Content-Length", "0"))
                if not 0 < length <= limit or self.headers.get_content_type() != "application/json":
                    return self.reply(400, {"error": f"Send a JSON request of at most {limit // 1024} KiB."})
                data = json.loads(self.rfile.read(length))
                if not isinstance(data, dict):
                    raise ValueError("Send a JSON object.")
                if path.startswith("/api/services/") and path.endswith("/start") and services is not None:
                    name = path.removeprefix("/api/services/").removesuffix("/start")
                    if name not in SERVICES:
                        return self.reply(404, {"error": f"No service {name!r}."})
                    result = services.start(name)  # not under the edit lock: a start may take seconds
                    return self.reply(200 if result["running"] and result["ours"] else 502, result)
                if path == "/api/game-goto":
                    try:
                        return self.reply(200, game_goto(repo, data))
                    except ValueError as error:
                        return self.reply(400, {"error": str(error)})
                if path == "/api/dress":
                    try:
                        # A dress edit and a music edit write one world file, so
                        # each also holds the edit lock.
                        with dress_lock, lock:
                            try:
                                ok, answer = True, dress(repo, data)
                            except (ValueError, OSError, subprocess.TimeoutExpired) as error:
                                ok, answer = False, {"error": str(error)}
                            dress_answers[str(data.get("request"))] = {"ok": ok, "answer": answer}
                            for old in list(dress_answers)[:-16]:
                                del dress_answers[old]
                        return self.reply(200 if ok else 400, answer)
                    except OSError as error:
                        return self.reply(400, {"error": str(error)})
                if path == "/api/scene-authoring":
                    from . import scene_authoring
                    try:
                        with scene_lock:
                            result = scene_authoring.request(repo, data)
                        if data.get("action") == "save":
                            # A saved recipe reaches its rooms at once: their cards and
                            # backdrops are re-made from it (the running game's world
                            # watch then reloads the card file).
                            result["redressing"] = redress_rooms(repo, data.get("name", ""))
                        return self.reply(200, result)
                    except scene_authoring.Conflict as error:
                        return self.reply(409, {"error": str(error)})
                    except (ValueError, OSError, TypeError, KeyError, IndexError, ImportError, AttributeError) as error:
                        return self.reply(400, {"error": str(error)})
                with lock:
                    if path == "/api/notes":
                        return self.reply(200, {"saved": notes.save(repo, data)})
                    if path in edits:
                        return self.reply(200, edits[path](repo, pack, data, save=True))
                    if self.command == "POST" and path == "/api/asset-preflight":
                        if data.get("context_id") != context.describe()["id"]:
                            return self.reply(409, {"error": "This page uses another asset context. Reload the prepared editor index."})
                        selection = {}
                        for key in ("worlds", "rooms", "characters", "effects"):
                            values = data.get(key, [])
                            if not isinstance(values, list) or any(not isinstance(value, str) for value in values):
                                raise ValueError(f"{key} must be a list of names")
                            selection[key] = values
                        if not any(selection.values()):
                            raise ValueError("Select a world, room, character, or effect")
                        selection["purpose"] = data.get("purpose", "play")
                        if selection["purpose"] not in {"play", "capture", "headless"}:
                            raise ValueError("Unknown preflight purpose")
                        result = preflight.prepare_scope(context, repair=data.get("generate_missing", False), **selection)
                        return self.reply(200, result)
                    current = current_catalog()
                    if self.command != "POST" or path != "/api/asset-reviews":
                        return self.reply(404, {"error": f"This server has no {self.command} {path}. If the inspector "
                                                         f"was updated while it ran, restart it: {RESTART}"})
                    saved = reviews.save(repo, current, data)
                self.reply(200, dict(reviews.snapshot(repo, current), saved=saved))
            except (reviews.ConflictError, edit_content.Conflict) as error:
                self.reply(409, {"error": str(error)})
            except (ValueError, OSError, KeyError, TypeError, AttributeError, subprocess.CalledProcessError) as error:
                self.reply(400, {"error": str(error)})

        do_POST = mutate

    return Handler


def _map_tools(repo: Path):
    tool = str(repo / "tools" / "ambition_ldtk_tools")
    if tool not in sys.path:
        sys.path.insert(0, tool)
    from ambition_ldtk_tools import dressing

    return dressing


def _world_file(repo: Path, world: str) -> Path:
    import re
    import sys

    if not re.fullmatch(r"[A-Za-z0-9_]+", world):
        raise ValueError("a world is an identifier")
    tool = repo / "tools" / "ambition_ldtk_tools"
    if str(tool) not in sys.path:
        sys.path.insert(0, str(tool))
    from ambition_ldtk_tools.ldtk.locate import world_files

    ldtk = next((path for path in world_files() if path.stem == world), None)
    if ldtk is None:
        raise ValueError(f"no world {world!r}")
    return ldtk


def _warm_dressing(repo: Path, room: str) -> None:
    """Parse the room's world and measure the art in the background, so the
    first drag on the dress page does not pay for them."""
    import threading

    tool = repo / "tools" / "ambition_ldtk_tools"
    if str(tool) not in sys.path:
        sys.path.insert(0, str(tool))

    def warm():
        try:
            from ambition_ldtk_tools import areas, dressing

            with dressing.LOCK:
                world = areas.world_of(room)
                dressing._WORLD_OF[room] = world
                dressing._working(world)
                dressing._art()
        except Exception as error:  # a warm-up that fails only leaves the first edit slower
            print(f"dress warm-up for {room}: {error}")

    threading.Thread(target=warm, daemon=True).start()


_PALETTE: dict = {}


def dress_palette(repo: Path, room: str = "", cells: str | None = None) -> dict:
    """Read the source layers. Send the cells of each `Collision` layer with
    them, and those of another layer when it is asked for by its IID."""
    import re

    from .tables import catalog_text, files, prop_sheets_text

    data = repo / "game" / "ambition_content" / "assets" / "data"
    sheets, catalog = data / "prop_sheets.ron", data / "character_catalog.ron"
    stamp = tuple((path, path.stat().st_mtime_ns) for table in (sheets, catalog) for path in files(table))
    if _PALETTE.get("stamp") != stamp:
        kinds = sorted(set(re.findall(r'^\s{4}"([a-z0-9_]+)": \(', prop_sheets_text(sheets), re.M)))
        text = catalog_text(catalog)
        characters = []
        rows = list(re.finditer(r'^\s{8}"([a-z0-9_]+)": \(', text, re.M))
        for match, after in zip(rows, rows[1:] + [None]):
            body = text[match.end():after.start() if after else len(text)]
            name = re.search(r'display_name: "([^"]*)"', body)
            characters.append({"id": match.group(1), "name": name.group(1) if name else match.group(1)})
        _PALETTE.update(stamp=stamp, value={"kinds": kinds, "characters": characters})
    out = dict(_PALETTE["value"])
    if room:
        if not re.fullmatch(r"[A-Za-z0-9_]+", room):
            raise ValueError("a room is an identifier")
        tool = repo / "tools" / "ambition_ldtk_tools"
        if str(tool) not in sys.path:
            sys.path.insert(0, str(tool))
        from ambition_ldtk_tools import areas
        from ambition_ldtk_tools import room_model as model

        from ambition_ldtk_tools import dressing
        if cells is None:
            out["recovered"] = dressing.recover(room)
        world = areas.world_of(room)
        levels = areas.levels_in(model.project(world), room)
        from ambition_ldtk_tools.edit.intgrid import value_names
        project = model.project(world)
        zone = next((d for d in project["defs"]["entities"] if d["identifier"] == "CameraZone"), {})
        out["zone_fields"] = [field["identifier"] for field in zone.get("fieldDefs") or []]
        out["room_fields"] = {}
        out["layers"] = []
        if cells is None:
            from ambition_ldtk_tools import scenery
            bindings = json.loads(scenery.TABLE.read_text())["rooms"]
            out["definitions"] = model.editor_definitions(project)
            out["level_fields"] = [f["identifier"] for f in project["defs"]["levelFields"]]
            out["objects"] = []
            out["scenery"] = []
        out["world"] = world.name
        out["revision"] = dressing.editor_revision(room)
        for level, (x, y) in zip(levels, areas.offsets(levels)):
            name = level["identifier"]
            source = model.room(world, name)
            if cells is None:
                out["objects"].extend(model.editor_objects(level, source, x, y))
                binding = next((row for row in bindings if row["room"] == name), {})
                recipe = binding.get("recipe")
                consumers = [row["room"] for row in bindings if recipe and row.get("recipe") == recipe]
                out["scenery"].append(dict(level=name, recipe=recipe, rooms=consumers, haze=binding.get("haze_scale", 1.),
                                            cards=len(source["layers"]["cards"]), owner=source["owner"]))
            for field, value in source["fields"].items():
                if out["room_fields"].get(field) is None:
                    out["room_fields"][field] = value
            grids = {g["layer"]: g for g in source["layers"]["collision"]}
            for layer in level["layerInstances"]:
                key = layer["__identifier"]
                iid = layer["iid"]
                if cells is not None:
                    if iid == cells and key in grids:
                        return {"csv": grids[key]["csv"], "revision": out["revision"]}
                    continue
                dx, dy = (layer.get(f"__pxTotalOffset{axis}", layer.get(f"pxOffset{axis}", 0)) for axis in "XY")
                out["layers"].append(dict(level=name, layer=key, iid=iid, kind=layer["__type"],
                    owner=source["owner"]["generator"] or source["owner"]["status"],
                    origin=[x + dx, y + dy], offset=[dx, dy], grid=layer["__gridSize"],
                    size=[layer["__cWid"], layer["__cHei"]],
                    values=value_names(project, key) if key in grids else {}))
                if key in grids and (key == "Collision" or any(grids[key]["csv"])):
                    out["layers"][-1]["csv"] = grids[key]["csv"]
        if cells is not None:
            raise ValueError(f"{room} has no IntGrid with IID {cells}")
    return out


def room_entity(repo: Path, room: str, iid: str) -> dict:
    """One entity of a room as its world holds it: kind, place, size and
    fields, found by iid or by its `id` field (what the game knows a
    placement by). The world is found from the room."""
    import re

    if not re.fullmatch(r"[A-Za-z0-9_]+", room):
        raise ValueError("a room is an identifier")
    tool = repo / "tools" / "ambition_ldtk_tools"
    if str(tool) not in sys.path:
        sys.path.insert(0, str(tool))
    from ambition_ldtk_tools import areas
    from ambition_ldtk_tools import room_model as model

    world = areas.world_of(room)
    levels = areas.levels_in(model.project(world), room)
    for level, (left, top) in zip(levels, areas.offsets(levels)):
        rooms = model.room(world, level["identifier"])
        for item in rooms["layers"]["entities"] + rooms["layers"]["labels"]:
            if item["iid"] == iid or str(item["fields"].get("id") or "") == iid:
                collision = next((g for g in rooms["layers"]["collision"] if g["layer"] == "Collision"), None)
                return {**item, "px": [item["px"][0] + left, item["px"][1] + top], "room": room, "world": rooms["world"],
                        "inbound": model.inbound(world, item["iid"], item["fields"].get("id")),
                        "mentions": model.mentions(item["fields"].get("id")),
                        "cell_values": (collision or {}).get("values", {})}
    raise ValueError(f"{room} has no entity {iid!r}")


def room_model(repo: Path, world: str, room: str) -> dict:
    """The room as the one room model holds it (`ambition_ldtk_tools.room_model`)."""
    import re

    ldtk = _world_file(repo, world)
    if not re.fullmatch(r"[A-Za-z0-9_]+", room):
        raise ValueError("a room is an identifier")
    from ambition_ldtk_tools import room_model as model

    try:
        out = dict(model.room(ldtk, room))
    except KeyError as error:
        raise ValueError(str(error.args[0])) from None
    # The editor's picture of the room (`editor_pictures rooms`), as this server serves it.
    picture = ldtk.resolve().parent.parent / "editor_art" / "rooms" / world / f"{room}.png"
    out["picture_url"] = "/" + str(picture.relative_to(repo)) if picture.is_file() and picture.is_relative_to(repo) else None
    return out


def game_goto(repo: Path, data: dict | None) -> dict:
    """Send the running game to a room and photograph it there
    (`crates/ambition_dev_ui/src/room_jump.rs` reads the request). With no
    data, the game's answer to the last request."""
    import re
    import time

    requests = repo / ".agent" / "game_requests"
    status = requests / "goto_room.status.json"
    if data is None:
        answer = json.loads(status.read_text()) if status.is_file() else {"state": "none"}
        shot = answer.get("detail") if answer.get("state") == "photographed" else None
        if shot and (repo / shot).is_file():
            answer["picture_url"] = "/" + shot
        return answer
    room = data.get("room", "")
    if not isinstance(room, str) or not re.fullmatch(r"[A-Za-z0-9_]+", room):
        raise ValueError("a room is an identifier")
    ident = time.strftime("%Y%m%dT%H%M%S")
    shot = f".agent/game_requests/shots/{room}-{ident}.png"
    requests.mkdir(parents=True, exist_ok=True)
    staged = requests / ".goto_room.json.tmp"
    staged.write_text(json.dumps({"id": ident, "room": room, "screenshot": shot}))
    staged.replace(requests / "goto_room.json")
    return {"id": ident, "room": room, "state": "sent", "screenshot": shot}


def redress_rooms(repo: Path, recipe: str) -> list[str]:
    """`scenery apply` for every room `recipe` dresses, in the background;
    returns the rooms. Its log: `.agent/dressing/redress.log`."""
    import subprocess

    from . import scene_authoring

    rooms = [row["room"] for row in scene_authoring.rooms_using(repo, recipe)]
    if rooms:
        log = repo / ".agent" / "dressing" / "redress.log"
        log.parent.mkdir(parents=True, exist_ok=True)
        command = ["bash", str(repo / "scripts" / "regen" / "scenery.sh"), "apply", *[a for r in rooms for a in ("--room", r)]]
        with log.open("a") as out:
            out.write(f"$ {' '.join(command[1:])}\n")
            out.flush()
            subprocess.Popen(command, cwd=repo, stdout=out, stderr=subprocess.STDOUT, start_new_session=True)
    return rooms


def _stop_with(pid: int) -> None:
    """Stop this server when the process `pid` ends."""
    import signal
    import time

    while True:
        time.sleep(2)
        try:
            os.kill(pid, 0)
        except ProcessLookupError:
            os.kill(os.getpid(), signal.SIGTERM)
            return


def _warm_the_scene_art(repo: Path) -> None:
    """Import the art that a scenery refit places, so that the first edit of
    an author does not wait for it."""
    from . import scene_authoring

    try:
        scene_authoring.registry(repo)
    except Exception as error:  # the first refit says it again, to the author
        print(f"Ambition Editor: the scene art is not ready: {error}", flush=True)


def _ask_the_game_to_reload(repo: Path, ident: str) -> None:
    """A running development build reloads its world now (`room_jump.rs`)."""
    requests = repo / ".agent" / "game_requests"
    requests.mkdir(parents=True, exist_ok=True)
    (requests / "reload.json").write_text(json.dumps({"id": ident}))


def dress(repo: Path, data: dict) -> dict:
    """`dress preview|apply|undo|show` for the web editor: the operation agents use
    (`scripts/regen/dress.sh`), run as its own process."""
    import re
    import subprocess
    import tempfile

    action, room = data.get("action"), data.get("room", "")
    if action not in {"preview", "review", "apply", "undo", "show"}:
        raise ValueError("action is preview, review, apply, undo or show")
    if not isinstance(room, str) or not re.fullmatch(r"[A-Za-z0-9_]+", room):
        raise ValueError("a room is an identifier")
    ops = data.get("ops")
    if action in {"apply", "review"} and isinstance(ops, list) and ops and not data.get("capture"):
        # Every edit, in this process, on the worlds it keeps parsed, writing
        # only what changed (`dressing.fast_apply`): a drag lands in a tenth of a
        # second, not a new process and a whole world.
        tool = repo / "tools" / "ambition_ldtk_tools"
        if str(tool) not in sys.path:
            sys.path.insert(0, str(tool))
        from ambition_ldtk_tools import dressing

        try:
            if action == "review":
                return dict(dressing.review(room, ops), request=data.get("request"))
            result = dressing.fast_apply(room, ops, base=data.get("base"), source=data.get("source"))
            result["request"] = data.get("request")
        except SystemExit as error:
            raise ValueError(str(error)) from None
        if data.get("reload", True):
            _ask_the_game_to_reload(repo, result["revision"])
        return result
    if action == "undo":
        tool = repo / "tools" / "ambition_ldtk_tools"
        if str(tool) not in sys.path:
            sys.path.insert(0, str(tool))
        from ambition_ldtk_tools import dressing

        try:
            revision = dressing.undo(room, source=data.get("source"))
        except SystemExit as error:
            raise ValueError(str(error)) from None
        if data.get("reload", True):
            _ask_the_game_to_reload(repo, f"undo-{revision}")
        return {"message": f"{room}: undid revision {revision}", "request": data.get("request")}
    command = ["bash", str(repo / "scripts" / "regen" / "dress.sh"), action, "--room", room]
    with tempfile.TemporaryDirectory(prefix="dress-") as scratch:
        if action in {"preview", "apply"}:
            ops = data.get("ops")
            if not isinstance(ops, list) or not ops or len(ops) > 200:
                raise ValueError("ops is a list of 1-200 dressing operations")
            path = Path(scratch) / "ops.json"
            path.write_text(json.dumps(ops))
            command += ["--ops", str(path), "--format", "json"]
            if data.get("capture"):
                command.append("--capture")
        done = subprocess.run(command, cwd=repo, capture_output=True, text=True, timeout=1200)
    if done.returncode != 0:
        raise ValueError((done.stderr or done.stdout).strip().splitlines()[-1] if (done.stderr or done.stdout).strip() else f"dress exited {done.returncode}")
    text = done.stdout
    if action in {"preview", "apply", "show"}:
        result = json.loads(text[text.index("{"):])
    else:
        result = {"message": text.strip()}
    if action in {"apply", "undo"}:
        _ask_the_game_to_reload(repo, result.get("revision") or action)
    for key in ("before", "after"):
        shot = (result.get("pictures") or {}).get(key)
        if shot and Path(shot).is_relative_to(repo):
            result["pictures"][key] = "/" + str(Path(shot).relative_to(repo))
    return result


def room_owners(repo: Path, world: str, room: str) -> dict:
    """Every object of one room with its owner and edit route (`ambition_ldtk_tools.room_owners`)."""
    import re
    import sys
    from dataclasses import asdict

    if not re.fullmatch(r"[A-Za-z0-9_]+", world) or not re.fullmatch(r"[A-Za-z0-9_]+", room):
        raise ValueError("world and room are identifiers")
    tool = repo / "tools" / "ambition_ldtk_tools"
    if str(tool) not in sys.path:
        sys.path.insert(0, str(tool))
    from ambition_ldtk_tools import room_model
    from ambition_ldtk_tools import room_owners as owners_tool

    ldtk = _world_file(repo, world)
    project = room_model.project(ldtk)
    level = next((l for l in project["levels"] if l["identifier"] == room), None)
    if level is None:
        raise ValueError(f"no room {room!r} in {world}")
    table = owners_tool._rows_of_table()
    rows = owners_tool.owners(ldtk, level, table, owners_tool._recipe_reach(table), project)
    return {"world": world, "room": room, "rows": [asdict(row) for row in rows]}


#: Words in the command line of a server this tool may stop (`--kill`); `art_inspector` is the old name.
_OURS = ("asset_inspector", "asset_index")


def _listener(port: int) -> int | None:
    """The process listening on 127.0.0.1:`port`, from /proc (Linux), or None."""
    inodes = set()
    for table in ("/proc/net/tcp", "/proc/net/tcp6"):
        try:
            rows = Path(table).read_text().splitlines()[1:]
        except OSError:
            continue
        for row in rows:
            fields = row.split()
            if len(fields) > 9 and fields[3] == "0A" and int(fields[1].rsplit(":", 1)[1], 16) == port:
                inodes.add(fields[9])
    if not inodes:
        return None
    for proc in Path("/proc").iterdir():
        if not proc.name.isdigit():
            continue
        try:
            for fd in (proc / "fd").iterdir():
                link = os.readlink(fd)
                if link.startswith("socket:[") and link[8:-1] in inodes:
                    return int(proc.name)
        except OSError:
            continue
    return None


def _command(pid: int) -> str:
    try:
        return Path(f"/proc/{pid}/cmdline").read_bytes().replace(b"\0", b" ").decode(errors="replace").strip()
    except OSError:
        return ""


def _children(pid: int) -> list[int]:
    found = []
    for proc in Path("/proc").iterdir():
        try:
            if proc.name.isdigit() and int((proc / "stat").read_text().rsplit(")", 1)[1].split()[1]) == pid:
                found.append(int(proc.name))
        except (OSError, ValueError, IndexError):
            continue
    return found


def kill_server(port: int, log=print) -> bool:
    """Stop the asset inspector serving `port` and its refresh. False when another
    program holds the port: that is not ours to stop."""
    import signal
    import time
    pid = _listener(port)
    if pid is None or pid == os.getpid():
        return True
    command = _command(pid)
    if not any(word in command for word in _OURS):
        log(f"Port {port} is held by another program (pid {pid}: {command[:120]}); --kill stops only an asset inspector.")
        return False
    family = [pid, *_children(pid)]
    family += [grandchild for child in family[1:] for grandchild in _children(child)]
    log(f"Stopping the asset inspector on port {port} (pid {pid}).")
    for target in reversed(family):
        try:
            os.kill(target, signal.SIGTERM)
        except OSError:
            pass
    deadline = time.monotonic() + 5
    while time.monotonic() < deadline and _listener(port) == pid:
        time.sleep(0.1)
    if _listener(port) == pid:
        os.kill(pid, signal.SIGKILL)
        time.sleep(0.3)
    return True


def serve(repo: Path, out: Path, *, host="all", port=8767, open_browser=False, build=None,
          refresh_command=None, kill=False, profile="ambition", binary=None, manifest=None, python=None, while_pid=None):
    """Serve the last index while a refresh runs in a separate process.

    Refresh on startup and when an open page sees an input change.
    If there is no index, build it before the server starts.
    """
    # A small alias map so the CLI reads like the web bundle tool's. The inspector
    # serves the POST routes too, with no token: the CLI's default host is `all`, on
    # purpose (Jon, 2026-12-24). `--host localhost` keeps it on this machine.
    bind = {"localhost": "127.0.0.1", "all": "0.0.0.0"}.get(host, host)
    cached = None
    stamp = None
    def current_catalog():
        nonlocal cached, stamp
        stat = (out / "catalog.js").stat()
        current_stamp = (stat.st_mtime_ns, stat.st_size)
        if stamp != current_stamp:
            cached = reviews.read_catalog(out)
            stamp = current_stamp
        return cached
    status = {"state": "done", "step": ""}
    def log(message: str) -> None:
        print(message, flush=True)
        status["step"] = message.split("\n", 1)[0]
    if kill and not kill_server(port):
        return 1
    holder = _listener(port)
    if holder is not None:
        ours = any(word in _command(holder) for word in _OURS)
        print(f"Port {port} is in use by {'another asset inspector' if ours else 'another program'} (pid {holder}). "
              + ("Rerun with --kill to replace it, or use --port." if ours else "Use --port to choose another."), flush=True)
        return 1
    store = paths.publication_store(repo) if refresh_command else None
    publication = store.root / "published.json" if store else None
    live_art = published_art.LivePreviews(store, out) if store else None

    def publication_stamp():
        if publication is not None:
            try:
                stat = publication.stat()
                return (stat.st_ino, stat.st_mtime_ns, stat.st_size)
            except FileNotFoundError:
                pass
        return None

    first_build = build is not None and not (out / "catalog.js").is_file()
    if first_build:
        build(log)
    elif (out / "catalog.js").is_file():
        # The previous index shows until the refresh is done; its page files are
        # this code's, so the page asks this server for the routes it has.
        if not (out / catalog_page.INDEX).is_file():
            log("Preparing the browser catalog from the existing index")
            catalog_page.write(out, current_catalog())
        page.copy(out, current_catalog().get("preflight_context"))
        from .workbench import write_tools

        write_tools(repo, out)
    content_inputs, fingerprint = sources.content_watch(repo, out, profile) if refresh_command else (set(), None)

    def catalog_built_at():
        try:
            return catalog_page.read_index(out / catalog_page.INDEX).get("built_at")
        except (OSError, ValueError):
            return None

    def content_stamps():
        return {path: sources._stamp(path) for path in content_inputs | {sources.pack_binary(repo, sources.pack_dir(repo, profile), binary)}}

    def concept_stamps():
        return ({file: (real, st.st_size, st.st_mtime_ns, st.st_ctime_ns)
                 for file, real, st in listed_files(repo / reference_art.DIRECTORY)}
                | {repo / reference_art.METADATA: sources._stamp(repo / reference_art.METADATA)})

    def live_previews(stamp):
        try:
            return live_art.read(stamp) if live_art is not None else []
        except (OSError, ValueError, KeyError):
            return []

    seen_publication = publication_stamp()
    live_previews(seen_publication)
    seen_content = content_stamps() if refresh_command else {}
    seen_concepts = concept_stamps() if refresh_command else {}
    if refresh_command:
        status["content_fingerprint"] = fingerprint
    status["built_at"] = catalog_built_at()
    child_box: list = []
    refresh_lock = threading.Lock()
    nice = shutil.which("nice")

    def refresh(has_publication):
        nonlocal content_inputs, seen_content
        child = None
        try:
            generation = json.loads(publication.read_text())["generation"] if has_publication else None
            command = [nice, "-n", "10", *refresh_command] if nice else refresh_command
            child = subprocess.Popen(command, cwd=repo, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
                                     env=dict(os.environ, PYTHONUNBUFFERED="1"))
            child_box.append(child)
            lines = []
            for line in child.stdout:
                line = line.rstrip("\n")
                lines.append(line)
                log(line)
            if child.wait():
                raise RuntimeError("\n".join(lines[-8:]))
            with refresh_lock:
                content_inputs, fingerprint = sources.content_watch(repo, out, profile)
                # Keep the previous stamps of inputs read by the build. A change
                # during the build must start a second refresh.
                seen_content = {path: seen_content.get(path, stamp) if path in content_inputs else stamp
                                for path, stamp in content_stamps().items()}
                status.update(state="done", generation=generation, content_fingerprint=fingerprint, built_at=catalog_built_at())
        except Exception as error:
            status.update(state="failed", step=f"{type(error).__name__}: {str(error).splitlines()[-1] if str(error) else ''}")
            print(f"Ambition Editor: the refresh failed; the page shows the previous index.\n{error}", flush=True)
        finally:
            if child is not None:
                child_box.remove(child)

    def refresh_status(force=False):
        nonlocal seen_publication, seen_content, seen_concepts
        with refresh_lock:
            current = publication_stamp()
            if refresh_command and status["state"] != "building":
                content = content_stamps()
                concepts = concept_stamps()
                if force or current != seen_publication or content != seen_content or concepts != seen_concepts:
                    seen_publication = current
                    seen_content = content
                    seen_concepts = concepts
                    status.update(state="building", step="starting")
                    threading.Thread(target=refresh, args=(current is not None,), daemon=True).start()
            return dict(status, published_sprites=live_previews(current))

    services = None

    def stop(_signum, _frame):  # `--kill` from another run: take the refresh and started tools down too
        for child in child_box:
            child.terminate()
        if services is not None:
            services.stop_started()
        raise SystemExit(0)
    import signal
    signal.signal(signal.SIGTERM, stop)
    if bind not in {"127.0.0.1", "::1"}:
        print(f"Ambition Editor: binding {bind} — editing, reviews and preflight are reachable from other machines.",
              flush=True)
    landing = (out / "index.html").relative_to(repo).as_posix()
    from .preflight import Context
    context = Context.resolve(repo, profile=profile, manifest=manifest, binary=binary, python=python)
    services = Services(repo, bind, out)
    handler = make_handler(repo, current_catalog, refresh_status, landing, out, preflight_context=context,
                           services=services)
    threading.Thread(target=_warm_the_scene_art, args=(repo,), daemon=True).start()
    if while_pid:
        threading.Thread(target=_stop_with, args=(while_pid,), daemon=True).start()
    with ThreadingHTTPServer((bind, port), handler) as server:
        url_host = "localhost" if bind in {"127.0.0.1", "0.0.0.0"} else bind
        url = f"http://{url_host}:{server.server_port}/"
        print(f"Ambition Editor: {url}", flush=True)
        print("Reviews: tools/ambition_editor/reviews/ (music: the music tool's reviews/music/)", flush=True)
        if open_browser:
            webbrowser.open(url)
        if refresh_command and not first_build:
            print("Showing the previous index while it refreshes.", flush=True)
            refresh_status(force=True)
        try:
            server.serve_forever()
        except KeyboardInterrupt:
            pass
        finally:
            for child in child_box:
                if child.poll() is None:
                    child.terminate()
            services.stop_started()
    return 0
