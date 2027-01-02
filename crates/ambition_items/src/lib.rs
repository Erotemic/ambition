//! The item catalog, stored quantities and their projections.
//!
//! An item is content: a row of the App's [`ItemCatalog`], named by its
//! authored id (`"bomb"`). [`Item`] is the compact runtime index of that row.
//! How a game presents its items (a grid, a list, nothing) is not this crate's
//! fact: a presentation orders and selects rows by id.

pub mod shop;
pub mod transaction;
pub mod wells;
mod body_inventory;
pub use body_inventory::{inventory_of, BodyInventory};

/// The `item_catalog` authored-content schema this capability owns. Behind the
/// `content_pack` feature: a game that never validates its content must not
/// link a compiler.
#[cfg(feature = "content_pack")]
pub mod content_schema;

use ambition_persistence::settings::{ToggleState, UserSettings};
use bevy::prelude::Resource;

/// Broad behavior class for an item. Drives what a menu's confirm does with
/// it and how it reads ("Equip" vs "Use" vs key item).
///
/// A body equips an item in one of two ways, and the two are different facts:
///
/// * a [`Self::Held`] item is an object in the body's hand ([`Inventory::in_hand`]);
/// * an [`Self::Ability`] is a variant the body wears into an action slot
///   ([`ItemMeta::wears`]). Abilities whose rows name one exclusive slot are
///   mutually exclusive: to equip one replaces the other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum ItemCategory {
    /// An object the body holds: a weapon or tool that grants an `ActionSet` via
    /// a `HeldItem` (portal gun, grapple gauntlet, bomb, …). Confirm = equip to
    /// the hand, or stow it.
    Held,
    /// An ability variant. Confirm = wear its [`ItemMeta::wears`] row. A row
    /// with an exclusive slot replaces the variant that held the slot. An
    /// ability with no row is a placeholder: nothing grants it and nothing
    /// equips it.
    Ability,
    /// A stackable consumable (health/mana cell, …). Confirm = use one
    /// ([`ItemMeta::use_effect`]).
    Consumable,
    /// A unique quest/key item (the field survey, …). Owned flag only;
    /// not directly usable from a menu.
    KeyItem,
    /// A carried item whose light or sound can be turned on or off in the menu.
    PresentationToggle {
        /// Its state until the player chooses one.
        initial: ToggleState,
    },
    /// A thing that is out in the world while it is used, a ship. Confirm =
    /// call it out beside the body, or send it away ([`ItemMeta::calls`]).
    Vehicle,
    /// Clothes. Confirm = wear it, or take it off. It changes only the look a
    /// body is drawn in ([`ItemMeta::looks`]), and a participant wears one
    /// costume at a time.
    Costume,
}

/// What using one of a consumable does to the body that uses it.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum ItemUse {
    /// Heal this many health points.
    RestoreHealth(i32),
    /// Refill this much Mana. A body that holds no Mana keeps the item.
    RestoreMana(f32),
}

/// One item of the App's catalog: the compact runtime index of its row.
///
/// The index is valid for the catalog that issued it. A catalog revision
/// keeps the index of each id that survives ([`ItemCatalog::revised`]), so
/// counts and hands keep their meaning across a content reload. Saves,
/// scripts and presentations name an item by its id ([`ItemCatalog::id`]),
/// never by this index.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Item(u16);

impl Item {
    /// The row index.
    pub fn index(self) -> usize {
        usize::from(self.0)
    }

    /// The item at row `index`. Only a catalog or a codec that read an index
    /// the catalog issued makes one.
    pub fn from_index(index: usize) -> Self {
        Self(u16::try_from(index).expect("an item catalog has at most u16::MAX rows"))
    }
}

