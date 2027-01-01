//! A mask that darkens the world below the UI.
//!
//! Each view can have a room mask and local masks for look zones. Room
//! lamps, player lights, and glowing actors can supply these pools. Actor
//! halos and painted lamp glow have their own appearance.
//! A room can set the radius of the reveal without a player light.
//! If unset, the radius decreases as room darkness increases.
//!
//! Potato uses only ambient darkness, with a cap for readability. Low and
//! Medium use one player light. High and Ultra also use the room's lights.
//! The GPU evaluates the mask per pixel. Android uses a filtered CPU texture.

use bevy::platform::collections::HashMap;

use bevy::asset::RenderAssetUsages;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::reflect::TypePath;
use bevy::render::render_resource::{AsBindGroup, Extent3d, TextureDimension, TextureFormat};
use bevy::shader::ShaderRef;
use bevy::sprite_render::{AlphaMode2d, Material2d};

use ambition_characters::control::DrivingParticipant;
use ambition_persistence::settings::{DarknessQuality, ResolvedVisualQuality};
use ambition_platformer2d_core::config::world_to_bevy;
use ambition_platformer2d_shared_tangle::gameplay_presentation::{CastsLight, LightBeam, PlayerLight};
use ambition_platformer2d_shared_tangle::lifecycle::{LiveRoomInstance, LiveRooms};
use ambition_platformer2d_world::rooms::{LiveRoomSpecs, RoomSpec};
use ambition_sim_view::presented_pose::draw_pos;
use ambition_sim_view::{BodyPoseView, PresentedForView, PresentedPose, ResolvedViewSubject};

use super::camera::coverage::GameplayOutputs;
use super::daylight::DAYLIGHT_VEIL_Z;
use super::lamps::{cast_lamp, pack, room_lamps, Lamp, LampsPlugin, LampsUniform};
use super::planar_mesh::{install_planar_material, PreparedPlanarMesh};
use super::view_isolation::lighting_layers;

/// Over the daylight veil, under the UI.
pub const DARKNESS_VEIL_Z: f32 = DAYLIGHT_VEIL_Z + 0.5;
/// Far past any view, as the daylight veil.
const FAR: f32 = 20_000.0;
/// The inner part of the light's radius. Keep this equal to MASK_CORE in WGSL.
const MASK_CORE: f32 = 0.20;
/// The cheapest tier is never more than half dark.
const FLAT_CAP: f32 = 0.5;
/// The darkness when a room names no `ambient`.
const DEFAULT_AMBIENT: Color = Color::srgb(0.02, 0.02, 0.06);
/// The light map's texels over the view.
pub const MAP_TEXELS: UVec2 = UVec2::new(160, 90);
/// How much more than the view the light map covers, so the camera's own
/// motion inside a frame shows no edge.
const MAP_MARGIN: f32 = 1.25;
#[derive(Component)]
#[require(crate::rendering::WorldSprite)]
pub struct DarknessVeil;

/// The room's ambient color (sRGB), darkness, and lights.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone, PartialEq)]
pub struct DarknessMaterial {
    #[uniform(0)]
    pub veil: Vec4,
    #[uniform(1)]
    pub lamps: LampsUniform,
    /// The two corners in render coordinates. Zero covers the full view.
    #[uniform(2)]
    pub zone: Vec4,
}

impl Material2d for DarknessMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://ambition_render/rendering/darkness.wgsl".into()
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

/// The geometry shared by the shader light maps.
#[derive(Resource)]
struct DarknessMesh(Handle<Mesh>);

/// Installs the per-pixel veil's material. Android draws the light map on the CPU.
pub struct DarknessPlugin;

