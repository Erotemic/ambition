//! An office that its holders pass on in person.
//!
//! One person of a town holds an office and wears the gear that shows it (a
//! mayor's hat). At set hours the holder walks to the next person, takes the
//! gear off, and gives it from hand to hand. The next person puts it on and is
//! the holder, and the last one walks home. The gear is on one body, or in one
//! hand, at each moment: nothing appears.
//!
//! The walk is a [`Journey`], as a party's is, so it goes on in rooms that are
//! not live. Who holds the office is in the [`LifeLedger`]: rollback state, and
//! saved.

use std::collections::BTreeMap;

use ambition_authored_logic::{
    AuthoredArg, ConditionDescriptor, ConditionId, ConditionOutcome, ParamKind, ParamSpec, PublishCondition, WhyNot,
};
use ambition_characters::equipment::{EquipmentRow, WornEquipment};
use ambition_combat::held_items::HeldItem;
use ambition_persistence::save_data::{DurableSection, SectionRead};
use ambition_platformer2d_actor::body::attention::{AttentionClaims, AttentionSource};
use ambition_platformer2d_actor::body::journey::{placements_of, place_feet, Journeys};
use ambition_platformer2d_core as ae;
use ambition_platformer2d_shared_tangle::lifecycle::{live_room_of, session_world_component};
use ambition_platformer2d_shared_tangle::sim_id::SimId;
use ambition_platformer2d_shared_tangle::worn_gear::WornGearManifest;
use ambition_platformer2d_world::rooms::RoomSet;
use ambition_vfx::vfx::{VfxInRoom, VfxMessage};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::expedition::{assigned_journey, live_bodies, reached, room_of, route_exists, send, traveler, Traveler};
use crate::life::{day_seconds, LifeBook, LifeLedger};

/// One who takes a turn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OfficeSeat {
    pub character: String,
    /// Where they stand when they do not travel (`@anchor`). It names the seat
    /// in the save, and it tells two bodies of one character apart.
    pub home: String,
    /// Where one who brings the office stands (`@anchor`).
    pub guest: String,
}

/// Who speaks a line of the handing over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OfficeVoice {
    Giver,
    Taker,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Office {
    /// The worn gear that shows the office (`worn_gear.ron`).
    pub gear: String,
    /// The held item that the gear is while it changes hands.
    pub item: String,
    /// The hours at which the holder sets out to the next one.
    pub hours: Vec<u8>,
    pub brain: String,
    /// The longest walk. After it the holder goes home, and keeps the office.
    pub leg_minutes: u16,
    /// They take turns in this order.
    pub seats: Vec<OfficeSeat>,
    /// Said at the handing over, one for each step of it.
    pub lines: Vec<(OfficeVoice, String)>,
}

/// The handing over, in seconds from its start: the giver takes the gear off,
/// it passes to the other hand, the taker puts it on, and they part.
const GEAR_OFF: f64 = 1.6;
const HAND_TO_HAND: f64 = 3.2;
const GEAR_ON: f64 = 4.8;
const PARTING: f64 = 7.0;
/// The time from one line to the next.
const LINE_SECONDS: f64 = 2.2;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Phase {
    Serving,
    /// The holder is on the way to the seat `to`.
    Visiting { to: String, deadline: u64 },
    /// The office changes hands. `since`: thousandths of a second of the clock.
    Handing { to: String, since: u64, said: u8 },
}

/// An office now. A seat is named by its `home`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Tenure {
    holder: String,
    /// The last hour of handing over that was dealt with (day * 24 + hour).
    slot: u64,
    phase: Phase,
    /// The one who gave the office away, until they are home.
    homeward: Option<String>,
    /// The body of each seat.
    bodies: BTreeMap<String, String>,
}

impl ambition_persistence::durable_section::CanonicalEncoding for Phase {}
ambition_persistence::canonical_encoding!(Tenure { holder, slot, phase, homeward, bodies });

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct OfficeLog(BTreeMap<String, Tenure>);

/// Where the gear of an office is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum GearAt<'a> {
    Head(&'a str),
    Hand(&'a str),
}

impl Tenure {
    fn gear_at(&self, now: f64) -> GearAt<'_> {
        match &self.phase {
            Phase::Handing { to, since, .. } => match now - *since as f64 / 1000.0 {
                t if t < GEAR_OFF => GearAt::Head(&self.holder),
                t if t < HAND_TO_HAND => GearAt::Hand(&self.holder),
                t if t < GEAR_ON => GearAt::Hand(to),
                _ => GearAt::Head(to),
            },
            _ => GearAt::Head(&self.holder),
        }
    }

    fn body(&self, seat: &str) -> Option<SimId> {
        self.bodies.get(seat).map(|id| SimId::from_snapshot(id.clone()))
    }
}

