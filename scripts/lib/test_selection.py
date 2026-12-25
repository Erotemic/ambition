"""Which tests a change selects, and why.

The routine check of a change (`./run_tests.sh --changed`) runs what this
module selects; `scripts/select_tests.py` prints the selection with a reason
for each part. The comprehensive run (`./run_tests.sh`) runs everything.

The selection is read from the repository, not from lists of paths kept by
hand:

- **The crate graph.** A change to a workspace member selects that member and
  every member that depends on it, directly or not (the manifests' normal,
  dev and build dependencies). Each selected member's unit tests run, and its
  integration test binaries except `app_it`.
- **`app_it` by what each module names.** `app_it` holds the app's
  integration tests, one module per file, and every module depends on the
  whole game, so the crate graph cannot divide it. A module is selected when
  its source names a changed crate: directly (`ambition_combat::...`),
  through an umbrella's alias (`ambition_platformer2d::combat::...`) or one
  of its curated modules (`ambition_platformer2d::world::rooms` is the
  crate the module's `pub use` takes `rooms` from), or through a crate that
  re-exports the changed one (`pub use ambition_x`). A changed test file
  selects its own module.
- **`app_it` by the content a change touches.** A module is selected when
  one of its string literals (an id, a line of dialogue) is in a line the
  change adds or removes in a data file (not `.rs`). Content data reaches a test through the running
  game, not through a crate name in its source. A hypothetical change
  (`select_tests.py --paths`) has no lines and skips this rule.
- **A smoke set of `app_it`.** The modules whose tests are cheap (a mean of
  `SMOKE_SECONDS` or less in the newest full row of the test-cost ledger) run
  whenever `app_it` runs at all. They give breadth for about three minutes.
- **Conservative where the graph says nothing.** A change to the workspace
  manifest or lock, to the app's own crate (`ambition_app`, whose tests are
  `app_it`), to `app_it`'s shared helpers (`tests/common`), or to a path no
  rule knows selects everything. A module the ledger has never timed is
  treated as cheap: it is new, and a new test runs.

What the selection does not see: a behaviour reached through the running app
without a name in the test's source. A change to a crate that `app_it`'s
whole composition uses can redden a module that never names it; that is what
the comprehensive run, at a handoff or a milestone, is for.
"""
from __future__ import annotations

import os
import re
import subprocess
import tomllib
from dataclasses import dataclass, field
from pathlib import Path

import test_cost

#: A module of `app_it` whose tests average this many seconds or fewer (in the
#: newest full row of the ledger, six threads) is in the smoke set.
SMOKE_SECONDS = 10.0
APP_PACKAGE = "ambition_app"
APP_TESTS = "game/ambition_app/tests"
LEDGER = "dev/ambition_dev_measurements/test_cost.jsonl"
#: `app_it`'s module of `#[ignore]`d checks, run by hand or by a measure script.
DEV_CHECKS = "dev_checks"
#: Facades that re-export most of the engine under module names. A test names
#: them on nearly every line, so naming one says nothing; their aliases are
#: resolved to the crate behind them.
UMBRELLAS = ("ambition_platformer2d", "ambition_app")
#: Paths that no crate compiles and no test reads.
PROSE = (".md", ".png", ".svg", ".jpg", ".txt")
#: The repo tooling job runs `scripts/tests`, which reads these; no crate
#: builds from them (the crates under `dev/` are outside the workspace).
TOOLING_PREFIXES = ("scripts/", "dev/", ".agent/", ".llm_resource_tally/")
#: A developer tool with a test job of its own in `run_tests.py`'s detached
#: tools lane, by its directory. A change inside it runs that job and the repo
#: tooling job (two repo guards import the LDtk tool); no crate compiles it.
TOOL_JOBS = {
    "tools/ambition_ldtk_tools/": "ldtk authoring tool tests",
    "tools/ecs_architecture_browser/": "ECS architecture browser tests",
    "tools/ambition_moveset_inspector/": "moveset inspection tool tests",
    "tools/ambition_editor/": "Ambition Editor tests",
}
#: Paths that change what every crate is built from, or which submodule commit.
EVERYTHING_PATHS = ("Cargo.toml", "Cargo.lock", "rust-toolchain.toml", ".cargo/config.toml", ".gitmodules")


