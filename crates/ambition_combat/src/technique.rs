//! What this composition installed a technique handler for.
//!
//! ⛔⛔ **THE AUTHORITY IS `ambition_entity_catalog`'s AND THE SHELL IS HERE.**
//! `TechniqueSupport` is engine-free on purpose — authored content vocabulary
//! carries no bevy dependency — so the resource wrapper lives beside the crate
//! that owns effect EXECUTION (`damage_box::materialize_damage_boxes`,
//! [`crate::strike::EffectExecutionSet`]) rather than in the catalog.
//!
//! ⚠ AND NOT IN THE RUNTIME, which is where it was first written. The runtime
//! composes; `architecture-boundaries.md` does not admit a direct
//! `ambition_entity_catalog` dependency there, and the workspace policy said so
//! before this crate did. Composition still owns the INSTALLING — see
//! `combat_schedule::install_technique` — and names this vocabulary through the
//! mechanic crate it already depends on.

pub use ambition_entity_catalog::{
    check_hydrates, DeclaredKind, DeclaredParam, NestedReferences, ParamCheck, TechniqueConflict, TechniqueDelivery,
    TechniqueOffer, TechniqueParams, TechniqueRefusal, TechniqueSupport,
};

/// The techniques this composition installed handlers for.
///
/// ⭐ A KEY IN HERE MEANS SOMETHING INSTALLED ANSWERS IT, because the only way in
/// is the statement that adds the handler system. That is the property a
/// metadata registry cannot have, and the reason its predecessor —
/// `ParamSchemaRegistry`, which had zero production callers — could not tell a
/// misspelled effect key from a real one.
///
/// ⛔⛔ **IT STAYS HERE, AND A REVIEW HAD TO SAY SO.** It was briefly moved down
/// into `ambition_characters` so the preparation barrier — which lives there and
/// cannot depend on this crate — could read it. That was DEPENDENCY CONVENIENCE
/// WEARING OWNERSHIP'S CLOTHES, the same category of error as the earlier
/// `actor_spawn` mistake: what this table records is *which native handlers the
/// selected application composition installed*, which is composition/runtime
/// state and is not a fact about a character definition. Moving a resource down
/// the graph because the desired consumer cannot see upward does not move who
/// owns the fact.
///
/// ⇒ The check reaches it the other way instead, and needs no new abstraction:
/// [`TechniqueSupport`] is a plain data type in `ambition_entity_catalog`, which
/// `ambition_characters` already depends on, so composition passes the table
/// INTO a fallible preparation/publication function as an ordinary argument.
/// Neither dependency reverses.
#[derive(bevy::prelude::Resource, Default)]
pub struct InstalledTechniques(pub TechniqueSupport);

/// Who answers a key that no Rust statement declares.
const A_MODULE: &str = "a module entry";

/// Every technique that this composition answers: the declared ones, and each
/// key that an admitted module entry on `move_effect` or `struck` binds. The
/// entry's `params` are what an author may state. `None`: this composition
/// installs no techniques.
pub fn technique_support(world: &bevy::prelude::World) -> Option<TechniqueSupport> {
    let admitted = world.get_resource::<ambition_extension_host::AdmittedExtensions>();
    support_with(world, admitted.map(|admitted| &*admitted.0))
}

/// [`technique_support`] as it would be with the modules of `admitted`.
pub fn support_with(
    world: &bevy::prelude::World,
    admitted: Option<&ambition_extension_host::Admitted>,
) -> Option<TechniqueSupport> {
    use ambition_extension_sdk::Port as _;
    let mut support = world.get_resource::<InstalledTechniques>()?.0.clone();
    let mut answered: std::collections::BTreeMap<&str, TechniqueOffer> = Default::default();
    for entry in admitted.iter().flat_map(|admitted| &admitted.entries) {
        let trigger = &entry.descriptor.trigger;
        let delivery = if trigger.port == ambition_combat_port::MoveEffectPort::KEY {
            TechniqueDelivery::Action
        } else if trigger.port == ambition_combat_port::StruckPort::KEY {
            TechniqueDelivery::OnHit
        } else {
            continue;
        };
        if support.offer(&trigger.selector).is_some() {
            continue;
        }
        let offer = answered.entry(trigger.selector.as_ref()).or_insert_with(|| TechniqueOffer {
            owner: A_MODULE,
            params: TechniqueParams::Declared { by: entry.path.clone(), params: Vec::new() },
            references: NestedReferences::None,
            delivery,
        });
        if offer.delivery != delivery {
            offer.delivery = TechniqueDelivery::Either;
        }
        let TechniqueParams::Declared { params, .. } = &mut offer.params else { continue };
        for param in &entry.descriptor.params {
            // Several entries can answer one key; each states what it reads.
            match params.iter_mut().find(|known| known.name == param.name) {
                Some(known) => known.required |= param.initial.is_none(),
                None => params.push(DeclaredParam {
                    name: param.name.to_string(),
                    kind: declared_kind(&param.kind),
                    required: param.initial.is_none(),
                }),
            }
        }
    }
    for (key, offer) in answered {
        support.declare(key, offer).expect("a declared key was left out above");
    }
    Some(support)
}

fn declared_kind(kind: &ambition_extension_sdk::FieldKind) -> DeclaredKind {
    use ambition_extension_sdk::FieldKind;
    match kind {
        FieldKind::Bool => DeclaredKind::Flag,
        FieldKind::Vec2 => DeclaredKind::Point,
        FieldKind::Text { max_bytes } => DeclaredKind::Text { max_bytes: *max_bytes as usize },
        _ => DeclaredKind::Number,
    }
}
