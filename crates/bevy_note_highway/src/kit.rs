//! The meshes and materials that one track draws with.

use bevy::platform::collections::HashMap;
use bevy::prelude::*;

use crate::geometry::{self, GemShape};
use crate::look::{HighwayLook, NoteStyle};
use crate::textures;

/// Steps of a fade. A material has one opacity, so a fade has a material for
/// each step.
pub(crate) const FADES: usize = 10;
/// Shapes of flame, and of lightning.
pub(crate) const FORMS: usize = 4;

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
const BOARD_BIAS: f32 = -6000.0;
const CURRENT_BIAS: f32 = -5000.0;
const LINE_BIAS: f32 = -4000.0;
const LIGHT_BIAS: f32 = -3000.0;
const TAIL_BIAS: f32 = -2000.0;
const GLOW_BIAS: f32 = -1000.0;

pub(crate) struct Lane {
    pub tail: Handle<Mesh>,
    pub fading_tail: Handle<Mesh>,
    pub splinter: Handle<Mesh>,
    /// The upright light of a hit, in the prism style.
    pub blade: Fade,
    /// Each button has its own, since it lights when it is pressed.
    pub button: Handle<StandardMaterial>,
    pub glow: Fade,
    /// The circle that a hit sends out.
    pub ring: Fade,
    /// The light down the lane while it is pressed. Black is out.
    pub light: Handle<StandardMaterial>,
}

/// The gems of one lane.
pub(crate) type Gems = HashMap<GemShape, Handle<Mesh>>;

#[derive(Component)]
pub(crate) struct Kit {
    pub style: NoteStyle,
    pub lanes: Vec<Lane>,
    pub gems: Vec<Gems>,
    /// The same shapes in the star colour.
    pub star: Lane,
    /// The star-coloured gems of each lane. Each keeps a band of its lane's
    /// colour.
    pub star_gems: Vec<Gems>,
    /// The same shapes in grey, for a missed note.
    pub dead: Lane,
    pub dead_gems: Vec<Gems>,
    pub targets: Vec<Handle<Mesh>>,
    pub buttons: Vec<Handle<Mesh>>,
    /// The shape of the light that a hit sends out.
    pub rings: Vec<Handle<Mesh>>,
    /// The disc and jets round a crystal that gives quasar power.
    pub quasar: Handle<Mesh>,
    pub board: Handle<Mesh>,
    pub board_material: Handle<StandardMaterial>,
    pub lines: Handle<Mesh>,
    pub rails: Handle<Mesh>,
    pub rail_material: Handle<StandardMaterial>,
    /// One unit wide, flat on the track.
    pub plate: Handle<Mesh>,
    /// One unit wide and high, on its lower edge, toward the player.
    pub upright: Handle<Mesh>,
    pub gem: Fade,
    pub line: Fade,
    pub tail: Handle<StandardMaterial>,
    pub held_tail: Handle<StandardMaterial>,
    pub flame: [Fade; FORMS],
    pub star_flame: [Fade; FORMS],
    pub rail_lights: Handle<Mesh>,
    pub rail_light: Handle<StandardMaterial>,
    pub lane_light: Handle<Mesh>,
    /// The bar across the track at the fret targets.
    pub strike: Handle<StandardMaterial>,
    /// The quasar power's current on the board.
    pub current: Handle<StandardMaterial>,
    /// The light that goes up the track when the quasar power starts.
    pub wave: Handle<StandardMaterial>,
    pub bolts: [Handle<Mesh>; FORMS],
    pub bolt: Handle<StandardMaterial>,
}

