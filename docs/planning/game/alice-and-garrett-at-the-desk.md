# Alice and Garrett at the desk: sit, turn, talk

**Status:** Steps 1 to 6 are in the game. The first morning still needs a recording with the text hidden.

Garrett and Alice used fixed poses. They now use the two stools. The speaker
can join a conversation when a dialogue node changes. A line can name its
listener. A held pose can use a separate face row (`35168fd163`). The workshop
test checks both seats. The membership test checks the guest speaker.
Both Alice outfits have chair rows and a place for the pole (`03f14ede78`).
Keep the control of the body with the scene when it sets a direction.
**Queue:** [story spine](../queues/story-spine.md), item 13.

Jon, 2026-12-29:

> Garrett still doesn't face you when you are talking to him. I bet the system thinks they are talking to two people and they're getting that wrong.
> Alice needs a better sit down animation, she just snaps into the chair. When in the chair her arms are stiff. We probably need to give her the ability to stow her pole.
> Alice when blocking dialog is going, she doesn't play her talking animation (which should compose regardless of if she is sitting or standing).

This page continues [people who talk look at each other](../engine/people-who-talk-look-at-each-other.md) and [sit on any seat](../engine/sit-on-any-seat.md).

## What is wrong

One pair of lines causes most of it. When Alice's errand is accepted or declined, `visit` in `game/ambition_content/rhai/intro_training.rhai` runs:

```
actor.face npc_creator npc_alice        actor.face npc_alice npc_creator
actor.pose npc_creator sit loop         actor.pose npc_alice sit loop
```

| What Jon saw | Cause | Confidence |
|---|---|---|
| Garrett does not turn | The script turns him to Alice and poses him. A body with a `Posed` never turns: `Stance::of` (`body/attention.rs`) gives it `Turning::Fixed`. The talk claims his attention, and nothing happens. | 97% |
| Alice snaps into the chair | `actor.pose` starts the row `sit` at once. No row goes from standing to seated. Her sheet (`alice_v3`) has no `chair_*` rows. | 97% |
| Her arms are stiff | The row `sit` is 5 frames of joint angles kept from her old sheet, with the pole in her fist. It was not drawn for a stool. | 85% |
| Alice seated does not talk | `Posture::of_row("sit")` is `None`, so `social_draw` (`animator.rs`) gives no talk row and no talk face. | 97% |
| Alice standing does not talk | In `creator_intro` the talker is Garrett, and the text jumps to `alice_workshop`. Alice speaks but is not a member. `speakers_of_the_boxes_talk` looks only at members, so nobody moves a mouth. | 90% |

Three more places have the same mistake about two people:

- **A scene with no roles turns nobody.** `listen_to_the_scenes` returns when the speaker is not in the cast. In `cutscenes/*.ron`, 17 of the 51 scenes with a named speaker
  list no roles. `intro_training_combat` ("Good landing") and `intro_training_finished` ("Nice hit, Scout") are two of them: Garrett says them with his back to Scout. (95%)
- **A speaker in a scene looks at the nearest role,** and not at the one he speaks to. The same is true of an overheard line: "Scout! Come meet Alice." is said to Alice. (95%)
- **`actor.face` holds too long.** A face given in a scene stays until the talk that the scene opened also ends (`FacedByScript`). (90%)

## Step 1. Sit on the stool, and do not pose

The room has the props `Garrett's seat` and `Alice's seat` (`port_tavern_stool`, no back). Garrett's sheet has the three chair rows. The seat code
does the rest already: it plays the way down, the seat and the way up, it turns a sitter on a stool, and it finds the talk row.

- New command `actor.sit <character> <prop name>` in `body/direction.rs`. It finds the prop in the live room, walks the body to the floor point with a `CommandedMove`, then calls `furniture::begin`
  with `Posture::Chair`.
- `Holder` gets a third value, `Scene`. It has no duration. `begin` takes the holder as an argument in place of the rule "a duration means a routine".
- New command `actor.stand <character>`: `FurnitureUse::rise`. `actor.walk_to`, `actor.travel_to`, `actor.send` and `actor.release` do the same first, and start when the body is up.
- A body whose sheet has no chair rows keeps standing, with one warning. It is never posed.
- In `visit`, phase 2: `actor.sit npc_creator "Garrett's seat"` and `actor.sit npc_alice "Alice's seat"`. Delete the two `actor.face` and the two `actor.pose` lines there.
- Search for each other `actor.pose <who> sit`. The one for Bob (`intro.ron`) sits on the ground and stays.

`alices_reading_reaches_bob.rs` asserts `Posed` with the row `sit`. Assert `FurnitureUse` on the two slots in its place.

Test: both sit. Scout talks to Garrett from his left, then from his right: he looks at Scout each time. 1.5 s after the talk he looks where he did before. He gets up before he walks to the cart.

## Step 2. The one who speaks is in the talk

- `present_speaker` with a character that is not a member brings the nearest living body of that character within 300 px into the conversation, by the road of `conversation.join`. With no such body
  it changes only the name on the box, as now.
