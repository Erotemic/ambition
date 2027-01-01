//! Per-frame sprite animation systems (player, characters, props).

use bevy::prelude::*;

use crate::rendering::primitives::{FeatureVisual, PlayerVisual, PropVisual};
use ambition_platformer2d_shared_tangle::feature_kind::FeatureVisualKind;
use ambition_platformer2d_shared_tangle::lifecycle::LiveRooms;
use ambition_sprite_sheet::character::{CharacterAnim, CharacterAnimator, SocialDraw};
use super::sheet_frame::{SheetBinding, SheetBindingItem, SheetFrame, SheetFramePublication};

/// How a stance compaction (crouch, crawl, slide, morph) squashes the drawn
/// art, for a sheet that has no row for the compact pose.
///
/// The ratio is the collision-box ratio `current AABB height / base height`,
/// clamped to (0, 1]. The pivot is the point of the quad that holds still.
/// The two sprite-placement schemes use different pivots:
///
/// - A feet-anchored quad puts the feet at the transform, so scaling about
///   the anchor holds them.
/// - An authored-offset quad is anchored at its centre and placed by the
///   translation (`sync_visuals`). Its foot line is the quad's +gravity edge.
#[derive(Clone, Copy, Debug)]
pub(crate) struct StanceSquash {
    pub(crate) ratio_y: f32,
    /// Hold the quad's +gravity edge rather than its anchor.
    pub(crate) about_quad_foot: bool,
}

/// The axis signs for the sprite's authored flips.
pub(crate) fn sprite_mirror(sprite: &Sprite) -> Vec2 {
    Vec2::new(
        if sprite.flip_x { -1.0 } else { 1.0 },
        if sprite.flip_y { -1.0 } else { 1.0 },
    )
}

impl StanceSquash {
    /// A body at full standing height — nothing to squash.
    pub(crate) const NONE: Self = Self {
        ratio_y: 1.0,
        about_quad_foot: false,
    };

    /// The squashed height and the anchor that keeps the pivot where it was, in
    /// Bevy sprite-local units (`+y` up, anchor normalized to the quad).
    fn squash(self, height: f32, anchor_y: f32) -> (f32, f32) {
        let scaled = height * self.ratio_y;
        if !self.about_quad_foot || self.ratio_y >= 1.0 || scaled <= f32::EPSILON {
            return (scaled, anchor_y);
        }
        // Scale the quad's extents about its foot edge, then re-express the
        // result as an anchor: the translation is fixed by the placement above
        // and only the anchor can move the quad relative to it.
        let foot = -(anchor_y + 0.5) * height;
        let top = foot + ((0.5 - anchor_y) * height - foot) * self.ratio_y;
        (scaled, 0.5 - top / scaled)
    }
}

