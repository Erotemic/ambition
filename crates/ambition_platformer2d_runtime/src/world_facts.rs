//! Authored-logic domain for durable world flags, sounds and the day clock.
//!
//! Conditions read flags from `AmbitionGameSaveData`; commands request flag
//! writes through `SetFlagsRequested`. The provider publishes both halves without
//! adding central enums/match arms. It lives here because resolving a flag spans
//! persistence and combat-owned write vocabulary without adding a new dependency
//! edge between those crates.

use ambition_authored_logic::{
    AuthoredArg, CommandDescriptor, CommandId, CommandOutcome, ConditionDescriptor, ConditionId,
    ConditionOutcome, ParamKind, ParamSpec,
};
use bevy::prelude::{Resource, World};

/// The domain segment every condition in this file is published under.
pub const DOMAIN: &str = "world";

const FLAG: ParamSpec = ParamSpec {
    name: "flag",
    kind: ParamKind::Name,
    summary: "the world-fact flag id, as the save layer spells it",
};

/// `world.flag_set(flag)` — has this world fact been recorded?
pub fn flag_set_descriptor() -> ConditionDescriptor {
    ConditionDescriptor {
        id: ConditionId::new(DOMAIN, "flag_set"),
        summary: "true once the named world-fact flag has been set in the save",
        params: &[FLAG],
    }
}

/// `world.flag_set` — see [`flag_set_descriptor`].
///
/// an absent flag is `NotSatisfied`, not `Unanswerable`, and that asymmetry
/// with the custody condition is deliberate. A flag namespace is open by
/// construction — "has this happened yet" is a meaningful question about a fact
/// nobody has recorded, and answering *unanswerable* would make every gate
/// unopenable until something set its flag once. What IS unanswerable is having
/// no save layer at all, because then the question has no subject.
pub fn flag_set(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    let Some(flag) = args[0].as_name() else {
        return ConditionOutcome::unanswerable("`flag` must be a name");
    };
    let Some(save) = world.get_resource::<ambition_persistence::save::AmbitionGameSave>() else {
        return ConditionOutcome::unanswerable(
            "no save layer is installed in this composition, so no world facts exist",
        );
    };
    ConditionOutcome::from_bool(save.data().flag(flag), || {
        ambition_authored_logic::WhyNot::new(
            "world.flag_set",
            flag,
            "the save has no such flag set",
        )
    })
}

const SWITCH: ParamSpec = ParamSpec {
    name: "switch",
    kind: ParamKind::Name,
    summary: "the latched switch id, as the save layer and the authored level spell it",
};

/// `world.switch_on(switch)` — is this world MECHANISM latched on?
///
/// The world-mechanism gate family, and the distinction from `flag_set` is what
/// the family IS rather than where the bit lives. A flag is a story fact
/// something recorded about the player; a switch is a mechanism's own state,
/// flipped by the world doing what the world does. They share
/// `AmbitionGameSaveData` because both are durable, and they are two questions
/// because a route gated on "the arena has been cleared" and a route gated on
/// "you have been told about the survey" are different design.
///
/// ⭐ THE INPUT IS ALREADY FLOWING, which is why this is publishable rather than
/// dormant: completing a wave encounter latches every switch linked to it
/// (`ambition_encounter_features/src/systems.rs:496`, all of them and not the
/// first), and the ids are authored alongside the encounter.
pub fn switch_on_descriptor() -> ConditionDescriptor {
    ConditionDescriptor {
        id: ConditionId::new(DOMAIN, "switch_on"),
        summary: "true while the named world mechanism is latched on in the save",
        params: &[SWITCH],
    }
}

/// `world.switch_on` — see [`switch_on_descriptor`].
///
/// ⚠ AN UNRECORDED SWITCH IS `NotSatisfied`, and here that is not the same
/// concession `flag_set` makes. A latched switch that nothing has flipped IS
/// off — `set_switch(id, false)` and "no row" describe the same mechanism state,
/// so `false` is the true answer rather than the tolerable one. What both share
/// is that a MISSPELT id is indistinguishable from an unflipped one; that is a
/// content-validation question about authored ids, not a runtime one, and it is
/// answered the same way for both.
pub fn switch_on(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    let Some(switch) = args[0].as_name() else {
        return ConditionOutcome::unanswerable("`switch` must be a name");
    };
    let Some(save) = world.get_resource::<ambition_persistence::save::AmbitionGameSave>() else {
        return ConditionOutcome::unanswerable(
            "no save layer is installed in this composition, so no mechanism state exists",
        );
    };
    ConditionOutcome::from_bool(save.data().switch(switch), || {
        ambition_authored_logic::WhyNot::new(
            "world.switch_on",
            switch,
            "the mechanism is not latched on",
        )
    })
}

const ON: ParamSpec = ParamSpec {
    name: "on",
    kind: ParamKind::Truth,
    summary: "true to record the fact, false to unrecord it",
};

/// `world.set_flag(flag, on)` — record (or unrecord) a world fact.
///
/// the mirror of `world.flag_set`, and the asymmetry between the two names
/// is what named this as the command half's first customer. The question was
/// published and had consumers; the verb did not exist, so every authored way to
/// flip a flag was its own hand-written binding.
///
/// TWO parameters where the condition has one, and the second is the reason
/// this is one command rather than two. The Yarn vocabulary it replaces had
/// `set_flag` and `clear_flag` as separate hand-written systems differing by a
/// bool; a verb whose object is *"which fact, to what"* says that once.
pub fn set_flag_descriptor() -> CommandDescriptor {
    CommandDescriptor {
        id: CommandId::new(DOMAIN, "set_flag"),
        summary: "record or unrecord the named world-fact flag in the save",
        params: &[FLAG, ON],
    }
}

