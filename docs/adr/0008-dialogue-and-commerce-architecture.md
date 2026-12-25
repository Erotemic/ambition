# ADR 0008: Dialogue and commerce use interactable actor data

## Status

Accepted direction.

2026-12-23 note: Yarn is the shipped dialogue source. The `.yarn` files are in
`game/ambition_content/assets/dialogue/`, and `crates/ambition_dialog/src/bridge.rs`
connects the runner to the game. Shop transactions exist
(`ShopTransactionRequested` in `crates/ambition_items/src/shop.rs`). This note does
not claim that each merchant field in the Decision is built.

## Decision

Dialogue, merchants, tutorials, doors/locks, save terminals, and common interaction shells should be authored as interactable actor-like data and projected into Bevy ECS. They should not become a pile of unrelated UI special cases.

`bevy_yarnspinner` is the authored-dialogue runtime. (When this ADR was accepted it was only the likely direction.)

Merchant rows are treated as dialogue choices with transaction data: price, requirement, preview text, reward/effect, persistence policy, and consequence text.

## Context

The sandbox already has authored interactables and NPC hooks. The durable idea is not a specific first dialogue overlay; it is that common interactions share actor identity, dialogue/choice flow, game-mode pause behavior, and persistence hooks.

## Consequences

- Dialogue and commerce should compose with `GameMode::Dialogue` / pause behavior.
- Merchants should reuse dialogue-capable interactables instead of becoming a separate UI path.
- Yarn source files hold authored dialogue; core gameplay semantics do not depend on them.

## Current implications for agents

- Treat this ADR as architecture direction, not proof that the full merchant pipeline is complete. Author dialogue in Yarn.
- Before adding a one-off interaction UI, check actor/interactable vocabulary and game-mode pause docs.
- Update `docs/systems/input-control-and-ui.md` or concept docs if interaction flow changes durably.
