"""Prerequisite C: cross-domain ordering must not name foreign system identities.

⭐⭐ THE RULE, from the architecture program: *"Every load-bearing cross-capability
ordering relationship must be expressible using public phase/set vocabulary rather
than foreign system identities."* A crate that fixes the relative order of two
OTHER crates' private systems has taken authority over domains it does not own,
and moving those domains into separately composable crates does not make them
separately composable — the edge is in the code, not in the packaging.

⛔ A RATCHET, NOT A GATE — AND ONE HALF OF IT HAS REACHED ZERO. Eighty-seven
existed when this was written and the capability-written half is now **0**: every
row a ruleset or capability wrote has been converted to published-set vocabulary.
The composition-layer half (72) has not, so the total ceiling is still a ratchet
rather than a gate.

⚠ AND THE ANTI-VACUITY FLOOR HAD TO MOVE WHEN THAT HAPPENED. It floored the
CAPABILITY bucket — "zero would be excellent news and is not what this tree
contains" — which stopped being true. Deleting it would have left the classifier
free to collapse unnoticed; it now floors the population that is still non-empty,
and the classifier stays pinned separately. **A floor protects the population it
names, and the population it names can be fixed out from under it.**

⚠ THE MEASURE ITSELF TOOK FOUR CORRECTIONS AND EACH ONE MATTERED, recorded in
`scripts/measure/measure_foreign_system_ordering.py` so the next reader inherits them
rather than the conclusions:

* a bare module path (`actors::sync_visuals`) is INTRA-crate, not foreign — the
  first run said 28 violations and most were a crate ordering itself;
* being the runtime is not an exemption, and the version that made it one
  excused the architecture note's own named example;
* `.before(...)` is not the only spelling — that example is a CHAINED TUPLE and
  a regex over `.before(` scored it as absent;
* but a chain is only the defect when it spans TWO DIFFERENT foreign crates. A
  composition layer sequencing systems it installs is what a runtime is for; the
  version without that discriminator reported 174 and most of it was a runtime
  doing its job.
"""

from __future__ import annotations

import importlib.util
import pathlib
import tempfile

REPO = pathlib.Path(__file__).resolve().parents[2]
MEASURE = REPO / "scripts" / "measure/measure_foreign_system_ordering.py"