/// `world.set_flag` — see [`set_flag_descriptor`].
///
/// it writes the domain's OWN typed request rather than the save, and
/// that is the rollback argument in one line. `SetFlagsRequested` already exists,
/// is already cleared on rollback, and is already applied by `apply_flag_effects`
/// in `GameplayEffects` — which the authored-command set is ordered before. So
/// this command introduces no new kind of write, mutates nothing the snapshot
/// does not already cover, and keeps the quest-advance mirror that the effect
/// bus does on every flag write.
///
/// reaching for `AmbitionGameSave` here would have been shorter and wrong.
/// It would skip the quest mirror, and it would put an authored verb's effect on
/// a different road than the same effect takes from a chest, a pickup or an
/// interaction — which is the second-authority shape this contract exists to
/// remove.
pub fn set_flag(world: &mut World, args: &[AuthoredArg], context: &ambition_authored_logic::CommandContext) -> CommandOutcome {
    let room = context.room;
    let Some(flag) = args[0].as_name() else {
        return CommandOutcome::refused("`flag` must be a name");
    };
    let AuthoredArg::Truth(on) = args[1] else {
        return CommandOutcome::refused("`on` must be a truth");
    };
    if !world.contains_resource::<
        bevy::ecs::message::Messages<ambition_combat::events::SetFlagsRequested>,
    >() {
        return CommandOutcome::refused(
            "no world-fact channel is installed in this composition, so nothing \
             would ever apply the fact",
        );
    }
    // Asked in a room (a switch, a room's `while_live` line): the room's write,
    // which a rewind of that room takes back (ISL-2d). Only a write that
    // changes the flag is dated, so a line asked on every tick does not log
    // one write a tick.
    let changes = world
        .get_resource::<ambition_persistence::save::AmbitionGameSave>()
        .is_none_or(|save| save.data().flag(flag) != on);
    let written = room
        .filter(|_| changes)
        .zip(world.get_resource::<ambition_time::SimTick>().map(|tick| tick.0))
        .map(|(room, tick)| ambition_platformer2d_shared_tangle::lifecycle::RoomWrite { room, tick });
    world.write_message(ambition_combat::events::SetFlagsRequested {
        changes: vec![(flag.to_string(), on)],
        reply: context.reply.clone(),
        written,
    });
    CommandOutcome::Queued
}

const CUE: ParamSpec = ParamSpec {
    name: "cue",
    kind: ParamKind::Name,
    summary: "the sound cue id, as the sound bank spells it",
};

/// `world.sound(cue)`: play a sound cue in the asking room.
pub fn sound_descriptor() -> CommandDescriptor {
    CommandDescriptor {
        id: CommandId::new(DOMAIN, "sound"),
        summary: "play the named sound cue in the asking room",
        params: &[CUE],
    }
}

/// `world.sound`: the command form of a cutscene's `Sound` beat, so a room
/// story, a Yarn line or a scene's `Command` beat can sound a cue without
/// holding the room. Only the listeners of the asking room hear it. A
/// composition with no sound channel plays nothing; the line is not wrong.
pub fn sound(world: &mut World, args: &[AuthoredArg], context: &ambition_authored_logic::CommandContext) -> CommandOutcome {
    let Some(cue) = args[0].as_name() else {
        return CommandOutcome::refused("`cue` must be a name");
    };
    let mut state: bevy::ecs::system::SystemState<Option<ambition_sfx::SfxWriter>> = bevy::ecs::system::SystemState::new(world);
    if let Ok(Some(mut sfx)) = state.get_mut(world) {
        sfx.in_space(context.room.map(|room| ambition_sfx::SfxSpace(room.ordinal())))
            .write(ambition_sfx::SfxMessage::Play { id: ambition_sfx::SfxId::new(cue), emitter: ambition_sfx::SfxEmitter::Global });
    }
    CommandOutcome::Done
}

const PHASE: ParamSpec = ParamSpec {
    name: "phase",
    kind: ParamKind::Name,
    summary: "the day phase to go on to: morning, day, evening or night",
};

/// The jumps that rooms made in the shared day clock, in sim seconds.
///
/// A room that rewinds alone puts the clock back to its save, and its replay
/// runs its own jumps again. A jump that another room made in those ticks is
/// not run again, so the replay takes it from here on its tick.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct ClockJumpsInRooms(Vec<(ambition_platformer2d_shared_tangle::lifecycle::RoomWrite, f32)>);

impl ClockJumpsInRooms {
    pub fn checksum(&self) -> u64 {
        use ambition_platformer2d_core::snapshot::{checksum_bytes, put_u64};
        let mut bytes = Vec::new();
        for (written, seconds) in &self.0 {
            put_u64(&mut bytes, u64::from(written.room.ordinal()));
            put_u64(&mut bytes, written.tick);
            put_u64(&mut bytes, u64::from(seconds.to_bits()));
        }
        checksum_bytes(&bytes)
    }

    /// `room` rewinds to `saved_at`: its replay jumps again.
    pub fn retract_room(world: &mut World, room: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance, saved_at: u64) {
        if let Some(mut jumps) = world.get_resource_mut::<Self>() {
            jumps.0.retain(|(written, _)| !written.retracted_by(room, saved_at));
        }
    }

