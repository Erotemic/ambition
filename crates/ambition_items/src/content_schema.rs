//! The items capability's authored-content SCHEMA registration.
//!
//! `ambition_items` owns the item catalog, so it — not a central content enum,
//! not the compiler — says how an `items.ron` is read, what identities it mints,
//! and what is wrong with it.
//!
//! ## Identity is the `id`, not the position
//!
//! `items.ron` is a `Vec<ItemMeta>`. Each row names its item by `id`; the row
//! order is only the listing order. A game adds an item by adding a row, with
//! no compiled enumeration and no free cell to find: a menu's layout is a
//! separate presentation file. Two rows with one `id` are a conflict, since a
//! script asking for the id would get whichever the lookup reached first.

pub mod held_item_art;
pub mod item_wells;
pub mod wielded_item_art;
pub mod world_item_art;
pub mod worn_gear;

use std::sync::Arc;

use ambition_characters::held_items::content_schema::held_item_ref;
use ambition_content_pack::{
    CapabilityId, ContentId, ContentKind, ContentSchemaHandler, DiagnosticCode, FacetOutcome,
    FacetSource, RuntimeDisposition, SchemaId, SchemaRegistration, SchemaVersion,
};

use crate::{ItemCatalog, ItemMeta};

/// The capability that owns every schema in this module.
pub const ITEMS_CAPABILITY: &str = "items";

/// The authored FILE kind.
pub const ITEM_CATALOG_SCHEMA: &str = "item_catalog";
/// One authored item row.
pub const ITEM_SCHEMA: &str = "item";

/// The schema version this handler reads.
pub const ITEM_CATALOG_VERSION: SchemaVersion = SchemaVersion(1);

/// Typed reference marker, for shipped Rust consumers pointing at an item.
pub struct ItemRef;
impl ContentKind for ItemRef {
    const SCHEMA: &'static str = ITEM_SCHEMA;
    const NOUN: &'static str = "item";
}

use crate::{Dye, Dyes};

struct DyeRef;
impl ContentKind for DyeRef {
    const SCHEMA: &'static str = "dye";
    const NOUN: &'static str = "dye";
}

struct DyeSchema;
impl ContentSchemaHandler for DyeSchema {
    fn check(&self, facet: &FacetSource<'_>, out: &mut FacetOutcome) {
        let dyes = match facet.parse::<Vec<Dye>>() {
            Ok(dyes) => dyes,
            Err(error) => return out.report(error),
        };
        let mut ids = std::collections::BTreeSet::new();
        for dye in &dyes {
            if dye.id.trim().is_empty() || dye.name.trim().is_empty() || !ids.insert(&dye.id) {
                out.report(facet.diagnostic(DiagnosticCode::MalformedProviderBinding,
                    format!("Dye {:?} needs a unique id and a display name.", dye.id)));
                continue;
            }
            out.define(ContentId::new(facet.namespace, &SchemaId::new(DyeRef::SCHEMA), &dye.id), canonical(dye));
        }
        if !out.failed() {
            out.lower(Dyes(dyes));
        }
    }
}

pub fn dye_schema() -> SchemaRegistration {
    SchemaRegistration {
        id: SchemaId::new("dyes"),
        version: SchemaVersion(1),
        capability: CapabilityId::new(ITEMS_CAPABILITY),
        disposition: RuntimeDisposition::Runtime,
        doc: "Costume colours in menu order. Each row has an id, a name and three sRGB bytes.",
        handler: Arc::new(DyeSchema),
    }
}

pub fn lowered_dyes(pack: &ambition_content_pack::PreparedContentPack) -> Option<&Dyes> {
    pack.lowered::<Dyes>(&SchemaId::new("dyes"))
}

struct ItemCatalogSchema;