/// The shared animation tail for every animated actor (player, enemy, NPC):
/// request the anim, tick the animator by the entity dt, set the atlas frame,
/// apply the gravity-aware facing flip, and set the tint. The per-actor
/// systems differ only in how they select the anim and tint.
fn apply_character_frame(
    entity: Entity,
    binding: &mut SheetBindingItem<'_, '_>,
    scene: &mut SheetFramePublication,
    animator: &mut CharacterAnimator,
    anim: ambition_sprite_sheet::character::CharacterAnim,
    // The clip that the body's active move requests, if any. `anim` has no
    // variant for some sheet rows (`smash_forward`, `air_dodge`, `tumble`). The
    // move names its clip and fallbacks; `anim`'s pose ladder is the last resort.
    clip: Option<&ambition_sim_view::ClipRequest>,
    conversation_held: bool,
    barking: bool,
    talk: Option<&ambition_sim_view::talking::TalkPose>,
    dt: f32,
    facing: f32,
    color: Color,
    stance: StanceSquash,
) {
    let Some((sprite, anchor)) = binding.input(scene, entity) else {
        return;
    };
    let mode = sprite.image_mode.clone();
    if let Some(cell) = animator.studied {
        animator.study(cell);
        let flip = ambition_sprite_sheet::art_is_mirrored(animator.spec.authored_faces_left(), facing) ^ cell.turned;
        let flip = animator.face(flip);
        let select_page = animator.is_paged();
        let frame = sample_animator_frame(animator, sprite, anchor, 0.0, flip, StanceSquash::NONE, color);
        binding.publish(scene, entity, &frame, &mode, select_page);
        return;
    }
    // The stance squash is a placeholder for sheets that lack a row for the
    // compact pose.
    let stance = if animator.spec.maps(anim) {
        StanceSquash::NONE
    } else {
        stance
    };
    let bound = clip.and_then(|request| request.bind_to(&animator.spec));
    let speech = talk.and_then(|talk| {
        let held = bound.is_some_and(|(_, owner)| owner.talking_face);
        Some((animator.social_draw(anim, bound.map(|(slot, _)| slot), &talk.act, held)?, talk.elapsed))
    });
    let talk_row = match speech {
        Some((SocialDraw::Row(slot), elapsed)) if !(barking && animator.spec.maps(CharacterAnim::Bark)) => Some((slot, elapsed)),
        _ => None,
    };
    animator.note_idle(anim == ambition_sprite_sheet::character::CharacterAnim::Idle && bound.is_none(), dt);
    let takes_clip = animator.request_actor_pose(
        anim,
        talk_row.map(|(slot, _)| slot).or(bound.map(|(slot, _)| slot)),
        conversation_held,
        barking,
    );
    let owner = bound.filter(|_| takes_clip && talk_row.is_none()).map(|(_, owner)| owner);
    let gait = owner.and_then(|owner| owner.gait)
        .filter(|_| animator.showing_clip().is_some_and(|slot| animator.spec.mirror_slot(slot).is_some()));
    animator.note_clip_occurrence(owner.and_then(|owner| owner.occurrence));
    animator.note_clip_beat(gait.or_else(|| owner.and_then(|owner| owner.beat)).or(talk_row.map(|_| anim)));
    let time = owner.and_then(|owner| owner.time);
    match time {
        Some(ambition_sim_view::ClipTime::ActionSeconds(elapsed)) => animator.slave_clip_to_action_time(elapsed),
        Some(ambition_sim_view::ClipTime::Seconds { elapsed, looping }) => animator.slave_clip_to_seconds(elapsed, looping),
        Some(ambition_sim_view::ClipTime::Phase(phase)) => animator.slave_clip_to(Some(phase)),
        Some(ambition_sim_view::ClipTime::Looping) => {
            animator.slave_clip_to(None);
            animator.loop_clip();
        }
        None => match talk_row {
            Some((_, elapsed)) => animator.slave_clip_to_seconds(elapsed, true),
            None => animator.slave_clip_to(None),
        },
    }
    // A move whose row is the upper body only: the legs keep their own pose.
    animator.under_clip(owner.and_then(|owner| owner.legs), gait);
    // The art mirror and physical material parity are separate transforms.
    let flip = ambition_sprite_sheet::art_is_mirrored(
        animator.spec.authored_faces_left(),
        facing,
    );
    // A sheet drawn from both sides answers the flip with its mirror rows, so
    // the texture is flipped only for a character that is left-right symmetric.
    let flip = animator.face(flip);
    match speech {
        Some((SocialDraw::FaceOf(slot), elapsed)) => animator.speak_with(Some(slot), elapsed),
        _ => animator.speak_with(None, 0.0),
    }
    let select_page = animator.is_paged();
    let frame = sample_animator_frame(animator, sprite, anchor, dt, flip, stance, color);
    binding.publish(scene, entity, &frame, &mode, select_page);
    if ambition_sprite_sheet::character::clip_trace_on() {
        if let (Some(request), Some(row)) = (clip, animator.drawn_row()) {
            let (sheet, row) = animator.spec.row_name_at(row);
            let occurrence = owner.and_then(|owner| owner.occurrence);
            let selected = owner.map(|owner| owner.rows().collect::<Vec<_>>());
            eprintln!(
                "[clip] {sheet}: asked {:?}, selected {selected:?}, drew {row} frame {}, occurrence {occurrence:?}, clock {time:?}",
                request.clip(),
                animator.frame,
            );
        }
    }
}

/// Which of the two components a frame draw wrote. The draw compares before it
/// writes, so a system that hands it the components with change detection
/// bypassed marks each one changed only when it was written: an animated
/// sprite whose frame did not advance is not marked changed, and its bounds
/// and its readers are not done again.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[must_use]
pub(crate) struct FrameWrites {
    pub sprite: bool,
    pub anchor: bool,
}

