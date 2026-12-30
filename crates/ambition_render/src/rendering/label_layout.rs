//! One ranked placement pass over every world-space text label.
//!
//! ## Why this exists (queue row AC12)
//!
//! Spacing within a family cannot stop a cross-family overlap. So placement
//! happens here, and every label takes part by carrying a [`WorldLabel`].
//!
//! ## The two mechanisms
//!
//! Label vs label: displacement, in rank order. The ranking is
//! [`WorldLabelFamily`]'s declaration order. The family that yields is the one
//! that can move without a visible jump: an actor plate already moves every
//! frame with its actor.
//!
//! A sign is paint. It stays at its anchor and reserves space for its text.
//! Other labels can fade when they cover a controlled body.
//!
//! The subject is whoever is driving, read from [`ControlledBodiesView`], not
//! "the player". A possessed enemy and both fighters in a couch match get the
//! same protection.

use ambition_platformer2d_core as ae;
use ambition_sim_view::ControlledBodiesView;
use ambition_platformer2d_world::game_look::{LabelLook, LabelSpacing, Look};
use bevy::prelude::*;
use bevy::sprite::Anchor;
use bevy::text::{TextBounds, TextLayoutInfo};

use crate::ui_fonts::{UiFontWeight, UiFonts};

/// Which family a world-space label belongs to. Declaration order is the
/// ranking: an earlier variant is placed first and never yields to a later
/// one.
///
/// The order is by the cost of yielding, not by importance. Families that
/// cannot move without a visible twitch go first; the family already in motion
/// absorbs the displacement.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WorldLabelFamily {
    /// Text that stays on a board at its authored position.
    Signage,
    /// A plate naming a static world fixture — a door, a non-door loading
    /// zone. Static, so it yields only to signage.
    Fixture,
    /// A plate naming an actor. It tracks a moving body, so it yields to
    /// everything static; a nudge looks like its normal motion.
    Actor,
    /// A line somebody just said: a speech bubble.
    ///
    /// Last, so it yields to the actor plate. A plate stays on a body, and
    /// displacing it makes it hop once per taunt, on an element the eye uses to
    /// track who is who. A bubble already rises (`SPEECH_BUBBLE_BASE_RISE`)
    /// and fades over its ~2.2 s life, so a nudge is not visible.
    Speech,
}

/// How far over the top of the picture a line can start and still be brought
/// down into it: about the height of a boss's head over its body box.
const SPEECH_OVER_TOP: f32 = 140.0;

impl WorldLabelFamily {
    /// The scale of a label of this family in a view that shows `zoom` times
    /// the height of the shipped default view.
    ///
    /// A sign and a door plate are things in the room, so they get larger as
    /// the view closes on them. A name and a spoken line are there to be read,
    /// so they keep their size on the screen. A Smash view closes to 45%, and
    /// a line said there was over twice its size and went off the screen.
    fn reading_scale(self, zoom: f32) -> f32 {
        match self {
            Self::Signage | Self::Fixture => 1.0,
            // Past these limits (a debug overview) the text goes with the room.
            Self::Actor | Self::Speech => zoom.clamp(0.4, 1.5),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorldLabelStroke {
    pub color: Color,
    pub offset: f32,
    corners: bool,
}

/// The colors and stroke of a label. Insert this component to override the
/// base style of one projection.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct WorldLabelStyle {
    pub text: Color,
    pub stroke: Option<WorldLabelStroke>,
}

impl WorldLabelStyle {
    pub const fn plain(text: Color) -> Self {
        Self { text, stroke: None }
    }

    pub const fn outlined(text: Color, color: Color, offset: f32) -> Self {
        Self { text, stroke: Some(WorldLabelStroke { color, offset, corners: false }) }
    }

    pub const fn outlined_with_corners(text: Color, color: Color, offset: f32) -> Self {
        Self { text, stroke: Some(WorldLabelStroke { color, offset, corners: true }) }
    }
}

/// Marks a `Text2d` entity as a world-space label and carries everything the
/// placement pass needs.
///
/// This pass is the only writer of the label's `Transform`, `Visibility`, and
/// `TextColor`. The owning system writes only this component (the wanted
/// anchor and opacity). With two writers, a pass that reads back its own last
/// transform accumulates its correction and the label drifts.
#[derive(Component, Clone, Debug)]
#[require(super::primitives::WorldText)]
pub struct WorldLabel {
    /// Stable view identity of the labeled thing. Used only as the final
    /// deterministic tiebreak, because the actor-plate source index iterates
    /// in hash order.
    pub owner_id: String,
    pub family: WorldLabelFamily,
    /// Where the owner wants the label, in Bevy world space, including Z. The
    /// pass always places from here, never from the current transform.
    pub anchor: Vec3,
    /// The place beside the speaker of a line, from the anchor: half the
    /// speaker's width, and its sign is the side with room. A line that the
    /// top of the picture pushes down goes there, off the speaker's face.
    /// `0.0` for a label that nobody says.
    pub aside: f32,
    /// The line is always beside its speaker: over their head is the face of
    /// the mount they ride.
    pub beside: bool,
    /// Keep the text inside these room bounds when they are set.
    pub(super) bounds: Option<Rect>,
    /// The opacity the owner asked for (a nameplate's rank fade; 1.0 for
    /// static signage). The pass may only reduce it.
    pub owner_opacity: f32,
    pub style: WorldLabelStyle,
    /// The opacity drawn last frame, eased toward the resolved target.
    ///
    /// Owned by the pass, never by an owner. Without it the subject fade is a
    /// hard cut that pops each step near the edge of a sign.
    pub rendered_opacity: f32,
    /// Another label moved it off its anchor last frame. Owned by the pass.
    pub moved: bool,
}

/// How much nearer (px) a label must be than one that it moves off its place.
/// Without it the names of two people who sit together change places whenever
/// the view passes between them.
const KEEPS_ITS_PLACE_PX: f32 = 96.0;

impl WorldLabel {
    pub fn new(owner_id: impl Into<String>, family: WorldLabelFamily, anchor: Vec3) -> Self {
        Self {
            owner_id: owner_id.into(),
            family,
            anchor,
            aside: 0.0,
            beside: false,
            bounds: None,
            owner_opacity: 1.0,
            style: WorldLabelStyle::plain(Color::WHITE),
            // Starts at zero so a label eases in when its room loads.
            rendered_opacity: 0.0,
            moved: false,
        }
    }

    pub fn with_style(mut self, style: WorldLabelStyle) -> Self {
        self.style = style;
        self
    }
}

/// Marks a world label that the room spawned once. Each view draws its own
/// copy (the [`WorldLabel`] impl of [`super::per_view::FollowsEachView`]).
///
/// It keeps the mirror away from nameplates. Actor and door plates also carry
/// [`WorldLabel`], but `sync_actor_nameplates` builds them per view, with an
/// outline-child subtree. Static signage and fixture plates are spawned once at
/// room load without a view, so they need mirroring.
#[derive(Component, Clone, Copy, Debug)]
pub struct StaticWorldLabel;

/// A text child that draws the outline of its parent label.
#[derive(Component, Clone, Copy)]
#[require(super::primitives::WorldText)]
pub struct WorldLabelOutline;

/// Each view draws its own copy of a static label ([`super::per_view`]).
///
/// Fixture plates use the focus of each view. `sync_actor_nameplates`
/// builds the actor plates for each view separately.
///
/// The copy takes the text and the marker, not the sign's control legend
/// (`control_legend` writes each copy's text from its source) and not its
/// `WorldLabelStyle` component (the room look inks each copy of its room).
impl super::per_view::FollowsEachView for WorldLabel {
    type Sources = With<StaticWorldLabel>;

    fn copies(builder: &mut bevy::ecs::entity::EntityClonerBuilder<'_, bevy::ecs::entity::OptIn>) {
        // Not its `Name`: `entity.name` is registered for rollback, so it
        // would enlist a whole view's presentation set in the sim sweep.
        builder.allow::<(Text2d, TextFont, TextBounds, TextLayout, Anchor, TextColor, StaticWorldLabel, super::train_times::TrainTimes, super::primitives::RoomVisual)>();
    }

    /// A new copy fades in: it does not take the opacity its source has in
    /// another view.
    fn for_another_view(&self) -> Self {
        WorldLabel { rendered_opacity: 0.0, ..self.clone() }
    }
}

/// System set for the placement pass. It must run after every family has
/// published its anchor for the frame.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct WorldLabelLayoutSet;

/// The first part of [`WorldLabelLayoutSet`]: the label fonts are applied and
/// each view's copies of the labels are made. Placement comes after it, so a
/// system that changes a label's look for every view runs between the two.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct WorldLabelCopySet;

/// The second part of [`WorldLabelLayoutSet`]: each label gets its place and its
/// opacity. A label's colour is final before it.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct WorldLabelPlacementSet;

/// An axis-aligned box in Bevy world space, centred on `center`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct LabelBox {
    pub center: Vec2,
    pub half: Vec2,
}

impl LabelBox {
    pub(crate) fn overlaps(&self, other: &LabelBox, padding: f32) -> bool {
        let pad = padding.max(0.0);
        (self.center.x - other.center.x).abs() < self.half.x + other.half.x + pad
            && (self.center.y - other.center.y).abs() < self.half.y + other.half.y + pad
    }

