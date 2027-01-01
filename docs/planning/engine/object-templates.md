# Object templates

**State:** built. A map places a template, a script creates one (`create_object`), and an edit
acts while the game runs. Two small items are [left](#what-is-left). How to write one:
[the SDK guide](../../sdk/object-templates.md).

## The design

- An `Object` of a map becomes its parts before anything reads the map. A part is thus an
  ordinary entity of the map. Conversion, validation, links between rooms and the checks of a
  game see it as if an author placed it by hand.
- There is no tree of objects at run time. A part knows its object by its ID.
- A part keeps its native owner. A lift uses kinematic motion. A door uses the gate solids of
  its own live room. An object does not move, save or rewind its parts.
- `create_mechanism` creates lifts, switches and doors in one request. Each one retires and
  rewinds alone.

## Identity rules

| Identity | Meaning |
| --- | --- |
| Definition | Shared authored content of one generation |
| Local child key | A part within that definition |
| Authored placement | One persistent use of the definition |
| Live occurrence | The live object under its session and lifetime rules |
| External binding | A reference that the caller supplies through a declared slot |

- A child key resolves only in its instance. It never falls back to a lookup by name in the
  room.
- A persistent child gets its identity from the placement and the child key. The order of the
  declarations does not change it. A renamed child key is a new identity.
- Save the placement and the child key. Do not save an `Entity` or a session reference.
- One invalid part, unknown parameter, duplicate key or conflicting value refuses the whole
  instance before publication. The message names the definition, the key, the field and the
  source.
- A local operation counts and changes only what its simulation island owns
  (`max_bindings_per_island`). The creator of an object gets no right to change it from another
  island. A foreign target gets the same refusal when it is visible and when a replay hides it.

## A door that would close on a body

The door owner decides whether a door can close (`mechanism_doors`).
`DoorClose::IfClear` leaves the door open when a body or a ground item is in the space.
`DoorClose::Immediate` forces it. A script cannot query first and toggle later, because the
answer can change. Unknown coverage is not clear. Condition walls and encounter seals have their
own policies.

## What is left

1. **`create_object` in a game with no content pack.** Its maps place templates
   (`ModuleDraft::object_templates`), but the port reads the templates from the `WorldManifest`,
   which such a game does not have. The port refuses, with a message.
2. **A tick for an object.** The room script of `switch_lab` finds the lever and wakes it twice
   a second. A trigger for the object's own script would delete that code. It is a port, so it
   belongs to [script ports](script-ports.md).

## Rejected

- **A tree of entities with a parent**, as Godot has. A lift, a door and an actor each have an
  owner that moves, saves and rewinds them. A second owner of their place makes defects.
- **Inheritance between templates.** Parameters cover the real cases. A template that is nearly
  another is a copy.
- **A template in a template.** It is refused with a message. Add it when a real one needs it.
- **A template as a small LDtk level.** LDtk cannot place a level inside a level, so the editor
  would show nothing.
- **A picture for each template in the editor.** It needs an entity for each.
