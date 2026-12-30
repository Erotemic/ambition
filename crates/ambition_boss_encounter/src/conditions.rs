//! Authored boss conditions: "did the player beat this one?"
//!
//! The boss capability publishes its own route- and dialogue-facing
//! vocabulary, from its own plugin, beside the systems that write the fact.
//!
//! This condition reads the save directly and is the only answer to the
//! question. Do not add a per-frame mirror of this fact for a bespoke Yarn
//! function: two mechanisms answering one question is a second authority.
//! (`world.flag_set` and `quest.active` follow the same rule.)
//!
//! This is not `encounter.cleared`. `encounters` (`PersistedEncounter`) and
//! `bosses` (`PersistedBossDefeat`) are separate save fields with separate
//! accessors.

use ambition_persistence::save_data::PersistedEncounterState;
use ambition_authored_logic::{
    AuthoredArg, ConditionDescriptor, ConditionId, ConditionOutcome, ParamKind, ParamSpec, WhyNot,
};
use ambition_platformer2d_shared_tangle::lifecycle::{HeldSaveWrites, LiveRoomInstance, SaveBit};
use ambition_platformer2d_world::rooms::RoomSet;
use bevy::prelude::World;

/// The domain segment every condition in this file is published under.
pub const DOMAIN: &str = "boss";

const BOSS: ParamSpec = ParamSpec {
    name: "boss",
    kind: ParamKind::Name,
    summary: "the boss id, as the authored placement and the save spell it",
};

/// `boss.cleared(boss)` — has this boss been beaten?
pub fn cleared_descriptor() -> ConditionDescriptor {
    ConditionDescriptor {
        id: ConditionId::new(DOMAIN, "cleared"),
        summary: "true once the named boss has been defeated, as the save records it",
        params: &[BOSS],
    }
}

/// `boss.cleared` — see [`cleared_descriptor`].
///
/// One named state, not `state_is(boss, state)`: `Failed` and `Untouched`
/// are both "not beaten" to a door or a line of dialogue, and a generic
/// accessor would become a key-value fact database. Add another named
/// question when something needs another state.
///
/// "Not recorded" is also what a nonexistent boss id looks like, so a typo
/// would be `NotSatisfied` forever. Boss progress is keyed only by stable
/// authored encounter/placement ids, and content validation guards this:
/// `every_authored_boss_cleared_call_names_a_real_boss_placement` resolves
/// each authored argument through `boss_placement_id` (the production function
/// `convert_boss_spawn` uses), so a behavior id fails; a Python alias guard
/// catches other typos.
///
/// So this evaluator is permissive on purpose: the roster is in the authored
/// worlds, not in any resource this `&World` can reach, and the check runs
/// where the roster is.
///
/// An unrecorded boss is `NotSatisfied`, not `Unanswerable`: the save
/// reconstructs a missing row as `Untouched`, so absence is a real state. Only
/// a missing save layer is unanswerable.
pub fn cleared(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    let Some(boss) = args[0].as_name() else {
        return ConditionOutcome::unanswerable("`boss` must be a name");
    };
    let Some(save) = world.get_resource::<ambition_persistence::save::AmbitionGameSave>() else {
        return ConditionOutcome::unanswerable(
            "no save layer is installed in this composition, so no boss outcome is recorded",
        );
    };
    let state = save.data().boss(boss);
    ConditionOutcome::from_bool(state == PersistedEncounterState::Cleared, || {
        WhyNot::new(
            "boss.cleared",
            boss,
            match state {
                PersistedEncounterState::Untouched => "it has never been beaten",
                PersistedEncounterState::Failed => "the last attempt ended in a death",
                PersistedEncounterState::Cleared => unreachable!("that is the satisfied arm"),
            },
        )
    })
}