/// Per-item metadata, one row per catalog item.
///
/// Owned + serde-authorable: a content game authors its items as DATA in
/// `items.ron` (lowered to the [`ItemCatalog`] resource).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ItemMeta {
    /// The stable lowercase identity saves, scripts and presentations use
    /// (`condition("inventory.holds", "portalgun")`).
    pub id: String,
    pub display_name: String,
    pub description: String,
    pub category: ItemCategory,
    /// `HeldItem` id a hand takes for this item (`None` for an item no hand
    /// holds).
    #[serde(default)]
    pub held_item_id: Option<String>,
    /// For an [`ItemCategory::Ability`], the equipment row a body wears when
    /// it equips the ability. `None` for every other category, and for an
    /// ability that is only a placeholder.
    #[serde(default)]
    pub wears: Option<ambition_characters::equipment::EquipmentRow>,
    /// For an ability with levels, the row a body wears at each level past
    /// the first: `levels[0]` is level 2. The level is the bag's count of the
    /// item, so the count is the one upgrade fact: a second pickup is level
    /// 2, and a checkpoint that restores the count restores the level. Each
    /// level row names the `wears` row's exclusive slot, so wearing one
    /// replaces the other, and `stack` holds every level.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub levels: Vec<ambition_characters::equipment::EquipmentRow>,
    /// The picture a presentation shows for it, relative to the asset root.
    /// `None` shows the name.
    #[serde(default)]
    pub icon: Option<String>,
    /// Show this prop above the body that takes the item from a chest.
    #[serde(default)]
    pub display_prop: Option<String>,
    /// The most of this item one store holds. `1` (the default) is a unique
    /// item: a second grant adds nothing. A number above 1 is a stack. The
    /// category does not decide this: a held bomb stacks, and a portal gun
    /// does not.
    #[serde(default = "unique_stack")]
    pub stack: u32,
    /// What using one does, for a [`ItemCategory::Consumable`]. `None`: it
    /// has no use yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub use_effect: Option<ItemUse>,
    /// How many of it the game's development starting bag holds
    /// ([`OwnedItems::starter`]). `0` (the default): none.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub starting: u32,
    /// Verbs (`AbilitySet` field names) that a player's own body has only while
    /// the bag holds this item: a story progression that starts weaker. A
    /// verb that several items name is open while the bag holds any of them.
    /// The limit is an authored access limit, so the developer's All
    /// Abilities grant lifts it. Empty (the default): the item gates nothing.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unlocks: Vec<String>,
    /// How many of it a rest at a station refills the bag to: a field
    /// recharge with a fixed number of uses. A rest never lowers a count.
    /// `0` (the default): a rest does not touch it.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub restock_at_rest: u32,
    /// What a merchant that buys valuables pays for one (a gem, gold): a
    /// sale value in the one currency. `0` (the default): it is no valuable.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub value: u32,
    /// The scene (a cutscene id) the menu's Use plays, without spending the
    /// item: a wireless receiver's calls, a letter read again (story
    /// mechanics SM15). `None` (the default): Use does nothing scenic.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scene: Option<String>,
    /// For an [`ItemCategory::Vehicle`], the character that the menu's Use
    /// calls out, without spending the item.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calls: Option<String>,
    /// For a [`ItemCategory::Costume`], the look each character is drawn in
    /// while it wears the costume: a catalog character, and a catalog look of
    /// it (a skin). A character with no entry does not show the costume.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub looks: std::collections::BTreeMap<String, String>,
    /// The first colour of this costume.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dye: Option<String>,
    /// The exact rig tracks that take the dye.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dyed_parts: Vec<String>,
    /// The picture of this costume in each dye. `{dye}` stands for the id of
    /// the dye. Without it, every colour has the picture [`Self::icon`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dyed_icon: Option<String>,
}

/// The [`ItemMeta::stack`] of a row that does not author one.
fn unique_stack() -> u32 {
    1
}

fn is_zero(value: &u32) -> bool {
    *value == 0
}

/// The item CATALOG one `App` plays: each item's identity, what it does, and
/// how authoring names it.
///
/// A content game authors its items in `items.ron` (a `Vec<ItemMeta>`, any
/// number of rows, each with a unique `id`) and inserts the catalog as a
/// resource. The pack is the one authority (Q104): there is no built-in
/// table. `ItemCatalog::default()` names no item.
///
/// A row's [`Item`] is its index. A revision ([`Self::revised`]) keeps the
/// index of every id that survives, appends new ids and retires removed
/// ones, so a live bag stays valid across a content reload.
#[derive(bevy::prelude::Resource, Clone, Debug, Default, PartialEq)]
pub struct ItemCatalog {
    /// `None`: an id a revision removed. Its index is not reissued.
    rows: Vec<Option<ItemMeta>>,
}

impl ItemCatalog {
    /// Parse an item-catalog RON document (`[ItemMeta]`).
    pub fn from_ron(ron: &str) -> Self {
        let rows: Vec<ItemMeta> = ron::from_str(ron).unwrap_or_else(|err| {
            panic!("items.ron failed to deserialize as Vec<ItemMeta>: {err}")
        });
        Self::from_rows(rows)
    }

    /// The catalog the `item_catalog` schema LOWERS a validated `items.ron` to.
    pub fn from_rows(rows: Vec<ItemMeta>) -> Self {
        assert!(rows.len() <= usize::from(u16::MAX), "an item catalog has at most u16::MAX rows");
        Self { rows: rows.into_iter().map(Some).collect() }
    }