impl Plugin for DarknessPlugin {
    fn build(&self, app: &mut App) {
        if app.get_sub_app(bevy::render::RenderApp).is_none() || cfg!(target_os = "android") {
            return;
        }
        ambition_sprite_fx::install_mesh_fragment_shader(app);
        bevy::asset::embedded_asset!(app, "darkness.wgsl");
        if !app.is_plugin_added::<LampsPlugin>() {
            app.add_plugins(LampsPlugin);
        }
        install_planar_material::<DarknessMaterial>(app);
        let world = app.world_mut();
        if let Some(mut meshes) = world.get_resource_mut::<Assets<Mesh>>() {
            let mesh = meshes.add(Rectangle::new(2.0 * FAR, 2.0 * FAR));
            world.insert_resource(DarknessMesh(mesh));
        }
    }
}

/// How much of the darkness the lamp takes away at `p`.
fn lamp_light(lamp: &Lamp, p: Vec2) -> f32 {
    let r = p.distance(lamp.at) / lamp.radius.max(1.0);
    let t = ((r - MASK_CORE) / (1.0 - MASK_CORE)).clamp(0.0, 1.0);
    lamp.intensity.clamp(0.0, 1.0) * (1.0 - t * t * (3.0 - 2.0 * t)) * lamp.beam_part(p)
}

fn light_map(texels: UVec2, bounds: Rect, ambient: Vec4, lamps: &[Lamp], zone: Option<Rect>) -> Vec<u8> {
    let mut darkness = vec![1.0f32; (texels.x * texels.y) as usize];
    let texel = bounds.size() / texels.as_vec2();
    let top_left = Vec2::new(bounds.min.x, bounds.max.y);
    let span = |low: f32, high: f32, n: u32| -> (u32, u32) {
        (low.floor().clamp(0.0, n as f32) as u32, high.ceil().clamp(0.0, n as f32) as u32)
    };
    for lamp in lamps.iter().filter(|lamp| lamp.intensity > 0.0) {
        let r = lamp.radius.max(1.0);
        let (x0, x1) = span((lamp.at.x - r - top_left.x) / texel.x, (lamp.at.x + r - top_left.x) / texel.x, texels.x);
        let (y0, y1) = span((top_left.y - lamp.at.y - r) / texel.y, (top_left.y - lamp.at.y + r) / texel.y, texels.y);
        for y in y0..y1 {
            for x in x0..x1 {
                let p = Vec2::new(top_left.x + (x as f32 + 0.5) * texel.x, top_left.y - (y as f32 + 0.5) * texel.y);
                darkness[(y * texels.x + x) as usize] *= 1.0 - lamp_light(lamp, p);
            }
        }
    }
    if let Some(zone) = zone {
        for (i, darkness) in darkness.iter_mut().enumerate() {
            let x = i as u32 % texels.x;
            let y = i as u32 / texels.x;
            let p = top_left + Vec2::new(x as f32 + 0.5, -(y as f32 + 0.5)) * texel;
            let distance = p.distance(p.clamp(zone.min, zone.max));
            let t = (distance / FADE).min(1.0);
            *darkness *= 1.0 - t * t * (3.0 - 2.0 * t);
        }
    }
    let [r, g, b] = ambient.truncate().to_array().map(|channel| (channel * 255.0).round() as u8);
    let alpha: [u8; 256] = std::array::from_fn(|i| (veil_alpha(ambient.w * i as f32 / 255.0) * 255.0).round() as u8);
    darkness.into_iter().flat_map(|dark| [r, g, b, alpha[(dark * 255.0).round() as usize]]).collect()
}

fn light_map_image() -> Image {
    let mut image = Image::new(
        Extent3d { width: MAP_TEXELS.x, height: MAP_TEXELS.y, depth_or_array_layers: 1 },
        TextureDimension::D2,
        vec![255; (MAP_TEXELS.x * MAP_TEXELS.y * 4) as usize],
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD | RenderAssetUsages::MAIN_WORLD,
    );
    image.sampler = bevy::image::ImageSampler::linear();
    image
}

