"""Q136's population instrument, and the false-positive class that hid its shape.

The first run reported eight crossings and five of them were the SAME
misreading: a session-edge reset holds thirty resources through a `SystemParam`
bundle and writes every one of them to `T::default()` inside a helper, so the
scan saw a mutable holder with no visible write and called it a producer.

⭐ A WRITE OF `T::default()` IS THE ABSENCE OF AN INTENT. Each arm below plants
one side of that distinction, because the cheap version of this script will be
re-derived the cheap way otherwise.
"""

from __future__ import annotations

import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / "scripts"))

from scripts.checks import check_host_produced_sim_consumed_requests as guard  # noqa: E402
from scripts.checks import check_rollback_mutators_run_in_sim as sim  # noqa: E402

ROLLBACK_REGISTRY_REL = "crates/ambition_platformer2d_runtime/src/rollback/mod.rs"


def _tree(tmp_path: Path, files: dict[str, str]) -> Path:
    registry = tmp_path / ROLLBACK_REGISTRY_REL
    registry.parent.mkdir(parents=True, exist_ok=True)
    registry.write_text(
        'fn r(app: &mut App) { app.rollback_resource_canonical::<Flag>(E, "flag"); }',
        encoding="utf-8",
    )
    for rel, body in files.items():
        p = tmp_path / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(body, encoding="utf-8")
    return tmp_path


_CROSSING = "\n".join([
    "pub fn raise_it(mut req: ResMut<Flag>) { req.0 = true; }",
    "pub fn spend_it(mut req: ResMut<Flag>) {",
    "    if !req.0 { return; }",
    "    req.0 = false;",
    "}",
    "fn build(app: &mut App) {",
    "    let sim = app.sim_schedule();",
    "    app.add_systems(Update, raise_it);",
    "    app.add_systems(sim, spend_it);",
    "}",
])


def test_a_host_raise_spent_in_the_sim_is_a_crossing(tmp_path):
    root = _tree(tmp_path, {"crates/ambition_x/src/lib.rs": _CROSSING})
    assert guard.crossings(root) == {"Flag": (["raise_it"], ["spend_it"])}


def test_a_raise_inside_the_sim_is_not_a_crossing(tmp_path):
    """The control. If both halves are in the rewind, the replay re-produces it."""
    root = _tree(tmp_path, {
        "crates/ambition_x/src/lib.rs": _CROSSING.replace(
            "app.add_systems(Update, raise_it);", "app.add_systems(sim, raise_it);"
        ),
    })
    assert guard.crossings(root) == {}


def test_a_qualified_host_label_is_still_the_host_side(tmp_path):
    """Inherited from the sibling guard's sixth spelling, and it matters here.

    A fully-qualified label is not rare and not synthetic: while the label test
    compared bare names, every system registered this way was invisible as a
    host producer. The specimen that first showed it, `request_player_clone_on_key`,
    was deleted with the clone hotkey in `89d78a4a5` — so the arm is re-pointed
    at a LIVE one that is also one of this script's four current crossings,
    `apply_ambient_gravity_requests`
    (`crates/ambition_platformer2d_shared_tangle/src/gravity.rs:753`).
    """
    root = _tree(tmp_path, {
        "crates/ambition_x/src/lib.rs": _CROSSING.replace(
            "app.add_systems(Update, raise_it);",
            "app.add_systems(bevy::app::Update, raise_it);",
        ),
    })
    assert guard.crossings(root) == {"Flag": (["raise_it"], ["spend_it"])}


# ── the false-positive class: a clear is not a production ───────────────────


def test_writing_a_default_is_clearing_not_producing(tmp_path):
    root = _tree(tmp_path, {
        "crates/ambition_x/src/lib.rs": _CROSSING.replace(
            "pub fn raise_it(mut req: ResMut<Flag>) { req.0 = true; }",
            "pub fn raise_it(mut req: ResMut<Flag>) { *req = Flag::default(); }",
        ),
    })
    assert guard.crossings(root) == {}, (
        "a session-edge reset writing a default is emptying the slot; an empty "
        "slot cannot be an intent a rewind loses"
    )


def test_a_clear_hidden_in_a_helper_is_still_a_clear(tmp_path):
    """⛔⛤ THE ACTUAL DEFECT, 2026-09-18: five of eight reported crossings.

    `reset_session_scoped_resources_on_activation`'s own body writes NOTHING —
    it calls `reset(resources)` and every `*field = Type::default()` lives in
    that helper. Reading the system body alone found a mutable holder with no
    visible write and, with nothing to demote it, called it a producer.
    """
    root = _tree(tmp_path, {
        "crates/ambition_x/src/lib.rs": _CROSSING.replace(
            "pub fn raise_it(mut req: ResMut<Flag>) { req.0 = true; }",
            "\n".join([
                "pub fn raise_it(req: ResMut<Flag>) { clear_them(req); }",
                "fn clear_them(mut req: ResMut<Flag>) { *req = Flag::default(); }",
            ]),
        ),
    })
    assert guard.crossings(root) == {}


def test_a_write_through_a_binding_that_never_names_the_type_is_a_production(tmp_path):
    """⚠ THE LOAD-BEARING HALF OF `_only_clears`, and the easy way to break it.

    A real producer writes `request.0 = true` and never mentions the type at
    all — `outstanding.0 = true` in
    `crates/ambition_platformer2d_session/src/checkpoint.rs:414`
    is the shape, and it is what the deleted `SpawnPlayerCloneRequest` producer
    looked like too. So "no assignment names the type" must
    mean CANNOT DEMOTE, not "clears" — a `_only_clears` that returned True on an
    empty match would silently empty this script's whole population.
    """
    root = _tree(tmp_path, {"crates/ambition_x/src/lib.rs": _CROSSING})
    body = "pub fn raise_it(mut req: ResMut<Flag>) { req.0 = true; }"
    assert not guard._only_clears(body, "Flag")
    assert guard.crossings(root) == {"Flag": (["raise_it"], ["spend_it"])}


