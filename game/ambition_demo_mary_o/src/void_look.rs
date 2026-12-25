//! The field of the void about each void thing of Mary-O: the Void Star, the
//! Void Lizard, and the orb the Void Lizard throws.
//!
//! Presentation only. The field is the engine's
//! (`ambition_platformer2d::render::void_field`): this module says which
//! visuals of Mary-O are void things, and how far the field of each goes. A
//! void thing is whole with no field: it is a sprite.
//!
//! Mary-O with the quasar is the light the void can not take: she has a ward
//! about her (`VoidWard`), and the picture near her keeps its colour. She has
//! it in her cosmic form at all times.

use std::collections::HashSet;

use bevy::prelude::*;

use ambition_platformer2d::combat::actor_tuning::ActorConfig;
use ambition_platformer2d::combat::components::FeatureId;
use ambition_platformer2d::entity_catalog::placements::CharacterBrain;
use ambition_platformer2d::projectiles::ProjectileVisualId;
use ambition_platformer2d::render::rendering::projectile_visuals::ProjectileVisual;
use ambition_platformer2d::render::rendering::{
    BodyFrameGeometry, BodyOwnedDrawableSync, FeatureVisual, PreparedSpriteFrame, SpriteVisualSync,
};
use ambition_platformer2d::characters::actor::{BodyHealth, Invulnerability, CharacterForm};
use ambition_platformer2d::render::rendering::PlayerVisual;
use ambition_platformer2d::platformer::lifecycle::{InRoomInstance, LiveRoomInstance};
use ambition_platformer2d::render::void_field::{VoidAura, VoidFieldPlugin, VoidWard};

/// The field of a void thing ends this many of its sizes from its middle. It
/// is wide: a field the size of the thing is not seen in play (Jon, 2026-10-11).
const AURA_SIZES: f32 = 4.4;
/// The size of a void thing whose sprite states no size, in world px.
const DEFAULT_VOID_SIZE: f32 = 40.0;
/// How much of the colour the field takes at its middle.
const AURA_STRENGTH: f32 = 1.0;
/// How far the ward of the quasar goes from her middle, in world px.
const QUASAR_WARD_RADIUS: f32 = 150.0;

/// Whether a body with this brain is a void thing.
fn is_void_brain(brain: &CharacterBrain) -> bool {
    matches!(
        brain,
        CharacterBrain::Custom(key)
            if key == crate::void_star::VOID_STAR_BRAIN_KEY || key == crate::void_lizard::VOID_LIZARD_BRAIN_KEY
    )
}

#[derive(Resource, Default)]
struct MaryOVoidInstalled;

/// This game supplies the aura on this entity.
#[derive(Component)]
pub struct MaryOVoidAura;

/// Install the field and the system that gives each void thing its aura.
/// Idempotent. An app that does not draw installs nothing.
pub fn install(app: &mut App) {
    if app.world().contains_resource::<MaryOVoidInstalled>() || app.get_sub_app(bevy::render::RenderApp).is_none() {
        return;
    }
    if !app.is_plugin_added::<VoidFieldPlugin>() {
        app.add_plugins(VoidFieldPlugin);
    }
    app.init_resource::<MaryOVoidInstalled>()
        .add_systems(
            Update,
            (
                reconcile_void_auras.after(SpriteVisualSync).after(BodyOwnedDrawableSync),
                ward_her_with_the_quasar,
            )
                .after(ambition_platformer2d::sim_view::FrameViewSync)
                .in_set(crate::MaryOPresentationSet),
        );
}

fn aura_of(size: Option<Vec2>, transform: &Transform) -> VoidAura {
    let size = size.unwrap_or(Vec2::splat(DEFAULT_VOID_SIZE)) * transform.scale.truncate().abs();
    VoidAura {
        radius: size.max_element() * AURA_SIZES,
        strength: AURA_STRENGTH,
    }
}

/// Set the field radius from the standing body frame or the projectile frame.
/// Match features by their live room and their authored ID.
#[allow(clippy::type_complexity)]
pub fn reconcile_void_auras(
    mut commands: Commands,
    bodies: Query<(&FeatureId, &ActorConfig, Option<&InRoomInstance>)>,
    visuals: Query<(Entity, &FeatureVisual, BodyFrameGeometry, Option<&InRoomInstance>, Option<&VoidAura>, Has<MaryOVoidAura>)>,
    shots: Query<(Entity, &ProjectileVisualId, &PreparedSpriteFrame, &Transform, Option<&VoidAura>, Has<MaryOVoidAura>), With<ProjectileVisual>>,
) {
    let void: HashSet<(Option<LiveRoomInstance>, &str)> = bodies
        .iter()
        .filter(|(_, config, _)| is_void_brain(&config.brain))
        .map(|(id, _, room)| (room.map(|room| room.0), id.as_str()))
        .collect();
    for (entity, visual, geometry, room, current, owned) in &visuals {
        let wanted = void
            .contains(&(room.map(|room| room.0), visual.id.as_str()))
            .then(|| aura_of(geometry.standing_size(), geometry.transform));
        set_aura(&mut commands, entity, current, wanted, owned);
    }
    for (entity, look, frame, transform, current, owned) in &shots {
        let wanted = (look.as_str() == crate::void_lizard::VOID_ORB_VISUAL)
            .then(|| aura_of(frame.raster.custom_size, transform));
        set_aura(&mut commands, entity, current, wanted, owned);
    }
}

