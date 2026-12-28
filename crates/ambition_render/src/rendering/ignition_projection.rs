//! Select the current ignition look for each visible occurrence.

use ambition_characters::actor::{CharacterForm, WornSkin};
use ambition_platformer2d_shared_tangle::lifecycle::{LiveRoomInstance, LiveRooms, PlayerVisual, RoomInstanceRoot};
use ambition_platformer2d_world::governing_rules::RulesOf;
use ambition_platformer2d_world::rooms::{LiveRoomSpecs, RoomFire, RoomFires};
use ambition_sim_view::{BodyPoseView, FeatureViewIndex};
use ambition_sprite_sheet::character::CharacterAnimator;
use ambition_vfx::{
    ignition::{
        IgnitionBinding, IgnitionIntent, IgnitionLooks, IgnitionSource, IgnitionSources,
        DEFAULT_LOOK, MAX_INTENSITY,
    },
    ignition_art::{FireDepth, IgnitionRegions},
    ignition_leases::IgnitionLeases,
};
use bevy::{platform::collections::HashMap, prelude::*};

use super::{body_image::WithBodyImageSource, world::PropTile, FeatureVisual, PropVisual};

pub struct DesiredIgnition {
    pub source: IgnitionSource,
    pub name: String,
    pub intent: IgnitionIntent,
    pub regions: IgnitionRegions,
    pub depth: FireDepth,
    pub(super) gravity: Option<Vec2>,
    pub(super) relative_air: Vec2,
}

#[derive(Resource, Default)]
pub struct IgnitionProjection(pub(super) HashMap<Entity, DesiredIgnition>);

impl IgnitionProjection {
    pub fn get(&self, body: Entity) -> Option<&DesiredIgnition> {
        self.0.get(&body)
    }

    pub fn iter(&self) -> impl Iterator<Item = (Entity, &DesiredIgnition)> {
        self.0.iter().map(|(&body, wanted)| (body, wanted))
    }

    fn consider(
        &mut self,
        visual: Entity,
        source: &IgnitionSource,
        name: &str,
        intent: IgnitionIntent,
    ) {
        if self.0.get(&visual).is_some_and(|old| {
            !source
                .priority(intent.intensity, &old.source, old.intent.intensity)
                .is_gt()
        }) {
            return;
        }
        self.0.insert(
            visual,
            DesiredIgnition {
                source: source.clone(),
                name: name.into(),
                intent,
                regions: IgnitionRegions::Generic,
                depth: FireDepth::Front,
                gravity: None,
                relative_air: Vec2::ZERO,
            },
        );
    }

    fn apply_binding(
        &mut self,
        visual: Entity,
        source: &IgnitionSource,
        looks: &IgnitionLooks,
        binding: &IgnitionBinding,
    ) {
        self.burn(visual, source, looks, binding, None);
    }

    /// Burn as `binding` says, at the level and with the look that a scene
    /// gave the fire. A fire that is out stays, with no intensity: its coals
    /// glow and smoke.
    fn burn(
        &mut self,
        visual: Entity,
        source: &IgnitionSource,
        looks: &IgnitionLooks,
        binding: &IgnitionBinding,
        scene: Option<&RoomFire>,
    ) {
        if binding.intensity > 0.0 {
            let level = scene.map_or(if binding.unlit { 0.0 } else { 1.0 }, RoomFire::level);
            let name = scene
                .and_then(|fire| fire.look.as_deref())
                .or(binding.look.as_deref())
                .or(looks.default.as_deref())
                .unwrap_or(DEFAULT_LOOK);
            if let Some(look) = looks.resolve(Some(name)) {
                self.consider(
                    visual,
                    source,
                    name,
                    IgnitionIntent {
                        look,
                        intensity: (binding.intensity * level).min(MAX_INTENSITY),
                    },
                );
            }
        }
        if let Some(wanted) = self.0.get_mut(&visual) {
            wanted.regions = binding.regions.clone();
            wanted.depth = binding.fire_depth();
        }
    }
}

/// The look of a body that `stated` names: the skin it wears, else its form.
fn burning_id<'a>(
    (form, skin): (&'a CharacterForm, Option<&'a WornSkin>),
    stated: impl Fn(&str) -> bool,
) -> Option<&'a str> {
    skin.map(WornSkin::id).into_iter().chain([form.id()]).find(|id| stated(id))
}

