---
status: proposed
source_snapshot: 6b06136eb7d7
related_docs:
  - docs/planning/game/collision-guided-environmental-composition.md
  - docs/planning/game/art-and-ambiance.md
  - docs/planning/engine/presentation-order-and-25d-rendering.md
  - docs/planning/engine/render-animation-and-vfx.md
  - docs/systems/parallax-backgrounds.md
  - docs/systems/room-looks.md
  - docs/systems/audio-and-vfx.md
---

# Silksong playthrough observations and implementation plan

Collected December 15, 2026. These are maintainer observations during play, not claims about Silksong's internal implementation. Adapt the techniques to Ambition's own art, movement, and engine. Layer counts are visual estimates from one zone; they are not universal requirements. This document is a living backlog, not a mandate to complete every item before continuing game development.

## 01. Conceal exposed flat wall edges

**Observation.** Walls frequently have an overlapping decorative layer that hides the actual straight edge of the wall.

**Direction.** Default to dressing exposed vertical collision boundaries. Preserve deliberate architectural straight lines where they communicate construction or function; avoid naked collision rectangles. The visual boundary may project slightly into open space without adding collision. Keep climbable, hazardous, and solid boundaries legible.

**Implementation.**

- Extend the existing collision-guided environmental composition plan rather than introducing a second terrain system. `crates/ambition_render/src/rendering/terrain_skin.rs` already owns exposed spans (`open_edge_spans`, `open_spans`), terrain skin publication, and dirty rebuilds. Use exposed vertical spans as the placement guide.
- Add reusable frontal XY edge-dressing atoms to the existing terrain art pipeline (`tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/terrain/`) and publish through `RoomDressingPart` / `RoomDressingSet`. Include vertical runs, top and bottom terminations, corners, joins, and a few length/shape variants. Natural themes can use rock lips, roots, moss, or growth; built themes can use columns, masonry returns drawn frontally, beams, conduits, or trim. Avoid baked perspective.
- Compose a continuous structural edge first, then selectively overlap it with larger irregular accents. Avoid regularly spaced identical ornaments. Use stable room-space placement so the edge does not change when the camera moves or a room reloads.
- Preserve `TerrainKeepOut`, explicit `EntityArt` overrides, and dirty rebuilds when destructible terrain exposes new spans. Keep doors, hazards, ledge grabs, and wall-jump contact readable. Put noninteractive dressing off the actor plane where appropriate.
- Use the same vocabulary for platform ends and undersides where it improves construction. Do not force organic silhouettes onto engineered surfaces.

**First playable pass.** Dress one natural cliff and one architectural room, including a corner and an exposed platform end. Compare with the current room at normal camera scale; verify wall contact and doors still read correctly. Extend successful atoms across biomes rather than hand-painting every wall.

## 02. Increase far-background blur

**Observation.** The furthest scenery layers should be substantially more blurred than current Ambition scenery. Parallax and haze alone do not produce the desired separation.

**Direction.** Make distant silhouettes soft but still visible. Keep the actor, traversable surfaces, hazards, and important interactive objects crisp. Blur is a separate artistic control from tint, saturation, opacity, contrast, and haze.

**Implementation.**

- Start with `crates/ambition_render/src/rendering/card_view/{spatial_scenery.rs,scenery_material.rs,scenery_card.wgsl}` and the room-look/scenery authoring path. The inspected material already carries tint and haze, with separate core and card materials; it does not expose an explicit blur parameter. Trace the existing scenery specifications before extending them.
- Add a backward-compatible authored blur/softness control (default zero) with room-level defaults and per-layer overrides. Prefer a screen-space apparent radius or a documented equivalent that remains predictable under camera zoom. Keep physical Z and world-space placement independent of softness.
- Prototype mip/LOD-based softness or cached prefiltered textures for static cards; compare with a bounded shader filter if needed. Avoid a full-screen blur that affects gameplay, expensive unbounded per-pixel sampling, and texture-atlas bleed. Use alpha-aware filtering, sufficient padding, and consistent treatment of opaque cores and translucent fringes so edges do not develop halos or depth seams. Check repeating cards and portals.
- Use strong blur on the furthest layers, moderate or zero blur on nearer backgrounds, and no blur on gameplay by default. Allow foreground softness separately; the observed foreground effect is primarily darkness, not a confirmed blur requirement.
- Keep 2.5D perspective the primary target. Preserve stable world-space positions and straight-on art. Provide a sensible equivalent in 2D and 2.5D orthographic, which should remain visually close to each other; do not require perspective to match them.

