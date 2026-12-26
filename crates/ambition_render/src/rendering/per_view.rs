//! Drawing that follows each view, by the same code for one view and for
//! several.
//!
//! A local view is one picture of the world: one player's half of a split
//! screen, or the whole screen. Most drawing is in the world and each view's
//! camera simply sees it. Some drawing is placed against a camera: a parallax
//! panel, the motes in the air around the view, a backdrop that tiles the
//! view. Such a drawing has one place for each view, so each view that frames
//! its room draws its own entity, keyed to that view with
//! [`PresentedForView`]. The isolation pass then shows each keyed entity to
//! its own view's camera only (`view_isolation`).
//!
//! This module is the one way to do that:
//!
//! - [`ViewSights`] is what each view's camera shows this frame: where it
//!   is, how much of the world it shows, and the room the view frames. It is
//!   published once a frame, after the camera stage ([`ViewSightSet`]). A
//!   drawing system reads the sight of the view its entity is keyed to
//!   ([`ViewSights::sight_for`]); it does not ask for "the" camera.
//! - [`FollowsEachView`] marks the component of a drawing that is placed
//!   against a camera. The room spawns one entity, the source.
//!   [`mirror_for_each_view`] keys the source to the first view that draws it
//!   and keeps one copy ([`ViewCopy`]) for each other such view. A copy goes
//!   when its source goes or its view no longer draws it.
//!
//! With one view the source is the only entity, keyed to that view, and it is
//! placed by the code that places each copy in a split. There is no separate
//! path for one view, so a drawing that works in one view works in a split.
//!
//! A drawing of one place that is drawn once however many views see it (a
//! knockout blast) is placed against one view: [`nearest_view_framing`].
//!
//! [`view_follower_reports`] states the rule as a check on a world: each
//! source of each registered kind has exactly one entity for each view that
//! draws it, each copy has a source, and each drawn entity has a sight. The
//! split test of the app runs it (`each_view_draws_its_own_followers.rs`);
//! `scripts/checks/check_main_camera_readers.py` keeps new camera reads out
//! of drawing code.
//!
//! Static world labels follow each view too, with their mirror in the label
//! pass's own chain ([`FollowEachViewAppExt::register_view_follower`]).
//!
//! Not on this module: the per-view darkness, daylight and boss stage. They
//! are not copies of a room's drawing: each is one overlay for each view,
//! made from that view's frame in [`super::PresentedViewFrames`].

use bevy::ecs::entity::{EntityClonerBuilder, OptIn};
use bevy::ecs::query::QueryFilter;
use bevy::prelude::*;

use ambition_platformer2d_shared_tangle::camera_layers::MainCamera;
use ambition_platformer2d_shared_tangle::lifecycle::{
    ActiveSessionScope, InRoomInstance, LiveRoomInstance, SessionSpawnScope, SpawnSessionScopedExt,
};
use ambition_sim_view::camera_snapshot::{CameraViewport, ResolvedCameraSnapshot};
use ambition_sim_view::{LocalView, LocalViewId, PresentedForView, PresentsView, ViewsOnHand};

/// Publishes [`ViewSights`], after the camera stage has placed each camera.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ViewSightSet;

/// Makes and retracts each view's copies, after [`ViewSightSet`] and before
/// the drawings are placed.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ViewCopySet;

/// What one view's camera shows this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewSight {
    pub view: Entity,
    /// The camera's place on the Bevy XY plane.
    pub center: Vec2,
    /// How much of the world the view shows, in world units, on the view's
    /// own axes ([`visible_world`]).
    pub size: Vec2,
    /// The camera's roll about the plane normal, in radians.
    pub roll: f32,
}

impl ViewSight {
    /// The width and height of the view along the world axes.
    pub(super) fn world_extent(&self) -> Vec2 {
        let (sin, cos) = self.roll.sin_cos();
        Vec2::new(cos.abs(), sin.abs()) * self.size.x
            + Vec2::new(sin.abs(), cos.abs()) * self.size.y
    }

    /// The world rectangle the view shows, made larger to hold its roll.
    pub fn bounds(&self) -> Rect {
        Rect::from_center_half_size(self.center, self.world_extent() * 0.5)
    }
}

