# Actor power presentation: Mallory pilot

**State:** the live field of Mallory's two powered forms is built. The glow, the
ripple and the sound are open. Keep the rules in
[render, animation and VFX](render-animation-and-vfx.md) and
[actor effects and modifier composition](actor-effects-and-modifier-composition.md).

## Visual intent

- Base Mallory has no field. Preserve her approved character art.
- **Malice:** red and black turbulent waves rise from the lower body. Bright packets
  move on a Lorenz trajectory. Thin red sparks move up. She controls the field, and it
  is not a Void effect. Red is the primary colour and gold is an accent.
- **Heart of Gold:** gold-white light starts at the heart on her chest. Gold and red
  streams wrap the body, and broad waves move out. It is stronger than Malice and has a
  calmer rhythm. One master pulse drives the heart, the hair highlights, the field and
  the waves. It must feel comparable to Full Void Fia, and must not copy her look.
- Keep her face and the shape of each attack visible.
- Hair, costume, glasses and skin belong to the character art, not to a shader.
- Effects use world sizes. They do not change the collision body, a contact volume or a
  standing height. Do not infer damage or protection from how bright a field is.

## The shared aura: a body boundary, then layers

Jon, 2026-12-22: an aura follows the body, not the props, wings or weapons that its art
draws. It is made of layers that read that one boundary.
[The Wolfenstein fight and the shared aura](../game/wolfenstein-fight-and-aura.md#part-2-the-shared-aura)
owns the design. Mallory's field stands about her and rises beside her, so it uses the
standing body and not the outline. A layer that hugs an outline reads the boundary.

## R1: the live field

`game/ambition_content/src/presentation/power_field.rs` draws it, and
`power_field/shape.rs` lays it out: two `FoldedMesh`es, behind and in front of the body,
with no shader. `power_fields` in `ambition_rules.ron` has one look for each sheet, so a
new customer is a row of data.

- Lengths are parts of the standing height. The clock is the presentation clock.
- The field comes up with the reveal, goes with a death, trails behind a body that
  moves, and swells toward a strike. A low tier draws less.
- Do not paint a field into a sheet that has a live one. `still_field` in the renderer
  draws one moment of it for a still picture.
- `cmd_transform` starts a form, and `TransformBeatPolicy` holds her and makes her
  untouchable for the reveal row. A second timer must not change the form.

## Open

- **A form in another colour has no field.** `power_field.rs` looks up `power_fields` by
  the target of the sheet. A palette sheet has its own target, such as
  `mallory_malice_v2_crimson`, and a palette stays through a transformation. Look the row
  up by the base sheet, and take the colours from the look.
- One release ring in the world for each reveal, and the field of a guard and of a held
  charge.
- `ActorGlow` on the two forms, and the local ripple of `spirit_field::SpiritAura`. Use
  the one plugin that exists. A glow or a ripple of another owner must survive a
  reversion. A low tier without the ripple must still look powerful.
- Sound: a rising irregular electric noise for Malice. A low heartbeat and a warm chord
  for Heart of Gold. Cues share the clock of the picture and do not repeat on a rewind.
