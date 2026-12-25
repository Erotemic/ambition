//! The launcher's choice of a card game.
//!
//! The route [`crate::CARDS_ROUTE`] opens here: a tile for each game of
//! [`CardGame::ALL`], and a way out. A game that ends, or that the player
//! leaves, comes back here. `AMBITION_CARD_GAME` (`poker`, `war` or `rummy`) goes to
//! that game's table when the route opens.
//!
//! To add a game: a row of [`CardGame`], and its table in
//! `open_the_game`.

use ambition_platformer2d::asset_manager::platformer_assets::Platformer2dAssetCatalog;
use ambition_platformer2d::game_shell::{ShellCommand, ShellPauseMenu};
use ambition_platformer2d::input::MenuControlFrame;
use ambition_platformer2d::platformer::camera_layers::{ACTIVITY_CAMERA_ORDER, ACTIVITY_UNDER_HUD_CAMERA_ORDER};
use ambition_platformer2d::render::ui_fonts::{UiFontWeight, UiFonts};
use ambition_platformer2d::sfx::{ids, SfxEmitter, SfxMessage, SfxWriter};
use bevy::prelude::*;
use bevy_cards::core::Card;

use crate::skin::{display_font, load_image, Room};

/// A card game that the launcher offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardGame {
    Poker,
    War,
    Rummy,
}

impl CardGame {
    pub const ALL: [Self; 3] = [Self::Poker, Self::War, Self::Rummy];

    /// The name that `AMBITION_CARD_GAME` takes.
    pub fn key(self) -> &'static str {
        match self {
            Self::Poker => "poker",
            Self::War => "war",
            Self::Rummy => "rummy",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Poker => "Texas Hold'em",
            Self::War => "War",
            Self::Rummy => "Rummy",
        }
    }

    fn about(self) -> &'static str {
        match self {
            Self::Poker => "Bet, bluff and read the table at the saloon",
            Self::War => "Turn up a card. The highest takes them all",
            Self::Rummy => "Draw, throw, and lay down sets and runs before the rest",
        }
    }

    /// The cards on its tile.
    fn fan(self) -> &'static str {
        match self {
            Self::Poker => "Ts Js Qs Ks As",
            Self::War => "Kh Ks",
            Self::Rummy => "7h 8h 9h",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|game| game.key().eq_ignore_ascii_case(key.trim()))
    }

    /// The game that the environment names.
    pub(crate) fn asked_for() -> Option<Self> {
        let key = std::env::var("AMBITION_CARD_GAME").ok().filter(|key| !key.trim().is_empty())?;
        let game = Self::from_key(&key);
        if game.is_none() {
            warn!("cards: AMBITION_CARD_GAME={key} is none of {:?}", Self::ALL.map(Self::key));
        }
        game
    }
}

/// The choice, while the route shows it.
#[derive(Resource, Debug, Default)]
pub struct GameChoice {
    /// The chosen place: a game of [`CardGame::ALL`], or after them the way
    /// out.
    pub place: usize,
    /// The tile that a press of up from the way out goes back to.
    above: usize,
    /// The game that the player took: the route opens its table.
    pub(crate) taken: Option<CardGame>,
}

/// Three tiles fit side by side in a view of four by three.
const TILE_WIDTH: f32 = 40.0;

/// The place of the way out.
const LEAVE: usize = CardGame::ALL.len();

impl GameChoice {
    /// The choice with `game` marked: where a player who leaves its table
    /// comes back to.
    pub(crate) fn at(game: Option<CardGame>) -> Self {
        let place = game.and_then(|game| CardGame::ALL.iter().position(|each| *each == game)).unwrap_or(0);
        Self { place, above: place, taken: None }
    }

    /// Move the mark. Whether it moved.
    fn step(&mut self, right: i32, down: i32) -> bool {
        let before = self.place;
        if self.place == LEAVE {
            if down < 0 || right != 0 {
                self.place = self.above;
            }
        } else if down > 0 {
            (self.above, self.place) = (self.place, LEAVE);
        } else {
            self.place = (self.place as i32 + right).rem_euclid(LEAVE as i32) as usize;
        }
        self.place != before
    }
}

/// Everything that the choice draws.
#[derive(Component)]
pub(crate) struct ChoiceScene;

#[derive(Component)]
pub(crate) struct ChoiceCamera;

/// A thing to choose, by its place.
#[derive(Component, Clone, Copy)]
pub(crate) struct Place(usize);

const GOLD: Color = Color::srgb(0.96, 0.78, 0.36);
const CREAM: Color = Color::srgb(0.97, 0.93, 0.8);
const FELT: Color = Color::srgba(0.05, 0.2, 0.13, 0.94);
const WOOD: Color = Color::srgb(0.32, 0.18, 0.09);