/// The last hour of handing over at or before `minute`, as day * 24 + hour.
fn slot_of(hours: &[u8], minute: u64) -> u64 {
    let (day, hour) = (minute / 1440, minute % 1440 / 60);
    let today = hours.iter().map(|h| u64::from(*h)).filter(|h| *h <= hour).max();
    match today {
        Some(hour) => day * 24 + hour,
        None => day.saturating_sub(1) * 24 + hours.iter().copied().max().map_or(0, u64::from),
    }
}

/// The placement of the seat's character that stands nearest to its home.
fn body_of_seat(rooms: &RoomSet, seat: &OfficeSeat, flag_set: &dyn Fn(&str) -> bool) -> Option<SimId> {
    let definition = rooms.definition_by_id(room_of(rooms, &seat.home)?)?;
    let room = definition.spec();
    let home = place_feet(room, &seat.home, ae::Vec2::ZERO)?;
    placements_of(std::slice::from_ref(room), &seat.character, flag_set)
        .into_iter()
        .map(|record| (record, (record.aabb.min + record.aabb.max) * 0.5))
        .min_by(|(_, a), (_, b)| a.distance_squared(home).total_cmp(&b.distance_squared(home)))
        .map(|(record, _)| SimId::placement(record.id.as_str()))
}

struct Turn<'a> {
    rooms: &'a RoomSet,
    live: &'a BTreeMap<SimId, Entity>,
    name: &'a str,
    office: &'a Office,
    minute: u64,
    now: f64,
}

impl Turn<'_> {
    fn who(&self, world: &World, tenure: &Tenure, seat: &str) -> Option<(SimId, Traveler)> {
        let id = tenure.body(seat)?;
        let here = traveler(world, self.rooms, self.live, &id)?;
        Some((id, here))
    }

    fn seat(&self, home: &str) -> Option<&OfficeSeat> {
        self.office.seats.iter().find(|seat| seat.home == home)
    }

    /// Send a body on, unless it is on the way there already.
    fn walk(&self, world: &mut World, id: &SimId, here: &Traveler, place: &str) -> bool {
        let under_way = world.resource::<Journeys>().records.get(id).map(|record| record.place == place);
        if under_way == Some(true) || !here.available {
            return true;
        }
        let Some(room) = room_of(self.rooms, place).filter(|room| route_exists(self.rooms, &here.room, room)) else {
            return false;
        };
        send(world, id.clone(), here, assigned_journey(self.name, room, place, &self.office.brain));
        true
    }

    /// The next one after the holder who can take the office.
    fn successor(&self, world: &World, tenure: &Tenure) -> Option<String> {
        let seats = &self.office.seats;
        let at = seats.iter().position(|seat| seat.home == tenure.holder)?;
        (1..seats.len()).map(|step| &seats[(at + step) % seats.len()]).find(|seat| {
            tenure.homeward.as_deref() != Some(seat.home.as_str())
                && self.who(world, tenure, &seat.home).is_some_and(|(_, there)| there.available)
        }).map(|seat| seat.home.clone())
    }

    fn step(&self, world: &mut World, tenure: &mut Tenure, requested: bool) {
        self.send_home(world, tenure);
        match tenure.phase.clone() {
            Phase::Serving => {
                let slot = slot_of(&self.office.hours, self.minute);
                if !requested && slot <= tenure.slot {
                    return;
                }
                tenure.slot = slot;
                if let Some(to) = self.successor(world, tenure) {
                    tenure.phase = Phase::Visiting { to, deadline: self.minute + u64::from(self.office.leg_minutes) };
                }
            }
            Phase::Visiting { to, deadline } => {
                let guest = self.seat(&to).map(|seat| seat.guest.clone());
                let (Some(guest), Some((id, giver)), Some((_, taker))) =
                    (guest, self.who(world, tenure, &tenure.holder), self.who(world, tenure, &to))
                else {
                    return self.give_up(tenure);
                };
                let arrived = !world.resource::<Journeys>().records.contains_key(&id) && reached(self.rooms, &giver, &guest);
                if arrived && giver.available && taker.available && giver.room == taker.room {
                    tenure.phase = Phase::Handing { to, since: (self.now * 1000.0) as u64, said: 0 };
                } else if self.minute >= deadline || (!arrived && !self.walk(world, &id, &giver, &guest)) {
                    self.give_up(tenure);
                }
            }
            Phase::Handing { to, since, said } => {
                let elapsed = self.now - since as f64 / 1000.0;
                let (Some((_, giver)), Some((_, taker))) = (self.who(world, tenure, &tenure.holder), self.who(world, tenure, &to)) else {
                    return self.give_up(tenure);
                };
                if elapsed < HAND_TO_HAND && !(giver.available && taker.available) {
                    return self.give_up(tenure);
                }
                if let Some((voice, text)) = self.office.lines.get(usize::from(said)).filter(|_| elapsed >= f64::from(said) * LINE_SECONDS) {
                    let speaker = if *voice == OfficeVoice::Giver { giver.body } else { taker.body };
                    say(world, speaker, text);
                    tenure.phase = Phase::Handing { to: to.clone(), since, said: said + 1 };
                }
                if elapsed >= PARTING {
                    tenure.homeward = Some(std::mem::replace(&mut tenure.holder, to));
                    tenure.phase = Phase::Serving;
                }
            }
        }
    }

    /// The holder keeps the office and goes home.
    fn give_up(&self, tenure: &mut Tenure) {
        tenure.homeward = Some(tenure.holder.clone());
        tenure.phase = Phase::Serving;
    }

    fn send_home(&self, world: &mut World, tenure: &mut Tenure) {
        let Some(home) = tenure.homeward.clone() else { return };
        let Some((id, here)) = self.who(world, tenure, &home) else {
            tenure.homeward = None;
            return;
        };
        let at_home = !world.resource::<Journeys>().records.contains_key(&id) && reached(self.rooms, &here, &home);
        if at_home || !self.walk(world, &id, &here, &home) {
            tenure.homeward = None;
        }
    }
}

