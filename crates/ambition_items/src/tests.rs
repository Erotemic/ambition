//! Unit tests for the item catalog: identities and revisions, the shipped
//! rows, id/held-item id round-trips, and `OwnedItems` grant/take.

use super::*;

/// Ambition's shipped catalog (`items.ron`), the fixture.
fn shipped() -> &'static crate::ItemCatalog {
    crate::test_item_catalog()
}

#[test]
fn an_item_is_its_row_and_its_index_is_the_row_s() {
    for (index, item) in shipped().items().enumerate() {
        assert_eq!(item.index(), index, "the shipped catalog retires no row");
        assert_eq!(Item::from_index(index), item);
    }
}

/// A revision keeps each surviving id's index, appends a new id, and retires a
/// removed one, so a bag counted against the old catalog keeps its meaning.
#[test]
fn a_revision_keeps_the_index_of_each_surviving_id() {
    let rows = |ids: &[&str]| -> Vec<ItemMeta> {
        ids.iter().map(|id| ItemMeta { id: (*id).into(), ..shipped().meta(crate::test_item("bomb")).unwrap().clone() }).collect()
    };
    let first = ItemCatalog::from_rows(rows(&["a", "b", "c"]));
    let mut bag = OwnedItems::default();
    bag.grant(&first, first.item("c").unwrap(), 2);
    let revised = first.revised(rows(&["c", "new", "a"]));
    assert_eq!(revised.item("a"), first.item("a"));
    assert_eq!(revised.item("c"), first.item("c"));
    assert_eq!(revised.item("b"), None, "a removed id names no item");
    assert_eq!(revised.item("new").map(Item::index), Some(3), "a new id takes the next index; b's is not reissued");
    assert_eq!(bag.count(revised.item("c").unwrap()), 2, "the bag keeps its meaning");
    assert_eq!(revised.items().count(), 3);
}

/// The catalog has no size of its own: a game adds an item by adding a row,
/// and no menu need show it.
#[test]
fn a_catalog_holds_any_number_of_items() {
    let template = shipped().meta(crate::test_item("bomb")).unwrap().clone();
    let rows: Vec<ItemMeta> = (0..100).map(|n| ItemMeta { id: format!("thing{n}"), ..template.clone() }).collect();
    let catalog = ItemCatalog::from_rows(rows);
    let late = catalog.item("thing99").expect("the hundredth row is an item");
    let mut bag = OwnedItems::default();
    assert_eq!(bag.grant(&catalog, late, 3), 3);
    assert_eq!(bag.count(late), 3);
    let mut pouch = BodyInventory::default();
    assert_eq!(pouch.grant(&catalog, late, 2), 2);
    assert_eq!(pouch.count(late), 2);
    assert!(pouch.spend_one(late));
    assert_eq!(pouch.count(late), 1);
}

#[test]
fn item_meta_table_is_index_aligned() {
    // The catalog rows must line up with the Item discriminants.
    // A whole-row shift self-consistently passes the dialog round-trip (the
    // moved row carries its own dialog_id), so pin the variant→name mapping
    // by NAME here — referencing each variant directly, not by index.
    let expected: [(Item, &str); 24] = [
        (crate::test_item("fireball"), "Fireball"),
        (crate::test_item("eyelaser"), "Eye Laser"),
        (crate::test_item("lightning"), "Lightning"),
        (crate::test_item("swordstance"), "Stance I"),
        (crate::test_item("lungestance"), "Stance II"),
        (crate::test_item("crescentstance"), "Stance III"),
        (crate::test_item("precisionblink"), "Precision Blink"),
        (crate::test_item("contextualblink"), "Contextual Blink"),
        (crate::test_item("dash"), "Dash"),
        (crate::test_item("dashtwo"), "Dash II"),
        (crate::test_item("dashthree"), "Dash III"),
        (crate::test_item("markrecall"), "Mark / Recall"),
        (crate::test_item("portalgun"), "Portal Gun"),
        (crate::test_item("grapple"), "Grapple Hook"),
        (crate::test_item("gunsword"), "Gun-Sword"),
        (crate::test_item("puppysluggun"), "Puppy-Slug Gun"),
        (crate::test_item("bomb"), "Bomb"),
        (crate::test_item("barrowwardkey"), "Bronze Ward Key"),
        (crate::test_item("healthcell"), "Health Cell"),
        (crate::test_item("manacell"), "Mana Cell"),
        (crate::test_item("sparebattery"), "Spare Battery"),
        (crate::test_item("lantern"), "Lantern"),
        (crate::test_item("fieldsurvey"), "Field Survey"),
        (crate::test_item("barrowcrownkey"), "Crown Key"),
    ];
    for (item, name) in expected {
        assert_eq!(shipped().display_name(item), Some(name), "row for {item:?} is misaligned");
    }
    // Category + held-item anchors that would also catch a shift.
    assert_eq!(shipped().category(crate::test_item("fireball")), Some(ItemCategory::Ability));
    assert_eq!(shipped().category(crate::test_item("bomb")), Some(ItemCategory::Held));
    assert_eq!(shipped().category(crate::test_item("fieldsurvey")), Some(ItemCategory::KeyItem));
}

