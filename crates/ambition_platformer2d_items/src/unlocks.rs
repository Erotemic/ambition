//! Verbs that a player's body has only while the bag holds an item
//! ([`ambition_items::ItemMeta::unlocks`]).
//!
//! A story that starts weaker (no dash until a teacher installs it) states the
//! verb on the item. This source writes one authored access limit into each
//! controlled body's `AbilityContributions`: every verb that some catalog
//! item unlocks, less the verbs that an owned item unlocks. An access limit
//! is the kind that a permission grant lifts, so the developer's All
//! Abilities row (god mode) overrides it. The limit is on a player's own body:
//! an NPC, and a body that a player possesses or steers, has its own kit (a
//! bird flies, whoever drives it).

use bevy::prelude::*;

use ambition_items::{ItemCatalogRead, OwnedItems};
use ambition_platformer2d_core::{AbilityContribution, AbilityContributions, AbilitySet};
use ambition_platformer2d_shared_tangle::markers::PlayerEntity;

/// This source's key in a body's `AbilityContributions`.
pub const ITEM_UNLOCKS: &str = "items.unlocks";

/// The access limit that the bag puts on a player's body, or `None` when no
/// verb is withheld.
pub fn unlock_ceiling(catalog: &ambition_items::ItemCatalog, owned: &OwnedItems) -> Option<AbilitySet> {
    let mut ceiling = AbilitySet::ALL;
    let mut withheld = false;
    for verb in catalog.unlocking().flat_map(|(_, verbs)| verbs.iter()) {
        // Asked of the items, not folded from `AbilitySet::NONE`: that set has
        // the permissions every kit has (`ranged`), so it cannot state a lock.
        if catalog.licenses(owned, verb) {
            continue;
        }
        if let Some(flag) = ceiling.verb_mut(verb) {
            withheld = true;
            *flag = false;
        }
    }
    withheld.then_some(ceiling)
}

/// Write the bag's access limit on each player's own body, and withdraw it
/// from any other body.
pub fn withhold_unowned_item_verbs(
    owned: Option<Res<OwnedItems>>,
    items: ItemCatalogRead,
    powers: Option<Res<ambition_platformer2d_core::DeveloperPowers>>,
    mut bodies: Query<(&mut AbilityContributions, Has<PlayerEntity>)>,
) {
    // God mode's Every Item reads the bag as holding every item.
    let every_item = powers.is_some_and(|powers| powers.every_item);
    let ceiling = owned.as_deref().filter(|_| !every_item).and_then(|owned| unlock_ceiling(items.get(), owned));
    let term = ceiling.map(AbilityContribution::AccessCeiling);
    for (mut contributions, own) in &mut bodies {
        match term.filter(|_| own) {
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
            display_prop: None,
            stack: 1,
            use_effect: None,
            starting: 0,
            unlocks: unlocks.iter().map(|verb| verb.to_string()).collect(),
            restock_at_rest: 0,
            value: 0,
            scene: None,
            calls: None,
            looks: Default::default(),
            dye: None, dyed_parts: Vec::new(), dyed_icon: None,
        }
    }

    #[test]
    fn a_verb_is_open_while_the_bag_holds_any_item_that_unlocks_it() {
        let catalog = ItemCatalog::from_rows(vec![
            row("dash", &["dash"]),
            row("dashtwo", &["dash", "surge_dash"]),
            row("doublejump", &["double_jump"]),
            row("fireball", &["ranged"]),
        ]);
        let mut bag = OwnedItems::default();
        let ceiling = unlock_ceiling(&catalog, &bag).expect("an empty bag withholds");
        assert!(!ceiling.dash && !ceiling.double_jump && !ceiling.surge_dash && !ceiling.ranged);
        assert!(ceiling.jump && ceiling.attack, "a verb no item names is never withheld");
        bag.grant(&catalog, catalog.item("dash").unwrap(), 1);
        let ceiling = unlock_ceiling(&catalog, &bag).unwrap();
        assert!(ceiling.dash, "the plain dash item opens the dash");
        assert!(!ceiling.surge_dash && !ceiling.double_jump);
        for id in ["dashtwo", "doublejump", "fireball"] {
            bag.grant(&catalog, catalog.item(id).unwrap(), 1);
        }
        assert_eq!(unlock_ceiling(&catalog, &bag), None, "everything owned withholds nothing");
    }

    /// The limit is on the player's own body. A body that a player possesses
    /// keeps its own kit: a bird flies while the player has no flight.
    #[test]
    fn the_limit_is_on_the_players_own_body_only() {
        use ambition_characters::control::{DrivingParticipant, PlayerSlot};
        let mut app = App::new();
        app.insert_resource(ItemCatalog::from_rows(vec![row("flight", &["fly"])]));
        app.init_resource::<OwnedItems>();
        app.add_systems(Update, withhold_unowned_item_verbs);
        let own = app.world_mut().spawn((PlayerEntity, AbilityContributions::default())).id();
        let possessed = app
            .world_mut()
            .spawn((DrivingParticipant(PlayerSlot::PRIMARY), AbilityContributions::default()))
            .id();
        app.update();
        let limit = |body| app.world().get::<AbilityContributions>(body).unwrap().get(ITEM_UNLOCKS);
        assert!(matches!(limit(own), Some(AbilityContribution::AccessCeiling(kit)) if !kit.fly));
        assert_eq!(limit(possessed), None);
    }
}
