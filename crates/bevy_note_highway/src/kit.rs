//! The meshes and materials that one track draws with.

use bevy::platform::collections::HashMap;
use bevy::prelude::*;

use crate::geometry::{self, GemShape};
use crate::look::HighwayLook;
use crate::textures;

/// Steps of a fade. A material has one opacity, so a fade has a material for
/// each step.
pub(crate) const FADES: usize = 10;

#[derive(Clone)]
pub(crate) struct Fade([Handle<StandardMaterial>; FADES]);

impl Fade {
    /// `make` is given the opacity of each step.
    fn new(materials: &mut Assets<StandardMaterial>, make: impl Fn(f32) -> StandardMaterial) -> Self {
        Self(std::array::from_fn(|step| materials.add(make((step + 1) as f32 / FADES as f32))))
    }

    /// The material nearest `opacity`, or none for a thing not to be drawn.
    pub(crate) fn at(&self, opacity: f32) -> Option<&Handle<StandardMaterial>> {
        ((opacity.clamp(0.0, 1.0) * FADES as f32).round() as usize).checked_sub(1).map(|step| &self.0[step])
    }
}

/// How early a flat part draws, before what stands on it. The transparent
/// pass sorts by distance to a part's middle, and the board's middle is
/// nearer than half of the notes on it.
const BOARD_BIAS: f32 = -4000.0;
const LINE_BIAS: f32 = -3000.0;
const TAIL_BIAS: f32 = -2000.0;
const GLOW_BIAS: f32 = -1000.0;

pub(crate) struct Lane {
    pub gems: HashMap<GemShape, Handle<Mesh>>,
    pub tail: Handle<Mesh>,
    pub fading_tail: Handle<Mesh>,
    pub ring: Handle<Mesh>,
    /// Each button has its own, since it lights when it is pressed.
    pub button: Handle<StandardMaterial>,
    pub glow: Fade,
}

#[derive(Component)]
pub(crate) struct Kit {
    pub lanes: Vec<Lane>,
    /// The same shapes in the star colour.
    pub star: Lane,
    /// The same shapes in grey, for a missed note.
    pub dead: Lane,
    pub board: Handle<Mesh>,
    pub board_material: Handle<StandardMaterial>,
    pub lines: Handle<Mesh>,
    pub rails: Handle<Mesh>,
    pub rail_material: Handle<StandardMaterial>,
    pub button: Handle<Mesh>,
    /// One unit wide, flat on the track.
    pub plate: Handle<Mesh>,
    /// One unit wide and high, on its lower edge, toward the player.
    pub upright: Handle<Mesh>,
    pub gem: Fade,
    pub line: Fade,
    pub tail: Handle<StandardMaterial>,
    pub held_tail: Handle<StandardMaterial>,
    pub flame: Fade,
}

impl Kit {
    pub(crate) fn new(look: &HighwayLook, lanes: usize, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, images: &mut Assets<Image>) -> Self {
        let glow = images.add(textures::glow());
        let mut lane = |color: Color| Lane {
            gems: [GemShape::Strum, GemShape::HammerOn, GemShape::Star].into_iter().map(|shape| (shape, meshes.add(geometry::gem(shape, color)))).collect(),
            tail: meshes.add(geometry::tail(0.17, false, color)),
            fading_tail: meshes.add(geometry::tail(0.17, true, color)),
            ring: meshes.add(geometry::target_ring(color)),
            button: materials.add(StandardMaterial { base_color: color.darker(0.15), perceptual_roughness: 0.35, ..default() }),
            glow: Fade::new(materials, |opacity| StandardMaterial {
                base_color: Color::from(color.to_linear() * opacity),
                base_color_texture: Some(glow.clone()),
                alpha_mode: AlphaMode::Add,
                unlit: true,
                depth_bias: GLOW_BIAS,
                ..default()
            }),
        };
        let (own, star) = ((0..lanes).map(|i| lane(look.lanes[i % look.lanes.len()])).collect(), lane(look.star));
        let dead = lane(Color::srgb(0.30, 0.30, 0.33));
        let (near, far) = (NEAR_END, -look.length);
        let fade_from = far * 0.6;
        let width = lanes as f32;
        let flame = look.flame.clone().unwrap_or_else(|| images.add(textures::flame()));
        Self {
            lanes: own,
            star,
            dead,
            board: meshes.add(geometry::board(width, near, far, fade_from)),
            board_material: materials.add(StandardMaterial {
                base_color_texture: Some(look.board.clone().unwrap_or_else(|| images.add(textures::board()))),
                perceptual_roughness: 0.38,
                alpha_mode: AlphaMode::Blend,
                depth_bias: BOARD_BIAS,
                ..default()
            }),
            lines: meshes.add(geometry::lane_lines(lanes, near, far, fade_from, Color::srgba(0.75, 0.78, 0.88, 0.55))),
            rails: meshes.add(geometry::rails(width, near, far, fade_from, look.rail)),
            rail_material: materials.add(StandardMaterial {
                metallic: 0.25,
                perceptual_roughness: 0.3,
                alpha_mode: AlphaMode::Blend,
                depth_bias: LINE_BIAS,
                ..default()
            }),
            button: meshes.add(geometry::target_button()),
            plate: meshes.add(Plane3d::new(Vec3::Y, Vec2::splat(0.5))),
            upright: meshes.add(Rectangle::new(1.0, 1.0).mesh().build().translated_by(Vec3::Y * 0.5)),
            gem: Fade::new(materials, |opacity| StandardMaterial {
                base_color: Color::WHITE.with_alpha(opacity),
                perceptual_roughness: 0.28,
                reflectance: 0.7,
                alpha_mode: if opacity >= 1.0 { AlphaMode::Opaque } else { AlphaMode::Blend },
                ..default()
            }),
            line: Fade::new(materials, |opacity| StandardMaterial {
                base_color: Color::srgba(0.85, 0.88, 1.0, opacity),
                alpha_mode: AlphaMode::Blend,
                unlit: true,
                depth_bias: LINE_BIAS,
                ..default()
            }),
            tail: materials.add(StandardMaterial { alpha_mode: AlphaMode::Blend, unlit: true, depth_bias: TAIL_BIAS, ..default() }),
            held_tail: materials.add(StandardMaterial {
                base_color: Color::linear_rgb(2.6, 2.6, 2.6),
                alpha_mode: AlphaMode::Add,
                unlit: true,
                depth_bias: TAIL_BIAS,
                ..default()
            }),
            flame: Fade::new(materials, |opacity| StandardMaterial {
                base_color: Color::linear_rgb(opacity, opacity, opacity),
                base_color_texture: Some(flame.clone()),
                alpha_mode: AlphaMode::Add,
                cull_mode: None,
                unlit: true,
                ..default()
            }),
        }
    }
}

/// How far the track goes toward the player from the fret targets.
pub(crate) const NEAR_END: f32 = 1.6;
