# The vision — systemic 2D worlds on a Bevy engine

**State:** live direction. The [queues](queues/README.md) select the work.
[Jon's rulings](maintainer-decisions.md) bind it. This page is not a list of tasks.

## North star

Ambition is the flagship game. It aims for the world depth of Skyrim, the combat of
Smash, the exploration and encounters of Hollow Knight, and mechanics of Jon's own.
These names give the scope. They are not a list of features to copy.

> **Build a 2D platforming world with RPG-scale systemic depth — persistent
> actors and objects, embodied capability progression, open-world traversal,
> reactive characters, multiplayer residency and LLM-native authoring.**

The engine makes each of these an ordinary Bevy plugin with a clear public API. Demos
test the engine. They do not limit what it must express.

## What the world is for

**The world is the stage for the stories** (Jon, 2027-01-01). The story is in flux, so
build places that are good to play with no story in them. Then a story can use any of them.

- Scout explores a large connected world, changes bodies, gets items and abilities,
  changes the state of the world, and finds the results later.
- "Why can I go there now?" has an answer in the simulation: an ability, a size, an item,
  a mechanism, a danger or a person who helps. Use a story gate only when the order itself
  is the design.
- The simulation decides what is true. A character can believe or say something else.
- The sandbox, the Halls, the legacy rooms and History are
  [Development](game/map-of-dimensions.md). They get little work.

More: [game vision](game/vision.md), [systemic progression](game/systemic-progression.md),
[world composition](game/world-composition.md).

## Product order

1. **Ambition becomes an excellent open-world 2D game.**
2. **The engine becomes credible competition for Godot and Unity in 2D.**
3. **Other games test what Ambition does not test yet.** Smash tests many players, Sanic
   speed, Mary-O classic levels, and TwinTrack views and reference frames.

The test for an engine feature: can Ambition use it deeply, while another large game
selects it through a public seam, with no edit of engine code that belongs to Ambition?

## Program order

Jon, 2026-09-28. Take engine work in this order. Each slice has a real use in Ambition.
Correct a duplicate authority when a slice finds it, not through a broad census.

1. Deterministic simulation and correct lifetimes, with one construction road.
2. Content that loads at run time, and prepared generations.
3. Capabilities that a game can leave out, and the public SDK.
4. The persistent world.
5. Many views and many players, on the same bodies and world.
6. Reactive characters: facts, observations, memory, goals and typed intents.

Speed and build time are not a program. Take them when a measurement shows that they
block work. A slice says which it improves: who owns a fact, or what can be left out.
One does not follow from the other
([doctrine](engine/architecture.md#decomposition-doctrine)).

## No host build for game work

An author changes data, maps, media and scripts, and sees the result with no build of the
engine. A change of the physics, the renderer or a native plugin is ordinary Rust work.
The roads are in [iterating without a rebuild](../recipes/iterating-without-a-rebuild.md)
and the [extension model](engine/extension-model.md).

This does not promise a copy of the Godot editor, a market for plugins, or a simulation of
each room all the time.

## What we compete on

**Do not compete on the editor.** Compete on this: an agent makes, runs, inspects and
corrects a whole game as text, with no screen, and the result is deterministic and can go
online. Editors for people are welcome when manual work is better, as in the
[room editor](../recipes/editing-a-room-in-the-game.md).

The engine is strong in movement, moving ground, local gravity, portals, rollback, headless
play, navigation of bodies that jump, checked content, and answers to "why did this
happen". It is behind in packages for other games, a starter, effects as assets, animation
blends and localization. Close a gap when a game needs it.

Use Bevy directly for a general mechanism. Add an Ambition contract only when one of
these is true:

- the simulation must be deterministic;
- an identity is not an ECS entity or an asset handle;
- a lifetime or a save needs a stronger owner;
- more than one game needs the same rule.

Not needed for 1.0: a scene editor, visual scripting, a GDScript copy, an export window, a
general rigid-body engine, a renderer of our own, or wide 3D.

## Engine 1.0 competitive gates

- **C1, an ordinary 2D game:** one supported path each for movement, worlds, rendering,
  sound, UI, input, assets, saves, cameras, diagnostics and packages. Bevy or a plugin can
  supply it.
- **C2, extension:** another game adds words, content and behaviour through the public
  API, with no edit of a central switch.
- **C3, no hidden truth:** the window is not a source of simulation facts. Features run
  headless, and rewind where that applies.
- **C4, speed:** each target profile has recorded times and memory. A weak machine keeps
  play readable.
- **C5, an outside project:** a clean small game combines capabilities, explains its
  faults, runs tests and makes a release, and imports no internal crate. Open: a
  release of an extension.
- **C6, agents:** an agent makes a change over more than one domain with the supported
  tools, and does not need to know the crates.
- **C7, the flagship:** Ambition uses the special parts of the engine deeply.

## Cross-game extraction test

One demo that compiles does not make a feature reusable. Before the last adapter for a
game goes, check:

1. **Authority.** One domain owns the fact.
2. **Composition.** Two instances, two rooms, two players and two games share no
   single identity. Headless play works when an optional part is absent.
3. **Expressiveness.** An author makes the next one through content, with no edit
   of a switch that names games.
4. **Lifetime.** Each thing that stays has an owner, a stable reference, a teardown, a
   rule for a rewind and a rule for a save.
5. **Efficiency.** Work follows what is active or changed, not all bodies.
6. **Iteration.** A refused edit keeps the session and the last good picture.