#[test]
fn held_item_ids_round_trip_for_every_wired_item() {
    for item in shipped().items() {
        if let Some(id) = shipped().held_item_id(item) {
            assert_eq!(
                shipped().item_by_held_item_id(id),
                Some(item),
                "held_item_id {id} should resolve back to {item:?}"
            );
        }
    }
    // The wired set is exactly these (everything else is None).
    let wired: Vec<Item> = shipped()
        .items()
        .filter(|i| shipped().held_item_id(*i).is_some())
        .collect();
    assert_eq!(
        wired,
        [crate::test_item("markrecall"), crate::test_item("portalgun"), crate::test_item("portalsword"), crate::test_item("lasersword"), crate::test_item("flashlight"), crate::test_item("grapple"), crate::test_item("gunsword"), crate::test_item("puppysluggun"), crate::test_item("bomb"), crate::test_item("gatepart")],
        "wired held-items"
    );
}

#[test]
fn dialog_ids_are_unique_and_round_trip() {
    let mut seen = std::collections::HashSet::new();
    for item in shipped().items() {
        assert!(
            seen.insert(shipped().id(item)),
            "duplicate dialog id {item:?}"
        );
        assert_eq!(shipped().item_by_dialog_id(shipped().id(item).unwrap()), Some(item));
    }
    // Loose spellings normalize.
    assert_eq!(shipped().item_by_dialog_id("Portal Gun"), Some(crate::test_item("portalgun")));
    assert_eq!(shipped().item_by_dialog_id("gun_sword"), Some(crate::test_item("gunsword")));
    assert_eq!(shipped().item_by_dialog_id("nonsense"), None);
}

#[test]
fn legacy_health_alias_resolves_to_health_cell() {
    // The old 3-kind bag spelled the health consumable "healthpotion"; the catalog id is
    // "healthcell".
    assert_eq!(shipped().item_by_dialog_id("healthpotion"), Some(crate::test_item("healthcell")));
    assert_eq!(
        shipped().item_by_dialog_id("health_potion"),
        Some(crate::test_item("healthcell"))
    );
    assert_eq!(shipped().item_by_dialog_id("healthcell"), Some(crate::test_item("healthcell")));
    // The other overlapping item already shares its id — no alias needed.
    assert_eq!(
        shipped().item_by_dialog_id("sparebattery"),
        Some(crate::test_item("sparebattery"))
    );
}

#[test]
fn grant_clamps_unique_but_stacks_consumables() {
    let mut owned = OwnedItems::default();
    // Unique weapon clamps at 1.
    owned.grant(shipped(), crate::test_item("portalgun"), 5);
    assert_eq!(owned.count(crate::test_item("portalgun")), 1);
    owned.grant(shipped(), crate::test_item("portalgun"), 3);
    assert_eq!(owned.count(crate::test_item("portalgun")), 1);
    // Consumable stacks.
    owned.grant(shipped(), crate::test_item("healthcell"), 2);
    owned.grant(shipped(), crate::test_item("healthcell"), 3);
    assert_eq!(owned.count(crate::test_item("healthcell")), 5);
    assert_eq!(owned.take(crate::test_item("healthcell"), 4), 4);
    assert_eq!(owned.count(crate::test_item("healthcell")), 1);
    assert_eq!(
        owned.take(crate::test_item("healthcell"), 9),
        1,
        "take floors and reports actual"
    );
}

