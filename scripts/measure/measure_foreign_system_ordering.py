#!/usr/bin/env python3
"""Cross-crate schedule ordering that names a foreign SYSTEM instead of a phase.

⭐⭐ THE PREREQUISITE THIS MEASURES, in the architecture program's own words:
*"Every load-bearing cross-capability ordering relationship must be expressible
using public phase/set vocabulary rather than foreign system identities."* A
capability that says `my_system.before(other_crate::their_system)` has taken
private ordering authority over a domain it does not own, and moving the two into
separately composable crates does not make them separately composable — the edge
is in the code, not in the packaging.

⛔ ORDERING AGAINST A **SET** IS THE GOOD FORM AND IS NOT COUNTED.
`.before(CombatSet::Resolve)` is a capability installing itself into published
phase vocabulary, which is exactly the shape this prerequisite wants. The
discriminator is the final path segment: a set or variant is `CamelCase`, a
system function is `snake_case`.

⛔⛔ AND BEING THE RUNTIME IS NOT AN EXEMPTION — my first version made it one and
the architecture note's OWN example is the case it excused. The runtime owns
phases and the order of phases; it does not own the pairwise order of two
capabilities' private systems. The named poison is
`ambition_mount::enforce_mount_rider_link` chained with
`actor_monolith::rebuild_dismounted_rider_brains`, and the crate writing that
chain is `ambition_platformer2d_runtime` — a composition layer. ⇒ Writer is
reported as INFORMATION, never as a reason to drop a row.

⭐ THAT NAMED EXAMPLE IS REPAIRED AS OF 2026-09-06 — do not go looking for it.
`ambition_mount` ships `MountPlugin` + `install_mount_simulation_systems`, the
runtime composes the plugin and names a PHASE, and the rebuild orders itself
`.after(MountRiderLinkEnforced)` — a published set, not a foreign function. It
is kept in this docstring because it is what the measure was BUILT to see, and
a reader who cannot find it should conclude the tree improved, not that the
instrument is describing a different repository.

⚠ AND `.before(...)` / `.after(...)` IS NOT THE ONLY SPELLING. That same example
is a CHAINED TUPLE, so a regex over `.before(` misses it entirely — the first
version of this script scored the architecture note's own example as absent. The
population is therefore every foreign system NAMED ANYWHERE INSIDE an
`add_systems(...)` call: installing another crate's system is the same authority
question as ordering it (*"who installs it? its own plugin/composition unit"*).

Two `.before`/`.after` forms are not this defect and are not counted as ordering:
the crate installs that system into a schedule itself (the INSTALL row says so,
and a set would not remove the name), and `Type::of(..)`, which returns a set.

    python3 scripts/measure/measure_foreign_system_ordering.py
    python3 scripts/measure/measure_foreign_system_ordering.py --all   # include intra-crate
"""

from __future__ import annotations

import argparse
import pathlib
import re
import sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "lib"))
from rust_source import rust_files  # noqa: E402
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "lib"))
from repo_walk import files_under  # noqa: E402

REPO = pathlib.Path(__file__).resolve().parent.parent.parent
ROOTS = ("crates", "game", "tools")

ADD_SYSTEMS = re.compile(r"\badd_systems\s*\(")
PATH = re.compile(r"\b([a-z_][A-Za-z_0-9]*(?:::[A-Za-z_0-9]+)+)")


# ⛔⛔ **A BARE IMPORTED NAME IS THE SAME EDGE, AND [`PATH`] CANNOT SEE IT.**
# That pattern requires at least one `::`, so `.after(camera_follow)` — the name
# brought in by `use ambition_platformer2d::render::rendering::camera_follow` at
# the top of the file — scored as nothing at all, while the identical edge
# written `.after(ambition_platformer2d::render::rendering::camera_follow)` three
# files over scored as a violation. The census was reporting an IMPORT STYLE.
#
# ⭐ Measured 2026-09-10, the day this was added: the capability ceiling had been
# driven to 0 and then broken by `moveset_render.rs`, which wrote the QUALIFIED
# form of two edges `capture_scene.rs` had been writing bare all along. The zero
# was a spelling, not an absence — so the count RISES here, on purpose, and the
# ceiling becomes a decision about the architecture instead of about a regex.
#
# ⇒ Each file's `use` tree is resolved and every bare occurrence inside an
# `add_systems(...)` body is rewritten to the full path BEFORE any of the
# matching below runs. One substitution, so `.before`/`.after`, `.chain()` spans
# and plain installation all see the same names.
#
# ⚠ A LOCAL BINDING THAT SHADOWS AN IMPORT would be rewritten too. Rust allows
# it; nothing in this tree does it inside an `add_systems` body, and the
# alternative — name resolution — is a compiler, not a census.
USE_STMT = re.compile(r"^[ \t]*(?:pub(?:\([^)]*\))?\s+)?use\s+", re.MULTILINE)
BARE_IDENT = re.compile(r"(?<![:\w.])([a-z_][A-Za-z_0-9]*)(?![\w:])")


