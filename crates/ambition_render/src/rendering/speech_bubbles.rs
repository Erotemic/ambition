//! The room owns a spoken line. Each local view places it with its labels
//! and draws the letters at the resolution of its HUD.
use super::label_layout::{LabelPlacement, WorldLabel, WorldLabelFamily};
use crate::fx::SpeechBubbleVisual;
use crate::ui_fonts::{UiFontWeight, UiFonts};
use crate::ui_surface::ParticipantSurface;
use ambition_entity_catalog::BarkMood;
use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance};
use ambition_platformer2d_world::game_look::BarkLook;
use ambition_sim_view::camera_snapshot::ResolvedCameraFrame;
use bevy::prelude::*;

#[derive(Component)]
pub(crate) struct Card {
    line: Entity,
    view: Entity,
    #[cfg(test)]
    pub(crate) occupied: super::label_layout::LabelBox,
}

#[derive(bevy::ecs::system::SystemParam)]
pub struct Bubbles<'w, 's> {
    commands: Commands<'w, 's>,
    surface: ParticipantSurface<'w, 's>,
    presentation: Option<Res<'w, ambition_platformer2d_shared_tangle::gameplay_presentation::ResolvedGameplayPresentation>>,
    lines: Query<'w, 's, (
        Entity, &'static WorldLabel, &'static SpeechBubbleVisual, Option<&'static InRoomInstance>,
    ), Without<Text2d>>,
    speakers: ambition_sim_view::talking::BarkSpeakers<'w, 's>,
    fonts: Option<Res<'w, UiFonts>>,
    cards: Query<'w, 's, (Entity, &'static Card, &'static ComputedNode, Option<&'static Children>)>,
    unused: Local<'s, Vec<Entity>>,
}

pub(super) struct Line {
    entity: Entity,
    view: Entity,
    owner_id: String,
    center: Vec2,
    roll: Mat2,
    scale: Vec2,
    frame: Rect,
    safe: Rect,
    mouth: Vec2,
    size: Vec2,
    font: f32,
    mood: BarkMood,
    look: BarkLook,
}

fn measure(text: &str, mood: BarkMood, look: &BarkLook, width: f32) -> (Vec2, f32) {
    let mut font = look.font_px
        * match mood {
            BarkMood::Whisper => 0.85,
            BarkMood::Shout => 1.18,
            _ => 1.0,
        };
    let max = look.max_width.min(width);
    let min = look.min_width.min(max);
    let mut size;
    loop {
        let cap = (((max - 24.0) / (font * 0.55)).floor() as usize).max(1);
        let mut lines = 1;
        let mut longest = 0;
        let mut column = 0;
        for word in text.split_whitespace() {
            let count = word.chars().count();
            if column > 0 && column + count + 1 > cap {
                lines += 1;
                column = 0;
            }
            column += usize::from(column > 0) + count;
            longest = longest.max(column);
            lines += (column - 1) / cap;
            column = (column - 1) % cap + 1;
        }
        size = Vec2::new(
            (24.0 + longest as f32 * font * 0.55).clamp(min, max),
            lines as f32 * font * 1.25 + 14.0,
        );
        if lines <= 3 || font <= 11.0 {
            break;
        }
        font -= 1.0;
    }
    (size, font)
}

impl Bubbles<'_, '_> {
    pub(super) fn begin(&mut self) {
        self.unused.clear();
        self.unused
            .extend(self.cards.iter().map(|(entity, ..)| entity));
    }
    pub(super) fn finish(&mut self) {
        for entity in self.unused.drain(..) {
            self.commands.entity(entity).despawn();
        }
    }

