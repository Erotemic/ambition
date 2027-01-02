//! Rain and thunderstorms over the rooms that are under the sky.
//!
//! What the weather is comes from the clock ([`ambition_time::weather`]); this
//! module draws it, once for each view. Rain falls at three depths: far
//! behind the houses, on their roofs, and before the player. Each drop ends on
//! what it meets ([`cover`]), so it is dry under a ledge. All of it is a few
//! meshes for each view, built again each frame with a plain colour material:
//! no shader, and no entity for each drop. A dry room draws nothing. [`sound`]
//! is what is heard of it.

use bevy::platform::collections::{HashMap, HashSet};
use std::collections::BTreeMap;

use bevy::{camera::visibility::NoFrustumCulling, ecs::system::SystemParam, prelude::*, sprite_render::AlphaMode2d};

use ambition_persistence::settings::{FlashIntensity, ResolvedVisualQuality, UserSettings, VisualQualityProfile};
use ambition_persistence::save::AmbitionGameSave;
use ambition_platformer2d_core::{config::{world_to_bevy, WORLD_Z_FX}, BlockKind, RoomGeometry, World as RoomWorld};
use ambition_platformer2d_shared_tangle::lifecycle::{LiveRoomInstance, LiveRoomOf, LiveRooms};
use ambition_platformer2d_world::rooms::LiveRoomSpecs;
use ambition_sim_view::{BodyPoseView, LocalViewId, PresentedForView, ResolvedViewSubject, ViewParticipant};
use ambition_sprite_sheet::{character::CharacterAnimator, game_assets::ParallaxTheme, rooflines::{RainOn, Rooflines}};
use ambition_time::weather::{strike, Climates, Sky, Strike};

use self::cover::{Cover, Landing, Lands};
use self::sheets::{dice, draw_drops, ring, Come, Fall, Sheet, FAR, ROOF, STREET};
use super::camera::coverage::GameplayOutputs;
use super::daylight::{daylight_is_stated, light_at, multiplier};
use ambition_platformer2d_world::game_look::Daylight;
use ambition_platformer2d_world::scoped_rules::{ActiveRoom, DeclaredRules};
use super::lamps::room_lamps;
use super::planar_mesh::PreparedPlanarMesh;
use super::presented_bodies::PresentedBodies;
use super::primitives::PropVisual;
use crate::folded_mesh::{mesh_of, Tris};
use crate::lines::strands;

pub(super) mod chalk;
pub mod cover;
#[cfg(not(target_os = "android"))]
pub(crate) mod on_bodies;
pub mod sheets;
mod sound;

/// Behind the blocks and before the painted sky.
const SKY_Z: f32 = -14.6;
/// Before the far hills and the painted clouds, and behind the near ones
/// (`spatial_scenery::plane_z`).
const HAZE_Z: f32 = -11.7;
/// Before all of the background, and behind the blocks.
const FAR_Z: f32 = -10.2;
/// Before the houses and behind the cast.
const ROOF_Z: f32 = super::world::SCENERY_Z_FRONT + 0.01;
/// Before the cast, and under the light of the hour.
const STREET_Z: f32 = WORLD_Z_FX + 9.0;

/// The weather that a tool or a test asks for, over that of the clock.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct AskedSky(pub Option<Sky>);

/// The weather over one live room.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RoomSky {
    pub sky: Sky,
    /// The way the wind blows, -1 or 1.
    pub wind: f32,
    /// The last strike, and the seconds since.
    pub strike: Option<(Strike, f32)>,
    /// How much of the lightning's light there is now, from 0 to 1.
    pub flash: f32,
    /// How dark the hour is, from 0 to 1.
    pub night: f32,
}

/// The weather over each live room that has any.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct RoomSkies {
    /// The rooms that are under it.
    pub open: BTreeMap<LiveRoomInstance, RoomSky>,
    /// The rooms with a roof that it is heard on.
    pub indoors: BTreeMap<LiveRoomInstance, RoomSky>,
}

/// Grey light under clouds, and the white light of a strike.
const UNDER_CLOUD: Vec3 = Vec3::new(0.42, 0.50, 0.62);
const LIGHTNING: Vec3 = Vec3::new(0.50, 0.62, 0.92);

impl RoomSkies {
    /// The light of the hour as the weather of `room` lets it through.
    pub fn light(&self, room: LiveRoomInstance, light: Vec3) -> Vec3 {
        let Some(sky) = self.open.get(&room) else { return light };
        (light * Vec3::ONE.lerp(UNDER_CLOUD, sky.sky.cloud)).lerp(LIGHTNING, sky.flash)
    }
}

/// How long a bolt is seen.
const BOLT: f32 = 0.3;

/// The light of a strike `t` seconds after it, from 0 to 1.
fn flash(t: f32, strike: &Strike, setting: FlashIntensity) -> f32 {
    // At most two peaks, so there are never three flashes in a second.
    const STARK: [(f32, f32); 6] = [(0.0, 0.0), (0.05, 1.0), (0.11, 0.35), (0.16, 0.85), (0.22, 0.55), (0.60, 0.0)];
    // One slow swell, with no flicker.
    const GENTLE: [(f32, f32); 3] = [(0.0, 0.0), (0.24, 1.0), (0.70, 0.0)];
    let keys: &[(f32, f32)] = match setting {
        FlashIntensity::On => &STARK,
        FlashIntensity::Reduced => &GENTLE,
        FlashIntensity::Off => return 0.0,
    };
    let on = keys.windows(2).find(|pair| (pair[0].0..pair[1].0).contains(&t))
        .map_or(0.0, |pair| pair[0].1 + (pair[1].1 - pair[0].1) * (t - pair[0].0) / (pair[1].0 - pair[0].0));
    on * (1.0 - 0.55 * strike.far) * setting.multiplier()
}

