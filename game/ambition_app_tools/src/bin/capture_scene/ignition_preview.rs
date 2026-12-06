use ambition_platformer2d::render::rendering::{FeatureVisual, PlayerVisual, PropVisual};
use ambition_platformer2d::vfx::ignition::{
    valid_intensity, valid_key, IgnitionIntent, IgnitionLook, IgnitionLooks, IgnitionSource,
    IgnitionSources,
};
use ambition_platformer2d::world::governing_rules::RulesOf;
use bevy::prelude::*;

#[derive(Clone, Debug)]
pub(super) struct Cue {
    target: String,
    intensity: f32,
    look: String,
    tick: u64,
}

impl Cue {
    pub(super) fn parse(value: &str) -> Result<Self, String> {
        let invalid = || {
            "--ignition needs TARGET:LOOK:INTENSITY[@TICK] with an intensity in 0 to 2".to_owned()
        };
        let (cue, tick) = match value.rsplit_once('@') {
            Some((cue, tick)) => (cue, tick.parse().map_err(|_| invalid())?),
            None => (value, 0),
        };
        let (target, rest) = cue.split_once(':').ok_or_else(invalid)?;
        let (look, intensity) = rest.split_once(':').ok_or_else(invalid)?;
        let intensity = intensity.parse().map_err(|_| invalid())?;
        if target.is_empty() || !valid_key(look) || !valid_intensity(intensity) {
            return Err(invalid());
        }
        Ok(Self {
            target: target.into(),
            intensity,
            look: look.into(),
            tick,
        })
    }
}

pub(super) fn apply_ignition_cues(
    mut commands: Commands,
    config: Res<super::SceneCaptureConfig>,
    tick: Res<ambition_platformer2d::time::SimTick>,
    rules: RulesOf<IgnitionLooks>,
    mut reported: Local<bevy::platform::collections::HashSet<usize>>,
    mut visuals: Query<
        (
            Entity,
            Option<&FeatureVisual>,
            Option<&PropVisual>,
            Has<PlayerVisual>,
            Option<&mut IgnitionSources>,
        ),
        Or<(With<FeatureVisual>, With<PropVisual>, With<PlayerVisual>)>,
    >,
) {
    let builtins = IgnitionLooks::default();
    for (entity, feature, prop, player, sources) in &mut visuals {
        let cue = config
            .ignition
            .iter()
            .enumerate()
            .filter(|(_, cue)| {
                cue.tick <= tick.0
                    && (player && cue.target == "player"
                        || feature.is_some_and(|feature| feature.id == cue.target)
                        || prop
                            .is_some_and(|prop| prop.id == cue.target || prop.kind == cue.target))
            })
            .max_by_key(|(order, cue)| (cue.tick, *order));
        let Some((order, cue)) = cue else { continue };
        let look = rules
            .of(entity)
            .unwrap_or(&builtins)
            .resolve(Some(&cue.look));
        if look.is_none() {
            if reported.insert(order) {
                warn!(
                    "capture.scene: unknown ignition look '{}' on '{}'",
                    cue.look, cue.target
                );
            }
        }
        let source = IgnitionSource {
            producer: "capture.scene".into(),
            key: "preview".into(),
        };
        let intent = IgnitionIntent {
            look: look.unwrap_or(IgnitionLook::FIRE),
            intensity: look.map_or(0.0, |_| cue.intensity),
        };
        if let Some(mut sources) = sources {
            sources.set_named(source, cue.look.clone(), intent);
            if sources.is_empty() {
                commands.entity(entity).try_remove::<IgnitionSources>();
            }
        } else if intent.intensity > 0.0 {
            let mut sources = IgnitionSources::default();
            sources.set_named(source, cue.look.clone(), intent);
            commands.entity(entity).try_insert(sources);
        }
    }
}