/// The two who hand an office over look at each other, whoever else is near.
pub(crate) fn attend_the_handing_over(
    ledger: Option<Res<LifeLedger>>,
    bodies: Query<(Entity, &SimId, &ae::BodyKinematics)>,
    mut claims: ResMut<AttentionClaims>,
) {
    let Some(ledger) = ledger else { return };
    for tenure in ledger.offices.0.values() {
        let Phase::Handing { to, .. } = &tenure.phase else { continue };
        let find = |seat: &str| tenure.body(seat).and_then(|id| bodies.iter().find(|(_, other, _)| **other == id));
        if let (Some((giver, _, from)), Some((taker, _, at))) = (find(&tenure.holder), find(to)) {
            claims.claim(giver, taker, at.pos, AttentionSource::Scene);
            claims.claim(taker, giver, from.pos, AttentionSource::Scene);
        }
    }
}

fn say(world: &mut World, speaker: Option<Entity>, text: &str) {
    let Some(speaker) = speaker else { return };
    let Some(kin) = world.get::<ae::BodyKinematics>(speaker) else { return };
    let pos = kin.pos + ae::Vec2::new(0.0, -kin.size().y * 0.72 - 3.0);
    let room = live_room_of(world.get(speaker), world.get(speaker));
    world.write_message(VfxInRoom {
        room,
        vfx: VfxMessage::SpeechBubble { mood: None, speaker: Some(speaker), pos, text: text.to_owned() },
    });
}

/// Advance each office. Four times each second, as a party is.
pub fn advance_offices(world: &mut World) {
    advance(world, None);
}

fn advance(world: &mut World, request: Option<&str>) {
    let (Some(book), Some(ledger), Some(clock), Some(cycle), Some(tick)) = (
        world.get_resource::<LifeBook>(),
        world.get_resource::<LifeLedger>(),
        world.get_resource::<ambition_time::DayClock>(),
        world.get_resource::<ambition_time::DayCycle>(),
        world.get_resource::<ambition_time::SimTick>(),
    ) else {
        return;
    };
    if book.offices.is_empty() || (request.is_none() && tick.0 % 15 != 0) || clock.day == 0 || cycle.day_length_s <= 0.0 {
        return;
    }
    let minute = u64::from(clock.day) * 1440 + (clock.hour(cycle) * 60.0) as u64;
    let now = day_seconds(clock, cycle);
    let due: Vec<_> = book.offices.iter()
        .filter(|(name, office)| request.map_or_else(|| ledger.offices.0.get(*name).is_none_or(|tenure| {
            tenure.phase != Phase::Serving || tenure.homeward.is_some()
                || slot_of(&office.hours, minute) > tenure.slot
                || office.seats.iter().any(|seat| !tenure.bodies.contains_key(&seat.home))
        }), |id| id == name.as_str()))
        .map(|(name, office)| (name.clone(), office.clone(), ledger.offices.0.get(name).cloned()))
        .collect();
    if due.is_empty() {
        return;
    }
    let Some(rooms) = session_world_component::<RoomSet>(world).cloned() else { return };
    let live = live_bodies(world);
    let save = world.get_resource::<ambition_persistence::save::AmbitionGameSave>().map(|save| save.data().clone());
    let flag_set = |name: &str| save.as_ref().is_some_and(|save| save.flag(name));
    for (name, office, tenure) in due {
        let known = |home: &str| office.seats.iter().any(|seat| seat.home == home);
        let mut tenure = tenure.filter(|tenure| known(&tenure.holder)).unwrap_or_else(|| Tenure {
            holder: office.seats[0].home.clone(),
            slot: slot_of(&office.hours, minute),
            phase: Phase::Serving,
            homeward: None,
            bodies: BTreeMap::new(),
        });
        for seat in &office.seats {
            if !tenure.bodies.contains_key(&seat.home) {
                // A seat with no body is not asked for again: an empty name is no body.
                let id = body_of_seat(&rooms, seat, &flag_set).map_or_else(String::new, |id| id.as_str().to_owned());
                tenure.bodies.insert(seat.home.clone(), id);
            }
        }
        Turn { rooms: &rooms, live: &live, name: &name, office: &office, minute, now }.step(world, &mut tenure, request.is_some());
        let mut ledger = world.resource_mut::<LifeLedger>();
        if ledger.offices.0.get(&name) != Some(&tenure) {
            ledger.offices.0.insert(name, tenure);
        }
    }
}

