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

/// Every technique binding the running content authors.
pub fn required_technique_bindings(world: &World) -> Vec<TechniqueBinding> {
    let mut bindings = Vec::new();
    let mut push = |source: String, spec: &ActionSpec| {
        if let ActionGate::Technique(id) = &spec.gate {
            bindings.push(TechniqueBinding { source, slot: spec.slot, technique: id.clone() });
        }
    };
    if let Some(catalog) = world.get_resource::<ambition_characters::actor::character_catalog::CharacterCatalog>() {
        for (id, entry) in catalog.iter() {
            for spec in &entry.techniques {
                push(format!("character {id}"), spec);
            }
        }
    }
    if let Some(items) = world.get_resource::<ambition_items::ItemCatalog>() {
        for meta in items.rows() {
            for row in meta.wears.iter().chain(&meta.levels) {
                for spec in row.grants.iter().filter_map(ambition_characters::equipment::EquipmentGrant::technique) {
                    push(format!("item {} (row {})", meta.dialog_id, row.id), spec);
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
    if lost.is_empty() {
        return Ok(());
    }
    Err(format!("the candidate leaves authored techniques without an execution route:\n{}", lost.join("\n")))
}
