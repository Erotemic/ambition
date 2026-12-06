#!/usr/bin/env python3
r"""A resource written from a NEW second file must be adjudicated, not merely land.

⛔⛔ **THE CENSUS EXISTED, PRINTED ITS SHORTLIST, AND NO LANE RAN IT.**
`multi_writer_resource_census.py` answers *"which `Resource`s are written from
more than one file"* — the writer-side shape of a duplicated authority — and its
own tests only ever ran it over hand-built `tmp_path` corpora. So the number it
prints was a number somebody had to go and look at, and nothing noticed when a
resource joined the list. MEASURED 2026-09-17: **102 types** across 1,294
production files.

⚠ **THIS IS A RATCHET ON THE POPULATION, NOT A VERDICT ON IT.** The census
docstring is emphatic that multi-writer is NOT a defect by count, with two
measured cases that came out opposite ways, and nothing here contradicts that. 94
of the 102 are UNADJUDICATED and this check says so on every green run — the split
is printed by the run itself, so read it there rather than from this paragraph.
What the check enforces is that the set and the per-type writer counts cannot
move without somebody editing this file.

⛔⛤ **85 -> 82 ON 2026-09-17, BECAUSE THE CENSUS WAS READING PROSE.** `ResMut<T>`
in a comment is not a writer, and three of the 85 were ENTIRELY an artefact of
one: `AcceptedCheckpointRestore`, `PortalTuning` and `PortalViewer` each had a
single real writer plus a paragraph SAYING SO — *"it was `ResMut<PortalTuning>`
registered"*, *"took `ResMut<AcceptedCheckpointRestore>` and
`ResMut<PendingLifecycleCommit>`"*. Nine more shed a phantom writer file, and the
type population held a `R` and a `_`, from `Res<R>/ResMut<R>` in a doc comment
and `Option<ResMut<_>>` in a line comment. A census parsing prose does not fail;
it invents. ⇒ The worst of it landed in exactly the class this docstring sends
people to FIRST: `AcceptedCheckpointRestore` is rollback-registered, so the
highest-priority shortlist was pointing at a duplication that did not exist.

⚠ **AND THE OTHER HALF WAS THREE WAYS OF NOT SEEING A TEST MODULE AT ALL.** The
shared stripper matched `#[cfg(test)]` then `\s*mod NAME {`, which misses a `///`
between the two (2 sites), a visibility (`pub(crate) mod tests`, 1 site) and any
cfg PREDICATE rather than the bare attribute (`all(test, …)`, 16 sites) — 18
test-only modules read as production. That is how `Captured`, a type the census's
own docstring lists as multi-writer ONLY because a fixture wrote it, got a second
writer, and it is why `CausalRecording` was ratcheted at 7 writers when two of
them were fixtures. ⇒ `#[cfg(any(test, feature = "test-support"))]` is
deliberately still NOT stripped: that module ships when the feature is on, and
over-cutting hides production facts from a census that exists to find them. Both
fixes are in `scripts/lib/`, one owner each: `rust_source.strip_comments` and
`test_paths.strip_test_modules`.

⛔⛔ **82 -> 102 THE SAME DAY, BECAUSE THE CENSUS KNEW ONE OF THE TWO WAYS BEVY
HANDS OUT A MUTABLE RESOURCE.** It read `ResMut<T>` parameters and not
`world.resource_mut::<T>()`. Nineteen types were not on the shortlist at all
(`LocalSessionOwnership`, `ShellRouteCatalog`, `ConstructionSchemaCatalog`, …)
and twenty-one gained writers. ⭐ And the missing files were not a random sample,
which is why this mattered more than the count: an exclusive-world system is what
a COMMIT EXECUTOR is, so the road this shape hid was the destructive one —
`rollback_ggrs/lifecycle_commit.rs` clears `PendingLifecycleCommit` and
`RoomTransitionLoadState`, `session/reset/mod.rs` reaches `AmbitionGameSave`,
`AuthoredOccurrences`, `QuestRegistry` and `GameplayBanner`. **The census was
blind to the systems that SPEND the state it was auditing.**

⚠ A third shape, a `&mut T` PARAMETER, is measured and deliberately NOT counted:
it would take the shortlist to 109, and unlike the other two it is ambiguous —
`fn grant(items: &mut OwnedItems, ..)` may be a second authority or the one
owner's helper, and only the call sites say which. Check it by hand when
adjudicating; the census's `writers` docstring carries the numbers.

⭐ **WHERE TO SPEND AN ADJUDICATION FIRST, AND THE TABLE IS NO LONGER CARRIED BY
HAND.** **THE RUN PRINTS IT NOW — there is no number here to
go stale.** As of 2026-09-18 that queue is SPENT: every rollback-registered
multi-writer type the parse can see carries a verdict. ⚠ Which is not the same as
clean — the parse is a LOWER BOUND, so a row registered through any
non-turbofish form was never in the queue to begin with, and the remaining
unadjudicated majority is simply not rollback-registered. Every invocation ends with a line naming the multi-writer types that
are also rollback-registered and still carry no verdict; those are the ones where
a second writer is a DIVERGENCE rather than a design smell.

⛔⛤ **IT USED TO BE PROSE HERE AND IT WENT STALE FIVE TIMES ON 2026-09-18
ALONE** — "21 of the 102", then 31, eight, seven, six, five, four. Every
restatement was correct when written and wrong within the hour, because the
number counts VERDICTS and verdicts are exactly what this campaign spends. The
intersection itself never moved once. ⇒ A number that changes every time somebody
does the work cannot live in a docstring; see `rollback_registered_shortlist`.

What the intersection buys is that a second writer there is a DIVERGENCE rather
than a design smell. The 37 is a LOWER BOUND and carries
its instrument: it is the intersection with the type names in `rollback_*::<T>` /
`declare_rollback_derived_*::<T>` turbofish calls across `crates/` and `game/`,
which parses 396 such names where the registry itself holds 491 rows — every row
registered through a non-turbofish form is invisible to it. ⚠ Both numbers moved
(95 -> 396 parsed, 21 -> 37 intersecting) and neither move is growth in the tree:
the earlier parse was narrower. ⇒ Re-derive rather than quote, with:

    python3 - <<'EOF'
    import sys, re, subprocess, pathlib
    sys.path.insert(0, "scripts")
    from scripts.checks import check_multi_writer_resources_are_adjudicated as guard
    files = subprocess.run(["git","ls-files","crates/**/*.rs","game/**/*.rs"],
                           capture_output=True, text=True).stdout.split()
    pat = re.compile(r"\b(?:rollback_[a-z_]+|declare_rollback_derived_[a-z_]+)"
                     r"::<\s*(?:[A-Za-z0-9_]+::)*([A-Za-z_][A-Za-z0-9_]*)")
    names = {m.group(1) for f in files
             for m in pat.finditer(pathlib.Path(f).read_text(errors="replace"))}
    print(sorted((set(guard.BASELINE) & names) - set(guard.ADJUDICATED)))
    EOF Joining the writers' WRITE TARGETS narrows it again — which field or
method do two of a type's writer files both reach for:

    python3 scripts/measure/multi_writer_resource_census.py --shared-targets

⛔⛤ **THAT COMMAND EXISTS BECAUSE THE HAND-WRITTEN VERSION OF THIS TABLE WAS
WRONG IN FOUR PLACES, DISCOVERED 2026-09-17 WHILE CITING IT.** It read
`AmbitionGameSave 14 writers` beside a baseline of 17 — the column was a
per-target count wearing the word "writers", so the same word carried two
reference points on one screen. `OwnedItems 4 writers -> grant()` is 2 of 10.
`BaseGravity, RoomTransitionCooldown, VersusMatch -> nothing shared` was true of
one of the three: `RoomTransitionCooldown` shares `remaining`, and both of
`VersusMatch`'s writers replace THE WHOLE RESOURCE with `*state = ..`, which is
the least separable shape there is. What the run prints today, for the types that
already carry a verdict or are named below:

    AmbitionGameSave        18 files  data_mut 14 (14 certain), data 11  ROUTED
    OwnedItems               9 files  grant 2
    QuestRegistry            7 files  push_event 4, quests 2
    PendingLifecycleCommit   7 files  record 2, take 2                   ADJUDICATED
    RoomTransitionLoadState  5 files  active 4 (3 certain)
    SlotInteractionState     4 files  primary_mut 2 (2 certain)          ADJUDICATED
    BaseGravity              4 files  nothing shared
    ActiveConversation       2 files  close 2                            ADJUDICATED
    ClockState               2 files  time_scale 2 (2 certain)           ADJUDICATED
    PossessionState          2 files  home 2, possessed 2                ADJUDICATED
    VersusMatch              2 files  *<the resource> 2 (2 certain)

⚠ **"CERTAIN" IS THE HONEST HALF OF A COUNT NO REGEX CAN FINISH.** A call through
a `ResMut` binding may read (`save.data()`) or write (`save.data_mut()`), so the
mode reports both the files that TOUCH a target and the subset whose access is
mutation-shaped. Read the wide number as *where to look* and the narrow one as
*where a write is certain*. Neither is the type's writer count.

⚠ **AND THE OBVIOUS READING OF THE TABLE IS WRONG.** *"They all go through one
method, so it is one authority"* holds for `grant`, which clamps unique items —
the policy is INSIDE the method. It does not hold for `data_mut()`, which hands
out `&mut` to the whole save: that is thirteen authorities with one door. And it
does not hold for a thin setter either: `close()` is `self.live = None`, so what
makes `ActiveConversation` correct is that its two callers fire on DIFFERENT
EVENTS and each has its own witness — which is the `CutRopeBossArenaState` test,
not the accessor count.

⭐ **THE DISCRIMINATOR THAT ACTUALLY SETTLED ONE WAS NEITHER: ASK WHO CAN ARM THE
FACT.** `SlotInteractionState` has four writers over one door, and it is correct
because exactly ONE of them can make a gesture live and the other three can only
clear — so no ordering among them changes what a reader sees. That question
(*which writers can move the value AWAY from its resting state?*) separates the
verdicts below better than the accessor, the field, or the count does.

⇒ **WHAT TO DO WHEN IT REDDENS**, in the census's own words: ask what READS the
fact and whether an ambiguity in it can reach a DECISION; then poison one writer
and run the test that should care. A green poison means nothing tests the fact OR
another writer is covering, and only the second is a finding. If the new writer is
correct, add it here with the reason. If it is not, it is a duplicate authority
that was one commit old when you found it — which is the cheapest moment this
repository ever gets.

⛔ A count that DROPS fails too, and on purpose: a baseline nobody has to lower is
a baseline that stops describing the tree. Lowering it in the commit that removed
the writer is how the number keeps meaning something.
"""

from __future__ import annotations

import sys as _sys
from pathlib import Path as _Path
_sys.path.insert(0, str(_Path(__file__).resolve().parents[2]))
_sys.path.insert(0, str(_Path(__file__).resolve().parents[1]))

import pathlib
import re
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent.parent))
from scripts.measure import multi_writer_resource_census as census  # noqa: E402

#: `{type: how many production files write it}`, MEASURED 2026-09-17 at
#: `fb2cde38f` with the corrected test-region cut. The count is part of the baseline because a set alone cannot see
#: a 15-writer resource becoming a 16-writer one, which is the growth that
#: matters most.
#:
#: ⭐ One row has moved since: `SeatRawFrames` 7 -> 6 on 2026-09-18, when the two
#: `drive_slot_frame` bodies (`rollback_ggrs/src/session.rs` and
#: `runtime/src/input_drive.rs`, picked apart by `#[cfg(feature = "rollback")]`)
#: were collapsed onto the lower one.
#:
#: ⚠⛤ **AND THAT IS WHAT A COLLAPSE LOOKS LIKE THROUGH A FILE-GRANULAR
#: INSTRUMENT: SMALLER THAN IT WAS.** Two duplicated arms were removed and
#: exactly ONE row moved. `SlotControls` and `SlotControlLatches` did not,
#: because the same `session.rs` still writes them from `publish_ggrs_input` and
#: `capture_latched_local_input` — the backend's own roads, which were never the
#: duplicate. ⇒ A ratchet on file counts cannot score a de-duplication, and a
#: flat row here is not evidence that nothing was collapsed. The warning this
#: script prints about one-other-FILE versus one-other-WRITER is the same
#: sentence read from the other end.
#: ⛔⛤ **A COUNT IS NOT AN IDENTITY, AND THIS TABLE HELD ONLY COUNTS UNTIL
#: 2026-09-18.** `dict[str, int]` let a type lose one real writer and gain a
#: different, unrelated one in the same run — the count held, so the ratchet read
#: clean forever. DEMONSTRATED, not argued: replacing one of `AmbitionGameSave`'s
#: 18 writer files with a fabricated path left this guard green, printing the same
#: `ok` line and the same `UNADJUDICATED: 0`. That matters because EVERY verdict
#: in [`ADJUDICATED`] argues from the SPECIFIC files it names, so a silent
#: substitution at constant cardinality rots the citations with nothing to flag
#: it. The existing arms could not see it either: both change the COUNT
#: (add-without-remove, remove-without-add), and neither tests a same-cardinality
#: swap. Found by CalculexAmbition.
#:
#: ⭐ THE FILE SET IS NOW THE ONE OWNER and the count is `len()` of it, rather
#: than a second recorded fact that can disagree with the first — which is the
#: rule this whole census exists to enforce, applied to the census.
BASELINE: dict[str, tuple[str, ...]] = {
    "PlatformerAuthoredCatalogRegistry": (
        "crates/ambition_platformer2d_provider/src/authoring.rs",
        "game/ambition_content/src/reload.rs",
    ),
    "ConfirmedFrameBoundary": (
        "crates/ambition_hosted_world/src/room_rollback.rs",
        "crates/ambition_platformer2d_rollback_ggrs/src/session.rs",
    ),
    "Time": (
        "crates/ambition_hosted_world/src/room_rollback.rs",
        "game/ambition_app/src/dev/frame_step.rs",
    ),
    "BagChangesSinceCheckpoint": (
        "crates/ambition_platformer2d_items/src/committed_bag.rs",
        "crates/ambition_platformer2d_items/src/inventory.rs",
        "crates/ambition_platformer2d_items/src/narrative.rs",
        "crates/ambition_platformer2d_items/src/pickup/minted_horizon.rs",
        "crates/ambition_platformer2d_session/src/teardown.rs",
    ),
    "ComposedBodyDemand": (
        "crates/ambition_render/examples/rigged_sprite_bench.rs",
        "crates/ambition_render/src/rendering/actors/rigged.rs",
        "crates/ambition_render/src/rendering/hit_flash.rs",
        "crates/ambition_render/src/rendering/passage_visuals.rs",
        "crates/ambition_render/src/rendering/portal_body_demand.rs",
        "game/ambition_content/src/presentation/deep_dream.rs",
        "game/ambition_demo_mary_o/src/quasar_shader.rs",
    ),
    "ExtensionInvocations": (
        "crates/ambition_abilities/src/extension.rs",
        "crates/ambition_abilities/src/group.rs",
        "crates/ambition_abilities/src/module_entity.rs",
        "crates/ambition_boss_encounter/src/conduct.rs",
        "crates/ambition_boss_encounter/src/extension.rs",
        "crates/ambition_combat/src/extension/reaction.rs",
        "crates/ambition_combat/src/extension/special.rs",
        "crates/ambition_combat/src/extension/status.rs",
        "crates/ambition_combat/src/extension/think.rs",
        "crates/ambition_extension_host/src/exec.rs",
        "crates/ambition_combat/src/extension/contact/facts.rs",
        "crates/ambition_combat/src/projectile_outcomes/extension.rs",
        "crates/ambition_damage/src/extension.rs",
        "crates/ambition_platformer2d_runtime/src/behavior_inbox.rs",
        "crates/ambition_platformer2d_runtime/src/story_script.rs",
        # The world domain (SCRIPT C3, 2026-11-20): it owns `world_values` in
        # the save and answers and announces its writes like every action owner.
        "crates/ambition_platformer2d_runtime/src/world_values.rs",
    ),
    "PortalViewConeConfig": (
        "crates/ambition_platformer2d_host/src/portal.rs",
        "game/ambition_app/src/dev/portal_inspector.rs",
    ),
    "ExtensionOutbox": (
        # The world domain (SCRIPT C3, 2026-11-20): it owns `world_values` in
        # the save and answers and announces its writes like every action owner.
        "crates/ambition_abilities/src/extension.rs",
        "crates/ambition_abilities/src/group.rs",
        "crates/ambition_abilities/src/module_entity.rs",
        "crates/ambition_abilities/src/observer_slow.rs",
        "crates/ambition_abilities/src/pending_transit.rs",
        "crates/ambition_abilities/src/ride.rs",
        "crates/ambition_boss_encounter/src/conduct.rs",
        "crates/ambition_boss_encounter/src/conduct/wear.rs",
        "crates/ambition_boss_encounter/src/extension.rs",
        "crates/ambition_combat/src/extension.rs",
        "crates/ambition_combat/src/extension/blast.rs",
        "crates/ambition_combat/src/extension/body_query.rs",
        "crates/ambition_combat/src/extension/contact.rs",
        "crates/ambition_combat/src/extension/reaction.rs",
        "crates/ambition_combat/src/extension/special.rs",
        "crates/ambition_combat/src/extension/status.rs",
        "crates/ambition_combat/src/extension/think.rs",
        "crates/ambition_combat/src/projectile_spawn/extension.rs",
        "crates/ambition_extension_host/src/exec.rs",
        "crates/ambition_platformer2d_items/src/inventory.rs",
        "crates/ambition_platformer2d_runtime/src/action_replies.rs",
        "crates/ambition_platformer2d_runtime/src/actor_creation.rs",
        "crates/ambition_platformer2d_runtime/src/behavior_events.rs",
        "crates/ambition_platformer2d_runtime/src/breakable_creation.rs",
        "crates/ambition_platformer2d_runtime/src/contact_consumption.rs",
        "crates/ambition_platformer2d_runtime/src/mechanism_creation.rs",
        "crates/ambition_platformer2d_runtime/src/object_behaviors.rs",
        "crates/ambition_platformer2d_runtime/src/story_script.rs",
        "crates/ambition_platformer2d_runtime/src/world_posts.rs",
        "crates/ambition_platformer2d_runtime/src/world_values.rs",
        "crates/ambition_portal2d/src/extension.rs",
    ),
    "BrokenBricks": (
        "game/ambition_demo_mary_o/src/bricks.rs",
        "game/ambition_demo_mary_o/src/castle_end.rs",
    ),
    "AmbitionGameSave": (
        # The world domain (SCRIPT C3, 2026-11-20): it owns `world_values` in
        # the save and answers and announces its writes like every action owner.
        "crates/ambition_boss_encounter/src/life_switch.rs",
        "crates/ambition_boss_encounter/src/retraction.rs",
        "crates/ambition_boss_encounter/src/systems.rs",
        "crates/ambition_platformer2d_interaction/src/switches.rs",
        "crates/ambition_encounter_features/src/systems.rs",
        "crates/ambition_menu/src/map/systems.rs",
        "crates/ambition_persistence/src/npc_provocation.rs",
        "crates/ambition_persistence/src/quest/registry.rs",
        "crates/ambition_persistence/src/save.rs",
        "crates/ambition_platformer2d_actor/src/body/life.rs",
        "crates/ambition_platformer2d_items/src/encounter_rewards.rs",
        "crates/ambition_platformer2d_items/src/persist.rs",
        "crates/ambition_platformer2d_runtime/src/cutscene.rs",
        "crates/ambition_platformer2d_runtime/src/effect_bus.rs",
        "crates/ambition_platformer2d_runtime/src/module_save_road.rs",
        "crates/ambition_platformer2d_runtime/src/world_values.rs",
        "crates/ambition_platformer2d_session/src/checkpoint/establish.rs",
        "crates/ambition_platformer2d_session/src/durable_horizon.rs",
        "crates/ambition_platformer2d_session/src/fact_horizon.rs",
        "crates/ambition_platformer2d_session/src/reset/mod.rs",
        "game/ambition_app_tools/src/bin/capture_scene.rs",
        "game/ambition_content/src/bosses/cut_rope/mod.rs",
        "game/ambition_content/src/encounters.rs",
        "game/ambition_content/src/gate_network.rs",
        "game/ambition_content/src/quest.rs",
    ),
    "GameAssets": (
        "crates/ambition_platformer2d/src/game_assets/mod.rs",
        "crates/ambition_platformer2d/src/game_assets/sheets.rs",
        "crates/ambition_platformer2d/src/world_flow/parallax_residency.rs",
        "crates/ambition_platformer2d/src/world_flow/room_transition_assets.rs",
        "crates/ambition_platformer2d_assets/src/character_sprites/rigged.rs",
        "crates/ambition_platformer2d_assets/src/materialization/mod.rs",
        "crates/ambition_render/src/rendering/parallax.rs",
        "crates/ambition_render/src/rendering/world.rs",
        "game/ambition_app/src/app/setup_systems.rs",
        "game/ambition_app/src/app/startup_loading.rs",
    ),
    "GameplayBanner": (
        (
        "crates/ambition_boss_encounter/src/encounter_script.rs",
        "crates/ambition_boss_encounter/src/systems.rs",
        "crates/ambition_combat/src/banner.rs",
        "crates/ambition_breakables/src/simulation.rs",
        "crates/ambition_platformer2d_items/src/chests.rs",
        "crates/ambition_platformer2d_actor/src/body/aggression.rs",
        "crates/ambition_platformer2d_actor/src/body/damage/mod.rs",
        "crates/ambition_platformer2d_actor/src/body/interact.rs",
        "crates/ambition_platformer2d_items/src/pickups.rs",
        "crates/ambition_platformer2d_session/src/reset/mod.rs",
        "game/ambition_content/src/bosses/cut_rope/arena.rs",
        "game/ambition_content/src/quest.rs",
    )
    ),
    "OwnedItems": (
        "crates/ambition_held_items/src/lib.rs",
        "crates/ambition_platformer2d_items/src/chests.rs",
        "crates/ambition_platformer2d_items/src/committed_bag.rs",
        "crates/ambition_platformer2d_items/src/inventory.rs",
        "crates/ambition_platformer2d_items/src/narrative.rs",
        "crates/ambition_platformer2d_items/src/persist.rs",
        "crates/ambition_platformer2d_items/src/pickup/minted_horizon.rs",
        "crates/ambition_platformer2d_items/src/pickups.rs",
        "crates/ambition_platformer2d_items/src/starting_bag.rs",
        "crates/ambition_platformer2d_runtime/src/door_locks.rs",
        "crates/ambition_platformer2d_runtime/src/world_schedule.rs",
        "game/ambition_content/src/quest.rs",
    ),
    "CausalRecording": (
        "crates/ambition_combat/src/causal.rs",
        "crates/ambition_combat/src/moveset/mod.rs",
        "crates/ambition_platformer2d_actor/src/body/actors/update.rs",
        "crates/ambition_platformer2d_actor/src/body/brain_effects.rs",
        "crates/ambition_platformer2d_runtime/src/causal.rs",
        "crates/ambition_platformer2d_runtime/src/causal/recorders.rs",
        "game/ambition_app_tools/src/bin/moveset_takes.rs",
        "game/ambition_app_tools/src/bin/rl_random_walker.rs",
        "game/ambition_demo_smash_app/src/tools/ladder_probe.rs",
    ),
    "ClassBRemapLog": (
        "crates/ambition_abilities/src/extension.rs",
        "crates/ambition_damage/src/lib.rs",
        "crates/ambition_platformer2d_actor/src/abilities/traversal/teleport.rs",
        "crates/ambition_platformer2d_actor/src/abilities/traversal/trapdoor.rs",
        "crates/ambition_platformer2d_runtime/src/room_transition/commit.rs",
        "crates/ambition_platformer2d_shared_tangle/src/class_b.rs",
        "crates/ambition_portal2d/src/transit.rs",
        "crates/ambition_abilities/src/pending_transit.rs",
    ),
    "DeveloperRuntimeState": (
        "crates/ambition_dev_tools/src/lib.rs",
        "crates/ambition_platformer2d_runtime/src/room_transition/commit.rs",
        "crates/ambition_render/src/rendering/debug_viz.rs",
        "game/ambition_app/src/app/dev_runtime.rs",
        "game/ambition_app/src/dev/frame_step.rs",
        "game/ambition_app/src/menu/kaleidoscope_app.rs",
        "game/ambition_app_tools/src/bin/capture_scene.rs",
        "game/ambition_app_tools/src/bin/moveset_render.rs",
        "game/ambition_demo_mary_o_app/src/bin/capture_mary_o.rs",
    ),
    "LoadCoordinator": (
        "crates/ambition_game_shell/src/plugin.rs",
        "crates/ambition_game_shell/src/session.rs",
        "crates/ambition_load/src/plugin.rs",
        "crates/ambition_load_presentation/src/shell_adapter.rs",
        "crates/ambition_platformer2d_rollback_ggrs/src/lifecycle_commit.rs",
        "crates/ambition_platformer2d_runtime/src/room_transition/commit.rs",
        "crates/ambition_platformer2d_runtime/src/room_transition/loading.rs",
        "crates/ambition_platformer2d/src/world_flow/room_transition_assets.rs",
        "crates/ambition_platformer2d/src/world_flow/room_transition_presentation.rs",
    ),
    "SimTick": (
        "crates/ambition_platformer2d_session/src/teardown.rs",
        "crates/ambition_time/src/lib.rs",
        "crates/ambition_hosted_world/src/prediction.rs",
    ),
    "ReachWrites": (
        "crates/ambition_render/src/rendering/daylight.rs",
        "crates/ambition_render/src/rendering/lamps.rs",
    ),
    "PendingProjectileEmissions": (
        "crates/ambition_combat/src/projectile_spawn/emission.rs",
        "crates/ambition_combat/src/projectile_spawn/materialize.rs",
        "crates/ambition_combat/src/projectile_spawn/mod.rs",
        "crates/ambition_combat/src/projectile_spawn/pending.rs",
        "crates/ambition_platformer2d_session/src/teardown.rs",
    ),
    "GuestInputClock": (
        "crates/ambition_hosted_world/src/lib.rs",
        "crates/ambition_hosted_world/src/prediction.rs",
    ),
    "UserSettings": (
        "crates/ambition_game_shell/src/pause_menu.rs",
        "crates/ambition_game_shell/src/plugin.rs",
        "crates/ambition_persistence/src/settings/persistence.rs",
        "crates/ambition_render/src/quality.rs",
        "crates/ambition_sim_harness/src/runtime.rs",
        "game/ambition_app/src/dev/fps_overlay.rs",
        "game/ambition_app/src/menu/dispatch.rs",
        "game/ambition_app/src/menu/grid_backend.rs",
        "game/ambition_app/src/menu/kaleidoscope_app.rs",
        "game/ambition_app_tools/src/bin/capture_scene.rs",
    ),
    "PendingLifecycleCommit": (
        "crates/ambition_hosted_world/src/lib.rs",
        "crates/ambition_hosted_world/src/room_rollback.rs",
        "crates/ambition_platformer2d_rollback_ggrs/src/lifecycle_commit.rs",
        "crates/ambition_platformer2d_runtime/src/room_departure.rs",
        "crates/ambition_platformer2d_runtime/src/room_transition/commit.rs",
        "crates/ambition_platformer2d_runtime/src/sandbox_reset.rs",
        "crates/ambition_platformer2d_session/src/checkpoint.rs",
        "crates/ambition_platformer2d_session/src/death.rs",
        "crates/ambition_platformer2d_session/src/party_travel.rs",
        "crates/ambition_platformer2d_session/src/rooms/passage.rs",
        "crates/ambition_platformer2d_session/src/rooms/systems.rs",
        "crates/ambition_platformer2d_session/src/rooms/travel.rs",
        "crates/ambition_platformer2d_session/src/teardown.rs",
    ),
    "QuestRegistry": (
        "crates/ambition_boss_encounter/src/life_switch.rs",
        "crates/ambition_boss_encounter/src/retraction.rs",
        "crates/ambition_boss_encounter/src/systems.rs",
        "crates/ambition_encounter_features/src/room_writes.rs",
        "crates/ambition_encounter_features/src/systems.rs",
        "crates/ambition_persistence/src/quest/registry.rs",
        "crates/ambition_platformer2d_runtime/src/effect_bus.rs",
        "crates/ambition_persistence/src/npc_provocation.rs",
        "crates/ambition_platformer2d_session/src/reset/mod.rs",
        "crates/ambition_platformer2d_session/src/teardown.rs",
        "crates/ambition_platformer2d_runtime/src/quest.rs",
        "game/ambition_content/src/quest.rs",
        "crates/ambition_platformer2d_session/src/fact_horizon.rs",
        "crates/ambition_platformer2d_items/src/encounter_rewards.rs",
        "game/ambition_content/src/encounters.rs",
    ),
    "SeatRawFrames": (
        "crates/ambition_hosted_world/src/lib.rs",
        "crates/ambition_hosted_world/src/prediction.rs",
        "crates/ambition_platformer2d/src/scripted_input.rs",
        "crates/ambition_platformer2d_actor/src/control/input_systems.rs",
        "crates/ambition_platformer2d_runtime/src/input.rs",
        "crates/ambition_platformer2d_runtime/src/input_drive.rs",
        "crates/ambition_platformer2d_runtime/src/input_sampling.rs",
        "game/ambition_app/src/app/sim_systems.rs",
    ),
    "BaseGravity": (
        "crates/ambition_platformer2d_shared_tangle/src/gravity.rs",
        "crates/ambition_platformer2d_runtime/src/gravity/lifecycle.rs",
        "crates/ambition_platformer2d_session/src/teardown.rs",
        "crates/ambition_platformer2d_runtime/src/room_transition/commit.rs",
        "crates/ambition_platformer2d_runtime/src/gravity/developer.rs",
        "crates/ambition_sim_harness/src/runtime.rs",
    ),
    "DeveloperTools": (
        "crates/ambition_dev_tools/src/lib.rs",
        "crates/ambition_dev_tools/src/persistence.rs",
        "crates/ambition_render/src/rendering/observed_geometry.rs",
        "game/ambition_app/src/app/dev_runtime.rs",
        "game/ambition_app/src/dev/mod.rs",
        "game/ambition_app/src/menu/kaleidoscope_app.rs",
        "game/ambition_app_tools/src/bin/capture_scene.rs",
        "game/ambition_app_tools/src/bin/moveset_render.rs",
    ),
    "SlotControls": (
        "crates/ambition_hosted_world/src/lib.rs",
        "crates/ambition_platformer2d_actor/src/control/input_systems.rs",
        "crates/ambition_platformer2d_actor/src/control/raw_publication.rs",
        "crates/ambition_platformer2d_rollback_ggrs/src/session.rs",
        "crates/ambition_platformer2d_runtime/src/input.rs",
        "crates/ambition_platformer2d_runtime/src/input_drive.rs",
        "game/ambition_app/src/app/sim_systems.rs",
        "game/ambition_app_tools/src/bin/capture_scene.rs",
    ),
    "SlotInteractionState": (
        "crates/ambition_platformer2d_actor/src/body_mode/mechanics/mod.rs",
        "crates/ambition_characters/src/control/acting.rs",
        "crates/ambition_platformer2d_actor/src/control/input_systems.rs",
        "crates/ambition_platformer2d_session/src/teardown.rs",
        "crates/ambition_platformer2d_session/src/rooms/systems.rs",
        "crates/ambition_platformer2d_runtime/src/sandbox_reset.rs",
        "game/ambition_app_tools/src/bin/capture_scene.rs",
        "crates/ambition_hosted_world/src/room_rollback.rs",
    ),
    "ActiveConversation": (
        "crates/ambition_conversation/src/opening.rs",
        "crates/ambition_conversation/src/rules.rs",
        "crates/ambition_conversation/src/ui_bridge.rs",
        "crates/ambition_platformer2d_session/src/teardown.rs",
        "crates/ambition_platformer2d_runtime/src/room_transition/commit.rs",
        "crates/ambition_conversation/src/rooms.rs",
        "crates/ambition_conversation/src/membership.rs",
    ),
    "BossDefeatsSinceCheckpoint": (
        "crates/ambition_boss_encounter/src/retraction.rs",
        "crates/ambition_boss_encounter/src/systems.rs",
        "crates/ambition_platformer2d_session/src/teardown.rs",
    ),
    "ConsumedSinceCheckpoint": (
        "crates/ambition_breakables/src/returns.rs",
        "crates/ambition_platformer2d_items/src/chests.rs",
        "crates/ambition_platformer2d_items/src/pickups.rs",
        "crates/ambition_platformer2d_session/src/teardown.rs",
        "crates/ambition_breakables/src/consumption.rs",
    ),
    "BagUsesInRooms": (
        "crates/ambition_platformer2d_items/src/narrative.rs",
        "crates/ambition_platformer2d_runtime/src/world_schedule.rs",
        "crates/ambition_platformer2d_items/src/inventory.rs",
    ),
    "FlagWritesInRooms": (
        "crates/ambition_platformer2d_items/src/encounter_rewards.rs",
        "crates/ambition_platformer2d_runtime/src/effect_bus.rs",
        "game/ambition_content/src/encounters.rs",
    ),
    "EncounterClearsInRooms": (
        "crates/ambition_encounter_features/src/room_writes.rs",
        "crates/ambition_encounter_features/src/systems.rs",
    ),
    "QuestCausesInRooms": (
        "crates/ambition_platformer2d_items/src/pickups.rs",
        "crates/ambition_platformer2d_runtime/src/effect_bus.rs",
        "crates/ambition_platformer2d_actor/src/body/interact.rs",
    ),
    "BagSpendsSinceCheckpoint": (
        "crates/ambition_held_items/src/lib.rs",
        "crates/ambition_platformer2d_items/src/pickup/minted_horizon.rs",
        "crates/ambition_platformer2d_items/src/pickups.rs",
        "crates/ambition_platformer2d_session/src/teardown.rs",
    ),
    "RewardGrantsSinceCheckpoint": (
        "crates/ambition_platformer2d_items/src/chests.rs",
        "crates/ambition_platformer2d_items/src/pickups.rs",
        "crates/ambition_platformer2d_items/src/pickup/minted_horizon.rs",
        "crates/ambition_platformer2d_session/src/teardown.rs",
    ),
    "AuthoredOccurrences": (
        "crates/ambition_breakables/src/consumption.rs",
        "crates/ambition_breakables/src/returns.rs",
        "crates/ambition_held_items/src/lib.rs",
        "crates/ambition_platformer2d_actor/src/body/direction.rs",
        "crates/ambition_platformer2d_actor/src/body/errand.rs",
        "crates/ambition_platformer2d_construction/src/whereabouts.rs",
        "crates/ambition_platformer2d_items/src/chests.rs",
        "crates/ambition_platformer2d_items/src/pickup/minted_horizon.rs",
        "crates/ambition_platformer2d_items/src/pickups.rs",
        "crates/ambition_platformer2d_runtime/src/world_schedule.rs",
        "crates/ambition_platformer2d_session/src/durable_horizon.rs",
        "crates/ambition_platformer2d_session/src/teardown.rs",
        "crates/ambition_platformer2d_shared_tangle/src/lifecycle/continuity.rs",
        "game/ambition_content/src/intro/workshop.rs",
    ),
    "CaptureProgress": (
        "crates/ambition_render/src/capture.rs",
        "game/ambition_demo_mary_o_app/src/bin/capture_mary_o.rs",
        "game/ambition_demo_sanic_app/src/bin/capture_sanic.rs",
        "game/ambition_demo_smash_app/src/tools/match_shots.rs",
        "game/ambition_demo_twintrack_app/src/bin/capture_twintrack.rs",
    ),
    "DialogState": (
        "crates/ambition_conversation/src/ui_bridge.rs",
        "crates/ambition_dialog/src/bridge.rs",
        "crates/ambition_dialog/src/systems.rs",
        "crates/ambition_platformer2d_runtime/src/room_transition/commit.rs",
        "game/ambition_app/src/app/dev_runtime.rs",
    ),
    "HudReadouts": (
        "game/ambition_app/src/app/versus_rules.rs",
        "game/ambition_demo_mary_o/src/provider.rs",
        "game/ambition_demo_sanic/src/provider.rs",
        "game/ambition_demo_smash/src/lib.rs",
        "game/ambition_demo_twintrack/src/lib.rs",
    ),
    "PendingMechanicalEdits": (
        "crates/ambition_combat/src/feel.rs",
        "crates/ambition_damage/src/lib.rs",
        "crates/ambition_dev_tools/src/dev_tools/editable.rs",
        "crates/ambition_dev_tools/src/lib.rs",
        "crates/ambition_platformer2d_runtime/src/extension_composition/module_files.rs",
        "crates/ambition_portal2d/src/tuning.rs",
    ),
    "RoomTransitionLoadState": (
        "crates/ambition_platformer2d_rollback_ggrs/src/lifecycle_commit.rs",
        "crates/ambition_platformer2d_runtime/src/room_transition/commit.rs",
        "crates/ambition_platformer2d_runtime/src/room_transition/loading.rs",
        "crates/ambition_platformer2d/src/world_flow/room_transition_assets.rs",
        "crates/ambition_platformer2d/src/world_flow/room_transition_presentation.rs",
    ),
    "ActiveAudioSelection": (
        "crates/ambition_audio/src/bank_asset.rs",
        "crates/ambition_audio/src/catalog.rs",
        "crates/ambition_game_shell/src/session.rs",
        "crates/ambition_platformer2d_assets/src/materialization/presentation.rs",
    ),
    "AudioLibrary": (
        "crates/ambition_audio/src/catalog.rs",
        "crates/ambition_audio/src/music/director/mod.rs",
    ),
    "CharacterLoadDemand": (
        "crates/ambition_platformer2d_assets/src/materialization/mod.rs",
        "crates/ambition_render/src/rendering/actors/boss.rs",
        "game/ambition_app/src/app/versus.rs",
    ),
    "MainScheduleOrder": (
        "crates/ambition_dev_tools/src/runtime_census.rs",
        "crates/ambition_render/src/ui_fonts.rs",
        "game/ambition_app_tools/src/bin/support/frame_wait.rs",
    ),
    "MapMenuState": (
        "crates/ambition_menu/src/map/input.rs",
        "crates/ambition_menu/src/map/pointer.rs",
        "crates/ambition_menu/src/map/systems.rs",
        "game/ambition_app/src/menu/lifecycle.rs",
    ),
    "MenuControlFrame": (
        "crates/ambition_platformer2d_runtime/src/input.rs",
        "crates/ambition_touch_input/src/menu_bridge.rs",
    ),
    "SessionSeatingSource": (
        "crates/ambition_game_shell/src/route_seating.rs",
        "crates/ambition_platformer2d_rollback_ggrs/src/local_session.rs",
        "game/ambition_app/src/app/versus.rs",
        "game/ambition_demo_smash/src/lib.rs",
    ),
    "ShellHostConfiguration": (
        "crates/ambition_platformer2d/src/app.rs",
        "crates/ambition_platformer2d_provider/src/composition.rs",
        "game/ambition_app/src/app/shell_host.rs",
        "game/ambition_app_tools/src/bin/preview_vanity_card.rs",
    ),
    "DirectCrossingCuts": (
        "crates/ambition_hosted_world/src/room_rollback.rs",
        "crates/ambition_platformer2d_actor/src/body/direction.rs",
        "crates/ambition_platformer2d_actor/src/body/errand.rs",
    ),
    "ShellRouteCatalog": (
        "crates/ambition_game_shell/src/experience.rs",
        "crates/ambition_platformer2d/src/app.rs",
        "crates/ambition_platformer2d_provider/src/composition.rs",
        "game/ambition_app/src/app/shell_host.rs",
        "game/ambition_app_tools/src/bin/preview_vanity_card.rs",
    ),
    "ShellRouteHolds": (
        "crates/ambition_game_shell/src/plugin.rs",
        "crates/ambition_load_presentation/src/shell_adapter.rs",
        "crates/ambition_platformer2d_provider/src/lifecycle.rs",
        "game/ambition_content/src/reload.rs",
    ),
    "YarnContentBindings": (
        "crates/ambition_conversation/src/dialog.rs",
        "game/ambition_content/src/bosses/mod.rs",
        "game/ambition_content/src/plugin.rs",
    ),
    "ActiveSessionScope": (
        "crates/ambition_game_shell/src/session.rs",
        "crates/ambition_platformer2d_provider/src/lifecycle.rs",
        "crates/ambition_platformer2d_shared_tangle/src/lifecycle/session.rs",
    ),
    "ActiveUiCues": (
        "crates/ambition_game_shell/src/basic_presentation.rs",
        "game/ambition_app/src/menu/kaleidoscope_app.rs",
        "game/ambition_demo_smash/src/lib.rs",
    ),
    "BossEncounterRegistry": (
        "crates/ambition_boss_encounter/src/systems.rs",
        "crates/ambition_platformer2d_session/src/reset/mod.rs",
        "crates/ambition_platformer2d_session/src/teardown.rs",
    ),
    "CharacterLoadStates": (
        "crates/ambition_platformer2d_assets/src/materialization/mod.rs",
        "game/ambition_app/src/app/startup_loading.rs",
        "crates/ambition_platformer2d/src/world_flow/room_transition_assets.rs",
    ),
    "ConstructionSchemaCatalog": (
        "crates/ambition_platformer2d_runtime/src/gravity/plugin.rs",
        "crates/ambition_platformer2d_runtime/src/sim_core_resources.rs",
    ),
    "CutsceneLibrary": (
        "game/ambition_content/src/reload.rs",
        "game/ambition_demo_mary_o/src/castle_end.rs",
    ),
    "CutsceneTriggerQueue": (
        "crates/ambition_boss_encounter/src/systems.rs",
        "crates/ambition_platformer2d_runtime/src/cutscene.rs",
        "crates/ambition_platformer2d_runtime/src/story_script.rs",
        "crates/ambition_platformer2d_session/src/teardown.rs",
        "game/ambition_content/src/intro/workshop.rs",
        "game/ambition_demo_mary_o/src/castle_end.rs",
    ),
    "GameplayTraceBuffer": (
        "crates/ambition_encounter_features/src/systems.rs",
        "crates/ambition_platformer2d_trace/src/systems.rs",
        "crates/ambition_projectile_combat/src/systems.rs",
    ),
    "LocalSessionPolicy": (
        "game/ambition_app/src/dev/rollback_observatory.rs",
        "game/ambition_app_tools/src/bin/capture_scene.rs",
    ),
    "LocalSessionOwnership": (
        "crates/ambition_platformer2d/src/rollback.rs",
        "crates/ambition_platformer2d_rollback_ggrs/src/local_session.rs",
        "game/ambition_app/src/app/dev_runtime.rs",
    ),
    "MusicPlaybackState": (
        "crates/ambition_audio/src/music/director/mod.rs",
        "crates/ambition_audio/src/music/playback.rs",
    ),
    "NarrativeMusicRequest": (
        "crates/ambition_platformer2d_audio/src/plugin.rs",
        "crates/ambition_platformer2d_audio/src/music/intent.rs",
        "game/ambition_content/src/yarn_vocabulary.rs",
    ),
    "PossessionState": (
        "crates/ambition_platformer2d_actor/src/control/possession.rs",
        "crates/ambition_platformer2d_actor/src/control/authority.rs",
        "crates/ambition_platformer2d_session/src/teardown.rs",
        "crates/ambition_hosted_world/src/room_rollback.rs",
    ),
    "PreparedSessionRegistry": (
        "crates/ambition_game_shell/src/plugin.rs",
        "crates/ambition_load_presentation/src/shell_adapter.rs",
        "crates/ambition_platformer2d_provider/src/lifecycle.rs",
    ),
    "SelectCursors": (
        "game/ambition_demo_smash/src/lib.rs",
        "game/ambition_demo_smash/src/select_screen.rs",
        "game/ambition_demo_smash_app/src/tools/select_walkthrough.rs",
    ),
    "SlotControlLatches": (
        "crates/ambition_hosted_world/src/lib.rs",
        "crates/ambition_hosted_world/src/room_rollback.rs",
        "crates/ambition_platformer2d_runtime/src/input.rs",
        "crates/ambition_platformer2d_rollback_ggrs/src/session.rs",
        "crates/ambition_platformer2d_runtime/src/input_drive.rs",
        "crates/ambition_hosted_world/src/prediction.rs",
        "crates/ambition_platformer2d_runtime/src/input_sampling.rs",
    ),
    "Warmup": (
        "game/ambition_demo_mary_o_app/src/bin/capture_mary_o.rs",
        "game/ambition_demo_sanic_app/src/bin/capture_sanic.rs",
        "game/ambition_demo_twintrack_app/src/bin/capture_twintrack.rs",
    ),
    "WorldSourceHotReload": (
        "crates/ambition_dev_tools/src/hot_reload.rs",
        "game/ambition_app/src/app/dev_runtime.rs",
        "game/ambition_app/src/menu/kaleidoscope_app.rs",
    ),
    "ActiveCutscene": (
        "crates/ambition_platformer2d_session/src/teardown.rs",
        "crates/ambition_platformer2d_runtime/src/cutscene.rs",
    ),
    "ActiveGameplaySession": (
        "crates/ambition_game_shell/src/session.rs",
        "crates/ambition_platformer2d_provider/src/lifecycle.rs",
    ),
    "ClockState": (
        "crates/ambition_platformer2d_session/src/teardown.rs",
        "crates/ambition_platformer2d_runtime/src/sim_clock/time_control/mod.rs",
        "crates/ambition_time/src/time_control/mod.rs",
    ),
    "DayClock": (
        "crates/ambition_platformer2d_actor/src/body/life.rs",
        "crates/ambition_platformer2d_session/src/teardown.rs",
        "crates/ambition_time/src/day.rs",
        "game/ambition_app_tools/src/bin/capture_scene.rs",
    ),
    "RequestedClockScale": (
        "crates/ambition_platformer2d_session/src/teardown.rs",
        "crates/ambition_time/src/time_control/mod.rs",
        "crates/ambition_hosted_world/src/room_rollback.rs",
    ),
    "WorldTime": (
        "crates/ambition_platformer2d_session/src/teardown.rs",
        "crates/ambition_time/src/lib.rs",
    ),
    "PhysicsSandboxSettings": (
        "crates/ambition_platformer2d_physics_debris/src/motion.rs",
        "game/ambition_app_tools/src/bin/smash_match_profile.rs",
    ),
    "DoorLockPhases": (
        "crates/ambition_platformer2d_session/src/rooms/systems.rs",
        "crates/ambition_platformer2d_session/src/teardown.rs",
        "crates/ambition_platformer2d_world/src/rooms/door_lock.rs",
    ),
    "DoorLockPhasesInRooms": (
        "crates/ambition_platformer2d_world/src/rooms/door_lock.rs",
        "crates/ambition_platformer2d_session/src/rooms/systems.rs",
    ),
    "GatePortalPhases": (
        "crates/ambition_platformer2d_session/src/teardown.rs",
        "crates/ambition_platformer2d_session/src/rooms/systems.rs",
        "crates/ambition_platformer2d_world/src/rooms/gate_portal.rs",
    ),
    "GuestInputs": (
        "crates/ambition_hosted_world/src/lib.rs",
        "crates/ambition_hosted_world/src/room_rollback.rs",
    ),
    "GatePortalPhasesInRooms": (
        "crates/ambition_platformer2d_world/src/rooms/gate_portal.rs",
        "crates/ambition_platformer2d_session/src/rooms/systems.rs",
    ),
    "GravityTurnsInRooms": (
        "crates/ambition_platformer2d_shared_tangle/src/gravity.rs",
        "crates/ambition_platformer2d_runtime/src/gravity/lifecycle.rs",
    ),
    "GateNetworkState": (
        "crates/ambition_platformer2d_session/src/rooms/gate_network.rs",
        "crates/ambition_platformer2d_session/src/rooms/systems.rs",
        "crates/ambition_platformer2d_session/src/teardown.rs",
        "game/ambition_app_tools/src/bin/capture_scene.rs",
    ),
    "CutRopeHeavyObjectCycle": (
        "game/ambition_content/src/bosses/cut_rope/arena.rs",
        "game/ambition_content/src/bosses/cut_rope/mod.rs",
    ),
    "ContentEpochSequence": (
        "crates/ambition_platformer2d_provider/src/lifecycle.rs",
        "crates/ambition_platformer2d_runtime/src/extension_composition.rs",
        "game/ambition_app/src/app/dev_runtime.rs",
    ),
    "ControlFrame": (
        "crates/ambition_platformer2d_runtime/src/input.rs",
        "crates/ambition_platformer2d_rollback_ggrs/src/session.rs",
    ),
    "ControlledSubject": (
        "crates/ambition_hosted_world/src/lib.rs",
        "crates/ambition_platformer2d_actor/src/control/possession.rs",
        "crates/ambition_platformer2d_session/src/teardown.rs",
    ),
    "EditableMovementTuning": (
        "game/ambition_app/src/app/movement_defaults_watch.rs",
        "game/ambition_app/src/menu/kaleidoscope_app.rs",
    ),
    "FixedStepsTaken": (
        "game/ambition_app/src/app/cli.rs",
        "game/ambition_app/src/headless.rs",
    ),
    "ImpactHitstop": (
        "crates/ambition_boss_encounter/src/systems.rs",
        "crates/ambition_combat/src/impact_hitstop/mod.rs",
        "crates/ambition_combat/src/death_beat.rs",
        "crates/ambition_platformer2d_session/src/teardown.rs",
    ),

    "LeaveRequested": (
        "game/ambition_demo_smash/src/lib.rs",
        "game/ambition_demo_smash/src/select_screen.rs",
    ),
    "LiveMatchTicks": (
        "crates/ambition_match/src/live_match_clock.rs",
        "crates/ambition_platformer2d_session/src/teardown.rs",
    ),
    "LocalSeatTopology": (
        "crates/ambition_platformer2d_rollback_ggrs/src/local_session.rs",
        "crates/ambition_sim_harness/src/runtime.rs",
    ),
    "MobileTouchState": (
        "crates/ambition_input/src/touch_device.rs",
        "crates/ambition_touch_input/src/bevy_plugin.rs",
    ),
    "MusicDirectorState": (
        "crates/ambition_audio/src/music/director/mod.rs",
        "crates/ambition_audio/src/music/playback.rs",
    ),
    "MusicIntent": (
        "crates/ambition_platformer2d_audio/src/plugin.rs",
        "crates/ambition_platformer2d_audio/src/music/intent.rs",
    ),
    "PortalCameraContinuitySelection": (
        "game/ambition_app/src/dev/portal_inspector.rs",
        "game/ambition_app/src/menu/kaleidoscope_app.rs",
    ),
    "PortalEffectSelection": (
        "game/ambition_app/src/dev/portal_inspector.rs",
        "game/ambition_app/src/menu/kaleidoscope_app.rs",
        "game/ambition_app_tools/src/bin/capture_scene.rs",
    ),
    "PortalViewConeDebugDumpRequest": (
        "crates/ambition_portal2d_presentation/src/view_cones/debug.rs",
        "game/ambition_app/src/dev/portal_inspector.rs",
    ),
    "PresentationPhase": (
        "crates/ambition_platformer2d_rollback_ggrs/src/lib.rs",
        "crates/ambition_sim_view/src/presented_pose.rs",
    ),
    "ProjectileSeqCounter": (
        "crates/ambition_platformer2d_session/src/teardown.rs",
        "crates/ambition_combat/src/projectile_spawn/materialize.rs",
    ),
    "RadioStationState": (
        "crates/ambition_platformer2d_audio/src/plugin.rs",
        "game/ambition_app/src/menu/kaleidoscope_app.rs",
    ),
    "ReservedGameplayScopes": (
        "crates/ambition_game_shell/src/session.rs",
        "crates/ambition_platformer2d_provider/src/lifecycle.rs",
    ),
    "RoomConstructionPlanPrefetch": (
        "crates/ambition_platformer2d_runtime/src/room_transition/loading.rs",
        "crates/ambition_platformer2d/src/world_flow/room_transition_assets.rs",
    ),
    "RoomContentStagingRegistry": (
        "crates/ambition_sim_harness/src/runtime.rs",
        "game/ambition_content/src/plugin.rs",
    ),
    "SaveOwner": (
        "crates/ambition_persistence/src/save.rs",
        "crates/ambition_platformer2d_session/src/durable_horizon.rs",
    ),
    "SaveRestored": (
        "crates/ambition_platformer2d_session/src/durable_horizon.rs",
        "crates/ambition_platformer2d_session/src/teardown.rs",
    ),
    "SeatActiveDevices": (
        "crates/ambition_input/src/active_input.rs",
        "crates/ambition_touch_input/src/menu_bridge.rs",
        "game/ambition_app_tools/src/bin/capture_scene.rs",
    ),
    "SeatControlFrameModes": (
        "crates/ambition_platformer2d_runtime/src/input.rs",
        "crates/ambition_sim_harness/src/runtime.rs",
    ),
    "SeatMenuFrames": (
        "crates/ambition_platformer2d_runtime/src/input.rs",
        "crates/ambition_touch_input/src/menu_bridge.rs",
        "game/ambition_app/src/menu/grid_backend.rs",
        "game/ambition_app/src/menu/kaleidoscope_app.rs",
        "game/ambition_app/src/menu/lifecycle.rs",
        "game/ambition_demo_smash_app/src/tools/select_walkthrough.rs",
    ),
    "SelectPage": (
        "game/ambition_demo_smash/src/lib.rs",
        "game/ambition_demo_smash/src/select_screen.rs",
    ),
    "SessionMatchOrdinal": (
        "crates/ambition_platformer2d_session/src/match_activation.rs",
        "crates/ambition_platformer2d_session/src/teardown.rs",
    ),
    "SfxPlaybackState": (
        "crates/ambition_audio/src/bank_asset.rs",
        "crates/ambition_platformer2d_audio/src/plugin.rs",
    ),
    "ShellActivationGates": (
        "crates/ambition_platformer2d_provider/src/lifecycle.rs",
        "game/ambition_content/src/reload.rs",
    ),
    "ShellRouter": (
        "crates/ambition_game_shell/src/plugin.rs",
        "crates/ambition_load_presentation/src/shell_adapter.rs",
    ),
    "ShellSequenceCatalog": (
        "game/ambition_app/src/app/shell_host.rs",
        "game/ambition_app_tools/src/bin/preview_vanity_card.rs",
    ),
    "ShrineActivationPulse": (
        "crates/ambition_platformer2d_session/src/checkpoint/establish.rs",
        "crates/ambition_sim_view/src/facts.rs",
    ),
    "SmashSelect": (
        "game/ambition_demo_smash/src/lib.rs",
        "game/ambition_demo_smash/src/select_screen.rs",
    ),
    "StartRequested": (
        "game/ambition_demo_smash/src/lib.rs",
        "game/ambition_demo_smash/src/select_screen.rs",
    ),
    "StocksMatchSettled": (
        "crates/ambition_platformer2d_runtime/src/stocks_match.rs",
        "crates/ambition_platformer2d_session/src/teardown.rs",
    ),
    "SuddenDeathEntered": (
        "crates/ambition_platformer2d_runtime/src/stocks_match.rs",
        "crates/ambition_platformer2d_session/src/teardown.rs",
    ),
    "VersusMatch": (
        "game/ambition_app/src/app/versus.rs",
        "game/ambition_app/src/app/versus_rules.rs",
    ),
    "WorldlineHistoryView2d": (
        "crates/ambition_relativity2d/src/telemetry.rs",
        "game/ambition_demo_twintrack/src/lib.rs",
    ),
    "YarnPresentationCue": (
        "crates/ambition_dialog/src/bindings.rs",
        "crates/ambition_dialog/src/bridge.rs",
    ),
    "ActorAnimIndex": (
        "crates/ambition_sim_view/src/anim_index.rs",
        "crates/ambition_sim_view/src/passage_view.rs",
    ),
    "AutopilotOrder": (
        "game/ambition_content/src/autoplay.rs",
        "game/ambition_content/src/reload.rs",
        "game/ambition_demo_mary_o/src/autoplay.rs",
        "game/ambition_demo_sanic/src/autoplay.rs",
    ),
    "DeclaredPoseWarps": (
        "crates/ambition_platformer2d_host/src/portal.rs",
        "crates/ambition_sim_view/src/presented_pose.rs",
    ),
    "DirtySpecializations": (
        "crates/ambition_render/src/late_mesh_specialization.rs",
        "crates/ambition_render/src/quality.rs",
    ),
    "PortalCameraContinuityHostView": (
        "crates/ambition_render/src/rendering/camera.rs",
        "game/ambition_app_tools/src/bin/capture_scene.rs",
    ),
    "PortalObserverViews": (
        "crates/ambition_render/src/rendering/camera.rs",
        "crates/ambition_render/src/rendering/camera/portal_windows.rs",
        "game/ambition_app_tools/src/bin/capture_scene.rs",
    ),
    "ScriptedControls": (
        "crates/ambition_platformer2d/src/autopilot.rs",
        "crates/ambition_platformer2d/src/scripted_input.rs",
    ),
    "ShieldRingsView": (
        "crates/ambition_sim_view/src/pose_view.rs",
        "game/ambition_app_tools/src/bin/capture_scene.rs",
    ),
    "AudioPlaybackConditions": (
        "crates/ambition_platformer2d_audio/src/plugin.rs",
        "game/ambition_app/src/host/platform/android.rs",
    ),
    "EditableAbilitySet": (
        "crates/ambition_dev_tools/src/lib.rs",
        "game/ambition_app/src/menu/kaleidoscope_app.rs",
    ),
    "LocalSeatClaims": (
        "crates/ambition_input/src/local_seats.rs",
        "game/ambition_app/src/menu/kaleidoscope_app.rs",
    ),
    "PlayerGlowCatalog": (
        "crates/ambition_platformer2d_provider/src/authoring.rs",
        "game/ambition_app_tools/src/bin/capture_scene.rs",
    ),
    "PromisedRoomPlans": (
        "crates/ambition_platformer2d_rollback_ggrs/src/lifecycle_commit.rs",
        "crates/ambition_platformer2d_rollback_ggrs/src/room_promises.rs",
        "crates/ambition_platformer2d_rollback_ggrs/src/session.rs",
    ),
    "SfxLoopPlayback": (
        "crates/ambition_audio/src/sfx_loops.rs",
        "crates/ambition_audio/src/spatial.rs",
    ),
    "SfxOneShots": (
        "crates/ambition_audio/src/bank_asset.rs",
        "crates/ambition_audio/src/spatial.rs",
    ),
    "CardMeshes": (
        "crates/ambition_render/src/rendering/card_view.rs",
        "crates/ambition_render/src/rendering/card_view/labels.rs",
    ),
    "CardViewSettings": (
        "game/ambition_app/src/app/cli.rs",
        "game/ambition_app/src/dev/renderer_panel.rs",
    ),
    "LocalMenuPauseVotes": (
        "crates/ambition_game_shell/src/pause_menu.rs",
        "game/ambition_app/src/menu/lifecycle.rs",
    ),
    "MusicPlayback": (
        "crates/ambition_audio/src/music/commands.rs",
        "crates/ambition_audio/src/music/playback.rs",
    ),
    "PresentedViewFrames": (
        "crates/ambition_render/src/rendering/camera.rs",
        "game/ambition_app_tools/src/bin/capture_scene.rs",
    ),
}

