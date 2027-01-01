//! Per-entity animation cursor component.
//!
//! [`CharacterAnimator`] tracks the current animation, frame index,
//! per-frame elapsed time, and a "non-looping clip held" flag for
//! Slash / Hit / Death. Each frame, [`CharacterAnimator::tick`]
//! advances the cursor by `dt` and returns the flat atlas index
//! the renderer should display.

use bevy::prelude::*;

use super::anim::{non_looping, phase_frame_position, CharacterAnim};
use super::sheets::{trimmed_render, CharacterSheetSpec};
use super::social::{self, social_row, Posture, SocialDraw};
use super::{CharacterSpriteAsset, CharacterSpritePage};

#[derive(Clone, Copy, Debug)]
pub struct RenderBasis {
    pub render_size: Vec2,
    pub feet_anchor: Vec2,
}

/// A body whose sheet can sit sits when it has stood idle this long (s).
pub const SIT_AFTER_IDLE_S: f32 = 1.5;

/// The row a dead body is drawn from once its `death` row has played: the
/// body lying there, on a loop. Optional; a sheet without it holds the last
/// frame of its death row. Publishing one states the corpse pose outright.
pub const DEATH_IDLE: &str = "death_idle";

/// Per-character animation cursor.
///
/// `Clone`: a second picture of one body (a limb drawn by itself through a
/// portal pair, `rigged::limb_twin`) follows the body's cursor.
#[derive(Component, Clone)]
pub struct CharacterAnimator {
    pub spec: CharacterSheetSpec,
    /// Per-page texture and layout handles, cloned from the source asset. The
    /// renderer swaps the `Sprite` image and layout when the animation is on
    /// another page of a split sheet. Length is 1 for a single-PNG sheet.
    pub pages: Vec<CharacterSpritePage>,
    pub current: CharacterAnim,
    /// The authored clip row slot, when a requested clip exists on this sheet.
    ///
    /// `current` has only the semantic body states. Fighter sheets also have
    /// rows with no variant (`smash_forward`, `air_dodge`, `tumble`). When this
    /// is `Some`, the row decides the drawing and `current` does not.
    /// `None` means draw the semantic pose.
    clip_slot: Option<usize>,
    /// Which occurrence of its event the drawn clip pictures (the body's
    /// count of registered strikes, for a recoil), when the request names
    /// one. See [`Self::note_clip_occurrence`].
    clip_occurrence: Option<u32>,
    /// The pose whose transitions the clip shown takes ([`Self::transition_beat`]).
    clip_beat: Option<CharacterAnim>,
    /// Clock supplied by the current clip request.
    clip_cursor: Option<ClipCursor>,
    /// The clip row loops on the sheet's clock ([`Self::request_loop`]).
    clip_loops: bool,
    /// Drawing the current row's MIRROR row (the character seen from its other
    /// side) instead of flipping it. Set each frame by [`Self::face`].
    mirrored: bool,
    pub frame: usize,
    pub elapsed: f32,
    /// Once a non-looping clip (Slash/Hit/Death) finishes its last frame
    /// we hold there until `set` switches to a new animation.
    pub clip_held: bool,
    social_pose: SocialPose,
    /// How long the body has asked for its idle pose with no clip (s). A
    /// sheet that can sit sits when this passes [`SIT_AFTER_IDLE_S`].
    idle_for: f32,
    /// The pose the body last asked for, AS ASKED: before the sheet resolved
    /// it to a row it has ([`Self::asked`]).
    asked: CharacterAnim,
    /// How long the body has asked for `asked` (s).
    asked_for: f32,
    /// Base render size + anchor, set at spawn.
    pub render_basis: Option<RenderBasis>,
    /// The sprite samples half a texel inside each frame
    /// ([`Self::sample_rect`]). For a piece of built world that touches the
    /// next piece.
    pub samples_inside_frame: bool,
    sample_x: Option<Vec2>,
    /// The owner of the sprite sized its quad, and a frame does not size it
    /// again: a column that tiles fills its box
    /// (`CharacterSheetSpec::column_slices`), not the trimmed rect of a frame.
    pub keeps_its_quad: bool,
    /// The cursor for the legs or gait under a clip.
    legs: Option<LegsCursor>,
    gait_carried: bool,
    /// The pose the body left for a clip, and its cursor then. Legs that go
    /// on in that pose under the clip start from it: a walk does not start
    /// again when a swing does.
    left: Option<LegsCursor>,
    /// The way the art was last asked to face ([`Self::face`]), and how long
    /// the turn it started still shows the `front` row (s).
    faced: Option<bool>,
    turn_left: f32,
    /// The head turned up over the row the body is drawn in, as the named row
    /// turns it at the fraction (`RiggedSpriteAsset::head_turned_as`): a body
    /// that looks up while it walks or runs. `None`: the head of the row.
    pub head_turn: Option<(&'static str, f32)>,
    /// The face drawn as in this row's frame, over the pose of the row the
    /// body is drawn in (`RiggedSpriteAsset::face_as`): a hurt expression
    /// that keeps the pose. `None`: the face of the row.
    pub expression: Option<(String, usize)>,
    /// The slot and frame of the row whose face speaks on the row the body is
    /// drawn in (`RiggedSpriteAsset::speak_as`). [`Self::expression`] wins.
    pub talk_face: Option<(usize, usize)>,
    /// Rows drawn over the row the body is drawn in, the first the furthest
    /// from the viewer in front and behind, each at this frame
    /// (`RiggedSpriteAsset::layer_over`): a ward that keeps its own clock;
    /// and whether the body is drawn mirrored, which the layer undoes so it
    /// keeps its turn when the body turns round. Empty: no layer.
    pub layers: Vec<(String, usize, bool)>,
    /// The share of its health the body has lost (0 whole, 1 spent): its
    /// wound tracks show this much (`RiggedSpriteAsset::wounded_by`).
    pub wounds: f32,
    /// A developer holds the body on this picture to look at it. What the body
    /// does is not drawn until it is cleared.
    pub studied: Option<StudiedCell>,
}

/// One frame of one row, and whether the body is turned from the way it faces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StudiedCell {
    pub slot: usize,
    pub frame: usize,
    pub turned: bool,
}

