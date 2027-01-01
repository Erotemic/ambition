"""Edit the source values of a resident, conversation, encounter or character in a room."""
from __future__ import annotations

from dataclasses import dataclass, replace
import hashlib
import json
import math
from pathlib import Path
import re

from .ron_spans import Document


@dataclass
class Edit:
    label: str
    kind: str
    start: int
    end: int
    value: str
    choices: tuple = ()
    #: The wave, the mob in it, and the size of its body: where a row of an encounter stands.
    wave: int = 0
    mob: int = 0
    size: tuple = ()
    #: The column of a Yarn line, and whether this is the end of the line before it.
    indent: int = 0
    tail: bool = False

    def render(self, value):
        if not isinstance(value, str) or not value.strip() or any(ord(c) < 32 for c in value):
            raise ValueError(f"{self.label} needs a value on one line")
        if self.kind == "jump":
            if value not in self.choices:
                raise ValueError(f"Unknown conversation {value!r}")
            return value
        if self.kind == "line":
            if any(mark in value for mark in ("<<", ">>", "->", "//", "#", "{", "}", "===", "---")):
                raise ValueError("Edit Yarn commands, tags and variables in the Yarn source")
            return value
        if self.kind == "character" and not re.fullmatch(r"[a-z0-9_]+", value):
            raise ValueError(f"{value!r} is not a character ID")
        if self.kind in ("place", "activity", "title", "character"):
            return json.dumps(value, ensure_ascii=False)
        if self.kind == "hour":
            if not value.isdecimal() or not 0 <= int(value) <= 24:
                raise ValueError("Use an hour from 0 to 24")
            return str(int(value))
        if self.kind in ("x", "y", "delay"):
            number = float(value)
            if not math.isfinite(number) or abs(number) > 3.4e38 or self.kind == "delay" and number < 0:
                raise ValueError(f"Invalid {self.label}")
            return repr(number)
        if self.kind == "flag":
            if value not in ("true", "false"):
                raise ValueError(f"{self.label} is true or false")
            return value
        if self.kind == "number":
            number = float(value)
            if not math.isfinite(number) or abs(number) > 3.4e38:
                raise ValueError(f"Invalid {self.label}")
            if re.fullmatch(r"[+-]?\d+", self.value):
                if number != int(number):
                    raise ValueError(f"{self.label} is a whole number")
                return str(int(number))
            return repr(number)
        raise ValueError(f"{self.label} is read only")


def _rows(doc, opening):
    return (i for i in doc.children(opening + 1, doc.ends[opening]) if doc[i] != ",")


def _field(doc, label, kind, start, end):
    return Edit(label, kind, doc.tokens[start].start(), doc.tokens[end].end(), str(doc.value(start)))


def _routine(text, person):
    doc = Document(text)
    root = doc.entries(doc.root())
    lives = doc.entries(root["lives"][0])
    if person not in lives:
        return [], []
    life = doc.entries(lives[person][0])
    domain = doc.value(life["domain"][0])
    fields = []
    for key, (start, end) in doc.entries(life["places"][0]).items() if "places" in life else ():
        if start == end and isinstance(doc.value(start), str):
            fields.append(_field(doc, key, "place", start, end))
    if "authored" in life:
        for key, (start, end) in doc.entries(life["authored"][0]).items():
            if key.endswith("_hour") and doc[start] == "Int":
                fields.append(_field(doc, key, "hour", start + 2, end - 1))
    shared = []
    schedules = doc.entries(root["schedules"][0])
    if domain in schedules:
        for name, (start, _) in lives.items():
            record = doc.entries(start)
            if "domain" in record and doc.value(record["domain"][0]) == domain:
                shared.append(name)
        schedule = doc.entries(schedules[domain][0])
        for window in _rows(doc, schedule["windows"][0]):
            record = doc.entries(window)
            if "hours" not in record:
                continue
            title = doc.value(record["id"][0]) if "id" in record else domain
            if "at" in record:
                title += " " + str(doc.value(record["at"][0]))
            start, end = record["hours"]
            comma = next(i for i in doc.children(start+1, end) if doc[i] == ",")
            for label, a, b in [("start", start+1, comma-1), ("end", comma+1, end-1)]:
                if type(doc.value(a)) is int:
                    fields.append(_field(doc, f"{title} {label}", "hour", a, b))
    return fields, shared