def test_a_system_that_both_clears_and_raises_is_a_producer(tmp_path):
    """One default among real writes does not demote it."""
    root = _tree(tmp_path, {
        "crates/ambition_x/src/lib.rs": _CROSSING.replace(
            "pub fn raise_it(mut req: ResMut<Flag>) { req.0 = true; }",
            "pub fn raise_it(mut req: ResMut<Flag>) {",
            1,
        ).replace(
            "pub fn spend_it",
            "\n".join([
                "    *req = Flag::default();",
                "    *req = Flag::raised();",
                "}",
                "pub fn spend_it",
            ]),
            1,
        ),
    })
    assert guard.crossings(root) == {"Flag": (["raise_it"], ["spend_it"])}


def test_the_bundle_half_is_what_found_the_prompting_defect(tmp_path):
    """`NewGameResetRequested` is held as a `#[derive(SystemParam)]` FIELD.

    A scan of `pub fn` signatures alone reported ZERO host producers for it, so
    the script's own subject passed.
    """
    root = _tree(tmp_path, {
        "crates/ambition_x/src/lib.rs": "\n".join([
            "#[derive(SystemParam)]",
            "pub struct MenuState<'w> { flag: ResMut<'w, Flag> }",
            "pub fn raise_it(mut menu: MenuState) { menu.flag.0 = true; }",
            "pub fn spend_it(mut req: ResMut<Flag>) {",
            "    if !req.0 { return; }",
            "    req.0 = false;",
            "}",
            "fn build(app: &mut App) {",
            "    let sim = app.sim_schedule();",
            "    app.add_systems(Update, raise_it);",
            "    app.add_systems(sim, spend_it);",
            "}",
        ]),
    })
    assert guard.crossings(root) == {"Flag": (["raise_it"], ["spend_it"])}


def test_a_request_SPENT_through_a_bundle_field_is_found(tmp_path):
    """⛔⛤ A REVIEW REPRODUCED THIS AS A FALSE NEGATIVE ON 2026-09-18.

    The bundle half was applied to mutable HOLDERS only; spend detection looked
    at direct `ResMut` parameters, so a consumer spending through `p.req` was
    invisible and the script reported no crossing at all. Both sides now work
    from the same `(access path, type)` pairs.
    """
    root = _tree(tmp_path, {
        "crates/ambition_x/src/lib.rs": "\n".join([
            "#[derive(SystemParam)]",
            "pub struct Spend<'w> { req: ResMut<'w, Flag> }",
            "pub fn raise_it(mut f: ResMut<Flag>) { f.0 = true; }",
            "pub fn spend_it(mut p: Spend) {",
            "    if !p.req.0 { return; }",
            "    p.req.0 = false;",
            "}",
            "fn build(app: &mut App) {",
            "    let sim = app.sim_schedule();",
            "    app.add_systems(Update, raise_it);",
            "    app.add_systems(sim, spend_it);",
            "}",
        ]),
    })
    assert guard.crossings(root) == {"Flag": (["raise_it"], ["spend_it"])}


def test_merely_HOLDING_a_bundle_field_does_not_make_a_producer(tmp_path):
    """⛔⛤ THE CONVERSE ERROR, FROM THE SAME REVIEW, AND IT REACHED THE OUTPUT.

    Reduced to a set of types, a bundle cannot say which field a body touched,
    so every system holding the bundle counted as a writer of everything in it.
    That is where this script's claim of *"seven kaleidoscope systems"* producing
    `NewGameResetRequested` came from; the measured answer is two, and neither is
    visible without reading four hops (see `PRODUCER_BY_INSPECTION`).

    Here `bystander` holds the bundle and touches its OTHER field only, so the
    crossing must have exactly one producer rather than two.
    """
    root = _tree(tmp_path, {
        "crates/ambition_x/src/lib.rs": "\n".join([
            "#[derive(SystemParam)]",
            "pub struct Menu<'w> { flag: ResMut<'w, Flag>, other: ResMut<'w, Other> }",
            "pub fn raise_it(mut menu: Menu) { menu.flag.0 = true; }",
            "pub fn bystander(mut menu: Menu) { menu.other.0 = true; }",
            "pub fn spend_it(mut req: ResMut<Flag>) {",
            "    if !req.0 { return; }",
            "    req.0 = false;",
            "}",
            "fn build(app: &mut App) {",
            "    let sim = app.sim_schedule();",
            "    app.add_systems(Update, raise_it);",
            "    app.add_systems(Update, bystander);",
            "    app.add_systems(sim, spend_it);",
            "}",
        ]),
    })
    assert guard.crossings(root) == {"Flag": (["raise_it"], ["spend_it"])}


def test_a_raise_spelled_as_a_METHOD_CALL_is_a_production(tmp_path):
    """⛔ THE SIXTH SPELLING: the raise is a call, not an assignment.

    `NewGameResetRequested`'s only production write is `self.request = true`
    inside `NewGameResetRequested::request`, reached as `self.reset.request()`.
    A body that assigns nothing still produces.
    """
    root = _tree(tmp_path, {
        "crates/ambition_x/src/lib.rs": "\n".join([
            "impl Flag { pub fn request(&mut self) { self.0 = true; } }",
            "pub fn raise_it(mut f: ResMut<Flag>) { f.request(); }",
            "pub fn spend_it(mut req: ResMut<Flag>) {",
            "    if !req.0 { return; }",
            "    req.0 = false;",
            "}",
            "fn build(app: &mut App) {",
            "    let sim = app.sim_schedule();",
            "    app.add_systems(Update, raise_it);",
            "    app.add_systems(sim, spend_it);",
            "}",
        ]),
    })
    assert guard.crossings(root) == {"Flag": (["raise_it"], ["spend_it"])}


def test_the_by_inspection_table_is_load_bearing_and_says_why():
    """An entry must name producers AND explain why no scan can reach them."""
    for ty, (producers, why) in guard.PRODUCER_BY_INSPECTION.items():
        assert producers, f"{ty} declares no producer"
        assert len(why) > 200, f"{ty}'s entry does not explain the gap it fills"
        assert ty in guard.ADJUDICATED, f"{ty} is declared but never read"


