# Sit on any chair or couch

**Status:** plan, not started. (Jon, 2026-12-27: Scout, or any player, can sit on "pretty much any chair or any couch, as long as
they're composed with whatever the sit ability is", and it must be composable.) The facts are from source and map data at
`06502b1931`. Nothing was built or run. A number marked *tune* is a first guess.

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

Beds already work this way: a prop is a bed when its sheet has `pillow`, `foot` and `approach`, and a form can lie down when it has
the rows. Chairs do not, because of two lists in `npc_lives.ron`:

| Part | Where | State |
|---|---|---|
| Sit, settle, stand up, one body to a seat, rewind | `FurnitureUse`, `begin`, `advance`, `press` in `crates/ambition_npc_lives/src/seating.rs` | works for players and residents |
| The seats | `book.seats` (`seats:` in `npc_lives.ron`) | **a list: 14 seats in 2 rooms** |
| Who can sit | `book.seated_rows` | **a list of 21 forms.** Each has the value `chair_sit_idle`. Scout is one |
| The hips on the seat | `Posture::contact`, `FurnitureUse::align` | works from the art |
| The prompt | `InteractOperation::Sit`, `InteractVariant::Sit` | works |
| Seat points | `port_tavern_stool`, the pianos and the drum kit | the other chairs have none |

**The seats in the maps:** about 120 chairs, stools, benches and sofas. 37 of them are `port_tavern_stool`, which has its points now, so
step 1 alone opens at least 23 more seats.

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
8. **What the press is for,** now that seats are in most rooms. The order in `selection.rs` becomes:
   1. a listed seat, as now;
   2. a switch or a chest;
   3. a person to talk to or an unlisted seat, whichever is nearer along the floor. On a tie, the person;
   4. a mount, then a door. A door the body stands in still comes before any seat.

   A card game starts from a talk with a person at the table (`poker.sit`), so rule 3 decides there. If a stool beside a
   dealer takes the press where the player stands to talk, give the person the tie up to 16 px (*tune*).
9. **Leave a seat** with Interact, as now, or by moving or jumping: `advance` already ends the use when the body is not still.
10. **A seat that is not there is no seat:** test `PropSpec::present_when` against the world flags.
11. **A seat that is taken:** the checks of `taken`, and also a body in the room that carries `Posed` with its feet within 14 px of the seat
    point. Six passengers on the railway platforms are drawn seated by a pose and hold no claim.

## Steps, one commit each

### 1. A seat point makes a seat

In `seating.rs`:

- Add `seat_points(prop: &PlacedContacts, prop_spec: &PropSpec) -> impl Iterator<Item = (usize, FurniturePlace)>`: read `contact:seat`, then
  `contact:seat_2` and on until one is missing, 8 at the most. Give `FurniturePlace` a `focus: Option<Vec2>`, and let `begin` call
  `face_point` only with one.
- **The slot name** is `bed_slot(..)` for the first seat, so that a resident's claim by name and a player's claim are the same string. The
  next ones add `#2`, `#3`.
- **The index in `InteractOperation::Sit(usize)`:** the listed seats first, in the order they have now, and then `8 * prop index + seat number` after
  them. A room's props do not change while it is live, so each peer and each replay gets the same number. Skip a prop that a listed seat
  names.
- `SeatOptions::nearest_seat`: leave out each prop whose box is further than its own size plus 20 px **before** its contacts are read, as for beds.
  `frontier_belt` has 671 props.
- For a driven body, use `chair_sit_idle` and not `seated_rows`. `Posture::supported` must ask a chair for all three rows, as it does for a
  bed. The seat landmark is only in the idle row, so ask for the presence of the other two and not for a landmark in them.
- Decisions 3 to 7, 10 and 11.

**Tests:** in `seating.rs`, a prop with `seat` and `seat_2` gives two slots, and two bodies take one each. A prop with `present_when` false gives none. A
seat 12 px too low is not offered. In the app, Scout sits on a `port_tavern_stool` of a room that has no row in `seats`, and stands
up when the stick moves. `hobford_table_gathering.rs` must pass unchanged.

### 2. The press goes to what the player means

Decision 8, in `selected_for` (`crates/ambition_platformer2d_actor/src/body/interact/selection.rs`). Give `SeatOffer::Sit` the distance along the floor and whether
the seat is listed. `InteractTargets::chosen` drops the preference that it ranks by: return it too, and compare in the same
unit (`InteractReach::preference` of the seat's floor point). Change the doc comment there: it says that it is the one
statement of the order.

**Tests:** a person nearer than the stool gets the press. A stool nearer than the person gets it. A chest beside a stool opens. A player who walks
up to the dealer of the Wet Whistle still gets the talk that starts the game.

Do steps 1 and 2 in one push, or players will sit down when they mean to talk.

### 3. Points for the chairs and couches

In `tools/ambition_sprite2d_renderer`, `targets/props/`. Use `contacts=(("seat", (x, y)),)` on the `Piece`, in the coordinates of its drawing: the
middle of the cushion, at the height where the hips rest. `pirate_port_props.py` (`TAVERN_STOOL_SEAT`) is the example. Some modules have their own
helper (`_piece`, `one`) that must pass `contacts` on. `western_bench` and the sofa are the most use for the work.

| Placed | Kind | Seats | Module |
|---:|---|---:|---|
| 13 | `western_bench` | 2 | `frontier_furniture_props.py` |
| 8, 8, 2 | `math_hotel_desk_chair`, `math_hotel_armchair`, `math_hotel_chair` | 1 | `math_hotel_furniture.py`, `math_hotel_props.py` |
| 8 | `authority_office_chair` | 1 | `authority_manifest_office_props.py` |
| 5 | `math_cafe_chair` | 1 | `math_town_interiors.py` |
| 4 | `business_associates_sofa` | 3 | find it by its prefix: the name is put together |
| 3 | `orbital_bench` | 3 | `orbital_station.py` |
| 2, 1 | `pond_cottage_log_seat`, `pond_cottage_armchair` | 1 | `magical_pond_props.py` |
| 2 | `authority_bench` | 2 | `authority_plaza_props.py` |
| 2 | `hill_guild_chair` | 1 | `hill_village_props.py` |
| 2 | `wolfenstein_bench` | 4 | `castle_godwin_dressing.py` |
| 2, 2 | `automaton_cafe_chair_left`, `_right` | 1, with `front` | `automaton_props.py` |
| 2 | `springtime_bench` | 3 | `springtime_props.py` |
| 1 each | `art_directors_chair`, `court_bench` (3), `frontier_field_bench` (3), `history_luanda_chair`, `jean_kitchen_stool`, `jean_parlour_sofa` (3) | 1 | `art_picture_palace_props.py`, `eureka_quad_props.py`, `frontier_field_site_props.py`, `history_central_africa_props.py`, `jean_house_props.py` |

- **Look at the art first:** `ring_seat`, `history_hammock`, `business_patent_bench`, `castle_kitchen_benches`, `orchard_swing_rail`. A hammock is a bed.
- **Not seats:** the work benches (`western_work_bench`, `hill_receiver_repair_bench`, `eureka_lab_workbench`, `first_lab_workbench`, `workshop_*_bench`).
- **Jean is a dinosaur,** so her sofa and stool may be too high for Scout (decision 7). Add the points: she can use them.
- **Chairs that are only a part of a wall picture** cannot be a seat until they are a prop.

Publish the art, take the new pin, and look at Scout on each kind in one picture (a review sheet), not in each room.

### 4. More bodies that can sit

- **People made by `chargen`** (395 of them, about 24 can sit): add `extra_rows: [chair_sit_down, chair_sit_idle, chair_stand_up]` to the character's
  `.chargen.yaml`. The motion and the landmark exist (`chargen/motion.py`, `chargen/sheets.py`). It costs 24 frames in each sheet, so do not give it to
  all: begin with the forms that a player can start as or wears in the story, and then a resident who has a chair in the room.
- **Characters with a rig of their own:** follow `player_robot_v3_chair.py`, which is about 40 lines, and `pose_landmarks` in `player_robot_v3.py`.
- No fallback to the crouch for a body with no rows. It would sit badly everywhere, and hide what is missing.

### 5. Put it in the engine

Now a game without residents (Mary-O, Sanic, a game made outside this repo) cannot sit, because the code is in the crate of the residents. Move it
to `crates/ambition_platformer2d_actor/src/body/furniture.rs`. Its parts are there already: `prop_contacts`, `VoiceHeld`, `pin_pose`, the selection. The crate
already depends on `ambition_combat` (the landmarks). No new crate is needed.

- **The engine has** `Posture`, `FurniturePlace`, `FurnitureUse` (room, slot, posture, floor, contact, times), `SeatOptions`, `offer_seats`, `press`, `advance`,
  and the part of `pin_activities` that draws a seated body.
- **The residents keep** the table and the focus of a listed seat, the gesture, the instrument and its hand point, in a component beside
  `FurnitureUse`. They put their listed seats and their claims into a resource that the engine reads (`ListedSeats`), so the engine names no `Life`.
- **Keep the rollback name** `actor.furniture_use`, and the order of the systems (`BodyStep::VisitsSettled`, then `advance`, `press`, then the residents).
- `NpcLivesPlugin` no longer adds the seats. The engine's body plugin does, and a game with no seat in its art pays for one query on each tick.

**Test:** a small app with the engine's plugins, one body, one prop with `contact:seat` and no `NpcLivesPlugin`: the body sits and stands.

Then remove `seated_rows`: all its values are the same. Its check in the content schema
(`game/ambition_content_schemas/src/npc_lives.rs`) goes with it. A resident whose sheet has no rows then fails `supported`, as with a bed today.

## Done when

- Scout sits on each kind of the table in step 3 that is not too high, and on each place of a couch.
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
