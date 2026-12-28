//! Reach the story's milestones, and answer the conditions about them.
//!
//! A row ([`Milestone`]) is reached on the tick its condition holds, if the
//! milestones before it are reached. The save then has its flag. Conditions:
//! `story.reached <id>` holds from then on, and `story.now <id>` holds until a
//! milestone that replaces it is reached.

use ambition_combat::events::SetFlagsRequested;
use ambition_persistence::save::AmbitionGameSave;
use ambition_persistence::story::{milestone_flag, Milestone};
use ambition_authored_logic::{
    AuthoredArg, AuthoredAsk, ConditionCatalog, ConditionDescriptor, ConditionId, ConditionOutcome, ParamKind, ParamSpec,
    PreparedCondition, PublishCondition as _, WhyNot,
};
use ambition_platformer2d_shared_tangle::lifecycle::RoomReplay;
use ambition_platformer2d_shared_tangle::schedule::{Platformer2dSimulationPhase, SimScheduleExt as _};
use bevy::prelude::*;

/// The milestones of the selected content pack. The game inserts it.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Milestones(pub Vec<Milestone>);

impl Milestones {
    fn get(&self, id: &str) -> Option<&Milestone> {
        self.0.iter().find(|row| row.id == id)
    }
}

const MILESTONE: ParamSpec = ParamSpec { name: "milestone", kind: ParamKind::Name, summary: "the id of a milestone row" };

/// `story.reached(milestone)`: has the story come to this point?
pub fn reached_descriptor() -> ConditionDescriptor {
    ConditionDescriptor {
        id: ConditionId::new("story", "reached"),
        summary: "true from the time the named milestone is reached",
        params: &[MILESTONE],
    }
}

/// `story.now(milestone)`: is the story at this point?
pub fn now_descriptor() -> ConditionDescriptor {
    ConditionDescriptor {
        id: ConditionId::new("story", "now"),
        summary: "true while the named milestone is reached and nothing has replaced it",
        params: &[MILESTONE],
    }
}

/// The row and the save that a question reads. A name with no row is
/// unanswerable: it is a mistake in the content, not a point not yet reached.
fn asked<'w>(world: &'w World, args: &[AuthoredArg]) -> Result<(&'w Milestone, &'w AmbitionGameSave), String> {
    let id = args[0].as_name().ok_or("`milestone` must be a name")?;
    let row = world.get_resource::<Milestones>().and_then(|rows| rows.get(id)).ok_or_else(|| format!("no milestone has the id `{id}`"))?;
    Ok((row, world.get_resource::<AmbitionGameSave>().ok_or("no save layer is installed")?))
}

pub fn reached(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    match asked(world, args) {
        Ok((row, save)) => ConditionOutcome::from_bool(save.data().flag(&milestone_flag(&row.id)), || {
            WhyNot::new("story.reached", &row.id, "the story has not come to it")
        }),
        Err(why) => ConditionOutcome::unanswerable(why),
    }
}

pub fn now(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    match asked(world, args) {
        Ok((row, save)) => {
            let has = |id: &str| save.data().flag(&milestone_flag(id));
            let next = row.replaced_by.iter().find(|id| has(id));
            ConditionOutcome::from_bool(has(&row.id) && next.is_none(), || {
                let why = next.map_or_else(|| "the story has not come to it".to_owned(), |next| format!("`{next}` has replaced it"));
                WhyNot::new("story.now", &row.id, why)
            })
        }
        Err(why) => ConditionOutcome::unanswerable(why),
    }
}

/// Each row with its condition prepared. Derived from the rows and the
/// catalog, and made again when either changes, so it is not rollback state.
#[derive(Default)]
pub struct PreparedMilestones {
    made_from: Option<(bevy::ecs::change_detection::Tick, bevy::ecs::change_detection::Tick)>,
    rows: Vec<PreparedMilestone>,
}

/// A milestone as it is asked for each tick.
struct PreparedMilestone {
    /// The flag that records it.
    flag: String,
    /// The flags of the milestones that come before it.
    after: Vec<String>,
    when: PreparedCondition,
    ask: AuthoredAsk,
}

