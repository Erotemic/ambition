# Panels, HUD and looks that a game declares

**Status:** design, not started (2026-12-27). Read from the code; nothing was built. Items R5, R8 and R10 of the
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

### Now

About 80 colours are literals in 12 engine files: `ambition_menu/src/render/bevy_ui/{mod,text,spawn}.rs`, `render/src/dialog_ui.rs`,
`render/src/hud/declared.rs`, `game_shell/src/{basic_presentation,pause_menu}.rs`, `touch_input`, `load_presentation`. The font is one family whose files
`ui_fonts.rs` fixes. So each game's menu is gold on navy blue, which is Ambition's look.

### What an author writes

```ron
// data/ui_theme.ron
(
    like: "engine.paper",
    colors: ( cursor: "#d9482b", panel: "#f4ecd8f0" ),
    font: ( text: "fonts/Vollkorn.ttf", title: "fonts/Rye.ttf" ),
    panel: ( picture: Some("ui/frame.png"), slice: 12, corner: 0.0 ),
    sounds: ( move: "ui.tick", accept: "ui.stamp" ),
)
```

### Design

- **Roles, not places.** The literals fall into these roles:

  | Role | Used for |
  | --- | --- |
  | `backdrop` | behind a full screen |
  | `panel`, `panel_edge` | a box and its border |
  | `row`, `row_chosen`, `row_off` | a row, a chosen value, a row that is not available |
  | `cursor` | the focus. Never the same as `row_chosen` ([the flat menu's rule](flat-menu-polish.md#the-rules-now)) |
  | `text`, `text_dim`, `text_on_cursor`, `title` | words |
  | `good`, `bad`, `meter`, `meter_full` | a gauge, a refusal, a price that you cannot pay |

- `UiTheme { colors, font, scale, panel, cursor_picture, sounds }` in `ambition_menu`, which draws and which the shell, HUD and dialogue may
  depend on. Each field has a default; `like` names one engine theme.
- **`UiThemes`** is `DeclaredRules<Arc<UiTheme>>`. The launcher and the title use the theme of the host. A menu inside a game uses the theme of
  the first local view's room.
- **Engine themes:** `engine.night` (dark, blue-grey), `engine.paper` (light), `engine.arcade` (black, bright, square corners). None is Ambition's gold on navy; that
  becomes the row `ambition` in Ambition's own pack, so Ambition does not change. Check the contrast of text on its box when the row is
  read: under 4.5 to 1 is a warning with both colours.
- `UiFonts` takes its three files from the theme and keeps its families (`PRODUCT_FAMILY` and so on). A missing font file keeps the engine's font
  and warns.
- The player's text size multiplies `scale` last.

### Steps

1. The type, the schema, `DeclaredRules`, and one engine theme with **today's exact values**. Nothing looks different. **S.**
2. Move the literals, one file in each commit: menu, shell, dialogue, HUD, loading, touch. A colour with no role is a finding: give it to the
   nearest role, or keep it as a constant if it belongs to one picture. **M.**
3. Rename today's values to `ambition` and put them in Ambition's pack. Add the three engine themes. Mary-O, Sanic and Smash choose one or state their
   own. Take one still of each menu in each theme with `capture_scene`. **S.**
4. Fonts, the panel picture (Bevy's nine-slice `ImageNode`) and the sounds. **S.**

**Trap.** `MenuPageModel` carries `MenuColor` values that hosts choose. Give it `MenuInk::{Role(UiRole), Fixed(MenuColor)}`, or each host paints over the theme.
**Trap.** The cube menu (`ambition_menu_kaleidoscope`) compares nodes to decide what to redraw. A theme change must change the compared value.

---

## B. `hud`

### Now

The model is good: `HudDeclaration`, `HudSlotSpec` and `HudReadouts` (`shared_tangle/src/gameplay_presentation/hud.rs`), drawn by `DeclaredHudPlugin`. Only Rust can
state a slot and fill it, so Mary-O, Sanic, Smash and Twintrack each have a system that copies numbers into strings. `HudReadouts` is one
resource for the process: it cannot say two different things to two views.

### What an author writes

```ron
// data/hud.ron
(
    slots: {
        "hearts": ( region: "top_left",  show: Pips(value: "body.health", of: "body.max_health", icon: "ui/heart.png") ),
        "coins":  ( region: "top_right", show: Text("{wallet.coins:03}"), icon: "ui/coin.png" ),
        "clock":  ( region: "top",       show: Text("{world.seconds}"), when: "world.value_is race on" ),
        "stamina":( region: "bottom",    show: Gauge("script.stamina") ),
    },
)
```

### Design

- **Sources** are a closed list with one reader for each, registered by the crate that owns the value (`app.hud_source("wallet.coins", read)`):
  `body.health`, `body.max_health`, `body.health_part`, `body.breath`, `wallet.coins`, `item.<id>`, `quest.title`, `room.name`, `clock.day`, `match.time`,
  `match.stocks`, `world.<key>` (a [world value](../../sdk/world-values.md)) and `script.<key>`. A wrong name is refused at admission with the
  nearest one. `world.<key>` cannot be checked, because a script makes it: it draws nothing until somebody writes it. `docs/sdk/` gets the list from the registry, as the ports do.
- **`script.<key>`**: the request `hud_value { key, value }` (number or text), in each body phase and story phase. It is kept with the module's state, so it
  rewinds, and it goes away with the behaviour that wrote it. This is R5.
- **Figures:** `Text` (Rust's format rules for width and decimals), `Gauge`, `Pips` (full, half and empty pictures; above 20 it draws a number) and the two that
  exist (`Standing`, `Results`).
- **`when`** is a condition line, prepared as a door's is.
- **For each view.** `HudReadouts` is keyed by `(HudAudience, HudSlotId)`: `Shared` or `Seat(n)`. A source about a body reads the subject of that view.
  Rust games that fill it now use `Shared` and do not change.
- The data HUD lowers to `HudDeclaration`, so `with_hud` in Rust and the file make the same thing. Both in one game are refused.

### Steps

1. The key with the audience; the drawer places one set in each view. **S.**
2. `hud_source` and the readers. **S.** 3. The schema, `Pips`, `when`. **M.** 4. `hud_value`. **S.**
5. Mary-O's and Sanic's HUD become files, and their fill systems go. If a readout cannot be written, a source is missing: add it. **S.**
6. The default: a game with a body that has health and no `hud` file gets hearts and coins from `engine.hud.basic`. `hud: ()` is an
   empty HUD. **S.**

---

## C. `panels`

### Now

The hand-made screens are the largest group of Rust in our games: the gate terminal (884 lines of model and 1,181 of drawing), Smash's select screen
(about 5,200), the choice of a card game (373), the lift's keypad. A shop exists only as dialogue lines.

### What an author writes

```ron
// data/panels.ron
{
    "smithy": (
        title: "Smithy",
        kind: List,                         // List, Grid(columns: 3), Cards or Ask
        beside: Some(Portrait("npc_smith")),
        purse: true,
        rows: [
            ( key: "sword",  text: "Bone sword", detail: "Light. Cuts up.", icon: Item("bone_sword"),
              trade: ( pay_coins: 12, grants: [(id: "bone_sword", count: 1)] ), stock: Some(1) ),
            ( key: "mend",   text: "Mend my shield", when: "inventory.holds broken_shield",
              trade: ( pay_coins: 3, costs: [(id: "broken_shield", count: 1)], grants: [(id: "shield", count: 1)] ) ),
            ( key: "gossip", text: "What's new?", run: "dialogue.start smith_gossip", closes: true ),
        ],
    ),
}
```

`panel.open smithy` is a command, so a dialogue line, a door, a lever, a quest and a script (`story_command`) can all open it. A yes or no:
`kind: Ask` with two rows. When it closes, `activity.ended panel.smithy <key>` answers for the last row that was taken, or `left`, as for a card table.

### Design

**The panel is simulation state, not a UI screen.** The seat that opens it must see the same rows on each peer, and a purchase must rewind.

```rust
/// A panel that one seat has open. Rollback state, on an entity of its own in the seat's live room.
pub struct OpenPanel {
    pub panel: PanelId, pub seat: ParticipantId, pub body: LiveBodyId,
    pub cursor: u16, pub opened: u64,
    /// Rows that a script gave; empty when the file's rows are used.
    pub given: Vec<PanelRow>,
    pub last: Option<String>,
}
```

- **Rows are worked out, not stored.** Each tick: the file's rows (or `given`), their `when`, the purse and the stock give a `PanelView` for the seat: title, rows with
  text, icon, price, `state: Open | Off(reason)`, cursor. That is the public read model. Each drawer, ours or a game's, uses only this.
- **Input.** Declare a `PANEL_CONTEXT` claim for the seat, above dialogue and below pause, as the gate terminal does. Then the body stands still and its buttons are the
  panel's. The cursor moves in the simulation from the seat's `ControlFrame`: up, down, left, right, jump accepts, the back button leaves.
- **Mouse and touch.** The host ledger (`HostIntentWriter`) is local: its own page says that an intent that peers must agree on rides the
  `ControlFrame`. So add `pick: u8` to `ControlFrame`: 0 is nothing, n is "row n was tapped on this seat's open surface". A tap moves the cursor to n
  and accepts. A hover is drawn only and never sent. Dialogue choices can use the same field later.
- **`trade`** is `InventoryTerms`, the record of `inventory_exchange`: coins and items change together or not at all. The row is `Off` when the exchange
  would be refused, with the reason that the owner gives ("needs 4 more coins", "the bag is full"). `ambition_items::shop` has the rules of a price and
  the request `ShopTransactionRequested`, and its page already expects a shop screen to use them.
- **`stock`** counts down in the save under `panel.<id>.<key>`. The count is written by the same exchange, so a rewind returns both.
- **`run`** is one command line, admitted when the pack is. It runs as the body that opened the panel, so `@initiator` is that body.
- **It closes** when the player leaves it, when a row with `closes` is taken, when the body dies, is hit or leaves the room, or after
  `stands_within` (96 px, or none) from the place it was opened at. A conversation breaks on the same facts; use its rule.
- **Two players** at one counter have two panels, and one stock.
- **A script** gives rows with `open_panel { panel, rows }` and hears `panel_chosen { panel, key }`. That is how a list that changes is made (the
  addresses of a gate). It is at most 64 rows of at most 200 bytes of text.

**The drawing.** `DefaultPanelPlugin` in `Part::Panels` lowers `PanelView` to `MenuPageModel` and uses `BevyUiMenuPageBodies::update`, so the rows hold still and scroll as
in the pause menu. `Cards` uses tiles of a picture, a title and two lines. It draws in the view of its seat, and the world goes on behind it.

### Steps

1. `PanelId`, `PanelRow`, `OpenPanel`, `panel.open`, `panel.close`, the schema with `List` and `Ask`, `run`, `when`. A drawer for lists. The
   simulation is headless-testable: open, move, accept, read `activity.ended`. **M.**
2. `trade`, `stock`, `purse` and the reasons. Test: two seats buy the last sword on one tick; one gets it, the other's row is `Off`; a rewind over the
   purchase gives the coins and the stock back. **M.**
3. `pick` in `ControlFrame`: the wire form, the capture from a click and a tap, and the replay file. **M.**
4. **First customer:** the Surprise Supplies counter, or the smith of Hobford if Jon has no wish; both sell in dialogue lines now. **S.**
5. `Grid`, `Cards`, `Portrait`. Second customer: the choice of a card game, and `choice.rs` goes. **M.**
6. `open_panel` with rows from a script, and `panel_chosen`. Third customer: the list page of the gate terminal. Its wheel stays Rust. **M.**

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