def _split_top(text: str) -> list[str]:
    """Split on commas that are not inside a `{ ... }` group."""
    parts, depth, start = [], 0, 0
    for i, ch in enumerate(text):
        if ch == "{":
            depth += 1
        elif ch == "}":
            depth -= 1
        elif ch == "," and depth == 0:
            parts.append(text[start:i])
            start = i + 1
    parts.append(text[start:])
    return [p for p in (p.strip() for p in parts) if p]


def _expand_use(tree: str, prefix: str, out: dict[str, str]) -> None:
    tree = tree.strip()
    if not tree:
        return
    if tree.endswith("}"):
        head, _, rest = tree.partition("{")
        base = prefix + head.strip()
        for part in _split_top(rest[: rest.rfind("}")]):
            _expand_use(part, base, out)
        return
    full = (prefix + tree).strip()
    if " as " in full:
        path, _, alias = full.rpartition(" as ")
        alias = alias.strip()
        if alias != "_":
            out[alias] = path.strip()
        return
    leaf = full.split("::")[-1].strip()
    if leaf == "*":
        return
    if leaf == "self":
        parent = full.rsplit("::", 1)[0]
        out[parent.split("::")[-1]] = parent
        return
    out[leaf] = full


def use_map(text: str) -> dict[str, str]:
    """Local name -> full path, for every `use` item in one file."""
    out: dict[str, str] = {}
    for match in USE_STMT.finditer(text):
        depth, j = 0, match.end()
        while j < len(text):
            ch = text[j]
            if ch == "{":
                depth += 1
            elif ch == "}":
                depth -= 1
            elif ch == ";" and depth == 0:
                break
            j += 1
        _expand_use(text[match.end() : j], "", out)
    return out


def expand_aliases(block: str, uses: dict[str, str]) -> str:
    """Rewrite bare imported names in one `add_systems` body to their full paths."""
    if not uses:
        return block
    return BARE_IDENT.sub(lambda m: uses.get(m.group(1), m.group(1)), block)


def add_systems_blocks(text: str) -> list[str]:
    """Every `add_systems( ... )` call body, by paren matching."""
    blocks = []
    for match in ADD_SYSTEMS.finditer(text):
        i = match.end() - 1
        depth = 0
        while i < len(text):
            if text[i] == "(":
                depth += 1
            elif text[i] == ")":
                depth -= 1
                if depth == 0:
                    break
            i += 1
        blocks.append(text[match.end() : i])
    return blocks

#  a composition layer is named by its ROLE, not by a list of crates that
# happen to exist today: anything whose crate name ends in one of these is the
# layer the architecture model puts global ordering in.
COMPOSITION_SUFFIXES = ("_runtime", "_host", "_provider", "_app")


DEFINES = re.compile(r"^\s*(?:pub(?:\([^)]*\))?\s+)?fn\s+([a-z_][A-Za-z_0-9]*)\s*[(<]", re.MULTILINE)


def defining_crate() -> dict[str, set[str]]:
    """Which crate DEFINES each system name.

    ⛔⛔ WITHOUT THIS THE REPORT IS ABOUT SPELLINGS, NOT OWNERSHIP. Measured
    2026-09-06: 101 of the "foreign" rows named a system through
    `ambition_platformer2d`, the UMBRELLA crate — and **31 of those resolve to
    `ambition_platformer2d_runtime` itself**, which is the writer. A composition
    installing its OWN system through a re-export path was being counted as
    reaching into somebody else's crate.
    ⇒ Seventh time in one day that a re-export split a name from what it owns.
    A census keyed on the path a caller wrote answers a question about the caller's
    import style; ownership needs the definition.
    """
    homes: dict[str, set[str]] = {}
    for root in ROOTS:
        base = REPO / root
        if not base.is_dir():
            continue
        for path in rust_files(base):
            if "tests" in path.name or "/tests/" in str(path):
                continue
            crate = crate_of(path)
            for name in DEFINES.findall(raw_text(path)):
                homes.setdefault(name, set()).add(crate)
    return homes