/// `boss.cleared` as the live room `room` reads it: the defeat it holds of
/// its own until it settles (rewound with the room), else the save's. The
/// form a room's gate and a room's scene ask.
pub fn cleared_in(world: &World, room: LiveRoomInstance, args: &[AuthoredArg]) -> ConditionOutcome {
    let Some(boss) = args[0].as_name() else {
        return ConditionOutcome::unanswerable("`boss` must be a name");
    };
    let Some(state) = cleared_as_read(world, Some(room), boss) else {
        return ConditionOutcome::unanswerable("no save layer is installed in this composition, so no boss outcome is recorded");
    };
    ConditionOutcome::from_bool(state.0, || WhyNot::new("boss.cleared", boss, state.1))
}

/// Whether `boss` is cleared as `room` reads it (or as the save has it,
/// with no room), and, when it is not, why. `None` without a save.
fn cleared_as_read(world: &World, room: Option<LiveRoomInstance>, boss: &str) -> Option<(bool, &'static str)> {
    let save = world.get_resource::<ambition_persistence::save::AmbitionGameSave>()?;
    let state = save.data().boss(boss);
    let held = room.zip(world.get_resource::<HeldSaveWrites>()).and_then(|(room, held)| {
        held.own(room, &SaveBit::BossCleared { placement: boss.to_owned(), defeat_quest: None })
    });
    Some(match held {
        Some(true) => (true, ""),
        Some(false) => (false, "this room took its defeat back"),
        None => (state == PersistedEncounterState::Cleared, match state {
            PersistedEncounterState::Untouched => "it has never been beaten",
            PersistedEncounterState::Failed => "the last attempt ended in a death",
            PersistedEncounterState::Cleared => "",
        }),
    })
}

/// `boss.encounter_won(boss)` — is the fight that starts at this boss won?
pub fn encounter_won_descriptor() -> ConditionDescriptor {
    ConditionDescriptor {
        id: ConditionId::new(DOMAIN, "encounter_won"),
        summary: "true once the named boss and every boss that wakes after it (its fight, as the rooms author it) are beaten; \
                  asked in a room, as that room reads them",
        params: &[BOSS],
    }
}

/// `boss.encounter_won` — see [`encounter_won_descriptor`]. The fight is
/// the authored succession ([`RoomSet::boss_succession_from`]): a boss that
/// wakes after another is part of its fight, and an escort falls with the one
/// it escorts, so a consumer asks one question of the fight rather than
/// listing its members. Actors that are not bosses of it (the giants a boss
/// fights beside) are not members.
pub fn encounter_won(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    encounter_won_as_read(world, None, args)
}

/// `boss.encounter_won` as the live room `room` reads each member's defeat.
pub fn encounter_won_in(world: &World, room: LiveRoomInstance, args: &[AuthoredArg]) -> ConditionOutcome {
    encounter_won_as_read(world, Some(room), args)
}

fn encounter_won_as_read(world: &World, room: Option<LiveRoomInstance>, args: &[AuthoredArg]) -> ConditionOutcome {
    let Some(boss) = args[0].as_name() else {
        return ConditionOutcome::unanswerable("`boss` must be a name");
    };
    let Some(fight) = world
        .try_query_filtered::<&RoomSet, bevy::prelude::With<ambition_platformer2d_shared_tangle::lifecycle::SessionRoot>>()
        .and_then(|mut rooms| rooms.iter(world).next().map(|rooms| rooms.boss_succession_from(boss)))
    else {
        return ConditionOutcome::unanswerable("no session holds the rooms, so no fight is authored");
    };
    for member in &fight {
        let Some((cleared, why)) = cleared_as_read(world, room, member) else {
            return ConditionOutcome::unanswerable("no save layer is installed in this composition, so no boss outcome is recorded");
        };
        if !cleared {
            return ConditionOutcome::NotSatisfied(WhyNot::new("boss.encounter_won", boss, format!("{member}: {why}")));
        }
    }
    ConditionOutcome::Satisfied
}

/// `boss.engaged(boss)` — has this boss come out of its sleep and its intro?
pub fn engaged_descriptor() -> ConditionDescriptor {
    ConditionDescriptor {
        id: ConditionId::new(DOMAIN, "engaged"),
        summary: "true once the named boss fights (it has left its sleep and its intro) or has been defeated",
        params: &[BOSS],
    }
}

