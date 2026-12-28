# Object templates

**Status:** steps 1 and 2 are built (2026-12-28): an author names a group of placed things and places it, with no Rust. Left: a script on an object, `create_object`,
the first customers, and a change while the game runs. Item C4 of the
[architecture review](architecture-review-2026-12-27.md) and slice W3 of
[reusable authored world composition](reusable-authored-world-composition.md), which owns the identity rules.

How to write one: [object templates](../../sdk/object-templates.md).

## What is built

| Part | Where |
| --- | --- |
| The definition, its checks and `ObjectTemplate::expand` | `ambition_platformer2d_world::object_templates` |
| The schema `object_templates` | `ambition_engine_schemas` |
| The entity `Object`, replaced by its parts when a map is read | `ambition_platformer2d_ldtk::objects`, called for each map of a `WorldManifest`, which carries the templates of its pack |
| The entity and the list of names in a map | `ambition_ldtk_tools def object-templates` |

**A part is an entity of the map**, and not a record of a list of its own (this plan had `Prop(..)`, `Door(..)`, ..). An `Object` becomes entities before anything reads
the map, so conversion, validation, the links between rooms and the checks of a game see what an author places by hand. Reasons:

- Each noun of the engine and of a game is a kind of part at once: the plan had nine.
- A door is a `LockWall` and a lift is a `MovingPlatform`. Both save and rewind today, so the step "doors, lifts and switches as parts", and its wait for W2, is gone.
- One list says what a field means: `ldtk_entity_contract.json`.

There is no tree of objects at run time, and no record of the use: a part knows its object by its id.

## Steps

### 1. The script

```rhai
// the script sees its parts by their names
fn activated(this) {
    if this.observe.wallet.coins < this.observe.behavior.params.price { return; }
    this.requests.push(request("set_door", #{ door: part("gate"), open: true, reply: reply(1, "opened") }));
}
```

`script: Some((module: "my_game", behavior: "toll_gate", on: "lever"))` in a template binds one behaviour to a part, or to the object. When the room is built, its
owner calls the same admission as `attach_behaviors` (`BehaviorInitialization::prepare`), with `references` from the parts and the slots. The room snapshot keeps the binding with its
owner, as for an actor. One failure refuses the binding and names it; the room still opens, and the log and the content check say so.

This needs one record in the room: the id of the object, its parameters, its parts and its script. Return it from `expand` beside the parts, and carry it on the map until
the room is composed. `set_door` moves the doors of `create_mechanism`, and not a `LockWall`: look at that first. A lever that charges a price is the case to make work,
because `on_activate` is one command. **M.**

### 2. `create_object`

A request in the phases that have `create_objects`: `request("create_object", #{ template: "toll_gate", at: [..], params: #{price: 1} })`. It calls `expand`, and gives the parts to the native creation
of each kind. **Decide first** which nouns it takes: `create_objects` and `create_mechanism` make some kinds while a room runs, and a lock wall or an exit is made only with
its room. Refuse the others by name. The reply gives the reference of each part by its name. **M.**

### 3. The first customers

The toll lever of `switch_lab`, and the bridge of `examples/projects/bridge_warden`, become templates. Each loses the code that finds its parts by
`resolve_authored_objects`. If one gets longer, the design is wrong: stop and write why here. Needs step 1. **S.**

### 4. Change it while the game runs

A changed template is a changed room, on the road of a changed map (`read_ambition_world`): the room is built again and parts with the same id keep their state. Today an edit
of the file is refused with a message. `WorldManifest::object_templates` is what the map reload reads, so publish the new rows there and ask for a map reload. **S.**

## Rejected

- **A tree of entities with a parent**, as Godot has. The identity page forbids it: a lift, a door and an actor each have an owner that moves,
  saves and rewinds them, and a second owner of their place is the bug that the engine has removed many times.
- **Inheritance between templates.** Parameters cover the real cases. A template that is nearly another is a copy.
- **A template in a template.** Refused with a message. Add it when a real one needs it.
- **A template as a small LDtk level.** It is nice to draw, but LDtk cannot place a level inside a level, so the editor would show nothing.
  A tool can read the parts' places from such a level later.
- **A picture for each template in the editor.** It needs an entity for each. The tool can make them later.

## Done when

The fixture game places one template in two rooms with other parameters, has no Rust for it, and saves, dies, rewinds and reloads with it.
Seen so far: two objects of one template in one room of a scratch project; the lever of one opens its own gate only.
