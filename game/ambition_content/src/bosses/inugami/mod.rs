//! The Inugami: Wolfenstein's head, torn off his dead body and risen as a red
//! spirit, a boss of its own (`docs/planning/game/bosses.md`, "The Inugami").
//!
//! Its conductor is the procedural module `ambition_content_modules::inugami`.
//! This is what the game keeps here: its id, its birth, and a view of the
//! module's record for tests and inspectors.

use ambition_platformer2d_core as ae;
use bevy::prelude::*;

use crate::bosses::hall::Hall;

pub use ambition_content_modules::inugami::{Conductor, Move, INUGAMI_ID, SEALED};

/// The state it is built with: the side it faces (its module chooses it from
/// then on) and its drawn row.
pub fn birth(_content: &ambition_platformer2d::sprite_sheet::SpriteContent, scope: &mut ambition_platformer2d_shared_tangle::construction::EntityScope, body: &ae::BodyKinematics) {
    scope.insert((
        ambition_boss_encounter::conduct::ConductedFacing::of_facing(body.facing),
        ambition_platformer2d::sprite_sheet::character::PinnedRow::default(),
    ));
}

/// What its conductor is doing, read from its module's record.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InugamiView {
    /// The move being performed and whether it is striking.
    pub performing: Option<(Move, bool)>,
    /// Its teeth in the floor after the dive.
    pub buried: bool,
    /// Its fire spent, on the floor: the long punish window.
    pub guttered: bool,
    /// The room it measured, once it has.
    pub hall: Option<Hall>,
    /// Seconds since its encounter woke: `None` while it sleeps in his body.
    pub intro: Option<f32>,
    /// Its rise is over: it fights.
    pub woke: bool,
    /// It has called Morinu to your aid.
    pub ally_called: bool,
    /// Its ward of blue fire is lit: no blow hurts it.
    pub warded: bool,
    /// It hunts you to the final hall.
    pub running: bool,
}

/// The conductor's record on `head`, as a view. `None` before the module
/// stored anything.
pub fn conductor_of(world: &World, head: Entity) -> Option<InugamiView> {
    let c = conductor_record(world, head)?;
    Some(InugamiView {
        performing: c.performing(),
        buried: c.buried(),
        guttered: c.guttered(),
        hall: c.hall_known.then_some(Hall { floor: c.hall_floor, left: c.hall_left, right: c.hall_right }),
        intro: c.intro,
        woke: c.woke(),
        ally_called: c.ally_called(),
        warded: c.warded(),
        running: c.running(),
    })
}

/// The conductor's whole record on `head`, for a developer's driver that
/// watches every step of the fight (`examples/inugami_e2e.rs`).
pub fn conductor_record(world: &World, head: Entity) -> Option<Conductor> {
    let records = world.get::<ambition_extension_host::BodyRecords>(head)?;
    Conductor::from_record(records.get(&Conductor::KEY)?).ok()
}

/// Past the length of the final hall, wall to wall.
const FINAL_HALL_REACH: f32 = 1800.0;

/// Frame the warded head while it is near its target, but not on its run:
/// there the room's camera zones show the way ahead, and a view that also held
/// a head this size took that away.
///
/// In the final hall it is framed to the end of the fight, across the whole
/// hall and for every view there. Morinu binds it at the end it came in by, and
/// it turns on her while she does: a view that framed what its target sees let
/// the runner's go, and the spell landed past the edge of the picture.
pub fn frame_the_pursuit(
    mut commands: Commands,
    heads: Query<(
        Entity,
        &ambition_boss_encounter::BossConfig,
        &ambition_extension_host::BodyRecords,
        &ambition_characters::actor::BodyHealth,
        &ambition_combat::components::ActorTarget,
        Option<&ambition_sim_view::camera_snapshot::FrameAlongside>,
    )>,
) {
    use ambition_content_modules::inugami::Conductor;
    use ambition_sim_view::camera_snapshot::FrameAlongside;
    for (entity, config, records, health, target, framed) in &heads {
        if config.behavior.id != INUGAMI_ID {
            continue;
        }
        let follows = records.get(&Conductor::KEY)
            .and_then(|record| Conductor::from_record(record).ok())
            .filter(|state| health.alive() && !state.running())
            .and_then(|state| {
                if state.arrived {
                    return Some(FrameAlongside::body(None, FINAL_HALL_REACH));
                }
                target.entity.filter(|_| state.warded()).map(|subject| FrameAlongside::body(Some(subject), 1000.0))
            });
        match (follows, framed) {
            (Some(want), Some(have)) if want == *have => {}
            (Some(want), _) => { commands.entity(entity).insert(want); }
            (None, Some(_)) => { commands.entity(entity).remove::<FrameAlongside>(); }
            (None, None) => {}
        }
    }
}