def workspace_crates() -> set[str]:
    """Every crate name in the workspace, read from the tree.

    ⛔⛔ WITHOUT THIS THE FIRST RUN REPORTED 28 CAPABILITY VIOLATIONS AND THE
    TRUE NUMBER WAS A THIRD OF THAT. A bare module path — `actors::sync_visuals`,
    `carry::carry_through_pairs` — is a crate ordering its OWN systems
    through a sibling module, which is not a boundary at all; only a path whose
    head is another CRATE crosses one. Testing `head in ("crate", "super",
    "self")` catches the qualified spellings and misses the bare one, which is
    the commonest.
    """
    names = set()
    for root in ROOTS:
        base = REPO / root
        if not base.is_dir():
            continue
        for manifest in files_under(base, "Cargo.toml"):
            for line in manifest.read_text(encoding="utf-8", errors="ignore").split("\n"):
                if line.startswith("name") and "=" in line:
                    names.add(line.split("=", 1)[1].strip().strip('"'))
                    break
    return names


# ⛔⛔ THE CHAIN BETWEEN THEM IS THE POINT, AND A REGEX IS THE WRONG TOOL FOR IT.
# A system is rarely written `name.in_set(S)`; it is written
# `name.after(X).in_set(S)`, across lines, so a matcher demanding adjacency
# reports "in no set" for the commonest spelling — which is how this hint told me
# `commit_seat_raw_frames` belonged to nothing while `ambition_platformer2d_host`
# installs it into `PrimarySlotInputCommit` three lines down.
#
# ⚠ AND MY FIRST FIX FOR THAT WAS A NESTED-QUANTIFIER REGEX THAT BACKTRACKED THE
# SCRIPT PAST TWO MINUTES. A tool nobody can run is a tool nobody runs. This
# scans backwards from each `.in_set(` over the chained calls instead — linear,
# bounded, and it says in code what the regex said in punctuation.
IN_SET_CALL = re.compile(r"\.in_set\(\s*([A-Za-z_][A-Za-z_0-9:]*)")
IDENT_TAIL = re.compile(r"([A-Za-z_][A-Za-z_0-9]*)\s*$")


def _system_before(text: str, at: int) -> str | None:
    """The identifier a chain of `.method(...)` calls hangs off, scanning back."""
    i = at
    for _ in range(12):  # bounded: a real chain is a handful of calls
        head = text[:i]
        match = IDENT_TAIL.search(head)
        if not match:
            return None
        name = match.group(1)
        before = head[: match.start(1)].rstrip()
        if not before.endswith("."):
            return name
        # `name` was a method in the chain — step over its argument list
        close = before[:-1].rstrip()
        if not close.endswith(")"):
            return name
        depth, j = 0, len(close) - 1
        while j >= 0:
            if close[j] == ")":
                depth += 1
            elif close[j] == "(":
                depth -= 1
                if depth == 0:
                    break
            j -= 1
        if j < 0:
            return None
        i = j
    return None


def sets_by_system() -> dict[str, set[str]]:
    """Which published set, if any, each system is already installed into.

    ⭐⭐ A PEER'S SUGGESTION AND IT SORTS THE CHEAP FIXES OUT FOR FREE. The rows
    in this report read identically and are at least THREE different jobs:

      ABSENCE            nothing to name, so the consumer named a system.
                         Fix: publish a marker set, install into it, order
                         against it — three crates.
      WRONG MEMBERSHIP   the right phase exists and the system is not IN it.
                         Fix: one `.in_set(...)` where the system is installed.
      UNUSED SET         the system is ALREADY in a published set and the
                         consumer did not use it. Fix: ONE LINE, in the
                         consumer's own crate, touching nobody else's lane.

    ⇒ Printing the set a named system already belongs to turns the third case
    into a visible one-liner instead of something each reader rediscovers. ⚠ It
    does NOT mean the fix is automatic: a set is usually WIDER than the system,
    so ordering against it is strictly stronger, and a consumer that must
    interleave *within* the set cannot take it.

    ⛔⛔ AND THE QUESTION THIS ANSWERS IS NARROWER THAN IT READS. It says "this
    system is installed into a set SOMEWHERE IN THE SOURCE" — not "in the
    composition you are building". For a capability that is compiled out, or one
    whose install lives behind a feature this build does not enable, the hint
    will name a set for an installation that does not happen. ⇒ A consumer edge
    written on that basis orders against a set with no members and is a silent
    no-op, which is the failure the `scripted_input` comment already names for
    systems: *"ordering against a system nobody composed is a silent no-op"*.

    ⚠ The reason it is safe as written is that it reads SOURCE and not a runtime
    registry — a peer's `EncounterRegistry` finding is the same trap one layer
    over: an index of what is alive right now looks exactly like a roster of what
    exists, same key type and opposite membership rule, and only the doc
    distinguishes them. Reachability is not enough; the thing reached has to be
    the population the question is about.
    """
    found: dict[str, set[str]] = {}
    for root in ROOTS:
        base = REPO / root
        if not base.is_dir():
            continue
        for path in rust_files(base):
            if "tests" in path.name or "/tests/" in str(path):
                continue
            text = raw_text(path)
            for match in IN_SET_CALL.finditer(text):
                system = _system_before(text, match.start())
                if system:
                    found.setdefault(system, set()).add(match.group(1).split("::")[-1])
    return found


