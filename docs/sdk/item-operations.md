# Item operations in scenes

A scene, a room line or a Yarn `<<command>>` moves items with the `actor`
item commands. Each command is a consumer of the item owners' operations, so
the scene does not build objects, choose collision boxes, or keep counts. Find
every command with its argument types in the command catalog
(`CommandCatalog`; the cutscene loader refuses a line it cannot prepare).

## What an item is

| Fact | Where it is | Example |
| --- | --- | --- |
| Item definition | a row of `data/items.ron`, named by `id` | `bomb` |
| A body's own goods | `BodyInventory` on the body; authored as the character's `goods` | a raider's one bomb |
| The participants' bag | `OwnedItems` (the player's stock) | the player's five bombs |
| A physical object | a `GroundItem` with an identity, lying in a room or in a hand | the bomb a raider holds |
| What a hand holds | `HeldItem` and its `HeldSource` | an object, a bag quantity, the body's own equipment, a move's prop |
| A menu's layout | `data/inventory_grid.ron` | the equipment page: its columns, cells and boxes |

An item does not need a place in any menu. Add a row to `items.ron` and a
body can carry it and a scene can give it. A hand can hold it when the row
names a `held_item_id` of the held-item registry.

## The operations

| Command | Accounting event |
| --- | --- |
| `actor.give <who> <item> <count>` | Grant: the body's own goods receive the items. No participant's bag pays. |
| `actor.draw <who> <item>` | Conversion: one of the body's goods becomes a physical object in its empty hand. |
| `actor.stow <who>` | Conversion back: the object in the hand returns to the body's goods. |
| `actor.hand_over <who> <recipient>` | Custody transfer of the object in one hand to another empty hand. |
| `actor.throw <who> <target>` | Release toward the nearest body of a character, or a bound `@role`. |
| `actor.throw_at <who> <place>` | Release on an arc that lands at a named place in the room. |
| `actor.fetch <who> <placement> <brain>` | The body walks to an existing physical item and takes it. Nothing is made. |

Questions a scene waits on:

| Condition | True when |
| --- | --- |
| `actor.holds <who> <item>` | the hand holds an item of that definition |
| `actor.holds_item <who> <object>` | the body holds that exact object (`@role` or a placement id) |
| `actor.carries <who> <item> <count>` | the body's own goods hold at least `count` |

`<who>` is a character id (every live body of it in the asking room) or a
bound `@role` (one body). A command refuses, with a reason in the log, when
it cannot apply to every named body; a refusal changes nothing.

A draw and a throw take time. The body is drawn with the row `item_draw`
(or `item_throw`) and the hand changes at the beat of that row: a draw makes
the object at its grip, and a throw lets go at its release. Wait on
`actor.holds` after a draw before the next step.

## Name the object a scene cares about

A scene names a body or an object with a role. Two casts bind after the
scene starts, when the scene first finds them, and never change after:

- `FirstOf("npc_lab_raider")`: the live body of that character in the
  scene's room with the lowest stable identity. Use it for one body of a
  group that arrives during the scene.
- `HeldBy(role: "breacher", item: "bomb")`: the object of that item the
  role's body holds. The role keeps naming that object after it is thrown.

A story rule can then ask about that exact object, not about any bomb.

## Examples

### 1. An actor draws a bomb and throws it

Give the character its supply in its file in `data/characters/`:

```ron
"npc_lab_raider": ( /* ... */ goods: [("bomb", 1)], /* ... */ ),
```

Then the scene:

```ron
roles: [("breacher", FirstOf("npc_lab_raider")),
        ("breach_bomb", HeldBy(role: "breacher", item: "bomb"))],
beats: [
    Attempt(line: "actor.draw @breacher bomb", seconds_at_most: 1.0, then: [
        Attempt(line: "actor.throw_at @breacher intro_barn_door_aim", seconds_at_most: 2.0, then: [
            WaitFor(condition: "breakable.broken placement:intro_barn_door", seconds_at_most: 4.0),
        ]),
    ]),
],
```

The throw arms the bomb; it goes off on a hard landing or on its fuse.
`Attempt` asks its command for a result. The draw answers at its grip and the
throw at its release, so `then` plays when each one happened. A draw that
cannot happen (no bomb, a full hand) or does not answer within its hold
plays `otherwise`, here nothing, and the scene does not wait on it.

### 2. An actor produces an item and gives it to someone

A grant at the moment of drawing is two steps, and each is its own event:

```ron
Command(line: "actor.give @courier bomb 1"),
Command(line: "actor.draw @courier bomb"),
WaitFor(condition: "actor.holds @courier bomb", seconds_at_most: 1.0),
Command(line: "actor.hand_over @courier @scout"),
```

A hand holds an item only when its catalog row names a held form
(`held_item_id`). The shipped keys (`barrowwardkey`, `barrowcrownkey`) have
none yet: held forms are still rows of the Rust registry `HELD_ITEMS`, whose
move to data is open (see the custody plan). To give a participant a key
without a hand, use the bag: `<<give_item barrowwardkey 1>>` in Yarn, or
`inventory_exchange` in a script.

### 3. An actor puts away or takes out a carried item

```ron
Command(line: "actor.stow @guard"),
WaitUntil(condition: "actor.carries @guard bomb 1"),
// later
Command(line: "actor.draw @guard bomb"),
```

`actor.stow` refuses, and keeps the object in the hand, when the body's goods
have no room for it.

### 4. An actor takes an existing world item

```ron
Command(line: "actor.fetch @brute intro_bench_case runs_where_sent"),
WaitUntil(condition: "actor.holds_item @brute intro_bench_case"),
```

`actor.fetch` makes nothing: the body walks to the object and takes it into
its hand, and the object keeps its identity and its saved whereabouts.

## Scripts and the menu

Scripts move the participants' bag with
[`inventory_exchange`](inventory-exchanges.md), and a body's custody and hand
with the `take`, `release`, `equip` and `stow` requests, each with an
[action result](action-results.md). A `release` puts down an object or the
body's own equipment; a hand that holds one of the bag's quantities is put
away with `stow`.

The player's menu equips from the bag: the hand holds one of the bag's
quantities, and a throw spends one and makes the object, or is refused when
none is left.