/// Draw the choice while there is one, and remove it with it.
pub(crate) fn show_the_choice(
    mut commands: Commands,
    choice: Option<Res<GameChoice>>,
    scene: Query<Entity, With<ChoiceScene>>,
    (server, catalog, fonts): (Option<Res<AssetServer>>, Option<Res<Platformer2dAssetCatalog>>, Option<Res<Assets<Font>>>),
    ui_fonts: Option<Res<UiFonts>>,
) {
    if choice.is_none() {
        for entity in &scene {
            commands.entity(entity).despawn();
        }
        return;
    }
    if !scene.is_empty() {
        return;
    }
    let image = |name: &str| server.as_deref().and_then(|server| load_image(server, catalog.as_deref(), name));
    let words = ui_fonts.map_or_else(TextFont::default, |fonts| fonts.text_font(16.0, UiFontWeight::Regular));
    // The font asset type exists only where text is drawn.
    let display = fonts.and(server.as_deref()).and_then(|server| display_font(server, catalog.as_deref()));
    let title = |size: f32| TextFont {
        font: display.clone().map_or_else(|| words.font.clone(), FontSource::Handle),
        font_size: FontSize::VMin(size),
        ..default()
    };
    let plain = |size: f32| TextFont { font_size: FontSize::VMin(size), ..words.clone() };

    let camera = commands
        .spawn((
            ChoiceScene,
            ChoiceCamera,
            Name::new("card game choice camera"),
            Camera2d,
            Camera {
                order: ACTIVITY_UNDER_HUD_CAMERA_ORDER,
                clear_color: ClearColorConfig::Custom(Color::srgb(0.1, 0.05, 0.03)),
                ..default()
            },
            // Only the interface.
            bevy::camera::visibility::RenderLayers::none(),
        ))
        .id();
    let root = commands
        .spawn((
            ChoiceScene,
            Name::new("card game choice"),
            UiTargetCamera(camera),
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: Val::VMin(3.5),
                overflow: Overflow::clip(),
                ..default()
            },
        ))
        .id();
    commands.entity(root).with_children(|root| {
        if let Some(room) = image(Room::Saloon.file()) {
            // The picture covers the view at every shape, and keeps its own.
            root.spawn((
                Node { position_type: PositionType::Absolute, min_width: Val::Percent(100.0), min_height: Val::Percent(100.0), aspect_ratio: Some(2400.0 / 1400.0), ..default() },
                ImageNode { image: room, color: Color::srgb(0.42, 0.38, 0.36), ..default() },
            ));
        }
        root.spawn((Text::new("Choose a game"), title(7.0), TextColor(GOLD), TextShadow::default()));
        let cards = image("cards");
        root.spawn(Node { column_gap: Val::VMin(5.0), ..default() }).with_children(|tiles| {
            for (place, game) in CardGame::ALL.into_iter().enumerate() {
                tiles
                    .spawn((
                        Place(place),
                        Button,
                        Name::new(game.title()),
                        Node {
                            width: Val::VMin(TILE_WIDTH),
                            height: Val::VMin(56.0),
                            padding: UiRect::all(Val::VMin(2.5)),
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::FlexEnd,
                            row_gap: Val::VMin(1.5),
                            border: UiRect::all(Val::VMin(0.8)),
                            border_radius: BorderRadius::all(Val::VMin(2.5)),
                            ..default()
                        },
                        BackgroundColor(FELT),
                        BorderColor::all(WOOD),
                    ))
                    .with_children(|tile| {
                        if let Some(cards) = &cards {
                            fan(tile, game, cards);
                        }
                        tile.spawn((Text::new(game.title()), title(3.9), TextColor(CREAM)));
                        tile.spawn((
                            Text::new(game.about()),
                            plain(2.5),
                            TextColor(CREAM.with_alpha(0.85)),
                            TextLayout::justify(Justify::Center),
                        ));
                    });
            }
        });
        root.spawn((
            Place(LEAVE),
            Button,
            Name::new("Leave the table"),
            Node {
                padding: UiRect::axes(Val::VMin(5.0), Val::VMin(1.6)),
                border: UiRect::all(Val::VMin(0.6)),
                border_radius: BorderRadius::all(Val::VMin(1.6)),
                ..default()
            },
            BackgroundColor(FELT),
            BorderColor::all(WOOD),
            children![(Text::new("Leave"), title(3.2), TextColor(CREAM))],
        ));
    });
}