def raw_text(path: pathlib.Path) -> str:
    return path.read_text(encoding="utf-8", errors="ignore")


def crate_of(path: pathlib.Path) -> str:
    rel = path.relative_to(REPO)
    return rel.parts[1] if len(rel.parts) > 1 else "?"


def is_composition_layer(crate: str) -> bool:
    return crate.endswith(COMPOSITION_SUFFIXES)


def is_binary_root(where: str) -> bool:
    """Is this file the top of its own build graph — a `main.rs` or a `bin/*.rs`?

    ⭐⭐ **A BINARY ROOT IS A COMPOSITION WHATEVER ITS PACKAGE IS CALLED, and
    that is the only reason it is exempt.** The ceiling's sentence is *"a crate
    that cannot be composed away from the crate it names"*. Nothing can depend on
    a binary root, so nothing can compose it away from anything — the harm the
    ceiling measures cannot occur there. The `fn main` that assembles an App is
    composing, exactly as a `*_runtime` does.

    ⛔ AND IT IS KEYED ON THE SITE, NOT THE CRATE NAME, DELIBERATELY. The
    tempting fix was to add `_tools` to [`COMPOSITION_SUFFIXES`] because
    `game/ambition_app_tools` is where the two red rows lived. A name list does
    not survive somebody naming a CAPABILITY crate `*_tools` later, and this
    guard's own history records what that costs: making `is_composition_layer`
    true for everything emptied the bucket the ceiling watched and read as
    perfect compliance. A site rule cannot collapse that way — it exempts a FILE,
    never a crate, so `ambition_app_tools/src/lib.rs` would still be counted if
    that package ever grew one.

    ⚠ `ambition_app_tools`' own manifest agrees, and was the evidence rather than
    the reason: *"This package has no lib and no tests on purpose. It is a place
    for binaries to live, not a layer."*
    """
    parts = pathlib.PurePosixPath(where).parts
    return "bin" in parts or parts[-1] == "main.rs"


def is_composition_site(crate: str, where: str) -> bool:
    """THE classifier: which bucket does an ordering written HERE fall into."""
    return is_composition_layer(crate) or is_binary_root(where)


def strip_comments_and_tests(text: str) -> str:
    """Line comments out; inline `#[cfg(test)] mod` blocks out.

    ⛔ THE SECOND HALF IS NOT OPTIONAL, and a sibling instrument shipped without
    it: `measure_kernel_module_graph.py` promised in prose to exclude tests and
    excluded only test FILES, which put a whole module inside a reported
    dependency cycle on the strength of one fixture line. A test ordering two
    systems is a fixture, not an architecture.
    """
    out: list[str] = []
    i = 0
    pattern = re.compile(r"#\[cfg\(test\)\]\s*(?:(?:///?[^\n]*|//![^\n]*|#\[[^\]]*\])\s*)*(?:pub(?:\(crate\))?\s+)?mod\s+\w+\s*\{")
    while True:
        match = pattern.search(text, i)
        if not match:
            out.append(text[i:])
            break
        out.append(text[i : match.start()])
        j, depth = match.end() - 1, 0
        while j < len(text):
            if text[j] == "{":
                depth += 1
            elif text[j] == "}":
                depth -= 1
                if depth == 0:
                    break
            j += 1
        i = j + 1
    joined = "".join(out)
    return "\n".join(line.split("//")[0] for line in joined.split("\n"))


