//! The data seam between Ambition's live 24-item inventory and the reusable
//! `ambition_platformer2d::menu` 3D-cube OoT pause menu (#31).
//!
//! The game owns the item state (`ambition_platformer2d::actors::items`); this module builds the cube's
//! page MODELS from it via the lib's host-data seam (`ItemsOnlyPageSpec`, which is
//! deliberately renderer-agnostic — it can feed the Lunex cube, a Bevy-UI grid
//! fallback, or a test renderer). The cube RENDERER itself is the shared lib.
//!
//! This gives the "wire us up to use it" part: the item catalog, laid out by the
//! game's equipment grid ([`ItemCells`]) → the cube's items page, with
//! owned/equipped/selected reflected and a host-defined [`MenuPageAction`]
//! emitted back to the game.
//!
//! ## Items-page layout (matches `ambition_mock_demo`)
//!
//! * the grid sits in the left/centre (panel rect [`GRID_RECT`]), each cell shows a
//!   short, wrapped item name and a one-word action hint (Equip/Use/...),
//! * the [`DETAIL_PANEL_RECT`] on the right shows the [`MenuFocus`]ed item's name +
//!   wrapped description (filled by `lunex_kaleidoscope_app::kaleidoscope_sync_detail_panel`),
//! * the L/R page-turn buttons live in the *side margins* ([`EDGE_LEFT_RECT`] /
//!   [`EDGE_RIGHT_RECT`]) OUTSIDE the grid, exactly like the demo.

use ambition_platformer2d::menu::{
    InventoryItemNode, ItemsOnlyPageSpec, MenuColor, MenuControlKind, MenuPageModel, MenuRect,
    MenuTextAlign,
};

#[cfg(test)]
use ambition_platformer2d::items::OwnedItems;
use ambition_platformer2d::items::{EquippedItems, Item, ItemCatalog, ItemCategory, Inventory};
use ambition_platformer2d::persistence::settings::{ToggleState, UserSettings, VisualQualityProfile};
use ambition_platformer2d::settings_menu::settings::{SettingsOption, SettingsOptionId, SettingsOptionKind};
use ambition_platformer2d::settings_menu::system::{
    LayoutPage,
    DevSnapshot, RadioSnapshot, SystemMenuAction, SystemMenuEntry, SystemMenuEntryId, SystemMenuModel,
    SystemMenuTarget, SystemOptionId,
};

/// Edge page-turn buttons flank the page in the side margins (NOT over the grid),
/// matching the demo's `add_edge_buttons` rects (`crates/ambition_mock_demo/src/
/// app/models.rs`). The game draws these as REAL controls and turns the lib's
/// decorative arrows off (`draw_nav_arrows = false`) so they aren't double-drawn.
const EDGE_LEFT_RECT: MenuRect = MenuRect {
    x: 1.8,
    y: 43.5,
    w: 7.5,
    h: 13.0,
};
const EDGE_RIGHT_RECT: MenuRect = MenuRect {
    x: 90.7,
    y: 43.5,
    w: 7.5,
    h: 13.0,
};

/// The item grid lives in the left/centre, clear of the side arrows. Matches the
/// demo's items-grid panel so the lib's auto-laid cells never reach the margins.
const GRID_RECT: MenuRect = MenuRect {
    x: 11.0,
    y: 19.0,
    w: 58.0,
    h: 55.0,
};

/// The right-hand detail panel: shows the focused item's name + wrapped
/// description (the demo's "SELECTED" panel). One panel, not one-per-cell.
const DETAIL_PANEL_RECT: MenuRect = MenuRect {
    x: 70.5,
    y: 19.0,
    w: 18.2,
    h: 55.0,
};

/// Description wrap width for the detail panel, matching the demo's
/// `DETAIL_WRAP_COLS`.
const DETAIL_WRAP_COLS: usize = 18;
/// Wrap width for an item NAME inside its grid cell, so long names like
/// "Puppy-Slug Gun" don't bleed across neighbouring cells (Text3d does not clip).
const LABEL_WRAP_COLS: usize = 10;
/// Max lines of a wrapped item name shown in a cell.
const LABEL_MAX_LINES: usize = 2;

/// First dynamic slot for the item name, description, and status.
pub const ITEMS_DETAIL_BODY_SLOT0: u32 = 1;
/// The detail panel has one slot for each visible line.
pub const ITEMS_DETAIL_BODY_LINES: u32 = 8;
/// System face bottom panel: slot 100 is the focused row's label, slots
/// `101..` are its wrapped description lines.
pub const SYSTEM_DETAIL_LABEL_SLOT: u32 = 100;
pub const SYSTEM_DETAIL_BODY_SLOT0: u32 = 101;
/// Description lines reserved on the System bottom panel.
pub const SYSTEM_DETAIL_BODY_LINES: u32 = 3;

/// Inventory layout shared by page publication and cursor movement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InventoryLayout {
    pub(crate) cols: usize,
    /// The page is taller than wide: a narrow grid and the detail below it.
    pub(crate) portrait: bool,
    /// The cells of the equipment grid ([`ItemCells`]).
    pub(crate) cell_count: usize,
    /// System rows shown at once: fewer, taller rows on a short screen, where
    /// the face shrinks with the screen and six rows read at about 8 px.
    pub(crate) system_rows: usize,
}

impl InventoryLayout {
    #[cfg(any(feature = "bevy_ui_menu", feature = "kaleidoscope_menu"))]
    pub(crate) fn for_region(region: Option<&super::regions::MenuRegion>) -> Self {
        let portrait = region.and_then(|region| region.0)
            .is_some_and(|rect| rect.height() > rect.width());
        let short = region.and_then(|region| region.0)
            .is_some_and(|rect| rect.height() < SHORT_MENU_HEIGHT);
        Self {
            cols: if portrait { PORTRAIT_COLUMNS } else { DEFAULT_COLUMNS },
            portrait,
            cell_count: 0,
            system_rows: if short { SYSTEM_VISIBLE_ROWS_SHORT } else { SYSTEM_VISIBLE_ROWS },
        }
    }

    /// This layout for the equipment page's `cells`: the landscape page takes
    /// the game's columns, and the rows follow from the cell count.
    pub(crate) fn for_cells(mut self, cells: &ItemCells) -> Self {
        if !self.portrait {
            self.cols = cells.columns.max(1);
        }
        self.cell_count = cells.cells.len();
        self
    }

    /// A short screen's System face: fewer rows, and a larger description.
    fn short(self) -> bool {
        self.system_rows < SYSTEM_VISIBLE_ROWS
    }

    pub(crate) fn rows(self) -> usize {
        self.cell_count.div_ceil(self.cols.max(1)).max(1)
    }

    fn grid_rect(self) -> MenuRect {
        if !self.portrait { GRID_RECT }
        else { MenuRect::new(11.0, 15.0, 78.0, 55.0) }
    }

    fn detail_rect(self) -> MenuRect {
        if !self.portrait { DETAIL_PANEL_RECT }
        else { MenuRect::new(11.0, 72.0, 78.0, 26.0) }
    }
}

impl Default for InventoryLayout {
    fn default() -> Self {
        Self { cols: DEFAULT_COLUMNS, portrait: false, cell_count: 0, system_rows: SYSTEM_VISIBLE_ROWS }
    }
}

/// The shipped game's equipment grid (`inventory_grid.ron`), for tests.
#[cfg(test)]
pub(crate) fn shipped_grid() -> ambition_content::inventory_layout::InventoryGrid {
    ron::from_str(include_str!("../../../ambition_content/assets/data/inventory_grid.ron"))
        .expect("the shipped grid parses")
}

/// An equipment grid with each item of the shipped grid in a cell of its own
/// and no box, for tests of a cell and of the cursor.
#[cfg(test)]
pub(crate) fn flat_grid() -> ambition_content::inventory_layout::InventoryGrid {
    let mut grid = shipped_grid();
    let groups = std::mem::take(&mut grid.groups);
    grid.columns = DEFAULT_COLUMNS;
    grid.cells = grid.cells.into_iter()
        .flat_map(|cell| match cell.as_deref().and_then(|id| groups.get(id)) {
            Some(group) => group.items.iter().cloned().map(Some).collect(),
            None => vec![cell],
        })
        .collect();
    grid
}

#[cfg(test)]
pub(crate) fn flat_cells() -> ItemCells {
    ItemCells::of(ambition_platformer2d::items::test_item_catalog(), Some(&flat_grid()))
}

/// The cell of the flat grid that shows the item `id`, for tests. A cell is
/// not the item's catalog index: the grid orders its own cells.
#[cfg(test)]
pub(crate) fn flat_cell(id: &str) -> usize {
    flat_cells().cell_of(ambition_platformer2d::items::test_item(id)).unwrap_or_else(|| panic!("the flat grid shows no `{id}`"))
}

/// The shipped game's equipment cells (the shipped grid over the shipped
/// catalog), for tests.
#[cfg(test)]
pub(crate) fn shipped_cells() -> ItemCells {
    ItemCells::of(ambition_platformer2d::items::test_item_catalog(), Some(&shipped_grid()))
}

/// Columns of a landscape equipment page whose game states no grid.
pub(crate) const DEFAULT_COLUMNS: usize = 6;
/// Columns of a portrait equipment page.
pub(crate) const PORTRAIT_COLUMNS: usize = 3;

/// The equipment page's cells: the game's grid ([`InventoryGrid`]) resolved
/// against its catalog, or, when the game states none, each equipment item of
/// the catalog in the catalog's order. A presentation of the catalog: an item
/// it leaves out is still an item.
///
/// [`InventoryGrid`]: ambition_content::inventory_layout::InventoryGrid
///
/// A cell can be a GROUP: a box that opens into a page of the items the player
/// chooses between ([`ItemGroup`]). The open group's page has the grid's own
/// size, with the way back in its first cell.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ItemCells {
    pub columns: usize,
    pub cells: Vec<Option<Item>>,
    /// The groups, in the grid's cell order: a group's index is its place here.
    pub groups: Vec<ItemGroup>,
    /// The open group, whose page `cells` is.
    pub open: Option<usize>,
    /// The items with a switch that is on now ([`Self::with_switches`]).
    pub on: Vec<Item>,
    /// The costumes whose picture is that of their dye.
    pub dyed: Vec<(Item, String)>,
}

/// A box of the equipment page that opens into a page of its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemGroup {
    /// The cell of the top page that shows the box.
    pub cell: usize,
    pub title: String,
    pub description: String,
    pub icon: Option<String>,
    pub items: Vec<Item>,
}

impl ItemGroup {
    /// The items of the group in effect: equipped, or owned and switched on.
    fn in_effect<'a>(&'a self, owned: &'a Inventory<'_>, equipped: &'a EquippedItems, on: &'a [Item]) -> impl Iterator<Item = Item> + 'a {
        self.items.iter().copied().filter(|item| equipped.contains(*item) || (on.contains(item) && owned.has(*item)))
    }

    fn owned(&self, owned: &Inventory<'_>) -> bool {
        self.items.iter().any(|item| owned.has(*item))
    }
}