impl FrameWrites {
    /// Mark what was written changed: the draw was given both with change
    /// detection bypassed.
    pub(crate) fn mark(self, sprite: &mut Mut<Sprite>, anchor: Option<&mut Mut<bevy::sprite::Anchor>>) {
        if self.sprite {
            sprite.set_changed();
        }
        if let (true, Some(anchor)) = (self.anchor, anchor) {
            anchor.set_changed();
        }
    }
}

/// Tick `animator` by `dt` and draw its current frame on `sprite`: the page,
/// the atlas index, the facing flip, and the frame's trimmed size and anchor.
///
/// Use this when a caller has the raster and anchor before they bind to an entity.
pub(crate) fn draw_animator_frame(
    sprite: &mut Sprite,
    animator: &mut CharacterAnimator,
    anchor: Option<&mut bevy::sprite::Anchor>,
    dt: f32,
    flip: bool,
    stance: StanceSquash,
) -> FrameWrites {
    let select_page = animator.is_paged();
    let frame = sample_animator_frame(animator, sprite, anchor.as_deref(), dt, flip, stance, sprite.color);
    frame.bind(sprite, anchor, select_page)
}

/// Advance a sheet that already has a row assigned.
pub(crate) fn advance_bound_sheet(
    entity: Entity,
    binding: &mut SheetBindingItem<'_, '_>,
    scene: &mut SheetFramePublication,
    animator: &mut CharacterAnimator,
    dt: f32,
    flip: bool,
) {
    let Some((sprite, anchor)) = binding.input(scene, entity) else {
        return;
    };
    let mode = sprite.image_mode.clone();
    let select_page = animator.is_paged();
    let frame = sample_animator_frame(animator, sprite, anchor, dt, flip, StanceSquash::NONE, sprite.color);
    binding.publish(scene, entity, &frame, &mode, select_page);
}

fn sample_animator_frame<'a>(
    animator: &'a mut CharacterAnimator,
    sprite: &Sprite,
    anchor: Option<&bevy::sprite::Anchor>,
    dt: f32,
    flip_x: bool,
    stance: StanceSquash,
    color: Color,
) -> SheetFrame<'a> {
    let index = animator.tick(dt);
    let page = if animator.is_paged() { animator.current_page() as usize } else { 0 };
    let crop = if animator.samples_inside_frame { animator.sample_rect() } else { sprite.rect };
    let mut size = sprite.custom_size;
    let mut quad_anchor = anchor.map(|anchor| anchor.0);
    let flip_y = sprite.flip_y;
    // Older bindings can arrive without a trim basis.
    if let (Some(size), Some(anchor)) = (size, quad_anchor) {
        animator.ensure_render_basis(size, anchor);
    }
    if !animator.keeps_its_quad && quad_anchor.is_some() {
        if let Some((mut trimmed, mut trimmed_anchor)) = animator.current_render() {
            (trimmed.y, trimmed_anchor.y) = stance.squash(trimmed.y, trimmed_anchor.y);
            let parity = Vec2::new(if flip_x { -1.0 } else { 1.0 }, if flip_y { -1.0 } else { 1.0 });
            size = Some(trimmed);
            quad_anchor = Some(trimmed_anchor * parity);
        }
    }
    SheetFrame {
        page: animator.pages.get(page).map(|page| (&page.texture, &page.layout)),
        index,
        crop,
        size,
        anchor: quad_anchor,
        flip_x,
        flip_y,
        color,
    }
}

/// Draw `animator`'s current frame on `sprite` without advancing it: the
/// page, atlas index, facing flip and trimmed size and anchor, exactly as the
/// game draws a frame. For a harness that pins a row and frame and compares
/// realizations (`examples/rigged_sprite_parity.rs`).
pub fn draw_held_frame(
    sprite: &mut Sprite,
    animator: &mut CharacterAnimator,
    anchor: &mut bevy::sprite::Anchor,
    flip: bool,
) {
    // Plain references: the caller owns any change marking.
    let _ = draw_animator_frame(sprite, animator, Some(anchor), 0.0, flip, StanceSquash::NONE);
}

/// The character animators ([`animate_player`], [`animate_characters`]):
/// each writes this frame's cell for a body. A drawing that reads the
/// published frame (a tint over the body, an overlay) orders after this set
/// rather than naming either system.
#[derive(bevy::prelude::SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CharacterAnimation;

