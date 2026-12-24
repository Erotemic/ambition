# Remaining gameplay and authoring work

**State:** source reconciliation and unfinished findings at superproject
`9192714287d8932877e4406547bad4c850e5aecb`, sprite renderer
`be3279150eb51bb460490fe31d389058169cbdca`, and music renderer
`f972a9bc46e88a6fcaffb8b3405e395b0a892ccf`.

This page records work found during the architecture, gameplay, music, and
chargen reviews that was unfinished or absent from the engine plans. It also
corrects two stale interpretations that would cause new work to break landed
behavior. The existing owner pages keep their design and acceptance. The
[work queues](../queues/README.md) hold the execution order; this page is not another queue.

The review used committed source, prior deliveries, their retained evidence,
and small Python fixtures. It did not run Rust, a game, a new full character
publication, or audible playback. The archive excludes dirty work and generated
products. It cannot establish which omitted edits or asset bundles are active
on the maintainer's machine.

## What is applied

The review compared 201 document versions from 14 audit deliveries and one
reconciliation delivery. All 69 distinct planning paths remain present. Of
these, 62 exactly match at least one delivered version. The other seven have
their delivered version in reachable history and later edits that retain the
work or record its completion. No old planning overlay needs to be reapplied.

All 30 files in the cumulative chargen/Alice source delivery match the exported
renderer byte for byte. Commit `ca393ea` contains the last contact and attachment
pass. Later renderer performance work is present in separate paths. This proves
source integration; it does not prove a fresh game publication or playtest.

| Landed work to preserve | Receipt and boundary |
| --- | --- |
| Shared locomotion, action poses, weapon follow-through, return cut, thrust, and heavy cut | Cumulative renderer source is present. New rows still need deliberate content bindings where none exist. |
| Alice's Hash Collision and vertical aerials | Named contact cues, separate pin/launcher geometry, native body/pole hierarchy, and frame-annotation translation are present. [Renderer owner](../../../tools/ambition_sprite2d_renderer/docs/authoring/alice_fighter_poses.md). |
| Earlier engine audits | Architecture, portals, ramps, authored execution, replay, assets, combat, world objects, capture, mounts, scripted travel, autonomous crossing, and music are retained. Their open corrections are not implied to be implemented. |
| Sprite G1–G6 | Selected row preparation, resolved rest geometry, semantic point/box preservation, early tween policy, reuse, target preview, input observations, and atlas state reuse landed. [Owner](sprite-generation-and-iteration.md). |
| Recent publication memory work | Bounded manifest/reference caches, streamed history selection, retained frame facts, and sparse replay work are present. Real-store/GNU-ton cost and shared worker memory admission remain open in G4. |
| Existing native composition | Keep the script-first capstone, AC1/AC2, IR1–IR4, completed portal slices, part-first output, and MUS1–MUS4/MA1 receipts. New edge cases do not invalidate those results. |

The original Alice delivery recorded 66 passing focused tests and a 111-frame
native slice. Those are retained evidence, not a new test run at this snapshot.
The attempted current focused lane could not start because this environment has
no `pytest`; raster review also lacks `resvg_py`. No new test failure is inferred.

## Findings that need the missing contract

### Select geometry authority before interpreting an empty sample