    /// What fraction of `body`'s area this box covers.
    ///
    /// A small overlap must not make a plate flicker.
    ///
    /// The intersection is clamped per axis, not computed as
    /// `sumHalf - |delta|`. That penetration-depth form is wrong here: a 300px
    /// label containing a 32px body reports 316px of x-overlap instead of 32.
    pub(crate) fn coverage_of(&self, body: &LabelBox) -> f32 {
        let area = (body.half.x * 2.0) * (body.half.y * 2.0);
        if area <= 0.0 {
            return 0.0;
        }
        let axis = |a_center: f32, a_half: f32, b_center: f32, b_half: f32| {
            ((a_center + a_half).min(b_center + b_half)
                - (a_center - a_half).max(b_center - b_half))
            .max(0.0)
        };
        let x = axis(self.center.x, self.half.x, body.center.x, body.half.x);
        let y = axis(self.center.y, self.half.y, body.center.y, body.half.y);
        (x * y) / area
    }
}

/// One label's input to — and result from — the pure resolver.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LabelPlacement {
    pub owner_id: String,
    pub family: WorldLabelFamily,
    /// The order in its family: the distance to the camera focus, less for a
    /// label that has its place ([`KEEPS_ITS_PLACE_PX`]). Signs use their
    /// anchors instead.
    pub order: f32,
    pub anchor: Vec2,
    /// Full drawn size of the text.
    pub size: Vec2,
    pub bounds: Option<Rect>,
    pub owner_opacity: f32,
    /// Resolved position: `Some(anchor)` unless the label had to yield, and
    /// `None` when there was nowhere to put it.
    ///
    /// An `Option`, not a position plus a "fits" flag. With a flag, the apply
    /// phase could read a stale position: the label would snap back into the
    /// collision and fade out there, visibly stacked. `None` prevents that.
    pub placed: Option<Vec2>,
    /// Resolved opacity. Zero means the label could not be placed or the
    /// owner asked for zero.
    pub opacity: f32,
}

fn bounded_anchor(anchor: Vec2, size: Vec2, bounds: Option<Rect>) -> Vec2 {
    let Some(bounds) = bounds else { return anchor };
    let half = size.min(bounds.size()) * 0.5;
    anchor.clamp(bounds.min + half, bounds.max - half)
}

/// The whole policy, as a pure function over boxes.
///
/// Pure so the tests can build overlapping boxes and assert that the resolved
/// boxes do not overlap.
pub(crate) fn resolve_label_layout(
    labels: &mut [LabelPlacement],
    subjects: &[LabelBox],
    settings: &LabelLook,
) {
    labels.sort_by(|a, b| {
        a.family
            .cmp(&b.family)
            .then_with(|| a.order.total_cmp(&b.order))
            .then_with(|| a.owner_id.cmp(&b.owner_id))
    });

    let mut occupied: Vec<LabelBox> = Vec::with_capacity(labels.len());
    for label in labels.iter_mut() {
        if label.family == WorldLabelFamily::Signage {
            label.placed = Some(label.anchor);
            label.opacity = label.owner_opacity;
            if label.opacity > 0.0 {
                occupied.push(LabelBox { center: label.anchor, half: label.size * 0.5 });
            }
            continue;
        }
        let anchor = bounded_anchor(label.anchor, label.size, label.bounds);
        label.placed = Some(anchor);
        label.opacity = label.owner_opacity;
        if label.opacity <= 0.0 {
            // An invisible label reserves no space, so it cannot push a visible
            // neighbour.
            continue;
        }

        let half = label.size * 0.5;
        let below = label.bounds.is_some_and(|bounds| {
            anchor.y + half.y + settings.max_displacement_px > bounds.max.y
        });
        let direction = if below { -1.0 } else { 1.0 };
        let mut candidate = LabelBox {
            center: anchor,
            half,
        };
        let mut resolved = None;
        // Move past the last box in this direction. A move clears at least
        // one blocker. Near the ceiling, move down into the room.
        for _ in 0..=occupied.len() {
            let blocked_to = occupied
                .iter()
                .filter(|placed| candidate.overlaps(placed, settings.padding_px))
                .map(|placed| direction * placed.center.y + placed.half.y)
                .max_by(f32::total_cmp);
            let Some(edge) = blocked_to else {
                resolved = Some(candidate);
                break;
            };
            let y = direction * (edge + half.y + settings.padding_px);
            if (y - anchor.y).abs() > settings.max_displacement_px
                || label.bounds.is_some_and(|bounds| y - half.y < bounds.min.y || y + half.y > bounds.max.y)
            {
                break;
            }
            candidate.center.y = y;
        }

        let placed = match resolved {
            Some(candidate) => {
                label.placed = Some(candidate.center);
                occupied.push(candidate);
                candidate.center
            }
            None => {
                // Nowhere to stand. Hide it rather than stack it. `None` makes this
                // true during the transition too, not only in the steady state.
                label.placed = None;
                label.opacity = 0.0;
                continue;
            }
        };

        let body = LabelBox {
            center: placed,
            half,
        };
        if subjects
            .iter()
            .any(|subject| body.coverage_of(subject) >= settings.min_body_coverage)
        {
            label.opacity *= settings.occluded_opacity.clamp(0.0, 1.0);
        }
    }
}

/// The pixel size a label's font asks for.
///
/// This pass has no viewport, so a viewport- or rem-relative `FontSize` cannot
/// be resolved here. All Ambition label sizes are in pixels. If that changes,
/// this function must learn the viewport.
pub(crate) fn label_font_px(font: &TextFont) -> f32 {
    match font.font_size {
        FontSize::Px(px) => px,
        other => other.eval(Vec2::ZERO, bevy::text::RemSize::default().0),
    }
}

/// Measure a label. Use Bevy's text layout when present; on a label's first
/// frame, before layout runs, use a per-character estimate.
///
/// The estimate errs wide (proportional fonts vary), because a size that is
/// too small causes the overlap this module removes.
pub(crate) fn label_size(
    measured: Option<Vec2>,
    text: &str,
    font_size: f32,
    settings: &LabelLook,
) -> Vec2 {
    if let Some(size) = measured {
        if size.x > 0.0 && size.y > 0.0 {
            return size;
        }
    }
    let widest_line = text
        .lines()
        .map(|line| line.chars().count())
        .max()
        .unwrap_or(0) as f32;
    let lines = text.lines().count().max(1) as f32;
    Vec2::new(
        widest_line * font_size * settings.fallback_advance_ratio,
        lines * font_size * settings.fallback_line_ratio,
    )
}

/// Bodies a label must not obscure: every body somebody is driving.
///
/// Read from the sim's [`ControlledBodiesView`], not from render entities,
/// so presentation does not depend on simulation layout.
///
/// Do not use `NameplateIndex`'s `controlled` flag. That index has only
/// `FeatureId` rows, and the home avatar has none, so the rule would protect
/// every body except the one you normally play.
fn controlled_body_boxes(
    view: Option<&ControlledBodiesView>,
    room: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance,
    world: &ae::World,
) -> Vec<LabelBox> {
    let Some(view) = view else {
        return Vec::new();
    };
    view.0
        .iter()
        // A body in another live room is not on this view's screen.
        .filter(|fact| fact.room == Some(room))
        .map(|fact| LabelBox {
            center: ae::config::world_to_bevy(world, fact.center, 0.0).truncate(),
            half: Vec2::new(fact.size.x * 0.5, fact.size.y * 0.5),
        })
        .collect()
}

/// The typeface a family is drawn in.
///
/// Rule (queue row AC20): all world text uses one family, and the weight
/// carries the role. Signage is designer prose, so it is Regular. A plate is a
/// name read at a glance, so it is Semibold. Mono is not used: the only
/// monospace asset is the debug HUD font.
fn font_weight_for(family: WorldLabelFamily) -> UiFontWeight {
    match family {
        // A spoken line is prose, so it takes signage's weight.
        WorldLabelFamily::Signage | WorldLabelFamily::Speech => UiFontWeight::Regular,
        WorldLabelFamily::Fixture | WorldLabelFamily::Actor => UiFontWeight::Semibold,
    }
}

