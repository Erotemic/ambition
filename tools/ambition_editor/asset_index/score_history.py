"""Each music score's history: when it was added and last changed, and which
model made each change. Read from Git; nothing is written into the score.

A score does not record its own dates or authors. Git already records when
each change was made, and the commit records who made it. A date or a model
written into the score would be a second record that can disagree with Git,
and the score's bytes decide whether its published render is stale, so a
written attribution would force a re-render.

The history is up to three segments, oldest first:

* ``A0``: the main repository's epoch 0, where the renderer was a directory
  (``tools/audio/music_renderer``, then ``tools/ambition_music_renderer``).
* ``R0``: the music renderer's own repository, epoch 0 (from 2026-06-21).
* ``R1``: the active music renderer checkout, epoch 1 (from 2026-09-06).

``A0`` and ``R0`` live in the design history store
(``design_history.store.default_store``; ``python -m design_history fetch``
in the sprite renderer fetches them). Without the store, a score that came
in with the epoch-1 import reads "added before 2026-09-06".

A score is identified by its file name (``<cue>.music.yaml``) inside each
segment, because the scores moved between directories across the segments.
A commit that adds ``archive/<cue>_vN.music.yaml`` keeps an old version
beside a rework: it is the cue's ``recomposed`` change, the composition the
score is now (``dev/score_record.py`` in the music renderer). So is a
commit whose subject starts "Recompose", "Rework", "Rewrite", "Remaster" or
"Reimagine" for the one or two scores it revises (a rework that kept no
old version).

Inside ``R0`` and ``R1`` a rename that changes the cue id is followed: the
new id takes the old id's history (an experiment that became the song). A
rename into an archive, or to ``<cue>_vN``, keeps an old version and leaves
the history with the cue. The
first commit of ``R0`` and of ``R1`` copies the previous segment: such a
commit (a root commit that says it imports, or that adds a score which
already has history) is an import, not authorship. A commit that removes a score in one place and
adds it in another is a move. Neither counts as the score's addition or as a
change to it.

Who made a commit is ``design_history.attribution.attribute``: the resource
ledger, a ``Co-Authored-By`` trailer or a model named in the message, and
otherwise Jon's rule that an unsigned commit is GPT.
"""

from __future__ import annotations

import re
import subprocess
import sys
from pathlib import Path

SUFFIX = ".music.yaml"
#: The design history store's refs, and where the renderer sat in each.
STORE_SEGMENTS = (
    ("A0", "refs/epochs/ambition/000/heads/main"),
    ("R0", "refs/epochs/ambition_music_renderer/000/heads/main"),
)
#: A root commit that copies earlier history says so: the epoch trailer, or
#: the import's own subject ("Initial import of ambition music renderer").
_IMPORT = re.compile(r"^Git-Epoch-Predecessor:|^initial import\b", re.IGNORECASE | re.MULTILINE)
_FORMAT = "%x1e%H%x1f%P%x1f%aI%x1f%an%x1f%s%x1f%b%x1d"


#: An archived old version of a cue: ``.../archive/<cue>_vN.music.yaml``.
_VERSION = re.compile(r"/archive/(?:.*/)?([a-z0-9_]+?)_v\d+" + re.escape(SUFFIX) + "$")


#: A commit subject that names a rework, not a tweak.
_REWORK = re.compile(r"(?:music:\s*)?(?:recompose|rework|rewrite|remaster|reimagine)\b", re.IGNORECASE)


def _archived(old_cue: str, new_path: str) -> bool:
    """A rename that keeps an old version beside its successor: into an
    archive directory, or to ``<cue>_vN``. The cue's history stays with it."""
    return "/archive/" in "/" + new_path or bool(re.fullmatch(re.escape(old_cue) + r"_v\d+", _cue(new_path) or ""))


def _cue(path: str) -> str | None:
    name = path.rsplit("/", 1)[-1]
    return name[: -len(SUFFIX)] if name.endswith(SUFFIX) else None


