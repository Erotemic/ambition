"""A bounded task packet: who owns a task, where its content and tests are,
and how to verify a change (`python3 scripts/agent_query.py task "<words>"`).

It reads the repository as it is (`git ls-files`, `git grep`), not the
generated index, so a stale or absent `.agent/` cannot hide an owner. It
searches the tracked and untracked (not ignored) files under `CORPUS`, in the
superproject and in its submodules (`git grep --recurse-submodules` reads a
submodule's tracked files only), and says so in its output. It is a static
search: it locates likely owners and says why; it does not prove that a path
runs or that the list is complete. Confirm in source.

Matching is by word, not substring, in paths and in file text alike: a query
word matches an identifier or path part when the part is the word or the word
plus a short suffix (`lock` matches `locks`, `locked`; `locked` matches `lock`
and `DoorLocked`; neither matches `blocked` or `unlocked`, and `key` does not
match `keyboard`). `git grep` only finds the identifiers that contain a form;
[`matches`] decides each one. Common words are dropped.

It also lists the published operations (authored commands and conditions)
whose id or summary carries the words, read from the reference the assembled
game's own catalogs generate (`docs/sdk/authored-operations.json`, by
`operation_reference`): the id and parameters an author writes, the summary,
whether a command answers at once or later and with which results, and what a
cancellation does. The descriptors found in source are used only to check
that reference: an id published in source and absent from it is reported as
missing coverage, and a missing reference is said, not shown as no
operations. A git search that fails is reported, never read as no match.
Extension request ports (`story_command`, `play_cutscene`) are not listed;
their vocabulary is the operations they carry.
"""
from __future__ import annotations

import json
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


#: Each git search of this build that failed: its command and its error. A
#: failed search is not an empty one (`git grep` exits 1 for no match).
FAILED: list[str] = []


def git_lines(root: Path, *args: str) -> list[str]:
    done = subprocess.run(["git", *args], cwd=root, capture_output=True, text=True, errors="replace")
    if done.returncode not in ((0, 1) if args[:1] == ("grep",) else (0,)):
        FAILED.append(f"git {' '.join(args[:3])} ... exited {done.returncode}: {done.stderr.strip()[:200]}")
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


#: The two searches that cover the corpus: tracked files with the submodules',
#: and the superproject's untracked files (git cannot do both in one search).
SEARCHES = (("--recurse-submodules",), ("--untracked",))


def grep_hits(root: Path, query: list[tuple[str, set[str]]]) -> dict[str, set[str]]:
    """Each source that has a concept as an identifier or word part, by the
    same rule as a path ([`matches`] on [`parts`])."""
    hits: dict[str, set[str]] = defaultdict(set)
    for name, forms in query:
        pattern = "|".join(sorted(re.escape(f) for f in forms))
        # Each identifier that CONTAINS a form; the word rule decides.
        regex = rf"[A-Za-z0-9_]*({pattern})[A-Za-z0-9_]*"
        for search in SEARCHES:
            for line in git_lines(root, "grep", *search, "-o", "-i", "-I", "-E", regex, "--", *SOURCE_SPECS):
                path, _, token = line.partition(":")
                if name not in hits.get(path, ()) and path.startswith(CORPUS) and any(
                        matches(forms, part) for part in parts(token)):
                    hits[path].add(name)
    return hits


def corpus(root: Path) -> tuple[list[str], int, list[str]]:
    """The corpus's paths (tracked, with the submodules', and untracked), how
    many are untracked, and the submodules searched."""
    tracked = git_lines(root, "ls-files", "--recurse-submodules", "--", *CORPUS)
    untracked = git_lines(root, "ls-files", "--others", "--exclude-standard", "--", *CORPUS)
    modules = [line.split()[1] for line in git_lines(root, "submodule", "status") if len(line.split()) > 1]
    return sorted(set(tracked) | set(untracked)), len(untracked), [m for m in modules if m.startswith(CORPUS)]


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


#: A published operation's descriptor: its id, then its summary (a string
#: literal, possibly continued with `\\` at line ends) and its params.
DESCRIPTOR = re.compile(
    r'id:\s*(Command|Condition)Id::new\(\s*([A-Za-z_"][A-Za-z0-9_"]*)\s*,\s*"([a-z0-9_]+)"\s*\),\s*'
    r'summary:\s*"((?:[^"\\]|\\[\s\S])*)",\s*params:\s*&\[([^\]]*)\],?\s*\}(?:,\s*([a-z_][a-z0-9_]*)\s*,)?')


#: The published operations, generated from the assembled game's catalogs.
REFERENCE = "docs/sdk/authored-operations.json"
REGENERATE = "cargo run -p ambition_app_tools --features game --bin operation_reference -- docs/sdk"


def published_in_source(root: Path) -> dict[str, str]:
    """Each operation id a descriptor in source publishes, with where: the
    check on the reference, not the source of truth. Test fixtures are left
    out."""
    found: dict[str, str] = {}
    for path in git_lines(root, "grep", "-l", "-E", r"(Command|Condition)Id::new\(", "--", "*.rs"):
        if "/tests/" in path or path.endswith(("tests.rs", "_tests.rs")) or not path.startswith(CORPUS):
            continue
        text = (root / path).read_text(errors="replace")
        consts = dict(re.findall(r'const ([A-Z_]+): &(?:\'static )?str = "([a-z0-9_]+)";', text))
        for m in DESCRIPTOR.finditer(text):
            _, domain, name = m.groups()[:3]
            domain = domain.strip('"') if domain.startswith('"') else consts.get(domain, domain.lower())
            found[f"{domain}.{name}"] = f"{path}:{text.count(chr(10), 0, m.start()) + 1}"
    return found


