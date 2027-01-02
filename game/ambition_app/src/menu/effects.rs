//! Backend-agnostic item-confirmation effects for the unified menu.
//!
//! Pure decision helpers decide what confirming a slot means; the ECS helpers
//! apply the resolved equip/use/inspect effect for both grid and cube backends.

use bevy::prelude::*;

use ambition_platformer2d::held_items::item_in_hand;
use ambition_platformer2d::combat::held_items::HeldItem;
use ambition_platformer2d::characters::control::{DrivingParticipant, PlayerSlot};
use ambition_platformer2d::items::{EquippedItems, Inventory, Item, ItemCatalog, ItemCategory, OwnedItems};
use ambition_platformer2d::persistence::settings::UserSettings;
#[cfg(test)]
use ambition_platformer2d::platformer::markers::{PlayerEntity, PrimaryPlayer};

/// What pressing confirm on a slot should do, given current ownership/equip state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuAction {
    /// Equip this item: a held item goes in the hand; an ability's row is
    /// worn and takes its slot.
    Equip(Item),
    /// Stow the held item in the hand.
    Unequip(Item),
    /// Take the worn costume off.
    TakeOff(Item),
    /// Consume one of a usable consumable (health / mana cell today).
    UseConsumable(Item),
    /// Call a vehicle, or send it away. The menu closes, so the player sees it.
    CallVehicle(Item),
    /// Change a carried item's local display setting.
    TogglePresentation(Item),
    /// Owned, but confirming does nothing: a key item, an unimplemented
    /// consumable, or an ability already in effect on its slot. The menu still
    /// shows its detail.
    Inspect(Item),
    /// Not in the player's possession — confirm is a no-op with feedback.
    NotOwned(Item),
}

/// Decide the action for confirming `item`, against the bag and what the
/// body has equipped in its hand and worn abilities.
pub fn decide(items: &ItemCatalog, item: Item, owned: &Inventory<'_>, equipped: &EquippedItems) -> MenuAction {
    if !owned.has(item) {
        return MenuAction::NotOwned(item);
    }
    // A slot the catalog does not name is no item; there is nothing to do.
    let Some(category) = items.category(item) else {
        return MenuAction::Inspect(item);
    };
    match category {
        ItemCategory::Held if equipped.contains(item) => MenuAction::Unequip(item),
        ItemCategory::Costume if equipped.contains(item) => MenuAction::TakeOff(item),
        ItemCategory::Held | ItemCategory::Costume => MenuAction::Equip(item),
        // An ability in effect stays: one variant of a slot is always the
        // body's, so to change it is to equip another one.
        ItemCategory::Ability if items.equips(item) && !equipped.contains(item) => MenuAction::Equip(item),
        ItemCategory::Ability => MenuAction::Inspect(item),
        // A consumable with a use is used; one with none is only read.
        ItemCategory::Consumable if items.use_effect(item).is_some() => MenuAction::UseConsumable(item),
        ItemCategory::Consumable => MenuAction::Inspect(item),
        ItemCategory::PresentationToggle { .. } => MenuAction::TogglePresentation(item),
        // Use calls the vehicle, or sends it away; it is kept.
        ItemCategory::Vehicle => MenuAction::CallVehicle(item),
        // A key item with a scene plays it (a receiver's calls); it is kept.
        ItemCategory::KeyItem if items.scene(item).is_some() => MenuAction::UseConsumable(item),
        ItemCategory::KeyItem => MenuAction::Inspect(item),
    }
}

/// What the menu calls a slot its catalog does not name.
pub const UNNAMED_SLOT: &str = "—";

/// A short status line describing what just happened, for the menu footer.
pub fn status_for(items: &ItemCatalog, action: MenuAction) -> String {
    let name = |item| items.display_name(item).unwrap_or(UNNAMED_SLOT);
    match action {
        MenuAction::Equip(i) => format!("Equipped {}", name(i)),
        MenuAction::Unequip(i) => format!("Stowed {}", name(i)),
        MenuAction::TakeOff(i) => format!("Took off {}", name(i)),
        MenuAction::UseConsumable(i) => format!("Used {}", name(i)),
        MenuAction::CallVehicle(i) => format!("Called {}", name(i)),
        MenuAction::TogglePresentation(i) => format!("Toggled {}", name(i)),
        MenuAction::Inspect(i) => name(i).to_string(),
        MenuAction::NotOwned(i) => format!("{} — not acquired", name(i)),
    }
}