impl ContentSchemaHandler for ItemCatalogSchema {
    fn check(&self, facet: &FacetSource<'_>, out: &mut FacetOutcome) {
        let rows: Vec<ItemMeta> = match facet.parse() {
            Ok(rows) => rows,
            Err(diagnostic) => {
                out.report(diagnostic);
                return;
            }
        };

        declare(facet, &rows, out);

        // LOWER only when clean — a caller must never receive a runtime value
        // out of a pack that was refused.
        if !out.failed() {
            out.lower(ItemCatalog::from_rows(rows));
        }
    }
}

fn declare(facet: &FacetSource<'_>, rows: &[ItemMeta], out: &mut FacetOutcome) {
    if rows.len() > usize::from(u16::MAX) {
        out.report(facet.diagnostic(
            DiagnosticCode::MalformedSource,
            format!("the item catalog has {} rows; a catalog holds at most {}", rows.len(), u16::MAX),
        ));
    }

    let mut owners: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
    let mut worn_owners: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();

    for (index, row) in rows.iter().enumerate() {
        let item_id = row.id.trim();

        // Refuse the un-normalized spelling rather than silently rewriting it, so the id an
        // author reads in the file is the id scripts use.
        //
        // Compare normalization against the raw authored value; pre-trimming would
        // hide the whitespace this validation is meant to reject.
        let raw = row.id.as_str();
        let normalized: String = raw
            .chars()
            .filter(|c| c.is_alphanumeric())
            .flat_map(|c| c.to_lowercase())
            .collect();
        if !raw.trim().is_empty() && raw != normalized {
            out.report(
                facet
                    .diagnostic(
                        DiagnosticCode::MalformedProviderBinding,
                        format!(
                            "item row {index} has `id: \"{raw}\"`, which no \
                             script can reach — lookups normalize to `{normalized}`"
                        ),
                    )
                    .at_field("id")
                    .fix(format!(
                        "spell it `{normalized}`: lowercase, alphanumerics only"
                    )),
            );
        }

        // The authoring id is the identity. An empty one cannot be referred to
        // by `condition("inventory.holds", ...)` at all, so the row is unreachable content.
        if item_id.is_empty() {
            out.report(
                facet
                    .diagnostic(
                        DiagnosticCode::MalformedProviderBinding,
                        format!("item row {index} has an empty `id`"),
                    )
                    .at_field("id")
                    .fix(
                        "give it the stable lowercase id scripts use — \
                         `condition(\"inventory.holds\", \"portalgun\")` names an id, and an empty one is a row \
                         nothing can name",
                    ),
            );
            continue;
        }

        let id = ContentId::new(facet.namespace, &SchemaId::new(ITEM_SCHEMA), item_id);
        // The listing order decides each item's runtime index, so it is in the
        // canonical form: two packs that list the same rows in another order
        // are two catalogs.
        out.define(id.clone(), format!("row={index}\n{}", canonical(row)));

        // Two rows answering one `inventory.holds` is an authority conflict, not a
        // duplicate: every script asking the question gets whichever the lookup
        // reaches first.
        if let Some(first) = owners.insert(item_id, index) {
            out.report(
                facet
                    .diagnostic(
                        DiagnosticCode::ConflictingModuleContribution,
                        format!("item rows {first} and {index} share `id` `{item_id}`"),
                    )
                    .about(id.clone())
                    .at_field("id")
                    .fix(
                        "give one of them its own id — an id is what a script asks for, \
                         so two owners is a conflict rather than a duplicate",
                    ),
            );
        }

        if row.display_name.trim().is_empty() {
            out.report(
                facet
                    .diagnostic(
                        DiagnosticCode::MalformedProviderBinding,
                        format!("item `{item_id}` has an empty `display_name`"),
                    )
                    .about(id.clone())
                    .at_field("display_name"),
            );
        }

        // A stack of 0 is a slot the bag can never hold: every grant of it
        // adds nothing, and the item is unreachable.
        if row.stack == 0 {
            out.report(
                facet
                    .diagnostic(
                        DiagnosticCode::MalformedProviderBinding,
                        format!("item `{item_id}` has `stack: 0`, so the bag can hold none of it"),
                    )
                    .about(id.clone())
                    .at_field("stack")
                    .fix("use 1 for a unique item, or the most the bag holds for a stack"),
            );
        }

        declare_wears(facet, row, index, item_id, &id, &mut worn_owners, out);

        // A costume is only its looks, and only a costume has them.
        let is_costume = row.category == crate::ItemCategory::Costume;
        if let Some(dye) = &row.dye {
            out.refer(ambition_content_pack::UnresolvedContentRef::<DyeRef>::new(dye.as_str()).pending(id.clone(), "dye"));
        }
        if row.dyed_icon.as_deref().is_some_and(|icon| row.dye.is_none() || !icon.contains("{dye}")) {
            out.report(facet.diagnostic(DiagnosticCode::MalformedProviderBinding,
                format!("Item {item_id}: `dyed_icon` needs a `dye`, and `{{dye}}` in its path.")));
        }
        if row.dye.is_some() != !row.dyed_parts.is_empty() || (!is_costume && row.dye.is_some())
            || row.dyed_parts.iter().any(|name| name.trim().is_empty())
        {
            out.report(facet.diagnostic(DiagnosticCode::MalformedProviderBinding,
                format!("Item {item_id} needs a costume, a dye and the names of the parts to dye.")));
        }
        let empty_look = row.looks.iter().any(|(character, look)| character.trim().is_empty() || look.trim().is_empty());
        if is_costume == row.looks.is_empty() || empty_look {
            out.report(
                facet
                    .diagnostic(
                        DiagnosticCode::MalformedProviderBinding,
                        if empty_look {
                            format!("item `{item_id}` has an empty name in `looks`")
                        } else if is_costume {
                            format!("costume `{item_id}` names no `looks`, so wearing it changes nothing")
                        } else {
                            format!("item `{item_id}` is not a Costume, and it names `looks`")
                        },
                    )
                    .about(id.clone())
                    .at_field("looks")
                    .fix("a Costume gives each character that can wear it a look: `looks: {\"player\": \"player_pirate\"}`"),
            );
        }
        if (row.category == crate::ItemCategory::Vehicle) != row.calls.is_some() {
            out.report(
                facet
                    .diagnostic(
                        DiagnosticCode::MalformedProviderBinding,
                        format!("item `{item_id}` is a Vehicle or names what it `calls`, and not both"),
                    )
                    .about(id.clone())
                    .at_field("calls")
                    .fix("a Vehicle names the character it calls out: `calls: Some(\"patrol_car\")`"),
            );
        }
        if row.use_effect.is_some() && row.category != crate::ItemCategory::Consumable {
            out.report(
                facet
                    .diagnostic(
                        DiagnosticCode::MalformedProviderBinding,
                        format!("item `{item_id}` is not a Consumable, and it names a `use_effect`"),
                    )
                    .about(id.clone())
                    .at_field("use_effect")
                    .fix("only a consumable is used up: make it a Consumable, or remove `use_effect`"),
            );
        }
        if row.restock_at_rest > row.stack {
            out.report(
                facet
                    .diagnostic(
                        DiagnosticCode::MalformedProviderBinding,
                        format!("item `{item_id}` restocks to {} and its stack holds {}", row.restock_at_rest, row.stack),
                    )
                    .about(id.clone())
                    .at_field("restock_at_rest"),
            );
        }
        if row.starting > row.stack {
            out.report(
                facet
                    .diagnostic(
                        DiagnosticCode::MalformedProviderBinding,
                        format!("item `{item_id}` starts at {} and its stack holds {}", row.starting, row.stack),
                    )
                    .about(id.clone())
                    .at_field("starting"),
            );
        }

        for (index, verb) in row.unlocks.iter().enumerate() {
            let mut probe = ambition_platformer2d_core::AbilitySet::NONE;
            if probe.verb_mut(verb).is_none() && verb != crate::POSSESSION_VERB {
                out.report(
                    facet
                        .diagnostic(
                            DiagnosticCode::MalformedProviderBinding,
                            format!("item `{item_id}` unlocks `{verb}`, which is no ability verb"),
                        )
                        .about(id.clone())
                        .at_field(format!("unlocks[{index}]"))
                        .fix("name an `AbilitySet` field, such as `dash` or `double_jump`, or `possession`"),
                );
            }
        }

        // `None` means "not equippable"; `Some("")` means somebody started
        // wiring one and stopped. The first is a decision, the second is a
        // half-edit that equips nothing and reports nothing.
        if let Some(held) = row.held_item_id.as_deref().filter(|held| !held.trim().is_empty()) {
            out.refer(held_item_ref(held, id.clone(), "held_item_id"));
        }
        if row
            .held_item_id
            .as_deref()
            .is_some_and(|h| h.trim().is_empty())
        {
            out.report(
                facet
                    .diagnostic(
                        DiagnosticCode::MalformedProviderBinding,
                        format!("item `{item_id}` has an empty `held_item_id`"),
                    )
                    .about(id.clone())
                    .at_field("held_item_id")
                    .fix("name the HeldItem it grants, or use `None` to say it grants nothing"),
            );
        }
    }
}

