//! Replacing a loaded module while the game runs.
//!
//! A developer rebuilds a module file; the composition stages its new code
//! here and publishes it through the engine's mechanical-edit protocol, so
//! the rollback timeline's owner decides when new code may become
//! authoritative (`MechanicalEditSet::{Propose, Admit, Publish}`, `Q120`).
//! This module only knows how to make a candidate and how to switch to it.
//!
//! ⭐ LAST-GOOD BY CONSTRUCTION. Staging re-admits the WHOLE composition with
//! the new modules. A candidate that admission refuses is never staged, so
//! the running code stays the code that runs.
//!
//! ⛔ LIVE RECORDS FOLLOW THE SCHEMA. The records the bodies and the session
//! carry were written under the old schema. At publication, a record whose
//! schema changed its fields is carried over by field tag
//! (`StateSchema::migrate`), and a record whose schema left the generation is
//! removed. A reload that changes a field kind, attachment, or save policy is
//! refused. Existing records keep their meaning under the running code.

use std::sync::Arc;

use ambition_extension_sdk::ModuleDescriptor;
use bevy::prelude::*;

use crate::admission::{Admitted, DeclaredModule, ModuleBackend, ModuleCode};
use crate::{AdmittedExtensions, ExtensionComposition, API_VERSION};

/// The candidate waiting for the mechanical-edit admission.
#[derive(Resource, Default)]
pub struct StagedModuleReplacement {
    candidate: Option<(Arc<Admitted>, Vec<DeclaredModule>)>,
    published: u32,
}

impl StagedModuleReplacement {
    /// The admission waiting for publication, for candidate-state validation.
    pub fn admitted(&self) -> Option<&Admitted> {
        self.candidate.as_ref().map(|(admitted, _)| admitted.as_ref())
    }

    pub fn is_staged(&self) -> bool {
        self.candidate.is_some()
    }

    /// How many reloads this App has published. A diagnostic.
    pub fn published(&self) -> u32 {
        self.published
    }
}

/// What a save road does with the schema keys a publication brings into the
/// generation (none of their records are live: a departed key's records were
/// removed). Called once, at the publication, with the new generation
/// admitted and before any invocation or save mirror under it.
pub type SchemaArrivalAdopter = fn(&mut World, &[ambition_extension_sdk::SchemaKey]);

/// The adopters a composition's save roads installed ([`adopt_arriving_schemas_with`]).
#[derive(Resource, Default)]
struct SchemaArrivalAdopters(Vec<SchemaArrivalAdopter>);

/// Install `adopter`: a save road whose saved rows can outlive their module
/// gives them back when a later publication brings the schema back.
pub fn adopt_arriving_schemas_with(app: &mut App, adopter: SchemaArrivalAdopter) {
    app.world_mut().get_resource_or_init::<SchemaArrivalAdopters>().0.push(adopter);
}

/// Publish the vocabulary of the generation at initial admission and at each committed reload.
#[derive(Resource,Default)]
struct Publications(Vec<fn(&mut World, &Admitted)>);

pub fn on_publication(app:&mut App, publish:fn(&mut World,&Admitted)) {
    app.world_mut().get_resource_or_init::<Publications>().0.push(publish);
}

pub(crate) fn publish_vocabulary(world:&mut World, admitted:&Admitted) {
    let Some(owners)=world.get_resource::<Publications>().map(|rows|rows.0.clone()) else{return;};
    for publish in owners { publish(world,admitted); }
}

/// A composition's check that a module candidate still serves what the
/// running content requires of it (a body's technique binding needs a
/// selected execution route). `Err` refuses the candidate before it is
/// staged; the running code stays. Given the running generation and the
/// candidate.
pub type CandidateLink = fn(&World, &Admitted, &Admitted) -> Result<(), String>;

#[derive(Resource, Default)]
struct CandidateLinks(Vec<CandidateLink>);

/// Install `link`, run on every module candidate before it is staged.
pub fn link_candidates_with(app: &mut App, link: CandidateLink) {
    app.world_mut().get_resource_or_init::<CandidateLinks>().0.push(link);
}

/// One rebuilt file: where it came from, and what it now exports.
pub struct LoadedArtifact {
    pub artifact: Arc<str>,
    pub backend: Arc<dyn ModuleBackend>,
    pub modules: Vec<ModuleDescriptor>,
}

/// Stage the modules of one reloaded file. See [`stage_loaded_replacements`].
pub fn stage_loaded_replacement(
    world: &mut World,
    artifact: &str,
    backend: Arc<dyn ModuleBackend>,
    modules: Vec<ModuleDescriptor>,
    saved: &[(crate::SaveRoad, crate::save::SavedRow)],
) -> Result<(), String> {
    stage_loaded_replacements(
        world,
        vec![LoadedArtifact {
            artifact: Arc::from(artifact),
            backend,
            modules,
        }],
        saved,
    )
}