def source_digest(data: bytes) -> str:
    """The 64-bit FNV-1a digest the reference records for each publishing
    file (`ambition_app::operation_reference::source_digest`)."""
    value = 0xCBF29CE484222325
    for byte in data:
        value = ((value ^ byte) * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    return f"{value:016x}"


def changed_sources(root: Path, reference: dict) -> list[str] | None:
    """The publishing files whose content differs from when the reference
    was generated (or that are gone): the reference may be stale for their
    operations. `None` when the reference records no digests."""
    sources = reference.get("sources")
    if sources is None:
        return None
    changed = []
    for path, digest in sorted(sources.items()):
        file = root / path
        if not file.is_file() or digest != source_digest(file.read_bytes()):
            changed.append(path)
    return changed


def operations(root: Path, query: list[tuple[str, set[str]]], limit: int) -> dict:
    """The published commands and conditions whose id or summary carries the
    most concepts, from the generated reference: the contract an author calls
    (`actor.walk_to <character> <place> <brain>`), where it is published, when
    it answers and with what, and what a cancellation does. With it, what
    the reference does not cover: ids published in source and absent from it,
    or the reference itself missing; and the publishing files changed since
    it was generated (`changed`), whose operations it may describe as they
    were."""
    source = published_in_source(root)
    path = root / REFERENCE
    if not path.exists():
        return {"rows": [], "missing": sorted(source), "reference": None}
    reference = json.loads(path.read_text())
    found = []
    for op in reference["operations"]:
        words = parts(op["id"]) + parts(op["summary"])
        hit = matched(query, words)
        if not hit:
            continue
        in_id = matched(query, parts(op["id"]))
        found.append({**op, "params": [param["name"] for param in op["params"]],
                      "at": source.get(op["id"]) or op.get("published_at"),
                      "score": 2 * len(in_id) + len(hit)})
    found.sort(key=lambda row: (-row["score"], row["id"]))
    listed = {op["id"] for op in reference["operations"]}
    return {"rows": found[:limit], "missing": sorted(set(source) - listed), "reference": REFERENCE,
            "changed": changed_sources(root, reference)}


def build(root: Path, query_text: str, limit: int = 5) -> dict:
    query = concepts(query_text)
    FAILED.clear()
    if not query:
        return {"query": query_text, "concepts": [], "owners": [], "content": [], "docs": [], "tests": [], "operations": {"rows": [], "missing": [], "reference": REFERENCE, "changed": []},
                "searched": {"paths": 0, "untracked": 0, "submodules": [], "under": list(CORPUS)}}
    packages = members(root)
    dirs = sorted(((d, p) for p, (d, _) in packages.items()), key=lambda item: -len(item[0]))
    tracked, untracked, modules = corpus(root)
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
        "operations": operations(root, query, limit),
        "head": (git_lines(root, "rev-parse", "--short", "HEAD") or ["?"])[0],
        "searched": {"paths": len(tracked), "untracked": untracked, "submodules": modules, "under": list(CORPUS),
                     "failed": list(FAILED)},
    }


def render(packet: dict, index_note: str | None) -> str:
    out = [f"Task packet: {packet['query']}"]
    if not packet["concepts"]:
        return "\n".join(out + ["No content words in the query; name the mechanic, content or system."])
    searched = packet["searched"]
    out.append(f"  words: {', '.join(packet['concepts'])}; a static search: confirm in source")
    out.append(f"  searched: {searched['paths']} files at {packet['head']} ({searched['untracked']} untracked), "
               f"under {' '.join(searched['under'])}, with submodule(s) {', '.join(searched['submodules']) or 'none'}; "
               "not searched: ignored files, scripts/, tools/ and vendored trees")
    for failure in searched.get("failed", []):
        out.append(f"  ⛔ A SEARCH FAILED, so a list below can be short: {failure}")
    ops = packet["operations"]
    if ops["reference"] is None:
        out.append(f"\nOperations: ⛔ the reference {REFERENCE} is missing, so none are listed "
                   f"({len(ops['missing'])} are published in source); generate it: {REGENERATE}")
    elif ops["rows"] or ops["missing"] or ops.get("changed"):
        out.append(f"\nOperations an author calls (from {ops['reference']}, generated from the published catalogs)")
        for op in ops["rows"]:
            where = f" — {op['at']}" if op["at"] else ""
            out.append(f"  {op['kind']} {op['id']} <{'> <'.join(op['params'])}>{where}")
            summary = op["summary"] if len(op["summary"]) <= 150 else op["summary"][:147].rsplit(" ", 1)[0] + " ..."
            out.append(f"     {summary}")
            if op["kind"] == "command":
                codes = ", ".join(outcome["code"] for outcome in op.get("outcomes", []))
                answers = f"answers later: {codes}" if op.get("answers") == "later" else "answers at once"
                out.append(f"     {answers}; cancel: {op.get('cancel')}")
        if ops["missing"]:
            shown = ", ".join(ops["missing"][:6]) + (" ..." if len(ops["missing"]) > 6 else "")
            out.append(f"  ⛔ {len(ops['missing'])} id(s) published in source are not in the reference, so a match "
                       f"can be missing above: {shown}; regenerate: {REGENERATE}")
        changed = ops.get("changed")
        if changed is None:
            out.append(f"  ⚠ the reference records no digests of its publishing files, so whether it is current "
                       f"is unknown; regenerate: {REGENERATE}")
        elif changed:
            shown = ", ".join(changed[:4]) + (" ..." if len(changed) > 4 else "")
            out.append(f"  ⚠ {len(changed)} publishing file(s) changed since the reference was generated, so their "
                       f"operations may be stale above: {shown}. The app test `the_operation_reference_is_current` "
                       f"decides; regenerate: {REGENERATE}")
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
