# Adding a capability (a custom mechanic)

`examples/capability_demo` is a complete worked example of an external
shockwave capability. Read it beside this recipe.

The example intentionally lives outside the engine workspace. Its dependencies
must declare versions rather than relying on `workspace = true`. An external
consumer that depends on `ambition_platformer2d_runtime` must also account for
the workspace's forked `bevy_ggrs` `[patch.crates-io]` entry; Cargo patches do
not propagate to consumers. `scripts/run_tests.py` includes the example
explicitly because `cargo test --workspace` does not.

## What a capability is

A crate that contributes behaviour to a game, plus up to four things the engine
knows how to receive:

```text
behaviour            your systems and components
+ authored schema    content a designer writes, validated by the compiler
+ semantic action    a verb a player can be given
+ rollback state     what a rewind must restore
+ causal facts       why it did what it did
```

A standalone mechanic should not need to edit central input enums or actor
logic. If a needed extension point is absent, add it at the owning boundary
rather than coupling the mechanic to an unrelated implementation.

## The integration, in full

```rust
impl GameModule for MyGame {
    fn define(&self, module: &mut ModuleDraft) {
        module.experience("my_game").launcher_route("home").gameplay_route("my_game/play");

        module.domain(my_mechanic::MyPlugin::default()); // behaviour, verbs, what rewinds
    }
}
```

The composition installs what the plugin offers and refuses conflicting
action IDs. A domain brings its own verbs and rollback rows.

## Composition and ownership

The capability declares its contributions; the composing game installs them
and resolves conflicts. Registries for content, semantic actions and rollback
belong to composition, keeping the mechanic's dependency closure small.

The mechanic declares its rollback rows against the foundation's
backend-neutral registrar (section 4); the composition supplies the
registrars. Neither the mechanic nor the game links the rollback backend to
say what rewinds.

## 1. Behaviour

Ordinary Bevy systems — registered into the schedule **the host declares
authoritative**, never into bare `Update`:

```rust
use ambition_platformer2d_shared_tangle::schedule::{Platformer2dSimulationPhase, SimScheduleExt};

impl Plugin for MyPlugin {
    fn build(&self, app: &mut App) {
        let sim = app.sim_schedule();          // the HOST answers; this seals it
        app.add_systems(
            sim,
            (tick_my_cooldowns, apply_my_effect)
                .chain()
                .in_set(Platformer2dSimulationPhase::GameplayEffects),   // one explicit phase
        );
    }
}
```

Use the host-selected simulation schedule instead of registering gameplay
systems directly in `Update`, `FixedUpdate`, or a GGRS schedule. Otherwise
cooldowns can follow render frames, and rollback can restore state without
replaying its producing systems. A bare `App` may not expose the mismatch
because `sim_schedule()` defaults to `Update` there.

Define your own components rather than borrowing the actor crate's —
`capability_demo` has `PulseBody` and `PulseAffected` instead of using
`BodyKinematics`, and that is what keeps `ambition_platformer2d_actor` out of its manifest.
A composition adapts its bodies to what you describe.

## 2. An authored schema

Implement `ContentSchemaHandler` and return a `SchemaRegistration`. See
[`validating-a-content-pack.md`](validating-a-content-pack.md) for the handler
rules — `deny_unknown_fields`, a semantic canonical form, and lowering only when
the facet is clean.

The lowered content must reach the running capability. A plugin that only
calls `init_resource::<Profiles>()` runs its built-in defaults while the
compiler accepts authored values. Implement `ContentDomain`
(`ambition_content_pack`) on the plugin: it names the schemas it reads, and
takes what the composition's packs prepared before it installs.

```rust
impl ContentDomain for MyPlugin {
    fn content_schemas() -> Vec<SchemaRegistration> { vec![my_schema()] }
    fn admit(&mut self, packs: &[PreparedContentPack]) { /* read your lowered value */ }
}
```

The game ships the file in its pack and mounts the plugin with
`module.content_pack(&PACK).content_domain(MyPlugin::default())`. The
composition admits the pack against the engine's schemas and yours, refuses a
schema id two owners claim, and calls `admit` before installing the plugin. The
game registers no schema and carries no lowered value. Consume the artifact
`FacetOutcome::lower` returned; do not parse authored input again.

## 3. A semantic action

```rust
pub const MY_ACTION: SemanticActionDef = SemanticActionDef {
    id: SemanticActionId("grapple"),
    capability: MY_CAPABILITY,
    kind: ActionControlKind::Button,
    contexts: &[GAMEPLAY_CONTEXT],
    doc: "Fire the grapple",
};
```

Offer it from the plugin that answers it, in `build`:

```rust
app.offer_actions(&[MY_ACTION]); // ambition_input::OfferActions
```

A provider binds physical keyboard keys to its semantic actions through
`ProviderBindings` (`ambition_input::semantic`). A press publishes
`SemanticActionPressed { id, participant }`, filtered by the action's contexts.
A scripted sequence or an AI can also fire your mechanic by writing your own
request message. Open input work (bindings source, remap UX) is in
[`../planning/engine/participant-action-system.md`](../planning/engine/participant-action-system.md);
do not invent a private binding path.

## 4. Rollback state

The plugin declares its rows. `DomainDeclaration` and `RollbackRegistrar`
live in the snapshot foundation (`ambition_platformer2d_core::snapshot`), so
declaring them links no simulation or rollback backend:

```rust
pub const ROLLBACK_STATE: &str = "grapple.cooldown";

impl DomainDeclaration for MyPlugin {
    fn rollback_rows<R: RollbackRegistrar>(registrar: &mut R) {
        // A cooldown that is not rewound lets the action fire twice from one
        // charge on a resimulated frame.
        registrar.rollback_component_clone_probed::<GrappleCooldown>(
            MY_CAPABILITY,
            ROLLBACK_STATE,
            |c| u64::from(c.remaining_ticks),
        );
    }
}
```

Name every piece of state your systems change that a resimulated tick could
see differently. The game mounts the plugin with `module.domain(..)`, and the
composition declares these rows with each registrar it has: the schema
recorder, and the rollback backend when the game rewinds. The game names no
component, row or probe.

## 5. Causal facts

```rust
log.record(
    CausalFact::new(domains::MOVEMENT, 0, FactDetail::new("grapple_fired", "fired"))
        .about(SubjectKey::Seat(seat))
        .from_content(format!("my_game:grapple_profile/{}", profile.name))
        .field("length", length),
);
```

Leave the tick `0` — the host stamps it. Publish **refusals** too: *"I pressed it
and nothing happened"* is the question people bring to an inspector. See
[`explaining-a-tick.md`](explaining-a-tick.md).

## Validation

Build the capability and exercise its mechanic in the intended game.
`examples/capability_demo/tests/composed_through_the_sdk.rs` shows how to
verify the composition boundary without making the mechanic depend on the
engine facade in production. Its tests use a bare Bevy `App` where sufficient.

Use `Platformer2dSimHarness` (`ambition_sim_harness`) when actual movement,
rollback or runtime scheduling is necessary to establish behavior. Add tests
selectively for important invariants or regressions; every capability does not
need parallel bare-app, host-app and replay suites.

## Checking your closure

The measurement that tells you whether you built a capability or a plugin:

```bash
cargo tree -p my_mechanic --edges normal | grep -c 'ambition_platformer2d_actor\|ambition_platformer2d_runtime'
```

Zero is the target. Non-zero is not automatically wrong — but it should be a
decision you can defend, not a surprise.