/// Run condition of [`apply_world_label_fonts`]: the faces changed (or came to
/// exist), or a label's `TextFont` changed, which a new label's does. Otherwise
/// every label is already on its face.
pub fn a_label_font_may_be_off(
    ui_fonts: Option<Res<UiFonts>>,
    changed: Query<(), (With<WorldLabel>, Changed<TextFont>)>,
) -> bool {
    ui_fonts.is_some_and(|fonts| fonts.is_changed()) || !changed.is_empty()
}

/// Put every world label on its family's typeface.
///
/// This is the assignment, not a repair. Room signage
/// (`rendering::primitives`) spawns with a size and no source, because a room
/// load has no `UiFonts`. This pass gives it a face. Nameplates resolve at
/// spawn; for them this is one comparison.
///
/// Since Bevy 0.19 the source is a family, and
/// `load_font_assets_into_font_collection` marks a `TextFont` changed when its
/// family resolves. So a label spawned before its font loads is fixed
/// upstream. `a_label_spawned_before_its_font_still_ends_up_on_it` checks this.
///
/// Assign only on inequality: writing `TextFont` re-runs text layout, and a
/// `Mut` deref marks it changed.
pub fn apply_world_label_fonts(
    ui_fonts: Option<Res<UiFonts>>,
    mut labels: Query<(&WorldLabel, &mut TextFont)>,
) {
    for (label, mut font) in &mut labels {
        // Family and weight are one request. Assigning only the family draws
        // every plate at Regular. Guarded by
        // `a_label_spawned_before_its_font_still_ends_up_on_it`.
        if let Some(fonts) = ui_fonts.as_deref() {
            let wanted = fonts.text_font(font.font_size, font_weight_for(label.family));
            if font.font != wanted.font || font.weight != wanted.weight {
                font.font = wanted.font;
                font.weight = wanted.weight;
            }
        }
    }
}

/// The pass. Places every [`WorldLabel`] and writes the result, once per
/// view, over that view's own labels.
///
/// Each iteration has the view's own
/// [`CameraViewState`](ambition_sim_view::CameraViewState), so no focus is
/// invented. A view with no camera costs a pass; two cameras on one view
/// share one set.
#[allow(clippy::type_complexity)]
pub fn layout_world_labels(
    // Each view lays out its labels in the live room it frames, by that
    // room's geometry (view half, cut V2l).
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomOf<
        ambition_platformer2d_core::RoomGeometry,
    >,
    look: Look<LabelLook>,
    time: Res<Time>,
    // A draw system draws every view. `PresentedViewState` resolves the one
    // view a single main camera shows and refuses when there are several.
    views: Query<
        (
            Entity,
            &ambition_sim_view::CameraViewState,
            Option<&ambition_sim_view::camera_snapshot::ResolvedCameraSnapshot>,
        ),
        With<ambition_sim_view::LocalView>,
    >,
    controlled_bodies: Option<Res<ControlledBodiesView>>,
    // A portal shows another part of its room.
    #[cfg(feature = "portal_render")] portals: Query<(), With<ambition_portal2d_presentation::PlacedPortal>>,
    mut labels: Query<(
        &mut WorldLabel,
        &Text2d,
        &TextFont,
        Option<&TextLayoutInfo>,
        &mut Transform,
        &mut Visibility,
        &mut TextColor,
        Option<&WorldLabelStyle>,
        Option<&ambition_sim_view::PresentedForView>,
        Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>,
    )>,
) {
    // No views: nobody to lay out text for. A composed host spawns the view
    // at plugin build time, so this means no observation seam.
    if views.is_empty() {
        return;
    }

    // A label's view is decided like a camera's view, by
    // `ambition_sim_view::ViewsOnHand`. A keyed label belongs to its view. An
    // unkeyed label belongs to the only view in a one-view composition (hand
    // probes, labels the mirror has not reached). With several views it is
    // refused.
    let on_hand = ambition_sim_view::ViewsOnHand::survey(views.iter().map(|(view, ..)| view));
    #[cfg(feature = "portal_render")]
    let sees_afar = !portals.is_empty();
    #[cfg(not(feature = "portal_render"))]
    let sees_afar = false;

    for (view_entity, view_state, resolved) in &views {
        // The room the view frames; a view not framed yet is in the sole live
        // room (an unstamped entity's rule). With neither, there is no
        // geometry to place by, so the view's labels keep their placement.
        let Some((room, world)) = resolved
            .and_then(|resolved| resolved.frame())
            .map(|frame| frame.room)
            .or_else(|| rooms.room_of(view_entity))
            .and_then(|room| Some((room, rooms.in_room(room)?)))
        else {
            continue;
        };
        let settings = look.of_room(room);
        if settings.spacing == LabelSpacing::AsAuthored {
            for (mut label, text, font, layout, mut transform, mut visibility, mut text_color, style, key, stamp) in &mut labels {
                if on_hand.drawn_for(key.copied()) != Some(view_entity) || is_elsewhere(stamp, room) {
                    continue;
                }
                let mut translation = label.anchor;
                if label.family != WorldLabelFamily::Signage && label.bounds.is_some() {
                    let size = label_size(layout.map(|layout| layout.size), text.as_str(), label_font_px(font), &settings);
                    translation = bounded_anchor(label.anchor.truncate(), size, label.bounds).extend(label.anchor.z);
                }
                if transform.translation != translation {
                    transform.translation = translation;
                }
                let opacity = label.owner_opacity;
                label.rendered_opacity = opacity;
                visibility.set_if_neq(visibility_for(opacity));
                text_color.set_if_neq(TextColor(with_opacity(style.unwrap_or(&label.style).text, opacity)));
            }
            continue;
        }
        let ease = ease_fraction(settings.opacity_ease_secs, time.delta_secs());
        let zoom = resolved.and_then(|resolved| resolved.frame()).map_or(1.0, |frame| {
            // A match closes its base view and not its zoom, so measure the
            // view that they make together, in shipped default views.
            frame.snapshot.requested_view.y / ambition_sim_view::camera_snapshot::CameraSnapshot2d::default().requested_view.y
        });
        let subjects = controlled_body_boxes(controlled_bodies.as_deref(), room, &world.0);
        let focus_bevy =
            ae::config::world_to_bevy(&world.0, view_state.target_world, 0.0).truncate();
        // What the view shows. A rolled view's picture is not upright in the
        // world, so nothing is held inside it.
        let picture = resolved
            .and_then(|resolved| resolved.frame())
            .map(|frame| &frame.snapshot)
            .filter(|snapshot| snapshot.rotation_radians == 0.0)
            .map(|snapshot| {
                Rect::from_center_size(
                    ae::config::world_to_bevy(&world.0, snapshot.center_world, 0.0).truncate(),
                    snapshot.visible_view,
                )
            });

        // The lowest view gets the labels of a live room that no view frames.
        // They have no place in this room: not drawn, and not in the way. Nor
        // has one more than a picture past the edge: it is placed and at its
        // full opacity again before it can be seen. A spoken line stays, for
        // it is held inside the picture.
        let reach = picture.filter(|_| !sees_afar).map(|picture| Rect::from_center_size(picture.center(), picture.size() * 3.0));
        let is_away = |label: &WorldLabel, stamp: Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>| {
            is_elsewhere(stamp, room)
                || (label.family != WorldLabelFamily::Speech
                    && reach.is_some_and(|reach| !reach.contains(label.anchor.truncate())))
        };
        for (mut label, .., mut visibility, _, _, key, stamp) in &mut labels {
            if on_hand.drawn_for(key.copied()) == Some(view_entity) && is_away(&label, stamp) {
                if label.rendered_opacity != 0.0 {
                    label.rendered_opacity = 0.0;
                }
                visibility.set_if_neq(Visibility::Hidden);
            }
        }

        let mut placements: Vec<LabelPlacement> = Vec::new();
        for (label, text, font, layout, _, _, _, _, key, stamp) in &labels {
            if on_hand.drawn_for(key.copied()) != Some(view_entity) || is_away(label, stamp) {
                continue;
            }
            let mut anchor = label.anchor.truncate();
            let scale = label.family.reading_scale(zoom);
            let font_px = label_font_px(font);
            let size = label_size(layout.map(|layout| layout.size), text.as_str(), font_px, &settings) * scale;
            if label.family == WorldLabelFamily::Speech {
                // A label is centred on its anchor. A line that wraps grows up
                // from there, and not down over the face of who says it.
                let one_line = font_px * settings.fallback_line_ratio * scale;
                let said_at = anchor;
                anchor.y += ((size.y - one_line) * 0.5).max(0.0);
                // Someone at the edge of the picture is still read whole. A tall
                // speaker under the top of it has their line over the top.
                let heard = |picture: &Rect| Rect { max: picture.max + Vec2::Y * SPEECH_OVER_TOP, ..*picture }.contains(said_at);
                let picture = picture.filter(heard);
                let free = anchor;
                anchor = bounded_anchor(anchor, size, picture);
                // Pushed down on the speaker: aside by as much as it is down,
                // so a speaker that bobs at the top does not make it hop. Half
                // a line down is on a crown already.
                let down = ((free.y - anchor.y) / (one_line * 0.5)).clamp(0.0, 1.0);
                let down = if label.beside { 1.0 } else { down };
                if down > 0.0 && label.aside != 0.0 {
                    let step = label.aside + label.aside.signum() * (size.x * 0.5 + settings.padding_px);
                    anchor.x = free.x + step * down;
                    anchor = bounded_anchor(anchor, size, picture);
                }
            }
            placements.push(LabelPlacement {
                owner_id: label.owner_id.clone(),
                family: label.family,
                order: anchor.distance(focus_bevy)
                    - if label.rendered_opacity > 0.0 && !label.moved { KEEPS_ITS_PLACE_PX } else { 0.0 },
                anchor,
                size,
                bounds: label.bounds,
                owner_opacity: label.owner_opacity,
                placed: Some(anchor),
                opacity: label.owner_opacity,
            });
        }
        if placements.is_empty() {
            continue;
        }

        resolve_label_layout(&mut placements, &subjects, &settings);

        // Owner ids are unique only within a view: the same sign in two views
        // is two entities with one id. So rebuild this map per view.
        let resolved: bevy::platform::collections::HashMap<&str, &LabelPlacement> = placements
            .iter()
            .map(|placement| (placement.owner_id.as_str(), placement))
            .collect();

        apply_view_layout(
            view_entity,
            room,
            &on_hand,
            &resolved,
            zoom,
            ease,
            &mut labels,
        );
    }
}

