# Object templates

**Status:** built (2026-12-28): placed groups, a script on a part, `create_object`, and an edit while the game runs. `switch_lab` uses one. Left: the two things in
[What is left](#what-is-left). Item C4 of the [architecture review](architecture-review-2026-12-27.md) and slice W3 of
[reusable authored world composition](reusable-authored-world-composition.md), which owns the identity rules.

How to write one: [object templates](../../sdk/object-templates.md).

## What is built

| Part | Where |
| --- | --- |
| The definition, its checks and `ObjectTemplate::expand` | `ambition_platformer2d_world::object_templates` |
| The schema `object_templates` | `ambition_engine_schemas` |
| The entity `Object`, replaced by its parts when a map is read | `ambition_platformer2d_ldtk::objects`, called for each map of a `WorldManifest`, which carries the templates of its pack |
| The entity and the list of names in a map | `ambition_ldtk_tools def object-templates` |
| The scripts of a room's objects, bound one time in each live room (`RoomSpec::object_scripts`) | `ambition_platformer2d_runtime::object_scripts`, on the road of `attach_behaviors` |
| `create_object` | `ambition_platformer2d::object_template_creation`, on the road of `create_objects` |
| An edit while the game runs | `publish_object_templates` in Ambition's reload: it states the rows in the `WorldManifest` and asks for a map reload |

**A part is an entity of the map**, and not a record of a list of its own (this plan had `Prop(..)`, `Door(..)`, ..). An `Object` becomes entities before anything reads
the map, so conversion, validation, the links between rooms and the checks of a game see what an author places by hand. Reasons:

- Each noun of the engine and of a game is a kind of part at once: the plan had nine.
- A door is a `LockWall` and a lift is a `MovingPlatform`. Both save and rewind today, so the step "doors, lifts and switches as parts", and its wait for W2, is gone.
- One list says what a field means: `ldtk_entity_contract.json`.


There is no tree of objects at run time: a part knows its object by its id.

## What is left

1. **`create_object` in a game with no content pack.** Its maps place templates (`ModuleDraft::object_templates`), but the port reads the templates from the
   `WorldManifest`, which such a game does not have. The port then refuses, with a message.
2. **A tick for an object.** The room script of `switch_lab` still finds the lever, to wake it twice a second: a press whose notification was lost is then paid. A trigger that
   an object's own script can have each tick (or each half second) deletes that code. It is a port, so it belongs to [script ports](script-ports.md).

`examples/projects/bridge_warden` stays as it is. Its yard is a warden that is neutral and two posts that are new at each visit. `create_object` would replace 15 lines of script by a template of the same
length, and an `EnemySpawn` cannot say "neutral".

## Rejected

- **A tree of entities with a parent**, as Godot has. The identity page forbids it: a lift, a door and an actor each have an owner that moves,
  saves and rewinds them, and a second owner of their place is the bug that the engine has removed many times.
- **Inheritance between templates.** Parameters cover the real cases. A template that is nearly another is a copy.
- **A template in a template.** Refused with a message. Add it when a real one needs it.
- **A template as a small LDtk level.** It is nice to draw, but LDtk cannot place a level inside a level, so the editor would show nothing.
  A tool can read the parts' places from such a level later.
- **A picture for each template in the editor.** It needs an entity for each. The tool can make them later.

## Done when

A project places one template in two rooms with other parameters, has no Rust for it, and saves, dies, rewinds and reloads with it:
`game/ambition_app/tests/a_placed_object_is_played.rs`.