/// Drive the player sprite's animation state, atlas index, and facing flip.
/// Runs every frame; no-op on color-rectangle fallbacks (no `CharacterAnimator`).
///
/// Read the selected animation from [`BodyPoseView`]. Advance the animator
/// with the presentation clock and set the sprite frame.
pub fn animate_player(
    presentation_time: ambition_time::PresentationTime,
    talking: Option<Res<ambition_sim_view::talking::TalkingBodies>>,
    mut scene: SheetFramePublication,
    mut query: Query<
        (
            Entity,
            SheetBinding,
            &mut CharacterAnimator,
            &ambition_sim_view::BodyPoseView,
            (Option<&ambition_time::ProperTimeScale>, Option<&ambition_time::ClockDilation>),
        ),
        With<PlayerVisual>,
    >,
) {
    // Iterate every player-bodied visual, not only the primary. A brain-driven
    // player clone uses the same sim-side picker.
    for (entity, mut binding, mut animator, pose, scale) in &mut query {
        // Presentation dt, scaled by the world clock and proper time.
        let dt = presentation_time.entity_dt(ambition_time::ProperTimeScale::dilated(scale.0, scale.1));
        // A body that looks up while it moves: its head turns up over the row
        // it walks or runs in. One that holds its crouch until the camera
        // looks down: its head turns down over its crouch.
        animator.head_turn = if pose.head_up > 0.0 {
            Some((ambition_sim_view::LOOK_UP_CLIP, pose.head_up))
        } else if pose.head_down > 0.0 {
            Some((ambition_sim_view::LOOK_DOWN_CLIP, pose.head_down))
        } else {
            None
        };
        // Hit feedback is the white-silhouette overlay in `rendering::hit_flash`.
        // The source sprite stays `WHITE`.
        apply_character_frame(
            entity,
            &mut binding,
            &mut scene,
            &mut animator,
            pose.anim,
            // A human and a CPU fighter on the same character draw the same row for
            // the same move.
            pose.clip.as_ref(),
            false,
            false,
            talking.as_deref().and_then(|talking| talking.pose(entity)),
            dt,
            pose.facing,
            Color::WHITE,
            StanceSquash {
                ratio_y: pose.stance_ratio_y,
                // The authored placement uses the translation and a centre anchor, so
                // the squash must pivot on the quad's own foot edge.
                about_quad_foot: pose.authored_offset.is_some(),
            },
        );
    }
}

/// The seconds left in a body's short bark pose. Presentation state on the
/// body's visual: the simulation emits the bark as a
/// [`ambition_vfx::VfxMessage::BarkGesture`] and keeps no timer of its own.
#[derive(bevy::prelude::Component, Clone, Copy, Debug)]
pub struct BarkPose(pub f32);

/// Start the bark pose on the visual whose feature id the bark names.
pub fn start_bark_poses(
    mut commands: Commands,
    mut messages: MessageReader<ambition_vfx::VfxInRoom>,
    visuals: Query<(Entity, &FeatureVisual)>,
    // Two live rooms of one definition have a body with the same id.
    rooms: LiveRooms,
) {
    for message in messages.read() {
        let ambition_vfx::VfxMessage::BarkGesture { feature_id, seconds } = &message.vfx else {
            continue;
        };
        for (entity, visual) in &visuals {
            if visual.id == *feature_id && message.room.is_none_or(|room| rooms.of(entity) == Some(room)) {
                commands.entity(entity).try_insert(BarkPose(*seconds));
            }
        }
    }
}

/// The body that a speech bubble names speaks for as long as its text takes.
pub fn speakers_of_the_bubbles_talk(
    mut messages: MessageReader<ambition_vfx::VfxInRoom>,
    mut talking: ResMut<ambition_sim_view::talking::TalkingBodies>,
) {
    for message in messages.read() {
        if let ambition_vfx::VfxMessage::SpeechBubble { speaker: Some(speaker), text, .. } = &message.vfx {
            talking.says(*speaker, text);
        }
    }
}