/// How long a body that turns round at rest shows its `front` row (s): the
/// turn goes through the view that faces the viewer.
pub const TURN_THROUGH_FRONT_S: f32 = 0.26;

/// A pose's row cursor, for the legs under a clip.
#[derive(Clone, Copy, Debug, PartialEq)]
struct LegsCursor {
    anim: CharacterAnim,
    frame: usize,
    elapsed: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SocialPose {
    Stand,
    SittingDown,
    Sitting,
    StandingUp,
}

#[derive(Clone, Copy, Debug)]
enum ClipCursor {
    Phase { progress: f32, looping: bool },
    ActionSeconds(f32),
}

impl CharacterAnimator {
    pub fn new(asset: &CharacterSpriteAsset) -> Self {
        Self {
            spec: asset.spec.clone(),
            pages: asset.pages.clone(),
            current: CharacterAnim::Idle,
            // No move is playing on a body that has just been built.
            clip_slot: None,
            clip_occurrence: None,
            clip_beat: None,
            clip_cursor: None,
            clip_loops: false,
            mirrored: false,
            frame: 0,
            elapsed: 0.0,
            clip_held: false,
            social_pose: SocialPose::Stand,
            idle_for: 0.0,
            asked: CharacterAnim::Idle,
            asked_for: 0.0,
            render_basis: None,
            samples_inside_frame: false,
            sample_x: None,
            keeps_its_quad: false,
            legs: None,
            gait_carried: false,
            left: None,
            faced: None,
            turn_left: 0.0,
            head_turn: None,
            expression: None,
            talk_face: None,
            layers: Vec::new(),
            wounds: 0.0,
            studied: None,
        }
    }

    /// Continue a matching clip on the replacement sheet. Bind the row by
    /// name because the replacement can store the rows in a different order.
    /// Use the initial pose when the replacement has no compatible row.
    pub fn continued_on(&self, fresh: Self) -> Self {
        if self.spec.target() != fresh.spec.target()
            || self.spec.authored_faces_left() != fresh.spec.authored_faces_left()
        {
            return fresh;
        }
        let Some(old_slot) = self.clip_slot.or_else(|| self.spec.row_for_anim(self.current)) else {
            return fresh;
        };
        let new_slot = if self.clip_slot.is_some() {
            self.spec.row_name(old_slot).and_then(|row| fresh.spec.clip_slot([row]))
        } else {
            fresh.spec.row_for_anim(self.current)
        };
        let Some((new_slot, elapsed_scale)) = new_slot
            .and_then(|slot| self.replacement_elapsed_scale(old_slot, &fresh, slot).map(|scale| (slot, scale)))
        else {
            return fresh;
        };
        let keep_legs = |mut cursor: LegsCursor| {
            let old = self.spec.row_for_anim(cursor.anim)?;
            let new = fresh.spec.row_for_anim(cursor.anim)?;
            cursor.elapsed *= self.replacement_elapsed_scale(old, &fresh, new)?;
            Some(cursor)
        };
        let legs = self.legs.and_then(keep_legs);
        let left = self.left.and_then(keep_legs);
        let mirrored = self.faced == Some(true) && fresh.spec.mirror_slot(new_slot).is_some();
        Self {
            spec: fresh.spec,
            pages: fresh.pages,
            render_basis: fresh.render_basis,
            samples_inside_frame: fresh.samples_inside_frame,
            sample_x: fresh.sample_x,
            keeps_its_quad: fresh.keeps_its_quad,
            clip_slot: self.clip_slot.map(|_| new_slot),
            elapsed: self.elapsed * elapsed_scale,
            mirrored,
            legs,
            left,
            gait_carried: self.gait_carried && legs.is_some(),
            ..self.clone()
        }
    }

    fn replacement_elapsed_scale(&self, old_slot: usize, fresh: &Self, new_slot: usize) -> Option<f32> {
        let old = self.spec.row_at(old_slot);
        let new = fresh.spec.row_at(new_slot);
        if self.spec.row_name(old_slot) != fresh.spec.row_name(new_slot) || old.frame_count != new.frame_count {
            return None;
        }
        Some(if old.duration_secs > 0.0 { new.duration_secs / old.duration_secs } else { 0.0 })
    }