def _log(git_dir: Path, ref: str, *, renames: bool) -> list[dict]:
    """Every commit of `ref` touching a score, oldest first, with its changes."""
    args = ["git", "-C", str(git_dir), "log", "--reverse", "--topo-order", f"--format={_FORMAT}", "--name-status", "-z",
            "--no-ext-diff", "--no-textconv", "--find-renames" if renames else "--no-renames", ref, "--", "*" + SUFFIX]
    try:
        done = subprocess.run(args, capture_output=True, text=True, timeout=60)
    except (OSError, subprocess.TimeoutExpired):
        return []
    if done.returncode:
        return []
    commits = []
    for chunk in done.stdout.split("\x1e")[1:]:
        head, _, rest = chunk.partition("\x1d")
        sha, parents, date, author, subject, body = (head.split("\x1f", 5) + [""] * 6)[:6]
        fields = rest.lstrip("\0\n").split("\0")
        changes, at = [], 0
        while at < len(fields):
            status = fields[at].strip()
            at += 1
            if not status:
                continue
            if status[0] in "RC" and at + 1 < len(fields):
                changes.append((status[0], fields[at], fields[at + 1]))
                at += 2
            elif at < len(fields):
                changes.append((status[0], None, fields[at]))
                at += 1
        commits.append({"sha": sha, "root": not parents.strip(), "date": date, "author": author, "subject": subject,
                        "body": body, "changes": changes})
    return commits


def _design_history(repo: Path):
    renderer = repo / "tools" / "ambition_sprite2d_renderer"
    if not (renderer / "design_history" / "attribution.py").is_file():
        return None
    if str(renderer) not in sys.path:
        sys.path.insert(0, str(renderer))
    import design_history.attribution as attribution  # noqa: PLC0415
    import design_history.store as store  # noqa: PLC0415

    return attribution, store


def _local_ledger(path: Path) -> dict[str, list[dict]]:
    import json  # noqa: PLC0415

    rows: dict[str, list[dict]] = {}
    try:
        lines = path.read_text().splitlines()
    except OSError:
        return rows
    for line in lines:
        try:
            row = json.loads(line)
        except ValueError:
            continue
        if isinstance(row, dict) and isinstance(row.get("c"), str):
            rows.setdefault(row["c"], []).append(row)
    return rows


def segments(repo: Path, tool: Path) -> list[tuple[str, list[dict]]]:
    """The segments that are present, oldest first, each with its commits."""
    found = []
    modules = _design_history(repo)
    if modules:
        _, store_mod = modules
        store = store_mod.default_store()
        if store.exists():
            for name, ref in STORE_SEGMENTS:
                if store_mod.have_ref(store, ref):
                    # A0 is fetched without file contents: rename detection would
                    # fetch them, so its moves are found as a removal and an addition.
                    found.append((name, _log(store, ref, renames=name != "A0")))
    if (tool / ".git").exists():
        found.append(("R1", _log(tool, "HEAD", renames=True)))
    return found


