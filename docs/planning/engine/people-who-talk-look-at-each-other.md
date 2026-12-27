# People who talk look at each other

**Status:** not started. Read from source on 2026-12-27; nothing was run. Numbers with "tune" are first guesses.
**Queue:** [story spine](../queues/story-spine.md).
**Owners of the parts:** [conversations](../../systems/conversations.md), [residents](../../systems/npc-lives.md),
[story sequences](story-sequences.md).

Jon (2026-12-27): "people in Mara Town still don't face each other when they talk to each other with the non-blocking dialogue. We should really have
characters that are interacting with each other look like they are interacting with each other." And later that day: "we should definitely have people sitting
turned towards the people they're talking to", and "We need to make interactions between characters make sense with the way that they are posed and animated
... correctness by default is what we really want", with a warning when the animation is missing, and an override.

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
- **Correct by default.** An author names who talks and writes the lines. The engine finds each body's posture and picks how it turns and how it talks. An
  author states a side, a posture or a gesture only to change that.
- **Posture decides how a body turns, not whether it takes part** ([the table](#posture)). A seated person turns to the partner too.
- **Being named in a scene is the opt-in** to turn. Jon ruled (2026-11-24) that a standing body turns only when it opts in. That stays for a body that no talk names.
- **Nothing is silently wrong.** When the art or the place does not allow the right picture, the body does the best that it can and the author gets a warning
  ([Warnings](#warnings)). It is never an error, and it never stops a scene. (Only a
  sleeper does: nobody talks to someone who is asleep.)
- **A body leaves its attention alone while it** moves, is driven by a player, fights, is hurt or is dead. A body wider than
  `STAND_TURN_MAX_HALF_WIDTH * 2` does not turn, but it talks.
- Text, typing speed and sound stay local to each machine. Facing and standing still are simulation, so they must come from simulation state only.

## Posture

One function answers for every kind of talk: `posture_of(body)`. It reads facts that exist: `FurnitureUse` (chair or bed), the placement's `pose` row, and else
the ground. It names no character and no room.

| Posture | From | How it turns to the partner | How it talks |
|---|---|---|---|
| **Standing** | on the ground, no row held | the whole body | `talk` |
| **Seated, free** | a seat with no `contact:front` (a stool, a bench, a couch) | the whole body, on the seat | `chair_talk`, else the talking face on `chair_sit_idle` |
| **Seated, fixed** | a seat with a `contact:front` (a chair with a back), or a held `chair_*` row with no claim | the body keeps the side of the chair. A partner in front: nothing more. A partner behind: the head and the shoulders (`chair_look_back`) | as above |
| **Lying, awake** | a bed or a held lying row, and awake | the head only; the pillow fixes the body | `lie_talk`, else the talking face on `lie_awake` |
| **Asleep** | the `sleep` row | not at all | it does not. It is not present for a scene |
| **Flying, swimming** | no ground | the whole body, if it hovers | the talking face on its own row |

**A seat's side.** `seat_points` (`ambition_npc_lives/src/seating.rs`) turns a sitter to its table, or to `contact:front`, once, when it sits down. Change that: the table is
only where a sitter looks when nobody talks. On a free seat, attention wins over the table, and the sitter turns back to the table afterwards. Two who share a couch turn to each other.

**Lying down is noted.** A person who lies in bed and talks is right for a sick friend and wrong for a market gossip, and the engine cannot know which. So the
scene plays, and the author gets a warning until the scene says `posture: Lying` for that speaker. A sleeper is different: the scene waits until they wake, unless it says
`posture: Asleep`, for one who talks in their sleep.

**The way to talk in any posture.** `RiggedSpriteAsset::face_as` (`ambition_sprite_sheet/src/character/rigged.rs`) puts the face of one row on the pose of another. Bosses use it to flinch.
So the choice is one list, the same for each posture and each gesture:

1. the row made for this posture (`talk`, `chair_talk`, `lie_talk`);
2. the posture's own row, with the face of the `talk` row on it, frame by frame;
3. the posture's own row, unchanged, and a warning.

Case 2 needs no new art, so every seated person whose sheet has an expression track talks from the first day. Rows of case 1 are polish: the hands move too.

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

## Step 2: Draw the talk, in any posture

- Add `social_row(spec, posture, act) -> SocialDraw` beside `request_actor_pose` (`ambition_sprite_sheet/src/character/animator.rs`). It is the list above, and returns the row, and the
  face row if case 2. `act` is `Talk` now; `nod`, `shrug`, `wave`, `point` and the eight `talk_<emotion>` rows are drawn already for generated people, so an author can name one.
- Case 2 sets `animator.expression` to the `talk` row and its frame. A hurt face wins over it. Compare the views first: `talk` and the chair rows are both drawn at three quarters
  (`front_3q`), but `sleep` is not. If the face does not sit well on a lying head, case 2 does not apply to that row; use case 3 until `lie_talk` exists.
- Priority: death, a sitting dog, a clip that a move or a scene owns, `barking`, then the talk. A walking body keeps its walk, with the talking face.
- Presentation only: a component `TalkPose { seconds, act }` on the visual, as `BarkPose` is. Three writers:
  1. the dialogue box: the body that speaks the shown line, while its letters type out and 0.3 s more (the box already knows both);
  2. the overheard line: the same rule, from `OverheardView`;
  3. a speech bubble (`BarkGesture`, whose `seconds` is 0.48 now): use the reading time of its text, at most 2 s.
- Only the speaker of the shown line talks. The others idle. That difference shows who speaks when two people have the same face.
- Look at ten generated people and five hand-made ones first: a `talk` row that faces the viewer must not make the body turn away from its partner.
  If it does, draw a side view of it, in the art.

**Test:** for each posture, a sheet with the posture's own talk row draws it; a sheet with only `talk` draws the posture's row with that face; a sheet with neither draws the
posture's row. A partner is in its idle. When the line is read, both are.

**Art, after that** (`chargen/motion.py` in the sprite renderer; each is one `_seq` from poses that exist). Make them optional rows (`extra_rows`), for people who sit or lie:

| Row | Pose |
|---|---|
| `chair_talk` | `k.sitting` with the hand and mouth keys of `talk_keys` |
| `chair_look_back` | `k.sitting`, the shoulders turned 35 degrees and the head 70 to the back (tune) |
| `lie_awake`, `lie_talk` | `k.lying(face_up=True, blink=0.0)`, the head turned to the viewer's side; the second with the mouth keys |

About 25 generated people have the chair rows today. Give the new ones to them first.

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

- **One consumer,** `turn_to_attention`: takes the best claim of each body, asks `posture_of`, and does what the [posture table](#posture) says. To turn the whole body it sets `BodyKinematics.facing` with
  `face_toward(facing, offset on the body's own side axis, half width)`. Use the side axis of its frame, as `CommandedMove::steer` does: a room can have other gravity.
  The turn is drawn by the `TurnClock` that exists.
- Run it in `WorldPrep`, before the brains. A `stand_still` brain writes a neutral control that keeps the facing. A brain that writes a facing
  (`Patrol`, `Roam`) wins while its body moves, and step 4 stops that.
- Register `Attention` as a derived component, as `VoiceHeld` is (`declare_rollback_derived_component`). It depends only on positions, forms, save flags and
  the talk state of step 4, and all of them rewind.
- For a fixed seat or a lying body it leaves the facing, and publishes the side of the partner, which selects the look-back row or the turned head.
- When the claim ends, the body turns back after 1.5 s (tune) to its table, its chair's front or its placement's facing, unless it left. Do not turn it at once: two people who stop
  talking do not both look away in the same frame.

**The overheard source, at rest.** Move the scene list and its conditions to a part that the simulation reads. For each live room that is not a gallery, for each scene whose
`requires` and `unless` hold and whose speakers are all there, alive, and within `GROUP_REACH` (160 px, tune) of the next one:

- the bodies of the scene are a **group**; groups that share a body in one room join (the tavern is one group of four);
- each member attends to the nearest other member, so pairs form by themselves; a tie goes to the lower `FeatureId`;
- a visitor's scene goes before the usual ones for the bodies it names.

**Name a body, not only a character.** A speaker can be `"@mara_voss_other"`, a placement name. The scene of the two Vosses then names both. For a plain
character id with more than one body, take the body nearest the **other speakers**, never the nearest to the player.

**Tests** (one app test with a small room, and unit tests of the group rule): a pair turns to each other with no player near; two on stools turn to each other and back to their table; one in a chair with a back keeps its side;
a lying speaker with no `posture: Lying` talks and gives one warning; a scene waits for a sleeper; three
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

## Overrides

Optional, in the scene, for one speaker or one line. Leave them out and the default applies.

```ron
stage: {
    // Lies in bed and talks, on purpose: no warning.
    "npc_x": (posture: Lying),
    // Will not look at the other one. Also: At("npc_z"), Left, Right.
    "npc_y": (look: Away),
},
// These two call to each other from afar: no warning for the distance.
far: true,
// Line 3 is said with a shrug.
acts: [(3, "shrug")],
```

- A placement can say `attends: false` on its `NpcSpawn`: no talk turns this body, ever.
- In a cutscene, `actor.face` and `actor.pose` are the override, and they win until the script lets go.
- Do not add a second way for a kind of talk. All of them fill the same `Attention` and `TalkPose`.

## Warnings

No new script. Use what exists: `report.push_warning` in `game/ambition_content/src/content_validation.rs`, which a hot reload also shows, and one line in the log at run time for what
only the live bodies show (once for each scene and body, as `tick_npc_idle_barks` does for a mute exhibit).

Each warning names the scene, the speaker, the room and what to do:

| When | The message says |
|---|---|
| The sheet has no talk row for the posture and no face to put on it | which row to add, and that the body will only idle |
| A lying speaker, and the scene does not say `Lying` | add `posture: Lying`, or wake the person |
| A chair with a back faces away from the partner, and the sheet has no `chair_look_back` | flip the chair, or add the row |
| Two standing speakers of one scene are placed more than 160 px apart, with no life or journey that brings them together | move them, or say that they call to each other (`far: true`) |
| `posture`, `look` or an act that the sheet or the scene does not have | the names that it does have |

If the art is not published on a machine, the sheets cannot be read. Skip the art warnings there; do not report each person.

## Step 5: The other kinds of talk

Give each one its source, and remove its own turning code:

- **Conversation:** the initiator and the talker attend to each other, and each joined body to the one who speaks. A seated person turns on the seat to you. Replace the four `facing =` lines of
  `talk_spacing.rs`. Then remove `turns_to_talk`: posture
  answers it. The ruling of 2026-11-24 protects a body that lies on a bench, and the posture table does too. A standing body with no `turnaround` row
  still turns; it flips at once. Jon sees this change everywhere, so show him stills of ten characters, of which three sit and one lies, before it lands.
- **Cutscene `Say`:** the other roles in the scene that stand within 300 px (tune) attend to the speaker. An `actor.face` or `actor.pose` in the script wins.
- **A table** (`gathering.rs`): each cue has a speaker, so the others attend to that one by the posture table, and the speaker draws `Talk`. A cue's own `pose` (a bite) wins.
- **A resident's `say`:** if the step has a partner (`Present("...")` in the task's conditions), attend to that body.

Then remove the line "Talkers face each other as a rule" from the [remaining items](../remaining-items-and-review-from-untracked-todo.md).

## Do not

- Do not give the residents `turn_to_visitors` to solve this. It turns them to the **player**, away from each other.
- Do not write a fixed `Left` or `Right` where the default is right. It is wrong as soon as a body moves.
- Do not test for a posture by a character's name or a room's name.
- Do not add a check script, and do not turn a warning into an error.

## Done when

In Mara Town, the tavern, a coach of the railway, Hobford's inn (at the tables too) and Garrett's workshop, a film with the text hidden shows who talks to whom and who speaks.
A new scene that has only `speakers` and `lines` looks right with two who stand, two on stools, and one of each. Film each with
the player who walks in, stands, and leaves in the middle of a line. In a hosted game with two players in the tavern, both see the same.

The pet, the card tables and the bands already place two bodies by their own rules. When one of them needs a change, make it a source of `Attention` too.