    /// This catalog, revised to `rows`: each id that survives keeps its
    /// index, a new id takes the next index, and a removed id's index is
    /// retired. A live bag counted against this catalog stays valid.
    pub fn revised(&self, rows: Vec<ItemMeta>) -> Self {
        let mut next: Vec<Option<ItemMeta>> = vec![None; self.rows.len()];
        for row in rows {
            match self.item(&row.id) {
                Some(item) => next[item.index()] = Some(row),
                None => next.push(Some(row)),
            }
        }
        assert!(next.len() <= usize::from(u16::MAX), "an item catalog has at most u16::MAX rows");
        Self { rows: next }
    }

    /// Every item of the catalog, in authored order.
    pub fn items(&self) -> impl Iterator<Item = Item> + '_ {
        self.rows.iter().enumerate().filter(|(_, row)| row.is_some()).map(|(index, _)| Item::from_index(index))
    }

    /// Every item with its row, in authored order.
    pub fn rows(&self) -> impl Iterator<Item = (Item, &ItemMeta)> + '_ {
        self.rows.iter().enumerate().filter_map(|(index, row)| Some((Item::from_index(index), row.as_ref()?)))
    }

    /// The number of indices issued: one past the largest [`Item::index`].
    pub fn index_len(&self) -> usize {
        self.rows.len()
    }

    /// The row this catalog plays for `item`, or `None` when the catalog does
    /// not name it.
    pub fn meta(&self, item: Item) -> Option<&ItemMeta> {
        self.rows.get(item.index())?.as_ref()
    }

    pub fn category(&self, item: Item) -> Option<ItemCategory> {
        self.meta(item).map(|meta| meta.category)
    }

    pub fn display_name(&self, item: Item) -> Option<&str> {
        self.meta(item).map(|meta| meta.display_name.as_str())
    }

    pub fn description(&self, item: Item) -> Option<&str> {
        self.meta(item).map(|meta| meta.description.as_str())
    }

    /// The `HeldItem` id a hand takes for `item`, if a hand holds it.
    pub fn held_item_id(&self, item: Item) -> Option<&str> {
        self.meta(item)?.held_item_id.as_deref()
    }

    /// Which item a held-item (`GroundItem`/`HeldItemSpec`) id is, so picking
    /// one up or putting one away names the right item.
    pub fn item_by_held_item_id(&self, id: &str) -> Option<Item> {
        self.rows().find(|(_, meta)| meta.held_item_id.as_deref() == Some(id)).map(|(item, _)| item)
    }

    /// For an ability, the equipment row a body wears when it equips it.
    pub fn wears(&self, item: Item) -> Option<&ambition_characters::equipment::EquipmentRow> {
        self.meta(item)?.wears.as_ref()
    }

    /// Whether `owned` licenses `verb`: no catalog item unlocks it (so it is
    /// free), or an owned item does. A verb that is no ability field, such
    /// as [`POSSESSION_VERB`], is read here by the system that runs it.
    pub fn licenses(&self, owned: &OwnedItems, verb: &str) -> bool {
        let mut needed = false;
        for (item, verbs) in self.unlocking() {
            if verbs.iter().any(|named| named == verb) {
                if owned.has(item) {
                    return true;
                }
                needed = true;
            }
        }
        !needed
    }

    /// Every item that unlocks a verb, with the verbs it names
    /// ([`ItemMeta::unlocks`]).
    pub fn unlocking(&self) -> impl Iterator<Item = (Item, &[String])> {
        self.rows()
            .filter(|(_, meta)| !meta.unlocks.is_empty())
            .map(|(item, meta)| (item, meta.unlocks.as_slice()))
    }

    /// The row a body wears for an ability of which the bag holds `count`:
    /// the `wears` row at level 1 (and for a count of 0), the level's row
    /// after it ([`ItemMeta::levels`]), the top level's beyond the last.
    pub fn wears_at(&self, item: Item, count: u32) -> Option<&ambition_characters::equipment::EquipmentRow> {
        let meta = self.meta(item)?;
        let base = meta.wears.as_ref()?;
        let past_the_first = (count.max(1) - 1) as usize;
        if past_the_first == 0 {
            return Some(base);
        }
        Some(meta.levels.get(past_the_first - 1).or(meta.levels.last()).unwrap_or(base))
    }

    /// Every row an ability is worn as, level 1 first.
    pub fn worn_rows(&self, item: Item) -> impl Iterator<Item = &ambition_characters::equipment::EquipmentRow> {
        self.meta(item)
            .into_iter()
            .flat_map(|meta| meta.wears.iter().chain(meta.wears.is_some().then_some(meta.levels.iter()).into_iter().flatten()))
    }

    /// Is `item` an ability with levels?
    pub fn is_leveled(&self, item: Item) -> bool {
        self.meta(item).is_some_and(|meta| meta.wears.is_some() && !meta.levels.is_empty())
    }

    /// The abilities that have levels.
    pub fn leveled(&self) -> impl Iterator<Item = Item> + '_ {
        self.items().filter(|item| self.is_leveled(*item))
    }

    /// The item's picture, if the catalog names one.
    pub fn icon(&self, item: Item) -> Option<&str> {
        self.meta(item)?.icon.as_deref()
    }

    /// The most of `item` one store holds ([`ItemMeta::stack`]), or `None` when
    /// the catalog does not name it.
    pub fn stack(&self, item: Item) -> Option<u32> {
        self.meta(item).map(|meta| meta.stack)
    }

    /// Does a store hold more than one of `item`, as a stock it spends? A
    /// presentation shows the count of such an item. An ability's levels are
    /// not a stock: their count is the level worn, and nothing spends it.
    pub fn stacks(&self, item: Item) -> bool {
        self.stack(item).is_some_and(|stack| stack > 1) && !self.is_leveled(item)
    }

    /// What using one of `item` does, if anything.
    pub fn use_effect(&self, item: Item) -> Option<ItemUse> {
        self.meta(item)?.use_effect
    }

    /// The character the item's Use calls out ([`ItemMeta::calls`]).
    pub fn calls(&self, item: Item) -> Option<&str> {
        self.meta(item)?.calls.as_deref()
    }

    /// The scene the item's Use plays ([`ItemMeta::scene`]).
    pub fn scene(&self, item: Item) -> Option<&str> {
        self.meta(item)?.scene.as_deref()
    }

    /// The state in effect of an [`ItemCategory::PresentationToggle`]: the
    /// player's choice, else its authored initial state. `None` for an item
    /// the player does not turn on and off.
    pub fn toggle_state(&self, item: Item, settings: Option<&UserSettings>) -> Option<ToggleState> {
        let ItemCategory::PresentationToggle { initial } = self.category(item)? else {
            return None;
        };
        let choice = settings.and_then(|settings| settings.presentation_item_choice(self.id(item)?));
        Some(choice.unwrap_or(initial))
    }

    /// Is `item` a costume?
    pub fn is_costume(&self, item: Item) -> bool {
        self.category(item) == Some(ItemCategory::Costume)
    }

    /// The look that `character` is drawn in while it wears the costume `item`.
    pub fn costume_look(&self, item: Item, character: &str) -> Option<&str> {
        self.meta(item)?.looks.get(character).map(String::as_str)
    }

    /// Is `look` the look of some costume?
    pub fn is_costume_look(&self, look: &str) -> bool {
        self.rows().any(|(_, meta)| meta.looks.values().any(|own| own == look))
    }

    /// Is this a real item, one a store can hold? False for an item the
    /// catalog does not name and for a placeholder ability (an ability with
    /// no row to wear: nothing is built behind it yet).
    pub fn is_real(&self, item: Item) -> bool {
        match self.category(item) {
            None => false,
            Some(ItemCategory::Ability) => self.wears(item).is_some(),
            Some(_) => true,
        }
    }

    /// Whether `item` is an ability with no slot: the player who has it can
    /// always use it, and there is nothing to put on.
    pub fn always_works(&self, item: Item) -> bool {
        self.category(item) == Some(ItemCategory::Ability)
            && self.wears(item).is_some_and(|worn| worn.exclusive_slot.is_none())
    }

    /// Does confirming this item EQUIP it, to the hand, into an action slot or
    /// as a costume?
    /// An ability with no row is a placeholder, and one with no slot always
    /// works: neither equips.
    pub fn equips(&self, item: Item) -> bool {
        match self.category(item) {
            Some(ItemCategory::Held | ItemCategory::Costume) => true,
            Some(ItemCategory::Ability) => self.wears(item).is_some_and(|worn| worn.exclusive_slot.is_some()),
            _ => false,
        }
    }

    /// The item's stable authored id (`"portalgun"`).
    pub fn id(&self, item: Item) -> Option<&str> {
        self.meta(item).map(|meta| meta.id.as_str())
    }

    /// Resolve an exact catalog id.
    pub fn item(&self, id: &str) -> Option<Item> {
        self.rows().find(|(_, meta)| meta.id == id).map(|(item, _)| item)
    }

    /// Resolve a catalog identity without dialogue spelling rules.
    pub fn item_by_id(&self, id: &str) -> Option<Item> {
        self.item(id)
    }

    /// Resolve an exact identity, then try dialogue spelling rules.
    pub fn item_by_dialog_id(&self, raw: &str) -> Option<Item> {
        if let Some(item) = self.item(raw) { return Some(item); }
        let key: String = raw
            .chars()
            .filter(|c| c.is_alphanumeric())
            .flat_map(|c| c.to_lowercase())
            .collect();
        if let Some(found) = self.item(&key) {
            return Some(found);
        }
        // The old 3-kind bag spelled the health consumable "healthpotion"; the
        // catalog id is "healthcell". It is the only divergent alias.
        if key == "healthpotion" {
            return self.item("healthcell");
        }
        None
    }
}

