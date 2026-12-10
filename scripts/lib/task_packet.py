"""A bounded task packet: who owns a task, where its content and tests are,
and how to verify a change (`python3 scripts/agent_query.py task "<words>"`).

It reads the repository as it is (`git ls-files`, `git grep`), not the
generated index, so a stale or absent `.agent/` cannot hide an owner. It is
a static search: it locates likely owners and says why; it does not prove
that a path runs or that the list is complete. Confirm in source.

Matching is by word, not substring: a query word matches an identifier or
path part when the part is the word or the word plus a short suffix
(`lock` matches `locks`, `locked`; `locked` matches `lock`; neither matches
`blocked`). Common words are dropped.
"""
from __future__ import annotations

import re
import subprocess
import tomllib
from collections import defaultdict
from dataclasses import dataclass, field
from pathlib import Path

STOP = frozenset("""a an the to of and or in on at for from with until into by is it its be that this these when
how what why make makes add adds fix get use uses new do does so as each one all not no can should after before
then than their there them they we our you your i me my via per about over under up down out off""".split())
#: Tracked paths a task packet considers: crates, games, example projects and
#: the docs that describe intent. Generated and vendored trees are left out.
CORPUS = ("crates/", "game/", "examples/", "docs/planning/", "docs/concepts/", "docs/systems/", "docs/recipes/",
          "docs/adr/", "docs/tools/")
SOURCE_SPECS = ["*.rs", "*.ron", "*.rhai", "*.md"]
CONTENT_SUFFIXES = (".ron", ".rhai", ".ldtk", ".yarn", ".json")
DOC_PREFIX = "docs/"
SUFFIXES = ("ing", "ed", "es", "s", "er", "ers", "able")


def variants(word: str) -> set[str]:
    """`word` and its stems: `throws` -> {throws, throw}; `dropped` -> {dropped, drop}."""
    word = word.lower()
    out = {word}
    for suffix in SUFFIXES:
        if word.endswith(suffix) and len(word) - len(suffix) >= 3:
            stem = word[: -len(suffix)]
            out.add(stem)
            if len(stem) >= 4 and stem[-1] == stem[-2]:
                out.add(stem[:-1])
            if suffix in ("ed", "es", "er", "ing"):
                out.add(stem + "e")
    return out


def concepts(query: str) -> list[tuple[str, set[str]]]:
    """The query's content words, each with its variants, in order and without repeats."""
    seen: dict[str, set[str]] = {}
    for word in re.findall(r"[A-Za-z][A-Za-z0-9]+", query):
        low = word.lower()
        if low not in STOP and len(low) > 1 and low not in seen:
            seen[low] = variants(low)
    return list(seen.items())


def parts(text: str) -> list[str]:
    """Identifier and path words: `door_locks.ron` -> [door, locks, ron]; `DoorLock` -> [door, lock]."""
    spaced = re.sub(r"([a-z0-9])([A-Z])", r"\1 \2", text)
    return [p for p in re.split(r"[^A-Za-z0-9]+", spaced.lower()) if p]


def matches(forms: set[str], part: str) -> bool:
    if part in forms:
        return True
    return any(part.startswith(form) and len(part) - len(form) <= 3 and len(form) >= 3 for form in forms)


def matched(query: list[tuple[str, set[str]]], words: list[str]) -> set[str]:
    return {name for name, forms in query if any(matches(forms, word) for word in words)}


@dataclass
class Owner:
    package: str
    directory: str
    score: float = 0.0
    files: list[tuple[float, str, set[str]]] = field(default_factory=list)


def git_lines(root: Path, *args: str) -> list[str]:
    done = subprocess.run(["git", *args], cwd=root, capture_output=True, text=True, errors="replace")
    return [line for line in done.stdout.splitlines() if line]


def members(root: Path) -> dict[str, tuple[str, str]]:
    """Workspace package -> (directory, description)."""
    manifest = tomllib.loads((root / "Cargo.toml").read_text())
    out = {}
    for member in manifest["workspace"]["members"]:
        path = root / member / "Cargo.toml"
        if path.exists():
            package = tomllib.loads(path.read_text()).get("package", {})
            out[package.get("name", member)] = (member, package.get("description", ""))
    return out


def owner_of(path: str, dirs: list[tuple[str, str]]) -> str | None:
    for directory, package in dirs:
        if path.startswith(directory + "/"):
            return package
    return None


def grep_hits(root: Path, query: list[tuple[str, set[str]]]) -> dict[str, set[str]]:
    """Each tracked source that mentions a concept as a whole word (or an identifier part)."""
    hits: dict[str, set[str]] = defaultdict(set)
    for name, forms in query:
        pattern = "|".join(sorted(re.escape(f) for f in forms))
        # An identifier part: preceded and followed by a non-letter, `_`, or a case change.
        regex = rf"(^|[^A-Za-z]|[a-z_])({pattern})([^a-z]|$)"
        for path in git_lines(root, "grep", "-l", "-i", "-E", regex, "--", *SOURCE_SPECS):
            if path.startswith(CORPUS):
                hits[path].add(name)
    return hits


def tests_named(root: Path, query: list[tuple[str, set[str]]], limit: int) -> list[tuple[int, str, str]]:
    """Test functions whose names carry the most concepts."""
    out = []
    lines = git_lines(root, "grep", "-n", "-A2", "-E", r"#\[(tokio::)?test\]", "--", "*.rs")
    for line in lines:
        m = re.match(r"(.+?)-(\d+)-\s*(?:pub )?(?:async )?fn ([a-z0-9_]+)", line)
        if not m:
            continue
        found = matched(query, parts(m.group(3)))
        if len(found) >= max(1, min(2, len(query))):
            out.append((len(found), m.group(3), f"{m.group(1)}:{m.group(2)}"))
    out.sort(key=lambda row: (-row[0], row[1]))
    return out[:limit]


