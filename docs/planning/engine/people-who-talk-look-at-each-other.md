# People who talk look at each other

**Status:** not started. Read from source on 2026-12-27; nothing was run. Numbers with "tune" are first guesses.
**Queue:** [story spine](../queues/story-spine.md).
**Owners of the parts:** [conversations](../../systems/conversations.md), [residents](../../systems/npc-lives.md),
[story sequences](story-sequences.md).

Jon (2026-12-27): "people in Mara Town still don't face each other when they talk to each other with the non-blocking dialogue. We should really have
characters that are interacting with each other look like they are interacting with each other."

## What happens now

| Kind of talk | Turns to the other | Stops walking | Draws talking |
|---|---|---|---|
| Overheard scene (`data/overheard.ron`, `game/ambition_content/src/overheard.rs`) | **never** | **no** | **no** |
| Conversation with the player (`talk_spacing.rs`) | the pair, but not a body with the `stand_still` brain | yes | **no** |
| A third body in a conversation | **no** | yes | **no** |
| Cutscene `Say` | only if the script has `actor.face` | the room is held | **no** |
| Residents at a table (`gathering.rs`) | to the table, by the seat | seated | **no** |
| A resident's `say` (`npc_lives.ron`) | **no** | yes, while it holds | **no** |

The three causes:

1. **The overheard player only draws text (99%).** Its header says so: "nothing here is simulation state, holds a body, or writes a flag". It does not
   know that the speakers have bodies, but for their distance and the place of their voice.
2. **Everyone in Mara Town looks right (95%).** All of them have the `stand_still` brain, which never turns, and no placement there has a `facing`.
   Two pairs also stand too far apart to look like a pair: the Warden and Voss at 300 px, Vance and Subclause at 432 px.
3. **The game never draws the `talk` row (90%).** The sprite tools draw one for each generated person (6 frames), and most hand-made
   characters have one. No code asks for it. `BarkGesture` only selects the `bark` row, which is for dogs.

A fourth fault is in the same code. Two people in the tavern are `npc_mara_voss`. `speaker_at` takes the one nearest the **player**, so in "of two Vosses"
one body says all five lines, and which one changes as you walk.

## Rules

- **Attention is a fact about a body, with one owner.** Each kind of talk says who attends to whom. One system turns bodies. No kind of talk writes
  `facing` itself.
- **People who are in a talk face each other before you hear them.** You walk up to two people who already talk, not to two who snap round.
- **Being named in a scene is the opt-in.** Jon ruled (2026-11-24) that a standing body turns only when it opts in: it may lie on a bench. That stays.
  A `speakers` list is an opt-in for that scene. It does not change the brain.
- **A body never turns by attention while it:** lies, sleeps or sits (`FurnitureUse`); has a placement `pose`; moves; is driven by a player; fights, is
  hurt or is dead; or is wider than `STAND_TURN_MAX_HALF_WIDTH * 2`. It can still draw the talk.
- Text, typing speed and sound stay local to each machine. Facing and standing still are simulation, so they must come from simulation state only.

## Step 1: Mara Town, by its placements (small; do it now)

In `generators/unfinished/make_specs.py`. `resident(...)` takes `facing="Left"`; the Frontier's coach pairs already use it and look right.

| Pair | Change |
|---|---|
| Warden, Voss (the gate) | Voss to x 400. The Warden looks right, Voss looks left |
| Subclause, Vance (the library) | Subclause to `HOUSES[1] - 24`, looks right. Vance looks left |
| Clause, Subclause (visit) | Clause to `HOUSES[1] - 112`, looks right, behind Subclause |
| Geppetto, Vance (visit) | Geppetto stays, looks left |
| Wren, the other Voss (visit) | Wren looks left |
| Elias, Warden (the Light) | Elias looks left |
| The tavern | Voss (250) looks right, the other Voss (400) looks left. Vance (520) looks right, Elara (700) to x 610 and looks left |

- Two who talk stand 56 to 110 px apart, middle to middle (tune). Keep clear of the doors and the tavern's tables.
- Do the same for the other standing pairs of `overheard.ron`: the war room (`military_tower`) and Springtime's cellar (Frith and Smudge are 670 px
  apart; if the scene says that they call across the cellar, only turn them).
- A visitor makes Vance or Subclause a member of two pairs. Step 3 turns them to the right one. Until then they look at their usual partner.

**Done when** a still of each pair at the player's camera reads as two people in a talk with the text hidden.

## Step 2: Draw the talk

- Add `CharacterAnim::Talk`, row name `talk`, a loop. Its fallback is `Idle`, so a sheet with no such row does not change.
- Add `talking: bool` next to `barking` in `request_actor_pose` (`ambition_sprite_sheet/src/character/animator.rs`). Priority: death, a sitting dog, a
  clip, `barking`, then `talking`, and only when the pose is `Idle`. A body that walks keeps its walk.
- Presentation only: a component `TalkPose { seconds }` on the visual, as `BarkPose` is. Three writers:
  1. the dialogue box: the body that speaks the shown line, while its letters type out and 0.3 s more (the box already knows both);
  2. the overheard line: the same rule, from `OverheardView`;
  3. a speech bubble (`BarkGesture`, whose `seconds` is 0.48 now): use the reading time of its text, at most 2 s.
- Only the speaker of the shown line talks. The others idle. That difference shows who speaks when two people have the same face.
- Look at ten generated people and five hand-made ones first: a `talk` row that faces the viewer (`front_3q`) must not make the body turn away from its partner.
  If it does, draw the talk row's side view, in the art.

**Test:** a body whose line shows is in `talk`; its partner is in `idle`; when the line is read, both are in `idle`; a body with no `talk` row is unchanged.

## Step 3: Attention, in the simulation