#: ⚠ `MovingPlatformSet` LEFT THIS POPULATION ON 2026-09-29 (OW1 cut 3b): it is
#: a component on each live room's root now, not a resource, and the session
#: clear went with it (the root dies with its session). Its verdict, CORRECT,
#: still describes the writers: `advance_moving_platforms` moves every platform
#: and never changes membership; the room publication writes the authored set
#: of the room it publishes; Smash's `hold_the_respawn_platforms` owns only the
#: `respawn_platform_` ids. ⚠ That split is still a PREFIX CONVENTION, not
#: enforcement: a room that authored `respawn_platform_0` would collide with it.

#: ⚠ `FeatureEcsWorldOverlay` LEFT THIS POPULATION ON 2026-09-29 (OW1 cut 3c):
#: a component on each live room's root. Its verdict, CORRECT, still describes
#: the writers: one rebuilder clears the engine fields in
#: `FeatureWorldOverlaySet` and every contributor orders `.after` it; the portal
#: bridge owns `portal_carves`, the one field the clear leaves alone; and
#: `clear_engine_contributions` destructures with no `..`, so a new field must
#: be given an owner. What changed: the room commit no longer retracts it; the
#: publication does, on the root whose geometry it replaces
#: (`canonical_reconstitution::the_collision_overlay_leaves_with_the_room_it_describes`).

