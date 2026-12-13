//! Physical results that advance the workshop story.
//!
//! The scenes the story plays start themselves (`starts_in` and
//! `starts_when` in `intro.ron`): the brute's when he is beaten in the
//! workshop, the Creator's last words once the case is in transit, and the
//! recovery when a player holds the case. The breach scene asks the barn
//! door itself (`breakable.broken`), and the brute's scene asks whether his
//! own bomb wounded the Creator (`actor.wounded_by`); each scene reserves the
//! charge it binds (`reserves`). What is left here is the case's standing
//! reservation in the workshop, which holds between scenes and across a
//! reload, and the command that ships it.

use ambition_combat::events::SetFlagsRequested;
use ambition_platformer2d::characters::actor::CharacterForm;
use ambition_platformer2d::engine_core::Vec2;
use ambition_platformer2d_shared_tangle::{
    authored_logic::{AuthoredArg, CommandContext, CommandDescriptor, CommandId, CommandOutcome, ConditionDescriptor, ConditionId, ConditionOutcome, PublishCommand, PublishCondition, WhyNot},
    lifecycle::{AuthoredOccurrences, OccurrenceWhereabouts, RoomReplay, RoomWrite},
    schedule::Platformer2dSimulationPhase,
    sim_id::SimId,
};
use ambition_platformer2d_world::rooms::LiveRoomSpecs;
use ambition_held_items::{GroundItem, ItemCustody};
use bevy::ecs::system::SystemState;
use bevy::prelude::{App, Commands, Entity, IntoScheduleConfigs, Query, Res, World};

const CASE: &str = "intro_bench_case";
const SIDING: &str = "intro_freight_yard";
const RECOVERY_MARK: &str = "intro_case_recovery";
const WORKSHOP: &str = "intro_wake_room";

pub(super) fn install(app: &mut App, schedule: bevy::ecs::schedule::InternedScheduleLabel) {
    app.publish_condition(
        ConditionDescriptor {
            id: ConditionId::new("workshop", "raid_in_progress"),
            summary: "the raiders have been called and the case is still in the workshop",
            params: &[],
        },
        |world, _| {
            let save = world.resource::<ambition_persistence::save::AmbitionGameSave>();
            let data = save.data();
            ConditionOutcome::from_bool(
                data.flag("intro_raiders_coming") && !data.flag("intro_case_in_transit")
                    && !data.flag("intro_creator_fragment_seen"),
                || WhyNot::new("workshop.raid_in_progress", WORKSHOP, "the raid is outside its fight phase"),
            )
        },
    );
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("workshop", "ship_case"),
            summary: "send the case in the brute's custody to the freight siding",
            params: &[],
        },
        ship_case,
    );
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

fn ship_case(world: &mut World, _: &[AuthoredArg], context: &CommandContext) -> CommandOutcome {
    let Some(room) = context.room else { return CommandOutcome::refused("the case is in the workshop"); };
    let mut state: SystemState<(
        LiveRoomSpecs,
        Res<AuthoredOccurrences>,
        Query<&CharacterForm, bevy::prelude::Without<GroundItem>>,
        Query<(Entity, &SimId, &ItemCustody), bevy::prelude::With<GroundItem>>,
    )> = SystemState::new(world);
    let Ok((specs, ledger, cast, items)) = state.get(world) else {
        return CommandOutcome::refused("the case needs the live room and item ledger");
    };
    let Some(destination) = specs.rooms().definition_by_id(SIDING) else {
        return CommandOutcome::refused("the freight siding is absent");
    };
    let Some(mark) = destination.spec().debug_labels.iter().find(|mark| mark.name == RECOVERY_MARK) else {
        return CommandOutcome::refused("the freight siding has no case mark");
    };
    let at: Vec2 = mark.payload.position;
    let case = SimId::placement(CASE);
    let Some((entity, holder)) = items.iter().find_map(|(entity, id, custody)| match *custody {
        ItemCustody::Held { holder } if *id == case && specs.live().of(holder) == Some(room) => Some((entity, holder)),
        _ => None,
    }) else {
        return CommandOutcome::refused("the case is absent");
    };
    if cast.get(holder).map_or(true, |form| form.id() != "npc_raid_brute") {
        return CommandOutcome::refused("the brute must carry the case");
    }
    match ledger.whereabouts(&case) {
        None | Some(OccurrenceWhereabouts::InCustody) => {}
        Some(OccurrenceWhereabouts::Placed { room, .. }) if room == WORKSHOP => {}
        _ => return CommandOutcome::refused("the case already left the workshop"),
    }
    // The carried case becomes a shipment when it leaves the workshop.
    if let Err(why) = ambition_held_items::deliver_held_object(world, entity, SIDING, at) {
        return CommandOutcome::refused(format!("the case cannot go to the siding: {}", why.reason()));
    }
    world.write_message(SetFlagsRequested {
        reply: None,
        changes: vec![("intro_case_in_transit".into(), true)],
        written: world.get_resource::<ambition_time::SimTick>().map(|tick| RoomWrite { room, tick: tick.0 }),
    });
    CommandOutcome::Done
}