/// Read the body controlled by a menu's participant, without a controller-kind filter.
#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct MenuBodySource<'w, 's> {
    #[cfg(feature = "render")]
    gates: Option<Res<'w, ambition_platformer2d::world::rooms::GateNetworkCatalog>>,
    #[cfg(feature = "render")]
    glyphs: Option<Res<'w, ambition_content::presentation::gate_terminal::GlyphIcons>>,
    pub(crate) history: Option<Res<'w, ambition_platformer2d::dialog::RecentDialogue>>,
    items: ambition_platformer2d::items::ItemCatalogRead<'w>,
    /// The game's equipment grid, a presentation of the catalog.
    grid: Option<Res<'w, ambition_content::inventory_layout::InventoryGridLayout>>,
    drivers: Query<'w, 's, (Entity, &'static DrivingParticipant)>,
    held: Query<'w, 's, Option<&'static HeldItem>>,
    worn: Query<'w, 's, Option<&'static ambition_platformer2d::characters::equipment::WornEquipment>>,
    costumes: Option<Res<'w, ambition_platformer2d::items::costumes::ParticipantCostumes>>,
    milestones: Option<Res<'w, ambition_platformer2d::runtime::milestones::Milestones>>,
    save: Option<Res<'w, ambition_platformer2d::persistence::save::AmbitionGameSave>>,
    characters: Option<Res<'w, ambition_platformer2d::characters::actor::character_catalog::CharacterCatalog>>,
    /// God mode's Every Item: the menu equips what the bag does not hold.
    powers: Option<Res<'w, ambition_platformer2d::engine_core::DeveloperPowers>>,
}

fn body_for_slot(drivers: &Query<(Entity, &DrivingParticipant)>, participant: PlayerSlot) -> Option<Entity> {
    let mut candidates = drivers.iter().filter(|(_, driver)| driver.0 == participant);
    let body = candidates.next().map(|(entity, _)| entity);
    if candidates.next().is_none() { body } else { None }
}

/// The equipment and identity read from one controlled body at this boundary.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MenuBodyFacts {
    pub entity: Entity,
    pub participant: PlayerSlot,
    pub in_hand: Option<Item>,
    /// The hand holds one of the bag's own quantities, not a separate object.
    pub hand_is_stored: bool,
    pub equipped: EquippedItems,
}

impl MenuBodyFacts {
    /// What this body has: the bag, and its hand.
    pub(crate) fn inventory<'a>(&self, owned: &'a OwnedItems) -> Inventory<'a> {
        let mut inventory = Inventory::new(owned, self.in_hand);
        inventory.hand_is_stored = self.hand_is_stored;
        inventory
    }
}

impl MenuBodySource<'_, '_> {
    /// Who said what to do next, and their words, for the quest page.
    pub(crate) fn leads(&self) -> Vec<(String, String)> {
        let (Some(milestones), Some(save)) = (&self.milestones, &self.save) else { return Vec::new() };
        ambition_platformer2d::persistence::story::leads(&milestones.0, &|flag| save.data().flag(flag))
            .into_iter()
            .map(|lead| {
                let name = self.characters.as_ref().and_then(|characters| characters.display_name(&lead.from)).unwrap_or(&lead.from);
                (name.to_owned(), lead.says.clone())
            })
            .collect()
    }