/// Write the aura only when it changes.
fn set_aura(commands: &mut Commands, visual: Entity, current: Option<&VoidAura>, wanted: Option<VoidAura>, owned: bool) {
    match (current, wanted, owned) {
        (Some(_), _, false) => {}
        (Some(current), Some(wanted), _) if *current == wanted => {}
        (_, Some(wanted), _) => {
            commands.entity(visual).try_insert((wanted, MaryOVoidAura));
        }
        (_, None, true) => {
            commands.entity(visual).try_remove::<(VoidAura, MaryOVoidAura)>();
        }
        (None, None, false) => {}
    }
}

/// Give her the ward while she has the quasar, and take it away after.
fn ward_her_with_the_quasar(
    mut commands: Commands,
    bodies: Query<(Entity, &CharacterForm, &BodyHealth, Has<VoidWard>), With<PlayerVisual>>,
    packs: ambition_platformer2d::content::SelectedPacks,
) {
    let forms_row = crate::forms::mary_o_forms(&packs);
    let forms: &crate::forms::MaryOForms = &forms_row;
    for (body, worn, health, warded) in &bodies {
        // The quasar, or the form that is the quasar worn for good.
        let has_quasar = crate::cosmic::is_cosmic(worn.id())
            || (crate::powerups::is_her_form(forms, worn.id()) && health.health.invulnerable.holds(Invulnerability::EMPOWERED));
        if has_quasar && !warded {
            commands.entity(body).try_insert(VoidWard {
                radius: QUASAR_WARD_RADIUS,
                strength: 1.0,
            });
        } else if !has_quasar && warded {
            commands.entity(body).try_remove::<VoidWard>();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_headless_app_installs_no_field() {
        let mut app = App::new();
        install(&mut app);
        assert!(!app.is_plugin_added::<VoidFieldPlugin>());
    }

    fn body(world: &mut World, id: &str, brain: &str, room: LiveRoomInstance) -> Entity {
        let config = ActorConfig {
            tuning: Default::default(),
            brain: CharacterBrain::Custom(brain.into()),
            preserves_mirror_symmetry: false,
        };
        world.spawn((FeatureId::new(id), config, InRoomInstance(room))).id()
    }

    fn visual(world: &mut World, id: &str, size: f32, room: LiveRoomInstance) -> Entity {
        let frame = PreparedSpriteFrame::colored(Color::WHITE, Vec2::splat(size));
        world
            .spawn((FeatureVisual { id: id.into() }, frame, InRoomInstance(room)))
            .id()
    }

    fn reconcile(world: &mut World) {
        use bevy::ecs::system::RunSystemOnce;
        world.run_system_once(reconcile_void_auras).unwrap();
    }

    /// ⭐ R6: the aura of a visual follows its body, of its own live room.
    #[test]
    fn a_visual_has_the_aura_of_its_own_body_now() {
        let mut world = World::new();
        let (a, b) = (LiveRoomInstance::ACTIVATION, LiveRoomInstance::ACTIVATION.next());
        let lizard = body(&mut world, "lizard", crate::void_lizard::VOID_LIZARD_BRAIN_KEY, a);
        // Room B is the same definition: the same id, and not a void thing.
        body(&mut world, "lizard", "goomba", b);
        let in_a = visual(&mut world, "lizard", 40.0, a);
        let in_b = visual(&mut world, "lizard", 40.0, b);
        reconcile(&mut world);
        assert_eq!(world.get::<VoidAura>(in_a).map(|aura| aura.radius), Some(40.0 * AURA_SIZES));
        assert_eq!(world.get::<VoidAura>(in_b), None, "the body of the other live room is not void");
        let other_field = VoidAura { radius: 80.0, strength: 0.5 };
        world.entity_mut(in_b).insert(other_field);

        world.get_mut::<PreparedSpriteFrame>(in_a).unwrap().raster.custom_size = Some(Vec2::splat(60.0));
        reconcile(&mut world);
        assert_eq!(world.get::<VoidAura>(in_a).map(|aura| aura.radius), Some(60.0 * AURA_SIZES));

        world.get_mut::<Transform>(in_a).unwrap().scale = Vec3::new(-0.5, 2.0, 1.0);
        reconcile(&mut world);
        assert_eq!(world.get::<VoidAura>(in_a).map(|aura| aura.radius), Some(120.0 * AURA_SIZES));

        // Its body goes and the visual stays: its field goes.
        world.despawn(lizard);
        reconcile(&mut world);
        assert_eq!(world.get::<VoidAura>(in_a), None, "the old aura goes with its body");
        assert_eq!(world.get::<VoidAura>(in_b), Some(&other_field));
    }

    #[test]
    fn a_prepared_void_orb_has_a_field() {
        let mut world = World::new();
        let orb = world.spawn((
            ProjectileVisual,
            ProjectileVisualId(crate::void_lizard::VOID_ORB_VISUAL.into()),
            PreparedSpriteFrame::colored(Color::WHITE, Vec2::new(18.0, 24.0)),
        )).id();
        reconcile(&mut world);
        assert_eq!(world.get::<VoidAura>(orb).map(|aura| aura.radius), Some(24.0 * AURA_SIZES));
        world.entity_mut(orb).insert(ProjectileVisualId(crate::powerups::SPARK_VISUAL.into()));
        reconcile(&mut world);
        assert_eq!(world.get::<VoidAura>(orb), None);
    }
}
