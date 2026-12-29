//! Rally: a body helps an ally in a dangerous room and returns to its own
//! policy when the fight ends.
//!
//! A body can join a fight against an ally's foe or react when it sees an ally
//! take damage. Both use the body's provoked policy and a grudge against
//! that attacker. A rally keeps `RetaliatesWhenHit`; direct provocation sets
//! `Hostile`. The game's room metadata and faction relations control
//! eligibility. A follower (`actor.follow`) helps its leader in any room
//! (`body/companion.rs`).
//!
//! A town defends itself: when a foe of its side strikes a resident, each
//! resident who sees it and can fight joins, in any room. A blow of the
//! player's side is not such an attack.

use std::collections::{BTreeMap, BTreeSet};

use bevy::prelude::*;

use ambition_characters::actor::{ActorFaction, BodyHealth};
use ambition_characters::control::brain_binding::BrainBinding;
use ambition_characters::perception::Viewport;
use ambition_combat::components::{
    ActorAggression, ActorDisposition, ActorTarget, AggressionMode, CenteredAabb, Grudge,
};
use ambition_combat::death_rules::OutOfPlay;
use ambition_combat::events::HitSource;
use ambition_combat::targeting::{effective_faction, FactionRelations};
use ambition_damage::{BodyHitResolution, BodyHitResolved};
use ambition_platformer2d_core::{BodyKinematics, DepthPlane, Vec2, replay_messages::ReplayMessageReader};
use ambition_platformer2d_shared_tangle::lifecycle::{
    live_room_of, FeatureSimEntity, InRoomInstance, LiveBodyId, LiveRoomInstance,
};
use ambition_platformer2d_shared_tangle::sim_id::SimId;

use crate::body::BrainCommand;

const WITNESSED_THREAT_TICKS: u64 = 180;

#[derive(Component, Clone)]
pub struct WitnessedThreat {
    until: u64,
}

impl WitnessedThreat {
    pub(crate) fn probe(&self) -> u64 {
        self.until
    }
}

struct WitnessedAttack {
    attacker: Entity,
    attacker_id: SimId,
    attacker_at: Vec2,
    victim: Entity,
    victim_faction: ActorFaction,
    victim_at: Vec2,
    room: LiveRoomInstance,
    /// A foe of the residents' side struck a resident.
    on_the_town: bool,
}

struct FightParticipant {
    entity: Entity,
    center: ambition_platformer2d_core::Vec2,
    faction: ActorFaction,
    engaged: Option<Entity>,
    id: Option<SimId>,
    room: Option<LiveRoomInstance>,
    blows: Option<Entity>,
}

pub fn has_fighting_move(
    repertoire: Option<&ambition_characters::brain::ActionSet>,
    moveset: Option<&ambition_combat::moveset::ActorMoveset>,
) -> bool {
    repertoire.is_some_and(|set| set.melee.is_some() || set.ranged.is_some())
        || moveset.is_some_and(|moveset| !moveset.0.moves.is_empty())
}