    /// The part of the current frame that a sprite samples, measured from the
    /// corner of the frame's atlas rect (`Sprite::rect`), when this animator
    /// samples inside its frames. `None`: sample the whole frame.
    ///
    /// A filtered sample at the edge of a quad takes part of its colour from
    /// the texel outside the frame, and that texel is transparent padding. So
    /// the edge row of the quad is drawn part transparent and darker, and two
    /// pieces that touch or overlap show a line between them. Half a texel
    /// inside the frame, the edge sample is the centre of the frame's own edge
    /// texel.
    ///
    /// The atlas cell already excludes any whole-texel inset.
    pub fn sample_rect(&self) -> Option<bevy::math::Rect> {
        if !self.samples_inside_frame || (self.sample_x.is_none() && self.spec.frame_sample_inset > 0) {
            return None;
        }
        let frame = self.spec.frame_trim_at(self.drawn_slot(), self.frame).trimmed;
        let cell = crate::frames::inset_rect(URect::from_corners(UVec2::ZERO, frame), self.spec.frame_sample_inset);
        let size = cell.size().as_vec2();
        let edge = if cell.min == UVec2::ZERO && size.min_element() > 1.0 {
            Vec2::splat(0.5)
        } else {
            Vec2::ZERO
        };
        if let Some(span) = self.sample_x {
            let width = size.x - 2.0 * edge.x;
            return Some(bevy::math::Rect::new(edge.x + width * span.x, edge.y, edge.x + width * span.y, size.y - edge.y));
        }
        (edge != Vec2::ZERO).then(|| bevy::math::Rect::from_corners(edge, size - edge))
    }

    /// Sample the fraction of the frame between the start and end in `span`.
    pub fn crop_frame_x(&mut self, span: Vec2) {
        self.samples_inside_frame = true;
        self.sample_x = Some(span);
    }

    /// Initialize the full-logical trim basis once.
    ///
    /// Ordinary construction sets this before the sprite is drawable, so frame
    /// zero has correct trimmed geometry. The animation chokepoint keeps a
    /// fallback that captures the basis for specialized or legacy paths. After
    /// it is set, the basis does not change: all trimmed frames project from it.
    pub fn ensure_render_basis(&mut self, render_size: Vec2, feet_anchor: Vec2) {
        if self.render_basis.is_none() {
            self.render_basis = Some(RenderBasis {
                render_size,
                feet_anchor,
            });
        }
    }

    /// The trimmed render size and anchor for the current frame.
    /// Same rule as [`Self::tick`]: if a clip is playing, the slot decides.
    pub fn current_render(&self) -> Option<(Vec2, Vec2)> {
        if !self.spec.is_trimmed() {
            return None;
        }
        let basis = self.render_basis.as_ref()?;
        let trim = self.spec.frame_trim_at(self.drawn_slot(), self.frame);
        // A mirror row is the whole frame mirrored, so its feet sit at the
        // mirrored anchor: the same answer a flip of the authored row gives.
        let mut anchor = basis.feet_anchor;
        if self.mirrored {
            anchor.x = -anchor.x;
        }
        Some(trimmed_render(&trim, basis.render_size, anchor))
    }

    /// True when the sheet has more than one page image, so the renderer must
    /// select the page each frame.
    pub fn is_paged(&self) -> bool {
        self.pages.len() > 1
    }

    /// The sheet ROW this frame is being drawn from, as an index into
    /// `record.rows`.
    ///
    /// This is the row, not the pose. A sheet can draw `current` from a row with
    /// a different name, and a playing clip uses a row `current` does not name.
    /// Code that reproduces the screen (the moveset inspector) needs this row.
    ///
    /// `None` when the sheet has no row for the current pose. The caller must
    /// then draw nothing, not guess a row.
    pub fn drawn_row(&self) -> Option<usize> {
        let authored = match self.clip_slot {
            Some(slot) => Some(slot),
            None => self.spec.row_for_anim(self.current),
        }?;
        Some(self.mirror_of(authored))
    }

    /// The row slot the authored drawing comes from (clip or pose), before
    /// facing.
    pub fn authored_slot(&self) -> usize {
        self.clip_slot
            .unwrap_or_else(|| self.spec.slot_for_anim(self.current))
    }

    /// The name of the row that the authored drawing comes from.
    pub fn authored_row_name(&self) -> Option<&str> {
        self.spec.row_name(self.authored_slot())
    }

    /// [`Self::authored_row_name`], with the frame of it that is drawn.
    pub fn authored_row_frame(&self) -> Option<(&str, usize)> {
        Some((self.authored_row_name()?, self.frame))
    }

    /// `slot`, or its mirror row while drawing the other side.
    fn mirror_of(&self, slot: usize) -> usize {
        if self.mirrored {
            self.spec.mirror_slot(slot).unwrap_or(slot)
        } else {
            slot
        }
    }

    /// The row slot actually drawn this frame.
    fn drawn_slot(&self) -> usize {
        self.mirror_of(self.authored_slot())
    }

    /// Whether this frame draws the current row's MIRROR row (set by
    /// [`Self::face`]). Its feet are at the mirrored anchor
    /// ([`Self::current_render`]); a renderer placing the frame itself must
    /// mirror the anchor too.
    pub fn draws_mirror_row(&self) -> bool {
        self.mirrored
    }

    /// Get the last facing relative to the authored art.
    pub fn mirrors_authored_facing(&self) -> Option<bool> {
        self.faced
    }

