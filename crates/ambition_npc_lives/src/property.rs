//! What a player breaks that belongs to somebody who sees it.
//!
//! A room can have an owner (`PropertyBook`, from the game's data). When a
//! player breaks one of the owner's things in the owner's sight, the owner says
//! so and keeps its worth in the ledger, which saves. A payment goes in the
//! same ledger, so a rewound room takes back what it wrote and nothing else.
//!
//! What breaks while the owner is out goes in the ledger with no name. The owner
//! finds it on their return, and wonders who did it until somebody owns up.

use std::collections::{BTreeMap, BTreeSet};

use ambition_characters::actor::character_catalog::CharacterCatalog;
use ambition_characters::actor::{BodyHealth, BodyWallet, CharacterForm};
use ambition_characters::control::DrivingParticipant;
use ambition_characters::perception::Viewport;
use ambition_persistence::save::AmbitionGameSave;
use ambition_persistence::save_data::{DurableSection, SectionRead};
use ambition_platformer2d_core::{replay_messages::ReplayMessageReader, BodyKinematics, Vec2};
use ambition_authored_logic::{
    AuthoredArg, CommandContext, CommandDescriptor, CommandId, CommandOutcome, ConditionDescriptor, ConditionId,
    ConditionOutcome, ParamKind, ParamSpec, PublishCommand, PublishCondition, WhyNot,
};
use ambition_platformer2d_shared_tangle::lifecycle::{BrokenCommitted, InRoomInstance, LiveRoomInstance, LiveRooms, RoomWrite};
use ambition_platformer2d_shared_tangle::sim_id::SimId;
use ambition_platformer2d_world::rooms::LiveRoomSpecs;
use ambition_time::SimTick;
use bevy::prelude::*;

use ambition_platformer2d_actor::body::perception::SenseExtent;
use ambition_platformer2d_actor::body::witnesses::{BillRow, Bills, ResidentWitnesses};

/// Whose the things of a room are, and what they are worth.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RoomProperty {
    /// The character id of the owner.
    pub owner: String,
    /// Coins, by the start of a prop's name. The longest one that fits counts,
    /// and a prop that none fits is worth nothing to anybody.
    pub worth: BTreeMap<String, u32>,
    /// At this debt the owner has had enough (`resident.bars`).
    pub limit: u32,
    /// From the first flag until the second, nothing goes on the bill.
    pub excused: Option<(String, String)>,
    /// At this debt the owner is out of patience (`resident.out_of_patience`).
    pub patience: Option<u32>,
}

impl RoomProperty {
    pub(crate) fn worth_of(&self, thing: &str) -> u32 {
        self.worth.iter().filter(|(start, _)| thing.starts_with(start.as_str())).max_by_key(|(start, _)| start.len()).map_or(0, |(_, worth)| *worth)
    }
}

/// The owned rooms, by room id. The game's data makes it.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct PropertyBook(pub BTreeMap<String, RoomProperty>);

/// Who a row blames while the owner is out, and once the owner has found it.
const NOT_FOUND: &str = "";
const WHO_DID_IT: &str = "?";
/// How long an owner looks at the floor before they speak.
const FOUND_AFTER_TICKS: u64 = 90;

pub(crate) fn say(owner: Entity, form: &CharacterForm, at: &BodyKinematics, room: LiveRoomInstance, occasion: &str, now: u64, catalog: &CharacterCatalog, vfx: &mut MessageWriter<ambition_vfx::vfx::VfxInRoom>) {
    let Some(line) = catalog.occasion_line(form.id(), occasion, (now / 60) as u32) else { return };
    vfx.write(ambition_vfx::vfx::VfxInRoom {
        room: Some(room),
        vfx: ambition_vfx::vfx::VfxMessage::SpeechBubble {
            mood: None,
            speaker: Some(owner),
            pos: at.pos - Vec2::new(0.0, at.size().y * 0.5 + 20.0),
            text: line.to_owned(),
        },
    });
}

