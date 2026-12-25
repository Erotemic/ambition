//! The one landmark query: where a body's hand, head or foot is.
//!
//! A consumer (a pet gesture, a muzzle, a rider's grip) asks [`BodyLandmarks`]
//! for a [`Landmark`] of a body. Two sources can answer, and the consumer does
//! not know which did (ruling Q41,
//! `docs/planning/engine/runtime-rigged-sprite-animation.md`):
//!
//! 1. the body's rig ([`BodyRig`]), from its solved pose;
//! 2. the landmark table its character's art package publishes
//!    (`ambition_sprite_sheet::baked_landmarks`), at the scale the body's art
//!    is drawn at.
//!
//! The rig outranks the table. A body that neither answers gives `None`, and
//! the consumer states its own fallback: there is no silent default offset.
//!
//! ⛔ Every input is a SIMULATION fact: the body's clocks, its rig, its worn
//! character, and its drawn scale (`SpritePosedBody`, `ActorRenderSize`), all
//! rollback state. Nothing reads a render transform. So an answer needs no
//! state of its own and is the same after a restore.
//!
//! Space: an answer is in the body's rig space (feet origin, +x the way the
//! body faces, +y down, world units), or in the world.

use bevy::ecs::system::SystemParam;
use bevy::math::Vec2;
use bevy::prelude::*;

use ambition_characters::actor::body_rig::PreparedBodyRig;
use ambition_characters::actor::{BodyLandmarkTable, Landmark, CharacterForm};
use ambition_platformer2d_core as ae;

use crate::body_rig::{select_pose_frame, BodyRig, BodyRigPose};
use crate::hurtbox_resolution::{BodyPoseClock, Gait};

/// The pose a landmark is asked in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LandmarkPose<'a> {
    /// The pose the body's clocks select this tick.
    ThisTick,
    /// A named row on its own clock, in simulation seconds.
    Row { chain: &'a [&'a str], elapsed_s: f32, looping: bool },
    /// The first clip of `chain` at normalized progress in `[0, 1]`.
    Clip { chain: &'a [&'a str], phase: f32 },
}