/// Fade outside the zone so the path inside stays dark up to its entrance.
/// Use the same distance in darkness.wgsl.
const FADE: f32 = 64.0;

fn room_tint(spec: &RoomSpec, preview: Option<&super::lamps::RoomVisualPreview>) -> Color {
    let draft = preview.filter(|p| p.room == spec.id);
    let profile = &spec.metadata.visual_profile;
    let pct = draft.and_then(|p| p.darkness).or(profile.darkness_pct).unwrap_or(0);
    let ambient = profile
        .ambient
        .as_deref()
        .and_then(|hex| Srgba::hex(hex).ok())
        .map(Color::from)
        .unwrap_or(DEFAULT_AMBIENT);
    let ambient = draft.and_then(|p| p.ambient).unwrap_or(ambient);
    ambient.with_alpha(f32::from(pct) / 100.0)
}

/// The veil's alpha that makes the room look `perceived` dark. The veil is
/// blended in linear light, where an alpha of 0.7 takes a bright stone only
/// about 40% darker to the eye; the authored percent is what the eye sees.
fn veil_alpha(perceived: f32) -> f32 {
    1.0 - (1.0 - perceived.clamp(0.0, 1.0)).powf(2.2)
}

#[derive(PartialEq)]
struct MapSample {
    room: LiveRoomInstance,
    bounds: Option<Rect>,
    zone: Option<Rect>,
    ambient: Vec4,
    lamps: Vec<Lamp>,
}

enum ViewLightMap {
    Texture(Handle<Image>),
    Shader(Handle<DarknessMaterial>),
}

pub(crate) struct DarknessForView {
    root: Entity,
    veil: Entity,
    map: ViewLightMap,
    drawn: Option<MapSample>,
}

#[derive(SystemParam)]
pub struct DarknessAssets<'w> {
    images: ResMut<'w, Assets<Image>>,
    mesh: Option<Res<'w, DarknessMesh>>,
    materials: Option<ResMut<'w, Assets<DarknessMaterial>>>,
}

impl DarknessAssets<'_> {
    fn spawn(&mut self, commands: &mut Commands, view: Entity, bounds: Rect) -> DarknessForView {
        let root = commands.spawn((PresentedForView(view), Transform::default(), Visibility::Inherited, Name::new("View darkness"))).id();
        let mut veil = commands.spawn((
            DarknessVeil, ChildOf(root), lighting_layers(), veil_transform(bounds), Name::new("Darkness veil"),
        ));
        let map = if let (Some(mesh), Some(materials)) = (self.mesh.as_deref(), self.materials.as_deref_mut()) {
            let material = materials.add(DarknessMaterial { veil: Vec4::ZERO, lamps: LampsUniform::default(), zone: Vec4::ZERO });
            veil.insert(PreparedPlanarMesh { mesh: mesh.0.clone(), material: material.clone() });
            ViewLightMap::Shader(material)
        } else {
            let image = self.images.add(light_map_image());
            veil.insert(Sprite { image: image.clone(), custom_size: Some(bounds.size()), ..Default::default() });
            ViewLightMap::Texture(image)
        };
        DarknessForView { root, veil: veil.id(), map, drawn: None }
    }

    fn draw_map(&mut self, map: &ViewLightMap, sample: &MapSample, bounds: Rect) {
        match map {
            ViewLightMap::Texture(handle) => {
                if let Some(mut image) = self.images.get_mut(handle) {
                    image.data = Some(light_map(MAP_TEXELS, bounds, sample.ambient, &sample.lamps, sample.zone));
                }
            }
            ViewLightMap::Shader(handle) => {
                if let Some(mut material) = self.materials.as_deref_mut().and_then(|materials| materials.get_mut(handle)) {
                    material.veil = sample.ambient;
                    material.zone = sample.zone.map_or(Vec4::ZERO, |rect| {
                        Vec4::new(rect.min.x, rect.min.y, rect.max.x, rect.max.y)
                    });
                    material.lamps = pack(&sample.lamps, bounds.center(), bounds.size());
                }
            }
        }
    }
}