impl PreparedMilestones {
    fn refresh(&mut self, world: &World) {
        let (Some(rows), Some(catalog)) = (world.get_resource_ref::<Milestones>(), world.get_resource_ref::<ConditionCatalog>()) else {
            *self = Self::default();
            return;
        };
        let made_from = Some((rows.last_changed(), catalog.last_changed()));
        if self.made_from == made_from {
            return;
        }
        self.made_from = made_from;
        self.rows = rows.0.iter()
            .filter_map(|row| match catalog.prepare_line(&row.when) {
                Ok(when) => Some(PreparedMilestone {
                    flag: milestone_flag(&row.id),
                    after: row.after.iter().map(|id| milestone_flag(id)).collect(),
                    when,
                    ask: AuthoredAsk::new("milestone", row.id.as_str()),
                }),
                Err(why) => {
                    error!("milestone `{}` cannot be reached: {why}", row.id);
                    None
                }
            })
            .collect();
    }
}

/// Ask for each milestone that the story can come to now, and record those
/// whose condition holds. A row after another takes one tick more.
pub fn reach_milestones(world: &mut World, mut prepared: Local<PreparedMilestones>) {
    prepared.refresh(world);
    let (Some(save), Some(catalog)) = (world.get_resource::<AmbitionGameSave>(), world.get_resource::<ConditionCatalog>()) else {
        return;
    };
    let has = |flag: &str| save.data().flag(flag);
    let changes: Vec<(String, bool)> = prepared.rows.iter()
        .filter(|row| !has(&row.flag) && row.after.iter().all(|flag| has(flag)))
        .filter(|row| catalog.holds(world, &row.when, None, &row.ask))
        .map(|row| (row.flag.clone(), true))
        .collect();
    if !changes.is_empty() {
        world.write_message(SetFlagsRequested { changes, reply: None, written: None });
    }
}

/// The save of a run that begins at the milestone `id`, and its room.
///
/// It has the milestones up to `id`, the facts that they wait for (the first
/// way that each `when` line can hold) and what their `start` rows add. The
/// cast are where the last row that names each one puts them.
pub fn save_at(
    story: &ambition_persistence::story::Story,
    rooms: &[ambition_platformer2d_world::rooms::RoomSpec],
    id: &str,
) -> Result<(ambition_persistence::save_data::AmbitionGameSaveData, String), String> {
    use ambition_persistence::save_data::{
        AmbitionGameSaveData, PersistedEncounterState, PersistedItem, PersistedOccurrence, PersistedWhereabouts,
    };
    use std::collections::BTreeMap;
    let passed = story.up_to(id);
    let last = passed.last().ok_or_else(|| {
        let known: Vec<&str> = story.milestones.iter().map(|row| row.id.as_str()).collect();
        format!("no milestone has the id `{id}`; the story has {known:?}")
    })?;
    let room_of = |name: &str| rooms.iter().find(|room| room.id == name).ok_or_else(|| format!("milestone `{id}`: there is no room `{name}`"));
    room_of(&last.start.room)?;

    let mut save = AmbitionGameSaveData::default();
    let mut cast: BTreeMap<&str, (&str, &str)> = BTreeMap::new();
    let mut items: BTreeMap<&str, u32> = BTreeMap::new();
    for row in &passed {
        let first = row.when.split(" or ").next().unwrap_or_default();
        for term in first.split(" and ") {
            match term.split_whitespace().collect::<Vec<_>>()[..] {
                ["world.flag_set", fact] => save.set_flag(fact, true),
                ["world.switch_on", switch] => save.set_switch(switch, true),
                ["encounter.cleared", encounter] => save.set_encounter(encounter, PersistedEncounterState::Cleared),
                ["boss.cleared", boss] => save.set_boss(boss, PersistedEncounterState::Cleared),
                ["activity.ended", activity, result] => match (activity.strip_prefix(crate::activities::FIGHT), result) {
                    (Some(fight), "won") => save.set_encounter(fight, PersistedEncounterState::Cleared),
                    (Some(fight), _) => save.set_encounter(fight, PersistedEncounterState::Failed),
                    (None, _) => {
                        for (fact, on) in ambition_persistence::story::activity_ended(&save, activity, result) {
                            save.set_flag(fact, on);
                        }
                    }
                },
                _ => {}
            }
        }
        for fact in &row.start.facts {
            save.set_flag(fact, true);
        }
        for fact in &row.start.over {
            save.set_flag(fact, false);
        }
        save.set_flag(milestone_flag(&row.id), true);
        for (character, room, place) in &row.start.cast {
            cast.insert(character, (room, place));
        }
        for (item, count) in &row.start.items {
            *items.entry(item).or_default() += count;
        }
    }
    if !items.is_empty() {
        save.set_inventory(items.into_iter().map(|(item, count)| PersistedItem::new(item, count)).collect(), 0);
    }
    let mut whereabouts = Vec::new();
    for (character, (room, place)) in cast {
        let present = ambition_platformer2d_actor::body::journey::placements_of(rooms, character, &|fact| save.flag(fact));
        let [one] = present[..] else {
            return Err(format!("milestone `{id}`: `{character}` has {} placements that are present, and a start needs one", present.len()));
        };
        let at = ambition_platformer2d_actor::body::journey::place_feet(room_of(room)?, place, Vec2::ZERO)
            .ok_or_else(|| format!("milestone `{id}`: room `{room}` has no place `{place}` for `{character}`"))?;
        let who = ambition_platformer2d_shared_tangle::sim_id::SimId::placement(one.id.as_str());
        whereabouts.push(PersistedOccurrence::new(
            who.as_str(),
            PersistedWhereabouts::Placed { room: room.to_owned(), x: at.x.round() as i32, y: at.y.round() as i32 },
        ));
    }
    save.set_durable_horizon(whereabouts, Vec::new(), Vec::new());
    Ok((save, last.start.room.clone()))
}

