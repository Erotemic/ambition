//! A body's technique binding needs an execution route: a native system that
//! reads its edge ([`NativeTechniqueRoutes`]) or a selected module entry on
//! `technique_use` with its id as the selector. The binding and the route are
//! authored apart (a character row and a script), so each can change without
//! the other; this link is where a candidate that breaks the pair is refused.
//!
//! The bindings are what the content requires of any body: each character
//! row's techniques, each equipment row's technique grants (every level), and
//! each rules scope's driven techniques.

use ambition_characters::action_scheme::{DrivenTechniques, NativeTechniqueRoutes};
use ambition_entity_catalog::action_scheme::{ActionGate, ActionSpec};
use ambition_extension_host::Admitted;
use bevy::prelude::*;

/// One authored binding of a control slot to a technique.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TechniqueBinding {
    /// Where it is authored (`character forge_sentinel`, `item lightning`).
    pub source: String,
    pub slot: ambition_entity_catalog::action_scheme::ControlSlot,
    pub technique: String,
}

/// Present while module changes are staged together with a content change:
/// the content candidate is what the link must use, and it is checked when
/// that candidate is admitted, not against the content that runs now.
#[derive(Resource)]
pub struct ModulesStagedWithContent;

type Characters = ambition_characters::actor::character_catalog::CharacterCatalog;

type Items = ambition_items::ItemCatalog;

/// Every technique binding the running content authors.
pub fn required_technique_bindings(world: &World) -> Vec<TechniqueBinding> {
    bindings_with(world, None, None)
}

/// The bindings with a content candidate's catalogs in place of the running
/// ones: `characters` when it re-stages the cast, and `items` (the
/// candidate's item catalog, `Some(None)` when it has none). The rules are
/// always the running ones: driven techniques are declared in code, so they
/// change only with a build, which the startup link checks.
fn bindings_with(world: &World, characters: Option<&Characters>, items: Option<Option<&Items>>) -> Vec<TechniqueBinding> {
    let mut bindings = Vec::new();
    let mut push = |source: String, spec: &ActionSpec| {
        if let ActionGate::Technique(id) = &spec.gate {
            bindings.push(TechniqueBinding { source, slot: spec.slot, technique: id.clone() });
        }
    };
    if let Some(catalog) = characters.or_else(|| world.get_resource::<Characters>()) {
        for (id, entry) in catalog.iter() {
            for spec in &entry.techniques {
                push(format!("character {id}"), spec);
            }
        }
    }
    if let Some(items) = items.unwrap_or_else(|| world.get_resource::<Items>()) {
        for (_, meta) in items.rows() {
            for row in meta.wears.iter().chain(&meta.levels) {
                for spec in row.grants.iter().filter_map(ambition_characters::equipment::EquipmentGrant::technique) {
                    push(format!("item {} (row {})", meta.id, row.id), spec);
                }
            }
        }
    }
    if let Some(rules) = world.get_resource::<ambition_platformer2d_world::scoped_rules::DeclaredRules<DrivenTechniques>>() {
        for driven in rules.declared() {
            for spec in &driven.0 {
                push("rules (driven body)".to_owned(), spec);
            }
        }
    }
    bindings
}

/// Whether `admitted` (with the native routes) executes technique `id`.
fn served(native: Option<&NativeTechniqueRoutes>, modules: &std::collections::BTreeSet<&str>, id: &str) -> bool {
    native.is_some_and(|routes| routes.route(id).is_some()) || modules.contains(id)
}

/// The module candidate link ([`ambition_extension_host::reload::link_candidates_with`]):
/// refuse a candidate that takes away the execution route of a binding the
/// running generation serves. A binding that no route served before is not
/// this candidate's doing and does not refuse it.
pub fn link_module_candidate(world: &World, current: &Admitted, candidate: &Admitted) -> Result<(), String> {
    if world.contains_resource::<ModulesStagedWithContent>() {
        return Ok(());
    }
    let native = world.get_resource::<NativeTechniqueRoutes>();
    let before = ambition_abilities::extension::technique_module_routes(current);
    let after = ambition_abilities::extension::technique_module_routes(candidate);
    let mut lost: Vec<String> = required_technique_bindings(world)
        .into_iter()
        .filter(|binding| served(native, &before, &binding.technique) && !served(native, &after, &binding.technique))
        .map(|binding| format!("  - {} / {:?} / technique \"{}\": no selected module entry executes it any more (no `technique_use` selector \"{}\")",
            binding.source, binding.slot, binding.technique, binding.technique))
        .collect();
    lost.dedup();
    lost.extend(lost_move_effects(world, current, candidate));
    if lost.is_empty() {
        return Ok(());
    }
    Err(format!("the candidate leaves authored techniques without an execution route:\n{}", lost.join("\n")))
}