    /// Face the drawing. `flip` is whether the renderer would mirror the art;
    /// the answer is whether it STILL must.
    ///
    /// A sheet drawn from both sides (`SheetRow::mirror_of`) answers a flip by
    /// drawing the mirror row, so an asymmetric character keeps its asymmetry
    /// on the correct side; every other sheet is flipped as before. Call after
    /// the frame's request and before [`Self::tick`].
    pub fn face(&mut self, flip: bool) -> bool {
        // A body at rest that turns round shows its `front` row for
        // [`TURN_THROUGH_FRONT_S`], when its sheet has one. The first facing
        // of a body is not a turn. A sheet with no such row turns at once, as
        // a very large body does (it has no view from the front).
        let turned = self.faced.is_some_and(|faced| faced != flip);
        self.faced = Some(flip);
        if turned && self.asked == CharacterAnim::Idle && self.spec.clip_slot(["front"]).is_some() {
            let pose_showing = self.clip_slot.is_none() || self.turn_left > 0.0;
            if pose_showing {
                self.turn_left = TURN_THROUGH_FRONT_S;
                self.request_loop(["front"], CharacterAnim::Idle);
            }
        }
        self.mirrored = flip && self.spec.mirror_slot(self.authored_slot()).is_some();
        flip && !self.mirrored
    }

    /// The page image index the current frame draws from (per-frame, since a
    /// packed animation can span pages).
    pub fn current_page(&self) -> u32 {
        // A clip row can be on a different page than the semantic pose, and a
        // mirror row on a different page than its original.
        self.spec.page_of_at(self.drawn_slot(), self.frame)
    }

    /// The pose the body last asked for, and for how long (s).
    ///
    /// This is the pose as asked, and [`Self::current`] is the pose the sheet
    /// has for it. A sheet with no blink row draws its idle for a blink, and
    /// the body performs a blink all the same: what the engine does to a body
    /// that blinks (`BodyWarp`) reads this, and not the row.
    pub fn asked(&self) -> (CharacterAnim, f32) {
        (self.asked, self.asked_for)
    }

    fn note_asked(&mut self, anim: CharacterAnim) {
        if self.asked != anim {
            self.asked = anim;
            self.asked_for = 0.0;
        }
    }

    pub fn request(&mut self, anim: CharacterAnim) {
        self.note_asked(anim);
        let anim = self.spec.resolve_anim(anim);
        if self.current == anim && self.clip_slot.is_none() {
            return;
        }
        // A semantic request also clears the clip. A stale clip would pin the
        // body to one authored row.
        let had_clip = self.clip_slot.take().is_some();
        self.clip_cursor = None;
        self.clip_loops = false;
        if self.current == anim && !had_clip {
            return;
        }
        // Legs that went on in this pose under the clip go on from where
        // they are: the walk does not start again when the swing ends.
        let legs = self.legs.take().filter(|legs| legs.anim == anim);
        self.left = None;
        self.current = anim;
        (self.frame, self.elapsed) = legs.map_or((0, 0.0), |legs| (legs.frame, legs.elapsed));
        self.clip_held = false;
    }

    /// Count the time the body stands idle. `idle`: it asks for its idle pose
    /// and no clip this frame. Call it each frame before
    /// [`Self::request_actor_pose`].
    pub fn note_idle(&mut self, idle: bool, dt: f32) {
        self.idle_for = if idle { self.idle_for + dt.max(0.0) } else { 0.0 };
        // A turn is a thing a body does at rest: it ends when the body does
        // anything else.
        self.turn_left = if idle { (self.turn_left - dt.max(0.0)).max(0.0) } else { 0.0 };
    }