/// `boss.engaged` — see [`engaged_descriptor`]. A wall the boss breaks open
/// when it starts to fight (the Inugami's, out of the throne room) waits on
/// it: it stands while the boss sleeps or plays its intro, and stays open once
/// the boss is beaten. A room built again builds the boss asleep, so the wall
/// stands again.
///
/// The fight is the boss's live body (`BossEncounter`) in a phase after its
/// intro; the defeat is the save's record, as `boss.cleared` reads it.
pub fn engaged(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    let Some(boss) = args[0].as_name() else {
        return ConditionOutcome::unanswerable("`boss` must be a name");
    };
    let beaten = world
        .get_resource::<ambition_persistence::save::AmbitionGameSave>()
        .is_some_and(|save| save.data().boss(boss) == PersistedEncounterState::Cleared);
    let fighting = world.try_query::<(&crate::BossConfig, &crate::BossEncounter)>().is_some_and(|mut bosses| {
        bosses.iter(world).any(|(config, status)| {
            config.id == boss
                && !matches!(
                    status.encounter_phase(),
                    crate::BossEncounterPhase::Dormant | crate::BossEncounterPhase::Intro
                )
        })
    });
    ConditionOutcome::from_bool(beaten || fighting, || WhyNot::new("boss.engaged", boss, "it sleeps, or plays its intro"))
}

/// `boss.past_first_phase(boss)` — has this boss been driven out of its first
/// phase?
pub fn past_first_phase_descriptor() -> ConditionDescriptor {
    ConditionDescriptor {
        id: ConditionId::new(DOMAIN, "past_first_phase"),
        summary: "true once the named boss fights its second phase or later, or has been defeated",
        params: &[BOSS],
    }
}

/// `boss.past_first_phase` — see [`past_first_phase_descriptor`]. A wall the
/// boss breaks open when you have hurt it enough (the Inugami's, out of the
/// throne room: Jon, 2026-10-22, "You shouldn't be able to move into a chase
/// zone until you damage him enough in phase 1") waits on it. It stands through
/// the boss's transition, which is the boss breaking it, and opens when the
/// second phase starts; it stays open once the boss is beaten.
pub fn past_first_phase(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    let Some(boss) = args[0].as_name() else {
        return ConditionOutcome::unanswerable("`boss` must be a name");
    };
    let beaten = world
        .get_resource::<ambition_persistence::save::AmbitionGameSave>()
        .is_some_and(|save| save.data().boss(boss) == PersistedEncounterState::Cleared);
    let past = world.try_query::<(&crate::BossConfig, &crate::BossEncounter)>().is_some_and(|mut bosses| {
        bosses.iter(world).any(|(config, status)| {
            config.id == boss
                && matches!(
                    status.encounter_phase(),
                    crate::BossEncounterPhase::Phase2
                        | crate::BossEncounterPhase::Stagger
                        | crate::BossEncounterPhase::Enrage
                        | crate::BossEncounterPhase::Death
                )
        })
    });
    ConditionOutcome::from_bool(beaten || past, || {
        WhyNot::new("boss.past_first_phase", boss, "it is asleep, or in its first phase or its transition")
    })
}

/// `boss.at_rest(boss)` — is this boss not fighting: asleep, or beaten?
pub fn at_rest_descriptor() -> ConditionDescriptor {
    ConditionDescriptor {
        id: ConditionId::new(DOMAIN, "at_rest"),
        summary: "true while the named boss sleeps or once it has been defeated: false from its intro to its fall",
        params: &[BOSS],
    }
}

