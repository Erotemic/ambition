# Small demos: a build with only some places in it

**Status:** OPEN. (Jon, 2026-12-29.) Read from source and from saved measurements. Nothing here was built or run.

> Can we make a demo version of the game that only contains a select number of scenes and the assets they need efficiently? ... it doesn't include everything and it runs much faster on web due to less data to transport. I want to try doing something like this in a restricted version that lets you do Hylbert's hotel only. And then a second one that includes Roo Badely adventures.

**Owners beside this page:** [web build](../../recipes/web-build.md), [packaged assets](../../tools/packaged-asset-guard.md),
[build and distribution](project-build-and-distribution.md) (B6), [the entry point for other games](public-entry-point.md).

## What a browser pays for now

| Part | Raw | Gzip | Where the number is from |
|---|---:|---:|---|
| All the world files, compiled into the program (`static_map`) | 77.7 MB, 726 rooms | 3.2 MB | measured 2026-12-29 |
| The rooms of the hotel (35) | 1.5 MB | 0.07 MB | measured 2026-12-29 |
| The rooms of the pirates, the ninjas and the voyage (30) | 2.5 MB | 0.11 MB | measured 2026-12-29 |
| The sheet tables of the whole art library, compiled in (`static_content`, and `served_content` too) | 132 MB | about 10 to 11 MB | [Mary-O on the web](../../../dev/measurement-logs/mary-o-web-startup.md), 2026-10-31 |
| All code and data of Mary-O's web build | 196 MB | 23.7 MB | the same page |

Mary-O's page needs 490 to 540 MB of memory and 17 to 18 s to its first canvas (software GPU). A native run used 5.2 s only to prepare the tables of
1,868 sheets. Ambition's own page has all of that **and** the 77.7 MB of maps. It was not measured.

So:

- **The pictures are not the first problem.** With `--served` the browser fetches a picture when a room needs it.
- **The tables and the maps are.** Each visitor downloads, compiles, keeps and reads the tables of about 1,900 sheets and the maps of 726 rooms, to see one hotel.
- **A slice makes the start fast and the memory small. It does not promise more frames per second.** The cost of a frame is the room that you are in. Measure that apart.

## The design

**A slice is a list of places, in one data file.** A tool finds all that the places need. The build then leaves out the weight of the rest.

**Names stay, weight goes.** The small texts (characters, dialogue, quests, items: about 7 MB raw) stay whole. So no name in a script or a dialogue is broken, and no
content check needs an exception. Only three heavy things are cut: rooms, sheet tables, and media files.

```ron
// game/ambition_content/slices/hylberts_hotel.ron
(
    schema: "ambition.slice.v1",
    title: "Ambition: Hylbert's Hotel",
    entry_room: "math_hotel_square",
    // `*` at the end is the only pattern.
    rooms: ["math_hotel_*"],
    starting_items: Some([("swordstance", 1)]),
    // What a door says when its other side is not in this build.
    closed_says: "The rest of the Math dimension is in the full game.",
    // Things that code or a script makes, which no room names. Say why for each.
    also: (characters: [], sheets: [], music: []),
    // Leave to this room to see the end card.
    end_card: Some((flag: "demo_hotel_done", text: "Thank you for staying at Hylbert's Hotel.")),
)
```

```ron
// game/ambition_content/slices/roo_badely.ron
(
    schema: "ambition.slice.v1",
    title: "Ambition: The Adventures of Roo Badely",
    entry_room: "pirate_port_docks",
    rooms: ["pirate_*", "ninja_*", "mockingbird_*", "tad_*", "pvn_voyage_*"],
    starting_items: Some([("swordstance", 1)]),
    closed_says: "That way is in the full game.",
    also: (characters: [], sheets: [], music: []),
    end_card: Some((flag: "demo_roo_done", text: "Roo will be back.")),
)
```

- The second slice is all of `pirates_and_ninjas.ldtk` and `voyage.ldtk`: the port, the cove, the reef, the village, Tad Small's break-in and the Voyage of the Beagle. It begins
  on the docks because both Charlie's film and the way to the cove are there. The Shadow Clan's places stay: Tad's break-in needs them.
- A slice can add another with `includes: ["hylberts_hotel"]`. A third demo with both is then one short file.
- One host, one program, one set of rules. A slice is not a new application (the rule of [build and distribution](project-build-and-distribution.md)).

## The steps

Each is one commit. After step 3 a slice can be played on a desktop. After step 5 it is small.

### 1. Measure the full game on the web

`./build_for_web.sh --served --optimize --copy-assets --brotli`, then `measure_web.cjs`. Record raw and gzip code, cold transfer, memory, and time to the first room. This is
the number that a slice must beat. If the full game does not start, write down why, and go on: a slice can start where the full game cannot.

### 2. The slice file and the finder

- Schema `slice` in `game/ambition_content_schemas`, not in `pack.ron`: the program never reads it at run time except for the fields of step 4.
- `ambition_content_check --slice <file> --slice-inputs out.json`. It writes the rooms, the characters, the sheets, the portraits, the music and the sounds of the slice, each with **why** it is
  in ("`math_hotel_ballroom` places `npc_math_monty`").
- **Roots:** the entities, music, backdrop and tilesets of each room; `also`; the player's looks; every item that the start gives; the HUD, the fonts, the title screen, and the
  shared effects. The hotel makes rooms in Rust (`src/hotel/`): its template names are `math_hotel_*`, so the pattern has them, but its guests come from `hotel/` tables and
  `npc_lives.ron` (`hotel/guest/58008`). Give `src/hotel` one function that lists the characters it can seat, and read that.