/// Stage the modules of reloaded files as replacements: ONE candidate for
/// every file, admitted once. `Err` explains a refusal; the running code is
/// unchanged either way until [`publish_staged_replacement`].
/// Supply every saved row the composition can restore, with its save road.
///
/// ⛔ EVERY MODULE A FILE GAVE LEAVES WITH IT. The modules of a replaced file
/// are found by their origin (`ModuleCode::Loaded::artifact`), never by the
/// keys of the new build: a module the new build no longer exports must not
/// stay, running its old code.
///
/// ⛔ ONE CANDIDATE, BUILT ON WHAT IS ALREADY STAGED. Two files changed in
/// one poll, or a second change while the first waits for admission, are one
/// generation; a candidate built only from the published composition dropped
/// the other file's change.
pub fn stage_loaded_replacements(world: &mut World, artifacts: Vec<LoadedArtifact>, saved: &[(crate::SaveRoad, crate::save::SavedRow)]) -> Result<(), String> {
    stage_module_changes(world, artifacts, Vec::new(), saved)
}

/// [`stage_loaded_replacements`], and the files in `removed` leave: every
/// module they gave goes, and a linked module of the same key (still
/// declared under it) runs again. One candidate for all of it.
pub fn stage_module_changes(
    world: &mut World,
    artifacts: Vec<LoadedArtifact>,
    removed: Vec<Arc<str>>,
    saved: &[(crate::SaveRoad, crate::save::SavedRow)],
) -> Result<(), String> {
    let composition = world
        .get_resource::<ExtensionComposition>()
        .ok_or("the extension host has not admitted a composition yet")?;
    let changed_views_only = artifacts.iter().all(|artifact| artifact.modules.iter().all(ModuleDescriptor::is_presentation))
        && removed.iter().all(|artifact| composition.declared.iter().filter(|module| matches!(&module.code, ModuleCode::Loaded { artifact: was, .. } if was == artifact)).all(|module| module.descriptor.is_presentation()));
    let current = world
        .get_resource::<AdmittedExtensions>()
        .ok_or("the extension host has not admitted a composition yet")?
        .0
        .clone();
    let base = world
        .get_resource::<StagedModuleReplacement>()
        .and_then(|staged| staged.candidate.as_ref().map(|(_, declared)| declared.clone()))
        .unwrap_or_else(|| composition.declared.clone());
    let replaced: Vec<Arc<str>> = artifacts.iter().map(|a| a.artifact.clone()).chain(removed).collect();
    // A linked module of the same key stays, replaced again. Each replaced
    // file keeps the place of its first module and its `replaces`: the
    // declaration order is the serial order, and both are in the generation,
    // so a reload of the same bytes must not change either.
    let mut declared: Vec<DeclaredModule> = Vec::with_capacity(base.len());
    let mut places: Vec<(Arc<str>, usize, bool)> = Vec::new();
    for module in base {
        if let ModuleCode::Loaded { artifact, .. } = &module.code {
            if replaced.contains(artifact) {
                if !places.iter().any(|(seen, ..)| seen == artifact) {
                    places.push((artifact.clone(), declared.len(), module.replaces));
                }
                continue;
            }
        }
        declared.push(module);
    }
    let mut placed: Vec<(usize, usize, Vec<DeclaredModule>)> = Vec::new();
    for loaded in artifacts {
        let place = places.iter().position(|(seen, ..)| *seen == loaded.artifact);
        let replaces = place.is_none_or(|order| places[order].2);
        let modules: Vec<DeclaredModule> = loaded
            .modules
            .into_iter()
            .map(|descriptor| DeclaredModule {
                code: ModuleCode::Loaded {
                    backend: loaded.backend.clone(),
                    module: crate::admission::loaded_module_index(
                        loaded.backend.as_ref(),
                        &loaded.artifact,
                        &descriptor.key,
                    ),
                    artifact: loaded.artifact.clone(),
                },
                descriptor,
                replaces,
            })
            .collect();
        match place {
            Some(order) => placed.push((places[order].1, order, modules)),
            // A file that gave no module before goes at the end.
            None => declared.extend(modules),
        }
    }
    // From the last place to the first, so an insert does not move a place
    // that is still to come.
    placed.sort_by(|a, b| (b.0, b.1).cmp(&(a.0, a.1)));
    for (at, _, modules) in placed {
        declared.splice(at..at, modules);
    }
    let candidate = crate::admit_selected(API_VERSION, &composition.offers, &composition.save_roads, &declared, &composition.selections)
        .and_then(|mut candidate| {
            crate::ask::prepare(world, &mut candidate)?;
            crate::query::prepare(world, &mut candidate)?;
            crate::tables::check(world, &candidate)?;
            Ok(candidate)
        })
        .map_err(|refusals| {
        format!("the reloaded composition is refused:\n{}", crate::ask::refusal_lines(world, &refusals))
    })?;
    // Field tags keep compatible values at publication. A different kind on
    // the same tag would replace live values with defaults, so it is refused.
    for (key, schema) in &candidate.schemas {
        if schema.schema.attachment == ambition_extension_sdk::Attachment::View { continue; }
        if let Some(live) = current.schemas.get(key) {
            if let Some(reason) = crate::save::schema_migration_refusal(&schema.schema, &live.schema) {
                return Err(reason);
            }
        }
    }
    crate::save::validate_saved_rows(&candidate, saved)?;
    if let Some(links) = world.get_resource::<CandidateLinks>() {
        for link in &links.0 {
            link(world, &current, &candidate)?;
        }
    }
    let presentation_only = changed_views_only && candidate.digest == current.digest;
    world.resource_mut::<StagedModuleReplacement>().candidate = Some((Arc::new(candidate), declared));
    if presentation_only { publish_staged_replacement(world); }
    Ok(())
}

