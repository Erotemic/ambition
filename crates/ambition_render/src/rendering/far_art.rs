//! In a wide room, art that no view can soon reach is hidden.
//!
//! A hidden source has no drawing product: no card mesh, no culling test and
//! nothing for the renderer to extract. The railway belt is 57,344 px of one
//! room, and a view shows about 640 of them.
//!
//! The rule is over [`InheritedVisibility`], after the propagation, so it does
//! not touch the `Visibility` that the owner of the art writes. Art that
//! comes back is marked for the next propagation, which gives it its owner's
//! answer; the margin is much wider than the travel of one frame.

use bevy::camera::primitives::Aabb;
use bevy::camera::visibility::VisibilitySystems;
use bevy::ecs::entity::EntityHashSet;
use bevy::ecs::query::QueryFilter;
use bevy::prelude::*;

use ambition_platformer2d_core::RoomGeometry;
use ambition_platformer2d_shared_tangle::camera_layers::MainCamera;
use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance, LiveRoomOf};
use ambition_sim_view::PresentsView;

use super::camera::PresentedViewFrames;
use super::parallax::ParallaxLayerVisual;
use super::spatial_scenery::{SceneryBatch, SpatialSceneryCard};

/// A room of ordinary length shows all of its art.
const WIDE_ROOM: f32 = 7680.0;
/// How far past the edge of a view the art is ready. The fastest traveler, a
/// ship at 6,000 px/s, crosses it in half a second.
const REACH: f32 = 3000.0;
/// All of the art is judged again when a view has moved this far.
const STEP: f32 = 400.0;
/// The least distance of the eye from the play plane. A view shows more of
/// what stands behind the plane, in proportion.
const EYE: f32 = 900.0;

#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct FarArtSet;

pub(crate) fn install(app: &mut App) {
    app.init_resource::<PresentedViewFrames>().init_resource::<WideRoomReach>().add_systems(
        PostUpdate,
        hide_art_no_view_reaches
            .in_set(FarArtSet)
            .after(VisibilitySystems::VisibilityPropagate)
            .after(TransformSystems::Propagate)
            .before(VisibilitySystems::CheckVisibility),
    );
}

/// Art that has a place of its own in a room. A parent is not judged: its
/// children can stand far from it.
#[derive(QueryFilter)]
struct PlacedArt {
    placed: With<InRoomInstance>,
    leaf: Without<Children>,
    fixed: Without<ParallaxLayerVisual>,
    #[cfg(feature = "card_view")]
    source: Without<super::card_view::CardScope>,
}

/// What a view of one room reaches: its middle, and half of its width.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Reach {
    room: LiveRoomInstance,
    x: f32,
    half: f32,
}

impl Reach {
    fn holds(&self, left: f32, right: f32, behind: f32) -> bool {
        let half = self.half * (1.0 + behind.max(0.0) / EYE);
        left <= self.x + half && right >= self.x - half
    }
}

/// What the views of each wide room reach. An ordinary room has no entry, and
/// there is none while a portal can show any part of a room.
#[derive(Resource, Default)]
pub(crate) struct WideRoomReach(Vec<Reach>);

impl WideRoomReach {
    #[cfg(test)]
    pub(crate) fn around(room: LiveRoomInstance, x: f32, half: f32) -> Self {
        Self(vec![Reach { room, x, half }])
    }

    /// Whether a view can soon show what is at `x` (render axis) in `room`.
    pub(crate) fn holds(&self, room: LiveRoomInstance, x: f32) -> bool {
        let mut views = self.0.iter().filter(|reach| reach.room == room).peekable();
        views.peek().is_none() || views.any(|reach| reach.holds(x, x, 0.0))
    }
}

#[derive(Default)]
struct Judged {
    hidden: EntityHashSet,
    asked: Vec<Entity>,
}

