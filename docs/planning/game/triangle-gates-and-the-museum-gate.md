# Triangle gates, the museum's secret gate, and the missing Alice and Bob

**State:** ready to build. Written 2026-12-29 from reading the code, the world files and Git. The game was not built or run.
The old gate sprites and the Alice and Bob walks were drawn with the renderer's own code in a scratch directory.
Pins read: main `88361e34c0`, map assets `ae5bae408c`, sprite renderer `262412e173`.

## What Jon asked for (2026-12-29)

- "We should replace the old circle gates with triangle gates."
- "Gepetto's museum of superceded things should have a secret (non-GA) gate that uses the old gate sprites. I think there are 2 good ones worth preserving."
- "Gepetto's museum currently I think is missing a milestone in the Alice and Bob progression."

The first note replaces the ruling of 2026-10-31 ("Put the circle as the gate for the jungle dimension").

## What exists now

### Every circle gate

The [map page](map-of-dimensions.md#every-gate-destination) lists all 36 rings. A scan of every pinned world file gives this:

| Prop kind | Rings placed | Where |
|---|---|---|
| `triangle_gate_ring` | 28 (27 in the network, and the scene copy in `frontier_gate_night`) | each dimension but Dinosaur |
| `gate_ring` (the circle) | **2** | Dinosaur only |
| `jungle_arch_ring`, `starlit_arch_ring` | 4 and 3 | local arches at a door's size. They are not circle gates. Keep them |

The two circles:

| Address | Room | Props to change (name, kind now) | Position | Terminal |
|---|---|---|---|---|
| GENESIS | `primeval_trailhead` | `Primeval Gate (Trailhead) Ring` `gate_ring`; `... Portal` `gate_portal`; `... Dialer` `gate_dialer` | 80, 192; dialer 380, 424 | `primeval_gate_terminal` |
| NEST (hidden) | `primeval_rookery` | `Rookery Survey Gate Ring`, `Portal`, `Dialer`, same kinds | 80, 192; dialer 380, 424 | `rookery_gate_terminal` |

No scenery, cutscene or dialogue names a circle gate (90%, a text search). Both shapes have one box, 288 x 288, and one zone, 144 x 288
(`SHAPE_BOXES` in `tools/ambition_ldtk_tools/specs/gate_network/gates.py`). Both dialers are 64 x 56. So no position changes.
The terminal panel reads the ring's prop kind (`TerminalParticipants::triangular`), so its dial becomes a triangle with no code change (95%).

### The old gate art

All versions are in the renderer, `ambition_sprite2d_renderer/targets/props/interdimensional_gate.py`. Dates are commit dates.

| # | Look | Commits | What it is |
|---|---|---|---|
| A | **The steel ring with water** | `5040a431` (2026-09-28) to `e462ef1c` (2026-10-19) | A free ring of blue steel. Bronze plaques with cream letters. Λ is at the top. Three clamps have round amber lamps. The band turns (`spin`). The surface is bright blue water with ripples |
| B | **The bronze arch with the triangle wormhole** | `e032a8eb` (2026-10-24) to now | The circle that is in the game today. Old bronze in a stepped base, cyan glyphs, Δ at the top, position grids. A triangle door opens in a round blue surface |
| C | The first steel ring | before `5040a431`; also in the archived history | Ring A without lamps. The surface is a pale disc with a thin spiral |
| D | The bronze arch with water | `cd3532b8` to `faa9c509`, a part of one day (2026-10-24) | The base and bronze of B with the water of A |
| E | The round dialer | `gate_dialer` in `gate_network_props.py`, polished in `7711bec8` | The console with a round dial. It has no customer after step 1 |

**Preserve A and B.** A is 85% and B is 80%; 70% that this is the pair that Jon means.
- A is the look that is farthest from the present one: another metal, another surface, and a ring that turns. No current prop keeps it.
- B is the best finished circle, and step 1 takes it out of the world. It is still a target, so it costs nothing to keep.
- C is a weaker A. D is A's surface in B's frame: the two together already show it.
- Keep E too, as the console of the secret gate.

### A gate that is not the GA's

The engine has it. `GatePortalCommand::Switch(id)` in `crates/ambition_platformer2d_world/src/rooms/gate_portal.rs` opens a portal while a save switch is on.
Each shipped row is `Dialed` now, but the code path is live in `tick_portal_phases_system`, and `crossing_through` then uses the zone's authored target.
Such a gate has no row in `gate_network.ron`. Thus it has no address, no terminal and no place in a directory, and no ring can dial it.
"GA" is the Gate Administration. The story allows gates that it does not control: see `../ambition_story/docs/storylines/worlds/gate-network.md`.

### Alice and Bob in the museum

`museum_alice_and_bob` ("The Ascent of Sprite") has five panels: `STUDIES` in the renderer's `museum/procession/__init__.py`, and `procession()` in the museum's `make_specs.py`.
Compare them with the renderer's `design_history/lineages.yaml`:

| Look | Alice | Bob | In the museum |
|---|---|---|---|
| Jointed puppet, 2026-05-21 | `5d206dc8b` | `5d206dc8b` | I |
| Long coat; tool belt, 2026-05-21 | `739c173d2` | `90cf3b20d` | II |
| Satchels, 2026-07-12 | `ac2c9c47f` | `38f1fec37` | III |
| White coat, 2026-09-05; first wrench, 2026-10-05 | `b656e038c` | `3ef6613c5` | IV |
| Teal jacket again, 2026-09-05, ten minutes after the white coat | `341958b56` | none | **no** |
| **Long teal coat, 2026-10-25; scarf and field gear, 2026-12-19** | `0d2b3650` (`alice_v2`) | `bc205327`, `641637e0` (`bob`) | **no** |
| Drawn by hand, 2026-12-27 | `87b28fa7a` (`alice_v3`) | `2d0c29b40` (`bob_v2`) | V |

**The missing milestone is the pair `alice_v2` and `bob` (93%).** It WAS the last panel. Commit `9bc9efd2` in the renderer put the new pair in its place on 2026-12-27, and
`f739149` in the map assets changed its label from "2026-10-25 Opus 5.5 / 2026-12-19 GPT-6" to the new date. No panel took the old pair.
`art-dimension.md` says why: the look just before "is too near to it". Jon's note replaces that sentence.

**Runner-up (5%):** Alice in the restored teal jacket (`341958b56`, GPT-6). It was her look in the game for seven weeks, and the white coat was not.
But it has no Bob of its own, so it cannot be a pair.

## Decisions

1. Both circles become triangles, with triangle dialers. The Jungle keeps its mossy arches.
2. The secret gate is a pair, joined for ever: ring A in the museum, ring B at the far end. So both old gates are in use, and each one is the way back.
3. **The far end is the Cradle in History.** Jon wants History as a special place, and a superseded gate to a superseded dimension is a good joke.
   The GA's own ring stays in the Cradle.
4. One save switch, `museum_old_gate`, opens both ends. It is on the round dialer in the museum. It starts off. After that, it stays as the player leaves it.
5. The gate is in a new room, `museum_unlisted`, west of The Missing Model, behind a false wall. That wall is a dead end now, under the west steps.
6. Ring A gets new prop kinds. Ring B keeps `gate_ring` and `gate_portal`.
7. The old pair becomes panel V. "In step" becomes VI. The pair is also a fifth look in Smash.

## Steps

### 1. The Jungle's two circles become triangles

Both rooms are LDtk-owned (`dinosaur.generated.json` has no generated room). Edit in place, in the map repository:

- In `primeval_trailhead` and `primeval_rookery`, set the field `kind` of the three props by `name`, with `entity set-field` (see `hub_edit_yaml` in `make_gates.py` for the file's form):
  `gate_ring` to `triangle_gate_ring`, `gate_portal` to `triangle_gate_portal`, `gate_dialer` to `gate_dialer_triangle`.
- Change nothing else. The names join the props to `gate_portals.ron`.
- `make_gates.py`: `RECEIVER_TERMINALS`, the rookery row, from `"round"` to `"triangle"`, and its comment. `gates.py`: the comment on `RING_SHAPES`. Keep the shape `"round"`: step 3 uses it.
- Comments in `various.ron` and `gate.ron` that call the circle the Jungle's. `gate-network.md`, the paragraph on shapes and the checks at "the trailhead has a circle".

Checks: `cargo test -p ambition_content gate_`, and the dev check
`cargo test -p ambition_app --test app_it -- --ignored each_destination_is_reached_from_the_hub`, which dials GENESIS and returns.
Capture both rooms with the default renderer at Medium. Look at the foot of the ring on the floor, and at the rookery's rope over the dialer.

### 2. Publish the steel ring (sprite renderer)

- New module `targets/props/steel_ring_gate.py`. Take the drawing code from
  `git show e462ef1c:ambition_sprite2d_renderer/targets/props/interdimensional_gate.py`. That version has no drop shadow (`333e7160` removed it). State the source commit in the module text.
- Targets `steel_gate_ring` and `steel_gate_portal`. Write no glyph sheet: a ring that nobody dials lights no glyph, and `sync_ring_lit_glyphs` skips a kind that has none.
- **Rename the row `spin` to `charge`.** The game asks for `charge` as the portal opens (`sync_portal_ring_animation`). Keep its 30 frames of 34 ms. Here the band does turn, as it did.
- Keep the portal rows: `opening`, `stable`, `closing`, `swallow`, `emit`.
- Draw at 384 x 384. `SUPER` is 4, so the drawing is 768 px, and only the last resize changes. The old 192 px frame is too soft at 288 units.
- Keep `_assembly_body_metrics` for both sheets, scaled to the new frame, so that the water stays inside the ring.
- Use the present helpers for `lerp`, `smoothstep` and colours, not the old local copies.
- `data/prop_sheets/museum.ron` in the game: `"steel_gate_ring": (frame_sample_inset: 2)` and the same for `"steel_gate_portal"`.
  A new target is published with no other list (`sprites.yaml`, `runtime.except`).

Publish: `./scripts/regen/sprites.sh --target steel_ring_gate`, then the quality variants of `AGENTS.md`. Compare the sheet with the picture of `e462ef1c`.

### 3. The room and the pair

**Map tools.** `gates.py`: add `"steel": ("steel_gate_ring", "steel_gate_portal")` to `RING_SHAPES` and the round box to `SHAPE_BOXES`.
`gates.ring` gets `to: tuple[str, str] | None = None`. With it, the zone has that `target_room` and `target_zone`, and `bidirectional=True`.

**Museum**, `generators/museum/make_specs.py`:

- `Gallery` gets `secret: bool = False`. Put `Gallery("museum_unlisted", "Not on the Plan", 800, unlisted, secret=True, scene="interior_vaulted_library", spawn=700)` at the start of `WEST`.
- In `galleries()`, an edge zone id gets the prefix `secret_` when either side of the join is secret. Use one function for the id, so that both sides agree. The map then hides the room until a visit.
- In `grand_hall`, leave secret galleries out of the directory. Leave them out of the tour: no `tour_stop`.
- The floors join by the generator's rule: the floor of `museum_orrery` is 960 and the new one is 576. The opening is 160 high.
- The painted wall of The Missing Model (`museum_orrery` scenery card) covers the opening. The trim stops above it. That gap in the trim is the clue, so do not mark it.
- `unlisted(w, floor)`:
  - `gates.ring("Museum Old Gate", "museum_old_gate_zone", 300, floor, "the old gate", shape="steel", to=("history_cradle", "history_old_gate_zone"))`
  - `prop("Old dialer", "gate_dialer", 196, floor - 56, 64, 56)`
  - `Switch` at 216, `floor - 44`, 24 x 32: `id="museum_old_gate"`, `name="the old dial"`, `prompt="Turn the dial"`, `action="ToggleFlag"`
  - `plaque("old_gate", 444, 180, 320, [("title", "THE OLD GATE"), ("credit", "2026-09-28   Claude Opus 5.5"), ("status", "Not on any list")])`
  - two packing cases at x 640 and 720, as in `storeroom`. No Geppetto: Jon can add a line later.

**The Cradle**, `generators/history/make_specs.py`, `cradle()`:

- `gates.ring("Cradle Old Arch", "history_old_gate_zone", 1704, FLOOR, "the old arch", shape="round", to=("museum_unlisted", "museum_old_gate_zone"))`.
  It stands between the thorn boma (it ends at 1688) and the first ledge (it starts at 2000).
- Move hyena 1 from 1900 to 2120, so that nobody arrives in its mouth.
- `sign("cradle_sign_old_arch", 1848, FLOOR - 330, "An arch. It was here first.", 300)`.
- A traveler who arrives is east of the boma. The way back is the arch, and the way on is east. So a shut boma traps nobody.

**Portals**, `gate_portals.ron`:

```ron
// The museum's old gate and its far end. No dial opens them: they are not in
// the gate network. One switch, on the old dialer, opens both.
"museum_old_gate_zone": (
    command: Switch("museum_old_gate"),
    portal_sprite_name: "Museum Old Gate Portal",
    ring_sprite_name: "Museum Old Gate Ring",
),
"history_old_gate_zone": (
    command: Switch("museum_old_gate"),
    portal_sprite_name: "Cradle Old Arch Portal",
    ring_sprite_name: "Cradle Old Arch Ring",
),
```

Run each generator with `--apply` and no `--relayout`. Commit the map repository, then the pin.

Tests:

- `the_gate_network.rs`, new `the_museums_old_gate_opens_by_its_switch_and_by_no_dial`. Start in `museum_unlisted`. Before the press, the phase of `museum_old_gate_zone` is `Shut` and an Interact press in the ring keeps the room.
  Press the switch, wait until `portal_on`, and use `go_through`: the room is `history_cradle`, and the body stands in `history_old_gate_zone`. Use `go_through` again: back in `museum_unlisted`.
  Neither zone is a ring of `GateNetworkCatalog`.
- `the_art_dimension.rs`: add `("museum_orrery", "museum_unlisted")` to `WAYS` (26 rows).
- `the_history_dimension.rs`, `the_rooms_of_the_history_grid_join_where_history_did`: the Cradle's neighbors are now two, the southern coast and `museum_unlisted`. Change the count and its comment.
- `the_map_page.rs`: with the fog of war, from `museum_orrery`, the map does not show "Not on the Plan". After a visit it does.
- The existing `each_gate_portal_names_what_a_world_file_holds` covers the names.

Captures at Medium: the room with the gate shut and open, the west wall of The Missing Model, and the arch in the Cradle.
In the first capture, make sure that the steel ring touches the floor. It has no base. If it floats, correct the body in `_assembly_body_metrics`, not the map.

### 4. The missing pair, panel V

**Renderer**, `museum/procession/__init__.py`:

- Add a row before `stride`: `("courier", "Long coat and long scarf", None, None)`.
- `panel` now uses "no name" to mean the present pair. Make it explicit: give each row its walkers.
  Rows I to IV use `walking_pair(alice, bob)`, `courier` uses `walking_pair(None, None)` (it still draws `alice_v2` and `bob` in their own clothes), and `stride` uses `present_pair()`.
- Panel V has two medallions, like I to IV. On the left is the still pose: frame 0 of `idle` from the same two rigs, 190 px high, with the resize that `study` uses. On the right is the walk.
- The frame is on the first and the last panel by index, so it needs no change.

**Map**, `procession()` in the museum's `make_specs.py`:

```python
("courier", "V. Long coat and scarf", "2026-10-25  Opus 5.5", "2026-12-19  GPT-6"),
("stride", "VI. In step", ...),
```

The credits are the ones that the label had before `f739149`. The gallery's width goes from 1600 to **1856** (160 + 6 x 256 + 160). The First Morning moves 256 east by the generator.

**Game:**

- `data/prop_sheets/museum.ron`: `"museum_courier": ()`.
- `art.yarn`, node `art_museum_pairs`: "In each of the first four frames" becomes "first five frames". "Why only two in the last frame?" stays true.
- Smash looks: `npc_alice_05_courier.ron` (`form_of: Some("npc_alice")`, `generation: Some((lineage: "alice", era: "courier"))`, `tags: ["smash_skin"]`,
  `manifest: "sprites/full/alice_v2_spritesheet.ron"`, name "Alice (Long Coat, Satchel)") and `npc_bob_05_scarf.ron`
  (`manifest: "sprites/full/bob_spritesheet.ron"`, name "Bob (Long Scarf)"). Copy the form of `npc_alice_04_white.ron`. Add both to `pack.ron`. They need no new art: the two sheets are still targets.
- `art-dimension.md`: "The last pair ..." paragraph: remove "It has no panel for the look just before, which is too near to it." Say five earlier designs, not four.

Checks: publish `museum_courier`, look at the six panels in one row, then run `cargo test -p ambition_content` and
`cargo test -p ambition_app --test app_it -- the_art_dimension`. For the Smash rows: `cargo test -p ambition_demo_smash_app`.

### 5. Documents

- `art-dimension.md`: the room "Not on the Plan", how to get in, and the two old gates with their commits.
- `gate-network.md`: a short section, "Gates that are not in the network". They are `Switch` portals with an authored target.
- `history-dimension.md`: the old arch in the Cradle.

## Traps

- Do not add the old gate to `gate_network.ron`. An `Offline` row would still give it a name and an address.
- Do not delete `interdimensional_gate.py`. The triangle gate, the arches, the wormhole, the tunnel picture and the dial's glyph icons all use it.
- `gate_glyphs` stays resident for ring B. Nothing lights it there. Leave it: one ring kind, one sheet family.
- At Ultra, `gate_portal_fx.rs` draws the triangle tunnel over every membrane, thus also over the water of ring A.
  Check it. If it hides the ripples, add a field `tunnel: bool` (default true) to `GatePortalConfig` and set it to false for `museum_old_gate_zone`.
- `sync_wormhole_destination_hue` colours only rings with a dialed link. The old gates keep their own blue.
- Two portals can share a switch. They cannot share a prop name: the pack refuses that.
- `make_specs.py` moves the outer rooms first when a wing grows. Keep that order, or two rooms overlap during the write.
- `museum_alice_and_bob` in `museum.scenery.json` has an inlay of 1600. The generator writes it again. Do not edit it by hand.

## Out of scope

- The local arches of the Jungle and Magical. The round layout of the dial panel: it stays, because a round ring can still be placed.
- To remove the GA's ring from the Cradle.
- Alice's restored teal jacket as a panel. A gallery of old gates C and D.

## Done when

- No world file has `gate_ring` as a ring of the gate network, and the only `gate_dialer` is the museum's.
- A player can go through the false wall, turn the dial, walk to the Cradle by one old gate, and return by the other.
- No terminal lists that gate, and no address reaches it.
- The Ascent of Sprite has six panels, and the fifth shows Alice in the long teal coat and Bob with the long scarf.