/// Drive enemy and NPC sprite animation, atlas index, and facing flip.
///
/// A feature id is in only one of the enemy or NPC runtime lists. One system
/// for both avoids a borrow conflict on the shared
/// `(&mut Sprite, &mut CharacterAnimator)` query.
pub fn animate_characters(
    presentation_time: ambition_time::PresentationTime,
    rooms: LiveRooms,
    mut scene: SheetFramePublication,
    mut query: Query<
        (
            Entity,
            &FeatureVisual,
            SheetBinding,
            &mut CharacterAnimator,
            (Option<&ambition_time::ProperTimeScale>, Option<&ambition_time::ClockDilation>),
            Option<&mut BarkPose>,
        ),
        (
            Without<PlayerVisual>,
            Without<super::super::primitives::PortalSprite>,
            Without<PropVisual>,
            // A part-drawn boss carries an animator for the rigged driver;
            // `animate_bosses` draws it, from the sim's cursor.
            Without<ambition_sprite_sheet::boss::BossAnimator>,
        ),
    >,
    // Per-actor pose read-model, built by `rebuild_actor_anim_index` just before
    // this system. The renderer does not borrow live actor clusters.
    anim_index: Res<ambition_sim_view::ActorAnimIndex>,
) {
    // ADR 0011: per-entity proper time on the presentation clock. No SP entity
    // carries `ProperTimeScale` yet, so every actor ticks at the world rate.
    for (entity, visual, mut binding, mut animator, scale, bark) in &mut query {
        let dt = presentation_time.entity_dt(ambition_time::ProperTimeScale::dilated(scale.0, scale.1));
        let barking = bark.is_some_and(|mut pose| {
            pose.0 -= dt;
            pose.0 > 0.0
        });
        // Enemies and NPCs resolve through the same picker as the player, from
        // their `Body*` clusters.
        let Some(frame) = anim_index.get_in(&visual.id, rooms.of(entity)) else {
            continue;
        };
        // Hit feedback is the white-silhouette overlay in `rendering::hit_flash`;
        // the source sprite stays `WHITE`. Actors do not tint on their own attack.
        // Per-character attack presentation belongs in a game-authored spec, not a
        // default here.
        apply_character_frame(
            entity,
            &mut binding,
            &mut scene,
            &mut animator,
            frame.anim,
            frame.clip.as_ref(),
            frame.conversation_held,
            barking,
            frame.talk.as_ref(),
            dt,
            frame.facing,
            Color::srgba(1.0, 1.0, 1.0, frame.opacity),
            // Enemies and NPCs do not use the stance squash.
            StanceSquash::NONE,
        );
    }
}

fn generic_feature_anim_owns(kind: FeatureVisualKind) -> bool {
    !matches!(kind, FeatureVisualKind::Actor)
}

/// Idle-tick the animation of every non-actor [`FeatureVisual`] that has a
/// [`CharacterAnimator`] (for example a spinning ring pickup). This is the
/// feature counterpart to [`animate_props`]. Players, actors
/// ([`animate_characters`]), props ([`animate_props`]), and portal sprites
/// are excluded, so each animator is ticked by one system only.
pub fn animate_feature_sprites(
    presentation_time: ambition_time::PresentationTime,
    rooms: LiveRooms,
    feature_views: Res<ambition_sim_view::FeatureViewIndex>,
    mut scene: SheetFramePublication,
    mut query: Query<
        (
            Entity,
            &FeatureVisual,
            SheetBinding,
            &mut CharacterAnimator,
            (Option<&ambition_time::ProperTimeScale>, Option<&ambition_time::ClockDilation>),
        ),
        (
            Without<PropVisual>,
            Without<PlayerVisual>,
            Without<super::super::primitives::PortalSprite>,
            // See `animate_characters`: `animate_bosses` draws a boss.
            Without<ambition_sprite_sheet::boss::BossAnimator>,
        ),
    >,
) {
    for (entity, visual, mut binding, mut animator, scale) in &mut query {
        let Some(view) = feature_views.get_in(&visual.id, rooms.of(entity)) else {
            continue;
        };
        // `animate_characters` owns actors. Ticking them here too advances Idle
        // twice per frame and makes a flyer switch Fly -> Idle -> Fly every frame.
        if !generic_feature_anim_owns(view.kind) {
            continue;
        }
        let dt = presentation_time.entity_dt(ambition_time::ProperTimeScale::dilated(scale.0, scale.1));
        apply_character_frame(
            entity,
            &mut binding,
            &mut scene,
            &mut animator,
            ambition_sprite_sheet::character::CharacterAnim::Idle,
            // A prop plays no moves.
            None,
            false,
            false,
            None,
            dt,
            1.0,
            Color::WHITE,
            // An animated feature doesn't crouch — full standing height.
            StanceSquash::NONE,
        );
    }
}