pub struct MilestonesPlugin;

impl Plugin for MilestonesPlugin {
    fn build(&self, app: &mut App) {
        app.publish_condition(reached_descriptor(), reached);
        app.publish_condition(now_descriptor(), now);
        let sim = app.sim_schedule();
        // After the scenes of this tick and before the flags are applied. A
        // room's replay does not ask, as it does not start a scene on a
        // condition: the first live tick after it asks again.
        app.add_systems(
            sim,
            reach_milestones
                .after(Platformer2dSimulationPhase::Cutscene)
                .before(Platformer2dSimulationPhase::GameplayEffects)
                .run_if(|rows: Option<Res<Milestones>>| rows.is_some_and(|rows| !rows.0.is_empty()))
                .run_if(not(resource_exists::<RoomReplay>)),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce as _;

    /// `second` is not asked before `first` is reached, though its condition
    /// holds from the start, and it replaces `first`.
    #[test]
    fn a_milestone_waits_for_the_ones_before_it_and_is_replaced_by_the_next() {
        let mut app = App::new();
        app.add_message::<SetFlagsRequested>()
            .init_resource::<AmbitionGameSave>()
            .publish_condition(crate::world_facts::flag_set_descriptor(), crate::world_facts::flag_set)
            .publish_condition(reached_descriptor(), reached)
            .publish_condition(now_descriptor(), now);
        let row = |id: &str, after: &[&str], when: &str, replaced_by: &[&str]| Milestone {
            id: id.into(),
            after: after.iter().map(|id| (*id).into()).collect(),
            when: format!("world.flag_set {when}"),
            replaced_by: replaced_by.iter().map(|id| (*id).into()).collect(),
            lead: None,
            start: ambition_persistence::story::MilestoneStart { room: "room".into(), facts: vec![], over: vec![], cast: vec![], items: vec![] },
        };
        app.insert_resource(Milestones(vec![row("second", &["first"], "b", &[]), row("first", &[], "a", &["second"])]));
        let world = app.world_mut();
        let ask = |world: &World| -> Vec<bool> {
            let catalog = world.resource::<ConditionCatalog>();
            ["story.reached first", "story.now first", "story.now second"].iter()
                .map(|line| catalog.holds(world, &catalog.prepare_line(line).unwrap(), None, &AuthoredAsk::new("test", "story")))
                .collect()
        };
        let tick = |world: &mut World| {
            world.run_system_once(reach_milestones).unwrap();
            let asked: Vec<SetFlagsRequested> = world.resource_mut::<Messages<SetFlagsRequested>>().drain().collect();
            for (flag, on) in asked.into_iter().flat_map(|asked| asked.changes) {
                world.resource_mut::<AmbitionGameSave>().data_mut().set_flag(&flag, on);
            }
        };
        world.resource_mut::<AmbitionGameSave>().data_mut().set_flag("b", true);
        tick(world);
        assert_eq!(ask(world), [false, false, false]);
        world.resource_mut::<AmbitionGameSave>().data_mut().set_flag("a", true);
        tick(world);
        assert_eq!(ask(world), [true, true, false]);
        tick(world);
        assert_eq!(ask(world), [true, false, true]);

        let catalog = world.resource::<ConditionCatalog>();
        let unknown = catalog.ask(world, &catalog.prepare_line("story.now frist").unwrap(), None, &AuthoredAsk::new("test", "story"));
        assert!(matches!(unknown, ConditionOutcome::Unanswerable(_)), "{unknown:?}");
    }
}