def _waves(text, trigger):
    doc = Document(text)
    entries = doc.entries(0)
    if trigger not in entries:
        return [], []
    fields = []
    for n, wave in enumerate(_rows(doc, entries[trigger][0]), 1):
        row = doc.entries(wave)
        if "label" in row:
            fields.append(replace(_field(doc, "Name", "title", *row["label"]), wave=n))
        for m, mob in enumerate(_rows(doc, row["mobs"][0]), 1):
            props = doc.entries(mob)
            name = doc.value(props["character"][0]) if "character" in props else doc.value(props["kind"][0])
            label = f"Wave {n} · {m} {name}"
            start, end = props["spawn"]
            comma = next(i for i in doc.children(start + 1, end) if doc[i] == ",")
            own = [_field(doc, label+" x", "x", start+1, comma-1), _field(doc, label+" y", "y", comma+1, end-1)]
            if "delay" in props:
                own.append(_field(doc, label+" delay", "delay", *props["delay"]))
            if "character" in props and doc[props["character"][0]] == "Some":
                who, end = props["character"]
                own.append(_field(doc, label+" character", "character", who + 2, end - 1))
            size = tuple(doc.value(props["size"][0])) if "size" in props else ()
            fields.extend(replace(field, wave=n, mob=m, size=size) for field in own)
    return fields, []


def _numbers(doc, opening, path=""):
    """Each number and switch of a record, by its path. Lists and text stay in the file."""
    for name, (start, end) in doc.entries(opening).items():
        label = f"{path}{name}"
        while doc[start] == "Some" and doc[start + 1] == "(":
            start, end = start + 2, end - 1
            if doc[start] == "(" and doc.ends[start] != end:
                break
        token = doc[start]
        if token in ("true", "false"):
            yield _field(doc, label, "flag", start, end)
        elif token[0].isdigit() or token in "+-":
            text = doc.text[doc.tokens[start].start():doc.tokens[end].end()]
            if re.fullmatch(r"[+-]?\d+(\.\d*)?([eE][+-]?\d+)?", text):
                yield replace(_field(doc, label, "number", start, end), value=text)
        elif token == "(" and (start + 1 == doc.ends[start] or doc[start + 2] == ":"):
            yield from _numbers(doc, start, label + ".")


def _flag_text(fields):
    return [replace(field, value=field.value.lower()) if field.kind == "flag" else field for field in fields]


def _character(text, who):
    if json.dumps(who) not in text:
        return [], []
    doc = Document(text)
    rows = doc.entries(doc.entries(doc.root())["characters"][0])
    return (_flag_text(_numbers(doc, rows[who][0])), []) if who in rows else ([], [])


def _defaults(text, _key):
    doc = Document(text)
    return _flag_text(_numbers(doc, doc.root())), []


def _change_rows(text, trigger, row):
    """Copy a wave or a mob after itself, or take it out. Comments stay."""
    doc = Document(text)
    waves = list(_rows(doc, doc.entries(0)[trigger][0]))
    place = lambda rows, n: rows[n - 1] if type(n) is int and 0 < n <= len(rows) else None
    at = place(waves, row["wave"])
    if at is None:
        raise ValueError("Unknown wave")
    rows = waves
    if row.get("mob"):
        rows = list(_rows(doc, doc.entries(at)["mobs"][0]))
        at = place(rows, row["mob"])
        if at is None:
            raise ValueError("Unknown mob")
    start, end = doc.tokens[at].start(), doc.tokens[doc.ends[at]].end()
    if row["do"] == "copy":
        line = text.rfind("\n", 0, start) + 1
        indent = re.match(r"[ \t]*", text[line:start])[0]
        return text[:end] + ",\n" + indent + text[start:end] + text[end:]
    if row["do"] != "remove":
        raise ValueError("Copy or remove a row")
    if len(rows) == 1:
        raise ValueError("A wave needs a mob, and an encounter needs a wave")
    # The comma goes with the row, and its line when nothing else is on it.
    after = doc.ends[at] + 1
    if doc[after] == ",":
        end = doc.tokens[after].end()
    head = text[:start].rstrip(" \t")
    tail = text[end:].lstrip(" \t")
    if head.endswith("\n") and tail.startswith("\n"):
        return head + tail[1:]
    return text[:start] + text[end:]


def _dialogue(text, node, titles):
    match = re.search(r"^title:[ \t]*" + re.escape(node) + r"[ \t]*\r?\n(?:[^\n]*\n)*?^---[ \t]*\r?\n", text, re.M)
    if not match:
        return [], []
    fields = []
    pos = match.end()
    for line in text[pos:].splitlines(keepends=True):
        body = line.strip()
        first, indent = len(fields), len(line.expandtabs(4)) - len(line.expandtabs(4).lstrip())
        if body == "===":
            break
        jump = re.fullmatch(r"<<jump\s+([\w.-]+)>>", body)
        if jump:
            start = pos + line.index(body) + jump.start(1)
            fields.append(Edit("Jump", "jump", start, start+len(jump[1]), jump[1], titles))
        elif body and not body.startswith("//"):
            prose = re.fullmatch(r"(->|[^:<>]+:)\s+(.+?)(\s+(?:#|<<|//).*)?", body)
            if prose and not any(c in prose[2] for c in "{}<>"):
                start = pos + line.index(body) + prose.start(2)
                fields.append(Edit(prose[1], "line", start, start+len(prose[2]), prose[2]))
                if prose[3]:
                    fields.append(Edit("", "context", 0, 0, prose[3].strip(), tail=True))
            else:
                fields.append(Edit("", "context", 0, 0, body))
        fields[first:] = [replace(field, indent=indent) for field in fields[first:]]
        pos += len(line)
    return fields, []