def declared_under_cfg_test(path: pathlib.Path) -> bool:
    """Whether the module declaring this file gates the `mod` line on `test`."""
    stem = path.parent.name if path.name == "mod.rs" else path.stem
    here = path.parent.parent if path.name == "mod.rs" else path.parent
    parents = [here / "mod.rs", here / "lib.rs", here / "main.rs", here.parent / f"{here.name}.rs"]
    declaration = re.compile(
        r"#\[\s*cfg\s*\(\s*(?:all\s*\(\s*)?test\b[^\]]*\]\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+"
        + re.escape(stem) + r"\s*;"
    )
    return any(
        parent.is_file() and parent != path and declaration.search(raw_text(parent))
        for parent in parents
    )


ORDER_CALL = re.compile(r"\.(?:before|after)\(\s*([a-z_][A-Za-z_0-9]*(?:::[A-Za-z_0-9]+)+)")


def installed_by(sources: list[tuple[str, list[str]]]) -> set[tuple[str, str]]:
    """`(crate, system)` for each system a crate names outside an order call."""
    found: set[tuple[str, str]] = set()
    for crate, blocks in sources:
        for block in blocks:
            for target in PATH.findall(ORDER_CALL.sub("", block)):
                found.add((crate, target.split("::")[-1]))
    return found