@dataclass
class Selection:
    """What a change selects. Each part carries the reasons it was chosen."""

    everything: str | None = None
    packages: dict[str, list[str]] = field(default_factory=dict)
    app_modules: dict[str, list[str]] = field(default_factory=dict)
    tooling: list[str] = field(default_factory=list)
    #: The detached tools' test jobs, by job name (`TOOL_JOBS`).
    tools: dict[str, list[str]] = field(default_factory=dict)
    unclaimed: list[str] = field(default_factory=list)

    def add_package(self, package: str, reason: str) -> None:
        self.packages.setdefault(package, []).append(reason)

    def add_module(self, module: str, reason: str) -> None:
        self.app_modules.setdefault(module, []).append(reason)


@dataclass
class Workspace:
    root: Path
    #: package name -> member directory (relative)
    members: dict[str, str]
    #: package name -> the workspace packages it depends on
    deps: dict[str, set[str]]
    #: package name -> the workspace packages it re-exports (`pub use`)
    reexports: dict[str, set[str]]
    #: (umbrella, module) -> the packages the module stands for: one for
    #: `pub use x as module`, each package a curated `pub mod module { ... }`
    #: re-exports from
    aliases: dict[tuple[str, str], set[str]]
    #: Each tracked symlink and the path it points to, both relative to the root:
    #: how a crate reads a submodule (`game/ambition_content/assets/worlds/*.ldtk`).
    links: list[tuple[str, str]] = field(default_factory=list)
    #: (umbrella, curated module) -> each name the module exports -> its package
    #: (`*` for a glob): `world::rooms` is `ambition_platformer2d_world` while
    #: `world::GatePass` is the shared tangle's.
    curated: dict[tuple[str, str], dict[str, set[str]]] = field(default_factory=dict)

    def readers_of(self, path: str) -> dict[str, str]:
        """The crates that read `path` through a symlink in their directory, each with the link."""
        out = {}
        for link, target in self.links:
            if target == path or target.startswith(path + "/") or path.startswith(target + "/"):
                package = self.package_of(link)
                if package:
                    out.setdefault(package, link)
        return out

    def package_of(self, path: str) -> str | None:
        best = None
        for package, directory in self.members.items():
            if path == directory or path.startswith(directory + "/"):
                if best is None or len(directory) > len(self.members[best]):
                    best = package
        return best

    def dependents(self, package: str) -> set[str]:
        """`package` and every member that depends on it, directly or not."""
        reverse: dict[str, set[str]] = {}
        for member, deps in self.deps.items():
            for dep in deps:
                reverse.setdefault(dep, set()).add(member)
        seen = {package}
        frontier = [package]
        while frontier:
            for user in reverse.get(frontier.pop(), ()):
                if user not in seen:
                    seen.add(user)
                    frontier.append(user)
        return seen

    def exported_by(self, package: str) -> set[str]:
        """`package` and every crate whose public surface re-exports it, directly or not."""
        reverse: dict[str, set[str]] = {}
        for member, exported in self.reexports.items():
            for dep in exported:
                reverse.setdefault(dep, set()).add(member)
        seen = {package}
        frontier = [package]
        while frontier:
            for facade in reverse.get(frontier.pop(), ()):
                if facade not in seen:
                    seen.add(facade)
                    frontier.append(facade)
        return seen