#: The ones somebody has actually read. ⚠ An entry here is a CITATION, not an
#: opinion: it names the row or the source contract that owns the answer.
ADJUDICATED: dict[str, str] = {
    "PlatformerAuthoredCatalogRegistry": (
        "CORRECT -- REGISTRATION, THEN A PUBLISHED GENERATION (CONTENT-AS-DATA, "
        "2026-11-20). `provider/src/authoring.rs` registers each experience's "
        "authored catalog fragments once, at App build. Ambition's content "
        "reload restates only Ambition's starting character, at the activation "
        "of a content generation that changed Ambition's rules "
        "(`publish_ambition_tuning`), never on the same tick as the build. The "
        "reader is session preparation (`prepare_platformer_content`), which "
        "must see the published generation's row; "
        "`a_candidate_that_changes_the_starting_character_restates_the_providers_default` "
        "fails with the build's row when the reload's write is removed."
    ),
    "ConfirmedFrameBoundary": (
        "CORRECT -- TWO HOSTS, NEVER ONE APP (SIMULATION-ISLANDS, 2026-11-14). "
        "The GGRS bridge (`rollback_ggrs/src/session.rs`) publishes the "
        "boundary on a rollback host. The hosted world's room rollback host "
        "(`hosted_world/src/room_rollback.rs`) runs on a fixed-tick host, which "
        "publishes none, and puts one in only while it replays a room: the "
        "replayed ticks unconfirmed, so a crossing the replay records waits "
        "for the first tick after it, when every room is back. It inserts the "
        "boundary only when none exists and removes only the one it inserted, "
        "so it never writes over the bridge's."
    ),
    "Time": (
        "CORRECT -- TWO TYPES UNDER ONE NAME (SIMULATION-ISLANDS, 2026-11-14). "
        "The census reads the generic parameter away: `dev/frame_step.rs` writes "
        "`Time<Virtual>` (the developer frame step pauses and steps the virtual "
        "clock), and the hosted world's room rollback host "
        "(`hosted_world/src/room_rollback.rs`) writes the default `Time`, as "
        "Bevy's own fixed-main runner does: it puts `Time<Fixed>` in "
        "for each replayed fixed tick and `Time<Virtual>` back after it. "
        "Neither file writes the other's type."
    ),
    "BagChangesSinceCheckpoint": (
        "CORRECT — ONE LOG, TWO RECORDERS, ONE RETRACTOR, ONE RESET (DIALOGUE-CHECKPOINT 3, "
        "2026-11-13; renamed from ConversationBagSinceCheckpoint by the atomic inventory "
        "exchanges, e36f11750). `narrative.rs` only `record`s a conversation's grant or sale "
        "with its room and tick, and `inventory.rs` only `record`s the changes an applied "
        "exchange made; `minted_horizon.rs` forgets it at a checkpoint, keeps it "
        "through a restore and `retract_room`s it at a room's rewind; `teardown.rs` "
        "resets it at the session edge. ⇒ Nothing here is two owners of one fact."
        " ⭐ 2026-11-28: `committed_bag.rs` (CW2) `record`s a held grant once the bag decides it on confirmation; a third recorder of the same kind, with no room because no room rewind takes it back."
    ),
    "PortalViewConeConfig": (
        "The host projects the user's Video > Portal Windows setting into `PortalViewConeConfig.tint`. "
        "The developer inspector edits geometry, capture and diagnostic fields; "
        "it displays tint without writing it. These writers own separate fields."
    ),
    "ActorAnimIndex": (
        "CORRECT — ONE REBUILDER AND ONE DECORATOR ORDERED AFTER IT. "
        "`rebuild_actor_anim_index` (anim_index) rebuilds every row each sim "
        "tick; `rebuild_passage_views` (passage_view) only edits the row of a "
        "body in a door or gate passage (`apply_passage`: anim, clip, "
        "`passage_look`) and never adds or removes a row. The sim_view plugin "
        "orders the decorator `.after(rebuild_actor_anim_index)`, so the "
        "rebuild cannot overwrite the passage look, and the next rebuild drops "
        "it, which is why it needs no removal. ⚠ No test witnesses the edge: "
        "the passage unit test runs the decorator alone on a `from_rows` index."
    ),
    "AutopilotOrder": (
        "CORRECT — ONE POLICY PER GAME, AND ONE GAME PER APP. Ambition's "
        "`autoplay.rs` and Mary-O's `autoplay.rs` each write the order from a "
        "system gated by `scripted_input::autoplay_is(<own id>)` (content "
        "plugin, Mary-O lib). `Autoplay` holds one name, so in one app at most "
        "one policy runs; both are in `AutoplayPolicy`, which runs before "
        "`AutopilotDrive`, the one reader. A third game's policy is the same "
        "shape."
        "⭐ 2026-11-10: `publish_autoplay_profiles` "
        "(`ambition_content/src/reload.rs`) writes `Idle` once, when a content "
        "reload withdraws the profile that is running. It is the reload "
        "stopping a policy that no longer exists, not a third policy."
        " ⭐ 2026-11-28: Sanic's `play_sanic` (`game/ambition_demo_sanic/src/autoplay.rs`) is the third game's policy, gated by `autoplay_is` on its two profiles, as the paragraph above predicted."
    ),
    "ScriptedControls": (
        "CORRECT — TWO ROADS THAT NO APP INSTALLS TOGETHER. `drive_autopilot` "
        "(autopilot) writes the seat's frame every frame, and exists only where "
        "`install_autoplay` ran. `scripted_input::hold`/`release` are a test's "
        "hand on the seat between updates (World access, not a system), used "
        "where only `drive_the_local_participant` ran (the Sanic spikes test). "
        "⚠ Nothing refuses a `hold` under autoplay: the autopilot would "
        "overwrite it on the next frame."
    ),
    "DeclaredPoseWarps": (
        "A QUEUE, AND ITS TWO WRITERS ARE ITS TWO ENDS. The portal host's "
        "`declare_portal_pose_warps` only appends the bodies a portal pair "
        "carried (`declare`), in `PresentedPoseSet` before "
        "`PresentedPoseStage::Resample`; `advance_presented_body_poses` "
        "(presented_pose), in Resample, reads them and clears the list. A "
        "second declarer (any other warp) is the same shape."
    ),
    "DirtySpecializations": (
        "CORRECT — TWO INSERTERS INTO BEVY'S OWN PER-FRAME DIRTY SETS, ON TWO "
        "FIELDS. The type is Bevy's (`bevy::render::camera`), in the render "
        "world, and Bevy's specialize step consumes it. "
        "`respecialize_meshes_that_arrived` (late_mesh_specialization) only inserts "
        "into `changed_renderables`; `respecialize_views_after_an_msaa_change` "
        "(quality) only inserts into `views`. Both run before "
        "`RenderSystems::Specialize`. Insertion commutes and no field is "
        "written by both."
    ),
    "ShieldRingsView": (
        "CORRECT — ONE REBUILDER AND ONE TOOL THAT APPENDS AFTER IT, IN ONE "
        "SCHEDULE. `rebuild_shield_views` (pose_view) rebuilds the list "
        "each sim tick. capture_scene's `--guard` (`draw_guards`) appends "
        "staged guards, and is added to the sim schedule "
        "`.after(rebuild_shield_views)`. Until 2026-10-21 it was in "
        "`Update` with an edge to the sim system, which orders nothing across "
        "schedules, so a frame with no sim tick appended the guards again onto "
        "the last tick's list. NOT RUN: no `--guard` capture was taken after "
        "the move."
    ),
    "PortalCameraContinuityHostView": (
        "CORRECT — ONE SAMPLER AND ONE TOOL PIN AFTER IT. `present_view_frames` "
        "(render camera) samples the camera each frame; capture_scene's "
        "`apply_capture_snapshot` pins `current_center_world` to the capture's "
        "resolved centre, once the sampler has initialized the view. The "
        "capture binary is a tool, not a game; no shipped app has the second "
        "writer."
    ),
    "PortalObserverViews": (
        "CORRECT — the same pair and the same argument as "
        "`PortalCameraContinuityHostView`, per view. The through-portal windows "
        "read THIS (`view_cones` takes `observer_views.of(viewer.observer)`), "
        "not the one host view. capture_scene pinned only the host view until "
        "2026-10-21, so a capture drew each window for the follow camera's "
        "centre and not for the pinned one; it now pins each local view's own "
        "sample."
        " ⭐ 2026-11-28: the sampler moved into `camera/portal_windows.rs` (`publish_portal_window_views`) beside `camera.rs`; one sampler split over two files of one module, and still one tool pin."
    ),
    "ComposedBodyDemand": (
        "EVERY PRODUCER IS AN IDEMPOTENT SET-INSERT AND THE ONE CONSUMER CLEARS "
        "WHAT IT READ. `crates/ambition_sprite_sheet/src/character/rigged.rs` "
        "stores `HashSet<Entity>`; `declare` only inserts. The five producers "
        "(`declare_hit_flash_demand`, `declare_portal_body_demand`, "
        "`declare_deep_dream_demand`, `declare_quasar_demand`, and "
        "`declare_passage_fade_demand` for a body a door's passage fades) each insert the "
        "roots they read as one image, in `ComposedBodyDemandSet`, which is "
        "ordered before `drive_rigged_presentations`; the driver reads every "
        "declaration and then clears the set. Insertion commutes, so producer "
        "order cannot change what the driver sees; a producer scheduled after the "
        "driver is seen one frame late, inside the 30-frame hold. MEASURED "
        "2026-10-05: with the driver's clear removed, "
        "`a_body_read_as_one_image_is_composited_while_it_is_read` fails (the "
        "body is never let go). ⚠ No test fails when a PRODUCER is deleted: "
        "each declarer is held only by its own reading of the effect it serves. "
        "The seventh file, `crates/ambition_render/examples/rigged_sprite_bench.rs`, "
        "is a benchmark example with its own App: `request_composed_bodies` inserts "
        "every animated actor, `.before(RiggedDriveSet)`, so the bench measures the "
        "composited path; it is the same idempotent insert and never shares an App "
        "with the game's producers."
    ),
    "LocalSessionPolicy": (
        "TWO DEVELOPER TOOLS; THE LATER ONE SAVES AND RESTORES THE EARLIER ONE'S VALUE. "
        "`game/ambition_app/src/dev/rollback_observatory.rs` sets `check_distance` "
        "for a requested rollback proof pulse and restores the prior distance when "
        "the pulse ends (dev runtime only); `game/ambition_app_tools/src/bin/"
        "capture_scene.rs` (`install_capture_presentation`) sets it once at build "
        "time from `--rewind-distance` for the capture binary's own app. The reader, "
        "`crates/ambition_platformer2d_rollback_ggrs/src/local_session.rs`, starts "
        "the local session from the policy and restarts it when the policy differs "
        "from the running one, so a write takes effect at the next session start. "
        "Both can be in one App only in a `dev_tools` capture build. There the capture "
        "write happens once, at build time, before any session starts; the observatory "
        "writes only on a developer's RequestRollbackProof, records the distance it "
        "found as `baseline_distance` (keeping the first baseline if a pulse is already "
        "running) and writes that value back when the proof reports. So the capture's "
        "distance survives a pulse."
    ),
    "ExtensionInvocations": (
        "A QUEUE, AND ITS TWO WRITERS ARE ITS TWO ENDS (fast-iteration I4). "
        "A trigger adapter only APPENDS (`ExtensionInvocations::trigger`, the "
        "boss domain's `queue_boss_special_casts` in `ExtensionSet::Collect`); "
        "`run_phase` only TAKES its phase's items, in `ExtensionSet::Invoke`, "
        "which the host chains after Collect. No field is written by both, and "
        "the queue is empty at every tick boundary, which is why "
        "the app's rollback-coverage test waives it. A second trigger adapter adds a third "
        "file and is the same shape: the held-item domain's `queue_wielded_uses` "
        "(in ambition_abilities, phase wielded_use) is that third file, and the "
        "module-entity domain's `queue_module_entity_ticks` (in the abilities "
        "crate's module_entity file, phase module_entity_tick) is the fourth, and "
        "the conducted-boss trigger `queue_boss_conducts` (in the boss-encounter "
        "crate's conduct file, phase boss_conduct) the fifth, and the "
        "custom-brain trigger `queue_actor_thinks` (in the combat crate's "
        "extension/think file, phase actor_think) the sixth, and the body-contact "
        "trigger `queue_body_contacts` (in the combat crate's extension/contact "
        "file, phase body_contact) the seventh; the combat crate's reaction "
        "triggers `queue_parries` and `queue_strikes` (phase hit_reaction), "
        "its `queue_fighter_specials` and `queue_status_ticks` (phase "
        "technique_execution), are the eighth to tenth files; the group "
        "trigger `queue_group_thinks` (in the abilities crate's group file, phase "
        "group_think, one item per room) is the eleventh. "
        "Each adapter appends only for its own port and phase."
        "Five more trigger adapters, read 2026-11-20, each only appending its own "
        "port's triggers: body contact facts (`trigger::<BodyContactPort>`), projectile "
        "outcomes, hit receptions (the damage crate), the behaviour inbox "
        "(`trigger_entry_with_receipt` for action results and object calls) and story "
        "ticks. Same shape."
    ),
    "ExtensionOutbox": (
        "A QUEUE, AND ITS TWO WRITERS ARE ITS TWO ENDS (fast-iteration I4). "
        "`run_phase` only APPENDS requests that passed the host's checks, in "
        "`ExtensionSet::Invoke`; a request adapter only DRAINS its own port's "
        "items (`ExtensionOutbox::drain::<P>`: the projectile domain's "
        "`lower_projectile_spawns`, the combat domain's `lower_damage_boxes` and "
        "the boss domain's `lower_boss_summons`, and the held-item domain's "
        "`lower_body_sounds` (in ambition_abilities), and its cost settle "
        "`settle_costs`, which drains the cost ports earlier, in "
        "`ExtensionSet::Settle`, and removes the rest of an invocation it "
        "refuses (`ExtensionOutbox::refuse_invocation`), and "
        "the module-entity domain's `lower_module_entity_spawns`, `lower_body_pulls` "
        "and `lower_module_entity_ends` (in the abilities crate's module_entity "
        "file), and the conducted-boss adapters `lower_conducted_poses`, "
        "`drain_drawn_rows`, `drain_limb_poses`, `drain_limb_openings`, "
        "`drain_limb_blows`, `drain_mount_launches`, `drain_speech_bubbles` "
        "and `lower_bursts` (in the "
        "boss-encounter crate's conduct file; each drain system pipes what it "
        "took into the system that applies it), and the custom-brain adapter "
        "`lower_actor_fires` (in the combat crate's extension/think file), the "
        "contact adapters `lower_contact_bounces` and `lower_body_defeats` (in "
        "its extension/contact file), and the portal domain's "
        "`lower_held_portal_pairs` and `lower_light_lines` (in ambition_portal2d), "
        "the ride adapters (`lower_summon_rides`, `lower_dismounts`, "
        "`lower_held_courses`, `lower_dismissals`, in ambition_abilities), and "
        "the combat crate's blast, reaction, special and status adapters "
        "(`lower_blasts`, `lower_parry_answers`, `lower_body_strikes`, "
        "`lower_sleep_areas`, `lower_refills`, `lower_parry_windows`, "
        "`lower_held_statuses`, `lower_time_scales`, `lower_status_clocks`), in "
        "`ExtensionSet::Lower`, chained "
        "after Invoke, and each in its own `ExtensionSet::LowerPort` set, ordered "
        "by install order); a drain takes only "
        "its own port's items. Each port has exactly one adapter IN EACH PHASE: "
        "admission refuses a second offer for a port in a phase "
        "(`Refusal::DuplicateOffer`); `BlastPort` and `HoldStatusPort` are each "
        "offered in two phases, by one adapter per phase. "
        "The wear adapter in conduct/wear.rs drains WearPort in BOSS_CONDUCT; "
        "it consumes only that port's admitted requests. The group adapters "
        "`lower_steers`, `lower_takes` and `lower_releases` (in the abilities "
        "crate's group file) drain `SteerPort`, `TakeItemPort` and "
        "`ReleaseItemPort` in ACTOR_THINK, each only its own port."
        "Twelve more request adapters, read 2026-11-20, each only `drain::<P>`-ing its "
        "own ports (transit, body queries, projectile spawns, inventory exchanges, "
        "action cancellation, actor and breakable creation, signals, contact and self "
        "consumption, object behaviours and calls, story commands and cutscenes, world "
        "posts); their `push`/`retain` calls are on their own local lists. Same shape."
        " The observer-slow adapter `hold_slows` (Contextual Blink level 3, 2026-11-20) "
        "drains only `ObserverSlowPort` in TECHNIQUE_EXECUTION. Same shape."
        " ⭐ 2026-11-28: `mechanism_creation.rs` drains its own port (`drain::<CreateMechanismPort>`), one more adapter end."
    ),
    "BrokenBricks": (
        "A SET THAT ONLY GROWS IN A TICK, ON DISJOINT NAMES (read 2026-10-12). "
        "Each writer only marks a name of a live room (`BrokenBricks::mark`, an "
        "insert into a `BTreeSet`): `break_bricks` marks a block whose authored "
        "look is `Brick` and that breaks when empty, "
        "`drop_planks_when_the_goal_is_taken` marks a plank of `planks_left` "
        "(both in bricks.rs), and castle_end's `the_gate_opens` marks only "
        "`GOAL_GATE`. An insert is commutative and idempotent, so the order of "
        "the writers does not change the set; `mark` returns true on the fresh "
        "insert only, so each name fires its effect once, and no two writers "
        "mark one name. The set leaves only by the attempt reset "
        "(`AttemptScoped`), and its checksum is order-independent. Not "
        "measured by deleting a writer."
    ),
    "DeveloperTools": (
        "NO FIELD IS REACHED BY TWO FILES AT ALL — `census.shared_targets` "
        "returns the EMPTY SET over its six writers, which is the strongest "
        "answer this instrument can give and it is available without reading a "
        "line. The resource is roughly twenty-five independent debug bools and "
        "enums; each writer touches a disjoint field. ⚠ TWO THINGS THE COUNT "
        "MISREADS, both checked: `load_developer_at_startup` appears TWICE in "
        "`crates/ambition_dev_tools/src/persistence.rs` because there are two "
        "definitions of it — the native one at `:74` (a Startup-only "
        "whole-resource load from disk) and a `#[cfg(target_arch = \"wasm32\")]` "
        "no-op at `:113`; both run before `Update` and never in the same build. "
        "And the two capture-tool writers are separate `[[bin]]` targets that "
        "never coexist with `ambition_app`. ⭐ SECOND ANGLE, because a "
        "disjoint-field answer says nothing about rollback: NO reader of this "
        "resource sits inside `GgrsSchedule`. The mechanical-edit chain is the "
        "Q120 propose/admit/project split — propose in `PreUpdate`, and the sim "
        "reads only `ActivePlayerBodyProfile`. Measured by CalculexAmbition, "
        "2026-09-18; the `shared_targets` and per-`[[bin]]` halves re-run here."
        "⭐ 2026-11-10: `census.shared_targets` is still EMPTY over seven writer "
        "files. The new one, `propose_editable_abilities` "
        "(`ambition_dev_tools/src/lib.rs`), touches only "
        "`god_blink_experiences`, for the current experience, mirroring the "
        "editable set's unrestricted blink."
        " ⭐ 2026-11-10 (GOBS-1): `collect_observed_geometry` "
        "(`ambition_render/src/rendering/observed_geometry.rs`) writes only "
        "`observed_geometry_providers`, the installed observers' names that the "
        "menu's cycle steps through, and only when they changed. No other file "
        "writes that field, it is `serde(skip)` (not a setting), and the "
        "selection itself (`observed_geometry_only`) is the menu's alone."
    ),
    "DeveloperRuntimeState": (
        "THREE CONTENDED FIELDS OF FOUR, AND EACH IS A KNOWN SHAPE RATHER THAN "
        "A RACE. `census.shared_targets` names `debug`, `preset_flash` and "
        "`slowmo` across nine writer files. ⭐ `debug` and `auto_apply`-shaped "
        "rows are TWO INPUT SURFACES FOR ONE USER TOGGLE — a developer hotkey "
        "(`handle_debug_hotkeys`) and a cube System row (`SystemMenuParams`), "
        "both `= !current`, which is idempotent per press and cannot be made "
        "one writer without deleting one surface. `preset_flash` is an "
        "ARM/DECAY pair: two independent trigger events set it to `1.0` and "
        "`decay_developer_presentation_flash` reduces it once a frame. ⚠ THE "
        "THIRD WRITER OF `debug` IS `toggle_debug_viz` in "
        "`crates/ambition_render/src/rendering/debug_viz.rs`, and it never "
        "coexists with the other two: `DebugVizPlugin` is installed by the four "
        "secondary game apps (twintrack, mary_o, sanic and smash) and by nothing "
        "under `game/ambition_app` — ⚠ the flagship DOES name "
        "the plugin twice under that path, in COMMENTS in `dev/debug_overlay.rs` "
        "and `dev/debug_overlay/gizmos.rs`, so *\"no reference\"* is the wrong "
        "test and *\"no installation\"* is the right one. ⭐ ROLLBACK ANGLE: "
        "`preset_flash`'s only reader is a HUD text gate (`> 0.0`), and "
        "`slowmo`'s reader publishes a `ClockScaleRequest` every frame "
        "unconditionally — deliberately not edge-triggered, per its own doc — "
        "which a `.min()` fold downstream makes order-free. Measured by "
        "CalculexAmbition, 2026-09-18."
    ),
    "SimTick": (
        "CORRECT — ONE IN-SESSION OWNER PLUS THE SESSION BOUNDARY, the shape of "
        "`GameplayElapsed`. `advance_sim_tick` (`ambition_time/src/lib.rs`) is the only system "
        "that advances it; the other file is `SESSION_SCOPE_RESET`, where "
        "`SessionScopedResources::reset` sets it to 0 at the session edge. That reset "
        "is the Q128 decision (2026-10-03): the tick is session-relative, so two "
        "hosts with different histories agree on it. ⇒ Nothing here is two owners "
        "of one fact (read 2026-10-03)"
        "⚠ A RE-ANCHOR, NOT A SECOND CLOCK (NA-3, 2026-11-19, f7582bf5c). On a guest "
        "that predicts its own body (`PredictsOwnBody`), `predict_own_tick` runs at the "
        "head of the tick and, if the input clock wants a later host tick, sets the "
        "tick to one before it, so the advance owner's next step lands on it. After the "
        "first predicted tick it only moves forward, and each jump is counted "
        "(`GuestPredictionStats::jumps`). The host never runs it (read 2026-11-20)."
    ),
    "ReachWrites": (
        "CORRECT — ONE PRODUCER AND ONE DRAIN (ULTRA-NIGHT, 2026-11-19; darkness "
        "stopped writing in 93a7dea06, 2026-12-02). It maps a reach texture's id to "
        "the rows to upload. Daylight (`daylight.rs`) inserts under its texture's id, "
        "and the lamps' `extract_reach_writes` drains the main-world map into the "
        "render world, which writes it to the GPU. Presentation only, never "
        "simulation state (read 2026-11-20)."
    ),
    "PendingProjectileEmissions": (
        "CORRECT — ONE QUEUE WHOSE ROADS LIVE IN ONE MODULE (2026-11-18, 1d0389200). "
        "The list is `pub(super)`, so only its own module "
        "(`projectile_spawn/pending.rs` and its siblings) reaches it: the emission "
        "writer pushes an accepted request, materialize `take`s the ones due this tick "
        "or the next, a cancelled action's reply removes its own (`cancel`), and a "
        "room's rewind drops that room's (`retain`). The fifth file is the session "
        "edge, which resets it. It is rollback state with its own checksum (read "
        "2026-11-20)."
    ),
    "GuestInputClock": (
        "CORRECT — ONE CLOCK, ROLES THAT DO NOT OVERLAP (NA-3, 2026-11-19). "
        "`take_input_margins` feeds it the host's arrival margins; `take_assigned_seat` "
        "resets it when the host assigns a seat; a guest that does not predict samples "
        "it in `send_local_input`, and a predicting guest samples it in "
        "`predict_own_tick` instead (the sender returns early under `PredictsOwnBody`). "
        "Guest-local presentation of the network, not rollback state (read 2026-11-20)."
    ),
    "WorldSourceHotReload": (
        "A SINGLE-WRITER PATH FIELD AND A FREE-TEXT STATUS LINE NOTHING "
        "BRANCHES ON. ⚠ READ THE `shared_targets` OUTPUT PROPERLY: it reports "
        "`watch_path` as TOUCHED by two files and MUTATION-SHAPED IN ONE, and "
        "the difference is the whole verdict — `hot_reload.rs` sets it once, in "
        "the constructor `WorldSourceHotReload::watching`, and "
        "`dev_runtime.rs` only `.clone()`s it. A census target list is not a "
        "writer list. `last_status` / `pending` / `last_errors` are written by "
        "temporally disjoint events — a filesystem poll, a hotkey or cube row, "
        "and an apply outcome — and the only reader outside production is a "
        "test asserting outcomes; no production branch reads the string. "
        "`auto_apply` is the same two-input-surfaces-one-toggle shape as "
        "`DeveloperRuntimeState`'s `debug`. Measured by CalculexAmbition, "
        "2026-09-18; the touched-versus-mutated split re-run here."
    ),
    "MusicPlaybackState": (
        "FIELD-PRIVATE, AND THE ONLY TWO MUTATORS ARE `begin_track` AND "
        "`silence` — which is why `census.shared_targets` is EMPTY across three "
        "writer files. Each writer is a distinct, non-overlapping trigger: the "
        "adaptive director's tick (`drive_music_director`; since 2026-10-23 it "
        "also plays the radio station, which the menu only records in "
        "`RadioStationState`), a frontend-owner-CHANGE latch "
        "(`apply_frontend_music_policy`, gated on "
        "`matches!(owner, Some(Frontend(_)))` and latched through a "
        "`Local<Option<AudioContextOwner>>` so it fires only on change), and a "
        "context reset. ⭐ THE OVERLAP CASE IS DESIGNED RATHER THAN ABSENT: "
        "an identical title track survives a "
        "Frontend→Frontend reset instead of restarting. ⚠ AND THE RESETS "
        "FUNNEL THROUGH A FREE FUNCTION THE FILE CENSUS CANNOT SEE — "
        "`ambition_audio::music::silence_music_backend` takes "
        "`&mut MusicPlaybackState`, so it is invisible to a `ResMut` scan. It is "
        "NOT a hidden fourth road: its three production callers are "
        "`audio/plugin.rs:274` and `:383` and `music/director/mod.rs:82`, both "
        "files the census already names. Compare `UserSettings`, where the same "
        "`&mut` shape DOES hide a whole crate. Measured by CalculexAmbition, "
        "2026-09-18; the helper's call sites re-derived here."
        " ⭐ RESTATED 2026-11-28: the default-track starter in `library.rs` is "
        "gone. The two writer files are the director "
        "(`drive_music_director`, `music/director/mod.rs`), which chooses, and "
        "`advance_music_playback` (`music/playback.rs`), which reports what the "
        "running group plays back into this state. `MusicPlayback` owns the "
        "groups, so the second writes only the observed track and position."
    ),
    "UserSettings": (
        "NINE WRITER FILES THAT ARE ALL SURFACES, AND THE OWNER IS A CRATE THIS "
        "CENSUS CANNOT SEE. ⛔⛤ `crates/ambition_settings_menu` is the largest "
        "settings writer in the workspace and appears in NO writer list here, "
        "because `apply_settings_option` takes `&mut UserSettings` rather than "
        "`ResMut` — a `ResMut`-keyed census is blind to it by construction. That "
        "function is the single owner of *what a row-step does*, and both app "
        "backends route through it (`menu/dispatch.rs:89` and `:222`, "
        "`kaleidoscope_app.rs:1433`). Beneath it the per-field mutation "
        "primitives are owned once in `crates/ambition_persistence/src/settings` "
        "(`AudioSettings::nudge_master`, `ScreenShaderSettings::nudge_unit`, …), "
        "and the shell's own audio menu calls the same ones with the same "
        "`VOLUME_STEP`. ⇒ Many surfaces, one authority per field. "
        "⚠ THE REMAINING NINE, EACH CHECKED: `load_settings_at_startup` and the "
        "hardware-quality seed fire once (the latter latched on "
        "`video.quality.hardware_seeded`); `crates/ambition_sim_harness/src/runtime.rs` "
        "builds its own headless App and "
        "`game/ambition_app_tools/src/bin/capture_scene.rs` is a standalone "
        "`[[bin]]`, so neither "
        "coexists with the game; `fps_overlay.rs` toggles `video.show_fps` "
        "directly, the same two-input-surfaces-one-toggle shape as "
        "`DeveloperRuntimeState`'s `debug`. The Ambition and basic pause menus "
        "use `RebindInputs::poll` to update binding overrides for the selected "
        "participant. Both video menus use `VideoMenuOption::adjust` for the "
        "shared video settings. "
        "⭐ 2026-11-10: one more surface. `menu_action_activated` "
        "(`menu/dispatch.rs`) applies a settings action from the menu's action "
        "path; the settings themselves are still applied through the owner "
        "crate, as above."
    ),
    "AudioLibrary": (
        "THE `&mut` IS A LAZY HANDLE CACHE, NOT AN AUTHORITY — AND THAT IS A "
        "FACT ABOUT THE TYPE RATHER THAN ABOUT ITS FOUR CALLERS. `AudioLibrary` "
        "declares exactly one `&mut self` method of its own, `preload_track`, "
        "and two more reached through it — `resolve_track` and its thin wrapper "
        "`resolve_track_handle` (`crates/ambition_audio/src/library.rs`). All "
        "three do the same thing: *if* `track.source.handle` is `None`, fill it "
        "from `asset_server.load(track.source.asset_path)`. Nothing adds, "
        "removes or reorders a track, and nothing selects one — "
        "`set_selected_track`/`clear` belong to `RadioStationState` and "
        "`begin_track`/`silence` to `MusicPlaybackState`, two other types in "
        "the same file, which is why a file-granular census points here. "
        "⭐ THE MEMOISATION IS ORDER-INDEPENDENT BY CONSTRUCTION: the value "
        "written is a function of the track's own `asset_path`, and "
        "`AssetServer::load` answers the same handle for the same path, so two "
        "callers racing to fill one slot write the same bytes. ⇒ Four writer "
        "files (three since the radio menu stopped playing tracks itself, "
        "2026-10-23), one authority — the RON catalogue that built the track list — "
        "and four readers that warm it. ⚠ The census cannot see this: `&mut` is "
        "all a `SystemParam` signature carries, and the director threads one "
        "through four call layers to reach the track switch, whose only "
        "library call is the resolve. ⚠ RESTATED 2026-10-16: \"nothing adds, "
        "removes or reorders a track\" is not true since the audio reload. "
        "`AudioLibrary::revise_provider_tracks` replaces ONE provider's "
        "tracks, and its one caller is `publish_revised_audio` "
        "(`crates/ambition_audio/src/catalog.rs`), which Ambition's reload "
        "commit (`publish_audio`) and a demo pack's publication between "
        "sessions (`publish_provider_audio`) both call: one write per "
        "published generation of each provider, from that provider's RON "
        "catalogue. Another provider's track, and an unchanged track with the "
        "path the host resolved, are kept, and a track whose file did not "
        "move keeps its cached handle, so it does not conflict with the lazy "
        "fill above. Still one authority, the catalogue, read at two "
        "moments: startup and a publication."
        " ⭐ 2026-11-28: two writer files remain, `catalog.rs` (`publish_revised_audio`) and the director; the lazy fill in `library.rs` and the frontend policy's resolve are gone."
    ),
    "MapMenuState": (
        "The map crate owns room data, visited state, zoom, and standalone "
        "panel input. `route_menu_lifecycle` closes the standalone panel when "
        "an inventory page opens. This shared lifecycle applies to both "
        "inventory backends. `handle_map_menu_hotkeys` reads "
        "`InventoryUiBackend::effective()` to select the standalone map path."
    ),
    "MenuControlFrame": (
        "`project_primary_menu_frame` writes device input. "
        "`populate_seat_menu_frames` writes only the separate seat frames. "
        "`fold_touch_gestures` adds touch input between population and "
        "consumption. `route_menu_lifecycle` consumes lifecycle edges before "
        "backend navigation. `grid_menu_nav` and `kaleidoscope_focus_nav` "
        "consume navigation edges under mutually exclusive backend gates. "
        "`menu_frame_readers_are_ordered_against_each_other_in_the_shipped_app` "
        "checks the system order in the assembled app."
        "⭐ 2026-11-10: the two menu backends no longer write it "
        "(`grid_backend.rs`, `kaleidoscope_app.rs`): their navigation now reads "
        "per-seat frames (`SeatMenuFrames`). What is left is the device "
        "population and the touch fold above."
    ),
    "ActiveUiCues": (
        "THREE PUBLISHERS OF DISJOINT CUES, EACH FOR A SURFACE THE OTHER TWO DO "
        "NOT HAVE. `publish_shell_ui_cues` "
        "(`ambition_game_shell::basic_presentation`) speaks for the universal "
        "shell chrome, `publish_menu_confirm_prompt` "
        "(`game/ambition_app/src/menu/kaleidoscope_app.rs`) for the cube's "
        "confirm prompt, and `publish_the_select_ui_cue` "
        "(`game/ambition_demo_smash/src/lib.rs`) for the character-select "
        "screen. ⚠ THE "
        "SEPARATION THAT MAKES THIS SAFE IS THE SHELL'S OWN: `pause_menu.rs` "
        "states that the shell menu and the kaleidoscope *\"partition every "
        "live session with no overlap\"* via `ShellPauseMenuSuppressed`, so the "
        "first two cannot both be speaking; the third belongs to a route with "
        "no gameplay session at all. ⇒ Adjudicated on the partition, not on the "
        "absence of a collision — a partition is a fact a reader can re-check."
    ),
    "RadioStationState": (
        "CORRECT — ONE SETTER ROAD AND ONE CONTEXT RESET, and the road was "
        "followed to its only caller rather than inferred from the file. The "
        "type is one private field with `selected_track()` / "
        "`set_selected_track()`; the ONLY production caller of the setter is "
        "`select_radio_station` (`ambition_audio/src/library.rs`), whose own only "
        "call site is the system menu's radio row "
        "(`ambition_app/src/menu/kaleidoscope_app.rs`, through the "
        "`SystemMenuParams` bundle). The second writer file is the context "
        "reset: `reset_audio_request_state_on_context_change` "
        "(`ambition_platformer2d_audio/src/plugin.rs`) assigns `Default::default()` "
        "through the `AudioRequestState` bundle when the audio context changes. "
        "⇒ A human picks a station, a context change forgets it. `clear()` is "
        "the same human road from the same menu file: the radio's Off row "
        "(`SystemOptionId::RadioOff`, 2026-10-23) stops the station and the "
        "level or situation music plays again."
    ),
    "MusicIntent": (
        "CORRECT ABOUT THE WRITERS, AND THE OTHER QUESTION ABOUT THE SAME SYSTEM "
        "IS OWED ELSEWHERE — the two are not the same question and this row "
        "answers only the first. THREE writers, three roles, all inside the actor "
        "monolith. ONE BUILDER: `compute_music_intent` "
        "(`src/music/intent.rs`) folds room, encounter, narrative and radio "
        "requests into the intent every frame, chained before "
        "`drive_music_director` and `.run_if(simulation_authorized)`. ONE "
        "FRONTEND SILENCE: `apply_frontend_music_policy` (`ambition_platformer2d_audio/src/plugin.rs`) "
        "records the frontend context and clears the outgoing disposition on the frame the "
        "simulation DEAUTHORIZES — deliberately ungated *\"so it can observe the "
        "transition\"* and latched to act once per frontend entry. ⇒ The gate is "
        "the arbitration: the builder runs only while authorized, the silence "
        "acts as that stops. ONE CONTEXT RESET: "
        "`reset_audio_request_state_on_context_change` assigns "
        "`*intent = Default::default()` through the `AudioRequestState` bundle "
        "and is registered `.before` BOTH of the others, which is stated rather "
        "than hoped.\n"
        "    ⛔ AND THE SCHEDULE QUESTION IS SEPARATE AND OPEN: "
        "`compute_music_intent` is banked in "
        "`scripts/checks/check_rollback_mutators_run_in_sim.py` as an `Update` writer of "
        "rollback state, owed to ROLLBACK-MUTATOR-POPULATION. *Who owns the "
        "value* and *does a rewind replay the write* are different questions "
        "about one system; a verdict here must not read as an answer to the "
        "other."
    ),
    "FixedStepsTaken": (
        "NOT A SHARED RESOURCE AT ALL — ONE NAME, TWO TYPES, AND THE CENSUS IS "
        "KEYED ON THE NAME. `struct FixedStepsTaken(u32);` is declared INSIDE a "
        "function twice: `ambition_app/src/app/cli.rs` and "
        "`ambition_app/src/headless.rs` each declare their own, `init_resource` "
        "it into their own app, and increment it from a closure system to count "
        "that harness's fixed steps. ⇒ Two local tick counters that share a "
        "spelling and not one byte of state; a third lives in "
        "`ambition_platformer2d_host/tests/demo_shell_smoke.rs`. ⛔ THE ROW IS A "
        "PHANTOM AND THE POPULATION OF 121 IS OVERSTATED BY IT — recorded rather "
        "than deleted, because a census that quietly drops rows it finds "
        "inconvenient stops being a ratchet. `NAME_COLLISION_NOT_ONE_TYPE` "
        "checks the claim: promote either declaration to module scope and the "
        "guard fails, because then the two writers might really share a type."
    ),
    # ── ONE SELECTOR, TWO PRESENTATIONS ──────────────────────────────────────
    #
    # The menu ships TWO backends — the flat Bevy-UI grid and the 3D cube — and
    # they write the same host-side menu state from two files. That is not two
    # authorities while ONE resource decides which of them is effective:
    # `InventoryUiBackend::effective()` (`ambition_menu/src/backend.rs`) returns
    # exactly one variant, `grid_backend_active` is
    # `BEVY_UI_MENU_BACKEND_ENABLED && effective() == Grid`, and every cube
    # writer is gated by `kaleidoscope_backend_active` or
    # `kaleidoscope_menu_visible`, both of which include
    # `effective() == LunexKaleidoscope`. ⇒ At most one of the two files writes
    # in any frame.
    #
    # ⛔ THE GATE IS PER-SYSTEM, SO THE VERDICT IS TOO. `menu/mod.rs` states the
    # architecture — the two navs are ordered against each other because either
    # order is correct, *"at most one backend is effective in a frame, and each
    # nav is gated on its own backend"* — and an OBSERVER takes no `run_if`, so
    # the cube's and grid's pointer observers carry the same test in their
    # bodies instead. A writer that carries neither is the way this verdict
    # fails, which is why `KaleidoscopeCursor` is a separate row.

    # ── two SURFACES, one SETTING ────────────────────────────────────────────
    #
    # ⭐ THE ARGUMENT IS ONLY SAFE WHILE NOTHING DERIVES THE VALUE. A control is
    # not an authority because it writes what a human asked for and nothing
    # recomputes it; add one system that DERIVES either of these and the second
    # surface becomes a fight, not a duplicate. The census staying at exactly
    # these two files is what keeps that true, which is why the verdicts name the
    # files rather than only the systems.
    "PortalEffectSelection": (
        "CORRECT — TWO DEVELOPER SURFACES, ONE SETTING, NO DERIVATION. The type "
        "is one field (`active: PortalVisualEffect`) and its own doc says who "
        "moves it: *\"the host's developer menu cycles it\"*. Surface one is the "
        "egui portal inspector's `effects_section` "
        "(`ambition_app/src/dev/portal_inspector.rs`), which hands "
        "`&mut selection.active` to a row widget; surface two is the cube system "
        "menu, which reaches it through the `SystemMenuParams` bundle "
        "(`ambition_app/src/menu/kaleidoscope_app.rs`). ⇒ Both write what a human "
        "asked for, neither derives the value from anything, and a human drives "
        "one surface at a time. ⛔ Both are `#[cfg(feature = \"portal_render\")]` "
        "and the inspector prints `missing_resource` rather than inserting a "
        "default when the resource is absent — a surface that INSERTED one would "
        "be a third opinion about the initial value. The third file is the "
        "`capture_scene` tool's `--portal-effect off`: an `Update` closure that "
        "sets `Off` every frame, a scripted pin in a tool binary that wins by "
        "design and is not a surface a player has."
    ),
    "PortalCameraContinuitySelection": (
        "CORRECT — the same pair, the same argument, and the same one-field "
        "shape as `PortalEffectSelection`: `camera_continuity_section` "
        "(`ambition_app/src/dev/portal_inspector.rs`) and the `SystemMenuParams` "
        "bundle (`ambition_app/src/menu/kaleidoscope_app.rs`) each offer "
        "`selection.mode` to a human. Written as its own row rather than folded "
        "into its neighbour because the two resources' writer FILES agreeing "
        "today is a measurement, not a shared definition."
    ),
    "MobileTouchState": (
        "CORRECT — ONE PRODUCTION ROAD, AND THE SECOND FILE IS A TRAIT'S MOCK "
        "SEAM RATHER THAN A SYSTEM. ⛔ THE CENSUS NAMES FUNCTIONS, AND FOUR OF "
        "THESE SIX ARE NOT SYSTEMS AT ALL: `press`, `release`, `set_axis_pair` "
        "and `set_touch_button` (`ambition_touch_input/src/virtual_device.rs`) "
        "are `leafwing_input_manager` trait impls taking `&mut World`, and the "
        "trait requires them — `Buttonlike` and `DualAxislike` each demand a "
        "setter so an input kind can be simulated. Their own docs say which road "
        "they are: *\"Test/mocking seam: press the underlying touch state "
        "directly\"*. `set_touch_button` is a private free function with exactly "
        "two callers, both of them those impls.\n"
        "    ⇒ The production writers are the two systems in "
        "`ambition_touch_input/src/bevy_plugin.rs`: "
        "`update_buttons_from_interactions` (the overlay's `Interaction`s and "
        "raw touches) and `read_joystick_messages` (the stick's messages). And "
        "the module doc states the architecture this resource exists to keep: "
        "touch resolves through the participant's `InputMap` *\"exactly like a "
        "keyboard or gamepad — never as a second system writing gameplay/menu "
        "resources directly\"*. ⚠ A mock seam IS a second writer in any world "
        "that calls it; what makes this a verdict rather than a hope is that its "
        "callers are leafwing's simulation entry points, not this repo's "
        "systems."
        " ⭐ 2026-11-28: the leafwing impls moved from `ambition_touch_input/src/virtual_device.rs` to `ambition_input/src/touch_device.rs`; the same mock seam (`set_axis_pair` and the button setters)."
    ),
    "YarnPresentationCue": (
        "CORRECT ABOUT THE VALUE, AND IT NAMES WHAT IT DOES NOT COVER. Two "
        "writers, one per role: `on_present_line` (`ambition_dialog/src/bridge.rs`) "
        "sets `cue.shout` / `cue.whisper` from the line's markup, and "
        "`clear_yarn_presentation_cue` (`ambition_dialog/src/bindings.rs`) is "
        "three lines that assign `false` to both. The clear is a FRAME BOUNDARY, "
        "not a second opinion — its own doc says *\"reset markup cues before the "
        "bridge writes cues for the current frame\"* — and the repo publishes it "
        "as an ordering seam, `YarnPresentationCueCleared`, which "
        "`refresh_yarn_state_mirror` (`ambition_content/src/plugin.rs`) is "
        "registered `.after(..)`.\n"
        "    ⚠ WHAT THIS VERDICT DOES NOT SETTLE, stated so the next reader does "
        "not assume it did: `on_present_line` is an OBSERVER "
        "(`app.add_observer`), so it carries no set and nothing orders it against "
        "the clear. The seam above orders a CONSUMER after the clear; the "
        "PRODUCER's position in the frame is whatever triggers the line event. "
        "⇒ One owner of the value, and an open question about the moment — which "
        "is a different row from this one."
    ),
    # ── the smash select screen: ONE DRIVER, ONE ARRIVAL RESET ───────────────
    #
    # ⭐ THE FOUR BELOW SHARE ONE ARGUMENT AND ARE WRITTEN OUT FOUR TIMES ON
    # PURPOSE. A shared verdict a reader has to assemble from four rows is how a
    # family stops being re-checked member by member — and three of these four
    # have the same pair of writers while the fourth does NOT, which is the
    # distinction a single row would have flattened.
    "SmashSelect": (
        "CORRECT — ONE DRIVER PLUS ONE ARRIVAL RESET. `drive_the_cursor` "
        "(`ambition_demo_smash/src/select_screen.rs`) is the select screen's "
        "single input driver: it reads the frame, resolves the layout's targets "
        "and writes what the seats decided. The only other writer is "
        "`reset_select_frontend_on_arrival` (`ambition_demo_smash/src/lib.rs`), "
        "which assigns `SmashSelect::default()` and nothing else. ⛔ IT IS NOT A "
        "SECOND OPINION ABOUT THE VALUE: it is keyed on `ShellActivationId` "
        "through a `Local`, returns unless `on_the_select_route`, and exists "
        "because *\"the first visit's root outlives the route change\"* — "
        "measured on the second match, arriving back at the lobby with "
        "`ui_roots=1`, where `start_the_battle_when_asked` then refused while a "
        "roster stood and pressing start did nothing at all. ⇒ Arrival is a "
        "LIFETIME boundary, not an authority."
    ),
    "SelectPage": (
        "CORRECT — the same pair and the same argument as `SmashSelect`: "
        "`drive_the_cursor` (`select_screen.rs`) drives it, "
        "`reset_select_frontend_on_arrival` (`lib.rs`) assigns "
        "`SelectPage::default()` on a NEW arrival only. ⛔ Checked at the SITE "
        "rather than inferred from the shared system: the reset writes four "
        "resources in four consecutive statements and this is one of them, so a "
        "future fifth statement is a change to this verdict's subject."
    ),
    "StartRequested": (
        "CORRECT — the same pair as `SmashSelect`, and this one is WHY the "
        "arrival reset exists. `drive_the_cursor` raises it; "
        "`reset_select_frontend_on_arrival` clears it on a new arrival because a "
        "latch left standing re-fires on the next route — the failure Jon "
        "reported as *\"in the second match I select characters press start, but "
        "it just brings me back to the character screen\"*. ⇒ Two writers, one "
        "of which exists to bound the other's lifetime."
    ),
    "LeaveRequested": (
        "CORRECT — AND IT IS A DIFFERENT SHAPE FROM ITS THREE NEIGHBOURS, WHICH "
        "IS WHY THIS ROW IS SEPARATE. Its two writers are PRODUCER and CONSUMER, "
        "not driver and reset: `drive_the_cursor` (`select_screen.rs`) raises it, "
        "and `leave_the_select_screen_when_asked` (`lib.rs`) spends it — "
        "`asked.0 = false` runs BEFORE both of that system's refusals, so the "
        "latch cannot survive the frame it was read in whatever happens next. "
        "⛔ That is also why it is NOT in `reset_select_frontend_on_arrival`'s "
        "four-statement reset while its three neighbours are: a request that is "
        "always spent needs no arrival to bound it. The system's own comment "
        "names the contrast with `StartRequested`."
    ),
    "ControlFrame": (
        "CORRECT — TWO HOSTS, ONE DERIVATION, AND THE SOURCE CALLS IT AN OUTPUT. "
        "`mirror_primary_slot_to_control_frame` "
        "(`runtime/src/input.rs`) is `*frame = "
        "slots.get(PRIMARY)` and nothing else, registered *\"once, for every "
        "host\"* in `PlayerInputSet::Device`; `publish_ggrs_input` "
        "(`rollback_ggrs/src/session.rs`) writes the SAME expression from the "
        "session's confirmed inputs on every GGRS advance. ⇒ Both derive one "
        "value from `SlotControls::PRIMARY`, so they cannot disagree and their "
        "relative order does not matter. ⛔ AND THE THIRD WRITER IS FORBIDDEN "
        "WITH A WITNESS, which is what makes this a verdict rather than a "
        "coincidence: `session.rs` asserts *\"a driver must not write the output "
        "mirror on ANY host\"* under both hosts, because under GGRS this is an "
        "OUTPUT and a driver writing it would feed resimulated input back in as "
        "new input. The input side there is handle zero of `PendingSeatInputs`."
    ),
    "SlotControlLatches": (
        "CORRECT — FIVE SITES, FIVE ROLES, AND THE TWO DESTRUCTIVE ONES CANNOT "
        "BOTH BE INSTALLED. Three files, five sites by `write_sites`. ONE "
        "accumulator from the shaped table: `commit_seat_raw_frames` "
        "(`runtime/src/input.rs`), which folds every "
        "seat's `SeatRawFrames` row in *\"once the shaping stages have all "
        "run\"*. ONE out-of-band accumulator: "
        "`ambition_platformer2d_runtime::input_drive::drive_slot_frame`, the "
        "driver seam, and since 2026-09-18 the only copy of it. ONE clear that "
        "contributes no value: `populate_seat_control_frames` reaches the table "
        "mutably but its single use is `latches.reset(slot)` on the PAUSED "
        "branch — *\"a seat that has stopped being driven must not hand a held "
        "direction to the tick after the pause\"*. Then TWO destructive drains, "
        "both `latches.take(slot)`: `publish_latched_slot_controls` into "
        "`SlotControls`, and `capture_latched_local_input` "
        "(`rollback_ggrs/src/session.rs`) into `PendingSeatInputs` at "
        "`ReadInputs`.\n"
        "    ⇒ The two drains are the whole question, because whichever ran "
        "first would leave the other a neutral table. They are mutually "
        "exclusive: `install_latched_slot_publication` opens with `if "
        "!app.sim_is_fixed_tick() { return; }`, and a rollback host's sim "
        "schedule is `GgrsSchedule`. ENFORCED BY A SCHEDULE-LABEL COMPARISON, "
        "not by convention.\n"
        "    ⛔⛤ AND THE PREDICATE'S NAME NEARLY COST THIS VERDICT. "
        "`sim_is_fixed_tick()` is `self.is(FixedUpdate)` "
        "(`shared_tangle/src/schedule.rs`), NOT *\"the host steps on a fixed "
        "tick\"* — and a rollback host IS fixed-tick in that second sense. "
        "`latched_input_reaches_the_tick.rs`'s own header says so in as many "
        "words: *\"Fixed60Hz, NOT Rollback. Both are fixed-tick.\"* Read the "
        "way the name reads, both drains install under rollback, "
        "`capture_latched_local_input` empties the table at `ReadInputs`, and "
        "`publish_latched_slot_controls` then writes NEUTRAL over every seat in "
        "`Platformer2dSimulationPhase::PlayerInput` — which is "
        "`.in_set(CoreSimulation)`, while `publish_ggrs_input` is "
        "`.before(CoreSimulation)`, so nothing would put the confirmed input "
        "back. That reading predicts total input loss under rollback. It is "
        "wrong, and it is one line of code away from being right.\n"
        "    ⭐ WITNESSED, and the witness had to be built because the shipped "
        "suite could not see it: "
        "`latched_input_reaches_the_tick.rs` accumulates into the latch on the "
        "FRAME clock and never calls the driver helper, so the drain is the only "
        "road. Its header records the poison — all 602 `app_it` tests survived "
        "deleting the installer outright, because `drive_slot_frame` writes "
        "`SlotControls` directly when the composition has no latch, so a test "
        "that introduces input that way cannot witness the seam either way."
        "\n    ⭐ 2026-11-14 (SIMULATION-ISLANDS): a fourth file, the hosted "
        "world's room rollback host (`hosted_world/src/room_rollback.rs`). "
        "While it replays a guest's room it gives each host seat in that room "
        "what its devices gave on the replayed tick: `latches.reset(seat)`, "
        "then the recorded frame through `drive_slot_frame`. Around the replay "
        "it puts back the table as it stood, so the frame being run keeps its "
        "own presses. It is a replay of the accumulator, not a third drain.\n"
        "    ⭐ 2026-11-17: the hosted world's `retire_departed_guests` (`hosted_world/src/lib.rs`) writes this table when a guest client leaves or changes seats: the old seat goes back to neutral, beside its `GuestInputs` record and the participant's leave request, so a departed guest's last frame does not drive the seat on. It runs on the host only, outside a room replay, and writes only the seat it retires."
        "Two more, 2026-11-18/19. `publish_sampled_local_inputs` owns the seats of a "
        "tick-boundary source: it `take`s that seat's render-clock samples and "
        "`accumulate`s the sample, before capture, so the drains above see only the "
        "sample. A predicting guest's `predict_own_tick` `reset`s the devices' seat "
        "and, in a replay, the driven seat before driving it from its record. Neither "
        "is a third drain of a seat a drain above serves (read 2026-11-20)."
    ),
    "BaseGravity": (
        "CORRECT, AND THE SIXTH WRITER IS GONE — Q137 RULED AND THE DEAD PLATE "
        "WAS DELETED 2026-09-19. Six files, seven production sites. ONE developer road, and it is an "
        "INVERSION rather than a writer: a dev hotkey or the menu's Gravity row "
        "writes `AmbientGravityRequest` and `apply_ambient_gravity_requests` "
        "(`runtime/src/gravity/developer.rs`) applies it inside the sim. That seam "
        "exists because the direct version was caught — its own doc records "
        "*\"a developer control that wrote it from `Update` mutated a rewound "
        "value on a schedule that never rewinds\"*, found by "
        "`check_rollback_mutators_run_in_sim.py` on 2026-09-03. ONE shipped "
        "MECHANIC: `drive_wave_encounters` (`encounter_features/src/systems.rs`) "
        "queues two deferred world commands, off `SwitchAction::FlipGravity` "
        "(negate) and `SetGravity(face)` (absolute), and reaches them only "
        "through the single `drain_switch_activations`, so activation ORDER is "
        "owned by that drain and not contested here. THREE lifecycle resets on "
        "three distinct edges, each stated where it lives: "
        "`reset_gravity_on_room_reset` (`RoomReplayAdmitted` + "
        "`NewGameResetCommitted`), `RoomTransitionCombatReset::clear_carryover` "
        "(a room crossing), and `SessionScopedResources::reset` (session "
        "activation and retirement). All three assign the same "
        "`BaseGravity::default()`, so they cannot disagree about the VALUE — they "
        "differ only in WHEN. ONE driver: `set_base_gravity_dir` "
        "(`sim_harness/src/runtime.rs`), which calls "
        "`rebase_after_direct_setup_mutation` rather than leaving a rollback "
        "baseline behind it.\n"
        "    ⭐ THE SIXTH WRITER WAS A DUPLICATED MECHANIC THAT COULD NOT FIRE, "
        "AND IT IS DELETED — Q137, 2026-09-19. The gravity flip-switch system "
        "computed the same negation as the encounter road's FlipGravity arm, "
        "and its only registration in the workspace was an add_systems call "
        "inside its own test module. It was not free: the component was "
        "rollback-registered TWICE so it sat inside the schema fingerprint two "
        "peers compare, the sim-view facts crate rebuilt a view over its "
        "always-empty query every tick, the renderer drew it, and the "
        "rollback exit oracle named it by string. Gravity SWITCHING stays and "
        "the unreachable overlap-plate vertical went, so the component, the "
        "system, both rollback registrations, the view facts, the visual and "
        "the oracle row were removed together. A later pressure plate is an "
        "INPUT into `BaseGravity`, not a second implementation of it.\n"
        "    ⭐ THE SWITCH ARMS WRITE THROUGH `BaseGravity::turn_from` "
        "(2026-11-17), which logs each turn with the room, the tick and the "
        "entry it replaced in `GravityTurnsInRooms`; the room retractor "
        "`retract_room_gravity_turns` (`shared_tangle/src/gravity.rs`, now the "
        "file the scan sees) puts a rewound room's turns back, newest first. It "
        "restores only what that room wrote, so it does not compete with the "
        "resets above, which put the whole room back to the default.\n"
    ),
    "VersusMatch": (
        "ROUTED — TWO WHOLE-RESOURCE WRITERS, AND ONE OF THEM IS THE SURVIVOR OF "
        "A REPAIR THAT SAID IT HAD REMOVED THE CLASS. Two files, two sites, and "
        "both assign the whole resource, which the census page calls *\"the least "
        "separable shape there is\"*. `settle_versus_round` "
        "(`game/ambition_app/src/app/versus_rules.rs`) is the ruleset: registered "
        "`.in_set(CombatSet::Settle)` in the SIM schedule, `run_if` the versus "
        "stage is the active route. `track_versus_roster` "
        "(`game/ambition_app/src/app/versus.rs`) writes `*match_state = "
        "VersusMatch::opening()` on exactly one arm — entering "
        "`VERSUS_GAMEPLAY_ROUTE` with no roster published by this experience — so "
        "it is the match-OPEN reset, not a second ruleset. ⇒ They cannot disagree "
        "about a value: one means *a match is beginning* and the other advances "
        "the one that began.\n"
        "    ⛔⛤ WHAT IS WRONG IS THE SCHEDULE, AND THE FILE ALREADY CARRIES THE "
        "ARGUMENT AGAINST ITSELF. The registration beside the rollback "
        "declaration says the ruleset is on the sim schedule *\"ALL of them\"*, "
        "because a KO-card system in `Update` used to mutate this resource — "
        "*\"calling a system 'the presentation half' does not make the resource it "
        "writes presentational.\"* `track_versus_roster` is forty lines below that "
        "comment, registered into `Update`, writing the same resource. The repair "
        "removed one `Update` writer and read as removing the class.\n"
        "    ⚠ AND IT IS NOT A LINE TO MOVE. It stays in `Update` for a stated "
        "reason — the teardown it is chained with must outlive "
        "`GameplaySimulationRoot`, or leaving gameplay disables the cleanup for "
        "that very transition. So the fix is a PROOF, not a relocation: it is "
        "banked as MENU-RESET-MIDSESSION in "
        "`scripts/checks/check_rollback_mutators_run_in_sim.py`, which owes a probe "
        "showing the write precedes the timeline it would otherwise mutate.\n"
        "    ⛔ THE EXPOSURE IS PEER-COMPARED, NOT RESTORE-LOCAL, which is what "
        "separates this from the other `Update` resets: the registration is "
        "`rollback_resource_clone_checksum` with `versus_match_checksum` over the "
        "round, the phase and the per-team wins, so the row FEEDS the peer "
        "checksum. A `SessionScopedResources`-style waiver cannot cover it — the "
        "reset-before-the-timeline arguments in that guard's WAIVERS are about "
        "rows that are restored, not rows two peers compare.\n"
        "    ⇒ ROUTED rather than CORRECT, and the owed work is the probe, not a "
        "verdict: sample `session_world_entity`, `SessionSeatingSource` and "
        "`AmbitionGgrsSession` on the frame the `(true, false)` arm fires. The "
        "waiver next door was written on the false premise that "
        "`maintain_local_session` gates on a live BODY, and it does not — see "
        "that guard's comment for what replaced it."
    ),
    "SlotControls": (
        "CORRECT — THREE COMMITTERS, ONE PER HOST AND MUTUALLY EXCLUSIVE; THREE "
        "SHAPERS THROUGH ONE HELPER; ONE DRIVER SEAM. Six files, seven sites, and "
        "the table is documented as *\"WHAT EACH SEAT ACTUALLY RECEIVED — the "
        "committed frame every body reads through its `DrivingParticipant`\"*, so "
        "one wrong publisher is a body that moves on the wrong input rather than "
        "a value nobody reads.\n"
        "    THE THREE COMMITTERS. `publish_seat_controls_when_nobody_else_does` "
        "(`actor_monolith/src/control/raw_publication.rs`) copies raw -> slots for "
        "a FRAME-STEP composition and stands down whenever anything else "
        "publishes — the predicate is `another_authority_publishes`, "
        "`latches.is_some() || rollback.is_some()`. `publish_latched_slot_controls` "
        "(same file) drains the latch on the TICK clock, installed only when "
        "`install_latched_slot_publication` finds `app.sim_is_fixed_tick()`. "
        "`publish_ggrs_input` (`rollback_ggrs/src/session.rs`) publishes the "
        "session's CONFIRMED inputs, `.before(CoreSimulation)` in `GgrsSchedule`. "
        "Its own doc states the split: *\"THREE hosts publish a seat's frame and "
        "only one of them is this\"* — fixed-tick, rollback, frame-step. ⇒ Not a "
        "race: two of the three are gated on a predicate and a schedule label, "
        "and the third is only registered by the GGRS plugin. See "
        "`SlotControlLatches` for the drain half of the same exclusivity, and for "
        "how nearly the schedule-label half reads the wrong way.\n"
        "    THE THREE SHAPERS ARE ONE ROAD. `derive_slot_direction_gestures` "
        "(`actor_monolith/src/control/input_systems.rs`), "
        "`apply_player_reset_input_system` "
        "(`game/ambition_app/src/app/sim_systems.rs`) and `warp_portal_input` "
        "(`runtime/src/portal_seat.rs`) all edit through "
        "`shape_seat_frame` (`actor_monolith/src/control/queries.rs`), which "
        "READS the authoritative table via `seat_frame_this_tick` and WRITES "
        "both: *\"which table holds the tick's input depends on the host; which "
        "table a shaped value must reach does not.\"* Writing the non-"
        "authoritative one is harmless because its owner overwrites it; writing "
        "one only loses a host. ⇒ A shaper cannot contest a committer, because it "
        "starts from whatever the committer published.\n"
        "    ⭐ AND THAT HELPER STATES ITS OWN CEILING — *\"MIGRATION "
        "INFRASTRUCTURE. DO NOT MAKE THIS THE PERMANENT MODEL, AND DO NOT ADD "
        "CLIENTS. Three systems use it\"* — with the staged replacement written "
        "out (`SeatInputProposal -> ConfirmedSeatInput -> EffectiveSlotControls`). "
        "MEASURED 2026-09-18: exactly THREE call sites in the workspace, so that "
        "completeness claim is TRUE, which is worth saying because the one in "
        "`versus.rs` forty lines from its own counterexample was not. ⇒ The thing "
        "to guard here is the ceiling, not the count: a fourth client is the "
        "signal to build the stages, and nothing mechanical refuses one.\n"
        "    THE SIXTH IS THE DRIVER SEAM, `runtime::input_drive::drive_slot_frame`, "
        "and it is a LAST RESORT by construction: it writes `SlotControls` only "
        "when the composition has neither a latch nor (under the rollback "
        "wrapper) a `PendingSeatInputs`, which is the smallest headless fixture. "
        "Collapsed onto one owner 2026-09-18 — the rollback crate carried a "
        "duplicate of this arm.\n"
        "    THE SEVENTH FILE IS A TOOL. `capture_scene`'s `hold_player_controls` "
        "writes the primary slot directly, in the sim's `PlayerInput`, after the "
        "committers and before the control frame is mirrored: a capture's "
        "stand-in for a device. It is not a client of `shape_seat_frame` (it "
        "writes `SlotControls` only), so the helper's ceiling is not breached, "
        "and no shipped composition installs it.\n"
        "    ⭐ 2026-11-17: the hosted world's `retire_departed_guests` (`hosted_world/src/lib.rs`) writes this table when a guest client leaves or changes seats: the old seat goes back to neutral, beside its `GuestInputs` record and the participant's leave request, so a departed guest's last frame does not drive the seat on. It runs on the host only, outside a room replay, and writes only the seat it retires."
        " ⭐ 2026-11-28: `portal_seat.rs` no longer writes it."
    ),
    "QuestRegistry": (
        "CORRECT — AN APPEND-ONLY QUEUE WITH SIX PRODUCERS AND ONE DRAIN, AND "
        "THE SPLIT IS THE COMPILER'S RULE SINCE 2026-09-18. (2026-11-17: two "
        "more files reach it through room-logged flag writes — "
        "`game/ambition_content/src/encounters.rs::celebrate_symmetry_attunement` "
        "queues the flag's `FlagSet` through `write_flag_caused_by`, and "
        "`ambition_platformer2d_items/src/encounter_rewards.rs` only calls "
        "`forget_cause` for the writes `FlagWritesInRooms::log_write` drops.) "
        "Nine files, ten "
        "sites, and `--shared-targets` separates them cleanly rather than by "
        "argument: FIVE files reach only `push_event` "
        "(`ambition_boss_encounter/src/systems.rs::update_boss_encounters`, "
        "`ambition_encounter_features/src/systems.rs::{drive_wave_encounters, "
        "apply_wave_encounter_effects}`, "
        "`runtime/src/effect_bus.rs::{apply_flag_effects, "
        "apply_quest_effects}`, "
        "`ambition_platformer2d_runtime/src/quest.rs::push_room_entered_quest_events`, "
        "`persistence/src/npc_provocation.rs::record_npc_provocations` — which "
        "writes an NPC's durable provocation flag through `effect_bus::write_flag`, "
        "the same save-plus-`FlagSet` write `apply_flag_effects` makes, added "
        "2026-09-23; since 2026-11-17 the reducer of fixtures without room "
        "rewinds, while the runtime installs `effect_bus::apply_npc_provocations`, "
        "which logs the write in the NPC's room); TWO "
        "reach only `quests` — `apply_quest_advance_events` "
        "(`ambition_persistence/src/quest/registry.rs`), the one reducer, and "
        "`populate_quest_registry` (`game/ambition_content/src/quest.rs`), which "
        "installs the authored DEFINITIONS; and TWO replace the whole resource, "
        "`begin_fresh_run` (the New Game commit) and `SessionScopedResources::reset`. ⇒ "
        "Six appenders cannot disagree about a value, and order is preserved "
        "because the drain is `std::mem::take` of one `Vec` consumed in "
        "insertion order.\n"
        "    ⛤ AND THE ENFORCEMENT WAS MISSING, WHICH IS THE ONLY THING THIS "
        "VERDICT CHANGED. `pending_events` was a `pub` field, so *\"every producer "
        "uses `push_event`\"* was an observation about today's code rather than a "
        "rule — the difference between this and `ClassBRemapLog`, whose private "
        "`Vec` makes its nine appenders a compiler fact. MEASURED FIRST: the field "
        "was touched outside its module in exactly ONE place, a `#[cfg(test)]` "
        "helper, so the change was a read accessor and one call site. Now private, "
        "poison-verified — restoring the direct access fails with `error[E0616]: "
        "field `pending_events` ... is private`.\n"
        "    ⚠ `quests` IS STILL `pub`, AND THAT IS A CHOICE WITH A NUMBER ON IT: "
        "25 sites across 7 files read it, four of them outside this crate (the "
        "save projection, content authoring, the HUD, a quest condition). It is a "
        "read-mostly map rather than an append-only channel, so encapsulating it "
        "buys much less and costs accessors on every reader. ⇒ Recorded rather "
        "than done; the queue was the half where a second writer could reorder or "
        "drop somebody else's event.\n"
        "    ⛤ A SECOND WRITER OF PROGRESSION, AND IT CAN ONLY UNDO THE DRAIN — "
        "2026-10-03. `retract_boss_defeats_on_replay` (`ambition_boss_encounter/"
        "src/retraction.rs`) calls `retract_caused_by(placement)`, the one road "
        "back. It drops that placement's undrained events and puts each quest step "
        "the drain RECORDED for that placement's latest event back to the "
        "recorded `before`, and only while the quest stands at or past the "
        "recorded `after` (its steps are ordered, so a later step was reachable "
        "only through that one). So it writes no value the drain did not write "
        "first. Fields stay private: "
        "`caused_advances` is written by the drain and taken by this method only. "
        "Poison-verified: pushing the boss event without a cause, or dropping the "
        "guard on `after`, each reddens its own witness "
        "(`boss_replay_retraction.rs`, `registry.rs` tests). The content payout "
        "(`grant_quest_completion_rewards`) follows the quest back, through "
        "`OwnedItems::take`."
        "\n    ⛤ AND A ROOM'S REWIND, THROUGH THE SAME ROAD — 2026-11-11 (ISL-2d). "
        "`retract_room_encounter_clears` (`ambition_encounter_features/src/"
        "room_writes.rs`), `retract_room_flag_writes` and "
        "`retract_room_quest_causes` (`effect_bus.rs`) each call "
        "`retract_caused_by` for the causes a rewound room queued after the saved "
        "tick (a wave clear, a flag write, a pickup's `ItemCollected`), or "
        "`forget_cause` where a later write of the same kind stands. Same road, "
        "same guard on `after`, so they write no value the drain did not write "
        "first. Witnesses in `a_room_rewinds_alone.rs`; the flag arm was "
        "poison-verified."
        " ⭐ 2026-11-13 (DIALOGUE-CHECKPOINT 1): `fact_horizon.rs` rebuilds it in the checkpoint reducer from the restored quest steps, by the rule a session builds it by."
    ),
    "OwnedItems": (
        "ROUTED — TEN WRITER FILES COLLAPSE TO A HANDFUL OF IMPLEMENTATIONS, AND "
        "WHAT IS OPEN IS THE SCHEDULE OF TWO OF THEM. The type is already "
        "encapsulated: `counts: [u32; ITEM_COUNT]` is PRIVATE "
        "(`ambition_items/src/lib.rs`) with exactly three `&mut self` methods — "
        "`grant(item, n)`, `take(item, n) -> u32` and `apply_persisted(&[..])` — "
        "so no writer can reach the array. ⇒ Grants are per-item additions and "
        "COMMUTE; `take` is saturating and returns what actually came out, so two "
        "takers of a short bag cannot both succeed and silently double-spend.\n"
        "    ⭐ AND TWO PAIRS OF WRITERS ARE ONE IMPLEMENTATION EACH, which the "
        "file-granular census cannot see — the same shape as "
        "`ProjectileSeqCounter`. `open_ecs_chests` (`features/ecs/chests.rs`) "
        "delegates to `pickups::grant_pickup`, the road `collect_ecs_pickups` "
        "already takes, and says why in place: *\"Teaching the chest a second copy "
        "would be four payload kinds to keep in agreement forever.\"* And the shop\'s "
        "two directions are `ambition_items::shop::{buy, sell}` behind one "
        "`ShopTransactionRequested::apply`. The rest: `apply_item_grants` "
        "(narrative), `apply_item_uses` (a menu\'s consumable, from a host "
        "intent), `grant_quest_completion_rewards` (quest rewards), "
        "`throw_held_item_system` (the one gameplay take; the portal gun\'s own "
        "pickup went on 2026-11-11, when it became an ordinary held item), "
        "`answer_door_lock_presses` (`runtime/door_locks.rs`, 2026-12-03: a "
        "press on a key lock takes one key through the saturating `take`, only "
        "after `count` says the bag holds one, the way a quest hands its items "
        "in), and two wholesale roads — `restore_inventory_from_save` through "
        "`apply_persisted`, and `restore_owned_items_to_checkpoint` through "
        "`reduce_owned_items_to_baseline`, which is `*owned = baseline.clone()` "
        "(a New Game takes this one too, with the starter bag pinned).\n"
        "    ✅ AND THE SESSION EDGE (2026-10-04, moved 2026-10-05): "
        "`StartingBag::begin_the_session` (`items/starting_bag.rs`) is a third "
        "wholesale road, `*owned = bag.clone()`. The adoption of a candidate "
        "session calls it (`PreparedCandidateSession::adopt`, the provider) with "
        "the bag that the experience of that session declares, before the session "
        "world is live, and nothing else calls it. Before 2026-10-04 the bag was "
        "the one item fact that no session edge reset: an Ambition bag reached a "
        "Sanic session and Sanic\'s save, and two peer rows differed for 30 "
        "ticks. Held by "
        "`shell_host_lifecycle::a_bag_that_a_session_changed_reaches_a_later_session_through_its_save_only`. "
        "The first repair gave each session the bag of the PROCESS from a system "
        "in `SessionScopeSet::Activate`; that system is deleted, because on the "
        "shell host the process bag was Ambition\'s starter set and a fresh Sanic "
        "session began with its 10 items. Held by "
        "`shell_host_lifecycle::each_experience_begins_with_its_own_bag`. "
        "⚠ It is a helper with an exclusive world, not a registered system, so "
        "the mutator scan can make no finding about its schedule: the argument "
        "that it runs before the timeline is on the function.\n"
        "    ✅ THE MENU PAIR LEFT ON 2026-09-28. Both inventory backends read the "
        "bag (`Res<OwnedItems>`) and ask for a consumable through an "
        "`ItemUseRequested` host intent; `apply_item_uses` spends it inside the "
        "timeline.\n"
        "    ⚠ AND THE LIVE BAG IS NOT PEER-COMPARED, which the Q129 ruling "
        "(2026-10-03) now owns: `OwnedItems` is `rollback_resource_clone` — "
        "restored on a rewind, `feeds_peer_checksum() == false` — while "
        "`OwnedItemsBaseline(OwnedItems)` is `rollback_resource_clone_checksum` "
        "projecting `to_persisted()` rows. So a resimulation that diverges in the "
        "LIVE bag is invisible to the peer checksum until a checkpoint capture "
        "folds it into the baseline. That asymmetry is deliberate on the baseline "
        "side and unexamined on this one.\n"
        "    ⚠⛤ METHOD NOTE, because the obvious census is wrong twice: grepping "
        "`\\.(grant|take|apply_persisted)\\(` over these ten files reports FOUR takes "
        "in `kaleidoscope_app.rs` and an `apply_persisted` in "
        "`game/ambition_content/src/quest.rs`, and every one of those five is a "
        "different type — `Option::take` on an armed row and a capture, and "
        "`QuestState::apply_persisted`. A method name is not a receiver. Follow "
        "each writer to the expression that changes `counts` instead."
        " ⭐ 2026-11-10 (ISL-2d): two writers are room-rewind retractors, the "
        "inverse of a write another listed file made. `minted_horizon.rs`'s "
        "takes back the item a retracted grant added and puts back a retracted "
        "throw's spend (`put_back`, the uncapped inverse of `take`); "
        "`ambition_platformer2d_runtime/src/world_schedule.rs`'s puts back the "
        "cells `apply_item_uses` (`narrative.rs`) spent from a rewound room "
        "(`BagUsesInRooms`). The bag is shared by rooms, so each inverts only "
        "its own room's writes after the saved tick: no other room's count is "
        "touched."
        " 2026-11-13: the portal inventory adapter no longer writes it."
        "⚠ A FOURTH ROAD, 2026-11-18 (e36f11750): `inventory::apply` runs an exchange "
        "on a CLONE of the bag through the same `grant`/`take`, and on success replaces "
        "the bag with it (`*resource_mut::<OwnedItems>() = bag`). It runs with the "
        "world exclusively borrowed, so nothing interleaves; a refused exchange writes "
        "nothing. It is the atomic form of the methods above, not a second authority "
        "(read 2026-11-20)."
        " ⭐ 2026-11-28: `committed_bag.rs` (CW2) decides held proposals on confirmation through `grant`, `take` and `put_back`; the same private methods, so takers still cannot double-spend."
    ),
    "BossDefeatsSinceCheckpoint": (
        "CORRECT — ONE RECORDER, ONE TAKER, TWO FORGETTERS, ONE TYPE "
        "(BOSS-REPLAY-RETRACTION, 2026-10-01). The map is private "
        "(`ambition_boss_encounter/src/retraction.rs`). `record` is called only at "
        "the `Cleared` edge of `update_boss_encounters` (`systems.rs`). "
        "`take_for_replay` (a room replay) and `take_for_restore` (a checkpoint "
        "restore, which also takes the dying participant out of each kept "
        "defeat's `present`, Q151) are called only by "
        "`retract_boss_defeats_on_replay`, on an ADMITTED replay. `forget_all` "
        "is called by the checkpoint commit and "
        "the fresh-run reducer (both in `retraction.rs`) and by "
        "`SessionScopedResources::reset` (`teardown.rs`) at the session edge. "
        "Every writer runs in the simulation schedule or the checkpoint apply, "
        "and the type is rollback state with a value checksum "
        "(`boss.defeats_since_checkpoint`)."
    ),
    "EncounterClearsInRooms": (
        "CORRECT — ONE RECORDER AND ITS RETRACTOR (ISL-2d, 2026-11-11). The list "
        "is private (`ambition_encounter_features/src/room_writes.rs`): `record` "
        "is called only by `apply_wave_encounter_effects` (`systems.rs`) when a "
        "wave clears in a room, with its room, tick and the switches' prior "
        "values; `retract_room` only by `retract_room_encounter_clears`, the "
        "retractor registered beside it, at a room's rewind. Rollback state with "
        "a value checksum (`resource.encounter_clears_in_rooms`)."
    ),
    "QuestCausesInRooms": (
        "CORRECT — ONE RECORDER, ITS PRUNER AND ITS RETRACTOR (ISL-2d, "
        "2026-11-11). The list is private (`ambition_combat/src/events.rs`): "
        "`record` is called only by `collect_ecs_pickups` (`pickups.rs`), with "
        "the take's room and tick; `prune` (the causes past the rewind horizon) "
        "only by `apply_quest_effects` and `retract_room` only by "
        "`retract_room_quest_causes` (both `effect_bus.rs`). The pruner drops "
        "only what no rewind can reach, so the recorder and it cannot disagree "
        "about a live entry. Rollback state with a value checksum "
        "(`resource.quest_causes_in_rooms`)."
        " ⭐ 2026-11-11 (ISL-1b): `interact.rs` only `record`s a talk's cause, dated in the talker's room; `retract_room` is still only the retractor's."
    ),
    "FlagWritesInRooms": (
        "CORRECT — THREE RECORDERS THROUGH ONE METHOD, ONE RETRACTOR (ISL-2d, "
        "2026-11-17). Every write goes through `FlagWritesInRooms::log_write`: "
        "`effect_bus::write_logged_flag` (flag requests and NPC provocations), "
        "`celebrate_symmetry_attunement` through that same helper, and "
        "`retire_rewards_for_rearmed_encounters`, which logs the looted flag a "
        "switch clears. Each stamps the room and tick of the act; "
        "`retract_room_flag_writes` takes out a rewound room's writes after the "
        "saved tick. The type is rollback state with a value checksum."
    ),
    "BagUsesInRooms": (
        "CORRECT — ONE RECORDER AND ITS RETRACTOR (ISL-2d, 2026-11-10). The list "
        "is private (`ambition_platformer2d_items/src/narrative.rs`): `record` is "
        "called only by `apply_item_uses`, when a body's cell use spends from the "
        "bag, with the body's room and tick; `retract_room` only by the room-write "
        "retractor `ambition_platformer2d_runtime/src/world_schedule.rs` registers, "
        "which takes out the rewound room's uses after the saved tick. Both run "
        "in the simulation or at a rewind, and the type is rollback state with a "
        "value checksum (`item.bag_uses_in_rooms`)."
        "A second recorder, 2026-11-18 (e36f11750): an applied inventory exchange "
        "`record_spend`s and `record_gain`s each item it moved, with the caller's room "
        "and tick, so the same retractor takes it out at that room's rewind. Recorders "
        "only append (read 2026-11-20)."
    ),
    "BagSpendsSinceCheckpoint": (
        "CORRECT — ONE RECORDER, THREE FORGETTERS, ONE TYPE (review 2026-10-05, "
        "P3). The list is private (`crates/ambition_held_items/src/lib.rs`) and append-only between "
        "forgets. `record` is called only by `throw_held_item_system` "
        "(`ambition_held_items/src/lib.rs`), when a throw spends a quantity of the "
        "bag into a minted object, and the spend names that object. `forget_all` "
        "is called by the checkpoint commit and the checkpoint/fresh-run reducer "
        "(both in `minted_horizon.rs`, the same two systems that forget "
        "`RewardGrantsSinceCheckpoint`) and by `SessionScopedResources::reset` "
        "(`teardown.rs`) at the session edge. The checkpoint restore's acceptance "
        "(`resume_at_checkpoint_on_reset`) only READS it, to keep spent the "
        "quantity of each object the restore keeps. Every writer but the teardown "
        "runs in the simulation schedule or the checkpoint apply, and the type is "
        "rollback state with a value checksum (`resource.bag_spends_since_checkpoint`)."
        " ⭐ 2026-11-28: `pocket_objects` (`ambition_platformer2d_items/src/pickups.rs`) `record`s a stow's spend, a second recorder through the same `record`."
    ),
    "RewardGrantsSinceCheckpoint": (
        "CORRECT — TWO RECORDERS OF DISJOINT SOURCES, ONE TAKER, THREE FORGETTERS, "
        "ONE TYPE (BOSS-REPLAY-RETRACTION, 2026-10-02). The list is private "
        "(`items/pickup/minted_horizon.rs`) and append-only between forgets. "
        "`record` is called by `collect_ecs_pickups` (`features/ecs/pickups.rs`) "
        "for a collected pickup and by `open_ecs_chests` (`features/ecs/chests.rs`) "
        "for an opened chest; each grant names its own source: a mint by its "
        "parent, a boss reward chest by its placement, and since 2026-10-04 a "
        "placed pickup or an ordinary chest by the participants in its live room "
        "when it was taken (`GrantSource::Authored`, Q151). "
        "`take_for` is called only by `retract_mints_of_retracted_boss_defeats`, "
        "on an announced retraction. `forget_all` is called by the checkpoint "
        "commit and the checkpoint/fresh-run reducer (both in `minted_horizon.rs`) "
        "and by `SessionScopedResources::reset` (`teardown.rs`) at the session "
        "edge. The checkpoint restore's acceptance (`resume_at_checkpoint_on_reset`) "
        "only READS it (`kept_by_restore`), to pin the bag and purse of the grants "
        "the restore keeps (Q151). Every writer but the teardown runs in the "
        "simulation schedule or the checkpoint apply, and the type is rollback "
        "state with a value checksum (`resource.reward_grants_since_checkpoint`)."
    ),
    "ConsumedSinceCheckpoint": (
        "CORRECT — TWO RECORDERS OF DISJOINT ROWS, ONE DISOWNER, TWO FORGETTERS, "
        "ONE TYPE (Q151, 2026-10-04). The map is private (`features/ecs/pickups.rs`). "
        "`record` is called only by `record_consumed_pickups`, on the tick a "
        "one-time pickup's `Consumed` row is new, with the participants in its "
        "live room. `record_spent` (added 2026-10-08, Q63) is called only by "
        "`open_ecs_chests` (`features/ecs/chests.rs`), on the tick an authored "
        "chest's `Spent` row is new; a chest id is never a pickup id, so the two "
        "recorders never write one key. `keep_only_owners` is called only by "
        "`disown_consumed_pickups_on_restore`, on an ADMITTED checkpoint restore. "
        "`forget_all` is called by `forget_consumed_pickups_at_checkpoint` on a "
        "checkpoint commit and by `SessionScopedResources::reset` (`teardown.rs`) "
        "at the session edge. The restore's acceptance "
        "(`resume_at_checkpoint_on_reset`) only READS it (`owned_by`, "
        "`spent_owned_by`), to pin the rows a spared participant owns. Every writer but the teardown runs in "
        "the simulation schedule, and the type is rollback state with a value "
        "checksum (`feature.consumed_since_checkpoint`)."
        "⭐ 2026-11-10: a third recorder of disjoint rows. "
        "`record_spent_breakables` (`ambition_breakables/src/returns.rs`) calls "
        "`record_spent` for a spent Persistent breakable's own sim id, with the "
        "participants in its live room; no pickup row is written there."
        "`record_spent` gained a second caller 2026-11-18 (6a98fe604): `consumption.rs` "
        "records a consumed persistent destructible with its room's participants, after "
        "`AuthoredOccurrences::spend` wrote its row. A destructible's id is not a "
        "chest's or a pickup's, so the recorders still never write one key (read "
        "2026-11-20)."
    ),
    "AuthoredOccurrences": (
        "CORRECT — SEVEN WRITER FILES ONTO SIX `&mut self` METHODS, AND THE ENTRY "
        "RULE IS ENFORCED INSIDE THE TYPE. `rows: BTreeMap<SimId, "
        "OccurrenceWhereabouts>` is PRIVATE "
        "(`shared_tangle/src/lifecycle/continuity.rs`) and there are exactly four "
        "ways to change it: `republish_custody(carried)` — THE ONE ENTRY ROAD, "
        "taken by `project_custody_onto_authored_occurrences` off `InCustodyOf`; "
        "`republish_placements(room, placements)` — the whereabouts updater, "
        "taken by `record_placed_ground_items` (`ambition_held_items/src/lib.rs`); "
        "`adopt_rows(rows)` — wholesale, taken by the durable-load and rewind "
        "roads (`adopt_occurrence_checkpoint_from_save` and `adopt_the_ledger` in "
        "`actor_monolith/src/session/durable_horizon.rs`, "
        "`restore_occurrence_baseline` in the same continuity module, which is "
        "also how a New Game clears it: it restores a pinned EMPTY ledger); and "
        "`SessionScopedResources::reset` at the session edge. The fifth, added "
        "2026-10-01 (BOSS-REPLAY-RETRACTION), is `retract(ids)`: it REMOVES the "
        "rows of the mints of a boss defeat that a replay retracted, taken by "
        "`retract_mints_of_retracted_boss_defeats` (`items/pickup/"
        "minted_horizon.rs`). It removes rows and adds none, so the entry rule "
        "below is unchanged. The sixth FILE, added 2026-10-01 (Q38, OW3), is "
        "`record_placed_bodies` (`construction/src/whereabouts.rs`): it "
        "takes `republish_placements` for a persistent authored body whose "
        "custody just ended, the item producer's road under the same entry rule, "
        "and adds no method. (The away population set of the same module, "
        "`AwayFromAuthoredRoom`, is not a writer: it is an input of the custody "
        "projection, which stays the one caller of `republish_custody`.) The "
        "sixth METHOD and seventh FILE, added 2026-10-04 (Q154), is "
        "`consume(ids)`, taken by `record_consumed_pickups` "
        "(`actor_monolith/src/features/ecs/pickups.rs`) for an AUTHORED pickup "
        "with `HazardRespawn::Never` that a body took. It is a deliberate second "
        "entry, and only for an ENDED occurrence: it writes `Consumed` only where "
        "the id has no row, so it can neither revive nor move a live occurrence, "
        "and no method turns `Consumed` back into a live row. A consumed pickup "
        "carries no `SpawnedThisAttempt`, because it is authored.\n"
        "    ⭐ THE UPDATER CANNOT BECOME AN ENTRY, AND THE TYPE IS WHAT STOPS IT. "
        "`republish_placements` inserts only where the existing row is "
        "`InCustody` or `Placed`, collects every other id into a `BTreeSet` and "
        "is `#[must_use]` — *\"a silent veto here would delete an occurrence from "
        "the durable world and look like nothing happening, so the caller is made "
        "to say what it means by them.\"* The producer agrees from its side: it "
        "skips anything the ledger does not already remember, because *\"an object "
        "cannot change rooms without being carried.\"* ⇒ Q141's claim that this "
        "ledger has *\"exactly ONE entry road\"* HOLDS FOR A LIVE OCCURRENCE — "
        "CHECKED 2026-09-18 rather than quoted, which is worth saying on a day two "
        "other completeness claims in this tree turned out one true and one "
        "false. An ENDED occurrence enters through `consume` (above), which writes "
        "only the terminal state. The seventh METHOD and eighth FILE, added "
        "2026-10-08 (Q63), is `spend(ids)`, taken by `open_ecs_chests` "
        "(`actor_monolith/src/features/ecs/chests.rs`) for an AUTHORED chest a "
        "body opened. Like `consume` it writes a terminal row (`Spent`) only where "
        "the id has no row, so it can neither revive nor move a live occurrence; "
        "a chest is never carried, and a `Spent` occurrence is still built "
        "(opened), so no object leaves the world through it. The eighth to "
        "tenth METHODS, added 2026-10-08 (BAG-RECORD-HORIZON), are the "
        "runtime-mint PROVENANCE mark kept beside the rows: `mark_mints(ids)`, "
        "taken by `record_placed_ground_items` for every item whose "
        "`SpawnOrigin` is `Dynamic`, whatever its row; `adopt_mints(ids)`, taken "
        "by the durable-load roads beside `adopt_rows`; and "
        "`compact_ended_mints()`, taken by `compact_ended_mints_at_checkpoint` "
        "(`shared_tangle/src/lifecycle/continuity.rs`) at a checkpoint commit "
        "BEFORE the baseline is captured. The last removes the `Consumed` row of "
        "a MARKED id and nothing else: an authored `Consumed` (a taken pickup) "
        "and a `Spent` (an opened chest) are never marked, so they stay for the "
        "run. No new writer file, and `admit_mints` marks the ids it admits. "
        "The eleventh METHOD and ninth FILE, added 2026-10-09 (NAVIGATION slice "
        "2), is `admit_crossing(id, room, at)`, taken by `cross_on_errands` "
        "(`actor_monolith/src/body/errand.rs`) when a persistent "
        "authored body on an errand goes into another live room by its own "
        "movement. It is a deliberate third entry for a LIVE occurrence, beside "
        "custody and a mint: a body is no longer moved between rooms only by "
        "being carried, so \"an object cannot change rooms without being "
        "carried\" stays true of objects and not of bodies. It writes `Placed` "
        "in the room the body went into, from no row or from a `Placed` row; a "
        "row in custody and a terminal row are refused (`#[must_use]`). The "
        "crossing writes it, not `record_placed_bodies`, because only the "
        "crossing knows the move happened: a `Placed` row in another room is a "
        "stale duplicate to that producer. Its witness (with the write "
        "removed, the rebuilt hub had a second dog) was deleted in 392defdb08, "
        "when the dog tests were cut to one build per question; NO ARM WITNESSES "
        "THIS WRITE NOW (2026-11-11). The tenth FILE, added 2026-11-16 "
        "(SS1), is `leave_through_zones` (`actor_monolith/src/body/direction.rs`): "
        "a body a cutscene sends out through a loading zone takes the same "
        "`admit_crossing`, under the same refusals; no new method.\n"
        "    ⛔⛤ AND THE REGISTRATION HISTORY IS THE OPPOSITE OF A FIX TO REACH "
        "FOR. This was `declare_rollback_derived_resource` — in no snapshot — "
        "while `adopt_rows` was already a non-rederived producer, which its own "
        "`rewind_argument` had named as the trigger for becoming registered value "
        "state. The probe was PRESENCE-ONLY, so it reported `count: 1, xor: 0` "
        "whatever the ledger held: the promise was checked for EXISTENCE and never "
        "for TRUTH. ✅ Repaired to `rollback_resource_clone_checksum` over a "
        "domain-separated fold of `(SimId, whereabouts)`, "
        "`GGRS_ROLLBACK_SCHEMA_VERSION` 194 -> 195, poison-verified by reverting "
        "to `Derived` and watching the desync and the tick-7 stall come back. ⇒ "
        "Do NOT read \"make it derived\" as the answer here; that WAS the defect.\n"
        "    ⚠ WHAT IS STILL OPEN IS A PRODUCT QUESTION, NOT AN AUTHORITY ONE. "
        "`Q141` asks whether a runtime-spawned ground item may be durable at all — "
        "an object that arrives already lying on the ground and is never picked up "
        "cannot be remembered, by construction of the single entry road. If the "
        "answer is yes it needs a SECOND entry point stated as deliberately as "
        "the first, and anything that gains one must stop carrying "
        "`SpawnedThisAttempt`, because \"the attempt reclaims it\" and \"the durable "
        "world remembers it\" are contradictory answers about one object."
        "⭐ 2026-11-10: `record_spent_breakables` "
        "(`ambition_breakables/src/returns.rs`) is a further writer file, and "
        "it changes the rows only through `spend`, for a Persistent authored "
        "breakable that broke and has no whereabouts row: the entry rule still "
        "lives inside the type."
        "⭐ 2026-11-10 (ISL-2d): the room-write retractor that "
        "`ambition_platformer2d_runtime/src/world_schedule.rs` registers for "
        "`ConsumedSinceCheckpoint` takes the seventh method, `restore_row(id, "
        "row)`: when a room rewinds it puts back the row each terminal write "
        "(`consume`, `spend`, `end`) of that room replaced after the saved tick, "
        "from the undo log the writers stamp. It is the undo of those writers, "
        "not a new source of rows: it writes only what one of them replaced."
        "The eighth FILE, added 2026-11-18 (6a98fe604), is the breakables crate's "
        "`consumption.rs`: an atomic consumption of a PERSISTENT authored destructible "
        "takes the chest's `spend(ids)` after checking that the object has no row, and "
        "asserts it wrote one. It adds no method, and writes only a terminal `Spent` "
        "row where none was, so the entry rule is unchanged (read 2026-11-20)."
        " ⭐ 2026-11-28: `ship_case` (`game/ambition_content/src/intro/workshop.rs`, an authored command) builds a copy with `with_custody_held` and `republish_placements` to move the carried case to the siding, then assigns it back: the type's own roads, not a new one."
    ),
    "WorldlineHistoryView2d": (
        "CORRECT — A TELEMETRY VIEW WITH ONE PUBLISHER, ONE PRUNER AND ONE DEPTH "
        "SETTING. `publish_worldline_history` and "
        "`clear_worldlines_without_live_spacetime` are both in "
        "`ambition_relativity2d/src/telemetry.rs` — publish and prune of one view, "
        "in the crate that owns it — and `TwinTrackExperiencePlugin::build` "
        "(`game/ambition_demo_twintrack`) sets its depth once, when the demo is "
        "composed. ⇒ A view is not authority: nothing simulates from it. ⚠ Read as "
        "TWO files by the census and THREE sites by `write_sites`, which is the "
        "distinction that matters here — the two telemetry systems are the pair, "
        "and they are in one module by design."
    ),
    "ClassBRemapLog": (
        "CORRECT — AND IT IS THE CASE WHERE MANY WRITERS ARE THE DESIGN, ENFORCED BY "
        "THE TYPE. Seven files write it and that is the contract: "
        "`ambition_platformer2d_shared_tangle/src/class_b.rs` holds a PRIVATE "
        "`entries: Vec<ClassBRemapEntry>` whose only `&mut self` methods are "
        "`record(body, kind)` and `clear()`, so a Class-B writer cannot reach the "
        "ledger any other way — measured 2026-09-18, the impl has exactly those two. "
        "⇒ Seven appenders and one clearer is not seven authorities; it is one "
        "append-only ledger with seven reporters. ⭐ AND THE MULTIPLICITY IS THE "
        "SUBJECT OF ITS OWN ORACLE: `contentions()` reports every body that took two "
        "or more remaps in one frame, which is §6.1 invariant 5's violation shape, "
        "and it scans the append-ordered `Vec` rather than a hash container (ADR "
        "0023). The one clearer, `clear_class_b_remap_log`, is registered "
        "`.before(Platformer2dSimulationPhase::CoreSimulation)` in "
        "`GameplaySimulationRoot` (`ambition_platformer2d_runtime/src/lib.rs`), which "
        "is what makes the frame scope real. ⭐ ITS `declare_rollback_derived_resource` "
        "REASON IS TRUE, which is worth saying because `AuthoredOccurrences`'s was "
        "not: *\"frame-local diagnostic ledger cleared before every simulation "
        "step\"* — the clear is upstream of every writer, so a replayed frame "
        "rebuilds the whole value. ⚠ One writer reads as a bundle rather than a "
        "system, `<param bundle: TransitBodies>` in `room_transition/commit.rs`; "
        "that is the census reporting honestly, not a hidden writer."
        "The eighth file, `pending_transit.rs` (Contextual Blink, 2026-11-18), holds "
        "the log only to hand it to `extension::transit`, the existing recorder, so it "
        "is the same append road (read 2026-11-20)."
    ),
    "ControlledSubject": (
        "CORRECT — ONE IN-SESSION OWNER PLUS THE SESSION BOUNDARY, and the second "
        "\"writer\" is not an authority. `resolve_controlled_subject` (`control/possession.rs`) is the "
        "only production system that writes it inside a session; the other file is "
        "`SESSION_SCOPE_RESET`, where `SessionScopedResources::reset` returns it to "
        "its default at the session edge. MEASURED 2026-09-18 per SYSTEM rather than "
        "per file: exactly one `ResMut`/`resource_mut` site in that file, in that "
        "one function, with comments and test modules stripped. ⇒ Nothing here is "
        "two owners of one fact. ⚠ SINCE 2026-11-14 A HOSTED GUEST HAS ITS OWN, "
        "and the two never run together: `view_own_seat` (`hosted_world/src/lib.rs`) "
        "writes it only while `SimulationAsleep` is present, which is exactly when "
        "the guest gate has put `PlayerInput`, and the resolver in it, to sleep. "
        "The resolver names seat 0; a guest's subject is the body its `LocalSeat` "
        "drives."
    ),
    "ImpactHitstop": (
        "CORRECT — THREE ARMERS THAT SHARE ONE MAX-MERGE, PLUS THE SESSION "
        "BOUNDARY. The impact freeze is armed by "
        "`request_impact_hitstop_on_resolved_hits` (`impact_hitstop/mod.rs`, a "
        "hit's hitlag), `boss_phase_transition_feedback` (`ambition_boss_encounter/"
        "src/systems.rs`, a boss's death) and `advance_death_beats` "
        "(`ambition_combat/src/death_beat.rs`, a kill's beat), all in the sim schedule "
        "and unordered against one another. Each writes `until_tick = "
        "max(held, until)`, which commutes, so their order cannot change the "
        "freeze; the resource is rollback-registered. The fourth file is "
        "`SESSION_SCOPE_RESET`, where "
        "`SessionScopedResources::reset` clears it at the session edge. It holds an "
        "absolute expiry on `SimTick`, which the same reset sets to 0 (Q128), so a "
        "freeze kept across the edge would hold the new session until the old "
        "tick came round. ⇒ Nothing here is two owners of one fact (read 2026-10-03)"
    ),
    "LiveMatchTicks": (
        "CORRECT — ONE IN-SESSION OWNER PLUS THE SESSION BOUNDARY, and the second "
        "\"writer\" is not an authority. `count_the_live_match_ticks` (`character_runtime/live_match_clock.rs`) is the "
        "only production system that writes it inside a session; the other file is "
        "`SESSION_SCOPE_RESET`, where `SessionScopedResources::reset` returns it to "
        "its default at the session edge. MEASURED 2026-09-18 per SYSTEM rather than "
        "per file: exactly one `ResMut`/`resource_mut` site in that file, in that "
        "one function, with comments and test modules stripped. ⇒ Nothing here is "
        "two owners of one fact."
    ),
    "SaveRestored": (
        "CORRECT — ONE IN-SESSION OWNER PLUS THE SESSION BOUNDARY, and the second "
        "\"writer\" is not an authority. `complete_durable_restore` (`session/durable_horizon.rs`) is the "
        "only production system that writes it inside a session; the other file is "
        "`SESSION_SCOPE_RESET`, where `SessionScopedResources::reset` returns it to "
        "its default at the session edge. MEASURED 2026-09-18 per SYSTEM rather than "
        "per file: exactly one `ResMut`/`resource_mut` site in that file, in that "
        "one function, with comments and test modules stripped. ⇒ Nothing here is "
        "two owners of one fact."
    ),
    "SessionMatchOrdinal": (
        "CORRECT — ONE IN-SESSION OWNER PLUS THE SESSION BOUNDARY, and the second "
        "\"writer\" is not an authority. `activate_the_prepared_match` (`character_runtime/match_activation.rs`) is the "
        "only production system that writes it inside a session; the other file is "
        "`SESSION_SCOPE_RESET`, where `SessionScopedResources::reset` returns it to "
        "its default at the session edge. MEASURED 2026-09-18 per SYSTEM rather than "
        "per file: exactly one `ResMut`/`resource_mut` site in that file, in that "
        "one function, with comments and test modules stripped. ⇒ Nothing here is "
        "two owners of one fact."
    ),
    "StocksMatchSettled": (
        "CORRECT — ONE IN-SESSION OWNER PLUS THE SESSION BOUNDARY, and the second "
        "\"writer\" is not an authority. `decide_stocks_match` (`features/stocks_match.rs`) is the "
        "only production system that writes it inside a session; the other file is "
        "`SESSION_SCOPE_RESET`, where `SessionScopedResources::reset` returns it to "
        "its default at the session edge. MEASURED 2026-09-18 per SYSTEM rather than "
        "per file: exactly one `ResMut`/`resource_mut` site in that file, in that "
        "one function, with comments and test modules stripped. ⇒ Nothing here is "
        "two owners of one fact."
    ),
    "SuddenDeathEntered": (
        "CORRECT — ONE IN-SESSION OWNER PLUS THE SESSION BOUNDARY, and the second "
        "\"writer\" is not an authority. `decide_stocks_match` (`features/stocks_match.rs`) is the "
        "only production system that writes it inside a session; the other file is "
        "`SESSION_SCOPE_RESET`, where `SessionScopedResources::reset` returns it to "
        "its default at the session edge. MEASURED 2026-09-18 per SYSTEM rather than "
        "per file: exactly one `ResMut`/`resource_mut` site in that file, in that "
        "one function, with comments and test modules stripped. ⇒ Nothing here is "
        "two owners of one fact."
    ),
    "ProjectileSeqCounter": (
        "CORRECT — ONE MINTING IMPLEMENTATION REACHED BY TWO REGISTRATIONS, AND THE "
        "FILE-GRANULAR CENSUS CANNOT SEE THAT. It reports 2 files; per SYSTEM there "
        "are THREE sites in `ambition_combat/src/projectile_spawn/materialize.rs` (moved from the projectiles crate 2026-11-18) — "
        "`materialize_projectiles_for_this_tick`, `materialize_projectiles_for_next_tick` "
        "and the private `materialize_matching` both delegate to, which is the one "
        "place a sequence number is minted. ⭐ AND THE ORDER IS EXPLICIT: both "
        "registrations sit in one `.chain()` in `CombatSet::Materialize` "
        "(`ambition_platformer2d_runtime/src/combat_schedule.rs`), `this_tick` before "
        "`next_tick`. ⛔ THE DETERMINISM IS A FREE RIDER ON THAT CHAIN AND THE CHAIN "
        "DOES NOT SAY SO: every comment justifying it argues about the despawn window "
        "and `step_projectiles`, not about the counter. This resource is "
        "`rollback_resource_canonical` and its own registration calls it *\"the "
        "deterministic id source\"*, minting `ProjectileSeq` on every bolt — so "
        "unchaining these two for an unrelated reason makes two peers mint different "
        "ids for the same shots. That is the `RollbackOrdered` defect class. The third "
        "writer file is `SESSION_SCOPE_RESET`."
    ),
    "ActiveCutscene": (
        "CORRECT — AN OPENER AND AN ADVANCER WITH DISJOINT PRECONDITIONS AND AN "
        "EXPLICIT CHAIN. Per SYSTEM, not per file: `drain_cutscene_triggers` starts a "
        "cutscene and returns early on `active.is_playing()`; `tick_active_cutscene` "
        "advances one and does nothing when none is playing. Both are in "
        "`(auto_trigger_room_cutscenes, drain_cutscene_triggers, tick_active_cutscene)"
        "`.chain()` in the `Cutscene` phase (`cutscene.rs`), so the tick a freshly "
        "started cutscene first advances on is stated rather than left to set order. "
        "The other writer file is `SESSION_SCOPE_RESET`. ⚠ Owed a poison: no arm has "
        "been shown to fail on removing either write, and "
        "`ending_a_cutscene_records_that_it_was_seen` exists because deleting a "
        "different cutscene write left every cutscene test green."
    ),
    "AmbitionGameSave": (
        "OPEN — AND THE REASON IT IS OPEN CHANGED, 2026-09-18. The verdict here "
        "used to be \"the save mirrors disagree with their own rollback replay\", "
        "and that defect is REPAIRED: the three `persist_*_to_save` mirrors and "
        "`count_the_dialogue_visit_when_a_conversation_opens` all register "
        "through `app.sim_schedule()`, the divergence set is empty, and "
        "`resources_crossing_the_rewind_boundary.py` reports this type DOES NOT "
        "CROSS the rewind boundary. ⇒ The 18 writer FILES are no longer a "
        "rollback finding at all (2026-09-23: the falling-sand room's spout "
        "capture that re-wrote a switch flag the drain had already toggled is "
        "deleted, `DUP-SWITCH-STATE`, and the room's code went on 2026-10-11 — and "
        "`body/npcs.rs` ARRIVED: "
        "`record_npc_provocations` is the one writer of `npc_<id>_hostile` "
        "(2026-11-17: in the runtime, `effect_bus::apply_npc_provocations`), which "
        "room construction builds from, `DUP-PERSISTED-FATE`); what keeps this "
        "unadjudicated is the split "
        "`queue.md`'s ROLLBACK-BAG-DESYNC row records as deliberately deferred — "
        "is `AmbitionGameSave` both simulation authority and disk "
        "representation? Until that is answered, 18 files writing one resource "
        "is the shape of the question, not the answer. ⛔ Do NOT read this as "
        "settled because the checksum is quiet: 19 `ResMut<AmbitionGameSave>` "
        "parameters in 17 production files is the widest shared write in the "
        "tree.\n"
        "    2026-10-03: `ambition_game_shell/src/session.rs` ARRIVED. "
        "`hand_the_save_to_the_activating_experience` swaps the whole value at "
        "`SessionScopeSet::Activate`, before any session of the new experience "
        "exists, so it shares no frame with the sim writers (Q129 road 4 of "
        "ID-PEER).\n"
        "    2026-10-11: `ambition_platformer2d_runtime/src/module_save_road.rs` "
        "ARRIVED. `persist_module_records_to_save` writes the `module_records` "
        "family only, which no other writer touches, from "
        "`DurableHorizonSet::DomainMirror` beside the other simulation mirrors "
        "(I4 save eligibility).\n"
        "    2026-10-24: `world/rooms/gate_network.rs` ARRIVED. "
        "`run_gate_network` sets one flag family, `gate.known.<ADDRESS>`, when a "
        "dial answers. Its other writer is shipped Yarn "
        "(`<<command \"world.set_flag\" \"gate.known.TANGENT\" true>>`), through "
        "the flag command every dialogue uses; both only ever set it true. Its "
        "readers are the terminal's Known list and nothing else: a dial's "
        "validity never reads it (`resolve_dial`, rule 4 of "
        "`docs/planning/game/gate-network.md`), so no ambiguity in it can reach a "
        "decision of the simulation."
        "⭐ 2026-11-10: `persist_lives_to_save` (`body/life.rs`) joins the "
        "`persist_*_to_save` mirrors. It writes only the save's lives section "
        "(`set_lives`) and returns at once unless the life ledger or a restore "
        "changed (review 2026-11-10, finding 4); it adds no second writer of "
        "any other section."
        " ⭐ 2026-11-13 (DIALOGUE-CHECKPOINT 1): `fact_horizon.rs` writes the save's flags and quest steps only in the checkpoint reducer (`CheckpointDomainApply`), putting back the facts the last checkpoint committed: the restore road the other domains take."
        " ⭐ 2026-11-28: the gate network's learned addresses moved to the game (`game/ambition_content/src/gate_network.rs`, `remember_learned_addresses`, GATE-SPLIT), a flag write per address."
    ),
    "ActiveConversation": (
        "CORRECT — ONE OPENER AND FOUR END CONDITIONS, each on a different event "
        "and each with its own witness. `conversation/opening.rs` is the only "
        "writer that STARTS one. `rules.rs` closes on knockback, separation or a "
        "despawned participant; `ui_bridge.rs` closes on a stamped "
        "`ConversationEnded` input whose instance matches; "
        "`runtime/room_transition/commit.rs` closes when the room the "
        "conversation lives in is replaced; `session/teardown.rs` replaces the "
        "whole resource as part of `SessionScopedResources::reset`. POISON-"
        "VERIFIED 2026-09-17 in both directions for the first pair: removing "
        "`rules.rs`'s close fails "
        "`a_conversation_breaks_on_knockback_or_on_the_bodies_separating`, "
        "removing `ui_bridge.rs`'s fails three arms including "
        "`a_rewind_past_the_end_replays_it_at_the_same_tick`. Neither hides the "
        "other's absence, which is the `CutRopeBossArenaState` test. "
        "⛔⛤ **AND THIS ROW SAID \"TWO END CONDITIONS\" UNTIL A REVIEW FOUND THE "
        "CENSUS BLIND TO `ResMut<'w, T>`.** The opener, the room-transition close "
        "and the teardown reset were never examined, because a `DialogueDispatch` "
        "`SystemParam` bundle is how three of the five spell their access — and a "
        "bundle is precisely the shape shared access takes.\n"
        "    ⛔⛤ THE ROOM-TRANSITION CLOSE IS POISONED AND THE POISON PASSES — "
        "MEASURED 2026-09-18. Deleting `self.conversation.close()` from "
        "`RoomTransitionFinalize::apply_crossing` "
        "(`ambition_platformer2d_runtime/src/room_transition/commit.rs:557`) leaves "
        "**810 arms green**: `app_it` 717 passed / 0 failed / 47 ignored in 580s, "
        "plus 93 in `ambition_conversation` and `ambition_platformer2d_runtime`. ⇒ "
        "Nothing witnesses it, and a poison that PASSES is a finding about the "
        "ARM, not a clean result.\n"
        "    ⭐ WHY IT PASSES IS THE ARCHITECTURAL PART: **THREE ROADS END A "
        "CONVERSATION WHEN ITS ROOM IS REPLACED, AND ONLY ONE IS IMMEDIATE.** (1) "
        "this direct `close()`, on the crossing tick; (2) "
        "`break_dialogue_on_hit_or_separation`, whose own comment calls a room "
        "swapping under a conversation *\"a separation of the most literal "
        "kind\"*; (3) `publish_the_narrative_end` -> "
        "(⛔ this cited \"stamp conversation end when the box closes\", which is that "
        "function's DOC SENTENCE and not an identifier — caught by "
        "`test_every_system_a_verdict_names_exists`) "
        "`close_conversation_on_narrative_end`, because the line ABOVE the poison "
        "closes `DialogState`. Roads 2 and 3 are reactive and land a tick or more "
        "later. ⇒ Do NOT read the passing poison as licence to delete the close: "
        "it is the only one that closes on the same tick, and the window it "
        "removes is one in which the authority names two despawned bodies and "
        "`HeldByConversation` still holds them.\n"
        "    ⛔ AND THE NAIVE WITNESS MEASURES ROAD 3, NOT ROAD 1. Seating a "
        "conversation from a test and walking into a REFUSED room finds it closed "
        "every third frame — one sim tick — with `apply_crossing` never running "
        "(its first line sets `preset_flash = 1.0`, and the probe watched that "
        "value DECAY). A seated conversation has no Yarn node, so its box never "
        "opens, so road 3 ends it. Held as "
        "`probe_what_closes_a_seated_conversation_while_the_room_transaction_is_refused` "
        "in `game/ambition_app/tests/walking_into_a_loading_zone.rs`, print-only, "
        "with the frame table. ⇒ STILL OWED: a witness with two live bodies and a "
        "shipped Yarn node, so roads 2 and 3 are quiet while road 1 is under "
        "test. `commit.rs`'s close is uncovered until then, and now it is "
        "uncovered ON THE RECORD."
        " ⭐ 2026-11-11 (ISL-1b): `rooms.rs` writes it only in `retract_room_conversations`, the room-write retractor, which puts back the conversation the rewound room logged at the saved tick: a restore of an earlier value, not a second authority."
        " ⭐ 2026-11-14 (MULTI-PARTY-DIALOGUE): `membership.rs` is the `conversation.join` / `conversation.leave` authored commands. They change WHO is in the live conversation through the authority's own `join`/`leave` (the same `leave` the continuity rule and the crossing take, so the end rule is one function), run in `AuthoredCommandSet` on the tick the narrative ledger stamped, and never open one. Witness `a_third_character_joins_a_conversation_and_leaves_it_by_the_rules`."
    ),
    "PossessionState": (
        "CORRECT — one protocol for each participant seat. `release_possession` clears "
        "the target on release. `project_driving_participant` retracts that seat, "
        "returns it to its live home, then clears the home record. Session "
        "teardown clears all records. The possession unit tests and the real "
        "two-participant handoff tests cover independent release. The fourth "
        "file is the room rollback host (ISL-2d, 2026-11-17): a room's save "
        "carries the possession table with its clock, the rewind puts it back, "
        "and after the replay it returns each seat OUTSIDE the room to its live "
        "record, so a replay can change only the rewound room's seats: a "
        "restore of an earlier value, not a second authority."
    ),
    "ClockState": (
        "CORRECT — three policies over one smoothed value, and the coupling is "
        "witnessed. `smooth_sim_clock_toward_target_system` ramps toward the "
        "target, `apply_clock_reset_requests` snaps to 1.0 through the permission "
        "table, and `apply_suspended_time_scale_system` forces 0.0 — and that "
        "third one writes `RequestedClockScale::sim_clock` TOO, precisely so the "
        "smoother cannot ramp back up underneath it. POISON-VERIFIED 2026-09-17: "
        "dropping the target write fails "
        "`suspended_frame_zeros_world_time_scaled_dt` "
        "(`ambition_platformer2d_runtime/src/sim_clock/time_control/tests.rs`), which is the arm that "
        "makes this a verdict rather than an opinion. The third file is "
        "`SESSION_SCOPE_RESET` (2026-10-04): `SessionScopedResources::reset` sets "
        "the pace to neutral at the session edge, the shape of `SimTick`. "
        "POISON-VERIFIED: with the reset off, "
        "`a_new_session_starts_at_the_neutral_pace_with_an_empty_clock_bus` "
        "reads `(0.0, 0.42)` at the activation of a session that replaced one in "
        "a hitstop."
    ),
    "PhysicsSandboxSettings": (
        "CORRECT — COMPOSITION-TIME SETTINGS, NO SIMULATION WRITER (read "
        "2026-12-03). `install_debris_motion` (`physics_debris/src/motion.rs`) "
        "selects swept motion. `enable_rigid_debris` selects rigid motion. "
        "`set_profile_debris` sets the debris switches for the Smash profiler. "
        "These writes occur before the App runs its simulation."
    ),
    "DoorLockPhasesInRooms": (
        "CORRECT — ONE RECORDER AND ITS RETRACTOR (DOOR-LOCKS, 2026-12-03), the "
        "shape of `GatePortalPhasesInRooms`. The list is private "
        "(`world/rooms/door_lock.rs`): `record` is called only by "
        "`tick_door_lock_phases_system` (`session/rooms/systems.rs`) when a "
        "lock's phase changes, with its room, the tick and the phase it "
        "replaced; `retract_room_door_lock_phases` beside it drains a rewound "
        "room's records. `register_room_write_log` empties it at session "
        "activation. Rollback state with a value checksum "
        "(`resource.door_lock_phases_in_rooms`)."
    ),
    "DoorLockPhases": (
        "CORRECT — ONE IN-SESSION OWNER PLUS THE SESSION BOUNDARY, the shape of "
        "`GatePortalPhases` (DOOR-LOCKS, 2026-12-03). "
        "`tick_door_lock_phases_system` (`session/rooms/systems.rs`) moves each "
        "lock's phase toward the answer `ask_door_lock_conditions` published "
        "this tick, through `DoorLockPhases::phase_mut`; "
        "`SessionScopedResources::reset` (`teardown.rs`) empties the map at the "
        "session edge so a following session's locks settle from their own "
        "conditions, as a fresh host's do. The room retractor "
        "(`retract_room_door_lock_phases`, `world/rooms/door_lock.rs`) puts back "
        "a rewound room's phases from `DoorLockPhasesInRooms` before its replay."
    ),
    "GatePortalPhases": (
        "CORRECT — ONE IN-SESSION OWNER PLUS THE SESSION BOUNDARY, the shape of "
        "`SimTick`. `tick_portal_phases_system` (`world/rooms/systems.rs`) "
        "integrates each portal's phase from its switch in the save, through "
        "`GatePortalPhases::phase_mut`, the one write seam. The other file is "
        "`SESSION_SCOPE_RESET` (2026-10-04): `SessionScopedResources::reset` "
        "empties the map at the session edge. ⛔ THIS ONE WAS A MECHANIC, NOT "
        "ONLY A CHECKSUM: the phase decides if a body can go through the gate. "
        "MEASURED on the shell host, two hosts with EQUAL saves and the switch "
        "on: the portal of a session that followed another one was `On` from "
        "tick 0, and the portal of a fresh host was `Opening` until tick 40. "
        "POISON-VERIFIED: with the reset removed, "
        "`shell_host_lifecycle::a_session_that_follows_another_starts_as_a_fresh_hosts_does` "
        "fails on this row on 40 frames, ticks 0 to 39. The third file is the "
        "room retractor (`retract_room_gate_portal_phases`, `gate_portal.rs`, "
        "ISL-2d, 2026-11-17): at a room's rewind it puts back the phases that "
        "room's portals changed after the saved tick, from "
        "`GatePortalPhasesInRooms`, before the replay ticks them again."
    ),
    "GuestInputs": (
        "CORRECT — ONE HOST'S BOOKKEEPING, IN ONE CRATE (read 2026-11-17). The "
        "room rollback host's record of each guest seat's arrived and used "
        "inputs and each guest room's saves. `hosted_world/src/lib.rs` records "
        "an arrived input (`record`), starts a seat's ownership and forgets a "
        "departed seat (`retire_departed_guests`); `room_rollback.rs` takes a "
        "save out to rewind a room and raises `replaying` around the replay. "
        "Host state that no peer sees and no rollback restores; every writer "
        "is the host's own input or rewind step, never a simulation system."
    ),
    "GatePortalPhasesInRooms": (
        "CORRECT — ONE RECORDER AND ITS RETRACTOR (ISL-2d, 2026-11-17). The list "
        "is private (`world/rooms/gate_portal.rs`): `record` is called only by "
        "`tick_portal_phases_system` (`session/rooms/systems.rs`) when a "
        "portal's phase changes, with its room, the tick and the phase it "
        "replaced; the retractor beside it drains a rewound room's records. "
        "`register_room_write_log` empties it at session activation. Rollback "
        "state with a value checksum (`resource.gate_portal_phases_in_rooms`)."
    ),
    "GravityTurnsInRooms": (
        "CORRECT — ONE RECORDER AND ITS RETRACTOR (ISL-2d, 2026-11-17). The list "
        "is private (`shared_tangle/src/gravity.rs`): `BaseGravity::turn_from` "
        "records each turn a room makes (a switch, and a room's reset on its "
        "replay admission, `gravity/lifecycle.rs`), with the entry it replaced; "
        "`retract_room_gravity_turns` drains a rewound room's records. "
        "`register_room_write_log` empties it at session activation. Rollback "
        "state with a value checksum (`resource.gravity_turns_in_rooms`)."
    ),
    "GateNetworkState": (
        "CORRECT — ONE OWNER, ONE FIELD HANDED TO THE CROSSING, AND THE SESSION "
        "BOUNDARY. `run_gate_network` (`world/rooms/gate_network.rs`) owns the "
        "open terminal, the links, the reports and the recent addresses. "
        "`detect_room_transition_system` (`world/rooms/systems.rs`) writes only "
        "through `GateNetworkState::crossed`, which marks the traveller's link "
        "crossed and cuts its time to the linger; it runs in "
        "`Platformer2dSimulationPhase::RoomTransition` (inside `CoreSimulation`), "
        "which the phase chain orders before `Progression`, where the owner "
        "runs, so the two never share an unordered frame. Its readers: the "
        "portal tick (`holds_open`) and the transition (`route_from`), both "
        "simulation, and the terminal panel. POISON-VERIFIED 2026-10-24: with "
        "both `crossed` calls removed, "
        "`the_gate_network::an_opening_ring_takes_nobody_and_an_open_one_takes_the_traveller_once` "
        "fails on `the link closes after its traveller`. The third file is "
        "`SessionScopedResources::reset` (`session/teardown.rs`), which empties "
        "the network at the session edge, the shape of `GatePortalPhases`; "
        "REASONED, not poisoned: no test starts a session after one that held "
        "a live link."
        "⭐ 2026-11-10: the fourth file is a tool. `dial_gates` in the "
        "`capture_scene` binary dials the configured gates on the configured "
        "ticks for a capture; no shipped game runs it."
    ),
    "CutRopeHeavyObjectCycle": (
        "CORRECT — ONE IN-SESSION OWNER PLUS THE SESSION BOUNDARY, the shape of "
        "`SimTick`. `reset_cut_rope_boss_arena_on_room_reset` (`cut_rope/arena.rs`) "
        "advances the cycle when a room replay is admitted. The other file "
        "(`cut_rope/mod.rs`) is the session edge (2026-10-04): "
        "`restart_heavy_object_cycle_on_activation` sets it to the default in "
        "`SessionScopeSet::Activate`. The content crate owns the reset, as "
        "`install_attempt_scoped` owns the reset of a per-attempt ledger, so it "
        "is not a member of `SessionScopedResources`. The value is in the peer "
        "checksum and in no save. MEASURED on the shell host, two hosts with "
        "EQUAL saves: after one replay, the session that followed held index 1 "
        "on each of its first 31 ticks and a fresh host held index 0. "
        "POISON-VERIFIED: with the reset not registered, "
        "`shell_host_lifecycle::what_a_session_spawned_and_cycled_does_not_reach_the_next_session` "
        "fails on this row on 31 frames, ticks 0 to 30."
    ),
    "DayClock": (
        "CORRECT — ONE IN-SESSION OWNER FILE PLUS THE SESSION BOUNDARY, the shape "
        "of `WorldTime`. `advance_day_clock` (`ambition_time/src/day.rs`) turns "
        "the time of day by each tick's sim seconds; `SessionScopedResources::reset` "
        "(`session/teardown.rs`) returns it to unset at the session edge, so the "
        "next session starts at the game's `DayCycle::start_hour` as a fresh host "
        "does. The third file is `game/ambition_app_tools/src/bin/capture_scene.rs`, "
        "a standalone `[[bin]]` whose `--hour` sets the clock once on one tick for "
        "a capture; it never coexists with the game. Adjudicated 2026-10-15."
        " ⭐ 2026-11-10 (RADIANT): `restore_day_clock_from_save` "
        "(`actor_monolith/src/body/life.rs`) sets it once, on the tick a loaded "
        "save is applied (behind `SaveRestored`, which the same tick closes), "
        "to the clock the save kept: the durable restore of a fact the save owns, "
        "as every durable family's restore. `advance_day_clock` turns it from "
        "there, and the boundary reset stays the session edge's."
    ),
    "WorldTime": (
        "CORRECT — ONE IN-SESSION OWNER FILE PLUS THE SESSION BOUNDARY, the shape "
        "of `SimTick`. `refresh_world_time` (`ambition_time/src/lib.rs`) writes "
        "the step of each tick. The other file is `SESSION_SCOPE_RESET` "
        "(2026-10-04): `SessionScopedResources::reset` sets it to zero at the "
        "session edge. The value is peer-compared and the first tick writes it, "
        "so before that tick a session that followed another one held the old "
        "session's last step (measured: 0.0167, or 0.0097 after a hitstop) and a "
        "fresh host held 0.0. POISON-VERIFIED: with the reset removed, "
        "`shell_host_lifecycle::a_session_that_follows_another_starts_as_a_fresh_hosts_does` "
        "fails on this row at tick 0."
    ),
    "RequestedClockScale": (
        "CORRECT — ONE IN-SESSION OWNER FILE PLUS THE SESSION BOUNDARY, the shape "
        "of `SimTick`. The three in-session writers are in "
        "`ambition_time/src/time_control/mod.rs` and are the policies the "
        "`ClockState` verdict names (the request reduction, the reset request, "
        "the suspended frame). The other file is `SESSION_SCOPE_RESET`: "
        "`SessionScopedResources::reset` sets it to the neutral pace at the "
        "session edge, so two hosts with different histories agree on it. "
        "POISON-VERIFIED 2026-10-04 by the arm the `ClockState` verdict names. "
        "The third file is the room host (`hosted_world/src/room_rollback.rs`, "
        "2026-11-17): it saves the target with the rest of the shared clock and "
        "sets it back when it rewinds a room, so a request the replay takes "
        "back takes its target back with it."
    ),
    "SaveOwner": (
        "CORRECT — ONE WRITER OF WHO OWNS THE LIVE SAVE, PLUS A PREPARATION THAT "
        "CANNOT CHANGE IT. `hand_the_save_to_the_activating_experience` "
        "(`ambition_game_shell/src/session.rs`) is the only system that changes "
        "the owner or the live save. The other file (2026-10-04) is "
        "`CandidateSave::horizon_of` (`session/durable_horizon.rs`): a session is "
        "built hidden before its activation, while the live save belongs to the "
        "session that plays, so the builder asks `prepare_the_save_of` for the "
        "save of its own experience. That function takes `&AmbitionGameSave`, and "
        "its one write puts aside the file of an experience that has no save put "
        "aside, so the hand-over then gives the value that the session was built "
        "from. MEASURED on the shell host: an Ambition session that replaced a "
        "Sanic session was built from Sanic's save, and for its first 3 frames "
        "it had an item that its own save says is gone and a peaceful person "
        "that its own save says was provoked. POISON-VERIFIED: with the prepared "
        "save taken out and not put aside, "
        "`shell_host_lifecycle::a_session_prepared_while_another_experience_plays_is_built_from_its_own_save` "
        "fails on 31 frames: the session is given a new save and the row is "
        "lost. ⛔ THE RESIDUAL: for the experience that has the live save, the "
        "prepared value is the live save at the preparation, which the session "
        "that plays can change before the adoption."
        " ⭐ 2026-11-28: the hand-over is now `SaveHandover` and `prepare_the_save_of`, both in `ambition_persistence/src/save.rs`; the game shell's system takes the param, so the census sees the owning crate's file."
    ),
    "PendingLifecycleCommit": (
        "CORRECT — ONE EARLIEST-STICKY SLOT WITH A STATED PRIORITY LADDER. Six "
        "production systems can ARM it and all six go through `record`, whose "
        "policy is inside the method (earliest wins, idempotent under resim) and "
        "whose `#[must_use]` says a refusal must not have its consequences run. "
        "Every armer honours that. ⇒ The resolution order is not ambiguous: it is "
        "a `.chain()`ed phase order plus one explicit edge, MEASURED 2026-09-17:\n"
        "      resume_at_checkpoint_on_reset         CheckpointRestore      PlayerInput\n"
        "      admit_room_replay                     RoomReplayAdmission    PlayerInput, "
        "after CheckpointRestore (`checkpoint_horizon.rs:45`)\n"
        "      restore_checkpoint_on_session_start   ItemPickupSet::CoreHeldItems  "
        "PlayerSimulation\n"
        "      detect_room_transition_system         RoomTransitionSet::Detect     "
        "RoomTransition\n"
        "      run_zone_passages                     RoomTransitionSet::Detect, "
        "after the door      RoomTransition\n"
        "    with `(PlayerInput, WorldPrep, PlayerSimulation, RoomTransition, ..)"
        "`.chain()` at `schedule/schedule.rs:91`. So a checkpoint resume outranks a "
        "replay admission outranks a session-start restore outranks a door, within "
        "one tick, deterministically and peer-stably. The clearers cannot conflict "
        "with it: `take()` from the two commit executors and "
        "`retract_transition_for_subject` from `open_death_interlude`, all after "
        "the operation they end, plus the `SessionScopedResources::reset` road in "
        "`session/teardown.rs` (an eighth writer, visible once the census learned "
        "`ResMut<'w, T>`), and the door passage's own `retract` "
        "(`world/rooms/passage.rs`, the ninth file), which withdraws only the "
        "exact crossing it recorded, after `CROSSING_GIVE_UP_S`. ⭐ THE PASSAGE "
        "DOES NOT REPEAT THE PRESS DEFECT BELOW: the door spends the press when "
        "the passage starts, and the passage then asks the slot every tick until "
        "it is admitted, so a refusal costs dwell, not the crossing; only a body "
        "moved to another room first ends the passage, and with it the crossing. "
        "⛔⛤ AND THE DOOR ARMER WAS SPENDING THE PLAYER'S PRESS BEFORE ASKING: it "
        "cleared the interact buffer and then discarded the `Admission`, so a TAP "
        "was consumed on a crossing this slot REFUSED. Found by review 2026-09-17 "
        "and fixed — admit first, spend second — witnessed by "
        "`a_door_refused_the_lifecycle_slot_keeps_the_press_it_could_not_spend`. "
        "⇒ `#[must_use]` on `record` is not enough on its own: `let _ = "
        "pending.record(..)` compiles, and that is exactly what the door wrote. "
        "⭐ AND THE ONE CONTENTION THAT IS REACHABLE IN PRACTICE IS ALREADY "
        "WITNESSED, with its own recorded negative: "
        "`a_save_with_a_checkpoint_and_an_occurrence_lands_both` "
        "(`app/tests/canonical_reconstitution.rs`) pins the two checkpoint roads "
        "racing for this slot, and its docstring records that poisoning EITHER "
        "road alone leaves it green — they are redundant, not cooperating — so "
        "the poison that reddens it is both at once. "
        "⚠ WHAT IS OWED IS PROSE, NOT A FIX: the ladder above is EMERGENT, "
        "assembled from four `in_set` declarations in four crates, and no single "
        "page states it. A reader asking *what happens if a player dies in a "
        "doorway on the frame a checkpoint resumes* has to rebuild this table "
        "from the schedule to find out. "
        "⚠ ONE ARMER DISCARDS THE ADMISSION, AND MAY: the engine's shared "
        "`drive_departures` (`room_departure.rs`, every game's \"go on\"; Sanic's "
        "act clear and Mary-O's flag ask through it) writes "
        "`let _ = pending.record(..)`, but spends nothing on the strength of it. "
        "A `Departure` stays `Leaving` and re-asks every tick until the active "
        "room is its target, and Mary-O's flag stays `Tallied` meanwhile. Its "
        "replay fallback is the same shape one "
        "road over: a `RoomReplayRequested` that `admit_room_replay` refuses is "
        "gone, so the departure waits in `Replaying` and re-requests every tick "
        "until a `RoomReplayAdmitted` arrives (witnessed by "
        "`a_refused_replay_is_asked_again_until_one_is_admitted`). So a refusal "
        "costs one tick of dwell and nothing else, unlike the door's press."
        "⭐ 2026-11-10: `request_party_return` (`session/src/party_travel.rs`) "
        "is a further armer and honours the ladder like the others: it returns "
        "while the slot holds anything (`peek`) and arms only through `record`, "
        "keeping its `admitted()` answer."
        "\n      ⭐ 2026-11-13: `ambition_hosted_world::follow_own_crossing` arms it "
        "on a hosted GUEST only (a `PreUpdate` exclusive system, gated on the "
        "guest's `LocalSeat`), through the same `record` and honouring its "
        "refusal; a guest's simulation is gated, so no other armer competes on "
        "that App, and it is never installed on a host or a GGRS peer"
        " ⭐ 2026-11-28: two more files. `admit_room_travel` (`session/src/rooms/travel.rs`) arms only when the slot is empty; `room_rollback.rs` (hosted world) retracts an intent recorded on a frame its room rewinds (`retract_recorded_on`), the retraction road a restore already takes."
    ),
    "CutsceneLibrary": (
        "CORRECT — ONE MAP, AND EACH PROVIDER WRITES THE ROWS OF ITS OWN IDS. "
        "`reload.rs` takes out and puts in the rows the selected pack lowered, "
        "and refuses a candidate that takes an id another provider holds "
        "(`candidate_cutscene_ownership`). `castle_end.rs` puts in one row, "
        "(`RESCUE_CUTSCENE`), one time, when the app is built "
        "(`castle_end::install`); no system of it writes the library. READ "
        "2026-10-11. Not measured: no test deletes one writer."
    ),
    "CutsceneTriggerQueue": (
        "CORRECT BY COINCIDENCE — CUTSCENE-ROLLBACK-DECISION item 2: every "
        "producer happens to sit inside the sim schedule, so a replay "
        "re-produces what a rewind dropped. The invariant is ratcheted by "
        "`check_sim_consumed_request_writers.py`, not by this baseline."
        "`story_script.rs::lower_cutscenes` (a module's `PlayCutscenePort` request) "
        "joins the producers; it runs in the sim schedule and is in "
        "`check_sim_consumed_request_writers.py`'s table (read 2026-11-20)."
        " ⭐ 2026-11-28: the workshop's case scene (`game/ambition_content/src/intro/workshop.rs`) requests the case scene through `request_in`, from the sim schedule."
    ),
    "SlotInteractionState": (
        "CORRECT — ONE ARMER, FIVE CLEARERS. Every production call that can make "
        "a gesture live is in `control/input_systems.rs`: `buffered_interact`, "
        "`register_down_tap`, `register_up_tap`, `held_up_interact` and the one "
        "`double_tap_down_pending = true`. MEASURED 2026-09-17 by grepping the "
        "arming methods across `crates/` and `game/` — there are no other "
        "production call sites. Every other writer can only move a row TOWARD "
        "its resting state: `world/rooms/systems.rs` clears row zero once a "
        "crossing is ADMITTED; `control/acting.rs`'s `ActingParticipant::"
        "consume_interact` clears the ACTING body's slot for the chest and the "
        "NPC/switch loops; `body_mode/mechanics/mod.rs` `mem::take`s "
        "`double_tap_down_pending`, a different field; "
        "`runtime/src/sandbox_reset.rs` hands `primary_mut()` to `reset_sandbox`, "
        "which calls `SlotGestures::reset()`; and `session/teardown.rs` replaces "
        "the whole resource as part of `SessionScopedResources::reset`. ⇒ Row "
        "zero has three writers and they cannot disagree: a clear is idempotent "
        "and none of them can arm, so no ordering between them changes what a "
        "reader sees. "
        "⛔⛤ **THIS VERDICT WAS BANKED AT FOUR WRITERS AND CORRECTED TWICE THE "
        "SAME DAY, WHICH IS THE PART WORTH KEEPING.** First the narrowing table "
        "it cited was hand-carried and wrong about `get_mut()`; then a review "
        "found the census blind to `ResMut<'w, T>`, so `control/acting.rs` and "
        "`session/teardown.rs` had never been examined. Both turned out to be "
        "clearers and the argument survived — but it survived by luck, not by "
        "having been checked, and a verdict that names 4 of 6 writers is not an "
        "adjudication. ⇒ Re-read the writer list from the run before trusting any "
        "row here. "
        "⛔ POISONED 2026-09-17 AND THE POISON PASSED: deleting the row-zero clear "
        "left 1,207 crate arms and all 11 room-transition integration arms green, "
        "because every authored door arm HOLDS interact for thirty frames and the "
        "armer refills the buffer underneath it. Witnessed now by "
        "`a_door_crossing_consumes_the_buffered_press_rather_than_letting_it_"
        "decay` and, for the refusal case the first arm could not see, "
        "`a_door_refused_the_lifecycle_slot_keeps_the_press_it_could_not_spend` "
        "(both `actor_monolith/src/world/rooms/tests.rs`). "
        "➕ 2026-09-28: A SECOND ARMER, IN A TOOL. The capture_scene binary's "
        "`--interact-on-arrival` has `place_player_beside` (in the sim schedule) "
        "set the PRIMARY row's `interact_buffer_timer` on the tick it places the "
        "player, standing in for the device on the one seat that binary drives: "
        "a room capture's keys never reach gameplay. It arms exactly what "
        "`buffered_interact` would for a press, from nothing the host raised, "
        "no shipped app registers it, and the clearers above treat its press "
        "like any other, so the one-armer argument holds for every shipped "
        "composition.\n"
        "    ⭐ 2026-11-17: the room rollback host (`hosted_world/src/room_rollback.rs`) "
        "saves the table with the shared clock and sets it back when it rewinds a "
        "room, then puts back the live rows of the seats outside that room after "
        "the replay. It replays no gesture of its own: the seats' writers above run "
        "the replayed ticks."
    ),
    "ActiveGameplaySession": (
        "PRODUCER AND TEARDOWN, NOT TWO ACTIVATION AUTHORITIES. "
        "`adopt_candidate_platformer_session` "
        "(`crates/ambition_platformer2d_provider/src/lifecycle.rs:2009`) calls "
        "`active_session.adopt_world(...)`, which that method's own doc "
        "(`crates/ambition_game_shell/src/session.rs:236`) calls \"the only "
        "road a gameplay session's world reaches this resource by.\" "
        "`translate_shell_session_lifecycle` (`session.rs:566`) calls "
        "`.retire_if_activation(...)` on route deactivation — the teardown "
        "half. Measured by CalculexAmbition, 2026-09-18; the doc citation "
        "corrected here from :234 (the struct) to the method that carries it."
    ),
    "ReservedGameplayScopes": (
        "A THREE-OP LEDGER, EACH OP OWNED BY EXACTLY ONE FILE. "
        "`crates/ambition_game_shell/src/session.rs:155-176` declares "
        "`.reserve()`, `.take()`, `.release()`. `.reserve()` is called only at "
        "`crates/ambition_platformer2d_provider/src/lifecycle.rs:1865` "
        "(candidate prepared); `.release()` only inside `lifecycle.rs`'s "
        "`release_candidate`/`release_candidate_in_world` (abandon/refuse "
        "paths); `.take()` only at `session.rs:672` (route activates, "
        "consuming the reservation). Disjoint operations, not a shared "
        "decision. Measured by CalculexAmbition, 2026-09-18."
    ),
    "ShellActivationGates": (
        "A `BTreeMap<ShellHoldId, SystemId>` "
        "(`crates/ambition_game_shell/src/router.rs:215`), SHARDED BY KEY — AND "
        "THE FILE SAYS SO ITSELF rather than leaving it to be inferred from the "
        "call sites. `router.rs:208-212`: \"KEYED BY HOLD ID, NOT BY ROUTE. A "
        "participant registers ONE evaluator and holds whichever route its "
        "transaction is on — and a transaction-specific hold id "
        "(`content-publication:<request-id>`) is what keeps a stale "
        "transaction's cleanup from freeing its successor's block on the same "
        "route.\" The two registrars key disjointly: "
        "`game/ambition_content/src/reload.rs:1611` keys on "
        "`publication_hold_for(&requested_by)` (`:1602`), and "
        "`crates/ambition_platformer2d_provider/src/lifecycle.rs:1877` keys on "
        "`candidate_session_hold(activation_id)` (`:1875`). "
        "`census.shared_targets` names `register`/`forget` as touched by both "
        "files but MUTATION-SHAPED IN NEITHER — both are method calls, not "
        "field writes. Measured by CalculexAmbition, 2026-09-18; the struct "
        "citation corrected here from :204 to :215, and the stated invariant "
        "cited in place of the inference."
    ),
    "ContentEpochSequence": (
        "THE SOLE MUTATOR IS `allocate()` "
        "(`crates/ambition_platformer2d_runtime/src/content_identity.rs:112`), "
        "A MONOTONIC COUNTER INCREMENT. The type's own doc says comparing two "
        "epochs is a compile error, and the only question an epoch answers is "
        "whether it is the generation something was planned against — any "
        "caller minting a fresh unique id is conflict-free regardless of "
        "interleaving. `census.shared_targets` is empty. Measured by "
        "CalculexAmbition, 2026-09-18.\n"
        "    2026-10-01, a THIRD allocator: a published module reload re-mints the "
        "session's content (`extension_composition::remint_session_content`, D6). "
        "It calls `allocate()` once per changed generation and nothing else, so "
        "the verdict holds."
    ),
    "RoomConstructionPlanPrefetch": (
        "A PRODUCER/CONSUMER CACHE, NOT TWO FILLERS. "
        "`crates/ambition_platformer2d/src/world_flow/room_transition_assets.rs:1407`'s "
        "required `ResMut` builds and fills the plan — its own doc (`:107`) "
        "says \"the PREFETCH builds the same plan the transition will "
        "commit.\" "
        "`crates/ambition_platformer2d_runtime/src/room_transition/loading.rs:642`'s "
        "`Option<ResMut<...>>` only calls `cache.promote(...)` (`:1166`) — a "
        "cache-hit take/evict, never a fill. `census.shared_targets` is "
        "empty. Measured by CalculexAmbition, 2026-09-18. "
        "2026-10-04: the plans are keyed source room -> target room. The "
        "consumer's `promote` removes plans only when the content epoch or "
        "the session changed (`PrefetchedByRoom::adopt`); a crossing from "
        "one live room keeps the plans of a different live room. The "
        "producer is the one that retires the plans of a room that is no "
        "longer live (`retain`). It is still one filler and one taker."
    ),
    "RoomContentStagingRegistry": (
        "A KEYED REGISTRY, DISJOINT KEYS ON EACH SIDE. "
        "`game/ambition_content/src/plugin.rs:99-103` registers under the "
        "\"duel\" tag via `register_duel_content_staging`; "
        "`crates/ambition_sim_harness/src/runtime.rs:821`'s `stage_actor` "
        "registers under `\"sim-harness\"`/`\"scenario:{id}\"`. The sim-harness "
        "crate additionally composes its own separate App/World per its own "
        "doc (\"a caller-supplied composition closure, so tests, RL agents, "
        "and fuzz drivers can run game simulation without linking the shipped "
        "game binary\"). `census.shared_targets` is empty. Measured by "
        "CalculexAmbition, 2026-09-18."
    ),
    "LocalSeatTopology": (
        "WORLD-INSTANCE SEPARATION, NOT CRATE-LINKAGE ABSENCE. "
        "`crates/ambition_sim_harness` IS an optional dependency of the "
        "shipped game (`game/ambition_app/Cargo.toml:102`, "
        "`rl_sim = [\"dep:ambition_sim_harness\"]`), so \"never linked\" would "
        "be the wrong claim. The harness \"accepts a caller-supplied "
        "composition closure\" and owns its own composed App/World instance "
        "even when linked in, so its write "
        "(`crates/ambition_sim_harness/src/runtime.rs:199`) is never the same "
        "resource INSTANCE as the shipped game's live World that "
        "`crates/ambition_platformer2d_rollback_ggrs/src/local_session.rs` "
        "manages. `census.shared_targets` is empty. Measured by "
        "CalculexAmbition, 2026-09-18."
    ),
    "MusicDirectorState": (
        "SAME GATE AS `MusicPlaybackState`, ALREADY ADJUDICATED. Mutated only "
        "inside `drive_music_director` "
        "(`crates/ambition_audio/src/music/director/mod.rs:45`) and "
        "`apply_frontend_music_policy` "
        "(`crates/ambition_platformer2d_audio/src/plugin.rs:329`) "
        "— the same two functions and the same "
        "`.run_if(simulation_authorized)` / owner-change-latch mutual "
        "exclusion. Measured by CalculexAmbition, 2026-09-18."
        " ⭐ RESTATED 2026-11-28: `apply_frontend_music_policy` no longer writes it. The second writer is `advance_music_playback` (`music/playback.rs`), which reports the running group's section, position and continuation back into the state the director chose from."
    ),
    "SfxPlaybackState": (
        "A RESET-VERSUS-SET-ON-PLAY PAIR, TEMPORALLY DISJOINT ROLES. "
        "`audio_play_sfx_messages` "
        "(`crates/ambition_audio/src/bank_asset.rs:473`) sets "
        "`playback.last_played = Some(...)` per drained message. The other "
        "writer is the same context-reset function already established for "
        "the sibling audio types "
        "(`crates/ambition_platformer2d_audio/src/plugin.rs:293`, "
        "sets `playback.last_played = None`). Measured by CalculexAmbition, "
        "2026-09-18."
    ),
    "PortalViewConeDebugDumpRequest": (
        "TWO INPUT SURFACES FOR ONE USER ACTION, SAME METHOD. Both writers "
        "call the identical `request(reason)` "
        "(`crates/ambition_portal2d_presentation/src/view_cones.rs:167`, sets "
        "`pending = true` and `reason`) — a hotkey "
        "(`crates/ambition_portal2d_presentation/src/view_cones/debug.rs:19`, "
        "reason \"Shift+F8\") and an inspector button "
        "(`game/ambition_app/src/dev/portal_inspector.rs:595`, reason "
        "\"portal inspector\"). Only the display-only `reason` label could "
        "differ under a same-frame double-fire a human cannot produce; the "
        "dump's occurrence never does. Measured by CalculexAmbition, "
        "2026-09-18. ⚠ THREE OF THE FOUR CITATIONS IN THE DRAFT OF THIS ROW "
        "POINTED AT THE WRONG PLACE and were corrected here against the tree: "
        "`request` is in `view_cones.rs`, not its `view_cones/debug.rs` "
        "sibling (the line number happened to match in both); the Shift+F8 "
        "writer is in the presentation crate, not `portal_inspector.rs`; and "
        "the inspector button is `:595`, not `:323`. The conclusion was right "
        "and its addresses were not — re-derive before citing this row."
    ),
    "SeatActiveDevices": (
        "TWO SIGNAL LAYERS ASSERTING THE IDENTICAL FACT, IDEMPOTENT. Both "
        "writers call `mark_primary(ActiveDevice::Touch)` — "
        "`update_seat_active_devices` "
        "(`crates/ambition_input/src/active_input.rs:191`) gated on raw "
        "touch input being live, and `fold_touch_gestures` "
        "(`crates/ambition_touch_input/src/menu_bridge.rs:31`) gated on "
        "folded touch gestures. Both only ever write `Touch` conditioned on "
        "touch actually being live, so they can never disagree. "
        "`census.shared_targets` names `mark_primary` as a method, not a "
        "field. Measured by CalculexAmbition, 2026-09-18."
        "The capture tool (`capture_scene`, a dev binary) pins the primary seat's "
        "device for glyph screenshots, only when its config names one, through "
        "`mark_primary`. It is never part of the game (read 2026-11-20)."
    ),
    "SeatControlFrameModes": (
        "A DOCUMENTED STAND-IN FOR A SYSTEM THAT DOES NOT RUN IN THIS "
        "COMPOSITION. `set_movement_frame_mode` "
        "(`crates/ambition_sim_harness/src/runtime.rs:706`) operates on the "
        "sim-harness crate's own private, caller-composed headless App (see "
        "`LocalSeatTopology`'s verdict for that crate's doc). Its own "
        "comment (`:722-726`) explains it writes this resource directly "
        "because the headless composition does not run the normal device "
        "stage, `populate_seat_control_frames` — same "
        "`crates/ambition_platformer2d_runtime/src/input.rs` "
        "file. Never coexists with the shipped game's own world. Measured "
        "by CalculexAmbition, 2026-09-18."
    ),
    "SeatMenuFrames": (
        "THE PER-SEAT MENU PIPELINE, STAGED (2026-11-10; the old verdict named "
        "only a standalone tool). `populate_seat_menu_frames` "
        "(`platformer2d_runtime/src/input.rs`) writes each seat's frame from "
        "its devices; `fold_touch_gestures` (`touch_input/src/menu_bridge.rs`) "
        "adds touch input between population and consumption; "
        "`route_menu_lifecycle` (`menu/lifecycle.rs`) consumes the lifecycle "
        "edges before backend navigation; `grid_menu_nav` (`grid_backend.rs`) "
        "and `kaleidoscope_focus_nav` (`kaleidoscope_app.rs`) consume "
        "navigation edges under mutually exclusive backend gates; each reaches "
        "a seat's frame through `for_seat_mut`, the census's one shared target. "
        "`select_walkthrough` (a Smash tool `[[bin]]`) writes it in its own "
        "headless app to stand in for the device stage. One stage per role, in "
        "order, per seat."
    ),
    "ShellRouter": (
        "`cancel_pending` IS A METHOD, NOT A RAW FIELD — THE CENSUS FIELD-"
        "REGEX MISATTRIBUTES IT. Its only production callers are "
        "`crates/ambition_load_presentation/src/shell_adapter.rs:220` and "
        "`:231`, and `crates/ambition_game_shell/src/plugin.rs:341`, all "
        "calling `router.cancel_pending(&mut loads, &mut prepared)` "
        "(`crates/ambition_game_shell/src/router.rs:652`). The body "
        "(`:657-658`) is `self.pending.take().map(...)` — an idempotent "
        "consume: whichever call happens first empties `pending`; a second "
        "call is a guaranteed no-op since `.take()` on `None` returns "
        "`None`. `census.shared_targets` names `cancel_pending` itself as "
        "the only touched target, mutation-shaped in neither file — "
        "confirming it is a method call, not a field write. Measured by "
        "CalculexAmbition, 2026-09-18."
    ),
    "ShellSequenceCatalog": (
        "TWO DISJOINT App INSTANCES, NEVER BOTH ACTING ON THE SAME ONE. "
        "`game/ambition_app_tools/src/bin/preview_vanity_card.rs` has its "
        "own `fn main` and builds its own App via `configure_preview_shell` "
        "— a standalone preview tool, entirely separate from "
        "`compose_ambition_startup_sequence` "
        "(`game/ambition_app/src/app/shell_host.rs:233`), which configures "
        "the shipped game's own App. `census.shared_targets` is empty. "
        "Measured by CalculexAmbition, 2026-09-18."
    ),
    "PresentationPhase": (
        "MUTUALLY EXCLUSIVE BY SIMULATION-BACKEND SELECTION. "
        "`sample_fixed_overstep_phase` "
        "(`crates/ambition_sim_view/src/presented_pose.rs:72`) is registered "
        "only for a non-rollback host (`:344`). "
        "`sample_ggrs_accumulator_phase` "
        "(`crates/ambition_platformer2d_rollback_ggrs/src/lib.rs:59`) is "
        "registered unconditionally inside the GGRS backend plugin's own "
        "`build()` (`:136`), installed only for a rollback host. A host "
        "selects exactly one simulation backend, so exactly one of these two "
        "systems ever exists in a given App — the type's own doc "
        "(`presented_pose.rs:32-42`) enumerates both host cases by name. "
        "Measured by CalculexAmbition, 2026-09-18."
    ),
    "ShrineActivationPulse": (
        "AN ARM/DECAY PAIR, SAME SHAPE AS `WorldSourceHotReload`'S "
        "`auto_apply` AND `DeveloperRuntimeState`'S `preset_flash`. "
        "A committed rest "
        "(`crates/ambition_platformer2d_session/src/checkpoint/establish.rs`) "
        "arms it once per activation trigger (`activation.remaining = "
        "REST_PULSE_SECONDS`); `tick_shrine_activation_pulse` "
        "(`crates/ambition_sim_view/src/facts.rs:661`) decays it every "
        "frame toward zero, guarded on it being positive. "
        "`census.shared_targets` names `remaining` as mutation-shaped in both "
        "files, which is expected for an arm/decay pair — the roles are "
        "temporally disjoint, not competing. Measured by CalculexAmbition, "
        "2026-09-18."
    ),
    "EditableMovementTuning": (
        "A DEVELOPER MIRROR WITH TWO DEVELOPER INTENTS, AND ONE WRITER OF THE "
        "AUTHORITY BEHIND IT. `watch_movement_defaults` "
        "(`game/ambition_app/src/app/movement_defaults_watch.rs`) writes the "
        "whole mirror when the defaults file is saved; "
        "`reset_all_settings` (`game/ambition_app/src/menu/kaleidoscope_app.rs`) "
        "writes it from the movement profile when the developer asks for a "
        "reset (the F3 inspector writes it by reflection, which the census "
        "does not see). Each is a whole-value write on a developer action, so "
        "the later action wins, which is the meaning of both. Neither reaches "
        "the simulation: `ActiveMovementTuning` has ONE writer, "
        "`publish_editable_movement_tuning` "
        "(`crates/ambition_dev_tools/src/dev_tools/editable.rs`), and only "
        "after the timeline owner admits the proposal. Measured 2026-10-01 by "
        "ToothbrushAmbition2: a grep for a mutable `ActiveMovementTuning` "
        "outside tests finds only that publisher; the arm that failed at 630 "
        "with the watch's write removed was deleted in aa950100df (the reload "
        "tests cut to one game per path), so the watch's write has no witness "
        "now (2026-11-11)."
    ),
    "ActiveSessionScope": (
        "THREE DISJOINT OPERATIONS, NEVER CONTENDING ON THE SAME WRITE. The "
        "struct holds `current: Option<SessionScopeId>` and `next_raw: u64` "
        "(path: crates/ambition_platformer2d_shared_tangle/src/lifecycle/"
        "session.rs:37-40). "
        "`reserve()` (called from "
        "`crates/ambition_platformer2d_provider/src/lifecycle.rs:1869`) "
        "mints a fresh id by incrementing `next_raw` WITHOUT touching "
        "`current` — its own doc: \"Mint a fresh scope identity WITHOUT "
        "making it current\" — candidate prep must not activate before its "
        "verdict. The only functions that set `current` are "
        "`begin()`/`publish()`, both called exclusively from "
        "`crates/ambition_game_shell/src/session.rs`'s "
        "`translate_shell_session_lifecycle` (`:677`). `clear_if_current(id)` "
        "(`lifecycle/session.rs:97-101`) is compare-and-clear — only clears "
        "`current` if it still equals `id` — called from two independent "
        "retirement listeners, `session.rs:636` and "
        "`despawn_retired_session_entities` "
        "(`lifecycle/session.rs:781`), safe because whichever runs first "
        "clears it and the second is a guaranteed no-op. Measured by "
        "CalculexAmbition, 2026-09-18."
    ),
    "CaptureProgress": (
        "ONE LIBRARY SYSTEM PLUS FOUR STANDALONE `[[bin]]` TARGETS THAT NEVER "
        "COEXIST. The struct and its only field-writing system, "
        "`save_readback_to_disk` "
        "(`crates/ambition_render/src/capture.rs:159`), live in a shared "
        "library used by whichever capture tool links it; it sets "
        "`progress.completed`/`progress.failed` on the readback event. The "
        "other four writers — "
        "`game/ambition_demo_mary_o_app/src/bin/capture_mary_o.rs:245` "
        "(`shoot_when_warm`), the equivalent in `capture_sanic.rs` and "
        "`capture_twintrack.rs`, and "
        "`game/ambition_demo_smash_app/src/tools/match_shots.rs:147` "
        "(`shoot_when_asked`) — only ever set `progress.requested = true` via "
        "a shared `request_capture` helper. Each is its own `[[bin]]` process "
        "(`capture_mary_o.rs:53`, `capture_sanic.rs:46`, "
        "`capture_twintrack.rs:54` each declare `fn main`) or, for "
        "match_shots, a `pub fn run` "
        "(`game/ambition_demo_smash_app/src/tools/match_shots.rs:164`) that "
        "builds its own `crate::build_windowed_demo_app(...)`, called only "
        "from the separate smash_tool binary "
        "(`game/ambition_demo_smash_app/src/bin/smash_tool.rs:98`). No two of "
        "these five writers ever run in the same process. Measured by "
        "CalculexAmbition, 2026-09-18."
    ),
    "GameplayBanner": (
        (
        "A transient display slot, with no simulation decision reader. "
        "Gameplay writers and the request consumer publish notifications; "
        "the last write in schedule order selects the visible text. "
        "`apply_actor_stimuli` owns the NPC retaliation notice. Damage "
        "still announces body deaths. Both run in the same simulation tick."
    )
    ),
    "HudReadouts": (
        "A KEYED COLLECTION, DOUBLY SAFE. The struct "
        "(`crates/ambition_platformer2d_shared_tangle/src/gameplay_presentation/"
        "hud.rs:347`) is `by_slot: BTreeMap<HudSlotId, HudReadout>`; `set()` "
        "(`:351-353`) and `clear_slot()` (`:372-374`) each take the caller's "
        "own `HudSlotId` key. `publish_versus_hud` "
        "(`game/ambition_app/src/app/versus_rules.rs:578`) writes "
        "`ROUNDS_HUD_SLOT`/`ANNOUNCE_HUD_SLOT`; the other four writers each "
        "belong to a distinct demo — ambition_demo_mary_o, ambition_demo_"
        "sanic, ambition_demo_smash, ambition_demo_twintrack — and each demo "
        "is its own `[[bin]]` target under `game/ambition_demo_*_app`, so "
        "besides using disjoint slot keys, no two of these five writers ever "
        "run in the same process either. `census.shared_targets` names "
        "`set`/`clear_slot` as methods, not fields, touched but "
        "mutation-shaped in neither of the two files it lists. Measured by "
        "CalculexAmbition, 2026-09-18."
    ),
    "CausalRecording": (
        "AN APPEND-ONLY DIAGNOSTIC LOG WHOSE OWN DOC FORBIDS A GAMEPLAY "
        "READER. The wrapped log's doc "
        "(`crates/ambition_causal/src/log.rs:44-49`) states it outright: "
        "\"write-only from the simulation, read-only from a tool ... a "
        "decision that consulted it would desync.\" `census.shared_targets` "
        "returns the EMPTY SET over its nine writer files: every real "
        "write is a call to `record()` "
        "(`crates/ambition_causal/src/log.rs:157`), which appends and "
        "auto-assigns an id — commutative with any other domain's append, "
        "since nothing downstream branches on order. `stamp_causal_frame` "
        "is the SOLE writer of the tick/frame stamp `record()` applies, "
        "registered alone into `bevy::app::First` "
        "(`crates/ambition_platformer2d_runtime/src/causal.rs:26-27`), so "
        "no second file contends that half either — the "
        "`assert_no_offthread_loss` write site the census also lists "
        "(`:150-157`) is the string `\"ResMut<CausalRecording>\"` inside a "
        "panic message, not a real access. THREE of the nine writer files "
        "are separate tool targets that never coexist with the shipped "
        "game: rl_random_walker and moveset_takes are `[[bin]]` in "
        "`game/ambition_app_tools/Cargo.toml:114-116,147-149`, and "
        "`ladder_probe::trace_seam` "
        "(`game/ambition_demo_smash_app/src/tools/ladder_probe.rs:150-252`) "
        "builds its OWN `App` via `build_demo_app()` (`:396`), reachable "
        "only from smash_tool's `main` "
        "(`game/ambition_demo_smash_app/src/bin/smash_tool.rs:82,85`). "
        "Measured by CalculexAmbition, 2026-09-18; two independent "
        "investigations converged on this verdict, both catching the same "
        "panic-message false positive."
    ),
    "DialogState": (
        "A DECISION THAT IS SNAPSHOTTED BEFORE THE CONTENDED FIELD CAN "
        "MOVE AGAIN. `census.shared_targets` names `selected_option` and "
        "`pending_advance` as mutation-shaped in both "
        "`crates/ambition_dialog/src/systems.rs` and "
        "`crates/ambition_dialog/src/bridge.rs`; `close` and `current_line` "
        "are touched by both but mutation-shaped in NEITHER — `close` is a "
        "method call (`crates/ambition_dialog/src/runtime.rs:259-262`), not "
        "a field, and `current_line` is only ever `.clear()`-ed, which the "
        "assignment/`_mut` heuristic cannot see. The only place "
        "`selected_option` becomes a real DECISION is `confirm_or_advance`'s "
        "`self.pending_select = Some(self.selected_option.min(...))` "
        "(`crates/ambition_dialog/src/runtime.rs:490-493`): this COPIES the "
        "index into a separate `Option<usize>` field at the instant of the "
        "confirm press. From then on, whichever domain next writes "
        "`selected_option` — bridge.rs resetting it to 0 for a new line or "
        "option list (`bridge.rs:221,293,342,361`), or systems.rs continuing "
        "to navigate — cannot retroactively change the value already "
        "captured in `pending_select`. `dispatch_pending_dialog_requests` "
        "drains that snapshot exactly once with `.take()` "
        "(`bridge.rs:204`), inside one system's uninterrupted execution, so "
        "no other system can observe it mid-consumption. `pending_advance` "
        "is a plain sticky flag consumed the same way (`std::mem::take` at "
        "`bridge.rs:228`), idempotent under repeated `true` writes. This is "
        "a REBUILT design, not an accidental one: the type's own doc "
        "(`crates/ambition_dialog/src/runtime.rs:222-238`) records that "
        "three earlier close paths each reset a different field set with no "
        "two agreeing, unified into the single "
        "`clear_conversation_presentation` (`:239-254`) that every close, "
        "select and advance road now calls (`bridge.rs:242`, "
        "`runtime.rs:485`). Measured by CalculexAmbition, 2026-09-18."
    ),
    "GameAssets": (
        "A KEYED ASSET TABLE WHOSE ONE CONTENDED FIELD HAS EXPLICIT "
        "SCHEDULE ORDERING. `census.shared_targets` names exactly one field, "
        "`parallax_layers` "
        "(`crates/ambition_sprite_sheet/src/game_assets/mod.rs:455`), shared "
        "by `crates/ambition_platformer2d/src/world_flow/parallax_residency.rs` and "
        "`crates/ambition_platformer2d/src/world_flow/room_transition_assets.rs`, "
        "touched but mutation-shaped in NEITHER — both go through `&mut "
        "self` methods, not a field assignment. `ensure_theme_loaded` "
        "(`crates/ambition_sprite_sheet/src/game_assets/mod.rs:340-372`) "
        "only inserts a theme's layers when absent — idempotent and "
        "additive; `retain_themes` (`:396-400`) is the ONLY eviction path, "
        "and `retire_departed_parallax_themes` is registered "
        "`.after(prefetch_neighbor_room_preparation_system)` "
        "(`crates/ambition_platformer2d/src/world_flow/room_transition_presentation.rs:274-275`), "
        "with the registration comment naming why: \"the prefetch may load a "
        "neighbour's theme this frame, and retiring before it would drop "
        "what it just decided to keep.\" Every other writer touches a "
        "DISJOINT named/keyed slot under `characters` or `entities`. "
        "Measured by CalculexAmbition, 2026-09-18; the demo sheet and prop "
        "loaders that also wrote it are gone (AP146, AP148). "
        "Rig packet 6 added `attach_rigged_sprite_pages` "
        "(`character_sprites/rigged.rs`): it writes only the `rigged` field "
        "of a ready sheet whose `rigged` is `None` "
        "(`CharacterSpriteAssets::attach_rigged_pages`), never inserts or "
        "removes a sheet, and is chained directly after "
        "`materialize_demanded_character_sheets` "
        "(`character_runtime/mod.rs`), so a sheet republished at another tier "
        "arrives without pages and gets its own tier's on the same frame. "
        "With the rigged-sprite trial off it returns before it touches the "
        "table. The pages go on the sheet while they load, as the sheet's "
        "own pages do, and the renderer decides when to show them: "
        "`bind_rigged_presentations` keeps the body baked (or on its old "
        "tier's parts) until `texture_is_ready` holds for every part page "
        "(witnesses `a_body_stays_baked_until_every_part_page_is_ready`, "
        "`a_tier_change_keeps_the_old_parts_until_the_new_pages_are_ready`). "
        "WHY A SEPARATE WRITER and not the materializer: the realization is "
        "built by `materialize_character_demand`, which two room-lifecycle "
        "roads also call; folding a trial-only switch into it would thread "
        "the trial through the shipped load road, which must stay unchanged "
        "until the trial is adopted. Fold it in then. Measured by "
        "NamekAmbition, 2026-09-30. "
        "`reload_prop_sheets` (`game_assets/mod.rs`, 2026-10-15) "
        "writes only `characters.props`, and only the kinds a content "
        "reload restated from the pack (a sheet loaded again, or a dropped "
        "kind removed). It runs at the reload's publication boundary, in "
        "the reload's exclusive world access, before the new session builds "
        "its room, so no system reads or writes the table at the same time; "
        "the startup loader is the only other writer of `props`."
        " ⭐ 2026-11-28: `present_live_room_visuals` (`ambition_render/src/rendering/world.rs`) calls `room_dressing.ensure_theme_loaded` for a room's door skins: additive and idempotent, like the theme loads above."
    ),
    "PendingMechanicalEdits": (
        "A PER-DOMAIN KEYED LEDGER, REBUILT FROM A SINGLE-BOOL DEFECT ON "
        "RECORD. The type "
        "(`crates/ambition_platformer2d_core/src/movement/tuning.rs:317`) "
        "wraps a `BTreeSet<MechanicalDomain>` keyed by `TypeId`; its own doc "
        "(`:285-303`) narrates the exact defect this census flags — a shared "
        "bool where one domain's publish silently ate another's proposal — "
        "and states the fix: \"CENTRALIZE THE ADMISSION, NOT THE PROPOSAL "
        "IDENTITY ... a publisher drains ONLY its own.\" `propose` "
        "(`:387-389`) is a set insert, idempotent for repeat calls; `take` "
        "(`:408-410`) is `self.0.remove(&domain)`, provably scoped to the "
        "caller's own key by the `Eq`/`Ord`/`Hash` impls over `TypeId` "
        "(`:362-381`), which the type's doc (`:324-340`) explains was itself "
        "a fix for a string-label collision hazard the first draft had. "
        "RE-MEASURED 2026-09-18 by grepping the DEFINITION side "
        "(`MechanicalDomain::of::<`) rather than the writer list: SIX "
        "production domains, six distinct markers — "
        "`FeelTuningDomain`, `DeveloperBodyProfileDomain`, "
        "`EditablePlayerStatsDomain`, `MovementTuningDomain`, "
        "`EditableAbilitySetDomain` and `PortalTuningDomain`. "
        "⛤ IT READ SEVEN FOR PART OF 2026-09-18: `SpawnPlayerCloneDomain` "
        "was added with Q136's first ingress road and REMOVED the same day "
        "with the clone relic, after a review found the hotkey read raw "
        "`KeyCode::KeyK` while two shipped presets bind K to gameplay. ⇒ The "
        "generic mechanical-edit road stays and keeps its author/dev-edit "
        "customers; only the clone's use of it is gone. ⚠ Worth keeping from "
        "it: that domain's first draft keyed on the live "
        "`SpawnPlayerCloneRequest` resource instead of a marker — unique by "
        "`TypeId`, but a precedent for keying on any type in scope, against "
        "the contract at `:333`. A seventh `of::<>` site, `FixtureDomain` "
        "(`crates/ambition_platformer2d_rollback_ggrs/src/local_session.rs:658`), "
        "sits under the `#[cfg(test)]` at `:610` and is not in this "
        "population. Each domain publisher consumes its admitted proposal "
        "before it writes the authority.\n"
        "    2026-10-08: a seventh production writer, `PlayerDamagePolicyDomain` "
        "(`crates/ambition_damage/src/lib.rs`, SETTINGS-ROLLBACK). Its own "
        "proposer and its own publisher, the only writer of `PlayerDamagePolicy`; "
        "the same per-domain argument holds."
    ),
    "BossEncounterRegistry": (
        "THREE WRITERS, TWO OF WHICH CONVERGE TO THE SAME DEFAULT AND ONE OF "
        "WHICH IS A RUN-ONCE LATCH. `populate_boss_encounter_registry` "
        "(`crates/ambition_boss_encounter/src/systems.rs:23`) only populates "
        "when `:27` finds `specs_loaded` false, and sets it true at `:35` "
        "and `:54` — a change-latch that re-arms only after a wipe. `reset` "
        "(`crates/ambition_platformer2d_session/src/teardown.rs:444`) "
        "is the SINGLE shared function both `:353` (session activation) and "
        "`:429` (session retire) call to set `*boss_registry = "
        "BossEncounterRegistry::default()` (`:493`) — one function with two "
        "temporally disjoint call sites, not two authorities. "
        "`begin_fresh_run` "
        "(`crates/ambition_platformer2d_session/src/reset/mod.rs`) "
        "does the same whole-resource reset on the New Game commit, after the "
        "room transaction verified (re-read 2026-09-29). Resetting to Default twice is idempotent, "
        "and the populate latch re-runs regardless of which wipe fired last, "
        "so no reader can observe an ambiguous order. Measured by "
        "CalculexAmbition, 2026-09-18."
    ),
    "CharacterLoadStates": (
        "THREE WRITER FILES, ONE OWNING FUNCTION. "
        "`materialize_character_demand` "
        "(`crates/ambition_platformer2d_assets/src/materialization/mod.rs:436`) "
        "is documented as \"the engine's ONE decode path\" and is the only "
        "place `record` (the by_token/cast write) is called. "
        "`demand_room_character_sheets` "
        "(`crates/ambition_platformer2d/src/world_flow/room_transition_assets.rs:399`) "
        "calls it at `:468`, and that one helper is itself called from "
        "`game/ambition_app/src/app/startup_loading.rs:456` (initial room) "
        "and `room_transition_assets.rs:729` (room transition/prefetch) — "
        "many surfaces, one authority, the same shape as `UserSettings`' "
        "`apply_settings_option`. `retire_previous_session_cast` "
        "(`character_runtime/mod.rs:834`) is the only other writer and it "
        "touches only the disjoint `cast` field via `cast_mut()`/"
        "`enter_scope`, never `by_token`. `census.shared_targets` returns "
        "the empty set for this type, consistent with a field-private "
        "resource whose only cross-file contact is through the one owning "
        "function. Measured by CalculexAmbition, 2026-09-18."
    ),
    "CharacterLoadDemand": (
        "EVERY PRODUCER IS AN IDEMPOTENT SET-INSERT AND EVERY CONSUMER SITE "
        "IS ONE FUNCTION. `crates/ambition_characters/src/load_demand.rs:17` "
        "stores `pending: BTreeSet<String>`; `request`/`request_all` (`:27`) "
        "only ever inserts. `project_demand` "
        "(`crates/ambition_match/src/staging.rs:35`) — the trait default "
        "both `reconcile_roster_with_frozen_topology` "
        "(`game/ambition_app/src/app/versus.rs:448`) and "
        "`track_versus_roster` (`:455`) call — is `demand.request_all(...)` "
        "and nothing else. The only two "
        "`.take()`/`.take_within_budget()` sites in the whole tree are "
        "`crates/ambition_platformer2d_assets/src/materialization/mod.rs:493` "
        "and `:896`, both inside `materialize_character_demand`. Every "
        "producer is commutative; the sole consumer is a single function. "
        "Measured by CalculexAmbition, 2026-09-18. "
        "2026-10-05: 82dcfbc25 (readiness-driven room transitions) removed "
        "the function that forwarded a room manifest's characters, with its "
        "two call sites, so `startup_loading.rs` and "
        "`room_transition_assets.rs` hold no `ResMut` of it now. Two files "
        "write: the versus producers and the one consumer. The verdict is "
        "the same with fewer producers. "
        "2026-10-06: `demand_boss_part_sheets` "
        "(`crates/ambition_render/src/rendering/actors/boss.rs`) is a third "
        "producer, the character whose parts draw a boss sheet "
        "(`BossSheetSpec::parts`, the T-rex's character id); it only "
        "calls `demand.request(id)`. The verdict is unchanged."
    ),
    "ConstructionSchemaCatalog": (
        "A KEYED LEDGER WHERE EVERY WRITER OWNS A DISTINCT DOMAIN STRING. "
        "`crates/ambition_platformer2d_shared_tangle/src/construction/schema_catalog.rs:16` "
        "stores `domains: BTreeMap<String, String>`; `try_contribute` "
        "(`:52`) is idempotent for a repeated identical dump under one key "
        "and REFUSES (rather than clobbers) a differing one. "
        "`crates/ambition_platformer2d_runtime/src/gravity/plugin.rs:56` "
        "contributes under `GRAVITY_ZONE_CONSTRUCTION_DOMAIN`, "
        "`crates/ambition_portal2d/src/plugin.rs:64` under "
        "`PORTAL_GUN_CONSTRUCTION_DOMAIN`, and "
        "`crates/ambition_platformer2d_runtime/src/sim_core_resources.rs:246` "
        "under `ACTOR_CONSTRUCTION_DOMAIN` — three distinct constants, so no "
        "two writers can ever reach the same map entry. Measured by "
        "CalculexAmbition, 2026-09-18."
        " 2026-11-13: the portal plugin no longer writes it."
    ),
    "GameplayTraceBuffer": (
        "ONE FLAGGED TARGET IS A GETTER AND THE OTHER IS AN APPEND-ONLY "
        "RING. `crates/ambition_gameplay_trace/src/buffer.rs:19` documents "
        "the buffer as \"a rolling ring buffer ... that the game's recorder "
        "systems push into\" — plural by design. `census.shared_targets` "
        "names `current_tick` as touched by two files but mutation-shaped in "
        "neither: `current_tick` (`buffer.rs:105`) takes `&self` and only "
        "reads `self.tick`, so "
        "`crates/ambition_encounter_features/src/systems.rs:483` and "
        "`crates/ambition_projectile_combat/src/systems.rs:302` "
        "are both READERS the crude regex flagged as contended writers — a "
        "census instrument artifact. `push_event` (`buffer.rs:229`) is a "
        "genuine mutator, but it only pops the oldest entry when full and "
        "pushes the new one to the back; two production callers "
        "(`encounter_features/src/systems.rs:486` and "
        "`projectile/systems.rs:304`) appending diagnostic trace events can "
        "never overwrite each other's entry, so there is no "
        "last-writer-wins ambiguity to adjudicate. Measured by "
        "CalculexAmbition, 2026-09-18."
    ),
    "LocalSessionOwnership": (
        "ONE ACQUIRER, AND EVERY OTHER WRITE IS THE SAME IDEMPOTENT CLEAR. "
        "`crates/ambition_platformer2d_rollback_ggrs/src/local_session.rs:479`, "
        "inside `maintain_local_session`, is the ONLY production site that "
        "sets `started = Some(policy)`; every other assignment in the file is "
        "`started = None` (`:298`) or a call to `release()` (`:66`), which is "
        "the same `self.started = None`. `decide_mechanical_edit_admission` "
        "(`:190`) calls `release()` at `:219`; "
        "`restart_local_ggrs_after_hot_reload` "
        "(`game/ambition_app/src/app/dev_runtime.rs:300`) calls it at `:314` "
        "after checking `session_is_active`; "
        "`rebase_local_timeline_onto_published_content` "
        "(`crates/ambition_platformer2d/src/rollback.rs:63`, called by "
        "Ambition's content reload and by the demo packs' live reload) calls "
        "it at `:68` after the same check plus `locally_rebasable_timeline`. Three "
        "disjoint triggers (mechanical-edit refusal, LDtk hot reload, "
        "content-generation publish) all reduce to the same idempotent "
        "null-out; only one function ever re-arms it. Measured by "
        "CalculexAmbition, 2026-09-18."
    ),
    "PreparedSessionRegistry": (
        "A KEYED LEDGER (BY `LoadId`) WHOSE METHODS REFUSE RATHER THAN "
        "CLOBBER. `crates/ambition_game_shell/src/preparation.rs:221` stores "
        "`records: BTreeMap<LoadId, PreparationRecord>`; `request` (`:227`) "
        "asserts the load id is fresh, and `publish` (`:244`) returns `None` "
        "rather than overwrite if a record is already prepared or consumed. "
        "`apply` (`crates/ambition_game_shell/src/router.rs:468`), "
        "`cancel_pending` (`:652`) and `advance_pending` (`:697`) are the "
        "only call sites of request/cancel/consume. `process_shell_commands` "
        "(`crates/ambition_game_shell/src/plugin.rs:245`) calls `apply`; "
        "`advance_pending_route` (`:280`) calls `advance_pending` and, at "
        "`:341`, the SAME `cancel_pending` that "
        "`process_shell_presentation_events` "
        "(`crates/ambition_load_presentation/src/shell_adapter.rs:168`) also "
        "calls (at `:220`) — one function, two call sites. "
        "`crates/ambition_platformer2d_provider/src/lifecycle.rs:1559` calls "
        "`publish` and `:1624` the read-only `retain_requested` sweep. Every "
        "write is keyed to one transaction's own load id. Measured by "
        "CalculexAmbition, 2026-09-18."
    ),
    "NarrativeMusicRequest": (
        "ONE SETTER, TWO RELEASERS ON DISJOINT TRIGGERS (2026-12-01, MUS5). "
        "The resource holds at most one request per live room ordinal "
        "(`crates/ambition_conversation/src/music.rs`). `cmd_music` "
        "(`game/ambition_content/src/yarn_vocabulary.rs`), the `<<music>>` "
        "Yarn command, is the only production caller of `request()`; it keys "
        "the request by the conversation's own room and initiator, and an "
        "empty id clears only that room's request. "
        "`release_narrative_music_with_its_source` "
        "(`crates/ambition_platformer2d_audio/src/music/intent.rs`) releases "
        "a room's request when that room is no longer live or its requester "
        "left it; `reset_audio_request_state_on_context_change` "
        "(`crates/ambition_platformer2d_audio/src/plugin.rs`) clears all on "
        "a genuine `AudioContextChanged` edge. Both only remove requests, so "
        "they cannot disagree."
    ),
    "SelectCursors": (
        "ONE LIVE DRIVER BETWEEN TWO IDEMPOTENT LIFECYCLE RESETS, PLUS A "
        "STANDALONE TOOL BINARY. `drive_the_cursor` "
        "(`game/ambition_demo_smash/src/select_screen.rs:928`) is the "
        "per-frame mover while the select route is active. "
        "`reset_select_frontend_on_arrival` "
        "(`game/ambition_demo_smash/src/lib.rs:3591`) resets to Default on "
        "ROUTE ARRIVAL, latched at `:3608` against a "
        "`Local<Option<ShellActivationId>>` declared at `:3600` so it fires "
        "once per arrival; `:4099` registers the same Default reset on "
        "experience departure through `resetting::<R>()` "
        "(`crates/ambition_game_shell/src/scope.rs:244`), a generic "
        "exit-scope helper. Entry and exit are disjoint edges either side of "
        "the live-driver window. "
        "`game/ambition_demo_smash_app/src/bin/smash_tool.rs:31` documents "
        "itself as \"instruments, not the demo: smash_demo is the playable "
        "shell\"; its select_walkthrough tool "
        "(`game/ambition_demo_smash_app/src/tools/select_walkthrough.rs:29`) "
        "builds its own app via `build_demo_app()` and writes the resource "
        "at `:128` inside that separate process, never the shipped "
        "smash_demo binary. Measured by CalculexAmbition, 2026-09-18."
    ),
    "ActiveAudioSelection": (
        "ONE OWNER FOR `current`, AND EVERY OTHER WRITE IS A PROVIDER-KEYED "
        "IDEMPOTENT MERGE. `select_shell_audio_context` "
        "(`crates/ambition_game_shell/src/session.rs:442`) is the only "
        "production system that calls `select_gameplay` (`:472`), "
        "`clear_if_owner` (`:488`, `:546`) or `clear` (`:533`) — the only "
        "setters/clearers of `current`. `refresh_provider_sfx_ids` "
        "(`crates/ambition_audio/src/selection.rs:677`) filters "
        "`current.sfx_sources` by the exact `provider_id` argument, so a "
        "late bank can never expand another provider's authority; "
        "`promote_loaded_sfx_bank` "
        "(`crates/ambition_audio/src/bank_asset.rs`) calls it keyed to each "
        "provider whose bank finished loading. "
        "`authorize_staged_character_presentation_sources` "
        "(`crates/ambition_platformer2d_assets/src/materialization/presentation.rs:58`) "
        "documents itself as \"Idempotent by construction: ... merges by "
        "union\" and no-ops when `selection.current()` is `None`. Measured "
        "by CalculexAmbition, 2026-09-18. ⭐ ADDED 2026-10-01, MOVED "
        "2026-10-16: `publish_revised_audio` "
        "(`crates/ambition_audio/src/catalog.rs`) calls `revise_provider` on "
        "Ambition's reload commit and on a demo pack's publication between "
        "sessions. It is provider-keyed like "
        "`refresh_provider_sfx_ids`. It neither sets nor clears `current`; it "
        "replaces the provider's registries inside it, and leaves a frontend "
        "context's music as its profile chose. It exists because the new "
        "session's `select_gameplay` and the commit run in the same frame in "
        "either order. With it, the result is the published catalogue in both "
        "orders, so `select_shell_audio_context` stays the one owner of "
        "`current`."
    ),
    "SessionSeatingSource": (
        "ROUTE-GATED MUTUAL EXCLUSION FOR THE TWO IN-PROCESS PRODUCERS, AND "
        "A THIRD APP THAT NEVER LINKS IN AT ALL. `track_versus_roster` "
        "(`game/ambition_app/src/app/versus.rs:448`) only writes "
        "`SessionSeatingSource::decided` (`:498`) when `:459` finds "
        "`route_id == VERSUS_GAMEPLAY_ROUTE`. `game/ambition_demo_smash/src/lib.rs` "
        "is installed as a ROUTE inside the SAME process "
        "(`game/ambition_app/src/app/shell_host.rs:103` installs "
        "`SmashExperiencePlugin`), but its own writes are gated the same "
        "way: `reset_select_frontend_on_arrival` (`lib.rs:3591`) checks "
        "`on_the_select_route` at `:3604` before writing `::pending` (`:3622`), "
        "and `start_the_battle_when_asked` (`:3758`) makes the same check at "
        "`:3792` before `::decided` (`:3863`) — "
        "`ShellRouter.active` names exactly one route, so "
        "`VERSUS_GAMEPLAY_ROUTE` and `SMASH_SELECT_ROUTE` can never both be "
        "active. `project_route_seating` "
        "(`crates/ambition_game_shell/src/route_seating.rs`) writes only "
        "the active route's declared channel plan, in the name "
        "`route:<id>`, and releases only a value in such a name, so it "
        "cannot overwrite or release a roster's decision. "
        "`crates/ambition_platformer2d_rollback_ggrs/src/local_session.rs:135` "
        "only stamps back the disjoint `frozen_topology` field onto "
        "whichever app's own Decided value is live. Measured by "
        "CalculexAmbition, 2026-09-18."
    ),
    "ShellHostConfiguration": (
        "EVERY WRITE HAPPENS ONCE, SYNCHRONOUSLY, DURING APP ASSEMBLY, NEVER "
        "AS A RUNNING SYSTEM. `ShellComposition::install` "
        "(`crates/ambition_platformer2d_provider/src/composition.rs:97`) is "
        "the shared entrypoint every composition calls to set `spec` once. "
        "`crates/ambition_platformer2d/src/app.rs:1105` calls `install(...)` "
        "and then, only under `StartAt::Launcher`, immediately overrides "
        "`spec` at `:1133` in the same synchronous function. "
        "`compose_ambition_shell_host_inner` "
        "(`game/ambition_app/src/app/shell_host.rs:56`) sets `spec` at "
        "`:121`; `compose_ambition_startup_sequence` (`:233`) is documented "
        "as an OPTIONAL step (\"`--direct` ... simply don't compose it\") "
        "called afterward from `game/ambition_app/src/app/cli.rs:273` to "
        "deliberately override `spec` at `shell_host.rs:254` toward the "
        "startup-vanity route instead of the launcher. "
        "`game/ambition_app_tools/src/bin/preview_vanity_card.rs:79` is a "
        "standalone `[[bin]]` tool building its own `MinimalShellPlugins` "
        "App. None of these runs as a Bevy system; each is a plain `&mut "
        "App` builder function invoked once, in a fixed order chosen by "
        "whichever binary composes that App, before `.run()` and before any "
        "reader exists. Measured by CalculexAmbition, 2026-09-18."
    ),
    "DirectCrossingCuts": (
        "CORRECT -- XR4 (2026-12-01). The two direct crossing systems "
        "(`leave_through_zones`, `cross_on_errands`) only insert the rooms a "
        "crossing touched (a set union, order-free); the hosted room-rollback "
        "host (`follow_the_live_cut`) only drains the set at its live cut and "
        "retires those rooms' histories. The writers add, the reader takes: "
        "no two of them decide a value, and the crossings do not run during "
        "a room replay."
    ),
    "ShellRouteCatalog": (
        "A KEYED REGISTRY WHERE EVERY CALLER REGISTERS A DIFFERENT ROUTE ID, "
        "WRITTEN ONLY DURING APP ASSEMBLY. "
        "`crates/ambition_game_shell/src/router.rs:64` stores `routes: "
        "BTreeMap<ShellRouteId, ShellRouteSpec>`; `register` (`:69`) is a "
        "plain keyed insert. `ShellComposition::install` "
        "(`crates/ambition_platformer2d_provider/src/composition.rs:97`) "
        "registers the experience's own launcher/gameplay routes once per "
        "App; `crates/ambition_platformer2d/src/app.rs:1127` additionally "
        "registers the `StartAt::Launcher` route under its OWN distinct id "
        "right after calling `install(...)`, in the same synchronous builder "
        "function. `game/ambition_app/src/app/shell_host.rs:115` registers "
        "`AMBITION_LAUNCHER_ROUTE` and `:239` "
        "(`compose_ambition_startup_sequence`, an OPTIONAL later step per "
        "`:220`) registers the distinct `AMBITION_STARTUP_ROUTE` id. "
        "`game/ambition_app_tools/src/bin/preview_vanity_card.rs:61` is a "
        "standalone `[[bin]]` tool with its own catalog instance. No two of "
        "these calls ever target the same route id, and every call happens "
        "once during single-threaded App construction before any system "
        "runs. Measured by CalculexAmbition, 2026-09-18. "
        "ADDENDUM 2026-11-14: `game/ambition_content/src/reload.rs` "
        "(`publish_launcher_words`) writes after assembly, at a content "
        "generation's activation, and only `ShellRouteCatalog::"
        "restate_preparation_label`: the `label` of the preparation plan of "
        "the routes of AMBITION's experience, from the candidate pack's "
        "`launcher.preparing`. It registers no route, removes none, and "
        "touches no other field, so the keyed-registry verdict stands; the "
        "label it writes is the one the provider's build wrote from the same "
        "file, and a route request reads it when it mints its preparation. "
        "ADDENDUM 2026-12-01: that write moved into the shell's own helper "
        "`restate_launcher_words` (`crates/ambition_game_shell/src/experience.rs`, "
        "7999c5ef7), which every pack's reload now calls (Ambition, Versus, "
        "Smash, Sanic, Mary-O) with ITS OWN experience id. It still calls only "
        "`restate_preparation_label` for that id, so each caller writes a "
        "disjoint key and the keyed-registry verdict stands."
    ),
    "ShellRouteHolds": (
        "A KEYED LEDGER (route, hold id) WHERE EVERY WRITER OWNS A DISTINCT "
        "HOLD-ID NAMESPACE. `crates/ambition_game_shell/src/router.rs:175` "
        "stores `holds: BTreeMap<ShellRouteId, BTreeSet<ShellHoldId>>`; the "
        "doc at `:209` states it is \"KEYED BY HOLD ID, NOT BY ROUTE\" so a "
        "transaction-specific id \"keeps a stale transaction's cleanup from "
        "freeing its successor's block\". "
        "`crates/ambition_load_presentation/src/shell_adapter.rs:18` fixes a "
        "single constant hold id (`ambition.load-presentation.ready-hold`) "
        "that only that file ever holds or releases (`:113`). "
        "`crates/ambition_platformer2d_provider/src/lifecycle.rs:1773` mints "
        "a hold id keyed per activation (`session-publication:{activation}`); "
        "`game/ambition_content/src/reload.rs:1385` mints one keyed per "
        "reload transaction. `crates/ambition_game_shell/src/plugin.rs:264` "
        "documents that a gate is evaluated and its OWN hold released in one "
        "exclusive World operation (\"a gate never releases itself\"); "
        "`:320` and `:347` release only the specific hold that verdict just "
        "resolved. No two writers ever reach the same (route, hold id) pair. "
        "Measured by CalculexAmbition, 2026-09-18."
    ),
    "YarnContentBindings": (
        "A PLAIN `Vec` PUSHED AT PLUGIN-BUILD TIME, EACH CALLER "
        "CONTRIBUTING A DISJOINT INSTALLER. "
        "`crates/ambition_dialog/src/bindings.rs:84` stores `installers: "
        "Vec<YarnBindingInstaller>`. "
        "`crates/ambition_conversation/src/dialog.rs:78` pushes "
        "`authored_conditions::install_condition_binding` (plus its command "
        "twin); `game/ambition_content/src/bosses/mod.rs:408` pushes "
        "`yarn::install_cut_rope_yarn_bindings`; "
        "`game/ambition_content/src/plugin.rs:111` pushes "
        "`duel_arena::install_duel_yarn_binding` and `:117` pushes "
        "`yarn_vocabulary::install_game_bindings`. Every site is a "
        "`.installers.push(...)` inside a `Plugin::build`, executed once "
        "during App construction, and each names a different function — Vec "
        "append never overwrites a sibling's entry regardless of order. "
        "`app_running` "
        "(`crates/ambition_conversation/src/dialog/yarn_harness.rs:25`) "
        "builds its OWN `App::new()` for tests and extends the list at "
        "`:42` inside that separate, throwaway App instance. Measured by "
        "CalculexAmbition, 2026-09-18."
        "⭐ 2026-11-10: `yarn_harness.rs` is no longer counted: `lib.rs` "
        "declares it `#[cfg(test)] mod`, which `is_test_path` now reads. Three "
        "production files push installers."
    ),
    "Warmup": (
        "THREE UNRELATED, FILE-PRIVATE TYPES THAT MERELY SHARE A NAME. "
        "`game/ambition_demo_mary_o_app/src/bin/capture_mary_o.rs:29` "
        "declares a private `struct Warmup { remaining, walk_right, settle, "
        "... }`; `game/ambition_demo_sanic_app/src/bin/capture_sanic.rs:30` "
        "declares a DIFFERENTLY SHAPED private `struct Warmup { remaining, "
        "walk_right, settle }` with no positioning field; "
        "`game/ambition_demo_twintrack_app/src/bin/capture_twintrack.rs:37` "
        "declares a THIRD private `struct Warmup { remaining, run_right, "
        "settle }`. None is `pub`, each lives in its own `[[bin]]` "
        "capture-tool crate, confirmed by the matching `[[bin]]` entry in "
        "each of `game/ambition_demo_mary_o_app/Cargo.toml`, "
        "`game/ambition_demo_sanic_app/Cargo.toml` and "
        "`game/ambition_demo_twintrack_app/Cargo.toml`, and none is "
        "reachable from the other two. `multi_writer_resource_census.py` "
        "collapses a type on its LAST PATH SEGMENT, so three unrelated "
        "private structs sharing the identifier `Warmup` are exactly the "
        "shape its own docstring warns is a namespacing artifact, not a "
        "duplicated authority. Measured by CalculexAmbition, 2026-09-18."
    ),
    "RoomTransitionLoadState": (
        "⛔⛤ NOT A CLEAN BILL. THIS ROW IS AN OPEN FINDING WITH A RUNNING "
        "MEASUREMENT, RECORDED HERE SO IT STOPS BEING RE-DERIVED. "
        "`active` is a single `Option<ActiveRoomTransitionLoad>` and the "
        "type's own doc "
        "(`crates/ambition_platformer2d_runtime/src/room_transition/loading.rs:293-296`) "
        "says \"there is exactly one active transition\". Four production "
        "files write it, and `census.shared_targets` names `active` as "
        "MUTATION-SHAPED in three of them. "
        "⭐ WHAT IS ORDERED: `loading.rs`'s four writers "
        "(`begin_room_transition_load_system`, "
        "`authorize_ready_room_transition_system`, "
        "`abandon_failed_checkpoint_restore_system`, "
        "`finalize_unpresented_room_transition_failure_system`) are installed "
        "as ONE `.chain()` in `Update` "
        "(`crates/ambition_platformer2d_runtime/src/room_transition/mod.rs:70-86`), "
        "whose membership was asserted by a probe "
        "2f3af86653 removed as obsolete (2026-11-04); `commit.rs`'s pair sits in the sim schedule's "
        "`RoomTransitionSet::Apply` chain (`mod.rs:88-105`); and the "
        "presentation trio is chained in `Update` "
        "(`crates/ambition_platformer2d/src/world_flow/room_transition_presentation.rs:239-257`). "
        "⛔ WHAT IS NOT: the relationship BETWEEN those groups. MEASURED "
        "2026-09-18 by asking Bevy's own `conflicting_systems()` about the "
        "shipped app — 16 unordered pairs write this resource, held as a "
        "ratchet by "
        "an arm of `game/ambition_app/tests/update_schedule_census.rs` that "
        "2f3af86653 removed (it now reports the conflicts without the September "
        "count), with a "
        "positive control "
        "(`the_room_transition_conflict_detector_reports_an_unordered_pair`) "
        "and a negative one "
        "(`ordering_the_pair_clears_the_room_transition_conflict`), so the 16 "
        "is a fact about the app and not about a detector that never fires. "
        "⚠ THE DETECTOR IS BLIND TO THE ROLLBACK HALF BY CONSTRUCTION, which "
        "is why the 16 is a lower bound: `retire_committed_room_transition` "
        "and `retire_cancelled_room_transition` "
        "(`crates/ambition_platformer2d_rollback_ggrs/src/lifecycle_commit.rs:305`, "
        "`:366`) are plain `fn(&mut World, ..)` called directly by the commit "
        "executor, not registered systems, so the schedule graph has no node "
        "for them. They carry their own guards instead, and ONLY ONE OF THE "
        "FOUR CLEARERS GUARDS THIS WAY: `retire_cancelled_room_transition` "
        "compare-matches `active.intent` before clearing and its doc names "
        "the hazard exactly — \"retiring whatever happens to be active would "
        "take out a newer, unrelated transaction opened by somebody else in "
        "the same frame\". `retire_committed_room_transition` does not clear "
        "at all when `cover_required`, handing retirement to the "
        "presentation settle barrier (`:314-330`, whose own comment reads "
        "\"presentation restores its own mode when it retires the cover\"), "
        "which is a clean "
        "complementary split rather than a race. `loading.rs:710,807`, "
        "`commit.rs:761,1209` and `room_transition_presentation.rs:517,594,632` "
        "clear whatever is active. ⇒ The adjudication is: the single-slot "
        "invariant is upheld by ORDERING in three groups and by a compare-"
        "guard in one place, and the 16 cross-group pairs are unproven "
        "either way. ⭐⭐ AND THE SIXTEEN ARE ONE MISSING EDGE RATHER THAN "
        "SIXTEEN JUDGEMENTS, ATTRIBUTED 2026-09-18 by "
        "`name_the_room_transition_conflicts`: EVERY pair is "
        "`ReadinessSet(Update)` × `NO ROOM-TRANSITION SET`, and the arithmetic "
        "closes exactly — the readiness chain holds 4 systems and the app-side "
        "`Update` chain holds 4 writers of this resource (contribute/poll in "
        "`room_transition_assets.rs`, drive/handle in "
        "`room_transition_presentation.rs`), so 4 × 4 = 16. Both chains are "
        "internally ordered; neither is ordered against the other, and neither "
        "app-side writer declares a room-transition set, so no set-level pin "
        "reaches them. ⇒ ONE ordering decision between two `Update` chains "
        "closes this row, and it is still a judgement — the readiness chain "
        "OPENS transactions and the presentation chain drives and retires "
        "them, so the two orders differ on what a transaction opened this "
        "frame may observe — but it is a single one, and the ratchet should "
        "fall 16 → 0 in one edit. Measured by "
        "YardratAmbition, 2026-09-18; row found by CalculexAmbition, who "
        "correctly declined to write it against files another session held."
    ),
    "LoadCoordinator": (
        "A KEYED LEDGER WHOSE EVERY MUTATION IS EITHER KEYED, IDEMPOTENT, OR "
        "GATED ON THE PLAN STILL BEING ACTIVE — SO A LATE WRITE IS A NO-OP "
        "RATHER THAN A RESURRECTION. "
        "`crates/ambition_load/src/coordinator.rs:35` is `plans: "
        "BTreeMap<LoadId, PlanRecord>`, and all nine writer files reach it "
        "through exactly two methods. `census.shared_targets` names `retire` "
        "(four files) and `apply` (two) as touched but MUTATION-SHAPED IN "
        "NEITHER, which is the census reporting method calls rather than "
        "field writes. "
        "⭐ THE FOUR ROADS, each closed on its own: `apply(LoadCommand::"
        "Begin)` (`:82`) INSERTS under the new plan's own id and marks only "
        "the predecessor it explicitly `supersedes`; every other mutating "
        "arm goes through `mutate_plan` (`:65`), whose first act is "
        "`active_plan_mut` (`:386`) — `plans.get_mut(load_id).filter(|plan| "
        "plan.state == LoadPlanState::Active)` — so a command for a plan that "
        "has been cancelled, superseded or retired finds nothing and returns "
        "without touching the map; `apply(LoadCommand::Cancel)` (`:187`) is "
        "the one arm that deliberately skips the Active filter, because "
        "cancelling an already-cancelled plan is the same assignment twice "
        "(`plan.state = LoadPlanState::Cancelled`); and `retire` (`:374`) is "
        "`self.plans.remove(load_id).is_some()`, idempotent by construction — "
        "whichever caller retires a barrier first removes it, and the second "
        "gets `false` and changes nothing. "
        "⇒ Two files retiring the same room-transition barrier in one frame "
        "is not a race, and a stale command arriving after a supersession "
        "cannot revive a dead plan. "
        "⚠ WHAT THIS ROW DOES NOT SETTLE, said plainly rather than left for "
        "the next reader to discover: five of the nine writers are the "
        "room-transition lifecycle, and they share ONE `LoadId` across files "
        "by design. The question of whether those systems are ORDERED "
        "against each other is real, is measured, and belongs to the sibling "
        "row — see `RoomTransitionLoadState`, which holds 16 unordered pairs "
        "as a ratchet. The difference is that `LoadCoordinator`'s own "
        "structure makes an out-of-order arrival inert, which is exactly what "
        "the single `Option` slot in that sibling does NOT do. Measured by "
        "YardratAmbition, 2026-09-18."
    ),
    "SeatRawFrames": (
        "A SLOT-KEYED STAGING TABLE WHOSE SHIPPED PIPELINE IS MEASURED "
        "ORDERED — ZERO UNORDERED PAIRS, WITH A CONTROL. The type "
        "(`crates/ambition_characters/src/control.rs:80`) is `slots: "
        "[ControlFrame; SlotControls::MAX_SLOTS]`, and its own doc "
        "(`:74-77`) states the staging contract: \"Device- or "
        "wall-clock-derived stages use this table before "
        "`PrimarySlotInputCommit`\", with `SlotControls` as the distinct "
        "post-latch simulation input. The shaping API is `shape()` (`:100`), "
        "which edits ONE seat's frame in place rather than replacing the "
        "table, so two stages adjusting different seats — or different fields "
        "of one frame — are not competing writes in the first place. "
        "⭐ MEASURED 2026-09-18, not argued: Bevy's own `conflicting_systems()` "
        "reports ZERO unordered pairs on this resource across every schedule "
        "of the shipped app, against 23,123 conflicting pairs in total, held "
        "by "
        "`seat_raw_frame_writers_are_ordered_against_each_other_in_the_shipped_app` "
        "(`game/ambition_app/tests/update_schedule_census.rs`). "
        "⛔ THE ZERO CARRIES ITS OWN CONTROL BECAUSE IT HAS A SECOND CAUSE. An "
        "EXCLUSIVE system reports its conflict with an EMPTY id list, so a "
        "type written only by exclusive systems scores zero while being wholly "
        "unordered — and that run counts 8,724 such unattributable pairs. "
        "`the_seat_raw_frame_conflict_detector_reports_an_unordered_pair` "
        "plants two unordered `ResMut<SeatRawFrames>` systems and requires the "
        "detector to report exactly 1, so the zero is a fact about the app's "
        "ordering rather than about an instrument that cannot see this type. "
        "⚠ IT IS STILL A LOWER BOUND ON THE WRITERS, and the reason is the "
        "sixth writer. `drive_slot_frame` "
        "(`crates/ambition_platformer2d_runtime/src/input_drive.rs:40`) is a "
        "plain `fn(&mut World, ..)` that a driver CALLS — the authored-input "
        "SDK seam for scripted input, test drivers and the rollback backend's "
        "pending inputs — so it has no node in any schedule graph and no "
        "ordering question about it can reach the detector. It is nonetheless "
        "single-owner as of 2026-09-18: the rollback crate used to carry a "
        "duplicate of both its arms and now adds only its "
        "`PendingSeatInputs` arm and delegates here "
        "(`crates/ambition_platformer2d_rollback_ggrs/src/session.rs:959`), "
        "with the facade picking one by `#[cfg(feature = \"rollback\")]` "
        "(`crates/ambition_platformer2d/src/lib.rs:562-565`). Its own doc "
        "records that the two arms are ORDER-DEPENDENT and that the rollback "
        "wrapper relies on the latch arm coming first. "
        "⇒ Five scheduled writers, provably ordered against each other; one "
        "called seam with a single owner and a stated internal order. ⚠ A "
        "test pinning the frame-stepped host's order "
        "(`input_set_populate_runs_before_primary_slot_publication`, "
        "`game/ambition_content/src/portal/plugin.rs:341`) says nothing about "
        "the rollback host, the same asymmetry `PresentationPhase` records — "
        "which is why this row rests on the shipped-app measurement rather "
        "than on that test. Measured by YardratAmbition, 2026-09-18; row "
        "flagged by CalculexAmbition, who spotted that it reaches a file this "
        "session holds and was re-merged the same day.\n"
        "    ⭐ 2026-11-17: the hosted world's `retire_departed_guests` (`hosted_world/src/lib.rs`) writes this table when a guest client leaves or changes seats: the old seat goes back to neutral, beside its `GuestInputs` record and the participant's leave request, so a departed guest's last frame does not drive the seat on. It runs on the host only, outside a room replay, and writes only the seat it retires."
        "Two exclusive stages joined 2026-11-18/19: `publish_sampled_local_inputs` "
        "(scripted and autoplay input sampled at the tick boundary, before capture) "
        "sets the row of a seat its source owns, and a predicting guest's "
        "`predict_own_tick` blanks the devices' seat when it drives the seat the host "
        "gave it. Each writes a seat no other stage of its composition drives (read "
        "2026-11-20)."
        " ⭐ 2026-11-28: `portal_seat.rs` no longer writes it."
    ),
    "MainScheduleOrder": (
        "TWO PLUGINS EDIT A LIST AT BUILD TIME, AND EACH EDIT PRESERVES THE "
        "OTHER'S. The render crate's `UiFontsPlugin` inserts one schedule, "
        "`ShelterFontSources`, directly after `PostUpdate`, through Bevy's own "
        "insert-after method. The dev-tools crate's `install_frame_phase_marks` "
        "(only when the census env var is set) reads the labels the order holds "
        "and writes them back with a mark before each one. It does not rebuild "
        "from a fixed list, and Bevy's insert finds `PostUpdate` in an "
        "interleaved list. So the "
        "inserted schedule runs between `PostUpdate` and `Last` in either "
        "install order, which is all the shelter needs. The only difference is "
        "reporting: installed after the marks, its time is billed to the "
        "`PostUpdate` phase instead of a phase of its own. MEASURED 2026-10-11: "
        "`a_schedule_another_plugin_inserted_keeps_its_place_in_either_install_order` "
        "in runtime_census.rs runs both orders. Neither writer runs after "
        "startup, and the resource is not rollback state."
        "⭐ 2026-11-10: a third build-time edit, in a tool. "
        "`frame_wait::install` (`ambition_app_tools` support) puts `BeforeMain` "
        "first and `AfterMain` last, inserting and appending without moving the "
        "other plugins' schedules."
    ),
    "AudioPlaybackConditions": (
        "DISJOINT FIELDS. `publish_audio_readiness` "
        "(`ambition_platformer2d_audio/src/plugin.rs`) writes "
        "`initial_presentation_ready` and `music_context_required`; "
        "`apply_android_suspend_to_audio` (the Android host) writes "
        "`device_suspended` and pauses or resumes the instances. Neither writes "
        "the other's field, so the struct is three facts with two owners, not "
        "one fact with two. MEASURED 2026-11-10 from `write_sites`."
    ),
    "EditableAbilitySet": (
        "ONE EDITOR PLUS THE SESSION EDGE. The developer menu "
        "(`SystemMenuParams` in `menu/kaleidoscope_app.rs`) edits the set when "
        "a person toggles an ability; `reset_editable_abilities_on_activation` "
        "(`ambition_dev_tools`) returns it to its default when a session "
        "activates. The reset happens at the edge, before any edit of the new "
        "session, so the two never write one frame's value. MEASURED 2026-11-10 "
        "from `write_sites`."
    ),
    "LocalSeatClaims": (
        "A KEYED REGISTRY, ONE FILLER AND ONE TAKER. `claim_local_seats` "
        "(`ambition_input/src/local_seats.rs`) claims a controller for a "
        "participant when it joins; the menu's `request_leave` "
        "(`SystemMenuParams`, LOCAL-PLAY-MODES slice 3) releases the leaving "
        "participant's claim, so the pad can join again. Each acts on the "
        "participant it is about; nothing else adds or removes a claim. "
        "MEASURED 2026-11-10 from `write_sites`."
    ),
    "PlayerGlowCatalog": (
        "COMPOSITION PLUS A CAPTURE TOOL. `register` "
        "(`ambition_platformer2d_provider/src/authoring.rs`) fills the catalog "
        "when a route is composed; the only other writer is `force_player_glow` "
        "in the `capture_scene` binary, a capture tool's option that sets the "
        "active route's glow for a picture. No shipped game runs it. MEASURED "
        "2026-11-10 from `write_sites`."
    ),
    "PromisedRoomPlans": (
        "ONE CRATE'S HOST STATE, STAGES OF ONE LIFECYCLE. `pub(crate)` in "
        "`ambition_platformer2d_rollback_ggrs`: `decide_this_peers_verdict` "
        "(`lifecycle_commit.rs`) retains the plan a verdict authorised, "
        "`publish_local_inputs` (`session.rs`) records the frame a verdict was "
        "advertised for, and `collect_after_save` / `collect_without_snapshots` "
        "(`room_promises.rs`) drop the plans below the saved floor; "
        "`session.rs` also inserts it empty when a session starts. Retain, "
        "advertise, collect: no two stages write the same plan's fact. MEASURED "
        "2026-11-10 from `write_sites`."
    ),
    "SfxLoopPlayback": (
        "A PLAYER AND ITS MIXER. `audio_play_sfx_loops` (`sfx_loops.rs`) "
        "starts, holds and fades the loops; `update_sfx_attenuation` "
        "(`spatial.rs`) updates each held and fading voice's attenuation each "
        "frame and drops a voice whose instance has ended. The mixer adds "
        "nothing and its removal is of a voice that is already over. MEASURED "
        "2026-11-10 from `write_sites`."
    ),
    "SfxOneShots": (
        "A PLAYER AND ITS MIXER, as `SfxLoopPlayback`. "
        "`audio_play_sfx_messages` (`bank_asset.rs`) starts each one-shot; "
        "`update_sfx_attenuation` (`spatial.rs`) keeps its attenuation current "
        "and drops it when its instance has ended. MEASURED 2026-11-10 from "
        "`write_sites`."
    ),
    "CardMeshes": (
        "CORRECT — ONE CACHE, TWO FILES OF ONE MODULE (2026-11-28). The card view's part meshes and materials (`ambition_render/src/rendering/card_view.rs`) are filled by the card build and labels (`card_view/labels.rs`) keyed by part and colour, pruned on a pass counter (`prune_card_cache`) and emptied when the card outputs retire (`retire_card_outputs`). A cache entry is a function of its key, so the order of the fills does not change what is drawn."
    ),
    "CardViewSettings": (
        "CORRECT — USER CHOICES FROM TWO DEVELOPER INPUTS (2026-11-28). `cli.rs` inserts the game's default and its keyboard shortcut (`card_view_shortcuts`) steps the mode; the dev renderer panel (`game/ambition_app/src/dev/renderer_panel.rs`) sets the mode from its selector. Each writes what a person just chose; the last choice wins, which is the meaning of a setting."
    ),
    "LocalMenuPauseVotes": (
        "CORRECT — TWO PUBLISHERS GATED APART (2026-11-28). The shell's `aggregate_shell_menu_pause` (`ambition_game_shell/src/pause_menu.rs`) publishes only while `ShellPauseMenuSuppressed` is false, and the Ambition app sets that flag to `in_base_mode` (`sync_shell_pause_suppression`, `shell_host.rs`); the app's `aggregate_menu_pause` (`menu/lifecycle.rs`, installed by `kaleidoscope_app.rs`) runs only `in_base_mode`. `publish` replaces the whole vote, so at most one of them speaks in a mode."
    ),
    "MusicPlayback": (
        "CORRECT — A QUEUE AND ITS RUNNER (2026-11-28). `MusicPlaybackCommands` (`ambition_audio/src/music/commands.rs`) submits choices to the common occurrence owner; `advance_music_playback` (`music/playback.rs`) admits them on the output's clock and runs the groups. The two ends of one queue, like `ExtensionOutbox`."
    ),
    "PresentedViewFrames": (
        "CORRECT — ONE SAMPLER AND ONE TOOL PIN AFTER IT (2026-11-28), the shape of `PortalCameraContinuityHostView`. `present_view_frames` (`ambition_render/src/rendering/camera.rs`) rebuilds it every run; capture_scene pins the frames of a capture. The capture binary is a tool; no shipped app has the second writer."
    ),
}

