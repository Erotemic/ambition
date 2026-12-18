//! The void about Fia's powered looks: the picture near her loses its colour
//! and tears (`ambition_render::void_field`).
//!
//! Her own field, its cuts and fragments, is authored in her sprite sheets
//! and is whole with every shader off. This is the room's answer to her: the
//! world goes to ink about her, slides in columns, and breaks into blocks.
//! The field stands on a child at the middle of her standing body, eases in
//! and out on the presentation clock, and is gone while she transforms (the
//! transformation row draws its own shroud).

use ambition_platformer2d_shared_tangle::lifecycle::{
    InRoomInstance, PresentationOf, SessionScopedEntity, SpawnSessionScopedExt,
};
use ambition_render::rendering::{
    ActorOverlaySet, BodyOwnedDrawableSync, FeatureVisual, PlayerVisual, RoomVisual,
};
use ambition_render::void_field::{VoidAura, VoidFieldPlugin, VoidRend};
use ambition_sprite_sheet::character::{CharacterAnim, CharacterAnimator};
use bevy::prelude::*;

const FADE_SECONDS: f32 = 0.22;

/// The body's field, on its child: its level now, eased toward the look's.
#[derive(Component)]
struct FiaAura(Entity);

#[derive(Component)]
struct FiaVoidField {
    level: f32,
}

pub(super) fn install(app: &mut App) {
    if app.get_sub_app(bevy::render::RenderApp).is_none() {
        return;
    }
    if !app.is_plugin_added::<VoidFieldPlugin>() {
        app.add_plugins(VoidFieldPlugin);
    }
    app.add_systems(
        Update,
        follow_fia
            .in_set(ActorOverlaySet)
            .in_set(BodyOwnedDrawableSync),
    );
}

fn aura_level(animator: &CharacterAnimator) -> f32 {
    if animator.current == CharacterAnim::Transform {
        return 0.0;
    }
    match animator.spec.target() {
        "fia_partial_void" => 0.55,
        "fia_void" => 1.0,
        "fia_descent_void" => 1.35,
        _ => 0.0,
    }
}

/// Where she is drawn: the middle of the frame shown now (her body and her
/// authored field), in her visual's space, and its size; and the height of
/// her standing frame, which sizes the field so it does not pulse with her
/// poses.
struct Drawn {
    center: Vec2,
    size: Vec2,
    standing: f32,
}

fn drawn(animator: &CharacterAnimator) -> Option<Drawn> {
    let basis = animator.render_basis?;
    let idle = animator.spec.frame_trim_at(animator.spec.slot_for_anim(CharacterAnim::Idle), 0);
    let trim = animator.spec.frame_trim_at(animator.drawn_row()?, animator.frame);
    let logical = trim.logical.as_vec2();
    let size = trim.trimmed.as_vec2();
    let middle = (trim.offset.as_vec2() + size * 0.5) / logical;
    // A mirror row's feet are at the mirrored anchor.
    let mut anchor = basis.feet_anchor;
    if animator.draws_mirror_row() {
        anchor.x = -anchor.x;
    }
    Some(Drawn {
        center: (Vec2::new(middle.x - 0.5, 0.5 - middle.y) - anchor) * basis.render_size,
        size: size / logical * basis.render_size,
        standing: idle.trimmed.y as f32 / idle.logical.y as f32 * basis.render_size.y,
    })
}

/// The field at `level` about a body drawn at `drawn`: the touched look's is
/// quiet and keeps her colours, the void forms' tear the picture and tone her
/// with it (she is black and white already), and Descent's goes wider.
fn field_at(level: f32, drawn: &Drawn) -> (VoidAura, VoidRend) {
    let radius = drawn.standing * (0.9 + 0.3 * level);
    let aura = VoidAura { radius, strength: (level * 0.95).min(1.0) };
    // The core left whole: the frame she is drawn in, her own field with it.
    let core = drawn.size * 0.5 / radius;
    let rend = VoidRend {
        amount: (level * 0.85 - 0.12).clamp(0.0, 1.0),
        core,
        tones_core: level >= 1.0,
    };
    (aura, rend)
}

#[allow(clippy::type_complexity)]
fn follow_fia(
    mut commands: Commands,
    time: ambition_time::PresentationTime,
    actors: Query<
        (
            Entity,
            &CharacterAnimator,
            Option<&FiaAura>,
            Option<&SessionScopedEntity>,
            Option<&InRoomInstance>,
        ),
        Or<(With<FeatureVisual>, With<PlayerVisual>)>,
    >,
    mut fields: Query<(
        &mut FiaVoidField,
        &mut VoidAura,
        &mut VoidRend,
        &mut Transform,
        Option<&InRoomInstance>,
    )>,
) {
    let step = time.wall_dt().clamp(0.0, 0.1) / FADE_SECONDS;
    for (body, animator, current, session, room) in &actors {
        let target = aura_level(animator);
        if target == 0.0 && current.is_none() {
            continue;
        }
        let drawn = drawn(animator);
        if let Some(FiaAura(field)) = current {
            let live = fields
                .get_mut(*field)
                .ok()
                .filter(|(.., stamp)| *stamp == room);
            if let Some(((mut state, mut aura, mut rend, mut transform, _), drawn)) =
                live.zip(drawn.as_ref())
            {
                let level = state.level + (target - state.level).clamp(-step, step);
                if level > 0.0 || target > 0.0 {
                    state.level = level;
                    let (next_aura, next_rend) = field_at(level, drawn);
                    aura.set_if_neq(next_aura);
                    rend.set_if_neq(next_rend);
                    transform.set_if_neq(Transform::from_translation(drawn.center.extend(0.0)));
                    continue;
                }
            }
            commands.entity(*field).try_despawn();
            commands.entity(body).try_remove::<FiaAura>();
        }
        let Some(drawn) = drawn.filter(|_| target > 0.0) else {
            continue;
        };
        // It starts at nothing and eases in.
        let (aura, rend) = field_at(0.0, &drawn);
        let field = commands
            .spawn_session_scoped(
                super::overlay_scope_of(session, room),
                (
                    Name::new("Fia Void field"),
                    RoomVisual,
                    ChildOf(body),
                    PresentationOf(body),
                    FiaVoidField { level: 0.0 },
                    aura,
                    rend,
                    Transform::from_translation(drawn.center.extend(0.0)),
                    Visibility::default(),
                ),
            )
            .id();
        commands.entity(body).try_insert(FiaAura(field));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_field_grows_with_the_look_and_leaves_her_body_whole() {
        let body = Drawn { center: Vec2::ZERO, size: Vec2::new(60.0, 100.0), standing: 100.0 };
        let (quiet_aura, quiet) = field_at(0.55, &body);
        let (full_aura, full) = field_at(1.0, &body);
        let (descent_aura, descent) = field_at(1.35, &body);
        assert!(quiet.amount < full.amount && full.amount < descent.amount);
        assert!(quiet_aura.radius < full_aura.radius && full_aura.radius < descent_aura.radius);
        assert!(!quiet.tones_core && full.tones_core && descent.tones_core);
        // Her drawn frame is inside the core at every level.
        for (aura, rend) in [(quiet_aura, quiet), (full_aura, full), (descent_aura, descent)] {
            assert_eq!(rend.core * aura.radius, Vec2::new(30.0, 50.0), "{aura:?} {rend:?}");
        }
        let (none, nothing) = field_at(0.0, &body);
        assert_eq!((none.strength, nothing.amount), (0.0, 0.0));
    }
}