/// Prop kinds whose authored Idle row shows motion (for example rolling
/// wheels). [`animate_props`] holds them at frame 0 until a `PropMotionState`
/// component can gate their tick by real motion.
pub const PROP_KINDS_STATIC_UNTIL_MOVING: &[&str] = &["intro_cart"];

/// Tick the idle row for every `PropVisual` sprite that has a
/// `CharacterAnimator`. Props have no actor entity, so `animate_characters`
/// skips them.
///
/// `Without<PortalSprite>` leaves the gate ring and portal to the portal
/// systems, which drive the animator from `ShutterPhase`.
///
/// Kinds in [`PROP_KINDS_STATIC_UNTIL_MOVING`] stay at frame 0.
pub fn animate_props(
    presentation_time: ambition_time::PresentationTime,
    mut scene: SheetFramePublication,
    mut query: Query<
        (
            Entity,
            SheetBinding,
            &mut CharacterAnimator,
            Ref<PropVisual>,
            (Option<&ambition_time::ProperTimeScale>, Option<&ambition_time::ClockDilation>),
            Option<&super::super::primitives::PropClip>,
            Option<&super::super::set_pieces::SceneClip>,
            Option<Ref<super::super::primitives::PropTint>>,
        ),
        Without<super::super::primitives::PortalSprite>,
    >,
) {
    // ADR 0011: per-entity proper time. A prop that must tick while the world
    // is frozen gets a non-1.0 `ProperTimeScale`.
    for (entity, mut binding, mut animator, prop, scale, clip, scene_clip, tint) in &mut query {
        let clip = scene_clip.map(|clip| &clip.0).or_else(|| clip.map(|clip| &clip.0));
        // A picture that holds still and was drawn is not drawn again: most of
        // the hundreds of props of a wide room are such. This system's own
        // write is not a change to it.
        if clip.is_none()
            && animator.holds_one_picture()
            // Drawn before: its size and anchor were read.
            && animator.render_basis.is_some()
            && !animator.is_changed()
            && !prop.is_changed()
            && !tint.as_ref().is_some_and(|tint| tint.is_changed())
        {
            continue;
        }
        // Static-until-moving props use dt = 0, so `tick` does not advance.
        let dt = if PROP_KINDS_STATIC_UNTIL_MOVING.contains(&prop.kind.as_str()) {
            0.0
        } else {
            presentation_time.entity_dt(ambition_time::ProperTimeScale::dilated(scale.0, scale.1))
        };
        apply_character_frame(
            entity,
            &mut binding,
            &mut scene,
            &mut animator,
            ambition_sprite_sheet::character::CharacterAnim::Idle,
            // A prop plays no moves; the row its game names, if any.
            clip,
            false,
            false,
            None,
            dt,
            // The authored mirror, as a facing: this tick writes the flip.
            if prop.flip_x { -1.0 } else { 1.0 },
            tint.map_or(Color::WHITE, |tint| tint.0),
            // Props don't crouch — full standing height.
            StanceSquash::NONE,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::{generic_feature_anim_owns, FeatureVisualKind};

    /// A prop whose picture has one frame is drawn once, and again only when
    /// something about it changes.
    #[test]
    fn a_still_prop_is_drawn_again_only_after_a_change() {
        use crate::rendering::primitives::{PropTint, PropVisual};
        use ambition_sprite_sheet::character::{sheets::{try_load_spec_for_target, SheetTuning}, CharacterAnimator, CharacterSpriteAsset, CharacterSpritePage};
        use bevy::prelude::*;
        let content = ambition_sprite_sheet::test_support::shared_sprites();
        let asset = CharacterSpriteAsset {
            texture: Handle::default(), layout: Handle::default(),
            spec: try_load_spec_for_target(&content, "super_mary_o_pipe_top", &SheetTuning::new(1.0, 0)).expect("the pipe-head sheet"),
            pages: vec![CharacterSpritePage { texture: Handle::default(), layout: Handle::default() }],
            requested_tier: Default::default(), resolved_tier: Default::default(), rigged: None,
        };
        let mut app = App::new();
        app.init_resource::<Time>();
        app.init_resource::<ambition_time::ClockState>();
        app.add_systems(Update, super::animate_props);
        let visual = PropVisual {
            id: "pipe".into(), kind: "super_mary_o_pipe_top".into(), name: "pipe".into(), size: Vec2::splat(32.0),
            draw: Default::default(), flip_x: false, flip_y: false,
        };
        let prop = app.world_mut().spawn((
            visual, Transform::default(), PropTint(Color::WHITE), CharacterAnimator::new(&asset),
            Sprite { custom_size: Some(Vec2::splat(32.0)), texture_atlas: Some(TextureAtlas::default()), ..default() },
        )).id();
        app.update();
        assert!(app.world().get::<CharacterAnimator>(prop).unwrap().holds_one_picture());
        let colour = |app: &App| app.world().get::<Sprite>(prop).unwrap().color;
        // A colour that only a new draw would take away.
        app.world_mut().get_mut::<Sprite>(prop).unwrap().color = Color::BLACK;
        app.update();
        assert_eq!(colour(&app), Color::BLACK, "a still prop is left alone");
        let red = Color::srgb(1.0, 0.0, 0.0);
        app.world_mut().get_mut::<PropTint>(prop).unwrap().0 = red;
        app.update();
        assert_eq!(colour(&app), red, "a new tint is drawn");
    }

    use ambition_sprite_sheet::character::sheets::{available_sheet_keys, record_for_sheet_key};

    #[test]
    fn actor_animators_are_not_owned_by_the_generic_feature_idle_loop() {
        assert!(!generic_feature_anim_owns(FeatureVisualKind::Actor));
        assert!(generic_feature_anim_owns(FeatureVisualKind::Pickup));
        assert!(generic_feature_anim_owns(FeatureVisualKind::Hazard));
    }

    /// The screen direction that a sheet's body points, as drawn.
    ///
    /// This combines the flip decision with the art's authored direction. A test
    /// of `flip_x` alone would test the mechanism against itself.
    fn drawn_direction(authored_faces_left: bool, facing: f32) -> f32 {
        let art_points = if authored_faces_left { -1.0 } else { 1.0 };
        let flip = ambition_sprite_sheet::art_is_mirrored(authored_faces_left, facing);
        if flip {
            -art_points
        } else {
            art_points
        }
    }

    /// A left-drawn character faces the way it moves, like a right-drawn one.
    ///
    /// The Patent Clerk and Carl Stargan are west-drawn paperdolls
    /// (`features.facing: "west"`). The goblin and Emmy (`noether`) are drawn
    /// facing east; Emmy comes from the same rig pipeline. For the same facing,
    /// all of them must look the same way.
    #[test]
    fn a_left_drawn_character_faces_the_way_they_are_going_like_a_right_drawn_one() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        for left_drawn in ["patent_clerk", "carl_stargan"] {
            let sheet = record_for_sheet_key(&sprite_content, left_drawn)
                .unwrap_or_else(|| panic!("{left_drawn}'s sheet is baked into the sheet table"));
            // Premise: this sheet is left-drawn. Without this check the comparison
            // passes for a sheet that never uses the term.
            assert!(
                sheet.authored_faces_left,
                "{left_drawn}'s manifest must publish the drawn facing its rig declares \
                 (`features.facing: \"west\"`); regenerate the sheet if this is missing"
            );
            for right_drawn in ["goblin_cave_dagger", "noether"] {
                let other = record_for_sheet_key(&sprite_content, right_drawn)
                    .unwrap_or_else(|| panic!("{right_drawn} is baked into the sheet table"));
                assert!(
                    !other.authored_faces_left,
                    "{right_drawn} is drawn facing +x and must not have acquired a mirror"
                );
                for facing in [-1.0_f32, 1.0] {
                    assert_eq!(
                        drawn_direction(sheet.authored_faces_left, facing),
                        drawn_direction(other.authored_faces_left, facing),
                        "at facing {facing} {left_drawn} and {right_drawn} must look the same way"
                    );
                }
            }
        }
    }

    /// Every baked sheet points where its body faces, however it was drawn.
    #[test]
    fn every_baked_sheet_is_drawn_pointing_where_its_body_faces() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        let mut checked = 0usize;
        for key in available_sheet_keys(&sprite_content) {
            let Some(record) = record_for_sheet_key(&sprite_content, key) else {
                continue;
            };
            checked += 1;
            for facing in [-1.0_f32, 1.0] {
                assert_eq!(
                    drawn_direction(record.authored_faces_left, facing),
                    facing,
                    "{key} draws its body pointing away from facing {facing}"
                );
            }
        }
        assert!(
            checked > 100,
            "expected the baked sheet table to hold the whole cast, saw {checked}"
        );
    }
}

