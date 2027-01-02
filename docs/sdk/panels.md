---
status: current
---

# A shop, a list, a question

`panels` is one file that states boxes that a game opens over play. The player
reads the rows and takes one. No code draws them or moves the goods.

```ron
// data/panels.ron
{
    "smithy": (
        title: "Smithy",
        purse: true,
        portrait: "npc_smith",
        rows: [
            ( key: "sword", text: "Bone sword", detail: "Light. Cuts up.", stock: 1,
              trade: ( pay_coins: 12, grants: { "bone_sword": 1 } ) ),
            ( key: "mend", text: "Mend my shield", when: "inventory.holds broken_shield",
              trade: ( pay_coins: 3, costs: { "broken_shield": 1 }, grants: { "shield": 1 } ) ),
            ( key: "leave", text: "Goodbye", closes: true ),
        ],
    ),
    "leave_town": (
        title: "Leave Brackenford?", kind: Ask,
        rows: [
            ( key: "yes", text: "Yes", closes: true, run: "world.set_flag left_town true" ),
            ( key: "no", text: "No", closes: true ),
        ],
    ),
}
```

The command `panel.open <who> <panel>` opens one, and `panel.close <who>` closes it. A
dialogue line, a lever, a scene and a script (`story_command`) run commands. In a talk:

```
<<command "panel.open" "@initiator" "smithy">>
```

- **`kind`**: `List` (none stated), `Ask` (at most four answers side by side),
  `Grid(columns: 4)`, or `Cards` for large pictures.
- **`text`**: words under the title. **`portrait`**: a character of the cast, beside
  the rows. **`purse`**: show the player's coins.
- **`trade`**: coins and items that change hands, all or none. `pay_coins` and `costs` go
  from the player; `receive_coins` and `grants` come. A row that the player can not
  take now is dimmed, and its panel says why.
- **`stock`**: how many times the world has the row. The save keeps the count as the
  world value `panel.<panel>.<row>`.
- **`when`**: a [condition](authored-operations.md) line; the row is absent while the
  answer is not yes. **`run`**: a command line. In both, `@initiator` is the player's
  body.
- **`icon`**: `item.<id>` or the path of a picture. A row that gives one kind of item
  shows its picture.
- Names of panels and rows are 1 to 20 of `a-z`, `0-9` and `_`. A panel has at most 64
  rows.

The world goes on. The panel closes when the player leaves it, takes a row with
`closes`, is moved by a hit, dies or leaves the room. Then
`activity.ended panel.smithy <row>` answers for the last row taken, or `left`.

Two players at one counter have a panel each, and one stock.
With independent room rollback, each purchase waits for confirmation.
The confirmed trade and stock change succeed together, in seat order.
A refusal leaves the stock available. A replay delivers the confirmed
choice without a second charge.

## Where it goes

List the file in `pack.ron` (schema `panels`, version 1).
A game that gives its pack to its description (`module.content_pack(&PACK)`) writes nothing more: see [Your files](README.md#your-files).
Another plugin states it for its rooms: `PACK.state_panels(app, scope)`. An edit acts after a content reload. A
reload of a file that names an item, a condition or a command that the game does not
have is refused.

## Draw them yourself

`module.replace(Part::Panels, MyPanels)` takes the engine's drawer away. A plugin draws
`world::panels::PanelViews`: for each player, the title, the rows, their prices, and
why a row is off. To press, give a `PanelPress` to `SeatActivityPresses`; buttons and
keys do that without it.

## What a panel is not

Jon, 2026-12-27: games declare simple panels, the defaults look good, and a game can
always replace the presentation. A script changes no UI node and gets no general
rendering API.

- There is no layout language. A game that wants another shape replaces the drawer.
- A shop is not a dialogue. Yarn has no price, stock or picture.
- A script does not draw. It could not rewind.
- The select screen of Smash is a shared board with one cursor for each player. Do not
  bend this format to it.

## Use the same rows in a menu

For a menu outside a room, pass a `PanelView` to `PanelPainter::menu`. Supply
the parent node and the size of the menu in logical pixels. The painter uses
the host theme. For `Cards`, a function can draw the picture from the atlas of
the game. See `ambition_cards/src/launcher.rs` and its `assets/data/panels.ron`.

A menu button has a `PanelRowButton` with `seat: None`. The menu reads the row
number and acts on the row key. A room button has a seat and sends a press
to the simulation.

Pass an exit label to add a button below the rows. Its number is the length
of the row list. Use this number for the cursor when the exit has focus.

Use `PanelPainter::list_row` if the menu has its own scroll controls. Pass the
button component and a function that draws a symbol after the text. The gate
directory uses this function for the address.
