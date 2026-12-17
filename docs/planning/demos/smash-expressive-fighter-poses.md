# Smash Siblings: foundational fighter poses and expressive motion

**Status:** Base pose art and wiring are complete. Remaining visual work is selected in
[POSE-CONTINUITY](../queue.md#pose-continuity--one-visual-transition-path-after-the-completed-base-poses) (2026-10-31).
**Current shared customers:** Scout and campaign bodies in Ambition; fighters in Smash.
The original base-pose pass used Smash first. CLIP1–CLIP3 below are shared work.
**Scope:** Character art, presentation selection and prepared source-time
bindings. CLIP3 also corrects the source sample consumed by admitted physical
pose/geometry. Combat balance and AI policy remain with their own plans.
**Reference:** The Melee reconstruction at `/home/joncrall/code/melee`, not a requirement to copy Melee's animations or timings.

## Implementation status (2026-10-30)

**Phase 1 art: authored, published, and approved by Jon at game scale (2026-10-31).** Renderer `385dcf6`: `devtools/pose_core.py` (the shared rig, solver, keys and clip writer), `devtools/reaction_keys.py` (the twelve anchors), `devtools/reaction_review.py` (contact sheets, `--silhouette`, `--gif` previews in both facings) and `devtools/clip_alias_audit.py`. All twelve rows exist on all three Polygon fighters. `teeter` and `tech` no longer alias other rows, and no new row aliases another. The hit recoils end on their settled pose, because the animator holds a clip's last frame for the length of the hitstun. Sheet budget (MEASURED, previous bundle to this one), pointed: full 9.98 to 11.06 MB, half 3.81 to 4.22 MB, quarter 1.46 to 1.61 MB, potato 186 to 201 KB. The other two fighters grew by the same fraction. Renderer suite: **1610 passed, 0 failed** (MEASURED 2026-10-30; the one failure in the last full run was a peer's effect target added mid-run, listed since). This work fixed the 18 failures: clip counts for the new rows (`385dcf6`); the roster tests read `authored/sprites.yaml`, which found `ninja_morinu_vfx` unlisted and never published, now listed and published (`ca94a72`, `c72f90679`); the install audit claims the actor, rig and part companions the install copies (`446e878`); the bundle test asserts its stated intent (`446e878`); `door_swing.py` moves out of core (`446e878`); the rig editor's right-dock pages scroll so the Timeline can grow, and the oiler tests read views and faces (`dc8eaa0`); content draws composite through `blending_draw`, pixel-identical, with four measured raw exceptions, George Booul's draws that break his part replay (`9b057f8`); the blueprint door's leaf composites too, solid navy (`200afcd`).

**Phase 2 wiring: done for launch, prone, getup and tech, recoil, and run stop** (`611177e91`). The kernel publishes `BodyMotionFacts::{launched, prone_face_down, getup}`. `BodyCombat::struck_height` records where the hit resolver accepted a hit. `body_state_clip` routes all four families. `StopClock` is one stop rule for the player road and the actor road (the actor road had no stop rule before). `AMBITION_CLIP_TRACE=1` prints the requested chain and the row drawn. That encoding change used rollback schema v392.

Evidence from a traced CPU match (MEASURED: `smash_match_profile --character pointed_polygon --fighters 2 --ticks 2400`). Drawn: `launch_horizontal` 8, `launch_up` 6, `launch_down` 1, `prone_face_down` 6, `prone_face_up` 2, `hit_high` 4, `hit_mid` 2, `hit_air` 2, `getup` 5, `walk_stop` 3.

Evidence for every family, human and CPU seats (MEASURED: `app_it::smash_reaction_poses`, in the shipped composition). The test checks that each reaction row a body asks for is the row its animator draws, and prints each sequence (T tumbling, K knocked down, then the getup kind):

```text
human thrown up:      launch_up[T] -> launch_horizontal[T] -> tumble[T] -> prone_face_up[K] -> getup[Getup] -> Idle
human thrown back:    launch_horizontal[T] -> tumble[T] -> prone_face_up[K] -> getup[Getup] -> Idle
human thrown forward: launch_horizontal[T] -> tumble[T] -> prone_face_down[K] -> getup[Getup] -> Idle
human spiked:         launch_down[T] -> prone_face_down[K] -> getup[Getup] -> Idle
human tech:           tech[Tech]
human hit high / low: hit_high / hit_low
human run, stop:      Idle -> Walk -> Run, then Run -> Walk -> run_stop
human teeter:         Teeter, then Teeter -> Walk -> Run off the edge
cpu thrown up:        launch_up[T] -> tumble[T] -> air_down[T] -> tumble[T] -> tech[Tech] -> ...
cpu thrown back:      launch_horizontal[T] -> tumble[T] -> prone_face_up[K] -> getup_roll[GetupRoll] -> ...
cpu thrown forward:   launch_horizontal[T] -> tumble[T] -> tech_roll[TechRoll] -> ...
cpu spiked:           launch_down[T] -> prone_face_down[K] -> getup_roll[GetupRoll] -> ...
cpu hit low:          hit_low
```

The launches go through the launch gateway a hit uses, the run and the teeter use a real pad, and the CPU's techs are its own. The human's tech and the recoils write the state the kernel and the hit resolver write. In the up-launch, a second hit mid-flight launched the body again, which re-decided the direction. The test found one defect, now fixed: a run slows through a few Walk frames before it stops, so a run's stop drew `walk_stop`. `StopClock` now remembers a run it left less than `RUN_STOP_AFTER_RUN_SECS` before.

Old/new contact sheets at the full tier and at about gameplay scale (0.35): `reaction_review` with the fallback rows interleaved (`launch,launch_up,...,walk_stop,run_stop`). The weakest changes at gameplay scale are pugnacious's `run_stop` and `hit_low`.

**Second pass and close (2026-10-31).** A harder `run_stop` and `hit_low` on all three fighters, and the beast rears back to brake (renderer `4ac311e`, `4183e06`). Smash keeps drawing fighters between ticks (`interpolate_poses`). **Phase 1 and Phase 2 exit gates: met.** Next: Phase 3 continuity, and the backlog (getups matching the prone orientation, `teeter_start`, wall/ceiling tech routing and art review).

## Decision and outcome

**Author the missing base silhouettes first. Wire them into Smash Siblings second. Improve transitions and procedural motion third.** Do not make runtime rig publication, inverse kinematics at runtime, or animation blending prerequisites for new art.

A rough fighter with clear reactions should come before a fluid fighter that reuses the same generic reaction for every event. The first result can look rough. It must still show a visibly different body shape for a high hit, a low hit, an upward launch, a downward launch, a hard stop, and a floor tech.

**De-risk on one reference fighter before producing all 36 targets.** Author the first families on one fighter, publish them through the normal renderer, and view them at gameplay scale. A narrow smoke test that puts a new clip on screen is allowed. Extensive game wiring is not a prerequisite for completing the foundational art.

**Start with the three directional launch silhouettes on the reference fighter.** Their visual inputs already exist in the game. Then author the localized hit reactions. The complete twelve-anchor target remains the Phase 1 goal.

The goal is a reusable visual vocabulary. A small set of authored base poses can support more visual states than Melee's explicit motion-state enumeration through facing, phase, direction, severity, pose composition, and character-specific art. Do not create a separate gameplay state for each possible visual combination.

This is a focused design document, not a second execution queue. Keep the live work in `docs/planning/queue.md` and the Smash feature inventory in `docs/planning/demos/smash-parity-inventory.md`.

## Evidence from Melee

The Melee reconstruction defines 341 **common motion states** (`ftCo_MS_Count`), with IDs 0 through 340, in `src/melee/ft/kinds/ftCommon/forward.h:287-631`. A motion state is not the same thing as a unique rendered pose. The `ftData_MotionStateList` table in `src/melee/ft/ftmotionstates.c` links those states to animation and behavior callbacks.

The following distinctions are the useful reference for this art pass:

| Physical event | Melee states | What it tells us to depict |
| --- | --- | --- |
| Local hit | `DamageHi1/2/3`, `DamageN1/2/3`, `DamageLw1/2/3`, `DamageAir1/2/3` (`forward.h:364-375`) | The place and strength of a hit can change the body silhouette. |
| Launch | `DamageFlyHi`, `DamageFlyN`, `DamageFlyLw`, `DamageFlyTop`, `DamageFlyRoll` (`forward.h:376-380`) | A launch deserves its own base shapes, separate from a flinch. |
| Prone | `DownBound/Wait/Damage/Stand/Attack/...` for both `U` and `D` (`forward.h:472-487`) | Face-up and face-down ground states need different poses and exits. |
| Tech | `Passive`, `PassiveStandF/B`, `PassiveWall`, `PassiveWallJump`, `PassiveCeil` (`forward.h:488-493`) | A successful impact recovery should look unlike an ordinary getup. |
| Teeter | Play an entry, then a held teeter pose; interrupt on movement or fall. | `BodyMotionFacts::teetering` exists. Recheck the current pose clock before adding an entry timer or `teeter_start` art. |
| Ledge | `CliffCatch`, `CliffWait`, climbs, attacks, escapes, jumps (`forward.h:541-552`) | The first hand contact, the hang, and the exit should read separately. |

