//! What a resident is seen doing: the row of an instrument or a task.

use ambition_characters::actor::{BodyCombat, BodyHealth, CharacterForm};
use ambition_combat::components::ActorDisposition;
use ambition_platformer2d_actor::body::attention::{AttentionClaims, AttentionSource, Stance, Turning};
use ambition_platformer2d_actor::body::direction::{pin_pose, PinnedPose, Posed, ACTIVITY_ROW_WRITER};
use ambition_platformer2d_actor::body::furniture::{FurnitureUse, TaskStances};
use ambition_platformer2d_actor::body::journey::{Journey, JourneyOutcome};
use ambition_platformer2d_core as ae;
use ambition_platformer2d_shared_tangle::{lifecycle::LiveRooms, markers::PlayerEntity, sim_id::SimId};
use ambition_sprite_sheet::character::{PinnedRow, Posture};
use bevy::prelude::*;

use crate::life::{day_seconds, Doing, Life, LifeBook, LifeLedger, Observation, PLAY, SAY};
use crate::performance::PlayingItem;

/// Say how each body at a task holds itself: its hands are at work on something, on the
/// side where it is.
pub(crate) fn state_task_stances(
    book: Res<LifeBook>,
    ledger: Option<Res<LifeLedger>>,
    clock: Option<Res<ambition_time::DayClock>>,
    cycle: Option<Res<ambition_time::DayCycle>>,
    lives: Query<(Entity, &Life, &CharacterForm, &SimId, Option<&PlayingItem>)>,
    mut stances: ResMut<TaskStances>,
) {
    let (Some(clock), Some(cycle)) = (clock.as_deref(), cycle.as_deref()) else { return };
    for (body, life, character, id, playing) in &lives {
        let row = playing.filter(|playing| playing.started.is_some()).map(|playing| playing.row.as_str()).or_else(|| {
            let pose = ledger.as_deref().and_then(|ledger| ledger.expeditions.activity_pose(&book, id, character.id(), clock, cycle))
                .or_else(|| book.activity_pose(character.id(), life, clock, cycle))?;
            // One who speaks to somebody turns to them.
            (!pose.company).then_some(pose.row)
        });
        if let Some(row) = row {
            stances.0.push((body, Stance { posture: Posture::of_row(row).unwrap_or(Posture::Standing), turning: Turning::Fixed }));
        }
    }
}

/// How near the one that a resident speaks to stands (px).
const SPEAKS_TO: f32 = 160.0;

/// The people of the live rooms, as one who speaks sees them.
type People<'w, 's> = Query<'w, 's, (Entity, &'static CharacterForm, &'static ae::BodyKinematics, &'static SimId, Option<&'static BodyHealth>), Without<PlayerEntity>>;

/// The nearest of `people` that `body` can speak to.
fn partner<'a>(
    body: Entity,
    at: ae::Vec2,
    people: &'a People,
    rooms: &LiveRooms,
    wanted: impl Fn(&str) -> bool,
) -> Option<(Entity, &'a ae::BodyKinematics)> {
    people.iter()
        .filter(|(other, form, kin, _, health)| {
            *other != body && kin.pos.distance(at) <= SPEAKS_TO && wanted(form.id())
                && rooms.of(*other) == rooms.of(body) && health.is_none_or(|health| health.alive())
        })
        .min_by(|a, b| a.2.pos.distance(at).total_cmp(&b.2.pos.distance(at)).then_with(|| a.3.cmp(b.3)))
        .map(|(other, _, kin, ..)| (other, kin))
}

/// The resident who stands with `body`, for one who chats.
fn company<'a>(
    body: Entity,
    at: ae::Vec2,
    people: &'a People,
    rooms: &LiveRooms,
    lived: &Query<(), With<Life>>,
) -> Option<(Entity, &'a ae::BodyKinematics)> {
    partner(body, at, people, rooms, |_| true).filter(|(other, kin)| lived.contains(*other) && kin.vel.length() < 20.0)
}

/// A resident who says a line on its day looks at the one that its life watches
/// for ([`Observation::Present`]), when that one is near. One who chats looks at
/// the resident who is nearest.
pub(crate) fn attend_while_saying(
    book: Option<Res<LifeBook>>,
    clock: Option<Res<ambition_time::DayClock>>,
    cycle: Option<Res<ambition_time::DayCycle>>,
    rooms: LiveRooms,
    lives: Query<(Entity, &Life, &CharacterForm, &ae::BodyKinematics)>,
    lived: Query<(), With<Life>>,
    people: People,
    mut claims: ResMut<AttentionClaims>,
) {
    let Some(book) = book else { return };
    for (body, life, form, kin) in &lives {
        let says = life.steps.first().is_some_and(|step| step.action.verb == SAY) && matches!(life.doing, Doing::Holding { .. });
        let chats = !says && clock.as_deref().zip(cycle.as_deref()).is_some_and(|(clock, cycle)| {
            book.activity_pose(form.id(), life, clock, cycle).is_some_and(|pose| pose.company)
        });
        let other = if says {
            let Some(spec) = book.lives.get(form.id()) else { continue };
            partner(body, kin.pos, &people, &rooms, |other| {
                spec.observes.values().any(|seen| matches!(seen, Observation::Present(name) if name == other))
            })
        } else if chats {
            company(body, kin.pos, &people, &rooms, &lived)
        } else {
            None
        };
        if let Some((partner, at)) = other {
            claims.claim(body, partner, at.pos, AttentionSource::Life);
        }
    }
}

/// Draw each activity on its own clock. A scene's pose and a seat have priority, and any
/// other writer keeps its pin.
#[allow(clippy::type_complexity)]
pub fn pin_activities(
    book: Option<Res<LifeBook>>,
    ledger: Option<Res<LifeLedger>>,
    clock: Option<Res<ambition_time::DayClock>>,
    cycle: Option<Res<ambition_time::DayCycle>>,
    rooms: LiveRooms,
    lived: Query<(), With<Life>>,
    people: People,
    mut bodies: Query<
        (
            Entity,
            Option<(
                &Life, &CharacterForm, &SimId, &ae::BodyGroundState, &ae::BodyKinematics, &BodyHealth,
                Option<&BodyCombat>, Option<&ActorDisposition>, Option<&Journey>, Option<&PlayingItem>,
            )>,
            Option<&mut PinnedRow>,
        ),
        (Without<Posed>, Without<FurnitureUse>, Or<(With<Life>, With<PinnedRow>)>),
    >,
    mut commands: Commands,
) {
    for (body, life, pinned) in &mut bodies {
        let pose = life.and_then(|(life, character, id, ground, motion, health, combat, disposition, journey, playing)| {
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
            });
            let pose = party_pose.or_else(|| book.activity_pose(character.id(), life, clock, cycle))?;
            let (row, (elapsed, looping)) = (pose.row, pose.playing?);
            if pose.company && company(body, motion.pos, &people, &rooms, &lived).is_none() {
                return None;
            }
            Some(PinnedPose { row, elapsed, looping, offset: ae::Vec2::ZERO })
        });
        pin_pose(&mut commands, body, pinned, ACTIVITY_ROW_WRITER, &[], pose);
    }
}