def load_workspace(root: Path) -> Workspace:
    manifest = tomllib.loads((root / "Cargo.toml").read_text())
    members: dict[str, str] = {}
    for member in manifest["workspace"]["members"]:
        path = root / member / "Cargo.toml"
        if path.exists():
            members[tomllib.loads(path.read_text())["package"]["name"]] = member
    deps: dict[str, set[str]] = {}
    for package, directory in members.items():
        data = tomllib.loads((root / directory / "Cargo.toml").read_text())
        tables = [data.get(k, {}) for k in ("dependencies", "dev-dependencies", "build-dependencies")]
        for target in data.get("target", {}).values():
            tables += [target.get(k, {}) for k in ("dependencies", "dev-dependencies", "build-dependencies")]
        names = set()
        for table in tables:
            for key, spec in table.items():
                name = spec.get("package", key) if isinstance(spec, dict) else key
                if name in members:
                    names.add(name)
        deps[package] = names
    reexports: dict[str, set[str]] = {}
    aliases: dict[tuple[str, str], set[str]] = {}
    curated: dict[tuple[str, str], dict[str, set[str]]] = {}
    for package, directory in members.items():
        exported = set()
        for source in (root / directory / "src").rglob("*.rs") if (root / directory / "src").exists() else ():
            text = source.read_text(errors="replace")
            for match in re.finditer(r"\bpub use ([a-z][a-z0-9_]*)\b", text):
                if match.group(1) in members and match.group(1) != package:
                    exported.add(match.group(1))
            if package in UMBRELLAS and source.name == "lib.rs":
                # Only the root's own items: an alias inside a module
                # (`extension::world`) is not the root's `world`.
                for match in re.finditer(r"^pub use ([a-z][a-z0-9_]*) as ([a-z][a-z0-9_]*);", text, re.M):
                    if match.group(1) in members:
                        aliases[(package, match.group(2))] = {match.group(1)}
                for match in re.finditer(r"^pub mod ([a-z][a-z0-9_]*) \{", text, re.M):
                    items = curated_exports(_braced(text, match.end() - 1), members)
                    if items:
                        curated[(package, match.group(1))] = items
                        aliases[(package, match.group(1))] = set().union(*items.values())
        reexports[package] = exported
    staged = subprocess.run(["git", "ls-files", "-s"], cwd=root, capture_output=True, text=True).stdout
    links = []
    for line in staged.splitlines():
        mode, _, rest = line.partition(" ")
        link = rest.split("\t", 1)[-1]
        if mode == "120000" and (root / link).is_symlink():
            target = os.path.normpath(os.path.join(os.path.dirname(link), os.readlink(root / link)))
            links.append((link, target))
    return Workspace(root, members, deps, reexports, aliases, links, curated)


def _braced(text: str, start: int) -> str:
    """The text inside the braces that open at `text[start]`."""
    depth = 0
    for end in range(start, len(text)):
        depth += {"{": 1, "}": -1}.get(text[end], 0)
        if depth == 0:
            return text[start + 1:end]
    return text[start + 1:]


def _top_level(text: str) -> list[str]:
    """`text` split at its commas outside braces."""
    parts, depth, start = [], 0, 0
    for i, char in enumerate(text):
        depth += {"{": 1, "}": -1}.get(char, 0)
        if char == "," and depth == 0:
            parts.append(text[start:i])
            start = i + 1
    parts.append(text[start:])
    return [part.strip() for part in parts if part.strip()]


def use_paths(tree: str) -> list[tuple[list[str], str | None]]:
    """Each path a use tree names, with its `as` name: `a::{b::C, d as e}` is
    `([a, b, C], None)` and `([a, d], e)`. `self` in a group is the group's path."""
    tree = re.sub(r"\s+", " ", tree).strip()
    brace = tree.find("{")
    if brace < 0:
        path, _, alias = tree.partition(" as ")
        return [([s for s in path.strip().split("::") if s], alias.strip() or None)]
    prefix = [s for s in tree[:brace].split("::") if s.strip()]
    out = []
    for part in _top_level(_braced(tree, brace)):
        for path, alias in use_paths(part):
            out.append((prefix + [s for s in path if s != "self"], alias))
    return out


def curated_exports(body: str, members: dict[str, str]) -> dict[str, set[str]]:
    """What a curated module's `pub use` lines export, by the name a caller
    writes after the module: each name and the package it comes from (`*` for
    a glob). Lines from outside the workspace (`bevy`) export nothing here."""
    items: dict[str, set[str]] = {}
    for statement in re.findall(r"\bpub use ([^;]+);", body):
        for path, alias in use_paths(statement):
            if not path or path[0] not in members:
                continue
            items.setdefault(alias or path[-1], set()).add(path[0])
    return items