def collect(repo: Path, tool: Path) -> dict[str, dict]:
    """Each cue id's history: `history` (oldest first), `added_at`,
    `added_exact`, `added_by`, `changed_at` and `changed_by`."""
    found = segments(repo, tool)
    modules = _design_history(repo)
    ledger: dict[str, list[dict]] = {}
    if modules:
        attribution, store_mod = modules
        store = store_mod.default_store()
        if store.exists():
            ledger.update(store_mod.load_ledger(store))
        for path in (tool / ".llm_resource_tally" / "local" / "ledger.jsonl",
                     repo / ".llm_resource_tally" / "local" / "ledger.jsonl"):
            for sha, rows in _local_ledger(path).items():
                ledger.setdefault(sha, []).extend(rows)

    def who(commit: dict) -> tuple[str, str]:
        if not modules:
            return "unknown", "unknown"
        attribution, store_mod = modules
        made = attribution.attribute(store_mod.Commit(commit["sha"], "", commit["date"], commit["author"],
                                                      commit["subject"], commit["body"]), ledger)
        return (", ".join(made.models) if made.models else "unknown"), made.basis

    history: dict[str, list[dict]] = {}
    seq = 0
    for segment, commits in found:
        for commit in commits:
            added = {_cue(new) for status, _, new in commit["changes"] if status in "AC" and _cue(new)}
            removed = {_cue(new) for status, _, new in commit["changes"] if status == "D" and _cue(new)}
            touched: dict[str, str] = {}
            for status, old, new in commit["changes"]:
                cue = _cue(new)
                if not cue:
                    continue
                if status == "R":
                    before = _cue(old or "")
                    if before and before != cue and _archived(before, new):
                        touched[cue] = "archived"
                        continue
                    if before and before != cue:
                        merged = history.get(cue, []) + history.pop(before, [])
                        history[cue] = sorted(merged, key=lambda row: row["seq"])
                    touched[cue] = "moved" if before == cue else "renamed"
                elif status == "D":
                    touched.setdefault(cue, "moved" if cue in added else "removed")
                elif status in "AC":
                    if commit["root"] and (_IMPORT.search(commit["subject"] + "\n" + commit["body"]) or history.get(cue)):
                        touched[cue] = "import"
                    elif cue in removed:
                        touched[cue] = "moved"
                    else:
                        touched[cue] = "added" if not any(e["kind"] in {"added", "import"} for e in history.get(cue, [])) else "revised"
                else:
                    touched.setdefault(cue, "revised")
            # A rework keeps the old version as `archive/<cue>_vN`: the commit
            # that archives it is the new composition's.
            if not commit["root"]:
                for status, _, new in commit["changes"]:
                    found = _VERSION.search("/" + (new or "")) if status in "ACR" else None
                    if found:
                        touched[found.group(1)] = "recomposed"
                # A rework that kept no old version says so in its subject.
                revised = [cue for cue, kind in touched.items() if kind == "revised"]
                if _REWORK.match(commit["subject"]) and len(revised) <= 2:
                    touched.update({cue: "recomposed" for cue in revised})
            for cue, kind in touched.items():
                # An import or a move copies a score: it names no author.
                model, basis = who(commit) if kind not in {"import", "moved", "archived", "removed"} else ("", "")
                seq += 1
                history.setdefault(cue, []).append({"seq": seq, "sha": commit["sha"][:12], "segment": segment,
                                                    "date": commit["date"], "kind": kind, "who": model, "basis": basis,
                                                    "subject": commit["subject"]})
    out = {}
    for cue, rows in history.items():
        # A cue that took another's history (a rename) was added once: the
        # other's own addition is a revision of it.
        origin_seen = False
        for row in rows:
            if row["kind"] in {"added", "import"}:
                if origin_seen and row["kind"] == "added":
                    row["kind"] = "revised"
                origin_seen = True
        made = [r for r in rows if r["kind"] in {"added", "revised", "renamed", "recomposed"}]
        # The segments are read oldest first: an import here means the
        # segment it copies is not in the store.
        origin = next((r for r in rows if r["kind"] in {"added", "import"}), None)
        # The composition the score is now: its newest rework, or its creation.
        composed = next((r for r in reversed(rows) if r["kind"] == "recomposed"), origin)
        clean = lambda row: {k: v for k, v in row.items() if k != "seq"} if row else None  # noqa: E731
        out[cue] = {"history": [clean(row) for row in rows],
                    "origin": clean(origin), "composition": clean(composed),
                    "added_at": origin["date"] if origin else None,
                    "added_exact": bool(origin and origin["kind"] == "added"),
                    "added_by": origin["who"] if origin and origin["kind"] == "added" else None,
                    "changed_at": made[-1]["date"] if made else None,
                    "changed_by": made[-1]["who"] if made else None}
    return out