    /// Select a sheet-authored social pose for the addressed actor.
    ///
    /// A sheet that can sit sits in a conversation, and when the body has
    /// stood idle for [`SIT_AFTER_IDLE_S`]. Only a sheet whose sit rests on
    /// the ground ([`crate::SheetRecord::sits_on_ground`]) sits of itself: a
    /// seated pose on a bare floor sat on nothing (Jon, 2026-11-19). It gets up with its stand-up row
    /// when the conversation ends, and at once when the body moves: a body
    /// that walks does not wait for a pose.
    ///
    /// A body with a bound clip leaves the pose at once too, and plays the
    /// clip. A clip is slaved
    /// to what the body does, so a stand-up row shown first takes its start
    /// away: a dog that sat in the conversation stood up through the first
    /// part of its `petted` row, and the hand stroked the air where its head
    /// was to be.
    /// Returns whether the bound request supplied the selected row.
    pub fn request_actor_pose(
        &mut self,
        anim: CharacterAnim,
        clip: Option<usize>,
        conversation_held: bool,
        barking: bool,
    ) -> bool {
        let has_clip = clip.is_some();
        let can_sit = self.spec.record.sits_on_ground
            && self.spec.maps(CharacterAnim::SitDown)
            && self.spec.maps(CharacterAnim::SitIdle)
            && self.spec.maps(CharacterAnim::StandUp);
        if anim == CharacterAnim::Death {
            self.social_pose = SocialPose::Stand;
            // A chosen death style names its own row (the only clip a dead
            // body is given); the plain death plays the `death` row below.
            if let Some(slot) = clip {
                self.request_clip_slot(slot, anim);
                return true;
            }
            // The death row plays once. After it, a sheet that publishes a
            // `death_idle` row draws the body lying there from that row, on a
            // loop; a sheet with none holds the last frame of its death row.
            let corpse_row = self.spec.clip_slot([DEATH_IDLE]);
            let row_played = self.clip_slot.is_none()
                && self.current == self.spec.resolve_anim(CharacterAnim::Death)
                && self.clip_held;
            if corpse_row.is_some() && (row_played || self.clip_slot == corpse_row) {
                self.request_loop([DEATH_IDLE], anim);
            } else {
                self.request(anim);
            }
            return false;
        }
        if can_sit {
            if has_clip || (!conversation_held && anim != CharacterAnim::Idle) {
                self.social_pose = SocialPose::Stand;
            }
            let settled = !has_clip
                && (conversation_held || (anim == CharacterAnim::Idle && self.idle_for >= SIT_AFTER_IDLE_S));
            self.social_pose = match (settled, self.social_pose) {
                (true, SocialPose::Stand | SocialPose::StandingUp) => SocialPose::SittingDown,
                (true, SocialPose::SittingDown) if self.clip_held => SocialPose::Sitting,
                (false, SocialPose::Sitting | SocialPose::SittingDown) => SocialPose::StandingUp,
                (false, SocialPose::StandingUp) if self.clip_held => SocialPose::Stand,
                (_, phase) => phase,
            };
            let pose = match self.social_pose {
                SocialPose::SittingDown => Some(CharacterAnim::SitDown),
                SocialPose::Sitting => Some(CharacterAnim::SitIdle),
                SocialPose::StandingUp => Some(CharacterAnim::StandUp),
                SocialPose::Stand => None,
            };
            if let Some(pose) = pose {
                self.request(pose);
                return false;
            }
        }
        // A body at rest shows its side. The row that faces the viewer is
        // what a turn goes through ([`Self::face`]): Jon, 2026-10-13, "the
        // hall characters should probably default to the side view, maybe
        // they turn to face the player and have the animation move through
        // their front facing view (when the character has one)".
        if self.turn_left > 0.0 && !has_clip && !barking && anim == CharacterAnim::Idle {
            self.request_loop(["front"], anim);
            if self.clip_slot.is_some() {
                return false;
            }
        }
        if barking && self.spec.maps(CharacterAnim::Bark) {
            self.request(CharacterAnim::Bark);
        } else if let Some(slot) = clip {
            self.request_clip_slot(slot, anim);
            return true;
        } else {
            self.request(anim);
        }
        false
    }

    /// How this body speaks with the gesture `act` in what it was asked to draw:
    /// its pose `anim`, or the clip in `slot`. `None`: a death, a clip that a move
    /// or a scene owns, or the sit of a dog keeps the picture.
    pub fn social_draw(&self, anim: CharacterAnim, slot: Option<usize>, act: &str, held_pose: bool) -> Option<SocialDraw> {
        if anim == CharacterAnim::Death || self.spec.record.sits_on_ground {
            return None;
        }
        let row = match slot {
            Some(slot) => self.spec.row_name(slot)?,
            None => anim.row_name(),
        };
        if held_pose {
            return Some(social::face_row(&self.spec, act));
        }
        if row == "item_idle" {
            // Its free hand speaks, or its face does: the row with two free hands
            // would drop the item.
            return Some(match self.spec.row_names().position(|name| name == "item_talk") {
                Some(slot) => SocialDraw::Row(slot),
                None => social::face_row(&self.spec, act),
            });
        }
        if let Some(posture) = Posture::of_row(row) {
            return Some(social_row(&self.spec, posture, act));
        }
        // A body on its way keeps its gait, and its face speaks.
        matches!(anim, CharacterAnim::Walk | CharacterAnim::Run | CharacterAnim::Fly)
            .then(|| social::face_row(&self.spec, act))
            .filter(|_| matches!(row, "walk" | "run" | "sprint" | "fly" | "item_walk" | "item_run" | "item_sprint"))
    }

    /// Put the face of row `slot`, `elapsed` seconds into it, on the row drawn
    /// now. Call after [`Self::face`]: a mirrored body speaks with the mirror row.
    pub fn speak_with(&mut self, slot: Option<usize>, elapsed: f32) {
        self.talk_face = slot.map(|slot| {
            let slot = self.mirror_of(slot);
            let row = self.spec.row_at(slot);
            let step = (elapsed.max(0.0) / row.duration_secs.max(1e-3)) as usize;
            (slot, step % row.frame_count.max(1))
        });
    }

    /// A request names the occurrence of the event its row pictures. A new
    /// occurrence of an event already drawn (a second hit that asks for the
    /// same recoil row) starts the row again, where reselecting the row alone
    /// would keep its place. The same occurrence keeps its place, and a
    /// request that names none changes nothing.
    pub fn note_clip_occurrence(&mut self, occurrence: Option<u32>) {
        if self.clip_slot.is_some() && occurrence.is_some() && self.clip_occurrence.is_some() && occurrence != self.clip_occurrence {
            self.frame = 0;
            self.elapsed = 0.0;
            self.clip_held = false;
        }
        self.clip_occurrence = occurrence;
    }

