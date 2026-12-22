//! The `fire` commands: a scene lights, feeds, lowers and puts out the fires
//! of its room.
//!
//! A fire is a prop with an ignition binding (`ignition_looks`), and a command
//! names it by its prop name. The state is the room's
//! ([`RoomFires`](ambition_platformer2d_world::rooms::RoomFires)); this module
//! reads the content's binding, so a name that has no fire is refused.

use ambition_platformer2d_shared_tangle::authored_logic::{
    AuthoredArg, CommandContext, CommandDescriptor, CommandId, CommandOutcome, ConditionDescriptor, ConditionId,
    ConditionOutcome, ParamKind, ParamSpec, PublishCommand, PublishCondition, WhyNot,
};
use ambition_platformer2d_shared_tangle::lifecycle::{LiveRoomInstance, RoomInstanceRoot};
use ambition_platformer2d_shared_tangle::schedule::{
    GameplaySimulationRoot, Platformer2dSimulationPhase, SimScheduleExt as _,
};
use ambition_platformer2d_world::rooms::{fires::MAX_FIRE_LEVEL, LiveRoomDefinition, RoomFire, RoomFires};
use ambition_platformer2d_world::scoped_rules::{ActiveRoom, DeclaredRules};
use ambition_vfx::ignition::IgnitionLooks;
use bevy::prelude::*;

const NAME: ParamSpec = ParamSpec { name: "name", kind: ParamKind::Name, summary: "the name of the room's props that burn together" };
const SECONDS: ParamSpec = ParamSpec { name: "seconds", kind: ParamKind::Number, summary: "how long it takes, in seconds of the room" };
const LEVEL: ParamSpec = ParamSpec { name: "level", kind: ParamKind::Number, summary: "0 is out, 1 is the authored fire, 2 roars" };
const PEAK: ParamSpec = ParamSpec { name: "level", kind: ParamKind::Number, summary: "the level it leaps to, 0 to 2" };
const LOOK: ParamSpec = ParamSpec { name: "look", kind: ParamKind::Name, summary: "an ignition look, or `authored` for the prop's own" };

/// The name that gives a fire its authored look again.
const AUTHORED: &str = "authored";

pub struct RoomFirePlugin;

impl Plugin for RoomFirePlugin {
    fn build(&self, app: &mut App) {
        app.publish_command(
            CommandDescriptor {
                id: CommandId::new("fire", "light"),
                summary: "light the room's fires of a name; a fire that burns goes to its authored level",
                params: &[NAME, SECONDS],
            },
            light,
        );
        app.publish_command(
            CommandDescriptor {
                id: CommandId::new("fire", "put_out"),
                summary: "put out the room's fires of a name; the coals glow and smoke for a time",
                params: &[NAME, SECONDS],
            },
            put_out,
        );
        app.publish_command(
            CommandDescriptor {
                id: CommandId::new("fire", "set"),
                summary: "turn the room's fires of a name up or down",
                params: &[NAME, LEVEL, SECONDS],
            },
            set,
        );
        app.publish_command(
            CommandDescriptor {
                id: CommandId::new("fire", "flare"),
                summary: "make the room's fires of a name leap, then settle at the level they had",
                params: &[NAME, PEAK, SECONDS],
            },
            flare,
        );
        app.publish_command(
            CommandDescriptor {
                id: CommandId::new("fire", "look"),
                summary: "change the colour and shape of the room's fires of a name",
                params: &[NAME, LOOK],
            },
            look,
        );
        app.publish_room_condition(
            ConditionDescriptor {
                id: ConditionId::new("fire", "is_lit"),
                summary: "true while a fire of the name burns, or is catching, in the room",
                params: &[NAME],
            },
            is_lit_anywhere,
            is_lit_in,
        );
        let sim = app.sim_schedule();
        app.add_systems(
            sim,
            ambition_platformer2d_world::rooms::fires::advance_room_fires
                .in_set(GameplaySimulationRoot)
                .after(Platformer2dSimulationPhase::CoreSimulation),
        );
    }
}

/// The ignition looks that govern a room of `definition`.
fn looks_of<'w>(world: &'w World, definition: &LiveRoomDefinition) -> Option<&'w IgnitionLooks> {
    world
        .get_resource::<DeclaredRules<IgnitionLooks>>()?
        .governing(ActiveRoom::live(definition.spec().metadata.mode.as_deref()))
}

/// The level that the content gives the fires named `name` before a scene
/// changes them. `None`: no prop of that name burns.
fn authored_level(world: &World, definition: &LiveRoomDefinition, name: &str) -> Option<f32> {
    let looks = looks_of(world, definition)?;
    definition
        .spec()
        .props
        .iter()
        .filter(|prop| prop.name == name)
        .filter_map(|prop| looks.prop_binding(&prop.id, &prop.kind))
        .find(|binding| binding.intensity > 0.0)
        .map(|binding| if binding.unlit { 0.0 } else { 1.0 })
}

