//! Startup comic that plays the published character poses on a UI stage.

use std::{collections::hash_map::RandomState, hash::BuildHasher, time::Duration};

use ambition_content_schemas::vanity_gifts::{lowered_vanity_gifts, VanityGift};

use ambition_platformer2d::game_shell::{
    ActiveShellSequence, FrontendOwnedEntity, FrontendPresentationKind, ShellSegmentScopedEntity,
    ShellSequenceSet,
};
use ambition_render::ui_fonts::{UiFontWeight, UiFonts};
use ambition_sprite_sheet::{
    SpriteContent,
    character::rigged::{PartDraw, RiggedSpriteAsset},
    game_assets::load_sheet_image,
};
use bevy::prelude::*;

pub const MADE_THIS_MEME_CARD_SEGMENT_KIND: &str = "ambition_vanity_card_made_this_meme";

const CANVAS: Vec2 = Vec2::new(640.0, 360.0);
const FLOOR: f32 = 320.0;
const ARRIVE: f32 = 1.25;
const ROBOT_LINE: f32 = 1.48;
const QUESTION: f32 = 2.90;
const REACH: f32 = 3.80;
const TAKE: f32 = 4.32;
const RELEASE: f32 = 4.62;
const RETREAT_END: f32 = 5.80;
const DIRECTOR_LINE: f32 = 6.50;

pub fn made_this_meme_card_duration() -> Duration {
    Duration::from_millis(8_500)
}

pub struct MadeThisMemeCardPlugin;

impl Plugin for MadeThisMemeCardPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (spawn_vanity_card, animate_vanity_card, fit_card_to_display)
                .chain()
                .in_set(ShellSequenceSet::Programmatic)
                .run_if(resource_exists::<ActiveShellSequence>)
                .run_if(card_is_active),
        );
    }
}

fn card_is_active(active: Res<ActiveShellSequence>) -> bool {
    active
        .registered_segment()
        .is_some_and(|(_, _, kind)| kind.as_str() == MADE_THIS_MEME_CARD_SEGMENT_KIND)
}

/// Where `gift`'s center is when `hand` holds it at `grip`.
fn gift_center_at(gift: &VanityGift, hand: Vec2, grip: [f32; 2], rotation: Rot2) -> Vec2 {
    hand - rotation * (Vec2::from(grip) * Vec2::from(gift.size))
}

struct CardActor {
    rig: RiggedSpriteAsset,
    pages: Vec<Handle<Image>>,
    slots: Vec<Entity>,
    draws: Vec<PartDraw>,
    scratch: Vec<PartDraw>,
    scale: f32,
    feet: Vec2,
}

impl CardActor {
    fn new(
        rig: RiggedSpriteAsset,
        content: &SpriteContent,
        assets: &AssetServer,
        scale: f32,
    ) -> Self {
        let pages = rig
            .pages
            .iter()
            .map(|page| load_sheet_image(Some(content), assets, "vanity-card", page.clone()))
            .collect();
        let capacity = rig.max_draws();
        Self {
            rig,
            pages,
            slots: Vec::with_capacity(capacity),
            draws: Vec::with_capacity(capacity),
            scratch: Vec::with_capacity(capacity),
            scale,
            feet: Vec2::ZERO,
        }
    }

    fn sample(&mut self, row: &str, elapsed: f32) {
        if let Some((frame, phase)) = clip_phase(&self.rig, row, elapsed) {
            self.rig.tween_into(row, frame, phase, &mut self.draws);
        } else {
            self.draws.clear();
        }
    }

    fn sample_frame(&mut self, row: &str, frame: usize) {
        self.draws.clear();
        if let Some(draws) = self.rig.frame(row, frame) {
            self.draws.extend_from_slice(draws);
        }
    }

    fn blend(&mut self, row: &str, frame: usize, fraction: f32) {
        if let Some(from) = self.rig.frame(row, frame) {
            self.rig.blend_from(from, fraction, &mut self.draws);
        }
    }

    /// Blend from the pose that `from` draws to the pose drawn now.
    fn blend_from_pose(&mut self, fraction: f32, from: impl FnOnce(&mut Self)) {
        let mut onto = std::mem::take(&mut self.draws);
        from(self);
        self.rig.blend_from(&self.draws, fraction, &mut onto);
        self.draws = onto;
    }

