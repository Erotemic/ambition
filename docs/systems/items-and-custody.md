---
status: current
last_verified: 2026-12-23
---

# Items and custody

An item definition, a physical object, a stored count, the goods of a body, an
unlock, the item in a hand and a durable record are different facts.
Open work is in
[item custody and accounting](../planning/engine/item-custody-and-accounting.md).

| Fact | Owner |
| --- | --- |
| A physical object that you take with a press: `GroundItem`, `ItemCustody` | `ambition_held_items` |
| A pickup that you touch: `WorldItem` | `ambition_world_items` |
| The catalog, the party bag `OwnedItems`, the goods of a body `BodyInventory` | `ambition_items` |
| Where an object is while its room is not live | `AuthoredOccurrences` |
| How to build a runtime object again | `MintedItemBaseline` and `RetainedMintRecipes` |
| Checkpoint, save and shared-bag rules | `ambition_platformer2d_items` |

## The hand

- **The hand is the record.** There is no global "equipped" value.
- `HeldSource` states where the held thing came from: an object, the bag, the
  body's own equipment, or a prop. `HandMaterials::settle` uses it to decide
  what a release makes. A release never guesses from a failed search.
- A bag item in a hand is part of the bag count. An object in a hand is not.
- Possession changes the driver. It moves no goods.
- Menus and scripts write stamped requests. The simulation applies both through
  `change_hand`.

## Equipment rows

An item is a thing for the hand (`held_item_id`) or an ability that the body wears
(`wears`, an `EquipmentRow`). The schema refuses an item that is both.

| Field | Effect while the row is worn |
| --- | --- |
| `exclusive_slot` | A body wears one row of a slot. A new row replaces the old one. |
| `grants` | Adds a capability, such as a technique on an action slot |
| `lends` | Adds a verb, such as a style of the dash |
| `withholds` | Takes away a verb of the body's own kit |
| `rebinds` | Binds an attack verb to another move of the body's own table |

- The body's kit is never edited. To take the row off gives each verb back.
- A row that changes nothing is the body's own action. It is in effect while its
  slot is free (`ability_in_effect`).
- The level of an ability is its count in the bag. `levels` on the item gives the
  rows of levels 2 and up, and `stack` is the top level.
- `unlocks` names the verbs that the player's own body has only while the bag
  holds the item. A possessed body keeps its own kit.
- A room can withhold verbs too (`withheld_verbs`). All the limits apply together.
- The menu asks (`ItemEquipRequested`), and the simulation equips on its tick.

## Occurrences

- One live object has one custody record. A transfer is one change.
- The system that makes an object owns its identity. Do not add a central
  spawn service. A quantity drop can stay anonymous, because the bag is its
  record.
- An object that the attempt takes back (`SpawnedThisAttempt`) is not durable.
- A recipe holds the identity, the provenance, the definition and the canonical
  extent. The live pose stays on the body of the object. It is captured at a
  checkpoint, an admitted operation and a room retirement, not on each tick.
- A rebuilt object lies at rest.
- A rebuilt creator continues its counter after its retained children, from the
  same item horizon as the construction. If not, a new throw reuses an identity.
- The save writes occurrences, custody and mints in one call. A mint row exists
  only with its occurrence row. A change that is only a pose waits a short
  interval (`POSE_ONLY_OUTPUT_INTERVAL`).

## The place of a carried item

The stored body of a held item is the place to which it returns if the holder is
gone. It changes at three cuts: when it is taken, when the holder arrives in
another room, and when a checkpoint rebuilds it. It does not follow the hand.
The return is admitted against the item's own room, and a refusal asks again.

## Wells

A prop can take what a hand lets go into it (`wells_take_items`,
`ambition_platformer2d_items`). The rows are data by prop kind
(`item_wells.ron`): the part of the prop's box that takes a thing, and what is
left of each held item (`Whole`, or `AllBut("the_rest")`). An item that no row
names passes through.

- A well takes only a thing that a hand let go of (`ReleasedAs`). What it
  leaves has no such mark, so it can lie in the mouth until a hand puts it back.
- It sets the world flag `<fact>_<item>` for the first of an item and
  `<fact>_<item>_again` for each later one. A scene starts from these flags.
- Give each sample `regrow_seconds`, or a player can use the last one.

## Exchanges

`InventoryExchange` is the one rule for shops, scripts and world objects.

- `check` reads the current state and promises nothing. `apply` runs the same
  calculation again.
- Pay before you receive. Remove costs before grants. Each grant must fit.
  Terms are never netted, and a refusal changes nothing.
- The caller keeps its own history and reply rules.
- A consumed world object and its exchange commit together
  (`ambition_breakables::consumption`).
- From a room that rewinds alone, a bag change goes through the committed bag
  ([hosted multiplayer](hosted-multiplayer.md#consequences-that-leave-a-room)).

## Prohibitions

- Do not name a catalog item in engine code. A menu layout is presentation data.
- Do not add a second held-item registry.
- Do not make an object from a hand whose `HeldSource` does not allow it.
- Do not use one word "unique" for a stack limit and for a permanent unlock.

`cargo run -p ambition_app_tools --bin item_report` explains the items in a save.

## An item in a hand

`held_item` in the character catalog puts an item in a character's hand, and
`held_item_art.ron` says how it is drawn there: the picture, its size, where the
hand holds it (`grip`), and the beam of a lit lamp (`light`).

The body's art shows that it holds something. While a body has an item in its
hand, `holding_row` (`ambition_sprite_sheet`) names the row to try in front of
the ordinary one, and a sheet without that row draws the ordinary one:

| Ordinary row | With an item in the hand |
| --- | --- |
| `idle`, `walk`, `wave`, `talk` and `talk_*` | `item_idle`, `item_walk`, `item_wave`, `item_talk`: the item is low and still, and the free hand makes the gesture |
| `fight_idle`, `fight_walk` | `item_hold`, `item_fight_walk`: ready |

A character of the generator gets these rows with `game.holds` in its record. A
body that sits on a chair or sleeps has put its item by (`puts_item_by`), and it
is not drawn.

A lit lamp lights a dark room ahead of it. Its holder, and a player near that
holder, also see by it (`presentation/lantern.rs`).

## Objects in a story scene

Use a loose conservation of mass. A physical object has a source, one identity,
and one place or holder. A transfer changes the holder, not the number of
objects. A throw releases an object that exists. A bomb can turn into an
explosion, and a door into fragments. This is a design rule. It does not ask for
a model of real mass, each particle or each journey that nobody sees.

- A scene moves the real object. Do not put a substitute in a hand, and do not
  hide a duplicate with a flag.
- A hit in a scene has a visible source that reaches its target. Do not use
  damage that nobody can see.
- Check the new holder before the scene writes the fact of a theft.
