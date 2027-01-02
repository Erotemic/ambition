//! Prepare the settings of each trigger or observation once per module load.
use crate::{Admitted, ObservationContext, Refusal};
use ambition_extension_sdk::{PortKey, script::QueryPort, structure::Field, wire::WireReader};
use bevy::prelude::*;
use std::{any::Any, collections::HashMap, sync::Arc};

type Prepare = fn(&[u8]) -> Result<Arc<dyn Any + Send + Sync>, String>;

#[derive(Default, Resource)]
struct Queries(HashMap<PortKey, Prepare>);

pub fn register<P: QueryPort>(app: &mut App) {
    app.world_mut().init_resource::<Queries>();
    app.world_mut()
        .resource_mut::<Queries>()
        .0
        .insert(P::KEY, |bytes| {
            let mut r = WireReader::new(bytes);
            let settings = P::Settings::read(&mut r).map_err(|e| format!("{e:?}"))?;
            r.finish().map_err(|e| format!("{e:?}"))?;
            P::check_settings(&settings)?;
            Ok(Arc::new(settings))
        });
}

pub(crate) fn prepare(world: &World, admitted: &mut Admitted) -> Result<(), Vec<Refusal>> {
    let registry = world.get_resource::<Queries>();
    let mut errors = Vec::new();
    for entry in &mut admitted.entries {
        entry.queries.clear();
        let desc = &entry.descriptor;
        let refusal = |key: &PortKey, reason: String| Refusal::Query {
            entry: entry.path.clone(),
            port: key.clone(),
            reason,
        };
        for (key, bytes) in &desc.queries {
            if (key != &desc.trigger.port && !desc.reads.contains(key)) || entry.queries.iter().any(|(k, _)| k == key) {
                errors.push(refusal(
                    key,
                    "the settings must name the trigger or one read exactly once".into(),
                ));
                continue;
            }
            let Some(decode) = registry.and_then(|r| r.0.get(key)) else {
                errors.push(refusal(key, "this port has no settings".into()));
                continue;
            };
            match decode(bytes) {
                Ok(settings) => entry.queries.push((key.clone(), settings)),
                Err(reason) => errors.push(refusal(key, reason)),
            }
        }
        if let Some(registry) = registry {
            for key in desc.reads.iter().chain([&desc.trigger.port]) {
                if registry.0.contains_key(key) && !desc.queries.iter().any(|(k, _)| k == key) {
                    errors.push(refusal(key, "missing settings".into()));
                }
            }
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

impl<'a> ObservationContext<'a> {
    pub fn settings<P: QueryPort>(&self) -> Option<&'a P::Settings> {
        self.admitted.settings::<P>()
    }
}

impl crate::AdmittedEntry {
    pub fn settings<P: QueryPort>(&self) -> Option<&P::Settings> {
        self.queries
            .iter()
            .find(|(key, _)| key == &P::KEY)?
            .1
            .downcast_ref()
    }
}