def app_module_of(path: str) -> str | None:
    """The `app_it` module a test path is, or None. `dev_checks/x.rs` is `dev_checks`."""
    if not path.startswith(APP_TESTS + "/") or not path.endswith(".rs"):
        return None
    rest = path[len(APP_TESTS) + 1:]
    return rest.split("/", 1)[0].removesuffix(".rs")


def app_modules(root: Path) -> dict[str, str]:
    """Each `app_it` module and its source (a `dev_checks/` file joins its module)."""
    tests = root / APP_TESTS
    out: dict[str, str] = {}
    for path in sorted(tests.rglob("*.rs")):
        module = app_module_of(str(path.relative_to(root)))
        if module in (None, "app_it", "common"):
            continue
        out[module] = out.get(module, "") + path.read_text(errors="replace")
    return out


def names_in(source: str, workspace: Workspace) -> set[str]:
    """The workspace crates a test's source names, with the umbrellas' aliases
    and curated modules resolved."""
    named = set()
    paths = [path.split("::") for path in re.findall(r"\b[a-z][a-z0-9_]*(?:::[A-Za-z_][A-Za-z0-9_]*)+", source)]
    # `use ambition_platformer2d::{combat::X, world::rooms}`: each path of the group.
    for match in re.finditer(r"\b([a-z][a-z0-9_]*(?:::[A-Za-z_][A-Za-z0-9_]*)*)::\{", source):
        paths += [path for path, _ in use_paths(match.group(0) + _braced(source, match.end() - 1) + "}")]
    for path in paths:
        crate = path[0]
        if crate in UMBRELLAS and len(path) > 1:
            items = workspace.curated.get((crate, path[1]))
            if items is not None and len(path) > 2 and (path[2] in items or "*" in items):
                named |= items.get(path[2], items.get("*", set()))
            else:
                named |= workspace.aliases.get((crate, path[1]), set())
        elif crate in workspace.members and crate not in UMBRELLAS:
            named.add(crate)
    return named


def smoke_modules(root: Path, modules: dict[str, str], ledger: Path) -> dict[str, str]:
    """The cheap modules of `app_it`, each with its reason."""
    row = test_cost.last_full_row(ledger)
    app = next((b for b in row["binaries"] if b["binary"] == f"{APP_PACKAGE}::app_it"), None) if row else None
    timed: dict[str, list] = app.get("modules", {}) if app else {}
    out = {}
    for module in modules:
        if module == DEV_CHECKS:
            continue
        if module not in timed:
            out[module] = "smoke set: not timed yet (a new module runs)"
        else:
            count, seconds = timed[module]
            if count and seconds / count <= SMOKE_SECONDS:
                out[module] = f"smoke set: {seconds / count:.1f} s a test"
    return out


def everything_selection(root: Path, selection: Selection) -> Selection:
    """`selection` widened to every workspace member and every `app_it`
    module, keeping why it selects everything: the routine lane of a change
    that no narrower rule places."""
    widened = Selection(everything=selection.everything, tooling=list(selection.tooling),
                        tools=dict(selection.tools), unclaimed=list(selection.unclaimed))
    for package in load_workspace(root).members:
        widened.add_package(package, f"everything: {selection.everything}")
    for module in app_modules(root):
        if module != DEV_CHECKS:
            widened.add_module(module, f"everything: {selection.everything}")
    return widened


def estimate(root: Path, selection: Selection, skip: set[tuple[str, str]] = frozenset(),
             ledger: Path | None = None) -> float | None:
    """The test time the selection would take, in seconds summed over tests, from the
    newest full row of the ledger; None without a row. A run with six threads takes
    about a sixth of it."""
    row = test_cost.last_full_row(ledger or root / LEDGER)
    if row is None:
        return None
    app_it = f"{APP_PACKAGE}::app_it"
    total = 0.0
    for binary in row["binaries"]:
        name = binary["binary"]
        skipped = {test: t for test, t in binary.get("slow", {}).items() if (name, test) in skip}
        if selection.everything:
            total += binary["seconds"] - sum(skipped.values())
        elif name == app_it:
            for module, (_count, seconds) in binary.get("modules", {}).items():
                if module in selection.app_modules:
                    total += seconds - sum(t for test, t in skipped.items() if test.startswith(module + "::"))
        elif name.split("::", 1)[0] in selection.packages:
            total += binary["seconds"] - sum(skipped.values())
    return total


