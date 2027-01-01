//! Water on the alpha edge of the current picture.
use super::*;
use crate::rendering::{
    actors::rigged::{RiggedDriveSet, RiggedPresentedBy},
    body_image::{BodyImageReader, BodySurfaceOverlay},
    hit_flash::PresentedFlash,
    planar_mesh::{PlanarUnitQuad, install_planar_material},
};
use ambition_persistence::settings::RainOnBodies;
use ambition_sprite_sheet::character::rigged::{ComposedBodyDemand, ComposedBodyDemandSet};
use bevy::{
    mesh::MeshTag, render::render_resource::AsBindGroup, shader::ShaderRef,
    sprite_render::Material2d,
};

const SHADER: &str = "embedded://ambition_render/rendering/rain/on_bodies.wgsl";
const MARGIN: f32 = 16.0;

#[derive(Asset, AsBindGroup, TypePath, Debug, Clone, PartialEq)]
pub(crate) struct RainOnBodyMaterial {
    #[uniform(0)]
    uv_rect: Vec4,
    #[uniform(1)]
    size: Vec4,
    #[texture(2)]
    #[sampler(3)]
    page: Handle<Image>,
    #[uniform(4)]
    seed: Vec4,
}

impl Material2d for RainOnBodyMaterial {
    fn vertex_shader() -> ShaderRef {
        SHADER.into()
    }
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

#[cfg(feature = "card_view")]
impl crate::rendering::card_view::CardMaterialSource for RainOnBodyMaterial {
    fn draws_on_card(
        &self,
        body: Option<crate::rendering::card_view::CardBodyRepresentation>,
        part: Option<usize>,
    ) -> bool {
        use crate::rendering::card_view::CardBodyRepresentation::RiggedParts;
        part.is_none() && !matches!(body, Some(RiggedParts))
    }
}

pub(super) fn enabled(quality: Option<&ResolvedVisualQuality>) -> bool {
    quality.is_some_and(|q| {
        q.budget.rain_on_bodies == RainOnBodies::Drawn && q.budget.shaders.allow_showcase_materials
    })
}

#[derive(Clone, Copy, Default)]
struct Water {
    soak: f32,
    fall: f32,
}

impl Water {
    fn advance(&mut self, fall: f32, submerged: bool, dt: f32) {
        if submerged {
            self.soak = 1.0;
            self.fall = 0.0;
            return;
        }
        self.fall += (fall - self.fall).clamp(-4.0 * dt, 4.0 * dt);
        self.soak = (self.soak + dt * if fall > 0.0 { fall / 4.0 } else { -0.05 }).clamp(0.0, 1.0);
    }

    fn tag(self, slant: f32, bright: f32, rotation: f32) -> MeshTag {
        let angle = Vec2::new(slant, 1.0).to_angle() + rotation;
        let byte = |n: f32| (n * 255.0).round() as u8;
        MeshTag(u32::from_le_bytes([
            byte(self.soak),
            byte(self.fall),
            (angle * (256.0 / std::f32::consts::TAU)).round() as i32 as u8,
            byte(bright * 0.5),
        ]))
    }
}

#[derive(Clone, Copy)]
struct Exposure {
    distance: f32,
    slant: f32,
    bright: f32,
    prop: bool,
}

#[derive(Resource, Default)]
pub(super) struct Wet {
    pub(super) multiple_views: bool,
    water: HashMap<Entity, Water>,
    visible: HashMap<Entity, Exposure>,
    selected: Vec<Entity>,
    drawn: HashMap<Entity, (Entity, Handle<RainOnBodyMaterial>)>,
}

impl Wet {
    pub(super) fn draws(&self, body: Entity) -> bool {
        self.drawn.contains_key(&body)
    }