    pub(super) fn reserve(
        &self,
        view: Entity,
        room: LiveRoomInstance,
        focus: Vec2,
        world: &ambition_platformer2d_core::World,
        camera: Option<&ResolvedCameraFrame>,
        look: &BarkLook,
        placements: &mut Vec<LabelPlacement>,
    ) -> Vec<Line> {
        if self.lines.is_empty() {
            return vec![];
        }
        let frame = self
            .surface
            .gameplay_rect_for_view(view)
            .unwrap_or_else(|| self.surface.display_rect());
        let mut safe = frame;
        if let Some(layout) = self.presentation.as_ref() {
            safe.min = safe.min.max(layout.display_safe_rect.min);
            safe.max = safe.max.min(layout.display_safe_rect.max);
        }
        safe.min += Vec2::splat(14.);
        safe.max -= Vec2::splat(14.);
        if safe.width() < 64.0 || safe.height() < 48.0 {
            return vec![];
        }
        let (center, roll, scale) = camera.map_or((focus, Mat2::IDENTITY, Vec2::ONE), |cam| {
            let v = &cam.snapshot;
            (
                ambition_platformer2d_core::config::world_to_bevy(world, v.center_world, 0.)
                    .truncate(),
                Mat2::from_angle(-v.rotation_radians),
                frame.size() / Vec2::new(v.visible_view.x, v.visible_view.y),
            )
        });
        let mut candidates = Vec::new();
        for (entity, label, bubble, stamp) in &self.lines {
            if stamp.is_some_and(|s| s.0 != room) {
                continue;
            }
            let at = label.anchor.truncate();
            let offset = roll * (at - center) * scale;
            if camera.is_some() && (offset / frame.size()).abs().max_element() > 1.2 {
                continue;
            }
            candidates.push((at.distance_squared(focus), entity, label, bubble));
        }
        candidates.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let mut lines = Vec::new();
        for (distance, entity, label, bubble) in candidates.into_iter().take(4) {
            let mood = bubble
                .mood
                .or_else(|| {
                    bubble
                        .speaker
                        .map(|body| self.speakers.mood(body, &bubble.words))
                })
                .unwrap_or_default();
            let (mut size, font) = measure(&bubble.words, mood, look, safe.width());
            if let Some((_, _, node, _)) = self
                .cards
                .iter()
                .find(|(_, c, ..)| c.view == view && c.line == entity)
            {
                let actual = node.size() * node.inverse_scale_factor();
                if actual.min_element() > 0. {
                    size.y = actual.y;
                }
            }
            let mouth = frame.center()
                + roll * (label.anchor.truncate() - center) * scale * Vec2::new(1., -1.);
            let edge = safe.size().min(size) * 0.5;
            let mut wanted = mouth - Vec2::Y * (size.y * 0.5 + 10.);
            if wanted.y < safe.min.y + edge.y || label.beside {
                wanted.x += label.aside * scale.x + label.aside.signum() * edge.x;
            }
            let on_screen = wanted.clamp(safe.min + edge, safe.max - edge);
            let anchor = center
                + roll.transpose() * ((on_screen - frame.center()) * Vec2::new(1., -1.) / scale);
            let inverse = roll.transpose();
            let extent = Mat2::from_cols(inverse.x_axis.abs(), inverse.y_axis.abs())
                * ((size + Vec2::splat(4.)) / scale);
            let bounds = (roll == Mat2::IDENTITY).then(|| {
                Rect::from_center_size(
                    center + (safe.center() - frame.center()) * Vec2::new(1., -1.) / scale,
                    safe.size() / scale,
                )
            });
            placements.push(LabelPlacement {
                owner_id: label.owner_id.clone(),
                family: WorldLabelFamily::Speech,
                order: distance.sqrt(),
                anchor,
                size: extent,
                bounds,
                owner_opacity: label.owner_opacity,
                placed: Some(anchor),
                opacity: label.owner_opacity,
            });
            lines.push(Line {
                entity,
                view,
                owner_id: label.owner_id.clone(),
                center,
                roll,
                scale,
                frame,
                safe,
                mouth,
                size,
                font,
                mood,
                look: look.clone(),
            });
        }
        lines
    }