def literal_readers(root: Path, path: str) -> list[str]:
    """The tracked Rust files with a string literal that holds `path` or one of its
    ancestors of two parts or more (`"../../tools/ambition_sfx_renderer/sounds"`).
    A mention in a comment is not a read, and has no quote before it."""
    parts = path.split("/")
    needles = ["/".join(parts[:n]) for n in range(len(parts), 1, -1)]
    if not needles:
        return []
    found = subprocess.run(["git", "grep", "-n", "-F", *[arg for n in needles for arg in ("-e", n)], "--", "*.rs"],
                           cwd=root, capture_output=True, text=True).stdout
    literal = re.compile(r'"[^"\n]*(?:' + "|".join(re.escape(n) for n in needles) + r')(?:/|")')
    return sorted({line.split(":", 1)[0] for line in found.splitlines() if literal.search(line.split(":", 2)[-1])})


def read_from_outside(path: str, workspace: Workspace, selection: Selection, changed: set[str]) -> bool:
    """Select what reads `path`, a path in no crate (a submodule, a tool): the crates
    with a symlink into it, and the crates and app_it modules with a string literal
    that names it. False when nothing is known to read it."""
    readers = {reader: f"read through {link}" for reader, link in workspace.readers_of(path).items()}
    found = bool(readers)
    for source in literal_readers(workspace.root, path):
        module = app_module_of(source)
        if module == "common":
            selection.everything = f"{path}: named in {source}, a helper every app_it module can use"
        elif module and module != "app_it":
            selection.add_package(APP_PACKAGE, f"{path}: named in {source}")
            selection.add_module(module, f"{path}: named in a string in its source")
        elif workspace.package_of(source) == APP_PACKAGE:
            selection.everything = f"{path}: named in {source}, the app crate"
        elif (reader := workspace.package_of(source)) is None:
            continue
        elif source.startswith(workspace.members[reader] + "/tests/"):
            # The crate's own test reads it; no dependent runs that test.
            selection.add_package(reader, f"{path}: named in a string in {source}")
        else:
            readers.setdefault(reader, f"named in a string in {source}")
        found = True
    for reader, how in sorted(readers.items()):
        changed.add(reader)
        selection.add_package(reader, f"{path}: {how}")
    return found


def changed_paths(root: Path, base: str) -> list[str]:
    """What the checkout adds since it left `base`: the commits (`base...HEAD`),
    the staged and unstaged edits, and new files.

    A submodule counts when its checkout moves off its pin, not when files
    inside it are edited: every run appends its costs to
    `dev/ambition_dev_measurements`, so counting that made each routine run
    after the first pay for the repo tooling job."""
    def git(*args: str) -> set[str]:
        out = subprocess.run(["git", *args], cwd=root, capture_output=True, text=True, check=True).stdout
        return {line for line in out.splitlines() if line}
    return sorted(git("diff", "--name-only", f"{base}...HEAD")
                  | git("diff", "--name-only", "--ignore-submodules=dirty", "HEAD")
                  | git("ls-files", "--others", "--exclude-standard"))


def changed_lines(root: Path, base: str, paths: list[str]) -> dict[str, str]:
    """The lines each path adds or removes since the checkout left `base`
    (committed or not), and the whole text of a new file."""
    fork = subprocess.run(["git", "merge-base", base, "HEAD"], cwd=root, capture_output=True, text=True,
                          check=True).stdout.strip()
    out: dict[str, str] = {}
    for path in paths:
        diff = subprocess.run(["git", "diff", "--no-color", "--unified=0", fork, "--", path], cwd=root,
                              capture_output=True, text=True).stdout
        lines = [line[1:] for line in diff.splitlines()
                 if line[:1] in "+-" and not line.startswith(("+++", "---"))]
        if not diff and (root / path).is_file():
            lines = (root / path).read_text(errors="replace").splitlines()
        out[path] = "\n".join(lines)
    return out


