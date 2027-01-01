# Replace a system

First check the [game look](game-look.md) and the data for the feature.
If a game needs one more step, order that step against a public set.

- In `Update`, use `.after(ambition_render::rendering::EntityArtApplied)`
  to read a sprite after the engine applies its art.
- In the simulation schedule, use `ambition_combat::moveset::MoveStep`.
  At `Started`, accepted input has started the moves. At `EventsSent`,
  the clocks have advanced and the moves have sent their events.

## Give a game full control of one step

Install the plugin that adds the system first. Replace the system in the
same app and schedule before the schedule runs. For example, if your game
binds all entity art, give its system the same position in `Update`.

```rust
use ambition_render::rendering::EntityArtApplied;
use bevy::{ecs::{schedule::ScheduleCleanupPolicy, system::ScheduleSystem}, prelude::*};

pub fn install_art<M>(app: &mut App, bind_art: impl IntoScheduleConfigs<ScheduleSystem, M>) {
    let count = app.remove_systems_in_set(
        Update, EntityArtApplied, ScheduleCleanupPolicy::RemoveSystemsOnly,
    ).expect("install the presentation plugin before the game art");
    assert_eq!(count, 1, "check which systems bind entity art");
    app.add_systems(Update, bind_art.in_set(EntityArtApplied));
}
```

`RemoveSystemsOnly` keeps the set. The replacement must supply the data
that the next systems read. If a set contains several systems, you can
select one by its function instead. The
[card renderer](../../crates/ambition_render/src/rendering/card_view/paint_order.rs)
does this in the render sub-app for the transparent phase.

**Rollback.** A change to a simulation set can change the result of replay.
Keep the simulation order and include each new state value in rollback.
Compare the same input with and without a rewind.

**Network play.** All peers must use the same simulation build. Do not
change simulation systems for one seat or one quality setting.
