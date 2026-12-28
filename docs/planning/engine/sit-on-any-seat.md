# Sit on any chair or couch

**Status:** steps 1 to 3 are done (2026-12-27); steps 4 and 5 are open. (Jon, 2026-12-27: Scout, or any player, can sit on "pretty much any chair or any couch, as long as
they're composed with whatever the sit ability is", and it must be composable.) A number marked *tune* is a first guess that nobody has tuned.

## The rule

Two parts meet, and neither names the other:

- **A body can sit** when its art can: its sheet has the rows `chair_sit_down`, `chair_sit_idle` and `chair_stand_up`, and a `seat`
  landmark in `chair_sit_idle`.
- **A thing is a seat** when its art has a seat point: `contact:seat` in its prop sheet.

Any driven body that can sit may use any free seat. That is Scout, a second player, or a character that a player possesses. No
list of characters, rooms or chairs is needed. A body that cannot sit gets no prompt.

**Do not add `Sit` to the ability list of a character.** Most characters state no list, and a list that leaves it out would
say "cannot sit" by accident, as it did for `Swim`. The art is the fact. For a character who must refuse, add the
catalog field `sits: false` when the first one needs it, and not before.

## What exists

- A prop is a seat when its sheet has `contact:seat`, and a couch when it has `seat_2` and more: `seat_points` in
  `crates/ambition_npc_lives/src/seating.rs`. Each place of a couch is its own claim.
- A driven body can sit when its sheet has a seat landmark in `chair_sit_idle`.
- The order of the press is in `select_interactions` (`crates/ambition_platformer2d_actor/src/body/interact/selection.rs`).
- 20 kinds of chair, bench and couch have their points, and the tavern stool. `frontier_field_bench` has none: it is a table with
  scales and a lamp on it.
- [How to make a seat](../../authoring/npc-routines.md#make-a-seat).

## Decisions

1. **The point is in the art, not in a list in this repo.** It then moves when the art is drawn again. Beds and work benches do so.
2. **A couch has more than one seat:** `seat`, `seat_2`, `seat_3`, with no gap in the numbers. One seat for each 40 px of cushion
   (*tune*). Each has its own claim, so two bodies can share a couch.
3. **`approach` is optional for a seat.** Without it, the floor point is under the seat, at the foot of the prop's box. A bed still needs its own.
4. **Facing:** toward the table when `book.seats` names one. Else toward the optional point `contact:front` (a chair drawn from the side). Else the body keeps
   its facing.
5. **Reach for a player:** the feet are within 20 px (*tune*) of the seat along the floor, and between the seat's height and the floor
   (a chair can have a ledge on it, as in `authority_manifest_office`). A resident keeps `in_reach` (12 px), since it walks to the point.
6. **The body does not jump to the seat.** `floor` is where the player stands when they press. `align` already carries only the drawing.
7. **Height.** The drawing may go up as far as the seat needs, and the feet then hang. It may go down by 4 px at the most (*tune*), so that no feet
   go into the floor. A seat that needs more than 10 px down is not offered. A seat higher than the standing body is not offered: this
   leaves out giants' furniture. A listed seat keeps its exact place, so the tables that ship do not change.
8. **What the press is for,** now that seats are in most rooms. The order in `selection.rs`:
   1. a listed seat, as now;
   2. a switch or a chest;
   3. a person to talk to or an unlisted seat, whichever is nearer along the floor. On a tie, the person;
   4. a mount, then a door. A door the body stands in still comes before any seat.

   A card game starts from a talk with a person at the table (`poker.sit`), so rule 3 decides there. If a stool beside a
   dealer takes the press where the player stands to talk, give the person the tie up to 16 px (*tune*). The person has it.
9. **Leave a seat** with Interact, as now, or by moving or jumping: `advance` already ends the use when the body is not still.
10. **A seat that is not there is no seat:** test `PropSpec::present_when` against the world flags.
11. **A seat that is taken:** the checks of `taken`, and also a body in the room that carries `Posed` with its feet within 14 px of the seat
    point. Six passengers on the railway platforms are drawn seated by a pose and hold no claim.

## Steps that are open, one commit each

### 4. More bodies that can sit

- **People made by `chargen`:** 30 of about 400 have the rows. To add one: `extra_rows: [chair_sit_down, chair_sit_idle, chair_stand_up]` in the character's
  `.chargen.yaml`. It costs 24 frames in each sheet, so give it to a resident who has a chair in the room, and look at the row before you publish.
- **Long skirts and coats break** when the legs bend: the leg comes out beside the skirt (`valley_innkeeper`, `capital_bookseller`), or the skirt falls into
  pieces (`dwarf_innkeeper`). Correct the garment in `chargen/draw.py` first. Then give those three the rows, and `dwarf_wayfarer`.
- **Publish.** On 2026-12-27 the published sheets of the chairs were older than their `contact:seat` points: only the tavern stool and the instruments were seats in the
  game. Publish the props that have the points, and the six people who got the rows on that day (`dennis_finch`, `gnome`, `hobford_bard_sable`, `capital_landlady`,
  `capital_shopkeeper`, `hotel_herman_while`).
- **Characters with a rig of their own:** follow `player_robot_v3_chair.py`, which is about 40 lines, and `pose_landmarks` in `player_robot_v3.py`.
- No fallback to the crouch for a body with no rows. It would sit badly everywhere, and hide what is missing.

### 5. Put it in the engine

Now a game without residents (Mary-O, Sanic, a game made outside this repo) cannot sit, because the code is in the crate of the residents. Move it
to `crates/ambition_platformer2d_actor/src/body/furniture.rs`. Its parts are there already: `prop_contacts`, `VoiceHeld`, `pin_pose`, the selection. The crate
already depends on `ambition_combat` (the landmarks). No new crate is needed.

- **The engine has** `Posture`, `FurniturePlace`, `FurnitureUse` (room, slot, posture, floor, contact, turning, times), its `Stance`, `SeatOptions`, `offer_seats`, `press`, `advance`,
  and the part of `pin_activities` that draws a seated body.
- **The residents keep** the table and the focus of a listed seat, the gesture, the instrument and its hand point, in a component beside
  `FurnitureUse`. They put their listed seats and their claims into a resource that the engine reads (`ListedSeats`), so the engine names no `Life`.
- **Keep the rollback name** `actor.furniture_use`, and the order of the systems (`BodyStep::VisitsSettled`, then `advance`, `press`, then the residents).
- `NpcLivesPlugin` no longer adds the seats. The engine's body plugin does, and a game with no seat in its art pays for one query on each tick.

**Test:** a small app with the engine's plugins, one body, one prop with `contact:seat` and no `NpcLivesPlugin`: the body sits and stands.

## Done when

- Scout sits on each kind of chair that is not too high, and on each place of a couch.
- Two players share a couch, and neither can take the other's place.
- A possessed resident with the rows sits. One without them gets no prompt.
- Nobody sits down when they meant to talk, open or play cards.
- [`npc-lives.md`](../../systems/npc-lives.md) says how to make a seat and a body that can sit, in place of the two lists.

## Later, not in this plan

- Talk to a neighbour while you sit. Now a seated body is offered only "Stand".
- Seats in a railway coach. They move, and a claim keeps a fixed floor point: store it relative to the platform. Do it after the
  [car insides](../game/railway-car-insides.md).
- The five `saloon_chair`s. A breakable prop is not in the room's prop list, and a broken chair is no seat: read them from the live breakable.
- A player at a card table sits by the same claim.
- Rest a little while seated (health, time). That is a rule of a game, not of a chair.
