//! Chalk on a vertical face. Each live placement has one wash for all views.
use super::{AlphaMode2d, PreparedPlanarMesh, RoomSkies, Tris, dice, mesh_of};
use ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance;
use ambition_sprite_sheet::prop_sheets::{ChalkLine, ChalkPicture};
use bevy::prelude::*;

struct Grain {
    a: Vec2,
    b: Vec2,
    width: f32,
    rgb: [f32; 3],
    start: f32,
    seed: u32,
}

#[derive(Component)]
pub(crate) struct Picture {
    grains: Vec<Grain>,
    half: Vec2,
    glass: bool,
    redraw: bool,
    progress: f32,
    frame: Option<u32>,
}

impl Picture {
    pub(crate) fn new(art: &ChalkPicture, size: Vec2) -> Self {
        let half = size * 0.5;
        let scale = size / Vec2::from(art.size).max(Vec2::ONE);
        let mut grains = Vec::new();
        for ChalkLine((r, g, b), width, line) in &art.lines {
            let color = Color::srgb_u8(*r, *g, *b).to_linear();
            let rgb = [color.red, color.green, color.blue];
            for ends in line.windows(2) {
                let [a, b] = [ends[0], ends[1]].map(|p| Vec2::from(p) * scale - half);
                let steps = (a.distance(b) / 5.0).ceil().clamp(1.0, 128.0) as u32;
                for i in 0..steps {
                    let seed = grains.len() as u32 + 1;
                    let at = |n| a.lerp(b, n as f32 / steps as f32);
                    let p = at(i);
                    // Neighbouring strokes share a stream. Individual grains let go at different times.
                    let stream = dice(((p.x + half.x) / 12.0) as u32, 71);
                    let start = 0.05 + 0.36 * stream + 0.12 * dice(seed, 2) + 0.10 * (p.y + half.y) / size.y.max(1.0);
                    grains.push(Grain {
                        a: p,
                        b: at(i + 1),
                        width: width * scale.min_element() * (0.72 + 0.44 * dice(seed, 3)),
                        rgb,
                        start,
                        seed,
                    });
                }
            }
        }
        Self {
            grains,
            half,
            glass: art.glass,
            redraw: art.redraw_when_dry,
            progress: 0.0,
            frame: None,
        }
    }

    fn advance(&mut self, rain: f32, dt: f32) -> bool {
        if self.glass {
            // The drops loop after a whole number of trips down the pane.
            self.progress = if rain > 0.0 {
                (self.progress + dt * (0.25 + rain * 0.5)) % 12.0
            } else {
                0.0
            };
        } else if rain > 0.0 {
            // Twelve seconds of drizzle or 3.6 seconds of heavy rain.
            self.progress = (self.progress + dt * rain / 3.6).min(1.0);
        } else if self.redraw {
            self.progress = 0.0;
        }
        let frame = if self.glass {
            if rain > 0.0 {
                1 + (self.progress * 60.0) as u32
            } else {
                0
            }
        } else {
            (self.progress * 300.0) as u32
        };
        self.frame.replace(frame) != Some(frame)
    }

    fn pigment(&self, tris: &mut Tris) {
        if !self.glass && self.progress >= 1.0 {
            return;
        }
        for grain in &self.grains {
            let Grain {
                a,
                b,
                width,
                rgb,
                start,
                seed,
            } = *grain;
            let t = if self.glass {
                0.0
            } else {
                ((self.progress - start) / 0.37).clamp(0.0, 1.0)
            };
            if t >= 1.0 {
                continue;
            }
            let normal = (b - a).normalize_or_zero().perp();
            let dry = (1.0 - t * 2.6).max(0.0);
            if dry > 0.0 {
                let shift = Vec2::Y * t * t * 56.0;
                let jitter = normal * (dice(seed, 4) - 0.5) * width;
                let run = b - a;
                stroke(
                    tris,
                    a + shift - run * 0.10,
                    b + shift + run * 0.10,
                    width,
                    rgb,
                    0.82 * dry,
                    0.72 * dry,
                );
                stroke(
                    tris,
                    a + jitter + shift,
                    b + jitter * 0.8 + shift,
                    width * 0.32,
                    rgb,
                    dry,
                    dry * 0.52,
                );
            }
            if t > 0.0 {
                let from = a.lerp(b, dice(seed, 5));
                let fall = self.half.y - from.y;
                let d = (t * t * (0.85 + dice(seed, 6))).min(1.0);
                let tip = from + Vec2::new((dice(seed, 7) - 0.5) * 9.0 * t, fall * d);
                let tail = from.lerp(tip, t.powi(4));
                let alpha = (t * 6.0).min(1.0) * ((1.0 - t) * 3.5).min(1.0);
                let w = width * (0.15 + 0.48 * dice(seed, 8));
                stroke(tris, tail, tip, w * 2.6, rgb, 0.0, alpha * 0.21);
                stroke(tris, tail, tip, w, rgb, 0.08 * alpha, alpha * 0.91);
                stroke(tris, tip - Vec2::Y * w, tip, w * 1.3, rgb, alpha, alpha);
            }
        }
    }