    pub(crate) fn address_sheet(&self) -> Option<super::model::AddressSheet<'_>> {
        #[cfg(feature = "render")]
        {
            let (path, size) = self.glyphs.as_ref()?.sheet()?;
            Some(super::model::AddressSheet { catalog: self.gates.as_deref()?, path, size })
        }
        #[cfg(not(feature = "render"))]
        None
    }

    /// An absent or ambiguous binding has no body. It cannot select another seat.
    pub(crate) fn read(&self, owner: ambition_platformer2d::input::ParticipantId) -> Option<MenuBodyFacts> {
        let participant = ambition_platformer2d::actors::participant_seat::player_slot_of(owner);
        let entity = body_for_slot(&self.drivers, participant)?;
        let held = self.held.get(entity).ok().flatten();
        let in_hand = item_in_hand(self.items.get(), held);
        let hand_is_stored = held.is_some_and(|held| held.source.is_stored());
        let costume = self.costumes.as_deref().and_then(|costumes| self.items().item(costumes.worn_by(participant)?));
        Some(MenuBodyFacts {
            entity, participant, in_hand, hand_is_stored,
            equipped: EquippedItems::of(self.items(), in_hand, self.worn.get(entity).ok().flatten(), costume),
        })
    }

    pub(crate) fn items(&self) -> &ItemCatalog { self.items.get() }

    /// The bag as the equipment page and a confirm read it: `owned`, or with
    /// one of every item under god mode's Every Item. The QUEST page reads
    /// `owned`, which is what the story gave.
    pub(crate) fn bag<'a>(&self, owned: &'a OwnedItems) -> std::borrow::Cow<'a, OwnedItems> {
        if self.powers.as_deref().is_some_and(|powers| powers.every_item) {
            std::borrow::Cow::Owned(owned.with_every_item(self.items()))
        } else {
            std::borrow::Cow::Borrowed(owned)
        }
    }
    pub(crate) fn items_changed(&self) -> bool {
        self.items.is_changed() || self.grid.as_ref().is_some_and(|grid| grid.is_changed())
    }

    /// The equipment page's cells: the game's grid against its catalog, with
    /// the group `open` opened.
    pub(crate) fn cells(&self, open: Option<usize>) -> crate::menu::model::ItemCells {
        crate::menu::model::ItemCells::of(self.items(), self.grid.as_deref().map(|grid| &grid.0)).opened(open)
    }

    /// The pictures of the costumes that `participant` can dye, in their dyes.
    pub(crate) fn dyed(&self, participant: PlayerSlot) -> Vec<(Item, String)> {
        self.costumes.as_deref().map(|costumes| costumes.dyed_icons(participant, self.items())).unwrap_or_default()
    }
}

/// Where a menu asks the simulation to use a consumable, to equip an item or
/// to stow what a hand holds. The simulation applies each request on one
/// stamped tick (`apply_item_uses`, `apply_item_equips`,
/// `apply_hand_requests`), so the menu writes neither the bag nor the body.
#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct MenuItemRequests<'w, 's> {
    uses: ambition_platformer2d::platformer::host_intents::HostIntentWriter<
        'w,
        's,
        ambition_platformer2d::items::ItemUseRequested,
    >,
    equips: ambition_platformer2d::platformer::host_intents::HostIntentWriter<
        'w,
        's,
        ambition_platformer2d::items::ItemEquipRequested,
    >,
    stows: ambition_platformer2d::platformer::host_intents::HostIntentWriter<
        'w,
        's,
        ambition_platformer2d::items::ItemStowRequested,
    >,
}

// In a test module, so the rollback-mutator guard, which strips test modules,
// does not read its `Last` registration as a shipped one.
#[cfg(test)]
mod hand_request_seam {
    use super::*;

    /// TEST SEAM: a menu fixture runs no simulation, so this stands in for its
    /// tick. At the end of each frame it hands each new equip and stow request in
    /// the host-intent ledgers to the simulation's own applier
    /// (`ambition_held_items::apply_hand_requests`), so a test reads the hand the
    /// request leads to.
    pub(crate) fn the_simulation_applies_hand_requests(app: &mut App) {
        use ambition_platformer2d::items::{ItemEquipRequested, ItemStowRequested};
        use ambition_platformer2d::platformer::host_intents::HostIntentLedger;
        fn forward(
            equips: Res<HostIntentLedger<ItemEquipRequested>>,
            stows: Res<HostIntentLedger<ItemStowRequested>>,
            mut seen: Local<(usize, usize)>,
            mut equip: MessageWriter<ItemEquipRequested>,
            mut stow: MessageWriter<ItemStowRequested>,
        ) {
            equip.write_batch(equips.payloads().skip(seen.0).copied());
            stow.write_batch(stows.payloads().skip(seen.1).copied());
            *seen = (equips.depth(), stows.depth());
        }
        app.add_message::<ItemEquipRequested>().add_message::<ItemStowRequested>();
        app.add_systems(Last, (forward, ambition_platformer2d::held_items::apply_hand_requests).chain());
        // A request is stamped for a live session; the one it would act on.
        app.world_mut().spawn(ambition_platformer2d::platformer::lifecycle::SessionRoot(
            ambition_platformer2d::platformer::lifecycle::SessionScopeId(1),
        ));
    }
}
#[cfg(test)]
pub(crate) use hand_request_seam::the_simulation_applies_hand_requests;