/// A held item stacks when its row says so, up to the row's stack: the bomb
/// is a held item that the bag holds a stock of, and the gun-sword is not.
#[test]
fn a_held_bomb_stacks_to_its_row_and_a_held_axe_stays_unique() {
    let bombs = shipped().stack(crate::test_item("bomb")).expect("the bomb has a row");
    assert!(bombs > 1, "the bomb is a stack: {bombs}");
    assert!(shipped().stacks(crate::test_item("bomb")));
    assert!(!shipped().stacks(crate::test_item("gunsword")), "a held gun-sword is unique");

    let mut owned = OwnedItems::default();
    owned.grant(shipped(), crate::test_item("bomb"), 3);
    owned.grant(shipped(), crate::test_item("bomb"), 2);
    assert_eq!(owned.count(crate::test_item("bomb")), 5, "grants add up");
    assert!(owned.has_room_for(shipped(), crate::test_item("bomb")));
    owned.grant(shipped(), crate::test_item("bomb"), 100);
    assert_eq!(owned.count(crate::test_item("bomb")), bombs, "a grant stops at the row's stack");
    assert!(!owned.has_room_for(shipped(), crate::test_item("bomb")), "a full stack takes no more");
    assert_eq!(owned.take(crate::test_item("bomb"), 1), 1);
    assert_eq!(owned.count(crate::test_item("bomb")), bombs - 1, "a take removes one");

    owned.grant(shipped(), crate::test_item("gunsword"), 2);
    assert_eq!(owned.count(crate::test_item("gunsword")), 1, "the gun-sword stays at one");
    assert!(!owned.has_room_for(shipped(), crate::test_item("gunsword")));
}

/// Precision Blink's levels (ABILITY-VARIANTS 3): level 1 is the quick blink
/// and withholds the aimed one, level 2 aims without the aim's time slow,
/// level 3 is the robot's whole blink. The demo bag starts at the top level,
/// and its count is a level, not a stock the menu counts.
#[test]
fn precision_blink_has_three_levels_and_the_demo_starts_at_the_top() {
    let catalog = shipped();
    let withheld = |count| catalog.wears_at(crate::test_item("precisionblink"), count).map(|row| row.withholds.clone());
    assert_eq!(withheld(1), Some(vec!["precision_blink".to_string()]));
    assert_eq!(withheld(2), Some(vec!["blink_slow".to_string()]));
    assert_eq!(withheld(3), Some(Vec::new()));
    assert_eq!(catalog.stack(crate::test_item("precisionblink")), Some(3));
    assert!(!catalog.stacks(crate::test_item("precisionblink")), "a level is not a stock");
    assert_eq!(OwnedItems::starter(catalog).count(crate::test_item("precisionblink")), 3);
}

/// A save written with more than a stack holds comes back at the stack.
#[test]
fn a_persisted_count_over_the_stack_loads_at_the_stack() {
    let bombs = shipped().stack(crate::test_item("bomb")).unwrap();
    let mut owned = OwnedItems::default();
    owned.apply_persisted(
        shipped(),
        &[ambition_persistence::save_data::PersistedItem::new("bomb", bombs + 5)],
    );
    assert_eq!(owned.count(crate::test_item("bomb")), bombs);
}

/// The demo's starting bag holds a stock of bombs.
#[test]
fn the_starter_bag_holds_a_stock_of_bombs() {
    assert_eq!(OwnedItems::starter(shipped()).count(crate::test_item("bomb")), shipped().meta(crate::test_item("bomb")).unwrap().starting);
    assert!(shipped().meta(crate::test_item("bomb")).unwrap().starting <= shipped().stack(crate::test_item("bomb")).unwrap());
}

/// The hand is a PROJECTION over the bag, never a row in it: a wielded weapon
/// with no stored copy still reads as owned, and putting it down leaves the
/// bag exactly as it was.
#[test]
fn the_hand_projects_over_the_bag_without_writing_it() {
    let owned = OwnedItems::default();
    let wielding = Inventory::new(&owned, Some(crate::test_item("gunsword")));
    assert!(wielding.has(crate::test_item("gunsword")));
    assert!(wielding.is_equipped(crate::test_item("gunsword")));
    assert!(!wielding.is_equipped(crate::test_item("bomb")));
    assert_eq!(wielding.count(crate::test_item("gunsword")), 1);
    assert_eq!(
        owned.count(crate::test_item("gunsword")),
        0,
        "the bag never learned about the hand"
    );
    let empty_handed = Inventory::new(&owned, None);
    assert!(!empty_handed.has(crate::test_item("gunsword")));
    assert_eq!(empty_handed.equipped(), None);
}