    /// Before the replayed tick `tick`: the clock takes what the other rooms
    /// jumped on it.
    pub fn present_for_replay(world: &mut World, tick: Option<u64>) {
        let (Some(tick), Some(replay)) =
            (tick, world.get_resource::<ambition_platformer2d_shared_tangle::lifecycle::RoomReplay>().cloned())
        else {
            return;
        };
        let seconds: f32 = world.get_resource::<Self>().map_or(0.0, |jumps| {
            jumps.0.iter().filter(|(written, _)| written.tick == tick && !replay.allows(Some(written.room))).map(|(_, seconds)| seconds).sum()
        });
        let Some(cycle) = world.get_resource::<ambition_time::DayCycle>().copied().filter(|_| seconds > 0.0) else { return };
        let clock = waited(*world.resource::<ambition_time::DayClock>(), &cycle, seconds / cycle.day_length_s.max(f32::EPSILON) * 24.0);
        world.insert_resource(clock);
    }
}

/// Put the day clock at `next`, a jump that `room` makes on this tick.
pub(crate) fn jump_clock(
    world: &mut World,
    room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
    next: ambition_time::DayClock,
    cycle: &ambition_time::DayCycle,
) {
    let was = *world.resource::<ambition_time::DayClock>();
    world.insert_resource(next);
    let skipped = ((f64::from(next.day) - f64::from(was.day.max(1))) * f64::from(cycle.day_length_s)
        + f64::from(next.seconds) - f64::from(was.seconds)) as f32;
    let hour_s = cycle.day_length_s / 24.0;
    if hour_s > 0.0 && skipped >= hour_s {
        // The hour before the one that the clock comes to.
        let mut last_hour = next;
        last_hour.seconds -= hour_s;
        if last_hour.seconds < 0.0 {
            last_hour.seconds += cycle.day_length_s;
            last_hour.day = last_hour.day.saturating_sub(1).max(1);
        }
        crate::journey_dormancy::travel_through_a_jump(world, skipped, last_hour);
    }
    let tick = world.get_resource::<ambition_time::SimTick>().map(|tick| tick.0);
    let written = room.zip(tick).filter(|_| world.contains_resource::<ambition_platformer2d_shared_tangle::lifecycle::SimulationIslands>());
    if let (Some((room, tick)), Some(mut jumps)) = (written, world.get_resource_mut::<ClockJumpsInRooms>()) {
        let days = f64::from(next.day) - f64::from(was.day.max(1));
        let seconds = days * f64::from(cycle.day_length_s) + f64::from(next.seconds) - f64::from(was.seconds);
        jumps.0.retain(|(written, _)| !written.beyond_the_horizon(tick));
        jumps.0.push((ambition_platformer2d_shared_tangle::lifecycle::RoomWrite { room, tick }, seconds as f32));
    }
}

/// `world.advance_clock(phase)`: go on to the next start of a day phase.
pub fn advance_clock_descriptor() -> CommandDescriptor {
    CommandDescriptor {
        id: CommandId::new(DOMAIN, "advance_clock"),
        summary: "advance the day clock to the next start of the named day phase",
        params: &[PHASE],
    }
}

/// `world.advance_clock`: a story's jump in time (night falls, the next
/// morning comes). The clock goes forward to the phase's start hour today, or
/// tomorrow when that hour has passed; it never goes back. A composition with
/// no day cycle refuses it.
pub fn advance_clock(world: &mut World, args: &[AuthoredArg], context: &ambition_authored_logic::CommandContext) -> CommandOutcome {
    use ambition_time::{DayClock, DayCycle, DayPhase};
    let Some(cycle) = world.get_resource::<DayCycle>().copied() else {
        return CommandOutcome::refused("the world has no day cycle");
    };
    let Some(phase) = args[0].as_name().and_then(DayPhase::from_key) else {
        return CommandOutcome::refused("`phase` must be morning, day, evening or night");
    };
    let hour = match phase {
        DayPhase::Morning => cycle.morning_at,
        DayPhase::Day => cycle.day_at,
        DayPhase::Evening => cycle.evening_at,
        DayPhase::Night => cycle.night_at,
    };
    let clock = world.resource::<DayClock>();
    let mut next = DayClock::at_hour(&cycle, hour);
    next.day = clock.day.max(1);
    if clock.seconds > next.seconds {
        next.day = next.day.saturating_add(1);
    }
    jump_clock(world, context.room, next, &cycle);
    CommandOutcome::Done
}

const HOURS: ParamSpec = ParamSpec {
    name: "hours",
    kind: ParamKind::Number,
    summary: "how many hours to pass, more than 0 and at most 72",
};

/// `world.wait(hours)`: pass a stated number of hours, as a deliberate rest
/// or wait does. Fast charging at a station does not call it, so a fast
/// charge never moves story time.
pub fn wait_descriptor() -> CommandDescriptor {
    CommandDescriptor {
        id: CommandId::new(DOMAIN, "wait"),
        summary: "advance the day clock by the stated number of hours",
        params: &[HOURS],
    }
}

