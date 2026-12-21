//! A grab deploys a claw. A ledge anchor carries a plain cable.

use ambition_characters::actor::body::GrabLinePhase;
use ambition_platformer2d_shared_tangle::lifecycle::ActiveSessionScope;
use bevy::prelude::*;

pub enum TetherEffect {}
pub type TetherVisual = super::attached_visuals::BodyAttachedVisual<TetherEffect>;

#[derive(Resource)]
pub struct GrabSprite(Handle<Image>);

pub fn build_grab_sprite(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    commands.insert_resource(GrabSprite(images.add(claw::atlas())));
}

/// Crop the cable from the wrist end. This keeps the claw at its own scale.
fn place_claw(art: &mut Sprite, length: f32, phase: GrabLinePhase) {
    let column = match phase {
        GrabLinePhase::Cast(_) => 0,
        GrabLinePhase::Open => 1,
        GrabLinePhase::Retract => 2,
        GrabLinePhase::Reel(t) if t < 0.22 => 3,
        GrabLinePhase::Reel(t) if t < 0.50 => 4,
        GrabLinePhase::Reel(_) => 5,
    };
    let left = (column * claw::WIDTH) as f32;
    let bottom = claw::HEIGHT as f32;
    let height = (length * 2.0).clamp(2.0, bottom);
    art.rect = Some(Rect::new(
        left,
        bottom - height,
        left + claw::WIDTH as f32,
        bottom,
    ));
    art.custom_size = Some(Vec2::new(claw::WIDTH as f32 * 0.5, length.max(1.0)));
}

/// During startup the claw travels up to the first visible body on its path.
/// Only combat can confirm a grip. A miss still opens at the full clear reach.
fn cast_tip(
    bodies: &super::presented_bodies::PresentedBodies,
    owner: &super::presented_bodies::PresentedBody,
    grip: Vec2,
    tip: Vec2,
    fraction: f32,
) -> Vec2 {
    let span = tip - grip;
    let Some(direction) = span.try_normalize() else {
        return grip;
    };
    let reach = bodies
        .iter()
        .filter(|other| other.visible && other.visual != owner.visual && owner.shares_space(other))
        .filter_map(|other| {
            let offset = other.pos - grip;
            let along = offset.dot(direction);
            let extent = direction.perp().abs().dot(other.size) * 0.5;
            (along > 0.0 && offset.perp_dot(direction).abs() <= extent).then_some(along)
        })
        .fold(span.length(), f32::min);
    grip + direction * reach * fraction
}

pub fn sync_tether_visuals(
    mut commands: Commands,
    bodies: super::presented_bodies::PresentedBodies,
    wire: Option<Res<super::flyline::FlylineSprite>>,
    claw: Option<Res<GrabSprite>>,
    active_session: Option<Res<ActiveSessionScope>>,
    mut lines: Query<(
        Entity,
        &mut TetherVisual,
        &mut Transform,
        super::sprite_frame::WorldSpriteRaster,
    )>,
    roots: Query<&Transform, Without<TetherVisual>>,
) {
    let wire = wire.as_ref().map(|s| &s.handle);
    let claw = claw.as_ref().map(|s| &s.0);
    super::attached_visuals::reconcile_presented_visuals(
        &mut commands,
        &bodies,
        active_session.as_deref(),
        wire.or(claw),
        &mut lines,
        "Tether line",
        |body| {
            let z = super::flyline::body_z(&roots, body.visual);
            if let Some(line) = body.grab_reach {
                let tip = match line.phase {
                    GrabLinePhase::Cast(fraction) => {
                        cast_tip(&bodies, body, line.grip, line.tip, fraction)
                    }
                    _ => line.tip,
                };
                // The claw closes over the target. A hanging line passes behind it.
                Some((
                    tip,
                    line.grip,
                    z + super::flyline::WIRE_UNDER_BODY,
                    Some(line.phase),
                    claw?,
                ))
            } else {
                Some((body.line_anchor?, body.pos, z - super::flyline::WIRE_UNDER_BODY, None, wire?))
            }
        },
        |room, transform, art, (reach, at, z, phase, image)| {
            art.image = (*image).clone();
            art.rect = None;
            super::flyline::place_wire(room, transform, art, *reach, *at, *z);
            if let Some(phase) = phase {
                place_claw(art, reach.distance(*at), *phase);
            }
        },
    );
}

mod claw;

#[cfg(test)]
mod tests;