/// One local view, as [`ViewSights`] knows it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct ViewEntry {
    id: LocalViewId,
    view: Entity,
    /// The live room the view frames, when it frames one.
    room: Option<LiveRoomInstance>,
    /// What its camera shows, when a camera presents it.
    sight: Option<ViewSight>,
}

/// Each local view, in [`LocalViewId`] order, with the room it frames and what
/// its camera shows. Published once a frame by [`publish_view_sights`].
#[derive(Resource, Clone, Debug, Default)]
pub struct ViewSights {
    entries: Vec<ViewEntry>,
}

impl ViewSights {
    /// Each local view, in id order.
    pub fn views(&self) -> impl Iterator<Item = Entity> + '_ {
        self.entries.iter().map(|entry| entry.view)
    }

    /// What each presented view's camera shows, in id order.
    pub fn sights(&self) -> impl Iterator<Item = &ViewSight> + '_ {
        self.entries.iter().filter_map(|entry| entry.sight.as_ref())
    }

    /// What the camera of `view` shows, when a camera presents it.
    pub fn of(&self, view: Entity) -> Option<&ViewSight> {
        self.entry(view).and_then(|entry| entry.sight.as_ref())
    }

    /// The live room `view` frames.
    pub fn room_of(&self, view: Entity) -> Option<LiveRoomInstance> {
        self.entry(view).and_then(|entry| entry.room)
    }

    fn entry(&self, view: Entity) -> Option<&ViewEntry> {
        self.entries.iter().find(|entry| entry.view == view)
    }

    /// The sight an entity drawn for a view is placed against: the sight of
    /// the view it is keyed to, when that view frames the entity's room.
    ///
    /// An entity that names no view belongs to the one view when there is one
    /// and to none when there are several ([`ViewsOnHand::drawn_for`]). `None`
    /// means nothing places it, and it is not drawn.
    pub fn sight_for(&self, key: Option<&PresentedForView>, stamp: Option<&InRoomInstance>) -> Option<&ViewSight> {
        let view = ViewsOnHand::survey(self.views()).drawn_for(key.copied())?;
        let entry = self.entry(view)?;
        if let (Some(stamp), Some(room)) = (stamp, entry.room) {
            if stamp.0 != room {
                return None;
            }
        }
        entry.sight.as_ref()
    }

    /// The views that draw an entity of the room `stamp`, the first first.
    ///
    /// These are the views that frame that room, in id order. When no view
    /// frames it, the lowest view holds it, and it is placed nowhere and not
    /// drawn. An entity of no room is drawn by each view.
    pub fn drawers(&self, stamp: Option<&InRoomInstance>) -> Vec<Entity> {
        let Some(stamp) = stamp else {
            return self.views().collect();
        };
        let framing: Vec<Entity> =
            self.entries.iter().filter(|entry| entry.room == Some(stamp.0)).map(|entry| entry.view).collect();
        if framing.is_empty() {
            self.views().take(1).collect()
        } else {
            framing
        }
    }
}

/// The camera state of the view that frames `room` and whose camera is
/// nearest `at` (engine space), or of the view nearest `at` when `room` is
/// `None`.
///
/// This is for a drawing of one place that is drawn once however many views
/// see it (a knockout blast), and so is placed against one view: the view
/// that sees the place best. It is not the first camera: two views of two
/// rooms each place their own room's drawing.
pub fn nearest_view_framing<'a>(
    views: impl IntoIterator<Item = (&'a ambition_sim_view::CameraViewState, Option<&'a ResolvedCameraSnapshot>)>,
    room: Option<LiveRoomInstance>,
    at: ambition_platformer2d_core::Vec2,
) -> Option<&'a ambition_sim_view::CameraViewState> {
    views
        .into_iter()
        .filter(|(_, resolved)| {
            room.is_none() || resolved.and_then(|resolved| resolved.frame()).map(|frame| frame.room) == room
        })
        .map(|(state, _)| state)
        .min_by(|a, b| a.center_world.distance_squared(at).total_cmp(&b.center_world.distance_squared(at)))
}

