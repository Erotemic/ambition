"""The sound effects of each character: the content and the scripts that name
them for that character, with the file and line of each place.

Read from the tracked sources, not from a running game. A sound belongs to a
character through structure, never through a name that looks alike:

* content data (`<pack>/data/**/*.ron`): a sound id in a record belongs to the
  nearest record round it that names a character of the catalog: its
  `character` or `character_id` field, its `id` field (a moveset entity, a
  catalog row written as a record), or its key in a map (a catalog row, a
  boss profile). A boss profile's `character` gives its sounds to that
  character. A moveset that `borrows` an archetype's table has the
  archetype's sounds too, except in the moves it replaces;
* scripts (`*.rhai`, and Rust modules that declare an extension): a sound id
  in the file belongs to the characters of its trigger selectors: a boss
  (`boss_conduct`), a boss attack key (`boss_special`) or a character;
* dialogue voiceprints: the voice the game gives the character's speaker
  label (`ambition_sfx::voice::DialogueVoiceCatalog::resolve`): the exact key
  of its display name, else the first alias that name contains.
"""

from __future__ import annotations

import bisect
import re
import subprocess
from collections import defaultdict
from pathlib import Path
from typing import Any

from .ron_spans import Document

_OPEN = {"(", "[", "{"}
_CLOSE = {")", "]", "}"}
_RHAI_TRIGGER = re.compile(r'trigger:\s*#\{\s*port:\s*"(\w+)",\s*selector:\s*"([^"]+)"')
_RUST_TRIGGER = re.compile(r'port:\s*(\w+)Port::KEY,\s*selector:\s*(?:"([^"]+)"|([A-Z][A-Z0-9_]*))')
_RUST_CONST = re.compile(r'const\s+([A-Z][A-Z0-9_]*)\s*:\s*&str\s*=\s*"([^"]+)"')
_QUOTED = re.compile(r'"([^"\n]+)"')


def _tracked(top: Path, *patterns: str) -> list[Path]:
    if not top.is_dir():
        return []
    done = subprocess.run(["git", "ls-files", "-z", "--", *patterns], cwd=top, capture_output=True, text=True)
    return [top / p for p in done.stdout.split("\0") if p]


def normalized_key(raw: str) -> str:
    """`ambition_sfx::voice::normalized_key`: lower case, each run of other
    characters one underscore, none at either end."""
    out, sep = [], True
    for ch in raw:
        if ch.isalnum():
            out.append(ch.lower())
            sep = False
        elif not sep:
            out.append("_")
            sep = True
    return "".join(out).strip("_")


def _snake(camel: str) -> str:
    return re.sub(r"(?<!^)(?=[A-Z])", "_", camel).lower()


class _Ron:
    """A RON document with, for each token, the delimiters that hold it."""

    def __init__(self, text: str) -> None:
        self.doc = Document(text)
        breaks = [m.start() for m in re.finditer("\n", text)]
        self.lines = [bisect.bisect_left(breaks, m.start()) + 1 for m in self.doc.tokens]
        self._entries: dict[int, dict] = {}
        self.parent: dict[int, int | None] = {}
        stack: list[int] = []
        for at, match in enumerate(self.doc.tokens):
            if match[0] in _OPEN:
                self.parent[at] = stack[-1] if stack else None
                stack.append(at)
            elif match[0] in _CLOSE:
                stack.pop()

    def entries(self, opening: int) -> dict:
        if opening not in self._entries:
            try:
                self._entries[opening] = self.doc.entries(opening)
            except ValueError:
                self._entries[opening] = {}
        return self._entries[opening]

    def string(self, at: int) -> str | None:
        try:
            return self.doc.string(at)
        except ValueError:
            return None

    def field_string(self, opening: int, name: str) -> str | None:
        span = self.entries(opening).get(name)
        return self.string(span[0]) if span and span[0] == span[1] else None

    def strings(self):
        """Each string token, with the openings that hold it, innermost last."""
        stack: list[int] = []
        for at, match in enumerate(self.doc.tokens):
            token = match[0]
            if token in _OPEN:
                stack.append(at)
            elif token in _CLOSE:
                stack.pop()
            elif token.startswith('"') or token.startswith("r"):
                value = self.string(at)
                if value is not None:
                    yield at, value, stack

    def owner(self, at: int, stack: list[int], known) -> tuple[str | None, str | None, str | None]:
        """The character that holds the token `at`, the innermost field it is
        in, and the innermost `id` that is not a character (its move)."""
        field = move = None
        for opening in reversed(stack):
            entries = self.entries(opening)
            inside = next((key for key, (start, end) in entries.items() if start <= at <= end), None)
            if self.doc[opening] == "{":
                if inside in known:
                    return inside, field, move
                field = field or inside
                continue
            if self.doc[opening] != "(":
                continue
            field = field or inside
            for name in ("character", "character_id", "id"):
                value = self.field_string(opening, name)
                if value in known:
                    return value, field, move
                if name == "id" and value and move is None:
                    move = value
        return None, field, move