    fn carry_walk(&mut self, elapsed: f32) {
        self.sample("item_hold", elapsed);
        if let Some((frame, phase)) = clip_phase(&self.rig, "walk", elapsed) {
            self.rig
                .legs_under("walk", frame, phase, &mut self.draws, &mut self.scratch);
        }
    }

    fn track(&self, name: &str) -> Option<&PartDraw> {
        self.draws.iter().find(|draw| {
            draw.track
                .is_some_and(|track| self.rig.tracks()[usize::from(track)] == name)
        })
    }

    fn point(&self, track: &str) -> Vec2 {
        self.feet
            + self
                .track(track)
                .map_or(Vec2::ZERO, |draw| draw.at * self.scale)
    }

    fn palm(&self, offset: Vec2) -> Vec2 {
        let Some(hand) = self.track("far_hand") else {
            return self.feet;
        };
        self.feet + (hand.at + Rot2::radians(hand.rotation) * (offset * hand.scale)) * self.scale
    }

    fn close_eyes(&mut self) {
        let tracks = self.rig.tracks();
        let Some(idle) = self.rig.clip("idle") else {
            return;
        };
        let Some(closed) = (0..idle.frame_count())
            .filter_map(|index| self.rig.frame("idle", index))
            .flatten()
            .find(|draw| {
                draw.track
                    .is_some_and(|track| tracks[usize::from(track)] == "face_blink")
            })
        else {
            return;
        };
        if let Some(open) = self.draws.iter_mut().find(|draw| {
            draw.track
                .is_some_and(|track| tracks[usize::from(track)] == "face_open")
        }) {
            open.part = closed.part;
            open.track = closed.track;
        }
    }

    fn tilt_head(&mut self, radians: f32) {
        let Some(head) = self.track("head").copied() else {
            return;
        };
        let turn = Rot2::radians(radians);
        for draw in &mut self.draws {
            if draw.track.is_some_and(|track| {
                ambition_sprite_sheet::character::rigged::is_head_track(
                    &self.rig.tracks()[usize::from(track)],
                )
            }) {
                draw.at = head.at + turn * (draw.at - head.at);
                draw.rotation += radians;
            }
        }
    }
}

fn clip_phase(rig: &RiggedSpriteAsset, row: &str, elapsed: f32) -> Option<(usize, f32)> {
    let clip = rig.clip(row)?;
    let frame = (elapsed / clip.frame_duration_s).rem_euclid(clip.frame_count() as f32);
    Some((frame.floor() as usize, frame.fract()))
}

#[derive(Component)]
struct VanityCardRoot {
    robot: CardActor,
    director: CardActor,
    gift: Entity,
    gift_art: VanityGift,
    bubble: Entity,
    bubble_text: Entity,
    bubble_tail: Entity,
}

#[derive(Component)]
struct VanityCardViewport;

#[derive(Component)]
struct VanityCardStage;

const ROBOT: &str = "content://ambition_shared/sprites/full/player_robot_v3_closeup";
const DIRECTOR: &str = "content://ambition_shared/sprites/full/director_closeup";

