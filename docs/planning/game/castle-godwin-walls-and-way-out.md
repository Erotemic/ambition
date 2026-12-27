# Castle Godwin: walls inside, and the way out after Wolfenstein

**Status:** not started. Three parts; each can land alone, but do part 3 with part 1. The facts here were read from the source and the maps on 2026-12-26. Nothing was
run. Numbers with "tune" are first guesses.

Jon (2026-12-26): "there are lots of posters, but they're not hung up on actual walls. We need to have like an interior for Godwin inside
the castle." And, on the wall that needs a switch: "Maybe we just have the door locked until you beat Wolfenstein. And then maybe [Morinu]
comes back and unlocks the door for you so you can get out the quick way."

One agent at a time writes `evil.ldtk`. Items 6 and 8 of the [cast queue](../queues/cast-and-combat.md) write it also.

## Part 1: walls inside the castle

### Why the posters float

`castle_godwin_gatehouse`, `castle_godwin_barracks`, `castle_godwin_tower` and `castle_godwin_great_hall` have no wall behind the play. Behind it is
only the parallax theme (`castle_godwin`, or `castle_godwin_lab` in the tower), which is painted as a great hall far away. It moves more slowly than the room, so
a poster in the room slides over it and hangs on nothing. Confidence 95%.

The kitchens, the workshop, the complaints office, the cells and the guild room each have a room picture. The throne room has three repeated
cards, and its posters are on stone. Do not change those rooms in this part.

### What to build

A kit of wall bays in the sprite renderer, `targets/props/castle_interior_props.py`. Each bay is an opaque picture 320 wide, except where a window is
open. They are `backdrop: true` rows in `game/ambition_content/assets/data/prop_sheets/castle.ron`.

| Bay | What it shows |
|---|---|
| `castle_bay_plain` | Iron-grey blocks and a rail at hand height. **Posters hang only here.** |
| `castle_bay_window` | A tall barred window, open: the parallax shows through it, so the storm outside stays |
| `castle_bay_pier` | A square pier with the regime's banner |
| `castle_bay_barracks` | Painted plaster, a duty board, hooks with coats and helmets |
| `castle_bay_lab` | White tile, pipes, a gauge |

- Use the palette and the stone of `castle_throne_backdrop.py`: low contrast, no black outline, and **no lit level top**, which is the sign of a thing to
  stand on. The wall must stay quieter than the actors and the floor.
- Use only the invented mark (`evil_faction_mark.py`).
- Make each bay 720 high, and those of the great hall 848. That covers the ceiling (48) to past the floor. The part below the floor is hidden
  by it, so the gap of the engine queue's item 10 cannot show here.
- Two or three variants of the plain bay (a crack, a stain, a patched block), so that the repeat does not show.

Lay them in `generators/castle_godwin/make_specs.py` with a helper `bays(room, kinds)`, one `piece` for each 320 px from the west wall:

| Room | Width | Bays, west to east |
|---|---|---|
| gatehouse | 1600 | plain, plain, plain, plain, window |
| barracks | 2560 | window, barracks, plain, pier, barracks, window, plain, plain |
| great hall | 1920 | the throne room's cards, and one plain bay behind each poster ([part 3](#part-3-the-look-of-the-castle)) |
| tower | 1024 | lab bays 512 wide, repeated up its 1792 px, a window on every second storey |

Then put each poster in the middle of a plain bay, its middle about 110 px above the floor or the ledge below it (tune). Their places are the
`standing("poster_...")` and `standing("wanted_...")` calls. No poster may cross the edge of a bay, a ledge or a torch. The poster of the barracks at
x 880 is 260 px over the floor: lower it, or hang it over a bunk ledge.

The gatehouse has two holes in its floor (the drain and the kitchen stair). The bay shows in them. Look at both.

**Done when** each of the four rooms is filmed at the player's camera, in the 2D and the perspective view, and every poster is on a wall that
moves with it. A test over `evil.ldtk`: each `castle_*poster*` prop of these four rooms is inside one `castle_bay_plain`.