/// Rally each idle ally in a dangerous room to the nearest foe of its side
/// that has fought its side or injured a visible ally. Restore its authored
/// policy when the fight ends.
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
    senses: super::perception::SenseExtent,
    tick: Option<Res<ambition_time::SimTick>>,
    witnesses: Option<Res<super::witnesses::ResidentWitnesses>>,
    mut hits: ReplayMessageReader<BodyHitResolved>,
    mut brain_commands: MessageWriter<BrainCommand>,
    mut sources: Local<Vec<Entity>>,
    followers: Query<(Entity, &super::journey::Journey, Option<&super::lead::Company>)>,
    // Every body that can be a foe or a foe's quarry, players included.
    bodies: Query<(
        Entity,
        &ActorFaction,
        Option<&ambition_characters::control::DrivingParticipant>,
        Option<&BodyKinematics>,
        (Option<&SimId>, Option<&BodyHealth>, Has<OutOfPlay>, Option<&DepthPlane>),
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
            (Option<&WitnessedThreat>, Option<&ambition_characters::actor::BodyCombat>,
                Option<&ambition_platformer2d_core::BodyShieldState>),
        ),
        (
            With<FeatureSimEntity>,
            // A driven body fights as its driver decides.
            Without<ambition_characters::control::DrivingParticipant>,
            Without<ambition_combat::death_rules::OutOfPlay>,
        ),
    >,
    Query<
        (Entity, Option<&ActorTarget>, Option<&ActorAggression>, Option<&BrainBinding>, Has<WitnessedThreat>),
        (With<FeatureSimEntity>, Or<(With<ActorTarget>, With<BrainBinding>)>),
    >,
    )>,
) {
    let Some(relations) = relations else {
        hits.read().for_each(drop);
        return;
    };
    let now = tick.as_ref().map(|tick| tick.0);
    let extent = senses.resolve();
    let dangerous = |room| {
        room_specs.as_ref().is_some_and(|specs| {
            specs.definition_in(room)
                .is_some_and(|definition| specs.rooms().spec(definition).metadata.dangerous)
        })
    };
    // Each follower that is with its leader now, and that leader.
    let company: BTreeMap<Entity, Entity> = followers
        .iter()
        .filter_map(|(follower, journey, company)| {
            let leader = super::companion::leader_of(journey)
                .or_else(|| company.filter(|c| !c.catching).map(|c| c.player.as_str()))?;
            let (leader, ..) = bodies.iter().find(|(.., (id, ..))| id.is_some_and(|id| id.as_str() == leader))?;
            (rooms.of(leader).is_some() && rooms.of(leader) == rooms.of(follower)).then_some((follower, leader))
        })
        .collect();
    let leads = |body: Entity| company.values().any(|leader| *leader == body);
    let mut struck = BTreeSet::new();
    let witnessed: Vec<_> = hits.read().filter_map(|hit| {
        if extent.is_none() || Some(hit.observed_at) != now || hit.raw_damage <= 0 {
            return None;
        }
        let hurt = hit.resolution.damage_applied() > 0;
        // A peaceful body takes no damage, and a blow on it is still a blow.
        if !hurt && !matches!(hit.resolution, BodyHitResolution::Protected) {
            return None;
        }
        if hurt {
            struck.insert(hit.body);
        }
        let led = leads(hit.body);
        if !led && !matches!(hit.source, HitSource::Melee | HitSource::Contact) {
            return None;
        }
        let attacker = hit.attacker.filter(|attacker| *attacker != hit.body)?;
        let room = hit.identity.room?;
        if rooms.of(attacker) != Some(room) || rooms.of(hit.body) != Some(room) {
            return None;
        }
        let (_, attacker_faction, attacker_driver, Some(attacker_kin), (Some(attacker_id), health, out_of_play, plane)) = bodies.get(attacker).ok()? else {
            return None;
        };
        if ambition_combat::util::body_is_untouchable(health, out_of_play, plane) {
            return None;
        }
        let (_, faction, driver, Some(victim_kin), _) = bodies.get(hit.body).ok()? else {
            return None;
        };
        let victim_faction = effective_faction(*faction, driver);
        let on_the_town = victim_faction == ActorFaction::Npc
            && relations.fights_beside(victim_faction, effective_faction(*attacker_faction, attacker_driver)).is_some();
        if !(on_the_town || (hurt && (led || dangerous(room)))) {
            return None;
        }
        Some(WitnessedAttack {
            attacker,
            attacker_id: attacker_id.clone(),
            attacker_at: attacker_kin.pos,
            victim: hit.body,
            victim_faction,
            victim_at: victim_kin.pos,
            room,
            on_the_town,
        })
    }).collect();
    // A rally can start with a target or grudge. A prior rally can end after both clear.
    sources.clear();
    let mut rallied = false;
    for (entity, target, aggression, binding, witnessed_threat) in &sets.p2() {
        if target.is_some_and(|target| {
            target.entity.is_some() || aggression.and_then(|agg| agg.grudge).and_then(Grudge::body).is_some()
        }) {
            sources.push(entity);
        }
        rallied |= witnessed_threat || (binding.is_some_and(BrainBinding::is_provoked)
            && aggression.is_some_and(|agg| matches!(agg.mode, AggressionMode::RetaliatesWhenHit { .. })));
    }
    let personal_rooms = witnesses.iter().zip(now).flat_map(|(witnesses, now)| witnesses.active_rooms(now));
    if sources.is_empty() && !rallied && witnessed.is_empty() && personal_rooms.clone().next().is_none() {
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
                let (_, _, _, kin, _) = bodies.get(quarry).ok()?;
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
    let recruit_rooms: BTreeSet<_> = candidates
        .iter()
        .filter(|candidate| candidate.blows.is_some())
        .filter_map(|candidate| candidate.room)
        .chain(witnessed.iter().map(|attack| attack.room))
        .filter(|room| dangerous(*room) || witnessed.iter().any(|attack| attack.on_the_town && attack.room == *room) || company.keys().any(|follower| rooms.of(*follower) == Some(*room)))
        .chain(personal_rooms)
        .collect();
    if recruit_rooms.is_empty() && !rallied {
        return;
    }
    let faction_of = |entity: Entity| {
        bodies
            .get(entity)
            .ok()
            .map(|(_, faction, driver, _, _)| effective_faction(*faction, driver))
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
        (witnessed_threat, combat, shield),
    ) in &mut sets.p1()
    {
        // A rally keeps the body's own retaliation mode; a passive body never
        // fights, and a provoked one (`Hostile`) is provocation's.
        // An order against a faction continues between successive attackers.
        if matches!(aggression.grudge, Some(Grudge::Faction(_)))
            || !matches!(aggression.mode, AggressionMode::RetaliatesWhenHit { .. }) {
            if witnessed_threat.is_some() {
                commands.entity(entity).remove::<WitnessedThreat>();
            }
            continue;
        }
        let rallied = binding.is_some_and(BrainBinding::is_provoked);
        let leader = company.get(&entity).copied();
        let hurt = |limit: fn(&BodyHealth) -> bool| receiver.as_ref().is_some_and(|(_, health, ..)| limit(health));
        let withdraws = leader.is_some() && hurt(super::companion::spent);
        if !rallied && witnessed_threat.is_some() {
            commands.entity(entity).remove::<WitnessedThreat>();
        }

        // THE FIGHT IS OVER: targeting found no foe and stood it down, or
        // its foe fights nobody on its side any more. Its feud ends with the
        // fight, and its authored mind comes back.
        let self_faction = faction_of(entity);
        let recent_attack = witnessed_threat.zip(now).is_some_and(|(threat, now)| threat.until > now)
            && aggression.grudge.and_then(Grudge::body).is_some_and(|foe| {
                bodies.get(foe).is_ok_and(|(_, _, _, _, (_, health, out_of_play, plane))| {
                    let room = rooms.of(entity);
                    room.is_some() && room == rooms.of(foe)
                        && !ambition_combat::util::body_is_untouchable(health, out_of_play, plane)
                })
            });
        let foe_still_fights = || aggression.grudge.and_then(Grudge::body).is_some_and(|foe| {
            candidates.iter().any(|candidate| {
                candidate.entity == foe
                    && candidate.engaged.is_some_and(|quarry| {
                        quarry == entity
                            || (self_faction.is_some() && faction_of(quarry) == self_faction)
                            || self_faction
                                .and_then(|me| relations.fights_beside(me, candidate.faction))
                                .is_some_and(|side| faction_of(quarry) == Some(side))
                    })
            })
        });
        if rallied && (withdraws || disposition.is_peaceful() || (!recent_attack && !foe_still_fights())) {
            aggression.grudge = None;
            aggression.target = None;
            commands.entity(entity).remove::<WitnessedThreat>();
            brain_commands.write(BrainCommand::restore_default(LiveBodyId::new(
                sim_id.clone(),
                live_room_of(stamp, root),
            )));
            continue;
        }
        if rallied {
            if witnessed_threat.is_some() && !recent_attack {
                commands.entity(entity).remove::<WitnessedThreat>();
            }
            if let Some(foe) = aggression.grudge.and_then(Grudge::body) {
                answered.push((foe, entity));
            }
            continue;
        }
        if !disposition.is_peaceful() || recruit_rooms.is_empty() || (leader.is_some() && !hurt(super::companion::fit)) {
            continue;
        }
        // A journey keeps its destination while the body fights. Other
        // visits and errands have no such resume point.
        // A resident leaves its own day's plan for a town under attack.
        let town_attacked = rooms.of(entity).is_some_and(|room| witnessed.iter().any(|attack| attack.on_the_town && attack.room == room));
        let busy = visit.is_some_and(|visit| {
            visit.owner != super::visit::VisitOwner::Journey
                && !(town_attacked && matches!(visit.owner, super::visit::VisitOwner::Life { .. }))
                && visit.outcome == super::visit::VisitOutcome::Pending
        }) || errand.is_some_and(|errand| errand.outcome == super::errand::ErrandOutcome::Pending);
        let Some(self_room) = rooms.of(entity).filter(|room| recruit_rooms.contains(room)) else {
            continue;
        };
        if !has_fighting_move(repertoire, moveset) {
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
        let can_help = extent
            .filter(|_| !combat.is_some_and(|combat| combat.is_knocked()))
            .filter(|_| !shield.is_some_and(|shield| shield.active))
            .filter(|_| !struck.contains(&entity));
        let personal_foe = can_help.zip(witnesses.as_ref()).zip(now).and_then(|((extent, witnesses), now)| {
            let view = Viewport::around(aabb.center, extent);
            let mut sources = witnesses.sources(worn.id(), self_room, now).peekable();
            sources.peek()?;
            let sources: BTreeSet<_> = sources.collect();
            bodies.iter().filter_map(|(foe, _, _, kin, (id, health, out_of_play, plane))| {
                let id = id?;
                let at = kin?.pos;
                let distance = at.distance_squared(aabb.center);
                (sources.contains(id.as_str()) && rooms.of(foe) == Some(self_room)
                    && !ambition_combat::util::body_is_untouchable(health, out_of_play, plane)
                    && view.contains(at) && distance <= reach_sq).then_some((distance, id, foe))
            }).min_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(b.1))).map(|(_, _, foe)| foe)
        });
        if personal_foe.is_none() && (busy || !(leader.is_some() || town_attacked || dangerous(self_room))) {
            continue;
        }
        let seen_foe = personal_foe.or_else(|| can_help.and_then(|extent| {
                let view = Viewport::around(aabb.center, extent);
                witnessed.iter().filter(|attack| {
                    attack.room == self_room && (Some(attack.victim) == leader || attack.on_the_town || dangerous(self_room)) && attack.attacker != entity && attack.victim != entity
                        && relations.is_allied(self_faction, attack.victim_faction)
                        && view.contains(attack.attacker_at) && view.contains(attack.victim_at)
                        && aabb.center.distance_squared(attack.attacker_at) <= reach_sq
                }).min_by(|a, b| {
                    aabb.center.distance_squared(a.attacker_at)
                        .total_cmp(&aabb.center.distance_squared(b.attacker_at))
                        .then_with(|| a.attacker_id.cmp(&b.attacker_id))
                }).map(|attack| attack.attacker)
            }));

        // The nearest foe of its side, in its room and in its notice range,
        // that is fighting its side now. A follower takes the foe of its
        // leader first.
        let mut best: Option<(Entity, (bool, f32))> = None;
        for candidate in candidates.iter().filter(|_| seen_foe.is_none()) {
            if candidate.entity == entity || candidate.room != Some(self_room) {
                continue;
            }
            let Some(side) = relations.fights_beside(self_faction, candidate.faction) else {
                continue;
            };
            // A FIGHT, not a foe in sight: the foe and the side have come to
            // blows. A foe that only watches the player leaves the ally
            // talkable at its post.
            let elsewhere = leader.is_none() || candidate.blows != leader;
            if elsewhere && (candidate.blows.and_then(faction_of) != Some(side) || !dangerous(self_room)) {
                continue;
            }
            let d = candidate.center.distance_squared(aabb.center);
            if d > reach_sq || best.is_some_and(|(_, best)| (elsewhere, d) >= best) {
                continue;
            }
            best = Some((candidate.entity, (elsewhere, d)));
        }
        let Some(foe) = seen_foe.or_else(|| best.map(|(foe, _)| foe)) else {
            continue;
        };

        aggression.target = Some(foe);
        aggression.grudge = Some(Grudge::Body(foe));
        if let Some(now) = now.filter(|_| seen_foe.is_some()) {
            commands.entity(entity).insert(WitnessedThreat { until: now.saturating_add(WITNESSED_THREAT_TICKS) });
        }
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

/// Keep one body of a party that clears its road in the fight it should be in.
/// Call it at the party's own pace, for each body that is out with it.
///
/// - A body with no fight, in a dangerous room, takes on the nearest foe of
///   its side that it can notice (its fighting mind's `aggro_radius`). From
///   there the fight is a rally: [`rally_allies_to_the_fight`] keeps it while
///   the foe answers, and the body goes back to its journey after it.
/// - While it fights, its own or a rally's fight, a blow leaves it at least
///   one health ([`FightRole::Survivor`]): a party goes home hurt, and an
///   outing does not kill a resident for good.
///
/// Answers the foe it took on this time.
pub fn keep_clearing_the_road(world: &mut World, body: Entity, members: &[Entity], companions: &[Entity]) -> Option<Entity> {
    use super::direction::{FightRole, Fighting};
    let entity = world.get_entity(body).ok()?;
    if entity.contains::<ambition_characters::control::DrivingParticipant>() || entity.contains::<OutOfPlay>() {
        return None;
    }
    let aggression = entity.get::<ActorAggression>()?;
    if !matches!(aggression.mode, AggressionMode::RetaliatesWhenHit { .. }) {
        return None;
    }
    let feud = aggression.grudge.and_then(Grudge::body);
    let rallied = entity.get::<BrainBinding>().is_some_and(BrainBinding::is_provoked);
    let kept = entity.get::<Fighting>().map(|fight| (fight.role, fight.reply.is_some(), fight.foe.clone()));
    let foe_id = feud.and_then(|foe| world.get::<SimId>(foe).cloned());
    match (kept, foe_id.filter(|_| rallied)) {
        // A scene's own fight.
        (Some((role, reply, _)), _) if reply || role != FightRole::Survivor => return None,
        (Some((.., foe)), Some(now)) if foe == now => return None,
        (_, Some(foe)) => {
            world.entity_mut(body).insert(Fighting { role: FightRole::Survivor, foe, reply: None });
            return None;
        }
        // The rally is over, so its protection is.
        (Some(_), None) => {
            world.entity_mut(body).remove::<Fighting>();
        }
        (None, None) => {}
    }
    if rallied || feud.is_some() {
        return None;
    }

    let entity = world.entity(body);
    let health = entity.get::<BodyHealth>()?;
    let busy = entity.contains::<super::errand::Errand>()
        || entity.get::<super::visit::Visit>().is_some_and(|visit| {
            visit.owner != super::visit::VisitOwner::Journey && visit.outcome == super::visit::VisitOutcome::Pending
        })
        || entity.get::<ambition_characters::actor::BodyCombat>().is_some_and(|combat| combat.is_knocked());
    if busy || !health.alive() || !super::companion::fit(health)
        || !entity.get::<ActorDisposition>()?.is_peaceful()
        || !has_fighting_move(entity.get(), entity.get())
        || !ambition_platformer2d_world::rooms::live_room_spec_of(world, body)?.metadata.dangerous
    {
        return None;
    }
    let policy = ambition_characters::prepared::session_cast(world).and_then(|cast| {
        ambition_platformer2d_actor_spawn::brain_builders::authored_provoked_policy(
            cast,
            entity.get::<ambition_characters::actor::CharacterForm>()?.id(),
        )
    })?;
    let relations = world.get_resource::<FactionRelations>()?.clone();
    let (side, here) = (*entity.get::<ActorFaction>()?, entity.get::<BodyKinematics>()?.pos);
    let room = live_room_of(entity.get(), entity.get())?;
    let mut bodies = world.query::<(
        Entity,
        &SimId,
        &ActorFaction,
        &ActorDisposition,
        &BodyKinematics,
        (Option<&InRoomInstance>, Option<&LiveRoomInstance>),
        (Option<&BodyHealth>, Has<OutOfPlay>, Option<&DepthPlane>),
    )>();
    let priority = |foe: Entity, id: &SimId| {
        let crowded = !world.entity(foe).contains::<ambition_combat::components::BossPhase>()
            && members.iter().filter_map(|m| world.get::<Fighting>(*m)).filter(|f| f.foe == *id).take(2).count() >= 2;
        let helps = world.get::<ActorTarget>(foe).and_then(|t| t.entity).is_some_and(|target| companions.contains(&target))
            || world.get::<ActorAggression>(foe).and_then(|a| a.grudge.and_then(Grudge::body))
                .is_some_and(|attacker| companions.contains(&attacker));
        (crowded, !helps)
    };
    let down = world.get::<ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame>(body)?.down();
    let foe = bodies
        .iter(world)
        .filter(|(foe, _, faction, disposition, kin, (stamp, root), (health, out_of_play, plane))| {
            *foe != body
                && live_room_of(*stamp, *root) == Some(room)
                && !disposition.is_peaceful()
                && relations.fights_beside(side, **faction).is_some()
                && !ambition_combat::util::body_is_untouchable(*health, *out_of_play, *plane)
                && !((here - kin.pos).dot(down) > policy.0.attack_range + 40.0
                    && matches!(world.get::<ambition_platformer2d_core::movement::MotionModel>(*foe),
                        Some(ambition_platformer2d_core::movement::MotionModel::AdhesiveCrawler(c)) if c.state.is_attached()))
                && kin.pos.distance(here) <= policy.0.aggro_radius
        })
        .min_by(|a, b| priority(a.0, a.1).cmp(&priority(b.0, b.1))
            .then_with(|| a.4.pos.distance_squared(here).total_cmp(&b.4.pos.distance_squared(here)))
            .then_with(|| a.1.cmp(b.1)))
        .map(|(foe, id, ..)| (foe, id.clone()));
    let (foe, foe_id) = foe?;
    let until = world.get_resource::<ambition_time::SimTick>()?.0.saturating_add(WITNESSED_THREAT_TICKS);

    let mut state: bevy::ecs::system::SystemState<(
        Commands,
        Query<(
            &mut ActorAggression,
            &mut ActorDisposition,
            Option<&ambition_characters::brain::ActionSet>,
            &ambition_combat::actor_tuning::ActorConfig,
            &ambition_combat::components::ActorIdentity,
            &ambition_platformer2d_core::BodyAbilities,
        )>,
    )> = bevy::ecs::system::SystemState::new(world);
    {
        let (mut commands, mut bodies) = state.get_mut(world).ok()?;
        let (mut aggression, mut disposition, repertoire, config, identity, abilities) = bodies.get_mut(body).ok()?;
        aggression.target = Some(foe);
        aggression.grudge = Some(Grudge::Body(foe));
        commands.entity(body).insert((
            WitnessedThreat { until },
            Fighting { role: FightRole::Survivor, foe: foe_id, reply: None },
        ));
        crate::body::actors::provoke_actor_in_place(
            &mut commands,
            body,
            (config, identity, abilities.abilities),
            &mut disposition,
            repertoire,
            Some(policy),
        );
    }
    state.apply(world);
    Some(foe)
}