/// Read the weather over each live room that is under the sky.
#[allow(clippy::too_many_arguments)]
pub fn read_the_skies(
    asked: Option<Res<AskedSky>>,
    preview: Option<Res<super::lamps::RoomVisualPreview>>,
    climates: Option<Res<Climates>>,
    changes: Option<Res<ambition_time::weather::WeatherChanges>>,
    styles: Option<Res<DeclaredRules<Daylight>>>,
    clock: Option<Res<ambition_time::DayClock>>,
    cycle: Option<Res<ambition_time::DayCycle>>,
    (settings, save): (Option<Res<UserSettings>>, Option<Res<AmbitionGameSave>>),
    rooms: Option<LiveRoomSpecs>,
    mut skies: ResMut<RoomSkies>,
) {
    let mut now = RoomSkies::default();
    let asked = asked.and_then(|asked| asked.0);
    if let (Some(styles), Some(clock), Some(cycle), Some(rooms)) = (styles, clock, cycle, rooms) {
        let seconds = clock.seconds_in_all(&cycle);
        for (room, definition) in rooms.live_rooms() {
            let spec = rooms.rooms().spec(definition);
            let metadata = &spec.metadata;
            let asked = preview.as_ref().filter(|p| p.room == spec.id).and_then(|p| p.sky).or(asked);
            let Some(style) = styles.governing(ActiveRoom::live(metadata.mode.as_deref())) else { continue };
            let Some(theme) = ParallaxTheme::named_by_room_metadata(metadata) else { continue };
            let open = style.depth(&spec.id, theme.key()).is_some();
            let climate = climates.as_deref().and_then(|climates| {
                let found = if open { climates.over_room(&spec.id, theme.key()) } else { climates.on_the_roof_of(theme.key()) };
                found.map(|found| (climates, found))
            });
            if !open && climate.is_none() {
                continue;
            }
            let (sky, lightning) = if let Some(sky) = asked {
                (sky, strike(seconds, sky.storm))
            } else if let Some((climates, (name, _))) = climate {
                let flags = save.iter().flat_map(|save| save.data().active_flags());
                climates.sample(name, &clock, &cycle, changes.as_deref(), flags)
            } else {
                continue;
            };
            if sky.is_clear() {
                continue;
            }
            let strike = lightning.map(|strike| (strike, (seconds - strike.at) as f32));
            let setting = settings.as_ref().map_or(FlashIntensity::On, |settings| settings.video.flashes);
            let light = multiplier(light_at(style, clock.hour(&cycle)));
            let rooms = if open { &mut now.open } else { &mut now.indoors };
            rooms.insert(room, RoomSky {
                sky,
                wind: climate.map_or(1.0, |(_, (_, climate))| climate.wind),
                strike,
                flash: strike.map_or(0.0, |(strike, t)| flash(t, &strike, setting)),
                night: (1.0 - (light.red + light.green + light.blue) / 3.0).clamp(0.0, 1.0),
            });
        }
    }
    if *skies != now {
        *skies = now;
    }
}

/// The sheets of one view, from the back to the front.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Layer {
    Sky,
    Haze,
    Far,
    Roof,
    Street,
}

impl Layer {
    const ALL: [Self; 5] = [Self::Sky, Self::Haze, Self::Far, Self::Roof, Self::Street];

    fn z(self) -> f32 {
        match self {
            Self::Sky => SKY_Z,
            Self::Haze => HAZE_Z,
            Self::Far => FAR_Z,
            Self::Roof => ROOF_Z,
            Self::Street => STREET_Z,
        }
    }
}

/// One mesh of a view's weather.
#[derive(Component, Clone, Copy, Debug)]
pub struct RainDrawing;

struct ViewRain {
    room: LiveRoomInstance,
    layers: [(Entity, Handle<Mesh>); 5],
    come: [Come; 3],
    /// The seconds that this rain has been drawn for.
    seconds: f64,
}

/// What the rain of each view keeps from one frame to the next.
#[derive(Default)]
pub struct ViewRains(HashMap<Entity, ViewRain>, Option<Handle<ColorMaterial>>);

/// The views whose body is out of the rain, under a ledge or in an open house.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct DryViews(HashSet<Entity>);

/// Whether there is weather to draw, or to put away.
pub fn weather_is_drawn(skies: Res<RoomSkies>, drawn: Query<(), With<RainDrawing>>) -> bool {
    !skies.open.is_empty() || !drawn.is_empty()
}

/// What stands in the rain of a room.
#[derive(SystemParam)]
pub struct InTheRain<'w, 's> {
    geometry: LiveRoomOf<'w, 's, RoomGeometry>,
    live: LiveRooms<'w, 's>,
    preview: Option<Res<'w, super::lamps::RoomVisualPreview>>,
    specs: Option<LiveRoomSpecs<'w, 's>>,
    props: Query<'w, 's, (Entity, &'static PropVisual, &'static CharacterAnimator, &'static Transform, &'static InheritedVisibility)>,
    rooflines: Option<Res<'w, Rooflines>>,
    bodies: PresentedBodies<'w, 's>,
}