pub(super) fn project(
    mut projected: ResMut<IgnitionProjection>,
    native: Query<(Entity, &IgnitionSources)>,
    images: Query<(), WithBodyImageSource>,
    characters: Query<(&CharacterForm, Option<&WornSkin>)>,
    poses: Query<&BodyPoseView>,
    animators: Query<&CharacterAnimator>,
    roots: Query<
        (Entity, Option<&FeatureVisual>, Has<PlayerVisual>),
        (WithBodyImageSource, Or<(With<FeatureVisual>, With<PlayerVisual>)>),
    >,
    props: Query<(Entity, &PropVisual), (WithBodyImageSource, Without<PropTile>)>,
    leases: Option<Res<IgnitionLeases>>,
    features: Option<Res<FeatureViewIndex>>,
    rules: RulesOf<IgnitionLooks>,
    rooms: LiveRooms,
    specs: LiveRoomSpecs,
    fires: Query<(&LiveRoomInstance, &RoomFires), With<RoomInstanceRoot>>,
) {
    projected.0.clear();
    let authored_body = rules.any_live_declaration_matching(|look| {
        look.characters
            .values()
            .any(|binding| binding.intensity > 0.0)
    });
    let mut needs_body = authored_body || leases.as_ref().is_some_and(|leases| !leases.is_empty());
    for (entity, sources) in &native {
        needs_body |= !sources.is_empty();
        if images.contains(entity) {
            if let Some((source, name, intent)) = sources.named_winner() {
                projected.consider(entity, source, name, intent);
            }
        }
    }
    let needs_character_regions = !projected.0.is_empty()
        && rules.any_live_declaration_matching(|look| !look.characters.is_empty());
    let needs_props = rules.any_live_declaration_matching(|look| {
        !look.props.is_empty() || !look.prop_placements.is_empty()
    });
    if !needs_body && !needs_character_regions && !needs_props {
        return;
    }
    if needs_body || needs_character_regions {
        let authored_source = IgnitionSource {
            producer: "content".into(),
            key: "character".into(),
        };
        for (visual, feature, player) in &roots {
            let room = rooms.of(visual);
            let subject = if player {
                Some(visual)
            } else {
                feature.and_then(|feature| features.as_ref()?.source_in(&feature.id, room))
            };
            let Some(subject) = subject else { continue };
            if subject != visual {
                if let Ok((_, sources)) = native.get(subject) {
                    if let Some((source, name, intent)) = sources.named_winner() {
                        projected.consider(visual, source, name, intent);
                    }
                }
            }
            if let Some((source, name, intent)) =
                leases.as_ref().and_then(|lease| lease.winner(subject))
            {
                projected.consider(visual, source, name, intent);
            }
            let binding = rules.in_live_room(room).and_then(|looks| {
                let id = burning_id(characters.get(subject).ok()?, |id| looks.characters.contains_key(id))?;
                Some((looks, looks.characters.get(id)?))
            });
            let playing = || animators.get(visual).ok().and_then(CharacterAnimator::authored_row_frame);
            if let Some((looks, binding)) = binding.filter(|(_, binding)| binding.burns_during(playing())) {
                projected.apply_binding(visual, &authored_source, looks, binding);
            }
            if let Some(wanted) = projected.0.get_mut(&visual) {
                if let Ok(pose) = poses.get(subject) {
                    wanted.gravity = Some(pose.gravity_dir);
                    wanted.relative_air = -Vec2::from(pose.vel);
                }
            }
        }
    }
    if needs_props {
        let source = IgnitionSource {
            producer: "content".into(),
            key: "prop".into(),
        };
        // A room's props come together: its rules are looked up once for a run.
        let mut last = None;
        for (visual, prop) in &props {
            let room = rooms.of(visual);
            let looks = match last {
                Some((of, looks)) if of == room => looks,
                _ => last.insert((room, rules.in_live_room(room))).1,
            };
            let Some(looks) = looks else { continue };
            let Some(binding) = looks.prop_binding(&prop.id, &prop.kind) else { continue };
            let scene = fires
                .iter()
                .find(|(live, _)| Some(**live) == room)
                .and_then(|(_, fires)| fires.get(&prop.name));
            projected.burn(visual, &source, looks, binding, scene);
        }
    }
    for (visual, wanted) in &mut projected.0 {
        if let Some(looks) = rules.of(*visual) {
            let air = specs.spec_of(*visual)
                .and_then(|room| looks.room_air_velocity.get(&room.id))
                .copied().unwrap_or(looks.air_velocity);
            wanted.relative_air += Vec2::from_array(air);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_platformer2d_world::scoped_rules::{DeclaredRules, RulesScope};
    use ambition_sprite_fx::PreparedSpriteFrame;
    use ambition_vfx::ignition::IgnitionLook;

    #[test]
    fn prepared_images_receive_native_and_authored_ignition() {
        let mut looks = IgnitionLooks::default();
        looks.characters.insert("scout".into(), IgnitionBinding::default());
        looks.characters.insert("scout_costume".into(), IgnitionBinding { intensity: 0.6, ..default() });
        looks.props.insert("crate".into(), IgnitionBinding { intensity: 0.5, ..default() });
        looks.prop_placements.insert("crate_b".into(), IgnitionBinding {
            look: Some("cold_fire".into()), ..default()
        });
        let mut rules = DeclaredRules::default();
        rules.declare(RulesScope::EveryRoom, looks);
        let mut app = App::new();
        app.init_resource::<IgnitionProjection>()
            .insert_resource(rules)
            .add_systems(Update, project);
        // `project` reads the session's room set, so it runs only in a session.
        let room = ambition_platformer2d_world::rooms::RoomSpec::new(
            "room",
            ambition_platformer2d_core::World::new(
                "room",
                ambition_platformer2d_core::Vec2::new(640.0, 480.0),
                ambition_platformer2d_core::Vec2::new(16.0, 16.0),
                Vec::new(),
            ),
        );
        app.world_mut().spawn((
            ambition_platformer2d_shared_tangle::lifecycle::SessionRoot(
                ambition_platformer2d_shared_tangle::lifecycle::SessionScopeId(0),
            ),
            ambition_platformer2d_world::rooms::RoomSet::from_parts_or_panic("room", vec![room], Vec::new()),
        ));

        let frame = || PreparedSpriteFrame::colored(Color::WHITE, Vec2::splat(8.0));
        let source = IgnitionSource { producer: "test".into(), key: "fire".into() };
        let mut native = IgnitionSources::default();
        native.set_named(source.clone(), "cold_fire", IgnitionIntent { look: IgnitionLook::COLD_FIRE, intensity: 0.75 });
        let world = app.world_mut();
        let explicit = world.spawn((frame(), native)).id();
        let actor = world.spawn((frame(), PlayerVisual, CharacterForm::new("scout"))).id();
        let worn = |skin: &str| WornSkin(ambition_entity_catalog::CharacterId::new(skin));
        let costumed = world.spawn((frame(), PlayerVisual, CharacterForm::new("scout"), worn("scout_costume"))).id();
        let plain = world.spawn((frame(), PlayerVisual, CharacterForm::new("scout"), worn("scout_plain"))).id();
        let prop = world.spawn((frame(), PropVisual {
            id: "crate_a".into(), kind: "crate".into(), name: "Crate A".into(),
            draw: Default::default(), size: Vec2::splat(8.0), flip_x: false, flip_y: false,
        })).id();
        let mut cold_crate = world.get::<PropVisual>(prop).unwrap().clone();
        cold_crate.id = "crate_b".into();
        let cold_prop = world.spawn((frame(), cold_crate)).id();
        app.update();

        let projected = app.world().resource::<IgnitionProjection>();
        let explicit = projected.get(explicit).unwrap();
        assert_eq!(explicit.source, source);
        assert_eq!(explicit.name, "cold_fire");
        assert_eq!(explicit.intent.intensity, 0.75);
        assert_eq!(projected.get(actor).unwrap().intent.intensity, 1.0);
        assert_eq!(projected.get(plain).unwrap().intent.intensity, 1.0, "a costume with no look of its own burns as its form");
        assert_eq!(projected.get(costumed).unwrap().intent.intensity, 0.6, "a costume burns as itself");
        assert_eq!(projected.get(prop).unwrap().intent.intensity, 0.5);
        assert_eq!(projected.get(cold_prop).unwrap().name, "cold_fire");
    }
}