### How Melee selects a damage motion

`src/melee/ft/kinds/ftCommon/ftCo_Damage.c:61-74` defines `ftCo_803C5520[2][4][3]`, and `ftCo_Damage.c:318-362` indexes it as `[ground or air][knockback level][damaged hurtbox]`:

- **Region (Hi / N / Lw) is the hurtbox that was struck**, not a contact point.
- **Severity is the knockback level.** Levels 0–2 select `Damage*1/2/3`; level 3 selects `DamageFlyHi/N/Lw`, again by the struck hurtbox.
- **In the air, the ordinary rows ignore region.** Every hurtbox maps to `DamageAir1/2/3`. This supports a single airborne-hit silhouette.
- **Airborne launch selection is specialized.** `DamageFlyTop` and `DamageFlyRoll` are chosen by separate logic, not by this table.

Melee's precise animation parameters are not the target. The lesson is the deliberate vocabulary of physical events and the two axes (where it struck, how hard) behind ordinary hit reactions.

**Ambition's launch posing is a deliberate departure.** This plan chooses upward, horizontal and downward launch silhouettes from the **launch direction**, where Melee's `DamageFlyHi/N/Lw` follow the struck hurtbox. Direction is what a viewer reads in flight, and it is already available to presentation. It is a design choice, not a reproduction.

## Current art foundation

The three Polygon libraries are `fighting_polygon_v1`,
`fighting_brawler_v1` and `projectile_beast_v1`, under the renderer's
`data/motion/humanoid/`. Their character bindings select each rig's motion.
The October base-pose pass replaced selected shared sequences with distinct
launch, hit, prone, tech, teeter and stop art. Current source includes
`run_stop`; the old claims that teeter aliases look-up and tech aliases
walk-stop are superseded.

The old counts and duplicate-key census remain in Git history. They are not
a current missing-art list. The committed `clip_alias_audit` compares
keyed sequences; a distinct sequence still needs review at game scale.
CLIP1/CLIP2 checks whether the runtime selects and times the existing art
before a new source-art pass.