New module `crates/ambition_platformer2d_actor/src/body/attention.rs`.

```rust
/// Who this body attends to now. Derived each tick; not saved.
#[derive(Component, Clone, Copy, PartialEq)]
pub struct Attention { pub to: Entity, pub at: Vec2, pub source: AttentionSource }

/// The order is the priority: the first wins.
pub enum AttentionSource { Conversation, Scene, Overheard, Gathering, Life }

/// Each source adds here in its own system; `turn_to_attention` drains it.
#[derive(Resource, Default)]
pub struct AttentionClaims(Vec<(Entity, Attention)>);
```

- **One consumer,** `turn_to_attention`: takes the best claim of each body, checks the list in "Rules", and sets `BodyKinematics.facing` with
  `face_toward(facing, offset on the body's own side axis, half width)`. Use the side axis of its frame, as `CommandedMove::steer` does: a room can have other gravity.
  The turn is drawn by the `TurnClock` that exists.
- Run it in `WorldPrep`, before the brains. A `stand_still` brain writes a neutral control that keeps the facing. A brain that writes a facing
  (`Patrol`, `Roam`) wins while its body moves, and step 4 stops that.
- Register `Attention` as a derived component, as `VoiceHeld` is (`declare_rollback_derived_component`). It depends only on positions, forms, save flags and
  the talk state of step 4, and all of them rewind.
- When the claim ends, the body turns back to its placement's facing after 1.5 s (tune), unless it walked away. Do not turn it at once: two people who stop
  talking do not both look away in the same frame.

**The overheard source, at rest.** Move the scene list and its conditions to a part that the simulation reads. For each live room that is not a gallery, for each scene whose
`requires` and `unless` hold and whose speakers are all there, alive, and within `GROUP_REACH` (160 px, tune) of the next one:

- the bodies of the scene are a **group**; groups that share a body in one room join (the tavern is one group of four);
- each member attends to the nearest other member, so pairs form by themselves; a tie goes to the lower `FeatureId`;
- a visitor's scene goes before the usual ones for the bodies it names.

**Name a body, not only a character.** A speaker can be `"@mara_voss_other"`, a placement name. The scene of the two Vosses then names both. For a plain
character id with more than one body, take the body nearest the **other speakers**, never the nearest to the player.

**Tests** (one app test with a small room, and unit tests of the group rule): a pair turns to each other with no player near; a seated and a posed body do not turn; three
people form no ring that flips from tick to tick; a rewind of 8 ticks gives the same facing.

## Step 4: One talk for the room

Now each machine plays its own scene, on its own clock. Two players in one tavern can hear different lines, so bodies cannot follow the line.

- Move the playback to the simulation: `RoomTalks`, one entry for each live room: `{ scene, line, line_ends_at: tick, last_ended: map }`. Follow `GatheringLog` in
  `ambition_npc_lives/src/gathering.rs`: it has the same problem solved, with `RoomWrite` and `retract` for a room that rewinds alone.
- The trigger is any driven body in the room, by the same `earshot` and `earshot * 1.5` rules. The order of `next_scene` stays.
- A line lasts `words / 45 letters per second + reading_seconds / pace` (tune the first part to the default typing speed). The box types at the player's
  own speed inside that time; an instant setting shows the line at once.
- `overheard.rs` becomes a view: it draws the line of its listener's room, adds it to the history, and plays the voice. A joinable scene works as now.
- **Turn to who speaks.** While a line plays, each listener in the group attends to its speaker, and the speaker to the one who spoke before (or its nearest
  partner). Wait 0.15 to 0.4 s, from a hash of the `FeatureId`, so that three heads do not turn as one.
- **Stand still.** Each member that walks (`Patrol`, `Roam`) and is on the ground gets a new `ControlHold::Talk` while the scene plays, and lets go of it 1 s after the end.
  Do not hold a body with a visit, a journey or a leader's walk: then the scene does not start. A hit, a threat or a conversation releases it at once.
- **No bubble over a talk.** Set `VoiceHeld` on each member while its scene plays, so its idle bark does not speak over the line.

**Tests:** two driven bodies in one room get the same line; a rewind repeats no line and skips none; a patroller stops, talks and patrols again; a scene that a hit cuts off
releases every body.

## Step 5: The other kinds of talk

Give each one its source, and remove its own turning code:

- **Conversation:** the initiator and the talker attend to each other, and each joined body to the one who speaks. Replace the four `facing =` lines of
  `talk_spacing.rs`. Then decide `turns_to_talk`: with the "Rules" list, a `stand_still` body that stands can turn to the player, and one that lies or sits does not. The ruling
  of 2026-11-24 protects the bench and sheets with no `turnaround` row, so keep it for a body with neither. This is a change that Jon sees everywhere: show him stills of ten
  characters before it lands.
- **Cutscene `Say`:** the other roles in the scene that stand within 300 px (tune) attend to the speaker. An `actor.face` or `actor.pose` in the script wins.
- **A table:** the seated keep their seat's facing, and only the head turns, where the sheet has a head-turn row (`head_turn_row`).
- **A resident's `say`:** if the step has a partner (`Present("...")` in the task's conditions), attend to that body.

Then remove the line "Talkers face each other as a rule" from the [remaining items](../remaining-items-and-review-from-untracked-todo.md).

## Do not

- Do not give the residents `turn_to_visitors` to solve this. It turns them to the **player**, away from each other.
- Do not write a facing into `overheard.ron`. It is wrong as soon as a body moves.
- Do not add a check script. The tests above are enough.

## Done when

In Mara Town, the tavern, a coach of the railway, Hobford's inn and Garrett's workshop, a film with the text hidden shows who talks to whom and who speaks. Film each with
the player who walks in, stands, and leaves in the middle of a line. In a hosted game with two players in the tavern, both see the same.
