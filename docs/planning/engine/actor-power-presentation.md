# Actor power presentation: Mallory pilot

**State:** OPEN for runtime work. The first authoring pass is supplied with this
plan. Source baseline `afa7f7000eef` plus Floyd V4, Malice V1, Heart of Gold V2.

This is a concrete customer for [R3 in render, animation and VFX](render-animation-and-vfx.md#r3--persistent-emitter-reconciliation-only-with-a-real-customer).
It is not a second ability or modifier system. Keep the rules in
[render, animation and VFX](render-animation-and-vfx.md),
[actor effects and modifier composition](actor-effects-and-modifier-composition.md),
and [presentation order](presentation-order-and-25d-rendering.md).

## Visual intent

- Base Mallory has no chaos field. Preserve her approved character art.
- Malice: red/black turbulent waves rise from the lower body, bright packets
  move on a Lorenz trajectory, thin red sparks and dark red-rimmed motes move
  upward. The field is under her control, not a Void effect. Red is the primary
  color; use gold as an accent. Keep her face and attack silhouette visible.
- Heart of Gold: gold-white light originates at the chest heart; gold and red
  streams wrap around the body and broad waves move out from the center.
  Keep crimson hair and black cloth. The visual output is greater than Malice,
  with a more coherent rhythm. It must feel comparable to Full Void Fia without
  copying the black-and-white Void look. Use one master pulse for the heart,
  hair highlights, field intensity, light and outgoing wave.
- Keep the hair, costume, glasses, heart setting and skin in the character
  authoring system. Do not move this anatomy or costume into a shader.
- In game, use world-size effects. Do not scale the collision body, contact
  volumes or standing height to the outer aura pixels. Do not infer damage,
  stun, invulnerability or time dilation from visual intensity.

## The shared aura: a body boundary, then layers

**State:** direction set by Jon, 2026-12-22. It waits for the current
ignition (fire) work to land from its other machine; do not start before.

An aura follows the BODY, not all of the picture. A sword, a wing, a prop or
an effect that the character's art draws does not carry it. Three pieces:

1. **Which parts are the body.** The published part tables name their
   tracks: of 939 catalog sheets, 821 have named tracks (measured
   2026-12-22), for example `body`, `crown` and `far_wing` on
   `mary_o_v2_cosmic`, or `blade` beside `torso` limbs on `player_robot_v3`.
   No table says what a track IS. Add a role for each track (body, worn,
   held, wing, effect): a default from the shared name families, and an
   override in the character's own authoring where the name does not tell.
   The 112 sheets with no parts keep their whole outline.
2. **The boundary.** One mask for each drawn frame, of the body-role tracks
   alone, in the pose on screen. It is a view of the drawn art: it changes no
   collision, hurtbox or physics. Portals, mirroring and low tiers read the
   same mask. Ignition already samples a composed frame, or one named track
   (`IgnitionRegions`), so extend that road; do not make a second one.
3. **The layers.** A profile names layers that read the boundary: authored
   sprites behind and before the body, fire, lightning, a content shader, the
   screen ripple. A form names its profile. A layer that hugs the outline
   takes the mask; one that rises or orbits takes points on it.

The reference look is the Inugami's chase (Jon, 2026-12-22): the row
`ward_ring_green` of `wolfenstein_inugami`. A green flame with rising
tongues stands behind the head, bolts crackle over and behind it, and the
ward's spirits turn round it, over the red `SpiritAura` ripple. It is
authored as layers on their own clock, over whatever row the head is in.
Two limits show what the shared road must add: the flame is fitted to an
ellipse about the head at rest, not to its outline, and the game draws one
layer over a row at a time, so the ward and the lightning had to be baked
into one combined row.

**The first customer is Inugami Wolfenstein** (Jon, 2026-12-22): he is used
in the game now, so the work shows at once. The task is C3 of
[the Inugami's next work](../game/bosses.md#the-inugami--the-wolf-unsewn-jon-2026-10-20):
that flame on the drawn outline, with the bolts and the ward's spirits as
layers of their own. No other character starts before he works. After him, by
what each proves: Wolfenstein the man, whose lightning crawls on a box round
him today, and Eternal Cosmic Mary-O (the wings stay clear). Characters whose
aura is already approved change only when the shared road draws them as well.

An aura is made for its character. The shared part is the boundary and the
switching, never one look tinted for everyone.

## A0: authored witness supplied now

The sprite renderer targets `mallory_malice` and `mallory_heart_of_gold`
share `_mallory_power_fx.py` (under `targets/characters`). It provides
separate rear and front phase-bank art, tapered rising waves, arc-length
traveling packets on the existing Lorenz path, sparks and moving bands.
The bank uses the clip clock because that is the available authoring channel.
The art is deterministic and can be rendered without a screen shader.
The `transform` row is a short destination-form reveal, 20 x 70 ms for Malice
and 24 x 70 ms for Heart of Gold, with a charge pose, local light, release
rings and recovery. No new combat move or input binding is introduced.

Current source already supports this: `game/ambition_content/src/yarn_vocabulary.rs`
`cmd_transform` submits `WearRequested`; `crates/ambition_combat/src/wear.rs`
`put_on` sets `CharacterForm`, then `arrival_beat` uses an authored `transform`
row when present. `TransformBeatRequested` carries a `TransformBeatPolicy`
(`crates/ambition_combat/src/transform_beat.rs`). That policy currently holds
and makes the actor untouchable during the arrival row, and requests scale
1.0. This is existing gameplay policy; the added rows opt into it. The row
shows the new form from the start, not a timed old-to-new sprite swap.

This is a first playable visual implementation after local regeneration. The
per-row phase can restart or change speed when the actor changes animation.
The release rings are actor-attached in this product, not world-space
shockwaves. The authoring preview is not proof of native in-game presentation.
The runtime migration must remove these temporary limits, not add more
phase-bank rows to every actor. The same art must not be drawn twice.

## R1: persistent form-driven field, first in-game runtime slice

Implement the Malice field as the first customer, then Heart of Gold using the
same effect vocabulary. Find the current prepared character/form and body
presentation owner before defining the data boundary. `CharacterForm` is
already authoritative. Use the prepared catalog/form identity and the published
body pose; `ambition_sim_view::BodyPoseView` carries position, base size,
facing and gravity. Use the resolved appearance geometry if the drawn anchor
is more accurate than the body AABB. Do not look at NPC names, input controller,
Yarn node names, or the current animation string to decide if an aura exists.

Suggested authored profile shape (role names, not an imposed RON schema):

- form-to-look reference, layer/attachment and local coordinate system;
- field extent as a fraction of standing height, colors, glow intensity;
- trajectory sample geometry, packet count/speed/length and noise amplitude;
- rising-ribbon width, life, speed and turbulence, particle emission and cap;
- pulse period, curve, phase offsets and channel strengths;
- optional distortion radius/strength/tint and quality overrides.

Author data in the game or prepared presentation catalog. No character-specific
case in the engine. Preserve an effect instance keyed by the body occurrence
and effect source; update or retire it when the form, body, room or session
changes. Rebuild from source state after rewind. Advance continuous cosmetic
phase independently of the walk/talk/combat clip; agree on the presentation
clock for pause, replay and time dilation, with the existing simulation clock
for reproducible state-derived visuals where appropriate. Re-entering a form
can begin a new phase; changing idle to walk must not.

Use the existing CPU-built triangle road: `crates/ambition_render/src/lines/mod.rs`
produces `FoldedMesh` for line effects; `ambition_render::folded_mesh` supports
`Composite::Add` with a blended fallback. Build taper strips from sampled
curves in the declared body frame, publish behind/over-body geometry before
`FoldedMeshSync` and the final presentation consumers. Use `PartSource` and the
existing fold/material chart rules, not a second implementation of portal
clipping. See `VfxMessage::LightningAura` and its leased decorations as examples
of an existing persistent provider, not a requirement to call every energy
wave lightning. Preserve named local draw order; do not assign arbitrary large
Z values that escape the body's band. Add no separate aura collision entity.

Keep the curve buffers bounded and reused. Use a sampled numerical Lorenz
trajectory as shared immutable geometry, move short packets by arc length;
use deterministic parameterized wave functions for the rising ribbons. Measure
first with Mallory in the Hall. Use the same semantic source for lower tiers
with reduced sample counts/emitters. Do not require new GPU dependencies.

When the runtime field is present, publish the approved body art without the
external authored aura phase bank. The Python targets have named aura feature
IDs; verify how the current publication path exposes feature selection before
using them as runtime toggles. If the generated product cannot toggle them,
make the authoring product omit the temporary field once the runtime field
replaces it. Keep the on-body heart and glasses and the reveal animation.

## R2: real ambient light, distortion and particles

1. Reconcile `ActorGlow` on the actor's visual (defined in
   `ambition_platformer2d_shared_tangle::gameplay_presentation::glow`). It has
   radius in body heights, intensity, color, behind/over placement, offset,
   optional `GlowPulse`. Existing `CastsLight` is the dark-room light-map
   route; verify the renderer's supported light behavior in ordinary rooms
   rather than promising global illumination. Use separate visual contribution
   ownership so an existing player highlight is not erased on reversion.
2. Reuse `ambition_render::spirit_field::SpiritAura` and `SpiritFieldPlugin`
   for the first localized heat-like ripple, using a red tint for Malice,
   subtler gold tint for Heart of Gold. Inugami's content adapter
   `game/ambition_content/src/presentation/inugami_field.rs` already has
   add/update/remove reconciliation. Integrate with that plugin rather than
   install competing copies or let a different owner remove this field.
   It has per-camera source limits and quality policy. Use a new shader only
   if a measured visual problem needs it. A low tier with the pass off must
   still look powered up. Avoid moving the whole background or washing out UI.
3. Persistent particles: a bounded emitter with per-particle age, seed, local
   emission anchor and world-space or owner-local travel as specified. Retire
   on scope exit. For already released world particles, allow their declared
   lifetime to finish. Use the existing particle/folded routes and visual
   quality policy. Do not issue a one-shot burst per simulation tick just to
   keep an aura alive. A brief release uses `VfxMessage::Effect`/`Burst` (see
   `crates/ambition_vfx/src/vfx.rs`); `EffectOn` is the attachment alternative.

## R3: transformation choreography and sound

Keep the current arrival row as a useful first result. A full change needs a
source/destination transition with an admitted swap marker. Use the existing
wear transaction and `TransformBeatPolicy` / `TransformBeatRequested` and
existing application ownership. Extend the semantic contract if necessary:
source and destination identities, start tick, phase/marker, policy and
retraction. If the gameplay form changes immediately but the picture does
not, make that intentional and keep the presentation safe/readable. Do not
let two timers or an effect event race to change the actual form.

Starting cinematic targets (tune in play):

- Malice ~1.4-2.0 s: eyes ignite; red field builds and hair loosens; local
  flash at swap; a sharp expanding red ring and a crackle; confident open
  hands, then persistent turbulence.
- Heart of Gold ~1.7-2.4 s: Malice field gathers inward toward her chest;
  momentary stillness; heart ignites; costume/hair swap on the light peak;
  large gold-red wave leaves the body and stays in world space; field settles
  to a powerful recurring pulse. Use less intense/flashing alternatives at
  reduced visual settings. No forced global freeze or zoom for ordinary use.
- Create a separate short repeat-use transform and a quiet revert if the game
  needs them; no new combat move implied. The existing arrival policy grants
  untouchability. Decide combat timing/control/invulnerability intentionally
  when a gameplay transformation becomes available, not from aura brightness.
- Author sound in the existing SFX pipeline: rising noise/irregular electric
  texture for Malice; a low harmonic heartbeat, warm rising chord and release
  accent for Heart of Gold. The pulse and audio cues share the presentation
  timeline. One-shot cues must not duplicate on replay/rewind. Keep a bounded
  loop and fade it out on revert/room exit. Do not use a recording of an
  existing game's power-up as the asset.

## R4: playable effects exhibit and iteration

Use the existing Hall Mallory dialogue initially. Add a reusable debug exhibit
or authoring panel that selects any authored effect profile, can apply/revert
both forms, replay transform, pause/step visual time, compare low/high quality,
show art-only/field-only/combined, and adjust intensity, radius, turbulence,
packet speed, density, pulse period and shader strength. Keep a live preview
in gameplay view at normal camera scale; let the author export accepted
parameters to the owning profile. Do not make the exhibit a Mallory-specific
engine tool or regenerate character sheets for slider changes. Keep authoring
controls out of shipped progression. Check bright and dark rooms, walking and
turning, two actors, camera isolation, a portal crossing, revert and room exit.

## Acceptance and scope

Deliver visible gameplay early: first dynamic Malice field and Heart of Gold
pulse, then the glow/ripple, then full staged transform and audio. Use short
playable inspection captures and focused checks that establish ownership,
cleanup, loop continuity and quality fallback. No broad static story tests,
new universal effects provider, speculative full-cast migration or forced
redesign of already approved sprites. Defer the reported rear-view arm
occlusion defect. Fia and Mary-O are prospective additional customers, not
prerequisites. The power abilities and Heart of Gold's gameplay mechanics are
separate tasks.