/// TEST SEAM: the primary player's hand, read from a bare `World` (the fact
/// tests used to read off `OwnedItems::equipped`).
#[cfg(test)]
pub(crate) fn hand_of_primary_player(world: &mut World) -> Option<Item> {
    let items = ambition_platformer2d::items::item_catalog(world).clone();
    let held = world
        .query_filtered::<Option<&HeldItem>, (With<PlayerEntity>, With<PrimaryPlayer>)>()
        .single(world)
        .ok()
        .flatten()
        .cloned();
    item_in_hand(&items, held.as_ref())
}

/// Confirm an item. Change a display setting or send a request to the simulation.
pub(crate) fn dispatch_item_confirm(
    owner: ambition_platformer2d::input::ParticipantId,
    item: Item,
    owned: &OwnedItems,
    body_source: &MenuBodySource<'_, '_>,
    settings: &mut UserSettings,
    requests: &mut MenuItemRequests<'_, '_>,
) -> MenuAction {
    let Some(body) = body_source.read(owner) else { return MenuAction::Inspect(item); };
    let items = body_source.items();
    let action = decide(items, item, &body.inventory(&body_source.bag(owned)), &body.equipped);
    if let MenuAction::TogglePresentation(item) = action {
        if let Some((id, state)) = items.id(item).zip(items.toggle_state(item, Some(&*settings))) {
            settings.choose_presentation_item(id, state.flipped());
        }
    } else {
        apply_menu_action(body.participant, action, requests);
    }
    action
}