impl ItemCells {
    /// These cells with the state of each switch (the lamp, the metal
    /// detector), as the player's settings have it.
    pub fn with_switches(mut self, items: &ItemCatalog, settings: Option<&UserSettings>) -> Self {
        self.on = items.items().filter(|item| items.toggle_state(*item, settings) == Some(ToggleState::On)).collect();
        self
    }

    /// These cells with the pictures of the dyed costumes.
    pub fn with_dyes(mut self, dyed: Vec<(Item, String)>) -> Self {
        self.dyed = dyed;
        self
    }

    /// The picture of `item`, in its dye.
    fn icon<'a>(&'a self, items: &'a ItemCatalog, item: Item) -> Option<&'a str> {
        self.dyed.iter().find(|(dyed, _)| *dyed == item).map(|(_, icon)| icon.as_str()).or_else(|| items.icon(item))
    }

    /// These cells with the group `open` opened, or the top page for `None`
    /// and for a group the grid does not have.
    pub fn opened(mut self, open: Option<usize>) -> Self {
        let Some((index, group)) = open.and_then(|index| Some((index, self.groups.get(index)?))) else {
            return self;
        };
        let size = self.cells.len();
        self.cells = std::iter::once(None).chain(group.items.iter().copied().map(Some)).collect();
        self.cells.resize(size.max(self.cells.len()), None);
        self.open = Some(index);
        self
    }

    /// The group that cell `index` of the top page shows.
    pub fn group(&self, index: usize) -> Option<(usize, &ItemGroup)> {
        if self.open.is_some() {
            return None;
        }
        self.groups.iter().enumerate().find(|(_, group)| group.cell == index)
    }

    /// Is cell `index` the way back out of the open group?
    pub fn is_back(&self, index: usize) -> bool {
        self.open.is_some() && index == 0
    }

    /// The cell the cursor lands on in the open group's page: its equipped
    /// item, else its first.
    pub fn landing(&self, equipped: &EquippedItems) -> usize {
        self.cells.iter().position(|cell| cell.is_some_and(|item| equipped.contains(item))).unwrap_or(1)
    }

    pub fn of(catalog: &ItemCatalog, grid: Option<&ambition_content::inventory_layout::InventoryGrid>) -> Self {
        match grid {
            // A cell whose id the catalog does not name is an empty place.
            Some(grid) => Self {
                columns: grid.columns,
                cells: grid.cells.iter().map(|cell| cell.as_deref().and_then(|id| catalog.item(id))).collect(),
                groups: grid
                    .cells
                    .iter()
                    .enumerate()
                    .filter_map(|(cell, id)| Some((cell, grid.groups.get(id.as_deref()?)?)))
                    .map(|(cell, group)| ItemGroup {
                        cell,
                        title: group.title.clone(),
                        description: group.description.clone(),
                        icon: group.icon.clone(),
                        items: group.items.iter().filter_map(|id| catalog.item(id)).collect(),
                    })
                    .collect(),
                open: None,
                on: Vec::new(),
                dyed: Vec::new(),
            },
            None => Self {
                columns: DEFAULT_COLUMNS,
                cells: catalog.items().filter(|item| is_equipment(catalog, *item)).map(Some).collect(),
                groups: Vec::new(),
                open: None,
                on: Vec::new(),
                dyed: Vec::new(),
            },
        }
    }

    /// The item cell `index` shows, if any.
    pub fn item(&self, index: usize) -> Option<Item> {
        self.cells.get(index).copied().flatten()
    }

    /// The cell that shows `item`, if one does.
    pub fn cell_of(&self, item: Item) -> Option<usize> {
        self.cells.iter().position(|cell| *cell == Some(item))
    }
}

impl MenuPage {
    /// The neighbouring page when turning the ring left/right (wraps), matching
    /// [`MenuPage::ALL`] order.
    pub fn neighbor(self, dir: isize) -> MenuPage {
        let all = MenuPage::ALL;
        let cur = all.iter().position(|p| *p == self).unwrap_or(0);
        let next = (cur as isize + dir).rem_euclid(all.len() as isize) as usize;
        all[next]
    }

    /// The page that physically sits to the viewer's LEFT — i.e. the one that
    /// rotates to the front when the cube turns LEFT. This is the same
    /// inside-the-cube convention as the demo's `page_on_viewer_left`
    /// (`from_index(index + 1)`): pressing the LEFT affordance rotates the ring
    /// left, which brings the RIGHT-neighbour (`+1` in ring order) to the front.
    pub fn on_viewer_left(self) -> MenuPage {
        self.neighbor(1)
    }

    /// The page to the viewer's RIGHT (rotates to front when turning RIGHT).
    pub fn on_viewer_right(self) -> MenuPage {
        self.neighbor(-1)
    }
}

/// Append the Left/Right edge page-turn buttons to a page model. Emitted as real
/// `Action` controls so Bevy picking + directional focus can dispatch them. The
/// LEFT button turns the cube left → brings the viewer-left page to front
/// ([`MenuPage::on_viewer_left`]); mirrors the demo's `add_edge_buttons`.
pub(crate) fn add_edge_buttons(model: &mut MenuPageModel<MenuPage, MenuPageAction>, page: MenuPage) {
    // `selected: false` — the focus highlight is applied IN PLACE from the live
    // cursor (`kaleidoscope_sync_focus_visuals`), not baked here, so a hover does
    // not rebuild the face (which would drop a `Pointer<Click>`).
    model.control(
        EDGE_LEFT_RECT,
        MenuControlKind::Action,
        format!("<\n{}", page_label(page.on_viewer_left())),
        Some("turn cube left".to_string()),
        false,
        false,
        Some(MenuPageAction::ChangePage(page.on_viewer_left())),
    );
    model.control(
        EDGE_RIGHT_RECT,
        MenuControlKind::Action,
        format!(">\n{}", page_label(page.on_viewer_right())),
        Some("turn cube right".to_string()),
        false,
        false,
        Some(MenuPageAction::ChangePage(page.on_viewer_right())),
    );
}

fn page_label(page: MenuPage) -> String {
    line(match page {
        MenuPage::Items => "menu.page.items",
        MenuPage::Map => "menu.page.map",
        MenuPage::Quest => "menu.page.quest",
        MenuPage::System => "menu.page.system",
    })
}

/// The host's line `key` (`host_text.ron`): the menu's own words.
pub(crate) fn line(key: &str) -> String {
    host().line(key).to_string()
}

/// The host's lines, for a line with holes.
fn host() -> ambition_platformer2d::content::PackRow<ambition_platformer2d::content::ShownText> {
    crate::app::host_pack::host_text()
}

/// The colours of the host's pause menu pages, as the host's pack states
/// them (`data/menu_look.ron`). Each is red, green, blue and alpha, from 0
/// to 1. The items grid keeps the menu model's own colours.
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MenuLook {
    /// Behind a page.
    pub page: [f32; 4],
    /// A detail panel.
    pub panel: [f32; 4],
    /// A page's title and a panel's header.
    pub heading: [f32; 4],
    /// The lines under a header.
    pub body: [f32; 4],
    /// The line of a page that has no content yet.
    pub placeholder_body: [f32; 4],
    /// The Map page's colours.
    pub map: MapLook,
    /// The 3D cube's own colours: its controls, scroll bars, frame and icon
    /// tints.
    pub cube: CubeLook,
}

/// The Map page's colours (`map_page`), each red, green, blue and alpha.
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapLook {
    pub paper: [f32; 4],
    pub plate: [f32; 4],
    pub brass: [f32; 4],
    pub engraving: [f32; 4],
    pub frame: [f32; 4],
    pub grid: [f32; 4],
    pub stroke: [f32; 4],
    pub selection: [f32; 4],
    pub current: [f32; 4],
    pub group: [f32; 4],
    pub room: [f32; 4],
    pub room_here: [f32; 4],
    pub room_unvisited: [f32; 4],
    pub door: [f32; 4],
    pub label: [f32; 4],
    pub muted_label: [f32; 4],
    /// The name of the room the player is in, on its gold.
    pub label_here: [f32; 4],
    /// Pins: someone to talk to, a shrine.
    pub pin_resident: [f32; 4],
    pub pin_shrine: [f32; 4],
}

/// The 3D cube's colours (`KaleidoscopeLook`), each red, green, blue and
/// alpha, from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CubeLook {
    pub selected: [f32; 4],
    pub important: [f32; 4],
    pub item: [f32; 4],
    pub action: [f32; 4],
    pub control: [f32; 4],
    pub disabled: [f32; 4],
    pub scrollbar_track: [f32; 4],
    pub scrollbar_thumb: [f32; 4],
    pub edge_frame: [f32; 4],
    pub icon_disabled: [f32; 4],
    pub icon_selected: [f32; 4],
}

impl MenuLook {
    fn problems(&self) -> Vec<String> {
        let cube = &self.cube;
        let map = &self.map;
        [
            ("page", self.page),
            ("panel", self.panel),
            ("heading", self.heading),
            ("body", self.body),
            ("placeholder_body", self.placeholder_body),
            ("map.paper", map.paper),
            ("map.plate", map.plate),
            ("map.brass", map.brass),
            ("map.engraving", map.engraving),
            ("map.frame", map.frame),
            ("map.grid", map.grid),
            ("map.stroke", map.stroke),
            ("map.selection", map.selection),
            ("map.current", map.current),
            ("map.group", map.group),
            ("map.room", map.room),
            ("map.room_here", map.room_here),
            ("map.room_unvisited", map.room_unvisited),
            ("map.door", map.door),
            ("map.label", map.label),
            ("map.muted_label", map.muted_label),
            ("map.label_here", map.label_here),
            ("map.pin_resident", map.pin_resident),
            ("map.pin_shrine", map.pin_shrine),
            ("cube.selected", cube.selected),
            ("cube.important", cube.important),
            ("cube.item", cube.item),
            ("cube.action", cube.action),
            ("cube.control", cube.control),
            ("cube.disabled", cube.disabled),
            ("cube.scrollbar_track", cube.scrollbar_track),
            ("cube.scrollbar_thumb", cube.scrollbar_thumb),
            ("cube.edge_frame", cube.edge_frame),
            ("cube.icon_disabled", cube.icon_disabled),
            ("cube.icon_selected", cube.icon_selected),
        ]
        .into_iter()
        .filter(|(_, colour)| colour.iter().any(|part| !(0.0..=1.0).contains(part)))
        .map(|(field, colour)| format!("`{field}` is {colour:?}; each part is from 0 to 1"))
        .collect()
    }
}