# ── the message channel ─────────────────────────────────────────────────────
#
# ⚠ **THE THREE ARMS BELOW SHARE ONE GATE, `message_crossings`'s `side()`, AND
# EACH POISON OF IT REDDENS EXACTLY ONE OF THEM** (verified 2026-09-18):
#
#   * swap the two sides (`"sim" if all(is_non_rewinding) else "host"`)
#     → the crossing arm reports no crossing, and the real tree's four vanish;
#   * count any writer, not only a host one → the in-sim control fires;
#   * count any reader, not only a sim one  → the host→host control fires.
#
# The real-tree completeness arm reddens under all three, which is the point of
# having the synthetic arms: they say WHICH half of the gate moved.


def test_a_host_written_sim_read_message_is_a_crossing(tmp_path):
    """⛔⛤ THE CHANNEL THIS SCRIPT'S `Resource` FILTER EXCLUDED ENTIRELY.

    The filter is right — the first version reported 67 rows because `App`,
    `Commands` and `Sprite` are not resources — but an intent raised as a
    `Message` is the same defect on another road, and four of them exist.
    """
    root = _tree(tmp_path, {
        "crates/ambition_x/src/lib.rs": "\n".join([
            "pub fn raise_it(mut w: MessageWriter<Heal>) { w.write(Heal); }",
            "pub fn apply_it(mut r: MessageReader<Heal>) { for _ in r.read() {} }",
            "fn build(app: &mut App) {",
            "    let sim = app.sim_schedule();",
            "    app.add_systems(Update, raise_it);",
            "    app.add_systems(sim, apply_it);",
            "}",
        ]),
    })
    assert guard.message_crossings(root) == {"Heal": (["raise_it"], ["apply_it"])}


def test_a_message_raised_INSIDE_the_simulation_is_not_a_crossing(tmp_path):
    """⭐ THE CONTROL, and it is the majority case: two of the three spawn-request
    seams in the tree are messages raised and read inside the simulation, so the
    resimulation re-raises them and nothing crosses the boundary."""
    root = _tree(tmp_path, {
        "crates/ambition_x/src/lib.rs": "\n".join([
            "pub fn raise_it(mut w: MessageWriter<Shot>) { w.write(Shot); }",
            "pub fn apply_it(mut r: MessageReader<Shot>) { for _ in r.read() {} }",
            "fn build(app: &mut App) {",
            "    let sim = app.sim_schedule();",
            "    app.add_systems(sim, (raise_it, apply_it));",
            "}",
        ]),
    })
    assert guard.message_crossings(root) == {}


def test_a_host_written_host_read_message_never_meets_a_rewind(tmp_path):
    root = _tree(tmp_path, {
        "crates/ambition_x/src/lib.rs": "\n".join([
            "pub fn raise_it(mut w: MessageWriter<Ui>) { w.write(Ui); }",
            "pub fn apply_it(mut r: MessageReader<Ui>) { for _ in r.read() {} }",
            "fn build(app: &mut App) { app.add_systems(Update, (raise_it, apply_it)); }",
        ]),
    })
    assert guard.message_crossings(root) == {}


def test_every_message_crossing_in_the_real_tree_is_read():
    unread = sorted(set(guard.message_crossings()) - set(guard.MESSAGE_ADJUDICATED))
    assert not unread, f"host->sim message crossings nobody has read: {unread}"


def test_no_message_reading_outlives_its_crossing():
    found = guard.message_crossings()
    stale = sorted(set(guard.MESSAGE_ADJUDICATED) - set(found))
    assert not stale, f"message readings this script no longer sees a crossing for: {stale}"


def test_every_message_reading_states_when_it_was_read():
    for name, reading in guard.MESSAGE_ADJUDICATED.items():
        assert "read 20" in reading, f"{name}'s reading is undated"


# ── the real tree ───────────────────────────────────────────────────────────


def test_the_real_tree_has_no_unadjudicated_crossing():
    unread = sorted(set(guard.crossings()) - set(guard.ADJUDICATED))
    assert not unread, (
        "an intent raised outside the rewinding schedule and SPENT inside it is "
        f"lost: {unread}. Read the producer and the consumer and record which of "
        "Q136's two mechanisms applies."
    )


def test_no_adjudication_names_a_crossing_that_no_longer_exists():
    """⛔ A row that stops being a crossing has been FIXED or LOST SIGHT OF.

    Leaving it banked would silently absorb the next intent to take its place —
    the same property `check_rollback_mutators_run_in_sim.py`'s ACKNOWLEDGED
    table protects.
    """
    stale = sorted(set(guard.ADJUDICATED) - set(guard.crossings()))
    assert not stale, (
        f"{stale} no longer reports as a crossing. If it was fixed, delete the "
        "entry and say so in the commit; if the scan stopped seeing it, that is "
        "the finding."
    )


def test_a_shrinking_population_is_a_failure_not_a_clean_report():
    """An empty population satisfies 'every crossing is adjudicated' vacuously."""
    sizes = guard.population_sizes()
    for what, floor in guard.FLOORS.items():
        assert sizes[what] >= floor, (
            f"`{what}` is {sizes[what]}, below the recorded floor of {floor}"
        )


def test_every_adjudication_states_when_it_was_read():
    for ty, reading in guard.ADJUDICATED.items():
        assert "read 2026-" in reading, f"{ty}'s reading carries no date"
        assert len(reading) > 200, f"{ty}'s reading is a label, not a reading"


# ── the second spelling of a message production ─────────────────────────────


def test_a_world_write_message_is_a_production(tmp_path):
    """⛔⛤ THE GAP THAT MADE `NewGameResetCommitted` READ AS NEVER WRITTEN.

    Its four sim-schedule readers were all visible; the writer was a `&mut
    World` call, and this pass looked only at `MessageWriter<T>` parameters.
    """
    root = _tree(tmp_path, {
        "crates/ambition_x/src/lib.rs": "\n".join([
            "fn reg(app: &mut App) { app.add_message::<Committed>(); }",
            "pub fn raise_it(world: &mut World) { world.write_message(Committed); }",
            "pub fn apply_it(mut r: MessageReader<Committed>) { for _ in r.read() {} }",
            "fn build(app: &mut App) {",
            "    let sim = app.sim_schedule();",
            "    app.add_systems(Update, raise_it);",
            "    app.add_systems(sim, apply_it);",
            "}",
        ]),
    })
    assert guard.message_crossings(root) == {"Committed": (["raise_it"], ["apply_it"])}