/// How much of the world a camera shows in a viewport of `viewport_px`.
///
/// A drawing is sized against this, not against the pixels of the viewport.
/// The play camera shows less of the world than the window has pixels (the
/// base view is 640 by 360 in a window of 1600 by 900).
pub fn visible_world(projection: Option<&Projection>, viewport_px: Vec2) -> Vec2 {
    match projection {
        Some(Projection::Orthographic(orthographic)) => match orthographic.scaling_mode {
            // The play camera: a world unit for each pixel, times its scale.
            // Not `area`: that is one frame late, and it is 2 by 2 before the
            // camera system has run one time.
            bevy::camera::ScalingMode::WindowSize => viewport_px * orthographic.scale,
            // A camera that fits a rectangle (`capture_scene --fit-room`).
            _ => {
                let area = orthographic.area.size();
                if area.x > 2.0 && area.y > 2.0 { area } else { viewport_px * orthographic.scale }
            }
        },
        _ => viewport_px,
    }
}

/// Publish what each view's camera shows this frame.
///
/// A view is sized by its own rectangle ([`CameraViewport`]), not by the
/// window. When two cameras present one view, the first is its sight. A view
/// with no rectangle has no sight and says so once: a drawing for it has
/// nothing to be sized against, and it is not drawn.
pub fn publish_view_sights(
    views: Query<(Entity, &LocalViewId, Option<&CameraViewport>, Option<&ResolvedCameraSnapshot>), With<LocalView>>,
    cameras: Query<(&Transform, Option<&Projection>, Option<&PresentsView>), With<MainCamera>>,
    mut sights: ResMut<ViewSights>,
) {
    let mut entries: Vec<ViewEntry> = views
        .iter()
        .map(|(view, id, _, resolved)| ViewEntry {
            id: *id,
            view,
            room: resolved.and_then(|resolved| resolved.frame()).map(|frame| frame.room),
            sight: None,
        })
        .collect();
    entries.sort_by_key(|entry| (entry.id, entry.view));
    let on_hand = ViewsOnHand::survey(entries.iter().map(|entry| entry.view));
    for (camera, projection, link) in &cameras {
        let Some(view) = on_hand.presented_by(link.copied()) else {
            continue;
        };
        let Some(entry) = entries.iter_mut().find(|entry| entry.view == view) else {
            continue;
        };
        if entry.sight.is_some() {
            continue;
        }
        let Ok((_, _, Some(viewport), _)) = views.get(view) else {
            bevy::log::error_once!(
                "local view {view:?} carries no `CameraViewport`, so a drawing placed \
                 for it has no rectangle to be sized against; it is not drawn"
            );
            continue;
        };
        entry.sight = Some(ViewSight {
            view,
            center: camera.translation.truncate(),
            size: visible_world(projection, viewport.px),
            roll: camera.rotation.to_euler(EulerRot::ZYX).0,
        });
    }
    if sights.entries != entries {
        sights.entries = entries;
    }
}

/// The component of a drawing that is placed against a view's camera, and so
/// is drawn once for each view that frames its room ([`mirror_for_each_view`]).
pub trait FollowsEachView: Component + Clone {
    /// Which entities with this component are sources. A copy made by
    /// another rule (a portal capture's copy of a panel) is not.
    type Sources: QueryFilter;