/// Check how a row is WORN. Only an ability is worn, and a worn ability is
/// not also held: the two are different ways to equip, and one item is one of
/// them. Two items that wear one row id would make one row equip two cells.
fn declare_wears<'a>(
    facet: &FacetSource<'_>,
    row: &'a ItemMeta,
    index: usize,
    item_id: &str,
    id: &ContentId,
    worn_owners: &mut std::collections::BTreeMap<&'a str, usize>,
    out: &mut FacetOutcome,
) {
    let is_ability = row.category == crate::ItemCategory::Ability;
    if !is_ability && row.wears.is_some() {
        out.report(
            facet
                .diagnostic(
                    DiagnosticCode::MalformedProviderBinding,
                    format!("item `{item_id}` is not an Ability, and it names a `wears` row"),
                )
                .about(id.clone())
                .at_field("wears")
                .fix("only an ability is worn: make it an Ability, or remove `wears`"),
        );
    }
    if is_ability && row.held_item_id.is_some() {
        out.report(
            facet
                .diagnostic(
                    DiagnosticCode::MalformedProviderBinding,
                    format!("ability `{item_id}` names a `held_item_id`"),
                )
                .about(id.clone())
                .at_field("held_item_id")
                .fix("an ability is worn, not held: name its row in `wears`, or make the item Held"),
        );
    }
    let Some(worn) = row.wears.as_ref() else {
        if !row.levels.is_empty() {
            out.report(
                facet
                    .diagnostic(
                        DiagnosticCode::MalformedProviderBinding,
                        format!("item `{item_id}` names `levels` and no `wears` row for level 1"),
                    )
                    .about(id.clone())
                    .at_field("levels")
                    .fix("a level is a row worn after the first: name the level-1 row in `wears`"),
            );
        }
        return;
    };
    // Every level is a count the bag can hold, and each level's row takes the
    // first's slot, so wearing one replaces the other.
    if !row.levels.is_empty() && (row.stack as usize) < 1 + row.levels.len() {
        out.report(
            facet
                .diagnostic(
                    DiagnosticCode::MalformedProviderBinding,
                    format!(
                        "ability `{item_id}` has {} levels and `stack: {}`, so the bag can never hold its top level",
                        1 + row.levels.len(),
                        row.stack
                    ),
                )
                .about(id.clone())
                .at_field("stack")
                .fix(format!("the level is the bag's count: use `stack: {}`", 1 + row.levels.len())),
        );
    }
    // A withheld or lent verb is a field of the body's ability set, or the row
    // would withhold or lend nothing and say it does something.
    for worn_row in std::iter::once(worn).chain(&row.levels) {
        let named = worn_row.withholds.iter().map(|verb| ("withholds", verb))
            .chain(worn_row.lends.iter().map(|verb| ("lends", verb)));
        for (how, verb) in named {
            let mut probe = ambition_platformer2d_core::AbilitySet::ALL;
            if probe.verb_mut(verb).is_none() {
                out.report(
                    facet
                        .diagnostic(
                            DiagnosticCode::MalformedProviderBinding,
                            format!("ability `{item_id}`'s row `{}` {how} `{verb}`, which is no verb", worn_row.id),
                        )
                        .about(id.clone())
                        .at_field("wears")
                        .fix("name a field of the body's ability set (`blink`, `precision_blink`, `dash`, ...)"),
                );
            }
        }
    }
    for level in &row.levels {
        if worn.exclusive_slot.is_none() || level.exclusive_slot != worn.exclusive_slot {
            out.report(
                facet
                    .diagnostic(
                        DiagnosticCode::MalformedProviderBinding,
                        format!(
                            "ability `{item_id}`'s level row `{}` is not in its `wears` row's exclusive slot",
                            level.id
                        ),
                    )
                    .about(id.clone())
                    .at_field("levels")
                    .fix("name one exclusive slot on `wears` and on every level row, so a level replaces the one before"),
            );
        }
        if let Some(first) = worn_owners.insert(level.id.as_str(), index) {
            if first != index || level.id == worn.id {
                out.report(
                    facet
                        .diagnostic(
                            DiagnosticCode::ConflictingModuleContribution,
                            format!("item rows {first} and {index} both wear the row `{}`", level.id),
                        )
                        .about(id.clone())
                        .at_field("levels"),
                );
            }
        }
    }
    if worn.id.trim().is_empty() {
        out.report(
            facet
                .diagnostic(
                    DiagnosticCode::MalformedProviderBinding,
                    format!("ability `{item_id}` wears a row with an empty `id`"),
                )
                .about(id.clone())
                .at_field("wears"),
        );
        return;
    }
    if let Some(first) = worn_owners.insert(worn.id.as_str(), index) {
        out.report(
            facet
                .diagnostic(
                    DiagnosticCode::ConflictingModuleContribution,
                    format!("item rows {first} and {index} both wear the row `{}`", worn.id),
                )
                .about(id.clone())
                .at_field("wears")
                .fix("give each ability its own row id: the worn id is how a body says which ability it has"),
        );
    }
}

/// The canonical form a row contributes to the pack fingerprint. Semantic, not
/// the authored bytes: reflowing a comment must not move the fingerprint.
fn canonical<T: serde::Serialize>(value: &T) -> String {
    ron::ser::to_string(value).unwrap_or_else(|error| format!("<uncanonicalizable: {error}>"))
}

/// The catalog a prepared pack lowered to, if it carries one — the runtime's
/// load path.
pub fn lowered_item_catalog(
    pack: &ambition_content_pack::PreparedContentPack,
) -> Option<&ItemCatalog> {
    pack.lowered::<ItemCatalog>(&SchemaId::new(ITEM_CATALOG_SCHEMA))
}

#[cfg(test)]
mod tests;

/// The items capability's registration, for a composition to install.
pub fn item_catalog_schema() -> SchemaRegistration {
    SchemaRegistration {
        id: SchemaId::new(ITEM_CATALOG_SCHEMA),
        version: ITEM_CATALOG_VERSION,
        capability: CapabilityId::new(ITEMS_CAPABILITY),
        disposition: RuntimeDisposition::Runtime,
        doc: "The item catalog: one row per item, each named by its `id`. \
              Defines `item` identities keyed by `id`.",
        handler: Arc::new(ItemCatalogSchema),
    }
}
