//! Gravity-zone visuals (visible build only, registered by the presentation
//! rendering plugin). These show a gravity mechanic, not a portal, so they
//! must not depend on portal mechanics.

use bevy::prelude::*;

use ambition_platformer2d_core::RoomGeometry;
use ambition_platformer2d_core::{self as ae};
use ambition_platformer2d_shared_tangle::gravity::GravityZone;
use ambition_platformer2d_shared_tangle::lifecycle::{
    ActiveSessionScope, LiveRoomInstance, SessionScopeId, SessionSpawnScope, SpawnSessionScopedExt,
};

use super::retained_entities::RetainedEntities;
use super::planar_mesh::{install_planar_material, PlanarUnitQuad, PreparedPlanarMesh};
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;
use bevy::sprite_render::{AlphaMode2d, Material2d};

/// Marks the visual for a [`GravityZone`].
#[derive(Component)]
#[require(crate::rendering::WorldSprite)]
pub struct GravityZoneVisual;

type ZoneDrawKey = (Entity, LiveRoomInstance, Option<SessionScopeId>);

#[derive(Asset, AsBindGroup, TypePath, Debug, Clone, PartialEq)]
pub(super) struct FieldMaterial {
    #[uniform(0)]
    ink: Vec4,
    #[uniform(1)]
    field: Vec4,
}

impl Material2d for FieldMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://ambition_render/rendering/gravity.wgsl".into()
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

#[cfg(feature = "card_view")]
impl super::card_view::CardMaterialSource for FieldMaterial {}

pub(super) fn install(app: &mut App) {
    if app.get_sub_app(bevy::render::RenderApp).is_none() || !app.world().contains_resource::<Assets<Mesh>>() {
        return;
    }
    ambition_sprite_fx::install_mesh_fragment_shader(app);
    bevy::asset::embedded_asset!(app, "gravity.wgsl");
    install_planar_material::<FieldMaterial>(app);
    #[cfg(feature = "card_view")]
    super::card_view::install_card_mesh_material::<FieldMaterial>(app);
    app.add_systems(Update, sync_gravity_zone_visual
        .run_if(a_zone_or_its_visual_stands)
        .run_if(super::session_presentation_is_ready)
        .after(super::actors::sync_visuals));
}

/// The hue of a zone that pulls along `dir`, by the axis it pulls along most:
/// up violet, down teal, left amber, right green. Each way its own, so two
/// side fields that pull against each other are told apart at a glance (Jon,
/// 2026-10-30: "left and right gravity don't have a different color, and
/// that would help"). (pure)
pub fn zone_hue(dir: ae::Vec2) -> Color {
    if dir.x.abs() > dir.y.abs() {
        if dir.x < 0.0 {
            Color::srgb(0.98, 0.66, 0.24) // left = amber
        } else {
            Color::srgb(0.46, 0.88, 0.36) // right = green
        }
    } else if dir.y < 0.0 {
        Color::srgb(0.62, 0.40, 0.95) // up = violet
    } else {
        Color::srgb(0.30, 0.80, 0.80) // down = teal
    }
}

/// Run condition of [`sync_gravity_zone_visual`]: a gravity zone stands, or
/// a visual of one remains to retire.
pub fn a_zone_or_its_visual_stands(
    zones: Query<(), With<GravityZone>>,
    visuals: Query<(), With<GravityZoneVisual>>,
) -> bool {
    !zones.is_empty() || !visuals.is_empty()
}