/// Drop the staged candidate unpublished. The running code stays. For a
/// candidate staged with a content generation that will not activate: the
/// pair is published together or not at all. Returns whether there was one.
pub fn discard_staged_replacement(world: &mut World) -> bool {
    world
        .get_resource_mut::<StagedModuleReplacement>()
        .is_some_and(|mut staged| staged.candidate.take().is_some())
}

/// Switch to the staged candidate. Call it only where the mechanical-edit
/// admission said `Publish`, or at the commit of the content generation it
/// was staged with. Returns whether there was a candidate.
pub fn publish_staged_replacement(world: &mut World) -> bool {
    let Some((admitted, declared)) = world
        .get_resource_mut::<StagedModuleReplacement>()
        .and_then(|mut staged| {
            let candidate = staged.candidate.take();
            if candidate.is_some() {
                staged.published += 1;
            }
            candidate
        })
    else {
        return false;
    };
    info!(
        "extension modules reloaded: admitted digest {:016x}; replaced {:?}",
        admitted.digest, admitted.replaced
    );
    let before = world.resource::<AdmittedExtensions>().0.clone();
    migrate_records(world, &before, &admitted);
    let arrived: Vec<ambition_extension_sdk::SchemaKey> = admitted
        .schemas
        .keys()
        .filter(|key| !before.schemas.contains_key(*key))
        .cloned()
        .collect();
    let selections = &world.resource::<ExtensionComposition>().selections;
    let generation = crate::ExtensionGeneration::with_selections(&declared, selections);
    world.insert_resource(generation);
    world.resource_mut::<ExtensionComposition>().declared = declared;
    publish_vocabulary(world,&admitted);
    world.insert_resource(AdmittedExtensions(admitted));
    if !arrived.is_empty() {
        let adopters = world.get_resource::<SchemaArrivalAdopters>().map(|a| a.0.clone()).unwrap_or_default();
        for adopt in adopters {
            adopt(world, &arrived);
        }
    }
    true
}

/// Carry every live record whose schema changed its fields over to the new
/// shape, by field tag (`StateSchema::migrate`), and remove every record of a
/// schema that left the generation. The publication is a mechanical edit the
/// timeline's owner admitted, so no rewind crosses it.
///
/// ⛔ A DEPARTED SCHEMA'S RECORDS GO. Kept, they stayed in the rollback state
/// and its checksum, and a later generation that brought the key back with
/// other fields read them as its own: the migration compares the generation
/// before with the one after, and in neither was there a record to migrate.
fn migrate_records(world: &mut World, before: &crate::Admitted, after: &crate::Admitted) {
    let departed = |key: &ambition_extension_sdk::SchemaKey| !after.schemas.contains_key(key);
    let mut bodies = world.query::<&mut crate::BodyRecords>();
    for mut records in bodies.iter_mut(world) {
        if records.0.records().iter().any(|r| departed(&r.key)) {
            records.0.retain_schemas(|key| !departed(key));
        }
    }
    let mut sessions = world.query::<&mut crate::SessionRecords>();
    for mut records in sessions.iter_mut(world) {
        if records.0.records().iter().any(|r| departed(&r.key)) {
            records.0.retain_schemas(|key| !departed(key));
        }
    }

    let changed: Vec<(&ambition_extension_sdk::SchemaKey, &crate::admission::AdmittedSchema, &crate::admission::AdmittedSchema)> = after
        .schemas
        .iter()
        .filter_map(|(key, new)| {
            let old = before.schemas.get(key)?;
            (old.shape != new.shape).then_some((key, old, new))
        })
        .collect();
    if changed.is_empty() {
        return;
    }
    let migrate = |records: &mut crate::RecordSet| {
        for (key, old, new) in &changed {
            if let Some(record) = records.get(key) {
                let migrated = new.schema.migrate(&old.schema, record);
                records.put((*key).clone(), new.shape, migrated);
            }
        }
    };
    let mut bodies = world.query::<&mut crate::BodyRecords>();
    for mut records in bodies.iter_mut(world) {
        migrate(&mut records.0);
    }
    let mut sessions = world.query::<&mut crate::SessionRecords>();
    for mut records in sessions.iter_mut(world) {
        migrate(&mut records.0);
    }
}