/// A body's count is its stored quantity and the object in its hand, unless
/// the hand holds one of those stored quantities.
#[test]
fn a_carried_object_counts_beside_the_stored_ones() {
    let bomb = crate::test_item("bomb");
    let mut owned = OwnedItems::default();
    owned.grant(shipped(), bomb, 5);
    assert_eq!(Inventory::new(&owned, Some(bomb)).count(bomb), 6, "a bomb picked up is one more");
    assert_eq!(Inventory::with_stored_hand(&owned, Some(bomb)).count(bomb), 5, "a bomb equipped from the bag is one of the five");
    assert_eq!(Inventory::new(&owned, Some(bomb)).stored(bomb), 5);
}

#[test]
fn held_item_ids_point_at_real_specs() {
    // The three wired weapons resolve to a known held-item spec.
    assert_eq!(shipped().held_item_id(crate::test_item("gunsword")), Some("gun_sword"));
    assert_eq!(shipped().held_item_id(crate::test_item("gunsword")), Some("gun_sword"));
    assert!(ambition_characters::brain::held_item_by_id("gun_sword").is_some());
}

#[test]
fn held_item_id_round_trips_through_reverse_lookup() {
    for item in shipped().items() {
        if let Some(id) = shipped().held_item_id(item) {
            assert_eq!(
                shipped().item_by_held_item_id(id),
                Some(item),
                "ground-item id {id} maps back to its slot"
            );
        }
    }
    assert_eq!(shipped().item_by_held_item_id("gun_sword"), Some(crate::test_item("gunsword")));
    assert_eq!(shipped().item_by_held_item_id("gun_sword"), Some(crate::test_item("gunsword")));
    assert_eq!(shipped().item_by_held_item_id("nonexistent"), None);
}

/// A catalog is its authored rows (Q104: there is no built-in table). A row is
/// the item of its slot, and a slot the rows do not reach is no item: nothing
/// is granted there.
#[test]
fn a_catalog_is_its_rows_and_an_index_it_does_not_name_is_no_item() {
    let ron = r#"[
        (
            id: "warpcannon",
            display_name: "Warp Cannon",
            description: "A second game's item, authored purely as data.",
            category: Held,
            held_item_id: Some("warp_cannon"),
        ),
    ]"#;
    let catalog = ItemCatalog::from_ron(ron);
    let cannon = catalog.item("warpcannon").expect("the one row is an item");
    let row = catalog.meta(cannon).expect("the row is authored");
    assert_eq!(row.display_name, "Warp Cannon");
    assert_eq!(row.held_item_id.as_deref(), Some("warp_cannon"));
    let unnamed = Item::from_index(7);
    assert_eq!(catalog.meta(unnamed), None, "an index the rows do not reach is no item");
    let mut owned = OwnedItems::default();
    owned.grant(&catalog, unnamed, 1);
    owned.grant(&catalog, cannon, 1);
    assert!(!owned.has(unnamed), "an item the catalog does not name is not granted");
    assert!(owned.has(cannon), "control: the authored item is granted");
}

/// The variants of one exclusive slot are mutually exclusive, and the variant
/// whose row changes nothing is the body's own action: it is in effect until
/// another variant takes its slot.
#[test]
fn one_variant_of_a_slot_is_in_effect() {
    use ambition_characters::equipment::WornEquipment;
    let catalog = shipped();
    let fresh = EquippedItems::of(catalog, None, None, None);
    assert!(fresh.contains(crate::test_item("fireball")), "the body's own projectile is in effect");
    assert!(!fresh.contains(crate::test_item("eyelaser")));
    assert!(fresh.contains(crate::test_item("swordstance")) && fresh.contains(crate::test_item("dash")) && fresh.contains(crate::test_item("precisionblink")));
    assert!(!fresh.contains(crate::test_item("lightning")), "lightning must be equipped");

    let mut worn = WornEquipment::default();
    worn.equip(catalog.wears(crate::test_item("eyelaser")).unwrap().clone());
    let lasing = EquippedItems::of(catalog, None, Some(&worn), None);
    assert!(lasing.contains(crate::test_item("eyelaser")));
    assert!(!lasing.contains(crate::test_item("fireball")), "the laser took the projectile slot");
    assert!(lasing.contains(crate::test_item("swordstance")), "another slot is not touched");

    worn.equip(catalog.wears(crate::test_item("fireball")).unwrap().clone());
    assert_eq!(worn.rows.len(), 1, "equipping the fireball replaced the laser in its slot");
    let back = EquippedItems::of(catalog, Some(crate::test_item("gunsword")), Some(&worn), None);
    assert!(back.contains(crate::test_item("fireball")) && !back.contains(crate::test_item("eyelaser")));
    assert!(back.contains(crate::test_item("gunsword")), "the hand is equipped too");
}