**Owner:** [combat geometry](combat-model.md#preserve-an-authored-empty-geometry-sample),
with [CLIP3](../demos/smash-expressive-fighter-poses.md#clip3--preserve-source-motion-under-ruleset-retiming).

**Landed 2026-12-05.** All three steps below are done: `HitVolume::geometry`
names the source, Unauthored/Empty/Shape reach strike creation and coverage,
and Hash's pins state `Moveset` while its launcher states `Sprite`. A vfx tag
no longer chooses geometry. The receipts are in the owner. The rest of this
section is the finding that motivated it.

Before the fix, an Active volume with `vfx: Some(...)` requested native sprite geometry.
A successful result replaces its RON shape. An empty frame falls back to a
coarse sprite shape, then to the authored move shape if no sprite shape exists.
The source is selected once at the Active window's opening. Effect presence is
therefore also a gameplay geometry choice.

The landed Hash export uses this behavior deliberately. It has 16 frame entries,
no coarse parent shape, and a launcher hull in cells 6–8. Its two pin windows
open in empty cells 3 and 5, retaining the RON catches and Autolink reactions.
The launcher opens in cell 6. Damage remains 2, 2, and 10.

The older empty-sample plan said that every present empty frame must suppress
the volume. Applying that instruction without migrating geometry authority
would remove both Hash catches. The owner now requires the missing order:

1. Prepare the volume's geometry source explicitly: authored moveset geometry
   or the selected native sprite source, with any permitted absence rule.
2. For a native source, preserve **Unauthored**, **Empty**, and **Shape** through
   the sampler and combat bridge. Empty suppresses that native volume; it does
   not overrule a volume that selected moveset geometry.
3. Migrate Hash's pins to explicit moveset geometry and its launcher to native
   geometry before removing the old empty-to-fallback interpretation.

VFX continues to describe presentation. Removing a spark must not change a
volume's geometry source. Preserve canonical sheet metadata, mechanical
generation admission, shape conversion, hit-area rules, capture coverage, and
window-entry sampling. Image loading or a visual quality tier must not select
another mechanical answer. Simultaneous volumes that need different shapes
require explicit volume/source selection; a row-wide cue name alone cannot
provide it.

**First proof:** retain Hash's two catches and launcher, then select an actually
empty native Performer phase and prove no native strike or AI strike region.
Keep a static coarse source and a capture-only move as controls. Do not change
damage timing to conceal a source-selection defect.

Sources: [strike creation](../../../crates/ambition_combat/src/moveset/mod.rs),
[native sampler](../../../crates/ambition_sprite_sheet/src/frame_space.rs),
[character adapter](../../../crates/ambition_character_sprites/src/attack_hitbox.rs),
[Alice export](../../../tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/targets/characters/alice_v2.py),
and [Alice moves](../../../game/ambition_content/assets/data/movesets/alice.ron).

### Join contact cues to the prepared source clock

**Owners:** CLIP3, combat geometry, and
[expressive poses](../demos/smash-expressive-fighter-poses.md).

The new `ContactCue` separates contact intent from FX brightness and survives
adaptive sampling. It is not a runtime damage gate. Its half-open interval uses
display/source phase; authored one-shot pose samples use `i/(N-1)`, while the
move selects cell `floor(phase*N)`.

The live combat path uses `MoveSpec::phase_at(window.start_s)`. Until
2026-12-01 forecast coverage passed window seconds to the phase sampler, so
for Hash live selected cells **3/5/6** at its three openings and forecast
**2/3/4**. Both now pass `ClipPhase` and select 3/5/6 (measured 2026-12-02,
[CLIP3](../demos/smash-expressive-fighter-poses.md#landed-2026-12-01-the-forecast-samples-the-same-phase)).
The published `alice_v2` sheet on that checkout carried no per-frame Hash
track, so the geometry each cell selects is still unmeasured.

The earlier Performer example also needs correction. Its borrowed second jab
opens at 0.05 s in a 0.22 s source move. The current live path selects
`floor((0.05/0.22)*10) = 2`, an active source cell. The old calculation
`floor(0.05/0.04) = 1` no longer describes live combat. Forecast still selects
cell 0 when it treats 0.05 seconds as phase. Retire the old claim about the live
jab; retain the empty-sample contract with a correctly selected empty phase.

**Next slice:** use one source-phase interpretation at live and forecast
selection, then expose the prepared move/window/source map through the existing
inspection path. A native art review can consume that prepared result instead
of reimplementing ruleset retiming in Python. Compare contact intent and the
selected picture at each window opening. A changed ruleset may retime a move
while preserving its source beats.

Keep separate meanings for animation cues, Active windows, contact pulses,
accepted hits, and presentation feedback. A trail can span several frames; it
does not create a new hit pulse. A sampled hull remains quantized and held for
its accepted window; it is not continuous pole collision.

Sources: [forecast coverage](../../../crates/ambition_combat/src/authored_coverage.rs),
[cue contract](../../../tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/authoring/contact_cues.py),
and [Alice contact intervals](../../../tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/targets/characters/_alice_v2_contacts.py).

### Preserve required named draws through visual optimization

**Owners:** [runtime rigged sprites](runtime-rigged-sprite-animation.md) and
[sprite G3](sprite-generation-and-iteration.md#g3--preserve-semantics-through-visual-optimization).

G3's `track_geometry` fixes semantic point and box readers after merges and
splits. It does not supply the actual draw requested by a reader. The current
part-set answer matches exact optimized track names. Held-hand and worn-gear
readers ask for named draws and need their placement, not only their bounds.

A small current-source optimizer fixture merges `head+hair` and
`near_hand+glove` with byte-identical RGBA replay. Geometry records retain the
canonical tracks, but exact canonical draw matches become empty. A hierarchy
that protects those tracks retains the names. This proves the remaining
consumer contract; it is not a report that Alice regressed or that a particular
regenerated character has failed in the game.

**Next slice:** declare a real reader's required draw identity before lowering,
or preserve a resolved draw-membership/placement answer that the reader can use
after lowering. Start with one held hand and one worn attachment. A blind alias
to the complete merged raster is insufficient: the requested part can be the
second member, with another pivot, orientation, paint order, and membership.
Do not globally disable merging or split sharing. Preserve optimizations that
do not erase the selected consumer's answer.

**Acceptance:** the actual held-item or gear reader gets the same intended
placement before and after the allowed optimization. Include disappearance,
view change, and replacement. Preserve G3's point/box results and report the
draw/texel cost for the selected character. The existing
[PVS-2](runtime-rigged-sprite-animation.md#withdraw-part-answers-when-their-producer-retires) producer-lifetime work remains
separate: a correct named answer must also be withdrawn when its producer ends.

Sources: [optimizer](../../../tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/authoring/part_flipbook.py),
[part-set reader](../../../crates/ambition_render/src/rendering/actors/rigged/part_set.rs),
[held-hand reader](../../../crates/ambition_render/src/rendering/posed_hand.rs),
and [worn gear](../../../crates/ambition_render/src/rendering/worn_gear_visuals.rs).

### Complete the authored motion vocabulary through a real content binding

**Owners:** [expressive move capabilities](expressive-move-capabilities.md),
expressive poses, and the existing named-move content path.

The cumulative renderer includes return cut, thrust, and heavy cut rows. Adding
an `extra_rows` selection makes art available; it does not bind input, a cancel
route, or an AI option to the new move. `ItemSwingFact` also recognizes the four
ordinary directional swing rows. A new named row does not automatically gain
that held-item procedural behavior.

Use **Odile** as the first binding fixture: her generator already selects the
blade-grip family and her catalog uses the ordinary striker path. Add one
deliberate move through the current `MoveSpec` data and existing input/cancel
route. Verify which weapon art is native to the body and which is a separately
held item. Keep the same move on human and brain-controlled bodies. Then decide
whether the item-swing semantic reader needs a general extension; do not add
special cases for each new row name.

For Alice, the next pose review is down-smash `side_channel`, then neutral-air
`entropy_pool` and Elliptic Curve. Establish intended damage beats first:

- `side_channel` currently has **one** Active interval, 0.17–0.26 s of a
  0.56 s source move, although its art sweeps forward and backward. It has one
  `sweep` cue and a coarse hull. Splitting it into two hit windows would be a
  gameplay change, not a correction inferred from the drawing.
- `entropy_pool` currently uses its RON volume and has no native pole-contact
  cue. Do not claim that its spinning art already drives a pole collider.
- Review Elliptic Curve's source phase and its native operation before changing
  its entry/recovery pose. A more pronounced drawing must not silently change
  the accepted move or portal/travel result.

The first acceptance is a usable authored move in the built game, with its
selected pose, contact geometry, interruption, and feedback. Review a relevant
attack finish into the next attack's load; idle blends do not prove that join.
Keep the existing
no-engine-recompile content path; a roster-wide art pass is not its prerequisite.

Sources: [weapon authoring guide](../../../tools/ambition_sprite2d_renderer/docs/authoring/chargen_weapon_poses.md),
[view facts](../../../crates/ambition_sim_view/src/facts.rs), and Alice's moves
and contact table above.

### Extend native movement ownership to held velocity drives

**Owner:** [TR1](scripted-travel-and-navigation-execution.md#tr1--retire-the-accepted-scripted-walk).

Commit `b8509239` adds `CommandedVelocity` and `ambition.boss.drive` for A NEW CAR.
The body still uses ordinary movement, walls, and portals, and the component is
registered for rollback. Preserve that capability. The drive is held until a
new request or explicit release; it is not a one-tick impulse.

The accepted native component keeps only velocity. `Submitted` already carries
entry, invocation, target/state scope, and optional occurrence, but the adapter
does not retain the issuing use. Script reload replaces extension records and
remints session content without rebuilding live bodies. A removed issuing entry
can therefore leave its old native drive active. The normal car script updates
its drive each active tick; this is an exposed ownership path, not an observed
failure of its shipped fight.

Two local cases refine the same missing contract. An absent drive followed by
start/stop in one drain can retain the queued start; an existing drive followed
by stop/start can lose the new value to deferred removal. With walk and drive
both present, walk clears attack policy before drive wins movement. Releasing
drive can also reveal the older walk without a new admission.

**Next slice:** extend TR1 to both walk-to-mark and held-velocity policies.
Retain the admitted issuer/use and target. Resolve the effective command before
its movement and attack policy. Apply a local batch against its effective state,
then publish the component result. Define replacement, cancellation, and any
intentional resumption. An old release or retired entry must preserve a newer
accepted command, even when its values are equal.

**First proof:** submit a drive through the real script port, remove its issuer
through normal reload, and check retirement before the next eligible control
cut. Cover local start/stop ordering and walk/drive composition at this owner.
Keep the car's native movement/portal fixture and GNU-ton's retained
finale/reset association. Rewind within a generation; a code reload establishes
an admitted new baseline. Work stays proportional to active commands and uses
the ordinary integrator once.

Sources: [drive adapter](../../../crates/ambition_boss_encounter/src/conduct.rs),
[native command](../../../crates/ambition_characters/src/control.rs),
[control acceptance](../../../crates/ambition_platformer2d_actor/src/control/acceptance.rs),
[submission identity](../../../crates/ambition_extension_host/src/exec.rs), and
[reload publication](../../../crates/ambition_extension_host/src/reload.rs), with
[live session admission](../../../crates/ambition_platformer2d_runtime/src/extension_composition.rs).

### Resolve environmental sound from the listening subject

**Owners:** existing local-view resolution, audio environment, spatial SFX, and
music mix. This is the concrete follow-through to the music review's listener
audit trigger.

Spatial listeners follow each local view's resolved subject/position and live
room. Underwater mixing instead reads `PrimaryPlayer`, the home/save avatar,
then changes one global music/SFX multiplier. A dry home body and a submerged
possessed or spectated body can therefore produce the wrong acoustic mix.
Two local listeners in different environments also have no explicit
environmental combination policy.

**Next slice:** derive acoustic state from the same resolved listener and live
room used for spatial eligibility. Start with possession and an explicit
spectator subject. Define view removal and absent-subject behavior. For the
single music bus, make the chosen local listening authority explicit. For
spatial SFX, combine distance, room, and environment per eligible listener
before selecting one voice's audible gain. Do not make a dry listener inherit
another listener's global underwater term.

Preserve highest-eligible-gain mixing, room isolation, user mute/gain, current
music transition envelopes, and exact loop owners. Work scales with local views
and active voices, not every body or dormant room. This correction does not
require the separate direct-Kira low-pass backend project.

The same owner has a small timing defect. `AudioEnvironment::advance` says it
uses a frame-independent finite linear step, but applies
`wetness += (target-wetness) * clamp(dt/duration)`. One full-duration step reaches
1; two half-duration steps reach 0.75; zero elapsed time snaps to the target.
Choose the intended finite transition or analytic response and make equal
elapsed time agree with that definition. Positive-duration transitions do not
advance at zero elapsed time. Keep wall time, including pause and bullet time.

**First proof:** swap dry/wet home and followed bodies, include a spectator and
two same-coordinate rooms, then remove a view. The chosen listener policy and
room isolation must hold. Check equal elapsed time in different partitions,
target reversal, zero dt, user mute, and unchanged-gain suppression at the
existing owner. These are source-derived cases, not an audible capture.

Sources: [environment](../../../crates/ambition_platformer2d_audio/src/environment.rs),
[listeners](../../../crates/ambition_render/src/rendering/audio_listeners.rs),
[local views](../../../crates/ambition_sim_view/src/local_view.rs), and
[spatial mixing](../../../crates/ambition_sfx/src/spatial.rs).

### Emit gate contact sounds from accepted passage edges

**Owners:** native zone passage, its presentation projection, and existing
confirmed sound delivery.

`PassageViews` drops body/occurrence identity when it publishes ripple rows.
Gate audio remembers the number of swallow/emit ripples and emits a contact
sound only when that number increases. If A finishes while B starts between
presentation observations, the count can remain one and B's membrane cue is
lost. A phase wholly between observations is also absent from sampled state.

The generic `WORLD_PORTAL_ENTER` already emits when passage begins. The finding
concerns the later `WORLD_WORMHOLE_ENTER/EXIT` membrane-contact cues. Keep their
authored timing distinction; this does not establish that all travel is silent.

**Next slice:** retain state for the open-gate hum and publish accepted phase
edges for transient contact sounds. The native passage owner has phase/time,
room, a confirmed-frame boundary, and a sound writer. Use that existing path or
an equivalent retained occurrence projection. Adding only a body ID to a sampled
active set is insufficient when the same body starts a second use between reads.
Define late visibility explicitly so old contacts do not replay when a gate
becomes visible.

**First proof:** replace A with B at equal ripple count; repeat the same body's
passage; cross the contact threshold during several simulation steps before one
presentation update; interrupt before contact; retire a room or replace the
audio context. Each accepted
contact reaches delivery once, without speculative/replayed duplicates. Keep
already-open hum behavior and stop the exact hum on closure/removal. Backend
family, retrigger, and voice limits may still combine or reject dense requests.

Sources: [passage projection](../../../crates/ambition_sim_view/src/passage_view.rs),
[gate audio](../../../crates/ambition_render/src/rendering/gate_portal_audio.rs),
[native passage](../../../crates/ambition_platformer2d_session/src/rooms/passage.rs),
and [begin-passage cue](../../../crates/ambition_platformer2d_session/src/rooms/systems.rs).

## Native pose quality and cost still need a product pass

Alice's derived hierarchy, stable effect tracks, and frame-annotation operation
are landed. Keep their measured limits when extending them. The controlled
45-frame comparison stayed on one page but changed 385,792 to 457,728 packed
texels (**+18.65%**) and 47 to 54 peak draws. The final 111-frame slice had zero
primary-grip gap in 376 fractional samples and 33 clip blends, and a maximum
actual glyph-pivot gap of 0.4276 published pixels. Those blends joined idle
and carriage-return poses; they did not validate attack-to-attack combos.
These are the prior native publication results, not a timing or whole-cast
benchmark.

The secondary hand remains an independent rigid chain. Its worst sampled Hash
axis distance was 7.03 published pixels, while the actual hand and pole rasters
still overlapped. Generic pose-audit findings remain. Do not describe this as an
exact runtime two-hand constraint or silently loosen IK limits to remove a
diagnostic. Correct unreachable authored poses; extra samples can resolve
sampling error, but cannot remove a solver branch limit.

The weapon guide records two unfinished contracts. Support-hand spacing
interpolated to zero moves the assisting hand onto the main grip before release;
two-handed staff support needs a deliberate release/blend rule. Intentional
elbow/forearm-roll changes also meet the current 95% reach cap and branch
crossover threshold. More keys or requested pitch do not cross that limit.
Use explicit solver support and visible diagnostics for that motion. Keep the
optional new two-handed rows side-view only until the back-three-quarter
assisting-hand residual is reviewed. These belong at the existing rig and
[weapon integration boundary](../../../tools/ambition_sprite2d_renderer/docs/authoring/chargen_weapon_poses.md#next-integration-boundary),
not in per-character runtime workarounds.

Before a wider rollout, review the published parts under the actual selected
tween policy, at game scale, through view cuts, transitions, interruptions,
mirrors, and the selected quality profile. Source rig interpolation alone does
not prove the optimized output. Preserve semantic draw names and physical
chirality. Record draw/texel cost for each chosen family; do not turn the Alice
result into a blanket hierarchy or baking policy.

The smallest current product acceptance is Alice's revised moves in the game,
including interruption and feedback. The snapshot cannot prove that the matching
generated bundle was published. Use the existing selected-target regeneration
and capture workflow. No full-roster render is required for this acceptance.

## Earlier unfinished work already has an owner

These are retained open directions, not newly missing plans. Follow their owner
before implementation; the new findings above do not replace their priorities.

| Area | Remaining result and current owner |
| --- | --- |
| Contextual action and capability composition | Finish shared action selection, authored executor linkage, and complete intrinsic-form rebind at [ACT1/body execution](body-action-execution.md), [prepared facets](capability-linking-and-prepared-facets.md), and [extension domain contracts](extension-domain-contracts.md). |
| Script binding and reload | Preserve complete schema identity, returning durable state, [original cost admission](extension-domain-contracts.md#validate-each-cost-before-reduction), failed discovery versus removal, and retirement fanout in [extension state](extension-state-and-execution.md) and [content reload](content-generation-and-reload.md). Existing external Rhai/WASM/linked-Rust authoring remains built. |
| Native command results | Finish AC3 capture admission before reaction replacement, real world-post outcomes, and close-if-clear at [native completion](native-action-completion.md) and [world composition](reusable-authored-world-composition.md). |
| Contact and recoil feedback | Use one recipient-specific contact for accepted reception, recoil region, impact placement and sound. Preserve sampled room/portal charts and the earned reaction. [Contact-driven presentation](contact-driven-hit-presentation.md), with [combat outcome finalization](combat-reception-and-injury.md#publish-the-reaction-earned-by-this-hit). |
| Portals | R1–R7 retain whole-attempt/accepted-prefix state, mover-clock conversion, early history, exact obstruction, held-pair lifetime, one selected presentation sample, and demand-first window admission. [Portal review](portal-implementation-review.md). |
| Ramps and the dog | Reproduce the actual Hobford snag; align full-footprint support, admitted leg duration, supported trajectory, eligibility, and subinterval carry. Preserve flat-zone fast paths. [ECP owner](environmental-collision-profiles.md). Later ECB/quadruped/curved-ground work stays separate. |
| Simulation and replay | Carry gameplay dilation into action budgets; acquire/record admitted inputs once for the right population; restore native mechanism continuation keys. [Simulation owner](simulation-authority-and-determinism.md). |
| Capture, ride, and possession | Settle accepted relation changes once, suppress incompatible held motion, grant only the winning saddle's hold, and keep hidden foreign-room endpoints live during local replay. [Relations](relationship-endpoints-and-transitions.md), [control](control-authority-and-ai-policy.md), and AC3. |
| Scripted and autonomous travel | TR1–TR4 retain accepted command/Visit ownership and native results; XR1–XR4 transfer carried goods, admit the whole destination configuration, settle dormant obligations, and publish the history cut. [Scripted travel](scripted-travel-and-navigation-execution.md), [cross-room travel](cross-room-travel-and-custody.md). |
| Reconstitution and world objects | Keep local return timers consistent with retained session deadlines; restore creator mint sequences from the same admitted item horizon. [World residency](open-world-runtime-and-residency.md), [item continuity](item-recipes-and-live-continuity.md). IR1–IR4 remain completed. |
| Asset replacement and readiness | Retain the old drawable until its replacement is ready; converge every live room's parallax; invalidate readiness on selected dependency changes; withdraw ended part answers. [Assets A6/A7](asset-preparation-and-residency.md), [readiness](readiness-driven-room-transitions.md), [presentation](presentation-order-and-25d-rendering.md). |
| Music | MUS5 source/audience/lifetime, MUS6 missed-boundary rescheduling, MUS7 Inugami intro/loop and GNU-ton ring binding, MUS8 authored state selection. [Music review](music-gameplay-review.md). Keep native playback and MA1 receipts. |
| Source authoring and tooling | Complete SA1 motion-source edits, FX1 layer timing, A5.2 context/results, and L4.1 candidate edits at [prepared media](asset-authoring-and-prepared-media.md), [tools](authoring-and-tools.md), and [LDtk](ldtk-authoring-and-world-tools.md). |
| Generation cost | G1–G6 and the Alice sheet preparation are complete. Continue from the GNU-ton worker measurements. Reduce the lockstep atlas peak, reuse proof for unchanged draw sequences, and bound aggregate worker memory in [G4 follow-through](sprite-generation-and-iteration.md#g4-follow-through--bound-the-active-sprite-publication-working-set). Preserve replay tolerances and the normal in-memory path. |
| Runtime/build cost | Select setup from actual readers and measure the real consumer closure at [execution specialization](execution-specialization-and-work-selection.md), [data kernels](data-structure-kernels.md), and [build products](compiler-boundaries-and-build-products.md). File size or an empty output is not evidence of avoided setup. |
| Appearance and alternative renderer | Finish ordering/materialization at the existing [presentation owner](presentation-order-and-25d-rendering.md); keep 2D mechanics independent of 2D/2.5D appearance. |

Cross-version save migration remains deferred to 2027. Same-session reload,
rollback, and reconstruction retain their current obligations. No generic event
broker, second sequencer, universal rig, scene-editor parity program, or broad
crate split is selected by this reconciliation.

## Next investigation and implementation cuts

Within the current gameplay/authoring work, first use Hash and Performer to
close **source-phase agreement and explicit geometry authority**. This connects
the improved art to the geometry the game and brain actually use, and removes
the conflicting empty-sample instruction. Preserve the global queue's portal
and flagship priorities while taking that bounded cut.

The next audio investigation should trace **one accepted impact or landing and
one sustained authored ability** through cue selection, exact voice ownership,
interruption, body removal, pause, and confirmed replay delivery. Determine
whether data/scripts already express the full operation before adding a port.
This remains an investigation trigger; no missing impact or sustained-sound
implementation is claimed without that trace. Accepted-hit and landing feedback
already have native owners. A cue named `.loop` does not by itself prove an
owned held sound: current move FX and the script body-sound port submit ordinary
play requests. Use the existing native feedback and sound owners. Keep musical
cue/state selection under MUS8; add a sustained-sound operation only when the
selected authored customer needs that lifetime.

Oiler's `oil_geyser` is a bounded first customer. Its stream cue starts at
0.22 s; the source sound is 672 ms and the authored crest is at 0.88 s.
At normal clocks that finite clip ends at about 0.892 s. Its `.loop` name and
`stream_sustain` authoring hint therefore do not establish a broken or
indefinite loop. Check the intended behavior under interruption and ruleset
retiming first. If the sound should follow the accepted action, carry that
action's use and lifetime to the existing keyed loop owner; an old release
must preserve a new use. If the finite burst is intended, keep it finite and
state its cancellation policy. This product decision needs native playback.

The authoring hint is not a top-level seamless-loop declaration either. Keep
media preparation, finite playback and an action-held voice as distinct
choices. Native move occurrence already exists and reaches script submission;
the FX request and body-sound payload do not retain that use. A selected held
sound needs its body/provider, room and accepted use/slot at the existing
boundary. The current loop writer is presentation-only, so direct calls from
replayed simulation would bypass confirmed delivery. Carry accepted start and
retirement through that delivery before using the keyed voice owner. No new
action identity system or generic sound broker is required.

Start from [accepted-hit feedback](../../../crates/ambition_combat/src/util.rs),
[landing feedback](../../../crates/ambition_platformer2d_runtime/src/movement_fx.rs),
[move sound selection](../../../game/ambition_content/src/moveset_sound.rs),
[FX sound delivery](../../../crates/ambition_render/src/fx.rs),
[body sound lowering](../../../crates/ambition_abilities/src/extension.rs),
the existing [keyed loop executor](../../../crates/ambition_audio/src/sfx_loops.rs),
[Oiler's move](../../../game/ambition_content/assets/data/movesets/oiler.ron),
and [the stream sound](../../../tools/ambition_sfx_renderer/sounds/active/vfx/oiler/oil_geyser_stream.loop.sfx.yaml).

After that, bind one new weapon move through content, then review Alice's
remaining directional sweeps and spin with explicit gameplay intent. Each cut
should end with a usable game behavior, a concise native review, and measured
cost at the boundary it changed.