fn drops_for(profile: VisualQualityProfile) -> f32 {
    match profile {
        VisualQualityProfile::Potato => 0.0,
        VisualQualityProfile::Low => 420.0,
        VisualQualityProfile::Medium => 900.0,
        VisualQualityProfile::High => 1500.0,
        _ => 2200.0,
    }
}

fn smooth(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A gust, from -1 to 1.
fn gust(t: f64) -> f32 {
    let at = t * 0.25;
    let (whole, part) = (at.floor(), (at - at.floor()) as f32);
    let [a, b] = [whole, whole + 1.0].map(|n| dice(n.rem_euclid(1e6) as u32, 91) * 2.0 - 1.0);
    a + (b - a) * smooth(0.0, 1.0, part)
}

/// Draw the weather of each view's room.
fn draw_the_weather(
    mut commands: Commands,
    time: ambition_time::PresentationTime,
    quality: Option<Res<ResolvedVisualQuality>>,
    skies: Res<RoomSkies>,
    outputs: GameplayOutputs,
    scene: InTheRain,
    meshes: Option<ResMut<Assets<Mesh>>>,
    colors: Option<ResMut<Assets<ColorMaterial>>>,
    drawn: Query<(), With<RainDrawing>>,
    (subjects, poses, mut dry): (Query<&ResolvedViewSubject>, Query<&BodyPoseView>, ResMut<DryViews>),
    mut kept: Local<ViewRains>,
    mut order: Local<Vec<Entity>>,
    seats: Query<(&LocalViewId, Option<&ViewParticipant>)>,
    #[cfg(not(target_os = "android"))] mut wet: Option<ResMut<on_bodies::Wet>>,
) {
    let (Some(mut meshes), Some(mut colors)) = (meshes, colors) else { return };
    let ViewRains(rains, material) = &mut *kept;
    let views = outputs.view_bounds();
    rains.retain(|view, rain| {
        let keep = views.get(view).is_some_and(|(frame, _)| frame.room == rain.room && skies.open.contains_key(&frame.room))
            && rain.layers.iter().all(|(entity, _)| drawn.contains(*entity));
        if !keep {
            for (entity, _) in &rain.layers {
                commands.entity(*entity).try_despawn();
            }
        }
        keep
    });
    let full = drops_for(quality.as_ref().map_or(VisualQualityProfile::High, |quality| quality.profile));
    let dt = time.scaled_dt();
    let mut now_dry = HashSet::new();
    // The first seat that sees a body supplies its cover.
    order.clear();
    order.extend(views.keys().copied());
    order.sort_unstable_by_key(|&view| {
        seats.get(view).map_or((u8::MAX, u8::MAX), |(id, seat)| {
            (seat.map_or(id.0, |seat| seat.0.0), id.0)
        })
    });
    #[cfg(not(target_os = "android"))]
    if let Some(wet) = wet.as_deref_mut() {
        wet.multiple_views = order.len() > 1;
    }
    for &view in order.iter() {
        let (frame, bounds) = views[&view];
        let (Some(over), Some(room)) = (skies.open.get(&frame.room), scene.geometry.in_room(frame.room)) else { continue };
        let room = &room.0;
        let rain = rains.entry(view).or_insert_with(|| {
            let material = material.get_or_insert_with(|| {
                colors.add(ColorMaterial { color: Color::WHITE, alpha_mode: AlphaMode2d::Blend, ..default() })
            });
            ViewRain {
                room: frame.room,
                layers: Layer::ALL.map(|layer| {
                    let mesh = meshes.add(mesh_of(&Tris::default()));
                    let entity = commands.spawn((
                        RainDrawing,
                        PresentedForView(view),
                        PreparedPlanarMesh { mesh: mesh.clone(), material: material.clone() },
                        NoFrustumCulling,
                        Transform::from_translation(world_to_bevy(room, Vec2::ZERO, layer.z())),
                        Name::new(format!("Weather: {layer:?}")),
                    )).id();
                    (entity, mesh)
                }),
                come: default(),
                seconds: 0.0,
            }
        });
        rain.seconds += f64::from(dt);
        let drawing = Weather::over(room, over, bounds, rain, dt, full, &scene,
            #[cfg(not(target_os = "android"))]
            wet.as_deref_mut().filter(|_| on_bodies::enabled(quality.as_deref())),
        );
        let body = subjects.get(view).ok().and_then(|subject| poses.get(subject.0?).ok());
        if body.is_some_and(|body| !drawing.ground.as_ref().is_some_and(|ground| ground.open_at(body.pos))) {
            now_dry.insert(view);
        }
        for ((_, mesh), tris) in rain.layers.iter().zip([&drawing.sky, &drawing.haze, &drawing.far, &drawing.roof, &drawing.street]) {
            if let Some(mut mesh) = meshes.get_mut(mesh) {
                *mesh = mesh_of(tris);
            }
        }
    }
    if dry.0 != now_dry {
        dry.0 = now_dry;
    }
}

/// The triangles of one view's weather.
#[derive(Default)]
struct Weather {
    sky: Tris,
    haze: Tris,
    far: Tris,
    roof: Tris,
    street: Tris,
    /// What keeps the rain from the ground.
    ground: Option<Cover>,
}

/// An end of a roof or a ledge that water runs from.
#[derive(Clone, Copy, Debug)]
struct Eave {
    at: Vec2,
    /// The side that is open, -1 or 1.
    out: f32,
}

impl Weather {
    fn over(room: &RoomWorld, over: &RoomSky, bounds: Rect, rain: &mut ViewRain, dt: f32, full: f32, scene: &InTheRain,
        #[cfg(not(target_os = "android"))] wet: Option<&mut on_bodies::Wet>,
    ) -> Self {
        let RoomSky { sky, wind, flash, night, .. } = *over;
        let to_world = |p: Vec2| Vec2::new(p.x + room.size.x * 0.5, room.size.y * 0.5 - p.y);
        let view = Rect::from_corners(to_world(bounds.min), to_world(bounds.max));
        let k = view.height() / 720.0;
        let mut drawing = Self::default();
        if sky.dust > 0.0 {
            drawing.blow_dust(view, over, rain.seconds, full);
            if sky.rain == 0.0 && sky.cloud == 0.0 && sky.wet == 0.0 && sky.storm == 0.0 {
                return drawing;
            }
        }
        drawing.close_the_sky(view, k, over);

        let slant = wind * (0.12 + 0.10 * sky.rain + (0.05 + 0.16 * sky.storm) * gust(rain.seconds));
        let field = view.inflate(view.height() * 0.15);
        // Where the ground is and what the wind does to the rain are two
        // questions: a puddle does not move with a gust.
        let mut ground = Cover::over(field, 8.0 * k, slant);
        let mut still = Cover::over(field, 8.0 * k, 0.0);
        let mut eaves = Vec::new();
        for cover in [&mut ground, &mut still] {
            add_the_ground(cover, room, field);
        }
        for block in room.blocks.iter().filter(|block| lands_on(block.kind)) {
            let (min, max) = (block.aabb.min, block.aabb.max);
            if max.x - min.x >= 64.0 && field.contains(Vec2::new(min.x.clamp(field.min.x, field.max.x), min.y)) {
                eaves.extend([Eave { at: min, out: -1.0 }, Eave { at: Vec2::new(max.x, min.y), out: 1.0 }]);
            }
        }
        let mut roofs = ground.clone();
        let mut still_roofs = still.clone();
        let mut shelters = Vec::new();
        if let Some(kinds) = scene.rooflines.as_deref() {
            for (entity, prop, animator, place, shown) in &scene.props {
                let Some(on) = kinds.0.get(&prop.kind).filter(|_| shown.get() && scene.live.of(entity) == Some(rain.room)) else { continue };
                let Some(basis) = animator.render_basis else { continue };
                let middle = -basis.feet_anchor * basis.render_size;
                let mirror = Vec2::new(if prop.flip_x { -1.0 } else { 1.0 }, if prop.flip_y { -1.0 } else { 1.0 });
                // From parts of the frame, y down, to the world.
                let onto = |part: Vec2| {
                    let local = Vec2::new((part.x - 0.5) * mirror.x, (0.5 - part.y) * mirror.y) * basis.render_size + middle * Vec2::new(mirror.x, 1.0);
                    to_world(place.transform_point(local.extend(0.0)).truncate())
                };
                let corners = Rect::from_corners(onto(Vec2::ZERO), onto(Vec2::ONE));
                if corners.max.x < field.min.x || corners.min.x > field.max.x || corners.min.y > field.max.y {
                    continue;
                }
                match on {
                    RainOn::Shelter => shelters.push(corners),
                    RainOn::Roof(line) => {
                        let points: Vec<Option<Vec2>> = line.iter().enumerate()
                            .map(|(column, down)| (*down >= 0.0).then(|| onto(Vec2::new((column as f32 + 0.5) / line.len() as f32, *down))))
                            .collect();
                        let face = (basis.render_size.y * 0.3).min(80.0);
                        for pair in points.windows(2) {
                            if let [Some(a), Some(b)] = *pair {
                                roofs.add_roof(a, b, Lands::Roof, face);
                                still_roofs.add_line(a, b, Lands::Roof);
                            }
                        }
                        eaves.extend(eaves_of(&points));
                    }
                }
            }
        }
        for shelter in &shelters {
            for cover in [&mut ground, &mut still, &mut roofs, &mut still_roofs] {
                cover.add_box(shelter.min, shelter.max, Lands::Roof);
            }
        }
        let mut street = ground.clone();
        for body in scene.bodies.iter().filter(|body| body.room == Some(rain.room) && body.visible && !body.submerged).take(16) {
            #[cfg(not(target_os = "android"))]
            if wet.as_ref().is_some_and(|wet| wet.draws(body.visual)) { continue; }
            let half = body.size * 0.5;
            street.add_body(body.pos - half, body.pos + half);
        }

        for cover in [&mut ground, &mut still, &mut roofs, &mut still_roofs, &mut street] {
            cover.settle();
        }
        drawing.wet_the_ground(&still, room, scene, rain.room, field, k, sky.wet, night, rain.seconds);
        if full > 0.0 {
            drawing.run_from_the_eaves(&eaves, &still_roofs, view, sky.wet, flash, rain.seconds);
        }
        let drops = sky.rain.powf(0.7) * full;
        // The light of the hour falls on the rain too, and at night it would hide it.
        let bright = (0.5 + 0.5 * sky.rain) * (1.0 + 1.6 * flash) * (1.0 + 0.7 * night);
        #[cfg(not(target_os = "android"))]
        if let Some(wet) = wet {
            let mut expose = |id, pos: Vec2, height: f32, prop, submerged| {
                if !field.contains(pos) { return; }
                let top = pos - Vec2::Y * (height * 0.5);
                let fall = if ground.open_at(top) { sky.rain } else { 0.0 };
                wet.see(id, pos.distance_squared(view.center()), prop, fall, submerged, slant, bright, dt);
            };
            for body in scene.bodies.iter().filter(|b| b.room == Some(rain.room) && b.visible) {
                expose(body.visual, body.pos, body.size.y, false, body.submerged);
            }
            for (entity, prop, animator, place, shown) in &scene.props {
                if !shown.get() || scene.live.of(entity) != Some(rain.room)
                    || scene.rooflines.as_ref().is_some_and(|kinds| kinds.0.contains_key(&prop.kind)) {
                    continue;
                }
                let Some(basis) = animator.render_basis else { continue };
                let height = basis.render_size.y * place.scale.y.abs();
                if height > 320.0 { continue; }
                let offset = -basis.feet_anchor * basis.render_size;
                let pos = to_world(place.transform_point(offset.extend(0.0)).truncate());
                expose(entity, pos, height, true, false);
            }
        }
        let layers: [(&Sheet, &Cover); 3] = [(&FAR, &ground), (&ROOF, &roofs), (&STREET, &street)];
        for (n, (sheet, cover)) in layers.into_iter().enumerate() {
            rain.come[n].on(sheet, k, slant, dt);
            let tris = [&mut drawing.far, &mut drawing.roof, &mut drawing.street].into_iter().nth(n).expect("three sheets");
            let fall = Fall { field, drops: (drops * sheet.share) as usize, alpha: (sheet.alpha * bright).min(0.95), k, slant };
            draw_drops(tris, sheet, &fall, rain.come[n], cover);
        }
        // The rain that breaks on a roof and on the road is a mist over it.
        let mist = 0.34 * smooth(0.3, 1.0, sky.rain) * (1.0 + flash) * (1.0 + 0.6 * night);
        if mist > 0.0 && full > 0.0 {
            for (a, b, what) in roofs.surface().filter(|(.., what)| *what != Lands::Body) {
                let high = if what == Lands::Water { 4.0 } else { 13.0 } * k;
                band(&mut drawing.roof, a, b, -high, [0.62, 0.72, 0.86], mist, 0.0);
            }
        }
        drawing.ground = Some(ground);
        drawing
    }

    /// The clouds, the grey of far rain, and lightning in them.
    /// Keep the field in room coordinates. A grain wraps beyond the view.
    fn blow_dust(&mut self, view: Rect, over: &RoomSky, seconds: f64, full: f32) {
        use sheets::dice;
        let strength = over.sky.dust;
        let light = 1.0 - 0.58 * over.night;
        let sand = [0.90 * light, 0.54 * light, 0.26 * light];
        let [r, g, b] = sand;
        let k = view.height() / 720.0;
        let field = view.inflate(100.0 * k);
        let t = seconds as f32;
        let travel = t * 145.0 - 40.0 * (t * 1.25).sin();
        band(&mut self.haze, view.min, Vec2::new(view.max.x, view.min.y), view.height(),
            sand, 0.025 * strength, 0.22 * strength);
        for n in 0..(full * 0.13) as u32 {
            let phase = dice(n, 1) * std::f32::consts::TAU;
            let pace = 0.55 + dice(n, 2);
            let x = dice(n, 3) * field.width() + over.wind * travel * pace * k;
            let y = dice(n, 4).sqrt() * field.height() + 19.0 * k * (phase + t * pace).sin();
            let at = field.min + Vec2::new((x - field.min.x).rem_euclid(field.width()),
                (y - field.min.y).rem_euclid(field.height()));
            if n % 7 == 0 {
                lens(&mut self.far, at, Vec2::new(60.0, 6.0) * k * pace, [r, g, b, 0.065 * strength]);
            } else {
                lens(&mut self.street, at, Vec2::new(2.4, 0.9) * k * pace, [r, g, b, 0.55 * strength]);
            }
        }
    }

    fn close_the_sky(&mut self, view: Rect, k: f32, over: &RoomSky) {
        let RoomSky { sky, strike, flash, .. } = *over;
        let area = view.inflate(view.height());
        let grey = Vec3::new(0.175, 0.21, 0.28).lerp(Vec3::ONE, flash);
        let closed = |down: f32| {
            let alpha = 0.72 * sky.cloud + 0.22 * sky.rain * down;
            [grey.x, grey.y, grey.z, alpha.max(0.8 * flash).min(0.96)]
        };
        let far = |down: f32| [grey.x, grey.y, grey.z, (0.42 * sky.cloud + 0.2 * sky.rain * down).max(0.75 * flash)];
        for (tris, shade) in [(&mut self.sky, &closed as &dyn Fn(f32) -> [f32; 4]), (&mut self.haze, &far)] {
            let top = tris.vertex(area.min, shade(0.0));
            tris.vertex(Vec2::new(area.max.x, area.min.y), shade(0.0));
            for (y, down) in [(view.min.y, 0.0), (view.max.y, 1.0), (area.max.y, 1.0)] {
                tris.vertex(Vec2::new(area.min.x, y), shade(down));
                tris.vertex(Vec2::new(area.max.x, y), shade(down));
            }
            for row in 0..3 {
                let first = top + row * 2;
                tris.indices.extend_from_slice(&[first, first + 1, first + 2, first + 1, first + 3, first + 2]);
            }
        }
        // A near strike is over the view: only its light is seen.
        let Some((strike, t)) = strike.filter(|(strike, t)| strike.far > 0.3 && *t < BOLT && flash > 0.0) else { return };
        let mut rng = strands::Rng::new(strike.slot);
        let from = Vec2::new(view.min.x + view.width() * (0.12 + 0.76 * strike.side), view.min.y - 20.0 * k);
        let to = from + Vec2::new(rng.signed() * 160.0 * k, view.height() * (0.42 + 0.2 * (1.0 - strike.far)));
        let along = to - from;
        let alpha = (1.0 - t / BOLT).sqrt();
        for bolt in strands::bolt(&mut rng, along.length() / k, 0.16, 5) {
            let points: Vec<Vec2> = bolt.points.iter().map(|p| from + along * p.x + along.perp() * p.y).collect();
            for (width, center) in [(34.0, [0.62, 0.72, 1.0, 0.35 * alpha]), (6.5, [1.0, 1.0, 1.0, alpha])] {
                let widths: Vec<f32> = bolt.widths.iter().map(|w| w * width * k).collect();
                strands::ribbon(&mut self.haze, &points, &widths, center, [center[0], center[1], center[2], 0.0]);
            }
        }
        strands::glow(&mut self.haze, from, 260.0 * k, [0.75, 0.82, 1.0, 0.5 * alpha], [0.75, 0.82, 1.0, 0.0]);
    }

    /// Dark wet ground with the sky on it, and puddles that hold the lamps.
    #[allow(clippy::too_many_arguments)]
    fn wet_the_ground(&mut self, still: &Cover, room: &RoomWorld, scene: &InTheRain, live: LiveRoomInstance, field: Rect, k: f32, wet: f32, night: f32, seconds: f64) {
        if wet <= 0.0 {
            return;
        }
        let shine = [0.42, 0.52, 0.66];
        // The flat runs of open ground, for the puddles.
        let mut runs: Vec<(Vec2, f32)> = Vec::new();
        for (a, b, what) in still.surface() {
            if what != Lands::Ground {
                continue;
            }
            band(&mut self.roof, a, b, 9.0, [0.0, 0.0, 0.01], 0.30 * wet, 0.0);
            band(&mut self.roof, a, b, 1.6, shine, 0.5 * wet * (1.0 - 0.6 * night), 0.12 * wet);
            if (a.y - b.y).abs() >= 0.5 {
                continue;
            }
            // The pieces come lane by lane: a ledge and the street under it
            // take turns.
            match runs.iter_mut().rev().find(|(from, to)| (from.y - a.y).abs() < 0.5 && (a.x - *to).abs() < 1.0) {
                Some((_, to)) => *to = b.x,
                None => runs.push((a, b.x)),
            }
        }
        const APART: f32 = 170.0;
        let lamps: Vec<_> = scene.specs.as_ref()
            .and_then(|specs| Some(room_lamps(specs.rooms().spec(specs.definition_in(live)?), scene.preview.as_deref())))
            .unwrap_or_default().into_iter()
            .map(|lamp| (Vec2::new(lamp.at.x + room.size.x * 0.5, room.size.y * 0.5 - lamp.at.y), lamp))
            .collect();
        for (from, to) in runs.into_iter().filter(|(from, to)| to - from.x >= 100.0) {
            let (first, last) = ((from.x / APART).floor() as i32, (to / APART).ceil() as i32);
            for place in first..=last {
                let roll = |salt| dice(place as u32, salt + from.y as u32);
                let half = Vec2::new((22.0 + 40.0 * roll(31)) * (0.35 + 0.65 * wet), 3.6);
                let at = Vec2::new((place as f32 + 0.15 + 0.7 * roll(32)) * APART, from.y + 3.2);
                if at.x - half.x < from.x || at.x + half.x > to || !field.contains(at) {
                    continue;
                }
                lens(&mut self.roof, at, half + Vec2::new(4.0, 1.4), [0.01, 0.015, 0.025, 0.55 * wet]);
                let sky = Vec3::from(shine) * (1.0 - 0.75 * night);
                lens(&mut self.roof, at, half, [sky.x, sky.y, sky.z, 0.75 * wet]);
                for (lamp_at, lamp) in &lamps {
                    let away = at - *lamp_at;
                    if away.y < 0.0 || away.y > 460.0 || away.x.abs() > half.x + 150.0 {
                        continue;
                    }
                    let near = (1.0 - away.y / 460.0) * (1.0 - (away.x.abs() - half.x).max(0.0) / 150.0) * lamp.intensity.min(1.0);
                    let shake = ((seconds * 5.0) as f32 + place as f32).sin() * 1.5;
                    let x = lamp_at.x.clamp(at.x - half.x * 0.7, at.x + half.x * 0.7) + shake;
                    let [r, g, b] = lamp.color;
                    lens(&mut self.roof, Vec2::new(x, at.y), Vec2::new(13.0, 3.0), [r, g, b, (0.25 + 0.75 * night) * near * wet]);
                }
                // Rain on the puddle.
                for n in 0..2u32 {
                    let t = seconds * 1.4 + f64::from(roll(40 + n));
                    let (turn, age) = (t.floor(), t.fract() as f32);
                    let x = at.x + half.x * 1.3 * (dice(turn as u32, place as u32 + n * 97) - 0.5);
                    ring(&mut self.roof, Vec2::new(x, at.y), Vec2::new(9.0, 2.2) * (0.2 + 0.8 * age), k.min(1.0), [0.7, 0.8, 0.95, 0.5 * wet * (1.0 - age)]);
                }
            }
        }
    }

    /// Water that falls from the ends of roofs and ledges. It goes on after
    /// the rain.
    fn run_from_the_eaves(&mut self, eaves: &[Eave], still: &Cover, view: Rect, wet: f32, flash: f32, seconds: f64) {
        const PULL: f32 = 1500.0;
        if wet <= 0.0 {
            return;
        }
        let shade = 0.6 * (1.0 + flash);
        let mut shown = 0;
        for eave in eaves {
            let at = eave.at + Vec2::new(eave.out * 3.0, 0.0);
            if !view.contains(at) || shown == 48 {
                continue;
            }
            // Only from an end with air beyond it.
            let Some(Landing { y: land, what, .. }) = still.under(at + Vec2::new(eave.out * 6.0, 0.0)).filter(|land| land.y > at.y + 24.0) else { continue };
            shown += 1;
            let seed = (at.x as i32 as u32).wrapping_mul(31).wrapping_add(at.y as i32 as u32);
            // Wetness selects drops. A change of speed would send a drop
            // back up the wall as the roof dries.
            let rate = 5.8 * (0.7 + 0.6 * dice(seed, 51));
            let falls = ((land - at.y) * 2.0 / PULL).sqrt();
            let clock = seconds * f64::from(rate) + f64::from(dice(seed, 52));
            let turn = clock.fract() as f32;
            for n in 0..((falls + 0.14) * rate).ceil() as u32 {
                let drop = (clock as u32).wrapping_sub(n);
                let threshold = dice(seed.wrapping_add(drop), 53) * 0.9;
                let shade = shade * smooth(threshold, threshold + 0.1, wet);
                if shade < 0.01 { continue; }
                let age = (turn + n as f32) / rate;
                let y = at.y + 0.5 * PULL * age * age;
                let water = |alpha: f32| [sheets::WATER[0], sheets::WATER[1], sheets::WATER[2], alpha];
                if y < land {
                    let long = (2.0 + PULL * age * 0.012).min(14.0);
                    let first = self.roof.vertex(Vec2::new(at.x, y - long), water(0.0));
                    for (x, up) in [(1.1, 1.0), (0.0, -0.8), (-1.1, 1.0)] {
                        self.roof.vertex(Vec2::new(at.x + x, y - up), water(shade));
                    }
                    self.roof.indices.extend_from_slice(&[first, first + 1, first + 3, first + 1, first + 2, first + 3]);
                } else if age < falls + 0.14 {
                    let part = (age - falls) / 0.14;
                    if what == Lands::Water {
                        ring(&mut self.roof, Vec2::new(at.x, land), Vec2::new(10.0, 3.0) * (0.3 + 0.7 * part), 1.0, water(shade * (1.0 - part)));
                    } else {
                        for way in [-1.0, 1.0] {
                            let to = Vec2::new(at.x + way * 6.0 * part, land - 5.0 * part * (2.0 - part));
                            let first = self.roof.vertex(Vec2::new(at.x + way * 2.0 * part, land), water(shade * (1.0 - part)));
                            self.roof.vertex(to, water(shade * (1.0 - part)));
                            self.roof.vertex(to + Vec2::new(way, 1.2), water(0.0));
                            self.roof.indices.extend_from_slice(&[first, first + 1, first + 2]);
                        }
                    }
                }
            }
        }
    }
}

/// The ends of a roof, and the places where it steps down.
fn eaves_of(points: &[Option<Vec2>]) -> Vec<Eave> {
    let mut eaves = Vec::new();
    for pair in points.windows(2) {
        match *pair {
            [None, Some(at)] => eaves.push((at, pair[1])),
            [Some(at), None] => eaves.push((at, pair[0])),
            [Some(a), Some(b)] if (a.y - b.y).abs() > 24.0 => {
                let (high, _) = if a.y < b.y { (a, b) } else { (b, a) };
                eaves.push((high, Some(high)));
            }
            _ => {}
        }
    }
    eaves.extend([points.first().copied().flatten(), points.last().copied().flatten()].into_iter().flatten().map(|at| (at, Some(at))));
    // Each is open to both sides until the cover says which.
    eaves.into_iter().flat_map(|(at, _)| [-1.0, 1.0].map(|out| Eave { at, out })).collect()
}

fn lands_on(kind: BlockKind) -> bool {
    matches!(kind, BlockKind::Solid | BlockKind::BlinkWall { .. } | BlockKind::Barrier | BlockKind::OneWay)
}

/// The ground, the ledges and the water of `room`, as far as rain in `field`
/// can meet them. What is over the field is kept: it stops the rain.
fn add_the_ground(cover: &mut Cover, room: &RoomWorld, field: Rect) {
    let reach = field.width() + field.height();
    let near = |min: Vec2, max: Vec2| min.y < field.max.y && max.x > field.min.x - reach && min.x < field.max.x + reach;
    for block in room.blocks.iter().filter(|block| lands_on(block.kind) && near(block.aabb.min, block.aabb.max)) {
        cover.add_box(block.aabb.min, block.aabb.max, Lands::Ground);
    }
    for chain in room.chains.iter() {
        let ends = chain.points.iter().zip(chain.points.iter().skip(1).chain(chain.closed.then(|| &chain.points[0])));
        for (a, b) in ends.filter(|(a, b)| near(a.min(**b), a.max(**b))) {
            cover.add_line(*a, *b, Lands::Ground);
        }
        for earth in &chain.earth {
            for (n, a) in earth.iter().enumerate() {
                let b = earth[(n + 1) % earth.len()];
                if near(a.min(b), a.max(b)) {
                    cover.add_line(*a, b, Lands::Ground);
                }
            }
        }
    }
    for water in room.water_regions.iter().filter(|water| near(water.aabb.min, water.aabb.max)) {
        cover.add_line(water.aabb.min, Vec2::new(water.aabb.max.x, water.aabb.min.y), Lands::Water);
    }
}

/// A band along the line from `a` to `b`, `deep` units down from it (up, when
/// less than 0): `near` on the line, `far` at its other side.
fn band(tris: &mut Tris, a: Vec2, b: Vec2, deep: f32, [r, g, bl]: [f32; 3], near: f32, far: f32) {
    let down = Vec2::new(0.0, deep);
    let first = tris.vertex(a, [r, g, bl, near]);
    tris.vertex(b, [r, g, bl, near]);
    tris.vertex(a + down, [r, g, bl, far]);
    tris.vertex(b + down, [r, g, bl, far]);
    tris.indices.extend_from_slice(&[first, first + 1, first + 2, first + 1, first + 3, first + 2]);
}

/// A flat lens, clear at its edge.
fn lens(tris: &mut Tris, at: Vec2, half: Vec2, color: [f32; 4]) {
    const SIDES: u32 = 14;
    let hub = tris.vertex(at, color);
    for (part, alpha) in [(0.72, color[3]), (1.0, 0.0)] {
        for side in 0..SIDES {
            let out = Vec2::from_angle(side as f32 / SIDES as f32 * std::f32::consts::TAU);
            tris.vertex(at + out * half * part, [color[0], color[1], color[2], alpha]);
        }
    }
    for side in 0..SIDES {
        let next = (side + 1) % SIDES;
        let [a, b] = [hub + 1 + side, hub + 1 + next];
        tris.indices.extend_from_slice(&[hub, a, b, a, a + SIDES, b, b, a + SIDES, b + SIDES]);
    }
}

/// Add the weather to an app that draws the light of the hour.
pub(crate) fn install(app: &mut App) {
    use ambition_platformer2d_shared_tangle::lifecycle::session_world_exists;
    app.init_resource::<RoomSkies>().init_resource::<DryViews>().init_resource::<AskedSky>().init_resource::<Rooflines>();
    app.add_systems(
        Update,
        (
            read_the_skies.run_if(daylight_is_stated).before(super::daylight::light_the_world),
            chalk::paint
                .run_if(any_with_component::<chalk::Picture>)
                .after(read_the_skies),
            draw_the_weather
                .run_if(weather_is_drawn)
                .run_if(session_world_exists.or_else(any_with_component::<RainDrawing>))
                .after(read_the_skies)
                .after(super::ViewCameraSet)
                .after(crate::rendering::BodyOwnedDrawableSync),
            sound::hear_the_weather.run_if(session_world_exists).after(draw_the_weather),
            super::wind::sway_the_props
                .run_if(any_with_component::<super::wind::SwayingProp>)
                .after(read_the_skies)
                .after(super::ViewCameraSet),
        ),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The player's flash setting decides what a strike does to the light.
    #[test]
    fn a_strike_flashes_as_the_player_set_it() {
        let strike = Strike { slot: 1, at: 0.0, far: 0.0, side: 0.5 };
        let over = |setting| (0..100).map(|n| flash(n as f32 * 0.01, &strike, setting)).collect::<Vec<_>>();
        let peaks = |light: &[f32]| light.windows(3).filter(|w| w[1] > w[0] && w[1] >= w[2]).count();
        let (on, reduced) = (over(FlashIntensity::On), over(FlashIntensity::Reduced));
        assert_eq!((peaks(&on), peaks(&reduced)), (2, 1));
        assert!(reduced.iter().all(|light| *light <= 0.45) && *on.last().unwrap() == 0.0);
        assert!(over(FlashIntensity::Off).iter().all(|light| *light == 0.0));
    }

    /// A clear room has the light of the hour with no change.
    #[test]
    fn a_dry_room_keeps_its_light() {
        let mut skies = RoomSkies::default();
        let (room, light) = (LiveRoomInstance::ACTIVATION, Vec3::new(0.4, 0.5, 0.9));
        assert_eq!(skies.light(room, light), light);
        skies.open.insert(room, RoomSky { sky: Sky::STORM, ..default() });
        assert!(skies.light(room, light).cmplt(light).all());
        skies.open.insert(room, RoomSky { sky: Sky::STORM, flash: 1.0, ..default() });
        assert!(skies.light(room, Vec3::splat(0.1)).cmpgt(Vec3::splat(0.4)).all());
    }
}