/// An owner who was out comes on what broke, with a player there to hear it.
#[allow(clippy::too_many_arguments)]
pub(crate) fn find_what_broke(
    book: Res<PropertyBook>,
    mut witnesses: ResMut<ResidentWitnesses>,
    catalog: Res<CharacterCatalog>,
    tick: Option<Res<SimTick>>,
    senses: SenseExtent,
    rooms: LiveRooms,
    specs: Option<LiveRoomSpecs>,
    players: Query<(Entity, &BodyKinematics), With<DrivingParticipant>>,
    owners: Query<(Entity, &CharacterForm, &BodyKinematics, &BodyHealth)>,
    mut vfx: MessageWriter<ambition_vfx::vfx::VfxInRoom>,
) {
    let (Some(tick), Some(specs)) = (tick, specs) else { return };
    let now = tick.0;
    if now < FOUND_AFTER_TICKS {
        return;
    }
    // A settled row can be of an earlier session, whose ticks are not these.
    let recent = witnesses.bills.recent.iter().map(|(_, row)| row).filter(|row| row.tick + FOUND_AFTER_TICKS <= now);
    let waiting: BTreeSet<String> = witnesses.bills.settled.iter().chain(recent)
        .filter(|row| row.source == NOT_FOUND && row.worth > 0)
        .map(|row| row.owner.clone())
        .collect();
    for name in waiting {
        let worth = witnesses.bills.owed(&name, NOT_FOUND);
        if worth == 0 {
            continue;
        }
        let Some(extent) = senses.resolve() else { return };
        let there = owners.iter().find_map(|(body, form, at, health)| {
            let room = rooms.of(body).filter(|_| form.id() == name && health.alive())?;
            let home = specs.definition_in(room).and_then(|room| book.0.get(room.id())).is_some_and(|property| property.owner == name);
            let view = Viewport::around(at.pos, extent);
            let heard = players.iter().any(|(player, near)| rooms.of(player) == Some(room) && view.contains(near.pos));
            (home && heard).then_some((body, form, at, room))
        });
        let Some((body, form, at, room)) = there else { continue };
        for (source, worth) in [(NOT_FOUND, -worth), (WHO_DID_IT, worth)] {
            let row = BillRow { owner: name.clone(), source: source.into(), thing: "found".into(), tick: now, worth };
            witnesses.bills.write(RoomWrite { room, tick: now }, row);
        }
        say(body, form, at, room, "property.found", now, &catalog, &mut vfx);
    }
}