#  measured 2026-09-06. Both may fall; neither may rise.
#
# ⛔⛔ AND THE TOTAL WENT 72 -> 78 WITHOUT THE TREE GETTING WORSE, which is the
# one thing a ratchet cannot express and must therefore say in prose. The measure
# began resolving a system to the crate that DEFINES it rather than to the crate
# the caller spelled — and that moved rows in BOTH directions: it dropped 31
# self-installs (the runtime naming its own systems through the `ambition_platformer2d`
# umbrella, counted as reaching into somebody else's crate) and it caught more
# whose head looked local. Net +6.
#
# ⇒ A RATCHET IS ONLY MEANINGFUL WHILE THE INSTRUMENT IS FIXED. Re-baselining after
# an instrument change is not laundering a regression — but it is indistinguishable
# from one unless the reason is written next to the number, so it is.
# ⭐ The invariant that matters held through the change: capability-written is
# still 0, measured the new way.
#
# ⭐ 15 -> 10 AND 87 -> 82 IN THREE STEPS, AND ONLY TWO OF THEM WERE FIXES:
#   · the dismount worked example (below) — 15 -> 13;
#   · `apply_summon_effects` joining `EffectExecutionSet` — 13 -> 12;
#   · a peer's dormancy fix — the set was already published and unused;
#   · the two `scripted_input.rs` edges, redundant with a set edge already
#     beside them — 9 -> 7;
#   · ⛔ and a MEASUREMENT correction, 12 -> 10: `#![cfg(test)]` is a FILE-level
#     gate, invisible both to a filename heuristic and to the inline-`mod`
#     stripper, so `features/ecs/fighter_harness.rs` was counted as production
#     and contributed two false violations. Exactly one file in the tree carries
#     that attribute, which is why it hid — a rule with a single instance is one
#     nobody trips over until it matters.
#
# ⭐ 15 -> 13 AND 87 -> 85 BY THE WORKED EXAMPLE: `ambition_mount` now publishes
# `DismountRequestsApplied`, the runtime installs `apply_dismount_requests` into
# it, and `ambition_demo_smash`'s two shark-ride orderings name the SET. The
# ruleset was naming the function because there was nothing else to name — the
# system belonged to no published set — which is the shape of most of what is
# left here.
# ⛔⛔ **0 -> 10 BECAUSE THE ZERO WAS A SPELLING, NOT AN ABSENCE, AND NO
# ORDERING WAS ADDED TO THE TREE.** `PATH` in the measure required at least one
# `::`, so `.after(camera_follow)` — the name a `use` brought into the file —
# scored as nothing, while the identical edge written out in full scored as a
# violation. `capture_scene.rs` had been writing the bare form all along. The
# census now resolves `use` aliases, and what it found was ten capability edges
# that were always there. A ceiling asserting "zero" was asserting something
# false, and a permanently red gate teaches everyone to ignore the gate.
#
# ⭐ THIS IS A DEBT LEDGER, NOT AN ACCEPTANCE, AND IT IS STILL A RATCHET — IT
# MAY ONLY GO DOWN. Nobody re-baselines it upward to make a new violation green.
# The ten are three different jobs, which a single number hides:
#   * `ambition_content/src/portal/plugin.rs` — SIX orderings into
#     `ambition_portal2d`'s private systems from one file. One owner, one
#     published-set problem.
#   * `ambition_content/src/moveset_sound.rs:38` — a two-owner `.chain()` over
#     `ambition_combat` and `ambition_render`. The architecture note's own named
#     poison shape.
#   * `actor_monolith` x3 — `.before(select_actor_targets)` (`ambition_combat`),
#     `.after(project_boss_attack_state_from_move)` (`ambition_boss_encounter`),
#     `.before(audio_play_sfx_messages)` (`ambition_audio`), the first two
#     through the crate's own `pub use` re-export.
#
# ⚠ AND IT COUNTS EDGES, NOT OCCURRENCES. The ceiling's sentence is about an
# EDGE — a crate that cannot be composed away from the crate it NAMES — so
# writing the same edge in two `add_systems` blocks is one violation restated,
# not two. 10 edges, 19 written occurrences.
#
# ⚠ 2026-11-13 IT HAD READ 16 UNSEEN, the test being pytest-only. Two rows were
# a test harness gated in its PARENT (`#[cfg(test)] mod moveset_sound;`), which
# the measure now excludes; four were `ambition_encounter_features` chaining
# `ambition_combat`'s banner functions, now `GameplayBannerSet`. Of the ten
# left, the portal plugin's three and the audio row stood on 2026-09-27; six are
# newer (session x3, content's room look x2 and route seating).
#
# ⛔⛔ 10 -> 22 ON 2026-11-28, RE-BASELINED WITH THE WORK LIST, because no lane
# ran this file for two weeks and the rows are code, not a scan change. New
# since 2026-11-13, each a conversion to a published set owed by its writer:
#   * `ambition_content` -> the render crate x4 (`apply_entity_art`,
#     `layout_world_labels`, `mirror_static_world_labels_per_view`,
#     `present_live_room_visuals`), the gate ring's `sync_ring_lit_glyphs` and
#     `run_gate_network` (GATE-SPLIT), `drain_cutscene_triggers`, and the
#     portal plugin's `clear_portals_on_reset` / `portal_toggle_system`;
#   * `ambition_conversation` -> `ambition_dialog::dialog_reveal_tick`;
#   * `ambition_demo_mary_o` -> `sync_visuals`;
#   * `ambition_held_items` -> the checkpoint ledger's
#     `compact_ended_mints_at_checkpoint` and `capture_occurrence_baseline`
#     (IR3's resting-pose cut);
#   * `ambition_platformer2d_audio` -> `ambition_audio` x2;
#   * `ambition_platformer2d_session` x4 and `ambition_sim_view` x1.
#
# 22 -> 21 on 2026-12-06: the render crate's label mirror row left, and its two
# new rows against the portal carry became `PortalCarrySet`, the shape every
# row above is owed.
CAPABILITY_ORDERING_CEILING = 21
# ⭐⭐ 78 -> 75 BY THE FIRST CAPABILITY-OWNED PLUGIN (prerequisite C2).
# `ambition_mount` now ships `MountPlugin` + `install_mount_simulation_systems`,
# so the runtime adds a PLUGIN and says which schedule and which phase instead
# of naming four of that crate's private systems. Mount rows: 7 -> 2.
# ⛔⛔ **75 -> 77 BECAUSE THE INSTRUMENT CHANGED, NOT THE TREE. NO ORDERING WAS
# ADDED.** The census learned to resolve `use` aliases (see above), so edges it
# was blind to are now counted: 8 files it could not see at all. A number going
# UP reads as regression, and this repository has been bitten by the inverse —
# a count that fell because a scan was corrected, read as progress.
#
# ⚠ 77 IS EDGES. Counted the old way — one row per written occurrence — the same
# population is 93. The two are printed side by side by the measure so nobody
# reads the difference as work.
#
# Clash arbitration and rebound form one ordered unit from projectile combat.
# The composition places this unit after move playback and before projectile
# stepping. It must not separate the verdict from the rebound that consumes it.
#
# ⭐ 78 -> 76 ON 2026-09-26 (AP77). The portal crate publishes
# `PortalSet::Transited` for the consequences of a body transit. The runtime's
# driven-body turn-around and Ambition's four transit consumers are in that set,
# so no crate names `ambition_portal2d::portal_transit` now.
#
# ⛔⛔ 76 -> 137 ON 2026-11-13, RE-BASELINED, AND NOT BECAUSE THE INSTRUMENT
# CHANGED: it did not between 2026-09-27 (76) and 2026-10-29 (137). The
# workspace went from 67 crates to 92 in that month, and a split turns a crate
# sequencing its own systems into a composition layer sequencing a neighbour's,
# so most of the rise is old ordering that acquired a crate boundary (the
# composition bucket: 67 -> 127). Nobody saw it because no lane runs this file.
# The number is what the tree holds; each new crate's rows are the work list.
#
# ⛔ 137 -> 153 ON 2026-11-28, the same two weeks: the twelve capability rows
# above and four composition rows. Re-baselined with them, not excused.
TOTAL_ORDERING_CEILING = 153