Use the renderer's current motion vocabulary and declared source authority.
SVG/rig geometry, procedural motion programs and prepared motion products
have different edit owners; [SA1](../engine/asset-authoring-and-prepared-media.md#sa1--editable-sources-and-disposable-sprite-projections)
owns that boundary. No new pose format is required.

### The existing pose generator

The Polygon fighters' attack rows are not hand-edited JSON. `tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/devtools/polygon_keys.py` generates them:

- **Poses in world terms.** Each pose is a `Key` in forward-relative world degrees, with eases (`out` for a cut, `gather` for a wind-up).
- **Per-rig solving.** Each fighter's own rig (`Body`) solves the poses into Motion IR deltas.
- **Planted feet.** It places the boots with two-bone IK (`authoring/skeleton.py::two_bone_ik`).
- **One run, three fighters.** `apply` writes all three from their own skeletons.

It also fits each attack to `SMASH_CLOCKS` and writes the attack swing specs, which reaction art must not depend on. See Phase 1, "Authoring path".

## Phase 1 - Author foundational silhouettes (first major deliverable)

**Finish and review the art before Phase 2 starts.** Author the first families on one reference fighter, smoke-test them in the published sheet, then complete the twelve anchors there, then bring the other two Polygon fighters to comparable silhouette coverage from their own rigs. Shared movement ideas are fine; copied transforms are not automatically good art.

### Authoring path

**Write a sibling reaction-pose generator** (for example `devtools/reaction_keys.py`) on the same foundation as `polygon_keys.py`:

- **Reuse** its world-space `Key`, `sample`, ease table, the `Body` rig solver, foot IK, and Motion IR clip writer.
- **Do not reuse** `SMASH_CLOCKS`, `active_frames`, or the swing-spec writer. Reaction art must not be coupled to attack timing or to hitbox generation.
- **Separate the shared part first.** `Body` currently takes an attack `clocks` name. Lift the rig/solver/writer half into a module both generators import, so neither generator carries the other's concerns.
- **Use the `out` ease for impacts and launches.** The `gather` ease is for wind-ups and would soften an impact.

The output stays SVG plus Motion IR JSON, published by the normal renderer. No handwritten spritesheet replacement is the authority.

### The minimum initial pack: 12 base pose anchors

These are **twelve art targets**, not necessarily twelve complete animations or exactly twelve files. A useful transition usually needs several keys around its main pose. Reuse the existing motion vocabulary and choose stable clip/pose names that its mappings can resolve.

| Order | Base silhouettes to author | Count | Evidence and art requirement |
| --- | --- | ---: | --- |
| 1 | Upward launch; horizontal launch; downward/meteor launch | 3 | `launch` and `meteor` share keyed transforms. Give each a distinct trunk angle and limb arrangement. A rotation of one whole generic pose is not sufficient. **Author these first, on the reference fighter.** |
| 2 | High-body hit; mid-body hit; low-body hit; airborne hit | 4 | `hit` is the generic fallback. Show a distinct point of recoil, stance, and center of mass for each region. Use controlled strength changes within each base (Melee's second axis is knockback level). |
| 3 | Face-up prone; face-down prone | 2 | `prone`/`knockdown` do not represent both ground orientations. Differentiate how the back, torso, head, and legs contact the floor. |
| 4 | Teeter hold | 1 | `teeter_start` exists, but `teeter` shares `idle_look_up`. Author a clear off-balance hold with one foot near the edge and counterbalancing upper-body parts. |
| 5 | Floor-tech brace | 1 | `tech` shares `walk_stop`. Show a deliberate catch of the landing force, not a generic standing recovery. |
| 6 | Run brake / hard stop | 1 | No `run_stop` clip in the audited Polygon libraries. Show momentum with planted foot, displaced hips, and trailing upper body. |
| **Total** | | **12** | Initial coverage target; add or merge anchors based on actual silhouette review. |

Use the vocabulary's target slots where practical: `hit_high`, `hit_mid`, `hit_low`, `hit_air`, `launch_up`, `launch_horizontal`, `launch_down`, `run_stop`, `tech`, and `teeter`. Keep old clip IDs available as fallbacks until the runtime routes to new clips. For prone orientation, use named face-up and face-down source poses even if the first published clip format keeps one shared `prone` fallback.

**Art requirements for every target:**

1. Start from the character's actual SVG rig and art proportions. Keep the character recognizable at ordinary Smash camera scale.
2. Make the main silhouette visibly different from the current fallback. Judge it in a flat silhouette view before judging facial detail or effects.
3. Set meaningful torso, head, arm, hand, hip, and leg positions. Keep a believable center of mass. A different clip name or playback speed is not sufficient.
4. Record an entry, contact/peak, and exit or hold when the motion needs them. Do not force every base pose to have the same number of keys.
5. Keep attachments, sword grip, feet, and part order plausible. Compare mirrored facing. Do not use the visual pose to change gameplay hit or hurt geometry.
6. **Feet and every supported body part actually contact the floor.** A prone body lies on the floor, a tech brace and a run brake plant their feet, and nothing hovers. The body box is the body alone.
7. **No baked drop shadows**, in these poses or in any later impact or splat art.
8. Render a contact sheet of old and new poses side by side, with the same scale and orientation, at `high` or `ultra` visual quality. Add a short animated preview for each reaction. Then validate at real gameplay scale, not only in a large editor preview.

**Authoring order:** directional launches first, then localized hits, on the reference fighter; then prone orientation, teeter, floor tech, and run brake; then the other two fighters. The first two families give the largest change in the visual language of impact.

### Phase 1 smoke test (narrow, allowed)

After the launch family is published on the reference fighter, put each new clip on screen once: a deterministic presentation fixture or a temporary clip override is enough. The purpose is to catch publication, sheet-budget, part-order, and scale problems on one fighter before authoring 36 targets. It is not Phase 2 wiring and must not become shipped selection logic.

### What can be reused without new art

Do a review, not a reauthoring pass, for the already distinct `ledge_catch` and `ledge_grab` clips, ordinary `tumble`, `land_hard`, and existing ledge exits. They are likely Phase 2 wiring or Phase 3 transition tasks. Inspect the exact keys before declaring any existing pose finished.

### Art backlog after the first 12

Do not let this defer Phase 2. Candidate next art families are a braced `shield_hit` (currently identical to `hit`), wall and ceiling impact/splat, separate forward/back floor-tech rolls, distinct face-up/down getups, aerial-attack landing, and fighter-specific idle/guard identity. Choose these after reviewing the initial set in play.

### Source-authoring tasks that support the art

- **Reproducible alias audit.** Commit a small script (in the renderer's `devtools`) that loads each library's `clips/*.clip.json`, extracts the ordered `pose_keys[*].state` or `pose_keys[*].pose` values, groups clips by identical ordered sequences, and reports duration differences separately. Re-run it after art changes and record which intentional aliases remain.
- **Sheet budget.** Record the published sheet size change per quality tier for the reference fighter after the smoke test, before scaling to three fighters.

### Phase 1 exit gate

- All 12 anchor targets have actual authored silhouette changes on the reference fighter, with supporting clip keys where required.
- The source is SVG plus Motion IR JSON written by the reaction-pose generator. The normal renderer can validate, sample, and publish every new or changed clip.
- The art review includes old/new contact sheets at `high`/`ultra` quality and short motion previews, including left/right facing and gameplay scale.
- Feet and supported parts contact the floor in every grounded and prone target; no baked shadows.
- The renderer submodule's own test suite passes (`uv run python -m pytest -q` in `tools/ambition_sprite2d_renderer`; no main lane runs it), with intentional, reviewed golden-image updates where a target changed.
- The alias-audit script reports the resolved aliases.
- The second and third Polygon fighters have equivalent basic coverage and a recorded review of any anatomy-specific changes.

**This gate does not require the game to select the new poses yet.** That is Phase 2.

## Phase 2 - Wire the authored poses into the game (second major deliverable)

Use the existing clip-selection seam instead of introducing 341 new gameplay states. The game already publishes rich motion facts. Add a minimal presentation fact or cue only when the exact distinction is lost before the renderer receives it.

| Family | Proposed presentation routing | Existing facts or missing input |
| --- | --- | --- |
| Launch direction | Select up / horizontal / down from the accepted launch. | Built: `BodyMotionFacts::launched` retains launch-time direction. Do not reclassify it from later falling velocity or a pooled VFX view. |
| Hit region and severity | Select the authored recoil from accepted hit processing. | Built: `BodyCombat::struck_height` records the accepted contact height; the shared clip selector reads it. Do not recompute damage or treat an overlap as an accepted hit. |
| Prone orientation | Select the prone orientation and matching getup. | The movement owner publishes `BodyMotionFacts::prone_face_down` and `BodyMotionFacts::getup`. Remaining orientation-specific art belongs to POSE-CONTINUITY. |
| Teeter | Play an entry, then a held teeter pose; interrupt on movement or fall. | `BodyMotionFacts::teetering` exists. Recheck the current pose clock before adding an entry timer or `teeter_start` art. |
| Floor tech | Select a tech clip after a successful tech. | Built: the movement owner publishes the getup kind and the shared selector routes the tech and roll families. |
| Run brake | Select `run_stop` after a run and `walk_stop` after a walk. | Built: `StopClock` carries the shared stop rule for human and CPU bodies. Do not select it from `BodyMotionFacts::skidding`. |

The common selector is `body_state_clip` in
`crates/ambition_character_sprites/src/anim/mod.rs`. It already distinguishes
tech, tech roll and getup roll. CLIP1 fixes their clock and occurrence;
CLIP2 keeps wall and ceiling tech distinct.

Smash seats use the shared `BodyPoseView`, including upper-body clips over
locomotion legs. Ordinary campaign `ActorAnimFrame` requests still lack that
leg request. Treat this as a bounded campaign presentation follow-up, not a
human-versus-CPU Smash split. Keep one semantic rule through both readers.

`crates/ambition_combat/src/hitbox/mod.rs:36-46` defines `LandedBodyHit` with a world contact point, but that message means geometric overlap. `ResolvedBodyHit` (from line 67) means the hit was accepted. The localized-impact cue must come from the accepted hit, with stable replay and rollback behavior. Keep gameplay outcomes authoritative.

The new clips can first run through the **existing sampled sheet and part-flipbook playback**. Do not require a runtime `PartPose` provider to show the twelve new silhouettes. This keeps the art and the new selection logic testable before continuous visual-joint evaluation exists.

### Phase 2 exit gate

- Each new pose can be triggered by an ordinary game event or a deterministic presentation fixture. No renderer-only diagnostic input may be required in shipped play.
- Human-driven and CPU-driven bodies show the same pose for the same event and rig.
- A trace names the requested clip and the selected published clip. Missing clips fall back by documented policy, not silently to unrelated gestures.
- Recorded Smash matches show the full sequences: high/low hit; up/down launch; launch to prone (orientation held through getup); teeter enter/hold/leave; floor tech; run and stop.
- Visual-only changes do not alter collision, hitboxes, damage, move windows, or rollback results. Replays and camera captures can reproduce the same motion choice, including prone orientation.

## Phase 3 - Improve continuity and body weight (polish)

### CLIP1 — Carry the beat through the existing clip request

**State:** BUILT (reconciled 2026-12-14). Planned from source
`34b4ab0b7f4f`, 2026-11-22; renderer source
`2b52adb65a3235c6b1f4f9fc4954ee31cc7b2bb8`. Steps 1–6 are built (receipts
below). Step 2's tech/getup half consumes ACT3's recovery episode since
2026-12-14.

*Live charge and pin fallbacks (2026-12-14).* `capture_scene` on the
Smash route with `AMBITION_CLIP_TRACE=1`, 960 × 540, Medium profile:
- Pointed Polygon's CPU seat held a down smash on ticks 187–188. Its
  request was the `windup` pin, then `smash_charge`, then the base
  `smash_down` on its phase. The sheet has no `windup` row, so the
  charge row drew. On tick 189 the charge ended and the pin stayed. The
  base row drew at frame 2 on its own phase (0.056, 0.111, 0.167 over the
  three ticks), with no cursor reset.
- Sanic's seat 0, flicked and held forward, drew `smash_charge` for the
  whole hold. Its CPU's unresolved `windup` pin drew the base jab through
  the `slash` alias, on the jab's phase.
- No shipped fighter has a held charge without a charge row. The fighter
  motion vocabulary
  (`tools/ambition_sprite2d_renderer/.../data/fighter_motion_vocabulary.yaml`)
  makes `smash_charge` a baseline that each current fighter covers, and
  both sheets above resolved it. That fallback keeps the unit probe
  below as its only evidence.
The archive has no generated visual payload. These are source findings,
not a review of the currently published pictures.

**Built (2026-11-29), step 1's repeated recoil:** `BodyCombat` counts
registered strikes (`struck_occurrence`, rollback-encoded, schema 557). A
body-state request names that count only when its resolved chain is the
recoil's (`ClipRequest::from_body_state`), so a hit under a higher state
(held, tumbling, asleep) restarts nothing. `CharacterAnimator::note_clip_occurrence`
restarts the row once when the count changes between two named values and
keeps its place for `None` or the same value. The same day a launch counts
as a hit picture too (`pictures_a_hit`): a body re-launched while its launch
row shows starts it again; the tumble with control back does not.

**Built (2026-12-05), step 1's candidate binding:** a row and its clock,
occurrence and layers come from the same candidate. An expired upper row
releases the next candidate. A row found by an alias keeps that candidate's
facts. `AMBITION_CLIP_TRACE=1` reports the selected candidate and the row
and frame drawn, with the occurrence and clock. In `math_hotel_ballroom`,
Scout's soft and hard landings drew their last authored frames and then
returned to idle. The test for an expired upper row binds a lower `hurt`
request to `hit` and keeps the lower request's phase.

**Built (2026-11-29), Scout's ordinary landing:** the touchdown arms a
picture window (`BodyAnimFacts::land_picture_left`, 1 s) beside the
unchanged gameplay hold. While the body stays still on the ground,
`ClipRequest::landing` asks for `land_hard` or, for a soft landing, `land`
(it drew `land_recovery`, the settle a stop and a getup share) on the
seconds since the touchdown. The request yields at the row's authored end
(`yields_at_end`), and any other pose ends it. Measured through the real
adapter on Scout's sheet: `land` plays its 6 frames over 0.43 s and
`land_hard` its 8 over 0.76 s, then idle; a walk at 0.3 s takes over at
once. Observed in the running game the same day (`capture_scene
math_hotel_ballroom player … --art-snapshot --player-at 134,288@60:0,700
--at-tick 61 --frames 60`): Scout touches down at tick 73 and draws
`land_hard` frames 0–7 through tick 117 (0.75 s), then `idle`; the gameplay
pose returns to `Idle` at tick 93, the unchanged 0.34 s hold. A soft
landing (`--player-at 134,448@60:0,150`) draws `land` frames 0–5 from tick 68
through tick 92 (0.42 s), then `idle`; its pose returns to `Idle` at tick 77,
the unchanged 0.16 s hold.

**Built (2026-11-29), step 3 for a rigged sheet:** a spec read with its
sprite content takes each row's loop rule from the body rig that drew it
(`CharacterSheetSpec::authored_loop`), and the animator loops a row asked
for by name on the sheet clock when its rig says so; an owner's phase or
seconds still drive it. The Admiral's `tumble` loops and Scout's holds;
`dizzy`, `sleep`, `prone_face_up` and `grabbed` loop where they held their
last frame. A `~mirrored` row takes its source row's rule in
`row_loops` since the same day; the rig probe's disagreement fell from 69
clip names to 61. (Correction: that commit, 7ed2e04af, said it fixed the
landmark table's mirrored stances, but the landmark tables hold no mirror
rows, `sprite_tree.rs` skips them; it changed only the probe's count.) The
landmark table then took the animator's own rule (`body_landmarks`): a pose
row by its pose, a row that is no pose as its rig authored, else held.
Probed: the Admiral's `tumble` and both his and Scout's `dizzy` landmark
clips loop as the art does, and Scout's `tumble` holds, as his rig says.
The getup episode landed 2026-12-14 (ACT3); the transition and binding
work is in the receipts below.

**Built (2026-12-05), published loop rules:** the sheet and part publisher
copies the authored rule to both products. Named and semantic rows use the
sheet's rule on their own clock. A mirror uses its source row's rule. The
landmark table takes the part clip's rule. Older sheets can still use the
body-rig rule and then the semantic default. The active Admiral and
Projectile Polygon bundles declare opposite rules for `tumble` in the
sheet and part products. The owner can still drive a row with phase or
elapsed seconds. The [native playback check](../../../dev/ambition_dev_measurements/summaries/clip1-authored-loop-rule-20261205.md)
sampled the sprite and landmark clocks on both publications.

**Built (2026-12-05), timed loop boundary:** a row on an explicit looping
clock interpolates from its last frame to its first. A move that supplies
normalized progress holds its last frame. When that move releases the row
and the sheet declares a loop, the sheet clock can continue on the same row.
The sprite check covers both rules at the last frame. The GNU's published
walk test checks that the renderer moves the parts through that frame.

**Built (2026-11-29), step 5's clock:** the rig's carriage blend and
follow-through, and a blink performed on a body, advance on the body's
presentation time (`PresentationTime::entity_dt` with its proper-time
scale), the clock its animator runs on, instead of raw render delta. With
the world clock paused, a started blend holds at its 0.07 s and runs down
once time resumes. The warp preview keeps wall time, as an independent
preview.

**Built (2026-12-05), reaction time:** the body publishes separate elapsed
time for recoil, launch, and tumble on the action share resolved by ACT2.
A strike starts a new recoil or launch. Tumble has its own origin and
continues through a hit that leaves it in the same beat. The animator,
recoil blend, and follow-through sample this elapsed time. The selected
row retains its published loop rule. The reaction clock goes to bodies
with a sheet. The physical pose clock continues to supply hurt geometry
and landmarks through their existing bindings. The shipped Admiral
recoil test checks the hold and release with the published sheet.
[Reaction clock results](../../../dev/ambition_dev_measurements/summaries/admiral-reaction-action-clock-20261205.md)

**Built (2026-12-05), shield break:** the shield supplies the elapsed
time, initial duration, and occurrence of each break. Launch, fall,
collapse, and recovery each start at their own beat. A sheet that has the
fall row and no launch row holds the first fall frame until the fall beat
starts. The common fallback uses one clock for the full break. The
occurrence is part of the shield's rollback state.
[Shield-break clock results](../../../dev/ambition_dev_measurements/summaries/fighter-shield-break-clock-20261205.md)

**Shared first customers:** Scout's landing and repeated recoil in Ambition;
the Admiral's recovery and tumble in Smash. The previous interpolation,
carriage blend, planted-hand and follow-through work remains implemented.

A row name does not identify the event that selected it, the event's duration
or the row's end rule. Preserve those facts through `ClipRequest`.
Use the existing `Phase` and `Seconds` request paths. Add occurrence and
end-policy facts where the current request loses them; do not add a second
animation graph.

| Source | Current result |
| --- | --- |
| [`ClipRequest::from_body_state`](../../../crates/ambition_sim_view/src/anim_index.rs), [pose producer](../../../crates/ambition_sim_view/src/pose_view.rs) | Recoil, launch, and tumble carry the body reaction clock. The shield supplies the guard-break clock. A floor recovery's row runs on its own action time and occurrence (ACT3's episode, 2026-12-14). |
| [`CharacterAnimator::request_clip`](../../../crates/ambition_sprite_sheet/src/character/animator.rs) | Selecting the same resolved row preserves its cursor, even for a launch (a new hit restarts it since 2026-11-29) |
| [`ClipRequest::ahead_of`, `with_pin`](../../../crates/ambition_sim_view/src/anim_index.rs) | Charge fallback discards the base time/mask; pin handling repairs base time but can apply the pin's mask when its row is absent |
| [Landing overlay](../../../crates/ambition_platformer2d_runtime/src/movement_fx.rs), [Scout motion source](../../../tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/targets/characters/player_robot_v3_motion.py) | Soft/hard landing holds last 160/340 ms; the selected authored clips last 492/760 ms (the picture runs to the row's end since 2026-11-29) |
| [Getup facts](../../../crates/ambition_platformer2d_core/src/movement/facts.rs), [Admiral motion source](../../../tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/targets/characters/_pirate_admiral_fighter.py) | The recovery episode (`BodyMotionFacts::getup`) selects the recovery art, not the invulnerability (since 2026-12-14); authored getup/getup roll last 504/406 ms |
| [Sheet row](../../../crates/ambition_sprite_sheet/src/lib.rs), [landmark clip](../../../crates/ambition_sprite_sheet/src/character/landmarks_published.rs), [part publisher](../../../tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/authoring/part_flipbook.py) | Published rules take precedence over the body-rig and semantic defaults (2026-12-05). |
| [Rig presentation](../../../crates/ambition_render/src/rendering/actors/rigged.rs), [animation adapter](../../../crates/ambition_render/src/rendering/actors/animation.rs) | Blend/follow-through use raw render delta; the animation uses entity presentation time (both use entity presentation time since 2026-11-29) |

The landing durations do not prove that gameplay holds should grow. The
visual request currently ends before its clip reaches its authored exit.
Map the intended contact/settling beat to the clip, or deliberately revise the
art. Art duration must not determine collision, landing lag or input permission.

**Implementation:**

1. The domain that accepts the reaction, landing or maneuver supplies its
   occurrence and elapsed time or phase. Restart once for a new occurrence
   even when it resolves to the same row. Preserve phase for the same
   occurrence and semantic beat. Launch can become tumble, and guard break
   has several beats; each needs its declared local origin or phase.
   Resolve a complete candidate: row preference chain, clock, occurrence/
   beat, end/transition rule and channel mask. The current bounded stack is
   pin, charge and base action/reaction. A missing upper candidate leaves
   the lower candidate's entire payload intact. An unchanged selected pin
   must not restart because the base reaction changed. Do not infer a new
   event from a timer increase or restart on every render request.
2. Keep the event's lifetime separate from defense. For tech/getup, consume
   [ACT3's recovery episode](../engine/body-action-execution.md#act3--give-floor-recovery-its-own-episode).
   A shorter invulnerability window must not end the recovery picture.
   Scout's ordinary visual landing can use its existing contact beat; it
   does not need to wait for ACT3.
3. Preserve the authored loop/one-shot rule in the existing published and
   prepared row metadata. The Admiral's tumble explicitly loops; Polygon
   tumble explicitly does not. A global rule for a row named `tumble`
   would override one of those sources. Replace name-based `row_loops`
   inference where explicit metadata now owns the answer. Keep a documented
   fallback for a source that declares no rule, and migrate touched sources.
   An owner-supplied phase or seconds request remains authoritative. Authored
   looping is the sheet-clock default, not permission to wrap a phase-driven
   attack.
4. State the visual transition policy by semantic beat, independent of whether
   the caller used a `CharacterAnim` enum or an explicit row. Keep immediate
   impact/contact, an authored settling interval, loop continuation, a new-hit
   restart and an interruptible carriage blend as distinct operations.
   A named recoil must not bypass the chosen policy merely because it is named.
5. Advance pose modifiers on the pose's declared clock. Consume
   [ACT2's local hold](../engine/body-action-execution.md#act2--resolve-body-action-time-once-per-step)
   for an action-linked reaction; use entity presentation time for ordinary
   carriage, and wall time only for a deliberately independent visual effect
   or preview. Sample accumulated owner time; never add a fixed simulation
   step once per rendered frame. Do not let a paused clip finish a live 70 ms blend or 180 ms
   follow-through through raw render delta.
6. Preserve the selected content generation and existing part-first pipeline.
   Prepare bindings and end policy once. Do not parse a rig, allocate a clip
   program or scan all rows per body and frame.

An appearance may start from the last compatible drawn pose. That does not
authorize a blanket crossfade through a hit, attack-active window, dodge or
death. Existing raster/scale-sign tween limits remain. A decorative tumble
does not rotate the physical body. Simulation geometry continues to use its
own deterministic pose/landmark authority.

**Remove:** row-name-as-event identity, defense-timer-as-recovery duration,
duplicated end-rule inference, and raw-delta advancement for pose-linked
modifiers. Keep the existing clip selector, animator, limited blends and
prepared assets.

**Built (2026-11-29), complete candidates:** `ClipRequest` is a list of
`ClipCandidate`s in preference order, each owning its rows (a row and its
aliases), clock, legs mask, occurrence and end rule. The adapter applies
the facts of the candidate that owns the drawn row. `ahead_of` puts a
candidate in front and leaves the others' payloads intact, `with_pin` puts
the pin's candidate (its clock, its mask) in front of the base, and the
`row_clock` slot and the base-time repair are gone. Probed: a held charge
on a sheet with no charge row, with a missing pin above it, draws the
move's row on the move's phase (0.4) with its walking legs; before, the
charge erased both. Not yet observed in the running game.

**Built (2026-11-29), step 4's beat:** a candidate names the pose whose
transitions its rows take (`ClipCandidate::beat`): a landing's row takes
`LandHard`/`LandRecovery`, a recoil's takes `Hit`, and a move's none. The
animator carries it (`transition_beat`), and the rig's carriage blend and
follow-through read it instead of `current` alone, so a row is not exempt
for being named. The landing, drawn as a named row since that morning, had
lost its follow-through; probed, it swings again (arms 14°, head 6°), and
a named recoil now gets the `Hit` swing it never had.

**Built (2026-11-29), step 6's binding:** a character sheet spec resolves
its row names once (`row_names`), and its pose-alias fallback reads the
spec's pose index. `clip_slot` used to build the sheet's resolver (one
string per row, sorted) and scan its rows by name on every call, which is
every animated body every frame. Probed: on 413,392 chains over every
published sheet key, the prepared path binds the same row as before.

This is more than adding fields to the current flat row chain. `ahead_of`
currently clears `time`, `row_clock` and `legs`. The charge request uses it,
so a missing charge row loses the held move's phase and advances on sheet
time before returning to move phase at release. `with_pin` separately
restores base time but assigns a mask before knowing which row won. Replace
these exceptional metadata repairs with candidate selection. Two candidates
may resolve to the same row and still have different owners; aliases within
one candidate must not change its owner. Remove the single exceptional
`row_clock` slot when the complete candidate makes it redundant. Bind
candidates against prepared content; do not allocate a new graph per frame.

**Proof:** a real repeated same-region hit must restart once; a soft/hard
landing must reach its intended exit without delaying control; the Admiral's
loop and Polygon's one-shot must keep their distinct source rules. During one
pause/slow interval, the pose and its modifiers must follow the declared
clock. Observe the current game's selected bundle at game scale.
`smash_reaction_poses` is still a useful row-routing test; its helper manually
cancels moves, so use ACT1's real-hit crossing to prove the reaction itself.
Use a held charge with no charge row, then an optional missing pin above it,
to check that the base phase and mask survive both fallbacks. A resolving
pin is the positive control. Require one continuous release, not a cursor
reset inferred only from row equality.

### CLIP2 — Bind the art the author already supplied

**State:** BUILT 2026-11-29. The ordinary soft landing asks for `land`
first (`ClipRequest::landing`, CLIP1), so a full chargen set's `land` row is
drawn. A ceiling tech asks for `ceiling_tech`, then the wall's row, then a
fall (`body_state_clip`); measured on the published sheets, 22 characters
draw it apart from their wall tech, among them the three Polygons and
George. The renderer trace reports the requested row, selected candidate,
drawn row and frame, occurrence, and clock.

**Live capture (2026-12-05).** Pointed Polygon contacts the underside of
the Smash stage on tick 187. A timed Dash press ends the tumble on tick
188. Both renderer modes draw `ceiling_tech` at frame zero. The no-press
control continues to draw `launch_up`. The extended plane capture reaches
frame five and returns to `fall`. The row still uses the sheet clock.
[Capture record](../../../dev/ambition_dev_measurements/summaries/pointed-polygon-ceiling-tech-20261205.md)

Two original routes lost an authored distinction:

- Full chargen publication includes `land`. The ordinary soft landing
  requested `LandRecovery`, whose enum binding could fall back to idle.
  Odile and Coulomba select the full row set.
  Source: [chargen sheets](../../../tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/chargen/sheets.py),
  [animation names](../../../crates/ambition_sprite_sheet/src/character/anim.rs)
  and [character catalog](../../../game/ambition_content/assets/data/character_catalog.ron).
- `body_state_clip` mapped both `WallTech` and `CeilingTech` to
  `wall_tech`. The three Polygon motion libraries have distinct keyed
  wall and ceiling clips; George authors both too. Source:
  [selector](../../../crates/ambition_character_sprites/src/anim/mod.rs),
  [Polygon motion](../../../tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/data/motion/humanoid)
  and [George motion](../../../tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/targets/characters/_george_booul_fighter.py).

Decide the intended contact versus recovery meaning, then bind the existing
landing row through the current alias/request mechanism where those meanings
agree. Request ceiling tech separately, with an explicit fallback for a
family that has no such art. Preserve the shipped `hit`/`hurt` and
`idle`/`rest` aliases. Do not require every rig to publish the same rows.

Scout's landing capture in CLIP1 and the Polygon capture exercise these
bindings in the running game.

### CLIP3 — Preserve source motion under ruleset retiming

**State:** partly complete. Source reviewed at `c903d99e8c2e`, 2026-11-29.
The prepared source map, live strike sampling and hurt-key sampling landed.
The attack forecast still passes move seconds to the phase-based sheet
resolver. That is current correctness work, in addition to the Admiral
inspector review. No game run or pixel measurement was made in this review.

**Completed (2026-11-29):** the prepared move keeps `source_motion`, a
`SourceMotionMap` of `[selected_s, source_s]` knots. `move_timing_over`
composes its map with an earlier retime. The running grab composes its
startup/recovery rewrite onto the standing grab's map. `MoveSpec::phase_at`
samples through that map, as do the rig and landmark readers that use it.
The retimer finds the live span by time, not vector order, and forward-maps
an authored `hold_at_s`. A collapsed segment selects its source end at that
instant. Witness: `a_retimed_moves_clip_samples_its_source_motion`
(`ambition_characters`): a source strike at 0.1 of 0.4 seconds, retimed to
0.05 of 0.7 seconds, still samples phase 0.25, including after another retime.

A second slice, `3a592530`, makes `resolve_body_hurtboxes` read source hurt
keys at the mapped instant. Live strike creation passes the source clip
phase of its window entry to `AuthoredAttackVolumeResolver`. The sheet
reader selects a frame from that phase and its own frame count. This does
not require row duration to equal move duration. Preserve these corrections.

#### Landed 2026-12-01: the forecast samples the same phase

The sampling contract between crates is now a `ClipPhase` (in
`ambition_entity_catalog`), read from the prepared move by
`MoveSpec::clip_phase_at` (`phase_at` through its source map).
`AuthoredAttackVolumeResolver` takes `Option<ClipPhase>`, and the
coverage projection's resolver takes `ClipPhase`. Live creation passes
`pb.spec.clip_phase_at(window.start_s)`, and `authored_coverage_over`
passes `spec.clip_phase_at(w.start_s)`. The brain's closure and the smash
witness forward the phase they are given. The composition root unwraps it
for the sheet sampler, whose `f32` stays inside its crate.

Two temporary probes were run (not kept):
- **Per-frame unit track:** a 20-frame track whose volume moves 10 px per
  frame, on the melee prefab, first active at 0.12 s of 0.4 s (phase 0.3).
  The forecast coverage and the live sample both selected frame 5 (max x
  151); the old seconds argument selected frame 2 (max x 121).
- **Smash pair:** under `the_region_the_brain_is_handed_is_the_extent_the_body_strikes_with`
  (smash_it), the corrected phase and the old seconds select identical
  geometry in the first Active window of every move of the two seated
  fighters (66 volumes). Only first windows were read, and the witness
  passes either way.

Run with this change: `ambition_entity_catalog` lib 148, `ambition_combat`
lib 908, `ambition_platformer2d_actor` lib 595 and
`ambition_platformer2d_runtime` lib 285 passed; `smash_it` 62 passed, 1
failed and 6 ignored. The failure,
`the_repertoire_gets_used::every_authored_route_gets_pressed` (seat 1's
George Booul never presses `excluded_middle` after 46 ticks offstage), is
inherited. It gave the same counts with the old forecast argument restored,
and again with AC3's previous reaction order restored.

Measured 2026-12-02 on Alice's Hash Collision, the documented customer
([evidence](../engine/remaining-gameplay-and-authoring-work.md#select-geometry-authority-before-interpreting-an-empty-sample)).
A temporary app test (not kept) seated George Booul and Alice in a Smash
round, Alice as the CPU seat (only a brain-driven seat forecasts; a player
seat or `Brain::stand_still` never reaches `apply_authored_coverage`). It
also started her `hash_collision` directly. Temporary probes (not kept) at
the live resolve, `authored_coverage_over` and the sheet sampler showed:
- **Live and forecast:** both sample phases 0.2287, 0.3171 and 0.4055 at
  the three Active openings (0.15, 0.208 and 0.266 s of 0.656 s). That is
  cells 3/5/6 of a 16-cell row. The old seconds argument would select
  2/3/4. The move is not retimed in this seat.
- **This checkout's sheet:** the sampler read
  `content://ambition_shared/sprites/alice_v2`, whose `hash_collision` row
  publishes no per-frame hitbox (0 frames) and does publish a coarse shape.
  So every phase resolves the same coarse volume here, and the cell choice
  changes no geometry. The 16-entry export the evidence describes (empty pin
  cells 3 and 5, launcher hull in cells 6–8) was not in the published sheet,
  and the pinned renderer's `alice_v2.py` names no Hash hitbox track.

Measured 2026-12-05 on the selected Alice publication. Its 16-entry Hash
track has empty cells for both pins and a hull at cells 6–8. A normal
down-special press in the match opened the two 2-damage pins with their
authored 56 × 24 px rectangles and the 10-damage launcher with the native
convex volume. The focused `hash_collision_coverage` app witness records
the CPU's samples before the attack, then drives a normal down-special.
It compares the source phases, the resolver's shapes, and the forecast
bounds with the bounds of the live strikes. The source and uneven retimed
variants both select cells 3, 5, and 6 and give the same bounds on all three
beats. The retime would select empty cell 3 for the launcher if the sampler
used normalized gameplay time. Alice's coarse jab hull stays the same at
both ends of its source clock. The [match record](../../../dev/ambition_dev_measurements/summaries/clip3-hash-forecast-20261205.md)
gives the selected openings and body-local bounds.

#### Before 2026-12-01: the forecast used the old coordinate

The production crossing is:

1. [`advance_move_playback`](../../../crates/ambition_combat/src/moveset/mod.rs)
   passes `pb.spec.phase_at(window.start_s)` to the authored volume resolver.
2. [`authored_coverage_over`](../../../crates/ambition_combat/src/authored_coverage.rs)
   still passes `w.start_s` to its resolver closure.
3. The closure in [`tick_actor_brains`](../../../crates/ambition_platformer2d_actor/src/body/actors/update.rs)
   forwards that value unchanged to the same `AuthoredAttackVolumeResolver`.
4. [`manifest_attack_hitbox_local`](../../../crates/ambition_character_sprites/src/attack_hitbox.rs)
   treats either value as normalized phase and selects
   `floor(phase * frame_count)`, clamped to the last frame.

The resolver changed from seconds to phase, but both values have type `f32`.
The unchanged forecast caller therefore still compiles. The shared geometry
rule does not give its callers a shared sampling coordinate.

For a track with 20 distinct frames, the mismatch can be shown without a
retime:

| Prepared move | Forecast argument | Live strike argument | Selected frames |
| --- | --- | --- | --- |
| Pictured duration 0.4 s, first active at 0.1 s | 0.1 | `phase_at(0.1) = 0.25` | 2 versus 5 |
| The same source beat retimed to 0.05 of 0.7 s | 0.05 | `phase_at(0.05) = 0.25` | 1 versus 5 |

These are derived examples, not measured Admiral frames. A coarse per-row
shape hides the defect; a varying per-frame track exposes it.

**Implementation:** first make the coverage projection sample
`spec.phase_at(w.start_s)`, as live creation does. Then put this conversion
at one explicit boundary beside the existing prepared move/source-map law.
Both readers must either request a sample from the prepared move and its
selected sampling instant, or pass a phase-specific value produced there.
Choose one narrow API. A bare float that can mean either seconds or phase
must not remain the cross-crate sampling contract. Reuse `SourceMotionMap`
and `MoveSpec::phase_at`; no general clock framework or animation graph is
needed.

Remove the old seconds-based resolver documentation and closure names.
Remove a caller's duplicate conversion when the shared boundary owns it.
Keep identity timing cheap and keep the existing sampled-at-window-entry
rule: this fix does not change a strike to follow every rendered frame.

[ACT1](../engine/body-action-execution.md#act1-follow-through--resolve-the-request-before-spending)
first selects the actual move and current eligibility. CLIP3 supplies that
selected move's immutable source sample. An offer can become unavailable
before execution; that does not justify different geometry under unchanged
facts.

#### Coordinate and lifetime rules to retain

| Consumer | Coordinate and conversion |
| --- | --- |
| Playback, active/cancel windows and event firing | Selected gameplay seconds; already retimed |
| Source-authored move hurt keys | Map the selected instant to source seconds once |
| Raster/part clip, admitted semantic rig and baked landmarks | Source clip phase, including the source `Settled` boundary |
| Live strike and forecast sheet hit-area tracks | The same source clip phase at the selected window entry |
| Explicit charge hold instant, repeat endpoints and absolute window/event instants | Apply the forward map at preparation |
| Charge budget, loop duration, flow timeout and external lease | Keep the declared owner's duration, or explicitly specialize it |

Keep physical geometry bound to its admitted source program. Visual fallback
must not select a different damage program or make simulation depend on
loaded pixels. All physical sampling remains available headlessly.

Preserve repeats, charge and settlement. A repeat returns through the same
map; a charge hold retains the source pose while its own budget runs.
`Settled` can release the picture before the action ends. A fallback uses
the same source phase or an explicit prepared beat binding, never a map
inferred from row spelling. Validate collapsed intervals and state their
boundary selection; no selected duration can preserve every instant of a
nonzero source span. Do not recursively retime every field ending in `_s`.

[Authored empty geometry](../engine/combat-model.md#preserve-an-authored-empty-geometry-sample)
has its own result semantics. A correct sample coordinate does not permit
an empty frame to fall back to a coarse shape.

**Witness:** use one per-frame hit track whose relevant frames have distinct
volumes. At the first active window, require forecast coverage and the live
spawned volume to read the same source sample and body-local placement.
The `hash_collision_coverage` app witness covers identity timing,
unequal-segment retiming, and Alice's coarse jab row as a control.

The Admiral's source forward smash spans 0.34 to 0.42 s of a 0.80 s move.
Smash uses 0.30 to 0.35 s of a 0.90 s move. The first active boundary maps
to source phase 0.425 in both cases. The first live simulation step can sample
a later phase if the authored boundary falls between steps.

Reviewed 2026-12-05 in `moveset_render` at Medium with the normal fighter
input, passive Sandbag outside strike reach, and the same stage. The
`--source-moveset` control uses the prepared home move definitions on that
stage. Tick zero is the initial press and sheet cells are numbered from zero.

| Timing | First active tick, phase, cell | Last active tick, phase, cell | First tick without playback |
|---|---|---|---|
| Source | 47, 0.4417, 6 | 50, 0.5042, 7 | 74 |
| Smash | 45, 0.4250, 5 | 47, 0.4917, 6 | 82 |

The raised blade reads as anticipation, and both first-active frames show
the forward cleave and its swing effect. Both runs draw cell 10 around
phase 0.755 in recovery and return to idle after the move. The selected
Smash clock alone would place its first active frame in cell 4. The source
map keeps the blade at the strike beat while the selected clock determines
how long each segment lasts. A new press at tick 74 or 82 starts a second
forward smash at tick 75 or 83, respectively. See the
[capture record](../../../dev/ambition_dev_measurements/summaries/clip3-admiral-and-hash-20261205.md)
for the commands and the Hash Collision geometry.

Sources: [retiming](../../../crates/ambition_characters/src/move_damage.rs),
[prepared move phase](../../../crates/ambition_entity_catalog/src/lib.rs),
[Admiral move](../../../game/ambition_content/assets/data/movesets/pirate_admiral.ron),
[Smash timing](../../../game/ambition_content/assets/data/fighters/npc_pirate_admiral.ron),
and [authored motion](../../../tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/targets/characters/_pirate_admiral_moves.py).

### Review through the actual request

Use the current `AMBITION_CLIP_TRACE`, `reaction_review`,
`clip_alias_audit`, moveset inspector and game captures. Do not add another
visual test service. `pose_transitions.py` compares selected source row
pairs and their last frames; the game may interrupt earlier or choose another
row. Feed a production request/exit into that review when testing a transition.
`campaign_sheet_gaps.py` checks reaction chains; it does not prove ordinary
landing enum binding.

Keep authoring work in the sprite renderer submodule, then update its pin
through the normal policy. Do not repair a generated JSON file that a Python
motion source will overwrite. Existing
[SA1/SA2](../engine/asset-authoring-and-prepared-media.md) owns source/edit
authority and motion-to-rig units. Existing E2 owns prepared rig/binding reuse.
Those are valid separate tasks, not measured causes of the reported jaggedness.

Start with the two shared customers above. A cast-wide choreography pass
follows the shared fixes and remains below the main Ambition work.

### Existing continuity work and receipts

Only after the silhouettes appear in the game, improve how one pose becomes another:

1. Blend compatible clip changes at joint level while preserving hit-contact timing and clear attack silhouettes.
2. Keep a planted foot stable during stops, teeters, and landing. Keep hands visually attached on a ledge catch and hang. (The generator's foot IK already plants feet within each authored clip; this item is about the transitions between clips.)
3. Add bounded follow-through to arms and head after hits, braking, and landings. Do not smooth away a sharp impact or active attack pose.
4. Bring upper/lower body composition, facing, interruption, and rollback-reset policy into one shared presentation path.
5. Evaluate part merging, joint binding, quality tiers, portal rendering, and off-cell bounds before enabling arbitrary procedural joint offsets.

**Tween policy:** the part publisher honors a target's declared
`tween_rows`; selected locomotion loops are its fallback. Other rows can
already opt in. Keep raster and transform compatibility checks. The animator
resets on a resolved row change; CLIP1 adds the missing occurrence/beat rule.
Do not turn all clips into tweens to repair that missing rule.

**Known runtime pose limit:** `crates/ambition_sprite_sheet/src/character/rigged/posed.rs:77-182` can place parts from joints, but binds parts by matching sampled animation frames within a tolerance. `crates/ambition_render/src/rendering/actors/rigged.rs:1019-1027` needs a baked body rig for that path. The audited Polygon publishers call `build_sheet()` and `publish_rig_flipbook()`, but do not publish that body-rig product. Part optimization can also merge always-rigid neighboring tracks (`part_flipbook.py:1675+`). If Phase 3 needs independent runtime joint control, first publish a suitable **visual** rig and stable semantic part bindings. Do not enable experimental gameplay-rig hurt geometry as a side effect. Do not front-load this bridge into Phase 1 or 2.

**Measured 2026-11-14 on the reference fighter** (`player_robot_v3`, Scout:
150 clips, 33 body tracks; `scripts/measure/pose_transitions.py`). The
animator resets to the new clip's frame 0, so a transition draws the jump
from the old clip's frame to the new clip's first. Of 34 gameplay
transitions, 6 jump at their natural end by more than twice the larger
in-clip step, and 7 more only when the old clip is interrupted:

| transition | end jump (px) | in-clip step A / B (px) | verdict |
|---|---:|---:|---|
| fall -> land | 41.7 | 3.8 / 9.4 | pop |
| fall -> land_hard | 43.9 | 3.8 / 11.8 | pop |
| hit -> fall | 34.0 | 9.6 / 3.8 | pop |
| fall -> ledge_catch | 32.3 | 3.8 / 2.3 | pop |
| ledge_climb -> idle | 33.3 | 4.6 / 12.0 | pop |
| fall -> wall_slide | 14.1 | 3.8 / 0.9 | pop |
| dash_attack -> idle (interrupted) | 52.2 max | 18.6 / 12.0 | interrupt-pop |
| jump -> fall (interrupted) | 43.3 max | 20.4 / 3.8 | interrupt-pop |
| teeter -> idle (interrupted) | 42.9 max | 16.2 / 12.0 | interrupt-pop |

The ordinary ground loop is continuous: idle, walk, run, crouch, talk and
shield changes stay within the clips' own motion. What pops is the change
from the airborne `fall` pose, whose frames barely move, into a contact
pose. Two of the six are contacts the art should keep sharp (`land`,
`land_hard`: the impact is the point); `hit -> fall`, `fall -> ledge_catch`,
`fall -> wall_slide` and `ledge_climb -> idle` are the candidates for a
short blend on the shared path, and the interrupt pops are what a blend
from the current frame (not from frame 0) would remove.

**The clip blend landed (2026-11-14)** on the shared rigged path
(`drive_rigged_presentations`, so human and CPU bodies alike): when a body's
authored row changes (facing alone is not a change) into one of its carriage
poses (`CharacterAnim::blends_in`: idle, walk, run, jump, fall, fly, glide,
ledge grab/climb/getup, wall grab, crouch, crawl, ladder, swim, hit), each
part of the new pose starts where its track was last drawn and slides to its
place over `CLIP_BLEND_SECONDS` (0.07 s, smoothstep), keeping the new pose's
picture (`rigged::blend_from`). It blends from the pose last DRAWN, so an
interrupted blend goes on from where it is. A move clip and the poses that
read by being sharp (slash and the attacks, land hard, blink, death, dodge)
step as before; a body out of view starts clean when it is seen. Witnesses:
`a_clip_blend_slides_the_new_poses_parts_from_where_the_old_pose_drew_them`,
`a_change_between_carriage_poses_blends_and_a_strike_does_not`. Planted contacts (item 2) and follow-through (item 3)
landed in the November 18 work below.

**Contacts measured (2026-11-14, Scout's published parts, last frame of A
to the first of B).** Where a clip ends naturally, the feet are already
planted: `land -> idle` and `land_hard -> idle` move neither foot (0 px),
`teeter <-> idle` about 2 px, and `walk -> idle`'s far foot 0.5 px (its near
foot is mid-step, 10 px off the ground, and comes down). `run`'s last frame
has both feet up, so a stop lands them. A foot glides only when a clip is
interrupted with that foot down. The hands of a ledge catch slide 24 to 31
px from the fall's raised hands (`fall -> ledge_catch`, `fall ->
ledge_grab`) during the 0.07 s blend.

**Visual rig prerequisite: complete for Scout.** The November 18 rig,
part bindings, planted hands and follow-through below supersede the earlier
instruction to wait for a rig. Do not repeat that work for CLIP1/CLIP2.

**The visual rig and its part bindings (2026-11-18).** Scout publishes a
body rig (`_player_robot_v3_body_rig.py`): the fifteen bones of their side
rig document as world frames from the feet (no parents: the torso and head
squash and the head flips on the part alone, which a parent-local frame
could only state with a shear), for their side rows and their mirrors. Left
out: the back rows, the turns (front and back frames inside a side row) and
the pure side rows, whose rig hangs the shared limb rasters a few degrees
and about a pixel apart. The rig names each part track's joint
(`part_bindings`, read by `published_part_bindings`; the definition a body
carries does not hold it), because guessing the joint from the frames
fails on what this flipbook does:

- one track draws many rasters (each subpixel phase of a part is its own),
  and a mirrored row draws the same raster flipped under a mirrored joint
  frame, whose angle reads with the opposite sign. So a part's place in its
  joint's frame is kept per raster, per handedness of the joint frame and
  per flip of the draw;
- the flipbook draws one raster for every raster that is a lossless
  transform of it: Scout's oval visor and capsule shins come back drawn half
  a turn about another pivot. A named part is rigid on its joint, so a
  second place of one raster can only be such a transform: each place must
  be tight, and the binding is the one most frames drew.

Measured on the published files: every named draw of the 2028 shared frames
is placed from the rig's pose, 41707 exactly and 35 half a turn away on the
same raster (`scouts_named_parts_are_placed_by_his_body_rigs_pose`). Mary-O
and the pirates name no joints and bind as before.
`scripts/measure/measure_track_joints.py` still measures one place per
track, so it reports Scout's limbs as loose.

**Planted hands (2026-11-18), item 2.** A pose names the limb ends it
plants on the world (`CharacterAnim::planted_contacts`, body-rig
attachment names); the ledge grab plants both hands. The rig states each
limb's upper, lower and end joints (`limbs`, read by `published_limbs`).
While a change into a planting pose blends, `PosedParts::hold` puts each
planted end's parts where the pose draws them and solves its upper and
lower bones between the root (a shoulder), where the blend now draws it, and
that end, bent to the side the pose bends them. So Scout's hands are on the
ledge from the first frame of a catch while his body comes up to it
(`a_ledge_catch_holds_scouts_hands_on_the_ledge_through_the_blend`: both
hands within a pixel of the ledge grab's at every point of the blend, each
arm one piece, both facings; unheld, the blend moved them more than 10 px).
Feet were not planted: at a natural clip end they are already down, and an
interrupted step is a later question.

**Follow-through (2026-11-18), item 3.** A pose names what it sets
swinging when the body comes into it (`CharacterAnim::follow_through`): a
hard landing (arms 14 degrees down and forward, a 6 degree nod; a pure
"down" turned Scout's two hanging arms apart, one each way), a soft landing
(9 and 4), a brake (`Skid`: arms 9 forward, nod 5) and a blow (`Hit`: arms 12
forward, the head snapping 8 back). The rigged presentation keeps a clock
per body (`FOLLOW_THROUGH_SECONDS`, 0.18 s) and draws one arc out and back,
`sin(pi t / T)`: it starts at nothing, so the impact frame is drawn as
authored, and any clip or strike drops it at once; it carries on through
the carriage poses after the landing. `PosedParts::follow_through` turns
each arm rigidly about its shoulder so the hand goes the swing's way, the
forearm lagging 0.6 as far again about the elbow, and the head about its
joint (the rig's `head` attachment); the torso and the legs stay as drawn.
Witness: `a_landing_swings_scouts_arms_down_and_leaves_the_body_as_drawn`.
The amplitudes are first values, to be judged by watching the game at 60
and 144 Hz.

## Phase 4 - Expand expressive coverage after the first playable pass

Review the rest of Melee's motion vocabulary and Ambition's `fighter_motion_vocabulary.yaml` by physical event family, not by raw state count. Add new bases only when the current rig cannot make the event legible. Give different fighters their own stance and recoil style after the shared pose language works. The original base-art pass used Smash first. Campaign rollout below and the shared CLIP1/CLIP2 consumers now use the same visual system; no broad campaign conversion is required for those two slices.

### Roster rollout (Jon, 2026-10-31: "everyone really")

Every character gets the reaction vocabulary and the turn. Each art family takes it once, where its poses are made:

| Family | Where the poses live | State |
| --- | --- | --- |
| Polygon fighters | `devtools/reaction_keys.py` | Done (Phase 1). |
| Director, Officer, Medic, Performer (the Polygons' rig profile, `humanoid-articulated-v1`) | `devtools/reaction_keys.py` (`FIGHTERS`) | Done: the same keys, solved on each rig. |
| Character generator: Alice v2, the townsfolk, every later generated character | `chargen/motion.py` `build_library` (the twelve anchors as `Kit` poses); `chargen/sheets.py` `COMPOSED` (the turns, made from the views) | Anchors and turns in the library. Alice publishes them (`_alice_v2_motion.FIGHTER_ROWS`, `TURN_ROWS`). |
| Player robot v3 | `player_robot_v3_reactions.py` (its own rig) | Done, with its own turnaround. |
| The rest of the Smash roster: Bob, PCA, Ramen-nujan, Shadow Oni Leader, Goblin (and skins), GNU-ton, Patent Clerk, Carl Stargan, Noether, Mary-O (tall), Sanic, Pirate Admiral, Oiler, George Booul | Each rig's own motion module | Done 2026-10-31: every Smash fighter's published sheet has the twelve anchors, the floor game and the turn (MEASURED by sheet rows). The small sheets also gained the whole `fighter_core` vocabulary. |
| Campaign-only characters | Each rig's own motion module | Gaps measured 2026-11-19 (`scripts/measure/campaign_sheet_gaps.py`, below). The 240 default-row townsfolk publish the reaction anchors (2026-11-19); the hand-made rigs do not yet. |

**Campaign gaps, measured 2026-11-19** (`python3 scripts/measure/campaign_sheet_gaps.py`):
the 28 preference chains of `body_state_clip` against the newest published
record of each catalog sheet that no Smash fighter draws: 510 sheets, all
published here.
- No campaign sheet draws every first choice. Each state's own pose is
  missing from 497 to 510 of them (`pet` from all 510, `tumble` from 497).
- Where the chain landed was the finding: 329 sheets had no row named `hit`,
  so a struck, launched, grabbed or knocked-down body on them was drawn in
  `idle`. All 244 character-generator townsfolk were among them.
- **Fixed the same day, in the binding.** Most of those sheets draw the
  pose: they spell it `hurt`, which the sheet parser has always read as the
  `hit` pose (`CharacterAnim::from_name`). A chain bound row names exactly,
  so it stepped past the pose to `idle`. `SheetRecord::first_bound_row` now
  binds a name to the sheet's other spelling of the same pose (a boss's
  `rest` is its `idle` the same way). Remeasured with the binding modelled:
  492 of the 504 sheets draw `hit`/`hurt` for a struck body, and 12 still
  fall to `idle`.
- Nine sheets have no `idle` row: boss sheets drawn by their conductors
  (`rest` rows: the bossofthegame, Galwah, the gradient sentinel, the
  Mockingbird, the Smirking Behemoth, the three GNU-ton sheets and GNU2).
  They now bind `rest` for `idle`.

- **The townsfolk publish the poses (2026-11-19).** `TOWNSFOLK_ROWS`
  (renderer `chargen/sheets.py`) gained the motion library's reaction
  anchors: `hit_high`, `hit_mid`, `hit_low`, `hit_air`, the three launches,
  `tumble`, both prone faces, `getup` and `grabbed`. The 240 residents on the
  default rows republished part-first (the four on `full` rows did not
  change). Remeasured: each of those first choices is now missing from 264
  sheets, not about 504, and `tech`, `tech_roll` and `getup_roll` land on
  `getup` on 240 sheets instead of `idle`. On the way, 19 sheets refused at
  the replay audit on two resampling differences, and its tolerance moved
  from 64 to 96 levels (`CONTINUOUS_REPLAY_TOLERANCE` in
  `authoring/part_flipbook.py`, with the measurement).

Left: the hand-made rigs' state poses (each its own motion module), the four
`full`-row residents, and the poses no campaign sheet draws (`pet`, the
shield break, the dodges, `grab_hold`).

Both `BodyPoseView` and ordinary actor animation carry the turn clock. The
turn is drawn in the new facing, so its row must end on that side view.

## Risks and constraints

| Risk | Response | Blocks |
| --- | --- | --- |
| New clips are only renamed copies | Require new joint silhouettes and side-by-side art review; re-run the alias-audit script. | Phase 1 acceptance |
| Reaction art coupled to attack timing or hitboxes | Sibling generator on a shared rig/solver core; no `SMASH_CLOCKS` or swing specs in reaction authoring. | Phase 1 structure |
| 36 targets authored before any is seen at game scale | Reference fighter first, launch family first, narrow smoke test, sheet-budget record. | Scaling to three fighters |
| Published assets clip or change gameplay geometry | Validate part extents, mirrored facing, attachment positions, and sheet publication. Keep visual art separate from hit and hurt volumes. | Phase 1/2 acceptance |
| Hovering prone or braced bodies, baked shadows | Floor-contact and no-shadow checks in every art gate. | Phase 1 acceptance |
| Current game cannot name a hit region, tech result, or prone orientation | Add the smallest resolved presentation fact in Phase 2, from the owning subsystem; hurt volumes are unlabeled and may be portal-cut, so classify accepted contact or carry semantic metadata. | Phase 2, not Phase 1 |
| Runtime visual joint rig is absent on Polygon | Use existing sampled clips first; defer arbitrary live articulation. | Phase 3 only |
| Sprite authoring lives in a submodule | Make art changes in `tools/ambition_sprite2d_renderer` at its own source authority, run its own test suite, then update the superproject pin according to repository policy. | Packaging and integration, not art design |
| New pose looks good in the editor but unreadable in play | Review `high`/`ultra` contact sheets, then compare at the 128x192 authoring frame size and at actual Smash camera distance; review timed gameplay clips. | Every visual acceptance gate |
| Early polish hides missing art | Do not substitute cross-fades, rotation of one generic hit pose, or procedural wobble for a missing silhouette. | Phase 1 |

## Source index and reproducible checks

**Melee reference:**

- `/home/joncrall/code/melee/src/melee/ft/kinds/ftCommon/forward.h` - common motion-state vocabulary.
- `/home/joncrall/code/melee/src/melee/ft/ftmotionstates.c` - shared state table.
- `/home/joncrall/code/melee/src/melee/ft/kinds/ftCommon/ftCo_Damage.c:61-74` (`ftCo_803C5520`) and `:318-362` - damage-motion selection by ground/air, knockback level, and damaged hurtbox.

**Ambition source and owner docs:**

- `tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/devtools/polygon_keys.py` - the existing world-space pose generator (attack rows): `Key`, `sample`, eases, `Body`, foot IK, clip writer.
- `tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/data/fighter_motion_vocabulary.yaml` - long-term motion names and baseline-slot policy.
- `tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/data/motion/humanoid/{fighting_polygon_v1,fighting_brawler_v1,projectile_beast_v1}/` - measured pose and clip source.
- `tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/data/characters/{pointed_polygon,pugnacious_polygon,projectile_polygon}/` - rig bindings.
- `tools/ambition_sprite2d_renderer/docs/authoring/motion_ir_v1.md` - pose/clip contract, schema checks, and the Godot pose editor workflow.
- `tools/ambition_sprite2d_renderer/tests/test_motion_ir.py`, `tests/test_pointed_polygon_target.py`, `tests/test_pugnacious_polygon_target.py`, `tests/test_projectile_polygon_target.py` - focused authoring validation.
- `crates/ambition_character_sprites/src/anim/mod.rs` - current semantic selection; CLIP1/CLIP2 own the request and binding gaps.
- `crates/ambition_platformer2d_core/src/movement/facts.rs` - authoritative movement facts, including `teetering` (and `skidding`, which is false for `AxisSwept` walkers).
- `crates/ambition_platformer2d_core/src/movement/knockdown.rs` - prone orientation and floor-recovery authority.
- `crates/ambition_combat/src/hitbox/mod.rs` - difference between overlap and accepted hit; `victim_pieces`.
- `crates/ambition_sim_view/src/pose_view.rs` (`BodyPoseView`: `vel`, `turn_secs`, `stop_secs`) and `anim_index.rs` - player and actor presentation readers.
- `docs/planning/engine/runtime-rigged-sprite-animation.md` and `semantic-part-rendering-and-ragdolls.md` - current art/render contracts and future rig work.

**Checks:**

- **Clip-alias audit:** use the committed `devtools/clip_alias_audit.py`.
  It compares ordered keyed states and reports timing differences. It does
  not prove visual quality or runtime selection.
- **Source validation:** `motion_ir_v1.md` documents `motion_ir_tool validate`, the generated Godot pose-sheet workflow, and its headless export round-trip check.
- **Publication:** the existing renderer, target tests, and the renderer submodule's own suite. Do not require a new art editor or a new animation schema.

## Definition of complete

This work is complete when a player can watch a normal Smash Siblings match and distinguish at least the following without reading UI or debug text: where a hit landed, which way a body was launched, which way a knocked-down body faces, whether a body is bracing for a floor tech, when a fighter is about to lose balance, and when a run ends in a hard stop.

The character may still have stepped frame transitions at that point. It should already **look like it is responding to the physical rules of a platform fighter**, not cycling through a small set of generic poses. Smoothness and secondary motion then make that visual language more natural.