#: `{session world component: production writer files}`, MEASURED 2026-09-17.
#:
#: ⛔⛤ **A SECOND POPULATION, BECAUSE A10 MOVED SESSION STATE OUT OF RESOURCES
#: AND THE INSTRUMENT DID NOT FOLLOW.** These are components on the session root,
#: reached through `SessionWorldMut<T>`, and none of them carries
#: `#[derive(Resource)]` — so the resource census above is silent about them by
#: construction. Four have more than one production writer and one has EIGHT.
#:
#: ⚠ It is ratcheted SEPARATELY rather than folded in, because the question is
#: not the same one: a session world component's lifetime is the SESSION's, so
#: two writers is a claim about one session's state and not about the App's. The
#: discriminator this census leads with — which writers can move the value away
#: from its resting state — still applies; what changes is that a session
#: boundary reclaims the whole thing, so a stale write cannot outlive it.
#: ⛔ SAME SHAPE, SAME GAP, SAME FIX as [`BASELINE`] above: this was
#: `dict[str, int]` and a same-cardinality writer swap on
#: `EncounterMusicRequest` left the guard green. The file set is the owner.
SESSION_WORLD_BASELINE: dict[str, tuple[str, ...]] = {
    "GameplayElapsed": (
        "crates/ambition_hosted_world/src/room_rollback.rs",
        "crates/ambition_platformer2d_shared_tangle/src/lifecycle/session_time.rs",
    ),
    # The facts a death goes back to (DIALOGUE-CHECKPOINT 1, 2026-11-13). In a
    # session only `fact_horizon.rs` writes it (a checkpoint commit, the save a
    # session applies); a New Game (`reset/mod.rs`) puts the fresh run's facts
    # in, so a death after it does not go back to the old run's checkpoint.
    "FactsBaseline": (
        "crates/ambition_platformer2d_session/src/fact_horizon.rs",
        "crates/ambition_platformer2d_session/src/reset/mod.rs",
    ),
    "WorldTimeSchedule": (
        "crates/ambition_breakables/src/returns.rs",
        "crates/ambition_platformer2d_items/src/regrowth.rs",
        "crates/ambition_platformer2d_runtime/src/world_schedule.rs",
        "crates/ambition_world_returns/src/lib.rs",
        "crates/ambition_world_returns/src/lifecycle.rs",
    ),
    "AbandonedCheckpointOperation": (
        "crates/ambition_platformer2d_session/src/checkpoint.rs",
        "crates/ambition_platformer2d_runtime/src/room_transition/loading.rs",
    ),
    "EncounterMusicRequest": (
        "crates/ambition_boss_encounter/src/encounter_script.rs",
        "crates/ambition_boss_encounter/src/music.rs",
        "crates/ambition_encounter_features/src/music.rs",
        "crates/ambition_platformer2d_session/src/reset/mod.rs",
        # The theme of the cosmic form: a claim of the priority tier, as her
        # death and her flag make (2026-10-11).
        "game/ambition_demo_mary_o/src/cosmic.rs",
        "game/ambition_demo_mary_o/src/death.rs",
        "game/ambition_demo_mary_o/src/flag.rs",
        "game/ambition_demo_mary_o/src/star.rs",
    ),
    "RoomTransitionCooldown": (
        "crates/ambition_platformer2d_actor/src/control/input_systems.rs",
        "crates/ambition_platformer2d_runtime/src/room_transition/commit.rs",
        "crates/ambition_platformer2d_runtime/src/sandbox_reset.rs",
        "game/ambition_app/src/app/dev_runtime.rs",
    ),
    "SwitchActivationQueue": (
        "crates/ambition_platformer2d_interaction/src/switches.rs",
        "crates/ambition_platformer2d_runtime/src/effect_bus.rs",
    ),
    "CustodyBaseline": (
        "crates/ambition_platformer2d_session/src/durable_horizon.rs",
        "crates/ambition_platformer2d_shared_tangle/src/lifecycle/custody_horizon.rs",
        "crates/ambition_platformer2d_shared_tangle/src/lifecycle/horizon.rs",
    ),
    "MintedItemBaseline": (
        "crates/ambition_platformer2d_items/src/persist.rs",
        "crates/ambition_platformer2d_items/src/pickup/minted_horizon.rs",
        "crates/ambition_platformer2d_session/src/durable_horizon.rs",
    ),
    "OccurrenceBaseline": (
        "crates/ambition_platformer2d_session/src/durable_horizon.rs",
        "crates/ambition_platformer2d_shared_tangle/src/lifecycle/continuity.rs",
        "crates/ambition_platformer2d_shared_tangle/src/lifecycle/horizon.rs",
    ),
    "OwnedItemsBaseline": (
        "crates/ambition_platformer2d_items/src/persist.rs",
        "crates/ambition_platformer2d_items/src/pickup/minted_horizon.rs",
    ),
}

