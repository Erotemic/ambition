use super::*;
use ambition_platformer2d_shared_tangle::markers::{PlayerEntity, PrimaryPlayer};

fn app_with(save: AmbitionGameSave, owned: OwnedItems, wallet: i32) -> (App, Entity) {
    let mut app = App::new();
    app.insert_resource(ambition_items::test_item_catalog().clone());
    app.insert_resource(save);
    app.insert_resource(owned);
    app.init_resource::<ambition_platformer2d_shared_tangle::lifecycle::SaveRestored>();
    ambition_platformer2d_shared_tangle::lifecycle::insert_session_world_component(
        app.world_mut(),
        (
            crate::pickup::minted_horizon::MintedItemBaseline::default(),
            crate::pickup::minted_horizon::OwnedItemsBaseline::default(),
        ),
    );
    app.add_systems(
        Update,
        (
            restore_inventory_from_save,
            |mut restored: ResMut<ambition_platformer2d_shared_tangle::lifecycle::SaveRestored>| {
                restored.0 = true;
            },
            persist_inventory_to_save,
        )
            .chain(),
    );
    let player = app
        .world_mut()
        .spawn((PlayerEntity, PrimaryPlayer, BodyWallet { balance: wallet }))
        .id();
    (app, player)
}

/// A save made before the demo unlocked an item (or while the item was in the
/// hand, which is not saved) replaces the bag without it. The load gives the
/// unlocks of the session's starting bag back, and the checkpoint is that bag:
/// a death after the load keeps them too. Control: with no starting bag, the
/// save's bag is all there is.
#[test]
fn a_loaded_save_keeps_the_unlocks_of_the_starting_bag() {
    let catalog = ambition_items::test_item_catalog();
    let old_save = || {
        let mut save = AmbitionGameSave::default();
        save.data_mut().set_inventory(
            vec![ambition_persistence::save_data::PersistedItem::new(catalog.id(ambition_items::test_item("healthcell")).unwrap(), 2)],
            10,
        );
        save
    };

    let (mut control, _) = app_with(old_save(), OwnedItems::starter(catalog), 10);
    control.update();
    assert!(
        !control.world().resource::<OwnedItems>().has(ambition_items::test_item("eyelaser")),
        "control: with no starting bag the save's bag is all there is"
    );

    let (mut app, _) = app_with(old_save(), OwnedItems::starter(catalog), 10);
    app.insert_resource(crate::starting_bag::StartingBag::of(OwnedItems::starter(catalog)));
    app.update();
    let owned = app.world().resource::<OwnedItems>();
    for item in [ambition_items::test_item("eyelaser"), ambition_items::test_item("gunsword"), ambition_items::test_item("portalgun"), ambition_items::test_item("grapple")] {
        assert!(owned.has(item), "{item:?} stays unlocked after the load");
    }
    assert_eq!(owned.count(ambition_items::test_item("healthcell")), 2, "a stack is as the save says");
    assert_eq!(owned.count(ambition_items::test_item("bomb")), 0, "a stack is as the save says");
    assert!(
        ambition_platformer2d_shared_tangle::lifecycle::session_world_component::<
            crate::pickup::minted_horizon::OwnedItemsBaseline,
        >(app.world())
        .unwrap()
        .remembered()
        .has(ambition_items::test_item("eyelaser")),
        "the checkpoint holds the unlocks, so a death keeps them"
    );
}

#[test]
fn a_loaded_save_restores_items_and_wallet_over_the_starter() {
    let mut save = AmbitionGameSave::default();
    // HealthCell is a stacking consumable; Axe is a unique weapon (cap 1).
    save.data_mut().set_inventory(
        vec![
            ambition_persistence::save_data::PersistedItem::new(ambition_items::test_item_catalog().id(ambition_items::test_item("healthcell")).unwrap(), 4),
            ambition_persistence::save_data::PersistedItem::new(ambition_items::test_item_catalog().id(ambition_items::test_item("gunsword")).unwrap(), 1),
        ],
        137,
    );
    // Live state is the starter (Fireball etc.), wallet 0.
    let (mut app, player) = app_with(save, OwnedItems::starter(ambition_items::test_item_catalog()), 0);
    app.update();
    let owned = app.world().resource::<OwnedItems>();
    assert_eq!(
        owned.count(ambition_items::test_item("healthcell")),
        4,
        "restored the saved consumable count"
    );
    assert_eq!(owned.count(ambition_items::test_item("gunsword")), 1, "restored the unique weapon");
    assert_eq!(
        owned.count(ambition_items::test_item("fireball")),
        0,
        "the saved set REPLACES the starter"
    );
    assert_eq!(
        app.world().get::<BodyWallet>(player).unwrap().balance,
        137,
        "restored the saved wallet"
    );
}