/// Put the gear of each office on its holder, or in the hand that has it now.
/// It reads only the ledger, so a body that comes into being has it at once.
pub(crate) fn dress_the_holders(
    book: Res<LifeBook>,
    ledger: Res<LifeLedger>,
    clock: Res<ambition_time::DayClock>,
    cycle: Option<Res<ambition_time::DayCycle>>,
    manifest: Option<Res<WornGearManifest>>,
    mut bodies: Query<(Entity, &SimId, Option<&mut WornEquipment>, Option<&HeldItem>), With<ae::BodyKinematics>>,
    items: ambition_characters::held_items::HeldItems,
    mut commands: Commands,
) {
    let (Some(cycle), Some(manifest)) = (cycle, manifest) else { return };
    let now = day_seconds(&clock, &cycle);
    for (name, tenure) in &ledger.offices.0 {
        let Some(office) = book.offices.get(name) else { continue };
        let Some(gear) = manifest.get(&office.gear) else {
            bevy::log::warn_once!("the office `{name}` is shown by `{}`, which no content declares (`worn_gear`)", office.gear);
            continue;
        };
        let at = tenure.gear_at(now);
        for (body, id, worn, held) in &mut bodies {
            let Some((seat, _)) = tenure.bodies.iter().find(|(_, body)| body.as_str() == id.as_str()) else { continue };
            let on = at == GearAt::Head(seat);
            match worn {
                Some(mut worn) if worn.wears(&gear.id) != on => {
                    if on {
                        worn.equip(gear_row(gear));
                    } else {
                        worn.unequip(&gear.id);
                    }
                }
                None if on => {
                    commands.entity(body).insert(WornEquipment::new(vec![gear_row(gear)]));
                }
                _ => {}
            }
            let holds = held.is_some_and(|held| held.id() == office.item);
            if at == GearAt::Hand(seat) && held.is_none() {
                if let Some(spec) = items.get(&office.item).cloned() {
                    commands.entity(body).insert(HeldItem::own(spec));
                }
            } else if holds && at != GearAt::Hand(seat) {
                commands.entity(body).remove::<HeldItem>();
            }
        }
    }
}

fn gear_row(gear: &ambition_platformer2d_shared_tangle::worn_gear::WornGearEntry) -> EquipmentRow {
    EquipmentRow { id: gear.id.clone(), exclusive_slot: Some(gear.slot.clone()), ..Default::default() }
}

pub(crate) struct OfficesSection;

impl DurableSection for OfficesSection {
    const KEY: &'static str = "actor.offices";
    const VERSION: u32 = 1;
    type Value = BTreeMap<String, Tenure>;
}

pub(crate) fn mirror(In(saved): In<Option<BTreeMap<String, Tenure>>>, ledger: Res<LifeLedger>) -> Option<BTreeMap<String, Tenure>> {
    let log = &ledger.offices.0;
    (ledger.is_changed() && saved.as_ref() != Some(log) && (saved.is_some() || !log.is_empty())).then(|| log.clone())
}

pub(crate) fn restore(In(saved): In<SectionRead<BTreeMap<String, Tenure>>>, mut ledger: ResMut<LifeLedger>) {
    ledger.offices.0 = match saved {
        SectionRead::Read(log) => log,
        _ => BTreeMap::new(),
    };
}