- **Follow from a character:** its sheet, its portraits, `form_of` and `skin_of` looks, held items, moves, and from the moves each `summon_ride`, `change_form`, projectile and `vfx`.
  From an encounter: its waves. From a dialogue or cutscene that a room starts: its speakers and each `<<transform>>`.
- The schemas give these edges already (`need_asset`, `refs.rs`, and `--package-inputs`). Add an edge to a schema where one is missing. Do not search for names in text.
- Default for doubt: put it in. A picture too many costs a little; a missing one is a hole in the demo.

### 3. Cut the rooms, and close the doors

- `AMBITION_SLICE=<name>` is read by `game/ambition_content/build.rs` (`embed_worlds`) and, in a build with a source tree, by `worlds.rs`. Both call one function: it takes the text of a world file
  and gives it back without the levels that are not in the slice. A world with no level left is not in the list. The same goes for each `.scenery.json`. Print
  `cargo:rerun-if-env-changed=AMBITION_SLICE`.
- Make the first world of the slice the `required` one.
- **Doors to a room that is not there.** The project loader accepts a map with missing worlds ("partial checkouts"), but what a player sees at such a door was not read to the end. Test it first.
  Then for each loading zone whose `target_room` is absent, the cutter writes a lock row: `Bars(until: "flag.demo_full_game")`, a flag that nothing sets, with `closed_says`. Locks work on edges and doors
  (`door_locks.ron`).
- The closed ways, from today's maps. **Hotel:** `math_hotel_square_west`, `_east`, `_deck_west`, `_deck_east` (to the Gate Hall, the street and the aqueduct). **Roo:** `pirate_cove_entry` and
  `ninja_dojo_entry`, both to `central_hub_complex`.
- **Other ways out:** the gate network lists only gates whose room is there, so SAILING and SILENT can dial each other and nothing else. The Ship of the Imagination is not in the bag. The
  world map shows only the rooms of the slice. A journey or an expedition with a stop outside does not start.
- Hotel numbers still go on for ever: the generated rooms need only their templates.
- Try it: `./run_game.sh --slice hylberts_hotel`. This is also a quick start for a person who works on the hotel.

### 4. The start and the end

- The slice's `title`, `entry_room` and `starting_items` go through the resources that `project.ron` uses now (`StartRoomOverride`, `StartRoomMustResolve`, `PreparedStartingBag`; `app/project.rs`). Do not
  write a second road. The browser has no command line, so the name is compiled in.
- The title screen shows one game: this one. Sanic, Mary-O and Smash have no row.
- The end card is a cutscene that plays one time when its flag is set, and then gives control back. Hotel: set the flag at the treasury's way back to the lobby
  (`math_hotel_spectral_treasury_return`). Roo: when the quest `beagle_voyage` is complete. The words are placeholders for Jon.
- Read each dialogue of the slice for a line that sends the player to an absent place. A line can stay if it is only talk. A **quest** whose next step is outside must not start: give it a condition
  `flag.demo` (set by a slice at the start).

### 5. Cut the sheet tables: the largest gain

- `LibrarySource::prepare` (`crates/ambition_content_pack/src/embed.rs`) goes through every file of the library. Give it the list of step 2. A metadata file that is not in it is not embedded. The
  catalog and the publication check stay as they are.
- `ambition_content_library`'s own `build.rs` calls `embed_library`, so it needs the same variable.
- A character whose sheet is not there keeps its row. If a body with that row is made in play, log one line, `slice: no sheet for X (made by Y)`, and draw the placeholder. That line is how the finder's holes are found.
- **Trap:** a digest of the whole library is compared at some starts. Use the digest of the cut selection on both sides, or a hosted game refuses its guest.

### 6. Cut the files beside the program

- `package_asset_guard.py compose --slice out.json`: publish only the listed files. Its contract check then proves that none is missing.
- **One picture quality for the web.** Android removes the full-size pages that have three smaller tiers. Do the same here, and serve Medium and lower.
- **The sound bank** is one file for the whole game. Build a bank with only the cues of the slice. Do this last: measure how large it is first.
- `build_for_web.sh --slice hylberts_hotel` sets the variable, `--served`, `--optimize`, `--copy-assets` and the output `target/web-demos/<name>/`. Two demos can then be on one site.

### 7. Leave out the other games (only if step 5 is not enough)

`ambition_app` links Sanic, Mary-O and Smash always, and `ambition_content` links the native bosses. Make the three games Cargo features that are on by default. Measure the
gzip of the program with and without them before any larger cut.

## Budget

| | Hotel | Roo |
|---|---:|---:|
| First visit until the player can move (compressed transfer) | 25 MB | 32 MB |
| Data compiled into the program, raw | under 15 MB | under 20 MB |
| Time to the first room on the machine that needs 17 s for Mary-O | under 8 s | under 8 s |

These are first goals, not measurements. 32 MiB was the working budget for Mary-O. Replace them after step 5.

## Tests

- The finder: a small pack with two rooms. A character placed in one, a mount in its move, and a look in its dialogue are all found. One of the other room is not.
- The cutter: the world of a slice has exactly its rooms, and each door to an absent room has a lock.
- One headless run for each slice, on demand and not in the routine run: enter each room, use each door, start each encounter, and fail on a `slice: no sheet` line.
- By hand, in a browser: the lobby, the lift to a large number, the ballroom, the haunted wing and the Gram Reaper. Then the film, the rival's ship, the Mockingbird and Tad Small. Look for a missing
  picture or a silent room.

## Not in this plan

A site to put them on, saves between a demo and the full game, and a page that loads more of the game while you play. The last one is the correct answer for the **full** game on the
web, and steps 2 and 5 are its first half. Do not advertise a demo until Jon says so.
