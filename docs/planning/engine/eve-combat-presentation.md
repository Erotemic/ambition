# Eve combat presentation

**State:** OPEN for native integration and art review. The first local combat
art, acting/cloth pass, and three-quarter pose pass are supplied with this plan. Source baseline
`77525f8245a5` plus Eve Combat VFX V2, Combat V3 and the
existing Eve Smash kit. This is a presentation task, not a fighter rebalance.

Use [render, animation and VFX](render-animation-and-vfx.md),
[actor power presentation](actor-power-presentation.md),
[contact-driven hit presentation](contact-driven-hit-presentation.md),
[optical camouflage](optical-camouflage.md), and
[scene-color refraction](scene-color-refraction.md) as the owners of shared
engine behavior. This page describes the Eve customer for these systems.

## Visual vocabulary

Eve is a light, evasive, observant fighter. Her short-range physical attacks
should read as quick and precise, not as energy attacks comparable to Mallory
or Fia. Her innate optical concealment can distort light. It does not grant
a force field, teleportation, extra reach, or a second character form. Retain
her purple clothes, brown curls, blue eyes, and gold trim. Use warm ivory,
soft gold, rose, lavender, pale cyan and small spectral glints. The color
pattern is iridescent rather than flame-like. No large persistent aura.

| Move group | Motion and optical accent |
|---|---|
| Jab / forward tilt | Short palm release or elbow check, small pointed glints, fast decay. |
| Up tilt / up air | Rising palm, narrow curved spectral streak. |
| Down tilt / down air | Boot sweep or heel drop, compact arc following the foot. |
| Dash attack / forward air / back air | Directional wake at the active limb. The wake follows the actual attack direction, not always forward. |
| Forward smash | Two staggered palms, visible load glints, broad but short translucent prism fan on the lead palm. |
| Up smash / down smash | Stronger vertical or low swept fans. Do not add extra collision volumes. |
| Neutral air | Short curved trails on both extended hands, not a permanent shell. |
| Neutral special (Keep Back) | Two-palm check with a brief faceted fan, then the existing retreat. It is not a persistent shield. |
| Side special (Slip Past) | Forward lunge with narrow iridescent ribbons and, later, a short pose trail. |
| Up special (High Step) | Rising jump and reaching palm with a downward-tapered optical wake. Not a flight spell. |
| Down special (Conceal / Reveal) | A small activation shimmer that travels over the body. The runtime skin owns opacity and its direction. |
| Grabs / throws | Use the physical pose and accepted-contact feedback. No continuous energy aura. |

## A0: authored combat art supplied now

`targets/characters/eve_sculpted.py` in the sprite authoring submodule retains
Eve's existing sculpted head, body dimensions, and rig family. It
uses `_eve_prism_fx.py` to draw initially hidden local hand, elbow and boot
parts. The parts use the same skeletal depth groups as the limb. A strike
shows a light accent, a short curved wake and, for heavier attacks, charge
and fan art. The special moves have body-local movement ribbons or an
activation band. The existing move clock drives all opacity keys. The normal
idle and social rows have no combat glow. The authored motion has distinct
load, release, follow-through and recoil keys. Keep the existing move data
for active windows, launch, movement impulses and balance.

These accents show attack motion. They do not show a confirmed hit. The
existing generic contact feedback remains separate. The older volume-driven
slash art is not Eve's target visual vocabulary; compare it against this art
in the game and replace or suppress it when the authored motion and selected
runtime presentation provide readable coverage. Do not draw two large swing
arcs for the same release. `VolumeSpec.vfx` (in `ambition_entity_catalog`)
currently selects a `SlashKind` in `ambition_combat::moveset`, and the slash
is emitted at the active edge from the resolved volume. This is not the
accepted-contact event. Do not use it to emit the contact spark.

The local ribbons are attached to the actor. They do not preserve old world
positions. The down-special cue marks a toggle attempt. It cannot tell whether
that attempt was admitted, whether the target skin is already on, or how
far the shader fade has advanced. It is not a substitute for the optical
camouflage material. The offline preview cannot show actual world movement,
collision feedback, or the native GPU shader.

## A1: acting and cloth refinement (V3 candidate)

