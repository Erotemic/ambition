//! A ride starts at the fighter or approaches from the edge of the room.
//! The mount system controls boarding, steering and the time limit.
//! A jump, dodge, launch, knockout or loss of the mount ends the ride.
//! The empty mount leaves through the top or the nearest side of the room.
//! Use simulation time for removal. Peers can have different camera views.

use ambition_combat_port::{BodyPort, Verb};
use ambition_combat_port::{
    DismissPort, Dismiss, DismountPort, Dismount, DismountWhy, MoveEffect,
    MoveEffectPort, HoldCourse, HoldCoursePort, HoldStatus, HoldStatusPort, Boarding, RidePort, RideView,
    StatusTickPort, SummonRide, SummonRidePort,
};
use ambition_extension_sdk::{native_module,
    phases::TECHNIQUE_EXECUTION, record, EntryDescriptor, Fault, Invocation,
    Limits, ModuleDescriptor, Port, PortKey, SchemaKey, TriggerBinding,
};

/// The effect key a move authors for a summoned ride. The Smash crate
/// installs this module for its catalog's key (`install_module_technique`).
pub const SUMMON_RIDE: &str = "smash.summon_ride";

/// The status a fighter holds from her summon until she is off the shark.
pub const RIDING: &str = "smash.riding";

/// The status a summoned shark holds from birth.
const ASCENDING: &str = "smash.ascending_ride";
pub const SUMMONED: &str = "smash.summoned_ride";

/// The entry that ticks a riding fighter.
pub const RIDER_TICK: &str = "smash.rider_tick";

/// The entry that ticks a summoned shark.
pub const MOUNT_TICK: &str = "smash.mount_tick";

/// The summoned shark's id: one for every shark this move makes. It is also
/// a save key; a summon declines persisted liveness, which keeps a shared id
/// safe.
pub const SHARK_ID: &str = "smash_ride_shark";

/// How fast a riderless shark leaves, world px per second.
pub const DEPART_SPEED: f32 = 1400.0;

/// How long it flies before it is dismissed. Generous: it only has to
/// outlast the time the body takes to leave view.
pub const DEPART_SECONDS: f32 = 2.0;

record! {
    /// A summoned shark's way out.
    pub struct Departure = SchemaKey::new(crate::PROVIDER, "shark.departure", 1);
    /// Whether it has set off.
    1 leaving: bool,
    /// World seconds before it is dismissed.
    2 remaining_s: f32,
}

pub fn module() -> ModuleDescriptor {
    let entry = |key: &'static str, trigger, selector: &'static str, reads, writes, requests: Vec<PortKey>, run| {
        EntryDescriptor {
            reads,
            writes,
            limits: Limits { max_requests: requests.len() as u32 },
            requests,
            ..EntryDescriptor::new(
                key,
                TECHNIQUE_EXECUTION,
                TriggerBinding { port: trigger, selector: selector.into() },
                run,
            )
        }
    };
    ModuleDescriptor {
        schemas: vec![Departure::schema()],
        entries: vec![
            entry(
                SUMMON_RIDE,
                MoveEffectPort::KEY,
                SUMMON_RIDE,
                Vec::new(),
                Vec::new(),
                vec![SummonRidePort::KEY, HoldStatusPort::KEY],
                summon,
            ),
            entry(
                RIDER_TICK,
                StatusTickPort::KEY,
                RIDING,
                vec![RidePort::KEY, BodyPort::KEY],
                Vec::new(),
                vec![DismountPort::KEY, HoldStatusPort::KEY],
                rider_tick,
            ),
            entry(
                MOUNT_TICK,
                StatusTickPort::KEY,
                SUMMONED,
                vec![RidePort::KEY, BodyPort::KEY],
                vec![Departure::KEY],
                vec![HoldCoursePort::KEY, DismissPort::KEY],
                mount_tick,
            ),
            entry(
                "smash.ascending_tick",
                StatusTickPort::KEY,
                ASCENDING,
                vec![RidePort::KEY, BodyPort::KEY],
                vec![Departure::KEY],
                vec![HoldCoursePort::KEY, DismissPort::KEY],
                |inv| tick_departure(inv, true),
            ),
        ],
        ..native_module!(crate::PROVIDER, "shark")
    }
}

/// The ride a press summons. Every value is the move's, which admission
/// checked, so a missing one is a fault.
pub fn ride_of(special: &MoveEffect) -> Result<SummonRide, Fault> {
    let number = |path: &'static str| special.need(path);
    let character_id = special.text("character_id").ok_or(Fault::Module("character_id".into()))?;
    let entry_speed = special.number("entry_speed").filter(|v| *v > 0.0);
    Ok(SummonRide {
        label: if entry_speed.is_some() { SHARK_ID.into() } else { format!("smash_ride_{character_id}").into() },
        character_id: character_id.into(),
        half_size: [number("half_extents[0]")?, number("half_extents[1]")?],
        health: Some(number("health")? as u32),
        // Nobody's side is not harmless: a neutral body that kept the
        // character's contact hazard would burn whoever it flew through.
        keeps_contact_damage: false,
        seconds: number("seconds")?,
        board_within: number("board_radius")?,
        board_deadline_s: number("board_deadline_s")?,
        entry_speed,
        // A local ground vehicle keeps its own motor after dismount.
        holds: if special.flag("depart_up").unwrap_or(false) {
            ASCENDING.into()
        } else if entry_speed.is_some() {
            SUMMONED.into()
        } else {
            String::new()
        },
        reply: None,
    })
}

