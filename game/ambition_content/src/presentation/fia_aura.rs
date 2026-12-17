//! The field and fragments around Fia's powered looks.

use ambition_persistence::settings::ResolvedVisualQuality;
use ambition_platformer2d_shared_tangle::lifecycle::{
    InRoomInstance, PresentationOf, SessionScopedEntity, SpawnSessionScopedExt,
};
use ambition_render::rendering::planar_mesh::{
    install_planar_mesh_2d, PlanarUnitQuad, PreparedPlanarMesh,
};
use ambition_render::rendering::{
    ActorOverlaySet, BodyOwnedDrawableSync, FeatureVisual, PlayerVisual, RoomVisual,
};
use ambition_sprite_sheet::character::{CharacterAnim, CharacterAnimator};
use bevy::{
    prelude::*,
    reflect::TypePath,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
    sprite_render::{AlphaMode2d, Material2d, Material2dPlugin},
};

const FADE_SECONDS: f32 = 0.22;

#[derive(Asset, AsBindGroup, TypePath, Clone, PartialEq)]
struct FiaAuraMaterial {
    #[uniform(0)]
    field: Vec4,
}

impl Material2d for FiaAuraMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://ambition_content/presentation/shaders/fia_aura.wgsl".into()
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

#[cfg(feature = "card_view")]
impl ambition_render::rendering::card_view::CardMaterialSource for FiaAuraMaterial {}

#[derive(Component)]
struct FiaAura(Entity);

pub(super) fn install(app: &mut App) {
    if !app
        .world()
        .contains_resource::<bevy::asset::io::embedded::EmbeddedAssetRegistry>()
    {
        return;
    }
    ambition_platformer2d::content_asset!(app, "src/presentation/shaders/fia_aura.wgsl");
    if app.get_sub_app(bevy::render::RenderApp).is_none() {
        return;
    }
    app.add_plugins(Material2dPlugin::<FiaAuraMaterial>::default());
    install_planar_mesh_2d::<FiaAuraMaterial>(app);
    #[cfg(feature = "card_view")]
    ambition_render::rendering::card_view::install_card_mesh_material::<FiaAuraMaterial>(app);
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

fn placement(animator: &CharacterAnimator) -> Option<Transform> {
    let basis = animator.render_basis?;
    let idle = animator.spec.slot_for_anim(CharacterAnim::Idle);
    let trim = animator.spec.frame_trim_at(idle, 0);
    let logical = trim.logical.as_vec2();
    let size = trim.trimmed.as_vec2();
    let middle = (trim.offset.as_vec2() + size * 0.5) / logical;
    let center =
        (Vec2::new(middle.x - 0.5, 0.5 - middle.y) - basis.feet_anchor) * basis.render_size;
    let height = size.y / logical.y * basis.render_size.y;
    Some(
        Transform::from_translation(center.extend(-0.25)).with_scale(Vec3::new(
            height * 1.65,
            height * 1.72,
            1.0,
        )),
    )
}

#[allow(clippy::type_complexity)]
fn follow_fia(
    mut commands: Commands,
    quad: Res<PlanarUnitQuad>,
    mut materials: ResMut<Assets<FiaAuraMaterial>>,
    time: ambition_time::PresentationTime,
    quality: Option<Res<ResolvedVisualQuality>>,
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
    mut effects: Query<(
        &PreparedPlanarMesh<FiaAuraMaterial>,
        &mut Transform,
        Option<&InRoomInstance>,
    )>,
) {
    let particles = quality.as_ref().map_or(1.0, |quality| {
        let budget = &quality.budget.particles;
        if budget.max_particles == 0 {
            0.0
        } else {
            budget.spawn_rate_scale.min(1.0)
        }
    });
    let step = time.wall_dt().clamp(0.0, 0.1) / FADE_SECONDS;
    for (body, animator, current, session, room) in &actors {
        let level = aura_level(animator);
        if level == 0.0 && current.is_none() {
            continue;
        }
        let place = placement(animator);
        if let Some(FiaAura(aura)) = current {
            let in_room = effects
                .get_mut(*aura)
                .ok()
                .filter(|(_, _, stamp)| *stamp == room)
                .and_then(|(draw, transform, _)| {
                    Some((draw, transform, materials.get(&draw.material)?.field))
                });
            if let Some(((draw, mut transform, field), place)) = in_room.zip(place) {
                let strength = field.x + (level - field.x).clamp(-step, step);
                if strength > 0.0 || level > 0.0 {
                    if strength != field.x || particles != field.y {
                        if let Some(mut material) = materials.get_mut(&draw.material) {
                            material.field.x = strength;
                            material.field.y = particles;
                        }
                    }
                    transform.set_if_neq(place);
                    continue;
                }
            }
            commands.entity(*aura).try_despawn();
            commands.entity(body).try_remove::<FiaAura>();
        }
        let Some(place) = place.filter(|_| level > 0.0) else {
            continue;
        };
        let phase = (body.index().index() % 151) as f32 * 0.17;
        let material = materials.add(FiaAuraMaterial {
            field: Vec4::new(0.0, particles, phase, 0.0),
        });
        let aura = commands
            .spawn_session_scoped(
                super::overlay_scope_of(session, room),
                (
                    Name::new("Fia Void aura"),
                    RoomVisual,
                    ChildOf(body),
                    PresentationOf(body),
                    quad.prepare(material),
                    place,
                ),
            )
            .id();
        commands.entity(body).try_insert(FiaAura(aura));
    }
}