/// Turn a decided [`MenuAction`] into the request the simulation applies.
pub(crate) fn apply_menu_action(participant: PlayerSlot, action: MenuAction, requests: &mut MenuItemRequests<'_, '_>) {
    match action {
        // The simulation equips, on its own tick: an ability into the worn
        // set, a held item into the hand.
        MenuAction::Equip(item) => {
            requests.equips.write(ambition_platformer2d::items::ItemEquipRequested { participant, item });
        }
        MenuAction::Unequip(_item) => {
            requests.stows.write(ambition_platformer2d::items::ItemStowRequested { participant, what: ambition_platformer2d::items::Stowed::Hand });
        }
        MenuAction::TakeOff(_item) => {
            requests.stows.write(ambition_platformer2d::items::ItemStowRequested { participant, what: ambition_platformer2d::items::Stowed::Costume });
        }
        MenuAction::UseConsumable(item) | MenuAction::CallVehicle(item) => {
            requests.uses.write(ambition_platformer2d::items::ItemUseRequested { participant, item });
        }
        MenuAction::TogglePresentation(_) | MenuAction::Inspect(_) | MenuAction::NotOwned(_) => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_platformer2d::characters::equipment::WornEquipment;

    fn catalog() -> &'static ItemCatalog {
        ambition_platformer2d::items::test_item_catalog()
    }

    /// What confirming `item` does for a body with `hand` in its hand, wearing `worn`.
    fn decide_for(item: Item, owned: &OwnedItems, hand: Option<Item>, worn: Option<&WornEquipment>) -> MenuAction {
        decide(catalog(), item, &Inventory::new(owned, hand), &EquippedItems::of(catalog(), hand, worn, None))
    }

    /// THE MENU ASKS; IT DOES NOT TAKE. An equip and a stow from the menu are
    /// stamped requests in the host-intent ledgers, for the participant that
    /// asked, and no body changes until the simulation applies them
    /// (`ambition_held_items::apply_hand_requests`, which owns the hand).
    #[test]
    fn a_menu_equip_or_stow_is_a_request_and_writes_no_hand() {
        use ambition_platformer2d::items::{ItemEquipRequested, ItemStowRequested, ItemUseRequested};
        use ambition_platformer2d::platformer::host_intents::HostIntentLedger;
        #[derive(Resource)]
        struct Asked(PlayerSlot, MenuAction);
        fn ask(asked: Res<Asked>, mut requests: MenuItemRequests) {
            apply_menu_action(asked.0, asked.1, &mut requests);
        }
        let mut app = App::new();
        app.init_resource::<HostIntentLedger<ItemUseRequested>>();
        app.init_resource::<HostIntentLedger<ItemEquipRequested>>();
        app.init_resource::<HostIntentLedger<ItemStowRequested>>();
        // One live session root: a request needs a session to be stamped for.
        app.world_mut().spawn(ambition_platformer2d::platformer::lifecycle::SessionRoot(
            ambition_platformer2d::platformer::lifecycle::SessionScopeId(1),
        ));
        let body = app.world_mut().spawn(DrivingParticipant(PlayerSlot(1))).id();
        app.insert_resource(Asked(PlayerSlot(1), MenuAction::Equip(ambition_platformer2d::items::test_item("gunsword"))));
        app.add_systems(Update, ask);
        app.update();
        assert_eq!(app.world().resource::<HostIntentLedger<ItemEquipRequested>>().depth(), 1);
        app.insert_resource(Asked(PlayerSlot(1), MenuAction::Unequip(ambition_platformer2d::items::test_item("gunsword"))));
        app.update();
        assert_eq!(app.world().resource::<HostIntentLedger<ItemStowRequested>>().depth(), 1);
        assert!(app.world().get::<HeldItem>(body).is_none(), "the menu put nothing in the hand");
    }

    #[test]
    fn unowned_item_is_a_noop_action() {
        let owned = OwnedItems::default();
        assert_eq!(decide_for(ambition_platformer2d::items::test_item("gunsword"), &owned, None, None), MenuAction::NotOwned(ambition_platformer2d::items::test_item("gunsword")));
    }

    #[test]
    fn weapon_toggles_between_equip_and_unequip() {
        let mut owned = OwnedItems::default();
        owned.grant(catalog(), ambition_platformer2d::items::test_item("gunsword"), 1);
        assert_eq!(decide_for(ambition_platformer2d::items::test_item("gunsword"), &owned, None, None), MenuAction::Equip(ambition_platformer2d::items::test_item("gunsword")));
        assert_eq!(decide_for(ambition_platformer2d::items::test_item("gunsword"), &owned, Some(ambition_platformer2d::items::test_item("gunsword")), None), MenuAction::Unequip(ambition_platformer2d::items::test_item("gunsword")));
    }

    /// THE DEFECT THE MIRROR HAD: a second seat picking up a gun-sword marked
    /// it equipped in the first seat's menu, because one process-global slot
    /// was written by every equip road. Each read names its participant.
    #[test]
    fn another_seats_weapon_is_not_the_primary_players_equipped_item() {
        #[derive(Resource, Default)]
        struct Seen(Option<Option<Item>>);
        fn read(body_source: MenuBodySource, mut seen: ResMut<Seen>) {
            seen.0 = Some(body_source.read(ambition_platformer2d::input::ParticipantId::PRIMARY).and_then(|body| body.in_hand));
        }
        let mut app = App::new();
        app.init_resource::<Seen>();
        app.insert_resource(catalog().clone());
        app.add_systems(Update, read);
        let sword = ambition_platformer2d::characters::held_items::test_held_item("gun_sword");
        // Seat two, wielding.
        app.world_mut()
            .spawn((DrivingParticipant(PlayerSlot(1)), HeldItem::stored(sword.clone())));
        // The primary player, empty-handed.
        let primary = app.world_mut().spawn((PlayerEntity, PrimaryPlayer, DrivingParticipant(PlayerSlot(0)))).id();
        app.update();
        assert_eq!(
            app.world().resource::<Seen>().0,
            Some(None),
            "seat two's gun-sword must not read as the primary player's equipped item"
        );
        // And the primary's own hand does.
        app.world_mut()
            .entity_mut(primary)
            .insert(HeldItem::stored(sword));
        app.update();
        assert_eq!(app.world().resource::<Seen>().0, Some(Some(ambition_platformer2d::items::test_item("gunsword"))));
    }

    /// A weapon picked up off the FLOOR has no stored copy; the hand is the
    /// record, and the menu must offer to stow it rather than call it not
    /// acquired (I1).
    #[test]
    fn a_wielded_weapon_with_no_stored_copy_is_owned_and_stowable() {
        let owned = OwnedItems::default();
        assert_eq!(
            decide_for(ambition_platformer2d::items::test_item("gunsword"), &owned, Some(ambition_platformer2d::items::test_item("gunsword")), None),
            MenuAction::Unequip(ambition_platformer2d::items::test_item("gunsword"))
        );
        assert_eq!(decide_for(ambition_platformer2d::items::test_item("gunsword"), &owned, None, None), MenuAction::NotOwned(ambition_platformer2d::items::test_item("gunsword")));
    }

    #[test]
    fn usable_consumables_use_others_inspect() {
        let mut owned = OwnedItems::default();
        owned.grant(catalog(), ambition_platformer2d::items::test_item("healthcell"), 1);
        owned.grant(catalog(), ambition_platformer2d::items::test_item("manacell"), 1);
        owned.grant(catalog(), ambition_platformer2d::items::test_item("sparebattery"), 1);
        assert_eq!(decide_for(ambition_platformer2d::items::test_item("healthcell"), &owned, None, None), MenuAction::UseConsumable(ambition_platformer2d::items::test_item("healthcell")));
        assert_eq!(decide_for(ambition_platformer2d::items::test_item("manacell"), &owned, None, None), MenuAction::UseConsumable(ambition_platformer2d::items::test_item("manacell")));
        // Owned but no effect → inspect.
        assert_eq!(decide_for(ambition_platformer2d::items::test_item("sparebattery"), &owned, None, None), MenuAction::Inspect(ambition_platformer2d::items::test_item("sparebattery")));
    }

    #[test]
    fn key_items_inspect_when_owned() {
        let mut owned = OwnedItems::default();
        owned.grant(catalog(), ambition_platformer2d::items::test_item("fieldsurvey"), 1);
        assert_eq!(decide_for(ambition_platformer2d::items::test_item("fieldsurvey"), &owned, None, None), MenuAction::Inspect(ambition_platformer2d::items::test_item("fieldsurvey")));
    }

    #[test]
    fn a_held_gauntlet_equips_like_a_weapon() {
        let mut owned = OwnedItems::default();
        owned.grant(catalog(), ambition_platformer2d::items::test_item("markrecall"), 1);
        assert!(catalog().held_item_id(ambition_platformer2d::items::test_item("markrecall")).is_some(), "Mark/Recall is wired");
        assert_eq!(decide_for(ambition_platformer2d::items::test_item("markrecall"), &owned, None, None), MenuAction::Equip(ambition_platformer2d::items::test_item("markrecall")));
        assert_eq!(
            decide_for(ambition_platformer2d::items::test_item("markrecall"), &owned, Some(ambition_platformer2d::items::test_item("markrecall")), None),
            MenuAction::Unequip(ambition_platformer2d::items::test_item("markrecall"))
        );
    }

    /// An ability variant equips into its slot, and the variant in effect on
    /// the slot stays: to change it is to equip another one.
    #[test]
    fn an_ability_variant_equips_until_it_is_in_effect() {
        let owned = OwnedItems::starter(catalog());
        assert_eq!(decide_for(ambition_platformer2d::items::test_item("eyelaser"), &owned, None, None), MenuAction::Equip(ambition_platformer2d::items::test_item("eyelaser")));
        assert_eq!(
            decide_for(ambition_platformer2d::items::test_item("fireball"), &owned, None, None),
            MenuAction::Inspect(ambition_platformer2d::items::test_item("fireball")),
            "the body's own projectile is in effect while nothing holds the slot"
        );
        let mut worn = WornEquipment::default();
        worn.equip(catalog().wears(ambition_platformer2d::items::test_item("eyelaser")).unwrap().clone());
        assert_eq!(decide_for(ambition_platformer2d::items::test_item("eyelaser"), &owned, None, Some(&worn)), MenuAction::Inspect(ambition_platformer2d::items::test_item("eyelaser")));
        assert_eq!(decide_for(ambition_platformer2d::items::test_item("fireball"), &owned, None, Some(&worn)), MenuAction::Equip(ambition_platformer2d::items::test_item("fireball")));
    }
}