/// The catalog of a composition that installs none: it names no item.
static NO_ITEM_CATALOG: ItemCatalog = ItemCatalog { rows: Vec::new() };

/// Ambition's shipped `items.ron`, for tests of the crates that read a
/// catalog: a fixture, not a default. Production code reads the App's
/// catalog ([`ItemCatalogRead`], [`item_catalog`]).
#[cfg(any(test, feature = "test-support"))]
pub fn test_item_catalog() -> &'static ItemCatalog {
    static CATALOG: std::sync::OnceLock<ItemCatalog> = std::sync::OnceLock::new();
    CATALOG.get_or_init(|| ItemCatalog::from_ron(include_str!("../../../game/ambition_content/assets/data/items.ron")))
}

/// The item `id` names in [`test_item_catalog`]. Panics on an id the shipped
/// catalog does not have, which is a test that names the wrong item.
#[cfg(any(test, feature = "test-support"))]
pub fn test_item(id: &str) -> Item {
    test_item_catalog().item(id).unwrap_or_else(|| panic!("the shipped catalog has no item `{id}`"))
}

/// The unlock verb that licenses possession (story mechanics SM3). It is no
/// ability field: the possession trigger asks [`ItemCatalog::licenses`].
pub const POSSESSION_VERB: &str = "possession";