## Part 2: the way out

### Now

In the final hall the door `castle_godwin_throne_passage` goes up the old drain to the gatehouse. In front of it is a cracked wall
(`castle_godwin_throne_drain_wall`). A lever breaks that wall, and a cage holds the lever until `boss.cleared castle_godwin.wolfenstein_inugami`. So the
player wins, and must then find a lever to leave. The same lever opens the cracked floor in the gatehouse
(`castle_godwin_gatehouse_drain_mouth`), so the drain stays a shortcut.

### After

The door has bars. When the Inugami is dead, Morinu comes back, breaks the lock with one talisman, says a line and goes. There is no lever, no cage and no
wall.

**Step 1: the door.** This step alone is a full fix, without her.

1. In `make_specs.py` (`throne`) remove the `DRAIN_LEVER` lever, the `lever_cage` and the `drain_wall`. Keep the stone lintel, the door and its two
   posters. Remove `drain_breach` from the final hall, and draw an iron door frame in its place. The entities must go from the map also.
2. In `data/door_locks.ron` add `"castle_godwin_throne_passage": Bars(until: "world.flag_set castle_godwin_way_out_open")`. The bars, their movement and their
   sound are the engine's ([door locks](../engine/door-locks.md)).
3. In the gatehouse change the `gated_by` of `drain_mouth` to the same flag. It must stay shut until then: it is a shortcut to the boss's end.
4. Add a scene `castle_godwin_way_out`:

   ```ron
   (
       id: "castle_godwin_way_out",
       starts_in: ["castle_godwin_throne"],
       starts_when: Some("boss.cleared castle_godwin.wolfenstein_inugami"),
       holds: Cast,
       beats: [
           // Her visit for the great seal ends, then she comes for the door.
           WaitFor(condition: "actor.count_is npc_ninja_morinu 0", seconds_at_most: 4.0),
           WaitFor(condition: "actor.count_is npc_ninja_morinu 1", seconds_at_most: 4.0),
           Wait(seconds: 1.3),
           SetFlag(id: "castle_godwin_way_out_open", on: true),
       ],
       seen_flag: Some("castle_godwin_way_out_seen"),
   ),
   ```

   Both waits have a limit and no beat can fail, so the door always opens, with or without her. If the player quits before that, the scene plays on the
   next visit and opens it. A save that beat him before this change gets it in the same way.
   `intro_barrow_king_falls` in `cutscenes/intro.ron` is a scene of the same kind.

**Step 2: Morinu.** She comes as she does in the fight: the head's conductor summons her, and a status that she holds from birth performs the visit.
Do not move the Morinu who lives in the ninja village.

1. In `morinu.rs` add the status `WAY_OUT` (`ambition.morinu_way_out`) and its entry. Beats: `blink_in` with her smoke; `cast`, turned to the door, not to a
   foe; at `THROW_AT_S` one volley (`VOLLEY_FX`) to the door, 250 px west of her; at `FLY_S` later `SEAL_FX` on it; then her line, as now. It must
   work with no foe in the room: `visit_tick_of` turns her to the nearest foe, so give the door as the target.
2. In `inugami.rs`, in the branch for a dead head, submit a `BossSummon` one time, with the label `morinu_way_out`, when `dead_for` passes 2.6 s
   (tune: the hellfire row is 1.96 s). Only if `lived`: a head built dead must not call her. Place her at `hall.left + 330`, 80 px over the floor.
   Her talismans land 1.27 s after her birth (`DISPEL_AT_S`), so the scene's 1.3 s fits.
3. Her words (Jon can change them): "The short way, ripple-foot." when she comes, and "I was never here." when she goes.

She knows nothing about the gate or its address in this scene.

**The copy in the Hall of Bosses.** `hall_wolfenstein_arena` has its own lever, cage and wall. Remove them, and leave its door open: it only goes back to the hall.
The same conductor runs there, so give the summon a condition: only when the encounter is `castle_godwin.wolfenstein_inugami`.