#[cfg(test)]
mod stance_squash_tests {
    use super::StanceSquash;

    /// Sprite-local extents (`+y` up) of a quad of `height` anchored at `anchor_y`.
    fn extents(height: f32, anchor_y: f32) -> (f32, f32) {
        (-(anchor_y + 0.5) * height, (0.5 - anchor_y) * height)
    }

    /// The feet-anchored scheme puts the body at the transform, so the squash
    /// must not move the anchor.
    #[test]
    fn squashing_about_the_anchor_leaves_the_anchor_where_it_was() {
        let squash = StanceSquash {
            ratio_y: 0.5,
            about_quad_foot: false,
        };
        let (height, anchor) = squash.squash(100.0, -0.3);
        assert!((height - 50.0).abs() < 1e-4);
        assert!((anchor - -0.3).abs() < 1e-6, "the anchor moved to {anchor}");
    }

    /// The authored-offset scheme anchors the quad at its centre, so the squash
    /// must hold the art's foot edge. Otherwise the crouch lifts the body off
    /// the floor.
    #[test]
    fn squashing_about_the_quad_foot_holds_the_foot_edge() {
        for (anchor_in, ratio) in [(0.0_f32, 0.5_f32), (-0.3, 0.4), (0.2, 0.85)] {
            let squash = StanceSquash {
                ratio_y: ratio,
                about_quad_foot: true,
            };
            let (foot_before, top_before) = extents(100.0, anchor_in);
            let (height, anchor) = squash.squash(100.0, anchor_in);
            let (foot_after, top_after) = extents(height, anchor);
            assert!(
                (foot_after - foot_before).abs() < 1e-3,
                "ratio {ratio} anchor {anchor_in}: the foot edge moved {} \
                 (before {foot_before}, after {foot_after})",
                foot_after - foot_before
            );
            assert!(
                ((top_after - foot_after) - (top_before - foot_before) * ratio).abs() < 1e-3,
                "ratio {ratio} anchor {anchor_in}: the quad is not {ratio} as tall"
            );
        }
    }