#: ⛤ **IT WAS FOUR TYPES AND EIGHT WRITERS ON 2026-09-17; IT IS TWO AND TEN.**
#: `RoomGeometry` and `RoomSet` left because their second writer was never a
#: writer: the New Game processor (deleted 2026-09-29) bound both without `mut` — one an
#: explicit *"A GUARD, NOT A WRITE TARGET"*, the other reading `.start` and
#: passing `&room_set` on — and `handle_ldtk_hot_reload` did the same for
#: geometry. All three now ask for `SessionWorldRef`, which is the identical
#: `Single<_, With<SessionRoot>>` refusal without the exclusive borrow.
#: `EncounterMusicRequest` went 8 -> 9 the same day, in the opposite direction:
#: the census learned `session_world_component_mut::<T>(world)` and found the
#: session reset writing it that way.
#: ⚠ `RoomGeometry` LEFT THIS POPULATION ON 2026-09-29 AND ITS TWO WRITERS DID
#: NOT. OW1 cut 3 moved it off the session root onto each live room's own root
#: (`RoomInstanceRoot`), which is not a session-world component, so this census
#: does not see it. The writers are the same pair, adjudicated then as CORRECT:
#: the room publication (`apply_world_replacement`, which writes the root of the
#: live room it replaces) and `SimHarness::add_block`, a setup road that rebases
#: after it writes. ⇒ ONE type is left in this population, `EncounterMusicRequest`.
#: 2026-10-08: C03 moved `RoomTransitionCooldown` onto the root, and the scan
#: learned that the alias takes two lifetimes, which made a ninth
#: `EncounterMusicRequest` writer visible (the audio context reset).

