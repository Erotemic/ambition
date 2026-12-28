//! What a resident is seen doing: the row of a seat, an instrument or a task.

use ambition_characters::actor::{BodyCombat, BodyHealth, CharacterForm};
use ambition_combat::components::ActorDisposition;
use ambition_platformer2d_actor::body::attention::{Attention, AttentionClaims, AttentionSource, Stance, Turning};
use ambition_platformer2d_actor::body::direction::{pin_pose, PinnedPose, Posed, ACTIVITY_ROW_WRITER};
use ambition_platformer2d_actor::body::journey::{Journey, JourneyOutcome};
use ambition_platformer2d_core as ae;
use ambition_platformer2d_shared_tangle::sim_id::SimId;
use ambition_sprite_sheet::character::{PinnedRow, Posture};
use bevy::prelude::*;

use crate::life::{day_seconds, Doing, Life, LifeBook, LifeLedger, Observation, PLAY, SAY};
use crate::performance::PlayingItem;
use crate::seating::FurnitureUse;

/// The row of a sitter who looks over the back of the chair. Optional art.
const LOOK_BACK: &str = "chair_look_back";
const SITS_FIXED: Stance = Stance { posture: Posture::Seated, turning: Turning::Fixed };

/// Say how each body on furniture and at a task holds itself ([`Stance`]), so that
/// a talk knows how it turns.
#[allow(clippy::type_complexity)]
pub(crate) fn state_stances(
    mut commands: Commands,
    book: Option<Res<LifeBook>>,
    ledger: Option<Res<LifeLedger>>,
    clock: Option<Res<ambition_time::DayClock>>,
    cycle: Option<Res<ambition_time::DayCycle>>,
    mut bodies: Query<
        (
            Entity, Option<&FurnitureUse>, Option<(&Life, &CharacterForm, &SimId, Option<&PlayingItem>)>, Option<&mut Stance>,
        ),
        Or<(With<FurnitureUse>, With<Life>, With<Stance>)>,
    >,
) {
    for (body, chair, life, stance) in &mut bodies {
        let now = chair.map(FurnitureUse::stance).or_else(|| {
            let (life, character, id, playing) = life?;
            let (book, clock, cycle) = (book.as_deref()?, clock.as_deref()?, cycle.as_deref()?);
            let row = playing.filter(|playing| playing.started.is_some()).map(|playing| playing.row.as_str())
                .or_else(|| Some(ledger.as_deref()?.expeditions.activity_pose(book, id, character.id(), clock, cycle)?.0))
                .or_else(|| Some(book.activity_pose(character.id(), life, clock, cycle)?.0))?;
            // Its hands are at work on something, on the side where it is.
            Some(Stance { posture: Posture::of_row(row).unwrap_or(Posture::Standing), turning: Turning::Fixed })
        });
        match (now, stance) {
            (Some(now), Some(mut stance)) => {
                stance.set_if_neq(now);
            }
            (Some(now), None) => {
                commands.entity(body).insert(now);
            }
            (None, Some(_)) => {
                commands.entity(body).remove::<Stance>();
            }
            (None, None) => {}
        }
    }
}

/// How near the one that a resident speaks to stands (px).
const SPEAKS_TO: f32 = 160.0;

/// A resident who says a line on its day looks at the one that its life watches
/// for ([`Observation::Present`]), when that one is near.
pub(crate) fn attend_while_saying(
    book: Option<Res<LifeBook>>,
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    lives: Query<(Entity, &Life, &CharacterForm, &ae::BodyKinematics)>,
    others: Query<(Entity, &CharacterForm, &ae::BodyKinematics, &SimId, Option<&BodyHealth>)>,
    mut claims: ResMut<AttentionClaims>,
) {
    let Some(book) = book else { return };
    for (body, life, form, kin) in &lives {
        let says = life.steps.first().is_some_and(|step| step.action.verb == SAY) && matches!(life.doing, Doing::Holding { .. });
        let Some(spec) = says.then(|| book.lives.get(form.id())).flatten() else { continue };
        let watched = |other: &str| spec.observes.values().any(|seen| matches!(seen, Observation::Present(name) if name == other));
        let partner = others.iter()
            .filter(|(other, form, at, _, health)| {
                *other != body && watched(form.id()) && at.pos.distance(kin.pos) <= SPEAKS_TO
                    && rooms.of(*other) == rooms.of(body) && health.is_none_or(|health| health.alive())
            })
            .min_by(|a, b| a.2.pos.distance(kin.pos).total_cmp(&b.2.pos.distance(kin.pos)).then_with(|| a.3.cmp(b.3)));
        if let Some((partner, _, at, ..)) = partner {
            claims.claim(body, partner, at.pos, AttentionSource::Life);
        }
    }
}

