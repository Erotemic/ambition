//! A module uses the same capture relation as a fighter.
use super::*;
use ambition_combat_port::{
    Where,
    hold::{Act, DOMAIN},
};
use ambition_platformer2d_shared_tangle::action_results::{
    ActionCancellationPolicy, ActionOutcome, ActionReply, ActionStage, begin_action_request,
    declare_action_domain, object_action_subject, publish_outcome,
};

const fn applied(code: &'static str, meaning: &'static str) -> ActionOutcome {
    ActionOutcome {
        subjects: &["body"],
        ..ActionOutcome::ends(code, ActionStage::Applied, meaning)
    }
}
const SEIZED: ActionOutcome = applied("seized", "the caller caught the body");
const CARRIED: ActionOutcome = applied("carried", "the caller moved the hold");
const PUMMELLED: ActionOutcome = applied("pummelled", "the caller struck the captive");
const FLUNG: ActionOutcome = applied("flung", "the caller threw the captive");
const RELEASED: ActionOutcome = applied("released", "the caller let the captive go");
const MISSED: ActionOutcome =
    ActionOutcome::ends("missed", ActionStage::Applied, "the caller caught nobody");
const EMPTY: ActionOutcome = ActionOutcome::refusal("holds_nobody", "the caller holds nobody");
const BAD_POINT: ActionOutcome =
    ActionOutcome::refusal("no_hold_point", "use a rig point or a local offset");

pub(super) fn install_holds<L: LowersIn>(app: &mut App) {
    declare_action_domain(
        app,
        DOMAIN,
        ActionCancellationPolicy::Unsupported,
        &[
            SEIZED, CARRIED, PUMMELLED, FLUNG, RELEASED, MISSED, EMPTY, BAD_POINT,
        ],
    );
    app.add_message::<crate::capture::CaptureCarryRequested>();
    app.add_message::<crate::capture::CapturePummelRequested>();
    app.add_message::<crate::capture::CaptureThrowRequested>();
    app.install_extension_submitted_request::<BodyHoldPort, _>(
        L::PHASE,
        "ambition_combat",
        lower_body_holds::<L>,
    );
}

fn anchor(
    rigs: &Query<&crate::body_rig::BodyRig>,
    captor: Entity,
    at: &Where,
) -> Option<(Vec2, Option<crate::capture::HoldPoint>)> {
    match at {
        Where::Point(name) => Some((
            Vec2::ZERO,
            Some(crate::capture::HoldPoint::of(
                &rigs.get(captor).ok()?.0,
                name,
            )?),
        )),
        Where::Ahead(offset) => Some(((*offset).into(), None)),
        Where::Body => Some((Vec2::ZERO, None)),
        _ => None,
    }
}
type Order = (
    ambition_extension_host::Submitted<BodyHold>,
    Option<ActionReply>,
);

pub(super) fn lower_body_holds<L: LowersIn>(world: &mut World) {
    let orders: Vec<Order> = world
        .resource_mut::<ExtensionOutbox>()
        .drain::<BodyHoldPort>(&L::PHASE)
        .into_iter()
        .filter_map(|request| {
            let action = begin_action_request::<BodyHoldPort>(
                world,
                request.state_scope,
                &request.entry,
                &request.value,
            );
            action.execute.then_some((request, action.reply))
        })
        .collect();
    if !orders.is_empty() {
        world
            .run_system_cached_with(resolve, orders)
            .expect("capture systems are installed");
    }
}