def _content(pack: Path, repo: Path, sounds: set[str], known: set[str]) -> dict[str, Any]:
    """Sounds named in the pack's data; boss tables; moveset borrowing."""
    bosses: dict[str, str] = {}      # boss profile id -> character
    attacks: dict[str, str] = {}     # boss attack key -> character
    borrows: dict[str, str] = {}     # moveset entity -> archetype it borrows
    move_ids: dict[str, set] = defaultdict(set)
    by_owner: dict[str, list] = defaultdict(list)
    for path in _tracked(pack, "data/*.ron"):
        rel = path.relative_to(repo).as_posix()
        if path.name == "dialogue_voiceprints.ron":
            continue
        try:
            ron = _Ron(path.read_text(encoding="utf8"))
        except (OSError, UnicodeDecodeError, ValueError):
            continue
        for at, value, stack in ron.strings():
            if value in sounds:
                owner, field, move = ron.owner(at, stack, known)
                if owner:
                    by_owner[owner].append({"sound": value, "path": rel, "line": ron.lines[at], "field": field, "move": move})
        for opening in [at for at, m in enumerate(ron.doc.tokens) if m[0] == "("]:
            entries = ron.entries(opening)
            character = ron.field_string(opening, "character")
            if path.name == "boss_profiles.ron" and character in known:
                if boss := ron.field_string(opening, "id"):
                    bosses[boss] = character
                # Each attack key it names, in its list or its pattern: `Special("car_charge")`.
                for at in range(opening, ron.doc.ends[opening] - 2):
                    if ron.doc[at] == "Special" and ron.doc[at + 1] == "(" and (key := ron.string(at + 2)):
                        attacks[key] = character
            if "borrows" in entries:
                # `( id: "medic", contracts: ( borrows: Some((archetype: ...)) ) )`
                entity_at = ron.parent.get(opening)
                while entity_at is not None and not ron.field_string(entity_at, "id"):
                    entity_at = ron.parent.get(entity_at)
                if entity_at is None:
                    continue
                entity = ron.field_string(entity_at, "id")
                start, end = entries["borrows"]
                for at in range(start, end - 1):
                    if ron.doc[at] == "archetype" and ron.doc[at + 1] == ":":
                        if archetype := ron.string(at + 2):
                            borrows[entity] = archetype
                for at in range(entity_at, ron.doc.ends[entity_at] - 2):
                    if ron.doc[at] == "id" and ron.doc[at + 1] == ":" and (move := ron.string(at + 2)):
                        move_ids[entity].add(move)
    # A borrower plays the archetype's moves it does not replace.
    for entity, archetype in borrows.items():
        if entity not in known:
            continue
        for row in by_owner.get(archetype, []):
            # Only its move table: a fighter facet or a catalog row is not borrowed.
            if "/movesets/" not in row["path"] or (row["move"] and row["move"] in move_ids[entity]):
                continue
            by_owner[entity].append(dict(row, borrowed=archetype))
    return {"by_owner": by_owner, "bosses": bosses, "attacks": attacks}


def _scripts(repo: Path, sounds: set[str], known: set[str], bosses: dict, attacks: dict) -> dict[str, list]:
    by_owner: dict[str, list] = defaultdict(list)
    files = _tracked(repo / "game", "*.rhai") + [p for p in _tracked(repo / "game", "*/src/*.rs") if "_modules/" in p.as_posix()]
    for path in files:
        try:
            text = path.read_text(encoding="utf8")
        except (OSError, UnicodeDecodeError):
            continue
        if path.suffix == ".rhai":
            selectors = [(port, value) for port, value in _RHAI_TRIGGER.findall(text)]
        else:
            consts = dict(_RUST_CONST.findall(text))
            selectors = [(_snake(port), literal or consts.get(const, "")) for port, literal, const in _RUST_TRIGGER.findall(text)]
        owners = set()
        for port, value in selectors:
            if port == "boss_conduct" and value in bosses:
                owners.add(bosses[value])
            elif port == "boss_special" and value in attacks:
                owners.add(attacks[value])
            elif value in known:
                owners.add(value)
        if not owners:
            continue
        rel = path.relative_to(repo).as_posix()
        for number, line in enumerate(text.splitlines(), 1):
            for value in _QUOTED.findall(line):
                if value in sounds:
                    for owner in owners:
                        by_owner[owner].append({"sound": value, "path": rel, "line": number, "field": "script"})
    return by_owner


