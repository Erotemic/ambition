use ambition_platformer2d::engine_core as ae;
use ambition_platformer2d::platformer::lifecycle::LiveRooms;
use ambition_platformer2d::render::rendering::planar_mesh::PreparedPlanarMesh;
use bevy::sprite_render::ColorMaterial;
use ambition_platformer2d::vfx::vfx::{BreakMotion, Fracture, FractureStyle, FractureVisual, VfxMessage, VfxWriter};
use ambition_platformer2d::vfx::fracture_material::FractureMaterials;
use ambition_platformer2d::world::governing_rules::RulesOf;
use ambition_platformer2d::world::physics::motion::DebrisMotion;
use bevy::prelude::*;

#[derive(Clone, Debug)]
pub(super) struct Preview {
    pub(super) tick: u64,
    pub(super) fracture: Fracture,
    style: Option<FractureStyle>,
}

impl Preview {
    pub(super) fn parse(value: &str) -> Result<Self, String> {
        let bad = || "--fracture needs TICK:LOOK:X,Y,W,H:SEED[:STYLE] with positive width and height".to_owned();
        let mut fields = value.split(':');
        let tick = fields.next().ok_or_else(bad)?;
        let look = fields.next().ok_or_else(bad)?;
        let bounds = fields.next().ok_or_else(bad)?;
        let seed = fields.next().ok_or_else(bad)?;
        let style = match fields.next() {
            Some("auto") => Some(FractureStyle::Automatic),
            Some("cuts") => Some(FractureStyle::AuthoredCuts),
            Some("authored") => Some(FractureStyle::AuthoredPresentation),
            Some("particles") => Some(FractureStyle::ParticlesOnly),
            Some(_) => return Err("Fracture style must be auto, cuts, authored, or particles.".into()),
            None => None,
        };
        if fields.next().is_some() {
            return Err(bad());
        }
        let [x, y, width, height] = bounds
            .split(',')
            .map(str::parse::<f32>)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| bad())?
            .try_into()
            .map_err(|_| bad())?;
        if ![x, y, width, height].into_iter().all(f32::is_finite)
            || width <= 0.0
            || height <= 0.0
            || look.is_empty()
        {
            return Err(bad());
        }
        let tick = tick.parse().map_err(|_| bad())?;
        let center = ae::Vec2::new(x, y);
        Ok(Self {
            tick,
            style,
            fracture: Fracture::synthetic(
                (look != "-").then(|| look.to_owned()),
                ae::Aabb::new(center, ae::Vec2::new(width, height) * 0.5),
                BreakMotion::Strike {
                    contact: center - ae::Vec2::X * width * 0.5,
                    inward: ae::Vec2::X,
                },
                seed.parse().map_err(|_| bad())?,
                tick,
            ),
        })
    }
}

pub(super) fn emit_fracture_cues(
    config: Res<super::SceneCaptureConfig>,
    tick: Res<ambition_platformer2d::time::SimTick>,
    rooms: LiveRooms,
    materials: RulesOf<FractureMaterials>,
    mut effects: VfxWriter,
) {
    let Some(room) = rooms.sole() else {
        return;
    };
    for preview in config
        .fractures
        .iter()
        .filter(|preview| preview.tick == tick.0)
    {
        let mut fracture = preview.fracture.clone();
        if let Some(materials) = materials.in_live_room(Some(room)) {
            if let Some(material) = materials.resolve(None, fracture.look.as_deref(), fracture.launch_seed) {
                fracture.material = material.tuning;
            }
        }
        fracture.style = preview.style.or_else(|| {
            materials.in_live_room(Some(room))?.style_for_look(fracture.look.as_deref())
        }).unwrap_or_default();
        effects.write_in(Some(room), VfxMessage::Fracture(fracture));
    }
}

#[derive(Default)]
pub(super) struct Measurement {
    max_rigid: usize,
    max_active: usize,
    max_resting: usize,
    max_voices: usize,
    max_planar: usize,
    max_meshes: usize,
    max_materials: usize,
    max_pages: usize,
    max_accents: usize,
    max_floor: usize,
    assets_before: (usize, usize, usize),
    first: Option<u64>,
    last: Option<u64>,
}