- `LiveConversation` gets `voice: Option<SimId>`, the last speaker. `present_speaker` sets it by the same road as a join, so host, guest and a rewind agree. Do not read it from the dialogue view: that is presentation.
- `claim_the_talkers`: with a voice, each other member looks at the voice, and the voice looks at the initiator. With no voice the rule of today stays. The initiator's step beside the talker does not change.
- Then the four `actor.face ... @initiator` lines of `alice_workshop` are not needed. Delete them.

Test: talk to Garrett until the text jumps to Alice. While Alice speaks, Garrett and Scout look at her, she looks at Scout, and her row is a talk row. In a hosted game the guest sees the same facings.

## Step 3. A line to the player goes to the player

- **A scene with no roles.** Its speaker is the nearest living body of `speaker_character_id` in the scene's room. It attends to the nearest driven body within 300 px. A driven body that the scene holds attends to the speaker.
- **A scene with roles.** `Say` and `Dialogue` get `to: Option<String>` (a role, or `"player"`). Without it the speaker looks at the role that spoke before it, and then at the nearest role.
  The two who answer each other look at each other also when a third stands nearer.
- **An overheard line** gets the same `to`. Use `"player"` for "Scout! Come meet Alice." (two scenes in `overheard.ron`).
- `FacedByScript` stores the hold that it was made under (`Cutscene` or `Conversation`). It ends when that hold ends.

Test: finish the lesson with Garrett turned away from Scout. He looks at Scout for both lines. In a scene of three, the speaker looks at the role named in `to`.

## Step 4. A talking face in every held pose

`social_draw` returns `None` for each row that is not a posture. For a row that a scene holds in a loop (`Posed` with `looping`), return `face_row` in its place: the row stays and the mouth speaks.
A row that plays once keeps its picture. A row with no part flipbook also keeps it.

Test: a body posed in a looped row speaks a line, and its draw has the face of `talk`.

## Step 5. Alice's chair rows, and her pole on her back

Art, in `targets/characters/_alice_v3/` of the sprite renderer. It needs a machine that can publish.

**The pole.** Now it is in her hand or it is not drawn at all (`POLE_AWAY`: she climbs and grabs with no pole). Give it a third place.

- `Pose` gets `stowed: bool`. The pole is then drawn behind her body, under the strap of the satchel: through the point `strap` at her shoulder, at -62 degrees (the upper end behind her head), with a third of it above the
  shoulder (tune). Both hands are free.
- Use `stowed` for each row of `POLE_AWAY` but `sleep`, where the pole lies beside her, and for all the chair rows.
- At ease she still holds it as a walking staff. That is her look. Add the rows `fight_draw` and `fight_stow` only if her rest changes: the game plays them already when a sheet has them.
- The pole is 440 units long. On a stool its lower end would go into the floor. For the chair rows use -78 degrees and slide it up until the lower end is 20 units over the floor.

**The rows** (all from the three-quarter view, as `idle`):

| Row | Frames | Content |
|---|---|---|
| `chair_sit_down` | 8, 75 ms | 0 to 2: the pole goes over her shoulder and the near hand lets go. 3 to 5: her hips go back and down, she leans 16 degrees forward. 6 and 7: she settles, and leans back to 4 |
| `chair_sit_idle` | 12, 150 ms, loop | hands on her lap, one over the other. She breathes. In frames 5 to 8 she looks down at the map and one thumb moves |
| `chair_talk` | 8, 110 ms, loop | the seat of `chair_sit_idle` with the mouth keys of `talk`. The far hand opens from the lap at frames 2 and 6, by 25 degrees at the elbow |
| `chair_look_back` | 6, 150 ms, loop | the head turned, the shoulders by a third |
| `chair_stand_up` | 8, 75 ms | the way down in reverse. She takes the pole in the last two frames |

- The first and last frames are the first frame of `idle`, so there is no jump at either end.
- Seated: the thighs at 8 and 14 degrees, the shins at 88 and 96, both feet flat (tune). Her lap must be clear: her coat falls beside the seat.
- **Publish the seat landmark** for each chair row (`pose_contacts`, as `goblin_side.py` does). With no landmark the game does not let her sit.
- The game shows the way down and the way up in 0.6 s, whatever the frame time is.

Bob, Fia and Oiler are also drawn by rigs of their own. Give them the same rows after her ([the open part of sit on any seat](../engine/sit-on-any-seat.md)).

Test: her sheet has the five rows and a seat landmark in each. No joint moves more than 40 units between two frames. Film her in the workshop: she walks up, sits, talks and gets up.

## Step 6. "I'm a robot" is the first answer

`e53f42cc0d` put "I'm a robot." before "Boy." and "Girl.".
The app test `garrett_asks_who_scout_is_and_offers_the_bow` checks the order
and each answer's flag.

## Order and traps

Steps 1 and 6 are small. Step 1 repairs Garrett with no new art. Alice stands until step 5, because her sheet has no chair rows. If step 5 must wait, that is better than the snap.

- Do not make `Posed` turn. A scene that poses a body also says which way it looks.
- Do not give Garrett `turn_to_visitors`.
- `FurnitureUse` and the conversation are rollback state. Add each new field to its codec and its probe.

## Done when

A film of the first morning, with the text hidden, shows who speaks and to whom, from the cart to the talk at the desk.