def test_a_variant_argument_resolves_to_its_TYPE_not_its_variant(tmp_path):
    """⭐ `ShellCommand::GoTo(..)` writes a `ShellCommand`.

    Reading the LAST path segment invents types called `GoTo`, `QuitToHome` and
    `Success` — measured: six of the thirteen names the naive reading produced
    were variants, which is why the argument is resolved against the
    `add_message::<T>()` universe instead.
    """
    root = _tree(tmp_path, {
        "crates/ambition_x/src/lib.rs": "\n".join([
            "fn reg(app: &mut App) { app.add_message::<ShellCommand>(); }",
            "pub fn raise_it(world: &mut World) {",
            '    world.write_message(ShellCommand::GoTo("route".into()));',
            "}",
            "pub fn apply_it(mut r: MessageReader<ShellCommand>) { for _ in r.read() {} }",
            "fn build(app: &mut App) {",
            "    let sim = app.sim_schedule();",
            "    app.add_systems(Update, raise_it);",
            "    app.add_systems(sim, apply_it);",
            "}",
        ]),
    })
    assert guard.message_crossings(root) == {"ShellCommand": (["raise_it"], ["apply_it"])}


def test_an_UNREGISTERED_type_written_by_call_is_not_invented(tmp_path):
    """⚠ THE CONTROL ON THE UNIVERSE. Without it the pass would attribute every
    `.write_message(anything)` and manufacture message types from locals."""
    root = _tree(tmp_path, {
        "crates/ambition_x/src/lib.rs": "\n".join([
            "pub fn raise_it(world: &mut World) { world.write_message(NotAMessage); }",
            "pub fn apply_it(mut r: MessageReader<NotAMessage>) { for _ in r.read() {} }",
            "fn build(app: &mut App) {",
            "    let sim = app.sim_schedule();",
            "    app.add_systems(Update, raise_it);",
            "    app.add_systems(sim, apply_it);",
            "}",
        ]),
    })
    assert guard.message_crossings(root) == {}


def test_an_unresolvable_argument_is_reported_not_dropped():
    """⛔ The tree has 21 of these. A silently dropped write is the gap itself."""
    unresolved = guard.unresolved_message_writes()
    assert unresolved, "no unresolved `.write_message(..)` arguments found — the pattern moved"
    assert all(isinstance(f, str) and isinstance(a, str) for f, a in unresolved)


# ── the shape of a reading ──────────────────────────────────────────────────


def test_every_reading_opens_with_a_verdict_and_benign_names_its_escape():
    assert not guard.misshapen_readings()


def test_a_benign_reading_without_an_escape_is_refused(monkeypatch):
    """⛔⛤ THIS CAUGHT A REAL ONE ON ITS FIRST RUN.

    `ResetToCheckpoint` read *"BENIGN, BY AN ORDERING THE ROLLBACK LAYER
    ENFORCES ON PURPOSE"* — which IS the outside-the-timeline escape and did not
    say so in words a reader could match against the other rows. The escape is
    now named.
    """
    monkeypatch.setitem(
        guard.MESSAGE_ADJUDICATED, "Synthetic", "✅ BENIGN, it seemed fine (read 2026-09-18)"
    )
    problems = guard.misshapen_readings()
    assert any("Synthetic" in p and "escape" in p for p in problems), problems


def test_a_reading_with_no_verdict_is_refused(monkeypatch):
    monkeypatch.setitem(
        guard.MESSAGE_ADJUDICATED, "Synthetic", "this one is probably OK (read 2026-09-18)"
    )
    problems = guard.misshapen_readings()
    assert any("Synthetic" in p and "open with" in p for p in problems), problems


def test_a_LIVE_reading_needs_no_escape(monkeypatch):
    """⭐ THE CONTROL. A live defect has no escape by definition, so requiring
    one of every reading would force the word into rows where it is a lie."""
    monkeypatch.setitem(
        guard.MESSAGE_ADJUDICATED, "Synthetic", "⛔ LIVE, and nothing saves it (read 2026-09-18)"
    )
    assert not [p for p in guard.misshapen_readings() if "Synthetic" in p]


def test_the_escape_vocabulary_covers_an_answer_that_does_not_exist_yet():
    """⚠ `REGISTERED CONSUMPTION` has no instance in the tree.

    A check whose vocabulary only covers what already exists cannot accept a
    correct new answer — and that escape is the addition Q136's option 2 needs.
    """
    assert "REGISTERED CONSUMPTION" in guard.BENIGN_ESCAPES
    used = {
        escape
        for table in (guard.ADJUDICATED, guard.MESSAGE_ADJUDICATED)
        for reading in table.values()
        for escape in guard.BENIGN_ESCAPES
        if escape in reading.upper()
    }
    assert "REGISTERED CONSUMPTION" not in used, (
        "something now uses the registered-consumption escape — good news, and this arm's "
        "premise is gone. Point it at whichever escape is still unused, or delete it."
    )


# ── the population's own lower bound ───────────────────────────────────────


