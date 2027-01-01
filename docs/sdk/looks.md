# Looks

A look is an effect or a shader on the picture of a character, of a prop, of a
shot, or of a body while it holds a status. It is data: no Rust. No rule reads it, and it
does not change a hit box.

```ron
// data/looks.ron
{
    "stone":   (worn_by: (characters: ["golem"]), mix: [Saturate(0.0), Tint("#b0b8c0")]),
    "burning": (worn_by: (statuses: ["my_game.burn"]), mix: [Glow(color: "#ff7a1a", px: 6.0, pulse_hz: 2.0)], fade_s: 0.2),
    "frost":   (worn_by: (projectiles: ["fireball"]), mix: [Palette(from: "#ff7a1a", to: "#4aa8ff"), Outline(color: "#ffffff", px: 2.0)]),
    "rune":    (worn_by: (props: ["altar"]), shader: "data/rune.wgsl", params: [14.0, 0.07], colors: ["#4fe0c0"]),
}
```

List the file in `pack.ron` (schema `looks`, version 1). List each shader too
(schema `look_shader`, version 1). A project needs no more, and so does a game that gives its pack to its
description ([Your files](README.md#your-files)). Another plugin states them for
its rooms: `PACK.state_looks(app, scope)`.

A character that `worn_by` names must be a row of the same pack.

| field | what it is |
|---|---|
| `worn_by` | who has it: `characters` (a character or a skin), `props` (kinds of prop), `projectiles` (ids of `projectile_visuals` in the same pack), `statuses` |
| `mix` | up to four effects, in order |
| `shader` | in place of `mix`: a WGSL file of the pack by its path, or a shader of the engine |
| `params`, `colors` | up to 8 numbers and 4 colours for the shader |
| `picture` | a second picture for the shader, by its path. The look starts when it is loaded |
| `reach` | world units around the picture that the shader draws on (an effect knows its own) |
| `plain` | a tint that a slow machine draws in place of a shader or a glow |
| `fade_s` | seconds to come and to go |
| `priority` | the highest wins. With the same number, a status wins over a character |

The effects: `Tint(color)`, `Hue(degrees)`, `Saturate(factor)`,
`Silhouette(color)`, `Alpha(amount)`, `Outline(color, px)`,
`Glow(color, px, pulse_hz)`, `Dissolve(amount, edge)`, `Wave(px, hz)`,
`Flash(color, hz)` and `Palette(from, to, range)`.

`Palette` changes one colour of the picture to another and keeps its light and
dark shades. `range` (0 to 1, 0.25 if you leave it out) is how different a colour
can be and still change. Use one `Palette` for each colour.

To put a look on a body from a script, hold a status (`hold_status`) and bind
the look to it. The look ends with the status, and a rewind gives back both.

A character keeps its look in the rooms of another game.

## A shader

The file has one function. The engine adds the rest.

```wgsl
fn look(in: LookIn) -> vec4<f32> {
    let grey = dot(in.color.rgb, vec3<f32>(0.3, 0.59, 0.11));
    return vec4<f32>(vec3<f32>(grey) + row_color(0).rgb * noise(in.uv * param(0)), in.color.a);
}
```

- `in.uv`: the place on the picture, 0 to 1 from the top left. `in.color`: the
  picture there. Colours are linear and the alpha is straight.
- `in.time` (seconds), `in.size` (world units), `in.seed` (a number of the
  body, 0 to 1), `in.amount` (0 to 1 over `fade_s`), `in.mirrored`.
- `picture(uv)`: the `picture` of the row. It repeats past 0 and 1.
- `sprite(uv)`, `param(index)`, `row_color(index)`, `noise(place)`, `hash(place)`.

A file that does not compile is refused, with the compiler's words and the line
of your file. The game keeps the last good one. An edit acts after a content
reload, with no restart.

## Looks of the engine

`engine.concealed` is the look of a body that holds `ambition.concealed`. A row
with that id replaces it. It uses the shader `engine:glass`, which a row can
also name: `params: [0.085]` is how much of the body stays.

## Limits

- A prop that is laid as tiles has no look.
- A shot that is drawn as a line has no look.

Example: [`bridge_warden`](../../examples/projects/bridge_warden/README.md).
