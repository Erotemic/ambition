---
id: llm-spatial-authoring-discipline
status: current
aliases:
  - spatial authoring
  - gate placement
  - LLM map reasoning
  - LDtk gate discipline
implemented_by:
  - tools/ambition_ldtk_tools/ambition_ldtk_tools/edit/intgrid.py
  - tools/ambition_ldtk_tools/ambition_ldtk_tools/edit/entity_edit.py
  - tools/ambition_ldtk_tools/ambition_ldtk_tools/edit/probe.py
  - tools/ambition_ldtk_tools/ambition_ldtk_tools/edit/gates.py
  - game/ambition_content/src/bosses/gnu_ton/mod.rs
related_docs:
  - docs/concepts/ldtk-world-composition.md
  - docs/recipes/ldtk-authoring.md
  - docs/tools/ldtk-tools.md
last_verified: 2026-10-02
---

# LLM spatial authoring discipline

> [!IMPORTANT]
> **Lay out paths before you place loading zones.** Use the
> [level connection rules](level-connections.md) to join adjacent rooms at
> their edges. The Sandbox may use doors between rooms. Use jumpable
> platforms for climbs.

> **Scope.** This page is binding for any LLM doing spatial/layout
> work in this repository — placing entities in LDtk, adding gates,
> dropping walls, choosing spawn positions, picking platform widths,
> sizing hitboxes. It exists because spatial work has more implicit
> intent than textual work, and getting it right requires *reading
> the map*, not just executing the prompt.

## The discipline (read this first)

When the user asks for "a gate", "a wall", "a one-way", "a
breakable", or any other spatial game component, your job is **not**
to ask them where to put it. Your job is to:

1. Read the existing map enough to understand what the player can
   currently do and where they can go.
2. Infer the *purpose* of the component being added (block exit?
   block entry? gate progression? mark a checkpoint? force a route?).
3. Place it where it intuitively fulfils that purpose — usually
   along an existing traversal seam.
4. State your reasoning when you do it so a reviewer can challenge
   the placement, not the existence.

If the answer truly isn't inferable from the map (e.g. two equally
good spots, or the purpose is genuinely ambiguous), then ask. But
ask with concrete options grounded in the map (`"at the top of the
ladder, or at the LoadingZone door?"`), not open-ended (`"where do
you want it?"`).

## Why this exists

> "We need to figure out a good way to build maps such that placing
> these gates isn't a thing you need to ask me about. You can look at
> the map: figure out what the purpose of the game component I'm
> adding there is, and place it intuitively." — Jon Crall, 2026-05

Asking "where exactly?" for every gate forces the human to do
spatial reasoning the LLM should be doing from the LDtk file plus
the screenshot. Gate doors have a use: **they block player
progression or exit**. One-way mechanisms (breakable floors, gated
exits) and blocking entry mechanisms are core map vocabulary; the
game will need many of them, and asking about each one is a paper
cut that adds up across a session.

## Practical rules

### 1. Map the player's *graph*, not just the geometry

Before placing a gate, work out (briefly, in your head or in a tool
call) the connectivity:

- Where does the player enter this room?
- Where can they exit (LoadingZones, EdgeExits, ladders, hidden
  passages)?
- Which exits are currently *un-gated* (i.e. the player can leave
  any time)?

A "gate" is almost always meant to close one of those exits during
some lifecycle state (encounter active, boss alive, switch off).

### 2. Match the gate to the seam it closes

- **Boss arena retreat:** gate the climb-up path (ladder slot above
  the entry ledge), not the bottom of the ladder. The player needs
  to descend INTO the fight; you're stopping them climbing back OUT.
- **Mob encounter:** gate the hallway-to-arena passage at the
  doorway, mirroring `LockWall` in `goblin_encounter`.
- **One-way descent:** prefer `BreakablePlatform { trigger: OnStand,
  respawn: Never }` over a Solid that gets removed — the breakable
  pattern carries the "you can only go down" semantics in the entity
  type itself.

### 3. Match the gate's *width* to the thing it blocks