/// `world.wait`: the clock goes forward by `hours` (and past midnight into
/// the next day). It never goes back. A composition with no day cycle
/// refuses it.
pub fn wait(world: &mut World, args: &[AuthoredArg], context: &ambition_authored_logic::CommandContext) -> CommandOutcome {
    use ambition_time::{DayClock, DayCycle};
    let Some(cycle) = world.get_resource::<DayCycle>().copied() else {
        return CommandOutcome::refused("the world has no day cycle");
    };
    let Some(hours) = args[0].as_number().filter(|hours| *hours > 0.0 && *hours <= 72.0) else {
        return CommandOutcome::refused("`hours` must be more than 0 and at most 72");
    };
    let mut clock = *world.resource::<DayClock>();
    clock = waited(clock, &cycle, hours as f32);
    jump_clock(world, context.room, clock, &cycle);
    CommandOutcome::Done
}

const PHASE_TO_WAIT_FOR: ParamSpec = ParamSpec {
    name: "phase",
    kind: ParamKind::Name,
    summary: "the phase to wait for: morning, day, evening or night",
};

/// `world.wait_until(phase)`: pass the hours until the phase next begins, as
/// "rest until morning" does. In that phase already, it waits for the next
/// one: a rest always passes time.
pub fn wait_until_descriptor() -> CommandDescriptor {
    CommandDescriptor {
        id: CommandId::new(DOMAIN, "wait_until"),
        summary: "advance the day clock to the next start of the named phase",
        params: &[PHASE_TO_WAIT_FOR],
    }
}

/// `world.wait_until`: see [`wait_until_descriptor`].
pub fn wait_until(world: &mut World, args: &[AuthoredArg], context: &ambition_authored_logic::CommandContext) -> CommandOutcome {
    use ambition_time::{DayClock, DayCycle, DayPhase};
    let Some(phase) = args[0].as_name().and_then(DayPhase::from_key) else {
        return CommandOutcome::refused("`phase` must be morning, day, evening or night");
    };
    let Some(cycle) = world.get_resource::<DayCycle>().copied() else {
        return CommandOutcome::refused("the world has no day cycle");
    };
    let clock = *world.resource::<DayClock>();
    jump_clock(world, context.room, waited(clock, &cycle, hours_until(clock.hour(&cycle), &cycle, phase)), &cycle);
    CommandOutcome::Done
}

/// The hours from `hour` to the next start of `phase`: more than 0, at most 24.
pub fn hours_until(hour: f32, cycle: &ambition_time::DayCycle, phase: ambition_time::DayPhase) -> f32 {
    use ambition_time::DayPhase;
    let start = match phase {
        DayPhase::Morning => cycle.morning_at,
        DayPhase::Day => cycle.day_at,
        DayPhase::Evening => cycle.evening_at,
        DayPhase::Night => cycle.night_at,
    };
    let hours = (start - hour).rem_euclid(24.0);
    if hours < 1.0 / 60.0 { 24.0 } else { hours }
}

/// The hours from `hour` to the start of the phase that comes next.
pub fn hours_until_next_phase(hour: f32, cycle: &ambition_time::DayCycle) -> f32 {
    ambition_time::DayPhase::ALL
        .into_iter()
        .map(|phase| hours_until(hour, cycle, phase))
        .fold(24.0, f32::min)
}

/// Apply each [`ambition_time::ClockAdvanceRequest`] of this tick, as a jump of
/// the primary seat's room. A game with no day cycle ignores it. (sim)
///
/// While another room replays alone, that jump is not this replay's to make:
/// [`ClockJumpsInRooms::present_for_replay`] hands it over.
pub fn apply_clock_advance_requests(
    world: &mut World,
    asked: &mut bevy::ecs::system::SystemState<(
        ambition_platformer2d_core::replay_messages::ReplayMessageReader<ambition_time::ClockAdvanceRequest>,
        ambition_platformer2d_shared_tangle::body::PrimaryLiveRoom,
    )>,
) {
    use ambition_time::{ClockAdvanceRequest, DayClock, DayCycle};
    let (requests, room) = {
        let Ok((mut reader, primary)) = asked.get_mut(world) else { return };
        (reader.read().copied().collect::<Vec<_>>(), primary.get())
    };
    let replay = world.get_resource::<ambition_platformer2d_shared_tangle::lifecycle::RoomReplay>();
    if replay.is_some_and(|replay| !replay.allows(room)) {
        return;
    }
    let Some(cycle) = world.get_resource::<DayCycle>().copied().filter(|cycle| cycle.day_length_s > 0.0) else { return };
    for request in requests {
        let clock = *world.resource::<DayClock>();
        let hours = match request {
            ClockAdvanceRequest::Hours(hours) => f32::from(hours),
            ClockAdvanceRequest::NextPhase => hours_until_next_phase(clock.hour(&cycle), &cycle),
        };
        jump_clock(world, room, waited(clock, &cycle, hours), &cycle);
    }
}

/// `clock` after `hours` pass under `cycle`.
pub fn waited(clock: ambition_time::DayClock, cycle: &ambition_time::DayCycle, hours: f32) -> ambition_time::DayClock {
    let length = cycle.day_length_s.max(f32::EPSILON);
    let total = clock.seconds + hours / 24.0 * length;
    let days = (total / length).floor();
    ambition_time::DayClock {
        day: clock.day.max(1).saturating_add(days as u32),
        seconds: total - days * length,
    }
}

const PHASE_NOW: ParamSpec = ParamSpec {
    name: "phase",
    kind: ParamKind::Name,
    summary: "the day phase: morning, day, evening or night",
};