/// Each effect of the running cast that `current` answers as it is authored and
/// `candidate` does not: its entry is gone, or its `params` changed.
fn lost_move_effects(world: &World, current: &Admitted, candidate: &Admitted) -> Vec<String> {
    use ambition_combat::technique::support_with;
    let (Some(before), Some(after), Some(cast)) = (
        support_with(world, Some(current)),
        support_with(world, Some(candidate)),
        world.get_resource::<ambition_characters::prepared::PreparedCharacterRegistry>(),
    ) else {
        return Vec::new();
    };
    let mut lost = Vec::new();
    for (id, definition) in cast.iter() {
        let moves = definition.kit.projectable_moveset().into_iter().flat_map(|moveset| &moveset.moves);
        for mv in moves {
            for (site, effect) in mv.effect_refs() {
                if before.admit_at(Some(&site), effect).is_ok() {
                    if let Err(refusal) = after.admit_at(Some(&site), effect) {
                        lost.push(format!("  - character {id} / move {} / {site}: {refusal}", mv.id));
                    }
                }
            }
        }
    }
    lost
}

/// The content candidate link: refuse a candidate whose character or item
/// catalog binds a technique the selected module set does not execute, where
/// the running content's binding was served (or there was none). The selected
/// set is the staged module candidate when one waits to publish with this
/// content (a paired rename), else the running one. `characters` is the
/// candidate's character catalog, `None` when the candidate keeps the running
/// one; `items` is the candidate's item catalog, `None` when it has none.
pub fn link_content_candidate(world: &World, characters: Option<&Characters>, items: Option<&Items>) -> Result<(), Vec<String>> {
    let Some(current) = world.get_resource::<ambition_extension_host::AdmittedExtensions>() else {
        return Ok(());
    };
    let native = world.get_resource::<NativeTechniqueRoutes>();
    let staged = world
        .get_resource::<ambition_extension_host::reload::StagedModuleReplacement>()
        .and_then(|staged| staged.admitted());
    let running_routes = ambition_abilities::extension::technique_module_routes(&current.0);
    let selected_routes = ambition_abilities::extension::technique_module_routes(staged.unwrap_or(&current.0));
    let unserved_before: Vec<(String, String)> = required_technique_bindings(world)
        .into_iter()
        .filter(|binding| !served(native, &running_routes, &binding.technique))
        .map(|binding| (binding.source, binding.technique))
        .collect();
    let mut refusals: Vec<String> = bindings_with(world, characters, Some(items))
        .into_iter()
        .filter(|binding| !served(native, &selected_routes, &binding.technique))
        .filter(|binding| !unserved_before.iter().any(|(source, id)| *source == binding.source && *id == binding.technique))
        .map(|binding| format!("{} / {:?} / technique \"{}\": no selected execution route (no native route and no module entry with that `technique_use` selector)",
            binding.source, binding.slot, binding.technique))
        .collect();
    refusals.dedup();
    if refusals.is_empty() { Ok(()) } else { Err(refusals) }
}

/// Every binding the running content authors with no execution route.
fn unserved(world: &World) -> Vec<String> {
    let Some(admitted) = world.get_resource::<ambition_extension_host::AdmittedExtensions>() else {
        return Vec::new();
    };
    let native = world.get_resource::<NativeTechniqueRoutes>();
    let routes = ambition_abilities::extension::technique_module_routes(&admitted.0);
    let mut lines: Vec<String> = required_technique_bindings(world)
        .into_iter()
        .filter(|binding| !served(native, &routes, &binding.technique))
        .map(|binding| format!("  - {} / {:?} / technique \"{}\"", binding.source, binding.slot, binding.technique))
        .collect();
    lines.dedup();
    lines
}

/// The startup link: every technique the content binds must have a route.
/// There is no last good generation to keep, so a missing one refuses the
/// start, naming each.
///
/// It runs in `Startup`, after `ExtensionHostPlugin::finish` has admitted
/// the first module generation, and not in the sim schedule: a whole-world
/// reader there conflicts with every writer (the schedule's ordering guards
/// count those pairs), and an exclusive system ordered after
/// `ExtensionSet::Admit` added a sync point that leaked a refused candidate
/// session's reserved scope. An App that never calls `finish` admits on its
/// first sim tick instead, and is not checked here.
pub(crate) fn link_at_startup(world: &World) {
    if !world.contains_resource::<ambition_extension_host::AdmittedExtensions>() {
        return;
    }
    let missing = unserved(world);
    if !missing.is_empty() {
        panic!(
            "authored techniques have no execution route (no native route and no selected module entry \
             with that `technique_use` selector):\n{}",
            missing.join("\n")
        );
    }
}