def _voices(pack: Path, repo: Path, sounds: set[str], names: dict[str, str]) -> dict[str, list]:
    """The talk blip of each character, as the dialogue resolves its speaker label."""
    path = pack / "data" / "dialogue_voiceprints.ron"
    try:
        ron = _Ron(path.read_text(encoding="utf8"))
    except (OSError, UnicodeDecodeError, ValueError):
        return {}
    exact: dict[str, tuple[str, int]] = {}
    aliases: list[tuple[str, str, int]] = []
    for opening in [at for at, m in enumerate(ron.doc.tokens) if m[0] == "("]:
        cue = ron.field_string(opening, "cue")
        if cue not in sounds:
            continue
        line = ron.lines[opening]
        entries = ron.entries(opening)
        for name, table in (("exact", None), ("aliases", aliases)):
            if name not in entries:
                continue
            start, end = entries[name]
            for at in range(start, end + 1):
                key = ron.string(at)
                if not key:
                    continue
                if table is None:
                    exact.setdefault(normalized_key(key), (cue, line))
                else:
                    table.append((normalized_key(key), cue, line))
    rel = path.relative_to(repo).as_posix()
    out: dict[str, list] = {}
    for character, display in names.items():
        speaker = normalized_key(display)
        hit = exact.get(speaker)
        if hit is None and speaker:
            hit = next(((cue, line) for alias, cue, line in aliases if alias and alias in speaker), None)
        if hit:
            out[character] = [{"sound": hit[0], "path": rel, "line": hit[1], "field": "voice"}]
    return out


_REGISTRY_ID = re.compile(r'\bid:\s*Some\("([^"]+)"\)')


def procedural_sounds(*tops: Path) -> dict[str, str]:
    """The procedural sounds (`sfx_registry.ron`, synthesized at run time, not in
    the sound bank) of the pack and its library, by id: the file that declares each."""
    found: dict[str, str] = {}
    for top in tops:
        for path in _tracked(top, "*sfx_registry.ron"):
            try:
                text = path.read_text(encoding="utf8")
            except (OSError, UnicodeDecodeError):
                continue
            for name in _REGISTRY_ID.findall(text):
                found.setdefault(name, path.as_posix())
    return found


def attach(repo: Path, pack: Path, identities: dict[str, dict], items: dict[str, dict], procedural: dict[str, str] | None = None) -> None:
    """Set `sounds` on each identity, `[{sound, places: [{path, line, field, borrowed?}], procedural?}]`,
    and `characters` on each sound item, the identities that play it. A
    procedural sound that the bank does not hold has no item: its row names
    the registry that declares it."""
    procedural = {name: path for name, path in (procedural or {}).items() if f"sfx:{name}" not in items}
    sounds = {item["name"] for item in items.values() if item["kind"] == "sfx"} | set(procedural)
    for identity in identities.values():
        identity["sounds"] = []
    if not sounds:
        return
    by_id: dict[str, list[str]] = defaultdict(list)
    for key, identity in identities.items():
        by_id[identity["id"]].append(key)
    known = set(by_id)
    names = {identity["id"]: identity.get("display") or identity["id"] for identity in identities.values()}
    content = _content(pack, repo, sounds, known)
    found: dict[str, list] = defaultdict(list)
    for source in (content["by_owner"], _scripts(repo, sounds, known, content["bosses"], content["attacks"]),
                   _voices(pack, repo, sounds, names)):
        for owner, rows in source.items():
            found[owner] += rows
    users: dict[str, set] = defaultdict(set)
    for character, rows in found.items():
        grouped: dict[str, list] = defaultdict(list)
        for row in rows:
            place = {k: row[k] for k in ("path", "line", "field") if row.get(k)}
            if row.get("borrowed"):
                place["borrowed"] = row["borrowed"]
            if place not in grouped[row["sound"]]:
                grouped[row["sound"]].append(place)
        listed = [{"sound": f"sfx:{name}", "places": places} | ({"procedural": Path(procedural[name]).relative_to(repo).as_posix()} if name in procedural else {})
                  for name, places in sorted(grouped.items())]
        for key in by_id[character]:
            identities[key]["sounds"] = listed
            for row in listed:
                users[row["sound"]].add(key)
    for item_id, keys in users.items():
        if item_id in items:
            items[item_id]["characters"] = sorted(keys)
