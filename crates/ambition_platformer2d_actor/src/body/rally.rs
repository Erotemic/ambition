//! Rally: a body that fights beside another faction joins that faction's fight
//! in a dangerous room, and goes back to its own mind when the fight ends.
//!
//! ONE CONCERN, and it is a provocation by the fight rather than by a blow. A
//! peaceful body that [`FactionRelations::fights_beside`] the player, in a room
//! authored `dangerous` (`RoomMetadata::dangerous`), takes as its own a foe
//! that has come to blows with the player (the player struck it, or it swings
//! at the player now): the same in-place flip a provocation makes
//! ([`provoke_actor_in_place`](crate::body::actors::provoke_actor_in_place)),
//! so it fights with its own kit and its character's own fighting mind (its
//! provoked policy), and holds a grudge against that foe.
//!
//! A rally is told apart from a provocation by the aggression MODE: a
//! provocation sets `Hostile`, a rally keeps the body's own
//! `RetaliatesWhenHit`. When the rallied body has no foe left, or its foe
//! fights nobody on its side any more, this system ends the feud and restores
//! its authored mind (`BrainCommand::restore_default`), which rebuilds around its authored
//! home. No state of its own: everything it reads and writes already rewinds.
//!
//! Which rooms are dangerous and which factions ally are the game's content.

use std::collections::BTreeSet;

use bevy::prelude::*;

use ambition_characters::actor::{ActorFaction, BodyHealth};
use ambition_characters::control::brain_binding::BrainBinding;
use ambition_combat::components::{
    ActorAggression, ActorDisposition, ActorTarget, AggressionMode, CenteredAabb, Grudge,
};
use ambition_combat::targeting::{effective_faction, FactionRelations};
use ambition_platformer2d_shared_tangle::lifecycle::{
    live_room_of, FeatureSimEntity, InRoomInstance, LiveBodyId, LiveRoomInstance,
};
use ambition_platformer2d_shared_tangle::sim_id::SimId;

use crate::body::BrainCommand;

struct FightParticipant {
    entity: Entity,
    center: ambition_platformer2d_core::Vec2,
    faction: ActorFaction,
    engaged: Option<Entity>,
    id: Option<SimId>,
    room: Option<LiveRoomInstance>,
    blows: Option<Entity>,
}