#[test]
fn a_fresh_save_keeps_the_starter_and_then_persists_it() {
    // inventory_saved == false → fresh; keep the live starter + wallet.
    let (mut app, _player) = app_with(AmbitionGameSave::default(), OwnedItems::starter(ambition_items::test_item_catalog()), 25);
    app.update();
    let owned = app.world().resource::<OwnedItems>();
    assert!(
        owned.count(ambition_items::test_item("fireball")) > 0,
        "fresh save keeps the starter"
    );
    // …and persist wrote the starter + wallet back into the save.
    let data = app.world().resource::<AmbitionGameSave>().data().clone();
    assert!(
        data.inventory_saved(),
        "the fresh inventory is now marked saved"
    );
    assert_eq!(data.wallet(), 25, "wallet persisted");
    assert!(
        data.items()
            .iter()
            .any(|i| i.id == ambition_items::test_item_catalog().id(ambition_items::test_item("fireball")).unwrap()),
        "the starter items were written to the save"
    );
}

#[test]
fn a_fresh_process_adopts_the_post_load_bag_as_its_checkpoint_baseline() {
    let mut save = AmbitionGameSave::default();
    save.data_mut().set_inventory(
        vec![ambition_persistence::save_data::PersistedItem::new(
            ambition_items::test_item_catalog().id(ambition_items::test_item("healthcell")).unwrap(),
            4,
        )],
        37,
    );

    // Deliberately start from a DIFFERENT live bag and purse.
    let (mut app, _player) = app_with(save, OwnedItems::starter(ambition_items::test_item_catalog()), 5);
    app.update();

    let baseline = ambition_platformer2d_shared_tangle::lifecycle::session_world_component::<
        crate::pickup::minted_horizon::OwnedItemsBaseline,
    >(app.world())
    .unwrap();
    assert_eq!(baseline.remembered().count(ambition_items::test_item("healthcell")), 4);
    assert_eq!(
        baseline.remembered().count(ambition_items::test_item("fireball")),
        0,
        "the checkpoint baseline must be the bag AFTER load, not the starter bag that existed before it",
    );
    assert_eq!(
        baseline.purse(),
        37,
        "the baseline purse must be the loaded balance, or a death before the first checkpoint spends the save's coins",
    );
}

#[test]
fn round_trips_the_owned_counts_by_id() {
    // to_persisted / apply_persisted survive a round-trip (the storage half).
    // Consumables stack; unique items (Axe) cap at 1 via grant.
    let mut owned = OwnedItems::default();
    owned.grant(ambition_items::test_item_catalog(), ambition_items::test_item("gunsword"), 1);
    owned.grant(ambition_items::test_item_catalog(), ambition_items::test_item("healthcell"), 5);
    owned.grant(ambition_items::test_item_catalog(), ambition_items::test_item("manacell"), 2);
    let persisted = owned.to_persisted(ambition_items::test_item_catalog());
    let mut restored = OwnedItems::starter(ambition_items::test_item_catalog());
    restored.apply_persisted(ambition_items::test_item_catalog(), &persisted);
    assert_eq!(restored.count(ambition_items::test_item("gunsword")), 1);
    assert_eq!(restored.count(ambition_items::test_item("healthcell")), 5);
    assert_eq!(restored.count(ambition_items::test_item("manacell")), 2);
    assert_eq!(
        restored.count(ambition_items::test_item("fireball")),
        0,
        "apply replaces, not merges"
    );
}