def sources(repo: Path, kind, key, stage=None):
    """Resolve the file on the server. A request cannot name a path or a text range."""
    assets = repo / "game/ambition_content/assets"
    if kind == "routine":
        paths = [assets / "data/npc_lives.ron"]
        read = _routine
    elif kind == "waves":
        paths = sorted((assets / "data/encounters").glob("*.ron"))
        read = _waves
    elif kind == "character":
        paths = sorted((assets / "data/characters").glob("*.ron"), key=lambda path: path.stem != key)
        read = _character
    elif kind == "defaults":
        paths = [assets / "ambition/platformer_defaults.ron"]
        read = _defaults
    elif kind == "dialogue":
        paths = sorted((assets / "dialogue/sandbox").glob("*.yarn"))
        titles = {}
        for path in paths:
            for title in re.findall(r"^title:[ \t]*([^\s]+)", path.read_text(), re.M):
                titles[title] = path
        paths = [titles[key]] if key in titles else []
        read = lambda text, key: _dialogue(text, key, tuple(titles))
    else:
        raise ValueError("Choose routine, dialogue, waves, character or defaults")
    for path in paths:
        if not path.is_file() or not path.resolve().is_relative_to(assets.resolve()):
            continue
        data = (stage.take(path) if stage else path).read_bytes()
        text = data.decode()
        fields, shared = read(text, key)
        if fields:
            yield path, text, fields, shared, hashlib.sha256(data).hexdigest()


def _line(text, kind, key, fields):
    """The line, from 1, where a text editor opens the source."""
    title = re.search(r"^title:[ \t]*" + re.escape(key) + r"[ \t]*$", text, re.M) if kind == "dialogue" else None
    start = title.start() if title else min((f.start for f in fields if f.end), default=0)
    return text.count("\n", 0, start) + 1


def inspect(repo, kind, key):
    for path, text, fields, shared, revision in sources(repo, kind, key):
        day = {"home": [], "places": {}, "wrong": []}
        if kind == "routine":
            from .life_places import check
            doc = Document(text)
            day = check(repo, key, doc.value(doc.root()))
        elif kind == "character":
            from .life_places import rooms
            day["home"] = sorted(room for room, has in rooms(repo).items() if key in has["people"])
            waves = repo / "game/ambition_content/assets/data/encounters"
            shared = [path.stem for path in sorted(waves.glob("*.ron")) if json.dumps(key) in path.read_text()]
        return dict(wrong=day["wrong"], home=[room for room in day["home"] if not room.startswith("hall_of_")],
                    kind=kind, key=key, file=str(path.relative_to(repo)), path=str(path.resolve()), line=_line(text, kind, key, fields), revision=revision, shared=shared,
                    fields=[dict(label=f.label, kind=f.kind, value=f.value, wave=f.wave, mob=f.mob, size=list(f.size), indent=f.indent, tail=f.tail,
                                 rooms=day["places"].get(f.label, []) if f.kind == "place" else []) for f in fields])
    raise ValueError(f"No editable {kind} for {key!r}")


def stage_edits(repo, stage, op):
    kind, key = op["kind"], op["key"]
    for path, text, fields, _, revision in sources(repo, kind, key, stage):
        if revision != op["revision"]:
            raise ValueError(f"{path.name} changed. Read the source again before saving.")
        if op.get("row"):
            if kind != "waves" or op.get("changes"):
                raise ValueError("Save the fields before you change the rows")
            text = _change_rows(text, key, op["row"])
            if not _waves(text, key)[0]:
                raise ValueError("The encounter has no rows after this change")
            stage.now(path).write_bytes(text.encode())
            return f"{op['row']['do']} a row of {key} in {path.name}"
        edits = []
        for index, value in op["changes"].items():
            if not index.isdecimal() or int(index) >= len(fields):
                raise ValueError("Unknown source field")
            field = fields[int(index)]
            edits.append((field.start, field.end, field.render(value)))
        for start, end, value in sorted(edits, reverse=True):
            text = text[:start] + value + text[end:]
        stage.now(path).write_bytes(text.encode())
        return f"{kind} {key} in {path.name} ({len(edits)} changes)"
    raise ValueError(f"No editable {kind} for {key!r}")