#: A string literal this long or longer in a test can name content: an id, a
#: line of dialogue. A shorter one (`"npc"`, `"true"`) matches too much.
LITERAL_CHARS = 6


def literals_in(source: str) -> set[str]:
    """The plain string literals of a test's source that are long enough to name content."""
    return {text for text in re.findall(r'"((?:[^"\\\n]|\\.)*)"', source)
            if len(text) >= LITERAL_CHARS and "\\" not in text and "{" not in text}


def select(root: Path, paths: list[str], ledger: Path | None = None,
           changes: dict[str, str] | None = None) -> Selection:
    """`changes` is each path's changed lines (`changed_lines`). A changed line
    that holds a module's string literal selects that module: content data
    (a room, a scene, a line of dialogue) reaches a test through the running
    game, not through a crate name in the test's source."""
    workspace = load_workspace(root)
    selection = Selection()
    changed_packages: set[str] = set()
    content: dict[str, str] = {}
    for path in paths:
        if path.endswith(PROSE):
            if path.endswith(".md"):
                selection.tooling.append(f"{path}: prose that the repo tooling job reads")
            continue
        if path.startswith(TOOLING_PREFIXES):
            selection.tooling.append(f"{path}: read by the repo tooling job")
            continue
        if path in EVERYTHING_PATHS:
            selection.everything = f"{path}: what every crate is built from"
            continue
        if "/" not in path and not (root / path).is_dir():
            selection.tooling.append(f"{path}: a file at the root that no crate builds from")
            continue
        module = app_module_of(path)
        if module == "common":
            selection.everything = f"{path}: a helper every app_it module can use"
            continue
        if module and module != "app_it":
            selection.add_package(APP_PACKAGE, f"{path}: its own test")
            selection.add_module(module, f"{path}: its own source")
            continue
        package = workspace.package_of(path)
        if package is None:
            read = read_from_outside(path, workspace, selection, changed_packages)
            tool = next((job for prefix, job in TOOL_JOBS.items() if path.startswith(prefix)), None)
            if tool is not None:
                selection.tools.setdefault(tool, []).append(f"{path}: the tool's own source")
                selection.tooling.append(f"{path}: a repo guard may import the tool")
            elif not read:
                selection.unclaimed.append(path)
            continue
        if package == APP_PACKAGE and module is None:
            selection.everything = f"{path}: the app crate that every app_it module composes"
            continue
        changed_packages.add(package)
        # Data, not code: a Rust line holds the crate names and words a
        # test's literals share with all code (`"ambition"`).
        if changes and changes.get(path) and not path.endswith(".rs"):
            content[path] = changes[path]
    for package in sorted(changed_packages):
        for dependent in sorted(workspace.dependents(package)):
            selection.add_package(dependent, f"depends on {package}" if dependent != package else "changed")
    if selection.unclaimed and selection.everything is None:
        selection.everything = f"{selection.unclaimed[0]}: a path no rule knows"
    if APP_PACKAGE in selection.packages and selection.everything is None:
        modules = app_modules(root)
        for module, source in modules.items():
            if module == DEV_CHECKS:
                continue  # ignored tests: a routine run would select them and run none
            named = names_in(source, workspace)
            for package in sorted(changed_packages):
                via = sorted(c for c in named if c in workspace.exported_by(package))
                if via:
                    how = package if via == [package] else f"{package} (through {', '.join(via)})"
                    selection.add_module(module, f"names {how}")
            literals = literals_in(source) if content else set()
            for path, text in content.items():
                found = sorted(literal for literal in literals if literal in text)
                if found:
                    selection.add_module(module, f'its "{found[0]}" is in the change to {path}')
        for module, reason in smoke_modules(root, modules, ledger or root / LEDGER).items():
            selection.add_module(module, reason)
    return selection