The next authoring pass keeps the existing move clocks, hit volumes, body
proportions, optical skin and V2 prism effects. It revises the compact guard,
planted weight shifts, low sweep, forward lunge, rising recovery, aerials,
charge holds, shield, dodge, and landing poses. Ordinary idle remains calm.
The published fight-idle and fight-walk rows are available to the prepared
animation selection; verify in native play whether the fighter actually uses
them instead of ordinary idle. Do not globally replace peaceful idle.

The combat concept suggests a knee-length dress and opaque dark leggings.
The V3 preview adopts that silhouette for the shared Eve sprite, with two
rear cloak leaves sewn beneath the original shoulder mantle. This is an
intentional art proposal, not a gameplay requirement or a new costume skin.
It replaces the former caution against shortening the ordinary dress for
this particular candidate: the author should compare peaceful as well as
combat views and can choose to preserve the longer ordinary dress in a
separate authored look if desired. The legs and underlying proportions are
unchanged; the opaque fabric uses the existing knee backing and articulated
leg art. The shortened continuous skirt still uses the shared coverage
solver. The rear cloak leaves have independent torso-attached pivots and
bounded, delayed rotation tracks using the existing secondary-motion helper.
The mantle shoulder underlaps retain their shared pose-dependent coverage.

Keep the physical acting distinct from cosmetic effects. The cloth, boots
and character must read even when the prism accents are disabled. Native
publication and camera-scale play remain the deciding review; the local
rig preview cannot verify in-game animation selection or collision contact.

## A2: three-quarter combat presentation (V4 candidate)

Eve uses the existing per-clip `Clip.view` publication choice. Sixteen direct
attacks (jab, forward/up tilts, dash attack, smashes, aerials and specials), charge holds,
fight idle/walk, shield, dodges, jumps and landing use `front_3q`. Ordinary
walk/run/dash, ankle sweep, ledge moves, grabs/throws, held-item motions and reactions that
need profile contact stay in their existing views. Preserve composed turns
and opposite-facing art. This choice does not rotate the stage or change the
move clocks, contact volumes, movement impulses or fighter data. The V3
shorter dress and the V2 prism effects remain. The earlier long-skirt art is
available from V2; a separate ordinary costume is not necessary for this pass.

The `eve_combat` expression profile uses the existing named face and viseme
channels. Focused brows, short effort grimaces, directional eye movements,
concern, surprise and subtle satisfaction are distinct. The attack poses select
these faces at existing keys. Speech and blink parts retain their native
channels. Eve-specific sculpt facial drawing uses the profile to paint
asymmetry, eye aperture and gaze without changing the shared face schema.
The neutral expression remains calm.

This is a character-local candidate for a wider combat view-selection review.
The oblique projection shortens some horizontal limb reaches. The guard
and palm attacks now use a far-forward/near-rear foot stagger to avoid
projected boot overlap; the rising palms extend to the side of the face.
Keep the ankle sweep in profile, and keep its boot above the planted sole. Review visual contact against the existing
hit volumes at gameplay scale; adjust pose intent where needed before changing
any gameplay geometry. Keep the side view for moves whose contact or motion
is less clear obliquely. A future shared presentation policy must also handle
idle/attack view transitions, turns, held-item sockets, planted feet, grabs,
ledge contact and effect direction. Do not interpret this as an orthographic
camera change or add a separate Smash character body. The world still uses
its normal 2.5D perspective camera. Retain existing visual timings, quality
tiers and mirrored part identities. Do not make an Eve-only runtime rule.

## R1: first native review

Regenerate `eve_sculpted` through the normal publication entry point. In the
Hall and Smash, check normal Eve and concealed Eve, the four specials, the
three charged smashes, a hit and a miss, both facings, and bright and dark
scenery. Use 2.5D perspective as the primary camera. Check the existing 2D
and orthographic paths for correct ordering. Keep the standing height and
contact volumes independent of the visible FX extent. Tune the art to fit the
current range and strike timing. Do not modify the physical reach to fit a
large flash. Verify cancellation, reversion, and the absence of residual
attack glints during normal locomotion.

The skirt uses the existing complete-shape drape and leg coverage system;
the mantle follows the shoulder. Review low kicks, aerials, recovery and
fast turning. If the pose is still stiff, improve actual follow-through and cloth motion.
Review the V3 knee-length dress and rear cloak candidate in ordinary and
combat poses. Do not expose a hidden limb by changing draw order without
geometry, or alter her body type just to show a kick. Retain the concept's
soft optical appearance.

## R2: motion in world space