/// `world.day_phase(phase)`: is it now this phase of the day? A scene that
/// waits for evening reads it, so a long rest can start that scene.
pub fn day_phase_descriptor() -> ConditionDescriptor {
    ConditionDescriptor {
        id: ConditionId::new(DOMAIN, "day_phase"),
        summary: "true while the day clock is in the named day phase",
        params: &[PHASE_NOW],
    }
}

/// `world.day_phase`: see [`day_phase_descriptor`].
pub fn day_phase(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    use ambition_time::{DayClock, DayCycle, DayPhase};
    let Some(phase) = args[0].as_name().and_then(DayPhase::from_key) else {
        return ConditionOutcome::unanswerable("`phase` must be morning, day, evening or night");
    };
    let (Some(cycle), Some(clock)) = (world.get_resource::<DayCycle>(), world.get_resource::<DayClock>()) else {
        return ConditionOutcome::unanswerable("the world has no day cycle");
    };
    ConditionOutcome::from_bool(clock.phase(cycle) == phase, || {
        ambition_authored_logic::WhyNot::new(
            "world.day_phase",
            args[0].as_name().unwrap_or_default(),
            "the day clock is in another phase",
        )
    })
}

const CLIMATE: ParamSpec = ParamSpec {
    name: "climate",
    kind: ParamKind::Name,
    summary: "the climate, as the game's `weather` table names it, such as `hobford`",
};
const WEATHER_NOW: ParamSpec = ParamSpec { name: "state", kind: ParamKind::Name, summary: "the weather: dry, rain, storm or dust (a storm also gives rain)" };

/// `world.weather(climate, state)`: is this the weather there now? A line
/// about the rain reads it.
pub fn weather_descriptor() -> ConditionDescriptor {
    ConditionDescriptor {
        id: ConditionId::new(DOMAIN, "weather"),
        summary: "true while the climate has the named weather. Use `world.set_region weather_<climate> <clear|drizzle|rain|storm|dust|after|drizzle_in|storm_in|storm_intro>` to hold it. Use `free` to release it",
        params: &[CLIMATE, WEATHER_NOW],
    }
}

/// `world.weather`: see [`weather_descriptor`].
pub fn weather(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    use ambition_time::{weather::Climates, DayClock, DayCycle};
    let (Some(climate), Some(state)) = (args[0].as_name(), args[1].as_name()) else {
        return ConditionOutcome::unanswerable("`world.weather` takes a climate and a state");
    };
    let (Some(climates), Some(cycle), Some(clock)) = (world.get_resource::<Climates>(), world.get_resource::<DayCycle>(), world.get_resource::<DayClock>()) else {
        return ConditionOutcome::unanswerable("the world has no weather");
    };
    if !climates.0.contains_key(climate) {
        return ConditionOutcome::unanswerable(format!("no climate is named `{climate}`"));
    }
    let save = world.get_resource::<ambition_persistence::save::AmbitionGameSave>();
    let flags = save.into_iter().flat_map(|save| save.data().active_flags());
    let (sky, _) = climates.sample(climate, clock, cycle, world.get_resource(), flags);
    let now = match state {
        "dry" => sky.rain < 0.05,
        "dust" => sky.dust >= 0.05,
        "rain" => sky.rain >= 0.05,
        "storm" => sky.rain >= 0.05 && sky.storm > 0.0,
        _ => return ConditionOutcome::unanswerable("`state` must be dry, rain, storm or dust"),
    };
    ConditionOutcome::from_bool(now, || ambition_authored_logic::WhyNot::new("world.weather", climate, "the climate has other weather"))
}

const ROOM: ParamSpec = ParamSpec {
    name: "room",
    kind: ParamKind::Name,
    summary: "the room the players go to",
};

const ZONE: ParamSpec = ParamSpec {
    name: "zone",
    kind: ParamKind::Name,
    summary: "the zone of that room the players arrive through, or `spawn` for its spawn point",
};

/// `world.travel_players(room, zone)`: send every body that a participant
/// drives to `room`, as if it came in through `zone`. A story knockout is
/// this command between a power-off and a wake (`DisplayPower`), with
/// `world.wait` for the time that passed; the next scene owns the recovery.
pub fn travel_players_descriptor() -> CommandDescriptor {
    CommandDescriptor {
        id: CommandId::new(DOMAIN, "travel_players"),
        summary: "send every controlled body to the named room, through the named zone",
        params: &[ROOM, ZONE],
    }
}

/// `world.travel_players`: see [`travel_players_descriptor`]. It makes one
/// room-travel request for each controlled body; the room lifecycle admits
/// or refuses each one as it does a door. A scene runs its commands after the
/// tick's admission, so the request is kept for the next one.
pub fn travel_players(world: &mut World, args: &[AuthoredArg], _: &ambition_authored_logic::CommandContext) -> CommandOutcome {
    travel_through(world, args, None)
}

fn travel_through(
    world: &mut World,
    args: &[AuthoredArg],
    source: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
) -> CommandOutcome {
    let (Some(room), Some(zone)) = (args[0].as_name(), args[1].as_name()) else {
        return CommandOutcome::refused("`room` and `zone` must be names");
    };
    send_drivers(world, room, source, |travel, body, _| {
        travel.request(body, room.to_owned(), (zone != "spawn").then(|| zone.to_owned()));
    })
}