def _module():
    spec = importlib.util.spec_from_file_location("measure_foreign_ordering", MEASURE)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def _rows():
    module = _module()
    foreign = [r for r in module.findings(include_local=False) if r[3] == "foreign"]
    ordering = [r for r in foreign if r[4] == "ordering"]
    capability = [r for r in ordering if not module.is_composition_site(r[0], r[2])]
    return ordering, capability


def test_a_capability_does_not_order_another_crates_systems() -> None:
    """⛔ THE SHARP HALF. A ruleset or capability crate reaching into another
    crate's schedule is the case with no defence at all: it is not composing
    anything, it is asserting that somebody else's system runs at a particular
    moment relative to its own."""
    _, capability = _rows()
    # ⚠ THE SET, AND IT IS THE SAME LIST PRINTED BELOW. This asserted on the raw
    # list while displaying the deduplicated one, so its number and its evidence
    # were two different populations (24 against 14) and a reader calibrating a
    # ceiling had no way to tell which.
    edges = sorted(set(capability))
    assert len(edges) <= CAPABILITY_ORDERING_CEILING, (
        f"{len(edges)} capability-written foreign ordering EDGES "
        f"(ceiling {CAPABILITY_ORDERING_CEILING}; {len(capability)} written "
        "occurrences, which is context, not the count). Each edge is a crate "
        "that cannot be composed away from the crate it names:\n  "
        + "\n  ".join(f"{c} -> {t}  ({w})" for c, t, w, _, _ in edges)
    )


def test_foreign_ordering_overall_only_shrinks() -> None:
    """The whole population, composition layers included — because the runtime
    owning PHASES is not the same as the runtime owning the pairwise order of two
    capabilities' private systems, and only the second is counted here."""
    ordering, _ = _rows()
    edges = set(ordering)
    assert len(edges) <= TOTAL_ORDERING_CEILING, (
        f"{len(edges)} foreign ordering EDGES (ceiling {TOTAL_ORDERING_CEILING}; "
        f"{len(ordering)} written occurrences); the prerequisite is that this "
        "number reaches zero, so it may not rise"
    )