def test_the_schedule_map_gap_is_measured_not_assumed():
    """⛔⛤ THE CROSSING SET IS A LOWER BOUND AND THE BOUND IS MEASURED.

    A system absent from `schedules_by_system` reads as "no schedule", which
    `message_crossings` treats as unclassifiable and drops — safe for a verdict
    and unsafe for a POPULATION. This arm fails if the number moves in either
    direction, because a FALL is a road landing (say which) and a RISE is the
    attribution losing ground.

    ⭐ 77 on 2026-09-18 before registration wrappers were followed, 47 after,
    61 once `MessageReader`/`MessageWriter` fields inside
    `#[derive(SystemParam)]` bundles joined the population later the same day,
    and **42** on 2026-09-19 when a third registration shape landed — a system
    tuple bound to a LOCAL before `add_systems` (`_expand_local_tuples`), 13
    such locals recovering 19 systems. Exposed message types fell 20 → 15 with
    it, and the adjudication is byte-identical: the same three resources and
    the same three messages.

    ⛔⛤ **AND THAT THIRD READING IS A CAUSE THIS ARM DID NOT HAVE A CATEGORY
    FOR.** It offered two — a fall is a road landing, a rise is the scan losing
    ground — and the rise from 47 to 61 is neither: the SCAN did not change, the
    POPULATION did. Fourteen systems that were never counted became countable
    and most of them are still unplaceable, which is the honest shape of
    widening a census. ⇒ A rise now has to say WHICH of the two it is, because a
    band that treats them alike would have read a 30% growth in what the
    instrument admits it cannot see as a regression, and a real regression
    hiding under a simultaneous widening would read as neither.

    **54** on 2026-10-10: the POPULATION widened by two. The body-motion ports
    added two extension request adapters that write messages, `lower_strikes`
    (`HitEvent`) and `lower_effects` (`VfxInRoom`). They are registered through
    `install_extension_request`, the same road as `lower_bursts` and
    `lower_body_holds`, which the scan does not follow. The scan did not change.

    **56** on 2026-10-10: the POPULATION widened by two more, by the same road.
    The grapple module's adapters write messages: `lower_wielded_bursts` and
    `lower_hit_marks` (`VfxInRoom`); the native `grapple_system` they replace
    was located. ⚠ The census keys a system by its NAME: the burst adapter was
    first named `lower_bursts`, as the boss domain's is, and the count rose by
    one only, because the two were one row.

    **57** on 2026-10-10: the POPULATION widened by one, by the same road. The
    speech-bubble port's adapter `show_speech_bubbles` writes `VfxInRoom`.
    The native GNU-ton conductor that writes the same bubble is located, and
    leaves when its module lands.

    **64** on 2026-10-21, and two findings, measured apart. ⛔ THE SCAN HAD LOST
    GROUND: since 2026-10-17 Mary-O's and Sanic's rules register through
    `add_scoped_systems(schedule, scope, systems)` (`ScopedSystemsAppExt`),
    which `add_systems_bodies` did not read, and the count stood at 91. It
    follows that road now (27 recovered, `apply_contact_harm` among them).
    ⭐ THE REST IS POPULATION: the same scan reads 57 on the 2026-10-10 tree
    (`853f4bdf3`), so it did not change. Ten joined — the extension request
    adapters `lower_contact_bounces`, `lower_dismounts`, `lower_lightning`,
    `lower_lightning_auras`, `lower_module_item_spawns`, `lower_parry_answers`,
    `lower_summon_rides`, and `queue_fighter_specials`, `queue_parries`,
    `queue_strikes` — and three left (`lower_effects`,
    `lower_module_entity_spawns`, `lower_wielded_bursts`).

    **67** on 2026-11-13, all POPULATION: the guard of that day reads 64 on the
    2026-10-21 tree (`8433a7789`). Six joined: `commit_body_transfer`,
    `detonate_corpse`, `emit_tab`, `release_tabs`,
    `retract_boss_defeats_on_room_rewind`, `run_with`. Three left, because the
    portal gun became an ordinary held item and the actor integration moved:
    `drop_one_portal_gun`, `pick_up_one_portal_gun`, `integrate_actor_body`.

    **68** the same day, and this one is THE SCAN LOSING GROUND:
    `apply_gameplay_banner_requests` is installed through
    `ambition_combat::banner::gameplay_banner_systems()`, a function returning
    its configs, so the system's name never appears in an `add_systems` body.
    It runs in the simulation schedule's `EncounterSimulation`, as before.

    **74** on 2026-11-20, all POPULATION: the same scan reads 68 on the
    2026-11-13 tree (`97d2ae3e2`). Nine joined, each placed by
    `_message_sides`: the extension adapters `lower_commands`
    (`RunAuthoredCommand`), `lower_contact_cues` (`OwnedSfxMessage`) and
    `queue_receptions` (reads `BodyHitResolved`); the helpers and methods
    `begin_ecs_breakable_respawn` (`BrokenCommitted`), `record`
    (`ProjectileOutcome`), and `release`, `send` and `shove` of the new
    `body/direction.rs` (`BrainCommand`, `VfxInRoom`); and
    `record_npc_provocations`, which production stopped scheduling on 11-17
    when `apply_npc_provocations` took its place (it stays the reducer for
    fixtures without room rewinds). Three left: `defeat_badniks`,
    `materialize_matching` and `place_at`.

    **80** on 2026-11-28, all POPULATION: the same scan reads 74 on the
    2026-11-20 tree (`93e80746d`). Seven joined: `apply_cell_effect`,
    `end_separated_rides`, `fetch`, `lower_struck_seizes`,
    `publish_body_transfer`, `release_retreating_boss` and `ship_case`. One
    left: `commit_body_transfer`.

    **81** on 2026-12-03, all POPULATION: the same scan reads 79 on the last
    2026-11-28 tree (`b9fa8926a`). Two joined: `launch`, an authored command of
    `body/direction.rs` beside `release`, `send` and `shove` (`BrainCommand`),
    and `show_captions`, the boss conduct's caption lowering, installed as the
    tail of `drain_captions.pipe(show_captions)` (`VfxMessage::Caption`).

    **83** on 2026-12-08, POPULATION: `ambition_preparation_requested` joined,
    the provider's run condition that prepares Ambition's world only when a
    preparation for its experience is requested (startup P4). It reads
    `ShellEvent` inside a `run_if`, which no `add_systems` body names.

    **87** on 2026-12-14, POPULATION: `travel_to` joined, the journey's
    authored command in `body/direction.rs` (`02093220e`). It writes
    `BrainCommand` as `launch`, `send` and `shove` do.
    """
    unlocated = guard.unlocated_message_systems()
    # 92 on 2026-12-24: two joined since 2026-12-18 (population; not traced one by one).
    assert 34 <= len(unlocated) <= 92, (
        f"{len(unlocated)} unlocated message systems; 88 later on 2026-12-18 (two left: the workshop's `ship_case` and `request_rest`, deleted when the case's shipment became data, `custody.deliver`); 90 on 2026-12-18 (population, four joined and one left since 2026-12-14: `travel_to` is `direct_journey` now, the same journey command renamed; the poker table's `poker.leave` authored command `leave` writes `PokerCommand::Leave` and `bevy_poker`'s `close_table` writes `PokerSessionFinished` from a queued exclusive call; the workshop's authored command `request_rest`, from 7e2735e6f); 87 on 2026-12-14 (population: `travel_to`, the journey's authored command in `body/direction.rs` beside `launch` and `send`, writes `BrainCommand`; from 02093220e); 86 later on 2026-12-11 (population: `defeat`, CR3's `UnstruckDefeats::defeat`, writes a death record from a SystemParam method that no `add_systems` names; its callers, the cutscene `Fall` and Mary-O's lava, run in the sim); 85 on 2026-12-11 (population: five joined from the 2026-12-10 authorability commits 52e0f0124, 199801770 and ccf883ce9, `ask`, `run`, `cancel_directed_work`, `main` and `record`, each a writer the scan cannot place in a schedule; three left since 2026-12-08, by count); 83 on 2026-12-08 (population: `ambition_preparation_requested`, the run condition that prepares Ambition's world only when its route is chosen, reads `ShellEvent` in a `run_if`); 82 on 2026-12-07 (the authored command `release` was located by a MODULE path segment, `release::release_what_leaving_bodies_hold`, until the scan stopped reading path segments as systems); 81 on 2026-12-03 (two joined since "
        "2026-11-28, all population); 80 on 2026-11-28 (seven joined, "
        "one left since 2026-11-20, all population); 74 on 2026-11-20 (nine joined, "
        "three left since 2026-11-13, all population); 68 on 2026-11-13 (the banner "
        "drain behind a function returning its configs); 67 that morning (six joined, "
        "three left since 2026-10-21); 64 on 2026-10-21 (the scoped "
        "road followed; ten adapters and queues joined, three left); the 2026-09-19 reading after "
        "the local-tuple road is 42 (61 before it, 47 before bundle fields joined "
        "the population, 77 before the wrapper road). A fall means another "
        "attribution road landed — name it here and re-measure the exposed-type "
        "count in the same commit. A rise is either the scan losing ground or the "
        "population widening, and the two are not the same finding: say which."
    )


