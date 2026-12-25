//! Smash character-select presentation and cursor interaction.
//!
//! [`layout`] owns screen geometry, [`cursor`] performs rectangle hit-testing,
//! and [`crate::select::SmashSelect`] owns selection state without pixel
//! knowledge. This module connects the three so rendered and clickable geometry
//! share one layout calculation. Character portraits resolve through the
//! catalog's existing portrait reference.

pub mod cursor;
pub mod layout;
mod stage_picture;

use ambition_platformer2d::character::{
    portrait_for_declared_character, CharacterCatalog, PortraitSheetRegistry,
    PreparedCharacterRegistry,
};
use bevy::input::touch::Touches;
use bevy::prelude::*;
use ambition_platformer2d::sprite_sheet::character::CharacterColorShift;

use crate::select::{
    SlotOccupant, SlotPick, SmashRoster, SmashSelect, SmashSkins, MAX_SELECT_SOURCES, MAX_SMASH_SEATS,
};
use cursor::{CursorTarget, HitRect, SelectCursors};
use layout::SelectLayout;

/// The screen's UI root. Its own marker, so teardown despawns only this
/// screen's nodes.
#[derive(Component)]
pub struct SmashSelectUiRoot;

/// Everything the cursor can act on through the static layout.
///
/// Tokens are deliberately not variants here: their rectangles come from
/// selection state (or from a carrier's hand), while these targets are pure
/// layout. `drive_the_cursor` arbitrates token hits before the portrait beneath
/// them.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectTarget {
    /// A portrait in the grid. Indexes [`SmashRoster`].
    Portrait(usize),
    /// The button that cycles one card between controller / CPU / absent.
    RoleButton(usize),
    /// The fighter on a card: clicking it shows the fighter's next skin.
    CardPortrait(usize),
    /// The stage cycle beside START — a match decision, not a per-seat one.
    Stage,
    /// The stocks cycle, left of the stage: also a match decision.
    Stocks,
    /// The match clock's cycle, left of the stocks.
    Clock,
    /// A card's handicap cycle, right of its fighter: a per-seat decision.
    CardHandicap(usize),
    /// A CPU card's level cycle, left of its fighter.
    CardCpuLevel(usize),
    /// A card's team cycle, right of its role: a per-seat decision.
    CardTeam(usize),
    /// The team attack switch, left of the clock: a match decision.
    TeamAttack,
    /// The switch of the stage's hazards, left of team attack.
    Hazards,
    /// Begin the match.
    Start,
    /// Leave the lobby — see [`LeaveRequested`].
    Back,
    /// Turn the grid back a page. Only present when the roster needs more than
    /// one — see [`SelectLayout::pages`].
    PagePrev,
    /// Turn the grid on a page.
    PageNext,
}

/// Which rectangle in the layout a node wears.
///
/// One component and one placing system, so no widget is missed on resize.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchored {
    Title,
    Prompt,
    Portrait(usize),
    Card(usize),
    RoleButton(usize),
    /// The stage cycle beside START — a match decision, not a per-seat one.
    Stage,
    /// The stocks cycle, left of the stage.
    Stocks,
    /// The match clock's cycle, left of the stocks.
    Clock,
    CardPortrait(usize),
    /// A card's handicap cycle, right of its fighter.
    CardHandicap(usize),
    /// A CPU card's level cycle, left of its fighter.
    CardCpuLevel(usize),
    /// A card's team cycle, right of its role. Drawn only on a card wide
    /// enough for it.
    CardTeam(usize),
    /// The team attack switch, left of the clock, where there is room.
    TeamAttack,
    /// The hazards switch, left of team attack, where there is room.
    Hazards,
    Start,
    Back,
    /// A page arrow, where the layout puts its hit target (`next` or not).
    /// Drawn only while the roster takes more than one page.
    Page { next: bool },
}

/// The "page / pages" count on the next-page arrow.
#[derive(Component, Clone, Copy)]
pub struct PageCountLabel;

/// A slot's token. Its resting position is derived from the slot's selection;
/// while carried, it follows the carrier's hand.
#[derive(Component, Clone, Copy)]
pub struct SlotToken(pub usize);

/// One seat's cursor node, by seat.
#[derive(Component)]
pub struct CursorNode(pub usize);

/// The frame around one portrait, tinted by who is on it.
#[derive(Component, Clone, Copy)]
pub struct PortraitCell(pub usize);

/// The name on one portrait, and its length in letters: its size follows the
/// cell and the length.
#[derive(Component, Clone, Copy)]
pub struct PortraitName(pub usize);

/// One slot card's outer frame.
#[derive(Component, Clone, Copy)]
pub struct SlotCardFrame(pub usize);

/// The text inside a card's role button.
#[derive(Component, Clone, Copy)]
pub struct RoleButtonLabel(pub usize);

/// The stage button's text, so a sync system can find it.
#[derive(Component)]
pub struct StageButtonLabel;

/// What the stage button reads. A stage has its picture beside its name;
/// Random has none, so its word is prefixed to read as a control, not only a
/// state.
pub fn stage_button_text(selected_pack: &ambition_platformer2d::content::PreparedContentPack, choice: crate::SmashStageOffer) -> String {
    let label = choice.label(selected_pack);
    match choice {
        crate::SmashStageOffer::Stage(_) => label,
        crate::SmashStageOffer::Random => crate::text::smash_text_in(selected_pack).fill("select.stage", &[("stage", &label)]),
    }
}

/// The stocks button's own label marker.
#[derive(Component, Clone, Copy)]
pub struct StocksButtonLabel;

/// What the stocks button reads. Prefixed like the stage button's.
pub fn stocks_button_text(selected_pack: &ambition_platformer2d::content::PreparedContentPack, choice: crate::SmashStockChoice) -> String {
    crate::text::smash_text_in(selected_pack).fill("select.stocks", &[("stocks", &choice.label())])
}

/// The clock button's own label marker.
#[derive(Component, Clone, Copy)]
pub struct ClockButtonLabel;

/// What the clock button reads. Prefixed like the stage button's.
pub fn clock_button_text(selected_pack: &ambition_platformer2d::content::PreparedContentPack, choice: crate::SmashClockChoice) -> String {
    crate::text::smash_text_in(selected_pack).fill("select.clock", &[("clock", &choice.label())])
}

/// The team attack button's own label marker.
#[derive(Component, Clone, Copy)]
pub struct TeamAttackButtonLabel;

/// What the team attack button reads.
pub fn team_attack_button_text(selected_pack: &ambition_platformer2d::content::PreparedContentPack, on: bool) -> String {
    crate::text::line(selected_pack, if on { "select.team_attack_on" } else { "select.team_attack_off" })
}

/// The hazards button's own label marker.
#[derive(Component, Clone, Copy)]
pub struct HazardsButtonLabel;

/// What the hazards button reads.
pub fn hazards_button_text(selected_pack: &ambition_platformer2d::content::PreparedContentPack, on: bool) -> String {
    crate::text::line(selected_pack, if on { "select.hazards_on" } else { "select.hazards_off" })
}

/// A card's handicap button (the node, for its visibility).
#[derive(Component, Clone, Copy)]
pub struct HandicapButton(pub usize);

/// A card's handicap button's label.
#[derive(Component, Clone, Copy)]
pub struct HandicapButtonLabel(pub usize);

/// What a card's handicap button reads.
pub fn handicap_button_text(selected_pack: &ambition_platformer2d::content::PreparedContentPack, percent: u32) -> String {
    crate::text::smash_text_in(selected_pack).fill("select.handicap", &[("percent", &percent)])
}

/// A CPU card's level button (the node, for its visibility).
#[derive(Component, Clone, Copy)]
pub struct CpuLevelButton(pub usize);

/// A CPU card's level button's label.
#[derive(Component, Clone, Copy)]
pub struct CpuLevelButtonLabel(pub usize);

/// What a CPU card's level button reads.
pub fn cpu_level_button_text(selected_pack: &ambition_platformer2d::content::PreparedContentPack, level: u8) -> String {
    crate::text::smash_text_in(selected_pack).fill("select.cpu_level", &[("level", &level)])
}

/// A card's team button (the node, for its visibility and its rim).
#[derive(Component, Clone, Copy)]
pub struct TeamButton(pub usize);

/// A card's team button's label.
#[derive(Component, Clone, Copy)]
pub struct TeamButtonLabel(pub usize);

/// The team a card is on, if any.
fn team_of(selected_pack: &ambition_platformer2d::content::PreparedContentPack, team: u8) -> Option<&crate::rules::TeamChoice> {
    crate::rules::smash_rules_in(selected_pack).teams.get(usize::from(team).checked_sub(1)?)
}

/// What a card's team button reads.
pub fn team_button_text(selected_pack: &ambition_platformer2d::content::PreparedContentPack, team: u8) -> String {
    team_of(selected_pack, team).map_or_else(|| crate::text::line(selected_pack, "select.solo"), |team| team.label.clone())
}

/// The chosen fighter's portrait on a card.
#[derive(Component, Clone, Copy)]
pub struct CardPortrait(pub usize);

/// The look a card's portrait was last resolved for. The card resolves its
/// picture again only when the look changes or the art it came from does, so
/// an idle card asks the asset server for nothing.
#[derive(Component, Clone, Debug, Default, PartialEq, Eq)]
pub struct ShownPortrait(Option<PortraitLook>);

#[derive(Clone, Debug, PartialEq, Eq)]
enum PortraitLook {
    /// A fighter, or the skin it wears, by id.
    Fighter(String),
    Random,
}

/// The chosen fighter's name on a card.
#[derive(Component, Clone, Copy)]
pub struct CardName(pub usize);

/// The initials drawn under a portrait, shown only when the art never arrives.
///
/// It carries the handle, not a boolean: the path resolves by convention and
/// the load can fail later or never finish, so it asks the asset server each
/// frame.
#[derive(Component)]
pub struct PortraitMonogram(pub Option<Handle<Image>>);

/// The line that says what the screen is waiting for.
#[derive(Component)]
pub struct SelectPrompt;

/// The start button's frame, which dims until the match can start.
#[derive(Component)]
pub struct StartButton;

/// Somebody clicked START.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct StartRequested(pub bool);

/// The BACK button's frame. It never dims: leaving is always allowed.
#[derive(Component)]
pub struct BackButton;

/// Somebody asked to leave the lobby.
///
/// A request, like [`StartRequested`]: this module does not write
/// `ShellCommand`, so `leave_the_select_screen_when_asked` stays the one place
/// that decides where BACK goes.
///
/// Tap-B belongs to the select state machine (it recalls the owner's token);
/// leaving is an explicit Back control or a held-B gesture.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct LeaveRequested(pub bool);

/// The select screen's colours, as Smash's rules file states them
/// (`select_look` in `smash_rules.ron`). An edit is shown at the next start.
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SelectLook {
    /// Slot colours (sRGB), in the order a couch fills up. Far apart in hue,
    /// so a token and its card match at a glance.
    pub slots: [[f32; 3]; MAX_SMASH_SEATS],
    /// The hand of the one local input source more than there are slots
    /// (`MAX_SELECT_SOURCES`).
    pub extra_hand: [f32; 3],
    pub ink: [f32; 3],
    pub dim_ink: [f32; 3],
    pub panel: [f32; 3],
    pub panel_edge: [f32; 3],
    pub backdrop: [f32; 3],
    /// The fill of the stage, stocks and Back buttons.
    pub button: [f32; 3],
    /// The colours behind the faces of the grid, in turn. Seven, so that no
    /// face has its colour beside it, or over it, in a grid of ten columns.
    pub plates: [[f32; 3]; 7],
    /// The letters of a portrait that has no art.
    pub monogram_ink: [f32; 3],
    /// A platform that travels, and a hazard, in the stage button's picture.
    pub stage_moving: [f32; 3],
    pub stage_hazard: [f32; 3],
    /// The rim of a slot's token: red, green, blue and alpha.
    pub token_rim: [f32; 4],
}

fn srgb([r, g, b]: [f32; 3]) -> Color {
    Color::srgb(r, g, b)
}

impl SelectLook {
    fn slot(&self, slot: usize) -> Color {
        srgb(self.slots[slot])
    }
    fn ink(&self) -> Color {
        srgb(self.ink)
    }
    fn dim_ink(&self) -> Color {
        srgb(self.dim_ink)
    }
    fn panel(&self) -> Color {
        srgb(self.panel)
    }
    fn panel_edge(&self) -> Color {
        srgb(self.panel_edge)
    }
    fn backdrop(&self) -> Color {
        srgb(self.backdrop)
    }
    fn button(&self) -> Color {
        srgb(self.button)
    }
    fn token_rim(&self) -> Color {
        let [r, g, b, a] = self.token_rim;
        Color::srgba(r, g, b, a)
    }

    /// Each colour that is not a colour, named by its field.
    pub fn problems(&self) -> Vec<String> {
        let mut named: Vec<(String, [f32; 3])> =
            self.slots.iter().enumerate().map(|(index, slot)| (format!("slots[{index}]"), *slot)).collect();
        for (field, colour) in [
            ("extra_hand", self.extra_hand),
            ("ink", self.ink),
            ("dim_ink", self.dim_ink),
            ("panel", self.panel),
            ("panel_edge", self.panel_edge),
            ("backdrop", self.backdrop),
            ("button", self.button),
            ("monogram_ink", self.monogram_ink),
            ("stage_moving", self.stage_moving),
            ("stage_hazard", self.stage_hazard),
        ] {
            named.push((field.to_string(), colour));
        }
        named.extend(self.plates.iter().enumerate().map(|(index, plate)| (format!("plates[{index}]"), *plate)));
        let mut problems: Vec<String> = named
            .into_iter()
            .filter(|(_, colour)| colour.iter().any(|channel| !(0.0..=1.0).contains(channel)))
            .map(|(field, colour)| format!("`{field}` is {colour:?}; each channel is from 0 to 1"))
            .collect();
        if self.token_rim.iter().any(|channel| !(0.0..=1.0).contains(channel)) {
            problems.push(format!("`token_rim` is {:?}; each channel is from 0 to 1", self.token_rim));
        }
        problems
    }
}

/// The look Smash's rules file states.
pub fn select_look(selected_pack: &ambition_platformer2d::content::PreparedContentPack) -> SelectLook {
    crate::rules::smash_rules_in(selected_pack).select_look
}

/// The colour of a seat's hand. A hand is a local input source, and there
/// is one more of them than slots (`MAX_SELECT_SOURCES`).
fn hand_color(selected_pack: &ambition_platformer2d::content::PreparedContentPack, seat: usize) -> Color {
    let look = select_look(selected_pack);
    look.slots.get(seat).copied().map_or(srgb(look.extra_hand), srgb)
}