fn checkpoint(world: &mut World, _: &[AuthoredArg], context: &ambition_authored_logic::CommandContext) -> CommandOutcome {
    use ambition_platformer2d_shared_tangle::lifecycle::{CheckpointEstablishRequested, LiveRooms};
    let seat = if context.seat.is_some() {
        context.seat
    } else if let Some(room) = context.room {
        let mut state = bevy::ecs::system::SystemState::<(
            bevy::prelude::Query<(bevy::prelude::Entity, &ambition_characters::control::DrivingParticipant)>,
            LiveRooms,
        )>::new(world);
        let Ok((drivers, live)) = state.get(world) else {
            return CommandOutcome::refused("the live rooms cannot be read");
        };
        let Some(slot) = drivers.iter().filter(|(body, _)| live.of(*body) == Some(room))
            .map(|(_, driver)| driver.0).min() else {
            return CommandOutcome::refused("no participant drives a body in this room");
        };
        Some(slot.0)
    } else {
        None
    };
    if world.write_message(CheckpointEstablishRequested { seat }).is_none() {
        return CommandOutcome::refused("this composition has no checkpoints");
    }
    CommandOutcome::Done
}

fn shift_room_descriptor() -> CommandDescriptor {
    CommandDescriptor {
        id: CommandId::new(DOMAIN, "shift_room"),
        summary: "move the participants in this room to the same scene at an offset",
        params: &[
            ROOM,
            ParamSpec { name: "dx", kind: ParamKind::Number, summary: "horizontal offset in pixels" },
            ParamSpec { name: "dy", kind: ParamKind::Number, summary: "vertical offset in pixels" },
        ],
    }
}

fn shift_room(world: &mut World, args: &[AuthoredArg], context: &ambition_authored_logic::CommandContext) -> CommandOutcome {
    let (Some(source), Some(room), Some(dx), Some(dy)) =
        (context.room, args[0].as_name(), args[1].as_number(), args[2].as_number())
    else {
        return CommandOutcome::refused("world.shift_room needs a source room, a destination and two offsets");
    };
    let offset = bevy::math::Vec2::new(dx as f32, dy as f32);
    if !offset.is_finite() {
        return CommandOutcome::refused("the room offset must be finite");
    }
    send_drivers(world, room, Some(source), |travel, body, at| {
        travel.request_at(body, room.to_owned(), at + offset);
    })
}

fn send_drivers(
    world: &mut World,
    room: &str,
    source: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
    send: impl Fn(
        &mut ambition_platformer2d_session::rooms::TravelOutcomes,
        ambition_platformer2d_shared_tangle::lifecycle::LiveBodyId,
        bevy::math::Vec2,
    ),
) -> CommandOutcome {
    if room.is_empty() {
        return CommandOutcome::refused("the destination is empty");
    }
    let mut state = bevy::ecs::system::SystemState::<(
        bevy::prelude::Query<(bevy::prelude::Entity, &ambition_characters::control::DrivingParticipant, &ambition_platformer2d_core::BodyKinematics)>,
        ambition_platformer2d_shared_tangle::lifecycle::LiveBodies,
    )>::new(world);
    let mut bodies: Vec<_> = {
        let Ok((drivers, live)) = state.get(world) else {
            return CommandOutcome::refused("the live bodies cannot be read");
        };
        drivers.iter().filter_map(|(entity, _, body)| {
            let id = live.id_of(entity)?;
            (source.is_none() || id.room == source).then_some((id, body.pos))
        }).collect()
    };
    if bodies.is_empty() {
        return CommandOutcome::refused("no participant drives a body");
    }
    let Some(mut travel) = world.get_resource_mut::<ambition_platformer2d_session::rooms::TravelOutcomes>() else {
        return CommandOutcome::refused("this composition has no room travel");
    };
    bodies.sort_by(|a, b| a.0.cmp(&b.0));
    for (body, position) in bodies {
        send(&mut travel, body, position);
    }
    CommandOutcome::Done
}

const REGION: ParamSpec = ParamSpec {
    name: "region",
    kind: ParamKind::Name,
    summary: "the region (a dimension or a part of one), such as `western`",
};

const REGION_STATE: ParamSpec = ParamSpec {
    name: "state",
    kind: ParamKind::Name,
    summary: "the region's state, such as `peace`, `invasion`, `occupied` or `liberated`",
};

/// The world flag that is set while `region` is in `state`. A placement's
/// `present_when`, a shop's and a song's conditions read it as any flag.
pub fn region_state_flag(region: &str, state: &str) -> String {
    format!("region.{region}.{state}")
}

/// `world.set_region(region, state)`: put a region in one state (story
/// mechanics SM11). The region's other state flag is cleared, so a region is
/// in one state at a time and everything that reads the region changes
/// together.
pub fn set_region_descriptor() -> CommandDescriptor {
    CommandDescriptor {
        id: CommandId::new(DOMAIN, "set_region"),
        summary: "put a region in one named state; its other state ends",
        params: &[REGION, REGION_STATE],
    }
}