/// What one tick of a riding fighter does.
#[derive(Debug, PartialEq)]
pub enum RiderTick {
    /// Nothing: she rides, or waits for her shark.
    Stay,
    /// She leaves the saddle.
    Leave(DismountWhy),
    /// She rides nothing and nothing is coming: the status ends.
    Done,
}

/// A tick of a fighter who summoned a ride. A shark that died comes first:
/// whatever else happened, she rides nothing.
pub fn rider_tick_of(ride: RideView, bail: bool, tumbling: bool, in_play: bool) -> RiderTick {
    match ride.rides {
        Boarding::None => RiderTick::Done,
        Boarding::Awaiting => RiderTick::Stay,
        Boarding::Aboard if !ride.mount_alive => RiderTick::Leave(DismountWhy::MountLost),
        Boarding::Aboard if tumbling => RiderTick::Leave(DismountWhy::Launched),
        Boarding::Aboard if !in_play => RiderTick::Leave(DismountWhy::LeftPlay),
        Boarding::Aboard if bail => RiderTick::Leave(DismountWhy::Bailed),
        Boarding::Aboard => RiderTick::Stay,
    }
}

/// What one tick of a summoned shark does.
#[derive(Debug, PartialEq)]
pub enum MountTick {
    /// Somebody rides it or is coming.
    Wait,
    /// It sets off at this velocity.
    Leave { velocity: [f32; 2], departure: Departure },
    /// It flies on.
    Fly(Departure),
    /// Its departure is over: it is dismissed.
    Gone,
}

/// A tick of a summoned shark at `x`, in a room `room_width` wide.
pub fn mount_tick_of(departure: &Departure, saddle: RideView, x: f32, room_width: Option<f32>, dt: f32) -> MountTick {
    if departure.leaving {
        let remaining_s = departure.remaining_s - dt;
        return if remaining_s <= 0.0 { MountTick::Gone } else { MountTick::Fly(Departure { remaining_s, ..*departure }) };
    }
    if saddle.ridden || saddle.saddle_waits {
        return MountTick::Wait;
    }
    // Horizontal, toward the nearer side. On the centre line, and in no room,
    // right: a shark with no direction would hover until its clock ran out.
    let side = if room_width.is_some_and(|width| x < width / 2.0) { -1.0 } else { 1.0 };
    MountTick::Leave {
        velocity: [side * DEPART_SPEED, 0.0],
        departure: Departure { leaving: true, remaining_s: DEPART_SECONDS },
    }
}

/// Summon her ride, and hold the status that ends it.
fn summon(inv: &mut Invocation<'_>) -> Result<(), Fault> {
    let special = inv.trigger::<MoveEffectPort>()?.clone();
    let ride = ride_of(&special)?;
    inv.submit::<SummonRidePort>(ride)?;
    inv.submit::<HoldStatusPort>(HoldStatus { kind: RIDING.into(), held: true })
}

/// Take a riding fighter off when the genre says so.
fn rider_tick(inv: &mut Invocation<'_>) -> Result<(), Fault> {
    let ride = *inv.observe::<RidePort>()?;
    let Some(body) = inv.observe::<BodyPort>()? else { return Ok(()) };
    let bail = body.pressed.iter().any(|v| matches!(v, Verb::Jump | Verb::Burst));
    match rider_tick_of(ride, bail, body.tumbling, body.in_play) {
        RiderTick::Stay => Ok(()),
        RiderTick::Leave(why) => inv.submit::<DismountPort>(Dismount { why }),
        RiderTick::Done => inv.submit::<HoldStatusPort>(HoldStatus { kind: RIDING.into(), held: false }),
    }
}

/// Send an empty mount away and remove it after the departure interval.
fn mount_tick(inv: &mut Invocation<'_>) -> Result<(), Fault> {
    tick_departure(inv, false)
}

fn tick_departure(inv: &mut Invocation<'_>, ascend: bool) -> Result<(), Fault> {
    let x = inv.trigger::<StatusTickPort>()?.position[0];
    let saddle = *inv.observe::<RidePort>()?;
    let room_width = inv.observe::<BodyPort>()?.as_ref().and_then(|b|b.room).map(|[width, _]| width);
    match mount_tick_of(&Departure::load(inv)?, saddle, x, room_width, inv.dt()) {
        MountTick::Wait => Ok(()),
        MountTick::Leave { velocity, departure } => {
            let velocity = if ascend { [0.0, -DEPART_SPEED] } else { velocity };
            departure.store(inv)?;
            inv.submit::<HoldCoursePort>(HoldCourse { velocity: Some(velocity) })
        }
        MountTick::Fly(departure) => departure.store(inv),
        MountTick::Gone => inv.submit::<DismissPort>(Dismiss),
    }
}

