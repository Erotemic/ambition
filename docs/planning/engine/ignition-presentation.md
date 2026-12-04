# Generic ignition presentation

**State:** In progress. [Active queue entry](../queue.md#ignition--body-owned-fire-presentation).
**Owner:** [Render, animation and VFX](render-animation-and-vfx.md).
**Source review:** `b707ce3b2dba`, 2026-11-30 source export (02:37 UTC
archive label), and the separate equine fire-flight overlay. I0 checked
the source at `d9091a8a05` and recorded the
[native baseline](../../../dev/ambition_dev_measurements/summaries/ignition-mockingbird-baseline-20261204.md).

## Purpose and scope

Make a body look as if it catches fire. Give a game creator a good default
that needs no additional sprites, a small set of useful artistic controls,
and a way to select the effect from authored data or Rhai. The flames must
follow the actual animated body. They must look attached to it, not like a
campfire that moves with its bounding box.

The maintainer requests presentation first. **Ignition in this plan is a
visual effect, not a status effect.** A game can show fire when a boss takes
enough damage. A game can also show fire on a character that is not hurt,
a prop, or a vehicle. These uses do not establish combustion rules.

The first useful result is a generic effect on the existing Mockingbird
boss, another ordinary body with no custom fire artwork, and a body drawn
from parts. A second game must be able to use the same engine service with
its own look and script. No engine module must name an Ambition character.

Not in scope:

- Burning damage, heat, fuel, propagation, flammability, elemental
  resistance, smoke hazards, or automatic extinction in water.
- Status registration, status clocks, modifiers, condition graphs, flight
  grants, or a new gameplay state machine. Burning flight remains a game
  rule that selects motion and art independently.
- A general material graph, a particle-engine replacement, or a new
  extension runtime. Do not add a crate only to give this effect a name.
- Rewriting all existing fire sprites, creating a separate burning copy of
  every character, or migrating unrelated effects.

## Existing customers and source evidence

| Current implementation | Useful evidence and limit |
| --- | --- |
| [Mockingbird presentation](../../../game/ambition_content/src/presentation/mockingbird_sky.rs), `flames_of` | Phase 0 is off. Phase 1 selects red at strength 1. Phase 2 and later select blue at strength 1.35. Death selects zero. The shared ignition renderer now uses the frame the rig draws. |
| Original Mockingbird shader (`d9091a8a05`) | Its 18 search steps, reach of 0.42 sprite heights at strength 1, lean of −0.85, and two color ramps are the visual reference. The original quad is 1.9 times the sprite size. |
| [Boss conductor](../../../game/ambition_content_modules/src/mockingbird.rs) | Owns the actual phase progression. The existing fire follows its record; do not replace that policy with a generic health threshold. The fight's space scenery, attacks and movement must remain independent. |
| [Sprite FX](../../../crates/ambition_sprite_fx/src/lib.rs) and [quad placement](../../../crates/ambition_sprite_fx/src/quad.rs) | `sprite_frame_basis` and `place_anchored_quad` are reusable sources for image UVs, size and anchoring. Use the current animation frame, not a canonical preview or a second pose calculation. |
| [Rigged presentation](../../../crates/ambition_render/src/rendering/actors/rigged.rs) | `RiggedLocalSample` holds ordered part draws or a baked sample. It is the shared local appearance, after pose, blending and track selection. A root sprite is not necessarily the visible silhouette. |
| [Burning flying shark generator](../../../tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/targets/characters/burning_flying_shark.py) | Authored flames follow specific fins and tail parts. The final equine overlay also has flame tracks attached to the mane, hooves, tail and horn. These are useful artistic alternatives, not a reason to require new animation rows for all ignited bodies. The equine overlay is separate from the audited base snapshot. |
| [Lightning ports](../../../crates/ambition_combat_port/src/lightning.rs), [lowering](../../../crates/ambition_boss_encounter/src/conduct.rs), [line presentation](../../../crates/ambition_render/src/lines/mod.rs) | `LightningAuraPort` is presentation-only. Rhai renews a named lease on the calling body. The engine resolves the look and owns the visual lifetime. This is a useful request model, not a requirement to use line geometry for flames. |
| [Boss stage feedback script](../../../game/ambition_content/rhai/boss_stage_feedback.rhai) | Existing Rhai code declares feedback requests and uses `this.requests.push(request(...))` in `boss_conduct`. [BossConduct](../../../crates/ambition_boss_special_port/src/conduct.rs) already provides `health` and `alive`. |
| [Actor glow](../../../crates/ambition_render/src/rendering/actor_glow.rs), [planar mesh preparation](../../../crates/ambition_render/src/rendering/planar_mesh.rs) | A reusable body-owned visual, quality choices, a shared quad, optional render installation, and camera bindings. Reuse these services where applicable. Do not infer that the Mockingbird shader already meets all portal, rigged-sprite or device requirements. |

## I. The creator's experience

Make the common use short. A creator must be able to select an existing look
and set its strength without knowing texture sizes, atlas UVs, emitter counts,
shader uniforms, render entities, or the body's sprite implementation.

Rhai example for the `ignition` alias:

```rhai
fn declare() {
    #{ provider: "my_game", key: "boss_fire_example",
       schemas: [],
       entries: [#{ key: "fire", phase: "boss_conduct",
           trigger: #{ port: "boss_conduct", selector: "my_boss" },
           reads: [], writes: [], requests: ["ignition"], limit: 1 }] }
}

fn fire() {
    let boss = this.trigger;
    if !boss.alive || boss.health > 30 {
        this.requests.push(request("ignition", #{
            key: "rage", intensity: 0.0,
        }));
        return;
    }
    let cold = boss.health <= 10;
    this.requests.push(request("ignition", #{
        key: "rage",
        look: if cold { "my_game.cold_fire" } else { "fire" },
        intensity: if cold { 1.35 } else { 1.0 },
    }));
}
```

The example uses integer current health. The Mockingbird uses its conductor's
phase record. The example needs a boss with the selector `my_boss` and a
prepared look named `my_game.cold_fire`.

A native game plugin must be able to submit the same typed visual intent.
An authored always-burning body or scenery object should select a prepared
look with a default intensity without requiring a script. Use the existing
provider/content preparation path for that binding. Do not add a distinct
permanent-fire renderer. Defer the exact authored family registration until
its owner is selected; the contract is one resolved look and one source of
visual intent.

For a move, the same request should eventually be available in
`technique_execution`. That lets a game author show self-ignition, charge
flames, an extinguish animation or other presentation from the move's own
state. Prove the boss path first, then offer the same operation in the
second phase with its own tested timing and access grant. Do not route a
normal actor through a boss component to obtain the effect.

### Proposed look data

Offer one usable built-in `fire` look. Supply at least a hot orange and a cold
blue look in the initial demonstration. A game may register additional named
looks, including black-and-white Void fire, stylized magical flame and a small
candle-like flame. A look is an authored presentation definition, not an
attack, a status, or a damage type. Games may select their own default.

Use the existing typed content-pack compilation, reference validation and
selected-generation publication. The exact RON syntax and schema registration
below are proposals, not existing content files:

```ron
(
    id: "my_game.cold_fire",
    palette: (
        edge: [0.02, 0.05, 0.55],
        middle: [0.05, 0.36, 1.0],
        core: [0.42, 0.86, 1.0],
    ),
    reach: 0.42,
    lean: -0.85,
    flow_speed: 1.0,
    rim_strength: 0.7,
    body_glow: 0.15,
    rise_s: 0.6,
    fade_s: 0.4,
)
```

Document colors in one space (linear RGB for the proposed values); handle
render-target color conversion in the renderer. Reach is in visible body
heights for the default silhouette look. Lean is horizontal displacement per
unit of rise in the selected effect frame. Use dimensionless speed and
intensity multipliers. `rise_s` and `fade_s` are presentation seconds. Give
all fields defaults, so a game needs only a name and the fields it changes.
For example, a palette-only variant must not need to duplicate the shader.

Keep the initial vocabulary small: palette, reach, direction/lean, flow speed,
rim/glow, and easing. Add flame shape, tongue size, embers, smoke or light
only after a visual example shows that the existing controls are insufficient.
If embers or glow are added, use the existing VFX and quality services; do
not make them mandatory. Permit more authored styles later without requiring
an unrestricted custom shader API in v1. A game with a genuinely different
visual can use a native presentation plugin through existing engine seams.

Validate finite values and bounded ranges, color channels, known look IDs,
reference targets and conflicting definitions. Choose safe bounds with the
actual shader and measured supported-device budgets. Do not silently accept
an invalid look. Retain the last valid prepared generation on a failed reload.
The renderer uses a resolved look, not a new string lookup or asset load for
every call from Rhai.

## II. Authority and runtime contract

Follow the [simulation/presentation seam](../../concepts/sim-presentation-seam.md)
and [extension domain contract](extension-domain-contracts.md).

```text
existing game rule / authored visual binding / Rhai
    -> typed ignition visual intent (subject, source key, look, intensity)
    -> validation and current visual source reconciliation
    -> resolved appearance and current body sample
    -> optional renderer realization (generic / authored / both by region)
    -> existing room, order, portal and view consumers
```

No arrow returns from fire presentation to gameplay. The game owns the rule
that asks for the effect. The engine owns its realization and removal. Use
`ambition_vfx` for the dependency-light presentation vocabulary and the
existing pure SDK port boundary for the request type. Confirm dependencies
before selecting its precise module: the existing portable combat port hosts
feedback types, but fire must not require combat to run. An installed native
adapter submits the intent; the renderer must not import a game or scripting
runtime. Use an existing suitable owner rather than a new universal effect
framework.

### Request and lifetime

The proposed port is `ambition.feedback.ignition` v1, with Rhai alias
`ignition`. Its minimum request contains `key`, `intensity`, and an optional
`look` (the default look is `fire` for a new source). A request with intensity
zero retracts the source immediately as a target; visual fade-out is optional.
A positive finite intensity is the desired visual strength, not an event that
spawns additional fire. The engine documents and enforces the allowed range;
1 is the default appearance and 1.35 is the Mockingbird's stronger reference.

Use one refreshed visual source per `(live subject, producer, key)`. Repeated
requests replace or renew the source; they do not allocate another emitter.
The simple Rhai operation applies to the invocation's own body. A native
producer may target a live body or a supported prop with the usual authority
and lifetime checks. A future script target parameter needs an explicit
admitted reference and access grant; do not accept raw ECS IDs or find an
arbitrary named object across rooms.

Use the existing lightning lease as the first lifetime model. A script
refreshes the request at its normal invocation cadence. Specify a bounded
renewal grace in simulation time (initial proposal: two invocation ticks for
an every-tick entry), not in rendered frames or wall time. An unrefreshed
source expires; a zero request releases it without waiting for expiry. A
source must not expire because simulation is paused while the renderer draws.
If an owner uses a different cadence, its adapter must define the correct
refresh interval. A static authored request remains active for the live
occurrence's lifetime. An optional bounded timed pulse can follow after a
customer needs it. Do not add a persistent toggle state machine to solve the
first script example.

Several requests may target one body. Initially select one look and intensity
per body: the highest positive intensity wins, with an explicit stable
producer/key tie-break. Removal of that source reveals the next active source.
Profile-specific priority or layered composition can follow a real need. Do
not sum all intensities or spawn overlapping copies of the body fire. A key
from one source must not retract another source's request. Replace the
selection in the same presentation cut if the winner changes. Ease between
compatible palettes and strengths; do not restart the animation clock on
every renewal.

The visual cache and easing are derived. They do not enter rollback snapshots
or save data. The authoritative boss/module state or authored binding must
be sufficient to reissue the effect. Clear abandoned-future requests and
invalidate derived live leases when restoring a snapshot, room, session or
code generation. Reconcile from restored producers at the next valid input
cut, before the next resumed presentation of that cut. Test a rewind across
both ignition and extinction; do not keep a flame from the abandoned branch.
If the host presents a restored frame without running any simulation tick,
reconstruct the desired look from its restored published fact or suppress the
stale visual until a new valid fact is available. Do not infer gameplay state
from a render cache. If the simple message lease cannot guarantee correct
reconciliation, keep a small current desired-source projection of existing
producer facts; do not introduce a status component or save an emitter.

Retire all derived objects when their live subject retires or the scope is
replaced. Track the actual live identity and its room, not a character name,
feature string or room type. A portal crossing or room transfer follows the
existing body identity/lifetime contract. Do not create a separate effect
source for a portal image or an observer. Missing art waits for a valid
sample, and an unloaded effect must not block simulation.

### Port contract card

| Field | Contract |
| --- | --- |
| Operation | Request/retract a body-owned fire look; no health, collision, motion, ability or other simulation mutation. |
| Implementation | `ambition_world_port::ignition::IgnitionPort`, `ambition.feedback.ignition` v1, Rhai alias `ignition`. Runtime extension composition admits the request. `ambition_vfx::ignition` owns looks and intents. `ambition_engine_schemas` compiles `ignition_looks`. `ambition_render::rendering::ignition` applies the result to the current body frame. |
| Scope and grant | Calling body's live instance; source keys scoped to producer and subject. Native/authoring bindings use the existing occurrence authority. |
| Time | First `boss_conduct` after its read cut and before the presentation fact cut. Later `technique_execution` with the same intent semantics. Publish the active set once per cut; multiple sim ticks per draw must not multiply effects. |
| Read model | No new health query. Existing trigger fields or game facts drive requests. Intensity, optional named look and source key are visual data, not a status observation. |
| Ordering | Stable source selection described above; same-source final admitted request replaces earlier requests in the same cut. Presentation resolves ordering after body placement/pose. |
| Bounds | Keys use 1 to 64 ASCII lowercase letters, digits, dots, underscores, or hyphens. Intensity is finite and in 0 to 2. Each subject has at most eight active sources. The entry's declared request limit also applies. |
| Lifetime and failure | Refresh, explicit zero, expiry, owner retirement, failed admission diagnostics. An unknown profile is an error, not a silent substitute. No renderer on a headless host is a supported composition, not an invalid request. |
| Replay | Existing game state is authoritative. Discard future visual cache and transient requests, regenerate on restore/resimulation. No renderer entities or animation phase in save data. |
| Evidence | Script threshold fixture; source renewal/retraction; two live copies; rewind across transitions; headless equivalence. Include a defective double-spawn or stale-future case that the behavior test detects. |

## III. Visual realization

### The visual quality bar

A good effect has recognizable shapes: tongues of fire grow from real parts
of the subject, narrow and break up near their tips, flow continuously, and
remain attached as the pose changes. A bright core, saturated middle and
colored edge are more useful than a single translucent orange cloud. Keep
the face, limbs, equipment and attack telegraphs readable. A subtle windward
rim and body glow connect the effect to its source. The body must remain
recognizable in cold or monochrome fire. Avoid excessive bloom, smoke that
hides attacks, identical synchronized flames on every enemy, and a tiled
sheet sliding over the whole creature.

Start by moving the Mockingbird's shader into the engine presentation owner
and retaining its appearance. Replace hard-coded red/blue constants and
leftward wind with prepared look parameters and explicit frame direction.
Do not turn a shader's internal noise term into a gameplay fuel parameter.
Keep its alpha test, moving tongues, aspect correction, and correct color
output. Use a deterministic visual seed per live source to vary the noise;
no simulation RNG is required. Define gravity-relative up as the default
where body gravity exists; allow world-fixed or body-local direction when
requested. Wind and motion lean may be visual inputs, not physical forces.
Use the subject's current rendered size and reference frame, including
mirrored/rotated portal appearances. A facing flip changes anatomy, not
necessarily wind direction.

### Three ways to obtain a good flame source

1. **Generic baked sprite:** Resolve the image and atlas subrect of the
   currently visible sprite, and use its alpha. Use `SpriteFrameBasis` and
   the shared anchored-quad placement. Correct trim, flip, opacity, and
   aspect. The sample must not leak from adjacent atlas cells. Expand the
   effect bounds only as far as the look needs; do not clip the tongues.
2. **Generic rigged body:** Read the current `RiggedLocalSample`, not the
   root's invisible or provisional sprite. Reuse its part transforms and
   order. For the first body with no fire artwork, compare a compact
   combined silhouette mask with a bounded set of flames on sampled
   visible regions. A mask must be current-pose coverage, not a full
   color re-render or a per-frame baked sheet. If a mask is necessary,
   use a reusable transient/pooled target with capped resolution and no CPU
   image readback. Do not apply an expanded full-screen shader to every
   limb. The chosen method must work on thin appendages, wide bodies,
   overlapping parts and hybrids that switch between parts and baked rows.
3. **Authored regions:** A game may choose semantic attachment points or
   part tracks for flames on a mane, tail, fin, horn or hoof. Use the existing
   part/landmark vocabulary and current sampled poses. A small shared flame
   asset can be transformed at those points; a character may use its
   already-authored flames instead. Explicitly select generic, authored-only,
   or non-overlapping mixed regions. A body with authored flames must not
   also receive an automatic duplicate fire silhouette. Do not infer this
   solely from a row name such as `ignited_idle` or from a character name.
   Keep animation selection independent (the existing `drawn_row` request
   is an example of a presentation operation, not a new flight permission).

Do not require an author to add fire attachment points to get the generic
look. The optional authored approach is for meaningful artistic control,
not a prerequisite for engine ignition. The burning shark and new equines
can keep their art until a real preview establishes that a shared effect is
better. In a later game-specific integration, the same ignition request can
select the already-prepared authored look while the game independently grants
flight and picks the correct poses.

### Placement and portals

Use the normal body-owned appearance lifetime (`PresentationOf` or the
appropriate existing equivalent). Join `BodyOwnedDrawableSync` and the
shared placement-to-realization ordering, then the folded/carry and view
consumers. See [appearance order and 2.5D](presentation-order-and-25d-rendering.md).
Resolve local slots (body rim, behind/over body, below hit flash) rather than
add a global z constant. A rider's fire remains in its containing appearance
slot and cannot cover a vehicle panel meant to be in front of it. The
Mockingbird's current 0.7 z bias is reference behavior, not the new API.

Use the shared portal-aware drawable/material road. Prove that the chosen
shader or sprite realization is clipped, transformed and carried correctly.
A shader that samples an atlas and synthesizes pixels beyond the source
sprite cannot be represented by declaring that original atlas rect alone.
Do not claim that `DeclaredFrame`, `PlanarMeshSource`, or the card material
adapter alone supplies all portal behavior. If the current consumer cannot
express it, repair that shared seam or use a correct supported realization;
never add a fire-specific portal pane compositor. Test near-side, far-side,
partial transit, two panes and mirror/gravity orientation. With two observers
or split screen, both consume the same source and pose; their draw copies
never become independently authoritative. Keep the optional 2.5D adapter
on the same appearance sample; do not require it to ship the 2D pilot.

### Quality, time and cost

Use `PresentationTime` and existing resolved visual quality, with appropriate
room pause semantics. Ease height and palette on the presentation clock; a
request does not advance a separate clock per render view. The source lifetime
is governed by its valid input cuts, not by ease duration. Reset or resample
presentation on a discontinuity rather than keep old positions or flames
from the future. Let residual fade end in a bounded time. A paused pose must
not drift because of a hidden wall-time clock.

Start with the existing silhouette shader at the reference quality. Its 18
alpha search steps, noise evaluations and enlarged quad have a real fragment
cost, especially on large bosses and when several effects overlap. Measure
before choosing budgets. Lower tiers can reduce search/noise samples and
use a small shared flame atlas or a bounded anchored sprite representation
when shaders are too costly. Preserve a recognizable flame silhouette and
color cue at the cheapest supported tier; embers, glow and smoke are
optional. Do not require dynamic lights, HDR, compute, or a high-end shader
feature to show basic fire on Android/web. Validate the actual supported
backends, not only shader compilation on desktop.

Do not allocate a new full body texture per flame frame, per observer, or
per request. Share shader programs, geometry, palette definitions and flame
rasters. Keep instance data small and update only what changes. If a rigged
mask is needed, track its cost and pool lifetime explicitly. Suppress work
when no active or fading sources exist; do not scan the whole character roster
in dry rooms. Release resources after retirement and when quality changes.
Keep an explicit count of active subjects, realized drawables, parts/masks,
texture bytes, draw calls and CPU/GPU time. Quality selection must not change
script admission or the simulation.

## IV. Make it easy to author and inspect

The creator must be able to discover valid look names, defaults, field
ranges, and units without reading the shader. Use the existing schema and
content-inspection surfaces; see [agent-native authoring](../../concepts/agent-native-authoring.md).
A missing look or part must identify the requesting provider, body and field.
Expose the effective look, winning source, resolved intensity, presentation
mode, and quality fallback in the relevant existing inspector/diagnostic.
Do not create a second catalog of visual definitions.

Provide a small preview fixture with a dropdown or existing inspector control
for look and intensity, and an on/off toggle. It should show a baked sprite,
a moving rigged character, a plain wooden prop and a large boss against light
and dark backdrops. It should scrub an animation and change the look while
it plays. A preview must run the same realization as gameplay, or be clearly
marked as an authoring approximation. Let a creator compare red, blue and
custom fire without generating sheets, editing Rust or rebuilding a game.
Use the existing development reload path for look changes. A malformed reload
must keep the previous valid look and report the cause. A standalone editor
is not required; first use an existing inspection/demo surface.

Authoring acceptance: a creator who has never edited the shader can (1) make
an ordinary body burn using the default, (2) create one named palette variant,
(3) make a Rhai boss switch to it on damage, and (4) see and adjust the result
without changing the character's sprite source. Include a short recipe with
actual commands when the API exists; do not publish the illustrative code
above as a working recipe before the port is installed.

## V. Implementation packets and closure

This is a focused owner proposal, not a second execution queue. Select a
packet in [the live queue](../queue.md) when work starts. Keep the work small
enough to inspect the art after each packet.

| Packet | Work and exit condition |
| --- | --- |
| I0 — baseline and boundary | Capture current Mockingbird red/blue fire in the real renderer, inspect the active portal/card paths and the rig sample. Record frame/device costs with and without fire. Select the existing vocabulary, prepared-look and native adapter owners. Complete the port card with exact symbols and bounds. No migration until there is a comparison baseline. |
| I1 — shared visual | Extract the shader and overlay from the game-specific owner, preserve its look with default/reference parameters, and bind the existing Mockingbird phase fact through the generic service. Add a non-boss body/prop witness without any bespoke fire artwork. Use the existing room/lifetime and optional renderer paths. Delete only the old flame-specific copy after parity; keep the sky and moon code. |
| I2 — data and Rhai | Register validated named looks, the short scoped request, and one authored always-on binding. Wire `boss_conduct` through the existing extension composition; use the actual conductor's phase, not sample thresholds, for the migrated boss. Add a small Rhai boss fixture using health thresholds and an alternate game look. Confirm headless admission and no gameplay change. Add `technique_execution` after its access/timing witness. |
| I3 — rigged art | Demonstrate generic fire on an animated parts-only body, then a hybrid. Compare the candidate coverage/attachment approaches with visual captures and cost. Support optional authored-region selection so the burning shark and equine fire do not double. Keep their existing generated art unless a measured change is useful. |
| I4 — quality and authoring | Finish cheap tiers, real portal/multiview tests, live reload, look discovery, preview and a concise creator recipe. Measure desktop and an available low-capacity/mobile target, and validate web/Android builds. Select limits from evidence. Record any untested device or renderer rather than call it supported. |

I1 verified the native red and blue phases at Medium, the fade after the
killing blow, and the same effect on the Sandbox breakables lab crate. The
old mesh could be visible while its source root had no picture. The shared
renderer asks the existing rig compositor for the current body frame. The
first rig pass put bands of fire above thin blades. The shader now gives
thin parts shorter tongues. I3 retains the thin-part quality and cost checks.

I2 verified Rhai fire on the boss trigger and on the press and release cuts
of an ordinary move. Headless gameplay traces match with and without the
request on each host. The Bridge Warden project prepares its own palette and
character binding. Invalid palettes, duplicate look names and unknown
characters fail content preparation. The native Bridge Warden capture also
shows its authored binding on the player.

I3 uses the current rig compositor cell at Medium and above. It limits the
fire quad to the current pose bounds. Low and Potato can use one visible part
with a shorter alpha search. A mixed look uses its named part and leaves
the authored flame tracks in the regular pose. The native captures show the
Mockingbird, the horse turning and walking on the floor, and the Bridge
Warden's shark fixture with its authored red flames and generated green
flame on the head. The shipped shark, unicorn and kelpie keep their existing
flame art. The gravity checks cover the conversion from simulation space to
the sprite sample.

### Required behavior and visual witnesses

- **Visual parity:** compare the real Mockingbird before/after, both fire
  colors, all its relevant poses, and extinction on death under its own
  script/game rule. Preserve its attacks, phase progression, sky and moon.
- **Independent of combat:** on an ordinary body, raise, lower and retract
  fire from an authored binding, native request and Rhai. Verify that health,
  collision, velocity, damage messages, capabilities, and gameplay outcomes
  do not change due to ignition. Repeat with presentation absent. An ignited
  horse does not fly merely because it looks on fire.
- **Lifetime:** repeat a request many times without increasing live effect
  count; change color without doubling the overlay; remove one of two
  sources; stop refresh; pause/resume; reset/despawn/reload. Verify two
  simultaneous room instances with the same authored body name remain
  separate. Rewind across both a phase change and retraction.
- **Pose:** a small sprite, a large wide sprite, a turning rig, moving limbs,
  flipped/trimmed atlas cells, a fading sprite, and a hybrid frame. Fire must
  stay connected to the actual silhouette or authored region. Verify a rider
  behind a foreground panel, hit flash readability, gravity rotation, portal
  transit/capture and split screen. Use actual captures, not only z arithmetic.
- **Authoring:** use the short Rhai request with an existing boss trigger;
  try a valid custom palette and an invalid profile; confirm useful diagnostics,
  last-valid reload behavior and no need for new character sprite rows. Validate
  a game outside Ambition's named content. Use the same profile across several
  bodies and avoid hard-coded character checks in the engine.
- **Performance:** compare a quiet room, one large burning boss, a small group
  of burning bodies, and a crowded Hall scene. Record baseline and delta for
  CPU presentation time, GPU/frame time where available, draw/instance count,
  atlas/mask allocation and peak resident memory. Toggle quality and retire
  the scene repeatedly. The no-source path must have no material work; repeated
  renewal must not cause growth. Use results to set limits, not invented FPS
  promises.

Prefer behavioral tests in the existing owner crates and real game capture
fixtures. No source-text guard for the word `ignition` or a test of a planning
file. When done, retain the compact receipt and move settled authoring and
ownership contracts to the appropriate system/recipe documents.

## Deferred decisions

- A mechanic can later define actual combustion and publish visual intent.
  That owner may choose to use the same effect, or a different one. This plan
  does not select a status-effect representation or impose a future dependency
  from the visual service to that mechanic.
- Decide whether to unify the generic shader with individual authored flame
  rasters only after visual and cost comparisons. Do not remove a better
  hand-authored look just because the generic service exists.
- Decide the final rigged coverage technique, optional rich lighting/smoke,
  and quantitative budgets from I0/I3/I4. These are implementation choices,
  not missing maintainer decisions needed to start I0.