/// The game's cards, held in a fan at the top of its tile.
fn fan(tile: &mut ChildSpawnerCommands, game: CardGame, cards: &Handle<Image>) {
    let hand = Card::parse_list(game.fan()).expect("the cards of a tile are cards");
    let middle = (hand.len() as f32 - 1.0) / 2.0;
    // Two cards cross, and more spread, inside the tile.
    let (apart, turn): (f32, f32) = match hand.len() {
        2 => (11.0, 0.3),
        3 => (7.0, 0.16),
        _ => (4.2, 0.12),
    };
    for (index, card) in hand.into_iter().enumerate() {
        let from_middle = index as f32 - middle;
        let (width, height) = (17.0, 23.8);
        tile.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::VMin((TILE_WIDTH - 1.6 - width) / 2.0 + from_middle * apart),
                top: Val::VMin(6.0 + from_middle * from_middle * apart * turn * 0.5),
                width: Val::VMin(width),
                height: Val::VMin(height),
                ..default()
            },
            UiTransform::from_rotation(Rot2::radians(from_middle * turn)),
            ImageNode { image: cards.clone(), rect: Some(bevy_cards::skin::face_rect(card, crate::skin::FACE_CELL, crate::skin::FACE_GAP)), ..default() },
        ));
    }
}

/// Read the player's menu presses and pointer, and mark the chosen place.
#[allow(clippy::too_many_arguments)]
pub(crate) fn choose(
    choice: Option<ResMut<GameChoice>>,
    shell_menu: Option<Res<ShellPauseMenu>>,
    mut menu: Option<ResMut<MenuControlFrame>>,
    pointed: Query<(&Place, &Interaction), Changed<Interaction>>,
    mut places: Query<(&Place, &mut BorderColor, &mut UiTransform)>,
    mut cameras: Query<&mut Camera, With<ChoiceCamera>>,
    mut shell: MessageWriter<ShellCommand>,
    mut sfx: SfxWriter,
) {
    let Some(mut choice) = choice else { return };
    // A menu above the choice draws on the HUD camera.
    let under = shell_menu.is_some_and(|menu| menu.open);
    let order = if under { ACTIVITY_UNDER_HUD_CAMERA_ORDER } else { ACTIVITY_CAMERA_ORDER };
    for mut camera in &mut cameras {
        if camera.order != order {
            camera.order = order;
        }
    }
    for (place, mut edge, mut pose) in &mut places {
        let marked = place.0 == choice.place;
        edge.set_if_neq(BorderColor::all(if marked { GOLD } else { WOOD }));
        pose.set_if_neq(UiTransform::from_scale(Vec2::splat(if marked { 1.05 } else { 1.0 })));
    }
    if under || choice.taken.is_some() {
        return;
    }
    let press = menu.as_deref().copied().unwrap_or_default();
    let mut select = press.select;
    let mut moved = choice.bypass_change_detection().step(i32::from(press.right) - i32::from(press.left), i32::from(press.down) - i32::from(press.up));
    for (place, interaction) in &pointed {
        if *interaction != Interaction::None {
            moved |= choice.place != place.0;
            choice.place = place.0;
            select |= *interaction == Interaction::Pressed;
        }
    }
    let sound = if press.back || press.start || (select && choice.place == LEAVE) {
        shell.write(ShellCommand::QuitToHome);
        // The launcher can be there in this same frame. It must not take the
        // press that left the card games as a choice of its own.
        if let Some(menu) = menu.as_deref_mut() {
            *menu = MenuControlFrame::default();
        }
        ids::UI_MENU_BACK
    } else if select {
        choice.taken = Some(CardGame::ALL[choice.place]);
        ids::UI_MENU_ACCEPT
    } else if moved {
        ids::UI_MENU_MOVE
    } else {
        return;
    };
    sfx.write(SfxMessage::PlayWithGain { id: sound, emitter: SfxEmitter::Global, gain: 1.0 });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mark_goes_round_the_games_and_down_to_the_way_out() {
        let mut choice = GameChoice::at(Some(CardGame::War));
        assert_eq!(choice.place, 1);
        assert!(choice.step(1, 0) && choice.step(1, 0) && choice.place == 0);
        assert!(choice.step(1, 0) && choice.place == 1);
        assert!(!choice.step(0, -1));
        assert!(choice.step(0, 1) && choice.place == LEAVE);
        assert!(!choice.step(0, 1));
        assert!(choice.step(0, -1) && choice.place == 1, "up goes back to the tile");
    }

    #[test]
    fn each_game_has_its_key_and_its_cards() {
        for game in CardGame::ALL {
            assert_eq!(CardGame::from_key(game.key()), Some(game));
            assert!(Card::parse_list(game.fan()).is_some());
        }
        assert_eq!(CardGame::from_key("bridge"), None);
    }
}
