# Directional anatomy and chirality

**State:** partial. The runtime, the row pairs and the publisher support a
different picture for each facing. A goblin trial is built and switched off. Its
rollout and the shared interface are open.

**Related owners:** [rigged sprites](../../systems/rigged-sprites.md),
[body anchor bindings](body-anchor-bindings.md),
[authoring families](../../tools/generated-visual-tools.md#authoring-families-and-renderer-rules). The [work queues](../queues/README.md) set
the order.

## Goal

A limb, ear, weapon, scar or armor plate keeps its identity when a character
turns. The picture shows the correct side of it. The clock, the action, the body
and the damage do not change.

The goblin is the first enemy and a Smash fighter. Both use one rig and one motion
vocabulary. Do not make a second goblin skeleton.

## Separate the facts

| Fact | Meaning |
| --- | --- |
| Anatomical part | Right arm, left ear, tail. A turn does not change it |
| Action role | Weapon hand, support hand, planted foot. An action binds it to a part |
| Viewing side and yaw | Gives the art and the projected points. Head and chest can differ |
| Depth | Near or far in this view. It is a result, not an identity |
| Material map | A reflection or scale from a portal. Apply it one time, apart from facing |

A right-handed goblin holds the sword in the right hand in each view. That arm is
near in one profile and far in the other.

## What exists

- `SheetRow::mirror_of` pairs a `~mirrored` row with its original. The two rows
  have equal frame counts and clocks. The pair is a picture, not a new action, and
  a bad pair stops the sheet.
- `CharacterAnimator::face` selects the row. Mechanics read the original row.
- `CharacterGenerator.publishes_alternate_facing` is off by default. A generator
  that turns it on must supply `render_alternate_frame` for each row. The default
  raises an error, and does not flip the original without a message.
- A paired sheet keeps the same crop margin on the left and the right. If it does
  not, the feet anchor moves on a turn.
- A turn that changes the drawn hand shows the pose of the turn clip. It does not
  slide each part from the old pose: arms crossed the chest, and the body became
  flat.
- A second change of direction during a turn selects the matching view in the
  opposite row. An attack or a jump ends the turn.

## Open: goblin rollout

The production goblins still use a turn that does not match their mirrored idle
pose. The paired trial is correct at the turn ends and has equal bodies, clocks and
strikes. Before it is on:

1. **Moving turn.** The support foot moves with the body during a turn in a walk or
   run. Reduce that movement in the world. Check the step into `jab` again after
   each change of the turn samples.
2. **Runtime conditions.** Test held items, portals and local gravity with the
   pairs, and quality tiers.
3. **Device cost.** Measure texture bytes, draws, CPU and GPU time and residency on
   a desktop GPU and on Android. The pairs add clip data, and they do not add an
   actor.
4. **Full corpus.** Review each configured goblin target in both facings, in the
   intro fight and in Smash. Then opt in. Do not write twin rows by hand in YAML.

If a correct weapon path in the other view does not agree with the mechanical
strike, change the mechanical contract first. The picture never selects a hitbox.

## Open: shared semantic interface

After the goblin rollout:

- Put the row names, the pair test and the crop rule in one authoring helper, and
  move the other producers to it (Scout, chargen, Oiler, house dog).
- Give tracks stable anatomical names, and make near and far names explicit
  aliases of one view. `right_hand` is not a permanent alias of `near_hand`.
- Use one resolved hand for a pose in `GestureHand`, held items, `PartSetDraws` and
  the body rig.
- A character that declares itself asymmetric must supply each view that it needs.
  A missing view is an error, not a hidden wrong hand. A symmetric character
  continues to flip.

## Acceptance

| Gate | Evidence |
| --- | --- |
| Identity | A grip, a palm and a shoulder plate stay on their side in both profiles and both turns |
| Continuity | The turn ends match the idle or gait pose and anchor. No second reflection with gravity, a portal or a held item. Include a stop and a reversal |
| Gameplay | Equal action, clock, events, body and strike in both facings |
| Runtime | Baked, part and composed roads with trimmed anchors, layers, hit flash, quality and rewind. Scout's parity test stays |
| Publication | The full corpus passes with no hidden baked fallback |
