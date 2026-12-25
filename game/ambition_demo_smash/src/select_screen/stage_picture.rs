//! The small picture of a stage in the stage button: its platforms and its
//! hazards, to scale.
//!
//! It is drawn from the pack's own blocks, so a new stage has a picture with
//! no art. Every offered stage is drawn in one frame, so a narrow stage looks
//! narrow beside a wide one.

use bevy::prelude::*;

use super::cursor::HitRect;
use super::{select_look, srgb};
use crate::select::SmashSelect;
use crate::stages::{SmashStages, StageRoom};
use crate::SmashStageOffer;

/// The picture's size in the button.
pub(super) const PICTURE: Vec2 = Vec2::new(52.0, 26.0);
/// A soft platform is thinner than a pixel at this size.
const MIN_THICKNESS: f32 = 2.0;

/// The node the picture is drawn in, and what it shows now.
#[derive(Component, Default)]
pub struct StagePicture(Option<(SmashStageOffer, bool)>);

#[derive(Clone, Copy, Debug, PartialEq)]
enum Part {
    Solid,
    Soft,
    Moving,
    Hazard { round: bool },
}

/// Each part of `stage` in room space, back to front.
fn parts(stage: &StageRoom, hazards: bool) -> Vec<(Part, HitRect)> {
    let corner = |at: (f32, f32), size: (f32, f32)| HitRect {
        min: Vec2::new(at.0, at.1),
        max: Vec2::new(at.0 + size.0, at.1 + size.1),
    };
    let mut parts = Vec::new();
    if hazards {
        for hazard in &stage.hazards {
            // Where it stands highest, which is where it is met.
            let Some(top) = hazard.path.points.iter().copied().min_by(|a, b| a.y.total_cmp(&b.y)) else { continue };
            parts.push((
                Part::Hazard { round: hazard.strike.round },
                HitRect::from_center_size(top, Vec2::new(hazard.size.0, hazard.size.1)),
            ));
        }
    }
    for block in &stage.blocks {
        let part = match block.kind {
            ambition_platformer2d::engine_core::BlockKind::OneWay => Part::Soft,
            _ => Part::Solid,
        };
        parts.push((part, corner(block.at, block.size)));
    }
    for platform in &stage.moving {
        // Halfway along its travel: over the stage, not at the end of it.
        let at = (platform.at.0 + platform.travel * 0.5, platform.at.1);
        parts.push((Part::Moving, corner(at, platform.size)));
    }
    parts
}

/// The part of the room every picture shows: all that any offered stage has.
fn frame(stages: &SmashStages) -> Option<HitRect> {
    stages
        .offered
        .iter()
        .flat_map(|id| parts(&stages.stages[id], true))
        .map(|(_, rect)| rect)
        .reduce(|a, b| HitRect { min: a.min.min(b.min), max: a.max.max(b.max) })
}

/// Draw the stage the button names. Random has no picture.
pub(crate) fn sync_stage_picture(
    mut commands: Commands,
    select: Res<SmashSelect>,
    offer: Res<SmashStageOffer>,
    mut pictures: Query<(Entity, &mut StagePicture, &mut Node)>,
    packs: ambition_platformer2d::content::SelectedPacks,
) {
    let generation = packs.of(&crate::smash_pack::PACK);
    let shown = (*offer, !select.hazards_off);
    for (node, mut picture, mut style) in &mut pictures {
        if picture.0 == Some(shown) {
            continue;
        }
        picture.0 = Some(shown);
        commands.entity(node).despawn_related::<Children>();
        let stages = crate::stages::smash_stages_in(&generation);
        let (SmashStageOffer::Stage(stage), Some(frame)) = (*offer, frame(&stages)) else {
            style.display = Display::None;
            continue;
        };
        style.display = Display::Flex;
        let look = select_look(&generation);
        let scale = (PICTURE / frame.size()).min_element();
        let inset = (PICTURE - frame.size() * scale) * 0.5;
        for (part, rect) in parts(&stages.stages[stage.room_id()], shown.1) {
            let min = inset + (rect.min - frame.min) * scale;
            let size = (rect.size() * scale).max(Vec2::splat(MIN_THICKNESS));
            let (color, radius) = match part {
                Part::Solid => (look.ink(), 1.0),
                Part::Soft => (look.dim_ink(), 1.0),
                Part::Moving => (srgb(look.stage_moving), 1.0),
                Part::Hazard { round } => (srgb(look.stage_hazard), if round { size.min_element() * 0.5 } else { 0.0 }),
            };
            commands.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(min.x),
                    top: Val::Px(min.y),
                    width: Val::Px(size.x),
                    height: Val::Px(size.y),
                    border_radius: BorderRadius::all(Val::Px(radius)),
                    ..default()
                },
                BackgroundColor(color),
                ChildOf(node),
            ));
        }
    }
}