/// Draw each activity on its own clock. A scene's pose has priority, and any
/// other writer keeps its pin.
#[allow(clippy::type_complexity)]
pub fn pin_activities(
    book: Option<Res<LifeBook>>,
    ledger: Option<Res<LifeLedger>>,
    clock: Option<Res<ambition_time::DayClock>>,
    cycle: Option<Res<ambition_time::DayCycle>>,
    landmarks: Option<ambition_combat::body_landmarks::BodyLandmarks>,
    mut bodies: Query<
        (
            Entity,
            Option<(&FurnitureUse, &ae::BodyKinematics, Option<&Attention>)>,
            Option<(
                &Life, &CharacterForm, &SimId, &ae::BodyGroundState, &ae::BodyKinematics, &BodyHealth,
                Option<&BodyCombat>, Option<&ActorDisposition>, Option<&Journey>, Option<&PlayingItem>,
            )>,
            Option<&mut PinnedRow>,
        ),
        (Without<Posed>, Or<(With<Life>, With<FurnitureUse>, With<PinnedRow>)>),
    >,
    mut commands: Commands,
    // The seats whose sitter was reported to look away from its partner.
    mut noted: Local<std::collections::BTreeSet<String>>,
) {
    for (body, chair, life, pinned) in &mut bodies {
        let pose = chair.and_then(|(chair, kin, attention)| {
            let row = chair.posture.idle();
            let landmarks = landmarks.as_ref()?;
            let slide = chair.slide(landmarks, body, kin);
            if let Some((gesture, elapsed)) = chair.gesture() {
                if let Some(contact) = chair.posture.contact(landmarks, body, gesture) {
                    let offset = chair.align(landmarks.place_rig_point(body, contact, kin).ok()?, slide);
                    return Some(PinnedPose { row: gesture, elapsed, looping: false, offset });
                }
            }
            // A chair with a back keeps its side: the head turns to a partner behind it.
            let behind = attention.is_some_and(|attention| {
                chair.stance() == SITS_FIXED && (attention.at.x - kin.pos.x) * kin.facing < 0.0
            });
            let can_look_back = behind && chair.posture.contact(landmarks, body, LOOK_BACK).is_some();
            if behind && !can_look_back && noted.insert(chair.slot.clone()) {
                warn!("a body on the seat `{}` sits with its back to the one it talks to: flip the chair, or add a `{LOOK_BACK}` row to its sheet", chair.slot);
            }
            let row = chair.performance_row.as_deref().filter(|_| chair.settled_for().is_some())
                .unwrap_or(if can_look_back { LOOK_BACK } else { row });
            let contact = chair.posture.contact(landmarks, body, row)?;
            let offset = chair.align(landmarks.place_rig_point(body, contact, kin).ok()?, slide);
            let (row, elapsed, looping) = chair.pose(row);
            Some(PinnedPose { row, elapsed, looping, offset })
        }).or_else(|| {
            let (life, character, id, ground, motion, health, combat, disposition, journey, playing) = life?;
            if !ground.on_ground || motion.vel.length_squared() > 1.0 || !health.alive()
                || combat.is_some_and(|combat| combat.is_knocked())
                || disposition.is_some_and(|disposition| disposition.is_hostile())
            {
                return None;
            }
            let (book, clock, cycle) = (book.as_deref()?, clock.as_deref()?, cycle.as_deref()?);
            if let Some((playing, started)) = playing.filter(|playing| life.uses_slot(PLAY, &playing.slot))
                .and_then(|playing| Some((playing, playing.started?)))
            {
                let elapsed = (day_seconds(clock, cycle) - started).max(0.0) as f32;
                return Some(PinnedPose { row: &playing.row, elapsed, looping: true, offset: ae::Vec2::ZERO });
            }
            let traveling = journey.is_some_and(|journey| journey.outcome == JourneyOutcome::Pending);
            let party_pose = ledger.as_ref().filter(|_| !traveling).and_then(|ledger| {
                ledger.expeditions.activity_pose(book, id, character.id(), clock, cycle)
                    .map(|(row, elapsed)| (row, elapsed, true))
            });
            let (row, elapsed, looping) = party_pose.or_else(|| book.activity_pose(character.id(), life, clock, cycle))?;
            Some(PinnedPose { row, elapsed, looping, offset: ae::Vec2::ZERO })
        });
        pin_pose(&mut commands, body, pinned, ACTIVITY_ROW_WRITER, &[], pose);
    }
}