    /// Say which pose's transitions the clip shown this frame takes, or
    /// `None` for one drawn sharp. Call each frame, after the request.
    pub fn note_clip_beat(&mut self, beat: Option<CharacterAnim>) {
        self.clip_beat = beat;
    }

    /// The pose whose transitions apply to what is drawn: the pose itself, or
    /// for a clip the beat its requester named ([`Self::note_clip_beat`]). A
    /// named row is not exempt from the policy for being named.
    pub fn transition_beat(&self) -> Option<CharacterAnim> {
        match self.clip_slot {
            None => Some(self.current),
            Some(_) => self.clip_beat,
        }
    }

    /// The authored row this animator draws, or `None` when it draws its
    /// semantic pose ([`Self::current`]).
    pub fn drawn_clip(&self) -> Option<&str> {
        self.clip_slot.map(|slot| self.spec.row_name_at(slot).1)
    }

    /// Play an authored CLIP if this sheet has one of `chain`; otherwise the
    /// semantic pose.
    ///
    /// Order: the exact row, then the author's fallbacks, then the structural
    /// pose ladder of [`Self::request`]. An unresolvable chain goes to the
    /// semantic ladder, not to row zero, so a missing attack row does not draw
    /// idle.
    pub fn request_clip<'a>(
        &mut self,
        chain: impl IntoIterator<Item = &'a str>,
        fallback: CharacterAnim,
    ) {
        self.clip_loops = false;
        let slot = if clip_trace_on() {
            let chain: Vec<&str> = chain.into_iter().collect();
            let slot = self.spec.clip_slot(chain.iter().copied());
            if slot != self.clip_slot {
                match slot {
                    Some(slot) => {
                        let (sheet, row) = self.spec.row_name_at(slot);
                        eprintln!("[clip] {sheet}: asked {chain:?}, drew {row}");
                    }
                    None => eprintln!("[clip] asked {chain:?}, no row: drew the pose {fallback:?}"),
                }
            }
            slot
        } else {
            self.spec.clip_slot(chain)
        };
        let Some(slot) = slot else {
            self.request(fallback);
            return;
        };
        self.request_clip_slot(slot, fallback);
    }

    fn request_clip_slot(&mut self, slot: usize, fallback: CharacterAnim) {
        // The pose behind the clip is what the body asks for.
        self.note_asked(fallback);
        // A row its rig authored as a loop (a dizzy, a sleep, the Admiral's
        // tumble) goes round on the sheet clock; an owner's phase or seconds
        // still drive it when given. Asked again every frame, so restate it.
        self.clip_loops = self.spec.named_clip_loops(slot);
        if self.clip_slot == Some(slot) {
            return;
        }
        if self.clip_slot.is_none() {
            // From a pose to a clip: where the pose was.
            self.left = Some(LegsCursor { anim: self.current, frame: self.frame, elapsed: self.elapsed });
        }
        self.clip_slot = Some(slot);
        self.frame = 0;
        self.elapsed = 0.0;
        self.clip_held = false;
    }

