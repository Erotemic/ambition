# `ambition_content_schemas` — module map

<!-- BEGIN generated module map (scripts/measure/modules_md.py) -->

**ambition_content_schemas** — The schemas Ambition's own pack names beside the engine's.

| Module | Its ONE concern (from the module's own `//!` header) |
|---|---|
| [`area_cards`](src/area_cards.rs) | The `area_cards` schema: the areas of Ambition's world, by the rooms each holds, as data in its pack (`assets/data/area_cards.ron`). |
| [`autoplay`](src/autoplay.rs) | Authored routes for Ambition's development input driver. |
| [`break_remains`](src/break_remains.rs) | The loose pieces that a prop leaves when it breaks. |
| [`cell_fields`](src/cell_fields.rs) | The `cell_fields` schema: cellular automata the game shows, as data in its pack (`assets/data/cell_fields.ron`). |
| [`developer_triggers`](src/developer_triggers.rs) | Authored actions on the developer page. |
| [`flag_chains`](src/flag_chains.rs) | The `flag_chains` schema: save flags that set other save flags, as data in Ambition's pack (`assets/data/flag_chains.ron`). |
| [`gate_directory`](src/gate_directory.rs) | The `gate_directory` schema: what Ambition's gate terminals list, as data in its pack (`assets/data/gate_directory.ron`). |
| [`gate_network`](src/gate_network.rs) | The `gate_network` schema: Ambition's gate network as its pack writes it (`assets/data/gate_network.ron`), and its lowering into the engine's catalog. |
| [`inventory_grid`](src/inventory_grid.rs) | The `inventory_grid` schema: how Ambition's pause menu lays out its equipment page, as data in its pack (`assets/data/inventory_grid.ron`). |
| [`npc_lives`](src/npc_lives.rs) | The `npc_lives` schema: authored NPC lives as data in Ambition's pack (`assets/data/npc_lives.ron`). |
| [`rules`](src/rules.rs) | The `ambition_rules` schema: Ambition's own tuning, as data in its pack (`assets/data/ambition_rules.ron`). |
| [`slice`](src/slice.rs) | Selection of places for a distribution of the game. |
| [`slice_worlds`](src/slice_worlds.rs) | Read the same room selection for the build and for the asset report. |
| [`start_profiles`](src/start_profiles.rs) | The `start_profiles` schema: how a new Ambition game begins, as data in its pack (`assets/data/start_profiles.ron`). |
| [`text`](src/text.rs) | The lines Ambition shows, as data in its pack (`data/ambition_text.ron`): its launcher row and the words of its dialogue box. |
| [`vanity_gifts`](src/vanity_gifts.rs) | The `vanity_gifts` schema: what the robot hands the Director on Ambition's startup card, as data in its pack (`assets/data/vanity_gifts.ron`). |
| [`yarn_dialogue`](src/yarn_dialogue.rs) | The `yarn_dialogue` schema: each Yarn file of the game's dialogue is a source of the pack (`(path: "dialogue/sandbox/intro.yarn", schema: "yarn_dialogue", version: 1)`). |

_17 crate-root modules. Regenerate: `python scripts/measure/modules_md.py --write`._

<!-- END generated module map -->

## Notes

_Hand-written notes live here and survive regeneration: the crate's authoritative state, its seams, and anything the module headers cannot say._