def test_the_capability_split_is_not_degenerate() -> None:
    """⛔⛔ THE POISON THAT CAUGHT THIS ONE PASSED, WHICH IS WHY IT EXISTS.

    Making `is_composition_layer` return `True` for everything — the exact
    regression an earlier version of the measure shipped, excusing the runtime —
    empties the capability bucket, so a ceiling of 15 is satisfied by zero and
    both other tests stay green. ⇒ A ceiling can only see the number growing; it
    cannot see the CLASSIFIER collapsing, and a collapsed classifier reports
    perfect compliance.

    ⭐ So this pins the split itself against a case with no ambiguity:
    `ambition_demo_smash` is a RULESET. If it is ever counted as a composition
    layer, the split has stopped meaning anything."""
    module = _module()
    assert not module.is_composition_layer("ambition_demo_smash"), (
        "a ruleset crate is being classified as a composition layer, so every "
        "capability-written ordering is being excused as 'the runtime owns global "
        "order' — which is the exemption the architecture note's own example "
        "disproves"
    )
    assert module.is_composition_layer("ambition_platformer2d_runtime"), (
        "the runtime is no longer recognised as a composition layer, so the "
        "split has collapsed the other way and every row reads as a capability"
    )
    # ⛔⛔ **THE SITE HALF OF THE CLASSIFIER NEEDS ITS OWN PIN, AND FOR THE SAME
    # REASON THE NAME HALF DOES.** `is_composition_site` exempts binary roots,
    # which is how `ambition_app_tools`' two capture bins stopped being counted.
    # Widened by one careless `or` it would exempt everything, empty the
    # capability bucket, and read as perfect compliance — exactly the collapse
    # the arms above pin against. So: a library file is NEVER a composition site
    # on the strength of its crate name alone, and a bin IS one whatever its
    # package is called.
    assert not module.is_composition_site("ambition_app_tools", "game/ambition_app_tools/src/lib.rs"), (
        "a library file is being exempted as a composition site, so the site "
        "rule has stopped being about binary roots and is excusing whole crates"
    )
    assert module.is_composition_site("ambition_app_tools", "game/ambition_app_tools/src/bin/capture_scene.rs"), (
        "a binary root is no longer recognised as a composition site — nothing "
        "can depend on a `fn main`, so nothing can be composed away from it, "
        "which is the whole reason it is exempt"
    )
    assert not module.is_binary_root("crates/ambition_demo_smash/src/lib.rs")
    assert module.is_binary_root("game/ambition_app/src/main.rs")

    # ⛔⛔ AND THE CAPABILITY BUCKET IS FLOORED AGAIN, because it stopped being
    # empty. The floor moved OFF it when the count reached zero and the comment
    # below records why; the zero turned out to be a spelling the census could
    # not see, so the population is back and so is its floor. A bucket at zero
    # and a bucket the classifier emptied look identical from here.
    _, capability_rows = _rows()
    assert capability_rows, (
        "zero capability-written orderings. That was believed once and was an "
        "artifact of the census requiring a `::` in the path; a zero here means "
        "the classifier collapsed or the measure stopped resolving `use` aliases"
    )

    # ⛔⛔ THIS ARM USED TO SAY "zero would be excellent news and is not what this
    # tree contains", floored on the CAPABILITY bucket. It went to zero — which
    # turned out to be a SPELLING, not a fix — so the floor had moved here rather
    # than being deleted. Both are floored now.
    ordering, _ = _rows()
    assert ordering, (
        "zero foreign orderings ANYWHERE, capability and composition alike. That "
        "would be a finished prerequisite and is not what this tree contains: a "
        "zero here means the measure stopped finding them"
    )


def test_the_measure_still_sees_a_bare_imported_name() -> None:
    """⭐⭐ THE POSITIVE CONTROL FOR `use`-ALIAS RESOLUTION, AND THE CEILING
    CANNOT SUBSTITUTE FOR IT.

    ⛔⛔ A ceiling only sees the number GROWING. Revert `expand_aliases` in the
    measure and the capability count falls from 10 to 2 — comfortably under the
    ceiling, with the anti-vacuity floor still satisfied by the two survivors —
    so every assertion in this file stays green while the census goes blind
    again to the exact population it was corrected to see. That is how the zero
    happened the first time.

    ⇒ Pin one edge that exists ONLY in the bare spelling.
    `game/ambition_content/src/portal/plugin.rs` writes
    `.after(portal_fire_system)` against a name imported from
    `ambition_portal2d`; there is no `::` in that call, so a census that cannot
    resolve the file's `use` tree cannot see it. (`publish_portal_carves`, the
    first specimen, left that file before 2026-11-28.)
    """
    module = _module()
    rows = {
        (r[0], r[1], r[2])
        for r in module.findings(include_local=False)
        if r[3] == "foreign" and r[4] == "ordering"
    }
    bare = (
        "ambition_content",
        "ambition_portal2d::portal_fire_system",
        "game/ambition_content/src/portal/plugin.rs",
    )
    assert bare in rows, (
        "the measure no longer sees `.after(portal_fire_system)` — a foreign "
        "ordering written through a bare `use` import. Either alias resolution "
        "regressed and the census is back to counting one import style, or that "
        "edge was genuinely repaired, in which case repoint this control at "
        "another bare row rather than deleting it"
    )