    fn pane(&self, tris: &mut Tris) {
        let h = self.half;
        let light = [0.68, 0.92, 1.0];
        for (x, w) in [(0.62, 0.10), (0.77, 0.025), (-0.26, 0.055)] {
            stroke(
                tris,
                h * Vec2::new(x, -0.8),
                h * Vec2::new(x - 0.50, 0.8),
                h.x * w,
                light,
                0.18,
                0.02,
            );
        }
        stroke(
            tris,
            h * Vec2::new(-0.92, -0.8),
            h * Vec2::new(0.92, -0.8),
            1.5,
            light,
            0.65,
            0.2,
        );
    }

    fn water(&self, tris: &mut Tris) {
        for seed in 1..=72 {
            let t = (dice(seed, 8) + self.progress * (3 + seed % 8) as f32 / 12.0).fract();
            let x = self.half.x * (dice(seed, 9) - 0.5) * 1.82;
            let y = self.half.y * (t * 1.65 - 0.82);
            let tip = Vec2::new(x, y);
            let tail = tip - Vec2::Y * (y + self.half.y * 0.82).min(8.0 + 36.0 * dice(seed, 10));
            let w = 0.7 + dice(seed, 11) * 1.4;
            let light = [0.72, 0.92, 1.0];
            stroke(tris, tail, tip, w, light, 0.0, 0.36);
            stroke(tris, tip - Vec2::Y * w, tip + Vec2::Y * w, w * 1.5, light, 0.8, 0.25);
        }
    }
}

fn stroke(tris: &mut Tris, a: Vec2, b: Vec2, width: f32, [r, g, blue]: [f32; 3], top: f32, bottom: f32) {
    let n = (b - a).normalize_or_zero().perp() * (0.5 * width);
    let first = tris.vertex(a - n, [r, g, blue, top]);
    tris.vertex(a + n, [r, g, blue, top]);
    tris.vertex(b - n, [r, g, blue, bottom]);
    tris.vertex(b + n, [r, g, blue, bottom]);
    tris.indices
        .extend_from_slice(&[first, first + 1, first + 2, first + 1, first + 3, first + 2]);
}

pub(super) fn paint(
    mut commands: Commands,
    skies: Res<RoomSkies>,
    time: ambition_time::PresentationTime,
    meshes: Option<ResMut<Assets<Mesh>>>,
    colors: Option<ResMut<Assets<ColorMaterial>>>,
    mut pictures: Query<(
        Entity,
        &InRoomInstance,
        &mut Picture,
        Option<&PreparedPlanarMesh<ColorMaterial>>,
    )>,
    mut tris: Local<Tris>,
) {
    let (Some(mut meshes), Some(mut colors)) = (meshes, colors) else {
        return;
    };
    for (entity, room, mut picture, mesh) in &mut pictures {
        let rain = skies.open.get(&room.0).map_or(0.0, |over| over.sky.rain);
        if !picture.advance(rain, time.scaled_dt()) && mesh.is_some() {
            continue;
        }
        tris.positions.clear();
        tris.colors.clear();
        tris.indices.clear();
        if picture.glass {
            // The portrait stays on a static mesh. Only the clear drops move.
            if mesh.is_none() {
                picture.pigment(&mut tris);
                picture.pane(&mut tris);
                commands.entity(entity).with_child((
                    *room,
                    Transform::from_xyz(0.0, 0.0, -0.005),
                    PreparedPlanarMesh {
                        mesh: meshes.add(mesh_of(&tris)),
                        material: colors.add(ColorMaterial {
                            alpha_mode: AlphaMode2d::Blend,
                            ..default()
                        }),
                    },
                ));
                picture.grains = Vec::new();
                tris.positions.clear();
                tris.colors.clear();
                tris.indices.clear();
            }
            if rain > 0.0 {
                picture.water(&mut tris);
            }
        } else {
            picture.pigment(&mut tris);
        }
        let next = mesh_of(&tris);
        if let Some(mesh) = mesh {
            let _ = meshes.insert(&mesh.mesh, next);
        } else {
            commands.entity(entity).insert(PreparedPlanarMesh {
                mesh: meshes.add(next),
                material: colors.add(ColorMaterial {
                    alpha_mode: AlphaMode2d::Blend,
                    ..default()
                }),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_exposed_lines_wash_off() {
        let mut art = ChalkPicture {
            size: (80.0, 64.0),
            glass: false,
            redraw_when_dry: true,
            lines: vec![ChalkLine((250, 150, 40), 4.0, vec![(10.0, 15.0), (70.0, 15.0)])],
        };
        let mut chalk = Picture::new(&art, Vec2::from(art.size));
        art.glass = true;
        let mut glass = Picture::new(&art, Vec2::from(art.size));
        let draw = |picture: &Picture| {
            let mut tris = Tris::default();
            picture.pigment(&mut tris);
            tris
        };
        let original = draw(&chalk);
        assert!(!original.is_empty());
        for picture in [&mut chalk, &mut glass] {
            picture.advance(0.3, 6.0);
        }
        assert!(draw(&chalk).bounds().unwrap().max.y > original.bounds().unwrap().max.y);
        assert_eq!(draw(&glass), original);
        chalk.advance(1.0, 4.0);
        assert!(draw(&chalk).is_empty());
        assert!(!chalk.advance(1.0, 1.0));
        chalk.advance(0.0, 0.1);
        assert_eq!(draw(&chalk), original);
    }
}