/// The authored FILE kind: the pause menu's colours.
pub const MENU_LOOK_SCHEMA: &str = "menu_look";

/// The schema, for the host pack's `content_pack! { schemas: [..] }`.
pub fn menu_look_schema() -> ambition_platformer2d::content::SchemaRegistration {
    ambition_platformer2d::content::rules_schema(
        MENU_LOOK_SCHEMA,
        1,
        "ambition_app",
        "The colours of the host's pause menu pages (the page, a detail panel, a heading, its body and a placeholder line) and of its 3D cube.",
        MenuLook::problems,
    )
}

/// The pause menu's colours the host's pack states.
pub fn menu_look() -> MenuLook {
    *ambition_platformer2d::content::lowered_rules::<MenuLook>(&crate::app::host_pack::HOST_PACK.prepared(), MENU_LOOK_SCHEMA)
        .expect("the host's pack states the menu's colours (`data/menu_look.ron`)")
}

fn colour([r, g, b, a]: [f32; 4]) -> MenuColor {
    MenuColor::rgba(r, g, b, a)
}

/// The cube faces (pages). `Items` is the EQUIPMENT page (its tab says
/// "Equipment"): the grid of the abilities and items that the player equips
/// or uses. The things the player only carries (the key items) are on
/// `Quest` ([`build_quest_page`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MenuPage {
    Items,
    Map,
    Quest,
    System,
}

impl MenuPage {
    pub const ALL: [MenuPage; 4] = [
        MenuPage::Items,
        MenuPage::Map,
        MenuPage::Quest,
        MenuPage::System,
    ];
}

/// Whether a primary overlay (the System face that Start opens, the inventory,
/// the map) may open in `mode`.
///
/// ⭐ `Q75` (2026-10-01): it may open during a conversation. The conversation
/// stays live under it and reads no navigation while the overlay is open,
/// because the overlay's input context captures above the dialogue's
/// (`context_priority::INVENTORY`). It does not open over a cutscene or a room
/// transition.
pub(crate) fn overlay_may_open(
    mode: ambition_platformer2d::platformer::schedule::GameMode,
) -> bool {
    use ambition_platformer2d::platformer::schedule::GameMode;
    matches!(
        mode,
        GameMode::Playing | GameMode::Paused | GameMode::Dialogue | GameMode::Cutscene
    )
}



/// What the inventory key or the map key does while the overlay is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OpenOverlayKey {
    /// Turn the overlay to this face.
    TurnTo(MenuPage),
    /// Close the overlay.
    Close,
}

/// ⭐ The map and the inventory are mutually exclusive faces of one overlay
/// (`Q75`). Pressed while the overlay shows another face, a face key turns the
/// overlay to its own face. Pressed on its own face, it closes the overlay.
/// Both backends obey this one rule.
pub(crate) fn open_overlay_key(target: MenuPage, face: Option<MenuPage>) -> OpenOverlayKey {
    if face == Some(target) {
        OpenOverlayKey::Close
    } else {
        OpenOverlayKey::TurnTo(target)
    }
}

/// The cursor's logical position on the items page: either an item slot or one of
/// the flanking edge (page-turn) buttons. This is the game-side equivalent of the
/// demo's `MockAction`-as-selection, and the unit of [`crate::menu::kaleidoscope_app`]'s
/// directional navigation (`move_spatial`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MenuFocus {
    EdgeLeft,
    EdgeRight,
    Item(usize),
    /// A System-face option row (index into [`SystemOption::ALL`]).
    System(usize),
}

impl Default for MenuFocus {
    fn default() -> Self {
        MenuFocus::Item(0)
    }
}

impl MenuFocus {
    /// The equipment cell this focus refers to. Edge buttons report cell 0
    /// so callers always have a cell to describe.
    pub fn item_index(self) -> usize {
        match self {
            MenuFocus::Item(idx) => idx,
            _ => 0,
        }
    }
}

/// Actions the cube emits back to the game (the host consumes these — the cube
/// never mutates item state itself, matching the `crate::menu::effects` seam).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuPageAction {
    Map(ambition_platformer2d::menu::map::browser::MapAction),
    /// Equip the item of an equipment cell: the cell, then its item.
    Equip(usize, Item),
    /// Use the item of an equipment cell: the cell, then its item.
    Use(usize, Item),
    /// An equipment cell with no item in it: only a place for the cursor.
    Cell(usize),
    /// Open a group of the equipment page: its cell, then its index.
    OpenItemGroup(usize, usize),
    /// Go back from an open group to the equipment page.
    CloseItemGroup,
    ChangePage(MenuPage),
    /// A settings toggle/cycle/slider on a drilled-in System SETTINGS screen. The
    /// host applies it by mutating `UserSettings` through the shared settings IR
    /// (`apply_settings_option`), which the existing `save_settings_on_change`
    /// system then persists — no parallel persistence path.
    System(SettingsOptionId),
    /// Fix 2: a DIRECTIONAL step on a value-style System SETTINGS row (Slider/Cycle),
    /// for touch/mouse users. The `i32` is the step direction (`-1` decrease / `+1`
    /// increase) the host applies via `apply_settings_option(option, dir, …)` — the
    /// same path the keyboard's LEFT/RIGHT already drives. Emitted by the ◀ / ▶ click
    /// zones flanking the row (plain `System` confirm/select still steps +1).
    SystemStep(SettingsOptionId, i32),
    /// A non-settings System screen option (radio station / locale / dev toggle).
    /// Applied host-side against the matching live resource.
    SystemOption(SystemOptionId),
    /// An immediate, screen-less System action (Reset Sandbox).
    SystemAction(SystemMenuAction),
    /// Back at a menu's top level: close it. A close is an action so that every
    /// close goes through the consumer's one close, which restores `Playing`.
    CloseMenu,
    /// Apply the pending visual-quality profile after the confirmation row is
    /// selected. The chosen profile lives in app-local menu state until then.
    ConfirmVisualQuality,
    /// Cancel a pending visual-quality profile change without dirtying settings.
    CancelVisualQuality,
    /// Drill INTO a top-level System entry (show its screen rows). Handled
    /// host-side by setting the cube's drill-down state
    /// (`lunex_kaleidoscope_app::KaleidoscopeSystemNav`).
    OpenSystemEntry(SystemMenuEntryId),
    /// Drill OUT of an open System entry (back to the top-level list).
    CloseSystemEntry,
}

/// The state of an item that the player keeps and does not choose between.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StandingState {
    /// A switch, on or off.
    On,
    Off,
    /// An ability with no slot: its button works, or it is not found yet.
    Unlocked,
    Locked,
}

impl StandingState {
    fn label(self) -> &'static str {
        match self {
            Self::On => "ON",
            Self::Off => "OFF",
            Self::Unlocked => "UNLOCKED",
            Self::Locked => "LOCKED",
        }
    }
}

/// `item`'s state, if it is one that the player keeps: a thing with a switch,
/// or an ability that takes no slot from another.
pub fn standing_state(owned: &Inventory<'_>, items: &ItemCatalog, on: &[Item], item: Item) -> Option<StandingState> {
    let has_switch = items.toggle_state(item, None).is_some();
    if !has_switch && !items.always_works(item) {
        return None;
    }
    Some(match (owned.has(item), has_switch) {
        (false, _) => StandingState::Locked,
        (true, false) => StandingState::Unlocked,
        (true, true) if on.contains(&item) => StandingState::On,
        (true, true) => StandingState::Off,
    })
}