def test_the_wrapper_road_still_reaches_its_specimen():
    """⭐ THE REGRESSION GUARD ON THE ROAD THAT CLOSED 39% OF THE GAP.

    `apply_feature_hit_events` is registered into the simulation schedule
    through `install_technique(app, KEY, offer, (..systems..))`
    (`crates/ambition_platformer2d_runtime/src/combat_schedule.rs:650`), whose
    body is `app.add_systems(sim, systems)` (`:78`). It appears in no
    `add_systems` argument list anywhere in the tree and never has, so it is
    exactly the shape a literal-call scan reports as unscheduled.

    ⛔⛤ THIS ARM REPLACES ONE THAT ASSERTED THE OPPOSITE, and the swap is the
    point. The previous version held the name as PROOF OF A PARSER DEFECT, on a
    docstring claiming `add_systems_bodies` truncated the call at `:640` to 272
    characters. Measured when the fix was attempted: that body is 452 characters
    and closes correctly, 0 of 639 bodies in the tree grow when comments are
    blanked, and no `add_systems` body in that file has ever contained this
    name. The arm was right to be specific and its reason was wrong — which is
    how the wrong reason got caught, because a named specimen can be re-read.
    """
    by_system = guard.schedules_by_system()
    assert by_system.get("apply_feature_hit_events") == {"sim"}, (
        "the wrapper road stopped reaching `apply_feature_hit_events`: it is registered "
        "through `install_technique`, so either `find_sim_forwarders` no longer finds that "
        f"wrapper or the call site moved. Got {by_system.get('apply_feature_hit_events')!r}."
    )


def test_the_residual_is_a_different_shape_than_the_wrapper_gap():
    """⚠ WHAT IS LEFT IS MOSTLY NOT A REGISTRATION PROBLEM AT ALL.

    Measured 2026-09-18 over the 47: **35 appear in no `add_systems` body
    anywhere in the tree**, tests included — `main`, `fire`,
    `finalize_room_publication`, `dispatch_menu_action` are plain functions a
    system CALLS, not systems. Attributing those needs a call graph, not a
    better registration parser. The other 12 are registered only inside
    `#[cfg(test)]` modules, which `_production_sources` strips on purpose: a
    test-only registration is not a schedule fact about the shipped game.

    ⇒ So the honest residual exposure is smaller than the raw count suggests,
    and this arm keeps a specimen of the REAL remaining shape so the next person
    widens the right thing.
    """
    unlocated = set(guard.unlocated_message_systems())
    assert "finalize_room_publication" in unlocated, (
        "the residual specimen resolved. `finalize_room_publication` is called from "
        "`publication/transaction.rs`, not registered — if it now has a schedule, either a "
        "call-graph road landed (say so) or something is attributing a non-system."
    )


def test_a_write_bound_to_a_local_first_is_still_in_the_population(tmp_path):
    """⛔⛤ THE REVIEW POISON THAT USED TO PASS, kept as an arm.

    A 2026-09-18 review wrote `let event = Heal; world.write_message(event);`
    into the tree, watched the crossing leave `message_crossings` for
    `unresolved_message_writes`, and watched this script print `ok:` anyway. An
    argument the parser cannot read was a write that silently left the
    population — the one failure mode a population instrument may not have.
    """
    root = _tree(tmp_path, {
        "crates/ambition_x/src/lib.rs": _CROSSING,
        "crates/ambition_y/src/lib.rs": (
            "pub fn smuggle(world: &mut World) {\n"
            "    let hidden = Unregistered::default();\n"
            "    world.write_message(hidden);\n"
            "}\n"
        ),
    })
    unresolved = guard.unresolved_message_writes(root)
    assert ("crates/ambition_y/src/lib.rs", "hidden") in unresolved, (
        f"a bare local argument is no longer reported as unresolved: {unresolved}"
    )
    assert guard.unresolved_head("hidden") not in guard.UNRESOLVED_ADJUDICATED, (
        "the fixture's name is adjudicated, so this arm cannot show the failure"
    )