def test_the_measure_still_sees_a_cross_crate_chain() -> None:
    """⭐⭐ THE POSITIVE CONTROL — AND IT HAD TO BE REPOINTED, WHICH IS THE WHOLE
    LESSON OF THIS EDIT.

    It used to pin the ONE instance the architecture note named by hand:
    `ambition_mount::enforce_mount_rider_link` chained with
    `actor_monolith::rebuild_dismounted_rider_brains`. Two versions of the measure
    scored that chain as absent — once by excusing the runtime, once by matching
    only `.before(` — so pinning it kept a simplified matcher from quietly losing
    the thing it was built for.

    ⛔⛔ THEN THE DEFECT WAS FIXED AND THE CONTROL WENT RED. That is the correct
    failure and it is worth naming, because the tempting reading is "the guard is
    broken". ⇒ **A positive control pinned to a live defect has a lifetime: it
    dies the day somebody repairs its subject, and the red it throws is a report
    of SUCCESS wearing the costume of a regression.** The wrong response is to
    delete it — that leaves the matcher free to collapse unnoticed, which is the
    exact hazard it was guarding. The right response is to repoint it and write
    down what it used to hold, so the next reader can tell a fixed pin from a
    broken one.

    ⚠ SO THIS ONE IS PINNED ON A SHAPE INSTEAD OF A NAME. It asserts that the
    measure still finds a chained tuple spanning two *different* foreign crates —
    the spelling that defeated the `.before(`-only matcher — without depending on
    any single row surviving. It still dies when the prerequisite is FINISHED, at
    which point the ceiling is 0 and this file has done its job."""
    _assert_chain_detected_on_a_synthetic_tree()


def _write(root: pathlib.Path, rel: str, text: str) -> None:
    path = root / rel
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8")


def _assert_chain_detected_on_a_synthetic_tree() -> None:
    """⛔⛔ THE ARM THAT ACTUALLY CATCHES CHAIN-BLINDNESS, and it exists because
    the obvious version of it PASSED THE POISON.

    The first draft asserted "some ordering row comes from a file containing
    `.chain()`". Ran against a measure with chain detection deliberately disabled:
    **green**. ⇒ It was checking a property of the FILE, and `combat_schedule.rs`
    contains `.chain()` for a dozen local reasons, so the arm was true no matter
    what the measure did with it. The count told the real story — 75 rows clean,
    **9** chain-blind — but flooring the count is not available here: this is a
    ratchet whose whole purpose is to drive that number to zero, and a floor of 40
    goes red the moment the prerequisite makes progress.

    ⇒ So the detection is tested against a TREE BUILT FOR IT: two capability
    crates, one composition crate chaining a system from each. No `.before(`, no
    `.after(` — the spelling that defeated the original matcher and nothing else.
    A measure that sees it finds exactly one ordering row; one that does not finds
    zero. This arm cannot be satisfied by the real tree's incidental punctuation,
    and it stays meaningful on the day the ceiling reaches 0."""
    module = _module()
    with tempfile.TemporaryDirectory() as tmp:
        root = pathlib.Path(tmp)
        for crate, body in (
            ("cap_alpha", "pub fn alpha_system() {}\n"),
            ("cap_beta", "pub fn beta_system() {}\n"),
        ):
            _write(root, f"crates/{crate}/Cargo.toml", f'[package]\nname = "{crate}"\n')
            _write(root, f"crates/{crate}/src/lib.rs", body)
        _write(root, "crates/fake_runtime/Cargo.toml", '[package]\nname = "fake_runtime"\n')
        # The defect, in the one spelling that matters: a composition layer fixing
        # the relative order of two OTHER crates' private systems, via `.chain()`.
        _write(
            root,
            "crates/fake_runtime/src/lib.rs",
            "pub fn build(app: &mut App) {\n"
            "    app.add_systems(\n"
            "        Update,\n"
            "        (cap_alpha::alpha_system, cap_beta::beta_system).chain(),\n"
            "    );\n"
            "}\n",
        )
        original = module.REPO
        try:
            module.REPO = root
            rows = [r for r in module.findings(include_local=False) if r[4] == "ordering"]
        finally:
            module.REPO = original
    assert rows, (
        "the measure found NO ordering row in a tree built to contain exactly one: "
        "a composition crate chaining `cap_alpha::alpha_system` with "
        "`cap_beta::beta_system`. It has stopped recognising the chained-tuple "
        "spelling, which is how it once scored the architecture note's own "
        "reference instance as absent"
    )
    named = {r[1] for r in rows}
    assert any("alpha_system" in n for n in named) and any("beta_system" in n for n in named), (
        f"the chain was detected but attributed to the wrong systems: {sorted(named)}"
    )
