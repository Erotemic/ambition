//! What a player breaks that belongs to somebody who sees it.
//!
//! A room can have an owner (`PropertyBook`, from the game's data). When a
//! player breaks one of the owner's things in the owner's sight, the owner says
//! so and keeps its worth in the ledger, which saves. A payment goes in the
//! same ledger, so a rewound room takes back what it wrote and nothing else.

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
    fn worth_of(&self, thing: &str) -> u32 {
        self.worth.iter().filter(|(start, _)| thing.starts_with(start.as_str())).max_by_key(|(start, _)| start.len()).map_or(0, |(_, worth)| *worth)
    }
}

/// The owned rooms, by room id. The game's data makes it.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct PropertyBook(pub BTreeMap<String, RoomProperty>);

/// An owner sees a player break something of theirs.
#[allow(clippy::too_many_arguments)]
pub(crate) fn see_what_broke(
    mut breaks: ReplayMessageReader<BrokenCommitted>,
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
        let Some(property) = specs.definition_in(broken.room).and_then(|room| book.0.get(room.id())) else { continue };
        let worth = property.worth_of(&broken.thing);
        let excused = property.excused.as_ref().is_some_and(|(from, until)| {
            save.as_ref().is_some_and(|save| save.data().flag(from) && !save.data().flag(until))
        });
        let Some(by) = broken.by.filter(|_| worth > 0 && !excused) else { continue };
        let Some(extent) = senses.resolve() else { continue };
        let seen_by = owners.iter().find(|(body, form, at, health)| {
            form.id() == property.owner && health.alive() && rooms.of(*body) == Some(broken.room)
                && Viewport::around(at.pos, extent).contains(broken.at)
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
        let said = remarks.entry(broken.room).or_insert(("property.broken", owner));
        said.0 = match said.0 {
            "property.enough" => "property.enough",
            _ if owed >= property.limit => "property.enough",
            _ => "property.broken",
        };
    }
    for (room, (occasion, owner)) in remarks {
        let Ok((_, form, at, _)) = owners.get(owner) else { continue };
        let line = catalog.occasion_line(form.id(), occasion, (now / 60) as u32);
        if let Some(line) = line {
            vfx.write(ambition_vfx::vfx::VfxInRoom {
                room: Some(room),
                vfx: ambition_vfx::vfx::VfxMessage::SpeechBubble {
                    speaker: Some(owner),
                    pos: at.pos - Vec2::new(0.0, at.size().y * 0.5 + 20.0),
                    text: line.to_owned(),
                },
            });
        }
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

fn purse(world: &World, who: &SimId) -> i32 {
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

pub(crate) fn publish(app: &mut App) {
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