/// The body clocks that select this tick's pose: the move clock, then the
/// pose clock ([`select_pose_frame`]).
#[derive(Debug, Clone, Copy, Default)]
pub struct PoseClocks<'a> {
    pub active_move: Option<(&'a ambition_entity_catalog::ClipBinding, f32)>,
    pub pose: Option<(&'a str, f32)>,
    pub gait: Option<(Gait, f32)>,
}

/// `landmark` from a rig, in rig space.
///
/// This tick's pose is the body's resolved [`BodyRigPose`]. A named clip is
/// solved here: a script asks for it a few times, not every tick.
pub fn rig_landmark(
    landmark: Landmark,
    pose: LandmarkPose<'_>,
    rig: &PreparedBodyRig,
    resolved: Option<&BodyRigPose>,
) -> Option<Vec2> {
    match pose {
        LandmarkPose::ThisTick => resolved?.attachment(rig, landmark.attachment()),
        LandmarkPose::Row { chain, elapsed_s, looping } => {
            let attachment = &rig.attachments()[rig.attachment_index(landmark.attachment())?];
            let (name, clip) = rig.first_clip(chain.iter().copied())?;
            let mut joints = Vec::new();
            rig.solve(name, ambition_characters::actor::body_rig::clip_frame_at_time(elapsed_s, clip.frame_duration_s, clip.frames.len(), looping), &mut joints)
                .then(|| joints[usize::from(attachment.joint)].transform_point2(attachment.offset))
        }
        LandmarkPose::Clip { chain, phase } => {
            let attachment = &rig.attachments()[rig.attachment_index(landmark.attachment())?];
            let (name, clip) = rig.first_clip(chain.iter().copied())?;
            let mut joints = Vec::new();
            rig.solve(name, clip.frame_at_phase(phase), &mut joints)
                .then(|| joints[usize::from(attachment.joint)].transform_point2(attachment.offset))
        }
    }
}

/// `landmark` from a package's table, in rig space.
///
/// `world_per_pixel` is the world size of one sheet pixel of THIS body: the
/// table is in sheet pixels, and two bodies of one character can be drawn at
/// two sizes.
pub fn package_landmark(
    landmark: Landmark,
    pose: LandmarkPose<'_>,
    table: &BodyLandmarkTable,
    world_per_pixel: f32,
    clocks: PoseClocks<'_>,
) -> Option<Vec2> {
    let pixels = match pose {
        LandmarkPose::ThisTick => {
            let (clip, frame) = select_pose_frame(table, clocks.active_move, clocks.pose, clocks.gait)?;
            table.point(landmark, clip, frame)
        }
        LandmarkPose::Row { chain, elapsed_s, looping } => {
            let (name, clip) = table.first_clip(chain.iter().copied())?;
            table.point(landmark, name, ambition_characters::actor::body_rig::clip_frame_at_time(elapsed_s, clip.frame_duration_s, clip.frames.len(), looping))
        }
        LandmarkPose::Clip { chain, phase } => {
            let (name, _) = table.first_clip(chain.iter().copied())?;
            table.point_at_phase(landmark, name, phase)
        }
    }?;
    Some(pixels * world_per_pixel)
}

/// The world size of one sheet pixel of a body's art.
///
/// A posed body states it. Any other body states the quad its frame is drawn
/// in, and the frame's pixel height gives the scale. A body that states
/// neither is drawn at a size the renderer derives, which the simulation does
/// not hold: it has no scale and so no package answer.
pub fn drawn_world_per_pixel(
    posed: Option<&ambition_sprite_sheet::character::SpritePosedBody>,
    render_size: Option<&crate::components::ActorRenderSize>,
    frame_height: f32,
) -> Option<f32> {
    posed
        .map(|posed| posed.world_per_pixel)
        .or_else(|| render_size.map(|size| size.0.y / frame_height.max(1.0)))
        .filter(|scale| scale.is_finite() && *scale > 0.0)
}

/// The landmark query. See the module docs.
///
/// It reads no `BodyKinematics`, so a system that moves bodies can hold it. A
/// caller that wants a world place gives the kinematics it already holds
/// ([`BodyLandmarks::in_world`]).
#[derive(SystemParam)]
pub struct BodyLandmarks<'w, 's> {
    sprite_content: Res<'w, ambition_sprite_sheet::SpriteContent>,
    /// The running session's frozen cast (`SessionCast`), not the App's.
    characters: ambition_characters::prepared::SessionCast<'w>,
    bodies: Query<
        'w,
        's,
        (
            Option<&'static CharacterForm>,
            Option<&'static ambition_sprite_sheet::character::SpritePosedBody>,
            Option<&'static crate::components::ActorRenderSize>,
            (Option<&'static BodyRig>, Option<&'static BodyRigPose>),
            Option<&'static crate::moveset::MovePlayback>,
            Option<&'static BodyPoseClock>,
            Option<&'static crate::body_rig::RigFeetOffset>,
        ),
    >,
}

impl BodyLandmarks<'_, '_> {
    /// `landmark` of `body` in its rig space: an offset from its feet, +x the
    /// way it faces, +y down, in world units. `None` when the body has no rig
    /// attachment and no published point of that name in that pose.
    pub fn in_rig_space(&self, body: Entity, landmark: Landmark, pose: LandmarkPose<'_>) -> Option<Vec2> {
        let (worn, posed, render_size, (rig, resolved), playback, clock, _) = self.bodies.get(body).ok()?;
        if let Some(point) = rig.and_then(|rig| rig_landmark(landmark, pose, rig.0.as_ref(), resolved)) {
            return Some(point);
        }
        let sheet = self.characters.get()?.get(worn?.id())?.sheet.as_deref()?;
        let table = ambition_sprite_sheet::baked_landmarks::body_landmarks(&self.sprite_content, sheet)?;
        let world_per_pixel = drawn_world_per_pixel(posed, render_size, table.frame_height)?;
        let clocks = PoseClocks {
            active_move: playback.map(|playback| (&playback.spec.clip, playback.phase())),
            pose: clock.map(|clock| (clock.pose.as_str(), clock.elapsed_s)),
            gait: clock.map(|clock| (clock.gait, clock.gait_elapsed_s)),
        };
        package_landmark(landmark, pose, &table, world_per_pixel, clocks)
    }

    /// Select the authored stance variant of a requested row.
    pub fn rows_for_stance(&self, body: Entity, rows: &[&str]) -> Vec<String> {
        let crouched = self.bodies.get(body).ok().and_then(|(_, _, _, _, _, clock, _)| clock)
            .is_some_and(|clock| clock.pose == crate::hurtbox_resolution::POSE_CROUCH);
        rows.iter().map(|row| ambition_sprite_sheet::character::stance_row(row, crouched)).collect()
    }

    /// The hand the character of `body` states it makes a gesture with: the
    /// near hand when it states none, or wears no character.
    pub fn stated_gesture_hand(&self, body: Entity) -> ambition_characters::actor::GestureHand {
        self.bodies
            .get(body)
            .ok()
            .and_then(|(worn, ..)| Some(self.characters.get()?.get(worn?.id())?.gesture_hand))
            .unwrap_or_default()
    }

    /// The hand `body` makes a gesture with (a pet, a shot), in its rig
    /// space: the hand its character states
    /// ([`ambition_characters::actor::GestureHand`], the near hand when it
    /// states none), else the other hand.
    pub fn gesture_hand(&self, body: Entity, pose: LandmarkPose<'_>) -> Option<Vec2> {
        self.stated_gesture_hand(body)
            .hands()
            .into_iter()
            .find_map(|hand| self.in_rig_space(body, hand, pose))
    }

    /// `part` of `body` this tick, in its rig space (an offset from its feet,
    /// +x the way it faces, +y down, world units), with the row of its art it
    /// is drawn in, drawn in `inset_px` sheet pixels from its art's bounds.
    /// `None` when its art publishes no such box in this frame.
    ///
    /// Only a package answers: a rig publishes points, not boxes.
    pub fn part_box(
        &self,
        body: Entity,
        part: ambition_characters::actor::PartBox,
        inset_px: f32,
    ) -> Option<(bevy::math::Rect, String)> {
        let (worn, posed, render_size, _, playback, clock, _) = self.bodies.get(body).ok()?;
        let sheet = self.characters.get()?.get(worn?.id())?.sheet.as_deref()?;
        let table = ambition_sprite_sheet::baked_landmarks::body_landmarks(&self.sprite_content, sheet)?;
        let world_per_pixel = drawn_world_per_pixel(posed, render_size, table.frame_height)?;
        let (clip, frame) = select_pose_frame(
            &*table,
            playback.map(|playback| (&playback.spec.clip, playback.phase())),
            clock.map(|clock| (clock.pose.as_str(), clock.elapsed_s)),
            clock.map(|clock| (clock.gait, clock.gait_elapsed_s)),
        )?;
        let pixels = table.part_box(part, clip, frame)?.inflate(-inset_px);
        if pixels.is_empty() {
            return None;
        }
        Some((
            bevy::math::Rect::from_corners(pixels.min * world_per_pixel, pixels.max * world_per_pixel),
            clip.to_owned(),
        ))
    }

    /// `part` of `body` in its rig space, in the first of `rows` its art
    /// has, `elapsed_s` into that row on the row's own loop rule: the row a
    /// module draws the body in, which its pose clocks do not hold. Drawn in
    /// `inset_px` sheet pixels from its art's bounds, as [`Self::part_box`].
    /// `None` when its art has none of the rows or does not draw the part in
    /// that frame.
    pub fn part_box_in_row(
        &self,
        body: Entity,
        part: ambition_characters::actor::PartBox,
        rows: &[&str],
        elapsed_s: f32,
        looping: bool,
        inset_px: f32,
    ) -> Option<bevy::math::Rect> {
        let (worn, posed, render_size, ..) = self.bodies.get(body).ok()?;
        let sheet = self.characters.get()?.get(worn?.id())?.sheet.as_deref()?;
        let table = ambition_sprite_sheet::baked_landmarks::body_landmarks(&self.sprite_content, sheet)?;
        let world_per_pixel = drawn_world_per_pixel(posed, render_size, table.frame_height)?;
        let (name, clip) = table.first_clip(rows.iter().copied())?;
        let pixels = table.part_box(part, name, ambition_characters::actor::body_rig::clip_frame_at_time(elapsed_s, clip.frame_duration_s, clip.frames.len(), looping))?.inflate(-inset_px);
        (!pixels.is_empty())
            .then(|| bevy::math::Rect::from_corners(pixels.min * world_per_pixel, pixels.max * world_per_pixel))
    }

    /// Place a canonical rig point through the body's accepted material map.
    pub fn place_rig_point(
        &self,
        body: Entity,
        point: Vec2,
        kin: &ae::BodyKinematics,
    ) -> Result<Vec2, ae::frame::NumericFault> {
        let feet = self.bodies.get(body).ok().and_then(|(.., feet)| feet);
        rig_point_in_world(point, feet, kin)
    }

    /// A landmark in the root chart. A missing landmark is not a failed map.
    pub fn in_world(
        &self,
        body: Entity,
        landmark: Landmark,
        pose: LandmarkPose<'_>,
        kin: &ae::BodyKinematics,
    ) -> Result<Option<Vec2>, ae::frame::NumericFault> {
        self.in_rig_space(body, landmark, pose)
            .map(|point| self.place_rig_point(body, point, kin)).transpose()
    }

    /// The gesture hand in the root chart, with the same map as the body.
    pub fn gesture_hand_in_world(
        &self,
        body: Entity,
        pose: LandmarkPose<'_>,
        kin: &ae::BodyKinematics,
    ) -> Result<Option<Vec2>, ae::frame::NumericFault> {
        self.gesture_hand(body, pose)
            .map(|point| self.place_rig_point(body, point, kin)).transpose()
    }
}

/// Map a feet-relative rig point with canonical facing and physical material.
pub fn rig_point_in_world(
    point: Vec2,
    feet: Option<&crate::body_rig::RigFeetOffset>,
    kin: &ae::BodyKinematics,
) -> Result<Vec2, ae::frame::NumericFault> {
    let canonical = crate::body_rig::rig_feet_from_centre(feet, Some(kin)) + point;
    kin.material_map()?.point(BodyRigPose::to_body(canonical, kin.facing, Vec2::Y))
}

/// Where a body's hand is when neither its rig nor its art answers: a fixed
/// fraction of its height ahead of and above its centre, in its own side and
/// down axes.
const FIXED_HAND_OFFSET: Vec2 = Vec2::new(0.18, -0.05);

/// The fixed hand of a body at `pos`, facing `facing`, `height` tall, under
/// plain downward gravity.
pub fn fixed_hand_world_pos(pos: Vec2, facing: f32, height: f32) -> Vec2 {
    fixed_hand_world_pos_in_frame(pos, facing, height, Vec2::new(0.0, 1.0))
}

/// The fixed hand of a body under the acceleration frame `gravity_dir`.
/// `facing` is local side-facing, so the offset is in the body's side and
/// down axes and is then resolved to the world.
pub fn fixed_hand_world_pos_in_frame(pos: Vec2, facing: f32, height: f32, gravity_dir: Vec2) -> Vec2 {
    let facing_sign = if facing >= 0.0 { 1.0 } else { -1.0 };
    let hand_local = Vec2::new(FIXED_HAND_OFFSET.x * height * facing_sign, FIXED_HAND_OFFSET.y * height);
    pos + ae::AccelerationFrame::new(gravity_dir).to_world(hand_local)
}

/// Where `body` holds a weapon or an item, in the world, on this tick.
///
/// It is the hand the body's rig or its art puts there
/// ([`BodyLandmarks::gesture_hand_in_world`], ruling Q41). A body that
/// publishes no hand, or states no art scale, answers with the fixed hand
/// ([`fixed_hand_world_pos`]), mapped by physical material.
///
/// ONE answer for three readers, so that they agree: the muzzle of a weapon
/// that fires from the hand, the place of a held item, and the prop the
/// presentation draws over the hand.
pub fn holding_hand_world(
    landmarks: &BodyLandmarks,
    body: Entity,
    kin: &ae::BodyKinematics,
) -> Result<Vec2, ae::frame::NumericFault> {
    hand_or_fixed(landmarks.gesture_hand_in_world(body, LandmarkPose::ThisTick, kin), kin)
}

/// Use the fixed hand only when the body has no landmark.
fn hand_or_fixed(
    hand: Result<Option<Vec2>, ae::frame::NumericFault>,
    kin: &ae::BodyKinematics,
) -> Result<Vec2, ae::frame::NumericFault> {
    match hand? {
        Some(hand) => Ok(hand),
        None => kin.material_map()?.point(fixed_hand_world_pos(Vec2::ZERO, kin.facing, kin.canonical_size.y)),
    }
}

#[cfg(test)]
mod tests;