fn spawn_vanity_card(
    mut commands: Commands,
    active: Res<ActiveShellSequence>,
    roots: Query<(), With<VanityCardRoot>>,
    assets: Res<AssetServer>,
    content: Option<Res<SpriteContent>>,
    fonts: Option<Res<UiFonts>>,
    pack: Option<Res<crate::pack::SelectedContentPack>>,
) {
    if !roots.is_empty() {
        return;
    }
    let Some((activation_id, segment_id, _)) = active.registered_segment() else {
        return;
    };
    let Some(content) = content.as_deref() else {
        return;
    };
    let (Some(robot), Some(director)) = (
        RiggedSpriteAsset::baked(content, ROBOT),
        RiggedSpriteAsset::baked(content, DIRECTOR),
    ) else {
        bevy::log::warn_once!("Publish startup_character_parts to draw the vanity card.");
        return;
    };
    let mut robot = CardActor::new(robot, content, &assets, 2.00);
    let mut director = CardActor::new(director, content, &assets, 1.94);

    // Read at the spawn, so a reloaded pack's gifts are the next start's.
    let Some(gifts) = pack.as_deref().and_then(|pack| lowered_vanity_gifts(pack.get())).filter(|gifts| !gifts.is_empty()) else {
        bevy::log::warn_once!("The selected pack states no vanity_gifts; the vanity card is not drawn.");
        return;
    };
    let choice = RandomState::new().hash_one(activation_id.0) % gifts.len() as u64;
    let gift_art = gifts[choice as usize].clone();
    let gift_image = load_sheet_image(
        Some(content),
        &assets,
        "vanity-card",
        gift_art.path.clone(),
    );

    let root = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                right: Val::Px(0.0),
                top: Val::Px(0.0),
                bottom: Val::Px(0.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgb_u8(12, 14, 22)),
            GlobalZIndex(4_500),
            FrontendOwnedEntity::shell(activation_id, FrontendPresentationKind::StartupRoot),
            ShellSegmentScopedEntity {
                activation_id,
                segment_id: segment_id.clone(),
            },
            Name::new("Ambition Vanity Card Root"),
        ))
        .id();
    let viewport = commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            VanityCardViewport,
            ChildOf(root),
        ))
        .id();
    let stage = commands
        .spawn((
            Node {
                width: Val::Px(CANVAS.x),
                height: Val::Px(CANVAS.y),
                flex_shrink: 0.0,
                ..default()
            },
            VanityCardStage,
            ChildOf(viewport),
        ))
        .id();
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(8.0),
            top: Val::Px(8.0),
            width: Val::Px(CANVAS.x - 16.0),
            height: Val::Px(CANVAS.y - 16.0),
            border: UiRect::all(Val::Px(2.0)),
            border_radius: BorderRadius::all(Val::Px(22.0)),
            ..default()
        },
        BackgroundColor(Color::srgb_u8(246, 247, 251)),
        BorderColor::all(Color::srgb_u8(210, 216, 228)),
        ChildOf(stage),
    ));
    for actor in [&mut robot, &mut director] {
        for _ in 0..actor.rig.max_draws() {
            actor.slots.push(
                commands
                    .spawn((
                        absolute_node(),
                        ImageNode::default().with_mode(NodeImageMode::Stretch),
                        ZIndex::default(),
                        Visibility::Hidden,
                        ChildOf(stage),
                    ))
                    .id(),
            );
        }
    }
    let gift = commands
        .spawn((
            absolute_node(),
            // `CardNodes::place` gives the picture its shape. The default mode
            // also fits it to its own shape, and squashes it twice.
            ImageNode::new(gift_image).with_mode(NodeImageMode::Stretch),
            ChildOf(stage),
        ))
        .id();
    let bubble_tail = commands
        .spawn((
            absolute_node(),
            BackgroundColor(Color::srgb_u8(168, 178, 198)),
            Visibility::Hidden,
            ChildOf(stage),
        ))
        .id();
    let bubble = commands
        .spawn((
            Node {
                padding: UiRect::axes(Val::Px(13.0), Val::Px(9.0)),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(13.0)),
                ..absolute_node()
            },
            BackgroundColor(Color::WHITE),
            BorderColor::all(Color::srgb_u8(168, 178, 198)),
            Visibility::Hidden,
            ChildOf(stage),
        ))
        .id();
    let bubble_text = commands
        .spawn((
            Text::new(""),
            fonts.as_deref().map_or_else(
                || TextFont::from_font_size(18.0),
                |fonts| fonts.text_font(18.0, UiFontWeight::Regular),
            ),
            TextColor(Color::srgb_u8(32, 36, 46)),
            ChildOf(bubble),
        ))
        .id();
    commands.entity(root).insert(VanityCardRoot {
        robot,
        director,
        gift,
        gift_art,
        bubble,
        bubble_text,
        bubble_tail,
    });
}

fn absolute_node() -> Node {
    Node {
        position_type: PositionType::Absolute,
        ..default()
    }
}

fn fit_card_to_display(
    viewports: Query<(&ComputedNode, &Children), With<VanityCardViewport>>,
    mut stages: Query<&mut UiTransform, With<VanityCardStage>>,
) {
    for (computed, children) in &viewports {
        // UI positions use logical pixels. The viewport size uses physical pixels.
        let size = computed.size() * computed.inverse_scale_factor();
        if size.x > 0.0 && size.y > 0.0 {
            let scale = (size / CANVAS).min_element();
            for child in children.iter() {
                if let Ok(mut transform) = stages.get_mut(child) {
                    transform.scale = Vec2::splat(scale);
                }
            }
        }
    }
}

fn ease(t: f32, start: f32, end: f32) -> f32 {
    let phase = ((t - start) / (end - start)).clamp(0.0, 1.0);
    phase * phase * (3.0 - 2.0 * phase)
}

