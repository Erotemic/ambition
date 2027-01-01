//! Convert an authored controller to a simulation spec when the catalog is assembled.

use ambition_entity_catalog::ParamValue;
use ambition_platformer2d_core::movement::{KernelEntry, MotionKernel, MotionKernels};
use ambition_platformer2d_core::{AxisSweptParams, MotionModelSpec};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AuthoredMotion {
    pub kernel: String,
    #[serde(default)]
    pub params: ParamValue,
}

type Reader = fn(&ParamValue, AxisSweptParams) -> Result<MotionModelSpec, String>;

#[derive(Clone, Debug, Default)]
pub struct MotionDeclarations(Vec<(Result<KernelEntry, String>, Reader)>);

impl MotionDeclarations {
    pub fn register<K: MotionKernel>(&mut self) {
        self.0.push((KernelEntry::of::<K>(), |value, walker| {
            let params = value.hydrate::<K::Params>().map_err(|e| e.to_string())?;
            KernelEntry::spec::<K>(&params, walker)
        }));
    }

    pub fn install(self, app: &mut bevy::app::App) -> Result<(), String> {
        let mut readers = BTreeMap::new();
        let mut entries = Vec::new();
        for (entry, read) in self.0 {
            let entry = entry?;
            readers.insert(entry.name(), read);
            entries.push(entry);
        }
        let kernels = MotionKernels::new(entries)?;
        if !readers.is_empty() {
            app.world_mut()
                .init_resource::<super::CharacterCatalogRegistry>();
            app.world_mut()
                .resource_mut::<super::CharacterCatalogRegistry>()
                .motion = MotionReaders(readers);
        }
        app.insert_resource(kernels);
        Ok(())
    }
}

#[derive(Clone, Debug, Default)]
pub(super) struct MotionReaders(BTreeMap<&'static str, Reader>);

impl MotionReaders {
    pub fn resolve(
        &self,
        motion: &AuthoredMotion,
        walker: AxisSweptParams,
    ) -> Result<MotionModelSpec, String> {
        let Some(read) = self.0.get(motion.kernel.as_str()) else {
            let names = self.0.keys().copied().collect::<Vec<_>>().join(", ");
            return Err(format!("unknown kernel. Registered kernels: [{}]", names));
        };
        read(&motion.params, walker)
    }
}

#[cfg(test)]
mod tests {
    use super::super::{test_fragments::A, CharacterCatalogFragment, CharacterCatalogRegistry};
    use super::*;
    use ambition_platformer2d_core::movement::{KernelBody, KernelTurn};

    #[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Climber {
        speed: f32,
    }

    impl MotionKernel for Climber {
        const ID: &'static str = "climb";
        type Params = Self;
        type State = ();
        fn step(_: &Self, _: &mut (), _: &mut KernelBody<'_, '_>) -> KernelTurn {
            KernelTurn::Walk
        }
        fn problems(params: &Self) -> Vec<String> {
            if params.speed > 0.0 {
                vec![]
            } else {
                vec!["speed must be positive".into()]
            }
        }
    }

    #[test]
    fn motion_errors_identify_the_source_and_the_kernel_before_publication() {
        let mut app = bevy::app::App::new();
        let mut declarations = MotionDeclarations::default();
        declarations.register::<Climber>();
        declarations.install(&mut app).unwrap();
        let assemble = |kernel: &str, params: &str| {
            let row = A.replace(
                "tags: []",
                &format!("motion: Some((kernel: \"{kernel}\", params: ({{{params}}}))), tags: []"),
            );
            let fragment =
                CharacterCatalogFragment::from_ron_at("cliffs.ron", "island", Some("alpha"), &row)
                    .unwrap();
            let mut registry = app.world().resource::<CharacterCatalogRegistry>().clone();
            registry.register(fragment).unwrap();
            registry.assemble()
        };
        for (kernel, params, reason) in [
            ("clamber", r#""speed": 2.0"#, "climb"),
            ("climb", r#""pace": 2.0"#, "pace"),
            ("climb", r#""speed": -2.0"#, "positive"),
        ] {
            let error = assemble(kernel, params).unwrap_err().to_string();
            for key in ["cliffs.ron", "alpha", kernel, reason] {
                assert!(error.contains(key), "{error}");
            }
        }
        let catalog = assemble("climb", r#""speed": 2.0"#).unwrap().catalog;
        assert!(matches!(
            catalog.motion_model_spec("alpha"),
            MotionModelSpec::Custom { .. }
        ));
    }
}