fn veil_transform(bounds: Rect) -> Transform {
    Transform::from_translation(bounds.center().extend(DARKNESS_VEIL_Z))
}

type VeilPictures<'w, 's> = Query<'w, 's,
    (&'static mut Transform, Option<&'static mut Sprite>),
    (With<DarknessVeil>, Without<Camera2d>),
>;

pub(super) type LightCarriers<'w, 's> = Query<
    'w,
    's,
    (Entity, &'static BodyPoseView, Option<&'static PresentedPose>),
    With<DrivingParticipant>,
>;

/// Where the bodies that the players drive are drawn in `room`: a carried
/// light is there. Bevy space.
pub(super) fn carried_at<'a>(
    players: &'a LightCarriers, live: &'a LiveRooms, room: LiveRoomInstance, world: &'a ambition_platformer2d_core::World,
) -> impl Iterator<Item = (Entity, Vec2)> + 'a {
    players.iter()
        .filter(move |(entity, _, _)| live.of(*entity) == Some(room))
        .map(move |(entity, pose, presented)| (entity, world_to_bevy(world, draw_pos(pose, presented), 0.0).truncate()))
}

fn view_player_position(
    players: impl Iterator<Item = (Entity, Vec2)>,
    subject: Option<Entity>,
    center: Vec2,
) -> Option<Vec2> {
    players
        .min_by(|(a, left), (b, right)| {
            (subject == Some(*b)).cmp(&(subject == Some(*a)))
                .then_with(|| left.distance_squared(center).total_cmp(&right.distance_squared(center)))
                .then(a.cmp(b))
        })
        .map(|(_, at)| at)
}