/// `world.set_region`: see [`set_region_descriptor`].
pub fn set_region(world: &mut World, args: &[AuthoredArg], context: &ambition_authored_logic::CommandContext) -> CommandOutcome {
    let (Some(region), Some(state)) = (args[0].as_name(), args[1].as_name()) else {
        return CommandOutcome::refused("`world.set_region` takes a region and a state");
    };
    use ambition_platformer2d_shared_tangle::lifecycle::{hold_flag_write, HeldSaveWrites};
    let Some(save) = world.get_resource::<ambition_persistence::save::AmbitionGameSave>() else {
        return CommandOutcome::refused("no save layer is installed");
    };
    let prefix = format!("region.{region}.");
    let new = region_state_flag(region, state);
    let mut old: std::collections::BTreeSet<String> = save.data().active_flags()
        .filter(|id| id.starts_with(&prefix)).map(str::to_owned).collect();
    let already_selected = old.remove(&new);
    if let Some(held) = world.get_resource::<HeldSaveWrites>() {
        old.extend(held.held_flags().filter(|id| id.starts_with(&prefix) && *id != new).map(str::to_owned));
    }
    // A scene can request the same state on each tick. Start the
    // transition once, from the sky at the time of the change.
    if let Some(name) = region.strip_prefix("weather_").filter(|_| !already_selected) {
        use ambition_time::{weather::{Climates, WeatherChanges}, DayClock, DayCycle};
        if let (Some(climates), Some(clock), Some(cycle)) = (
            world.get_resource::<Climates>(), world.get_resource::<DayClock>(), world.get_resource::<DayCycle>(),
        ) {
            let (from, _) = climates.sample(name, clock, cycle, world.get_resource(), old.iter().map(String::as_str));
            let seconds = clock.seconds_in_all(cycle);
            world.get_resource_or_init::<WeatherChanges>().select(name, state, seconds, from);
        }
    }
    // Held where the asking room rewinds alone, as each flag of a room is.
    for (flag, on) in old.into_iter().map(|flag| (flag, false)).chain([(new, true)]) {
        if !hold_flag_write(world, context.room, &flag, on) {
            world.resource_mut::<ambition_persistence::save::AmbitionGameSave>().data_mut().set_flag(flag, on);
        }
    }
    CommandOutcome::Done
}

/// `world.region_is(region, state)`: is the region in this state now?
pub fn region_is_descriptor() -> ConditionDescriptor {
    ConditionDescriptor {
        id: ConditionId::new(DOMAIN, "region_is"),
        summary: "true while the region is in the named state",
        params: &[REGION, REGION_STATE],
    }
}

/// `world.region_is`: see [`region_is_descriptor`].
pub fn region_is(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    let (Some(region), Some(state)) = (args[0].as_name(), args[1].as_name()) else {
        return ConditionOutcome::unanswerable("`world.region_is` takes a region and a state");
    };
    let Some(save) = world.get_resource::<ambition_persistence::save::AmbitionGameSave>() else {
        return ConditionOutcome::unanswerable("no save layer is installed");
    };
    ConditionOutcome::from_bool(save.data().flag(&region_state_flag(region, state)), || {
        ambition_authored_logic::WhyNot::new("world.region_is", region, "the region is in another state")
    })
}

/// Publishes the world-fact domain's conditions and commands.
///
/// a whole plugin for two registration lines, and that is the point rather
/// than an overhead. The domain owning its own installation is what makes
/// "adding a provider edits nothing central" true: composition adds this plugin,
/// and nothing else in the engine learns that world facts exist.
///
/// one plugin for both halves rather than a `…ConditionsPlugin` and a
/// `…CommandsPlugin`. A domain is one thing; splitting its installation by
/// which contract each row uses would make composition name an internal detail
/// of this file.
pub struct WorldFactConditionsPlugin;

impl bevy::prelude::Plugin for WorldFactConditionsPlugin {
    fn build(&self, app: &mut bevy::prelude::App) {
        use ambition_authored_logic::{
            PublishCommand, PublishCondition,
        };
        app.publish_condition(flag_set_descriptor(), flag_set);
        app.publish_condition(switch_on_descriptor(), switch_on);
        crate::world_values::publish_dates(app);
        app.publish_condition(crate::world_values::value_is_descriptor(), crate::world_values::value_is);
        app.publish_condition(crate::world_values::count_at_least_descriptor(), crate::world_values::count_at_least);
        let flag_write = ambition_authored_logic::Deferred {
            outcomes: FLAGS_WRITTEN,
            // The effect bus checks the ticket before it writes.
            cancel: ambition_authored_logic::DeferredCancel::PendingTicket,
        };
        app.publish_deferred_command(set_flag_descriptor(), set_flag, flag_write);
        app.publish_deferred_command(
            CommandDescriptor {
                id: CommandId::new("room", "renew"),
                summary: "renew the room's rest records when the room is empty",
                params: &[ParamSpec { name: "room", kind: ParamKind::Name, summary: "the room id" }],
            },
            |world, args, context| {
                let Some(id) = args.first().and_then(AuthoredArg::as_name) else {
                    return CommandOutcome::refused("expected a room id");
                };
                if ambition_platformer2d_shared_tangle::lifecycle::session_world_component::<
                    ambition_platformer2d_world::rooms::RoomSet
                >(world).is_none_or(|rooms| rooms.room_index_by_id(id).is_none()) {
                    return CommandOutcome::refused(format!("unknown room {id}"));
                }
                let key = ambition_persistence::save_data::renew_room_flag(id);
                set_flag(world, &[AuthoredArg::Name(key), AuthoredArg::Truth(true)], context)
            },
            flag_write,
        );
        app.publish_command(sound_descriptor(), sound);
        app.publish_command(advance_clock_descriptor(), advance_clock);
        app.publish_command(wait_descriptor(), wait);
        app.publish_command(wait_until_descriptor(), wait_until);
        app.publish_command(travel_players_descriptor(), travel_players);
        app.publish_command(
            CommandDescriptor {
                id: CommandId::new(DOMAIN, "travel_party"),
                summary: "take the participants in this room through the specified entrance",
                params: &[ROOM, ZONE],
            },
            |world, args, context| {
                let Some(source) = context.room else {
                    return CommandOutcome::refused("world.travel_party needs a source room");
                };
                travel_through(world, args, Some(source))
            },
        );
        app.publish_command(
            CommandDescriptor {
                id: CommandId::new(DOMAIN, "checkpoint"),
                summary: "request a checkpoint for the caller, the lowest seat in this room, or the primary seat",
                params: &[],
            },
            checkpoint,
        );
        app.publish_command(shift_room_descriptor(), shift_room);
        app.publish_command(set_region_descriptor(), set_region);
        app.publish_condition(region_is_descriptor(), region_is);
        app.publish_condition(day_phase_descriptor(), day_phase);
        app.publish_condition(weather_descriptor(), weather);
        app.publish_command(crate::trains::set_train_speed_descriptor(), crate::trains::set_train_speed);
        app.publish_command(crate::trains::change_train_descriptor(), crate::trains::change_train);
        app.publish_condition(crate::trains::train_is_empty_descriptor(), crate::trains::train_is_empty);
        app.publish_condition(crate::trains::train_stopped_descriptor(), crate::trains::train_stopped);
        app.publish_condition(crate::trains::train_stands_descriptor(), crate::trains::train_stands);
        app.publish_command(crate::trains::wait_for_train_descriptor(), crate::trains::wait_for_train);
        app.publish_command(crate::trains::ride_descriptor(), crate::trains::ride);
        app.publish_condition(crate::trains::on_platform_descriptor(), crate::trains::on_platform);
    }
}