#: ⭐⛤ **VERDICTS FOR THE OTHER POPULATION, which had a ratchet and no way to
#: record an answer until 2026-09-18.** Same rule as [`ADJUDICATED`] and a
#: different lifetime: a session boundary reclaims these, so "two writers" is a
#: question about one session's state rather than about the App's.
SESSION_WORLD_ADJUDICATED: dict[str, str] = {
    "GameplayElapsed": (
        "CORRECT -- ONE ADVANCER PLUS A REWIND OF IT (SIMULATION-ISLANDS, "
        "2026-11-14). `session_time.rs` advances the session's elapsed seconds "
        "each tick. The hosted world's room rollback host (`room_rollback.rs`) "
        "puts the value it saved at a tick's start back when it rewinds a "
        "guest's room to that tick, with the rest of the shared clock, and the "
        "replay advances it again through the same advancer. Nothing else "
        "writes it, and the host's rewind runs only between ticks."
    ),
    "FactsBaseline": (
        "CORRECT — ONE IN-SESSION OWNER PLUS THE NEW-GAME WIPE (DIALOGUE-CHECKPOINT 1, "
        "2026-11-13). In a session only `fact_horizon.rs` adopts it: at a checkpoint "
        "commit and from the save a session applies. `reset/mod.rs` adopts the fresh "
        "run's facts on a New Game, the same moment it wipes the save, so a death "
        "after it goes back to the new run. ⇒ Nothing here is two owners of one fact."
    ),
    "WorldTimeSchedule": (
        "CORRECT -- Breakables mirror respawn timers; pickups mirror regrowth "
        "timers. Both use the ledger's `record` and `forget` operations with the "
        "authored room and placement key. The returns owner applies admitted "
        "replay and checkpoint horizon transitions. Runtime keeps these "
        "operations in their existing interaction and restore slots. The ledger "
        "is rollback state; its records carry deadlines and participant owners."
        " ⭐ 2026-11-10 (ISL-2d): the fourth file is the room-write retractor "
        "`ambition_platformer2d_runtime/src/world_schedule.rs` registers. It "
        "calls `retract_room`, which puts back what the two mirrors' "
        "`record_from`/`forget_from` replaced from a live room after the saved "
        "tick, newest first: the undo of those writers, not a new source of "
        "deadlines."
        " ⭐ 2026-12-01 (OW5): the fifth file is the ledger's own "
        "`transfer_live_returns` (`ambition_world_returns/src/lib.rs`), which the "
        "publication commit runs at an accepted room retirement. It moves an "
        "EXISTING record's deadline to the session clock plus the live timer "
        "it is about to lose, keeping the owners and logging the write for its "
        "room. It never creates a record: the hand-off of one occurrence's "
        "live authority to its dormant deadline, not a second source."
    ),
    "OccurrenceBaseline": (
        "CORRECT -- ONE WRITER PER LIFECYCLE EVENT, ON THE SESSION ROOT SINCE C03 "
        "(2026-10-08). It was a multi-writer RESOURCE adjudicated as four "
        "disjoint transitions; the fourth, the session-edge reset, is deleted "
        "with the move, because a new session's root is born with the empty "
        "checkpoint. CAPTURE is `capture_occurrence_baseline` on "
        "`CheckpointCommitted` (`continuity.rs`); NEW GAME is "
        "`adopt_pinned_lifecycle_baselines` (`horizon.rs`), only in the commit's "
        "`CheckpointDomainApply` with `FreshRunRestore` installed; LOAD is "
        "`adopt_the_ledger` on the live session and "
        "`CandidateCheckpointBaselines::adopt_onto` on a candidate's root after "
        "its promotion (`durable_horizon.rs`). No writer can fire on another's "
        "event. The `Update` placement of the load road is Q135's question, not "
        "this verdict's."
    ),
    "CustodyBaseline": (
        "CORRECT -- THE SAME TRANSITIONS AS `OccurrenceBaseline`, WITH ITS OWN "
        "CAPTURER, ON THE SESSION ROOT SINCE C03 (2026-10-08). "
        "`capture_custody_baseline` (`custody_horizon.rs`) on "
        "`CheckpointCommitted`; `adopt_pinned_lifecycle_baselines` on New Game; "
        "`adopt_the_ledger` / `CandidateCheckpointBaselines::adopt_onto` on a "
        "load. One reducer per mechanical domain: the lifecycle layer adopts "
        "these two, the item domain its own two."
    ),
    "MintedItemBaseline": (
        "CORRECT -- THE ITEM DOMAIN'S COPY OF THE SAME TRANSITIONS, ON THE "
        "SESSION ROOT SINCE C03 (2026-10-08). `capture_minted_item_baseline` on "
        "`CheckpointCommitted`; `start_the_item_domain_fresh` on New Game; "
        "`restore_inventory_from_save` (`items/persist.rs`) and "
        "`CandidateCheckpointBaselines::adopt_onto` on a load. The domain adopts "
        "both item baselines in one function on purpose: `OwnedItemsBaseline` "
        "once missed durable adoption while it joined capture, restore and "
        "rollback."
    ),
    "OwnedItemsBaseline": (
        "CORRECT -- THREE WRITERS, THREE EVENTS, ON THE SESSION ROOT SINCE C03 "
        "(2026-10-08). `capture_owned_items_baseline` on `CheckpointCommitted`, "
        "`restore_inventory_from_save` on the load road, "
        "`start_the_item_domain_fresh` on the New Game commit. The session-edge "
        "reset added 2026-10-04 (a session that followed another held the old "
        "session's baseline at tick 0 while a fresh host held zeros) is deleted: "
        "the new root is born with the default, which is what the reset wrote. "
        "The checksum asymmetry with `OwnedItems` is Q129's, decided 2026-10-03."
    ),
    "AbandonedCheckpointOperation": (
        "CORRECT -- A PRODUCER AND THE EXECUTOR THAT SPENDS IT, ON THE SESSION "
        "ROOT SINCE C03 (2026-10-07). It was a multi-writer RESOURCE adjudicated "
        "as `a producer and a session-boundary reset`; the reset is deleted with "
        "the move, because a new session's root is born with the default. "
        "`abandon_failed_checkpoint_restore_system` "
        "(`room_transition/loading.rs`) takes the key off a failed load and "
        "notes it here from `Update`; `terminalize_abandoned_checkpoint_restore` "
        "(`session/checkpoint.rs`), run by the commit executor on a frame no "
        "rewind can reach, clears it when the note is stale or spent. The note is "
        "VALUE-COMPLETE (key, admitted frame, the accepted operation's checksum), "
        "so a note about an operation this timeline never admitted is discarded "
        "instead of spent. Deliberately not rollback state; see the waiver in "
        "`rollback_coverage.rs`."
    ),
    "EncounterMusicRequest": (
        "CORRECT — EIGHT WRITERS (the cut-rope retry claim left on 2026-12-01: "
        "the canonical boss attempt owns that entrance; the audio context reset "
        "left on 2026-11-28: "
        "it clears the radio, narrative and sfx requests and no longer touches "
        "this component; the boss and arena writers moved into each crate's "
        "`music.rs`), A TWO-TIER PROTOCOL, AND THE PRIORITY TIER IS "
        "OWNER-CHECKED BY THE COMPILER SINCE 2026-09-18. The component is built "
        "for many writers on purpose: the priority tier holds one candidate per "
        "source (a focused fight's claim, with the tick it began; since "
        "2026-10-05, review P6), and `base_track` is the wave/arena tier "
        "rewritten EVERY FRAME including `None`. "
        "`desired_track()` ranks "
        "priority above base, so the per-frame `None` cannot silence a boss.\n"
        "    MEASURED with comments stripped, which matters because the naive "
        "grep reads a comment MENTIONING `priority_track` as a write: SIX of the "
        "nine files call `claim_priority`/`release_priority` and touch no field "
        "at all (`ambition_boss_encounter/src/{encounter_script,systems}.rs`, "
        "`game/ambition_content/src/bosses/cut_rope/mod.rs`, and "
        "`game/ambition_demo_mary_o/src/{death,flag,star}.rs`); ONE writes only "
        "`base_track` (`ambition_encounter_features/src/systems.rs`); ONE "
        "wrote only a last-applied track mirror (`actor_monolith/src/music/intent.rs`), "
        "deleted with its field 2026-09-24 (AP12/W021): a presentation adapter's "
        "mirror inside gameplay state, and nothing read it; and ONE is "
        "the session reset clearing it at a boundary "
        "(`actor_monolith/src/session/reset/mod.rs`); and ONE is the audio "
        "context reset, which replaces the whole component with its default when "
        "the audio owner changes (`reset_audio_request_state_on_context_change`, "
        "`actor_monolith/src/audio/plugin.rs`; seen 2026-10-08, when the scan "
        "learned the alias's two lifetimes). ⇒ Nobody wrote the "
        "priority tier's fields directly. A perfect separation, "
        "held entirely by convention over `pub` fields.\n"
        "    ⛤ SO THE FIELDS ARE PRIVATE NOW. The tier can only be reached "
        "through `claim_priority` (each source's own candidate; the one that "
        "began latest plays, and the order of the claims does not choose) and "
        "`release_priority` (which no-ops unless the caller still owns it — *\"a "
        "source with nothing to say says nothing, rather than silencing whoever "
        "does\"*). `claim_base` carries the base tier. Since 2026-10-02 "
        "both tiers are kept per live room, and each writer names its room. "
        "Poison-verified: assigning the priority tier from the base-tier writer "
        "fails with `error[E0616]`. The module doc had already recorded shipping "
        "the un-owned clear once; the discipline was universal and nothing kept "
        "it that way."
    ),
    "RoomTransitionCooldown": (
        "CORRECT — ONE TICKER, TWO ARMERS, ONE CLEAR, ON THE SESSION ROOT SINCE "
        "C03 (2026-10-08). One countdown per seat (`remaining`, "
        "`shared_tangle/src/safe_position.rs`), and each writer owns one EVENT in "
        "its life rather than one value. The ticker: "
        "`tick_room_transition_cooldown` (`actor_monolith/src/control/input_systems.rs`) "
        "counts every seat down and does nothing else. Two ARMERS: "
        "`RoomClock::sim_state` in `runtime/src/room_transition/commit.rs` holds "
        "the crossing seat after a crossing, and `reload_ldtk_world_from_disk` "
        "(`game/ambition_app/src/app/dev_runtime.rs`) holds seat 0 for `0.10` after "
        "a dev hot-reload. One CLEAR: `return_the_replay_subject_to_spawn` "
        "(`runtime/src/sandbox_reset.rs`) releases the subject's seat. The "
        "session-edge reset is deleted with the move: a new root is born with "
        "every seat free. ⇒ An armer and a clear cannot disagree about a value; "
        "the countdown's only invariant is that it reaches zero."
    ),
    "SwitchActivationQueue": (
        "CORRECT — ONE PRODUCER, ONE CONSUMER, AND IT IS A CROSS-TICK CHANNEL BY "
        "CONSTRUCTION. `apply_switch_effects` (`features/ecs/effect_bus.rs`) "
        "PUSHES, inside `Platformer2dSimulationPhase::GameplayEffects`; "
        "`drain_switch_activations` (`ambition_platformer2d_interaction/src/switches.rs`) "
        "`std::mem::take`s the whole queue, `.in_set(SwitchActivationDrained)`; the "
        "session-edge clear is deleted: since C03 (2026-10-08) the queue is a "
        "component of the session root, and a new root is born empty. One "
        "pusher, one taker.\n"
        "    ⚠ `SwitchActivationDrained` is never `configure_sets`'d into any "
        "phase, so *\"nothing orders the drain against the producer\"* is literally "
        "true — and I first wrote that down as *\"executor order, stable per build "
        "and arbitrary\"*, which is WRONG and is the correction worth keeping. The "
        "drain's position is pinned by its CONSUMERS: `drive_wave_encounters` is "
        "`.in_set(EncounterSimulation).after(SwitchActivationDrained)`, and the "
        "phase chain is `... EncounterSimulation -> Cutscene -> GameplayEffects -> "
        "Progression`. ⇒ The drain must precede a system two phases BEFORE the "
        "producer, so an activation is always resolved on the FOLLOWING tick. "
        "Deterministic, peer-stable, and forced.\n"
        "    ⛔ AND THE OBVIOUS REPAIR IS A SCHEDULE CYCLE. Adding "
        "`.after(apply_switch_effects)` would put the drain after "
        "`GameplayEffects` and before `drive_wave_encounters` in "
        "`EncounterSimulation`, which is earlier in the same frame. The one-tick "
        "delay is the price of the phase order, not a missing edge.\n"
        "    ⭐ MEASURED AND PINNED: "
        "`a_switch_activation_is_drained_on_the_tick_after_it_was_pushed` "
        "(`game/ambition_app/tests/symmetry_attunement.rs`) reads "
        "`(queued, resolved) == (1, 0)` one step after a real `SwitchActivated` "
        "through the shipped composition, and `(0, 1)` the step after — so the "
        "delay is a DELAY and not a loss. ⚠ This is NOT the old ordering gap of "
        "two writers of the SAVE's switch family (`drain_switch_activations` vs "
        "the falling-sand room's spout copy): `DUP-SWITCH-STATE` deleted that "
        "second writer on 2026-09-23, and the room's code is gone (2026-10-11)."
    ),
}