- A ladder-floor gate should be the same width as the ladder.
- A doorway gate should match the doorway jamb spacing.
- A floor passage gate should match the passage cell width on the
  IntGrid.

Run `intgrid summarize` and look at the bbox of the relevant
IntGrid value, or `entity probe --identifier foo` to get the
entity's exact size / center / surrounding gaps, before picking a
size out of thin air. Use `intgrid query --px X,Y --size W,H` to
confirm what collision already occupies the slot you're about to fill.

### 4. Prefer named entities for runtime-mutable terrain

If a gate needs to be removed at runtime (boss defeat, switch flip),
author it as a **named `Solid` entity instance**, not as an IntGrid
cell. IntGrid cells become generic `"ldtk solid"` blocks the runtime
cannot find by name; named entities preserve the field name into
`ae::Block::name` so a system can find the block by name. (A block that
stands until a condition holds is an authored `LockWall` gate instead: GNU-ton's
arena floor gate was a named `Solid` removed by a native system until
2026-12-10.)

Punch the matching IntGrid slot with `intgrid erase` so the named
entity is the *only* collider in the slot — otherwise removing the
named block leaves the IntGrid solid behind.

### 5. State your placement reasoning

When you commit a gate, the commit message must explain *what the
gate closes off* and *what condition opens it*, e.g.:

> "Floor-gate above the ladder column. Blocks climb-back-to-exit
> while the boss is alive; removed from world.blocks on defeat by
> the gnu_ton arena gating system."

That sentence is the spec — a reviewer should be able to challenge
the placement without re-reading the LDtk file.

## Tooling the LLM needs to do this well

The repo should grow `ambition_ldtk_tools` subcommands that answer
the spatial questions an LLM has to answer before placing a gate.
This list is the running TODO; add to it as you find friction.

- `intgrid summarize` — exists. Per-value cell counts + bboxes.
- `intgrid erase --px X,Y --size W,H` — exists. Cell-aligned erase.
- `entity query --level X` — exists. Lists entity instances.
- `intgrid query --px X,Y --size W,H` — exists. What
  IntGrid values (Solid / OneWay / Hazard / …) are present in this
  rect? Read-only mirror of `intgrid erase` — ask "what collision is
  here?" before painting or placing. (`edit/intgrid.py::_cmd_query`)
- `entity probe --level X --identifier foo` — exists.
  Spatial facts about a placed entity: its box, floor, headroom, movers
  and neighbours. Saves you from doing pixel arithmetic in your head.
  (`edit/probe.py`)
- `gates audit --level X` — exists. Lists a level's
  gating / destructible elements in one view: switches (with action /
  target / prompt), runtime lock walls, encounter triggers, and
  breakable platforms / pogo orbs. A switch that drives terrain by id
  rather than gating an encounter (e.g. a door or a flag)
  shows `(none — consumed by id)` so you don't mistake it for an
  orphan. (`edit/gates.py`)
- `route-map --rooms a,b,c` — exists. Prints the routes that the loading zones of
  a set of rooms make: two-way routes, drops and gated shortcuts.
- `jump_reach` — exists, in the game tools. It jumps a body in the real
  simulation from a takeoff point. `--to X,Y` searches for a jump route to a
  point, and `--to exit` searches for one out of the room. Usage is in
  `game/ambition_app_tools/src/bin/jump_reach.rs`.
- **Wanted:** `paths describe --level X` — one summary for a room that says how
  the player reaches each LoadingZone, EdgeExit and ladder from the spawn.

When you witness friction here, add the missing subcommand or, if
that's out of scope, add a bullet to this list.

## Authoring loop summary

1. Read the LDtk YAML spec and look at the geometry.
2. Look at any screenshot or in-game capture the user shared.
3. Identify the closeable seam that matches the prompt.
4. Pick a width that matches the seam.
5. Pick "named entity" vs "IntGrid" based on whether the runtime
   needs to mutate it.
6. Apply via the matching `ambition_ldtk_tools` subcommand (no
   hand-editing `sandbox.ldtk`).
7. State the placement reasoning in the commit message.

If you find yourself about to type "where exactly would you like the
gate?", stop and run this loop instead.
