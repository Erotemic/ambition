# The map of dimensions: one card for each dimension

**State:** ready to build. Written 2026-12-29 from reading the code and the world files. Nothing was built or run.
Pins read: main `88361e34c0`, map assets `ae5bae408c`.
**Next page:** [triangle gates and the museum gate](triangle-gates-and-the-museum-gate.md). The museum is in Art.

## What Jon asked for (2026-12-29)

- "We need to take the non-cannonical worlds off of the main map or organize them into the dimension they belong to.
  The little moon and comet I think are in Frontier."
- "History should become a special location."

Jon is correct about the moon and the comet. `game/ambition_content/src/sky/chart.ron` puts `sky/western`, `sky/alien_moon`
and `sky/comet` in one space, `sky/space`. Science has its own space (`sky/space_science`). This agrees with the ruling that
the Western and Science are separate dimensions and that no space route joins them.

## What exists now

**The main map** is the top level of the Map page, with the title "Dimensions" (95%: it is the only list that has the moon and the comet).

| Part | File and symbol |
|---|---|
| Builds the tree | `crates/ambition_menu/src/map/browser.rs`, `MapAtlas::new` |
| Draws the cards | the same file, `MapBrowser::level` |
| Reads the titles | `crates/ambition_menu/src/map/systems.rs`, `populate_map_rooms` |
| Names the worlds | `game/ambition_content/assets/data/worlds.ron`, fields `id`, `file`, `map_title` |
| World file type | `crates/ambition_platformer2d_world/src/world_manifest.rs`, `AuthoredWorld`, `WorldSource` |

**Cause (97%):** `MapAtlas::new` makes one card at the root for each world FILE. There are 25 files, so there are 25 cards.
A world file cannot say that it belongs to another one. A room can (`map_path`), but only inside its own world.

**A second fault (95%):** `MapBrowser::level` always shows a card that has no rooms and no entrance of its own (`visited: true`).
So a player who has the fog of war sees "Boss" from the first minute. The Boss dimension must be a surprise ([final boss](final-boss.md)).

**The gate terminal has a second list of dimensions.** `gate_terminal.rs` `dimension_name` makes a name from the id: "Pvn", "Authority".
The ids are in `gate_network.ron` (`facilities[].dimension`). Two of them are old (95%):

| Facility | Says | Is in |
|---|---|---|
| `military_gate_annex` | `sandbox` | `authority.ldtk` since 2026-12-14 |
| `home_gate_stack` | `fantasy` | `legacy_rooms.ldtk`, under the sandbox hub |

### Which worlds are canonical

Source: the destination roster in `../ambition_story/docs/storylines/worlds/README.md`, and its section "D15 scope decisions".