/// What a slot's role button says: the full statement of what that card is.
///
/// It names the device, not the slot index. `devices`/`policy` are optional
/// because fixtures and the walkthrough binary render it without an input
/// world; then it falls back to the index.
pub fn role_button_text(selected_pack: &ambition_platformer2d::content::PreparedContentPack, occupant: SlotOccupant,
    naming: Option<(
        &ambition_platformer2d::input::LocalDeviceOrder,
        ambition_platformer2d::input::sources::InputAssignmentPolicy,
    )>,
) -> String {
    match occupant {
        SlotOccupant::Absent => crate::text::line(selected_pack, "select.not_playing"),
        SlotOccupant::Controller { device } => match naming {
            Some((devices, policy)) => crate::select::source_name_under(selected_pack, device, devices, policy),
            None => crate::text::smash_text_in(selected_pack).fill("select.controller", &[("number", &(device + 1))]),
        },
        SlotOccupant::Cpu => crate::text::line(selected_pack, "select.cpu"),
    }
}

/// The fighter one card has chosen, in words.
pub fn card_name_text(selected_pack: &ambition_platformer2d::content::PreparedContentPack, catalog: Option<&CharacterCatalog>,
    fighters: &SmashRoster,
    pick: Option<SlotPick>,
    // The look the card's fighter wears, when it is a skin.
    skin: Option<&str>,
) -> String {
    match pick {
        // "RANDOM", not a fighter's name: the draw has not happened. A slot on
        // random is decided, so `ready()` counts it.
        Some(SlotPick::Random) => crate::text::line(selected_pack, "select.random"),
        Some(SlotPick::Fighter(index)) => match (fighters.get(index), skin) {
            // A skin's row names itself ("Goblin (Raider)").
            (Some(_), Some(skin)) => display_name(catalog, skin),
            (Some(id), None) => display_name(catalog, id),
            (None, _) => "— no fighter —".to_string(),
        },
        None => "— no fighter —".to_string(),
    }
}

/// The random pick's face, for the grid cell and for the card of a slot that
/// took it. One accessor, so the two cannot disagree.
fn random_face(art: &ScreenArt<'_>) -> Option<Handle<Image>> {
    Some(ambition_platformer2d::sprite_sheet::game_assets::load_sheet_image(
        Some(&art.content),
        art.asset_server.as_deref()?,
        "portrait",
        crate::RANDOM_FIGHTER_ASSET.to_string(),
    ))
}

/// Which grid cell a pick occupies. The random square is a cell like any other,
/// so a token can rest on it and it can light up when somebody takes it.
fn cell_of(pick: SlotPick, fighters: &SmashRoster) -> usize {
    match pick {
        SlotPick::Fighter(index) => index,
        SlotPick::Random => fighters.random_cell(),
    }
}

fn display_name(catalog: Option<&CharacterCatalog>, id: &str) -> String {
    catalog
        .and_then(|catalog| catalog.get(id))
        .map(|entry| entry.display_name.clone())
        // Not a panic and not an empty string: a catalog miss shows on screen.
        .unwrap_or_else(|| id.to_string())
}

/// Initials, for a cell whose art did not arrive (as the dialogue box does
/// for speakers with no portrait).
fn monogram(label: &str) -> String {
    let mut words = label
        .split(|ch: char| !ch.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .filter_map(|word| word.chars().next())
        .map(|ch| ch.to_uppercase().collect::<String>());
    let first = words.next().unwrap_or_else(|| "?".to_string());
    match words.next() {
        Some(second) => format!("{first}{second}"),
        None => first,
    }
}

/// The read-only art context needed to present a character.
///
/// This is a coherent `SystemParam`, not parameter packing: portrait resolution
/// is defined by the catalog, prepared declarations, loaded sheets/assets and
/// menu font together. Spawn and projection systems consume the same context so
/// they cannot grow separate portrait-resolution rules.
#[derive(bevy::ecs::system::SystemParam)]
pub struct ScreenArt<'w> {
    pub catalog: Res<'w, CharacterCatalog>,
    pub content: Res<'w, ambition_platformer2d::sprite_sheet::SpriteContent>,
    /// What providers registered, so a character that named a portrait target
    /// in Rust gets that face. See [`portrait_art`].
    /// The running session's frozen cast, or the published one with no session.
    pub declared: ambition_platformer2d::characters::prepared::SessionCast<'w>,
    pub asset_server: Option<Res<'w, AssetServer>>,
    /// The menu's font, where the menus are linked (`render`).
    #[cfg(feature = "render")]
    pub menu_font: Option<Res<'w, ambition_platformer2d::menu::render::bevy_ui::MenuFont>>,
}

/// How much of a character a picture shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Framing {
    /// The face alone, square: a cell of the grid.
    Face,
    /// The whole portrait: a card.
    Portrait,
}

impl ScreenArt<'_> {
    /// This character's picture and the rectangle to take out of it.
    pub fn portrait(&self, id: &str, framing: Framing) -> Option<(Handle<Image>, Option<Rect>)> {
        portrait_art(&self.content,
            &self.catalog,
            Some(ambition_platformer2d::sprite_sheet::baked_sheet_rons::current(&self.content).portraits()),
            self.declared.get(),
            self.asset_server.as_deref(),
            id,
            framing,
        )
    }

    /// The colours of a recoloured look (its row's `color_shift`).
    pub fn color_shift(&self, id: &str) -> Option<CharacterColorShift> {
        self.catalog.get(id)?.color_shift.map(|spec| CharacterColorShift {
            hue_degrees: spec.hue_degrees,
            saturation: spec.saturation,
            value: spec.value,
        })
    }

    pub fn display_name(&self, id: &str) -> String {
        display_name(Some(&self.catalog), id)
    }
}

/// A character's face, as an image and the rectangle to take out of it.
///
/// The registry is `Option`: the standalone app may not install
/// `PortraitSheetRegistryPlugin`. Without it the whole image is used, which is
/// right for single-frame sheets and wrong for the rest.
fn portrait_art(sprite_content: &ambition_platformer2d::sprite_sheet::SpriteContent,
    catalog: &CharacterCatalog,
    portraits: Option<&PortraitSheetRegistry>,
    declared: Option<&PreparedCharacterRegistry>,
    asset_server: Option<&AssetServer>,
    id: &str,
    framing: Framing,
) -> Option<(Handle<Image>, Option<Rect>)> {
    // Through the engine's resolver, not the catalog directly. A character
    // registered in Rust may name a portrait target; others keep the
    // catalog's derived answer.
    let target = declared
        .and_then(|registry| registry.get(id))
        .and_then(|prepared| prepared.portrait.as_deref());
    let reference = portrait_for_declared_character(portraits, catalog, target, id)?;
    let handle = ambition_platformer2d::sprite_sheet::game_assets::load_sheet_image(Some(&sprite_content),
        asset_server?,
        "portrait",
        reference.image.clone(),
    );
    // A still: this grid never ticks a frame.
    let rect = portraits
        .and_then(|registry| {
            let still = Some(reference.still_clip.as_str());
            match framing {
                Framing::Face => registry.resolve_face(&reference.manifest, still),
                Framing::Portrait => registry.resolve_still(&reference.manifest, None, still).map(|(_, frame)| frame),
            }
        })
        .map(Rect::from);
    Some((handle, rect))
}

/// The surface the host gameplay presentation resolves against when there is
/// no window (a capture, an offscreen render).
type HeadlessSurface<'w> = Option<Res<'w, ambition_platformer2d::host::gameplay_presentation::HeadlessDisplaySurface>>;

/// The viewport this screen is laid out for: the window, else the surface a
/// windowless composition declared (as the host's own layout resolves), else
/// `None`. Without the second, a 640x360 capture laid the screen out for
/// [`layout::HEADLESS_VIEWPORT`] and cropped it.
fn viewport(windows: &Query<&Window>, headless: &HeadlessSurface<'_>) -> Option<Vec2> {
    windows
        .iter()
        .next()
        .map(|window| Vec2::new(window.width(), window.height()))
        .or_else(|| headless.as_ref().map(|surface| Vec2::new(surface.0.x, surface.0.y)))
}

/// Does backing out of this lobby lead anywhere?
///
/// Not in every composition. The standalone demo uses the select screen as its
/// home route (`ShellComposition::new(.., SMASH_SELECT_ROUTE, ..)`), so
/// `QuitToHome` would re-enter the same route.
///
/// Read from the host spec. Absent (a bare unit fixture) means no exit.
pub fn exit_leads_somewhere(
    host: Option<&ambition_platformer2d::game_shell::ShellHostConfiguration>,
) -> bool {
    host.and_then(|host| host.spec.as_ref())
        .is_some_and(|spec| spec.home_route.as_str() != crate::SMASH_SELECT_ROUTE)
}

/// Character-select interaction policy.
///
/// Token ownership and selection stay one state machine; the policy only says
/// which otherwise-valid token grabs are permitted. During development one
/// human may move another human's token, which speeds up testing. `false`
/// gives Ultimate's protected-human-token behavior.
#[derive(Resource, Clone, Copy, Debug, PartialEq, Eq)]
pub struct SelectInteractionPolicy {
    pub allow_other_human_token_grab: bool,
}

impl Default for SelectInteractionPolicy {
    fn default() -> Self {
        Self {
            allow_other_human_token_grab: true,
        }
    }
}

/// Which page of the grid is showing.
///
/// A resource, not a field on [`SelectLayout`]: the layout is a pure function
/// of the viewport, and the page is a decision. A resize that re-pages the
/// grid keeps the page. `SelectLayout::paged` clamps it into range, so this
/// resource does not need the roster size.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SelectPage(pub usize);

pub fn current_layout(
    windows: &Query<&Window>,
    headless: &HeadlessSurface<'_>,
    fighters: &SmashRoster,
    page: &SelectPage,
) -> SelectLayout {
    SelectLayout::paged(
        viewport(windows, headless).unwrap_or(layout::HEADLESS_VIEWPORT),
        fighters.cell_count(),
        page.0,
    )
}