pub(super) fn measure_live_draws(
    config: Res<super::SceneCaptureConfig>,
    tick: Res<ambition_platformer2d::time::SimTick>,
    images: Res<Assets<Image>>,
    meshes: Res<Assets<Mesh>>,
    paint: Res<Assets<ColorMaterial>>,
    voices: Option<Res<ambition_platformer2d::audio::spatial::SfxOneShots>>,
    playback: Option<Res<ambition_platformer2d::audio::SfxPlaybackState>>,
    pieces: Query<(
        &FractureVisual,
        Option<&DebrisMotion>,
        Option<&PreparedPlanarMesh<ColorMaterial>>,
        Option<&Children>,
    )>,
    child_draws: Query<&PreparedPlanarMesh<ColorMaterial>>,
    #[cfg(feature = "physics_debris")]
    floor: Query<(), With<ambition_platformer2d::world::physics::PhysicsRoomFloor>>,
    mut measurement: Local<Measurement>,
) {
    let start = config.measure_from
        .or_else(|| config.fractures.iter().map(|preview| preview.tick).min()).unwrap_or(1);
    if measurement.last == Some(tick.0) {
        return;
    }
    measurement.last = Some(tick.0);
    if tick.0 < start {
        measurement.assets_before = (images.len(), meshes.len(), paint.len());
        return;
    }
    let (mut rigid, mut planar, mut accents, mut active, mut resting) = (0, 0, 0, 0, 0);
    let mut geometry = std::collections::HashSet::new();
    let mut materials = std::collections::HashSet::new();
    let mut source_pages = std::collections::HashSet::new();
    for (stamp, motion, draw, children) in &pieces {
        if stamp.0.tick < start {
            continue;
        }
        if let Some(motion) = motion {
            rigid += usize::from(motion.is_rigid());
            resting += usize::from(motion.is_resting());
            active += usize::from(!motion.is_resting());
        }
        let draws = draw.into_iter().chain(children.into_iter().flat_map(|children| {
            children.into_iter().filter_map(|&child| child_draws.get(child).ok())
        }));
        let before = planar;
        for draw in draws {
            planar += 1;
            geometry.insert(draw.mesh.id());
            materials.insert(draw.material.id());
            if let Some(page) = paint.get(&draw.material).and_then(|entry| entry.texture.as_ref()) {
                source_pages.insert(page.id());
            }
        }
        accents += usize::from(motion.is_none() && planar == before);
    }
    #[cfg(feature = "physics_debris")]
    let floor_count = floor.iter().count();
    #[cfg(not(feature = "physics_debris"))]
    let floor_count = 0;
    if planar > 0 && measurement.first.is_none() {
        measurement.first = Some(tick.0);
    }
    let voices = voices.as_ref().map_or(0, |voices| voices.active_voice_count());
    let peaks = |state: &Measurement| (
        state.max_rigid, state.max_planar, state.max_accents, state.max_floor, state.max_active,
        state.max_resting, state.max_voices, state.max_meshes, state.max_materials, state.max_pages,
    );
    let previous = peaks(&measurement);
    measurement.max_rigid = measurement.max_rigid.max(rigid);
    measurement.max_planar = measurement.max_planar.max(planar);
    measurement.max_accents = measurement.max_accents.max(accents);
    measurement.max_floor = measurement.max_floor.max(floor_count);
    measurement.max_active = measurement.max_active.max(active);
    measurement.max_resting = measurement.max_resting.max(resting);
    measurement.max_voices = measurement.max_voices.max(voices);
    measurement.max_meshes = measurement.max_meshes.max(geometry.len());
    measurement.max_materials = measurement.max_materials.max(materials.len());
    measurement.max_pages = measurement.max_pages.max(source_pages.len());
    let peak = peaks(&measurement);
    if peak != previous || config.at_tick == Some(tick.0) {
        eprintln!(
            "fracture capture tick={} first_live={:?} rigid={} draws={} meshes={} materials={} pages={} accents={} floor={} active={} resting={} voices={} playbacks={:?} peak={:?} assets_before={:?} assets_now={:?} (images, meshes, materials)",
            tick.0, measurement.first, rigid, planar, geometry.len(), materials.len(), source_pages.len(), accents, floor_count,
            active, resting, voices, playback.as_ref().map(|state| state.accepted_playbacks), peak,
            measurement.assets_before, (images.len(), meshes.len(), paint.len()),
        );
    }
}