- The roster has 16 destinations. Each has a world file.
- **History is cut as a release dimension** there. The page says to audit the game before anybody removes a route or an id.
- Neural goes into Automaton: [ruled by Jon on 2026-12-29](automaton-dimension.md#neural-moves-in-open-jon-2026-12-29). Do that move first. Unfinished is "under review", so it stays on the map.

## Decisions

1. **The root shows 17 cards:** 15 dimensions, then "Special Places", then "Development".
2. A world file can stand **in** another world, or **under** a named card. The engine gets this mechanism. The game gives the data.
3. History goes under "Special Places". It keeps its rooms, its ids, its tests and its two gate addresses. Its grid does not change.
4. This work moves no room and merges no world file. Neural is the exception, and it has [its own plan](automaton-dimension.md#neural-moves-in-open-jon-2026-12-29).
5. A world can be **found**: its card is not on the map until the player has been in it. The developer map shows it always.
6. The gate terminal gets authored names and an authored order. History is last but one there, with the name "Special place: History".

### Each world and its place

| World file | Now on the root | Canonical | New title | New place | Found |
|---|---|---|---|---|---|
| `fantasy` | Fantasy | yes | Fantasy | root | |
| `frontier` | Frontier | yes | Frontier | root | |
| `math` | Math | yes | Math | root | |
| `science` | Science | yes | Science | root | |
| `evil` | Evil | yes (Fascist) | Evil | root | |
| `pirates_and_ninjas` | Pvn | yes | Pirates and Ninjas | root | |
| `dinosaur` | Dinosaur | yes | Dinosaur | root | |
| `noodle` | Noodle | yes | Noodle | root | |
| `magical` | Magical | yes | Magical | root | |
| `art` | Art | yes | Art | root | |
| `business` | Business | yes | Business | root | |
| `authority` | Authority | yes | Central Hub | root | |
| `automaton` | Automaton | yes | Automaton | root | |
| `neural` | Neural | goes into Automaton | none: its rooms are in `automaton.ldtk` | - | |
| `unfinished` | Unfinished | not ruled | Unfinished | root | |
| `boss` | Boss | yes, secret | Boss | root | yes |
| `alien_moon` | The Little Moon | a place | The Little Moon | in `frontier` | yes |
| `comet` | The Comet | a place | The Comet | in `frontier` | yes |
| `voyage` | The Voyage of the Beagle | a place | The Voyage of the Beagle | in `pirates_and_ninjas` | |
| `museum` | Museum | a place | Museum of Superseded Things | in `art` | |
| `history` | History | cut | History | under "Special Places" | yes |
| `sandbox` | Sandbox | no | Sandbox | under "Development" | |
| `hall_of_characters` | Hall | no | Hall of Characters | in `sandbox` | |
| `hall_of_bosses` | Hall of Bosses | no | Hall of Bosses | in `sandbox` | |
| `legacy_rooms` | Legacy Rooms | no | Legacy Rooms | in `sandbox` | |

**The doors already put five of these in the correct spot.** `MapAtlas::place_entrances` draws a group as a landmark at a door that leads into it.
These doors exist, so no art or layout work is necessary:

| Place | Door on the parent's map |
|---|---|
| Voyage of the Beagle | `pirate_port_docks` / `docks_voyage_gangway` |
| Museum | `art_curators_studio` / `studio_museum_door` |
| Hall of Characters, Hall of Bosses, Legacy Rooms | `central_hub_main` / `hall_of_characters_door`, `hall_of_bosses_door`, `gate_stack_portal` |

The moon and the comet have no door: the way there is the sky. They become two cards above the Frontier's rooms. That is what `level` does now for a group with no entrance.

## Every gate destination

The network has 38 rings. It has 31 gates and 7 local arches. All are `Dialed`. A dialed ring has **no fixed target**: the open link gives it.
"Posts" is what is written on the terminal (`gate_directory.ron`). An address with `*` is hidden.

| Address | Zone | Room | Shape now | Listed under now | Listed under after | Posts |
|---|---|---|---|---|---|---|
| TESTING | `hub_public_gate_zone` | `central_hub_complex` | triangle | Sandbox | Sandbox | LEGAL |
| glyphs | `intro_portal_zone` | `gate_stack_lower` | triangle | Fantasy | **Sandbox** | LEGAL |
| glyphs | `math_gate_home_zone` | `gate_stack_lower` | triangle | Fantasy | **Sandbox** | LEGAL, TANGENT |
| SENTINEL | `military_gate_zone` | `military_gate_annex` | triangle | Sandbox | **Central Hub** | LEGAL |
| LEGAL | `authority_concourse_gate` | `authority_concourse` | triangle | Authority | **Central Hub** | TESTING |
| TILLAGE | `hobford_gate_zone` | `intro_gate_clearing` | triangle | Fantasy | Fantasy | LEGAL, SIDING |
| TANGENT | `math_gate_return_zone` | `math_gate_hall` | triangle | Math | Math | LEGAL |
| GENESIS | `primeval_trailhead_gate` | `primeval_trailhead` | triangle | Dinosaur | Dinosaur | LEGAL |
| NEST* | `primeval_rookery_gate` | `primeval_rookery` | triangle | Dinosaur | Dinosaur | LEGAL, GENESIS |
| CITADEL | `evil_gate_return_zone` | `evil_gate_forest` | triangle | Evil | Evil | LEGAL |
| ASCENT | `orchard_gate` | `gnu_ton_orchard` | triangle | Science | Science | LEGAL |
| TESLA* | `trail_survey_gate` | `gnu_ton_works_approach` | triangle | Science | Science | LEGAL, ASCENT |
| GALACTIC | `orbital_station_gate_arrival` | `orbital_station_gate_dock` | triangle | Science | Science | LEGAL |
| SCIENCE | `eureka_gate_arrival` | `eureka_gate_court` | triangle | Science | Science | LEGAL |
| SAILING | `pirate_port_gate_arrival` | `pirate_port_gate_plaza` | triangle | Pvn | **Pirates and Ninjas** | LEGAL |
| SILENT | `ninja_village_gate_arrival` | `ninja_village_gate_shrine` | triangle | Pvn | **Pirates and Ninjas** | LEGAL |
| ALDENTE | `noodle_village_gate` | `noodle_village_square` | triangle | Noodle | Noodle | LEGAL |
| DESTINY | `magical_gate_zone` | `magical_gate_garden` | triangle | Magical | Magical | LEGAL |
| EASEL | `art_plaza_gate` | `art_painters_plaza` | triangle | Art | Art | LEGAL, STALE, GILT |
| STALE | `museum_old_gate_zone` | `museum_old_gates` | steel | Art | Art | LEGAL, EASEL |
| GILT | `museum_bronze_gate_zone` | `museum_old_gates` | round | Art | Art | LEGAL, EASEL |
| DYNASTIC | `history_cradle_gate` | `history_cradle` | triangle | History | **Special place: History** | LEGAL |
| ANTILLES | `history_ayiti_gate` | `history_haitian_revolution` | triangle | History | **Special place: History** | LEGAL, DYNASTIC |
| LEGACY* | `boss_lobby_gate` | `boss_lobby` | triangle | Boss | Boss | LEGAL |
| LEADENSADDLE | `frontier_pad_gate` | `frontier_landing_pad` | triangle | Frontier | Frontier | LEGAL, SIDELINE |
| SIDING | `frontier_siding_gate` | `frontier_siding_station` | triangle | Frontier | Frontier | LEGAL, LEADENSADDLE, SIDELINE |
| SIDELINE | `frontier_capital_gate` | `frontier_capital_civic` | triangle | Frontier | Frontier | LEGAL, SIDING, LEADENSADDLE |
| DEALINGS | `business_plaza_gate` | `business_founders_plaza` | triangle | Business | Business | LEGAL |
| LATENT | `neural_callosum_gate` | `neural_callosum` | triangle | Neural | **Automaton** | LEGAL |
| INSTALLING | `unfinished_staging_gate` | `unfinished_staging` | triangle | Unfinished | Unfinished | LEGAL |
| CELLS | `automaton_works_gate` | `automaton_works` | triangle | Automaton | Automaton | LEGAL |

The arches list only arches of their own world, with no dimension page. They do not change.

| Address | Zone | Room | Shape | Posts |
|---|---|---|---|---|
| GIANTS | `primeval_trailhead_arch` | `primeval_trailhead` | `jungle_arch` | nothing |
| TALLEST | `primeval_treetops_arch` | `primeval_treetops` | `jungle_arch` | GIANTS |
| LIANAS | `primeval_canopy_arch` | `primeval_canopy` | `jungle_arch` | TALLEST |
| DIGSITE | `primeval_tar_pits_arch` | `primeval_tar_pits` | `jungle_arch` | LIANAS |
| STEADY | `magical_heights_arch` | `magical_starlight_heights` | `starlit_arch` | nothing |
| CASTLE | `magical_keep_arch` | `magical_void_keep` | `starlit_arch` | STEADY |
| CANDLE | `magical_heart_arch` | `magical_void_heart` | `starlit_arch` | CASTLE |

`frontier_gate_night` also holds a drawn triangle ring and dialer. It is the capital's gate in a story scene. It is not in the network.
The moon, the comet, the voyage and the halls have no gate. Both [museum rings](triangle-gates-and-the-museum-gate.md) require Scout’s pass.

## Steps

### 1. A world can stand in another world (engine)

- `world_manifest.rs`: add `pub enum WorldMapPlace { In(String), Under(String) }`. `In` is a world id. `Under` is a card title.
  Add to `AuthoredWorld` and `WorldSource`: `map_place: Option<WorldMapPlace>` and `map_when_found: bool`, both `#[serde(default)]`
  in the authored type. Copy them in `manifest`. Fix the struct literals that `grep -rn "map_title: None"` finds.
- `world_manifest_problems` already refuses bad rows. Add two refusals in that function: `In` names no world of the file; the `In` rows make a circle.
- `browser.rs`: `MapHierarchy` gets `world_places: BTreeMap<String, MapPlace>` (`In(String)` or `Under(String)`) and `found_worlds: BTreeSet<String>`.
- `MapAtlas::new`: put the world group in a function `world_group(world) -> (key, MapEntryId)`:
  - no place: key `[world]`, parent `ROOT`;
  - `Under(title)`: key `[title, world]`, parent the card `[title]`, which it makes when it is absent;
  - `In(parent)`: key `[parent's key.., world]`, parent `world_group(parent)`.
  The room groups (`map_path`) then add to that key, as now. Do not change `room.world`: `level` compares it for the fog of war.
- After the loop, sort the root's children: worlds first, then `Under` cards. Keep the order in each part. "Special Places" is before
  "Development" because of an explicit rule: give the cards the order of `MapHierarchy::cards: Vec<String>`, in which `populate_map_rooms`
  writes each `Under` title in the order of `worlds.ron`, with the primary world's card last.
- `level`: before it places a card that has no entrance, test `on_map(child)`:
  - `reveal_all` or `is_here(child, current)`: yes;
  - a found world: yes only if a room of it, at any depth, is visited;
  - an `Under` card: yes only if one of its children is on the map;
  - other: yes.
- `systems.rs`: move the loop over `worlds.worlds` into `pub fn world_hierarchy(manifest: &WorldManifest) -> MapHierarchy` and use it in
  `populate_map_rooms`. A game that already set a row keeps it (`entry().or_insert`). Use this function in the two tests of `the_map_page.rs` that build the titles by hand.

Tests, in `browser.rs`:
- `a_world_in_another_world_is_a_group_of_it`: worlds `frontier` and `moon`, with `moon` in `frontier`. The root has one card. Open it: "moon" is in it.
  From a room of the moon, the map opens on the moon, Up opens the Frontier with the moon `here`, and Up again opens the root with the Frontier `here`.
- `a_door_into_a_nested_world_is_a_landmark`: a door from a room of the parent to a room of the child gives a `Landmark` at the door.
- `a_found_world_is_on_the_map_after_a_visit`: absent, then present after one visited room, and present with `reveal_all`. Its `Under` card does the same.

Run: `cargo test -p ambition_menu map::` and `cargo test -p ambition_platformer2d_world world_manifest`.

### 2. Give each world its place (data)

Write the table above in `worlds.ron`. Example:

```ron
(id: "world.alien_moon_ldtk", file: "alien_moon.ldtk", map_title: Some("The Little Moon"),
    map_place: Some(In("world.frontier_ldtk")), map_when_found: true),
(id: "world.history_ldtk", file: "history.ldtk", map_title: Some("History"),
    map_place: Some(Under("Special Places")), map_when_found: true),
```

Keep the sandbox as the first row: the first row is the boot world.

Test in `game/ambition_app/tests/the_map_page.rs`, `the_dimensions_page_shows_one_card_for_each_dimension`:
use the shipped manifest and levels with `reveal_all`. The root titles are the 16 dimensions, "Special Places" and "Development", in that order.
Open "Frontier": "The Little Moon" and "The Comet" are in it. Open "Art": the museum is a `Landmark`. Open "Pirates and Ninjas": the voyage is a `Landmark`.
Then use `reveal_all: false` and one visit, `intro_moor`: "Boss" and "Special Places" are absent.

Run: `cargo test -p ambition_app --test app_it -- the_map_page`.

### 3. Names and order in the gate terminal (data)

- `ambition_content_schemas::gate_network`: `AuthoredGateNetwork` gets `dimensions: Vec<(id, name)>` as a small struct `AuthoredDimension`, `#[serde(default)]`.
  `lower` puts it in `GateWords` as `dimensions: Vec<(String, String)>`. `GateWords` is already an argument of each function that needs a name.
- `gate_terminal.rs`: `list` puts the dimension rows in the authored order. An id with no row comes last, with the name that `dimension_name` makes now.
  `model` uses the same name in its heading.
- `gate_network.ron`: write the names of the table above. Order: Central Hub, Fantasy, Frontier, Math, Science, Art, Business, Automaton, Magical, Noodle,
  Pirates and Ninjas, Dinosaur, Evil, Unfinished, Boss, "Special place: History", Sandbox.
- Correct the two old facilities: `home_gate_stack` is `sandbox`, `military_gate_annex` is `authority`.

Checks from reading: a gate has no reach and no dimension rule, so these two edits change no dial. The annex still posts LEGAL, and the capital posts TESTING.
Thus `every_terminal_away_from_home_posts_a_way_home` stays true.

Test in `gate_terminal.rs`: extend `the_directory_groups_only_listed_gates_and_back_restores_its_position`. SENTINEL is on the page "Central Hub".
"Special place: History" is after each canonical dimension and has two gates.

Run: `cargo test -p ambition_content gate_`.

### 4. Documents

- `crates/ambition_menu/MODULES.md`, the notes: `map_place` and `map_when_found`.
- `history-dimension.md`, the state line: History is a special place, not a release dimension. The atlas work is not selected for the release.
- `gate-network.md`: the terminal's names and order.

## Traps

- `map_path` must not be used for this. It works only inside one world.
- Do not give a nested world its parent's `world` value. Rooms of two files can have the same coordinates, and the fog of war would join them.
- An entry of the browser is found again by its key. A test that opens a card must take the id from the view, not from a number.
- `rooms.to_mut()` in `map_page.rs` copies nodes for companion pins. It needs no change.
- In space (`sky/space`) the current room is not on the map. The map then opens on "Dimensions". That is so now, and it stays so here.

## Out of scope

- A picture of the multiverse, or a star chart, in place of cards.
- To remove Unfinished. To delete History or its art.
- The time travel idea of the old History page in the story repo.

## Done when

- The root of the Map page has 17 cards in the developer map, and no moon, comet, voyage, museum or hall is on it.
- Each of those five places opens from its parent. Up returns to the parent.
- History is under "Special Places" on the map and is a special place in the terminal.
- The tests of steps 1 to 3 pass.