/// Draw each gravity zone as a translucent tinted region so the player can see
/// where gravity changes, in the hue of the way it pulls ([`zone_hue`]).
///
/// Keep the same drawables when a zone moves or changes size.
pub(super) fn sync_gravity_zone_visual(
    mut commands: Commands,
    // Each zone is drawn in its own live room, by that room's geometry.
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomOf<RoomGeometry>,
    active_session: Option<Res<ActiveSessionScope>>,
    mut visuals: Query<(&mut Transform, &PreparedPlanarMesh<FieldMaterial>), With<GravityZoneVisual>>,
    quad: Res<PlanarUnitQuad>,
    mut materials: ResMut<Assets<FieldMaterial>>,
    zones: Query<(Entity, &GravityZone)>,
    mut retained: Local<RetainedEntities<ZoneDrawKey>>,
) {
    let scope = SessionSpawnScope::for_optional_active_session(active_session.as_deref());
    retained.reconcile(&mut commands, |(zone, room, session)| {
        scope.is_some_and(|scope| scope.id() == *session)
            && zones.get(*zone).is_ok_and(|(_, zone)| zone.dir != ae::Vec2::ZERO)
            && rooms.room_of(*zone) == Some(*room)
            && rooms.in_room(*room).is_some()
    });
    let Some(session_scope) = scope else {
        return;
    };
    for (entity, zone) in &zones {
        // A zone whose live room cannot be told is not drawn.
        let Some((room, world)) = rooms.room_of(entity).and_then(|room| Some((room, rooms.in_room(room)?))) else {
            continue;
        };
        // A round well is a planet's: the planet is its picture.
        if zone.dir == ae::Vec2::ZERO {
            continue;
        }
        let center = (zone.aabb.min + zone.aabb.max) * 0.5;
        let size = zone.aabb.max - zone.aabb.min;
        let translation = ambition_platformer2d_core::config::world_to_bevy(&world.0, center, 7.5);
        let place = Transform::from_translation(translation).with_scale(Vec3::new(size.x, size.y, 1.0));
        let dir = zone.dir.normalize_or_zero();
        let field = FieldMaterial {
            ink: zone_hue(dir).to_linear().to_vec4(),
            field: Vec4::new(size.x, size.y, dir.x, dir.y),
        };
        let key = (entity, room, session_scope.id());
        if let Some((mut transform, mesh)) = retained.get(&key).and_then(|id| visuals.get_mut(*id).ok()) {
            transform.set_if_neq(place);
            if materials.get(&mesh.material) != Some(&field) {
                if let Some(mut material) = materials.get_mut(&mesh.material) {
                    *material = field;
                }
            }
        } else {
            let drawable = commands.spawn_session_scoped(
                session_scope.in_room(Some(room)),
                (GravityZoneVisual, super::RoomVisual, quad.prepare(materials.add(field)), place,
                    Visibility::Inherited, Name::new("Gravity zone visual")),
            ).id();
            retained.insert(key, drawable);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_platformer2d_shared_tangle::lifecycle::{
        insert_live_room_component, spawn_live_room, InRoomInstance, LiveRoomInstance,
    };

    /// Each gravity zone is drawn in its own live room (view half, cut V2h).
    /// Two live rooms of different sizes, a zone in each at one simulation
    /// position: each zone's visuals carry its room's stamp and that room's
    /// position. A zone whose room cannot be told is not drawn.
    #[test]
    fn each_gravity_zone_is_drawn_in_its_own_live_room() {
        let world_of = |size: ae::Vec2| ae::World::new("gravity room", size, ae::Vec2::new(40.0, 40.0), Vec::new());
        let (big, small) = (ae::Vec2::new(800.0, 600.0), ae::Vec2::new(400.0, 300.0));
        let mut app = App::new();
        app.init_resource::<Assets<Mesh>>().init_resource::<PlanarUnitQuad>().init_resource::<Assets<FieldMaterial>>();
        insert_live_room_component(app.world_mut(), RoomGeometry(world_of(big)));
        let second = LiveRoomInstance::ACTIVATION.next();
        spawn_live_room(app.world_mut(), second, RoomGeometry(world_of(small)));
        let zone = || GravityZone {
            aabb: ambition_platformer2d_core::Aabb::new(ae::Vec2::new(100.0, 200.0), ae::Vec2::new(20.0, 20.0)),
            dir: ae::Vec2::new(0.0, 1.0),
        };
        app.world_mut().spawn((zone(), InRoomInstance(LiveRoomInstance::ACTIVATION)));
        app.world_mut().spawn((zone(), InRoomInstance(second)));
        app.add_systems(Update, sync_gravity_zone_visual);
        app.update();

        let world = app.world_mut();
        let mut q = world.query_filtered::<(&Transform, Option<&InRoomInstance>), With<GravityZoneVisual>>();
        let mut drawn: Vec<(Option<u32>, (i32, i32))> = q
            .iter(world)
            .map(|(transform, stamp)| {
                (
                    stamp.map(|stamp| stamp.0.ordinal()),
                    (transform.translation.x as i32, transform.translation.y as i32),
                )
            })
            .collect();
        drawn.sort();
        let flipped = |size: ae::Vec2| ((100.0 - size.x * 0.5) as i32, (size.y * 0.5 - 200.0) as i32);
        assert_eq!(
            drawn,
            vec![(Some(LiveRoomInstance::ACTIVATION.ordinal()), flipped(big)), (Some(second.ordinal()), flipped(small))],
            "(room, position) of each zone visual: each must be placed by its zone's live room and stamped with it"
        );
    }

    /// Each of the four ways a zone pulls has its own hue.
    #[test]
    fn each_way_a_zone_pulls_has_its_own_hue() {
        let hues: Vec<[f32; 4]> = [(0.0, -1.0), (0.0, 1.0), (-1.0, 0.0), (1.0, 0.0)]
            .into_iter()
            .map(|(x, y)| zone_hue(ae::Vec2::new(x, y)).to_srgba().to_f32_array())
            .collect();
        for (i, a) in hues.iter().enumerate() {
            for b in &hues[i + 1..] {
                assert_ne!(a, b, "two ways a zone pulls share a hue");
            }
        }
    }

    /// Move a zone while its drawables remain in use.
    #[test]
    fn a_moving_zone_keeps_its_visuals() {
        let world = ae::World::new("gravity room", ae::Vec2::new(800.0, 600.0), ae::Vec2::new(40.0, 40.0), Vec::new());
        let mut app = App::new();
        app.init_resource::<Assets<Mesh>>().init_resource::<PlanarUnitQuad>().init_resource::<Assets<FieldMaterial>>();
        insert_live_room_component(app.world_mut(), RoomGeometry(world));
        let zone = app.world_mut().spawn((
            GravityZone {
                aabb: ambition_platformer2d_core::Aabb::new(ae::Vec2::new(100.0, 200.0), ae::Vec2::new(20.0, 20.0)),
                dir: ae::Vec2::new(0.0, -1.0),
            },
            InRoomInstance(LiveRoomInstance::ACTIVATION),
        )).id();
        app.add_systems(Update, sync_gravity_zone_visual);
        let visuals = |app: &mut App| {
            let world = app.world_mut();
            let mut q = world.query_filtered::<Entity, With<GravityZoneVisual>>();
            let mut found: Vec<Entity> = q.iter(world).collect();
            found.sort();
            found
        };
        app.update();
        let first = visuals(&mut app);
        let &[fill] = first.as_slice() else { panic!("a zone needs one field") };
        let old = app.world().get::<Transform>(fill).unwrap().translation;
        {
            let mut zone = app.world_mut().get_mut::<GravityZone>(zone).unwrap();
            zone.aabb.min.x += 16.0;
            zone.aabb.max.x += 16.0;
            zone.dir = ae::Vec2::X;
        }
        app.update();
        assert_eq!(visuals(&mut app), first);
        assert_eq!(app.world().get::<Transform>(fill).unwrap().translation, old + Vec3::X * 16.0);
        let draw = app.world().get::<PreparedPlanarMesh<FieldMaterial>>(fill).unwrap();
        let field = app.world().resource::<Assets<FieldMaterial>>().get(&draw.material).unwrap();
        assert_eq!(field.ink, zone_hue(ae::Vec2::X).to_linear().to_vec4());
        assert_eq!(field.field.zw(), Vec2::X);
        app.world_mut().get_mut::<GravityZone>(zone).unwrap().dir = ae::Vec2::ZERO;
        app.update();
        assert!(visuals(&mut app).is_empty(), "a round well has its own picture");
    }
}