fn resolve(
    In(submitted): In<Vec<Order>>,
    mut commands: Commands,
    mut poses: ParamSet<(
        crate::place::WhereReads,
        Query<&mut crate::moveset::MovePlayback>,
    )>,
    captors: Query<(
        &ae::BodyKinematics,
        &ActorFaction,
        Option<&ambition_characters::control::DrivingParticipant>,
        Option<&crate::targeting::MatchTeam>,
        Option<&ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame>,
    )>,
    rigs: Query<&crate::body_rig::BodyRig>,
    mut target_state: ParamSet<(
        Query<crate::hitbox::StrikeVictim, Without<ambition_characters::control::ControlHolds>>,
        Query<&mut ae::BodyGroundState>,
    )>,
    captives: Query<(Entity, &crate::capture::CapturedBy)>,
    combat: Query<&ambition_characters::actor::BodyCombat>,
    identities: Query<&ambition_platformer2d_shared_tangle::sim_id::SimId>,

    mut holds: Query<&mut ambition_characters::control::ControlHolds>,
    mut carries: MessageWriter<crate::capture::CaptureCarryRequested>,
    mut pummels: MessageWriter<crate::capture::CapturePummelRequested>,
    mut throws: MessageWriter<crate::capture::CaptureThrowRequested>,
    tuning: crate::rules::CombatTuningOf,
) {
    // The structural law every capture ingress shares: committed holds at both
    // ends, then each seize this drain admits. A captured body seizes nobody
    // and a captor is seized by nobody.
    let mut occupancy = crate::capture::CaptureOccupancy::committed(&captives);

    // Each seize is resolved against the settled state, then admitted in the
    // declared priority, so delivery order cannot select a winner and a
    // refused seize does nothing to its victim.
    struct Seize {
        index: usize,
        captor: Entity,
        victim: Entity,
        hold_offset: ae::Vec2,
        hold_point: Option<crate::capture::HoldPoint>,
        hold_s: f32,
    }
    let mut proposals: Vec<Seize> = Vec::new();
    let mut results = vec![(MISSED, None); submitted.len()];
    for (index, (s, _)) in submitted.iter().enumerate() {
        let Act::Seize(act) = &s.value.act else {
            continue;
        };
        let captor = s.scope;
        if !occupancy.is_free(captor) || !(act.seconds > 0.0 && act.seconds.is_finite()) {
            continue;
        }
        let Some((hold_offset, hold_point)) = anchor(&rigs, captor, &act.hold_at) else {
            results[index] = (BAD_POINT, None);
            continue;
        };
        let Ok((_, faction, driver, team, captor_frame)) = captors.get(captor) else {
            continue;
        };
        let room = tuning.room_of(captor);
        let friendly_fire = tuning.in_room(room).unwrap_or_default().damage_policy();
        let Ok(centre) = poses.p0().point(captor, &act.at, None) else {
            continue;
        };
        let mut half = Vec2::from(act.size) * 0.5;
        if !half.is_finite() || half.min_element() <= 0.0 {
            continue;
        }
        if let (Where::Ahead(_), Some(frame)) = (&act.at, captor_frame) {
            half = frame.basis().to_world_half(half);
        }
        let reach = ae::CenteredAabb::new(centre, half).aabb();
        let mut candidates: Vec<(
            f32,
            &ambition_platformer2d_shared_tangle::sim_id::SimId,
            Entity,
        )> = Vec::new();
        for victim in &target_state.p0() {
            if victim.entity == captor
                || !occupancy.is_free(victim.entity)
                || tuning.room_of(victim.entity) != room
            {
                continue;
            }
            if victim.is_corpse() || victim.is_intangible() {
                continue;
            }
            if combat.get(victim.entity).is_ok_and(|c| c.is_knocked()) {
                continue;
            }
            if !crate::targeting::damage_lands_between(
                tuning.relations(),
                crate::targeting::Combatant {
                    faction: *faction,
                    driver,
                    team,
                },
                crate::targeting::Combatant {
                    faction: *victim.faction,
                    driver: victim.driver,
                    team: victim.team,
                },
                friendly_fire,
                None,
                victim.entity,
            ) {
                continue;
            }
            let body = victim.aabb.aabb();
            if !bevy::math::bounding::IntersectsVolume::intersects(&reach, &body) {
                continue;
            }
            let Ok(id) = identities.get(victim.entity) else {
                continue;
            };
            candidates.push((
                ae::AabbExt::center(body).distance_squared(centre),
                id,
                victim.entity,
            ));
        }
        candidates.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(b.1)));
        let Some(&(_, _, victim)) = candidates.first() else {
            continue;
        };
        proposals.push(Seize {
            index,
            captor,
            victim,
            hold_offset,
            hold_point,
            hold_s: act.seconds,
        });
    }
    crate::capture::sort_by_capture_priority(
        &mut proposals,
        |seize| (seize.captor, seize.victim),
        &identities,
    );
    // Each hold this drain granted, captor to victim.
    let mut admitted: std::collections::BTreeMap<Entity, Entity> =
        std::collections::BTreeMap::new();
    for seize in proposals {
        if !occupancy.admit(seize.captor, seize.victim) {
            continue;
        }
        results[seize.index] = (SEIZED, Some(seize.victim));
        admitted.insert(seize.captor, seize.victim);
        crate::capture::systems::begin_capture(
            &mut commands,
            seize.captor,
            seize.victim,
            seize.hold_offset,
            seize.hold_point,
            seize.hold_s,
            crate::capture::systems::CaptiveMoveEnd::AtGrant(poses.p1().get_mut(seize.victim).ok()),
            false,
        );
    }

    // The holds a release or a throw in this drain ended (REL5): a later verb
    // for one is a no-op, though its relation is still committed.
    let mut ended: std::collections::BTreeSet<Entity> = std::collections::BTreeSet::new();
    for (index, (s, _)) in submitted.iter().enumerate() {
        let captor = s.scope;
        // A hold this drain admitted is held for the verbs after it, though
        // its relation is not inserted yet.
        let held = crate::capture::captive_of(captor, &captives)
            .or_else(|| admitted.get(&captor).copied())
            .filter(|_| !ended.contains(&captor));
        if matches!(s.value.act, Act::Seize(_)) {
            continue;
        }
        let Some(victim) = held else {
            results[index] = (EMPTY, None);
            continue;
        };
        let result = match &s.value.act {
            Act::Seize(_) => unreachable!(),
            Act::Carry(act) => {
                let Some((hold_offset, hold_point)) = anchor(&rigs, captor, &act.hold_at) else {
                    results[index] = (BAD_POINT, None);
                    continue;
                };
                carries.write(crate::capture::CaptureCarryRequested {
                    roll_degrees: 0.0,
                    captor,
                    hold_offset,
                    hold_point,
                });
                CARRIED
            }
            Act::Pummel(act) => {
                pummels.write(crate::capture::CapturePummelRequested {
                    captor,
                    damage: act.damage,
                    move_instance: None,
                });
                PUMMELLED
            }
            Act::Fling(act) => {
                ended.insert(captor);
                throws.write(crate::capture::CaptureThrowRequested {
                    captor,
                    damage: act.damage,
                    knockback: act.knockback,
                    launch: act.launch,
                    move_instance: None,
                });
                FLUNG
            }
            Act::Release => {
                ended.insert(captor);
                if crate::capture::captive_of(captor, &captives) == Some(victim) {
                    crate::capture::systems::release_capture(
                        &mut commands,
                        victim,
                        target_state.p1().get_mut(victim).ok().as_deref_mut(),
                        holds.get_mut(victim).ok().as_deref_mut(),
                    );
                } else {
                    // Granted by this drain: its relation and control claim
                    // are queued, so the release waits for them.
                    crate::capture::systems::release_capture_when_applied(
                        &mut commands,
                        captor,
                        victim,
                    );
                }
                RELEASED
            }
        };
        results[index] = (result, Some(victim));
    }
    for ((_, reply), (outcome, body)) in submitted.into_iter().zip(results) {
        let Some(reply) = reply else {
            continue;
        };
        commands.queue(move |world: &mut World| {
            let subjects = body
                .and_then(|entity| object_action_subject(world, entity))
                .map(|mut subject| {
                    subject.key = "body".into();
                    subject
                })
                .into_iter()
                .collect();
            publish_outcome(world, Some(&reply), &outcome, subjects);
        });
    }
}