#: ⛔ Its own floor, for its own reason: this population is small enough that a
#: broken scan and a clean tree look identical. Eight types carry the accessor
#: today; a reading below four is the instrument, not the tree.
MIN_SESSION_WORLD_TYPES = 4

#: The session-scope reset, which is ONE road and a known one.
#:
#: ⭐ **NAMING IT IS NOT WAIVING IT.** `SessionScopedResources::reset` replaces
#: every session-scoped resource with its default at a session boundary, from one
#: function, so it appears in this census as a writer of thirty of the 121 —
#: MEASURED 2026-09-17 — and thirteen of those are written from exactly one OTHER
#: FILE. ⛔ That is not "would be single-writer without it", which is what this
#: comment said until 2026-09-18 and is false for two of the thirteen:
#: `ActiveCutscene` has two writing systems in that other file and
#: `ProjectileSeqCounter` three. The green line was corrected and this paragraph
#: kept the wrong phrasing, twenty lines above the note explaining it. The
#: thirteen are
#: (`ActiveCutscene`, `ControlledSubject`, `EncounterView` (now `RoomZoomRequests`),
#: `GameplayElapsed`, `LastCutsceneRoom`, `LastQuestRoom`, `LiveMatchTicks`,
#: `ProjectileSeqCounter`, `SaveRestored`, `SessionMatchOrdinal`,
#: `StocksMatchSettled`, `SuddenDeathEntered`) — `LastCutsceneRoom` and `LastQuestRoom`
#: left it on 2026-10-07 when C03 made them components of the session root. ⇒ Whether that MEMBERSHIP is right
#: is a live question with its own owner —
#: `check_session_owner_census_matches_source.py` ratchets the member list
#: against the source — so a verdict here should name this road and point at that
#: guard rather than re-argue it. What it must NOT do is treat the road as
#: absolution: a resource written by the reset AND by two in-session systems has
#: a question the reset says nothing about.
SESSION_SCOPE_RESET = (
    "crates/ambition_platformer2d_session/src/teardown.rs"
)