fn pose_robot(robot: &mut CardActor, t: f32) {
    let approach = ease(t, 0.0, ARRIVE);
    let retreat = ease(t, RELEASE, RETREAT_END);
    robot.feet = Vec2::new(83.0 + 216.0 * approach - 94.0 * retreat, FLOOR);
    let gait = robot.rig.clip("walk").map_or(1.0, |clip| {
        clip.frame_duration_s * clip.frame_count() as f32
    });

    if t < ARRIVE {
        robot.carry_walk(gait * 3.0 * approach);
    } else if t < RELEASE {
        robot.sample("grab_hold", t - ARRIVE);
        robot.blend_from_pose(ease(t, ARRIVE, ROBOT_LINE + 0.14), |robot| {
            robot.carry_walk(gait * 3.0);
        });
    } else if t < RETREAT_END {
        robot.sample("walk", -gait * 1.5 * retreat);
        robot.blend_from_pose(ease(t, RELEASE, RELEASE + 0.29), |robot| {
            robot.sample("grab_hold", RELEASE - ARRIVE);
        });
    } else {
        robot.sample("idle", t - RETREAT_END);
        robot.blend("walk", 4, ease(t, RETREAT_END, RETREAT_END + 0.17));
        let react = DIRECTOR_LINE + 0.34;
        if t >= react {
            robot.close_eyes();
            robot.tilt_head(0.38 * ease(t, react, react + 0.53));
        }
    }
}

fn pose_director(director: &mut CardActor, t: f32) {
    director.feet = Vec2::new(458.0, FLOOR);
    if t < QUESTION {
        director.sample("casual_idle", t);
    } else if t < REACH {
        director.sample("talk", t - QUESTION);
        let gesture = ease(t, QUESTION, QUESTION + 0.24) - ease(t, REACH - 0.22, REACH);
        director.blend("casual_idle", 0, gesture);
    } else if t < RELEASE {
        director.sample_frame("receive_low", 0);
        director.blend("casual_idle", 0, ease(t, REACH, TAKE));
    } else {
        director.sample_frame("present_gift", 0);
        director.blend("receive_low", 0, ease(t, RELEASE, RELEASE + 0.68));
        director.tilt_head(-0.29 * ease(t, RELEASE + 0.3, RETREAT_END + 0.35));
    }
}

#[derive(bevy::ecs::system::SystemParam)]
struct CardNodes<'w, 's> {
    nodes: Query<'w, 's, &'static mut Node>,
    transforms: Query<'w, 's, &'static mut UiTransform>,
    images: Query<'w, 's, &'static mut ImageNode>,
    visibility: Query<'w, 's, &'static mut Visibility>,
    depth: Query<'w, 's, &'static mut ZIndex>,
}

impl CardNodes<'_, '_> {
    fn place(&mut self, entity: Entity, center: Vec2, size: Vec2, rotation: Rot2) {
        // Keep every pivot on the same layout grid. The UI rounds node
        // edges to pixels. Apply the part pose after that rounding.
        const CELL: f32 = 64.0;
        if let Ok(mut node) = self.nodes.get_mut(entity) {
            node.left = Val::Px(0.0);
            node.top = Val::Px(0.0);
            node.width = Val::Px(CELL);
            node.height = Val::Px(CELL);
        }
        if let Ok(mut transform) = self.transforms.get_mut(entity) {
            transform.translation = Val2::px(center.x - CELL * 0.5, center.y - CELL * 0.5);
            transform.scale = size / CELL;
            transform.rotation = rotation;
        }
    }

    fn show(&mut self, entity: Entity, visible: bool) {
        if let Ok(mut visibility) = self.visibility.get_mut(entity) {
            *visibility = if visible {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };
        }
    }

