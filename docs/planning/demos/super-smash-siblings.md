# Super Smash Siblings, the platform fighter

**State:** built and playable. It is a serious secondary game and can become a first-class game. Jon decides that. No queue
selects a feature that only Smash uses. The Smash demo is the customer of bounded GGRS rollback
([ADR 0036](../../adr/0036-synchronization-is-an-optional-game-capability.md)): a match is one synchronization extent, and
it needs no persistent world.

## Purpose

Super Smash Siblings is a Smash-like platform fighter built from ordinary
Ambition bodies, controls, combat, world geometry, presentation and content. It
is a product in its own right and a pressure test for reusable engine
capabilities: body-generic combat (move timelines, hit and hurt geometry,
shields, capture, knockback, tech, ledges), per-seat participants with human and
CPU control through one body model, the fighter brain, rollback-safe match
rules, stage geometry, and shared-view presentation.

## Start here

- [What ships, what is absent, and the seam for each gap](smash-parity-inventory.md)
- [Jon's move intent and the rules of the kits](moveset-reviews.md)
- [How to make a good fighter](smash-combat-quality.md)
- [Combat model](../engine/combat-model.md) and [fighter brain](../engine/fighter-brain.md)
- [Local players and views](../../systems/local-multiplayer-and-views.md)

Standing lessons:

- A guard for a new mechanic uses the production input, spawn and authoring road.
- Fresh-state defaults must not represent the spent state.
- Independent grants need independent ownership, not one shared single-slot
  component.
- Resolve reference-frame and attacker-local facts at the producer that has them.
- Smash is a customer of generic engine mechanics, not a reason for a second body
  or combat path.
- Reproduce an apparent input-ordering defect through the real input and control
  road before you change gesture semantics.
- An instrument configured differently from the shipped game measures the
  instrument. Probe the shipped ladder (`--ladder`) and the shipped match clock.

## Product target

The target is **Smash-like**, not byte-for-byte Ultimate. The engine should
express useful rule differences among platform fighters through content or rules
knobs when they are worth supporting. Physics bugs do not need parity.

A strong demo has:

- responsive neutral from walk/run, attacks, shield, grab, dodge, jump,
  recovery, ledges, tech and launch;
- several fighters whose movement and kits feel materially different;
- readable hit, launch, defense, invulnerability, KO, respawn and victory
  presentation;
- several local humans plus CPUs through the same body control model;
- several stages with meaningful geometry differences;
- enough rules, character select, stage select, results, training and rematch UX
  that it feels like a game.

## Architecture contract

1. **Fighters are ordinary bodies.** No fighter-only body ontology and no second
   movement or combat implementation.
2. **Human and CPU fighters obey the same simulation rules.** Controllers provide
   intent only.
3. **Feature-driven engine work is allowed now.** A missing mechanic may add a
   small reusable semantic in the domain that owns it. Do not wait for the
   actor-monolith carve, phase migration or facade cleanup.
4. **Do not hide engine work in the demo.** The inventory marks `E1`, `E2` and
   `WAIT`.
5. **Simulation owns gameplay truth.** Rendering, audio, cameras and HUD consume
   resolved facts.
6. **Prefer one reusable semantic over one fighter exception.** Never branch on
   character identity.
7. **Do not pre-generalize.** Stances, status frameworks and cinematic supers
   wait for a concrete fighter or ruleset.

## What Smash owns

Product policy and content: stocks, timer, sudden death, mode variants, teams,
item rules; roster declaration, CPU fill and difficulty policy, character and
stage select UX; stage layouts; percent HUD, respawn platform, results, rematch,
victory ceremony; fighter move content, frame data, balance, poses, audio and
feel; which reusable mechanics earn engine work. A product rule may consume
engine primitives without moving named Smash policy into core.

## Composition

A match selects authored character identities that preparation resolves to the
complete body and kit used by ordinary construction. Hosted Smash may use
characters installed by Ambition; a standalone build installs its content through
provider/SDK seams. Stages use supported world tooling: moving platforms,
hazards, one-way platforms, blast zones and camera bounds stay ordinary world
concepts. Local and future network participants feed the same participant model.
An arena normally uses one shared framing, which is a presentation choice, not an
engine-wide single-camera rule.

## How to run

```bash
./run_game.sh smash                          # standalone shell, opens on character select
./run_game.sh smash-match                    # a live round of the shipped composition
cargo test -p ambition_demo_smash -p ambition_demo_smash_app
cargo run -p ambition_demo_smash_app --bin smash_tool -- --help
```

`smash_tool` is one binary with subcommands (`capture-probe`, `ladder-probe`,
`ladder-rig`, `match-diagram`, `match-report`, `match-shots`, `roll-probe`,
`select-walkthrough`, `stage-diagram`). `match-shots` needs
`--features visible,capture`; without them it exits non-zero and names the
features. `--features causal` adds the engine's own resolution facts to
`ladder-probe` and `match-report`.

Binary rules (the modal CLI):

- Collapse binaries within one crate, never across crates. Each `capture_*` tool
  stays in the demo crate it photographs; one binary for all of them would couple
  demos (`scripts/checks/check_absence_contracts.py`,
  `capability-footprint-may-not-grow`).
- Product entry points (`ambition_game_bin` and the `*_demo` shells) stay
  standalone binaries.
- `smash_tool` declares no `required-features`. Gate a subcommand at its own
  definition, keep its name in `--help`, and exit non-zero naming the features.
- Subcommand names are kebab-case and public. Flags keep their spelling.
- `split-debuginfo` stays unset (see the note beside `[profile.dev]` in the
  workspace `Cargo.toml`).
- `cargo clean -p` does not remove a binary whose target is gone. After you
  rename or remove a bin, delete its old artifact by name.