/// Draw each view's room darkness across its gameplay outputs.
#[allow(clippy::too_many_arguments)]
pub(crate) fn darken_the_room(
    preview: Option<Res<super::lamps::RoomVisualPreview>>,
    mut commands: Commands,
    quality: Option<Res<ResolvedVisualQuality>>,
    rooms: Option<LiveRoomSpecs>,
    outputs: GameplayOutputs,
    views: Query<&ResolvedViewSubject>,
    roots: Query<(), With<PresentedForView>>,
    live: LiveRooms,
    players: LightCarriers,
    casters: Query<(Entity, &GlobalTransform, &CastsLight, Option<&LightBeam>, &InheritedVisibility)>,
    player_light: Option<Res<PlayerLight>>,
    mut pictures: VeilPictures,
    mut assets: DarknessAssets,
    mut retained: Local<HashMap<(Entity, Option<usize>), DarknessForView>>,
) {
    let mut dark = std::collections::BTreeMap::new();
    if let Some(rooms) = rooms.as_ref() {
        for (view, (frame, bounds)) in outputs.view_bounds() {
            let Some(definition) = rooms.definition_in(frame.room) else { continue };
            let spec = rooms.rooms().spec(definition);
            let tint = room_tint(spec, preview.as_deref());
            if tint.alpha() > 0.0 {
                dark.insert((view, None), (frame, bounds, spec, tint, None));
            }
            for (index, zone) in spec.look_zones.iter().enumerate() {
                if zone.darkness_pct == 0 { continue; }
                let a = world_to_bevy(&spec.world, zone.aabb.min.into(), 0.0).truncate();
                let b = world_to_bevy(&spec.world, zone.aabb.max.into(), 0.0).truncate();
                let area = Rect::from_corners(a, b);
                if bounds.intersect(area.inflate(FADE)).is_empty() { continue; }
                let shade = tint.with_alpha(f32::from(zone.darkness_pct) / 100.0);
                dark.insert((view, Some(index)), (frame, bounds, spec, shade, Some(area)));
            }
        }
    }
    retained.retain(|view, slot| {
        let keep = dark.contains_key(view) && roots.contains(slot.root);
        if !keep {
            commands.entity(slot.root).try_despawn();
        }
        keep
    });
    let quality = quality.map_or(DarknessQuality::default(), |q| q.budget.glow.darkness);
    for (key @ (view, _), (frame, bounds, spec, tint, zone)) in dark {
        let bounds = Rect::from_center_size(bounds.center(), bounds.size() * MAP_MARGIN);
        let slot = retained.entry(key).or_insert_with(|| assets.spawn(&mut commands, view, bounds));
        let rgba = tint.to_srgba();
        let ambient = Vec4::new(rgba.red, rgba.green, rgba.blue,
            if quality == DarknessQuality::Flat { rgba.alpha.min(FLAT_CAP) } else { rgba.alpha });

        let player_light = player_light.as_deref().copied().unwrap_or_else(|| PlayerLight {
            radius: spec.metadata.visual_profile.unaided_light_radius.map_or_else(
                || PlayerLight::default().radius * (1.0 - rgba.alpha),
                |radius| radius as f32,
            ),
            color: None,
        });
        let player_positions = || carried_at(&players, &live, frame.room, &spec.world)
            .filter(|_| player_light.radius > 0.0);
        let player_lamp = |at| Lamp {
            at, radius: player_light.radius, intensity: 1.0,
            color: player_light.color.unwrap_or(ambient.truncate().to_array()),
            beam: Vec4::ZERO,
        };
        let lamps = match quality {
            DarknessQuality::Flat => Vec::new(),
            DarknessQuality::AroundThePlayer => {
                let subject = views.get(view).ok().and_then(|subject| subject.0);
                view_player_position(player_positions(), subject, frame.plane_center).into_iter().map(player_lamp).collect()
            }
            DarknessQuality::LightMap => {
                let mut lamps = room_lamps(spec, preview.as_deref());
                lamps.extend(player_positions().map(|(_, at)| player_lamp(at)));
                lamps.extend(casters.iter().filter(|(entity, .., shown)| shown.get() && live.of(*entity) == Some(frame.room))
                    .map(|(_, at, light, beam, _)| cast_lamp(at, light, beam, light.color)));
                lamps
            }
        };
        let sample = MapSample { room: frame.room, bounds: (zone.is_some() || !lamps.is_empty()).then_some(bounds), zone, ambient, lamps };
        if slot.drawn.as_ref() != Some(&sample) {
            assets.draw_map(&slot.map, &sample, bounds);
            slot.drawn = Some(sample);
        }
        if let Ok((mut transform, sprite)) = pictures.get_mut(slot.veil) {
            transform.set_if_neq(veil_transform(bounds));
            if let Some(mut sprite) = sprite {
                if sprite.custom_size != Some(bounds.size()) {
                    sprite.custom_size = Some(bounds.size());
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_authored_percent_is_what_the_eye_sees() {
        // A bright stone (sRGB 0.8) under a black veil, blended in linear light.
        let seen = |perceived: f32| {
            let linear = Color::srgb(0.8, 0.8, 0.8).to_linear().red * (1.0 - veil_alpha(perceived));
            Color::LinearRgba(LinearRgba::rgb(linear, linear, linear)).to_srgba().red
        };
        assert!((seen(0.7) - 0.8 * 0.3).abs() < 0.03, "{}", seen(0.7));
        assert!((seen(0.5) - 0.8 * 0.5).abs() < 0.03, "{}", seen(0.5));
        assert_eq!(veil_alpha(0.0), 0.0);
    }

    #[test]
    fn the_light_map_is_clear_at_each_lamp_and_dark_between() {
        let lamps = [
            Lamp { at: Vec2::new(-400.0, 0.0), radius: 200.0, intensity: 1.0, color: [1.0, 0.75, 0.4], beam: Vec4::ZERO },
            Lamp { at: Vec2::new(400.0, 0.0), radius: 200.0, intensity: 0.5, color: [1.0, 0.75, 0.4], beam: Vec4::ZERO },
        ];
        let texels = UVec2::new(160, 90);
        let size = Vec2::new(1600.0, 900.0);
        let map = light_map(texels, Rect::from_center_size(Vec2::ZERO, size), Vec4::new(0.0, 0.0, 0.05, 0.7), &lamps, None);
        // The texel whose middle is at world `p`, its channel `c`.
        let texel = |p: Vec2, c: u32| {
            let x = ((p.x / size.x + 0.5) * texels.x as f32) as u32;
            let y = ((0.5 - p.y / size.y) * texels.y as f32) as u32;
            map[((y * texels.x + x) * 4 + c) as usize]
        };
        let at = |p: Vec2| texel(p, 3);
        let full = (veil_alpha(0.7) * 255.0).round() as u8;
        assert_eq!(at(Vec2::new(-400.0, 0.0)), 0, "a full lamp clears its core");
        assert_eq!(at(Vec2::ZERO), full, "between the lamps the room is as dark as it says");
        let half = at(Vec2::new(400.0, 0.0));
        assert!(half > 0 && half < full, "a half lamp takes half the darkness: {half} of {full}");
        let rim = Vec2::new(-400.0 + 150.0, 0.0);
        assert_eq!(texel(rim, 2), texel(Vec2::ZERO, 2), "the mask keeps the ambient color");
        assert!(at(rim) > 0 && at(rim) < full);
    }

    #[test]
    fn overlapping_rooms_keep_their_own_player_lights_and_veils() {
        use ambition_characters::control::PlayerSlot;
        use ambition_persistence::settings::{VisualQualityBudget, VisualQualityProfile};
        use ambition_platformer2d_core as ae;
        use ambition_platformer2d_shared_tangle::camera_layers::{MainCamera, PARALLAX_BACKGROUND_LAYER};
        use ambition_platformer2d_shared_tangle::lifecycle::{spawn_live_room, InRoomInstance};
        use ambition_platformer2d_world::rooms::{insert_room_set, RoomSet};
        use ambition_sim_view::{LocalView, LocalViewId, PresentsView};
        use bevy::camera::{visibility::RenderLayers, RenderTargetInfo};
        use crate::rendering::{PresentedViewFrame, PresentedViewFrames};

        let mut app = App::new();
        let quality = |profile| ResolvedVisualQuality { profile, budget: VisualQualityBudget::for_profile(profile) };
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::ZERO))
            .insert_resource(quality(VisualQualityProfile::High))
            .insert_resource(DarknessMesh(Handle::default()))
            .init_resource::<Assets<Image>>()
            .init_resource::<Assets<DarknessMaterial>>()
            .add_systems(Update, (darken_the_room, super::super::view_isolation::isolate_per_view_projections).chain());
        let world = app.world_mut();
        let room = |id, darkness| {
            let mut spec = RoomSpec::new(id, ae::World::new(id, ae::Vec2::splat(1000.0), ae::Vec2::ZERO, Vec::new()));
            spec.metadata.visual_profile.darkness_pct = darkness;
            spec
        };
        let mut lit = room("east", Some(25));
        lit.metadata.visual_profile.unaided_light_radius = Some(60);
        let mut blackout = room("west", Some(100));
        blackout.metadata.visual_profile.ambient = Some("#000000".into());
        blackout.metadata.visual_profile.unaided_light_radius = Some(0);
        insert_room_set(world, RoomSet::from_parts_or_panic("east", vec![lit, blackout, room("yard", None)], Vec::new()));
        world.insert_resource(PlayerLight::default());
        let east = LiveRoomInstance::ACTIVATION;
        let west = east.next();
        let yard = west.next();
        { let definition = ambition_platformer2d_world::rooms::session_catalog_definition(&*world, 1).expect("the set has room 1"); spawn_live_room(world, west, definition) };
        { let definition = ambition_platformer2d_world::rooms::session_catalog_definition(&*world, 2).expect("the set has room 2"); spawn_live_room(world, yard, definition) };
        let frame = |room| PresentedViewFrame { room, plane_center: Vec2::ZERO, roll_radians: 0.0, orthographic_scale: 1.0 };
        let [(first, first_camera), (second, second_camera)] = [(0, east, -80.0), (1, west, 120.0)].map(|(id, room, x)| {
            let pose = BodyPoseView { pos: Vec2::new(500.0 + x, 500.0), ..default() };
            let player = world.spawn((DrivingParticipant(PlayerSlot(id)), InRoomInstance(room), pose)).id();
            let view = world.spawn((LocalView, LocalViewId(id), ResolvedViewSubject(Some(player)))).id();
            let mut camera = Camera::default();
            camera.computed.target_info = Some(RenderTargetInfo { physical_size: UVec2::new(640, 360), scale_factor: 1.0 });
            let output = world.spawn((Camera2d, MainCamera, camera, PresentsView(view), RenderLayers::layer(PARALLAX_BACKGROUND_LAYER))).id();
            (view, output)
        });
        world.insert_resource(PresentedViewFrames::of_views(vec![(first, frame(east)), (second, frame(west))]));

        app.update();
        let world = app.world_mut();
        let outputs = [first_camera, second_camera].map(|id| world.get::<RenderLayers>(id).unwrap().clone());
        let material_rows = world.query::<(&RenderLayers, &PreparedPlanarMesh<DarknessMaterial>)>()
            .iter(world).map(|(layers, source)| (layers.clone(), source.material.clone())).collect::<Vec<_>>();
        assert_eq!(material_rows.len(), 2);
        let materials = world.resource::<Assets<DarknessMaterial>>();
        for (slot, (dark, x)) in [(0.25, -80.0), (1.0, 120.0)].into_iter().enumerate() {
            let (layers, material) = material_rows.iter().find(|(layers, _)| layers.intersects(&outputs[slot])).unwrap();
            assert!(!layers.intersects(&outputs[1 - slot]));
            let material = materials.get(material).unwrap();
            assert_eq!(material.veil.w, dark);
            assert_eq!(material.lamps.count, 1);
            assert_eq!(material.lamps.at[0].x, x);
            assert_eq!(material.lamps.at[0].z, PlayerLight::default().radius);
        }

        app.insert_resource(quality(VisualQualityProfile::Medium));
        app.world_mut().remove_resource::<PlayerLight>();
        app.update();
        let materials = app.world().resource::<Assets<DarknessMaterial>>();
        for (slot, expected_count) in [1, 0].into_iter().enumerate() {
            let (_, material) = material_rows.iter().find(|(layers, _)| layers.intersects(&outputs[slot])).unwrap();
            let material = materials.get(material).unwrap();
            assert_eq!(material.lamps.count, expected_count);
            if expected_count == 0 {
                assert_eq!(material.veil, Vec4::W);
            }
        }
        *app.world_mut().resource_mut::<PresentedViewFrames>().of_mut(second).unwrap() = frame(yard);
        app.update();
        let world = app.world_mut();
        assert!(world.query::<&PresentedForView>().iter(world).all(|projection| projection.0 == first));
        let mut masks = world.query_filtered::<(&RenderLayers, &PreparedPlanarMesh<DarknessMaterial>), With<DarknessVeil>>();
        let (layers, mask) = masks.single(world).unwrap();
        assert!(layers.intersects(&outputs[0]) && !layers.intersects(&outputs[1]));
        let material = world.resource::<Assets<DarknessMaterial>>().get(&mask.material).unwrap();
        assert_eq!(material.lamps.count, 1);
        assert_eq!(material.lamps.at[0].x, -80.0);
        assert_eq!(material.lamps.at[0].z, 60.0);
    }
}
