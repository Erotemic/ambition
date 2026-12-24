# Remaining gameplay and authoring work

**State:** open findings that need a contract. Each has a domain owner; this page
keeps the detail until the owner takes it. The [work queues](../queues/README.md)
select work.

### Select geometry authority before interpreting an empty sample

Done; the rule is owned by [combat geometry](combat-model.md). A hit volume
states its geometry source (`HitVolume::geometry`). A native sample is
Unauthored, Empty or Shape. Empty suppresses that native volume; it does not
overrule a volume that selected moveset geometry. A visual effect tag never
selects gameplay geometry, and neither does a quality tier.

### Preserve required named draws through visual optimization

**Owners:** [runtime rigged sprites](runtime-rigged-sprite-animation.md),
[sprite tool plan](../../../tools/ambition_sprite2d_renderer/docs/planning/authoring-architecture-speed-and-lineage.md).

The optimizer can merge a hand with its glove. Point and box readers still get
the canonical track. A reader that asks for a named draw gets no answer, because
the part set matches exact track names. Held items and worn gear are such
readers.

**Next:** declare the draws that a reader needs before lowering, or keep a
resolved membership and placement that the reader can use after it. Start with
one held hand and one worn attachment. An alias to the merged raster is not
sufficient: the pivot, the orientation and the paint order can differ. Do not
disable merging in general.

**Accept:** the reader gets the same placement before and after the optimization,
through a disappearance, a view change and a replacement. Report the draw and
texel cost.

### Complete the authored motion vocabulary through a real content binding

**Owner:** [expressive move capabilities](expressive-move-capabilities.md).

A new art row does not bind an input, a cancel route or an AI option.
`ItemSwingFact` knows the ordinary directional swing rows only.

1. Bind one of the new weapon rows (return cut, thrust, heavy cut) to Odile
   through `MoveSpec` data, for human and brain control. Then decide whether the
   item-swing reader needs an extension. Do not add a case for each row name.
2. Review Alice's down-smash `side_channel`, neutral-air `entropy_pool` and
   Elliptic Curve. State the intended damage beats first. A split of one active
   window into two is a gameplay change. Do not claim that spinning art drives a
   pole collider.

### Extend native movement ownership to held velocity drives

**Owner:** [TR1](scripted-travel-and-navigation-execution.md#tr1--retire-the-accepted-scripted-walk).

`CommandedVelocity` (`ambition.boss.drive`) keeps a velocity and no issuer. If a
reload removes the script entry that issued it, the drive stays. A start and a
stop in one drain can give the wrong result, and a released drive can show an
older walk again without a new admission.

**Next:** keep the issuer, its use and the target for both the walk and the
drive. Apply a batch against its effective state, then publish. An old release or
a retired entry must not remove a newer command, even when the values are equal.

**Accept:** submit a drive through the script port, remove its issuer with a
reload, and see the drive retire before the next control cut. Keep the car's walls
and portals, and GNU-ton's finale.

### Resolve environmental sound from the listening subject

**Owners:** local-view resolution, `AudioEnvironment`, spatial SFX, music mix.

Spatial listeners follow each view's subject. The underwater mix reads
`PrimaryPlayer` and changes one global multiplier. A dry home body and a
submerged possessed body give the wrong mix, and two local listeners have no
stated policy.

**Next:** take the acoustic state from the listener and the room that spatial
sound uses. State the local authority for the one music bus. For spatial SFX,
combine distance, room and environment for each listener before the audible gain
is selected. State what happens when a view or its subject goes away.

A second defect is in the same owner. `AudioEnvironment::advance` says that its
step is linear and independent of the frame rate. It moves by a share of the
*remaining* distance, so one full step and two half steps give different results,
and a zero step snaps to the target. Make equal elapsed time give equal wetness,
and do not advance at zero elapsed time. Keep wall time.

**Accept:** swap wet and dry between the home and the followed body; include a
spectator and two rooms with the same coordinates; reverse the target; divide the
same time differently.

### Emit gate contact sounds from accepted passage edges

**Owners:** native zone passage, its projection, confirmed sound delivery.

Gate audio counts ripples and plays `WORLD_WORMHOLE_ENTER` or `EXIT` when the
count grows. If one body ends while another starts, the count stays equal and a
sound is lost. A phase between two observations is also lost.

**Next:** keep state for the gate hum. Publish the accepted phase edges for the
contact sounds through the passage owner's confirmed sound road. A body ID in the
sampled set is not sufficient when the same body starts again. State the late
visibility rule, so that old contacts do not play when a gate appears.

**Accept:** each accepted contact is delivered once, through a replacement at an
equal count, a repeated passage, several steps before one presentation update, an
interruption, a retired room and a replay.

### Trace a sustained authored sound

A cue name that ends in `.loop` does not prove a held sound. Trace one: Oiler's
`oil_geyser` stream starts at a fixed time and is a finite clip. Decide whether it
must follow the accepted action or stay a finite burst with a cancellation rule.
If it follows the action, carry the body, room and accepted use to the existing
keyed loop owner. That owner is presentation-only, so its start and stop must go
through confirmed delivery. Do not add a sound broker. Music state selection is
under [MUS8](music-programs-and-playback.md#mus8--select-prepared-music-states-through-authored-gameplay).

## Native pose quality and cost still need a product pass

1. Review Alice's revised moves in the built game: selected pose, contact,
   interruption and feedback. Include one attack finish into the next attack's
   load. An idle blend does not prove that join.
2. Support-hand spacing that interpolates to zero moves the helping hand onto the
   main grip before the release. Two-handed staff support needs a release and
   blend rule at the rig, not a workaround for one character
   ([weapon boundary](../../../tools/ambition_sprite2d_renderer/docs/authoring/chargen_weapon_poses.md#next-integration-boundary)).
3. Elbow and forearm-roll changes meet the reach cap and the branch crossover of
   the solver. More keys do not cross that limit. Give the solver explicit
   support, and do not loosen an IK limit to remove a diagnostic.
4. Keep the new two-handed rows side view only until the helping hand of the back
   three-quarter view is reviewed.
5. Before a wider rollout, review the published parts at game scale through view
   cuts, transitions, mirrors and the selected quality. Record the draw and texel
   cost of each family.

## Forbidden regressions

- Mechanics that depend on a loaded image or a visual effect.
- A generic event broker, a second sequencer or a universal rig for these items.