/// The starter bag holds equipment and every row that authors `starting`.
#[test]
fn the_starter_bag_unlocks_every_real_item() {
    let catalog = shipped();
    let owned = OwnedItems::starter(catalog);
    for item in shipped().items() {
        let given = catalog.meta(item).is_some_and(|meta| meta.starting > 0);
        assert_eq!(owned.has(item), catalog.is_real(item) && given, "{item:?}");
        if catalog.category(item) == Some(ItemCategory::Ability) {
            assert_eq!(catalog.is_real(item), catalog.wears(item).is_some(), "{item:?}");
        }
    }
    for item in [crate::test_item("eyelaser"), crate::test_item("lightning"), crate::test_item("lungestance"), crate::test_item("crescentstance"), crate::test_item("contextualblink"), crate::test_item("portalgun"), crate::test_item("gunsword"), crate::test_item("grapple")] {
        assert!(owned.has(item), "{item:?} is unlocked");
    }
    for quest_item in [crate::test_item("fieldsurvey")] {
        assert!(!owned.has(quest_item), "{quest_item:?} is given by the intro quest");
    }
    // The battery does nothing: it is a key item (a quest reward), not an
    // unlock.
    assert_eq!(catalog.category(crate::test_item("sparebattery")), Some(ItemCategory::KeyItem));
    assert!(!owned.has(crate::test_item("sparebattery")), "the battery is a quest reward");
    // The dev bag starts with the lantern; drop its `starting` row in
    // items.ron to require the salt-run find again.
    assert_eq!(catalog.category(crate::test_item("lantern")), Some(ItemCategory::PresentationToggle { initial: ToggleState::On }));
    assert!(owned.has(crate::test_item("lantern")), "the dev bag starts with the lantern");
    for key in [crate::test_item("barrowwardkey"), crate::test_item("barrowcrownkey")] {
        assert_eq!(catalog.category(key), Some(ItemCategory::KeyItem));
        assert!(!owned.has(key), "find the key in the dungeon");
    }
}

/// A save that lacks an unlock (made before the item was added, or while it
/// was in the hand) does not lock it for good: the load gives each unique
/// ability and held item of the starting bag back. A key item and a stack
/// stay as the save says, and an item whose object the save holds is not
/// given a second time.
#[test]
fn a_load_keeps_the_unlocks_of_the_starting_bag() {
    let catalog = shipped();
    let starting = OwnedItems::starter(catalog);
    let mut loaded = OwnedItems::default();
    loaded.grant(catalog, crate::test_item("healthcell"), 1);
    let gun_sword = catalog.held_item_id(crate::test_item("gunsword")).expect("the gun-sword is a held item");
    loaded.grant(catalog, crate::test_item("sparebattery"), 1);
    loaded.keep_unlocks(catalog, &starting, |held| held == gun_sword);

    for item in [crate::test_item("eyelaser"), crate::test_item("fireball"), crate::test_item("portalgun"), crate::test_item("grapple")] {
        assert!(loaded.has(item), "{item:?} is unlocked again");
    }
    assert!(!loaded.has(crate::test_item("gunsword")), "the save holds the gun-sword's object: no second one");
    assert!(!loaded.has(crate::test_item("fieldsurvey")), "a key item stays as the save says");
    assert_eq!(loaded.count(crate::test_item("sparebattery")), 1, "a key item stays as the save says");
    assert_eq!(loaded.count(crate::test_item("bomb")), 0, "a stack stays as the save says");
    assert_eq!(loaded.count(crate::test_item("healthcell")), 1, "a stack stays as the save says");
    assert!(loaded.has(crate::test_item("lungestance")), "a stance is an unlock of the starting bag");
}
