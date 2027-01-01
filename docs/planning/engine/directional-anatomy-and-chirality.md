# Directional anatomy and chirality

**State:** partial. The runtime, the row pairs and the publisher support a different
picture for each facing. A goblin trial is built and switched off.

**Related owners:** [rigged sprites](../../systems/rigged-sprites.md),
[points that meet](../../systems/body-relations.md#points-that-meet),
[authoring families](../../tools/generated-visual-tools.md#authoring-families-and-renderer-rules).

## Goal

A limb, ear, weapon, scar, word or armor plate keeps its identity when a character turns.
The picture shows the correct side of it. The clock, the action, the body and the damage
do not change.

| Fact | Meaning |
| --- | --- |
| Anatomical part | Right arm, left ear, tail. A turn does not change it |
| Action role | Weapon hand, support hand, planted foot. An action binds it to a part |
| Viewing side and yaw | Gives the art and the projected points. Head and chest can differ |
| Depth | Near or far in this view. It is a result, not an identity |
| Material map | A reflection or scale from a portal. Apply it one time, apart from facing |

## Rules

- `SheetRow::mirror_of` pairs a `~mirrored` row with its original. The two rows have equal
  frame counts and clocks. A bad pair stops the sheet. Mechanics read the original row.
- `CharacterGenerator.publishes_alternate_facing` is off by default. A generator that turns
  it on must supply `render_alternate_frame` for each row.
- A paired sheet keeps the same crop margin on the left and the right. If it does not, the
  feet anchor moves on a turn.
- A turn that changes the drawn hand shows the pose of the turn clip. Do not slide each part
  from the old pose: arms then cross the chest.
- A symmetric character continues to flip.

## Open

1. **Letters that reverse.** `carl_stargan`, `patent_clerk`, `paul_diracula` and the
   practice bag have letters and one side. Look at each one as it goes left. Give it a twin
   (`FacingRows`, as the two bandits have) only if a player can read the letters.
2. **Goblins.** The trial is correct at the ends of a turn. Before it is on: reduce the
   movement of the support foot during a turn in a walk or a run, and test held items,
   portals and local gravity with the pairs. Then look at each goblin in both facings, and
   turn it on. Use one goblin rig for the enemy and the fighter. If a correct weapon path
   does not agree with the strike, change the mechanical contract first.
3. **One shared helper.** After the goblins, put the row names, the pair test and the crop
   rule in one authoring helper, and move the other producers to it. Give tracks stable
   anatomical names. `right_hand` is not a permanent alias of `near_hand`.