**First playable pass.** Add a configurable softness control and tune a room with at least two far layers. Compare sharp, moderately soft, and strongly soft versions at normal gameplay zoom. Check a representative desktop and lower-cost target for obvious performance problems before choosing the production filter. Exact blur radii and implementation technique remain open until visual comparison.

## 03. Richer depth stack and nonmonotonic brightness

**Observation.** In one zone, the apparent composition contains roughly 2–4 foreground layers, 2–3 layers close to the gameplay plane, 2–3 relatively crisp background layers, and 2–3 strongly blurred background layers. The closest foreground is particularly dark, with brightness increasing toward gameplay. Behind gameplay, scenery becomes subdued again, but blur is the dominant distant-depth cue; far layers remain visible.

| Band (camera to distance) | Approximate count | Treatment |
| --- | ---: | --- |
| Foreground | 2–4 | Dark framing; darkest nearest camera; selective occlusion |
| Gameplay vicinity | 2–3 | Bright, crisp, readable; actor and collision plane within this band |
| Near background | 2–3 | Relatively crisp, subdued contrast/brightness |
| Far background | 2–3 | Strong softness, atmospheric separation, visible silhouettes |

**Direction.** An estimated 8–13 visual strata is a useful composition experiment for dense rooms, not a mandatory count or number of render passes. A stratum may contain many cards. Brightness should peak near gameplay rather than monotonically darken with distance. Preserve scene-specific lighting, especially caves, bright exteriors, and luminous fantasy environments.

**Implementation.**

- Reuse spatial scenery cards, room looks, and existing presentation ordering. Consult `docs/planning/engine/presentation-order-and-25d-rendering.md`, `docs/systems/parallax-backgrounds.md`, and `docs/systems/room-looks.md`. Establish reusable authoring presets for the four bands, with independently tunable Z, tint/brightness, haze, opacity, contrast/saturation where needed, and the softness from item 02. Avoid a new hard-coded stack or separate camera for every layer.
- Expand the scenery atom library with near-camera silhouettes, near-gameplay structural pieces, crisp background structures, and broad distant silhouettes. Use varied scale, spacing, and overlapping shapes. Let actual placement and camera provide depth; do not bake perspective into the art.
- Keep foreground silhouettes concentrated around edges and selected framing structures. Preserve readable routes, entrances, enemies, hazards, and Scout during movement; use existing occlusion handling where suitable and add targeted fading only if needed. Do not make all near-camera layers uniformly black.
- Author one dense showcase room, then a quieter room and a biome transition using the same vocabulary. Compare at actual gameplay scale rather than judging isolated sprite sheets. Allow simpler rooms to use fewer layers.
- Keep material/texture reuse and batching in mind; the visual count should not imply one expensive render pass per stratum.

**First playable pass.** Tune a representative room with multiple foreground, near-gameplay, crisp background, and soft background strata. Walk through it and compare depth, route legibility, and framing with the current composition. Refine counts as further Silksong zones are observed.

## 04. Double-jump apex flip as fall entry

**Observation.** Hornet appears to perform an aerial flip at the apex of a double jump, not at its activation. The flip communicates the transition into descent. A single jump does not use this particular transition.

**Direction.** For characters whose motion vocabulary includes a double-jump flip, use it as a specialized fall-entry animation after the second jump. Keep the launch and ascent distinct from the apex. This is an animation change, not a request to alter jump height, acceleration, input timing, or combat.

**Implementation.**

- Inspect the existing double-jump animation selection and authored clips in the character presentation path (`ambition_characters`, `ambition_character_sprites`, `ambition_render`) and the movement facts in `crates/ambition_platformer2d_core/src/movement/`. Reuse the current flip frames where they fit; revise the clip to begin in a rising/apex pose and end in the ordinary falling pose.
- Detect an actual spent air jump, then the first transition from positive upward motion to nonpositive upward motion in the character's local gravity frame. Arm the presentation transition for that ascent only. A short or early-released jump can reach its apex earlier; do not use a fixed timer from button press.
- `movement/model.rs` already contains `air_jump_rise_owned`, a combat-relevant quantity tracking remaining self-generated air-jump rise. Do not repurpose or mutate that quantity for animation. Prefer existing motion facts/events; add a narrow presentation-facing phase fact if the existing interface cannot distinguish a natural apex from a cancel or external launch.
- Consume the transition once. Clear or supersede it on landing, another air jump, forced motion, or an interrupted ascent. Do not trigger on a normal jump, ledge walk-off, wall release, knockback apex, or repeated zero-velocity frames. Attacks, dashes, and other higher-priority animations may interrupt it; do not queue a stale flip after the action ends.
- Keep this character-authored and opt-in. Do not assume every character or game mode should share Hornet's motion vocabulary. Preserve Scout's established combat semantics and existing Smash movesets.