def build(root: Path, query_text: str, limit: int = 5) -> dict:
    query = concepts(query_text)
    if not query:
        return {"query": query_text, "concepts": [], "owners": [], "content": [], "docs": [], "tests": []}
    packages = members(root)
    dirs = sorted(((d, p) for p, (d, _) in packages.items()), key=lambda item: -len(item[0]))
    tracked = [p for p in git_lines(root, "ls-files", "--", *CORPUS)]
    content_hits = grep_hits(root, query)
    need = max(1, len(query) - 1) if len(query) > 2 else len(query)
    owners: dict[str, Owner] = {}
    content: list[tuple[float, str, set[str]]] = []
    docs: list[tuple[float, str, set[str]]] = []
    for path in tracked:
        name_words = parts(Path(path).name)
        dir_words = parts(str(Path(path).parent))
        in_name = matched(query, name_words)
        in_path = in_name | matched(query, dir_words)
        in_text = content_hits.get(path, set())
        found = in_path | in_text
        if len(found) < need:
            continue
        # A long file mentions many words; a word in a short file says more.
        size = (root / path).stat().st_size if (root / path).exists() else 0
        text_weight = min(1.0, 12000 / size) if size else 1.0
        score = 3 * len(in_name) + 1.5 * len(in_path - in_name) + text_weight * len(in_text - in_path)
        if path.startswith(DOC_PREFIX):
            docs.append((score + 2 * len(in_name), path, found))
            continue
        package = owner_of(path, dirs)
        if path.endswith(CONTENT_SUFFIXES):
            content.append((score, path, found))
        if package is None:
            continue
        owner = owners.setdefault(package, Owner(package, packages[package][0]))
        weight = 0.4 if "/tests/" in path or path.endswith(("tests.rs", "_tests.rs")) else 1.0
        owner.files.append((score * weight, path, found))
    for package, owner in owners.items():
        # An owner is as good as its best files, not its file count: a crate
        # the whole game composes mentions every word somewhere.
        owner.files.sort(key=lambda row: (-row[0], row[1]))
        owner.score = sum(score for score, _, _ in owner.files[:3])
        owner.score += 4 * len(matched(query, parts(package.removeprefix("ambition_"))))
        owner.score += 2 * len(matched(query, parts(packages[package][1])))
    ranked = sorted(owners.values(), key=lambda o: (-o.score, o.package))[:limit]
    return {
        "query": query_text,
        "concepts": [name for name, _ in query],
        "owners": [{"package": o.package, "directory": o.directory, "description": packages[o.package][1],
                    "score": round(o.score, 1), "files": [(p, sorted(f)) for _, p, f in o.files[:3]],
                    "matching_files": len(o.files),
                    "modules_map": f"{o.directory}/MODULES.md" if (root / o.directory / "MODULES.md").exists() else None}
                   for o in ranked],
        "content": [(p, sorted(f)) for _, p, f in sorted(content, key=lambda r: (-r[0], r[1]))[:limit]],
        "docs": [(p, sorted(f)) for _, p, f in sorted(docs, key=lambda r: (-r[0], r[1]))[:limit]],
        "tests": [(n, loc) for _, n, loc in tests_named(root, query, limit)],
        "head": (git_lines(root, "rev-parse", "--short", "HEAD") or ["?"])[0],
    }


def render(packet: dict, index_note: str | None) -> str:
    out = [f"Task packet: {packet['query']}"]
    if not packet["concepts"]:
        return "\n".join(out + ["No content words in the query; name the mechanic, content or system."])
    out.append(f"  words: {', '.join(packet['concepts'])}; searched: the tracked tree at {packet['head']} "
               "(a static search: confirm in source)")
    out.append("\nLikely owners")
    if not packet["owners"]:
        out.append("  none: no crate names enough of these words. Try fewer or more specific words.")
    for n, owner in enumerate(packet["owners"], 1):
        about = owner["description"] or "no description"
        about = about if len(about) <= 110 else about[:107].rsplit(" ", 1)[0] + " ..."
        out.append(f"  {n}. {owner['package']} ({owner['directory']}) — {about}")
        out.append(f"     {owner['matching_files']} matching file(s), e.g. "
                   + "; ".join(f"{p.removeprefix(owner['directory'] + '/')} [{', '.join(f)}]" for p, f in owner["files"]))
        tail = f"map: {owner['modules_map']}; " if owner["modules_map"] else ""
        out.append(f"     {tail}check: ./run_tests.sh --local -p {owner['package']}")
    if packet["content"]:
        out.append("\nAuthored content")
        out += [f"  {p} [{', '.join(f)}]" for p, f in packet["content"]]
    if packet["docs"]:
        out.append("\nDocs (intent; source wins for behavior)")
        out += [f"  {p} [{', '.join(f)}]" for p, f in packet["docs"]]
    if packet["tests"]:
        out.append("\nTests that name it")
        out += [f"  {name} — {loc}" for name, loc in packet["tests"]]
    out.append("\nVerify")
    out.append("  between edits: ./run_tests.sh --local  (each changed path's owner check; NOT VERIFIED is not green)")
    out.append("  before a push: ./run_tests.sh --changed, and python3 scripts/required_checks.py")
    out.append("\nExpand")
    out.append("  python3 scripts/agent_query.py crate <owner>   (its packet and modules)")
    out.append(f"  python3 scripts/agent_query.py task --full \"{packet['query']}\"   (the generated index's lists)")
    if index_note:
        out.append(f"  {index_note}")
    return "\n".join(out)
