//! The lights of a room drawn per pixel on the GPU: what the dark room's veil
//! (`darkness`) and the night's lamps (`daylight`) both read.
//!
//! Each light is a row of a uniform (where it is, how far it reaches, how
//! strong, its colour, and the way of a beam). A light passes through the
//! ground and fades with distance: a shadow with an edge does not suit the art.

use bevy::prelude::*;
use bevy::render::render_resource::ShaderType;

use ambition_platformer2d_shared_tangle::gameplay_presentation::{CastsLight, LightBeam};
use ambition_platformer2d_world::rooms::RoomSpec;

/// One light, in Bevy world units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lamp {
    pub at: Vec2,
    pub radius: f32,
    pub intensity: f32,
    /// Color channels in the material's color space.
    pub color: [f32; 3],
    /// The way of a beam (x, y), half its width at the lens, and how much each
    /// half gets wider for each unit of way. Zero for a round light.
    pub beam: Vec4,
}

/// A lamp that an entity casts ([`CastsLight`]), as a beam when it has one.
pub(crate) fn cast_lamp(at: &GlobalTransform, cast: &CastsLight, beam: Option<&LightBeam>, color: [f32; 3]) -> Lamp {
    let beam = beam.map_or(Vec4::ZERO, |beam| {
        let way = at.affine().transform_vector3(Vec3::X).truncate().normalize_or(Vec2::X);
        Vec4::new(way.x, way.y, beam.lens.max(1.0), beam.spread.max(0.0))
    });
    Lamp { at: at.translation().truncate(), radius: cast.radius, intensity: cast.intensity, color, beam }
}