/// A short, cell-sized verb hint for an item, mirroring the demo's
/// `item_slot_detail` (e.g. "equip" / "use" / "key item"). Deliberately NOT the
/// full description — the description lives in the detail panel.
///
/// One statement for each fact: an equipped cell has no hint, because the
/// library writes "equipped" for it (`InventoryItemNode::equipped`), and an
/// unowned cell has none, because the library writes "not owned".
fn cell_hint(owned: &Inventory<'_>, items: &ItemCatalog, equipped: &EquippedItems, item: Item) -> Option<&'static str> {
    if !owned.has(item) || equipped.contains(item) {
        None
    } else if items.equips(item) {
        Some("equip")
    } else {
        Some("use")
    }
}

/// Wrap + truncate an item name so it fits a grid cell. Long names like
/// "Puppy-Slug Gun" otherwise bleed across neighbouring cells.
fn cell_label(name: &str) -> String {
    let mut lines = wrap_text(name, LABEL_WRAP_COLS);
    lines.truncate(LABEL_MAX_LINES);
    lines.join("\n")
}

/// The Items page shows equipment, consumables, and items with a visual toggle.
/// The Quest page shows key items.
pub fn is_equipment(items: &ItemCatalog, item: Item) -> bool {
    matches!(items.category(item), Some(ItemCategory::Ability | ItemCategory::Held | ItemCategory::Consumable | ItemCategory::PresentationToggle { .. } | ItemCategory::Costume | ItemCategory::Vehicle))
}

/// The items-face spec built from our live inventory. Kept separate from
/// [`build_items_page`] so it's unit-testable without the renderer.
///
/// Each cell carries a SHORT wrapped name + one-word action hint (matching the
/// demo's grid). The full description is NOT placed per-cell; it goes in the
/// detail panel (see [`build_items_page`]).
pub fn items_spec(
    owned: &Inventory<'_>,
    items: &ItemCatalog,
    cells: &ItemCells,
    equipped: &EquippedItems,
    layout: InventoryLayout,
) -> ItemsOnlyPageSpec<MenuPage, MenuPageAction> {
    let mut spec = ItemsOnlyPageSpec::new(MenuPage::Items, line("menu.items.title"))
        .with_grid(layout.rows(), layout.cols)
        .with_grid_rect(layout.grid_rect());
    // No baked `selected_slot`: the focus highlight is applied IN PLACE from the
    // live cursor (`kaleidoscope_sync_focus_visuals`), so a hover does not rebuild
    // the items face (which would drop a `Pointer<Click>`).
    spec.selected_slot = None;
    spec.cells = cells
        .cells
        .iter()
        .enumerate()
        .map(|(index, cell)| {
            if cells.is_back(index) {
                return InventoryItemNode::new(index, line("menu.items.back")).action(MenuPageAction::CloseItemGroup);
            }
            if let Some((group, box_)) = cells.group(index) {
                let title = cell_label(&box_.title);
                let mut node = if box_.owned(owned) {
                    InventoryItemNode::new(index, title)
                } else {
                    InventoryItemNode::unowned(index, title)
                };
                // The box shows what is chosen in it, or its own name.
                let chosen = box_.in_effect(owned, equipped, &cells.on).next();
                let names: Vec<_> = box_.in_effect(owned, equipped, &cells.on).filter_map(|item| items.display_name(item)).collect();
                // A box of many things that are on at once has its own name and
                // picture; what is on is read inside it.
                let many = box_.items.iter().any(|item| standing_state(owned, items, &cells.on, *item).is_some());
                node = node.detail(if many || names.is_empty() { box_.title.clone() } else { names.join(", ") });
                if let Some(icon) = chosen.filter(|_| !many).and_then(|item| cells.icon(items, item)).or(box_.icon.as_deref()) {
                    node = node.icon(icon);
                }
                return node.action(MenuPageAction::OpenItemGroup(index, group));
            }
            // An empty place of the grid, or an item that is not equipment
            // (a key item, which the QUEST page shows), is a blank cell: not
            // an item to find, only a place the cursor can pass.
            let Some(item) = cell.filter(|item| is_equipment(items, *item)) else {
                return InventoryItemNode::new(index, String::new()).action(MenuPageAction::Cell(index));
            };
            let owns = owned.has(item);
            let name = items.display_name(item).unwrap_or(crate::menu::effects::UNNAMED_SLOT);
            // ⛔ A LOCKED CELL IS STILL A PLACE FOR THE CURSOR (Jon, 2026-10-30:
            // "make sure that there is a cursor ... even if you can't equip the
            // item / it is grayed out"). The library draws an unowned cell
            // greyed out (`MenuNode::Control::dimmed`) and keeps its action, so
            // each renderer finds the cursor on it and draws it there.
            // `effects::decide` answers that action `NotOwned`: an error sound
            // and a status line, and nothing changes.
            let mut node = if owns {
                InventoryItemNode::new(index, cell_label(name))
            } else {
                InventoryItemNode::unowned(index, cell_label(name))
            };
            // The description is rendered once, in the detail panel.
            if let Some(hint) = cell_hint(owned, items, equipped, item) {
                node = node.detail(hint);
            }
            // A thing the player keeps shows its state and not a verb: in the
            // accent when it is on, grey when it is off or not found yet.
            node = match standing_state(owned, items, &cells.on, item) {
                Some(state) => node.state(state.label(), matches!(state, StandingState::On | StandingState::Unlocked)),
                None => node.equipped(equipped.contains(item)),
            };
            // Render the item's sprite in the cell when it has one; the catalog
            // returns `None` for items with no authored art, which keeps the text
            // label (the lib falls back to text when `icon` is `None`). The item's
            // name still shows in the detail panel either way.
            if let Some(icon) = cells.icon(items, item) {
                node = node.icon(icon);
            }
            // A stack shows how many the bag holds (a stock of bombs, the
            // health cells); a unique item has no count to show.
            if owns && items.stacks(item) {
                node = node.count(owned.count(item));
            }
            if owns {
                // Held items and abilities equip; everything else "uses". The
                // verb is in the cell's hint, so the cell has no action label:
                // the two said the same word ("equip | Equip").
                let action = if items.equips(item) { MenuPageAction::Equip(index, item) } else { MenuPageAction::Use(index, item) };
                node = node.action(action);
            } else {
                // No verb: the cell only carries the cursor.
                node = node.action(MenuPageAction::Use(index, item));
            }
            node
        })
        .collect();
    spec
}

/// The Items cube face, built from our live inventory. Lays out the grid, the
/// right-hand detail panel for the [`MenuFocus`]ed item, and the flanking
/// page-turn buttons — matching the demo's `add_items_page` structure.
pub fn build_items_page(
    owned: &Inventory<'_>,
    items: &ItemCatalog,
    cells: &ItemCells,
    equipped: &EquippedItems,
    layout: InventoryLayout,
) -> MenuPageModel<MenuPage, MenuPageAction> {
    let mut model = items_spec(owned, items, cells, equipped, layout).into_page_model();
    add_detail_panel(&mut model, layout);
    add_edge_buttons(&mut model, MenuPage::Items);
    model
}

/// Render the single right-hand detail panel for the focused item: its name and
/// wrapped description. This is the demo's "SELECTED" panel — exactly ONE detail
/// region for the whole page, not one per cell.
///
/// See [`items_detail_slot_text`] for the slot→string mapping.
fn add_detail_panel(model: &mut MenuPageModel<MenuPage, MenuPageAction>, layout: InventoryLayout) {
    let rect = layout.detail_rect();
    let center = rect.x + rect.w * 0.5;
    model.panel(
        rect,
        colour(menu_look().panel),
        None,
    );
    model.text(
        center,
        rect.y + rect.h * 0.073,
        2.6,
        line("menu.items.selected"),
        MenuTextAlign::Center,
        colour(menu_look().heading),
    );
    for line_idx in 0..ITEMS_DETAIL_BODY_LINES {
        model.dynamic_text(
            ITEMS_DETAIL_BODY_SLOT0 + line_idx,
            center,
            rect.y + rect.h * (0.22 + line_idx as f32 * 0.095),
            if !layout.portrait { 2.0 } else { 2.2 },
            MenuTextAlign::Center,
            colour(menu_look().body),
        );
    }
}

/// The Items detail-panel text keyed by dynamic-text slot, for the focused item. This is the
/// in-place equivalent of the old baked detail panel.
pub fn items_detail_slot_text(
    owned: &Inventory<'_>,
    items: &ItemCatalog,
    cells: &ItemCells,
    equipped: &EquippedItems,
    settings: Option<&UserSettings>,
    focus: MenuFocus,
    layout: InventoryLayout,
) -> Vec<(u32, String)> {
    let index = focus.item_index();
    let lines = match (cells.group(index), cells.item(index)) {
        (Some((_, group)), _) => group_lines(items, owned, equipped, &cells.on, group, layout),
        (None, Some(item)) => detail_lines(owned, items, equipped, settings, item, layout),
        (None, None) => Vec::new(),
    };
    (0..ITEMS_DETAIL_BODY_LINES)
        .map(|i| {
            let slot = ITEMS_DETAIL_BODY_SLOT0 + i;
            let text = lines.get(i as usize).cloned().unwrap_or_default();
            (slot, text)
        })
        .collect()
}

/// The detail panel of a group's box: its title, what it is for and what is
/// chosen in it.
fn group_lines(
    items: &ItemCatalog,
    owned: &Inventory<'_>,
    equipped: &EquippedItems,
    on: &[Item],
    group: &ItemGroup,
    layout: InventoryLayout,
) -> Vec<String> {
    let wrap_cols = if !layout.portrait { DETAIL_WRAP_COLS } else { 32 };
    let mut lines = wrap_text(&group.title, wrap_cols);
    lines.extend(wrap_text(&group.description, wrap_cols));
    let names: Vec<_> = group.in_effect(owned, equipped, on).filter_map(|item| items.display_name(item)).collect();
    if !names.is_empty() {
        lines.extend(wrap_text(&names.join(", "), wrap_cols));
    }
    let status = wrap_text(&line("menu.items.activate_to_choose"), wrap_cols);
    lines.truncate((ITEMS_DETAIL_BODY_LINES as usize).saturating_sub(status.len()));
    lines.extend(status);
    lines
}

/// Format the item name, description, and status for the current layout.
/// A blank equipment cell has a blank detail panel.
fn detail_lines(
    owned: &Inventory<'_>,
    items: &ItemCatalog,
    equipped: &EquippedItems,
    settings: Option<&UserSettings>,
    item: Item,
    layout: InventoryLayout,
) -> Vec<String> {
    let mut lines = Vec::new();
    if !is_equipment(items, item) {
        return lines;
    }
    let wrap_cols = if !layout.portrait { DETAIL_WRAP_COLS } else { 32 };
    lines.extend(wrap_text(items.display_name(item).unwrap_or(crate::menu::effects::UNNAMED_SLOT), wrap_cols));
    lines.extend(wrap_text(items.description(item).unwrap_or(""), wrap_cols));
    let always_works = standing_state(owned, items, &[], item) == Some(StandingState::Unlocked);
    let status = if !owned.has(item) {
        line("menu.items.not_owned")
    } else if always_works {
        line("menu.items.always_works")
    } else if let Some(state) = items.toggle_state(item, settings) {
        line(match state {
            ToggleState::On => "menu.items.activate_to_disable",
            ToggleState::Off => "menu.items.activate_to_enable",
        })
    } else if equipped.contains(item) && items.is_costume(item) {
        line("menu.items.activate_to_take_off")
    } else if equipped.contains(item) {
        line("menu.items.equipped")
    } else if items.equips(item) {
        line("menu.items.activate_to_equip")
    } else {
        line("menu.items.activate_to_use")
    };
    let status = wrap_text(&status, wrap_cols);
    lines.truncate((ITEMS_DETAIL_BODY_LINES as usize).saturating_sub(status.len()));
    lines.extend(status);
    lines
}

/// Build every cube face from our inventory (Items live, the rest placeholders
/// until their host data is wired). The renderer consumes these via
/// `ActiveMenuPages<MenuPage, MenuPageAction>`. `focus` highlights the items page's
/// cursor and selects the detail-panel item.
#[allow(clippy::too_many_arguments)]
pub fn build_inventory_pages(
    owned: &Inventory<'_>,
    items: &ItemCatalog,
    cells: &ItemCells,
    equipped: &EquippedItems,
    focus: MenuFocus,
    settings: &UserSettings,
    radio: &RadioSnapshot,
    dev: &DevSnapshot,
    // The effective System scroll-window start (Features C/D). Drives which System
    // rows render + the scrollbar thumb position.
    system_window_start: usize,
    open_entry: Option<SystemMenuEntryId>,
    layout: InventoryLayout,
) -> Vec<MenuPageModel<MenuPage, MenuPageAction>> {
    build_inventory_pages_with_quality_prompt(
        owned,
        items,
        cells,
        equipped,
        focus,
        &system_menu_model_with_pending_quality(settings, radio, dev, None),
        radio,
        system_window_start,
        open_entry,
        None,
        crate::menu::map_page::build_map_page(None),
        build_quest_page(owned, items, &[]),
        layout,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn build_inventory_pages_with_quality_prompt(
    owned: &Inventory<'_>,
    items: &ItemCatalog,
    cells: &ItemCells,
    equipped: &EquippedItems,
    focus: MenuFocus,
    system_model: &SystemMenuModel,
    radio: &RadioSnapshot,
    // The effective System scroll-window start (Features C/D). Drives which System
    // rows render + the scrollbar thumb position.
    system_window_start: usize,
    open_entry: Option<SystemMenuEntryId>,
    pending_quality: Option<VisualQualityProfile>,
    // The Map page, as the game draws it (`map_page::MapPageSource::page`).
    map_page: MenuPageModel<MenuPage, MenuPageAction>,
    quest_page: MenuPageModel<MenuPage, MenuPageAction>,
    layout: InventoryLayout,
) -> Vec<MenuPageModel<MenuPage, MenuPageAction>> {
    vec![
        build_items_page(owned, items, cells, equipped, layout),
        map_page,
        quest_page,
        build_system_page_with_quality_prompt(
            system_model,
            radio,
            focus,
            system_window_start,
            open_entry,
            pending_quality,
            layout,
        ),
    ]
}

/// Index of the focused System row, clamped to the live row count. Non-System
/// focuses (e.g. a stale items cursor) default to the first row so callers always
/// have a valid row to describe in the detail panel.
fn system_focus_index(focus: MenuFocus, row_count: usize) -> usize {
    let max = row_count.saturating_sub(1);
    match focus {
        MenuFocus::System(idx) => idx.min(max),
        _ => 0,
    }
}

/// One System-face row. The cube's `MenuFocus::System` cursor is an index into the
/// currently-displayed row list: the top-level [`SystemMenuEntry`] list when no
/// entry is open, or the open entry's screen rows + a Back row otherwise. Carries
/// the shared SYSTEM-menu IR ids so the cube (and later the pause menu) draw from
/// one source of truth.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SystemRow {
    /// An entry row that opens a screen or runs an action.
    Entry(SystemMenuEntryId),
    /// A settings option row inside an open settings screen (apply on select).
    Setting(SettingsOptionId),
    /// A non-settings screen option (radio / locale / dev toggle).
    Option(SystemOptionId),
    /// Confirmation row for an in-flight visual quality profile change.
    QualityApply(VisualQualityProfile),
    /// Cancellation row for an in-flight visual quality profile change.
    QualityCancel,
    /// The Back row inside an open entry (drill out on select).
    Back,
}

/// The ordered rows shown on the System face for the given drill-down state and
/// live model. When no entry is open this is the top-level entry list; when an
/// entry is open it is that entry's screen rows followed by a Back row (immediate
/// Action entries have no screen, so they are never the open entry).
pub fn system_rows(
    model: &SystemMenuModel,
    open_entry: Option<SystemMenuEntryId>,
) -> Vec<SystemRow> {
    system_rows_with_quality_prompt(model, open_entry, None)
}

pub fn system_rows_with_quality_prompt(
    model: &SystemMenuModel,
    open_entry: Option<SystemMenuEntryId>,
    pending_quality: Option<VisualQualityProfile>,
) -> Vec<SystemRow> {
    match open_entry.and_then(|id| model.entry(id)) {
        None => model
            .entries
            .iter()
            .map(|e| SystemRow::Entry(e.id))
            .collect(),
        Some(entry) => {
            let mut rows: Vec<SystemRow> = match &entry.target {
                SystemMenuTarget::Settings(options) => {
                    let mut rows = Vec::with_capacity(options.len() + 3);
                    for option in options {
                        rows.push(SystemRow::Setting(option.id));
                        if entry.id == SystemMenuEntryId::Video
                            && option.id == SettingsOptionId::VisualQuality
                        {
                            if let Some(profile) = pending_quality {
                                rows.push(SystemRow::QualityApply(profile));
                                rows.push(SystemRow::QualityCancel);
                            }
                        }
                    }
                    rows
                }
                // Stop first, then the stations.
                SystemMenuTarget::Radio(rows) => std::iter::once(SystemRow::Option(SystemOptionId::RadioOff))
                    .chain(rows.iter().map(|r| SystemRow::Option(SystemOptionId::Radio(r.index))))
                    .collect(),
                SystemMenuTarget::Language(rows) => rows
                    .iter()
                    .map(|r| SystemRow::Option(SystemOptionId::Locale(r.id)))
                    .collect(),
                SystemMenuTarget::Triggers(rows) => (0..rows.len())
                    .map(|index| SystemRow::Option(SystemOptionId::Trigger(index)))
                    .collect(),
                SystemMenuTarget::Developer(rows) => rows
                    .iter()
                    .map(|r| SystemRow::Option(SystemOptionId::Dev(r.id)))
                    .collect(),
                SystemMenuTarget::Rebind(rows) => rows.iter()
                    .map(|row| SystemRow::Option(SystemOptionId::Rebind(row.action)))
                    .collect(),
                // A picture, not a list: only the Back row.
                SystemMenuTarget::Layout(_) => Vec::new(),
                // An Action entry never opens a screen; defensively empty.
                SystemMenuTarget::Action(_) => Vec::new(),
            };
            rows.extend(model.children(entry.id).map(|child| SystemRow::Entry(child.id)));
            rows.push(SystemRow::Back);
            rows
        }
    }
}

/// Build the System menu model that should be displayed while a visual-quality
/// change is pending. The persisted settings remain untouched until the user
/// chooses Apply; this temporary clone exists only so the Quality Profile row
/// itself keeps cycling visibly while the confirmation rows are shown.
pub fn system_menu_model_with_pending_quality(
    settings: &UserSettings,
    radio: &RadioSnapshot,
    dev: &DevSnapshot,
    pending_quality: Option<VisualQualityProfile>,
) -> SystemMenuModel {
    if let Some(profile) = pending_quality {
        let mut display_settings = settings.clone();
        display_settings.video.quality.profile = profile;
        SystemMenuModel::build(&display_settings, radio, dev)
    } else {
        SystemMenuModel::build(settings, radio, dev)
    }
}

/// Look up a settings option's live IR entry by id from the live model.
fn setting_entry(model: &SystemMenuModel, id: SettingsOptionId) -> Option<SettingsOption> {
    model.all_entries().find_map(|e| match &e.target {
        SystemMenuTarget::Settings(options) => options.iter().find(|o| o.id == id).cloned(),
        _ => None,
    })
}

/// Fix 2: whether a settings row is a value-style control (Slider/Cycle), i.e. one
/// that the keyboard steps with LEFT/RIGHT and so should get flanking ◀ / ▶ touch
/// click zones. Toggles and Actions are select-only and get no step zones.
fn is_value_setting_row(model: &SystemMenuModel, id: SettingsOptionId) -> bool {
    setting_entry(model, id)
        .map(|o| {
            matches!(
                o.kind,
                SettingsOptionKind::Cycle { .. } | SettingsOptionKind::Slider { .. }
            )
        })
        .unwrap_or(false)
}

/// The display label for a non-settings screen option (radio / locale / dev).
fn system_option_label(model: &SystemMenuModel, opt: SystemOptionId) -> String {
    match opt {
        SystemOptionId::Radio(index) => model
            .entry(SystemMenuEntryId::Radio)
            .and_then(|e| match &e.target {
                SystemMenuTarget::Radio(rows) => rows.iter().find(|r| r.index == index),
                _ => None,
            })
            .map(|r| {
                let marker = if r.active { "▶ " } else { "  " };
                format!("{marker}{}", r.label)
            })
            .unwrap_or_else(|| line("menu.system.missing_station")),
        SystemOptionId::RadioOff => {
            // Marked while no station is selected.
            let off = model
                .entry(SystemMenuEntryId::Radio)
                .is_none_or(|e| match &e.target {
                    SystemMenuTarget::Radio(rows) => rows.iter().all(|r| !r.active),
                    _ => true,
                });
            let marker = if off { "▶ " } else { "  " };
            format!("{marker}{}", line("menu.system.radio_off"))
        }
        SystemOptionId::Locale(id) => model
            .entry(SystemMenuEntryId::Language)
            .and_then(|e| match &e.target {
                SystemMenuTarget::Language(rows) => rows.iter().find(|r| r.id == id),
                _ => None,
            })
            .map(|r| {
                let marker = if r.active {
                    "▶ "
                } else if r.available {
                    "  "
                } else {
                    "× "
                };
                format!("{marker}{}", r.label)
            })
            .unwrap_or_else(|| line("menu.system.missing_locale")),
        // The Developer page or its God Mode submenu, whichever holds the row.
        SystemOptionId::Trigger(index) => trigger_row(model, index).map(|row| {
            match &row.refusal {
                Some(why) => format!("{} — {why}", row.label),
                None => row.label.clone(),
            }
        }).unwrap_or_default(),
        SystemOptionId::Dev(id) => model
            .all_entries()
            .find_map(|e| match &e.target {
                SystemMenuTarget::Developer(rows) => rows.iter().find(|r| r.id == id),
                _ => None,
            })
            .map(|r| format!("{}: {}  < >", r.label, r.value_label))
            .unwrap_or_else(|| id.label().to_string()),
        // the BINDING comes from the row the IR built from the seat's live
        // projection, never from a table this function keeps. A rebind row that
        // printed a remembered control is the exact staleness `SeatBindings`
        // exists to make impossible.
        SystemOptionId::Rebind(action) => model
            .entry(SystemMenuEntryId::Rebind)
            .and_then(|e| match &e.target {
                SystemMenuTarget::Rebind(rows) => rows.iter().find(|row| row.action == action),
                _ => None,
            })
            .map(|row| {
                if row.binding.is_empty() {
                    format!("{}: —", row.label)
                } else {
                    format!("{}: {}", row.label, row.binding)
                }
            })
            .unwrap_or_else(|| line("menu.system.missing_rebind")),
    }
}

/// The description for a non-settings screen option.
fn trigger_row(model: &SystemMenuModel, index: usize) -> Option<&ambition_platformer2d::settings_menu::system::TriggerRow> {
    match &model.entry(SystemMenuEntryId::StartSomething)?.target {
        SystemMenuTarget::Triggers(rows) => rows.get(index),
        _ => None,
    }
}

fn system_option_description(model: &SystemMenuModel, opt: SystemOptionId) -> String {
    match opt {
        SystemOptionId::Radio(_) => line("menu.system.radio_detail"),
        SystemOptionId::RadioOff => line("menu.system.radio_off_detail"),
        SystemOptionId::Locale(id) => {
            if id.is_available() {
                line("menu.system.locale_detail")
            } else {
                line("menu.system.locale_unavailable_detail")
            }
        }
        SystemOptionId::Trigger(index) => trigger_row(model, index)
            .map(|row| row.refusal.as_ref().unwrap_or(&row.line).clone()).unwrap_or_default(),
        SystemOptionId::Dev(id) => id.description().to_string(),
        SystemOptionId::Rebind(_) => line("menu.system.rebind_detail"),
    }
}

/// The row's display label. Top-level entries append `>` (drill) except the
/// immediate Action entry; Back shows `< Back`.
fn system_row_label(model: &SystemMenuModel, row: SystemRow) -> String {
    match row {
        // An action's own words: an attached row (a seat's departure, an
        // activity's) has words that its id does not know.
        SystemRow::Entry(id) => match model.entry(id) {
            Some(SystemMenuEntry { target: SystemMenuTarget::Action(_), label, .. }) => label.clone(),
            _ => format!("{} >", id.label()),
        },
        SystemRow::Back => line("menu.system.back"),
        SystemRow::QualityApply(profile) => host().fill("menu.system.quality_apply", &[("profile", &profile.label())]),
        SystemRow::QualityCancel => line("menu.system.quality_cancel"),
        SystemRow::Setting(id) => match setting_entry(model, id) {
            Some(entry) => match entry.kind {
                SettingsOptionKind::Action => entry.label,
                // The row has a step zone at each side.
                _ if is_value_setting_row(model, id) => format!("{}: {}", entry.label, entry.value_label),
                _ => format!("{}: {}  < >", entry.label, entry.value_label),
            },
            None => "—".to_string(),
        },
        SystemRow::Option(opt) => system_option_label(model, opt),
    }
}

/// The detail-panel description for a row.
fn system_row_description(model: &SystemMenuModel, row: SystemRow) -> String {
    match row {
        SystemRow::Entry(id) => model.entry(id).map_or_else(|| id.description().to_string(), |entry| entry.description.clone()),
        SystemRow::Back => line("menu.system.back_detail"),
        SystemRow::QualityApply(profile) => {
            host().fill("menu.system.quality_apply_detail", &[("profile", &profile.label())])
        }
        SystemRow::QualityCancel => line("menu.system.quality_cancel_detail"),
        SystemRow::Setting(id) => setting_entry(model, id)
            .map(|e| e.description)
            .unwrap_or_default(),
        SystemRow::Option(opt) => system_option_description(model, opt),
    }
}

/// The action a System row dispatches on select.
fn system_row_action(model: &SystemMenuModel, row: SystemRow) -> Option<MenuPageAction> {
    match row {
        SystemRow::Entry(id) => match model.entry(id).map(|e| &e.target) {
            Some(SystemMenuTarget::Action(action)) => Some(MenuPageAction::SystemAction(*action)),
            _ => Some(MenuPageAction::OpenSystemEntry(id)),
        },
        SystemRow::Setting(o) => Some(MenuPageAction::System(o)),
        SystemRow::Option(SystemOptionId::Trigger(index))
            if trigger_row(model, index).is_none_or(|row| row.refusal.is_some()) => None,
        SystemRow::Option(o) => Some(MenuPageAction::SystemOption(o)),
        SystemRow::QualityApply(_) => Some(MenuPageAction::ConfirmVisualQuality),
        SystemRow::QualityCancel => Some(MenuPageAction::CancelVisualQuality),
        SystemRow::Back => Some(MenuPageAction::CloseSystemEntry),
    }
}

// ---- System-face touch layout ------------------------------------------------
//
// The System face uses its OWN layout (distinct from the items grid): bigger
// fonts, taller touch-sized control rects, a CENTERED + ENLARGED option column
// (the description no longer steals the right third), and the focused option's
// description in a BOTTOM panel. This both improves finger/mouse pick targets
// and helps the perspective raycast land on the rows (thin rows read as dead).

/// Where the controller-layout screen draws: under the Back row, above the
/// description panel. The device takes the middle; its labels take the sides.
const SYSTEM_LAYOUT_RECT: MenuRect = MenuRect {
    x: 6.0,
    y: 31.0,
    w: 88.0,
    h: 44.0,
};
/// The share of [`SYSTEM_LAYOUT_RECT`]'s width the device picture may use.
const SYSTEM_LAYOUT_PICTURE_SHARE: f32 = 0.56;
/// The label size on the controller-layout screen.
const SYSTEM_LAYOUT_FONT: f32 = SYSTEM_ROW_FONT * 0.72;

/// The device picture, and each spot's actions in a column beside it, joined
/// to its control by a leader line. A control on the picture's left half is
/// named in the left column, one on its right half in the right column; a
/// column spreads its labels so none overlaps the next. The layout is
/// published at the picture's full size, so a control's place scales by
/// shown size ÷ `size`.
fn draw_layout_page(model: &mut MenuPageModel<MenuPage, MenuPageAction>, page: &LayoutPage) {
    let area = SYSTEM_LAYOUT_RECT;
    let (width, height) = (page.size.0.max(1.0), page.size.1.max(1.0));
    let room = area.w * SYSTEM_LAYOUT_PICTURE_SHARE;
    let scale = (room / width).min(area.h / height);
    let shown = MenuRect {
        x: area.x + (area.w - width * scale) / 2.0,
        y: area.y + (area.h - height * scale) / 2.0,
        w: width * scale,
        h: height * scale,
    };
    model.image(shown, page.image.clone());
    let line = colour(menu_look().heading);
    let gap = SYSTEM_LAYOUT_FONT * 1.5;
    for left in [true, false] {
        let mut spots: Vec<(f32, f32, &str)> = page
            .spots
            .iter()
            .filter(|spot| (spot.center.0 < width / 2.0) == left)
            .map(|spot| {
                (shown.x + spot.center.0 * scale, shown.y + spot.center.1 * scale, spot.label.as_str())
            })
            .collect();
        spots.sort_by(|a, b| a.1.total_cmp(&b.1));
        let ys = spread_labels(spots.iter().map(|spot| spot.1), gap, area.y, area.y + area.h);
        // The column between the picture and the area's edge.
        let (column_x, column_edge) = if left {
            ((area.x + shown.x) / 2.0, shown.x - 0.6)
        } else {
            let right = shown.x + shown.w;
            ((right + area.x + area.w) / 2.0, right + 0.6)
        };
        for ((x, y, label), label_y) in spots.into_iter().zip(ys) {
            model.text(column_x, label_y, SYSTEM_LAYOUT_FONT, label, MenuTextAlign::Center, line);
            // Out from the column along the label's row, then up or down to
            // the control.
            let (from, to) = if left { (column_edge, x) } else { (x, column_edge) };
            model.panel(MenuRect { x: from.min(to), y: label_y - 0.15, w: (to - from).abs(), h: 0.3 }, line, None);
            if (label_y - y).abs() > 0.3 {
                model.panel(MenuRect { x: x - 0.15, y: label_y.min(y), w: 0.3, h: (label_y - y).abs() }, line, None);
            }
        }
    }
}

/// Rows for labels that want to sit at `wanted` (ascending): each as near its
/// own as it can be, `gap` from the next, all between `top` and `bottom`.
fn spread_labels(wanted: impl Iterator<Item = f32>, gap: f32, top: f32, bottom: f32) -> Vec<f32> {
    let mut rows: Vec<f32> = Vec::new();
    for want in wanted {
        let floor = rows.last().map_or(top + gap / 2.0, |last| last + gap);
        rows.push(want.max(floor));
    }
    let mut ceiling = bottom - gap / 2.0;
    for row in rows.iter_mut().rev() {
        *row = row.min(ceiling);
        ceiling = *row - gap;
    }
    rows
}

/// Centered, widened option column. Spans most of the face width (the items
/// page's right-hand detail panel room is reclaimed here since the System
/// description now lives on the bottom).
const SYSTEM_LIST_RECT: MenuRect = MenuRect {
    x: 16.0,
    y: 20.0,
    w: 68.0,
    h: 52.0,
};
/// Bottom description panel for the focused option (replaces the right-side
/// panel the items page uses).
const SYSTEM_DESC_RECT: MenuRect = MenuRect {
    x: 12.0,
    y: 75.0,
    w: 76.0,
    h: 17.0,
};
/// Title font for the System face (larger than the old 3.4).
const SYSTEM_TITLE_SIZE: f32 = 4.2;
/// Row label font (larger than the items grid's ~1.5; touch-readable).
const SYSTEM_ROW_FONT: f32 = 2.3;
/// The most that a row's height can be, on a short menu with few rows.
const SYSTEM_ROW_MAX_H: f32 = 10.5;
/// Description wrap width inside the wider bottom panel.
const SYSTEM_DESC_WRAP_COLS: usize = 60;
/// Long screens — Radio (~26 stations) and Developer (~15 toggles) — otherwise cram every row
/// into the list rect, producing unreadably thin rows. At/under this count the whole list
/// shows; over it, the window follows the cursor (same mechanic as the Bevy-UI pause menu's
/// `RADIO_VISIBLE_ROWS`).
pub const SYSTEM_VISIBLE_ROWS: usize = 6;
/// The System rows a short menu shows (a phone in landscape).
pub const SYSTEM_VISIBLE_ROWS_SHORT: usize = 4;
/// A menu region lower than this (logical px) is a short screen.
const SHORT_MENU_HEIGHT: f32 = 480.0;

/// The largest valid scroll-window START for a list of `total` rows: the last
/// position that still fills the visible window (so the bottom row is reachable
/// without overscrolling past the end). `0` when the list fits.
pub fn system_max_window_start(total: usize, visible: usize) -> usize {
    total.saturating_sub(visible)
}

/// Map a scrollbar's neutral `0..=1` drag fraction onto a System-window START row for a list of
/// `total` rows. `None` when the list fits (no scrolling).
pub fn scroll_fraction_to_window_start(total: usize, fraction: f32, visible: usize) -> Option<usize> {
    if total <= visible {
        return None;
    }
    let max = system_max_window_start(total, visible);
    Some(((fraction.clamp(0.0, 1.0) * max as f32).round() as usize).min(max))
}

/// The cursor-derived scroll-window START (the window that keeps the focused row
/// visible). The default when no explicit scroll override is in effect.
pub fn system_window_start(rows: &[SystemRow], focus: MenuFocus, visible: usize) -> usize {
    let focused = system_focus_index(focus, rows.len());
    if rows.len() <= visible {
        return 0;
    }
    ambition_platformer2d::ui_nav::visible_window_start(focused, rows.len(), visible)
}

/// The EFFECTIVE scroll-window START for the System face (Features C/D).
///
/// When the host holds an explicit scroll override (set by a scrollbar drag or the
/// mouse wheel), that override — clamped into `[0, system_max_window_start]` — wins,
/// so the visible window scrolls INDEPENDENTLY of the keyboard selection. With no
/// override (`None`) it falls back to the cursor-following window
/// ([`system_window_start`]). The face's STRUCTURE (which rows render) depends only
/// on this start, so the republish keys off it: a hover that does not shift the
/// window does NOT rebuild the face (which would drop a `Pointer<Click>`).
pub fn system_effective_window_start(
    rows: &[SystemRow],
    focus: MenuFocus,
    scroll_override: Option<usize>,
    visible: usize,
) -> usize {
    if rows.len() <= visible {
        return 0;
    }
    match scroll_override {
        Some(start) => start.min(system_max_window_start(rows.len(), visible)),
        None => system_window_start(rows, focus, visible),
    }
}

/// The visible window of System rows for an explicit window START + a scroll
/// indicator. When the list fits ([`SYSTEM_VISIBLE_ROWS`]) the whole list shows
/// with no indicator. When it overflows, the `start` (the effective scroll
/// position) selects the visible slice. Returns the windowed `(absolute_index,
/// row)` slice plus an `"n/total"` indicator string (1-based first-visible row).
fn system_visible_window(
    rows: &[SystemRow],
    start: usize,
    visible: usize,
) -> (Vec<(usize, SystemRow)>, Option<String>) {
    let total = rows.len();
    if total <= visible {
        let slice = rows.iter().copied().enumerate().collect();
        return (slice, None);
    }
    let start = start.min(system_max_window_start(total, visible));
    let end = (start + visible).min(total);
    let slice = (start..end).map(|i| (i, rows[i])).collect();
    // 1-based "first-visible/total" indicator (e.g. "8/26") so the scroll position in
    // the full list is legible even though only a window renders.
    let indicator = format!("{}/{}", start + 1, total);
    (slice, Some(indicator))
}

/// The System cube face. When no category is open it shows the CATEGORY list
/// (Video / Audio / Controls / Gameplay + Close Menu), mirroring the Bevy-UI pause
/// menu's settings page stack; drilling INTO a category lists that category's
/// option rows plus a Back row. Rows are drawn from the shared settings IR
/// (`settings_menu_model`), with a touch-friendly layout: large fonts, tall
/// centered rows, and the focused option's description in a bottom panel. The L/R
/// edge buttons (so rotation still works) are kept.
pub fn build_system_page(
    settings: &UserSettings,
    radio: &RadioSnapshot,
    dev: &DevSnapshot,
    focus: MenuFocus,
    // The EFFECTIVE scroll-window start (cursor-derived OR a drag/wheel override —
    // see [`system_effective_window_start`]). Drives which rows render + the thumb.
    window_start: usize,
    open_entry: Option<SystemMenuEntryId>,
) -> MenuPageModel<MenuPage, MenuPageAction> {
    build_system_page_with_quality_prompt(
        &system_menu_model_with_pending_quality(settings, radio, dev, None),
        radio,
        focus,
        window_start,
        open_entry,
        None,
        InventoryLayout::default(),
    )
}

pub fn build_system_page_with_quality_prompt(
    sys_model: &SystemMenuModel,
    radio: &RadioSnapshot,
    focus: MenuFocus,
    // The EFFECTIVE scroll-window start (cursor-derived OR a drag/wheel override —
    // see [`system_effective_window_start`]). Drives which rows render + the thumb.
    window_start: usize,
    open_entry: Option<SystemMenuEntryId>,
    pending_quality: Option<VisualQualityProfile>,
    layout: InventoryLayout,
) -> MenuPageModel<MenuPage, MenuPageAction> {
    let visible = layout.system_rows;
    let mut model = MenuPageModel::new(
        MenuPage::System,
        line("menu.system.title"),
        colour(menu_look().page),
    );
    let rows = system_rows_with_quality_prompt(&sys_model, open_entry, pending_quality);
    let _ = focus;
    // Fix 3/4: long screens (Radio ~26, Developer ~15) become a windowed scroll
    // list — only the visible window of rows is rendered, the window is the
    // effective scroll position, and the title gains an "n/total" scroll indicator.
    // Short screens show every row with no indicator (unchanged).
    let (window, indicator) = system_visible_window(&rows, window_start, visible);

    let title = match open_entry {
        None => line("menu.system.title"),
        Some(id) => host().fill("menu.system.screen_title", &[("screen", &id.label().to_uppercase())]),
    };
    let title = match indicator {
        Some(ind) => format!("{title}  {ind}"),
        None => title,
    };
    model.text(
        50.0,
        12.0,
        SYSTEM_TITLE_SIZE,
        &title,
        MenuTextAlign::Center,
        colour(menu_look().heading),
    );
    // The Radio screen names what is heard, which a boss or encounter cue can
    // make other than the station marked ▶.
    if open_entry == Some(SystemMenuEntryId::Radio) {
        model.text(
            50.0,
            16.6,
            SYSTEM_ROW_FONT * 0.8,
            &now_playing_line(radio),
            MenuTextAlign::Center,
            colour(menu_look().body),
        );
    }

    if let Some(SystemMenuTarget::Layout(page)) = open_entry
        .filter(|id| *id == SystemMenuEntryId::Layout)
        .and_then(|id| sys_model.entry(id))
        .map(|entry| &entry.target)
    {
        draw_layout_page(&mut model, page);
    }

    // Lay the VISIBLE rows as one centered vertical column. The pitch comes from
    // the rows that the list has room for, not from the rows of this screen, so a
    // row has one height on each screen and a short list sits at the top. `slot` is the row's
    // position WITHIN the window; `abs_idx` is its absolute index into the full row
    // list — the latter drives selection highlight + the dispatched action, so the
    // keyboard cursor (which navigates the full list) and the windowed render agree.
    let step = SYSTEM_LIST_RECT.h / visible.max(1) as f32;
    let row_h = (step * 0.82).min(SYSTEM_ROW_MAX_H);
    for (slot, (abs_idx, row)) in window.iter().enumerate() {
        let y = SYSTEM_LIST_RECT.y + slot as f32 * step;
        model.control(
            MenuRect {
                x: SYSTEM_LIST_RECT.x,
                y,
                w: SYSTEM_LIST_RECT.w,
                h: row_h,
            },
            MenuControlKind::OptionToggle,
            system_row_label(&sys_model, *row),
            // No per-row detail hint: the focused option's description now lives
            // in the dedicated BOTTOM panel, so the tall rows stay uncluttered.
            None,
            // `selected: false` — the row highlight is applied IN PLACE from the
            // live cursor (`kaleidoscope_sync_focus_visuals`), so hovering a row
            // does not rebuild the face. `abs_idx` is unused for highlight now but
            // still anchors the row's action to its absolute list index.
            {
                let _ = abs_idx;
                false
            },
            false,
            system_row_action(&sys_model, *row),
        );

        // Fix 2: a value-style row (Slider/Cycle) gets two flanking pickable click
        // zones so TOUCH/MOUSE users can step both ways (the keyboard already does
        // via LEFT/RIGHT). The ◀ zone dispatches a -1 step, the ▶ zone a +1 step,
        // through the same `apply_settings_option(option, dir, …)` IR path. They sit
        // INSIDE the row's left/right edges (so they overlay the row, not the
        // neighbours); spawned AFTER the row, they win the perspective pick over it.
        if let SystemRow::Setting(option) = *row {
            if is_value_setting_row(&sys_model, option) {
                let zone_w = (SYSTEM_LIST_RECT.w * 0.16).min(11.0);
                model.control(
                    MenuRect {
                        x: SYSTEM_LIST_RECT.x,
                        y,
                        w: zone_w,
                        h: row_h,
                    },
                    MenuControlKind::OptionChoice,
                    "\u{25C0}", // ◀
                    None,
                    false,
                    false,
                    Some(MenuPageAction::SystemStep(option, -1)),
                );
                model.control(
                    MenuRect {
                        x: SYSTEM_LIST_RECT.x + SYSTEM_LIST_RECT.w - zone_w,
                        y,
                        w: zone_w,
                        h: row_h,
                    },
                    MenuControlKind::OptionChoice,
                    "\u{25B6}", // ▶
                    None,
                    false,
                    false,
                    Some(MenuPageAction::SystemStep(option, 1)),
                );
            }
        }
    }

    // Feature C: a draggable scrollbar appears only when the list overflows the
    // visible window. The full-height track is one `Scrollbar` control (draggable
    // via the lib's pointer-drag observers → `MenuScrollDragged`); a thumb panel on
    // top reflects the current scroll fraction + window size. The host applies the
    // emitted drag fraction to the scroll position (`KaleidoscopeScroll`).
    let total = rows.len();
    if total > visible {
        add_system_scrollbar(&mut model, window_start, total, visible);
    }

    add_system_detail_panel(&mut model, layout.short());
    add_edge_buttons(&mut model, MenuPage::System);
    model
}

/// Vertical scrollbar track rect for the System list (right of [`SYSTEM_LIST_RECT`]).
const SYSTEM_SCROLLBAR_RECT: MenuRect = MenuRect {
    x: 86.0,
    y: 20.0,
    w: 3.0,
    h: 52.0,
};

/// Feature C / Fix 1: author the System face's draggable scrollbar. Emitted as ONE
/// `MenuPageModel::scrollbar` node: the lib draws a DIM full-height track with a
/// BRIGHT thumb child sized to the visible fraction and positioned by the current
/// `window_start`. The thumb both shows the scroll position and is the visible grab
/// target; the lib's pointer-drag observers turn a drag on the track into the neutral
/// `MenuScrollDragged` fraction. The host computes the thumb geometry (it knows
/// visible-count / total / window-start); the lib owns the track+thumb visuals.
fn add_system_scrollbar(
    model: &mut MenuPageModel<MenuPage, MenuPageAction>,
    window_start: usize,
    total: usize,
    visible: usize,
) {
    let (thumb_start, thumb_size) = system_scrollbar_thumb(window_start, total, visible);
    model.scrollbar(SYSTEM_SCROLLBAR_RECT, thumb_start, thumb_size);
}

/// Fix 1: the System scrollbar thumb geometry as track fractions `0..=1`.
/// `size` = visible rows / total rows (how much of the list is on screen); `start` =
/// scroll position as a fraction of the remaining window travel (0 = top window, 1 =
/// bottom window). Pure so it is headlessly unit-testable.
pub fn system_scrollbar_thumb(window_start: usize, total: usize, visible: usize) -> (f32, f32) {
    let size = (visible as f32 / total as f32).clamp(0.0, 1.0);
    let max_start = system_max_window_start(total, visible).max(1) as f32;
    let start = (window_start as f32 / max_start).clamp(0.0, 1.0);
    (start, size)
}

/// The Radio screen's "now playing" line.
fn now_playing_line(radio: &RadioSnapshot) -> String {
    match &radio.now_playing {
        Some(name) => host().fill("menu.system.now_playing", &[("name", name)]),
        None => line("menu.system.now_playing_nothing"),
    }
}

/// The System face's BOTTOM detail panel: the focused option's label (its current state) plus a
/// wrapped description. A wide, short panel along the bottom (the items page keeps its
/// right-side panel; the System face moves it down so the option column can be centered +
/// enlarged). The System face's BOTTOM detail panel.
fn add_system_detail_panel(model: &mut MenuPageModel<MenuPage, MenuPageAction>, short: bool) {
    // On a short screen the face is small, so its words are larger.
    let scale = if short { 1.35 } else { 1.0 };
    model.panel(
        SYSTEM_DESC_RECT,
        colour(menu_look().panel),
        None,
    );
    let cx = SYSTEM_DESC_RECT.x + SYSTEM_DESC_RECT.w * 0.5;
    // Header: the focused row's label (filled in place).
    model.dynamic_text(
        SYSTEM_DETAIL_LABEL_SLOT,
        cx,
        SYSTEM_DESC_RECT.y + 4.0,
        2.4 * scale,
        MenuTextAlign::Center,
        colour(menu_look().heading),
    );
    for line_idx in 0..SYSTEM_DETAIL_BODY_LINES {
        model.dynamic_text(
            SYSTEM_DETAIL_BODY_SLOT0 + line_idx,
            cx,
            SYSTEM_DESC_RECT.y + 8.5 + line_idx as f32 * 3.0 * scale,
            SYSTEM_ROW_FONT * 0.78 * scale,
            MenuTextAlign::Center,
            colour(menu_look().body),
        );
    }
}

/// The System bottom-panel text keyed by dynamic-text slot, for the focused row.
pub fn system_detail_slot_text(
    sys_model: &SystemMenuModel,
    rows: &[SystemRow],
    focused: usize,
) -> Vec<(u32, String)> {
    let (label, description) = rows
        .get(focused)
        .map(|row| {
            (
                system_row_label(sys_model, *row),
                system_row_description(sys_model, *row),
            )
        })
        .unwrap_or_else(|| (line("menu.system.missing_label"), line("menu.system.missing_detail")));
    let mut out = vec![(SYSTEM_DETAIL_LABEL_SLOT, label)];
    let mut lines = wrap_text(&description, SYSTEM_DESC_WRAP_COLS);
    lines.truncate(SYSTEM_DETAIL_BODY_LINES as usize);
    for i in 0..SYSTEM_DETAIL_BODY_LINES {
        let slot = SYSTEM_DETAIL_BODY_SLOT0 + i;
        let text = lines.get(i as usize).cloned().unwrap_or_default();
        out.push((slot, text));
    }
    out
}

/// Page zero shows possessions. Subsequent pages show the most recent speech first.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct QuestScroll(pub usize);

pub struct AddressSheet<'a> {
    pub catalog: &'a ambition_platformer2d::world::rooms::GateNetworkCatalog,
    pub path: String,
    pub size: u32,
}

impl QuestScroll {
    pub fn navigate(
        &mut self,
        menu: &ambition_platformer2d::input::MenuControlFrame,
        history: Option<&ambition_platformer2d::dialog::RecentDialogue>,
        owner: ambition_platformer2d::input::ParticipantId,
    ) -> bool {
        let forward = menu.down || menu.scroll_y < 0.0;
        let back = menu.up || menu.scroll_y > 0.0;
        if !forward && !back {
            return false;
        }
        let previous = self.0;
        if forward {
            self.0 = (self.0 + 1).min(history.map_or(0, |log| log.lines(owner).count()));
        } else {
            self.0 = self.0.saturating_sub(1);
        }
        previous != self.0
    }

    pub fn page(
        self,
        owned: &Inventory<'_>,
        items: &ItemCatalog,
        history: Option<&ambition_platformer2d::dialog::RecentDialogue>,
        sheet: Option<AddressSheet<'_>>,
        owner: ambition_platformer2d::input::ParticipantId,
        leads: &[(String, String)],
    ) -> MenuPageModel<MenuPage, MenuPageAction> {
        let count = history.map_or(0, |log| log.lines(owner).count());
        let offset = self.0.min(count);
        if offset == 0 {
            let mut page = build_quest_page(owned, items, leads);
            if count > 0 {
                page.text(
                    50.0,
                    88.0,
                    1.8,
                    line("menu.quest.read"),
                    MenuTextAlign::Center,
                    colour(menu_look().heading),
                );
            }
            return page;
        }
        let mut page = MenuPageModel::new(
            MenuPage::Quest,
            line("menu.quest.recent"),
            colour(menu_look().page),
        );
        page.text(
            50.0,
            19.0,
            3.1,
            line("menu.quest.recent"),
            MenuTextAlign::Center,
            colour(menu_look().heading),
        );
        let mut y = 29.0;
        for speech in history
            .into_iter()
            .flat_map(|log| log.lines(owner))
            .skip(offset - 1)
        {
            let lines = wrap_text(speech, QUEST_WRAP_COLS);
            let addresses = sheet.iter().flat_map(|sheet|
                ambition_content::gate_terminal::quoted_addresses(speech, sheet.catalog)
            ).collect::<Vec<_>>();
            if y > 29.0 && y + lines.len() as f32 * 3.5 + addresses.len() as f32 * 6.0 > 82.0 {
                break;
            }
            for text in lines {
                page.text(
                    50.0,
                    y,
                    1.85,
                    text,
                    MenuTextAlign::Center,
                    colour(menu_look().body),
                );
                y += 3.5;
            }
            if let Some(sheet) = &sheet {
                for ring in addresses {
                    let width = 4.0;
                    let left = 50.0 - width * ring.address.len() as f32 / 2.0;
                    for (index, &key) in ring.address.iter().enumerate() {
                        page.nodes.push(ambition_platformer2d::menu::MenuNode::Image {
                            rect: MenuRect::new(left + width * index as f32, y, width, 5.5),
                            image: sheet.path.clone().into(),
                            part: Some(ambition_platformer2d::menu::MenuImagePart::column(key.into(), sheet.catalog.symbols() as u32, sheet.size)),
                            layer: None,
                        });
                    }
                    y += 6.0;
                }
            }
            y += 2.0;
        }
        page.text(
            50.0,
            88.0,
            1.8,
            format!("{}   {offset} / {count}", line("menu.quest.scroll")),
            MenuTextAlign::Center,
            colour(menu_look().heading),
        );
        add_edge_buttons(&mut page, MenuPage::Quest);
        page
    }
}

/// The QUEST face: what to do next, in the words of who said it, then the things the player carries that are not equipment
/// ([`is_equipment`]), each with its description. These are the key items
/// (the field survey, the spare battery). The page has no
/// cursor stops of its own: only its edge buttons.
pub fn build_quest_page(owned: &Inventory<'_>, items: &ItemCatalog, leads: &[(String, String)]) -> MenuPageModel<MenuPage, MenuPageAction> {
    let title = line("menu.quest.title");
    let mut model = MenuPageModel::new(MenuPage::Quest, title.as_str(), colour(menu_look().page));
    model.text(50.0, 20.0, 4.0, title, MenuTextAlign::Center, colour(menu_look().heading));
    let mut top = 30.0;
    for (name, says) in leads.iter().take(QUEST_LEADS) {
        model.text(50.0, top, 1.8, name.as_str(), MenuTextAlign::Center, colour(menu_look().heading));
        top += 3.2;
        for text in wrap_text(&format!("\u{201c}{says}\u{201d}"), QUEST_WRAP_COLS) {
            model.text(50.0, top, 1.9, text, MenuTextAlign::Center, colour(menu_look().body));
            top += 2.8;
        }
        top += 2.4;
    }
    model.text(50.0, top, 2.6, line("menu.quest.carried"), MenuTextAlign::Center, colour(menu_look().heading));
    let carried: Vec<Item> =
        items.items().filter(|&item| owned.has(item) && items.is_real(item) && !is_equipment(items, item)).collect();
    if carried.is_empty() {
        model.text(
            50.0,
            top + 8.0,
            1.7,
            line("menu.quest.carried_none"),
            MenuTextAlign::Center,
            colour(menu_look().placeholder_body),
        );
    }
    let layout = QuestRows::fit(carried.len(), QUEST_FOOT - (top + 7.0));
    for (index, &item) in carried.iter().enumerate() {
        let (x, row) = layout.place(index);
        let y = top + 7.0 + row as f32 * layout.pitch;
        let name = items.display_name(item).unwrap_or(crate::menu::effects::UNNAMED_SLOT);
        let name = match owned.count(item) {
            1 => name.to_string(),
            count => format!("{name} x{count}"),
        };
        model.text(x, y, 2.2, name, MenuTextAlign::Center, colour(menu_look().heading));
        let mut description = wrap_text(items.description(item).unwrap_or(""), QUEST_WRAP_COLS);
        description.truncate(layout.lines);
        for (i, text) in description.into_iter().enumerate() {
            model.text(50.0, y + 3.6 + i as f32 * 2.6, 1.55, text, MenuTextAlign::Center, colour(menu_look().body));
        }
    }
    add_edge_buttons(&mut model, MenuPage::Quest);
    model
}

/// The QUEST page's layout: the distance between two carried items, and how
/// a description wraps.
const QUEST_ROW_PITCH: f32 = 11.0;
/// Where the carried list ends: above the page's hint line.
const QUEST_FOOT: f32 = 86.0;
/// The least distance between two items that show a name only.
const QUEST_NAME_PITCH: f32 = 3.2;

/// How the carried items share the space the page has for them. A list that
/// does not fit gives up description lines first, then stands in two columns.
struct QuestRows {
    pitch: f32,
    /// Description lines under each name.
    lines: usize,
    columns: usize,
}

impl QuestRows {
    fn fit(items: usize, height: f32) -> Self {
        let pitch_of = |rows: usize| height / rows.max(1) as f32;
        // The height of a name with 2 description lines, with 1, and alone.
        for (lines, needs) in [(QUEST_DESCRIPTION_LINES, 8.4), (1, 5.8), (0, QUEST_NAME_PITCH)] {
            if pitch_of(items) >= needs {
                return Self { pitch: pitch_of(items).min(QUEST_ROW_PITCH), lines, columns: 1 };
            }
        }
        Self { pitch: pitch_of(items.div_ceil(2)).min(QUEST_NAME_PITCH), lines: 0, columns: 2 }
    }

    /// The middle of item `index`, and its row.
    fn place(&self, index: usize) -> (f32, usize) {
        match self.columns {
            1 => (50.0, index),
            _ => ([32.0, 68.0][index % 2], index / 2),
        }
    }
}

/// The most leads the page shows.
const QUEST_LEADS: usize = 2;
const QUEST_WRAP_COLS: usize = 52;
const QUEST_DESCRIPTION_LINES: usize = 2;

/// Greedy word-wrap to `width` columns, hyphenating words longer than the column.
/// Ported from the demo's `wrap_text` so wrapping matches exactly.
fn wrap_text(text: &str, width: usize) -> Vec<String> {
    let width = width.max(4);
    let mut out = Vec::new();
    for paragraph in text.split('\n') {
        if paragraph.trim().is_empty() {
            out.push(String::new());
            continue;
        }
        let mut line = String::new();
        for raw_word in paragraph.split_whitespace() {
            for word in split_long_word(raw_word, width) {
                let needs_space = !line.is_empty();
                let next_len =
                    line.chars().count() + word.chars().count() + usize::from(needs_space);
                if next_len > width && !line.is_empty() {
                    out.push(std::mem::take(&mut line));
                }
                if !line.is_empty() {
                    line.push(' ');
                }
                line.push_str(&word);
            }
        }
        out.push(line);
    }
    out
}

fn split_long_word(word: &str, width: usize) -> Vec<String> {
    if word.chars().count() <= width {
        return vec![word.to_string()];
    }
    let mut out = Vec::new();
    let mut current = String::new();
    let chunk_width = width.saturating_sub(1).max(3);
    for ch in word.chars() {
        if current.chars().count() >= chunk_width {
            current.push('-');
            out.push(std::mem::take(&mut current));
        }
        current.push(ch);
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}

#[cfg(test)]
mod tests;