    /// A body at full height is unchanged by either pivot.
    #[test]
    fn a_standing_body_is_left_exactly_as_it_was() {
        for about_quad_foot in [false, true] {
            let squash = StanceSquash {
                ratio_y: 1.0,
                about_quad_foot,
            };
            assert_eq!(squash.squash(120.0, -0.42), (120.0, -0.42));
        }
        assert_eq!(StanceSquash::NONE.squash(120.0, -0.42), (120.0, -0.42));
    }
}

#[cfg(test)]
mod bark_pose_tests {
    use super::{start_bark_poses, BarkPose};
    use crate::rendering::primitives::FeatureVisual;
    use bevy::prelude::*;

    /// A bark names its body, and only that body's visual takes the pose.
    #[test]
    fn a_bark_poses_the_visual_it_names() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_message::<ambition_vfx::VfxInRoom>();
        app.add_systems(Update, start_bark_poses);
        let dog = app
            .world_mut()
            .spawn(FeatureVisual { id: "dog".into() })
            .id();
        let parrot = app
            .world_mut()
            .spawn(FeatureVisual { id: "parrot".into() })
            .id();
        app.world_mut()
            .write_message(ambition_vfx::VfxInRoom { room: None, vfx: ambition_vfx::VfxMessage::BarkGesture {
                feature_id: "dog".into(),
                seconds: 0.48,
            } });
        app.update();
        assert_eq!(app.world().get::<BarkPose>(dog).map(|pose| pose.0), Some(0.48));
        assert!(app.world().get::<BarkPose>(parrot).is_none());
    }
}