/// `boss.at_rest` — see [`at_rest_descriptor`]. A wall that seals an arena
/// waits on it: open while the boss sleeps (the player walks in), shut from
/// its intro until it falls (a knockback cannot carry the player out by the
/// way in), and open again once it is beaten. A room built again builds the
/// boss asleep, so a run that died mid-fight finds the way open.
///
/// It is a fact about the live body and the save, not the negation of
/// [`engaged`]: with no live body of that boss (its room not built) it is at
/// rest.
pub fn at_rest(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    let Some(boss) = args[0].as_name() else {
        return ConditionOutcome::unanswerable("`boss` must be a name");
    };
    let beaten = world
        .get_resource::<ambition_persistence::save::AmbitionGameSave>()
        .is_some_and(|save| save.data().boss(boss) == PersistedEncounterState::Cleared);
    let fighting = world.try_query::<(&crate::BossConfig, &crate::BossEncounter)>().is_some_and(|mut bosses| {
        bosses.iter(world).any(|(config, status)| {
            config.id == boss
                && !matches!(
                    status.encounter_phase(),
                    crate::BossEncounterPhase::Dormant | crate::BossEncounterPhase::Death
                )
        })
    });
    ConditionOutcome::from_bool(beaten || !fighting, || WhyNot::new("boss.at_rest", boss, "it is fighting"))
}

/// Publishes the boss domain's conditions.
///
/// One plugin for one registration line, matching the world-fact, inventory,
/// body and encounter domains: composition adds it, and nothing else in the
/// engine learns that a boss can be asked whether it was beaten.
pub struct BossConditionsPlugin;

fn revivable(world: &World, room: Option<LiveRoomInstance>, placement: &str) -> Result<(), &'static str> {
    use ambition_platformer2d_shared_tangle::lifecycle::session_world_component;
    use ambition_platformer2d_world::rooms::RoomSet;
    let rooms = session_world_component::<RoomSet>(world).ok_or("No active world.")?;
    for id in rooms.boss_succession_from(placement) {
        let owner = rooms.rooms().iter().find(|r| r.boss_spawns.iter().any(|spawn| spawn.id == id))
            .ok_or("No such boss placement.")?;
        if !owner.metadata.practice {
            return Err("Only a practice boss can return.");
        }
    }
    match cleared_as_read(world, room, placement) {
        Some((true, _)) => Ok(()),
        _ => Err("The boss has not been defeated."),
    }
}

fn can_revive(world: &World, room: Option<LiveRoomInstance>, args: &[AuthoredArg]) -> ConditionOutcome {
    let Some(id) = args.first().and_then(AuthoredArg::as_name) else {
        return ConditionOutcome::unanswerable("Give the boss placement.");
    };
    match revivable(world, room, id) {
        Ok(()) => ConditionOutcome::Satisfied,
        Err(why) => ConditionOutcome::NotSatisfied(WhyNot::new("boss.can_revive", id, why)),
    }
}


impl bevy::prelude::Plugin for BossConditionsPlugin {
    fn build(&self, app: &mut bevy::prelude::App) {
        use ambition_authored_logic::{CommandDescriptor, CommandId, CommandOutcome, PublishCommand, PublishCondition};
        use bevy::ecs::system::RunSystemOnce;
        app.publish_room_condition(ConditionDescriptor {
            id: ConditionId::new(DOMAIN, "can_revive"),
            params: &[BOSS],
            summary: "true for a defeated practice boss",
        }, |world, args| can_revive(world, None, args), |world, room, args| can_revive(world, Some(room), args));
        app.publish_command(CommandDescriptor {
            id: CommandId::new(DOMAIN, "revive"),
            params: &[BOSS],
            summary: "restore a defeated practice boss and its successors",
        }, |world, args, context| {
            let Some(id) = args.first().and_then(AuthoredArg::as_name) else {
                return CommandOutcome::refused("Give the boss placement.");
            };
            let room = context.room;
            if let Err(why) = revivable(world, room, id) { return CommandOutcome::refused(why) }
            let id = id.to_owned();
            match world.run_system_once(move |mut lives: crate::life_switch::BossLife| lives.set(&id, true, room)) {
                Ok(()) => CommandOutcome::Done,
                Err(error) => CommandOutcome::refused(error.to_string()),
            }
        });
        app.publish_room_condition(cleared_descriptor(), cleared, cleared_in);
        app.publish_room_condition(encounter_won_descriptor(), encounter_won, encounter_won_in);
        app.publish_condition(engaged_descriptor(), engaged);
        app.publish_condition(past_first_phase_descriptor(), past_first_phase);
        app.publish_condition(at_rest_descriptor(), at_rest);
    }
}

#[cfg(test)]
mod tests;