    pub(super) fn draw(&mut self, lines: Vec<Line>, placed: &[LabelPlacement]) {
        for line in lines {
            let Some(slot) = placed.iter().find(|slot| slot.owner_id == line.owner_id) else {
                continue;
            };
            let Some(center) = slot.placed else { continue };
            if slot.opacity <= 0.0 {
                continue;
            }
            let Ok((_, _, bubble, _)) = self.lines.get(line.entity) else {
                continue;
            };
            let screen = line.frame.center()
                + line.roll * (center - line.center) * line.scale * Vec2::new(1., -1.);
            let half = line.safe.size().min(line.size) * 0.5;
            let center_px = screen.clamp(line.safe.min + half, line.safe.max - half);
            let top = center_px - half - self.surface.display_rect().min;
            let look = &line.look;
            let enter = (bubble.age / 0.12).clamp(0., 1.);
            let alpha = slot.opacity * if look.reduced_motion { enter } else { 1. };
            let growth = if look.reduced_motion {
                1.
            } else {
                0.85 + 0.15 * enter
            };
            let paint = |[r, g, b]: [f32; 3]| Color::srgba(r, g, b, alpha);
            let paper = paint(look.paper);
            let ink = paint(look.ink);
            let radius = match line.mood {
                BarkMood::Machine | BarkMood::Shout => 0.,
                _ => look.corner_px,
            };
            let node = Node {
                position_type: PositionType::Absolute,
                left: Val::Px(top.x),
                top: Val::Px(top.y),
                justify_content: JustifyContent::Center,
                width: Val::Px(line.size.x),
                max_width: Val::Px(look.max_width.min(line.safe.width())),
                padding: UiRect::axes(Val::Px(10.), Val::Px(5.)),
                border: UiRect::all(Val::Px(look.edge_px)),
                border_radius: BorderRadius::all(Val::Px(radius)),
                ..default()
            };
            let edge = if line.mood == BarkMood::Whisper {
                paper
            } else {
                ink
            };
            let tail =
                (line.mouth - center_px).clamp(-half + Vec2::splat(8.), half - Vec2::splat(8.));
            let pose = UiTransform {
                scale: Vec2::splat(growth),
                translation: Val2::px(tail.x * (1. - growth), half.y * (1. - growth)),
                ..default()
            };
            let card = Card {
                line: line.entity,
                view: line.view,
                #[cfg(test)]
                occupied: super::label_layout::LabelBox {
                    center,
                    half: slot.size * 0.5,
                },
            };
            let common = (
                card,
                node,
                pose,
                BackgroundColor(paper),
                BorderColor::all(edge),
            );
            let id = if let Some((id, _, _, children)) = self
                .cards
                .iter()
                .find(|(_, c, ..)| c.view == line.view && c.line == line.entity)
            {
                self.unused.retain(|e| *e != id);
                self.commands.entity(id).insert(common);
                if let Some(text) = children.and_then(|kids| kids.first()) {
                    self.commands.entity(*text).insert(TextColor(ink));
                }
                id
            } else {
                let weight = if line.mood == BarkMood::Shout {
                    UiFontWeight::Semibold
                } else {
                    UiFontWeight::Regular
                };
                let font = self.fonts.as_ref().map_or_else(
                    || TextFont {
                        font_size: FontSize::Px(line.font),
                        ..default()
                    },
                    |fonts| fonts.text_font(line.font, weight),
                );
                self.commands
                    .spawn((common, ZIndex(25)))
                    .with_child((
                        TextColor(ink),
                        Text::new(bubble.words.clone()),
                        font,
                        TextLayout::new(Justify::Center, LineBreak::WordOrCharacter),
                        Node { width: Val::Percent(100.), ..default() },
                    ))
                    .id()
            };
            let mut existing = self
                .cards
                .get(id)
                .ok()
                .and_then(|(_, _, _, kids)| kids)
                .into_iter()
                .flat_map(|kids| kids.iter()).skip(1);
            let mut piece =
                |at: Vec2, size: Vec2, angle: f32, round: bool, fill: Color, border: UiRect| {
                    let start = half + at - size * 0.5 - Vec2::splat(look.edge_px);
                    let part = (
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px(start.x),
                            top: Val::Px(start.y),
                            width: Val::Px(size.x),
                            height: Val::Px(size.y),
                            border,
                            border_radius: if round { BorderRadius::MAX } else { default() },
                            ..default()
                        },
                        BackgroundColor(fill),
                        BorderColor::all(ink),
                        UiTransform {
                            rotation: Rot2::degrees(angle),
                            ..default()
                        },
                    );
                    if let Some(child) = existing.next() {
                        self.commands.entity(child).insert(part);
                    } else {
                        self.commands.spawn((ChildOf(id), part));
                    }
                };
            let edge = Val::Px(look.edge_px);
            if matches!(line.mood, BarkMood::Whisper | BarkMood::Shout) {
                for dir in [Vec2::X, Vec2::Y, -Vec2::X, -Vec2::Y] {
                    let axis = dir.perp();
                    let width = half.dot(axis).abs() - radius;
                    let n = ((width * 2. / 12.).round() as usize).max(1);
                    for i in 0..n {
                        let u = width * (2. * (i as f32 + 0.5) / n as f32 - 1.);
                        let at = half * dir + axis * u;
                        if line.mood == BarkMood::Whisper {
                            piece(
                                at,
                                axis.abs() * 7. + dir.abs() * look.edge_px,
                                0.,
                                false,
                                ink,
                                default(),
                            );
                        } else {
                            piece(
                                at,
                                Vec2::splat(8.),
                                45. + dir.to_angle().to_degrees(),
                                false,
                                paper,
                                UiRect {
                                    top: edge,
                                    right: edge,
                                    ..default()
                                },
                            );
                        }
                    }
                }
            }
            let delta = line.mouth - center_px;
            let side = if delta.x.abs() > half.x && delta.y.abs() < half.y {
                Vec2::X * delta.x.signum()
            } else {
                Vec2::Y * delta.y.signum()
            };
            let base = tail * side.perp().abs() + side * half;
            if line.mood == BarkMood::Thought {
                for (d, size) in [(4., 7.), (11., 4.)] {
                    piece(
                        base + side * d,
                        Vec2::splat(size),
                        0.,
                        true,
                        paper,
                        UiRect::all(Val::Px(1.)),
                    );
                }
            } else {
                piece(
                    base - side * 1.5,
                    Vec2::splat(14.),
                    45. + side.to_angle().to_degrees(),
                    false,
                    paper,
                    UiRect {
                        top: edge,
                        right: edge,
                        ..default()
                    },
                );
            }
            for child in existing {
                self.commands.entity(child).despawn();
            }
        }
    }
}
