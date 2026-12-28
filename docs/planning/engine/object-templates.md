# Object templates

**Status:** design, not started (2026-12-27). Read from the code; nothing was built. Item C4 of the
[architecture review](architecture-review-2026-12-27.md) and slice W3 of
[reusable authored world composition](reusable-authored-world-composition.md), which owns the identity rules.

## What is missing

Godot has scenes and Unity has prefabs. Here an author can place the engine's nouns (`Prop`, `EnemySpawn`, `MovingPlatform`, `Switch`, ..), and a
script can build a group of objects at run time with `create_objects` or `create_mechanism`. An author cannot **name** a group and place it. A new
noun in LDtk is a Rust function (`LdtkEntityConverter`), so a project without Rust has none.

## What an author writes

```ron
// data/object_templates.ron
{
    "toll_gate": (
        params: {
            "price": Int(default: 3, min: 0, max: 99),
            "look":  Name(of: "prop", default: "engine.gate"),
        },
        size: (64.0, 96.0),                       // the box that LDtk shows
        slots: { "opens_for": (optional: true) }, // an object that the placement names
        parts: {
            "gate":  Door(at: (32, 0), size: (16, 96), art: Param("look")),
            "lever": Switch(at: (0, 64), label: "Pay"),
            "sign":  Prop(at: (0, 0), art: "engine.sign"),
        },
        script: Some(( module: "my_game", behavior: "toll_gate", on: "lever" )),
    ),
}
```

In LDtk the author places the entity **`Object`**, picks `template: toll_gate`, and writes `params: price=5`. Two gates in one room each have their own
price, lever and memory.

```rhai
// the script sees its parts by their names
fn activated(this) {
    if this.observe.wallet.coins < this.observe.behavior.params.price { return; }
    this.requests.push(request("set_door", #{ door: part("gate"), open: true, reply: reply(1, "opened") }));
}
```

A script can make one too: `request("create_object", #{ template: "toll_gate", at: [..], params: #{price: 1} })`.

## The design

### A template is expanded, not interpreted

A template is a **pure function**: definition, parameters and place in, records out. The output is the types that the converters give today
(`RoomEmission`: props, placements, platforms, enemies, lights, ..) and one new record. So the native owner of each part does what it
does now: the save, the rewind, the reload and `present_when` need no new code. There is no tree of objects at run time.

```rust
/// One use of a template in a room.
pub struct TemplateInstance {
    pub id: PlacementId,                       // of the LDtk entity, or of the creating request
    pub template: TemplateId,
    pub params: ParamValue,
    pub parts: BTreeMap<String, PlacementId>,  // "gate" -> "<id>/gate"
    pub slots: BTreeMap<String, PlacementId>,
    pub script: Option<BehaviorSeed>,
}
```

A part's id is `<placement>/<part name>`. So the order of the parts changes nothing, and a renamed part is a new object: the identity rules of W3.

### Where the expansion runs

LDtk conversion has no `World`, and the vocabulary is already a parameter (`LdtkVocabulary`). Add `templates: Arc<ObjectTemplates>` to it. The engine's
converter for `Object` expands there. Then `to_room_set`, the validators and the map tools see the same room as the game.
`create_object` calls the same function and gives the result to `create_objects`.

### The kinds of part, at first

| Part | Becomes | Owner |
| --- | --- | --- |
| `Prop` | `PropSpec` | the prop drawer |
| `Solid`, `OneWay` | a block | the room's geometry |
| `Door`, `Lift`, `Switch` | the parts of `create_mechanism` | `mechanism_creation` |
| `Pickup`, `Chest`, `Breakable`, `Hazard`, `Interactable` | `PlacementSchema` | as today |
| `Actor` | `EnemySpawnSpec` | actor spawn |
| `Light` | `LightSource` | the light map |

`Door` in a placed template is new work: an authored door is today a condition wall or an encounter's lock. Use the mechanism's door, which W4
finished. No kind for a template inside a template; add it when a real one needs it.

### The script

`script` binds one behaviour to the instance, on one part (`on`) or on the instance itself. When the room is built, its owner calls the same admission as
`attach_behaviors`, with `references` filled from `parts` and `slots`. The room snapshot keeps the binding with its owner, as for an actor.
The parameters reach the script as `this.observe.behavior.params`, which exists. The `on` part's events (`activated`, `broken`, `taken`,
`defeated`) call the function of that name if the module has it, so the simple case needs no subscription list.

## Steps

### 1. Definition and expansion

`crates/ambition_platformer2d_world/src/object_templates.rs`: the types, `expand(&ObjectTemplate, &ParamValue, at, flip) -> Result<Expansion, Vec<String>>`,
and the schema `object_templates` in `ambition_engine_schemas`. Parts: `Prop`, `Solid`, `OneWay`, `Light` and the five placement kinds.
**Check:** a parameter with no use; a `Param("x")` that is not declared; a value outside its range; a part outside `size` (a warning); a name of a prop, an
item or an actor that the pack does not have (`PendingRef`). A mirror (`flip_x`) mirrors the places inside `size`.
**Test:** two places give parts with other ids; a new order of the parts gives the same ids; each problem names the template, the part and the field. **M.**

### 2. Place it in LDtk

- The entity `Object`: `template` (text), `params` (text), one entity reference for each of up to four slots, `present_when` as others have.
- The converter is in the engine's vocabulary. A name that is not there refuses the level with the names that exist.
- The map tool `ldtk_tools` writes the names of a pack's templates into an LDtk enum, so the author picks from a list. It adds the entity to a project that
  has none, and `starter.ldtk` has it ([painted tiles](painted-tiles.md)).
- In the editor the entity shows its box and its name. A picture for each template needs an entity for each; the same tool can make them later.

**Test:** a level with two `Object`s converts to the room that the same parts written by hand give. **M.**

### 3. Doors, lifts and switches as parts

Make `mechanism_creation`'s parts from an authored instance when the room is built. **This needs the open point of W2 first:** a lift that a room snapshot
builds again loses its key. Its owner is [construction](construction-and-reconstitution.md#native-continuation-after-destructive-restore). Without it, ship `Door`
and `Switch`, and refuse `Lift` with that reason. **M.**

### 4. The script

`BehaviorSeed` in the room's plan, admitted by `BehaviorInitialization::prepare`. One failure refuses the instance and names it; the room still opens without
it, and the log and the content check say so. Add the helper `part("gate")` to the standard script library. **M.**

### 5. `create_object`

A request in the phases that have `create_objects`. The reply gives the reference of each part by name. **S.**

### 6. Take the wiring out of the first customers

The toll lever of `switch_lab`, and the bridge of `examples/projects/bridge_warden`, become templates. Each loses the code that finds its parts by
`resolve_authored_objects`. If one gets longer, the design is wrong: stop and write why here. **S.**

### 7. Change it while the game runs

A changed template is a changed room, on the road of a changed map: the room is built again and parts with the same id keep their state. **S.**

## Rejected

- **A tree of entities with a parent**, as Godot has. The identity page forbids it: a lift, a door and an actor each have an owner that moves,
  saves and rewinds them, and a second owner of their place is the bug that the engine has removed many times.
- **Inheritance between templates.** Parameters cover the real cases. A template that is nearly another is a copy.
- **A template as a small LDtk level.** It is nice to draw, but LDtk cannot place a level inside a level, so the editor would show nothing.
  The tool of step 2 can read the parts' places from such a level later.

## Done when

The fixture game places one template in two rooms with other parameters, has no Rust for it, and saves, dies, rewinds and reloads with it.
