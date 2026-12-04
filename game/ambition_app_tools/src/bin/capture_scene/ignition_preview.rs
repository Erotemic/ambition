use ambition_platformer2d::render::rendering::{FeatureVisual, PlayerVisual, PropVisual};
use ambition_platformer2d::vfx::ignition::{
    IgnitionIntent, IgnitionLooks, IgnitionSource, IgnitionSources, valid_intensity,
};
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
        if target.is_empty() || look.is_empty() || !valid_intensity(intensity) {
            return Err(invalid());
        }
        if IgnitionLooks::default().resolve(Some(look)).is_none() {
            return Err(format!("Unknown ignition preview look '{look}'."));
        }
        Ok(Self {
            target: target.into(),
            intensity,
            look: look.into(),
            tick,
        })
    }
}

pub(super) fn publish(
    mut commands: Commands,
    config: Res<super::SceneCaptureConfig>,
    tick: Res<ambition_platformer2d::time::SimTick>,
    mut visuals: Query<
        (
            Entity,
            Option<&FeatureVisual>,
            Option<&PropVisual>,
            Has<PlayerVisual>,
            Option<&mut IgnitionSources>,
        ),
        With<Sprite>,
    >,
) {
    let looks = IgnitionLooks::default();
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
        let Some((_, cue)) = cue else { continue };
        let Some(look) = looks.resolve(Some(&cue.look)) else {
            continue;
        };
        let source = IgnitionSource {
            producer: "capture.scene".into(),
            key: "preview".into(),
        };
        let intent = IgnitionIntent {
            look,
            intensity: cue.intensity,
        };
        if let Some(mut sources) = sources {
            sources.set(source, intent);
        } else if cue.intensity > 0.0 {
            let mut sources = IgnitionSources::default();
            sources.set(source, intent);
            commands.entity(entity).try_insert(sources);
        }
    }
}