#[allow(clippy::type_complexity)]
fn hide_art_no_view_reaches(
    frames: Res<PresentedViewFrames>,
    cameras: Query<(&Camera, Option<&PresentsView>), With<MainCamera>>,
    rooms: LiveRoomOf<RoomGeometry>,
    // A portal shows another part of its room.
    #[cfg(feature = "portal_render")] portals: Query<(), With<ambition_portal2d_presentation::PlacedPortal>>,
    mut art: ParamSet<(
        Query<
            (&InRoomInstance, &GlobalTransform, Option<&Aabb>, Option<&SpatialSceneryCard>, Option<&SceneryBatch>, &mut Visibility, &mut InheritedVisibility),
            PlacedArt,
        >,
        Query<Entity, (PlacedArt, Or<(Changed<GlobalTransform>, Changed<InheritedVisibility>, Changed<Aabb>)>)>,
        Query<&mut Visibility>,
    )>,
    parents: Query<Entity, (With<InRoomInstance>, Added<Children>)>,
    cards: Query<&SpatialSceneryCard>,
    all: Query<Entity, PlacedArt>,
    mut judged: Local<Judged>,
    mut reached: ResMut<WideRoomReach>,
) {
    #[cfg(feature = "portal_render")]
    let sees_afar = !portals.is_empty();
    #[cfg(not(feature = "portal_render"))]
    let sees_afar = false;
    let mut reaches: Vec<Reach> = Vec::new();
    if !sees_afar {
        for (view, frame) in frames.iter() {
            if rooms.in_room(frame.room).is_none_or(|room| room.0.size.x <= WIDE_ROOM) {
                continue;
            }
            let width = cameras
                .iter()
                .filter(|(_, link)| link.is_none_or(|link| link.0 == view))
                .filter_map(|(camera, _)| camera.logical_viewport_size())
                .map(|size| size.x)
                .fold(1280.0, f32::max);
            reaches.push(Reach { room: frame.room, x: frame.plane_center.x, half: width * 0.5 * frame.orthographic_scale + REACH });
        }
    }
    if reaches.is_empty() && judged.hidden.is_empty() && reached.0.is_empty() {
        return;
    }
    let steady = reaches.len() == reached.0.len()
        && reaches.iter().zip(&reached.0).all(|(now, was)| {
            now.room == was.room && (now.x - was.x).abs() < STEP && (now.half - was.half).abs() < STEP
        });
    if !steady {
        reached.0 = reaches;
    }
    let reaches = &reached.0;
    let Judged { hidden, asked } = &mut *judged;
    asked.clear();
    // Hidden art that is not judged any more, for example because it now has
    // a child, goes back to its owner's answer.
    asked.extend(parents.iter().filter(|entity| hidden.contains(entity)));
    if !steady {
        asked.extend(hidden.iter().filter(|entity| !all.contains(**entity)));
    }
    for entity in asked.drain(..) {
        hidden.remove(&entity);
        if let Ok(mut own) = art.p2().get_mut(entity) {
            own.set_changed();
        }
    }
    if steady {
        asked.extend(art.p1().iter());
    } else {
        asked.extend(all.iter());
    }
    let mut art = art.p0();
    for &entity in asked.iter() {
        let Ok((room, place, bounds, card, batch, mut own, mut inherited)) = art.get_mut(entity) else {
            continue;
        };
        let near = || {
            let mut views = reaches.iter().filter(|reach| reach.room == room.0).peekable();
            if views.peek().is_none() {
                // An ordinary room, or one that no view is framed in yet.
                return true;
            }
            let (left, right, behind) = match (card, batch) {
                (Some(card), None) => card_span(card),
                (Some(card), Some(batch)) => batch.0.iter().filter_map(|member| cards.get(*member).ok()).map(card_span)
                    .fold(card_span(card), |a, b| (a.0.min(b.0), a.1.max(b.1), a.2.max(b.2))),
                (None, _) => {
                    // What has no bounds yet is not judged.
                    let Some(bounds) = bounds else { return true };
                    let middle = place.transform_point(bounds.center.into());
                    let half = place.affine().matrix3.abs() * bounds.half_extents;
                    (middle.x - half.x, middle.x + half.x, 0.0)
                }
            };
            views.any(|reach| reach.holds(left, right, behind))
        };
        if near() {
            if hidden.remove(&entity) {
                // The next propagation gives it its owner's answer.
                own.set_changed();
            }
        } else if inherited.get() {
            *inherited = InheritedVisibility::HIDDEN;
            hidden.insert(entity);
        }
    }
}