Use the existing `crates/ambition_render/src/rendering/dash_afterimage.rs`
path as the first customer extension. It currently observes
`BodyMotionFacts::dashing`, copies the current prepared picture (including
native rig parts) on simulation ticks and fades copies at the positions and
in the rooms where they were created. The default tint and timing are constants.
The side-special impulse is not necessarily that dash fact. Add a prepared
visual contribution for the active move if needed. Use an admitted move
occurrence and its phase rather than input buttons or an NPC name. Make
profile values select tint, lifetime, spacing, density and emission extent.

For Slip Past, start with 2–4 pale lavender and cyan pose echoes, a short
lifetime near 0.15–0.22 s and reduced opacity relative to the general dash.
These are proposed tuning values. The copies must retain the pose, facing,
position and room/chart at emission. The trail must follow the actual movement
and not anticipate a displacement that the simulation does not perform.
For High Step, start with a tapered trail behind the rising body rather than
multiple full-opacity clones. Reuse the same source for all controllers.
Use the existing emitter, room/session, quality and replay ownership. Do not
add another dash renderer or attach an old pose to the current body location.

If the body is concealed, the trail must not contain a fully opaque Eve.
Use the current composed body or a declared optical silhouette treatment.
Keep the duration and density bounded. Stop emitting on cancellation or
move exit; let already released trails expire in their room. Check the
existing tick deduplication and rollback policy. Respect portal clipping,
gravity-relative frames and resolved appearance order. Do not insert effect
entities in simulation rollback solely to keep particles visible.

## R3: accepted-contact prism sparks and sound

Use the accepted-contact path in the shared contact-driven plan. Add authored
impact choices to the prepared presentation data if the current generic
feedback cannot express them. A small ivory core, 3–6 spectral angular shards
and a short warm-gold highlight should read as Eve's precise strike. A charged
smash can use a wider fan of shards. A miss still draws the local motion cue
but must not draw an impact on a nonexistent victim. Block and parry need
outcome-appropriate effects. Anchor the spark to the accepted recipient contact
in the correct room and chart, not the end of a guessed arm or the center of
an unrelated damage volume. Use the existing effect/particle paths and
portal-aware presentation instead of an Eve-only hit consumer.

Keep audio light and short: a cloth snap and soft high-frequency prismatic
chime for larger attacks, a short airy sweep for Slip Past and High Step,
and a quiet spectral shimmer on successful conceal/reveal. Use the existing
SFX authoring pipeline and semantic event route. Only accepted transitions
should play a success sound. No sound or spark grants invulnerability or
affects damage. Tune against the actual hit feedback and other actors.

## R4: integrate optical camouflage with the combat look

The existing `game/ambition_content/src/presentation/optical_camouflage.rs`
uses `BodyImageReader`, `BodySurfaceOverlay`, and a one-image realization of
the current picture. It attenuates the body and adds a prismatic alpha-masked
surface. Its fade runs on a separate presentation clock. The catalog skin
can be toggled by Eve's down special without changing the kit.

Review how the composed image includes authored FX parts. The camouflage
mask must represent Eve's physical body and clothing, not the transparent
space inside the large strike fan or trail. Where necessary, expose a shared
body-only mask/part selection and keep attack glints in the appropriate
separate body-owned draw slot. Do not double-attenuate detached effects or
allow a large spark to turn into a false refractive body. During stealth,
make the small release cues legible while retaining the intended concealment
of the actor. The active/reveal direction, gradual opacity, and actual
refraction are owned by the optical camouflage and ordered scene-color plans.
If the runtime activation band replaces the local band, disable the local
cue or reduce it to anticipation so the two effects do not compete.

Keep the existing first-pass concealment rules: no meter, no extra damage,
no invulnerability, no AI blindness and no automatic reveal. Whether attacks,
hits or competitive readability require automatic reveal, a meter or a
cooldown is an explicit gameplay tuning question after native play. Do not
infer it from the concept art or the strength of a shader.

## Deliverable and scope

Deliver the visible native R1 review first, then the world-space movement
trails and accepted-contact treatment. Reuse the common runtime seams and
make the authored values transferable to other characters. Keep the optical
refraction work in its existing owner document; it is not a prerequisite for
this local combat art. No new general effect system, new move, expanded
character roster, mandatory full-cast regeneration or extensive test suite
is part of this task. Use focused checks of timing, layering, lifetime and
actual play. Record any remaining visual defects in the appropriate owner.
