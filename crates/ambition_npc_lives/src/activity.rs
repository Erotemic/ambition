//! What a resident is seen doing: the row of a seat, an instrument or a task.

use ambition_characters::actor::{BodyCombat, BodyHealth, CharacterForm};
use ambition_combat::components::ActorDisposition;
use ambition_platformer2d_actor::body::direction::{pin_pose, PinnedPose, Posed, ACTIVITY_ROW_WRITER};
use ambition_platformer2d_actor::body::journey::{Journey, JourneyOutcome};
use ambition_platformer2d_core as ae;
use ambition_platformer2d_shared_tangle::sim_id::SimId;
use ambition_sprite_sheet::character::PinnedRow;
use bevy::prelude::*;

use crate::life::{day_seconds, Life, LifeBook, LifeLedger, PLAY};
use crate::performance::PlayingItem;
use crate::seating::FurnitureUse;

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
            Option<(&FurnitureUse, &CharacterForm, &ae::BodyKinematics)>,
            Option<(
                &Life, &CharacterForm, &SimId, &ae::BodyGroundState, &ae::BodyKinematics, &BodyHealth,
                Option<&BodyCombat>, Option<&ActorDisposition>, Option<&Journey>, Option<&PlayingItem>,
            )>,
            Option<&mut PinnedRow>,
        ),
        (Without<Posed>, Or<(With<Life>, With<FurnitureUse>, With<PinnedRow>)>),
    >,
    mut commands: Commands,
) {
    for (body, chair, life, pinned) in &mut bodies {
        let pose = chair.and_then(|(chair, character, kin)| {
            let row = chair.posture.idle(book.as_deref()?, character.id())?;
            let landmarks = landmarks.as_ref()?;
            let slide = chair.slide(landmarks, body, kin);
            if let Some((gesture, elapsed)) = chair.gesture() {
                if let Some(contact) = chair.posture.contact(landmarks, body, gesture) {
                    let offset = chair.align(landmarks.place_rig_point(body, contact, kin).ok()?, slide);
                    return Some(PinnedPose { row: gesture, elapsed, looping: false, offset });
                }
            }
            let row = chair.performance_row.as_deref().filter(|_| chair.settled_for().is_some()).unwrap_or(row);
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