    // Each view can see the same picture. Advance its clock only once.
    pub(super) fn see(
        &mut self,
        entity: Entity,
        distance: f32,
        prop: bool,
        fall: f32,
        submerged: bool,
        slant: f32,
        bright: f32,
        dt: f32,
    ) {
        if let Some(view) = self.visible.get_mut(&entity) {
            view.distance = view.distance.min(distance);
            return;
        }
        if submerged || fall > 0.0 {
            self.water.entry(entity).or_default().advance(fall, submerged, dt);
        } else if let Some(water) = self.water.get_mut(&entity) {
            water.advance(0.0, false, dt);
        } else if !self.multiple_views {
            return;
        }
        // In split screen a dry sample also takes precedence over later views.
        self.visible.insert(
            entity,
            Exposure {
                distance,
                slant,
                bright,
                prop,
            },
        );
    }
}

// Read the last cover sample before the rig chooses its representation.
fn request(
    mut wet: ResMut<Wet>,
    quality: Option<Res<ResolvedVisualQuality>>,
    time: ambition_time::PresentationTime,
    mut demand: Option<ResMut<ComposedBodyDemand>>,
    bodies: Query<Has<RiggedPresentedBy>>,
    ids: Query<&ambition_platformer2d_shared_tangle::sim_id::SimId>,
) {
    let wet = &mut *wet;
    wet.selected.clear();
    if !enabled(quality.as_deref()) {
        wet.visible.clear();
        wet.water.clear();
        return;
    }
    wet.water.retain(|entity, water| {
        if !bodies.contains(*entity) {
            return false;
        }
        if !wet.visible.contains_key(entity) {
            water.advance(0.0, false, time.scaled_dt());
        }
        water.soak > 0.01 || water.fall > 0.01
    });
    wet.selected.extend(
        wet.visible
            .keys()
            .filter(|id| wet.water.contains_key(*id))
            .copied(),
    );
    wet.selected.sort_unstable_by(|a, b| {
        wet.visible[a]
            .distance
            .total_cmp(&wet.visible[b].distance)
            .then_with(|| ids.get(*a).ok().cmp(&ids.get(*b).ok()))
            .then(a.cmp(b))
    });
    // A small change in distance must not switch a rig between parts and
    // one image on each frame. Give a wet body up to two places of priority.
    for i in 1..wet.selected.len() {
        if !wet.drawn.contains_key(&wet.selected[i]) {
            continue;
        }
        for j in (i.saturating_sub(2)..i).rev() {
            if wet.drawn.contains_key(&wet.selected[j]) {
                break;
            }
            wet.selected.swap(j, j + 1);
        }
    }
    let mut counts = [0; 2];
    let mut rigs = 0;
    wet.selected.retain(|id| {
        let count = &mut counts[usize::from(wet.visible[id].prop)];
        if *count >= 24 {
            return false;
        }
        if bodies.get(*id).unwrap_or(false)
            && !demand
                .as_ref()
                .is_some_and(|requests| requests.is_declared(*id))
        {
            if rigs >= 12 {
                return false;
            }
            if let Some(demand) = &mut demand {
                demand.declare(*id);
            }
            rigs += 1;
        }
        *count += 1;
        true
    });
}

fn draw(
    mut commands: Commands,
    mut wet: ResMut<Wet>,
    bodies: BodyImageReader,
    flashes: Query<&PresentedFlash>,
    quad: Res<PlanarUnitQuad>,
    mut materials: ResMut<Assets<RainOnBodyMaterial>>,
) {
    let wet = &mut *wet;
    let mut old = std::mem::take(&mut wet.drawn);
    for &body in &wet.selected {
        if flashes.get(body).is_ok_and(|flash| flash.transit > 0.0) {
            continue;
        }
        let Some(image) = bodies.get(body).filter(|image| image.opacity >= 0.05) else {
            continue;
        };
        let exposure = wet.visible[&body];
        let mut at = image.overlay_transform(1.2);
        let size = at.scale.truncate().abs();
        if size.min_element() <= 0.0 {
            continue;
        }
        let rotation = at.rotation.to_euler(EulerRot::XYZ).2;
        let down = Vec2::from_angle(rotation).rotate(Vec2::Y);
        let look = RainOnBodyMaterial {
            uv_rect: image.region.uv_rect(),
            size: Vec4::new(size.x, size.y, MARGIN, f32::from(image.flip_bits())),
            seed: Vec4::new((body.to_bits() % 4093) as f32, 1.0, down.x, down.y),
            page: image.image,
        };
        at.scale += at.scale.signum() * Vec3::new(2.0 * MARGIN, 2.0 * MARGIN, 0.0);
        let tag = wet.water[&body].tag(exposure.slant, exposure.bright, rotation);
        let draw = if let Some((entity, handle)) = old.remove(&body) {
            if materials.get(&handle) != Some(&look) {
                if let Some(mut material) = materials.get_mut(&handle) {
                    *material = look;
                }
            }
            commands.entity(entity).insert((at, tag));
            (entity, handle)
        } else {
            let material = materials.add(look);
            let entity = commands
                .spawn((
                    quad.prepare(material.clone()),
                    at,
                    tag,
                    Visibility::Visible,
                    BodySurfaceOverlay::for_body(body),
                    Name::new("Surface rain"),
                ))
                .id();
            (entity, material)
        };
        wet.drawn.insert(body, draw);
    }
    for (_, (entity, _)) in old {
        commands.entity(entity).try_despawn();
    }
    wet.visible.clear();
}

fn warm(
    mut commands: Commands,
    mut materials: ResMut<Assets<RainOnBodyMaterial>>,
    quad: Res<PlanarUnitQuad>,
) {
    commands.spawn((
        quad.prepare(materials.add(RainOnBodyMaterial {
            uv_rect: Vec4::ZERO,
            size: Vec4::ONE,
            seed: Vec4::ZERO,
            page: Handle::default(),
        })),
        NoFrustumCulling,
        Name::new("Warm the rain material"),
    ));
}

pub(crate) fn install(app: &mut App) {
    bevy::asset::embedded_asset!(app, "on_bodies.wgsl");
    install_planar_material::<RainOnBodyMaterial>(app);
    app.init_resource::<Wet>()
        .add_systems(Startup, warm)
        .add_systems(
            Update,
            (
                request.in_set(ComposedBodyDemandSet),
                draw.after(request)
                    .after(RiggedDriveSet)
                    .before(draw_the_weather)
                    .in_set(ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::PresentationVisualSync),
            ),
        );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_view_supplies_cover_and_the_nearest_supplies_distance() {
        let mut wet = Wet { multiple_views: true, ..default() };
        let body = Entity::PLACEHOLDER;
        wet.see(body, 9.0, false, 0.0, false, 0.0, 1.0, 0.1);
        wet.see(body, 4.0, false, 1.0, false, 0.0, 1.0, 0.1);
        assert!(!wet.water.contains_key(&body));
        assert_eq!(wet.visible[&body].distance, 4.0);
    }

    #[test]
    fn a_roof_stops_the_rain_before_the_coat_drips_dry() {
        let mut water = Water::default();
        water.advance(1.0, false, 4.0);
        water.advance(0.0, false, 0.1);
        assert!(water.fall > 0.0 && water.fall < 1.0);
        water.advance(0.0, false, 0.2);
        assert_eq!(water.fall, 0.0);
        assert!(water.soak > 0.0);
        water.advance(0.0, false, 21.0);
        assert_eq!(water.soak, 0.0);
        water.advance(1.0, true, 0.1);
        assert_eq!((water.soak, water.fall), (1.0, 0.0));
    }
}
