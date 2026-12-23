//! Verbs that a controlled body has only while the bag holds an item
//! ([`ambition_items::ItemMeta::unlocks`]).
//!
//! A story that starts weaker (no dash until a teacher installs it) states the
//! verb on the item. This source writes one authored access limit into each
//! controlled body's `AbilityContributions`: every verb that some catalog
//! item unlocks, less the verbs that an owned item unlocks. An access limit
//! is the kind that a permission grant lifts, so the developer's All
//! Abilities row (god mode) overrides it. A body that no participant drives
//! (an NPC) has its own kit and no limit.

use bevy::prelude::*;

use ambition_characters::control::DrivingParticipant;
use ambition_items::{ItemCatalogRead, OwnedItems};
use ambition_platformer2d_core::{AbilityContribution, AbilityContributions, AbilitySet};

/// This source's key in a body's `AbilityContributions`.
pub const ITEM_UNLOCKS: &str = "items.unlocks";

/// The access limit that the bag puts on a controlled body, or `None` when no
/// verb is withheld.
pub fn unlock_ceiling(catalog: &ambition_items::ItemCatalog, owned: &OwnedItems) -> Option<AbilitySet> {
    // The verbs an owned item opens.
    let mut open = AbilitySet::NONE;
    for (item, verbs) in catalog.unlocking().filter(|(item, _)| owned.has(*item)) {
        let _ = item;
        for verb in verbs {
            if let Some(flag) = open.verb_mut(verb) {
                *flag = true;
            }
        }
    }
    // Every other verb that some item names is withheld.
    let mut ceiling = AbilitySet::ALL;
    let mut withheld = false;
    for verb in catalog.unlocking().flat_map(|(_, verbs)| verbs.iter()) {
        let is_open = open.verb_mut(verb).is_some_and(|flag| *flag);
        if let Some(flag) = ceiling.verb_mut(verb).filter(|_| !is_open) {
            withheld |= *flag;
            *flag = false;
        }
    }
    withheld.then_some(ceiling)
}

/// Write the bag's access limit on each controlled body, and withdraw it from
/// a body that no participant drives.
pub fn withhold_unowned_item_verbs(
    owned: Option<Res<OwnedItems>>,
    items: ItemCatalogRead,
    powers: Option<Res<ambition_platformer2d_core::DeveloperPowers>>,
    mut bodies: Query<(&mut AbilityContributions, Has<DrivingParticipant>)>,
) {
    // God mode's Every Item reads the bag as holding every item.
    let every_item = powers.is_some_and(|powers| powers.every_item);
    let ceiling = owned.as_deref().filter(|_| !every_item).and_then(|owned| unlock_ceiling(items.get(), owned));
    let term = ceiling.map(AbilityContribution::AccessCeiling);
    for (mut contributions, driven) in &mut bodies {
        match term.filter(|_| driven) {
            Some(term) => {
                if contributions.get(ITEM_UNLOCKS) != Some(term) {
                    contributions.set(ITEM_UNLOCKS, term);
                }
            }
            None => {
                if contributions.get(ITEM_UNLOCKS).is_some() {
                    contributions.clear(ITEM_UNLOCKS);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_items::{ItemCatalog, ItemCategory, ItemMeta};

    fn row(id: &str, unlocks: &[&str]) -> ItemMeta {
        ItemMeta {
            id: id.into(),
            display_name: id.into(),
            description: String::new(),
            category: ItemCategory::KeyItem,
            held_item_id: None,
            wears: None,
            levels: Vec::new(),
            icon: None,
            stack: 1,
            use_effect: None,
            starting: 0,
            unlocks: unlocks.iter().map(|verb| verb.to_string()).collect(),
            restock_at_rest: 0,
            value: 0,
            scene: None,
            starts_off: false,
            looks: Default::default(),
        }
    }

    #[test]
    fn a_verb_is_open_while_the_bag_holds_any_item_that_unlocks_it() {
        let catalog = ItemCatalog::from_rows(vec![
            row("dash", &["dash"]),
            row("dashtwo", &["dash", "surge_dash"]),
            row("doublejump", &["double_jump"]),
        ]);
        let mut bag = OwnedItems::default();
        let ceiling = unlock_ceiling(&catalog, &bag).expect("an empty bag withholds");
        assert!(!ceiling.dash && !ceiling.double_jump && !ceiling.surge_dash);
        assert!(ceiling.jump && ceiling.attack, "a verb no item names is never withheld");
        bag.grant(&catalog, catalog.item("dash").unwrap(), 1);
        let ceiling = unlock_ceiling(&catalog, &bag).unwrap();
        assert!(ceiling.dash, "the plain dash item opens the dash");
        assert!(!ceiling.surge_dash && !ceiling.double_jump);
        for id in ["dashtwo", "doublejump"] {
            bag.grant(&catalog, catalog.item(id).unwrap(), 1);
        }
        assert_eq!(unlock_ceiling(&catalog, &bag), None, "everything owned withholds nothing");
    }
}