/// Rally each idle ally in a dangerous room to the nearest foe of its side
/// that has come to blows with its side, and stand each rallied body down when
/// its fight is over. A foe that only watches the player does not start a
/// rally, so an ally stays talkable at its post until there is a fight.
///
/// A body rallies only when it can fight: it has a kit (a melee or ranged
/// verb, or a move) and its character resolves a provoked policy. A body with
/// neither stays out of the fight, as it does when struck. It notices a foe
/// only inside its fighting mind's `aggro_radius`.
#[allow(clippy::type_complexity)]
pub fn rally_allies_to_the_fight(
    mut commands: Commands,
    prepared: ambition_characters::prepared::SessionCast,
    relations: Option<Res<FactionRelations>>,
    room_specs: Option<ambition_platformer2d_world::rooms::LiveRoomSpecs>,
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    mut brain_commands: MessageWriter<BrainCommand>,
    mut sources: Local<Vec<Entity>>,
    // Every body that can be a foe or a foe's quarry, players included.
    bodies: Query<(
        Entity,
        &ActorFaction,
        Option<&ambition_characters::control::DrivingParticipant>,
        Option<&ambition_platformer2d_core::BodyKinematics>,
    )>,
    mut sets: ParamSet<(
    Query<
        (
            Entity,
            &CenteredAabb,
            &ActorFaction,
            Option<&ambition_characters::control::DrivingParticipant>,
            &ActorTarget,
            &BodyHealth,
            Has<ambition_combat::death_rules::OutOfPlay>,
            Option<&ambition_platformer2d_core::DepthPlane>,
            Option<&SimId>,
            Option<&ambition_combat::actor_tuning::ActorPolicy>,
            Option<&ActorAggression>,
            ambition_combat::moveset::MeleeSwingQuery,
        ),
        With<FeatureSimEntity>,
    >,
    Query<
        (
            Entity,
            &SimId,
            (Option<&InRoomInstance>, Option<&LiveRoomInstance>),
            &mut ActorAggression,
            &mut ActorDisposition,
            Option<&ambition_characters::brain::ActionSet>,
            Option<&ambition_combat::moveset::ActorMoveset>,
            &ambition_combat::actor_tuning::ActorConfig,
            &ambition_combat::components::ActorIdentity,
            &ambition_platformer2d_core::BodyAbilities,
            &ambition_characters::actor::CharacterForm,
            Option<&BrainBinding>,
            Option<(&CenteredAabb, &BodyHealth, Has<ActorTarget>, Option<&ambition_platformer2d_core::DepthPlane>)>,
            (Option<&crate::body::visit::Visit>, Option<&crate::body::errand::Errand>),
        ),
        (
            With<FeatureSimEntity>,
            // A driven body fights as its driver decides.
            Without<ambition_characters::control::DrivingParticipant>,
            Without<ambition_combat::death_rules::OutOfPlay>,
        ),
    >,
    Query<
        (Entity, Option<&ActorTarget>, Option<&ActorAggression>, Option<&BrainBinding>),
        (With<FeatureSimEntity>, Or<(With<ActorTarget>, With<BrainBinding>)>),
    >,
    )>,
) {
    let Some(relations) = relations else {
        return;
    };
    // A rally can start with a target or grudge. A prior rally can end after both clear.
    sources.clear();
    let mut rallied = false;
    for (entity, target, aggression, binding) in &sets.p2() {
        if target.is_some_and(|target| {
            target.entity.is_some() || aggression.and_then(|agg| agg.grudge).and_then(Grudge::body).is_some()
        }) {
            sources.push(entity);
        }
        rallied |= binding.is_some_and(BrainBinding::is_provoked)
            && aggression.is_some_and(|agg| matches!(agg.mode, AggressionMode::RetaliatesWhenHit { .. }));
    }
    if sources.is_empty() && !rallied {
        return;
    }
    // The foes this tick, in canonical order, so a tie in distance is decided
    // by stable identity and not by `Entity` (which a rewind does not keep).
    let mut candidates: Vec<_> = sets
        .p0()
        .iter_many(sources.iter().copied())
        .filter_map(|(entity, aabb, faction, driver, target, hp, out_of_play, plane, id, policy, aggression, swing)| {
            let grudge = aggression.and_then(|aggression| aggression.grudge?.body());
            if ambition_combat::util::body_is_untouchable(Some(hp), out_of_play, plane) {
                return None;
            }
            // Whom this body is fighting NOW: its target, when the target is
            // inside its own notice range. A foe that only points at a player
            // across the room is not in a fight yet.
            let engaged = target.entity.and_then(|quarry| {
                let (_, _, _, kin) = bodies.get(quarry).ok()?;
                let notice = policy?.0.aggro_radius;
                (kin?.pos.distance_squared(aabb.center) <= notice * notice).then_some(quarry)
            });
            // Whom it has come to blows with: the body its grudge names (a
            // body that struck it), or its quarry while it swings at it.
            let blows = grudge.or_else(|| engaged.filter(|_| swing.swing().is_some()));
            if engaged.is_none() && blows.is_none() {
                return None;
            }
            Some(FightParticipant {
                entity,
                center: aabb.center,
                faction: effective_faction(*faction, driver),
                engaged,
                id: id.cloned(),
                room: rooms.of(entity),
                blows,
            })
        })
        .collect();
    candidates.sort_by(|a, b| match (&a.id, &b.id) {
        (Some(x), Some(y)) => x.cmp(y),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => a.entity.cmp(&b.entity),
    });
    let recruit_rooms = room_specs.as_ref().map_or_else(BTreeSet::new, |specs| {
        let mut fighting_rooms: BTreeSet<_> = candidates
            .iter()
            .filter(|candidate| candidate.blows.is_some())
            .filter_map(|candidate| candidate.room)
            .collect();
        fighting_rooms.retain(|room| {
            specs.definition_in(*room)
                .is_some_and(|definition| specs.rooms().spec(definition).metadata.dangerous)
        });
        fighting_rooms
    });
    if recruit_rooms.is_empty() && !rallied {
        return;
    }
    let faction_of = |entity: Entity| {
        bodies
            .get(entity)
            .ok()
            .map(|(_, faction, driver, _)| effective_faction(*faction, driver))
    };

    // Each foe a rallied body fights, and that body: the foe turns on it.
    let mut answered: Vec<(Entity, Entity)> = Vec::new();
    for (
        entity,
        sim_id,
        (stamp, root),
        mut aggression,
        mut disposition,
        repertoire,
        moveset,
        config,
        identity,
        abilities,
        worn,
        binding,
        receiver,
        (visit, errand),
    ) in &mut sets.p1()
    {
        // A rally keeps the body's own retaliation mode; a passive body never
        // fights, and a provoked one (`Hostile`) is provocation's.
        if !matches!(aggression.mode, AggressionMode::RetaliatesWhenHit { .. }) {
            continue;
        }
        let rallied = binding.is_some_and(BrainBinding::is_provoked);

        // THE FIGHT IS OVER: targeting found no foe and stood it down, or
        // its foe fights nobody on its side any more. Its feud ends with the
        // fight, and its authored mind comes back.
        let self_faction = faction_of(entity);
        let foe_still_fights = || aggression.grudge.and_then(Grudge::body).is_some_and(|foe| {
            candidates.iter().any(|candidate| {
                candidate.entity == foe
                    && candidate.engaged.is_some_and(|quarry| {
                        quarry == entity
                            || self_faction
                                .and_then(|me| relations.fights_beside(me, candidate.faction))
                                .is_some_and(|side| faction_of(quarry) == Some(side))
                    })
            })
        });
        if rallied && (disposition.is_peaceful() || !foe_still_fights()) {
            aggression.grudge = None;
            aggression.target = None;
            brain_commands.write(BrainCommand::restore_default(LiveBodyId::new(
                sim_id.clone(),
                live_room_of(stamp, root),
            )));
            continue;
        }
        if rallied {
            if let Some(foe) = aggression.grudge.and_then(Grudge::body) {
                answered.push((foe, entity));
            }
            continue;
        }
        if !disposition.is_peaceful() || recruit_rooms.is_empty() {
            continue;
        }
        // A body on its way (a visit or an errand not yet ended: a journey's
        // leg, a scene's walk) is not idle. It keeps to its way and does not
        // join the fight.
        let on_its_way = visit.is_some_and(|visit| visit.outcome == crate::body::visit::VisitOutcome::Pending)
            || errand.is_some_and(|errand| errand.outcome == crate::body::errand::ErrandOutcome::Pending);
        if on_its_way {
            continue;
        }

        let Some(self_room) = rooms.of(entity).filter(|room| recruit_rooms.contains(room)) else {
            continue;
        };
        let has_kit = repertoire.is_some_and(|set| set.melee.is_some() || set.ranged.is_some())
            || moveset.is_some_and(|moveset| !moveset.0.moves.is_empty());
        if !has_kit {
            continue;
        }
        let Some(policy) = prepared.get().and_then(|registry| {
            ambition_platformer2d_actor_spawn::brain_builders::authored_provoked_policy(
                registry,
                worn.id(),
            )
        }) else {
            continue;
        };
        let Some(self_faction) = self_faction else {
            continue;
        };
        let Some((aabb, hp, true, plane)) = receiver else {
            continue;
        };
        if ambition_combat::util::body_is_untouchable(Some(hp), false, plane) {
            continue;
        }
        let reach_sq = policy.0.aggro_radius * policy.0.aggro_radius;

        // The nearest foe of its side, in its room and in its notice range,
        // that is fighting its side now.
        let mut best: Option<(Entity, f32)> = None;
        for candidate in &candidates {
            if candidate.entity == entity || candidate.room != Some(self_room) {
                continue;
            }
            let Some(side) = relations.fights_beside(self_faction, candidate.faction) else {
                continue;
            };
            // A FIGHT, not a foe in sight: the foe and the side have come to
            // blows. A foe that only watches the player leaves the ally
            // talkable at its post.
            if candidate.blows.and_then(faction_of) != Some(side) {
                continue;
            }
            let d = candidate.center.distance_squared(aabb.center);
            if d > reach_sq || best.is_some_and(|(_, best_d)| d >= best_d) {
                continue;
            }
            best = Some((candidate.entity, d));
        }
        let Some((foe, _)) = best else {
            continue;
        };

        aggression.target = Some(foe);
        aggression.grudge = Some(Grudge::Body(foe));
        answered.push((foe, entity));
        crate::body::actors::provoke_actor_in_place(
            &mut commands,
            entity,
            (config, identity, abilities.abilities),
            &mut disposition,
            repertoire,
            Some(policy),
        );
    }

    // A foe fights back. Its own side's foes are the player's side, so without
    // a grudge it hunts only the player and never answers the body that came
    // to blows with it: it now takes the nearer of the two. A foe that already
    // holds a grudge keeps it.
    let mut bodies = sets.p1();
    for (foe, ally) in answered {
        if let Ok((_, _, _, mut aggression, ..)) = bodies.get_mut(foe) {
            if aggression.grudge.is_none() && matches!(aggression.mode, AggressionMode::Hostile) {
                aggression.grudge = Some(Grudge::Body(ally));
            }
        }
    }
}