**Correct with it:** `CAGE` and the last step of `examples/inugami_e2e.rs` (wait for the door's bars to open), the docstring of `throne` in `make_specs.py`,
"Return route" in [bosses](bosses.md), and the looks `castle_cracked_wall` and `castle_cracked_niche` if nothing uses them.

**Done when** these tests pass, and the end of the fight is filmed:

- Before the death the door refuses the press. After it, the flag is set in 10 s, and the door and the gatehouse's floor are open.
- With her summon removed, the door still opens.
- Leave the game in the 2 s after the death and come back: the door opens.
- A rewind over the death gives one Morinu and one opened door.
- A walk from the final hall, up the drain and out of the front door.

## Part 3: the look of the castle

Jon (2026-12-27), on the fight before Wolfenstein: "there's a lot of Z ordering problems on the props, and like the platforms have all these scaffolds, and
it just makes the scene kind of look noisy. The Wolfenstein encounter has much better backgrounds than the rest of Castle Godwin, and I think we need
to pass at that too."

That fight is the muster in `castle_godwin_great_hall`. The facts here were read from the source and the pinned map on 2026-12-27.

### Why it is noisy

**The scaffolds and the bad order are one problem (95%).** `great_hall()` calls `supports(400, 447, 1120, 385)`, which puts posts under all eleven ledges, down to the
floor. The game draws posts in front of all scenery (`STRUCTURE_FRONT_Z`, `crates/ambition_render/src/rendering/world.rs`), so that a house front cannot hide what
you stand on. Here they go across the props:

| Room | Cells of posts and beams | Props with a post across them |
|---|---:|---|
| great hall | 208 | the rally podium (through its middle), both searchlights |
| barracks | 161 | all three bunk beds, the mess table |
| tower | 797 | all three specimen vats, a coil |
| gatehouse | 130 | one poster |
| throne room, and the five furnished rooms | 0 | none |

**The background (99%).** The throne room has three repeated scenery cards at three depths (`castle_throne_wall`, `castle_throne_arcade`, `castle_throne_chains`). The
other four rooms have only the parallax theme.

### What to do

1. **Remove the posts from the four rooms:** the three `supports(...)` calls (great hall, barracks, tower) and the `trestle` list of the gatehouse in
   `generators/castle_godwin/make_specs.py`. Look that the old cells of the `Structure` layer go. The ledges of the throne room have no posts and read well.
   Do not change `STRUCTURE_FRONT_Z`: other places need it.
2. **Show what holds each ledge without a post in front.** Draw a stone corbel under each end of a ledge as part of the wall behind it (part 1's bays), in the
   wall's low contrast. In the barracks the bunk bed is the support: line each ledge up with its bed.
3. **Give the great hall the throne room's three cards.** Its size is that of the arena: 1920 wide, a vault at 48 and a floor at 832. Copy the way
   `throne_course.py` writes them into `evil.scenery.json` (from its line 135), with the depths unchanged and only the repeats that this
   room needs. The cards replace the great hall's row in the table of bays in part 1. Its two posters need a wall: one `castle_bay_plain` 320 wide behind each.
4. **Bring the gatehouse, the barracks and the tower to the same standard.** Their bays (part 1) are the near layer. Behind each open window use `castle_throne_wall` in place of
   the painted hall of the theme, and in the tower and the gatehouse `castle_throne_chains` in front of the bays. Use the throne's palette in all of them.
5. **Clear the picture of the muster.** The soldiers and the player must be the darkest and sharpest things in it. Keep one podium and two searchlights, and put
   nothing else behind the two galleries. Move `gallery_step_*_3` and `_4` only if they cover the podium at the fight's zoom (1.2).

Do not change where the player can stand: every ledge keeps its place and width. `a_route_over_rooms` goes through these rooms.

**Done when** no `Prop` of the castle has a cell of the `Structure` layer across it, and stills of the great hall (empty, and in the second wave), the gatehouse, the barracks and
the tower stand beside a still of the throne room and look like one castle. Look in the 2D and the perspective view.