def findings(include_local: bool) -> list[tuple[str, str, str, str, str]]:
    crates = workspace_crates()
    homes = defining_crate()
    rows: list[tuple[str, str, str, str, str]] = []
    sources: list[tuple[str, str, list[str]]] = []
    for root in ROOTS:
        base = REPO / root
        if not base.is_dir():
            continue
        for path in sorted(rust_files(base)):
            name = path.name
            if "tests" in name or "/tests/" in str(path):
                continue
            # ⛔⛔ A WHOLE FILE CAN BE TEST-ONLY. `#![cfg(test)]` is an INNER
            # attribute gating the entire module, and it is invisible both to a
            # filename heuristic and to the inline-`mod` stripper below — the two
            # exclusions that look like they cover tests. Measured 2026-09-06:
            # `features/ecs/fighter_harness.rs` carries one, and counting it put
            # TWO false capability violations in this report. There is exactly one
            # such file in the tree, which is why it hid: a rule with a single
            # instance is one nobody trips over until it matters.
            if re.search(r"^\s*#!\[\s*cfg\s*\(\s*test\s*\)\s*\]", raw_text(path), re.MULTILINE):
                continue
            # ⛔ AND THE GATE CAN SIT IN THE PARENT: `#[cfg(test)] mod moveset_sound;`
            # makes the whole file test-only without a mark inside it. Measured
            # 2026-11-13: `ambition_content`'s moveset-sound harness chains two
            # foreign systems in a test App and read as two capability rows.
            if declared_under_cfg_test(path):
                continue
            crate = crate_of(path)
            body = strip_comments_and_tests(
                path.read_text(encoding="utf-8", errors="ignore")
            )
            uses = use_map(body)
            blocks = [expand_aliases(block, uses) for block in add_systems_blocks(body)]
            sources.append((crate, str(path.relative_to(REPO)), blocks))
    own = installed_by([(crate, blocks) for crate, _, blocks in sources])
    for crate, where, blocks in sources:
        for block in blocks:
            ordered = {
                target
                for target in ORDER_CALL.findall(block)
                if (crate, target.split("::")[-1]) not in own
                and not target.split("::")[-2][:1].isupper()
            }
            # ⛔⛔ A CHAINED TUPLE IS ORDERING, AND MISSING IT SCORED THE
            # ARCHITECTURE NOTE'S OWN EXAMPLE AS MERE INSTALLATION.
            # `(ambition_mount::enforce_mount_rider_link,
            #   actor_monolith::features::rebuild_dismounted_rider_brains).chain()`
            # asserts relative order over two crates' private systems from a
            # third — which is the named poison — and contains no `.before`.
            # ⇒ Every path inside a `( ... ).chain()` span counts as ordered.
            for chain in re.finditer(r"\)\s*\.chain\(\)", block):
                end = chain.start()
                depth, k = 0, end
                while k >= 0:
                    if block[k] == ")":
                        depth += 1
                    elif block[k] == "(":
                        depth -= 1
                        if depth == 0:
                            break
                    k -= 1
                span = block[k : end + 1]
                inside = [t for t in PATH.findall(span) if t.split("::")[-1][:1].islower()]
                owners = {t.split("::")[0] for t in inside if t.split("::")[0] in crates}
                owners.discard(crate)
                # ⭐ THE DISCRIMINATOR IS TWO DIFFERENT FOREIGN OWNERS, not
                # "a chain exists". A composition layer sequencing systems it
                # installs is what a runtime is FOR; the defect the note
                # names is a THIRD crate fixing the relative order of two
                # OTHER crates' private systems. Without this the measure
                # reported 174 and most of it was a runtime doing its job.
                if len(owners) >= 2:
                    ordered |= set(inside)
            for target in PATH.findall(block):
                last = target.split("::")[-1]
                # A set or a variant is CamelCase; a system is a snake_case fn.
                if not last[:1].islower():
                    continue
                head = target.split("::")[0]
                # ⭐ OWNERSHIP IS WHERE THE SYSTEM IS DEFINED, not where the
                # caller spelled it. A path through an umbrella re-export
                # names a crate that owns nothing in it — see
                # `defining_crate`. Fall back to the head when the definition
                # is ambiguous or absent (a macro, a trait method).
                owners = homes.get(last, set())
                owner = next(iter(owners)) if len(owners) == 1 else head
                local = owner not in crates or owner == crate
                if local and not include_local:
                    continue
                kind = "ordering" if target in ordered else "install"
                rows.append(
                    (crate, target, where,
                     ("local" if local else "foreign"), kind)
                )
    return rows


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--all", action="store_true", help="include intra-crate ordering")
    args = parser.parse_args()

    rows = findings(include_local=args.all)
    foreign = [r for r in rows if r[3] == "foreign"]
    # ⭐ TWO QUESTIONS, NOT ONE, AND CONFLATING THEM TURNS A WORK LIST INTO A
    # PROGRAM. ORDERING is a crate asserting relative order over systems it does
    # not own — the sharp defect, and small. INSTALL is a crate adding another
    # crate's system to a schedule at all — the broader "who installs it"
    # question, and it is most of what a composition layer does today.
    ordering = [r for r in foreign if r[4] == "ordering"]
    install = [r for r in foreign if r[4] == "install"]
    capability = [r for r in ordering if not is_composition_site(r[0], r[2])]
    composition = [r for r in ordering if is_composition_site(r[0], r[2])]

    print("⛔ FOREIGN SYSTEMS NAMED IN A SCHEDULE — every one is the prerequisite's subject.")
    print("   (writer role is information, not an exemption: the runtime owns PHASES,")
    print("    not the pairwise order of two capabilities' private systems.)\n")
    memberships = sets_by_system()
    print(
        f"-- written by a capability / ruleset: {len(set(capability))} edges"
        f"  ({len(capability)} written occurrences)"
    )
    for crate, target, where, _, _k in sorted(set(capability)):
        system = target.split("::")[-1]
        already = memberships.get(system, set())
        hint = (
            f"\n          ⭐ ALREADY IN A PUBLISHED SET: {', '.join(sorted(already))}"
            "  — one-line fix in the consumer"
            if already
            else "\n          ⛔ in no set — needs one published before it can be named"
        )
        print(f"   {crate}\n       -> {target}\n          {where}{hint}")
    print(
        f"\n-- written by a composition layer: {len(set(composition))} edges"
        f"  ({len(composition)} written occurrences)"
    )
    for crate, target, where, _, _k in sorted(set(composition)):
        print(f"   {crate}\n       -> {target}\n          {where}")

    # ⚠ EDGES, NOT OCCURRENCES, IS THE POPULATION THE GUARD ASSERTS ON. The
    # ceiling's sentence is about an EDGE (crate -> foreign system); how many
    # times somebody typed it is not a second violation. Both are printed so a
    # drop from 24 to 14 is never read as progress when it is deduplication.
    print(f"\n   ORDERING a foreign system (the sharp defect): {len(set(ordering))} edges"
          f"   — capability {len(set(capability))}, composition {len(set(composition))}"
          f"   [{len(ordering)} written occurrences]")
    print(f"   INSTALLING a foreign system (the broader question): {len(install)}")
    print(f"   TOTAL foreign systems named inside add_systems: {len(foreign)}")
    if args.all:
        print(f"   intra-crate (not a boundary): {len([r for r in rows if r[3] == 'local'])}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
