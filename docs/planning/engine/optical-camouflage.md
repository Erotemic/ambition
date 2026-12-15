# Optical camouflage: Eve pilot

Eve can conceal herself with an innate ability. It is not a property of the
hood or an upgrade from Mallory or Clause. The look must use her current body
picture. Keep the ordinary picture unchanged when the effect is off.

## First visual pass

`game/ambition_content/src/presentation/optical_camouflage.rs` uses the existing
body-image and body-surface seams. It asks for a composed image when a rigged
body needs concealment. The body fades to a faint picture, and an animated
material uses its alpha as a mask for prismatic facets, a rim and a moving
activation band. No external aura or new sprite sheet is necessary. The visual
clock is not the animation-row clock. The overlay has the room and session of
its body and is removed with that body or when concealment ends.

The Hall of Characters uses the existing art-only look route: the catalog skin
`npc_eve_camouflage` references the same sheet as `npc_eve`. The existing wear
request selects or clears the skin. This is a demonstration selector; Eve keeps
her character identity and kit. There is no stealth or perception rule. It is not necessary to give her a
second physical form.

The first pass uses transparency. The background seen through Eve is the
ordinary scene, not a sampled and displaced background. The local material has
both the planar and the card-view bindings. A body that cannot supply a
composed image keeps the faint body picture without the surface glints. Review
native rendering, the look switch, reversion, room changes and portal clipping
in game. The CPU reference preview is not a GPU shader or gameplay test.

## Smash pilot

Eve has an authored short-range fighter kit and a separate Smash balance facet.
Down special toggles `npc_eve_camouflage` through the shared form-change
request with `toggle_skin: true`. Admission requires a skin of the body's
current form. A second press removes the skin through the same wear operation.
The switch does not apply a new character kit or start a transformation beat.
The skin and the base use the same `eve_sculpted` sheet. The Hall uses explicit
selection and removal of the same skin.

For the first balance pass, the concealment has a move startup and recovery,
no attack volume, no meter cost, and no automatic reveal on attack or damage.
It is a persistent visual state until the next successful toggle (subject to
normal body/session lifetime). Do not give it invulnerability or change the
AI perception rules. Native playtesting must establish readability, control
feel, and the appropriate reveal and resource policy before adding such rules.

## Next runtime work

- Attach an explicit concealment state to the body and let the ability or AI
  toggle it if a gameplay state beyond the replayed art-only skin becomes
  necessary. Use the existing action/ability admission and replay ownership.
  The presentation reads the state. Reuse the same action in the Hall when
  that ability is available. Do not make a new kit or skin for
  each concealment strength.
- If the visual needs stronger refraction, use a scene-color source captured
  before the body and a body silhouette mask. Reuse the existing screen-pass
  and portal-aware presentation routes. Distort only the scene inside the
  silhouette; do not bend the foreground or UI. Test 2D and both card views.
  Keep the current prismatic transparency as a fallback when the device cannot
  supply the scene texture. See [ordered scene-color refraction](scene-color-refraction.md)
  for the renderer contract and first implementation slice.
- Optional: put a small pulse of shimmer on movement or detection. Consider a
  separate, subtle glint on the ordinary cloak fabric if approved. Do not add
  permanent concealment effects to the default character art.
- Decide detection, duration, resource cost, and whether attacks or damage
  reveal Eve as gameplay choices. The opacity of the visual does not set AI
  perception, collision, or invulnerability. Preserve her role as a quiet
  observer, not a powerful fighter.