/// The item catalog a system reads: the App's, or a catalog that names no item
/// when the composition installs none.
#[derive(bevy::ecs::system::SystemParam)]
pub struct ItemCatalogRead<'w> {
    catalog: Option<bevy::prelude::Res<'w, ItemCatalog>>,
}

impl ItemCatalogRead<'_> {
    pub fn get(&self) -> &ItemCatalog {
        self.catalog.as_deref().unwrap_or(&NO_ITEM_CATALOG)
    }

    /// Did the App's catalog change since this system last ran? Only a content
    /// reload writes it, so a change is a new catalog, not a spurious tick.
    pub fn is_changed(&self) -> bool {
        self.catalog.as_ref().is_some_and(|catalog| {
            bevy::prelude::DetectChanges::is_changed(catalog)
        })
    }
}

/// [`ItemCatalogRead::get`] for code that holds a `&World`.
pub fn item_catalog(world: &bevy::prelude::World) -> &ItemCatalog {
    world
        .get_resource::<ItemCatalog>()
        .unwrap_or(&NO_ITEM_CATALOG)
}

/// The participants' stored quantities: the shared BAG.
///
/// `counts` is the stored quantity of each catalog item, dense by
/// [`Item::index`] and grown on the first grant. It is a store, not a body's
/// possessions: a physical object a body carries is recorded by its custody,
/// and an NPC's own goods are its [`BodyInventory`]. [`Inventory`] projects a
/// body's view. Persistence writes stored quantities through
/// [`Self::to_persisted`], keyed by catalog id.
///
/// There is no `equipped` field (I1). A body's hand is the record of what it
/// holds; a global mirror cannot serve four seats.
#[derive(Resource, Clone, Debug, Default)]
pub struct OwnedItems {
    counts: Vec<u32>,
}

/// Two bags are equal when every item's count is: a trailing zero is not a
/// difference.
impl PartialEq for OwnedItems {
    fn eq(&self, other: &Self) -> bool {
        let len = self.counts.len().max(other.counts.len());
        (0..len).all(|index| self.counts.get(index).copied().unwrap_or(0) == other.counts.get(index).copied().unwrap_or(0))
    }
}

impl Eq for OwnedItems {}

/// What ONE body can be said to have: a store's quantities plus the item in
/// its hand.
///
/// The bag is the participants' store; the hand is the body's own
/// `HeldItem`, projected by whoever built this view. A hand that holds one of
/// the bag's quantities ([`Self::hand_is_stored`]) is the same possession as
/// that quantity and is not counted twice. A hand that holds an object (picked
/// up, drawn, or the body's own) is one more.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Inventory<'a> {
    pub bag: &'a OwnedItems,
    pub in_hand: Option<Item>,
    /// The hand holds one of the bag's quantities, not a separate object.
    pub hand_is_stored: bool,
}

