//! Physical results that advance the workshop story.
//!
//! The scenes the story plays start themselves (`starts_in` and
//! `starts_when` in `intro.ron`): the brute's when he is beaten in the
//! workshop and Garrett's last words once the case is in transit. The breach
//! scene asks the barn door itself (`breakable.broken`). The brute's scene asks whether his
//! own bomb wounded the Creator (`actor.wounded_by`); each scene reserves the
//! charge it binds (`reserves`). The brute's scene ships the case with
//! `custody.deliver`, and the workshop room runs its raid while the raid's
//! flags say so (its `while_live_when`). The story's jumps in time are
//! `world.advance_clock`. What is left here is the case's standing
//! reservation in the workshop, which holds between scenes and across a
//! reload.

use ambition_platformer2d_shared_tangle::{
    lifecycle::RoomReplay,
    schedule::Platformer2dSimulationPhase,
    sim_id::SimId,
};
use ambition_platformer2d_world::rooms::LiveRoomSpecs;
use ambition_held_items::{GroundItem, ItemCustody};
use bevy::prelude::{App, Commands, Entity, IntoScheduleConfigs, Query, Res};

const CASE: &str = "intro_bench_case";
const WORKSHOP: &str = "intro_wake_room";

pub(super) fn install(app: &mut App, schedule: bevy::ecs::schedule::InternedScheduleLabel) {
    app.add_systems(schedule, observe_workshop.in_set(Platformer2dSimulationPhase::Cutscene));
}

fn observe_workshop(
    mut commands: Commands,
    specs: Option<LiveRoomSpecs>,
    replay: Option<Res<RoomReplay>>,
    objects: Query<(Entity, &SimId, &ItemCustody, Option<&ambition_held_items::ErrandPickupOnly>), bevy::prelude::With<GroundItem>>,
) {
    let Some(specs) = specs else { return };
    let rooms = specs.live();
    let allowed = |room| replay.as_ref().is_none_or(|replay| replay.allows(room));
    let name_of = |room| {
        specs.definition_in(room).map(|definition| specs.rooms().spec(definition).id.as_str())
    };
    let case = SimId::placement(CASE);
    // The case is the story's while it is in the workshop: only the brute's
    // errand takes it. (A scene's bound objects are reserved by the scene's
    // own `reserves`; this rule stands between scenes and across a reload.)
    for (entity, id, custody, restriction) in &objects {
        if *id != case {
            continue;
        }
        let anchor = match custody {
            ItemCustody::Held { holder } => *holder,
            _ => entity,
        };
        let Some(room) = rooms.of(anchor).filter(|room| allowed(Some(*room))) else { continue };
        let name = name_of(room);
        let reserve = name == Some(WORKSHOP);
        if reserve && restriction.is_none() {
            commands.entity(entity).insert(ambition_held_items::ErrandPickupOnly);
        } else if !reserve && restriction.is_some() {
            commands.entity(entity).remove::<ambition_held_items::ErrandPickupOnly>();
        }
    }
}