/// Build the screen.
///
/// Built once and positioned every frame by [`layout`]. Respawning per frame
/// would drop resolved image handles and restart every load.
pub fn spawn_select_screen(
    selected_pack: &ambition_platformer2d::content::PreparedContentPack,
    mut commands: Commands,
    existing: Query<(), With<SmashSelectUiRoot>>,
    fighters: Res<SmashRoster>,
    // The catalog inside is required, not `Option`
    // (`engine.character-authority-is-app-local`). Without it the grid would
    // show nameless plates that look like missing art. This demo registers
    // its own fragment, so every composition on this route has one.
    art: ScreenArt,
    // Whether to draw the way out; see [`exit_leads_somewhere`].
    exit: bool,
) {
    if !existing.is_empty() {
        return;
    }
    let catalog = Some(&*art.catalog);
    #[cfg(feature = "render")]
    let font = art
        .menu_font
        .as_deref()
        .and_then(|font| font.0.clone())
        .unwrap_or_default();
    #[cfg(not(feature = "render"))]
    let font: Handle<Font> = Default::default();
    let text_font = |size: f32| TextFont {
        font: font.clone().into(),
        font_size: FontSize::Px(size),
        ..default()
    };
    // Everything the layout places is absolute; `place_the_screen` fills in the
    // numbers on the same frame, before anything is presented.
    let anchored = |anchor: Anchored| {
        (
            anchor,
            Node {
                position_type: PositionType::Absolute,
                ..default()
            },
        )
    };

    commands
        .spawn((
            SmashSelectUiRoot,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..default()
            },
            BackgroundColor(select_look(selected_pack).backdrop()),
            // Above the world, below the pause menu.
            GlobalZIndex(600),
            Name::new("smash select screen"),
        ))
        .with_children(|root| {
            let mut title = anchored(Anchored::Title);
            title.1.justify_content = JustifyContent::Center;
            title.1.align_items = AlignItems::Center;
            root.spawn(title).with_children(|node| {
                node.spawn((
                    Text::new(crate::text::line(selected_pack, "select.title")),
                    text_font(26.0),
                    TextColor(select_look(selected_pack).ink()),
                ));
            });

            // ── THE WAY OUT ──────────────────────────────────────────────
            //
            // A button, not only a binding: a mouse has no Back control. It
            // never dims; leaving is always allowed.
            if exit {
                let mut back = anchored(Anchored::Back);
                back.1.justify_content = JustifyContent::Center;
                back.1.align_items = AlignItems::Center;
                back.1.border = UiRect::all(Val::Px(2.0));
                back.1.border_radius = BorderRadius::all(Val::Px(6.0));
                root.spawn((
                    back,
                    BackButton,
                    BackgroundColor(select_look(selected_pack).panel()),
                    BorderColor::all(select_look(selected_pack).panel_edge()),
                    Name::new("back button"),
                ))
                .with_children(|node| {
                    node.spawn((Text::new(crate::text::line(selected_pack, "select.back")), text_font(15.0), TextColor(select_look(selected_pack).dim_ink())));
                });
            }

            // One cell for each fighter, and the random square last: a cell
            // like any other (tokens rest on it, it lights up, `ready()` counts
            // it), but not a character, so the pick is `SlotPick::Random`.
            let look = select_look(selected_pack);
            let cells = fighters
                .ids()
                .map(|id| (display_name(catalog, id), art.portrait(id, Framing::Face)))
                .chain([(crate::text::line(selected_pack, "select.random"), random_face(&art).map(|face| (face, None)))]);
            for (index, (name, picture)) in cells.enumerate() {
                let mut cell = anchored(Anchored::Portrait(index));
                cell.1.border = UiRect::all(Val::Px(2.0));
                cell.1.border_radius = BorderRadius::all(Val::Px(6.0));
                cell.1.overflow = Overflow::clip();
                root.spawn((
                    cell,
                    PortraitCell(index),
                    BackgroundColor(look.panel()),
                    // Light over the face and dark under the name. Neighbours
                    // take different colours, so the board does not read as one
                    // grey field.
                    BackgroundGradient::from(LinearGradient::to_bottom(vec![
                        ColorStop::auto(srgb(look.plates[index % look.plates.len()])),
                        ColorStop::auto(look.panel()),
                    ])),
                    BorderColor::all(look.panel_edge()),
                    Name::new(if index == fighters.random_cell() { "portrait cell random".to_string() } else { format!("portrait cell {index}") }),
                ))
                .with_children(|cell| {
                    let over = || Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(0.0),
                        right: Val::Px(0.0),
                        top: Val::Px(0.0),
                        bottom: Val::Px(0.0),
                        ..default()
                    };
                    // A monogram under every portrait, so missing art reads as
                    // missing art, not a broken grid (for example `mary_o`).
                    cell.spawn((
                        PortraitMonogram(picture.as_ref().map(|(handle, _)| handle.clone())),
                        Node { justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..over() },
                        Visibility::Hidden,
                        Name::new(format!("portrait {index} monogram")),
                    ))
                    .with_children(|slate| {
                        slate.spawn((Text::new(monogram(&name)), text_font(46.0), TextColor(srgb(look.monogram_ink))));
                    });
                    if let Some((handle, rect)) = picture {
                        let mut image = ImageNode::new(handle).with_mode(NodeImageMode::Stretch);
                        image.rect = rect;
                        // Over the name, not under it.
                        cell.spawn((image, Node { bottom: Val::Percent(layout::NAME_STRIP * 100.0), ..over() }));
                    }
                    // The name, at the foot of the cell.
                    let [r, g, b] = look.panel;
                    cell.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px(0.0),
                            right: Val::Px(0.0),
                            bottom: Val::Px(0.0),
                            min_height: Val::Percent(layout::NAME_STRIP * 100.0),
                            padding: UiRect::horizontal(Val::Px(1.0)),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        BackgroundColor(Color::srgb(r, g, b)),
                    ))
                    .with_children(|strip| {
                        strip.spawn((
                            PortraitName(name.chars().count()),
                            Text::new(name),
                            text_font(11.0),
                            TextColor(look.ink()),
                            TextLayout::justify(Justify::Center),
                        ));
                    });
                });
            }

            // ── THE CONTROL STRIP: prompt, page controls, START ─────────
            let mut prompt = anchored(Anchored::Prompt);
            prompt.1.align_items = AlignItems::Center;
            root.spawn(prompt).with_children(|node| {
                node.spawn((
                    SelectPrompt,
                    Text::new(String::new()),
                    text_font(14.0),
                    TextColor(select_look(selected_pack).dim_ink()),
                ));
            });

            for next in [false, true] {
                let mut arrow = anchored(Anchored::Page { next });
                arrow.1.flex_direction = FlexDirection::Column;
                arrow.1.justify_content = JustifyContent::Center;
                arrow.1.align_items = AlignItems::Center;
                arrow.1.border = UiRect::all(Val::Px(2.0));
                arrow.1.border_radius = BorderRadius::all(Val::Px(6.0));
                root.spawn((
                    arrow,
                    BackgroundColor(select_look(selected_pack).button()),
                    BorderColor::all(select_look(selected_pack).panel_edge()),
                    GlobalZIndex(610),
                    Name::new(if next { "next page button" } else { "previous page button" }),
                ))
                .with_children(|node| {
                    node.spawn((
                        Text::new(if next { ">" } else { "<" }),
                        text_font(17.0),
                        TextColor(select_look(selected_pack).ink()),
                    ));
                    if next {
                        node.spawn((PageCountLabel, Text::new(String::new()), text_font(10.0), TextColor(select_look(selected_pack).dim_ink())));
                    }
                });
            }

            let mut start = anchored(Anchored::Start);
            start.1.justify_content = JustifyContent::Center;
            start.1.align_items = AlignItems::Center;
            start.1.border = UiRect::all(Val::Px(2.0));
            start.1.border_radius = BorderRadius::all(Val::Px(6.0));
            root.spawn((
                start,
                StartButton,
                BackgroundColor(select_look(selected_pack).panel()),
                BorderColor::all(select_look(selected_pack).panel_edge()),
                Name::new("start button"),
            ))
            .with_children(|node| {
                node.spawn((Text::new(crate::text::line(selected_pack, "select.start")), text_font(17.0), TextColor(select_look(selected_pack).ink())));
            });

            let mut stage = anchored(Anchored::Stage);
            stage.1.justify_content = JustifyContent::Center;
            stage.1.align_items = AlignItems::Center;
            stage.1.column_gap = Val::Px(8.0);
            stage.1.border = UiRect::all(Val::Px(2.0));
            stage.1.border_radius = BorderRadius::all(Val::Px(6.0));
            root.spawn((
                stage,
                BackgroundColor(select_look(selected_pack).button()),
                BorderColor::all(select_look(selected_pack).panel_edge()),
                GlobalZIndex(610),
                Name::new("stage button"),
            ))
            .with_children(|node| {
                node.spawn((
                    stage_picture::StagePicture::default(),
                    Node {
                        width: Val::Px(stage_picture::PICTURE.x),
                        height: Val::Px(stage_picture::PICTURE.y),
                        flex_shrink: 0.0,
                        ..default()
                    },
                ));
                node.spawn((
                    StageButtonLabel,
                    // Seeded with the default, so it is not blank before its
                    // sync system first runs.
                    Text::new(stage_button_text(selected_pack, crate::SmashStageOffer::default())),
                    text_font(14.0),
                    TextColor(select_look(selected_pack).ink()),
                ));
            });

            let mut stocks = anchored(Anchored::Stocks);
            stocks.1.justify_content = JustifyContent::Center;
            stocks.1.align_items = AlignItems::Center;
            stocks.1.border = UiRect::all(Val::Px(2.0));
            stocks.1.border_radius = BorderRadius::all(Val::Px(6.0));
            root.spawn((
                stocks,
                BackgroundColor(select_look(selected_pack).button()),
                BorderColor::all(select_look(selected_pack).panel_edge()),
                GlobalZIndex(610),
                Name::new("stocks button"),
            ))
            .with_children(|node| {
                node.spawn((
                    StocksButtonLabel,
                    // Seeded with the default, like the stage button.
                    Text::new(stocks_button_text(selected_pack, crate::SmashStockChoice::default())),
                    text_font(14.0),
                    TextColor(select_look(selected_pack).ink()),
                ));
            });

            let mut clock = anchored(Anchored::Clock);
            clock.1.justify_content = JustifyContent::Center;
            clock.1.align_items = AlignItems::Center;
            clock.1.border = UiRect::all(Val::Px(2.0));
            clock.1.border_radius = BorderRadius::all(Val::Px(6.0));
            root.spawn((
                clock,
                BackgroundColor(select_look(selected_pack).button()),
                BorderColor::all(select_look(selected_pack).panel_edge()),
                GlobalZIndex(610),
                Name::new("clock button"),
            ))
            .with_children(|node| {
                node.spawn((
                    ClockButtonLabel,
                    // Seeded with the default, like the stage button.
                    Text::new(clock_button_text(selected_pack, crate::SmashClockChoice::default())),
                    text_font(14.0),
                    TextColor(select_look(selected_pack).ink()),
                ));
            });

            let mut attack = anchored(Anchored::TeamAttack);
            attack.1.justify_content = JustifyContent::Center;
            attack.1.align_items = AlignItems::Center;
            attack.1.border = UiRect::all(Val::Px(2.0));
            attack.1.border_radius = BorderRadius::all(Val::Px(6.0));
            root.spawn((
                attack,
                BackgroundColor(select_look(selected_pack).button()),
                BorderColor::all(select_look(selected_pack).panel_edge()),
                GlobalZIndex(610),
                Name::new("team attack button"),
            ))
            .with_children(|node| {
                node.spawn((
                    TeamAttackButtonLabel,
                    // Seeded with the default, like the stage button.
                    Text::new(team_attack_button_text(selected_pack, false)),
                    text_font(14.0),
                    TextColor(select_look(selected_pack).ink()),
                ));
            });

            let mut hazards = anchored(Anchored::Hazards);
            hazards.1.justify_content = JustifyContent::Center;
            hazards.1.align_items = AlignItems::Center;
            hazards.1.border = UiRect::all(Val::Px(2.0));
            hazards.1.border_radius = BorderRadius::all(Val::Px(6.0));
            root.spawn((
                hazards,
                BackgroundColor(select_look(selected_pack).button()),
                BorderColor::all(select_look(selected_pack).panel_edge()),
                GlobalZIndex(610),
                Name::new("hazards button"),
            ))
            .with_children(|node| {
                node.spawn((
                    HazardsButtonLabel,
                    // Seeded with the default, like the stage button.
                    Text::new(hazards_button_text(selected_pack, true)),
                    text_font(14.0),
                    TextColor(select_look(selected_pack).ink()),
                ));
            });

            for slot in 0..MAX_SMASH_SEATS {
                let mut card = anchored(Anchored::Card(slot));
                card.1.flex_direction = FlexDirection::Column;
                card.1.align_items = AlignItems::Center;
                card.1.border = UiRect::all(Val::Px(3.0));
                card.1.border_radius = BorderRadius::all(Val::Px(8.0));
                card.1.padding = UiRect::all(Val::Px(6.0));
                card.1.overflow = Overflow::clip();
                root.spawn((
                    card,
                    SlotCardFrame(slot),
                    BackgroundColor(select_look(selected_pack).panel()),
                    BorderColor::all(select_look(selected_pack).panel_edge()),
                    Name::new(format!("slot card {}", slot + 1)),
                ))
                .with_children(|card| {
                    card.spawn((
                        Text::new(crate::text::smash_text_in(selected_pack).fill("select.slot", &[("number", &(slot + 1))])),
                        text_font(18.0),
                        TextColor(select_look(selected_pack).slot(slot)),
                    ));
                    // The fighter's name sits at the BOTTOM of the card, under
                    // the portrait the layout places over it.
                    card.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px(2.0),
                            right: Val::Px(2.0),
                            bottom: Val::Px(4.0),
                            justify_content: JustifyContent::Center,
                            ..default()
                        },
                        Name::new(format!("slot {} name row", slot + 1)),
                    ))
                    .with_children(|row| {
                        row.spawn((
                            CardName(slot),
                            Text::new(card_name_text(selected_pack, catalog, &fighters, None, None)),
                            text_font(13.0),
                            TextColor(select_look(selected_pack).dim_ink()),
                            TextLayout::justify(Justify::Center),
                        ));
                    });
                });

                let mut button = anchored(Anchored::RoleButton(slot));
                button.1.justify_content = JustifyContent::Center;
                button.1.align_items = AlignItems::Center;
                button.1.border = UiRect::all(Val::Px(2.0));
                button.1.border_radius = BorderRadius::all(Val::Px(6.0));
                root.spawn((
                    button,
                    BackgroundColor(select_look(selected_pack).button()),
                    BorderColor::all(select_look(selected_pack).panel_edge()),
                    GlobalZIndex(610),
                    Name::new(format!("slot {} role button", slot + 1)),
                ))
                .with_children(|node| {
                    node.spawn((
                        RoleButtonLabel(slot),
                        Text::new(role_button_text(selected_pack, SlotOccupant::Absent, None)),
                        text_font(14.0),
                        TextColor(select_look(selected_pack).ink()),
                    ));
                });

                root.spawn((
                    anchored(Anchored::CardPortrait(slot)),
                    CardPortrait(slot),
                    ShownPortrait::default(),
                    ImageNode::default(),
                    GlobalZIndex(610),
                    // Hidden until something is picked; an empty `ImageNode`
                    // draws a white plate otherwise.
                    Visibility::Hidden,
                    Name::new(format!("slot {} chosen portrait", slot + 1)),
                ));

                let mut handicap = anchored(Anchored::CardHandicap(slot));
                handicap.1.justify_content = JustifyContent::Center;
                handicap.1.align_items = AlignItems::Center;
                handicap.1.border = UiRect::all(Val::Px(2.0));
                handicap.1.border_radius = BorderRadius::all(Val::Px(6.0));
                root.spawn((
                    handicap,
                    HandicapButton(slot),
                    BackgroundColor(select_look(selected_pack).button()),
                    BorderColor::all(select_look(selected_pack).panel_edge()),
                    GlobalZIndex(610),
                    // Shown while somebody sits at the slot.
                    Visibility::Hidden,
                    Name::new(format!("slot {} handicap button", slot + 1)),
                ))
                .with_children(|node| {
                    node.spawn((
                        HandicapButtonLabel(slot),
                        Text::new(handicap_button_text(selected_pack, 0)),
                        text_font(14.0),
                        TextColor(select_look(selected_pack).ink()),
                    ));
                });

                let mut level = anchored(Anchored::CardCpuLevel(slot));
                level.1.justify_content = JustifyContent::Center;
                level.1.align_items = AlignItems::Center;
                level.1.border = UiRect::all(Val::Px(2.0));
                level.1.border_radius = BorderRadius::all(Val::Px(6.0));
                root.spawn((
                    level,
                    CpuLevelButton(slot),
                    BackgroundColor(select_look(selected_pack).button()),
                    BorderColor::all(select_look(selected_pack).panel_edge()),
                    GlobalZIndex(610),
                    // Shown while a CPU sits at the slot.
                    Visibility::Hidden,
                    Name::new(format!("slot {} CPU level button", slot + 1)),
                ))
                .with_children(|node| {
                    node.spawn((
                        CpuLevelButtonLabel(slot),
                        Text::new(cpu_level_button_text(selected_pack, crate::rules::smash_rules_in(selected_pack).default_cpu_level)),
                        text_font(14.0),
                        TextColor(select_look(selected_pack).ink()),
                    ));
                });

                let mut team = anchored(Anchored::CardTeam(slot));
                team.1.justify_content = JustifyContent::Center;
                team.1.align_items = AlignItems::Center;
                team.1.border = UiRect::all(Val::Px(2.0));
                team.1.border_radius = BorderRadius::all(Val::Px(6.0));
                root.spawn((
                    team,
                    TeamButton(slot),
                    BackgroundColor(select_look(selected_pack).button()),
                    BorderColor::all(select_look(selected_pack).panel_edge()),
                    GlobalZIndex(610),
                    // Shown while somebody sits at the slot.
                    Visibility::Hidden,
                    Name::new(format!("slot {} team button", slot + 1)),
                ))
                .with_children(|node| {
                    node.spawn((
                        TeamButtonLabel(slot),
                        Text::new(team_button_text(selected_pack, 0)),
                        text_font(13.0),
                        TextColor(select_look(selected_pack).ink()),
                    ));
                });
            }

            // ── THE TOKENS AND THE CURSOR, over everything ───────────────
            for slot in 0..MAX_SMASH_SEATS {
                root.spawn((
                    SlotToken(slot),
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(-999.0),
                        top: Val::Px(-999.0),
                        width: Val::Px(layout::TOKEN_PX),
                        height: Val::Px(layout::TOKEN_PX),
                        border: UiRect::all(Val::Px(3.0)),
                        border_radius: BorderRadius::MAX,
                        ..default()
                    },
                    BackgroundColor(select_look(selected_pack).slot(slot)),
                    BorderColor::all(select_look(selected_pack).token_rim()),
                    GlobalZIndex(620),
                    Visibility::Hidden,
                    Name::new(format!("slot {} token", slot + 1)),
                ));
            }
            // One hand per seat, in the seat's slot colour, so the hand
            // matches the token it grabs.
            for seat in 0..MAX_SELECT_SOURCES {
                let tint = hand_color(selected_pack, seat);
                root.spawn((
                    CursorNode(seat),
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(-999.0),
                        top: Val::Px(-999.0),
                        width: Val::Px(layout::CURSOR_PX),
                        height: Val::Px(layout::CURSOR_PX),
                        border: UiRect::all(Val::Px(3.0)),
                        border_radius: BorderRadius::MAX,
                        ..default()
                    },
                    BackgroundColor(tint.with_alpha(0.35)),
                    BorderColor::all(tint),
                    GlobalZIndex(640),
                    Visibility::Hidden,
                    Name::new(format!("seat {} cursor", seat + 1)),
                ));
            }
        });
}

pub fn despawn_select_screen(
    mut commands: Commands,
    roots: Query<Entity, With<SmashSelectUiRoot>>,
) {
    for root in &roots {
        commands.entity(root).despawn();
    }
}

