# Object templates

Name a group of placed things and put it in a room as one thing. No Rust.

```ron
// object_templates.ron, in pack.ron: (path: "object_templates.ron", schema: "object_templates", version: 1)
{
    "lever_gate": (
        params: { "word": Text(default: "Open"), "price": Int(default: 0, min: 0, max: 99) },
        size: (96, 96),          // the box in the map editor; `flip_x` mirrors the parts in it
        slots: [],               // things of the room that a placed object names, in this order
        parts: {
            "gate": (noun: "LockWall", at: (80, 0), size: (16, 96), fields: { "gated_by": "{id}_open" }),
            "lever": (noun: "Switch", at: (8, 64), size: (16, 32), fields: {
                "action": "Activate", "prompt": "{word}",
                "requires": "wallet.can_afford {price}", "on_activate": "world.set_flag {id}_open true",
            }),
        },
    ),
}
```

Give the map the entity `Object`, with the names of your templates:

```sh
python -m ambition_ldtk_tools def object-templates worlds/cave.ldtk --templates object_templates.ron --in-place
```

In LDtk place an `Object`, pick `template`, give it an `id`, and write `params` for what differs: `price=5; word=Pay`.

## A part

- `noun` is an entity of the map editor, and `fields` are the fields of that entity. Each entity of the engine works, and each entity of your game.
  The names are in `crates/ambition_platformer2d_ldtk/ldtk_entity_contract.json`.
- The room is the same as if you placed each part by hand. So a part saves, rewinds and draws as that entity does.
- `at` is from the upper left corner of the object, in pixels.
- The id of a part is `<id of the object>/<name of the part>`. A new order of the parts changes nothing. A renamed part is a new thing: the save does not know it.

## Names in a text

| Text | Value |
| --- | --- |
| `{price}` | A parameter. A text that is only `{price}` keeps the type: a number stays a number |
| `{id}` | The id of the placed object. Use it in a flag, so that each object has its own |
| `{flip_x}` | Whether the object is mirrored |
| `{gate}` | The id of a part |
| `{horse}` | The id of what the slot `horse` names |
| `{gate.ref}`, `{horse.ref}` | The same thing, for a field that is a reference in LDtk (`mounted_on`, `path_ref`) |
| `{{` | A brace |

Parameters are `Int`, `Float` (each with `min` and `max`), `Bool` and `Text` (with `one_of`).

## What is checked

- The content check names a parameter that nothing uses, a name that is not there, and a default outside its range, with the template, the part and the field.
- A map with an object that cannot be placed is refused, with each reason. One bad value refuses the whole object.
- A template that no map uses is not converted, so a wrong `noun` shows when you place it.
- A change of the file while the game runs is refused with a message: start the game again.

A game that reads its map from a text and has no pack states the templates itself:
`LdtkProject::from_json_str(MAP)?.with_objects(&ObjectTemplates::from_ron(TEMPLATES)?)`.
