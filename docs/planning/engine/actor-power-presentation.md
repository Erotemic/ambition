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

Jon set the direction on 2026-12-22: an aura follows the body, not the
props, wings or weapons its art draws, and is made of layers that read that
one boundary. [The Wolfenstein fight and the shared aura](../game/wolfenstein-fight-and-aura.md#part-2-the-shared-aura)
owns the design and its first customer, Inugami Wolfenstein. It extends the
ignition work. Jon asked for Mallory's field on 2026-12-24, before the
Inugami's. Her field (R1) stands about her and rises beside her; it does not
hug her outline, so it takes a standing body and not the mask. The boundary is
built: a layer that hugs an outline reads it, and makes no second road.

## A0: what the sheets draw

The targets `mallory_malice` and `mallory_heart_of_gold` draw her body and
what touches it: the heart on her chest, the charge, contact and residue on
the limb that strikes, and the `transform` reveal (20 x 70 ms for Malice, 24 x
70 ms for Heart of Gold). A still picture has no game behind it, so
`still_field` in `_mallory_power_fx.py` draws one moment of the field there.

The arrival policy is existing gameplay: `cmd_transform` submits
`WearRequested`, `put_on` sets `CharacterForm`, and `TransformBeatPolicy`
(`crates/ambition_combat/src/transform_beat.rs`) holds her and makes her
untouchable for the row. The row shows the new form from its start.

A painted field must not come back into a sheet that has a live one. It was
70% of the picture area of each form, and 70% of the time to build it.

## R1: the live field (built)

`game/ambition_content/src/presentation/power_field.rs` draws it, and
`power_field/shape.rs` lays it out: two `FoldedMesh`es, behind and in front of
the body, inside its depth band, with no shader. `power_fields` in
`game/ambition_content/assets/data/ambition_rules.ron` holds one look for each
sheet, so a new customer is a row of data, and no code names a character.

- Lengths are parts of the standing height (`BodyFrameGeometry::standing_body`).
- The clock is the presentation clock. It pauses and slows with the world, and
  a change of animation does not restart it.
- The attractor is the sampled Lorenz trajectory, turned slowly about its
  upright axis, with packets that move by arc length.
- The field comes up with the reveal, goes with a death, trails behind a body
  that moves, and swells toward a strike.
- A low tier (`Detail`) draws no halo and fewer wisps and sparks.

Next here: one release ring in the world for each reveal, and the field of a
guard and of a held charge.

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