#: ⭐⛤ **THE VERDICTS THAT SAY "ONE IN-SESSION OWNER", AS A CHECKED FACT RATHER
#: THAN A SENTENCE.** Each entry is `type -> the one production function that
#: writes it inside a session`; the other writer file must be
#: [`SESSION_SCOPE_RESET`]. [`main`] verifies both halves against
#: `census.write_sites`, so a second writing system arriving in that file reddens
#: the guard instead of quietly falsifying a paragraph.
#:
#: ⛔ WHY THIS IS NOT DECORATION. The green line's *"N are written from exactly
#: one OTHER file"* is FILE-granular, and two of the thirteen it counted on
#: 2026-09-18 had more than one writing function in that file — `ActiveCutscene`
#: two and `ProjectileSeqCounter` three. Those two carry their own verdicts,
#: argued per system, and are deliberately NOT in this table: it is for the ones
#: whose *"one owner"* claim is mechanical.
SOLE_IN_SESSION_OWNER: dict[str, str] = {
    "LiveMatchTicks": "count_the_live_match_ticks",
    "SaveRestored": "complete_durable_restore",
    "SessionMatchOrdinal": "activate_the_prepared_match",
    "StocksMatchSettled": "decide_stocks_match",
    "SuddenDeathEntered": "decide_stocks_match",
}


#: ⛔⛤ ONE NAME, TWO TYPES — a row this census CANNOT read correctly by
#: construction, because it is keyed on the type's NAME. Two `struct`/`enum`
#: declarations sharing a spelling are two types unless one is reachable from
#: the other's writer — a `struct` declared INSIDE a function is local to it, a
#: private `struct` declared at module scope inside its OWN `[[bin]]` crate is
#: unreachable for the same reason, and both are the same claim: EACH writer
#: file declares its OWN copy rather than importing one shared item. ⇒ The
#: verdict says so, and this table makes the claim checkable per writer file.
NAME_COLLISION_NOT_ONE_TYPE: dict[str, tuple[str, ...]] = {
    "FixedStepsTaken": (
        "game/ambition_app/src/app/cli.rs",
        "game/ambition_app/src/headless.rs",
    ),
    "Warmup": (
        "game/ambition_demo_mary_o_app/src/bin/capture_mary_o.rs",
        "game/ambition_demo_sanic_app/src/bin/capture_sanic.rs",
        "game/ambition_demo_twintrack_app/src/bin/capture_twintrack.rs",
    ),
}

#: ⛔ ANTI-VACUITY for [`name_collision_shortfalls`]'s tree-wide scan. MEASURED
#: 2026-09-18: 3,754 `struct`/`enum` declarations across the same
#: `census.production_files()` population `MIN_FILES` already floors. A scan
#: that silently stopped matching declarations would report a clean tree, the
#: same failure `MIN_FILES`/`MIN_TYPES` exist to catch on the file/type side.
MIN_DECLARATIONS = 1500

#: `struct Name` / `enum Name`, ANY indentation. Indentation is reported as
#: DETAIL below (fn-local vs module-level), never as the filter — a rule that
#: only looked for one shape would have missed whichever case it did not name.
_TYPE_DECL = re.compile(
    r"^([ \t]*)(?:pub(?:\([^)]*\))?\s+)?(?:struct|enum)\s+(\w+)\b", re.MULTILINE
)


def name_collision_shortfalls(
    multi: dict[str, list[str]], files: list[str]
) -> list[str]:
    """Every way a [`NAME_COLLISION_NOT_ONE_TYPE`] claim can have stopped being
    true, PLUS every multi-writer type not in that table whose name is not
    proof of one type either.

    `files` is the caller's own population (`main()` passes
    `census.production_files()`, already floored by `MIN_FILES`) — this
    function does not re-derive it, so it has no `git` dependency of its own
    and runs the same against a caller's synthetic corpus.

    ⚠ WHAT THIS DELIBERATELY DOES NOT DO: see a macro-generated `struct`, or a
    declaration outside the given `files` — the same population the rest of
    this census already scans, not the wider tree. A consumer needing either
    of those is asking a different question.

    ⛔ A COLLISION FOUND FOR A TYPE WITH NO VERDICT IS AN ERROR, not a report:
    the name is not proof of one type, so every count and verdict keyed on it
    is suspect until a human reads which declaration each writer actually
    means — the same reason `phantom` in `main()` is fatal rather than printed
    and continued past.
    """
    problems: list[str] = []

    # ⭐ RE-VERIFY EACH TABLED ROW FIRST, exactly as before: per-file resolution
    # is anchored to THIS SCRIPT's own location, not to `files` or the caller's
    # cwd, so a claim about the repository stays a claim about the repository
    # no matter what corpus the unlisted-collision scan below is given.
    for ty, expected in sorted(NAME_COLLISION_NOT_ONE_TYPE.items()):
        if ty not in ADJUDICATED:
            problems.append(
                f"{ty} is recorded as a name collision but carries no verdict; "
                "the table and ADJUDICATED must agree."
            )
            continue
        writers = multi.get(ty)
        if writers is None:
            problems.append(
                f"{ty} is no longer written from more than one file, so the "
                "collision has no subject. Remove it here and in ADJUDICATED."
            )
            continue
        if sorted(writers) != sorted(expected):
            problems.append(
                f"{ty} is now written from {', '.join(sorted(writers))}, and the "
                f"claim names {', '.join(sorted(expected))}. A new writer file is "
                "a new question, not another copy of the same name."
            )
            continue
        for relative in expected:
            source = pathlib.Path(__file__).resolve().parents[2] / relative
            text = source.read_text(errors="replace") if source.exists() else ""
            # ANY indentation — fn-local (FixedStepsTaken) and module-level
            # private-per-crate (Warmup) are the same claim: THIS file declares
            # its own copy rather than importing one shared item.
            own = re.search(
                rf"^\s*(?:pub(?:\([^)]*\))?\s+)?(?:struct|enum)\s+{ty}\b",
                text,
                re.MULTILINE,
            )
            if not own:
                problems.append(
                    f"{ty} has no declaration of its own in {relative}, so the "
                    "writers may name ONE type after all — which would make "
                    "this row a real multi-writer question."
                )

    # ⭐ THE OTHER DIRECTION: a multi-writer type NOT in the table whose name
    # nonetheless matches more than one declaration somewhere in `files`. The
    # loop above re-verifies the rows already tabled; this is what finds a new
    # one. Gated on its own anti-vacuity floor so a broken regex reports a
    # broken regex rather than a clean tree.
    declared_in: dict[str, list[tuple[str, bool]]] = {}
    total_declarations = 0
    for f in files:
        text = census.strip_comments(
            pathlib.Path(f).read_text(encoding="utf-8", errors="replace")
        )
        for m in _TYPE_DECL.finditer(text):
            indent, ty = m.group(1), m.group(2)
            declared_in.setdefault(ty, []).append((f, bool(indent)))
            total_declarations += 1

    if total_declarations < MIN_DECLARATIONS:
        problems.append(
            f"only {total_declarations} struct/enum declaration(s) found across "
            f"{len(files)} file(s) (expected {MIN_DECLARATIONS}+); the "
            "unlisted-collision scan's regex is broken, not the tree, so it was "
            "skipped rather than reporting a false clean."
        )
        return problems

    for ty in sorted(multi):
        if ty in NAME_COLLISION_NOT_ONE_TYPE:
            continue
        hits = declared_in.get(ty, [])
        if len(hits) > 1:
            where = ", ".join(
                f"{f} ({'fn-local' if indented else 'module-level'})"
                for f, indented in hits
            )
            problems.append(
                f"{ty} matches {len(hits)} struct/enum declarations in the "
                f"production tree ({where}) and is not recorded in "
                "NAME_COLLISION_NOT_ONE_TYPE — it may be two unrelated types "
                "sharing a name, the way FixedStepsTaken and Warmup were."
            )
    return problems


def sole_owner_shortfalls(
    multi: dict[str, list[str]], files: list[str]
) -> list[str]:
    """Every way a [`SOLE_IN_SESSION_OWNER`] claim can have stopped being true."""
    problems: list[str] = []
    for ty, owner in sorted(SOLE_IN_SESSION_OWNER.items()):
        if ty not in ADJUDICATED:
            problems.append(
                f"{ty} claims a sole in-session owner but carries no verdict; the "
                "table and ADJUDICATED must agree."
            )
            continue
        writers = multi.get(ty)
        if writers is None:
            problems.append(
                f"{ty} is no longer written from more than one file, so this claim "
                "has no subject. Remove it here and in ADJUDICATED."
            )
            continue
        if SESSION_SCOPE_RESET not in writers:
            problems.append(
                f"{ty} no longer includes `SessionScopedResources::reset` among its "
                f"writers ({', '.join(writers)}); the verdict's second half is gone."
            )
            continue
        others = [f for f in writers if f != SESSION_SCOPE_RESET]
        if len(others) != 1:
            problems.append(
                f"{ty} now has {len(others)} in-session writer FILE(s) "
                f"({', '.join(others)}), not one."
            )
            continue
        sites = census.write_sites(ty, others).get(others[0], [])
        if sorted(set(sites)) != [owner]:
            problems.append(
                f"{ty}'s in-session writes are in {sorted(set(sites))}, and the "
                f"verdict names `{owner}`. A second system reaching one owner's "
                "resource is exactly what this table exists to catch."
            )
    return problems


#: ⛔ ANTI-VACUITY. Every finding below is a set difference, and two empty sets
#: agree perfectly. These floors are an order of magnitude below the measured
#: 1,294 files / 329 types and far above the zero a broken scan produces.
MIN_FILES = 500
MIN_TYPES = 100

#: Turbofish rollback registrations — `rollback_resource_clone::<T>`,
#: `declare_rollback_derived_resource::<T>` and their siblings.
_ROLLBACK_TURBOFISH = re.compile(
    r"\b(?:rollback_[a-z_]+|declare_rollback_derived_[a-z_]+)"
    r"::<\s*(?:[A-Za-z0-9_]+::)*([A-Za-z_][A-Za-z0-9_]*)"
)


def rollback_registered_shortlist(multi: dict[str, list[str]]) -> tuple[int, list[str]]:
    """The multi-writer types that are also rollback-registered, and which lack a verdict.

    ⛔⛤ **THIS WAS A SENTENCE IN THE DOCSTRING AND IT WENT STALE FIVE TIMES ON
    2026-09-18 ALONE** — "21 of the 102", then 31, eight, seven, six, five, four,
    all while the intersection itself never moved. Every restatement was correct
    when written and wrong within the hour, because the number counts VERDICTS
    and verdicts are what this campaign spends. ⇒ A number that moves every time
    somebody does the work cannot live in prose. It is printed now.

    ⚠ A LOWER BOUND, and the bound is the parse: only the turbofish spelling is
    visible, which finds ~396 names where the registry holds 491 rows. A row
    registered through any non-turbofish form is invisible here.
    """
    names: set[str] = set()
    for path in census.rust_files(("crates", "game")):
        for match in _ROLLBACK_TURBOFISH.finditer(
            pathlib.Path(path).read_text(errors="replace")
        ):
            names.add(match.group(1))
    intersecting = set(multi) & names
    return len(intersecting), sorted(intersecting - set(ADJUDICATED))



def main() -> int:
    files = census.production_files()
    if len(files) < MIN_FILES:
        print(
            f"⛔⛔ only {len(files)} production Rust file(s) found (expected "
            f"{MIN_FILES}+). The corpus is broken, not clean."
        )
        return 1
    found = census.writers(files)
    if len(found) < MIN_TYPES:
        print(
            f"⛔⛔ only {len(found)} mutably-reached resource type(s) parsed (expected "
            f"{MIN_TYPES}+); that is a claim about the regex."
        )
        return 1
    multi = {t: sorted(fs) for t, fs in found.items() if len(fs) > 1}

    # ⛔⛤ THE VERDICTS MUST NAME LIVE SUBJECTS, AND THIS RULE USED TO LIVE IN
    # `scripts/tests/` ONLY — which `--maintenance` does not run. The debt line
    # below prints `len(multi) - len(ADJUDICATED)`, and that subtraction is a
    # claim: a verdict on a type that is not on the shortlist would understate
    # the unread half while looking like one more thing settled.
    phantom = sorted(set(ADJUDICATED) - set(multi))
    if phantom:
        print(
            "an adjudication names a type that is not a multi-writer resource "
            "today:\n"
        )
        for ty in phantom:
            where = len(found.get(ty, ())) or 0
            print(
                f"  {ty} is adjudicated but has {where} production writer file(s). "
                "Either the name is misspelled, or the duplication is gone and the "
                "verdict should go with it."
            )
        return 1

    # ⭐ A VERDICT THAT SAYS "ONE OWNER" IS CHECKED, NOT TRUSTED.
    shortfalls = sole_owner_shortfalls(multi, files)
    if shortfalls:
        print("a sole-in-session-owner verdict no longer describes the tree:\n")
        for problem in shortfalls:
            print(f"  {problem}")
        return 1

    # ⭐ AND A VERDICT THAT SAYS "THESE ARE NOT THE SAME TYPE" IS CHECKED TOO.
    collisions = name_collision_shortfalls(multi, files)
    if collisions:
        print("a name-collision verdict no longer describes the tree:\n")
        for problem in collisions:
            print(f"  {problem}")
        return 1

    # ⭐ THE SECOND POPULATION, RATCHETED ON ITS OWN TERMS.
    world_all = census.session_world_writers(files)
    if len(world_all) < MIN_SESSION_WORLD_TYPES:
        print(
            f"⛔⛔ only {len(world_all)} type(s) reached through "
            f"`SessionWorldMut<T>` (expected {MIN_SESSION_WORLD_TYPES}+); that is "
            "a claim about the regex, not about the tree."
        )
        return 1
    world = {t: sorted(fs) for t, fs in world_all.items() if len(fs) > 1}
    world_moves = []
    for ty in sorted(set(world) - set(SESSION_WORLD_BASELINE)):
        world_moves.append(
            f"  NEW multi-writer SESSION WORLD component: {ty} "
            f"({len(world[ty])} files)\n"
            + "\n".join(f"      {f}" for f in world[ty])
        )
    for ty in sorted(set(SESSION_WORLD_BASELINE) - set(world)):
        world_moves.append(
            f"  {ty} is no longer written from more than one file. Remove it "
            "from SESSION_WORLD_BASELINE in this commit."
        )
    for ty in sorted(t for t in world if t in SESSION_WORLD_BASELINE):
        recorded = SESSION_WORLD_BASELINE[ty]
        if len(world[ty]) != len(recorded):
            world_moves.append(
                f"  {ty} moved: {len(recorded)} -> {len(world[ty])} writer file(s)."
            )
        elif set(world[ty]) != set(recorded):
            gone = sorted(set(recorded) - set(world[ty]))
            new_files = sorted(set(world[ty]) - set(recorded))
            world_moves.append(
                f"  {ty} kept {len(world[ty])} writer file(s) and CHANGED WHICH ONES:\n"
                + "\n".join(f"      LEFT    {f}" for f in gone)
                + ("\n" if gone and new_files else "")
                + "\n".join(f"      ARRIVED {f}" for f in new_files)
            )
    # ⛔ THE SAME PHANTOM RULE AS THE RESOURCE SIDE, for the same reason: the debt
    # line below is a SUBTRACTION, and a verdict on a type that has since become
    # single-writer would understate the unread half while looking settled.
    for ty in sorted(set(SESSION_WORLD_ADJUDICATED) - set(world)):
        world_moves.append(
            f"  {ty} carries a SESSION_WORLD_ADJUDICATED verdict and is no longer "
            "a multi-writer session-world component. Remove the verdict — a "
            "repair is not an amnesty, and the debt count below depends on it."
        )
    if world_moves:
        print("the session-world component writer population moved:\n")
        for line in world_moves:
            print(line)
        print(
            "\n⇒ Same question, different lifetime: a session boundary reclaims "
            "these,\n  so ask what READS the fact WITHIN one session."
        )
        return 1

    arrived = sorted(set(multi) - set(BASELINE))
    left = sorted(set(BASELINE) - set(multi))
    grew = sorted(t for t in multi if t in BASELINE and len(multi[t]) > len(BASELINE[t]))
    shrank = sorted(t for t in multi if t in BASELINE and len(multi[t]) < len(BASELINE[t]))
    # ⛔⛤ THE SAME-CARDINALITY SWAP, which `grew`/`shrank` cannot see by
    # construction: one writer file replaced by another leaves the count exactly
    # where it was. Every verdict argues from the files it NAMES, so this is the
    # axis that rots citations silently.
    swapped = sorted(
        t
        for t in multi
        if t in BASELINE
        and len(multi[t]) == len(BASELINE[t])
        and set(multi[t]) != set(BASELINE[t])
    )

    if arrived or left or grew or shrank or swapped:
        print("the multi-writer resource population moved:\n")
        for ty in arrived:
            print(f"  NEW multi-writer authority: {ty} ({len(multi[ty])} files)")
            for f in multi[ty]:
                print(f"      {f}")
        for ty in grew:
            print(f"  {ty} gained a writer: {BASELINE[ty]} -> {len(multi[ty])}")
            for f in multi[ty]:
                print(f"      {f}")
        for ty in shrank:
            print(
                f"  {ty} lost a writer: {BASELINE[ty]} -> {len(multi[ty])}. Lower it "
                "in this commit."
            )
        for ty in left:
            print(
                f"  {ty} is no longer written from more than one file. Remove it from "
                "the baseline in this commit."
            )
        for ty in swapped:
            gone = sorted(set(BASELINE[ty]) - set(multi[ty]))
            new_files = sorted(set(multi[ty]) - set(BASELINE[ty]))
            print(
                f"  {ty} kept {len(multi[ty])} writer file(s) and CHANGED WHICH ONES. "
                "Its verdict argues from the files it names, so re-read it before "
                "moving the baseline:"
            )
            for f in gone:
                print(f"      LEFT    {f}")
            for f in new_files:
                print(f"      ARRIVED {f}")
        print(
            "\n⇒ A NEW ENTRY IS NOT AUTOMATICALLY A DEFECT — see the module "
            "docstring.\n"
            "  Ask what READS the fact and whether an ambiguity in it can reach a\n"
            "  decision; then delete one writer and run the test that should care.\n"
            "  Record the answer in ADJUDICATED, or fix the second authority."
        )
        return 1

    print(
        f"ok: {len(multi)} resources are written from more than one production file, "
        f"the same set and the same per-type counts as the 2026-09-17 baseline "
        f"({len(files)} files, {len(found)} mutably-reached resource types)"
    )
    # ⛔ THE DEBT IS PRINTED, NOT IMPLIED. A baseline whose unread half is
    # invisible is an amnesty, and this one is mostly unread. The subtraction is
    # sound because the phantom rule above has already refused any verdict whose
    # subject is not in `multi`.
    print(
        f"  adjudicated: {len(ADJUDICATED)} "
        f"({', '.join(sorted(ADJUDICATED))}); UNADJUDICATED: "
        f"{len(multi) - len(ADJUDICATED)}"
    )
    # ⭐ THE SHAPE THAT EXPLAINS A QUARTER OF THE POPULATION, PRINTED SO NOBODY
    # POISONS IT AGAIN. It is a signpost, not a waiver — see `SESSION_SCOPE_RESET`.
    reset_writers = sorted(t for t, fs in multi.items() if SESSION_SCOPE_RESET in fs)
    reset_only = sorted(t for t in reset_writers if len(multi[t]) == 2)
    print(
        f"  ⭐ {len(reset_writers)} of them include `SessionScopedResources::reset` "
        f"among their writers, and {len(reset_only)} are written from exactly one "
        "OTHER file. That road's member list is owned by "
        "`check_session_owner_census_matches_source.py`, not by a verdict here."
    )
    # ⛔⛤ THAT SECOND NUMBER USED TO READ "would be single-writer without it", AND
    # IT WAS FALSE FOR TWO OF THEM. This census is FILE-granular: `ActiveCutscene`
    # has two writing systems in one file and `ProjectileSeqCounter` has three, so
    # "one other file" is not "one other writer". Both are adjudicated above, per
    # SYSTEM, and the difference is what the verdicts had to argue about.
    print(
        "  ⚠ ONE OTHER FILE IS NOT ONE OTHER WRITER — this census is file-granular. "
        "Re-read the file per SYSTEM before writing a verdict that says \"one owner\"."
    )
    world_owed = sorted(set(world) - set(SESSION_WORLD_ADJUDICATED))
    print(
        f"  + {len(world)} session-world component(s) written from more than one "
        f"file, of {len(world_all)} reached mutably at all — a population the "
        "resource census is silent about by construction. "
        + (
            f"{len(SESSION_WORLD_ADJUDICATED)} adjudicated, UNADJUDICATED: "
            f"{', '.join(world_owed)}."
            if world_owed
            else f"All {len(SESSION_WORLD_ADJUDICATED)} carry a verdict."
        )
    )
    # ⭐ WHERE TO SPEND THE NEXT VERDICT, MEASURED ON EVERY RUN rather than
    # quoted. See `rollback_registered_shortlist` for why it stopped being prose.
    registered, owed = rollback_registered_shortlist(multi)
    print(
        f"  ⭐ {registered} of them are rollback-registered (turbofish parse, a "
        "LOWER BOUND), where a second writer is a DIVERGENCE rather than a "
        "design smell — which is why this is the queue and the count above is "
        "not. "
        + (
            f"{len(owed)} of those "
            + ("carries" if len(owed) == 1 else "carry")
            + f" no verdict: {', '.join(owed)}."
            if owed
            else "Every one of them carries a verdict, so this queue is SPENT. "
            "⚠ Not the same as clean: the parse is a lower bound, and a row "
            "registered through any non-turbofish form was never in it."
        )
    )
    print(
        "  ⚠ multi-writer is NOT a defect by count. This ratchets the population "
        "so a new one cannot land unnoticed."
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