/// The left and right ends of a card on the play plane's axis, and how far
/// behind the plane it stands.
fn card_span(card: &SpatialSceneryCard) -> (f32, f32, f32) {
    let (a, b) = (card.render_point(0.0, 0.5), card.render_point(1.0, 0.5));
    (a.x.min(b.x), a.x.max(b.x), (-a.z).max(-b.z))
}

#[cfg(test)]
mod tests {
    use super::super::camera::PresentedViewFrame;
    use super::*;
    use ambition_platformer2d_core as ae;
    use ambition_platformer2d_shared_tangle::lifecycle::RoomInstanceRoot;

    const ROOM: LiveRoomInstance = LiveRoomInstance::ACTIVATION;

    fn a_room(width: f32) -> App {
        let mut app = App::new();
        app.add_plugins((bevy::asset::AssetPlugin::default(), bevy::mesh::MeshPlugin, bevy::transform::TransformPlugin, bevy::camera::visibility::VisibilityPlugin));
        install(&mut app);
        let world = ae::World::new("a room", ae::Vec2::new(width, 1000.0), ae::Vec2::ZERO, Vec::new());
        app.world_mut().spawn((RoomInstanceRoot, ROOM, RoomGeometry(world)));
        look(&mut app, 0.0);
        app
    }

    fn look(app: &mut App, x: f32) {
        let frame = PresentedViewFrame { room: ROOM, plane_center: Vec2::new(x, 0.0), roll_radians: 0.0, orthographic_scale: 1.0 };
        app.insert_resource(PresentedViewFrames::of_views(vec![(Entity::PLACEHOLDER, frame)]));
        // One frame to judge, and one to propagate what came back.
        app.update();
        app.update();
    }

    fn art(app: &mut App, x: f32, visibility: Visibility) -> Entity {
        let bounds = Aabb::from_min_max(Vec3::splat(-10.0), Vec3::splat(10.0));
        app.world_mut().spawn((InRoomInstance(ROOM), Transform::from_xyz(x, 0.0, 0.0), visibility, bounds)).id()
    }

    fn shown(app: &App, entity: Entity) -> bool {
        app.world().get::<InheritedVisibility>(entity).unwrap().get()
    }

    #[test]
    fn far_art_of_a_wide_room_is_hidden_until_a_view_comes_near() {
        let mut app = a_room(50_000.0);
        let (near, far) = (art(&mut app, 200.0, Visibility::Inherited), art(&mut app, 20_000.0, Visibility::Inherited));
        let off = art(&mut app, 20_000.0, Visibility::Hidden);
        app.update();
        assert!(shown(&app, near) && !shown(&app, far));
        look(&mut app, 19_000.0);
        assert!(!shown(&app, near) && shown(&app, far));
        assert!(!shown(&app, off), "what its owner hides stays hidden");
        assert_eq!(app.world().get::<Visibility>(near), Some(&Visibility::Inherited), "the owner's word is not touched");
    }

    #[test]
    fn art_that_its_owner_shows_far_away_stays_hidden_and_moves_into_view() {
        let mut app = a_room(50_000.0);
        let far = art(&mut app, 20_000.0, Visibility::Hidden);
        app.update();
        *app.world_mut().get_mut::<Visibility>(far).unwrap() = Visibility::Visible;
        app.update();
        assert!(!shown(&app, far));
        app.world_mut().get_mut::<Transform>(far).unwrap().translation.x = 100.0;
        app.update();
        app.update();
        assert!(shown(&app, far));
    }

    #[test]
    fn a_room_of_ordinary_length_shows_all_of_its_art() {
        let mut app = a_room(5_000.0);
        let far = art(&mut app, 4_900.0, Visibility::Inherited);
        app.update();
        assert!(shown(&app, far));
    }

    #[test]
    fn a_parent_is_not_judged_for_a_child_that_stands_near() {
        let mut app = a_room(50_000.0);
        let parent = art(&mut app, 20_000.0, Visibility::Inherited);
        let child = art(&mut app, -19_900.0, Visibility::Inherited);
        app.world_mut().entity_mut(parent).add_child(child);
        app.update();
        assert!(shown(&app, parent) && shown(&app, child));
    }
}