impl<'a> Inventory<'a> {
    /// A view whose hand holds a separate object (or nothing).
    pub fn new(bag: &'a OwnedItems, in_hand: Option<Item>) -> Self {
        Self { bag, in_hand, hand_is_stored: false }
    }

    /// A view whose hand holds one of the bag's own quantities.
    pub fn with_stored_hand(bag: &'a OwnedItems, in_hand: Option<Item>) -> Self {
        Self { bag, in_hand, hand_is_stored: true }
    }

    /// How many of `item` this body has: the stored quantity, and the object
    /// in its hand when that is not one of the stored ones.
    pub fn count(&self, item: Item) -> u32 {
        let carried = self.in_hand == Some(item) && !self.hand_is_stored;
        self.bag.count(item).saturating_add(u32::from(carried))
    }

    /// The stored quantity alone.
    pub fn stored(&self, item: Item) -> u32 {
        self.bag.count(item)
    }

    pub fn has(&self, item: Item) -> bool {
        self.count(item) > 0
    }

    pub fn is_equipped(&self, item: Item) -> bool {
        self.in_hand == Some(item)
    }

    pub fn equipped(&self) -> Option<Item> {
        self.in_hand
    }
}

/// Which catalog items one body has equipped: the item in its hand, each
/// ability whose variant is in effect on its slot, and the costume its
/// participant wears. Sorted, without repeats.
///
/// A value, read from the body each time: the hand and the worn set are the
/// records, and this is only their projection to catalog items.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct EquippedItems(Vec<Item>);

impl EquippedItems {
    /// What a body with `in_hand` in its hand, wearing `worn` and `costume`,
    /// has equipped.
    pub fn of(
        catalog: &ItemCatalog,
        in_hand: Option<Item>,
        worn: Option<&ambition_characters::equipment::WornEquipment>,
        costume: Option<Item>,
    ) -> Self {
        Self(
            catalog
                .items()
                .filter(|item| in_hand == Some(*item) || costume == Some(*item) || ability_in_effect(catalog, *item, worn))
                .collect(),
        )
    }

    pub fn contains(&self, item: Item) -> bool {
        self.0.binary_search(&item).is_ok()
    }
}

/// Is the ability `item` in effect on the body that wears `worn`?
///
/// It is in effect when the body wears one of its rows (any level). A row
/// that changes nothing is the body's own action on its exclusive slot
/// ([`EquipmentRow::changes_nothing`](ambition_characters::equipment::EquipmentRow::changes_nothing)),
/// so an ability with such a row (at some level: Precision Blink's level 1
/// withholds a verb, its level 2 is the robot's own blink) is also in effect
/// while no row holds that slot.
pub fn ability_in_effect(
    catalog: &ItemCatalog,
    item: Item,
    worn: Option<&ambition_characters::equipment::WornEquipment>,
) -> bool {
    catalog.worn_rows(item).any(|row| {
        worn.is_some_and(|worn| worn.wears(&row.id))
            || (row.changes_nothing()
                && row
                    .exclusive_slot
                    .as_deref()
                    .is_some_and(|slot| worn.is_none_or(|worn| worn.in_slot(slot).is_none())))
    })
}

/// Simulation-side request to grant an item.
///
/// `count` is already normalized to a whole number by the command/parser layer;
/// the simulation only applies the request.
#[derive(bevy::prelude::Message, Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemGrantRequested {
    pub item: Item,
    pub count: u32,
    /// The seat whose conversation gave it (its input owner): the grant is
    /// that seat's body's room's act, which a rewind of the room takes back
    /// (ISL-2d). `None` for a grant no seat's conversation made.
    pub participant: Option<ambition_characters::control::PlayerSlot>,
}

/// Simulation request to equip an owned item on a participant's body: an
/// ability into its worn set or a costume (`ambition_platformer2d_items`), a
/// weapon or the portal gun into its hand (`ambition_held_items`).
///
/// A menu asks for this; the simulation applies it on one stamped tick, so a
/// rewind across the equip replays it.
#[derive(bevy::prelude::Message, Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemEquipRequested {
    pub participant: ambition_characters::control::PlayerSlot,
    pub item: Item,
}

/// What an [`ItemStowRequested`] puts away.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stowed {
    /// The weapon or the portal gun in the hand (`ambition_held_items`).
    Hand,
    /// The costume (`ambition_platformer2d_items`).
    Costume,
}

/// Simulation request to put away what a participant has equipped. The stow
/// twin of [`ItemEquipRequested`], applied on one stamped tick by the owner of
/// what it names.
#[derive(bevy::prelude::Message, Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemStowRequested {
    pub participant: ambition_characters::control::PlayerSlot,
    pub what: Stowed,
}

