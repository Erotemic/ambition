//! The `held_items` schema: what each held item of a game does in the hand.
//!
//! Each row defines a [`HELD_ITEM_SCHEMA`] id, and the other files that name an
//! item (its art, its row of the bag, a well, the hand of a character, a move)
//! refer to it, so a wrong name is refused when the pack is compiled.

use std::collections::BTreeMap;
use std::sync::Arc;

use ambition_content_pack::{
    AggregateOutcome, Aggregation, CapabilityId, ContentId, ContentKind, ContentSchemaHandler,
    DiagnosticCode, FacetOutcome, FacetSource, LoweredFragment, PreparedContentPack, RuntimeDisposition, SchemaId,
    SchemaRegistration, SchemaVersion, UnresolvedContentRef,
};

use super::{engine_base, AuthoredHeldItems, HeldItemRows};

/// The authored FILE kind.
pub const HELD_ITEMS_SCHEMA: &str = "held_items";
/// One held item.
pub const HELD_ITEM_SCHEMA: &str = "held_item";

/// The capability that owns the schema: the one of the item catalog.
const ITEMS_CAPABILITY: &str = "items";

/// A reference to a held item.
pub struct HeldItemRef;

impl ContentKind for HeldItemRef {
    const SCHEMA: &'static str = HELD_ITEM_SCHEMA;
    const NOUN: &'static str = "held item";
}

/// One look of a shot: a row of `projectile_visuals`, which the projectile
/// capability owns.
pub struct ProjectileVisualRef;

impl ContentKind for ProjectileVisualRef {
    const SCHEMA: &'static str = "projectile_visual";
    const NOUN: &'static str = "projectile look";
}

/// The looks that a shot names: its own, and one for each tier of its charge.
/// The empty name is the look of a shot that names none.
pub(crate) fn shot_looks<'a>(
    visual: Option<&'a str>,
    charge: Option<&'a crate::brain::RangedCharge>,
    declared_by: &'a ContentId,
) -> impl Iterator<Item = ambition_content_pack::PendingRef> + 'a {
    let tiers = charge.into_iter().flat_map(|charge| charge.visuals.iter().map(|look| ("ranged.charge.visuals", look.as_str())));
    visual
        .map(|look| ("ranged.visual", look))
        .into_iter()
        .chain(tiers)
        .filter(|(_, look)| !look.is_empty())
        .map(|(field, look)| UnresolvedContentRef::<ProjectileVisualRef>::new(look).pending(declared_by.clone(), field))
}

/// `field` of `declared_by` names the held item `id`.
pub fn held_item_ref(id: &str, declared_by: ContentId, field: &'static str) -> ambition_content_pack::PendingRef {
    UnresolvedContentRef::<HeldItemRef>::new(id).pending(declared_by, field)
}

struct HeldItemsSchema;

impl ContentSchemaHandler for HeldItemsSchema {
    fn check(&self, facet: &FacetSource<'_>, out: &mut FacetOutcome) {
        let rows = match facet.parse::<AuthoredHeldItems>() {
            Ok(rows) => rows,
            Err(diagnostic) => {
                out.report(diagnostic);
                return;
            }
        };
        for (id, row) in &rows {
            // A base of the engine is part of what the row says.
            let base = row.like.as_deref().and_then(engine_base);
            let item = facet.content_id_in(HELD_ITEM_SCHEMA, id);
            out.define(item.clone(), format!("{row:?}{base:?}"));
            if let Some(Some(shot)) = &row.ranged {
                let charge = shot.charge.as_ref().and_then(Option::as_ref);
                for look in shot_looks(shot.visual.as_ref().and_then(Option::as_deref), charge, &item) {
                    out.refer(look);
                }
            }
        }
        out.lower(rows);
    }

    /// `like` can name a row of another file, so the rows are lowered here.
    fn aggregate(&self, fragments: &[LoweredFragment<'_>], out: &mut AggregateOutcome) -> Aggregation {
        let mut all = AuthoredHeldItems::new();
        let mut files: BTreeMap<String, &str> = BTreeMap::new();
        for fragment in fragments {
            if let Some(rows) = fragment.get::<AuthoredHeldItems>() {
                files.extend(rows.keys().map(|id| (id.clone(), fragment.declared_path)));
                all.extend(rows.clone());
            }
        }
        match HeldItemRows::lower(&all) {
            Ok(rows) => out.lower(rows),
            Err(problems) => {
                for problem in problems {
                    let file = files.get(&problem.item).copied().unwrap_or(HELD_ITEMS_SCHEMA);
                    out.report(AggregateOutcome::refusal(DiagnosticCode::MalformedSource, problem.to_string()).in_source(file));
                }
            }
        }
        Aggregation::Defined
    }
}

/// The schema.
pub fn held_items_schema() -> SchemaRegistration {
    SchemaRegistration {
        id: SchemaId::new(HELD_ITEMS_SCHEMA),
        version: SchemaVersion(1),
        capability: CapabilityId::new(ITEMS_CAPABILITY),
        disposition: RuntimeDisposition::Runtime,
        doc: "The held items of a game, by id: the swing and the shot that an item gives, what a plain attack does \
              with it, and `like`, the row that it starts from.",
        handler: Arc::new(HeldItemsSchema),
    }
}

/// The rows the pack states, or `None` when it has no `held_items` source.
pub fn lowered_held_items(pack: &PreparedContentPack) -> Option<&HeldItemRows> {
    pack.lowered::<HeldItemRows>(&SchemaId::new(HELD_ITEMS_SCHEMA))
}