impl Kit {
    #[allow(clippy::too_many_lines)]
    pub(crate) fn new(look: &HighwayLook, lanes: usize, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, images: &mut Assets<Image>) -> Self {
        let glow = images.add(textures::glow());
        let ring = images.add(textures::ring());
        let blade = images.add(textures::blade());
        let style = look.style;
        let count = lanes;
        // Light that is added to what is behind it. Black is no light.
        let light = |color: Color, picture: Option<Handle<Image>>, depth_bias: f32| StandardMaterial {
            base_color: color,
            base_color_texture: picture,
            alpha_mode: AlphaMode::Add,
            cull_mode: None,
            unlit: true,
            depth_bias,
            ..default()
        };
        let mut lane = |color: Color| Lane {
            tail: meshes.add(tail(style, false, color)),
            fading_tail: meshes.add(tail(style, true, color)),
            splinter: meshes.add(geometry::splinter(color)),
            blade: Fade::new(materials, |opacity| light(Color::from(color.to_linear().mix(&LinearRgba::WHITE, 0.2) * opacity * 2.2), Some(blade.clone()), 0.0)),
            button: materials.add(StandardMaterial { base_color: color.darker(0.15), perceptual_roughness: 0.35, ..default() }),
            glow: Fade::new(materials, |opacity| light(Color::from(color.to_linear() * opacity * 1.3), Some(glow.clone()), GLOW_BIAS)),
            ring: Fade::new(materials, |opacity| light(Color::from(color.to_linear() * opacity * 1.6), Some(ring.clone()), GLOW_BIAS)),
            light: materials.add(light(Color::BLACK, None, LIGHT_BIAS)),
        };
        let (own, star) = ((0..lanes).map(|i| lane(look.lanes[i % look.lanes.len()])).collect(), lane(look.star));
        let grey = Color::srgb(0.30, 0.30, 0.33);
        let dead = lane(grey);
        // Gems with a body colour and a band colour for each lane.
        let mut gems = |colors: &dyn Fn(Color) -> (Color, Option<Color>)| -> Vec<Gems> {
            (0..count)
                .map(|lane| {
                    let (body, band) = colors(look.lanes[lane % look.lanes.len()]);
                    let cut = |shape| match style {
                        NoteStyle::Prism => geometry::crystal(shape, lane, count, body, band.unwrap_or(body)),
                        NoteStyle::Classic => geometry::gem(shape, body, band),
                    };
                    GemShape::ALL.into_iter().map(|shape| (shape, meshes.add(cut(shape)))).collect()
                })
                .collect()
        };
        let own_gems = gems(&|own| (own, None));
        let star_gems = gems(&|own| (look.star, Some(own)));
        let dead_gems = gems(&|_| (grey, None));
        let plate = meshes.add(Plane3d::new(Vec3::Y, Vec2::splat(0.5)));
        let targets = (0..count)
            .map(|lane| {
                let color = look.lanes[lane % look.lanes.len()];
                meshes.add(match style {
                    NoteStyle::Prism => geometry::crystal_target(lane, count, color),
                    NoteStyle::Classic => geometry::target_ring(color),
                })
            })
            .collect();
        let buttons = (0..count)
            .map(|lane| {
                meshes.add(match style {
                    NoteStyle::Prism => geometry::crystal_button(lane, count),
                    NoteStyle::Classic => geometry::target_button(),
                })
            })
            .collect();
        let rings = (0..count)
            .map(|lane| match style {
                NoteStyle::Prism => meshes.add(geometry::crystal_ring(lane, count)),
                NoteStyle::Classic => plate.clone(),
            })
            .collect();
        let board = match style {
            NoteStyle::Prism => textures::lattice,
            NoteStyle::Classic => textures::board,
        };
        let (near, far) = (NEAR_END, -look.length);
        let fade_from = far * 0.6;
        let width = lanes as f32;
        let far_light = -look.length * 0.42;
        let mut flames = |picture: fn(u32) -> Image, tint: LinearRgba| -> [Fade; FORMS] {
            std::array::from_fn(|form| {
                let picture = images.add(picture(form as u32));
                Fade::new(materials, |opacity| light(Color::from(tint * opacity), Some(picture.clone()), 0.0))
            })
        };
        let flame = flames(textures::flame, LinearRgba::WHITE);
        let star_flame = flames(textures::pale_flame, look.star.to_linear() * 1.5);
        Self {
            style,
            lanes: own,
            gems: own_gems,
            star,
            star_gems,
            dead,
            dead_gems,
            targets,
            buttons,
            rings,
            quasar: meshes.add(geometry::quasar()),
            board: meshes.add(geometry::board(width, near, far, fade_from)),
            board_material: materials.add(StandardMaterial {
                base_color_texture: Some(look.board.clone().unwrap_or_else(|| images.add(board()))),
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
            plate,
            upright: meshes.add(Rectangle::new(1.0, 1.0).mesh().build().translated_by(Vec3::Y * 0.5)),
            gem: Fade::new(materials, |opacity| StandardMaterial {
                base_color: Color::WHITE.with_alpha(opacity),
                perceptual_roughness: 0.2,
                reflectance: 0.85,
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
            flame,
            star_flame,
            rail_lights: meshes.add(geometry::rail_lights(width, near, far, fade_from)),
            rail_light: materials.add(light(Color::BLACK, None, LIGHT_BIAS)),
            lane_light: meshes.add(geometry::lane_light(far_light)),
            strike: materials.add(light(Color::BLACK, None, LIGHT_BIAS)),
            current: materials.add(light(Color::BLACK, Some(images.add(textures::current())), CURRENT_BIAS)),
            wave: materials.add(light(Color::BLACK, Some(images.add(textures::wave())), GLOW_BIAS)),
            bolts: std::array::from_fn(|form| meshes.add(geometry::bolt(far * 0.8, form as u32 + 1, look.star))),
            bolt: materials.add(light(Color::BLACK, None, 0.0)),
        }
    }
}

fn tail(style: NoteStyle, fades: bool, color: Color) -> Mesh {
    match style {
        NoteStyle::Prism => geometry::beam_tail(fades, color),
        NoteStyle::Classic => geometry::tail(0.17, fades, color),
    }
}

/// How far the track goes toward the player from the fret targets.
pub(crate) const NEAR_END: f32 = 1.6;