/// Simulation-side request to use one of an owned consumable.
///
/// A menu asks for this; the simulation spends the item and applies its
/// effect on the same tick, so a rewind across the use cannot refund the item
/// or revoke the effect.
#[derive(bevy::prelude::Message, Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemUseRequested {
    pub participant: ambition_characters::control::PlayerSlot,
    pub item: Item,
}

impl OwnedItems {
    /// Entity-free value projection: each item's count, by catalog index.
    ///
    /// ⭐ THE BAG IS COMPARED (Q129). Shared durable state is peer state, and
    /// peers compare its canonical form, so the bag is in the peer checksum
    /// by its own value rather than only through the save that mirrors it.
    /// Only held items are written, so a bag that grew its storage and one
    /// that did not are the same value.
    pub fn checksum(&self) -> u64 {
        use ambition_platformer2d_core::snapshot::{checksum_bytes, put_u32, put_u64};
        let mut bytes = Vec::new();
        for (index, count) in self.counts.iter().enumerate().filter(|(_, count)| **count > 0) {
            put_u64(&mut bytes, index as u64);
            put_u32(&mut bytes, *count);
        }
        checksum_bytes(&bytes)
    }

    /// How many of `item` the bag stores. The hand is NOT counted here — see
    /// [`Inventory`] for the reader that wants both.
    pub fn count(&self, item: Item) -> u32 {
        self.counts.get(item.index()).copied().unwrap_or(0)
    }

    pub fn has(&self, item: Item) -> bool {
        self.count(item) > 0
    }