/// Raw sources that can drive this one frontend.
///
/// A coherent `SystemParam`: it groups input and environment readers. The
/// state machine below still names its own model resources.
#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct SelectScreenInputs<'w, 's> {
    windows: Query<'w, 's, &'static Window>,
    headless: HeadlessSurface<'w>,
    mouse: Option<Res<'w, ButtonInput<MouseButton>>>,
    touches: Option<Res<'w, Touches>>,
    seat_frames: Option<Res<'w, ambition_platformer2d::input::SeatMenuFrames>>,
    // Which pads are connected, and what a seat number names here. Optional:
    // a fixture with no input world drives the seats it writes frames for.
    devices: Option<Res<'w, ambition_platformer2d::input::LocalDeviceOrder>>,
    offer: Option<Res<'w, ambition_platformer2d::input::LocalSeatOffer>>,
    global_frame: Option<Res<'w, ambition_platformer2d::input::MenuControlFrame>>,
    host: Option<Res<'w, ambition_platformer2d::game_shell::ShellHostConfiguration>>,
    router: Option<Res<'w, ambition_platformer2d::game_shell::ShellRouter>>,
    time: Res<'w, Time>,
}

#[derive(Default)]
pub(crate) struct SelectDriverLocal {
    last_mouse: Option<Vec2>,
    /// The select-route arrival `last_mouse` belongs to. A new arrival resets
    /// the cursors, so the pointer's position counts as a move again.
    arrival: Option<ambition_platformer2d::game_shell::ShellActivationId>,
    fingers: std::collections::HashMap<u64, usize>,
    back_hold_seconds: [f32; MAX_SELECT_SOURCES],
}

