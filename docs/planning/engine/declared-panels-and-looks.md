# Panels, HUD and looks that a game declares

The theme colours, HUD, panels and looks are in the engine. The theme
comparisons and the fixture game remain. See R8 and R10 of the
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

### Built

[The guide for an author](../../sdk/panels.md): `panels.ron` with `List`, `Ask`, `Grid` and `Cards`, trades, stock, conditions, commands, portraits, two
players at one counter, and rows that a script gives (`open_panel`, `panel_chosen`). The shop of the hub and Temper's forge use it.
The simulation is `ambition_platformer2d_runtime::panels`, and the drawing `ambition_render::panel_ui`. Buttons, keys, a mouse and a finger press by
`SeatActivityPresses`, so `ControlFrame` needed no new field. The tests are `a_panel_in_the_world`.

`227aa36b0d` moved the choice of a card game to `Cards` and removed the
separate drawer. `the_cards_row_offers_each_game_and_comes_back_to_the_choice`
checks each game and the return to its tile. The exit fits at 800 by 600.

`e253adde86` moved the list order to the `rows` script in
`gate_directory.ron`. The pack prepares all 16 combinations of page,
connection and history. The list uses the panel row painter. The wheel
stays in Rust. The 13 `gate_terminal` checks passed.

Smash's select screen is **not** a customer. It is a cursor of each player on a shared board. Do not bend this format to it.

### Rejected

- **A layout language** (boxes, anchors, bindings). It becomes a second UI toolkit that we must support, and rung 4 already gives a full
  replacement in Rust.
- **Rows in dialogue files.** Yarn has no price, stock or picture, and a list of nine rows does not fit the box. Dialogue stays for talk.
- **Rhai that draws.** Ruled out, and it could not rewind.

---

## D. `looks`

Built: [Looks](../../sdk/looks.md). Rows are in `ambition_platformer2d_world::looks`, the schemas in `ambition_engine_schemas::looks`, the drawing in
`ambition_render::rendering::looks`. Ambition's optical camouflage is the engine's shader `engine:glass`; `examples/projects/bridge_warden` has a shader of
its own with no Rust.

Decisions that differ from the first design:

- **A look is not a claim of its own.** Who has one comes from a fact of the simulation: the character, the kind of a prop, or a status that the body holds.
  Scripts already hold statuses, and a rewind gives them back. So there is no `LookClaims` and no request `look`.
- **The row says who has it** (`worn_by`), as the ignition looks do. No character schema changed.
- **The pack refuses a shader that does not compile**, with its line. The last good one stays in the game.

**Open in perspective.** Apply `Saturate(0.72)` and `Tint("#daeaff")` to
the prop `port_sky_ship_distant` in `pirate_cove`. At tick 93, from
`674,404`, the moving ship disappears in Medium perspective. It shows in
2D. The card was in view at all seven depths in a temporary check. The
ordinary sprite at `561e0203db` works in perspective. Check the effect
again before you give it to a moving prop.

Left, when a game needs them: a second texture for a shader, `Palette`, and the look of a projectile. Mary-O's quasar and shimmer and the other shaders of
our games move when somebody changes them. The quasar needs a status that the star holds.

---

## Done when

- The fixture game has its own theme, HUD, shop and one shader, with no Rust, and does not look like Ambition.
- It also replaces the panel drawer with a plugin of its own that reads only `PanelView`.
- Ambition's own menus did not change: compare the stills of step A3.