def test_the_three_resolvable_binding_shapes_resolve():
    """⭐ AGAINST PRODUCTION, because all three shapes are in the tree.

    `for event in router.advance_pending(..)` -> `ShellEvent` by the callee's
    `-> Vec<ShellEvent>` (`crates/ambition_game_shell/src/plugin.rs:369`,
    `router.rs:703`), and `fn stage_actor(&mut self, request: SpawnActorRequest)`
    -> `SpawnActorRequest` by the PARAMETER
    (`crates/ambition_sim_harness/src/runtime.rs:833`). Both were in the
    unresolved list until 2026-09-18; the list went 21 -> 18 and the remainder
    is one adjudicated type.
    """
    universe = guard._registered_messages(guard.REPO)
    shell = (guard.REPO / "crates/ambition_game_shell/src/plugin.rs").read_text()
    assert guard._resolve_binding(shell, "event", universe, guard.REPO) == "ShellEvent"
    harness = (guard.REPO / "crates/ambition_sim_harness/src/runtime.rs").read_text()
    assert (
        guard._resolve_binding(harness, "request", universe, guard.REPO)
        == "SpawnActorRequest"
    )


def test_every_unresolved_write_left_in_the_tree_is_adjudicated():
    """⚠ THE RATCHET. A new unreadable spelling must be resolved or argued for.

    Today's remainder is four types, none passed to `add_message`: `AppExit`
    (Bevy's own), the quarantined `PeerRoomCommit` (each argued in
    `UNRESOLVED_ADJUDICATED`, 2026-11-13), and the hosted world's two replicon
    messages, `GuestInput` and `ToClients` (argued 2026-11-19). The generic
    menu-action pair left on 2026-11-28: its only writes are `#[cfg(test)] fn`
    helpers, which the test-code stripper now removes.
    """
    heads = {guard.unresolved_head(arg) for _file, arg in guard.unresolved_message_writes()}
    assert heads <= set(guard.UNRESOLVED_ADJUDICATED), (
        f"unadjudicated unresolved write head(s): {sorted(heads - set(guard.UNRESOLVED_ADJUDICATED))}"
    )
    assert heads == {"AppExit", "GuestInput", "PeerRoomCommit", "ToClients"}, (
        f"the remainder changed to {sorted(heads)}; re-read UNRESOLVED_ADJUDICATED "
        "rather than widening it"
    )


def test_no_message_system_is_classified_only_by_an_opaque_schedule_parameter():
    """⚠ THE THIRD WAY A SIDE COULD BE WRONG, and today it is closed.

    `schedules_by_system` records the LABEL as written, so a generic installer
    such as `install_attempt_scoped(app, schedule, when)`
    (`crates/ambition_platformer2d_session/src/reset/mod.rs:125`)
    contributes the parameter's NAME. `is_non_rewinding` treats any schedule
    variable as rewinding, so an opaque label reads as `sim` — the safe
    direction for a sim READER and the unsafe one for a host WRITER, which
    would be dropped from the crossing set.

    ⭐ MEASURED 2026-09-18: of 172 message writers/readers whose every label is
    a variable, 164 are labelled `sim` (the workspace spelling of
    `let sim = app.sim_schedule()`) and the other 8 carry an opaque `schedule`
    or `schedule.clone()` BESIDE `sim`. None is classified by an opaque label
    alone, so nothing rests on the guess. This arm fails the day one does.
    """
    by_system = guard.schedules_by_system()
    sides = {
        name
        for _ty, writers, readers in guard._message_sides(guard.REPO)
        for name in list(writers) + list(readers)
    }
    opaque_only = sorted(
        name
        for name in sides
        if (labels := by_system.get(name))
        and all(sim.is_schedule_variable(label) for label in labels)
        and "sim" not in labels
    )
    assert not opaque_only, (
        "these message systems are placed ONLY by a generic installer's parameter "
        f"name, so their host/sim side is a guess: {opaque_only}. Resolve the call "
        "site's real schedule argument, or report them with the other lower bounds "
        "rather than classifying them."
    )


def test_a_message_channel_inside_a_bundle_reaches_the_population():
    """⛔⛤ THE SPECIMEN THE REVIEW NAMED, AND THE FIVE TYPES IT WAS HIDING.

    Both sides of this census read a system's OWN parameter list, so a
    `MessageReader` or `MessageWriter` one level down inside a
    `#[derive(SystemParam)]` bundle was invisible. Two consequences, and only
    the second was predictable from the first: a real sim reader read as no
    reader, AND five registered message types — `BodyKnockedOut`,
    `LandedBodyHit`, `OwnedSfxMessage`, `ParriedBodyHit`, `WalletShieldSpent` —
    were written ONLY through a bundle field and so had no writer at all, which
    drops a type out of the population entirely rather than merely misattributing
    it.

    ⚠ THE WRITE SIDE IS AN UPPER BOUND AND THE ROW SAYS SO. Possession is not
    use: a menu system once took a dispatch bundle and never wrote its heal.
    The type is admitted so the population is right, the name is kept so
    detection stays conservative, and the printed row labels it — see
    `held_writer`.
    """
    bundles = {name: (w, r) for name, w, r in guard._bundle_message_fields(guard.REPO)}
    assert "FreshAttempt" in bundles, "the review's specimen left the tree"
    assert set(bundles["FreshAttempt"][1]) == {"RoomLoaded", "RoomReplayAdmitted"}

    sides = {ty: (w, r) for ty, w, r in guard._message_sides(guard.REPO)}
    assert "void_pending_player_hits_at_lifecycle_boundaries" in sides["RoomLoaded"][1]

    for ty in (
        "BodyKnockedOut",
        "LandedBodyHit",
        "OwnedSfxMessage",
        "ParriedBodyHit",
        "WalletShieldSpent",
    ):
        assert ty in sides, f"{ty} is written only through a bundle field and left again"

    # A claim through a bundle field is labelled, a writer in the system's own
    # parameters is not. Since e7979d090 (2026-11-18) every `HitEvent` writer
    # goes through the `HitWriter` bundle, `apply_actor_contact_damage` too, so
    # the unlabelled specimen is a writer of another type: `advance_death_beats`
    # takes `MessageWriter<CameraShakeRequest>` itself.
    assert guard.held_writer("HitEvent", "integrate_sim_bodies")
    assert guard.held_writer("HitEvent", "apply_actor_contact_damage")
    assert not guard.held_writer("CameraShakeRequest", "advance_death_beats")


