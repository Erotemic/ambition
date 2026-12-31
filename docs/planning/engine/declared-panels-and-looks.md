# Panels, HUD and looks that a game declares

**Status:** design (2026-12-27), read from the code. The colours of A, B, and C but for two customers, are built. Items R8 and R10 of the
[architecture review](architecture-review-2026-12-27.md).

**Rulings (Jon, 2026-12-27).** Games declare simple panels. Defaults look good, and presentation can always be replaced.
**Ruling that stays:** a script changes no UI node and gets no general rendering API. Here a game states *what* is shown; the engine or a
Rust part decides *how*.

The rungs (value, row, script, part) and `PartSet` come from [defaults and overrides](defaults-and-overrides.md).

## Four pieces, each useful alone

| Piece | An author gets | Size |
| --- | --- | --- |
| A. `ui_theme` | One file changes the style of each menu, box and readout | M |
| B. `hud` | Readouts with no Rust | M |
| C. `panels` | A shop, a list, a choice, a yes or no | L |
| D. `looks` | A shader effect as a row, and a WGSL file of the project | M |

Do them in this order. C draws with A, and the default HUD of B draws with A.

---

## A. `ui_theme`

[The colours by role](../../sdk/ui-theme.md) are built for the menus, the shell and the default dialogue box. The type is in
`ambition_platformer2d_world::ui_theme`, because the renderer does not link the menu crate. A host gets the theme from `MenuWindow::theme()` or `host_theme()`.

What is left:

1. The literals of the declared HUD (`render/src/hud/declared.rs`: the plate, the meter), the load screen, the touch buttons and the map tab. Add the roles
   `good`, `bad`, `meter` and `meter_full` with the HUD. A colour with no role is a finding: give it to the nearest role, or keep it if it belongs to one picture. **S.**
2. Today's colours are the default and are Ambition's look. Move them to Ambition's own pack as its `ui_theme`, and make `engine.night` the default. Mary-O, Sanic and
   Smash choose one or state their own. First take one still of each menu in each engine theme with `capture_scene`: nobody has looked at them yet. **S.**
3. `font` (three files; `UiFonts` keeps its families; a missing file keeps the engine's font and warns), `scale` (the player's text size multiplies it last), the panel
   picture (Bevy's nine-slice `ImageNode`) and the `sounds` for a move and an accept. **S.**

**Trap.** The cube menu (`ambition_menu_kaleidoscope`) compares nodes to decide what to redraw and has its own colours. A theme change must change the compared value.

---

## B. `hud`

[The readouts over a game](../../sdk/hud.md) are built, with `engine.hud.basic` as the HUD of a game that states none. Mary-O and Sanic state theirs in a file.
Ambition keeps its own row of meters (`ambition_render::hud`), and Smash its fighter panels (`Standing`, `Results`), which only Rust fills. No body has a breath yet,
so there is no `body.breath`.

---

## C. `panels`

### Now

The hand-made screens are the largest group of Rust in our games: the gate terminal (884 lines of model and 1,181 of drawing), Smash's select screen
(about 5,200), the choice of a card game (373), the lift's keypad. A shop exists only as dialogue lines.

### Built

[The guide for an author](../../sdk/panels.md): `panels.ron` with `List`, `Ask`, `Grid` and `Cards`, trades, stock, conditions, commands, portraits, two
players at one counter, and rows that a script gives (`open_panel`, `panel_chosen`). The shop of the hub and Temper's forge use it.
The simulation is `ambition_platformer2d_runtime::panels`, and the drawing `ambition_render::panel_ui`. Buttons, keys, a mouse and a finger press by
`SeatActivityPresses`, so `ControlFrame` needed no new field. The tests are `a_panel_in_the_world`.

### Left

1. **The choice of a card game** as `Cards`; then `choice.rs` goes. **M.**
2. **The list page of the gate terminal**, with rows from its script. Its wheel stays Rust. **M.**

Smash's select screen is **not** a customer. It is a cursor of each player on a shared board. Do not bend this format to it.

### Rejected

- **A layout language** (boxes, anchors, bindings). It becomes a second UI toolkit that we must support, and rung 4 already gives a full
  replacement in Rust.
- **Rows in dialogue files.** Yarn has no price, stock or picture, and a list of nine rows does not fit the box. Dialogue stays for talk.
- **Rhai that draws.** Ruled out, and it could not rewind.

---

## D. `looks`

### Now

Our games have 11 `Material2d` types in 11 files and 17 WGSL files. Each is the same 60 lines of Rust around a shader that takes a colour, a time and a few
numbers. `SpriteEffect` (`crates/ambition_sprite_fx`) has four effects as a value: tint, hue shift, saturate, silhouette.

### What an author writes

```ron
// data/looks.ron
{
    "ghostly":  Mix([ Saturate(0.3), Alpha(0.6), Wave(px: 2.0, hz: 0.7) ]),
    "on_fire":  Glow(color: "#ff7a1a", px: 6.0, pulse_hz: 2.0),
    "quasar":   Shader(file: "shaders/quasar.wgsl", params: [1.0, 0.4], colors: ["#ffffff"], texture: Some("fx/noise.png")),
}
```

A character's row, a prop's row, a projectile's visual and the request `look` (`look { name, seconds }`, body and story phases) name it.

### Design

- **Built-in effects:** the four of `SpriteEffect`, and `Alpha`, `Outline`, `Glow`, `Dissolve`, `Wave`, `Flash`, `Palette` (up to 8 pairs of colours). `Mix` takes up to
  four, in order, in one shader pass. They extend `sprite_fx.wgsl`, which already chooses by an operation code.
- **`Shader`:** one engine material, `LookMaterial`: the sprite's texture and frame, one more texture, `params: [f32; 8]`, `colors: [vec4; 4]`, `time`, `facing`, `size` and
  `seed`. The project's file has one function, `fn look(in: LookIn) -> vec4<f32>`, and the engine adds the rest. The material's bind group is the
  same for all files, and `specialize` sets the fragment shader from the key. A file that does not compile draws the plain
  sprite and logs the error with the file's name; it must not stop the game.
- **A look is a claim**, as a pose is: key, priority, and it ends with its owner. The strongest wins, and the one under it comes back.
- It is presentation. No rule reads it. The claim lives with the body, so it rewinds.
- **Quality.** The budget `potato` drops `Shader` and `Glow` to a tint. A look has an optional `plain:` colour for that.

### Steps

1. The schema with the built-in effects, `LookClaims`, and the character's and prop's field. **M.** 2. The request `look`. **S.**
3. `Shader` with `LookMaterial`. **M.** 4. Move three of ours as the test: Mary-O's quasar and shimmer, Ambition's optical camouflage. Move the others when somebody
   changes them. **S.**

---

## Done when

- The fixture game has its own theme, HUD, shop and one shader, with no Rust, and does not look like Ambition.
- It also replaces the panel drawer with a plugin of its own that reads only `PanelView`.
- Ambition's own menus did not change: compare the stills of step A3.
