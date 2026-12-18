//! Physical results that advance the workshop story.
//!
//! The scenes the story plays start themselves (`starts_in` and
//! `starts_when` in `intro.ron`): the brute's when he is beaten in the
//! workshop and Garrett's last words once the case is in transit. The breach
//! scene asks the barn door itself (`breakable.broken`). The brute's scene asks whether his
//! own bomb wounded the Creator (`actor.wounded_by`); each scene reserves the
//! charge it binds (`reserves`). What is left here is the case's standing
//! reservation in the workshop, which holds between scenes and across a
//! reload, and the command that ships it.

use ambition_combat::events::SetFlagsRequested;
use ambition_platformer2d::characters::actor::CharacterForm;
use ambition_platformer2d::engine_core::Vec2;
use ambition_platformer2d_shared_tangle::{
    authored_logic::{AuthoredArg, CommandContext, CommandDescriptor, CommandId, CommandOutcome, ConditionDescriptor, ConditionId, ConditionOutcome, ParamKind, ParamSpec, PublishCommand, PublishCondition, WhyNot},
    lifecycle::{AuthoredOccurrences, CheckpointEstablishRequested, OccurrenceWhereabouts, RoomReplay, RoomWrite},
    schedule::Platformer2dSimulationPhase,
    sim_id::SimId,
};
use ambition_platformer2d_world::rooms::LiveRoomSpecs;
use ambition_held_items::{GroundItem, ItemCustody};
use bevy::ecs::system::SystemState;
use bevy::prelude::{App, Commands, Entity, IntoScheduleConfigs, Query, Res, World};

const CASE: &str = "intro_bench_case";
const SHIPMENT_MARK: &str = "hobford_outbound_shipment";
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
            summary: "send the case in the brute's custody to the outbound shipment anchor",
            params: &[],
        },
        ship_case,
    );
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("workshop", "rest"),
            summary: "save at the workshop and request overnight rest",
            params: &[],
        },
        request_rest,
    );
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("workshop", "advance_clock"),
            summary: "advance the workshop story to nightfall or dawn",
            params: &[ParamSpec { name: "phase", kind: ParamKind::Name, summary: "night or morning" }],
        },
        advance_clock,
    );
    app.add_systems(schedule, observe_workshop.in_set(Platformer2dSimulationPhase::Cutscene));
}

fn request_rest(world: &mut World, _: &[AuthoredArg], context: &CommandContext) -> CommandOutcome {
    let Some(room) = context.room else {
        return CommandOutcome::refused("overnight rest needs the workshop room");
    };
    let tick = world.resource::<ambition_time::SimTick>().0;
    world.write_message(SetFlagsRequested {
        reply: None,
        changes: vec![("intro_rest_requested".into(), true)],
        written: Some(RoomWrite { room, tick }),
    });
    world.write_message(CheckpointEstablishRequested { seat: None });
    CommandOutcome::Done
}

fn advance_clock(world: &mut World, args: &[AuthoredArg], _: &CommandContext) -> CommandOutcome {
    use ambition_time::{DayClock, DayCycle};

    let Some(cycle) = world.get_resource::<DayCycle>().copied() else {
        return CommandOutcome::refused("the workshop needs a day cycle");
    };
    let hour = match args[0].as_name() {
        Some("night") => cycle.night_at,
        Some("morning") => cycle.morning_at,
        _ => return CommandOutcome::refused("the workshop clock can advance to night or morning"),
    };
    let clock = world.resource::<DayClock>();
    let mut next = DayClock::at_hour(&cycle, hour);
    next.day = clock.day.max(1);
    if clock.seconds > next.seconds {
        next.day = next.day.saturating_add(1);
    }
    world.insert_resource(next);
    CommandOutcome::Done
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
    let Some(room_id) = specs.rooms().anchor_room(SHIPMENT_MARK).map(str::to_owned) else {
        return CommandOutcome::refused("the outbound shipment needs an anchor");
    };
    let Some(destination) = specs.rooms().definition_by_id(&room_id) else {
        return CommandOutcome::refused("the outbound shipment needs a room for its anchor");
    };
    let Some(mark) = destination.spec().debug_labels.iter().find(|mark| mark.name == SHIPMENT_MARK) else {
        return CommandOutcome::refused("the outbound shipment needs a placed anchor");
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
    if let Err(why) = ambition_held_items::deliver_held_object(world, entity, &room_id, at) {
        return CommandOutcome::refused(format!("the case cannot go to the shipment anchor: {}", why.reason()));
    }
    world.write_message(SetFlagsRequested {
        reply: None,
        changes: vec![("intro_case_in_transit".into(), true)],
        written: world.get_resource::<ambition_time::SimTick>().map(|tick| RoomWrite { room, tick: tick.0 }),
    });
    CommandOutcome::Done
}