#[cfg(test)]
mod tests {
    fn view(rides: Boarding, mount_alive: bool) -> RideView {
        RideView { rides, mount_alive, ridden:false, saddle_waits:false }
    }
    use super::*;
    use ambition_combat_port::SpecialParam;

    fn special() -> MoveEffect {
        let params = [
            ("half_extents[0]", 48.0),
            ("half_extents[1]", 22.0),
            ("seconds", 5.0),
            ("health", 40.0),
            ("board_radius", 200.0),
            ("board_deadline_s", 1.0),
            ("entry_speed", 2400.0),
        ]
        .into_iter()
        .map(|(path, n)| (path.to_string(), SpecialParam::Number(n)))
        .chain(std::iter::once(("character_id".to_string(), SpecialParam::Text("npc_burning_flying_shark".into()))))
        .collect();
        MoveEffect { position: [100.0, 200.0], facing: 1.0, params, ..Default::default() }
    }

    /// The move's character, size, health, lease and boarding go into the
    /// summon, which holds the shark's status from birth and keeps no
    /// contact hazard.
    #[test]
    fn a_press_summons_the_moves_ride() {
        assert_eq!(
            ride_of(&special()).unwrap(),
            SummonRide {
                label: SHARK_ID.into(),
                character_id: "npc_burning_flying_shark".into(),
                half_size: [48.0, 22.0],
                health: Some(40),
                keeps_contact_damage: false,
                seconds: 5.0,
                board_within: 200.0,
                board_deadline_s: 1.0,
                entry_speed: Some(2400.0),
                holds: SUMMONED.into(),
                reply: None,
            }
        );
    }

    /// Each reason takes her off, a dead shark first; waiting for the shark
    /// keeps the status, and riding nothing ends it.
    #[test]
    fn the_genre_takes_her_off() {
        let aboard = view(Boarding::Aboard, true);
        let none = false;
        let bail = true;
        assert_eq!(rider_tick_of(aboard, none, false, true), RiderTick::Stay);
        assert_eq!(rider_tick_of(aboard, bail, false, true), RiderTick::Leave(DismountWhy::Bailed));
        assert_eq!(rider_tick_of(aboard, none, true, true), RiderTick::Leave(DismountWhy::Launched));
        assert_eq!(rider_tick_of(aboard, none, false, false), RiderTick::Leave(DismountWhy::LeftPlay));
        assert_eq!(
            rider_tick_of(view(Boarding::Aboard, false), bail, true, false),
            RiderTick::Leave(DismountWhy::MountLost)
        );
        assert_eq!(rider_tick_of(view(Boarding::Awaiting, false), bail, true, false), RiderTick::Stay);
        assert_eq!(rider_tick_of(view(Boarding::None, false), none, false, true), RiderTick::Done);
    }

    /// A shark waits while it is ridden or awaited, then leaves toward the
    /// nearer side for its departure, and is dismissed at the end.
    #[test]
    fn a_riderless_shark_leaves_toward_the_nearer_side() {
        const DT: f32 = 1.0 / 60.0;
        let home = Departure::default();
        let ridden = RideView { ridden: true, saddle_waits: false, ..view(Boarding::None, false) };
        let awaited = RideView { ridden: false, saddle_waits: true, ..view(Boarding::None, false) };
        assert_eq!(mount_tick_of(&home, ridden, 100.0, Some(640.0), DT), MountTick::Wait);
        assert_eq!(mount_tick_of(&home, awaited, 100.0, Some(640.0), DT), MountTick::Wait);
        let set_off = Departure { leaving: true, remaining_s: DEPART_SECONDS };
        let empty = view(Boarding::None, false);
        assert_eq!(
            mount_tick_of(&home, empty, 100.0, Some(640.0), DT),
            MountTick::Leave { velocity: [-DEPART_SPEED, 0.0], departure: set_off.clone() }
        );
        assert_eq!(
            mount_tick_of(&home, empty, 320.0, Some(640.0), DT),
            MountTick::Leave { velocity: [DEPART_SPEED, 0.0], departure: set_off.clone() },
            "on the centre line it did not leave right"
        );
        let MountTick::Fly(flying) = mount_tick_of(&set_off, ridden, 0.0, None, DT) else {
            panic!("a departing shark stopped for a rider");
        };
        assert!((flying.remaining_s - (DEPART_SECONDS - DT)).abs() < 1e-6);
        assert_eq!(mount_tick_of(&Departure { remaining_s: DT, ..set_off }, empty, 0.0, None, DT), MountTick::Gone);
    }
}