/// Move every seat's cursor, and act on what each one is over.
///
/// A mouse or finger writes a position, a held stick roams, and arrows and
/// d-pad snap between targets. All write the same field; see [`cursor`] for
/// why there is one position per seat and no separate focus.
pub(crate) fn drive_the_cursor(
    mut select: ResMut<SmashSelect>,
    mut cursors: ResMut<SelectCursors>,
    mut start: ResMut<StartRequested>,
    mut leave: ResMut<LeaveRequested>,
    fighters: Res<SmashRoster>,
    // How many looks each fighter has, for a card's portrait click. A
    // composition with no skins table has no skins.
    skins: Option<Res<SmashSkins>>,
    mut page: ResMut<SelectPage>,
    // What the stage button says; START resolves it into the stage the match
    // plays on. Outside `SmashSelect`, like the cursor: no seat decided it.
    mut stage: ResMut<crate::SmashStageOffer>,
    // A required `ResMut`, like `stage`; fixtures register it. An `Option`
    // would silently no-op the button in production if registration dropped.
    mut stocks: ResMut<crate::SmashStockChoice>,
    // Required, like `stocks`.
    mut clock: ResMut<crate::SmashClockChoice>,
    policy: Res<SelectInteractionPolicy>,
    inputs: SelectScreenInputs,
    mut local: Local<SelectDriverLocal>,
    packs: ambition_platformer2d::content::SelectedPacks,
) {
    let selected_generation = packs.of(&crate::smash_pack::PACK);
    let selected_pack: &ambition_platformer2d::content::PreparedContentPack = &selected_generation;
    let layout = current_layout(&inputs.windows, &inputs.headless, &fighters, &page);
    let exit = exit_leads_somewhere(inputs.host.as_deref());
    // The layout says where things are; the screen says what is reachable
    // (as `token_rect` does for an absent slot's token).
    let targets: Vec<(SelectTarget, HitRect)> = layout
        .targets()
        .into_iter()
        .filter(|(kind, _)| exit || *kind != SelectTarget::Back)
        .collect();
    // The cursor's target is an index into this list. The layout already
    // names each target, and its order breaks ties.
    let rects: Vec<CursorTarget> = targets
        .iter()
        .enumerate()
        .filter_map(|(index, (_, rect))| {
            Some(CursorTarget {
                entity: Entity::from_raw_u32(index as u32)?,
                rect: *rect,
            })
        })
        .collect();
    // Directional navigation can land on a token, but tokens are not static
    // layout targets. Keep them out of `rects`: hover belongs to the portrait
    // beneath, and an ineligible human token must be transparent to A.
    // `snap_rects` only gives navigation the token's current centre.
    let mut snap_rects = rects.clone();
    for slot in 0..MAX_SMASH_SEATS {
        if cursors.carrier_of(slot).is_some() {
            continue;
        }
        let Some(rect) = token_rect(&layout, &select, &fighters, slot) else {
            continue;
        };
        let Some(entity) = Entity::from_raw_u32(snap_rects.len() as u32) else {
            continue;
        };
        snap_rects.push(CursorTarget {
            entity,
            rect: SelectLayout::touchable(rect),
        });
    }
    let kind_of = |entity: Entity| {
        rects
            .iter()
            .position(|target| target.entity == entity)
            .and_then(|index| targets.get(index))
            .map(|(kind, _)| *kind)
    };

    // What each seat asked for this frame, folded from every device for it.
    // Gathered for all four before acting, so no seat sees another's change.
    #[derive(Default, Clone, Copy)]
    struct SeatDrive {
        moved_to: Option<Vec2>,
        analog: Vec2,
        direction: Vec2,
        pressed: bool,
        released: bool,
        back: bool,
        back_held: bool,
        page_back: bool,
        page_forward: bool,
    }
    let mut drives = [SeatDrive::default(); MAX_SELECT_SOURCES];

    // The mouse, keyboard and global frame speak for seat 0 (a keyboard on a
    // route with no seats reports on the global frame). Pads speak for their
    // own seats.
    const DESKTOP_SEAT: usize = 0;

    // ── the pads ─────────────────────────────────────────────────────────
    if let Some(seat_frames) = inputs.seat_frames.as_deref() {
        for seat in 0..MAX_SELECT_SOURCES {
            let frame = seat_frames.for_seat(seat as u8);
            let drive = &mut drives[seat];
            if frame.left {
                drive.direction.x -= 1.0;
            }
            if frame.right {
                drive.direction.x += 1.0;
            }
            if frame.up {
                drive.direction.y -= 1.0;
            }
            if frame.down {
                drive.direction.y += 1.0;
            }
            drive.analog = frame.analog;
            drive.pressed |= frame.select;
            drive.back |= frame.back && !frame.start;
            drive.back_held |= frame.back_held && !frame.start;
            drive.page_back |= frame.page_left;
            drive.page_forward |= frame.page_right;
            // `back` is ignored when `start` is set: Escape is bound to both
            // (`presets.rs`, `rebind.rs`), and the pause menu opens on `start`
            // in the same unordered set. Checked per frame, so another seat's
            // pad can still leave on the same tick.
        }
    }
    if let Some(global) = inputs.global_frame.as_deref() {
        let drive = &mut drives[DESKTOP_SEAT];
        if global.left {
            drive.direction.x -= 1.0;
        }
        if global.right {
            drive.direction.x += 1.0;
        }
        if global.up {
            drive.direction.y -= 1.0;
        }
        if global.down {
            drive.direction.y += 1.0;
        }
        if global.analog.length_squared() > drive.analog.length_squared() {
            drive.analog = global.analog;
        }
        drive.pressed |= global.select;
        drive.back |= global.back && !global.start;
        drive.back_held |= global.back_held && !global.start;
        drive.page_back |= global.page_left;
        drive.page_forward |= global.page_right;
    }

    // ── the mouse ────────────────────────────────────────────────────────
    // Only a mouse move counts, so a stationary mouse does not fight the
    // arrow keys (the snap-back bug `SeatActiveDevices` addresses). Local,
    // because this screen needs the move's position. On a new arrival the
    // cursors were reset, so the pointer's place counts as a move once: the
    // first click after a match lands where the pointer is.
    let arrival = inputs
        .router
        .as_deref()
        .and_then(|router| router.active.as_ref())
        .map(|active| active.activation_id);
    if local.arrival != arrival {
        local.arrival = arrival;
        local.last_mouse = None;
    }
    if let Some(position) = inputs
        .windows
        .iter()
        .next()
        .and_then(Window::cursor_position)
    {
        if local
            .last_mouse
            .is_none_or(|previous| previous.distance_squared(position) > 0.01)
        {
            drives[DESKTOP_SEAT].moved_to = Some(position);
        }
        local.last_mouse = Some(position);
    }
    if let Some(mouse) = inputs.mouse.as_deref() {
        drives[DESKTOP_SEAT].pressed |= mouse.just_pressed(MouseButton::Left);
        drives[DESKTOP_SEAT].released |= mouse.just_released(MouseButton::Left);
    }

    // No move gate for touch: a touch position exists only while a finger is
    // down, and a new touch has zero delta, so a gate would skip the tap.
    if let Some(touches) = inputs.touches.as_deref() {
        // A lifted finger stops driving after this frame, so the release edge
        // lands where the finger left.
        for touch in touches.iter_just_pressed() {
            if local.fingers.contains_key(&touch.id()) {
                continue;
            }
            // A finger that lands on a token drives that seat, if free, so a
            // second finger is a second player.
            let taken: Vec<usize> = local.fingers.values().copied().collect();
            let on_token = (0..MAX_SMASH_SEATS)
                .filter(|slot| !taken.contains(slot))
                .filter_map(|slot| {
                    let rect =
                        SelectLayout::touchable(token_rect(&layout, &select, &fighters, slot)?);
                    rect.contains(touch.position())
                        .then_some((slot, rect.center().distance_squared(touch.position())))
                })
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(slot, _)| slot);
            // A seat mid-carry claims the next finger. Tap-token, tap-fighter
            // uses two fingers, because the first lifted; without this the
            // second tap would drive seat 0. Lowest seat wins a tie.
            let carrying = (0..MAX_SELECT_SOURCES).find(|seat| {
                !taken.contains(seat)
                    && cursors
                        .seat(*seat)
                        .is_some_and(|cursor| cursor.carrying.is_some())
            });
            // Otherwise seat 0, if free: one person on a phone taps portraits
            // and buttons without touching a token.
            let seat = on_token.or(carrying).or(if taken.contains(&DESKTOP_SEAT) {
                None
            } else {
                Some(DESKTOP_SEAT)
            });
            if let Some(seat) = seat {
                local.fingers.insert(touch.id(), seat);
            }
        }
        // Android recycles pointer ids. Seats are claimed only on the
        // just-pressed edge above, never reassigned to a finger already down.
        let mut lifted: Vec<u64> = Vec::new();
        for (id, seat) in local.fingers.iter() {
            if let Some(touch) = touches.get_pressed(*id) {
                drives[*seat].moved_to = Some(touch.position());
                if touches.just_pressed(*id) {
                    drives[*seat].pressed = true;
                }
            } else if let Some(touch) = touches.iter_just_released().find(|t| t.id() == *id) {
                drives[*seat].moved_to = Some(touch.position());
                drives[*seat].released = true;
                lifted.push(*id);
            } else {
                lifted.push(*id);
            }
        }
        for id in lifted {
            local.fingers.remove(&id);
        }
    }

    // Which input sources are present: the seats with a per-seat menu frame
    // (one per `InputParticipant`) whose source is there. A seat whose pad is
    // unplugged keeps its number and its participant, and is not present.
    let policy_of_seats = inputs
        .offer
        .as_deref()
        .map(|offer| offer.policy())
        .unwrap_or_default();
    let mut connected_sources: Vec<usize> = inputs
        .seat_frames
        .as_deref()
        .map(|frames| {
            frames
                .seats()
                .map(|(seat, _)| seat as usize)
                .filter(|seat| *seat < MAX_SELECT_SOURCES)
                .filter(|seat| {
                    inputs.devices.as_deref().is_none_or(|devices| {
                        crate::select::source_is_present(*seat, devices, policy_of_seats)
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    // Headless/touch-only compositions may have no per-seat producer. Seat 0
    // is still the desktop/touch cursor, and active fingers own cursors while
    // they are down.
    if connected_sources.is_empty() {
        connected_sources.push(DESKTOP_SEAT);
    }
    connected_sources.extend(local.fingers.values().copied());
    connected_sources.sort_unstable();
    connected_sources.dedup();

    // ── the page, which is the one part of the grid every seat shares ────
    // Clamped against the layout's page count, so a resize never shows an
    // empty page.
    let last_page = layout.pages.saturating_sub(1);
    if drives.iter().any(|drive| drive.page_back) {
        page.0 = page.0.saturating_sub(1);
    }
    if drives.iter().any(|drive| drive.page_forward) {
        page.0 = (page.0 + 1).min(last_page);
    }

    // ── each seat, in seat order ─────────────────────────────────────────
    for seat in 0..MAX_SELECT_SOURCES {
        let drive = drives[seat];
        // Which card is this person's? Not `seat`: see
        // [`SmashSelect::slot_driven_by`]. The cursor is seat-keyed; the card
        // is the one naming this seat's input source.
        let own_slot = select.slot_driven_by(seat);

        // Movement is one short mutable borrow; token arbitration below needs
        // the whole cursor table.
        {
            let pointer = cursors
                .seat_mut(seat)
                .expect("`seat` is bounded by the loop over 0..MAX_SELECT_SOURCES");

            // Start on a portrait, not the origin, spread per seat so four
            // cursors do not stack.
            if !pointer.placed {
                if let Some(rect) = layout.portrait(seat.min(layout.characters.saturating_sub(1))) {
                    pointer.move_to(rect.center());
                }
            }

            if let Some(position) = drive.moved_to {
                pointer.move_to(position);
            }

            // The stick roams; the d-pad snaps. `MenuControlFrame::analog` is
            // only the stick, so a stick flick does not also fire a snap. A hand
            // on the stick is a pointer and never snaps; d-pad, arrows and the
            // analog edges from the repeat machinery walk target to target. The
            // stick wins when both are live.
            //
            // Advance the ramp every frame the stick is read, including at
            // rest, so a released stick resets its speed.
            let dt = inputs.time.delta_secs();
            let ramp = pointer.ramp.advance(selected_pack, drive.analog, dt);
            if drive.analog != Vec2::ZERO {
                let travel = cursor::cursor_travel(selected_pack, drive.analog, layout.cell(), dt, ramp);
                let roamed = pointer.position + travel;
                pointer.move_to(Vec2::new(
                    roamed.x.clamp(0.0, layout.viewport.x),
                    roamed.y.clamp(0.0, layout.viewport.y),
                ));
            } else if drive.direction != Vec2::ZERO {
                if let Some(entity) = cursor::snap(pointer.position, drive.direction, &snap_rects) {
                    if let Some(target) = snap_rects.iter().find(|target| target.entity == entity) {
                        pointer.move_to(target.rect.center());
                    }
                }
            }
        }

        // Tap Back is token manipulation; holding Back leaves the screen. The
        // hold timer is per seat.
        if drive.back_held {
            local.back_hold_seconds[seat] += inputs.time.delta_secs();
            if exit && local.back_hold_seconds[seat] >= crate::rules::smash_rules_in(selected_pack).back_hold_to_leave_seconds {
                leave.0 = true;
            }
        } else {
            local.back_hold_seconds[seat] = 0.0;
        }

        if drive.back {
            // Ultimate's tap-B: with an empty hand, the hand returns to its
            // own placed token and picks it up. B while carrying is a no-op. If
            // another cursor carries this token (allowed by the development
            // policy), the owner does not steal it.
            if cursors
                .seat(seat)
                .expect("`seat` is bounded by the loop over 0..MAX_SELECT_SOURCES")
                .carrying
                .is_none()
            {
                if let Some(own) = own_slot.filter(|slot| cursors.carrier_of(*slot).is_none()) {
                    let card = select.slot(own);
                    if let Some(pick) = card.pick {
                        let cell = cell_of(pick, &fighters);
                        let target_page = cell / layout.per_page();
                        if page.0 != target_page {
                            page.0 = target_page;
                        }
                        let token_layout = SelectLayout::paged(
                            layout.viewport,
                            fighters.cell_count(),
                            target_page,
                        );
                        if let Some(rect) = token_rect(&token_layout, &select, &fighters, own) {
                            let pointer = cursors
                                .seat_mut(seat)
                                .expect("`seat` is bounded by the loop over 0..MAX_SELECT_SOURCES");
                            pointer.move_to(rect.center());
                            cursors.try_grab(seat, own);
                        }
                    }
                }
            }
            continue;
        }

        let position = cursors
            .seat(seat)
            .expect("`seat` is bounded by the loop over 0..MAX_SELECT_SOURCES")
            .position;
        let carrying = cursors
            .seat(seat)
            .expect("`seat` is bounded by the loop over 0..MAX_SELECT_SOURCES")
            .carrying;
        let release_should_drop = cursors
            .seat(seat)
            .expect("`seat` is bounded by the loop over 0..MAX_SELECT_SOURCES")
            .release_should_drop();

        if drive.pressed {
            let over = cursor::hovered(position, &rects).and_then(kind_of);
            // Tokens sit over portraits, so check token eligibility first. Own
            // and CPU tokens are always grabbable; other humans' tokens depend
            // on the policy (default on). A non-grabbable token is transparent.
            let may_grab = |slot: usize| match select.slot(slot).occupant {
                SlotOccupant::Absent => false,
                SlotOccupant::Cpu => true,
                SlotOccupant::Controller { device } if device == seat => true,
                SlotOccupant::Controller { .. } => policy.allow_other_human_token_grab,
            };
            let on_token = (0..MAX_SMASH_SEATS)
                .filter(|slot| may_grab(*slot))
                .filter_map(|slot| {
                    let rect =
                        SelectLayout::touchable(token_rect(&layout, &select, &fighters, slot)?);
                    rect.contains(position)
                        .then_some((slot, rect.center().distance_squared(position)))
                })
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(slot, _)| slot);
            match (carrying, on_token, over) {
                // Token hits win over the portrait beneath. `try_grab` enforces
                // exclusivity, so two hands on one token give one carrier.
                (None, Some(slot), _) => {
                    cursors.try_grab(seat, slot);
                }
                // Pressing a fighter with an empty hand chooses it. If this
                // source has no slot yet, it claims the first absent card and
                // chooses in one step. Never write card `seat` just because the
                // cursor is seat-keyed.
                (None, _, Some(SelectTarget::Portrait(cell))) => {
                    if let Some(pick) = fighters.cell(cell) {
                        if let Some(own) = select.slot_for_or_claim(selected_pack, seat) {
                            select.set_pick(own, pick);
                        }
                    }
                }
                // Page turns are allowed while carrying: the target fighter
                // may be on another page.
                (_, _, Some(SelectTarget::PagePrev)) => {
                    page.0 = page.0.saturating_sub(1);
                }
                (_, _, Some(SelectTarget::PageNext)) => {
                    page.0 = (page.0 + 1).min(last_page);
                }
                // Placing, by cell (not fighter index): `SmashRoster::cell`
                // knows the last square is random, and a click past the grid
                // chooses nothing.
                (Some(slot), _, Some(SelectTarget::Portrait(cell))) => {
                    if let Some(pick) = fighters.cell(cell) {
                        select.set_pick(slot, pick);
                        cursors
                            .seat_mut(seat)
                            .expect("`seat` is bounded by the loop over 0..MAX_SELECT_SOURCES")
                            .drop_it();
                    }
                }
                // Empty space and unrelated controls do nothing: a token is
                // either carried or placed.
                (Some(_), _, _) => {}
                (None, None, Some(SelectTarget::RoleButton(slot))) => {
                    select.cycle_role(selected_pack, slot, seat, &connected_sources);
                }
                // Any seat may dress a card's fighter, as for roles.
                (None, None, Some(SelectTarget::CardPortrait(slot))) => {
                    let looks = match select.slot(slot).pick {
                        Some(SlotPick::Fighter(index)) => fighters
                            .get(index)
                            .zip(skins.as_deref())
                            .map_or(0, |(id, skins)| skins.count(id)),
                        _ => 0,
                    };
                    select.cycle_skin(slot, looks);
                }
                // Any seat may set a card's handicap, as for roles: a couch
                // agrees on it out loud.
                (None, None, Some(SelectTarget::CardHandicap(slot))) => {
                    select.cycle_handicap(slot, &crate::rules::smash_rules_in(selected_pack).handicap_choices);
                }
                // And a CPU card's level, as for its handicap.
                (None, None, Some(SelectTarget::CardCpuLevel(slot))) => {
                    let rules = crate::rules::smash_rules_in(selected_pack);
                    select.cycle_cpu_level(slot, &rules.cpu_levels, rules.dummies.len());
                }
                // And a card's team, as for its handicap. On an empty card the
                // role button is drawn here too.
                (None, None, Some(SelectTarget::CardTeam(slot))) if !select.slot(slot).occupant.participates() => {
                    select.cycle_role(selected_pack, slot, seat, &connected_sources);
                }
                (None, None, Some(SelectTarget::CardTeam(slot))) => {
                    select.cycle_team(slot, crate::rules::smash_rules_in(selected_pack).teams.len());
                }
                // Any seat may cycle the stage, as for roles; the match is not
                // player one's.
                (None, None, Some(SelectTarget::Stage)) => {
                    *stage = stage.next(selected_pack);
                }
                // Any seat may cycle stocks, as for the stage.
                (None, None, Some(SelectTarget::Stocks)) => {
                    *stocks = stocks.next(selected_pack);
                }
                // And team attack, as for stocks.
                (None, None, Some(SelectTarget::TeamAttack)) => {
                    select.team_attack = !select.team_attack;
                }
                // And the hazards, as for team attack.
                (None, None, Some(SelectTarget::Hazards)) => {
                    select.hazards_off = !select.hazards_off;
                }
                // And the clock, as for stocks.
                (None, None, Some(SelectTarget::Clock)) => {
                    *clock = clock.next(selected_pack);
                }
                (None, None, Some(SelectTarget::Start)) => {
                    if select.ready() {
                        start.0 = true;
                    }
                }
                // No readiness check: leaving is always allowed.
                (None, None, Some(SelectTarget::Back)) => {
                    leave.0 = true;
                }
                (None, None, _) => {}
            }
        } else if drive.released && release_should_drop {
            // A pointer drag commits only on a legal destination. Releasing
            // over open space keeps the token in hand.
            let over = cursor::hovered(position, &rects).and_then(kind_of);
            if let (Some(slot), Some(SelectTarget::Portrait(cell))) = (carrying, over) {
                if let Some(pick) = fighters.cell(cell) {
                    select.set_pick(slot, pick);
                    cursors
                        .seat_mut(seat)
                        .expect("`seat` is bounded by the loop over 0..MAX_SELECT_SOURCES")
                        .drop_it();
                }
            }
        }
    }
}

/// Where a placed token is right now, ignoring a carrier's hand.
///
/// The token has no independent resting coordinate. Its owner slot chooses a
/// grid cell (fighter or Random), and the token is drawn on that cell. `None`
/// means the slot is absent or its selected cell is on another page.
pub fn token_rect(
    layout: &SelectLayout,
    select: &SmashSelect,
    fighters: &SmashRoster,
    slot: usize,
) -> Option<HitRect> {
    let card = select.slot(slot);
    if !card.occupant.participates() {
        return None;
    }
    let cell = card.pick.map(|pick| cell_of(pick, fighters))?;
    layout
        .portrait(cell)
        .map(|rect| token_rect_over(layout, rect, slot))
}

/// Where a slot's token sits once it is ON a portrait.
///
/// Across the top edge, clear of the face and of its name. Offset per slot, so
/// two players on the same fighter are both visible.
fn token_rect_over(layout: &SelectLayout, cell: HitRect, slot: usize) -> HitRect {
    let token = layout.token_px();
    let spread = token * 0.62;
    let offset = Vec2::new(
        (slot as f32 - 1.5) * spread,
        token * 0.4 - cell.size().y * 0.5,
    );
    HitRect::from_center_size(cell.center() + offset, Vec2::splat(token))
}

/// Put every anchored node where the layout says it goes.
pub fn place_the_screen(
    select: Res<SmashSelect>,
    fighters: Res<SmashRoster>,
    page: Res<SelectPage>,
    windows: Query<&Window>,
    headless: HeadlessSurface,
    mut nodes: Query<(&Anchored, &mut Node)>,
    mut page_counts: Query<&mut Text, With<PageCountLabel>>,
    mut names: Query<(&PortraitName, &mut TextFont)>,
) {
    let layout = current_layout(&windows, &headless, &fighters, &page);
    for (name, mut font) in &mut names {
        let size = FontSize::Px(layout.name_px(name.0));
        if font.font_size != size {
            font.font_size = size;
        }
    }
    for (anchor, mut node) in &mut nodes {
        let rect = match *anchor {
            Anchored::Title => Some(layout.title()),
            Anchored::Prompt => Some(layout.prompt()),
            Anchored::Portrait(index) => layout.portrait(index),
            Anchored::Card(slot) => Some(layout.card(slot)),
            Anchored::RoleButton(slot) if !select.slot(slot).occupant.participates() => Some(layout.role_row(slot)),
            Anchored::RoleButton(slot) => Some(layout.role_button(slot)),
            Anchored::Stage => Some(layout.stage_button()),
            Anchored::Stocks => Some(layout.stocks_button()),
            Anchored::Clock => Some(layout.clock_button()),
            Anchored::TeamAttack => layout.team_attack_button(),
            Anchored::Hazards => layout.hazards_button(),
            Anchored::CardPortrait(slot) => Some(layout.card_portrait(slot)),
            Anchored::CardHandicap(slot) => Some(layout.card_handicap(slot)),
            Anchored::CardCpuLevel(slot) => Some(layout.card_cpu_level(slot)),
            Anchored::CardTeam(slot) => layout.card_team(slot),
            Anchored::Start => Some(layout.start_button()),
            Anchored::Back => Some(layout.back_button()),
            Anchored::Page { next } => (layout.pages > 1).then(|| layout.page_button(next)),
        };
        if let Some(rect) = rect {
            set_rect(&mut node, rect);
        }
        // A portrait on another page is not drawn, and neither is anything in
        // it: the layout already leaves it out of the hit targets, so drawing
        // its old rectangle put a picture on the page that no input reaches.
        // The page arrows and the team buttons are drawn exactly when they
        // are targets.
        if matches!(anchor, Anchored::Portrait(_) | Anchored::Page { .. } | Anchored::CardTeam(_) | Anchored::TeamAttack | Anchored::Hazards) {
            let display = if rect.is_some() { Display::Flex } else { Display::None };
            if node.display != display {
                node.display = display;
            }
        }
    }
    let count = format!("{}/{}", layout.page + 1, layout.pages);
    for mut text in &mut page_counts {
        if text.0 != count {
            text.0 = count.clone();
        }
    }
}

pub(crate) use stage_picture::sync_stage_picture;

/// Project selection state onto the portrait grid.
pub fn sync_select_grid(
    select: Res<SmashSelect>,
    fighters: Res<SmashRoster>,
    art: ScreenArt,
    mut cells: Query<(&PortraitCell, &mut BorderColor)>,
    mut monograms: Query<(&PortraitMonogram, &mut Visibility)>,
    packs: ambition_platformer2d::content::SelectedPacks,
) {
    let selected_generation = packs.of(&crate::smash_pack::PACK);
    let selected_pack: &ambition_platformer2d::content::PreparedContentPack = &selected_generation;
    for (cell, mut border) in &mut cells {
        let owner = (0..MAX_SMASH_SEATS).find(|slot| {
            let card = select.slot(*slot);
            card.occupant.participates()
                && card.pick.map(|pick| cell_of(pick, &fighters)) == Some(cell.0)
        });
        set_border(
            &mut border,
            owner.map_or(select_look(selected_pack).panel_edge(), |slot| select_look(selected_pack).slot(slot)),
        );
    }

    // Initials are a fallback for portrait art that never arrived.
    for (mono, mut visibility) in &mut monograms {
        let missing = match (&mono.0, art.asset_server.as_deref()) {
            (None, _) => true,
            (Some(handle), Some(server)) => server
                .get_load_state(handle.id())
                .is_none_or(|state| state.is_failed()),
            // No asset server is a headless fixture, not a failed load.
            (Some(_), None) => false,
        };
        set_visibility(
            &mut visibility,
            if missing {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            },
        );
    }
}

/// The skin a card's fighter wears, when it wears one.
fn card_skin<'a>(fighters: &SmashRoster, skins: &'a SmashSkins, card: crate::select::SlotCard) -> Option<&'a str> {
    match card.pick {
        Some(SlotPick::Fighter(index)) => skins.look(fighters.get(index)?, card.skin),
        _ => None,
    }
}

/// Project participant-slot state onto the four bottom cards.
pub fn sync_select_cards(
    select: Res<SmashSelect>,
    fighters: Res<SmashRoster>,
    skins: Option<Res<SmashSkins>>,
    art: ScreenArt,
    devices: Option<Res<ambition_platformer2d::input::LocalDeviceOrder>>,
    assignment: Option<Res<ambition_platformer2d::input::LocalSeatOffer>>,
    mut cards: Query<(&SlotCardFrame, &mut BorderColor)>,
    mut role_labels: Query<(&RoleButtonLabel, &mut Text), Without<CardName>>,
    mut card_names: Query<(&CardName, &mut Text, &mut TextColor), Without<RoleButtonLabel>>,
    stage: Res<crate::SmashStageOffer>,
    mut stage_label: Query<
        &mut Text,
        (
            With<StageButtonLabel>,
            Without<RoleButtonLabel>,
            Without<CardName>,
            Without<StocksButtonLabel>,
        ),
    >,
    stocks: Res<crate::SmashStockChoice>,
    mut stocks_label: Query<
        &mut Text,
        (
            With<StocksButtonLabel>,
            Without<RoleButtonLabel>,
            Without<CardName>,
            Without<StageButtonLabel>,
        ),
    >,
    mut card_portraits: Query<(Entity, &CardPortrait, &mut ShownPortrait, &mut ImageNode, &mut Visibility)>,
    mut commands: Commands,
    packs: ambition_platformer2d::content::SelectedPacks,
) {
    let selected_generation = packs.of(&crate::smash_pack::PACK);
    let selected_pack: &ambition_platformer2d::content::PreparedContentPack = &selected_generation;
    let catalog = Some(&*art.catalog);
    let no_skins = SmashSkins::default();
    let skins = skins.as_deref().unwrap_or(&no_skins);
    let naming = devices.as_deref().map(|devices| {
        (
            devices,
            assignment
                .as_deref()
                .map(|offer| offer.policy())
                .unwrap_or_default(),
        )
    });

    for (card, mut border) in &mut cards {
        set_border(
            &mut border,
            if select.slot(card.0).occupant.participates() {
                select_look(selected_pack).slot(card.0)
            } else {
                select_look(selected_pack).panel_edge()
            },
        );
    }

    for (label, mut text) in &mut role_labels {
        let next = role_button_text(selected_pack, select.slot(label.0).occupant, naming);
        if text.0 != next {
            text.0 = next;
        }
    }

    // Keep the label in step with the stage the match will prepare.
    for mut text in &mut stage_label {
        let next = stage_button_text(selected_pack, *stage);
        if text.0 != next {
            text.0 = next;
        }
    }
    for mut text in &mut stocks_label {
        let next = stocks_button_text(selected_pack, *stocks);
        if text.0 != next {
            text.0 = next;
        }
    }

    for (name, mut text, mut color) in &mut card_names {
        let card = select.slot(name.0);
        let shown = card.occupant.participates().then_some(card.pick).flatten();
        let next = card_name_text(selected_pack, catalog, &fighters, shown, card_skin(&fighters, skins, card));
        if text.0 != next {
            text.0 = next;
        }
        let next_color = if shown.is_some() { select_look(selected_pack).ink() } else { select_look(selected_pack).dim_ink() };
        if color.0 != next_color {
            color.0 = next_color;
        }
    }

    // Published art or the catalog changing can change
    // the picture of a look that did not change.
    let art_changed = art.content.is_changed()
        || art.catalog.is_changed();
    for (node, portrait, mut shown, mut image, mut visibility) in &mut card_portraits {
        let card = select.slot(portrait.0);
        let look = card
            .occupant
            .participates()
            .then_some(card.pick)
            .flatten()
            .and_then(|pick| match pick {
                SlotPick::Fighter(index) => fighters
                    .get(index)
                    .map(|id| PortraitLook::Fighter(card_skin(&fighters, skins, card).unwrap_or(id).to_string())),
                SlotPick::Random => Some(PortraitLook::Random),
            });
        if shown.0 == look && !art_changed {
            continue;
        }
        // A recoloured look has its character's portrait, in its own colours.
        let shift = match &look {
            Some(PortraitLook::Fighter(id)) => art.color_shift(id),
            _ => None,
        };
        match shift {
            Some(shift) => commands.entity(node).insert(shift),
            None => commands.entity(node).remove::<CharacterColorShift>(),
        };
        let picture = match &look {
            Some(PortraitLook::Fighter(id)) => art.portrait(id, Framing::Portrait),
            Some(PortraitLook::Random) => random_face(&art).map(|handle| (handle, None)),
            None => None,
        };
        match picture {
            Some((handle, rect)) => {
                if image.image != handle {
                    image.image = handle;
                }
                if image.rect != rect {
                    image.rect = rect;
                }
                set_visibility(&mut visibility, Visibility::Inherited);
            }
            None => set_visibility(&mut visibility, Visibility::Hidden),
        }
        shown.set_if_neq(ShownPortrait(look));
    }
}

/// Project readiness/refusal state onto START and the prompt.
pub fn sync_select_chrome(
    select: Res<SmashSelect>,
    refusal: Option<Res<ambition_platformer2d::versus_match::MatchPreparationProblems>>,
    mut start_button: Query<&mut BorderColor, With<StartButton>>,
    mut prompt: Query<&mut Text, With<SelectPrompt>>,
    clock: Res<crate::SmashClockChoice>,
    mut clock_label: Query<&mut Text, (With<ClockButtonLabel>, Without<SelectPrompt>)>,
    mut attack_label: Query<&mut Text, (With<TeamAttackButtonLabel>, Without<ClockButtonLabel>, Without<SelectPrompt>)>,
    mut hazards_label: Query<
        &mut Text,
        (With<HazardsButtonLabel>, Without<TeamAttackButtonLabel>, Without<ClockButtonLabel>, Without<SelectPrompt>),
    >,
    packs: ambition_platformer2d::content::SelectedPacks,
) {
    let selected_generation = packs.of(&crate::smash_pack::PACK);
    let selected_pack: &ambition_platformer2d::content::PreparedContentPack = &selected_generation;
    for mut text in &mut hazards_label {
        let next = hazards_button_text(selected_pack, !select.hazards_off);
        if text.0 != next {
            text.0 = next;
        }
    }
    for mut text in &mut attack_label {
        let next = team_attack_button_text(selected_pack, select.team_attack);
        if text.0 != next {
            text.0 = next;
        }
    }
    for mut text in &mut clock_label {
        let next = clock_button_text(selected_pack, *clock);
        if text.0 != next {
            text.0 = next;
        }
    }

    for mut border in &mut start_button {
        set_border(&mut border, if select.ready() { select_look(selected_pack).ink() } else { select_look(selected_pack).panel_edge() });
    }

    for mut text in &mut prompt {
        let next = if let Some(refusal) = refusal.as_deref() {
            crate::text::smash_text_in(selected_pack).fill("select.refused", &[("refusal", &refusal)])
        } else {
            select
                .blocker()
                .map(|key| crate::text::line(selected_pack, key))
                .unwrap_or_else(|| crate::text::line(selected_pack, "select.ready"))
        };
        if text.0 != next {
            text.0 = next;
        }
    }
}

/// Project each card's handicap and CPU level onto their buttons: the value,
/// and whether the button is drawn at all. The handicap shows while somebody
/// sits at the slot, the level while a CPU does. The team shows as the
/// handicap does, its rim in the team's colour.
#[allow(clippy::type_complexity)]
pub fn sync_card_buttons(
    select: Res<SmashSelect>,
    mut handicaps: Query<(&HandicapButton, &mut Visibility), Without<CpuLevelButton>>,
    mut handicap_labels: Query<(&HandicapButtonLabel, &mut Text), Without<CpuLevelButtonLabel>>,
    mut teams: Query<(&TeamButton, &mut Visibility, &mut BorderColor), (Without<HandicapButton>, Without<CpuLevelButton>)>,
    mut team_labels: Query<(&TeamButtonLabel, &mut Text), (Without<HandicapButtonLabel>, Without<CpuLevelButtonLabel>)>,
    mut levels: Query<(&CpuLevelButton, &mut Visibility), Without<HandicapButton>>,
    mut level_labels: Query<(&CpuLevelButtonLabel, &mut Text), Without<HandicapButtonLabel>>,
    packs: ambition_platformer2d::content::SelectedPacks,
) {
    let selected_generation = packs.of(&crate::smash_pack::PACK);
    let selected_pack: &ambition_platformer2d::content::PreparedContentPack = &selected_generation;
    // `Mut`, not `&mut`: reborrowing through `DerefMut` marks the component
    // changed even when the value is left alone.
    fn show(mut visibility: Mut<Visibility>, shown: bool) {
        let next = if shown { Visibility::Inherited } else { Visibility::Hidden };
        if *visibility != next {
            *visibility = next;
        }
    }
    fn say(mut text: Mut<Text>, next: String) {
        if text.0 != next {
            text.0 = next;
        }
    }
    for (button, visibility) in &mut handicaps {
        show(visibility, select.slot(button.0).occupant.participates());
    }
    for (label, text) in &mut handicap_labels {
        say(text, handicap_button_text(selected_pack, select.slot(label.0).handicap));
    }
    for (button, visibility, mut border) in &mut teams {
        let card = select.slot(button.0);
        show(visibility, card.occupant.participates());
        let rim = team_of(selected_pack, card.team).map_or(select_look(selected_pack).panel_edge(), |team| srgb(team.color));
        set_border(&mut border, rim);
    }
    for (label, text) in &mut team_labels {
        say(text, team_button_text(selected_pack, select.slot(label.0).team));
    }
    for (button, visibility) in &mut levels {
        show(visibility, select.slot(button.0).occupant == SlotOccupant::Cpu);
    }
    for (label, text) in &mut level_labels {
        let card = select.slot(label.0);
        if card.occupant == SlotOccupant::Cpu {
            let dummy = card.dummy
                .and_then(|at| crate::rules::smash_rules_in(selected_pack).dummies.get(usize::from(at)));
            say(text, match dummy {
                Some(dummy) => dummy.label.clone(),
                None => cpu_level_button_text(selected_pack, card.cpu_level),
            });
        }
    }
}

/// Project movable select-screen pieces: tokens and human hand cursors.
///
/// The two roles share one system because a carried token follows a cursor.
/// Their mutual `Without` filters are a local proof, not a screen-wide
/// exclusion matrix.
pub fn sync_select_tokens_and_cursors(
    select: Res<SmashSelect>,
    cursors: Res<SelectCursors>,
    fighters: Res<SmashRoster>,
    page: Res<SelectPage>,
    windows: Query<&Window>,
    headless: HeadlessSurface,
    offer: Option<Res<ambition_platformer2d::input::LocalSeatOffer>>,
    devices: Option<Res<ambition_platformer2d::input::LocalDeviceOrder>>,
    mut tokens: Query<(&SlotToken, &mut Node, &mut Visibility), Without<CursorNode>>,
    mut cursor_nodes: Query<(&CursorNode, &mut Node, &mut Visibility), Without<SlotToken>>,
) {
    let layout = current_layout(&windows, &headless, &fighters, &page);
    let offered_seats = offer
        .as_deref()
        .map(|offer| offer.seats() as usize)
        .unwrap_or(1);

    for (token, mut node, mut visibility) in &mut tokens {
        let card = select.slot(token.0);
        if !card.occupant.participates() {
            set_visibility(&mut visibility, Visibility::Hidden);
            continue;
        }

        let rect = if let Some(seat) = cursors.carrier_of(token.0) {
            Some(HitRect::from_center_size(
                cursors
                    .seat(seat)
                    .expect("`seat` is bounded by the loop over 0..MAX_SELECT_SOURCES")
                    .position,
                Vec2::splat(layout.token_px()),
            ))
        } else {
            token_rect(&layout, &select, &fighters, token.0)
        };

        match rect {
            Some(rect) => {
                set_visibility(&mut visibility, Visibility::Inherited);
                set_rect(&mut node, rect);
            }
            // The selected fighter can be on another page; this page does not
            // draw the token.
            None => set_visibility(&mut visibility, Visibility::Hidden),
        }
    }

    for (marker, mut node, mut visibility) in &mut cursor_nodes {
        let seat = marker.0;
        // Cursors are indexed by input seat, not match slot. Using
        // `select.slot(seat)` would show a phantom hand for a CPU hole in a
        // sparse roster (human / CPU / human). `LocalSeatOffer` is the
        // authority for how many local participants are offered. A seat whose
        // pad is unplugged keeps its number and draws no hand.
        let present = devices.as_deref().is_none_or(|devices| {
            crate::select::source_is_present(
                seat,
                devices,
                offer.as_deref().map(|offer| offer.policy()).unwrap_or_default(),
            )
        });
        if seat >= offered_seats || !present {
            set_visibility(&mut visibility, Visibility::Hidden);
            continue;
        }
        set_visibility(&mut visibility, Visibility::Inherited);
        let pointer = cursors
            .seat(seat)
            .expect("`seat` is bounded by the loop over 0..MAX_SELECT_SOURCES");
        let at = if pointer.placed {
            pointer.position
        } else {
            layout
                .portrait(seat.min(layout.characters.saturating_sub(1)))
                .map(HitRect::center)
                .unwrap_or(layout.viewport * 0.5)
        };
        set_rect(
            &mut node,
            HitRect::from_center_size(at, Vec2::splat(layout.cursor_px())),
        );
    }
}

// These take the `Mut` itself, not `&mut T`: dereferencing a `Mut` mutably
// marks the component changed whether or not anything is then written, and a
// changed `Node` sends Bevy's UI layout back over the tree. Compare through
// `Deref`; write only a value that differs.
fn set_border(border: &mut Mut<BorderColor>, color: Color) {
    border.set_if_neq(BorderColor::all(color));
}

fn set_visibility(visibility: &mut Mut<Visibility>, next: Visibility) {
    visibility.set_if_neq(next);
}

fn set_rect(node: &mut Mut<Node>, rect: HitRect) {
    let size = rect.size();
    let (left, top, width, height) = (Val::Px(rect.min.x), Val::Px(rect.min.y), Val::Px(size.x), Val::Px(size.y));
    if (node.left, node.top, node.width, node.height) != (left, top, width, height) {
        let node = &mut **node;
        (node.left, node.top, node.width, node.height) = (left, top, width, height);
    }
}

#[cfg(test)]
mod look_tests {
    use super::*;

    /// Each seat's hand wears the file's slot colour, and the one source more
    /// than there are slots wears the file's extra hand.
    #[test]
    fn each_hand_wears_the_files_colour() {
        let look = select_look(&crate::smash_pack::PACK.prepared());
        for (seat, slot) in look.slots.iter().enumerate() {
            assert_eq!(hand_color(&crate::smash_pack::PACK.prepared(), seat), srgb(*slot), "seat {seat}'s hand");
        }
        assert_eq!(hand_color(&crate::smash_pack::PACK.prepared(), MAX_SMASH_SEATS), srgb(look.extra_hand), "the extra hand");
    }
}

#[cfg(test)]
mod touch_tests {
    use super::*;
    use crate::select::SlotOccupant;
    use bevy::input::touch::{TouchInput, TouchPhase, Touches};

    /// The screen, driven headlessly, with the real touch path in front of it.
    ///
    /// The test sends the `TouchInput` messages winit emits and lets Bevy's
    /// `touch_screen_input_system` fold them (`Touches` is private), so the
    /// fixture stays close to Android.
    ///
    /// No window and no `UiPlugin`: the rectangles come from [`layout`], which
    /// uses `HEADLESS_VIEWPORT` when there is no window.
    fn screen() -> App {
        let mut app = App::new();
        app.init_resource::<SmashSelect>();
        app.init_resource::<SmashRoster>();
        app.init_resource::<SelectCursors>();
        app.init_resource::<StartRequested>();
        app.init_resource::<LeaveRequested>();
        app.init_resource::<SelectPage>();
        app.init_resource::<SelectInteractionPolicy>();
        // The stage the START press plays on. The driver writes it, so every
        // touch test fails without it.
        app.init_resource::<crate::SmashStageChoice>();
        app.init_resource::<crate::SmashStageOffer>();
        app.init_resource::<crate::SmashStockChoice>();
        app.init_resource::<crate::SmashClockChoice>();
        // See the note in `lib.rs`'s fixture: the cursor integrates a clock.
        app.init_resource::<Time>();
        app.init_resource::<Touches>();
        app.add_message::<TouchInput>();
        app.add_systems(PreUpdate, bevy::input::touch::touch_screen_input_system);
        app.add_systems(Update, drive_the_cursor);
        app
    }

    /// Two fingers are two players.
    ///
    /// The second finger lands on the second cursor's token, which assigns the
    /// gesture to that cursor. A finger landing elsewhere while cursor 0 is
    /// busy claims no cursor (tested below).
    #[test]
    fn two_fingers_drag_two_seats_tokens_at_once() {
        let mut app = screen();
        {
            let mut select = app.world_mut().resource_mut::<SmashSelect>();
            select.set_occupant(&crate::smash_pack::PACK.prepared(), 0, SlotOccupant::Controller { device: 0 });
            select.set_occupant(&crate::smash_pack::PACK.prepared(), 1, SlotOccupant::Controller { device: 1 });
        }

        let layout = headless_layout();
        let token_zero = placed_token(&app, &layout, 0);
        let token_one = placed_token(&app, &layout, 1);

        finger(&mut app, 10, TouchPhase::Started, token_zero.center());
        finger(&mut app, 11, TouchPhase::Started, token_one.center());
        app.update();

        let cursors = *app.world().resource::<SelectCursors>();
        assert_eq!(
            (
                cursors.seat(0).expect("seat 0").carrying,
                cursors.seat(1).expect("seat 1").carrying
            ),
            (Some(0), Some(1)),
            "two fingers on two tokens did not put one in each seat's hand"
        );

        // Each lands on a different fighter, so neither is the other's press
        // arriving twice.
        let first = layout.portrait(0).expect("a grid");
        let second = layout.portrait(1).expect("a grid with two cells");
        finger(&mut app, 10, TouchPhase::Moved, first.center());
        finger(&mut app, 11, TouchPhase::Moved, second.center());
        app.update();
        finger(&mut app, 10, TouchPhase::Ended, first.center());
        finger(&mut app, 11, TouchPhase::Ended, second.center());
        app.update();

        let select = app.world().resource::<SmashSelect>();
        assert_eq!(
            (select.slot(0).pick, select.slot(1).pick),
            (Some(SlotPick::Fighter(0)), Some(SlotPick::Fighter(1))),
            "two simultaneous drags did not land on two different fighters"
        );
    }

    /// Releasing a carried token over empty space does not invent a third
    /// resting state. The token remains in the hand until it reaches a legal
    /// fighter/Random destination.
    #[test]
    fn a_token_released_in_open_space_remains_carried() {
        let mut app = screen();
        app.world_mut()
            .resource_mut::<SmashSelect>()
            .set_occupant(&crate::smash_pack::PACK.prepared(), 0, SlotOccupant::Controller { device: 0 });

        let layout = headless_layout();
        let token = placed_token(&app, &layout, 0);
        let empty = Vec2::new(layout.viewport.x * 0.5, layout.viewport.y * 0.60);

        finger(&mut app, 50, TouchPhase::Started, token.center());
        app.update();
        finger(&mut app, 50, TouchPhase::Moved, empty);
        app.update();
        finger(&mut app, 50, TouchPhase::Ended, empty);
        app.update();

        assert_eq!(
            app.world()
                .resource::<SelectCursors>()
                .seat(0)
                .expect("seat 0")
                .carrying,
            Some(0),
            "open-space release created a resting token instead of keeping it in hand"
        );
        assert_eq!(
            app.world().resource::<SmashSelect>().slot(0).pick,
            Some(SlotPick::Random),
            "moving a carried token through empty space changed its owner's selection"
        );
    }

    /// Pressing a fighter with an empty hand chooses it, in the default policy.
    ///
    /// This is the ordinary Ultimate-style fast path: a free hand selects the
    /// portrait directly and the owner's placed token follows the new pick.
    #[test]
    fn a_tap_on_a_fighter_chooses_it_without_switching_any_mode() {
        let mut app = screen();
        app.world_mut()
            .resource_mut::<SmashSelect>()
            .set_occupant(&crate::smash_pack::PACK.prepared(), 0, SlotOccupant::Controller { device: 0 });

        let layout = headless_layout();
        let portrait = layout.portrait(1).expect("a grid with two cells");
        finger(&mut app, 51, TouchPhase::Started, portrait.center());
        app.update();

        assert_eq!(
            app.world().resource::<SmashSelect>().slot(0).pick,
            Some(SlotPick::Fighter(1)),
            "a plain tap on a face did not choose that fighter"
        );
    }

    /// A placed token can still be picked back up.
    ///
    /// A placed token sits on the portrait it chose, so a press there matches
    /// both "pick up" and "choose". The pick-up must win.
    #[test]
    fn a_token_resting_on_a_face_is_picked_up_rather_than_re_choosing_it() {
        let mut app = screen();
        app.world_mut()
            .resource_mut::<SmashSelect>()
            .set_occupant(&crate::smash_pack::PACK.prepared(), 0, SlotOccupant::Controller { device: 0 });

        let layout = headless_layout();
        let portrait = layout.portrait(1).expect("a grid with two cells");
        finger(&mut app, 52, TouchPhase::Started, portrait.center());
        app.update();
        finger(&mut app, 52, TouchPhase::Ended, portrait.center());
        app.update();

        // The token now rests on that face. Press it again.
        let on_face = placed_token(&app, &layout, 0);
        finger(&mut app, 53, TouchPhase::Started, on_face.center());
        app.update();

        assert_eq!(
            app.world()
                .resource::<SelectCursors>()
                .seat(0)
                .expect("seat 0")
                .carrying,
            Some(0),
            "pressing a placed token re-chose the fighter under it instead of \
             picking the token up"
        );
    }

    /// Two taps by a seat that is not seat zero: a seat mid-carry claims the
    /// next finger.
    #[test]
    fn a_second_seat_can_tap_its_token_then_tap_a_fighter() {
        let mut app = screen();
        {
            let mut select = app.world_mut().resource_mut::<SmashSelect>();
            select.set_occupant(&crate::smash_pack::PACK.prepared(), 0, SlotOccupant::Controller { device: 0 });
            select.set_occupant(&crate::smash_pack::PACK.prepared(), 1, SlotOccupant::Controller { device: 1 });
        }
        let layout = headless_layout();
        let token_one = placed_token(&app, &layout, 1);
        let portrait = layout.portrait(1).expect("a grid with two cells");

        // Tap one: pick the token up. The finger lifts.
        finger(&mut app, 40, TouchPhase::Started, token_one.center());
        app.update();
        finger(&mut app, 40, TouchPhase::Ended, token_one.center());
        app.update();
        assert_eq!(
            app.world()
                .resource::<SelectCursors>()
                .seat(1)
                .expect("seat 1")
                .carrying,
            Some(1),
            "the first tap did not leave seat 1 holding its token"
        );

        // Tap two: a new finger, on a face.
        finger(&mut app, 41, TouchPhase::Started, portrait.center());
        app.update();
        finger(&mut app, 41, TouchPhase::Ended, portrait.center());
        app.update();

        let select = app.world().resource::<SmashSelect>();
        assert_eq!(
            select.slot(1).pick,
            Some(SlotPick::Fighter(1)),
            "seat 1's second tap did not choose the fighter it landed on"
        );
        // `Random`, not `None`: joining seats a slot on the random square.
        // This asserts seat 1's tap did not change seat 0's pick.
        assert_eq!(
            select.slot(0).pick,
            Some(SlotPick::Random),
            "seat 1's tap moved seat 0's pick, so the finger drove the wrong seat"
        );
    }

    /// Development defaults permit one human hand to manipulate another
    /// human's token. This is useful for exercising rosters without reaching
    /// for every controller, while the policy remains switchable to Ultimate's
    /// stricter rule.
    #[test]
    fn another_human_token_is_grabbable_by_default() {
        let mut app = screen();
        app.init_resource::<ambition_platformer2d::input::SeatMenuFrames>();
        {
            let mut select = app.world_mut().resource_mut::<SmashSelect>();
            select.set_occupant(&crate::smash_pack::PACK.prepared(), 0, SlotOccupant::Controller { device: 0 });
            select.set_occupant(&crate::smash_pack::PACK.prepared(), 1, SlotOccupant::Controller { device: 1 });
            select.set_pick(0, 0);
            select.set_pick(1, 1);
        }
        let layout = headless_layout();
        let token_zero = placed_token(&app, &layout, 0);
        app.world_mut()
            .resource_mut::<SelectCursors>()
            .seat_mut(1)
            .expect("seat 1")
            // `move_to`, not `.position = …`: an unplaced cursor is moved to
            // the first portrait by the screen's opening move.
            .move_to(token_zero.center());
        app.world_mut()
            .resource_mut::<ambition_platformer2d::input::SeatMenuFrames>()
            .set(
                1,
                ambition_platformer2d::input::MenuControlFrame {
                    select: true,
                    ..Default::default()
                },
            );

        app.update();

        assert_eq!(
            app.world()
                .resource::<SelectCursors>()
                .seat(1)
                .expect("seat 1")
                .carrying,
            Some(0),
            "the default testing policy refused another human's token"
        );
    }

    /// A connected hand is still the lobby's manipulation tool when every
    /// match slot is CPU. It needs no owned match card to move a CPU token.
    #[test]
    fn an_unseated_hand_can_move_a_cpu_token() {
        let mut app = screen();
        app.init_resource::<ambition_platformer2d::input::SeatMenuFrames>();
        app.world_mut()
            .resource_mut::<SmashSelect>()
            .set_occupant(&crate::smash_pack::PACK.prepared(), 1, SlotOccupant::Cpu);

        let layout = headless_layout();
        let cpu_token = placed_token(&app, &layout, 1);
        app.world_mut()
            .resource_mut::<SelectCursors>()
            .seat_mut(0)
            .expect("seat 0")
            .move_to(cpu_token.center());
        app.world_mut()
            .resource_mut::<ambition_platformer2d::input::SeatMenuFrames>()
            .set(
                0,
                ambition_platformer2d::input::MenuControlFrame {
                    select: true,
                    ..Default::default()
                },
            );

        app.update();

        assert_eq!(
            app.world()
                .resource::<SelectCursors>()
                .seat(0)
                .expect("seat 0")
                .carrying,
            Some(1),
            "an unseated human hand could not configure a CPU token"
        );
    }

    /// With the optional cross-human grab disabled, another person's token is
    /// pointer-transparent: A reaches the fighter portrait beneath it instead.
    #[test]
    fn another_human_token_can_be_made_pointer_transparent() {
        let mut app = screen();
        app.init_resource::<ambition_platformer2d::input::SeatMenuFrames>();
        app.world_mut()
            .resource_mut::<SelectInteractionPolicy>()
            .allow_other_human_token_grab = false;
        {
            let mut select = app.world_mut().resource_mut::<SmashSelect>();
            select.set_occupant(&crate::smash_pack::PACK.prepared(), 0, SlotOccupant::Controller { device: 0 });
            select.set_occupant(&crate::smash_pack::PACK.prepared(), 1, SlotOccupant::Controller { device: 1 });
            select.set_pick(0, 0);
            select.set_pick(1, 1);
        }
        let layout = headless_layout();
        let token_zero = placed_token(&app, &layout, 0);
        app.world_mut()
            .resource_mut::<SelectCursors>()
            .seat_mut(1)
            .expect("seat 1")
            // `move_to`, not `.position = …`: an unplaced cursor is moved to
            // the first portrait by the screen's opening move.
            .move_to(token_zero.center());
        app.world_mut()
            .resource_mut::<ambition_platformer2d::input::SeatMenuFrames>()
            .set(
                1,
                ambition_platformer2d::input::MenuControlFrame {
                    select: true,
                    ..Default::default()
                },
            );

        app.update();

        assert_eq!(
            app.world()
                .resource::<SelectCursors>()
                .seat(1)
                .expect("seat 1")
                .carrying,
            None,
            "Ultimate-style policy still let seat 1 grab seat 0's token"
        );
        assert_eq!(
            app.world().resource::<SmashSelect>().slot(1).pick,
            Some(SlotPick::Fighter(0)),
            "the non-grabbable token blocked the fighter portrait beneath it"
        );
    }

    /// A held stick roams; it does not snap.
    ///
    /// The cursor stops wherever the stick left it, rarely a target's centre.
    /// This checks that it travelled and did not land on a target.
    #[test]
    fn a_held_stick_roams_the_cursor_instead_of_snapping_to_a_target() {
        let mut app = screen();
        app.init_resource::<ambition_platformer2d::input::MenuControlFrame>();
        app.update();

        let start = app
            .world()
            .resource::<SelectCursors>()
            .seat(0)
            .expect("seat 0")
            .position;
        // A tenth of a second of full-right deflection.
        app.world_mut()
            .resource_mut::<ambition_platformer2d::input::MenuControlFrame>()
            .analog = Vec2::X;
        let step = std::time::Duration::from_millis(100);
        app.world_mut().resource_mut::<Time>().advance_by(step);
        app.update();

        let moved = app
            .world()
            .resource::<SelectCursors>()
            .seat(0)
            .expect("seat 0")
            .position;
        assert!(
            moved.x > start.x,
            "a held stick left the cursor at {moved:?}, where it started"
        );
        assert!(
            (moved.y - start.y).abs() < 0.001,
            "pushing sideways moved the cursor vertically, to {moved:?}"
        );

        let layout = headless_layout();
        let landed_on_a_centre = layout
            .targets()
            .into_iter()
            .any(|(_, rect)| rect.center().distance(moved) < 0.5);
        assert!(
            !landed_on_a_centre,
            "the cursor snapped to a target centre at {moved:?} instead of roaming"
        );
    }

    /// A d-pad edge lands on a portrait. A d-pad press arrives with `analog` at
    /// rest.
    #[test]
    fn a_d_pad_edge_snaps_to_the_next_portrait() {
        let mut app = screen();
        app.init_resource::<ambition_platformer2d::input::MenuControlFrame>();
        app.update();

        app.world_mut()
            .resource_mut::<ambition_platformer2d::input::MenuControlFrame>()
            .right = true;
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_millis(16));
        app.update();

        let landed = app
            .world()
            .resource::<SelectCursors>()
            .seat(0)
            .expect("seat 0")
            .position;
        let layout = headless_layout();
        let nearest = layout
            .targets()
            .into_iter()
            .map(|(_, rect)| rect.center().distance(landed))
            .fold(f32::INFINITY, f32::min);
        assert!(
            nearest < 0.5,
            "a d-pad press left the cursor at {landed:?}, {nearest:.1}px from the \
             nearest target centre — a digital direction must walk the grid \
             target to target"
        );
    }

    /// A stick flick never snaps, even on the edge frame.
    ///
    /// The analog repeat machinery emits a direction edge from a deflected
    /// stick, so on the flick frame both `right` and `analog` are live. A hand
    /// on the stick is a pointer.
    #[test]
    fn a_stick_flick_does_not_snap_even_though_it_also_fires_a_direction_edge() {
        let mut app = screen();
        app.init_resource::<ambition_platformer2d::input::MenuControlFrame>();
        app.update();

        let start = app
            .world()
            .resource::<SelectCursors>()
            .seat(0)
            .expect("seat 0")
            .position;

        // What a real stick sends on the frame it crosses the edge threshold.
        {
            let mut frame = app
                .world_mut()
                .resource_mut::<ambition_platformer2d::input::MenuControlFrame>();
            frame.right = true;
            frame.analog = Vec2::X;
        }
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_millis(16));
        app.update();

        let landed = app
            .world()
            .resource::<SelectCursors>()
            .seat(0)
            .expect("seat 0")
            .position;
        let layout = headless_layout();
        let nearest = layout
            .targets()
            .into_iter()
            .map(|(_, rect)| rect.center().distance(landed))
            .fold(f32::INFINITY, f32::min);
        assert!(
            nearest >= 0.5,
            "a stick flick snapped the cursor onto a target centre at {landed:?} \
             — the next frame of the same hold then roams away from it, which is \
             the whole complaint"
        );
        assert!(
            landed.x > start.x,
            "the flick moved the cursor nowhere at all, so this arm would pass \
             for a cursor that is simply dead"
        );
    }

    /// A stick keeps moving while held: a second frame travels as far again,
    /// with no repeat timer.
    #[test]
    fn a_stick_held_for_two_frames_travels_twice_as_far() {
        let mut app = screen();
        app.init_resource::<ambition_platformer2d::input::MenuControlFrame>();
        app.update();
        app.world_mut()
            .resource_mut::<ambition_platformer2d::input::MenuControlFrame>()
            .analog = Vec2::X;

        let step = std::time::Duration::from_millis(50);
        let start = app
            .world()
            .resource::<SelectCursors>()
            .seat(0)
            .expect("seat 0")
            .position
            .x;
        app.world_mut().resource_mut::<Time>().advance_by(step);
        app.update();
        let after_one = app
            .world()
            .resource::<SelectCursors>()
            .seat(0)
            .expect("seat 0")
            .position
            .x;
        app.world_mut().resource_mut::<Time>().advance_by(step);
        app.update();
        let after_two = app
            .world()
            .resource::<SelectCursors>()
            .seat(0)
            .expect("seat 0")
            .position
            .x;

        let first = after_one - start;
        let second = after_two - after_one;
        assert!(first > 0.0, "the first frame did not move the cursor");
        assert!(
            (second - first).abs() < first * 0.05,
            "two equal frames travelled {first} then {second} — the cursor is \
             not integrating a held stick"
        );
    }

    /// A held stick builds speed, through the real screen.
    ///
    /// `cursor_ramp_tests` pins the curve; this pins the wiring. A ramp
    /// advanced in the wrong place, or reset each frame, would pass those.
    ///
    /// The position is reset each frame so the measurement is per-frame
    /// travel, not limited by the viewport clamp.
    #[test]
    fn a_stick_held_a_long_time_covers_more_ground_per_frame_than_it_did_at_first() {
        const HOME: f32 = 100.0;
        let mut app = screen();
        app.init_resource::<ambition_platformer2d::input::MenuControlFrame>();
        app.update();
        app.world_mut()
            .resource_mut::<ambition_platformer2d::input::MenuControlFrame>()
            .analog = Vec2::X;

        let mut travel_per_frame = Vec::new();
        for _ in 0..60 {
            {
                let mut cursors = app.world_mut().resource_mut::<SelectCursors>();
                let pointer = cursors.seat_mut(0).expect("seat 0");
                pointer.move_to(Vec2::new(HOME, pointer.position.y));
            }
            app.world_mut()
                .resource_mut::<Time>()
                .advance_by(std::time::Duration::from_millis(16));
            app.update();
            let x = app
                .world()
                .resource::<SelectCursors>()
                .seat(0)
                .expect("seat 0")
                .position
                .x;
            travel_per_frame.push(x - HOME);
        }

        let early = travel_per_frame[1];
        let late = travel_per_frame[travel_per_frame.len() - 1];
        assert!(early > 0.0, "the cursor never moved at all");
        assert!(
            late > early * 1.5,
            "after a second of holding, a frame still travels {late:.2}px against \
             the opening {early:.2}px — the ramp is not reaching the screen"
        );

        // Letting go resets the ramp; otherwise the next push starts at speed.
        app.world_mut()
            .resource_mut::<ambition_platformer2d::input::MenuControlFrame>()
            .analog = Vec2::ZERO;
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_millis(16));
        app.update();
        app.world_mut()
            .resource_mut::<ambition_platformer2d::input::MenuControlFrame>()
            .analog = Vec2::X;
        {
            let mut cursors = app.world_mut().resource_mut::<SelectCursors>();
            let pointer = cursors.seat_mut(0).expect("seat 0");
            pointer.move_to(Vec2::new(HOME, pointer.position.y));
        }
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_millis(16));
        app.update();
        let after_release = app
            .world()
            .resource::<SelectCursors>()
            .seat(0)
            .expect("seat 0")
            .position
            .x
            - HOME;
        assert!(
            (after_release - early).abs() < early * 0.05,
            "the push after a release travelled {after_release:.2}px against an \
             opening {early:.2}px — it inherited the speed of the last sweep"
        );
    }

    fn finger(app: &mut App, id: u64, phase: TouchPhase, at: Vec2) {
        app.world_mut()
            .resource_mut::<Messages<TouchInput>>()
            .write(TouchInput {
                phase,
                position: at,
                window: Entity::PLACEHOLDER,
                force: None,
                id,
            });
    }

    fn headless_layout() -> SelectLayout {
        SelectLayout::for_viewport(None, SmashRoster::default().cell_count())
    }

    /// Where one placed token is sitting, asked of the same derivation the
    /// screen draws and hit-tests with.
    fn placed_token(app: &App, layout: &SelectLayout, slot: usize) -> HitRect {
        token_rect(
            layout,
            app.world().resource::<SmashSelect>(),
            app.world().resource::<SmashRoster>(),
            slot,
        )
        .expect("a participating slot on this page owns a token")
    }

    fn token_of_slot_zero(app: &App, layout: &SelectLayout) -> HitRect {
        placed_token(app, layout, 0)
    }

    /// A finger plays this screen: tap the token, tap a portrait. A finger
    /// has no hover state.
    #[test]
    fn a_finger_moves_the_cursor_and_chooses_a_fighter() {
        let mut app = screen();
        app.world_mut()
            .resource_mut::<SmashSelect>()
            .set_occupant(&crate::smash_pack::PACK.prepared(), 0, SlotOccupant::Controller { device: 0 });

        let layout = headless_layout();
        let token = token_of_slot_zero(&app, &layout);
        let portrait = layout.portrait(1).expect("the default roster draws a grid");

        // A frame with nothing touching, so the cursor's initial placement is
        // done before the finger arrives.
        app.update();
        assert_ne!(
            app.world()
                .resource::<SelectCursors>()
                .seat(0)
                .expect("seat 0")
                .position,
            token.center(),
            "the cursor already sat on the token, so this test cannot see a \
             finger move it"
        );

        finger(&mut app, 7, TouchPhase::Started, token.center());
        app.update();
        assert_eq!(
            app.world()
                .resource::<SelectCursors>()
                .seat(0)
                .expect("seat 0")
                .position,
            token.center(),
            "a finger on slot 0's token did not move the cursor to it"
        );
        assert_eq!(
            app.world()
                .resource::<SelectCursors>()
                .seat(0)
                .expect("seat 0")
                .carrying,
            Some(0),
            "the touch press never reached the screen's click arbitration"
        );

        // Lifting without travelling is the first half of a two-tap place,
        // not a drop (as for a pad's pick-up).
        finger(&mut app, 7, TouchPhase::Ended, token.center());
        app.update();
        assert_eq!(
            app.world()
                .resource::<SelectCursors>()
                .seat(0)
                .expect("seat 0")
                .carrying,
            Some(0),
            "lifting the finger put the token straight back down"
        );

        finger(&mut app, 8, TouchPhase::Started, portrait.center());
        app.update();
        assert_eq!(
            app.world()
                .resource::<SelectCursors>()
                .seat(0)
                .expect("seat 0")
                .position,
            portrait.center(),
            "the second tap did not move the cursor onto the portrait"
        );
        assert_eq!(
            app.world().resource::<SmashSelect>().slot(0).pick,
            Some(SlotPick::Fighter(1)),
            "a finger tapped a portrait and the slot did not take that fighter"
        );
    }

    /// Dragging needs the release edge. When it fires, the touch is gone from
    /// `Touches::iter`, so a driver that reads only fingers still down misses it.
    #[test]
    fn a_finger_can_drag_a_token_onto_a_portrait_in_one_stroke() {
        let mut app = screen();
        app.world_mut()
            .resource_mut::<SmashSelect>()
            .set_occupant(&crate::smash_pack::PACK.prepared(), 0, SlotOccupant::Controller { device: 0 });

        let layout = headless_layout();
        let token = token_of_slot_zero(&app, &layout);
        let portrait = layout.portrait(0).expect("the default roster draws a grid");

        finger(&mut app, 3, TouchPhase::Started, token.center());
        app.update();
        finger(&mut app, 3, TouchPhase::Moved, portrait.center());
        app.update();
        assert_eq!(
            app.world()
                .resource::<SelectCursors>()
                .seat(0)
                .expect("seat 0")
                .carrying,
            Some(0),
            "the token came out of the cursor's hand part-way through the drag"
        );

        finger(&mut app, 3, TouchPhase::Ended, portrait.center());
        app.update();
        assert_eq!(
            app.world().resource::<SmashSelect>().slot(0).pick,
            Some(SlotPick::Fighter(0)),
            "the finger let go over a portrait and the token did not land on it"
        );
        assert_eq!(
            app.world()
                .resource::<SelectCursors>()
                .seat(0)
                .expect("seat 0")
                .carrying,
            None,
            "the drag ended with the token still in hand"
        );
    }

    /// A second finger on nobody's token is not a second cursor.
    ///
    /// One person drags a token and a stray finger lands on a portrait. The
    /// cursor stays with the driving finger and the stray press does nothing.
    ///
    /// The intruder gets the lower id on purpose: Android recycles pointer ids,
    /// so "lowest id wins" would fail here.
    #[test]
    fn a_second_finger_neither_moves_the_cursor_nor_clicks() {
        let mut app = screen();
        app.world_mut()
            .resource_mut::<SmashSelect>()
            .set_occupant(&crate::smash_pack::PACK.prepared(), 0, SlotOccupant::Controller { device: 0 });

        let layout = headless_layout();
        let token = token_of_slot_zero(&app, &layout);
        let portrait = layout.portrait(1).expect("the default roster draws a grid");

        finger(&mut app, 5, TouchPhase::Started, token.center());
        app.update();
        assert_eq!(
            app.world()
                .resource::<SelectCursors>()
                .seat(0)
                .expect("seat 0")
                .carrying,
            Some(0),
            "the driving finger never picked the token up"
        );

        finger(&mut app, 2, TouchPhase::Started, portrait.center());
        app.update();
        assert_eq!(
            app.world()
                .resource::<SelectCursors>()
                .seat(0)
                .expect("seat 0")
                .position,
            token.center(),
            "a second finger stole the cursor from the one that was dragging"
        );
        assert_eq!(
            app.world()
                .resource::<SelectCursors>()
                .seat(0)
                .expect("seat 0")
                .carrying,
            Some(0),
            "the second finger's press arbitrated, so the drag let go of the token"
        );
        assert_eq!(
            app.world().resource::<SmashSelect>().slot(0).pick,
            Some(SlotPick::Random),
            "a stray finger committed a fighter nobody chose"
        );
    }
}