**First playable pass.** Apply to the character/clip that motivated the earlier flip experiment. Compare single jump, double jump, early release, and an aerial attack interrupt in normal play. Confirm the flip reads as the beginning of falling without changing movement or combat. Character coverage and exact frame timing remain to be selected.

## 05. Frequent but locally sparse breakables; material-specific impact audio

**Observation.** Breakable objects occur regularly along traversal routes but are spaced apart locally. Their destruction has a distinctive sound (for example, a crumbling box). Striking walls also produces different sounds depending on wall material.

**Direction.** Make environmental destruction a recurring tactile reward without cluttering the actor plane. Differentiate ordinary contact from accepted damage and final destruction. Audio should communicate material even when a wall cannot be damaged.

**Implementation: placement and destruction.**

- Use existing authored LDtk placements and the `ambition_breakables` domain. `BreakableFeature` already carries appearance, optional `FractureProfileId`, fracture style/progress, and accepted-impact state. Reuse these rather than creating another breakable lifecycle.
- Author sparse clusters or individual objects along routes, near corners, in alcoves, and at selected pauses. Keep travel paths, doors, ledges, and enemy arenas readable. Avoid placing an object at every tile or making destruction obligatory for routine traversal. Decorative objects on the actor plane should have a clear interaction or structural reason to be there.
- Pair the final break with appropriate existing fracture/debris/VFX behavior: wood splinters, stone crumbles, ceramic shatters, metal buckles, vegetation snaps. These are proposed material families, not a claim that every asset already exists. Keep incidental rewards optional and avoid turning all scenery into loot containers.

**Implementation: shared surface audio.**

- Inspect current combat impact SFX routing, `ambition_sfx`, `ambition_sfx_bank`, `ambition_platformer2d_audio`, and `docs/systems/audio-and-vfx.md`. The documented combat system already groups impact sounds, including different materials; extend its existing vocabulary rather than adding a parallel audio dispatcher.
- Reuse existing material identifiers where they are authoritative. A fracture profile may map to an acoustic material, but nonbreakable terrain must also be able to declare a material without being given destructible state. Add an authored terrain/surface material mapping only where missing; never infer gameplay material from decorative sprite pixels or tint.
- At a confirmed weapon/terrain contact, resolve the actual contacted surface material and emit the appropriate spatial impact sound. At accepted breakable damage, emit the corresponding impact; at the transition to destroyed, emit a distinct break cue once. Avoid double-playing generic and material cues for the same contact unless intentionally layered. Reuse existing event identity, grouping, and voice limits to prevent multi-hit spam or replay duplication.
- Provide several short takes for common materials and a sensible generic fallback for unclassified surfaces. Tune volume and pitch variation conservatively. Do not make a decorative overlay determine the sound of the underlying wall.

| Material | Strike vocabulary | Destruction vocabulary |
| --- | --- | --- |
| Wood | Hollow knock | Crack, splinter, collapse |
| Stone | Hard clack | Crumble, rubble |
| Metal | Clang | Buckle, rattle |
| Ceramic | Brittle tap | Shatter |
| Vegetation | Soft thud | Snap, rustle |

**First playable pass.** Populate a short route with a few spaced breakables and at least two wall materials. Strike intact walls, damage props, and destroy them. Listen for recognizable material differences, distinct final-break cues, and excessive repetition. Expand the sound bank and placement pass based on that experience.

## Delivery order and integration

These are independently deliverable improvements, not a single blocking milestone. Suggested order (adjust freely):

1. Prototype wall-edge dressing and distant softness in existing rooms; both improve the current scenery authoring effort immediately.
2. Compose the richer depth stack using those controls and reusable atoms.
3. Implement the apex-flip change independently of scenery work.
4. Add material-specific contact/break feedback and a small breakable placement pass; extend across rooms after listening and playing.

Keep engine abstractions reusable for future games, with content-specific defaults in the appropriate authored content. Update existing planning/system documentation as implementation decisions become stable; this note remains the source of the playthrough observations. Favor playable increments and targeted checks of affected behavior. No broad speculative regression suite, static assertions about changing authored content, or maintainer sign-off gate is required for these tasks. Further playthrough notes can be appended as numbered sections.

## Scope and provenance

Repository reference: reconstructed source snapshot `6b06136eb7d76438d5cad50672a0657fcf432bc0`, from base `12b7a8434ec3` and the cumulative December 15 14:07 UTC patch. Relevant terrain, scenery material, movement model, breakable domain, and documentation entry points were inspected. The proposed APIs, filter technique, exact animation selection, surface-audio mapping, and asset inventory are not yet implemented or exhaustively audited. No runtime behavior is changed by this document.