/// Whether a label is of another live room than `room`. One with no stamp is of
/// the room that is looked at.
fn is_elsewhere(
    stamp: Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>,
    room: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance,
) -> bool {
    stamp.is_some_and(|stamp| stamp.0 != room)
}

/// Write one view's resolved layout onto that view's labels.
/// Split out of [`layout_world_labels`] only for borrows: the label query
/// is borrowed mutably while a map from this view's placements is alive.
#[allow(clippy::type_complexity)]
fn apply_view_layout(
    view_entity: Entity,
    room: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance,
    on_hand: &ambition_sim_view::ViewsOnHand,
    resolved: &bevy::platform::collections::HashMap<&str, &LabelPlacement>,
    zoom: f32,
    ease: f32,
    labels: &mut Query<(
        &mut WorldLabel,
        &Text2d,
        &TextFont,
        Option<&TextLayoutInfo>,
        &mut Transform,
        &mut Visibility,
        &mut TextColor,
        Option<&WorldLabelStyle>,
        Option<&ambition_sim_view::PresentedForView>,
        Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>,
    )>,
) {
    for (mut label, _, _, _, mut transform, mut visibility, mut text_color, style, key, stamp) in
        labels.iter_mut()
    {
        if on_hand.drawn_for(key.copied()) != Some(view_entity) || is_elsewhere(stamp, room) {
            continue;
        }
        let Some(placement) = resolved.get(label.owner_id.as_str()) else {
            continue;
        };
        let moved = placement.placed != Some(placement.anchor);
        if label.moved != moved {
            label.moved = moved;
        }
        let Some(placed) = placement.placed else {
            // Unplaceable. Hide it at once; the ease is only for the subject fade.
            label.rendered_opacity = 0.0;
            visibility.set_if_neq(Visibility::Hidden);
            text_color.set_if_neq(TextColor(with_opacity(style.unwrap_or(&label.style).text, 0.0)));
            continue;
        };
        let translation = placed.extend(label.anchor.z);
        if transform.translation != translation {
            transform.translation = translation;
        }
        let scale = Vec3::splat(label.family.reading_scale(zoom));
        if transform.scale != scale {
            transform.scale = scale;
        }
        // Position snaps, opacity eases. A displaced label must be in place this
        // frame (its anchor moves with its actor); only a fade would pop.
        let opacity = label.rendered_opacity + (placement.opacity - label.rendered_opacity) * ease;
        let opacity = if label.family == WorldLabelFamily::Signage || (opacity - placement.opacity).abs() < 1.0e-3 {
            placement.opacity
        } else {
            opacity
        };
        label.rendered_opacity = opacity;
        visibility.set_if_neq(visibility_for(opacity));
        text_color.set_if_neq(TextColor(with_opacity(style.unwrap_or(&label.style).text, opacity)));
    }
}

/// Per-frame blend fraction for an exponential ease with time constant `tau`.
///
/// Frame-rate independent: a fixed per-frame step would fade twice as fast
/// at 120 Hz as at 60 Hz.
fn ease_fraction(tau_secs: f32, delta_secs: f32) -> f32 {
    if tau_secs <= 0.0 || delta_secs <= 0.0 {
        return 1.0;
    }
    1.0 - (-delta_secs / tau_secs).exp()
}

fn visibility_for(opacity: f32) -> Visibility {
    if opacity > 0.0 {
        Visibility::Visible
    } else {
        Visibility::Hidden
    }
}

/// Keep the text samples of each label's stroke.
fn sync_world_label_outlines(
    mut commands: Commands,
    labels: Query<(
        Entity, &WorldLabel, Option<&WorldLabelStyle>, &Text2d, &TextFont,
        &TextBounds, &TextLayout, &Anchor, Option<&Children>,
        Option<&bevy::camera::visibility::RenderLayers>, &Visibility,
    ), Without<WorldLabelOutline>>,
    mut outlines: Query<(
        &mut Text2d, &mut TextFont, &mut TextBounds, &mut TextLayout,
        &mut Anchor, &mut TextColor, &mut Transform,
    ), With<WorldLabelOutline>>,
) {
    const DIRECTIONS: [Vec2; 8] = [
        Vec2::NEG_X, Vec2::X, Vec2::NEG_Y, Vec2::Y,
        Vec2::new(-0.7, -0.7), Vec2::new(0.7, -0.7),
        Vec2::new(-0.7, 0.7), Vec2::new(0.7, 0.7),
    ];
    for (entity, label, style, text, font, bounds, layout, anchor, children, layers, visibility) in &labels {
        // The stroke of a hidden label is brought up to date when it shows.
        if *visibility == Visibility::Hidden {
            continue;
        }
        let mut existing = children.into_iter().flat_map(|children| children.iter())
            .filter(|child| outlines.contains(*child));
        let Some(stroke) = style.unwrap_or(&label.style).stroke else {
            for child in existing {
                commands.entity(child).try_despawn();
            }
            continue;
        };
        let color = TextColor(with_opacity(stroke.color, label.rendered_opacity));
        let count = if stroke.corners { 8 } else { 4 };
        let mut samples = [None; 8];
        for sample in &mut samples[..count] {
            *sample = existing.next();
        }
        for child in existing {
            commands.entity(child).try_despawn();
        }
        for (sample, direction) in samples.into_iter().zip(DIRECTIONS).take(count) {
            let offset = direction * stroke.offset.max(0.0);
            let place = Transform::from_translation(offset.extend(-0.1));
            if let Some((mut words, mut face, mut size, mut flow, mut pivot, mut tint, mut at)) =
                sample.and_then(|sample| outlines.get_mut(sample).ok())
            {
                if words.0 != text.0 {
                    words.0.clone_from(&text.0);
                }
                face.set_if_neq(font.clone());
                if (size.width, size.height) != (bounds.width, bounds.height) {
                    *size = *bounds;
                }
                if (flow.justify, flow.linebreak) != (layout.justify, layout.linebreak) {
                    *flow = *layout;
                }
                pivot.set_if_neq(*anchor);
                tint.set_if_neq(color);
                at.set_if_neq(place);
            } else {
                let mut edge = commands.spawn((
                    text.clone(), font.clone(), *bounds, *layout, *anchor, color, place,
                    WorldLabelOutline, ChildOf(entity),
                ));
                if let Some(layers) = layers {
                    edge.insert(layers.clone());
                }
            }
        }
    }
}

/// The placement pass is in this app: a composition without it draws no label.
#[derive(Resource)]
pub struct WorldLabelLayoutInstalled;

/// The generic world-label capability: the settings, the placement pass, and
/// the typeface pass. Anything that spawns a [`WorldLabel`] needs this plugin,
/// and only this plugin.
///
/// ## Why it is not part of the nameplate plugin
///
/// `spawn_room_visuals`, in the generic
/// [`SessionRoomVisualsPlugin`](crate::platformer_presentation::SessionRoomVisualsPlugin),
/// spawns signage and fixture labels. If only
/// [`ActorNameplatePresentationPlugin`](super::nameplates::ActorNameplatePresentationPlugin)
/// installed this pass, demos and external consumers would not get the
/// AC12/AC20 policy.
///
/// Adding it twice is a no-op, like `AmbitionLoadPlugin`: a full app composes
/// room visuals and nameplates, and both need it. The guard is a marker
/// resource, because Bevy registers the plugin name before `build` runs.
pub struct WorldLabelLayoutPlugin;