/// What the effect bus answers a flag request it applied.
pub(crate) const FLAGS_WRITTEN: &[ambition_platformer2d_shared_tangle::action_results::ActionOutcome] =
    &[ambition_platformer2d_shared_tangle::action_results::ActionOutcome::ends("flags_written", ambition_extension_sdk::action::ActionStage::Applied, "the flags are written to the save")];

#[cfg(test)]
mod wait_tests {
    use super::*;

    #[test]
    fn a_wait_until_a_phase_lands_on_its_next_start() {
        let cycle = ambition_time::DayCycle {
            day_length_s: 1200.0,
            morning_at: 6.0,
            day_at: 9.0,
            evening_at: 18.0,
            night_at: 21.0,
            start_hour: 8.0,
        };
        assert_eq!(hours_until(22.0, &cycle, ambition_time::DayPhase::Morning), 8.0);
        assert_eq!(hours_until(5.0, &cycle, ambition_time::DayPhase::Morning), 1.0);
        assert_eq!(hours_until(6.0, &cycle, ambition_time::DayPhase::Morning), 24.0, "a rest always passes time");
    }

    /// A rest is a jump of the clock that its room made: the replay of another
    /// room makes it again.
    #[test]
    fn a_rest_until_morning_is_a_jump_of_its_room() {
        use ambition_platformer2d_shared_tangle::lifecycle::{LiveRoomInstance, SimulationIslands};
        let cycle = ambition_time::DayCycle {
            day_length_s: 1200.0, morning_at: 6.0, day_at: 9.0, evening_at: 18.0, night_at: 21.0, start_hour: 8.0,
        };
        let mut world = World::new();
        world.insert_resource(cycle);
        world.insert_resource(ambition_time::DayClock::at_hour(&cycle, 20.0));
        world.insert_resource(ambition_time::SimTick(7));
        world.init_resource::<SimulationIslands>();
        world.init_resource::<ClockJumpsInRooms>();
        let context = ambition_authored_logic::CommandContext { room: Some(LiveRoomInstance::ACTIVATION), ..Default::default() };
        assert_eq!(wait_until(&mut world, &[AuthoredArg::Name("morning".into())], &context), CommandOutcome::Done);
        let [(written, seconds)] = world.resource::<ClockJumpsInRooms>().0[..] else { panic!("one jump") };
        assert_eq!((written.room, written.tick), (LiveRoomInstance::ACTIVATION, 7));
        assert!((seconds - 500.0).abs() < 0.1, "ten hours of a 1200 s day, not {seconds}");
    }

    #[test]
    fn the_next_phase_is_the_one_after_this_one_also_at_its_start_and_past_midnight() {
        let cycle = ambition_time::DayCycle {
            day_length_s: 1200.0, morning_at: 6.0, day_at: 9.0, evening_at: 18.0, night_at: 21.0, start_hour: 8.0,
        };
        assert_eq!(hours_until_next_phase(8.0, &cycle), 1.0, "morning to day");
        assert_eq!(hours_until_next_phase(18.0, &cycle), 3.0, "from the start of evening to night");
        assert_eq!(hours_until_next_phase(22.0, &cycle), 8.0, "night to tomorrow's morning");
    }

    #[test]
    fn a_wait_goes_forward_and_into_the_next_day() {
        let cycle = ambition_time::DayCycle {
            day_length_s: 1200.0,
            morning_at: 6.0,
            day_at: 9.0,
            evening_at: 18.0,
            night_at: 21.0,
            start_hour: 8.0,
        };
        let evening = ambition_time::DayClock::at_hour(&cycle, 20.0);
        let later = waited(evening, &cycle, 6.0);
        assert_eq!(later.day, 2, "six hours after 20:00 is the next day");
        assert!((later.hour(&cycle) - 2.0).abs() < 1e-3, "at 02:00, not {}", later.hour(&cycle));
        let same = waited(evening, &cycle, 1.0);
        assert_eq!(same.day, 1);
    }
}