/// An owner sees a player break something of theirs.
#[allow(clippy::too_many_arguments)]
pub(crate) fn see_what_broke(
    mut breaks: ReplayMessageReader<BrokenCommitted>,
    laws: Res<crate::law::LawBook>,
    mut ledger: ResMut<crate::law::LawLedger>,
    (clock, cycle): (Res<ambition_time::DayClock>, Option<Res<ambition_time::DayCycle>>),
    book: Res<PropertyBook>,
    mut witnesses: ResMut<ResidentWitnesses>,
    save: Option<Res<AmbitionGameSave>>,
    catalog: Res<CharacterCatalog>,
    tick: Option<Res<SimTick>>,
    senses: SenseExtent,
    rooms: LiveRooms,
    specs: Option<LiveRoomSpecs>,
    players: Query<&SimId, With<DrivingParticipant>>,
    owners: Query<(Entity, &CharacterForm, &BodyKinematics, &BodyHealth)>,
    mut vfx: MessageWriter<ambition_vfx::vfx::VfxInRoom>,
) {
    let (Some(tick), Some(specs)) = (tick, specs) else {
        breaks.read().for_each(drop);
        return;
    };
    let now = tick.0;
    if witnesses.bills.recent.iter().any(|(write, _)| write.beyond_the_horizon(now)) {
        witnesses.bills.settle(now);
    }
    // One swing can break a shelf: the owner says one thing about it.
    let mut remarks = BTreeMap::<LiveRoomInstance, (&str, Entity)>::new();
    for broken in breaks.read() {
        let Some(room) = specs.definition_in(broken.room) else { continue };
        let Some(property) = book.0.get(room.id()) else { continue };
        let worth = property.worth_of(&broken.thing);
        let excused = property.excused.as_ref().is_some_and(|(from, until)| {
            save.as_ref().is_some_and(|save| save.data().flag(from) && !save.data().flag(until))
        });
        let Some(by) = broken.by.filter(|_| worth > 0 && !excused) else { continue };
        let is_owner = |body: Entity, form: &CharacterForm| form.id() == property.owner && rooms.of(body) == Some(broken.room);
        if !owners.iter().any(|(body, form, ..)| is_owner(body, form)) {
            // The same piece, whole again on the next visit, counts once.
            let told = witnesses.bills.rows().any(|row| {
                row.owner == property.owner && row.source == NOT_FOUND && row.thing == broken.thing
            });
            if players.contains(by) && !told {
                let row = BillRow { owner: property.owner.clone(), source: NOT_FOUND.into(), thing: broken.thing.clone(), tick: now, worth: worth as i32 };
                witnesses.bills.write(RoomWrite { room: broken.room, tick: now }, row);
            }
            continue;
        }
        let Some(extent) = senses.resolve() else { continue };
        let seen_by = owners.iter().find(|(body, form, at, health)| {
            is_owner(*body, form) && health.alive() && Viewport::around(at.pos, extent).contains(broken.at)
        });
        let Some((owner, ..)) = seen_by else { continue };
        // A guest of the house who breaks a thing gets the blame for it, and
        // the player hears so. The bill is for players only.
        let Ok(source) = players.get(by) else {
            if by != owner {
                remarks.entry(broken.room).or_insert(("property.someone_else", owner));
            }
            continue;
        };
        let row = BillRow {
            owner: property.owner.clone(),
            source: source.as_str().to_owned(),
            thing: broken.thing.clone(),
            tick: now,
            worth: worth as i32,
        };
        witnesses.bills.write(RoomWrite { room: broken.room, tick: now }, row);
        let owed = witnesses.bills.owed(&property.owner, source.as_str()) as u32;
        // Only the item that takes the unpaid bill across the limit triggers a report.
        if property.patience.is_some_and(|limit| owed >= limit && owed.saturating_sub(worth) < limit) {
            if let Some((name, law)) = laws.0.iter().find(|(_, law)| {
                law.rooms.contains(room.id()) && law.goods.contains_key("unpaid")
            }) {
                // The report and the bill must have the same room and tick for a rewind.
                let _ = ledger.report(
                    RoomWrite { room: broken.room, tick: now },
                    (name.clone(), source.clone()), law, "unpaid", save.as_deref(),
                    crate::law::report_minute(&clock, cycle.as_deref()),
                );
            }
        }
        let said = remarks.entry(broken.room).or_insert(("property.broken", owner));
        said.0 = match said.0 {
            "property.enough" => "property.enough",
            _ if owed >= property.limit => "property.enough",
            _ => "property.broken",
        };
    }
    for (room, (occasion, owner)) in remarks {
        let Ok((_, form, at, _)) = owners.get(owner) else { continue };
        say(owner, form, at, room, occasion, now, &catalog, &mut vfx);
    }
}

pub(crate) struct BillsSection;

impl DurableSection for BillsSection {
    const KEY: &'static str = "actor.property_owed";
    type Value = BTreeSet<BillRow>;
}

pub(crate) fn mirror(In(saved): In<Option<BTreeSet<BillRow>>>, witnesses: Res<ResidentWitnesses>) -> Option<BTreeSet<BillRow>> {
    if !witnesses.is_changed() || (saved.is_none() && witnesses.bills.rows().next().is_none()) {
        return None;
    }
    let rows = witnesses.bills.rows().cloned().collect();
    (saved.as_ref() != Some(&rows)).then_some(rows)
}