impl Plugin for WorldLabelLayoutPlugin {
    fn is_unique(&self) -> bool {
        false
    }

    fn build(&self, app: &mut App) {
        if app.world().contains_resource::<WorldLabelLayoutInstalled>() {
            return;
        }
        app.insert_resource(WorldLabelLayoutInstalled);
        // The label mirror runs in this chain, after the views' sights are
        // published, so the placement pass sees a new copy on its frame.
        {
            use super::per_view::FollowEachViewAppExt as _;
            app.register_view_follower::<WorldLabel>();
        }
        // A sign's control pictures press with their controls.
        app.add_plugins(crate::control_glyphs::GlyphPressPlugin);
        // `chain()` is required for its sync points. The mirror spawns copies and
        // re-keys roots through `Commands`; the placement pass then selects
        // labels by that key. Without the flush, copies place one frame late and a
        // re-keyed root spends a frame in a dead view.
        app.add_systems(
            Update,
            (
                (
                    apply_world_label_fonts.run_if(a_label_font_may_be_off),
                    super::per_view::mirror_for_each_view::<WorldLabel>,
                )
                    .chain()
                    .in_set(WorldLabelCopySet),
                (
                    // After the mirror's flush, so a new copy gets its text on
                    // the frame it appears; before placement, which measures
                    // the text.
                    super::control_legend::write_control_legends,
                    layout_world_labels.in_set(WorldLabelPlacementSet),
                    sync_world_label_outlines,
                    // After the pass writes the sign's colour (its fade).
                    super::control_legend::place_legend_glyphs,
                )
                    .chain(),
            )
                .chain()
                .in_set(WorldLabelLayoutSet)
                .after(ambition_sim_view::FrameViewSync)
                .after(super::per_view::ViewSightSet)
                .run_if(ambition_platformer2d_shared_tangle::lifecycle::session_world_exists),
        );
        // Which camera may draw what the pass placed. Registered here because
        // every composition with per-view projections installs this plugin.
        //
        // Not gated on a session: an ended session still needs its retraction
        // pass. The systems do nothing when there is nothing to iterate.
        app.add_systems(
            PostUpdate,
            (
                // First, so the band pass reads this frame's stamps.
                super::view_isolation::stamp_presentations_with_their_subject_s_room,
                super::view_isolation::isolate_per_view_projections,
                super::view_isolation::isolate_live_rooms,
            )
                .chain()
                .before(bevy::camera::visibility::VisibilitySystems::CheckVisibility),
        );
        // A portal window kept to one view joins that view's projections
        // before the per-view pass reads them.
        #[cfg(feature = "portal_render")]
        app.add_systems(
            PostUpdate,
            super::view_isolation::present_portal_windows_for_their_views
                .before(super::view_isolation::stamp_presentations_with_their_subject_s_room),
        );
    }
}