#[cfg(test)]
mod page_tests {
    use super::*;

    /// SD-01: the portraits drawn are the portraits the page's input reaches.
    /// On a small window the roster takes more than one page; page 0 draws
    /// only its own cells, and turning the page hides them and draws the next.
    #[test]
    fn only_the_current_pages_portraits_are_drawn() {
        let mut app = App::new();
        app.init_resource::<SmashSelect>();
        app.init_resource::<SmashRoster>().init_resource::<SelectPage>();
        app.add_systems(Update, place_the_screen);
        let mut window = Window::default();
        window.resolution = bevy::window::WindowResolution::new(320, 240);
        app.world_mut().spawn(window);
        let cells = app.world().resource::<SmashRoster>().cell_count();
        let portraits: Vec<Entity> = (0..cells)
            .map(|index| app.world_mut().spawn((Anchored::Portrait(index), Node::default())).id())
            .collect();
        let drawn = |app: &App| -> Vec<usize> {
            portraits
                .iter()
                .enumerate()
                .filter(|(_, entity)| app.world().get::<Node>(**entity).expect("a portrait").display != Display::None)
                .map(|(index, _)| index)
                .collect()
        };
        let range = |page: usize| SelectLayout::paged(Vec2::new(320.0, 240.0), cells, page).page_range();
        assert!(range(0).end < cells, "precondition: the roster ({cells}) takes more than one page at 320x240");

        app.update();
        assert_eq!(drawn(&app), range(0).collect::<Vec<_>>(), "page 0 draws only its own portraits");
        app.world_mut().resource_mut::<SelectPage>().0 = 1;
        app.update();
        assert_eq!(drawn(&app), range(1).collect::<Vec<_>>(), "page 1 hides page 0's portraits");
        app.world_mut().resource_mut::<SelectPage>().0 = 0;
        app.update();
        assert_eq!(drawn(&app), range(0).collect::<Vec<_>>(), "turning back draws page 0 again");
    }