    fn draw_actor(&mut self, actor: &CardActor, near_hand_in_front: bool) {
        let draws = actor.draws.iter().filter(|draw| {
            // Keep the Director's pen out of the hand that takes the gift.
            draw.track
                .is_none_or(|track| actor.rig.tracks()[usize::from(track)] != "pen")
        });
        let mut slots = actor.slots.iter().copied();
        for (draw, slot) in draws.zip(slots.by_ref()) {
            let front = near_hand_in_front
                && draw
                    .track
                    .is_some_and(|track| actor.rig.tracks()[usize::from(track)] == "near_hand");
            if let Ok(mut depth) = self.depth.get_mut(slot) {
                depth.set_if_neq(ZIndex(i32::from(front)));
            }
            let part = actor.rig.parts[usize::from(draw.part)];
            let rotation = Rot2::radians(draw.rotation);
            let scale = draw.scale * actor.scale;
            let center = actor.feet
                + draw.at * actor.scale
                + rotation * ((part.size / 2.0 - part.pivot) * scale);
            self.place(slot, center, part.size * scale.abs(), rotation);
            if let Ok(mut image) = self.images.get_mut(slot) {
                let tint = draw.tint();
                image.image = actor.pages[usize::from(part.page)].clone();
                image.rect = Some(Rect::new(
                    part.rect.min.x as f32,
                    part.rect.min.y as f32,
                    part.rect.max.x as f32,
                    part.rect.max.y as f32,
                ));
                image.flip_x = scale.x < 0.0;
                image.flip_y = scale.y < 0.0;
                image.color = Color::srgba(tint.x, tint.y, tint.z, draw.opacity());
            }
            self.show(slot, true);
        }
        for unused in slots {
            self.show(unused, false);
        }
    }
}

fn animate_vanity_card(
    active: Res<ActiveShellSequence>,
    mut roots: Query<&mut VanityCardRoot>,
    mut ui: CardNodes,
    mut texts: Query<&mut Text>,
) {
    let Some(sequence) = active.runtime.as_ref() else {
        return;
    };
    let t = sequence.elapsed.as_secs_f32();
    for mut root in &mut roots {
        pose_robot(&mut root.robot, t);
        pose_director(&mut root.director, t);
        ui.draw_actor(&root.robot, false);
        ui.draw_actor(&root.director, true);

        let transfer = ease(t, TAKE, RELEASE);
        let rotation = Rot2::radians(-0.08 + 0.16 * transfer);
        let art = &root.gift_art;
        let from = gift_center_at(
            art,
            root.robot.palm(Vec2::new(1.23, 2.01)),
            art.offer_grip,
            rotation,
        );
        let to = gift_center_at(
            art,
            root.director.palm(Vec2::new(-1.51, 5.0)),
            art.receive_grip,
            rotation,
        );
        ui.place(
            root.gift,
            from.lerp(to, transfer),
            Vec2::from(art.size),
            rotation,
        );

        let speech = if (ROBOT_LINE..QUESTION).contains(&t) {
            Some((
                "I made this.",
                Vec2::new(158.0, 50.0),
                Vec2::new(88.0, 32.0),
                // Over the crown, clear of the antenna.
                root.robot.point("head") + Vec2::new(-4.0, -91.0),
            ))
        } else {
            let line = if (QUESTION..TAKE).contains(&t) {
                Some("You made this?")
            } else {
                (t >= DIRECTOR_LINE).then_some("I made this.")
            };
            line.map(|line| {
                (
                    line,
                    Vec2::new(312.0, 26.0),
                    Vec2::new(98.0, 32.0),
                    root.director.point("head") - Vec2::new(0.0, 56.0),
                )
            })
        };
        ui.show(root.bubble, speech.is_some());
        ui.show(root.bubble_tail, speech.is_some());
        if let Some((line, position, tail_base, tip)) = speech {
            if let Ok(mut text) = texts.get_mut(root.bubble_text) {
                if text.0 != line {
                    text.0 = line.to_owned();
                }
            }
            if let Ok(mut node) = ui.nodes.get_mut(root.bubble) {
                node.left = Val::Px(position.x);
                node.top = Val::Px(position.y);
            }
            let base = position + tail_base;
            let tail = tip - base;
            ui.place(
                root.bubble_tail,
                base + tail / 2.0,
                Vec2::new(tail.length(), 2.0),
                Rot2::radians(tail.y.atan2(tail.x)),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_platformer2d::game_shell::{
        ShellActivationId, ShellSegmentRole, ShellSegmentSpec, ShellSequenceRuntime,
        ShellSequenceSpec,
    };

    #[test]
    fn unrelated_routes_do_not_require_vanity_card_assets() {
        for segment in [
            None,
            Some(ShellSegmentSpec::text("text", "A text card")),
            Some(ShellSegmentSpec::registered(
                "other",
                ShellSegmentRole::Vanity,
                "another_card",
            )),
        ] {
            let mut app = App::new();
            app.insert_resource(ActiveShellSequence {
                activation_id: Some(ShellActivationId(1)),
                runtime: segment.map(|segment| {
                    ShellSequenceRuntime::new(ShellSequenceSpec {
                        segments: vec![segment],
                    })
                }),
            });
            app.add_plugins(MadeThisMemeCardPlugin);
            app.update();
        }
    }
}
