# `ambition_platformer2d_world` — module map

<!-- BEGIN generated module map (scripts/measure/modules_md.py) -->

**ambition_platformer2d_world** — Authored room data and live world geometry.

| Module | Its ONE concern (from the module's own `//!` header) |
|---|---|
| [`area_cards`](src/area_cards.rs) | The areas of a game's world: the card shown on entering each, and the rooms it holds. |
| [`authored_room_commands`](src/authored_room_commands.rs) | Runs the command line a room authors in its `while_live` level field. |
| [`cabins`](src/cabins.rs) | A room within a room. |
| [`collision`](src/collision.rs) | The composited collision world: the authored room folded together with the per-frame dynamic contributions a running sim adds to it. |
| [`creation`](src/creation.rs) | Authored bounds for native runtime construction in each live room. |
| [`debug_label`](src/debug_label.rs) | Generic room-object label for debug overlays and editor selection. |
| [`game_look`](src/game_look.rs) | How one game looks and feels, for the rooms it governs. |
| [`gated_lock_walls`](src/gated_lock_walls.rs) | Authored condition-gated lock walls. |
| [`geometry_observers`](src/geometry_observers.rs) | The collision world's geometry, for observation ( `docs/systems/developer-tools.md`). |
| [`governing_rules`](src/governing_rules.rs) | The rules that govern each live room: the reading of the declarations in [`crate::scoped_rules`], for the room a system or an entity is in. |
| [`light_source`](src/light_source.rs) | A lamp in a room: a light that a dark room's light map draws (`docs/systems/camera-and-visual-profiles.md`). |
| [`looks`](src/looks.rs) | Looks that a game states as rows: an effect on the picture of a character, of a prop, or of a body while it holds a status. |
| [`mechanism_doors`](src/mechanism_doors.rs) | Doors a script made (`create_mechanism`): each one an object of its own live room. |
| [`navigation`](src/navigation/mod.rs) | Platformer navigation: where a body can stand in a room, and how it gets from one place to the next, measured by the movement kernel it really runs. |
| [`object_templates`](src/object_templates.rs) | Named groups of placed things (`object_templates`), which an author puts in a room as one thing. |
| [`panels`](src/panels.rs) | Panels as data: a shop, a list, a choice, a yes or no. |
| [`portal_rules`](src/portal_rules.rs) | What a game states of its portals for its own rooms. |
| [`placements`](src/placements.rs) | Authored placement records on the room IR. |
| [`platforms`](src/platforms/mod.rs) | Authored moving platforms: the spec an editor writes, the motion it resolves to, and the runtime state the simulation advances. |
| [`rest_points`](src/rest_points.rs) | Placed rest points: where a body may stop to heal and save. |
| [`rollback_registration`](src/rollback_registration.rs) | Rollback declarations for derived world state. |
| [`ron_room`](src/ron_room.rs) | The `ron-room` loader: rooms as serialized world IR. |
| [`rooms`](src/rooms/mod.rs) | Room graph and authored room IR. |
| [`scoped_rules`](src/scoped_rules.rs) | Rules that one game states for the rooms it governs (ADR 0033). |
| [`snapshot_impls`](src/snapshot_impls.rs) | `SnapshotState` for this crate's own types — the rollback wire format. |
| [`sound_source`](src/sound_source.rs) | A sustained cue at a point in a room. |
| [`ui_theme`](src/ui_theme.rs) | The colours of a game's menus, boxes and readouts, each by its role. |
| [`world_manifest`](src/world_manifest.rs) | Which authored world documents a game ships, and where play starts. |

_27 crate-root modules. Regenerate: `python scripts/measure/modules_md.py --write`._

<!-- END generated module map -->

## Notes

_Hand-written notes live here and survive regeneration: the crate's authoritative state, its seams, and anything the module headers cannot say._