    /// Which of the source's components a view's copy takes besides this
    /// one (with their required components). The copy is also given its
    /// [`ViewCopy`], its view key, the source's room and session, and starts
    /// hidden until its view places it.
    fn copies(builder: &mut EntityClonerBuilder<'_, OptIn>);

    /// This component as a new view's copy starts with it. The default is
    /// the source's value; a kind with state of its own view (a label's
    /// fade) starts that state again.
    fn for_another_view(&self) -> Self {
        self.clone()
    }
}

/// A view's copy of a source that [`FollowsEachView`].
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct ViewCopy {
    pub source: Entity,
}

/// Keep one entity of each `M` source for each view that draws it.
///
/// The first drawer ([`ViewSights::drawers`]) is given the source itself:
/// one view allocates nothing more. Each other drawer is given a copy. A copy
/// whose source is gone, or whose view no longer draws its source, is
/// despawned. A source's key is changed, never removed: a drawn entity with
/// no key would be drawn by every camera.
#[allow(clippy::type_complexity)]
pub fn mirror_for_each_view<M: FollowsEachView>(
    mut commands: Commands,
    active_session: Option<Res<ActiveSessionScope>>,
    sights: Res<ViewSights>,
    sources: Query<(Entity, &M, Option<&PresentedForView>, Option<&InRoomInstance>), (Without<ViewCopy>, M::Sources)>,
    copies: Query<(Entity, &ViewCopy, &PresentedForView), With<M>>,
) {
    let Some(session_scope) = SessionSpawnScope::for_optional_active_session(active_session.as_deref()) else {
        return;
    };
    if sights.entries.is_empty() {
        // No view, so no drawer: leave everything as it is.
        return;
    }
    // Retract first, so a view that went takes its copies with it.
    let mut copied = bevy::platform::collections::HashSet::new();
    for (copy, of, key) in &copies {
        let keep = sources
            .get(of.source)
            .is_ok_and(|(_, _, _, stamp)| sights.drawers(stamp).iter().skip(1).any(|view| *view == key.0));
        if keep {
            copied.insert((of.source, key.0));
        } else {
            // The room can retire the copy in the same frame: gone is fine.
            commands.entity(copy).try_despawn();
        }
    }
    for (source, kind, key, stamp) in &sources {
        let drawers = sights.drawers(stamp);
        let Some((&first, others)) = drawers.split_first() else {
            continue;
        };
        if key.map(|key| key.0) != Some(first) {
            // The room can be torn down before this lands.
            commands.entity(source).try_insert(PresentedForView(first));
        }
        for &view in others {
            if copied.contains(&(source, view)) {
                continue;
            }
            let copy = commands.spawn_session_scoped(session_scope.in_room(stamp.map(|stamp| stamp.0)), ()).id();
            commands.entity(source).clone_with_opt_in(copy, |builder| {
                builder.allow::<M>();
                M::copies(builder);
            });
            // After the clone, so these win over what it brought.
            commands.entity(copy).try_insert((
                ViewCopy { source },
                PresentedForView(view),
                Visibility::Hidden,
                kind.for_another_view(),
            ));
        }
    }
}

/// The kinds of drawing that follow each view, for [`view_follower_reports`].
#[derive(Resource, Default)]
pub struct ViewFollowers(Vec<(&'static str, fn(&mut World) -> ViewFollowerReport)>);

/// One kind of drawing that follows each view, as it is in a world now.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ViewFollowerReport {
    /// The component's type name.
    pub kind: &'static str,
    /// Entities the rooms spawned.
    pub sources: usize,
    /// Entities [`mirror_for_each_view`] made, one for each extra view.
    pub copies: usize,
    /// Each way the kind breaks the rule; empty when it holds.
    pub problems: Vec<String>,
}

/// Add the mirror of `M` to the app, and register it for the split checks.
pub trait FollowEachViewAppExt {
    /// Register `M` and run its mirror in [`ViewCopySet`]. The feature orders
    /// [`ViewCopySet`] after the system that spawns its sources, and the
    /// systems that place them after [`ViewCopySet`].
    fn follow_each_view<M: FollowsEachView>(&mut self) -> &mut Self;

    /// Register `M` for the split checks and publish the sights, but do not
    /// schedule its mirror: a feature that runs [`mirror_for_each_view::<M>`]
    /// in its own chain (the label pass) schedules it there, after
    /// [`ViewSightSet`]. True when `M` was not registered before.
    fn register_view_follower<M: FollowsEachView>(&mut self) -> bool;
}

impl FollowEachViewAppExt for App {
    fn follow_each_view<M: FollowsEachView>(&mut self) -> &mut Self {
        if self.register_view_follower::<M>() {
            self.add_systems(Update, mirror_for_each_view::<M>.in_set(ViewCopySet));
        }
        self
    }

    fn register_view_follower<M: FollowsEachView>(&mut self) -> bool {
        install_view_sights(self);
        let name = std::any::type_name::<M>();
        let mut followers = self.world_mut().get_resource_or_init::<ViewFollowers>();
        if followers.0.iter().any(|(known, _)| *known == name) {
            return false;
        }
        followers.0.push((name, report_of::<M>));
        true
    }
}

/// Publish [`ViewSights`] each frame, after the camera stage, and order the
/// copies after it. Idempotent.
pub fn install_view_sights(app: &mut App) {
    if app.world().contains_resource::<ViewSights>() {
        return;
    }
    app.init_resource::<ViewSights>()
        .configure_sets(
            Update,
            (ViewSightSet.after(super::ViewCameraSet), ViewCopySet.after(ViewSightSet)),
        )
        .add_systems(Update, publish_view_sights.in_set(ViewSightSet));
}

/// Each registered kind of drawing that follows each view, in the order the
/// app registered them, with how many sources and copies it has and each way
/// it breaks the rule of this module.
///
/// The rule: a source of a kind has exactly one entity for each view that
/// draws it (itself and its copies); a copy has a source; and an entity drawn
/// for a view that frames its room has a sight to be placed against.
pub fn view_follower_reports(world: &mut World) -> Vec<ViewFollowerReport> {
    let checks: Vec<_> = world.get_resource::<ViewFollowers>().map(|followers| followers.0.clone()).unwrap_or_default();
    checks.into_iter().map(|(_, report)| report(world)).collect()
}

/// Each way the world breaks the rule of [`view_follower_reports`]; empty
/// when it holds.
pub fn view_follower_problems(world: &mut World) -> Vec<String> {
    view_follower_reports(world).into_iter().flat_map(|report| report.problems).collect()
}

fn report_of<M: FollowsEachView>(world: &mut World) -> ViewFollowerReport {
    let kind = std::any::type_name::<M>();
    let mut report = ViewFollowerReport { kind, ..Default::default() };
    let Some(sights) = world.get_resource::<ViewSights>().cloned() else {
        report.problems.push(format!("{kind} follows each view, but no `ViewSights` is published"));
        return report;
    };
    let mut sources = world.query_filtered::<(Entity, Option<&PresentedForView>, Option<&InRoomInstance>), (With<M>, Without<ViewCopy>, M::Sources)>();
    let sources: Vec<(Entity, Option<Entity>, Option<InRoomInstance>)> =
        sources.iter(world).map(|(entity, key, stamp)| (entity, key.map(|key| key.0), stamp.copied())).collect();
    let mut copies = world.query_filtered::<(Entity, &ViewCopy, &PresentedForView, Option<&InRoomInstance>), With<M>>();
    let copies: Vec<(Entity, Entity, Entity, Option<InRoomInstance>)> =
        copies.iter(world).map(|(entity, of, key, stamp)| (entity, of.source, key.0, stamp.copied())).collect();
    report.sources = sources.len();
    report.copies = copies.len();
    if sights.entries.is_empty() {
        // No view: the mirror leaves everything as it is.
        return report;
    }
    let problems = &mut report.problems;
    for (source, key, stamp) in &sources {
        let mut drawn: Vec<Entity> = key.iter().copied().collect();
        drawn.extend(copies.iter().filter(|(_, of, ..)| of == source).map(|(_, _, view, _)| *view));
        drawn.sort();
        let mut wanted = sights.drawers(stamp.as_ref());
        wanted.sort();
        if drawn != wanted {
            problems.push(format!(
                "{kind} {source:?} (room {:?}) is drawn for the views {drawn:?}, and the views that draw its room are {wanted:?}",
                stamp.map(|stamp| stamp.0)
            ));
        }
    }
    for (copy, of, ..) in &copies {
        if !sources.iter().any(|(source, ..)| source == of) {
            problems.push(format!("{kind} copy {copy:?} has no source: its source {of:?} is gone"));
        }
    }
    // Each entity drawn for a view that frames its room has a sight.
    let drawn = sources
        .iter()
        .filter_map(|(entity, key, stamp)| key.map(|key| (*entity, key, *stamp)))
        .chain(copies.iter().map(|(entity, _, key, stamp)| (*entity, *key, *stamp)));
    for (entity, view, stamp) in drawn {
        let frames = stamp.is_none_or(|stamp| sights.room_of(view) == Some(stamp.0));
        if frames && sights.sight_for(Some(&PresentedForView(view)), stamp.as_ref()).is_none() {
            problems.push(format!(
                "{kind} {entity:?} is drawn for the view {view:?}, which frames its room, and that view has no sight to place it against"
            ));
        }
    }
    report
}

#[cfg(test)]
pub(crate) mod testing {
    //! A world with local views and their cameras, to test a drawing in one
    //! view and in a split with the same code.

    use super::*;
    use bevy::ecs::system::RunSystemOnce;

    /// A world of `views` side by side, each `viewport` pixels, its camera at
    /// `x` and framing `room`.
    pub(crate) struct Views {
        pub(crate) world: World,
        pub(crate) views: Vec<Entity>,
    }

    impl Views {
        pub(crate) fn new(layout: &[(f32, Option<LiveRoomInstance>)], viewport: Vec2) -> Views {
            let mut world = World::new();
            world.init_resource::<ViewSights>();
            let mut views = Vec::new();
            for (index, (x, room)) in layout.iter().enumerate() {
                let view = world
                    .spawn((LocalView, LocalViewId(index as u8), CameraViewport { px: viewport, ..Default::default() }))
                    .id();
                if let Some(room) = room {
                    world.entity_mut(view).insert(ResolvedCameraSnapshot(Some(
                        ambition_sim_view::camera_snapshot::ResolvedCameraFrame {
                            snapshot: Default::default(),
                            follow_world: Default::default(),
                            room: *room,
                        },
                    )));
                }
                world.spawn((MainCamera, PresentsView(view), Transform::from_xyz(*x, 0.0, 0.0)));
                views.push(view);
            }
            let mut fixture = Views { world, views };
            fixture.publish();
            fixture
        }

        pub(crate) fn publish(&mut self) {
            self.world.run_system_once(publish_view_sights).expect("the sights read only the fixture's views and cameras");
        }

        /// Publish, then mirror `M` twice: a copy spawned in the first run
        /// is seen by the second.
        pub(crate) fn mirror<M: FollowsEachView>(&mut self) {
            self.publish();
            for _ in 0..2 {
                self.world.run_system_once(mirror_for_each_view::<M>).expect("the mirror reads only the fixture's entities");
            }
        }

        /// The views each `M` is drawn for, sorted, sources and copies.
        pub(crate) fn drawn_for<M: Component>(&mut self) -> Vec<Entity> {
            let mut drawn: Vec<Entity> = self
                .world
                .query_filtered::<&PresentedForView, With<M>>()
                .iter(&self.world)
                .map(|key| key.0)
                .collect();
            drawn.sort();
            drawn
        }

        /// The problems of `M` alone, as [`view_follower_problems`] finds them.
        pub(crate) fn problems<M: FollowsEachView>(&mut self) -> Vec<String> {
            report_of::<M>(&mut self.world).problems
        }
    }
}

#[cfg(test)]
mod tests {
    use super::testing::Views;
    use super::*;

    #[derive(Component, Clone, Debug, PartialEq)]
    struct Glow(u32);

    #[derive(Component, Clone, Debug, PartialEq)]
    struct Note(&'static str);

    impl FollowsEachView for Glow {
        type Sources = ();
        fn copies(builder: &mut EntityClonerBuilder<'_, OptIn>) {
            builder.allow::<Note>();
        }
    }

    const VIEWPORT: Vec2 = Vec2::new(800.0, 400.0);

    /// One view: the source is keyed to it and nothing is copied. Two views:
    /// one copy for the second view, with the components the kind names. The
    /// second view goes: its copy goes.
    #[test]
    fn a_source_is_drawn_once_for_each_view_and_one_view_copies_nothing() {
        let mut fixture = Views::new(&[(0.0, None)], VIEWPORT);
        let source = fixture.world.spawn((Glow(7), Note("kept"), Name::new("not copied"))).id();
        fixture.mirror::<Glow>();
        assert_eq!(fixture.drawn_for::<Glow>(), vec![fixture.views[0]], "one view draws the source itself");
        assert_eq!(fixture.world.query::<&Glow>().iter(&fixture.world).count(), 1, "and nothing is copied");
        assert!(fixture.problems::<Glow>().is_empty());

        let second = fixture.world.spawn((LocalView, LocalViewId(1), CameraViewport { px: VIEWPORT, ..Default::default() })).id();
        fixture.mirror::<Glow>();
        assert_eq!(fixture.problems::<Glow>().len(), 1, "a view with no camera cannot place its copy: {:?}", fixture.problems::<Glow>());
        fixture.world.spawn((MainCamera, PresentsView(second), Transform::default()));
        fixture.mirror::<Glow>();
        let mut both = vec![fixture.views[0], second];
        both.sort();
        assert_eq!(fixture.drawn_for::<Glow>(), both);
        let (copy, glow, note, named) = fixture
            .world
            .query_filtered::<(Entity, &Glow, Option<&Note>, Has<Name>), With<ViewCopy>>()
            .single(&fixture.world)
            .map(|(entity, glow, note, named)| (entity, glow.clone(), note.cloned(), named))
            .unwrap();
        assert_eq!((glow, note, named), (Glow(7), Some(Note("kept")), false), "the copy takes what the kind names, and no more");
        assert_eq!(fixture.world.get::<ViewCopy>(copy), Some(&ViewCopy { source }));
        assert_eq!(fixture.world.get::<Visibility>(copy), Some(&Visibility::Hidden), "hidden until its view places it");
        assert!(fixture.problems::<Glow>().is_empty());

        fixture.world.entity_mut(second).despawn();
        fixture.mirror::<Glow>();
        assert_eq!(fixture.drawn_for::<Glow>(), vec![fixture.views[0]], "a view that goes takes its copy");
        assert!(fixture.problems::<Glow>().is_empty());
    }

    /// A drawing of a room is drawn by the views that frame that room. The
    /// control is a drawing of no room, which both views draw.
    #[test]
    fn a_room_is_drawn_by_the_views_that_frame_it() {
        let east = LiveRoomInstance::ACTIVATION;
        let west = east.next();
        let mut fixture = Views::new(&[(0.0, Some(east)), (500.0, Some(west))], VIEWPORT);
        let in_west = fixture.world.spawn((Glow(1), InRoomInstance(west))).id();
        let anywhere = fixture.world.spawn(Glow(2)).id();
        fixture.mirror::<Glow>();
        assert_eq!(fixture.world.get::<PresentedForView>(in_west), Some(&PresentedForView(fixture.views[1])));
        assert_eq!(fixture.world.get::<PresentedForView>(anywhere), Some(&PresentedForView(fixture.views[0])));
        let copies: Vec<_> = fixture
            .world
            .query::<(&ViewCopy, &PresentedForView, Option<&InRoomInstance>)>()
            .iter(&fixture.world)
            .map(|(of, key, stamp)| (of.source, key.0, stamp.copied()))
            .collect();
        assert_eq!(copies, vec![(anywhere, fixture.views[1], None)], "only the drawing of no room is copied");
        assert!(fixture.problems::<Glow>().is_empty());

        // The control of the check: a missing copy is a problem.
        let copy = fixture.world.query_filtered::<Entity, With<ViewCopy>>().single(&fixture.world).unwrap();
        fixture.world.entity_mut(copy).despawn();
        assert_eq!(fixture.problems::<Glow>().len(), 1, "{:?}", fixture.problems::<Glow>());
    }

    /// A view's sight is its own camera and its own rectangle, and an entity
    /// keyed to a view is placed against that view's sight only while the view
    /// frames the entity's room.
    #[test]
    fn a_drawing_is_placed_against_the_sight_of_its_own_view() {
        let east = LiveRoomInstance::ACTIVATION;
        let west = east.next();
        let fixture = Views::new(&[(-100.0, Some(east)), (300.0, Some(west))], VIEWPORT);
        let sights = fixture.world.resource::<ViewSights>().clone();
        let [a, b] = [fixture.views[0], fixture.views[1]];
        assert_eq!(sights.of(a).map(|sight| sight.center.x), Some(-100.0));
        assert_eq!(sights.of(b).map(|sight| (sight.center.x, sight.size)), Some((300.0, VIEWPORT)));
        assert_eq!(sights.sight_for(Some(&PresentedForView(b)), Some(&InRoomInstance(west))).map(|sight| sight.view), Some(b));
        assert_eq!(sights.sight_for(Some(&PresentedForView(b)), Some(&InRoomInstance(east))), None, "a view does not place another room's drawing");
        assert_eq!(sights.sight_for(None, None), None, "a drawing that names no view of two is placed by neither");
        let rolled = ViewSight { view: a, center: Vec2::ZERO, size: Vec2::new(4.0, 2.0), roll: std::f32::consts::FRAC_PI_2 };
        assert!((rolled.bounds().size() - Vec2::new(2.0, 4.0)).length() < 1e-4, "a quarter roll turns the bounds");
    }
}