    /// SD-05: each page target the layout offers has a visible arrow at its
    /// rectangle, and the next arrow says which page of how many. With one
    /// page there are no targets and no arrows.
    #[test]
    fn the_page_arrows_are_drawn_where_their_targets_are() {
        let arrows_at = |size: (u32, u32), page: usize| {
            let mut app = App::new();
            app.init_resource::<SmashSelect>();
        app.init_resource::<SmashRoster>().insert_resource(SelectPage(page));
            app.add_systems(Update, place_the_screen);
            let mut window = Window::default();
            window.resolution = bevy::window::WindowResolution::new(size.0, size.1);
            app.world_mut().spawn(window);
            let arrows = [false, true].map(|next| app.world_mut().spawn((Anchored::Page { next }, Node::default())).id());
            let count = app.world_mut().spawn((PageCountLabel, Text::new(String::new()))).id();
            app.update();
            let cells = app.world().resource::<SmashRoster>().cell_count();
            let layout = SelectLayout::paged(Vec2::new(size.0 as f32, size.1 as f32), cells, page);
            let targets: Vec<HitRect> = layout
                .targets()
                .into_iter()
                .filter(|(kind, _)| matches!(kind, SelectTarget::PagePrev | SelectTarget::PageNext))
                .map(|(_, rect)| rect)
                .collect();
            let drawn: Vec<(f32, f32)> = arrows
                .iter()
                .filter_map(|arrow| {
                    let node = app.world().get::<Node>(*arrow).expect("an arrow");
                    (node.display != Display::None).then(|| match (node.left, node.top) {
                        (Val::Px(left), Val::Px(top)) => (left, top),
                        other => panic!("an arrow placed at {other:?}"),
                    })
                })
                .collect();
            let count = app.world().get::<Text>(count).expect("the count").0.clone();
            (targets.iter().map(|rect| (rect.min.x, rect.min.y)).collect::<Vec<_>>(), drawn, count, layout.pages)
        };
        let (targets, drawn, count, pages) = arrows_at((320, 240), 1);
        assert!(pages > 1, "precondition: the roster takes more than one page at 320x240");
        assert_eq!(targets.len(), 2, "control: the layout offers both page targets");
        assert_eq!(drawn, targets, "each arrow is drawn at its target");
        assert_eq!(count, format!("2/{pages}"));
        let (targets, drawn, _, pages) = arrows_at((1280, 720), 0);
        assert_eq!(pages, 1, "precondition: the roster fits one page at 1280x720");
        assert!(targets.is_empty() && drawn.is_empty(), "one page: no targets and no arrows");
    }
}