    /// LOOP an authored row on the sheet's own clock, if this sheet has one of
    /// `chain`; otherwise the semantic pose. For a drawing with no move behind
    /// it (a platform's sheet): [`Self::request_clip`] holds the last frame,
    /// because a move's timeline owns its length.
    pub fn request_loop<'a>(
        &mut self,
        chain: impl IntoIterator<Item = &'a str>,
        fallback: CharacterAnim,
    ) {
        self.request_clip(chain, fallback);
        if self.clip_slot.is_some() {
            self.clip_loops = true;
            self.clip_held = false;
        }
    }

    /// Loop the clip shown now on the sheet's clock, as [`Self::request_loop`]
    /// would have: for a caller that asks through a chain each frame
    /// ([`Self::request_actor_pose`]) and learns only after that the row is a
    /// stance with no end. Nothing when no clip shows.
    pub fn loop_clip(&mut self) {
        if self.clip_slot.is_some() {
            self.clip_loops = true;
            self.clip_held = false;
        }
    }

    /// An external clock supplies the frame and its fraction. It supplies
    /// zero for the final frame of a clip that does not loop.
    pub fn show_cell(&mut self, slot: usize, frame: usize, phase: f32) {
        let row = self.spec.row_at(slot);
        self.clip_slot = Some(slot);
        self.clip_cursor = None;
        self.clip_loops = true;
        self.mirrored = false;
        self.frame = frame.min(row.frame_count.saturating_sub(1));
        self.elapsed = phase * row.duration_secs;
        self.clip_held = phase == 0.0;
    }

    /// Hold the picture that a developer looks at, with no blend into it.
    pub fn study(&mut self, cell: StudiedCell) {
        (self.turn_left, self.clip_beat, self.clip_occurrence) = (0.0, None, None);
        self.show_cell(cell.slot, cell.frame, 0.0);
    }

    /// The slot of the authored row that is showing, when one is (and not a
    /// semantic pose).
    pub fn showing_clip(&self) -> Option<usize> {
        self.clip_slot
    }

    /// Whether an authored clip is showing and has reached its last frame,
    /// which it holds (an authored clip does not loop). What a presenter asks
    /// to chain one clip after another.
    pub fn clip_finished(&self) -> bool {
        self.clip_slot.is_some() && self.clip_held
    }

    /// Drive the current clip row by a move's normalized progress, or `None`
    /// to let it run on the sheet's own frame clock.
    ///
    /// Call after the frame's request: a request that changes the drawing
    /// clears it. A phase with no clip row showing is ignored — the body fell
    /// back to a semantic pose, which keeps its own clock.
    pub fn slave_clip_to(&mut self, phase: Option<f32>) {
        self.clip_cursor = self.clip_slot.and(phase.map(|progress| ClipCursor::Phase {
            progress,
            looping: false,
        }));
    }

    /// Drive the resolved row from elapsed seconds on an external clock.
    pub fn slave_clip_to_seconds(&mut self, elapsed: f32, looping: bool) {
        self.clip_cursor = self.clip_slot.map(|slot| ClipCursor::Phase {
            progress: self.seconds_phase(slot, elapsed, looping),
            looping,
        });
    }

    /// Sample the body's action clock with the selected row's loop rule.
    pub fn slave_clip_to_action_time(&mut self, elapsed: f32) {
        self.clip_cursor = self.clip_slot.map(|_| ClipCursor::ActionSeconds(elapsed));
    }

    /// The action occurrence and its elapsed seconds for pose modifiers.
    pub fn action_clip_time(&self) -> Option<(u32, f32)> {
        match self.clip_cursor {
            Some(ClipCursor::ActionSeconds(elapsed)) => self.clip_occurrence.map(|id| (id, elapsed)),
            _ => None,
        }
    }

    fn seconds_phase(&self, slot: usize, elapsed: f32, looping: bool) -> f32 {
        let duration = self.spec.duration_secs_at(slot);
        if duration <= 0.0 { return 0.0; }
        if looping { elapsed.max(0.0).rem_euclid(duration) / duration }
        else { (elapsed / duration).clamp(0.0, 1.0) }
    }

    fn clip_phase(&self, slot: usize) -> Option<f32> {
        match self.clip_cursor? {
            ClipCursor::Phase { progress, .. } => Some(progress),
            ClipCursor::ActionSeconds(elapsed) => Some(self.seconds_phase(slot, elapsed, self.clip_loops)),
        }
    }

    fn clip_wraps(&self) -> bool {
        match self.clip_cursor {
            Some(ClipCursor::Phase { looping, .. }) => looping,
            Some(ClipCursor::ActionSeconds(_)) | None => self.clip_loops,
        }
    }

    /// Call after the clip request. `legs` supplies the lower body of an
    /// upper-body clip. A whole-body clip can keep a `gait` cursor for its
    /// return to locomotion. Both use the clock of the pose they keep.
    pub fn under_clip(&mut self, legs: Option<CharacterAnim>, gait: Option<CharacterAnim>) {
        let gait = gait.filter(|_| legs.is_none());
        let legs = legs.or(gait)
            .filter(|_| self.clip_slot.is_some())
            .map(|anim| self.spec.resolve_anim(anim))
            .filter(|anim| self.spec.row_for_anim(*anim).is_some());
        self.gait_carried = gait.is_some() && legs.is_some();
        let Some(anim) = legs else {
            self.legs = None;
            return;
        };
        if self.legs.is_none_or(|legs| legs.anim != anim) {
            let from = self.left.filter(|left| left.anim == anim);
            self.legs = Some(from.unwrap_or(LegsCursor { anim, frame: 0, elapsed: 0.0 }));
        }
        self.left = None;
    }

    /// The row the head turns as ([`Self::head_turn`]) and the fraction: the
    /// look row's MIRROR row while the character shows its other side. That
    /// row turns the head the other way, so a body drawn from that side
    /// would otherwise look down while it means to look up. `None` with no
    /// turn, or when the sheet has no row of that name.
    pub fn head_turn_row(&self) -> Option<(usize, f32)> {
        let (look_row, fraction) = self.head_turn.filter(|(_, fraction)| *fraction > 0.0)?;
        let slot = self.spec.row_names().position(|name| name == look_row)?;
        Some((self.mirror_of(slot), fraction))
    }

    /// The legs under the clip drawn now: their row (the mirror row while
    /// the character shows its other side), the frame, and how far it has
    /// run toward the next (`0..1`). `None`: the clip's row is the whole body.
    pub fn legs_row(&self) -> Option<(usize, usize, f32)> {
        if self.gait_carried {
            return None;
        }
        self.clip_slot?;
        let legs = self.legs?;
        let slot = self.mirror_of(self.spec.row_for_anim(legs.anim)?);
        let row = self.spec.row_at(slot);
        let held = legs.frame + 1 >= row.frame_count && self.pose_plays_once(legs.anim);
        let t = if row.duration_secs > 0.0 && !held {
            (legs.elapsed / row.duration_secs).clamp(0.0, 1.0)
        } else {
            0.0
        };
        Some((slot, legs.frame.min(row.frame_count.saturating_sub(1)), t))
    }

    /// The current whole-body clip maintains the gait cursor.
    pub fn carries_gait(&self) -> bool {
        self.clip_slot.is_some() && self.gait_carried
    }

    fn advance_legs(&mut self, dt: f32) {
        let Some(mut legs) = self.legs else {
            return;
        };
        let row = self.spec.row(legs.anim);
        if row.frame_count == 0 || row.duration_secs <= 0.0 {
            return;
        }
        let once = self.pose_plays_once(legs.anim);
        legs.elapsed += dt.max(0.0);
        while legs.elapsed >= row.duration_secs {
            legs.elapsed -= row.duration_secs;
            legs.frame = match (legs.frame + 1 >= row.frame_count, once) {
                (true, true) => row.frame_count - 1,
                (true, false) => 0,
                (false, _) => legs.frame + 1,
            };
        }
        self.legs = Some(legs);
    }

    /// The flat atlas index of the frame drawn now, without advancing: what
    /// [`Self::tick`] last returned.
    pub fn atlas_index(&self) -> usize {
        self.spec.flat_index_at(self.drawn_slot(), self.frame)
    }

    fn pose_plays_once(&self, pose: CharacterAnim) -> bool {
        self.spec
            .row_for_anim(pose)
            .and_then(|slot| self.spec.authored_loop(self.mirror_of(slot)))
            .map_or_else(|| non_looping(pose), |loops| !loops)
    }

    /// How far the current frame has run toward the next, in `0..1`: the `t`
    /// an in-between is drawn at (`rigged::RiggedSpriteAsset::tween_into`).
    /// `0` while a clip holds its last frame, and for a row with no clock. A
    /// clip slaved to a move takes the fraction of the move's progress inside
    /// the frame it selects. `0` on the last frame of a clip played once: the
    /// next frame of a tween is the first, which the clip never shows again.
    pub fn frame_phase(&self) -> f32 {
        if self.clip_held {
            return 0.0;
        }
        let row = match self.clip_slot {
            Some(slot) => self.spec.row_at(slot),
            None => self.spec.row(self.current),
        };
        let once = match self.clip_slot {
            Some(_) => !self.clip_wraps(),
            None => self.pose_plays_once(self.current),
        };
        if once && self.frame + 1 >= row.frame_count {
            return 0.0;
        }
        if let Some(phase) = self.clip_slot.and_then(|slot| self.clip_phase(slot)) {
            return phase_frame_position(phase, row.frame_count).fract();
        }
        if row.duration_secs <= 0.0 {
            return 0.0;
        }
        (self.elapsed / row.duration_secs).clamp(0.0, 1.0)
    }

    /// Whether the idle picture stays as it is while nothing asks for another:
    /// one frame, no clip, no turn, and no seat to take. The clocks of such an
    /// animator are read by nothing, so its owner can leave it alone.
    pub fn holds_one_picture(&self) -> bool {
        self.clip_slot.is_none()
            && self.legs.is_none()
            && self.turn_left <= 0.0
            && !self.spec.record.sits_on_ground
            && self.spec.row(self.current).frame_count <= 1
    }

    /// Advance the animation. Returns the flat atlas index for the current frame.
    pub fn tick(&mut self, dt: f32) -> usize {
        self.asked_for += dt.max(0.0);
        self.advance(dt);
        self.advance_legs(dt);
        // Whatever advanced, the index is the row actually DRAWN: the authored
        // row, or its mirror while the character shows its other side.
        self.spec.flat_index_at(self.drawn_slot(), self.frame)
    }

    fn advance(&mut self, dt: f32) {
        // An authored clip is keyed by row; all else by pose.
        if let Some(slot) = self.clip_slot {
            self.advance_slot(slot, dt);
            return;
        }
        let row = self.spec.row(self.current);
        if row.frame_count == 0 || row.duration_secs <= 0.0 || self.clip_held {
            return;
        }
        self.elapsed += dt;
        while self.elapsed >= row.duration_secs {
            self.elapsed -= row.duration_secs;
            if self.frame + 1 >= row.frame_count {
                if self.pose_plays_once(self.current) {
                    self.frame = row.frame_count - 1;
                    self.clip_held = true;
                    break;
                } else {
                    self.frame = 0;
                }
            } else {
                self.frame += 1;
            }
        }
    }

    /// [`Self::advance`] for an authored clip, keyed by its resolved row slot.
    ///
    /// An external clock controls the frame when the move supplies one.
    /// A row asked for with [`Self::request_loop`] starts again.
    fn advance_slot(&mut self, slot: usize, dt: f32) {
        let row = self.spec.row_at(slot);
        let wraps = self.clip_wraps();
        if let (Some(phase), true) = (self.clip_phase(slot), row.frame_count > 0) {
            // The owner supplies the frame and end rule.
            let frame = phase_frame_position(phase, row.frame_count) as usize;
            self.frame = frame.min(row.frame_count - 1);
            self.elapsed = 0.0;
            self.clip_held = !wraps && self.frame + 1 == row.frame_count;
            return;
        }
        if row.frame_count == 0 || row.duration_secs <= 0.0 || (self.clip_held && !wraps) {
            return;
        }
        self.clip_held = false;
        self.elapsed += dt;
        while self.elapsed >= row.duration_secs {
            self.elapsed -= row.duration_secs;
            if self.frame + 1 >= row.frame_count {
                if wraps {
                    self.frame = 0;
                    continue;
                }
                self.frame = row.frame_count - 1;
                self.clip_held = true;
                break;
            }
            self.frame += 1;
        }
    }
}

/// Whether the host requested clip selection diagnostics.
pub fn clip_trace_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("AMBITION_CLIP_TRACE").is_some_and(|v| v != "0"))
}
