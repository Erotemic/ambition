//! Select the current ignition look for each visible occurrence.

use ambition_characters::actor::CharacterForm;
use ambition_platformer2d_shared_tangle::lifecycle::{LiveRooms, PlayerVisual};
use ambition_platformer2d_world::governing_rules::RulesOf;
use ambition_sim_view::{BodyPoseView, FeatureViewIndex};
use ambition_vfx::{
    ignition::{
        IgnitionBinding, IgnitionIntent, IgnitionLooks, IgnitionSource, IgnitionSources,
        DEFAULT_LOOK,
    },
    ignition_art::IgnitionRegions,
    ignition_leases::IgnitionLeases,
};
use bevy::{platform::collections::HashMap, prelude::*};

use super::{world::PropTile, FeatureVisual, PropVisual};

pub struct DesiredIgnition {
    pub source: IgnitionSource,
    pub name: String,
    pub intent: IgnitionIntent,
    pub regions: IgnitionRegions,
    pub(super) gravity: Option<Vec2>,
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
                gravity: None,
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
        if binding.intensity > 0.0 {
            let name = binding
                .look
                .as_deref()
                .or(looks.default.as_deref())
                .unwrap_or(DEFAULT_LOOK);
            if let Some(look) = looks.resolve(Some(name)) {
                self.consider(
                    visual,
                    source,
                    name,
                    IgnitionIntent {
                        look,
                        intensity: binding.intensity,
                    },
                );
            }
        }
        if let Some(wanted) = self.0.get_mut(&visual) {
            wanted.regions = binding.regions.clone();
        }
    }
}

pub(super) fn project(
    mut projected: ResMut<IgnitionProjection>,
    native: Query<(Entity, &IgnitionSources, Has<Sprite>)>,
    characters: Query<&CharacterForm>,
    poses: Query<&BodyPoseView>,
    roots: Query<
        (Entity, Option<&FeatureVisual>, Has<PlayerVisual>),
        (With<Sprite>, Or<(With<FeatureVisual>, With<PlayerVisual>)>),
    >,
    props: Query<(Entity, &PropVisual), (With<Sprite>, Without<PropTile>)>,
    leases: Option<Res<IgnitionLeases>>,
    features: Option<Res<FeatureViewIndex>>,
    rules: RulesOf<IgnitionLooks>,
    rooms: LiveRooms,
) {
    projected.0.clear();
    let authored_body = rules.any_live_declaration_matching(|look| {
        look.characters
            .values()
            .any(|binding| binding.intensity > 0.0)
    });
    let mut needs_body = authored_body || leases.as_ref().is_some_and(|leases| !leases.is_empty());
    for (entity, sources, sprite) in &native {
        if sprite {
            if let Some((source, name, intent)) = sources.named_winner() {
                projected.consider(entity, source, name, intent);
            }
        } else {
            needs_body |= !sources.is_empty();
        }
    }
    let needs_character_regions = !projected.0.is_empty()
        && rules.any_live_declaration_matching(|look| !look.characters.is_empty());
    let needs_props = rules.any_live_declaration_matching(|look| !look.props.is_empty());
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
                if let Ok((_, sources, _)) = native.get(subject) {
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
                let character = characters.get(subject).ok()?;
                Some((looks, looks.characters.get(character.id())?))
            });
            if let Some((looks, binding)) = binding {
                projected.apply_binding(visual, &authored_source, looks, binding);
            }
            if let Some(wanted) = projected.0.get_mut(&visual) {
                wanted.gravity = poses.get(subject).ok().map(|pose| pose.gravity_dir);
            }
        }
    }
    if needs_props {
        let source = IgnitionSource {
            producer: "content".into(),
            key: "prop".into(),
        };
        for (visual, prop) in &props {
            let binding = rules
                .of(visual)
                .and_then(|looks| Some((looks, looks.props.get(&prop.kind)?)));
            if let Some((looks, binding)) = binding {
                projected.apply_binding(visual, &source, looks, binding);
            }
        }
    }
}