fn can_pass(world: &World, name: &str) -> Result<(), &'static str> {
    let tenure = world.get_resource::<LifeLedger>().and_then(|ledger| ledger.offices.0.get(name))
        .ok_or("The office has no holder.")?;
    if tenure.phase != Phase::Serving || tenure.homeward.is_some() {
        return Err("A handover is in progress.");
    }
    Ok(())
}

pub(crate) fn publish_operations(app: &mut App) {
    use ambition_authored_logic::{CommandDescriptor, CommandId, CommandOutcome, PublishCommand};
    const OFFICE: &[ParamSpec] = &[ParamSpec { name: "office", kind: ParamKind::Name, summary: "the authored office" }];
    app.publish_condition(ConditionDescriptor {
        id: ConditionId::new("office", "can_pass"), params: OFFICE, summary: "the holder can start a handover",
    }, |world, args| {
        let name = args[0].as_name().unwrap_or_default();
        match can_pass(world, name) {
            Ok(()) => ConditionOutcome::Satisfied,
            Err(why) => ConditionOutcome::NotSatisfied(WhyNot::new("office.can_pass", name, why)),
        }
    });
    app.publish_command(CommandDescriptor {
        id: CommandId::new("office", "pass"), params: OFFICE, summary: "ask the holder to take the office to the next seat",
    }, |world, args, _| {
        let name = args[0].as_name().unwrap_or_default();
        if let Err(why) = can_pass(world, name) {return CommandOutcome::refused(why)}
        advance(world, Some(name));
        if world.resource::<LifeLedger>().offices.0[name].phase == Phase::Serving {
            return CommandOutcome::refused("No successor is available.");
        }
        CommandOutcome::Done
    });
    app.publish_condition(
        ConditionDescriptor {
            id: ConditionId::new("office", "held_by"),
            summary: "this body holds the office now",
            params: &[
                ParamSpec { name: "office", kind: ParamKind::Name, summary: "the authored office" },
                ParamSpec { name: "who", kind: ParamKind::Individual, summary: "the body, or its character" },
            ],
        },
        |world, args| {
            let [AuthoredArg::Name(name), who] = args else {
                return ConditionOutcome::unanswerable("expected an office and a body");
            };
            let Some(ledger) = world.get_resource::<LifeLedger>() else {
                return ConditionOutcome::unanswerable("this session has no life ledger");
            };
            let held = ledger.offices.0.get(name.as_str()).is_some_and(|tenure| {
                let body = tenure.bodies.get(&tenure.holder);
                match who.as_reference() {
                    Some(id) => body.is_some_and(|body| body == id.as_str()),
                    None => world.get_resource::<LifeBook>().and_then(|book| book.offices.get(name.as_str()))
                        .is_some_and(|office| office.seats.iter()
                            .any(|seat| seat.home == tenure.holder && Some(seat.character.as_str()) == who.as_name())),
                }
            });
            ConditionOutcome::from_bool(held, || WhyNot::new("office", name, "another one holds it"))
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_hour_of_handing_over_can_be_yesterdays() {
        let hours = [7, 13, 19];
        let at = |day: u64, hour: u64| day * 1440 + hour * 60 + 5;
        assert_eq!(slot_of(&hours, at(3, 13)), 3 * 24 + 13);
        assert_eq!(slot_of(&hours, at(3, 18)), 3 * 24 + 13);
        assert_eq!(slot_of(&hours, at(3, 2)), 2 * 24 + 19);
        assert!(slot_of(&hours, at(4, 7)) > slot_of(&hours, at(3, 23)));
    }

    /// The gear is in one place at each moment of the handing over, and it goes
    /// head, hand, hand, head.
    #[test]
    fn the_gear_goes_from_head_to_hand_to_hand_to_head() {
        let mut tenure = Tenure {
            holder: "@a".into(),
            slot: 0,
            phase: Phase::Handing { to: "@b".into(), since: 10_000, said: 0 },
            homeward: None,
            bodies: BTreeMap::new(),
        };
        let mut seen = Vec::new();
        for step in 0..32 {
            let at = tenure.gear_at(10.0 + f64::from(step) * 0.25);
            if seen.last() != Some(&at) {
                seen.push(at);
            }
        }
        assert_eq!(seen, [GearAt::Head("@a"), GearAt::Hand("@a"), GearAt::Hand("@b"), GearAt::Head("@b")]);
        tenure.phase = Phase::Visiting { to: "@b".into(), deadline: 0 };
        assert_eq!(tenure.gear_at(99.0), GearAt::Head("@a"), "the holder wears it on the way");
    }
}