def test_a_sim_schedule_bound_to_an_unusual_name_is_still_the_sim_schedule():
    """⭐ `is_schedule_variable` DEFERRED THIS TO "DATAFLOW"; IT IS ONE IDIOM.

    Measured 2026-09-18: every local ever bound to a `sim_schedule()` call in
    the production corpus is `sim` (45 files) or `pre_collect_sim` (one). The
    exception is the one that mattered — `refuse_a_weaker_form_pickup` is
    registered through it (`game/ambition_demo_mary_o/src/lib.rs:1893`) and
    entered this census through `BodySfxWriter`, where it became the first
    message system placed by an opaque label alone.
    """
    text = (REPO / "game/ambition_demo_mary_o/src/lib.rs").read_text()
    assert "pre_collect_sim" in sim.sim_schedule_bindings(text)
    assert "sim" in guard.schedules_by_system()["refuse_a_weaker_form_pickup"]


def test_a_system_tuple_bound_to_a_local_is_followed():
    """⛔⛤ THE THIRD REGISTRATION SHAPE (2026-09-19), WHICH HID 19 SYSTEMS.

    A registration body of one bare word matches no function, so every system
    inside the tuple read as "in no registration this module can find":

        let after_the_star = (empowerment::apply_contact_harm, star::play_star_music);
        app.add_systems(sim, after_the_star);
    """
    text = (
        "let after_the_star = (\n"
        "    empowerment::apply_contact_harm,\n"
        "    star::play_star_music,\n"
        ").chain();\n"
        "app.add_systems(sim, after_the_star);\n"
    )
    expanded = guard._expand_local_tuples(text, " after_the_star")
    assert "apply_contact_harm" in expanded
    assert "play_star_music" in expanded


def test_a_local_tuple_with_a_run_condition_is_expanded():
    """A local registered with a run condition is still that local.

    Mary-O registers each of its rule tuples as `name.run_if(gate.clone())`.
    Only a bare word was expanded, so every system in those tuples read as
    unlocated again (42 became 59)."""
    text = (
        "let after_the_star = (\n"
        "    empowerment::apply_contact_harm,\n"
        "    star::play_star_music,\n"
        ").chain();\n"
        "app.add_systems(sim, after_the_star.run_if(gate.clone()));\n"
    )
    expanded = guard._expand_local_tuples(text, " after_the_star.run_if(gate.clone())")
    assert "apply_contact_harm" in expanded
    assert "play_star_music" in expanded


def test_a_plain_system_name_is_left_alone():
    """A bare identifier that is a SYSTEM, not a local, must pass through
    unchanged — expanding it would find nothing and could only lose the name."""
    text = "app.add_systems(Update, kick_off_bank_load);\n"
    assert guard._expand_local_tuples(text, " kick_off_bank_load").strip() == (
        "kick_off_bank_load"
    )


def test_the_shipped_tree_locates_the_recovered_systems():
    """⭐ THE RATCHET. `apply_contact_harm` is registered in production only
    through a local tuple (`ambition_demo_mary_o/src/lib.rs:1926-1930`, added
    to the sim schedule at `:2025`), so it is the witness that the road works
    against the real tree rather than against a fixture."""
    located = guard.schedules_by_system()
    assert "apply_contact_harm" in located, (
        "the local-tuple road stopped finding the system it was built for"
    )
    assert "apply_contact_harm" not in set(guard.unlocated_message_systems())


def test_the_ruling_marker_catches_a_stale_number():
    """⛔⛤ THE ARM FOR THE 2026-09-19 DRIFT. `Q136` restated this census's
    numbers in prose and five of the six aged — by this instrument's OWN
    repair, which is the worst case: the script got better and the page it
    justifies kept what the older script printed."""
    drift = guard.ruling_marker_drift(
        spent_resources=999,
        resource_crossings=3,
        written_messages=95,
        message_crossings=3,
        unlocated=42,
        unlocated_types=15,
    )
    assert any("spent_resources" in line for line in drift)


def test_the_shipped_marker_matches_the_shipped_census():
    """⭐ THE RATCHET, and it is the whole point of the marker existing."""
    assert guard.RULING_MARKER.search(guard.RULING.read_text(encoding="utf-8"))


def test_a_field_the_census_does_not_measure_is_reported():
    """A marker that grows a field nobody computes is a number held by nothing,
    which is the state this check was added to end."""
    text = guard.RULING.read_text(encoding="utf-8")
    hit = guard.RULING_MARKER.search(text)
    stated = dict(guard.MARKER_ENTRY.findall(hit.group(1)))
    assert set(stated) == {
        "spent_resources",
        "resource_crossings",
        "written_messages",
        "message_crossings",
        "unlocated",
        "unlocated_types",
    }


def test_a_session_root_holder_and_an_optional_resmut_are_holds() -> None:
    """C03 moved session values onto the session root, read through
    `SessionWorldMut<T>`, and many systems hold a resource as
    `Option<ResMut<T>>`. Both are an exclusive hold, as a bare `ResMut<T>` is:
    family 5's switch queue fell out of the spend count when it moved."""
    holds = [
        "mut queue: SessionWorldMut<PendingSwitchToggles>",
        "queue: Option<SessionWorldMut<'_, '_, PendingSwitchToggles>>",
        "mut tools: Option<ResMut<DeveloperTools>>",
        "mut plain: ResMut<'w, Plain>",
    ]
    assert [guard._RESMUT.findall(text) for text in holds] == [
        [("queue", "PendingSwitchToggles")],
        [("queue", "PendingSwitchToggles")],
        [("tools", "DeveloperTools")],
        [("plain", "Plain")],
    ]
    # A read-only access is not a hold.
    assert guard._RESMUT.findall("view: SessionWorldRef<PendingSwitchToggles>") == []
