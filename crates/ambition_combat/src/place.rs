//! Resolve script arguments in the live room of the caller.

use crate::body_landmarks::{BodyLandmarks, LandmarkPose};
use crate::body_rig::{rig_feet_from_centre, BodyRig, BodyRigPose, RigFeetOffset};
use crate::components::ActorTarget;
use ambition_combat_port::{ArtPart, PartSpot, Where, Who};
use ambition_mount::RidingOn;
use ambition_platformer2d_core as ae;
use ambition_platformer2d_shared_tangle::{frame_env::ResolvedMotionFrame, lifecycle::LiveRooms, sim_id::SimId};
use bevy::{ecs::system::SystemParam, prelude::*};

#[derive(SystemParam)]
pub struct WhoReads<'w, 's> {
    rooms: LiveRooms<'w, 's>,
    targets: Query<'w, 's, &'static ActorTarget>,
    mounts: Query<'w, 's, &'static RidingOn>,
    bodies: Query<'w, 's, (Entity, Option<&'static SimId>), With<ae::BodyKinematics>>,
}

impl WhoReads<'_, '_> {
    pub fn body(&self, scope: Entity, who: &Who) -> Result<Entity, &'static str> {
        let here = self.rooms.of(scope);
        let same = |body| self.rooms.of(body) == here;
        let body = match who {
            Who::Own => scope,
            Who::Target => self
                .targets
                .get(scope)
                .ok()
                .and_then(|target| target.entity)
                .ok_or("no_target")?,
            Who::Mount => self.mounts.get(scope).map_err(|_| "no_mount")?.mount,
            Who::Id(id) => self
                .bodies
                .iter()
                .find_map(|(entity, key)| (key?.as_str() == id && same(entity)).then_some(entity))
                .ok_or("no_body")?,
        };
        if !self.bodies.contains(body) {
            return Err("no_body");
        }
        if !same(body) {
            return Err("left_room");
        }
        Ok(body)
    }
}

#[derive(SystemParam)]
pub struct WhereReads<'w, 's> {
    bodies: Query<'w, 's, (&'static ae::BodyKinematics, Option<&'static ResolvedMotionFrame>)>,
    rigs: Query<'w, 's, (&'static BodyRig, &'static BodyRigPose, Option<&'static RigFeetOffset>)>,
    landmarks: Option<BodyLandmarks<'w, 's>>,
}

impl WhereReads<'_, '_> {
    pub fn point(&self, scope: Entity, at: &Where, facing: Option<f32>) -> Result<ae::Vec2, &'static str> {
        self.position_and_width(scope, at, facing).map(|pair| pair.0)
    }

    /// A ray from a part takes the width of the part if the sheet gives one.
    pub fn position_and_width(
        &self,
        scope: Entity,
        at: &Where,
        facing: Option<f32>,
    ) -> Result<(ae::Vec2, Option<f32>), &'static str> {
        if let Where::World(point) = at {
            return Ok(((*point).into(), None));
        }
        let (kin, frame) = self.bodies.get(scope).map_err(|_| "no_body_place")?;
        let ahead = |offset: ae::Vec2| {
            let basis = frame.map_or_else(
                || ae::AccelerationFrame::new(ae::DEFAULT_GRAVITY_DIR),
                ResolvedMotionFrame::basis,
            );
            kin.pos + basis.to_world(ae::Vec2::new(offset.x * facing.unwrap_or(kin.facing), offset.y))
        };
        let pos = match at {
            Where::World(_) => unreachable!(),
            Where::Body => kin.pos,
            Where::Offset(offset) => kin.pos + ae::Vec2::from(*offset),
            Where::Ahead(offset) => ahead((*offset).into()),
            Where::Point(name) => {
                let (rig, pose, feet) = self.rigs.get(scope).map_err(|_| "no_rig")?;
                let feet = rig_feet_from_centre(feet, Some(kin));
                let (_, point) = pose
                    .attachments_from_centre(&rig.0, feet)
                    .ok_or("no_pose")?
                    .find(|(key, _)| *key == name)
                    .ok_or("no_point")?;
                ahead(point)
            }
            Where::Part(spot) => {
                let landmarks = self.landmarks.as_ref().ok_or("no_art")?;
                return part_position(landmarks, scope, kin, spot).ok_or("no_part");
            }
        };
        Ok((pos, None))
    }
}

fn part_position(
    landmarks: &BodyLandmarks,
    owner: Entity,
    kin: &ae::BodyKinematics,
    spot: &PartSpot,
) -> Option<(ae::Vec2, Option<f32>)> {
    let part = match spot.part {
        ArtPart::Visor => Some(ambition_characters::actor::PartBox::Visor),
        ArtPart::Hand => None,
    };
    let requested: Vec<_> = spot.rows.iter().map(String::as_str).collect();
    let rows = landmarks.rows_for_stance(owner, &requested);
    let rows: Vec<_> = rows.iter().map(String::as_str).collect();
    let landmark = ambition_characters::actor::Landmark::ALL
        .into_iter()
        .find(|landmark| landmark.attachment() == spot.landmark)?;
    let point = landmarks.in_rig_space(
        owner,
        landmark,
        LandmarkPose::Row {
            chain: &rows,
            elapsed_s: spot.elapsed,
            looping: spot.looping,
        },
    )?;
    let width = part
        .and_then(|part| landmarks.part_box_in_row(owner, part, &rows, spot.elapsed, spot.looping, spot.inset_px))
        .map(|bounds| bounds.height());
    Some((landmarks.place_rig_point(owner, point, kin).ok()?, width))
}