pub(crate) fn with_opacity(color: Color, opacity: f32) -> Color {
    let srgba = color.to_srgba();
    Color::srgba(
        srgba.red,
        srgba.green,
        srgba.blue,
        srgba.alpha * opacity.clamp(0.0, 1.0),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A label spawned before its font arrives still ends up on it.
    ///
    /// Room signage spawns with a size and no font, because a room load has no
    /// `UiFonts` and the resource appears only after the catalog resolves. So the
    /// label comes first and the font second. A label that misses its font shows
    /// missing glyphs.
    ///
    /// The first pass must leave it alone. An unresolvable `FontSource::Family`
    /// does not error, so naming it early claims a face that is not there.
    #[test]
    fn a_label_spawned_before_its_font_still_ends_up_on_it() {
        use crate::ui_fonts::{UiFonts, PRODUCT_FAMILY};
        use bevy::prelude::*;

        let mut app = App::new();
        app.add_systems(Update, (apply_world_label_fonts, sync_world_label_outlines).chain());

        // A plate, spawned while nothing has loaded.
        let plate = app
            .world_mut()
            .spawn((
                Text2d::new("name"),
                WorldLabel::new("sign", WorldLabelFamily::Fixture, Vec3::ZERO)
                    .with_style(WorldLabelStyle::outlined(Color::WHITE, Color::BLACK, 1.0)),
                TextFont {
                    font_size: FontSize::Px(12.0),
                    ..default()
                },
            ))
            .id();
        app.update();
        let outline = app.world().get::<Children>(plate).unwrap()[0];
        assert_eq!(
            app.world().get::<TextFont>(plate).unwrap().font,
            FontSource::default(),
            "with no fonts loaded the pass must not name a family"
        );

        // The catalog resolves and the fonts arrive.
        app.world_mut().insert_resource(UiFonts {
            regular: Some(Handle::default()),
            semibold: Some(Handle::default()),
            mono: Some(Handle::default()),
        });
        app.update();

        let font = app.world().get::<TextFont>(plate).unwrap();
        assert_eq!(
            font.font,
            FontSource::Family(PRODUCT_FAMILY.into()),
            "a label that outlived the font load must end up on the product face"
        );
        assert_eq!(
            font.weight,
            FontWeight::SEMIBOLD,
            "a plate is a NAME read at a glance, so it takes the semibold weight"
        );
        assert_eq!(
            font.font_size,
            FontSize::Px(12.0),
            "the pass owns the FACE and must not touch the size the spawner chose"
        );
        assert_eq!(app.world().get::<TextFont>(outline), Some(font));
    }

    fn settings() -> LabelLook {
        LabelLook {
            padding_px: 0.0,
            max_displacement_px: 30.0,
            ..Default::default()
        }
    }

    fn label(id: &str, family: WorldLabelFamily, anchor: Vec2, size: Vec2) -> LabelPlacement {
        LabelPlacement {
            owner_id: id.to_string(),
            family,
            order: 0.0,
            anchor,
            size,
            bounds: None,
            owner_opacity: 1.0,
            placed: Some(anchor),
            opacity: 1.0,
        }
    }

    #[test]
    fn sign_lines_keep_their_order_and_position_as_the_camera_rises() {
        let place = |focus_y: f32| {
            let size = Vec2::new(120.0, 26.0);
            let mut lines = [
                label("title", WorldLabelFamily::Signage, Vec2::Y * 24.0, size),
                label("hours", WorldLabelFamily::Signage, Vec2::ZERO, size),
            ];
            for line in &mut lines {
                line.order = line.anchor.distance_squared(Vec2::Y * focus_y);
            }
            resolve_label_layout(&mut lines, &[], &settings());
            lines.sort_by_key(|line| line.owner_id == "hours");
            lines.map(|line| line.placed.unwrap().y)
        };
        let [title, hours] = place(-50.0);
        assert_eq!([title, hours], [24.0, 0.0]);
        assert_eq!(place(80.0), [title, hours]);
    }

    #[test]
    fn edge_labels_fit_inside_the_room() {
        let bounds = Rect::from_corners(Vec2::new(-200.0, -120.0), Vec2::new(200.0, 120.0));
        let mut labels = [
            label("left", WorldLabelFamily::Fixture, Vec2::new(-192.0, 0.0), Vec2::new(100.0, 14.0)),
            label("right", WorldLabelFamily::Fixture, Vec2::new(192.0, 0.0), Vec2::new(120.0, 14.0)),
            label("ceiling", WorldLabelFamily::Fixture, Vec2::new(0.0, 110.0), Vec2::new(100.0, 14.0)),
            label("sign", WorldLabelFamily::Signage, Vec2::new(0.0, 110.0), Vec2::new(150.0, 14.0)),
        ];
        for label in &mut labels[..3] {
            label.bounds = Some(bounds);
        }

        resolve_label_layout(&mut labels, &[], &settings());

        let placed = |id| labels.iter().find(|label| label.owner_id == id).unwrap().placed.unwrap();
        assert_eq!(placed("left"), Vec2::new(-150.0, 0.0));
        assert_eq!(placed("right"), Vec2::new(140.0, 0.0));
        assert_eq!(placed("ceiling"), Vec2::new(0.0, 96.0));
    }

    /// Two labels from different families that start on top of each other do
    /// not end on top of each other.
    #[test]
    fn a_nameplate_under_a_sign_is_moved_off_it() {
        let cfg = settings();
        let mut labels = vec![
            label(
                "plate",
                WorldLabelFamily::Actor,
                Vec2::new(0.0, 0.0),
                Vec2::new(60.0, 12.0),
            ),
            label(
                "sign",
                WorldLabelFamily::Signage,
                Vec2::new(0.0, 0.0),
                Vec2::new(300.0, 16.0),
            ),
        ];
        // Premise: they overlap where their owners want them.
        assert!(LabelBox {
            center: labels[0].anchor,
            half: labels[0].size * 0.5,
        }
        .overlaps(
            &LabelBox {
                center: labels[1].anchor,
                half: labels[1].size * 0.5,
            },
            0.0
        ));

        resolve_label_layout(&mut labels, &[], &cfg);

        let sign = labels.iter().find(|l| l.owner_id == "sign").unwrap();
        let plate = labels.iter().find(|l| l.owner_id == "plate").unwrap();
        // The static, authored label stays; the moving one yields.
        assert_eq!(sign.placed, Some(Vec2::new(0.0, 0.0)));
        assert_ne!(plate.placed, Some(plate.anchor));
        assert!(!LabelBox {
            center: sign.placed.unwrap(),
            half: sign.size * 0.5,
        }
        .overlaps(
            &LabelBox {
                center: plate.placed.unwrap(),
                half: plate.size * 0.5,
            },
            0.0
        ));
    }

    #[test]
    fn a_label_that_cannot_be_placed_is_hidden_rather_than_stacked() {
        let cfg = LabelLook {
            max_displacement_px: 0.0,
            ..settings()
        };
        let mut labels = vec![
            label(
                "sign",
                WorldLabelFamily::Signage,
                Vec2::ZERO,
                Vec2::new(100.0, 20.0),
            ),
            label(
                "plate",
                WorldLabelFamily::Actor,
                Vec2::ZERO,
                Vec2::new(100.0, 20.0),
            ),
        ];
        resolve_label_layout(&mut labels, &[], &cfg);
        let plate = labels.iter().find(|l| l.owner_id == "plate").unwrap();
        assert_eq!(plate.opacity, 0.0);
        // It reports no position. Given the anchor back, the apply phase would
        // snap into the collision and fade out there, visibly stacked.
        assert_eq!(plate.placed, None);
    }

    #[test]
    fn a_sign_keeps_its_ink_as_a_body_crosses_it() {
        let mut sign = label("sign", WorldLabelFamily::Signage, Vec2::ZERO, Vec2::new(110.0, 16.0));
        sign.owner_opacity = 0.8;
        for x in [-120.0, -55.0, 0.0, 55.0, 120.0] {
            let body = LabelBox { center: Vec2::X * x, half: Vec2::new(16.0, 24.0) };
            resolve_label_layout(std::slice::from_mut(&mut sign), &[body], &settings());
            assert_eq!(sign.placed, Some(sign.anchor));
            assert_eq!(sign.opacity, sign.owner_opacity);
        }
    }

    #[test]
    fn a_fixture_over_the_controlled_subject_fades_and_does_not_move() {
        let cfg = settings();
        let subject = LabelBox {
            center: Vec2::new(0.0, 0.0),
            half: Vec2::new(16.0, 24.0),
        };
        let mut labels = vec![label(
            "plate",
            WorldLabelFamily::Fixture,
            Vec2::new(0.0, 4.0),
            Vec2::new(300.0, 16.0),
        )];
        resolve_label_layout(&mut labels, &[subject], &cfg);
        assert_eq!(labels[0].placed, Some(labels[0].anchor));
        assert!(labels[0].opacity > 0.0);
        assert!(labels[0].opacity < 1.0);
    }

    /// A label that barely clips the top of a body must not dim. Walking under
    /// a plate gives this contact often, so bare intersection would strobe.
    #[test]
    fn a_grazing_overlap_does_not_dim_the_label() {
        let cfg = settings();
        let subject = LabelBox {
            center: Vec2::new(0.0, 0.0),
            half: Vec2::new(16.0, 24.0),
        };
        // Sits one pixel into the top edge of a 32x48 body: 32*1/1536 ≈ 2%.
        let mut labels = vec![label(
            "plate",
            WorldLabelFamily::Fixture,
            Vec2::new(0.0, 24.0 + 8.0 - 1.0),
            Vec2::new(300.0, 16.0),
        )];
        resolve_label_layout(&mut labels, &[subject], &cfg);
        assert_eq!(labels[0].opacity, 1.0);
    }

    #[test]
    fn a_label_clear_of_the_subject_keeps_full_opacity() {
        let cfg = settings();
        let subject = LabelBox {
            center: Vec2::new(0.0, 0.0),
            half: Vec2::new(16.0, 24.0),
        };
        let mut labels = vec![label(
            "plate",
            WorldLabelFamily::Fixture,
            Vec2::new(0.0, 400.0),
            Vec2::new(300.0, 16.0),
        )];
        resolve_label_layout(&mut labels, &[subject], &cfg);
        assert_eq!(labels[0].opacity, 1.0);
    }

    /// Two labels identical in family and distance must not swap places from
    /// frame to frame. `NameplateIndex` iterates in hash order, so without the
    /// id tiebreak the resolved layout would depend on it.
    #[test]
    fn ties_break_on_id_so_the_layout_cannot_depend_on_hash_order() {
        let cfg = settings();
        let build = |order: [&str; 2]| {
            let mut labels: Vec<LabelPlacement> = order
                .iter()
                .map(|id| {
                    label(
                        id,
                        WorldLabelFamily::Actor,
                        Vec2::ZERO,
                        Vec2::new(40.0, 10.0),
                    )
                })
                .collect();
            resolve_label_layout(&mut labels, &[], &cfg);
            labels
                .iter()
                .map(|l| (l.owner_id.clone(), l.placed))
                .collect::<Vec<_>>()
        };
        assert_eq!(build(["alpha", "beta"]), build(["beta", "alpha"]));
    }

    #[test]
    fn an_invisible_label_reserves_no_space() {
        let cfg = settings();
        let mut hidden = label(
            "hidden",
            WorldLabelFamily::Signage,
            Vec2::ZERO,
            Vec2::new(300.0, 16.0),
        );
        hidden.owner_opacity = 0.0;
        let mut labels = vec![
            hidden,
            label(
                "plate",
                WorldLabelFamily::Actor,
                Vec2::ZERO,
                Vec2::new(60.0, 12.0),
            ),
        ];
        resolve_label_layout(&mut labels, &[], &cfg);
        let plate = labels.iter().find(|l| l.owner_id == "plate").unwrap();
        assert_eq!(plate.placed, Some(plate.anchor));
        assert_eq!(plate.opacity, 1.0);
    }

    /// The ease must depend on elapsed time, not frames, or the fade runs at
    /// double speed at 120 Hz.
    #[test]
    fn the_opacity_ease_is_frame_rate_independent() {
        let tau = 0.1;
        let one_step = ease_fraction(tau, 1.0 / 60.0);
        let two_half_steps = {
            let a = ease_fraction(tau, 1.0 / 120.0);
            // Two successive blends of `a` compose to 1 - (1-a)^2.
            1.0 - (1.0 - a) * (1.0 - a)
        };
        assert!((one_step - two_half_steps).abs() < 1.0e-6);
        // A zero time constant is a hard cut, not a divide by zero.
        assert_eq!(ease_fraction(0.0, 1.0 / 60.0), 1.0);
    }

    /// Two views, one room, one simulation: two layouts.
    ///
    /// One world holds one pair of overlapping labels per view; only each view's
    /// focus differs. These tests check that N views give N correct projections.
    mod two_views_one_room_tests {
        use super::*;
        use ambition_sim_view::{CameraViewState, LocalView, LocalViewId, PresentedForView};
        use bevy::ecs::system::RunSystemOnce as _;

        /// 800x600, so the world-to-Bevy flip (`size.y * 0.5 - p.y`) is easy to
        /// check by hand.
        fn room() -> ae::RoomGeometry {
            ae::RoomGeometry(ae::World::new(
                "two views",
                ae::Vec2::new(800.0, 600.0),
                ae::Vec2::new(50.0, 50.0),
                Vec::new(),
            ))
        }

        /// Bevy-space (0, 0, 40) and (0, 5, 40): the boxes overlap, so one label
        /// must yield, decided only by distance to the view's focus.
        const ANCHOR_A: Vec3 = Vec3::new(0.0, 0.0, 40.0);
        const ANCHOR_B: Vec3 = Vec3::new(0.0, 5.0, 40.0);

        /// World-space camera targets far below and far above the anchors after
        /// the flip: `300.0 - 1300.0 = -1000` and `300.0 - (-700.0) = +1000`.
        const TARGET_BELOW: ae::Vec2 = ae::Vec2::new(400.0, 1300.0);
        const TARGET_ABOVE: ae::Vec2 = ae::Vec2::new(400.0, -700.0);

        fn stated(look: LabelLook) -> ambition_platformer2d_world::scoped_rules::DeclaredRules<LabelLook> {
            let mut looks = ambition_platformer2d_world::scoped_rules::DeclaredRules::default();
            looks.declare(ambition_platformer2d_world::scoped_rules::RulesScope::EveryRoom, look);
            looks
        }

        fn settings() -> LabelLook {
            LabelLook {
                padding_px: 0.0,
                // Room for several lifts of a 15px label, so no test depends on the
                // budget running out.
                max_displacement_px: 30.0,
                ..Default::default()
            }
        }

        fn spawn_view(world: &mut World, id: u8, target_world: ae::Vec2) -> Entity {
            world
                .spawn((
                    LocalView,
                    LocalViewId(id),
                    CameraViewState {
                        target_world,
                        ..Default::default()
                    },
                ))
                .id()
        }

        /// Ten characters at font size 12 measure 60x15 by the pre-layout
        /// estimate (`10 * 12 * 0.5`, `1 * 12 * 1.25`), so each box has half
        /// size 30 x 7.5. The expectations below come from these numbers.
        fn spawn_label(world: &mut World, id: &str, anchor: Vec3, view: Entity) -> Entity {
            world
                .spawn((
                    Text2d::new("abcdefghij"),
                    TextFont {
                        font_size: FontSize::Px(12.0),
                        ..default()
                    },
                    TextColor(Color::WHITE),
                    Transform::from_translation(anchor),
                    Visibility::Visible,
                    WorldLabel::new(id, WorldLabelFamily::Actor, anchor),
                    PresentedForView(view),
                ))
                .id()
        }

        /// Run the pass over two views and return each view's `[a_y, b_y]`.
        fn place(first_target: ae::Vec2, second_target: ae::Vec2) -> [[f32; 2]; 2] {
            let mut world = World::new();
            ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(
                &mut world,
                room(),
            );
            world.insert_resource(stated(settings()));
            world.init_resource::<Time>();

            let first = spawn_view(&mut world, 0, first_target);
            let second = spawn_view(&mut world, 1, second_target);
            let entities = [first, second].map(|view| {
                [
                    spawn_label(&mut world, "a", ANCHOR_A, view),
                    spawn_label(&mut world, "b", ANCHOR_B, view),
                ]
            });

            world.run_system_once(layout_world_labels).expect(
                "layout_world_labels should run: the fixture provides the session world, \
                 the settings and the clock it reads",
            );

            entities.map(|per_view| {
                per_view.map(|entity| {
                    world
                        .entity(entity)
                        .get::<Transform>()
                        .expect("a label keeps its transform")
                        .translation
                        .y
                })
            })
        }

        /// Each view's labels are placed by its own framing.
        ///
        /// The test checks values, not only that the views differ. With 60x15
        /// labels at y=0 and y=5, the nearer label keeps its anchor and the other
        /// lifts to clear it: 15px above the nearer label's centre.
        ///
        /// The second run swaps only the camera targets, and the layouts must
        /// swap too. A pass keyed on iteration order fails that run.
        #[test]
        fn each_view_lays_out_its_own_labels_against_its_own_focus() {
            // From below, "a" (y=0) is nearer, so it stays and "b" lifts from 5 to
            // 15.
            let looking_from_below = [0.0, 15.0];
            // From above, "b" (y=5) is nearer, so it stays and "a" lifts from 0 to
            // 20.
            let looking_from_above = [20.0, 5.0];
            assert_ne!(
                looking_from_below, looking_from_above,
                "the fixture must give the two views genuinely different layouts, \
                 or nothing below can tell a per-view pass from a shared one"
            );

            assert_eq!(
                place(TARGET_BELOW, TARGET_ABOVE),
                [looking_from_below, looking_from_above],
                "each view must place ITS OWN labels against ITS OWN focus; one \
                 layout applied to both views' entities is the process-global this \
                 milestone deleted, restored as a loop invariant"
            );

            assert_eq!(
                place(TARGET_ABOVE, TARGET_BELOW),
                [looking_from_above, looking_from_below],
                "swapping only the two camera targets must swap the two layouts. It \
                 did not, so placement is following iteration order and the \
                 assertion above was passing for the wrong reason"
            );
        }

        /// Each view lays out its labels in the live room it frames (view
        /// half, cut V2l). Both views aim at one world point, but view 0 frames
        /// a room 600 high and view 1 a room 4000 high, so the flip puts the
        /// first focus below the labels (`300 - 1300 = -1000`) and the second
        /// above them (`2000 - 1300 = +700`). Before the cut, the pass read the
        /// sole live room and did not run while two rooms were live, so every
        /// label stayed at its anchor.
        #[test]
        fn each_view_lays_out_its_labels_in_the_room_it_frames() {
            use ambition_platformer2d_shared_tangle::lifecycle::{insert_live_room_component, spawn_live_room, LiveRoomInstance};
            let mut world = World::new();
            insert_live_room_component(&mut world, room());
            let tall = LiveRoomInstance::ACTIVATION.next();
            spawn_live_room(
                &mut world,
                tall,
                ae::RoomGeometry(ae::World::new("tall", ae::Vec2::new(800.0, 4000.0), ae::Vec2::new(50.0, 50.0), Vec::new())),
            );
            world.insert_resource(stated(settings()));
            world.init_resource::<Time>();
            let views = [(0, LiveRoomInstance::ACTIVATION, 300.0), (1, tall, 2000.0)].map(|(id, room, middle)| {
                let view = spawn_view(&mut world, id, TARGET_BELOW);
                world.entity_mut(view).insert(ambition_sim_view::camera_snapshot::ResolvedCameraSnapshot(Some(
                    ambition_sim_view::camera_snapshot::ResolvedCameraFrame {
                        // The labels are at the middle of each room.
                        snapshot: ambition_sim_view::camera_snapshot::CameraSnapshot2d {
                            center_world: ae::Vec2::new(400.0, middle),
                            ..Default::default()
                        },
                        follow_world: Default::default(),
                        room,
                    },
                )));
                view
            });
            let entities = views.map(|view| {
                [
                    spawn_label(&mut world, "a", ANCHOR_A, view),
                    spawn_label(&mut world, "b", ANCHOR_B, view),
                ]
            });
            world
                .run_system_once(layout_world_labels)
                .expect("layout_world_labels reads only what the fixture spawns");
            let placed = entities.map(|per_view| {
                per_view.map(|entity| world.entity(entity).get::<Transform>().expect("a label keeps its transform").translation.y)
            });
            assert_eq!(
                placed,
                [[0.0, 15.0], [20.0, 5.0]],
                "each view must lay out its labels against its focus in the room it frames"
            );
        }

        /// A guest is in another live room and no local view frames it. Its signs
        /// come to the host's view: they are not drawn, and do not push the signs
        /// of the host's room.
        #[test]
        fn a_label_of_a_room_that_no_view_frames_is_not_drawn() {
            use ambition_platformer2d_shared_tangle::lifecycle::{insert_live_room_component, spawn_live_room, InRoomInstance, LiveRoomInstance};
            let mut world = World::new();
            insert_live_room_component(&mut world, room());
            let guest = LiveRoomInstance::ACTIVATION.next();
            spawn_live_room(&mut world, guest, room());
            world.insert_resource(stated(settings()));
            world.init_resource::<Time>();
            let view = spawn_view(&mut world, 0, TARGET_BELOW);
            world.entity_mut(view).insert(ambition_sim_view::camera_snapshot::ResolvedCameraSnapshot(Some(
                ambition_sim_view::camera_snapshot::ResolvedCameraFrame {
                    snapshot: Default::default(), follow_world: Default::default(), room: LiveRoomInstance::ACTIVATION,
                },
            )));
            let here = spawn_label(&mut world, "b", ANCHOR_B, view);
            // The same name and nearer the focus, so it would win the place.
            let there = spawn_label(&mut world, "b", ANCHOR_A, view);
            world.entity_mut(there).insert(InRoomInstance(guest));
            world.run_system_once(layout_world_labels).unwrap();
            assert_eq!(world.get::<Transform>(here).unwrap().translation, ANCHOR_B);
            assert_ne!(world.get::<Visibility>(here), Some(&Visibility::Hidden));
            assert_eq!(world.get::<Visibility>(there), Some(&Visibility::Hidden));
        }

        /// A label far outside the picture is not drawn and pushes nothing.
        /// It is drawn again before the picture reaches it. A spoken line is
        /// drawn wherever its speaker is.
        #[test]
        fn a_label_far_outside_the_picture_is_not_drawn() {
            use ambition_sim_view::camera_snapshot::{ResolvedCameraFrame, ResolvedCameraSnapshot};
            let mut world = World::new();
            ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(&mut world, room());
            world.insert_resource(stated(settings()));
            world.init_resource::<Time>();
            let view = spawn_view(&mut world, 0, TARGET_BELOW);
            let frame = ResolvedCameraFrame {
                snapshot: Default::default(), follow_world: Default::default(),
                room: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance::ACTIVATION,
            };
            let wide = frame.snapshot.visible_view.x;
            world.entity_mut(view).insert(ResolvedCameraSnapshot(Some(frame)));
            let far = spawn_label(&mut world, "far", ANCHOR_A + Vec3::X * wide * 3.0, view);
            let said = spawn_label(&mut world, "said", ANCHOR_A + Vec3::X * wide * 3.0, view);
            world.get_mut::<WorldLabel>(said).unwrap().family = WorldLabelFamily::Speech;
            let mut hidden = |label| {
                world.run_system_once(layout_world_labels).unwrap();
                world.get::<Visibility>(label) == Some(&Visibility::Hidden)
            };
            assert!(hidden(far));
            assert!(!hidden(said));
            world.get_mut::<WorldLabel>(far).unwrap().anchor = ANCHOR_A;
            world.run_system_once(layout_world_labels).unwrap();
            assert_ne!(world.get::<Visibility>(far), Some(&Visibility::Hidden));
            // A portal can show any part of the room.
            #[cfg(feature = "portal_render")]
            {
                world.get_mut::<WorldLabel>(far).unwrap().anchor = ANCHOR_A + Vec3::X * wide * 3.0;
                let portal = ambition_portal2d_presentation::PlacedPortal::fixed(
                    ambition_portal2d_presentation::PortalChannel::Authored(ambition_portal2d_presentation::PortalChannelColor::Purple),
                    Vec2::ZERO, Vec2::X, 20.0,
                );
                world.spawn(portal.unwrap());
                world.run_system_once(layout_world_labels).unwrap();
                assert_ne!(world.get::<Visibility>(far), Some(&Visibility::Hidden));
            }
        }

        /// The one-view game is unchanged, also for labels that name no view.
        ///
        /// Authored signage spawns at room load without a view, and two demo tests
        /// spawn bare `WorldLabel` probes. All arrive unkeyed. `ViewsOnHand` assigns
        /// them to the only view, so they stay drawn.
        #[test]
        fn an_unkeyed_label_is_laid_out_by_the_only_view() {
            let mut world = World::new();
            ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(
                &mut world,
                room(),
            );
            world.insert_resource(stated(settings()));
            world.init_resource::<Time>();

            let view = spawn_view(&mut world, 0, TARGET_BELOW);
            let keyed = spawn_label(&mut world, "a", ANCHOR_A, view);
            // Identical except that it names no view.
            let unkeyed = spawn_label(&mut world, "b", ANCHOR_B, view);
            world.entity_mut(unkeyed).remove::<PresentedForView>();

            world
                .run_system_once(layout_world_labels)
                .expect("layout_world_labels should run");

            let at = |world: &World, entity: Entity| {
                world
                    .entity(entity)
                    .get::<Transform>()
                    .expect("a label keeps its transform")
                    .translation
                    .y
            };
            assert_eq!(
                [at(&world, keyed), at(&world, unkeyed)],
                [0.0, 15.0],
                "an unkeyed label must be laid out by the only view, exactly as a \
                 keyed one is. Skipping it would leave every authored sign in the \
                 game frozen at its spawn transform, drawn but never placed"
            );
        }

        /// A retired view takes its projections with it, despawned as a set.
        ///
        /// An authored sign is one thing; only its per-view projection is
        /// duplicated. A projection whose view is gone is despawned. Only the root is
        /// re-keyed. Creating and retiring projections must both be ordinary,
        /// because an adaptive layout does both while the room stays loaded.
        #[test]
        fn a_retired_view_takes_its_label_projections_with_it() {
            let mut world = World::new();
            ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(
                &mut world,
                room(),
            );

            let first = spawn_view(&mut world, 0, TARGET_BELOW);
            let second = spawn_view(&mut world, 1, TARGET_ABOVE);
            // Both views frame the sign's room, as each view of a split of
            // one room does.
            let room = ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance::ACTIVATION;
            for view in [first, second] {
                world.entity_mut(view).insert(ambition_sim_view::camera_snapshot::ResolvedCameraSnapshot(Some(
                    ambition_sim_view::camera_snapshot::ResolvedCameraFrame {
                        snapshot: Default::default(),
                        follow_world: Default::default(),
                        room,
                    },
                )));
            }
            world.init_resource::<crate::rendering::per_view::ViewSights>();
            fn mirror(world: &mut World) {
                world.run_system_once(crate::rendering::per_view::publish_view_sights).expect("the sights publish");
                world
                    .run_system_once(crate::rendering::per_view::mirror_for_each_view::<WorldLabel>)
                    .expect("the mirror runs");
            }
            // One authored sign, spawned like room load: no view, so it arrives
            // unkeyed and the mirror decides.
            let root = world
                .spawn((
                    Text2d::new("abcdefghij"),
                    TextFont {
                        font_size: FontSize::Px(12.0),
                        ..default()
                    },
                    TextColor(Color::WHITE),
                    Transform::from_translation(ANCHOR_A),
                    Visibility::Visible,
                    WorldLabel::new("signage:0", WorldLabelFamily::Signage, ANCHOR_A)
                        .with_style(WorldLabelStyle::outlined(Color::WHITE, Color::BLACK, 1.0)),
                    StaticWorldLabel,
                ))
                .id();
            world.entity_mut(root).insert((
                ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance(room),
                WorldLabelStyle::outlined_with_corners(Color::BLACK, Color::WHITE, 1.2),
            ));
            fn projections(world: &mut World) -> Vec<Entity> {
                let mut query = world.query_filtered::<Entity, With<StaticWorldLabel>>();
                let mut found: Vec<Entity> = query.iter(world).collect();
                found.sort();
                found
            }

            mirror(&mut world);
            // The placement pass shows a new copy before its stroke is made.
            for label in projections(&mut world) {
                world.entity_mut(label).insert(Visibility::Visible);
            }
            world.run_system_once(sync_world_label_outlines).unwrap();
            let edge = world.get::<Children>(root).unwrap()[0];
            assert_eq!(
                projections(&mut world).len(),
                2,
                "two views owe two projections of one authored sign — one entity \
                 cannot hold two views' transforms, which is the whole reason this \
                 mirror exists"
            );
            let copy = world.query_filtered::<Entity, With<crate::rendering::per_view::ViewCopy>>().single(&world).unwrap();
            assert_eq!(world.get::<ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>(copy).unwrap().0, room);
            let copied_edge = world.get::<Children>(copy).unwrap()[0];
            assert_eq!(world.get::<Children>(root).unwrap().len(), 8);
            assert_eq!(world.get::<Children>(copy).unwrap().len(), 4);
            assert!(world.get::<WorldLabelStyle>(copy).is_none());
            assert!(world.get::<WorldLabelOutline>(copied_edge).is_some());
            assert!(world.get::<crate::rendering::WorldText>(copied_edge).is_some());

            world.entity_mut(root).remove::<WorldLabelStyle>();
            world.run_system_once(sync_world_label_outlines).unwrap();
            assert_eq!(world.get::<Children>(root).unwrap().len(), 4);
            assert_eq!(world.get::<Children>(root).unwrap()[0], edge);

            world.despawn(second);
            mirror(&mut world);
            assert!(world.get_entity(copied_edge).is_err());
            assert!(world.get_entity(edge).is_ok());
            assert_eq!(
                projections(&mut world),
                vec![root],
                "retiring a view must despawn its projections as a SET, leaving \
                 exactly the root. A surviving copy is an entity the renderer still \
                 draws and no per-view query can ever reach again"
            );
            assert_eq!(
                world.entity(root).get::<PresentedForView>().copied(),
                Some(PresentedForView(first)),
                "the root is RE-KEYED, never un-keyed: stripping its key would drop \
                 the last projection of an authored sign out of the placement pass \
                 entirely, and the sign would freeze on screen"
            );
        }
    }

    #[test]
    fn a_measured_layout_beats_the_character_estimate() {
        let cfg = settings();
        let measured = Vec2::new(123.0, 17.0);
        assert_eq!(label_size(Some(measured), "whatever", 14.0, &cfg), measured);
        // Before the text pipeline has run, the estimate is used.
        let estimated = label_size(None, "abcd", 10.0, &cfg);
        assert_eq!(estimated.x, 4.0 * 10.0 * cfg.fallback_advance_ratio);
        // A zero measurement is the pipeline saying "not yet", not "empty".
        assert_eq!(label_size(Some(Vec2::ZERO), "abcd", 10.0, &cfg), estimated);
    }
}