    /// Every item the bag holds one or more of, with its count, by index.
    pub fn held(&self) -> impl Iterator<Item = (Item, u32)> + '_ {
        self.counts.iter().enumerate().filter(|(_, count)| **count > 0).map(|(index, count)| (Item::from_index(index), *count))
    }

    fn slot(&mut self, item: Item) -> &mut u32 {
        if self.counts.len() <= item.index() {
            self.counts.resize(item.index() + 1, 0);
        }
        &mut self.counts[item.index()]
    }

    /// This bag as god mode's Every Item reads it: at least one of every
    /// catalog item. A copy: the bag itself does not change.
    pub fn with_every_item(&self, catalog: &ItemCatalog) -> OwnedItems {
        let mut every = self.clone();
        for item in catalog.items() {
            if !every.has(item) {
                every.grant(catalog, item, 1);
            }
        }
        every
    }

    /// Add `n` of an item, up to its row's [`ItemMeta::stack`]. A unique item
    /// (a stack of 1) stays at 1, so a second pickup does not inflate it. A
    /// grant never lowers a count. An item the catalog does not name is no
    /// item, and nothing is granted. Returns how many were added.
    pub fn grant(&mut self, catalog: &ItemCatalog, item: Item, n: u32) -> u32 {
        let Some(stack) = catalog.stack(item) else {
            return 0;
        };
        let slot = self.slot(item);
        let before = *slot;
        *slot = before.max(before.saturating_add(n).min(stack));
        *slot - before
    }

    /// Refill every item that a rest restocks ([`ItemMeta::restock_at_rest`])
    /// up to its count. Answers how many items it added in all.
    pub fn restock_at_rest(&mut self, catalog: &ItemCatalog) -> u32 {
        let due: Vec<(Item, u32)> = catalog
            .rows()
            .filter(|(_, meta)| meta.restock_at_rest > 0)
            .map(|(item, meta)| (item, meta.restock_at_rest))
            .collect();
        due.into_iter()
            .map(|(item, to)| {
                let missing = to.saturating_sub(self.count(item));
                self.grant(catalog, item, missing)
            })
            .sum()
    }

    /// Can the bag take one more of `item`? False for a full stack and for an
    /// item the catalog does not name.
    pub fn has_room_for(&self, catalog: &ItemCatalog, item: Item) -> bool {
        catalog.stack(item).is_some_and(|stack| self.count(item) < stack)
    }

    /// Put back `n` that [`Self::take`] removed, with no stack limit: the
    /// exact inverse of a take, for a room rewind that takes the take back
    /// (ISL-2d). A grant is not an inverse: it stops at the stack.
    pub fn put_back(&mut self, item: Item, n: u32) {
        let slot = self.slot(item);
        *slot = slot.saturating_add(n);
    }

    /// Remove up to `n`; returns how many were actually removed.
    pub fn take(&mut self, item: Item, n: u32) -> u32 {
        let Some(slot) = self.counts.get_mut(item.index()) else {
            return 0;
        };
        let removed = (*slot).min(n);
        *slot -= removed;
        removed
    }

    /// Remove exactly one, or nothing. `true` when one was removed: the one
    /// test a conversion of a stored quantity into an object asks.
    pub fn spend_one(&mut self, item: Item) -> bool {
        self.take(item, 1) == 1
    }

    /// The development starting bag: each item's authored
    /// [`ItemMeta::starting`] count. Ambition's catalog authors it so every
    /// real item is unlocked (Jon, 2026-10-30: "I need to have everything
    /// unlocked by default"), a few cells and a stock of bombs.
    ///
    /// ⛔ A KEY ITEM IS NOT AN UNLOCK. It is a fact of a quest: the intro
    /// quest gives Bob's Field Survey for what Alice sent, so its row starts
    /// at none.
    pub fn starter(catalog: &ItemCatalog) -> Self {
        let mut owned = Self::default();
        for (item, meta) in catalog.rows() {
            if meta.starting > 0 && catalog.is_real(item) {
                owned.grant(catalog, item, meta.starting);
            }
        }
        owned
    }

    #[cfg(test)]
    pub fn total(&self) -> u32 {
        self.counts.iter().sum()
    }

    /// Serialize the owned quantities to the persisted save form (every item with
    /// a non-zero STORED count, keyed by stable catalog id). Equipped state is
    /// not persisted yet — re-equip from the menu on load (handoff).
    ///
    /// The stored quantity alone, never a hand's object. An object written
    /// into the save as a quantity comes back on the next load as a row while
    /// the room that authors it re-authors the object — one weapon saved, two
    /// loaded.
    pub fn to_persisted(
        &self,
        catalog: &ItemCatalog,
    ) -> Vec<ambition_persistence::save_data::PersistedItem> {
        self.held()
            .filter_map(|(item, count)| Some(ambition_persistence::save_data::PersistedItem::new(catalog.id(item)?, count)))
            .collect()
    }

    /// Give back each unlock of `starting` that this bag (just loaded from a
    /// save) does not hold, at the starting count (an ability with levels at
    /// its starting level): an ability or a unique held item, unless `carried`
    /// says that its object is held in the save (a held item's object, keyed
    /// by its held-item id).
    ///
    /// The demo unlocks every real item (Jon, 2026-10-30), but a save made
    /// before an item was added, or while an item was in the hand (the hand is
    /// not saved), replaces the bag without it, and the item stays locked for
    /// good. An unlock is equipment: a key item and a stack are left as the
    /// save says, because a quest or a throw can spend them.
    pub fn keep_unlocks(&mut self, catalog: &ItemCatalog, starting: &OwnedItems, carried: impl Fn(&str) -> bool) {
        for item in catalog.items() {
            let equipment = matches!(catalog.category(item), Some(ItemCategory::Ability | ItemCategory::Held));
            if !equipment || catalog.stacks(item) || !starting.has(item) || self.has(item) {
                continue;
            }
            if catalog.held_item_id(item).is_some_and(&carried) {
                continue;
            }
            self.grant(catalog, item, starting.count(item));
        }
    }

    /// Replace the owned counts from a persisted save (clears first, then grants
    /// each — so `grant`'s unique-item clamp still applies to a hand-edited save).
    /// Unknown ids (a catalog item removed since the save) are skipped.
    pub fn apply_persisted(
        &mut self,
        catalog: &ItemCatalog,
        items: &[ambition_persistence::save_data::PersistedItem],
    ) {
        *self = Self::default();
        for p in items {
            if let Some(item) = catalog.item_by_dialog_id(&p.id) {
                self.grant(catalog, item, p.count);
            }
        }
    }
}

#[cfg(test)]
mod tests;

// Domain-owned rollback declaration; the host supplies the backend registrar.
mod rollback_registration;
pub use rollback_registration::register_rollback_state;

/// This domain's part in the rewind and the session ([`DomainDeclaration`](ambition_platformer2d_core::snapshot::DomainDeclaration)).
pub struct ItemsDomain;

impl ambition_platformer2d_core::snapshot::DomainDeclaration for ItemsDomain {
    fn rollback_rows<R: ambition_platformer2d_core::snapshot::RollbackRegistrar>(registrar: &mut R) {
        register_rollback_state(registrar);
    }
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize)]
pub struct Dye {
    pub id: String,
    pub name: String,
    pub color: [u8; 3],
}

#[derive(bevy::prelude::Resource, Clone, Debug)]
pub struct Dyes(pub Vec<Dye>);

impl Dyes {
    pub fn get(&self, id: &str) -> Option<&Dye> {
        self.0.iter().find(|dye| dye.id == id)
    }
}