impl Lamp {
    /// How much of the light goes to `p`: all of it for a round lamp. Keep it
    /// equal to `beam_part` in `lamps.wgsl`.
    pub(crate) fn beam_part(&self, p: Vec2) -> f32 {
        if self.beam.z <= 0.0 {
            return 1.0;
        }
        let (way, offset) = (self.beam.xy(), p - self.at);
        let (along, across) = (offset.dot(way), offset.perp_dot(way).abs());
        let smooth = |a: f32, b: f32, x: f32| {
            let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        let half = self.beam.z + along.max(0.0) * self.beam.w;
        (1.0 - smooth(0.0, 1.0, across / half)) * smooth(-self.beam.z, self.beam.z, along)
    }
}

/// What an editor changed of one light or sound of a room, not saved.
pub struct SourceDraft<T> {
    /// Its id in the room, or that of a new one.
    pub id: String,
    /// The source that a new one is a copy of.
    pub of: Option<String>,
    /// How far it is from where the room has it (room pixels).
    pub by: Vec2,
    pub gone: bool,
    /// Its place in the room and its values, when the editor has them all.
    pub value: Option<(Vec2, T)>,
}

/// The sources of a room (id, place, values) with the edits of `drafts`.
pub fn drafted<T: Clone>(room: Vec<(String, Vec2, T)>, drafts: &[SourceDraft<T>]) -> Vec<(String, Vec2, T)> {
    let edit = |draft: &SourceDraft<T>, was: Option<&(String, Vec2, T)>| {
        let (at, value) = draft.value.clone().or_else(|| was.map(|(_, at, value)| (*at + draft.by, value.clone())))?;
        (!draft.gone).then(|| (draft.id.clone(), at, value))
    };
    let new = drafts.iter().filter(|draft| !room.iter().any(|(id, ..)| *id == draft.id))
        .filter_map(|draft| edit(draft, room.iter().find(|(id, ..)| Some(id) == draft.of.as_ref())))
        .collect::<Vec<_>>();
    room.iter().filter_map(|row| match drafts.iter().find(|draft| draft.id == row.0) {
        Some(draft) => edit(draft, Some(row)),
        None => Some(row.clone()),
    }).chain(new).collect()
}

/// Draft values for one room. These values change only the picture.
#[derive(Resource, Default)]
pub struct RoomVisualPreview {
    pub room: String,
    /// The place of each lamp is that of its draft.
    pub lamps: Vec<SourceDraft<Lamp>>,
    pub darkness: Option<u8>,
    pub ambient: Option<Color>,
    pub sky: Option<ambition_time::weather::Sky>,
    pub mote_opacity: Option<f32>,
}

/// The lamps a room places (`LightSource`), in the room's order.
pub(crate) fn room_lamps(spec: &RoomSpec, preview: Option<&RoomVisualPreview>) -> Vec<Lamp> {
    let room = spec.lights.iter().map(|light| {
        let at = Vec2::new(light.payload.position.x, light.payload.position.y);
        (light.id.clone(), at, Lamp {
            at,
            radius: light.payload.radius,
            intensity: light.payload.intensity,
            color: light.payload.color,
            beam: Vec4::ZERO,
        })
    }).collect();
    drafted(room, preview.filter(|p| p.room == spec.id).map_or(&[], |p| p.lamps.as_slice()))
        .into_iter()
        .map(|(_, at, lamp)| Lamp {
            at: ambition_platformer2d_core::config::world_to_bevy(&spec.world, ambition_platformer2d_core::Vec2::new(at.x, at.y), 0.0).truncate(),
            ..lamp
        })
        .collect()
}

/// The most lights drawn at once. Past it, the nearest the view's centre.
pub const MAX_LAMPS: usize = 64;

/// The lights in view, as the shader reads them.
#[derive(ShaderType, Clone, Debug, PartialEq)]
pub struct LampsUniform {
    /// Per light: its place (x, y, world units), its radius and its intensity.
    pub at: [Vec4; MAX_LAMPS],
    /// Per light: its colour.
    pub color: [Vec4; MAX_LAMPS],
    /// Per light: [`Lamp::beam`].
    pub beam: [Vec4; MAX_LAMPS],
    pub count: u32,
    /// How many of the last of them a player carries.
    pub carried: u32,
}

impl Default for LampsUniform {
    fn default() -> Self {
        Self { at: [Vec4::ZERO; MAX_LAMPS], color: [Vec4::ZERO; MAX_LAMPS], beam: [Vec4::ZERO; MAX_LAMPS], count: 0, carried: 0 }
    }
}

/// Loads the shader library (`lamps.wgsl`) the lamps' materials import.
pub struct LampsPlugin;

impl Plugin for LampsPlugin {
    fn build(&self, app: &mut App) {
        bevy::shader::load_shader_library!(app, "lamps.wgsl");
    }
}

/// The lights of `lamps` that reach into the rectangle about `center` of
/// `size`, at most [`MAX_LAMPS`] (the nearest its centre), in their order.
pub fn pack(lamps: &[Lamp], center: Vec2, size: Vec2) -> LampsUniform {
    let half = size / 2.0;
    let mut seen: Vec<usize> = (0..lamps.len())
        .filter(|&n| {
            let lamp = &lamps[n];
            let r = lamp.radius.max(1.0);
            lamp.intensity > 0.0
                && (lamp.at.x - center.x).abs() < half.x + r
                && (lamp.at.y - center.y).abs() < half.y + r
        })
        .collect();
    if seen.len() > MAX_LAMPS {
        seen.sort_by(|a, b| lamps[*a].at.distance_squared(center).total_cmp(&lamps[*b].at.distance_squared(center)));
        seen.truncate(MAX_LAMPS);
        seen.sort_unstable();
    }
    let mut uniform = LampsUniform { count: seen.len() as u32, ..LampsUniform::default() };
    for (slot, &n) in seen.iter().enumerate() {
        let lamp = &lamps[n];
        uniform.at[slot] = Vec4::new(lamp.at.x, lamp.at.y, lamp.radius.max(1.0), lamp.intensity.clamp(0.0, 1.0));
        uniform.color[slot] = Vec3::from(lamp.color).extend(0.0);
        uniform.beam[slot] = lamp.beam;
    }
    uniform
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_lights_that_reach_the_view_are_drawn() {
        let lamp = |x: f32| Lamp { at: Vec2::new(x, 0.0), radius: 100.0, intensity: 1.0, color: [1.0, 0.5, 0.25], beam: Vec4::ZERO };
        let uniform = pack(&[lamp(0.0), lamp(5_000.0), lamp(-450.0)], Vec2::ZERO, Vec2::new(800.0, 600.0));
        assert_eq!(uniform.count, 2, "the far lamp is out of view");
        assert_eq!(uniform.at[1].x, -450.0, "a lamp just past the edge still lights into it");
    }

    #[test]
    fn a_beam_lights_ahead_of_its_lens_with_soft_sides() {
        let cast = CastsLight { radius: 200.0, intensity: 1.0, color: [1.0; 3] };
        let to_the_left = GlobalTransform::from(Transform::from_rotation(Quat::from_rotation_z(std::f32::consts::PI)));
        let lamp = cast_lamp(&to_the_left, &cast, Some(&LightBeam { lens: 5.0, spread: 0.5 }), cast.color);
        assert!(lamp.beam_part(Vec2::new(-100.0, 0.0)) > 0.99, "ahead");
        assert_eq!(lamp.beam_part(Vec2::new(100.0, 0.0)), 0.0, "behind");
        let side = |y: f32| lamp.beam_part(Vec2::new(-100.0, y));
        assert!(side(10.0) > side(30.0) && side(30.0) > side(50.0) && side(50.0) > 0.0 && side(56.0) == 0.0);
    }
}