pub(crate) fn restore(In(saved): In<SectionRead<BTreeSet<BillRow>>>, mut witnesses: ResMut<ResidentWitnesses>) {
    let settled = match saved {
        SectionRead::Read(rows) => rows,
        _ => BTreeSet::new(),
    };
    witnesses.bills = Bills { settled, recent: Vec::new() };
}

const RESIDENT: ParamSpec = ParamSpec { name: "resident", kind: ParamKind::Name, summary: "the character id of the owner" };
const WHO: ParamSpec = ParamSpec { name: "who", kind: ParamKind::Individual, summary: "the body that broke it, such as `@initiator`" };

/// Coins that `source` owes `owner` in this session.
pub fn owed(world: &World, owner: &str, source: &SimId) -> i32 {
    world.get_resource::<ResidentWitnesses>().map_or(0, |witnesses| witnesses.bills.owed(owner, source.as_str()))
}

fn ask(world: &World, args: &[AuthoredArg], question: &str, holds: fn(&World, &str, &SimId, i32) -> bool) -> ConditionOutcome {
    let (Some(owner), Some(source)) = (args[0].as_name(), args[1].as_reference()) else {
        return ConditionOutcome::unanswerable(format!("`resident.{question}` takes an owner and a body"));
    };
    let owes = owed(world, owner, source);
    ConditionOutcome::from_bool(holds(world, owner, source, owes), || {
        WhyNot::new(format!("resident.{question}"), owner.to_owned(), format!("{} owes {owes}", source.as_str()))
    })
}

pub(crate) fn purse(world: &World, who: &SimId) -> i32 {
    world.try_query::<(&SimId, &BodyWallet)>().and_then(|mut bodies| {
        bodies.iter(world).find(|(id, _)| *id == who).map(|(_, wallet)| wallet.balance)
    }).unwrap_or(0)
}

fn clear_bill(world: &mut World, args: &[AuthoredArg], pays: bool) -> CommandOutcome {
    let (Some(owner), Some(who)) = (args[0].as_name(), args[1].as_reference().cloned()) else {
        return CommandOutcome::refused("a bill has an owner and a body that owes it");
    };
    let owes = owed(world, owner, &who);
    if owes == 0 {
        return CommandOutcome::Done;
    }
    let mut bodies = world.query::<(&SimId, &InRoomInstance, Option<&mut BodyWallet>)>();
    let Some((_, at, wallet)) = bodies.iter_mut(world).find(|(id, ..)| **id == who) else {
        return CommandOutcome::refused(format!("{} is not here to settle a bill", who.as_str()));
    };
    let room = at.0;
    if pays {
        let Some(mut wallet) = wallet.filter(|wallet| wallet.balance >= owes) else {
            return CommandOutcome::refused(format!("{} does not have {owes} coins", who.as_str()));
        };
        wallet.balance -= owes;
    }
    let tick = world.get_resource::<SimTick>().map_or(0, |tick| tick.0);
    let row = BillRow { owner: owner.to_owned(), source: who.as_str().to_owned(), thing: "paid".into(), tick, worth: -owes };
    world.resource_mut::<ResidentWitnesses>().bills.write(RoomWrite { room, tick }, row);
    CommandOutcome::Done
}

/// The body says that it broke what the owner found, and owes for it.
fn own_up(world: &mut World, args: &[AuthoredArg]) -> CommandOutcome {
    let (Some(owner), Some(who)) = (args[0].as_name(), args[1].as_reference().cloned()) else {
        return CommandOutcome::refused("an owner, and the body that owns up");
    };
    let worth = world.get_resource::<ResidentWitnesses>().map_or(0, |witnesses| witnesses.bills.owed(owner, WHO_DID_IT));
    if worth == 0 {
        return CommandOutcome::Done;
    }
    let mut bodies = world.query::<(&SimId, &InRoomInstance)>();
    let Some(room) = bodies.iter(world).find(|(id, _)| **id == who).map(|(_, at)| at.0) else {
        return CommandOutcome::refused(format!("{} is not here to own up", who.as_str()));
    };
    let tick = world.get_resource::<SimTick>().map_or(0, |tick| tick.0);
    let bills = &mut world.resource_mut::<ResidentWitnesses>().bills;
    for (source, worth) in [(WHO_DID_IT, -worth), (who.as_str(), worth)] {
        let row = BillRow { owner: owner.to_owned(), source: source.to_owned(), thing: "owned_up".into(), tick, worth };
        bills.write(RoomWrite { room, tick }, row);
    }
    CommandOutcome::Done
}