/// ⛔⛤ **RESET NEW GAME WIPED THE SAVE AND THE NEXT PERSISTENCE PASS PUT THE OLD
/// RUN BACK — MEASURED BY A 2026-09-13 REVIEW, AND THIS ARM REPRODUCES IT.**
///
/// The reset writes `AmbitionGameSaveData::default()` and leaves `SaveRestored`
/// TRUE. If the old run's bag were still live, `persist_inventory_to_save` would
/// see the fresh save differ from it and write the OLD inventory and wallet back.
///
/// A New Game is a checkpoint restore to the fresh baseline, so this drives the
/// item domain's two commit reducers with the inputs a New Game pins: the
/// starter bag, no mints, and the fresh-run marker.
///
/// ⭐ **IT TICKS THE MIRROR, WHICH IS THE WHOLE POINT.** The damage is done by
/// the next persistence pass, so the test lets one happen.
#[test]
fn a_new_game_does_not_write_the_old_runs_inventory_back_into_the_fresh_save() {
    use crate::pickup::minted_horizon::{
        restore_owned_items_to_checkpoint, start_the_item_domain_fresh,
        ItemCheckpointRestoreInputs, OwnedItemsBaseline,
    };
    use bevy::ecs::system::RunSystemOnce as _;
    let mut save = AmbitionGameSave::default();
    save.data_mut().set_inventory(
        vec![ambition_persistence::save_data::PersistedItem::new(
            ambition_items::test_item_catalog().id(ambition_items::test_item("gunsword")).unwrap(),
            1,
        )],
        137,
    );
    // The demo's starting bag unlocks the gun-sword, so this run starts with a bag
    // without it: the gun-sword is what the OLD run acquired.
    let starter = || {
        let mut bag = OwnedItems::starter(ambition_items::test_item_catalog());
        bag.take(ambition_items::test_item("gunsword"), u32::MAX);
        bag
    };
    let mut owned = starter();
    owned.grant(ambition_items::test_item_catalog(), ambition_items::test_item("gunsword"), 1);
    let (mut app, player) = app_with(save, owned, 137);
    app.update();

    // ⚠ THE PREMISE: an old run actually in the save, the bag and the checkpoint.
    assert_eq!(app.world().resource::<AmbitionGameSave>().data().wallet(), 137);
    assert_eq!(
        app.world().resource::<OwnedItems>().count(ambition_items::test_item("gunsword")),
        1,
        "the fixture never acquired the old run's weapon"
    );
    assert_eq!(
        ambition_platformer2d_shared_tangle::lifecycle::session_world_component::<OwnedItemsBaseline>(app.world()).unwrap().remembered().count(ambition_items::test_item("gunsword")),
        1,
        "the fixture's checkpoint never held the old run's weapon"
    );

    // The commit's own work: the file is wiped, then the domain reducers run
    // with the pinned fresh inputs installed.
    *app.world_mut().resource_mut::<AmbitionGameSave>() = AmbitionGameSave::default();
    let mut fresh = OwnedItemsBaseline::default();
    fresh.adopt(starter());
    app.world_mut().insert_resource(ambition_platformer2d_shared_tangle::lifecycle::RestorePin(ItemCheckpointRestoreInputs {
        owned: fresh,
        grants: Default::default(),
        spends: Default::default(),
        changes: Default::default(),
        kept: Default::default(),
    }));
    app.world_mut()
        .insert_resource(ambition_platformer2d_shared_tangle::lifecycle::FreshRunRestore);
    app.world_mut()
        .run_system_once(restore_owned_items_to_checkpoint)
        .unwrap();
    app.world_mut()
        .run_system_once(start_the_item_domain_fresh)
        .unwrap();
    app.world_mut().remove_resource::<ambition_platformer2d_shared_tangle::lifecycle::RestorePin<ItemCheckpointRestoreInputs>>();
    app.world_mut()
        .remove_resource::<ambition_platformer2d_shared_tangle::lifecycle::FreshRunRestore>();
    // ⭐ AND TWO ORDINARY FRAMES, which is where the defect used to land.
    app.update();
    app.update();

    assert_eq!(
        app.world().resource::<OwnedItems>().count(ambition_items::test_item("gunsword")),
        0,
        "the new run began holding the old run's weapon"
    );
    assert_eq!(
        app.world().get::<BodyWallet>(player).unwrap().balance,
        0,
        "the new run began with the old run's money"
    );
    let data = app.world().resource::<AmbitionGameSave>().data();
    assert_eq!(
        data.wallet(),
        0,
        "the freshly wiped save was repopulated with the old run's wallet by the \
         next persistence pass"
    );
    assert!(
        data.items()
            .iter()
            .all(|item| item.id != ambition_items::test_item_catalog().id(ambition_items::test_item("gunsword")).unwrap()),
        "the freshly wiped save was repopulated with the old run's weapon: {:?}",
        data.items()
    );
    // ⭐ THE STARTER SET SURVIVES, so this is a FRESH RUN rather than an empty
    // one — a reducer that cleared everything would pass every assertion above.
    assert_eq!(
        app.world().resource::<OwnedItems>().count(ambition_items::test_item("fireball")),
        1,
        "a new game began with an EMPTY bag rather than the starter set"
    );
    // ⭐ AND THE CHECKPOINT IS THE STARTER BAG. It was reset to an EMPTY bag
    // before 2026-09-29, so a death after a New Game and before any shrine
    // restored nothing to the bag.
    assert_eq!(
        ambition_platformer2d_shared_tangle::lifecycle::session_world_component::<OwnedItemsBaseline>(app.world()).unwrap().remembered(),
        &starter(),
        "a death after this New Game would restore the wrong bag"
    );
}
