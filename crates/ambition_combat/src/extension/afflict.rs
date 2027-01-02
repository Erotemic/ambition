//! Resolve status requests in the room of the caller.
use super::*;
use crate::{
    moveset::{MoveEnd, MovePlayback, cancel_move_playback},
    targeting::{CombatRelation, Combatant, FactionRelations, MatchTeam, combat_relation},
};
use ambition_characters::{
    actor::{BodyCombat, BodyHealth},
    control::DrivingParticipant,
};
use ambition_combat_port::{
    AfflictPort, Shape, Where,
    afflict::{Effect, On, Side},
};
use ambition_hit_spec::{HitStatus, HitStatusKind};
use ambition_platformer2d_shared_tangle::{frame_env::ResolvedMotionFrame, lifecycle::LiveRooms};

pub(super) fn install<L: LowersIn>(app: &mut App) {
    app.install_extension_submitted_request::<AfflictPort, _>(
        L::PHASE,
        "ambition_combat",
        lower::<L>,
    );
}

fn lower<L: LowersIn>(
    mut outbox: ResMut<ExtensionOutbox>,
    mut commands: Commands,
    rooms: LiveRooms,
    who: crate::place::WhoReads,
    mut poses: ParamSet<(crate::place::WhereReads, Query<&mut MovePlayback>)>,
    frames: Query<&ResolvedMotionFrame>,
    relations: Option<Res<FactionRelations>>,
    factions: Query<(
        &ActorFaction,
        Option<&DrivingParticipant>,
        Option<&MatchTeam>,
    )>,
    aggression: Query<&crate::components::ActorAggression>,
    footprints: Query<(Entity, &ae::CenteredAabb), With<BodyCombat>>,
    mut bodies: Query<(
        &mut BodyCombat,
        Option<&BodyHealth>,
        Has<crate::death_rules::OutOfPlay>,
        Option<&ae::DepthPlane>,
    )>,
) {
    let fighter = |entity| {
        factions
            .get(entity)
            .ok()
            .map(|(faction, driver, team)| Combatant {
                faction: *faction,
                driver,
                team,
            })
    };
    for request in outbox.drain::<AfflictPort>(&L::PHASE) {
        let scope = request.scope;
        let seconds = request.value.seconds;
        if !seconds.is_finite() || seconds <= 0.0 {
            continue;
        }
        let mut apply = |entity, playbacks: &mut Query<&mut MovePlayback>| {
            let Ok((mut combat, health, out, plane)) = bodies.get_mut(entity) else {
                return;
            };
            if crate::util::body_is_untouchable(health, out, plane) {
                return;
            }
            let kind = match request.value.effect {
                Effect::Slow(f) => {
                    combat.slow(f, seconds);
                    return;
                }
                Effect::Sleep => HitStatusKind::Sleep,
                Effect::Freeze => HitStatusKind::Freeze,
                Effect::Stun => {
                    if let Ok(mut pb) = playbacks.get_mut(entity) {
                        cancel_move_playback(&mut commands, entity, &mut pb, MoveEnd::Interrupted);
                    }
                    HitStatusKind::Paralyze
                }
            };
            crate::hit_reaction::hold_status(
                &mut combat,
                HitStatus {
                    kind,
                    duration_s: seconds,
                },
            );
        };
        let area = match request.value.on {
            On::Body(subject) => {
                if let Ok(body) = who.body(scope, &subject) {
                    apply(body, &mut poses.p1());
                }
                continue;
            }
            On::Area(area) => area,
        };
        let Ok(at) = poses.p0().point(scope, &area.at, None) else {
            continue;
        };
        let (center, half, radius) = match area.shape {
            Shape::Box(size) => {
                let mut half = Vec2::from(size) * 0.5;
                if let (Where::Ahead(_), Ok(frame)) = (&area.at, frames.get(scope)) {
                    half = frame.basis().to_world_half(half);
                }
                (at, half, None)
            }
            Shape::Circle(r) => (at, Vec2::splat(r), Some(r)),
            Shape::Span { to, width } => {
                let Ok(end) = poses.p0().point(scope, &to, None) else {
                    continue;
                };
                (
                    (at + end) * 0.5,
                    ((at - end).abs() + Vec2::splat(width)) * 0.5,
                    None,
                )
            }
        };
        if !half.is_finite() || half.min_element() <= 0.0 {
            continue;
        }
        let room = rooms.of(scope);
        for (body, footprint) in &footprints {
            if body == scope || rooms.of(body) != room {
                continue;
            }
            let gap = (footprint.center - center).abs() - footprint.half_size;
            if gap.cmpge(half).any()
                || radius.is_some_and(|r| gap.max(Vec2::ZERO).length_squared() >= r * r)
            {
                continue;
            }
            if area.side == Side::Foes {
                let (Some(source), Some(target)) = (fighter(scope), fighter(body)) else {
                    continue;
                };
                let grudge = aggression.get(scope).ok().and_then(|a| a.grudge);
                if combat_relation(relations.as_deref(), source, grudge, body, target)
                    != CombatRelation::Foe
                {
                    continue;
                }
            }
            apply(body, &mut poses.p1());
        }
    }
}