pub(crate) fn publish(app: &mut App) {
    app.publish_condition(
        ConditionDescriptor {
            id: ConditionId::new("resident", "wonders_who"),
            summary: "true while the resident has found things broken in their absence and nobody has owned up",
            params: &[RESIDENT],
        },
        |world, args| {
            let Some(owner) = args[0].as_name() else {
                return ConditionOutcome::unanswerable("`resident.wonders_who` takes an owner".to_owned());
            };
            let found = world.get_resource::<ResidentWitnesses>().is_some_and(|witnesses| witnesses.bills.owed(owner, WHO_DID_IT) > 0);
            ConditionOutcome::from_bool(found, || WhyNot::new("resident.wonders_who".to_owned(), owner.to_owned(), "nothing found".to_owned()))
        },
    );
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("resident", "own_up"),
            summary: "a body takes the blame for things that the resident found broken, and owes for them",
            params: &[RESIDENT, WHO],
        },
        |world: &mut World, args: &[AuthoredArg], _: &CommandContext| own_up(world, args),
    );
    app.publish_condition(
        ConditionDescriptor {
            id: ConditionId::new("resident", "is_owed"),
            summary: "true while a body owes the resident for things that it broke in their sight",
            params: &[RESIDENT, WHO],
        },
        |world, args| ask(world, args, "is_owed", |_, _, _, owes| owes > 0),
    );
    app.publish_condition(
        ConditionDescriptor {
            id: ConditionId::new("resident", "bars"),
            summary: "true while a body owes the resident as much as they will stand for",
            params: &[RESIDENT, WHO],
        },
        |world, args| {
            ask(world, args, "bars", |world, owner, _, owes| {
                let book = world.get_resource::<PropertyBook>();
                owes > 0 && book.is_some_and(|book| book.0.values().any(|room| room.owner == owner && owes as u32 >= room.limit))
            })
        },
    );
    app.publish_condition(
        ConditionDescriptor {
            id: ConditionId::new("resident", "out_of_patience"),
            summary: "true while a body owes the resident so much that they do more than refuse it",
            params: &[RESIDENT, WHO],
        },
        |world, args| {
            ask(world, args, "out_of_patience", |world, owner, _, owes| {
                let book = world.get_resource::<PropertyBook>();
                book.is_some_and(|book| book.0.values().any(|room| room.owner == owner && room.patience.is_some_and(|most| owes >= most as i32)))
            })
        },
    );
    app.publish_condition(
        ConditionDescriptor {
            id: ConditionId::new("resident", "can_settle"),
            summary: "true while a body has the coins that it owes the resident",
            params: &[RESIDENT, WHO],
        },
        |world, args| ask(world, args, "can_settle", |world, _, who, owes| purse(world, who) >= owes),
    );
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("resident", "settle"),
            summary: "a body pays the resident what it owes for things that it broke",
            params: &[RESIDENT, WHO],
        },
        |world: &mut World, args: &[AuthoredArg], _: &CommandContext| clear_bill(world, args, true),
    );
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("resident", "forgive"),
            summary: "the resident lets a body off what it owes for things that it broke",
            params: &[RESIDENT, WHO],
        },
        |world: &mut World, args: &[AuthoredArg], _: &CommandContext| clear_bill(world, args, false),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_longest_name_that_fits_is_the_worth() {
        let room = RoomProperty { worth: [("whistle_".into(), 1), ("whistle_mirror".into(), 30)].into(), ..default() };
        assert_eq!(["whistle_mug_3", "whistle_mirror", "crate"].map(|thing| room.worth_of(thing)), [1, 30, 0]);
    }
}