fn change(
    world: &mut World,
    context: &CommandContext,
    name: &str,
    change: impl FnOnce(&mut RoomFire),
) -> CommandOutcome {
    let Some(room) = context.room else {
        return CommandOutcome::refused("a fire burns in a room; this was asked in none");
    };
    let root = world
        .query_filtered::<(Entity, &LiveRoomInstance, &LiveRoomDefinition), With<RoomInstanceRoot>>()
        .iter(world)
        .find(|(_, live, _)| **live == room)
        .map(|(root, _, definition)| (root, definition.clone()));
    let Some((root, definition)) = root else {
        return CommandOutcome::refused("the asking room is no longer live");
    };
    let Some(authored) = authored_level(world, &definition, name) else {
        return CommandOutcome::refused(format!("the room has no prop named `{name}` that burns"));
    };
    let mut entity = world.entity_mut(root);
    let mut fires = entity.entry::<RoomFires>().or_default().into_mut();
    change(fires.fire_mut(name, authored));
    CommandOutcome::Done
}

fn number(arg: &AuthoredArg) -> Option<f32> {
    arg.as_number().map(|n| n as f32).filter(|n| n.is_finite())
}

fn level(arg: &AuthoredArg) -> Option<f32> {
    number(arg).filter(|level| (0.0..=MAX_FIRE_LEVEL).contains(level))
}

fn light(world: &mut World, args: &[AuthoredArg], context: &CommandContext) -> CommandOutcome {
    let (Some(name), Some(seconds)) = (args[0].as_name(), number(&args[1])) else {
        return CommandOutcome::refused("`fire.light` takes a name and finite seconds");
    };
    change(world, context, name, |fire| fire.set(1.0, seconds))
}

fn put_out(world: &mut World, args: &[AuthoredArg], context: &CommandContext) -> CommandOutcome {
    let (Some(name), Some(seconds)) = (args[0].as_name(), number(&args[1])) else {
        return CommandOutcome::refused("`fire.put_out` takes a name and finite seconds");
    };
    change(world, context, name, |fire| fire.set(0.0, seconds))
}

fn set(world: &mut World, args: &[AuthoredArg], context: &CommandContext) -> CommandOutcome {
    let (Some(name), Some(level), Some(seconds)) = (args[0].as_name(), level(&args[1]), number(&args[2])) else {
        return CommandOutcome::refused("`fire.set` takes a name, a level from 0 to 2 and finite seconds");
    };
    change(world, context, name, |fire| fire.set(level, seconds))
}

fn flare(world: &mut World, args: &[AuthoredArg], context: &CommandContext) -> CommandOutcome {
    let (Some(name), Some(peak), Some(seconds)) = (args[0].as_name(), level(&args[1]), number(&args[2])) else {
        return CommandOutcome::refused("`fire.flare` takes a name, a level from 0 to 2 and finite seconds");
    };
    change(world, context, name, |fire| fire.flare(peak, seconds))
}

fn look(world: &mut World, args: &[AuthoredArg], context: &CommandContext) -> CommandOutcome {
    let (Some(name), Some(look)) = (args[0].as_name(), args[1].as_name()) else {
        return CommandOutcome::refused("`fire.look` takes a name and an ignition look");
    };
    let known = look == AUTHORED
        || world
            .query_filtered::<(&LiveRoomInstance, &LiveRoomDefinition), With<RoomInstanceRoot>>()
            .iter(world)
            .find(|(live, _)| Some(**live) == context.room)
            .and_then(|(_, definition)| looks_of(world, definition))
            .is_some_and(|looks| looks.resolve(Some(look)).is_some());
    if !known {
        return CommandOutcome::refused(format!("there is no ignition look `{look}`"));
    }
    change(world, context, name, |fire| fire.look = (look != AUTHORED).then(|| look.to_owned()))
}

fn is_lit_anywhere(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    lit(world, None, args)
}

fn is_lit_in(world: &World, room: LiveRoomInstance, args: &[AuthoredArg]) -> ConditionOutcome {
    lit(world, Some(room), args)
}

/// Whether a fire of the name burns in `room`, or in a live room that has one.
fn lit(world: &World, room: Option<LiveRoomInstance>, args: &[AuthoredArg]) -> ConditionOutcome {
    let Some(name) = args[0].as_name() else {
        return ConditionOutcome::unanswerable("`name` must be a name");
    };
    let Some(mut rooms) = world
        .try_query_filtered::<(&LiveRoomInstance, &LiveRoomDefinition, Option<&RoomFires>), With<RoomInstanceRoot>>()
    else {
        return ConditionOutcome::unanswerable("no room is live");
    };
    let mut burning = rooms
        .iter(world)
        .filter(|(live, _, _)| room.is_none_or(|room| **live == room))
        .filter_map(|(_, definition, fires)| {
            let authored = authored_level(world, definition, name)?;
            Some(fires.and_then(|fires| fires.get(name)).map_or(authored > 0.0, RoomFire::lit))
        })
        .peekable();
    if burning.peek().is_none() {
        return ConditionOutcome::unanswerable(format!("no live room has a prop named `{name}` that burns"));
    }
    ConditionOutcome::from_bool(burning.any(|lit| lit), || WhyNot::new("fire.is_lit", name, "it is out"))
}
