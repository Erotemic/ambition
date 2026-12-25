//! The table as drawn: the room, the table, the seats, the cards and the
//! chips, and how each presented beat moves them.

use bevy::camera::visibility::RenderLayers;
use bevy::camera::{ClearColorConfig, ScalingMode};
use bevy::prelude::*;
use bevy::sprite::{Anchor, BorderRect, SliceScaleMode, SpriteImageMode, TextureSlicer};
use bevy::text::{Justify, TextBounds};
use bevy_poker_core::{ActionKind, Card, Chips, PokerEvent, Seat};

use crate::director::Presented;
use crate::layout::{depth, TableLayout, CARD_SIZE};
use crate::motion::{Ease, Flip, Motion, PresentationClock, Pulse, RestScale};
use crate::session::{CardSession, CardSessionSpec, ViewSpec, PresenterSpec, StartCardSession, TableGame};
use crate::skin::{CardFaces, TableSkin};
use crate::view::{Beat, PileBeat, TableView};
use crate::viewer::{InView, TableCameraOrder, TableViewer};
use crate::{TableAudioCue, TableReaction, ReactionKind, SeatSpeech, TableOwned};

/// The table's camera.
#[derive(Component)]
pub struct TableCamera;

/// The table camera's lens: the layout's frame, and more on the longer side
/// until the layout is fitted to the view.
pub(crate) fn table_projection(frame: Vec2) -> Projection {
    Projection::Orthographic(OrthographicProjection {
        scaling_mode: ScalingMode::AutoMin { min_width: frame.x, min_height: frame.y },
        ..OrthographicProjection::default_2d()
    })
}

/// A thing placed from its viewer's layout: placed when the table opens, and
/// again when the layout changes (when the view's size changes).
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub(crate) enum Spot {
    Backdrop,
    Glow,
    Table,
    RailFront,
    Deck(u8),
    /// At the deck until the first hand; then at the button's seat.
    DealerButton,
    Seat(Seat),
    Nameboard { edge: bool },
    Plate(Seat),
    TurnGlow(Seat),
    Pile(PileKind),
    /// A seat's own pile of cards.
    CardPile(Seat),
    /// A back of the stock, in a game of hands.
    Stock(u8),
    BetLabel(Seat),
    PotLabel,
    HandRibbon,
    HandLine,
    Result,
}

impl Spot {
    /// Where the thing goes in `layout`, and the size its sprite is drawn at
    /// (`None`: as it is).
    pub(crate) fn place(self, layout: &TableLayout, skin: &TableSkin) -> (Transform, Option<Vec2>) {
        let at = |p: Vec2, z: f32| Transform::from_xyz(p.x, p.y, z);
        let seat = |s: Seat| &layout.seats[s];
        match self {
            Spot::Backdrop => {
                // It covers the frame: a frame larger than the room shows
                // the room larger.
                let cover = (layout.frame / skin.backdrop_size.max(Vec2::ONE)).max_element().max(1.0);
                (at(Vec2::ZERO, depth::BACKDROP), Some(skin.backdrop_size * cover))
            }
            // Warm light pooled over the table.
            Spot::Glow => (at(layout.felt_center + Vec2::Y * 60.0, depth::BACKDROP_DRESSING), Some(Vec2::new(2300.0, 1100.0) * layout.table_stretch())),
            Spot::Table => (at(layout.felt_center, depth::TABLE), Some(skin.table_size * layout.table_stretch())),
            Spot::RailFront => (at(layout.felt_center, depth::RAIL_FRONT), Some(skin.table_size * layout.table_stretch())),
            Spot::Deck(i) => {
                let mut pose = layout.deck_pose();
                pose.translation += Vec3::new(i as f32 * 1.5, i as f32 * 2.0, i as f32 * 0.01);
                (pose, None)
            }
            Spot::DealerButton => (at(layout.deck - Vec2::Y * 60.0, depth::CHIPS + 4.0), None),
            Spot::Seat(s) => (at(seat(s).anchor, seat(s).depth), None),
            Spot::Nameboard { edge } => {
                let board = layout.hero_board.unwrap_or_default();
                let (grow, z) = if edge { (8.0, depth::PLATES - 3.0) } else { (0.0, depth::PLATES - 2.0) };
                (at(board.center(), z), Some(board.size() + Vec2::splat(grow)))
            }
            Spot::Plate(s) => (at(seat(s).plate, depth::PLATES), Some(layout.plate_size)),
            Spot::TurnGlow(s) => (at(seat(s).plate, depth::PLATES - 1.0), None),
            Spot::Pile(kind) => {
                let p = match kind {
                    PileKind::Stack(s) => seat(s).stack,
                    PileKind::Bet(s) => seat(s).bet,
                    PileKind::Pot => layout.pot,
                };
                (at(p, depth::CHIPS), None)
            }
            Spot::CardPile(s) => (layout.pile_pose(s), None),
            Spot::Stock(i) => {
                let mut pose = layout.stock_pose();
                pose.translation += Vec3::new(f32::from(i) * -2.0, f32::from(i) * 3.0, f32::from(i) * 0.1);
                (pose, None)
            }
            Spot::BetLabel(s) => (at(seat(s).bet - Vec2::Y * 38.0, depth::CHIPS + 20.0), None),
            Spot::PotLabel => (at(layout.pot_label, depth::CHIPS + 20.0), None),
            // Between the board and the hero's cards, from the cards' outer
            // edge toward the middle: clear of its character, of the board
            // and of the action bar.
            Spot::HandRibbon => (at(layout.hero_hand_line().0, depth::FLYING - 6.0), None),
            Spot::HandLine => {
                let (p, rightward) = layout.hero_hand_line();
                let inset = if rightward { HAND_RIBBON_PAD.x } else { -HAND_RIBBON_PAD.x };
                (at(p + Vec2::X * inset, depth::FLYING - 4.0), None)
            }
            // It crosses the felt and the tops of the hero's cards.
            Spot::Result => (at(Vec2::new(layout.board[2].x, layout.board[2].y - CARD_SIZE.y * 0.5 - 40.0), depth::FLYING - 6.0), None),
        }
    }

    /// The pose and size for spawning the thing.
    fn spawn(self, layout: &TableLayout, skin: &TableSkin) -> (Self, Transform) {
        (self, self.place(layout, skin).0)
    }
}

/// A card at rest where its slot and its state put it.
pub(crate) fn card_rest(layout: &TableLayout, card: &TableCard) -> Transform {
    match card.slot {
        CardSlot::Board(slot) => layout.board_card(slot),
        CardSlot::Hole { seat, index } if card.face_up => layout.shown_card(seat, index),
        CardSlot::Hole { seat, index } => layout.seat_card(seat, index),
        CardSlot::Laid { seat, index } => layout.laid_card(seat, index),
        CardSlot::Held(held) => layout.held_pose(held),
        CardSlot::Thrown(index) => layout.thrown_pose(index),
    }
}

/// Place each viewer's things again when its layout changes: what is at
/// rest moves to its new place, and what is on its way there goes to it.
/// Things on their way out (folded and swept cards) and in the air (chips)
/// finish as they are.
#[allow(clippy::type_complexity)]
pub(crate) fn place_by_layout(
    skin: Option<Res<TableSkin>>,
    viewers: Query<(Entity, &TableLayout), (With<TableViewer>, Changed<TableLayout>)>,
    mut spots: Query<(&Spot, &InView, &mut Transform, Option<&mut Sprite>, Option<&ButtonAt>, Option<&mut SeatPresenter>, Option<&mut Motion>)>,
    mut cards: Query<(&TableCard, &InView, &mut Transform, Option<&mut Motion>), Without<Spot>>,
) {
    let Some(skin) = skin else { return };
    let changed: Vec<(Entity, &TableLayout)> = viewers.iter().collect();
    if changed.is_empty() {
        return;
    }
    let layout_of = |in_view: &InView| changed.iter().find(|(v, _)| *v == in_view.0).map(|(_, l)| *l);
    for (spot, in_view, mut transform, sprite, button_at, presenter, motion) in &mut spots {
        let Some(layout) = layout_of(in_view) else { continue };
        let (mut pose, size) = spot.place(layout, &skin);
        if let (Spot::DealerButton, Some(at)) = (spot, button_at) {
            let p = layout.seats[at.0].button;
            pose.translation = p.extend(pose.translation.z);
        }
        if let (Spot::Seat(seat), Some(mut presenter)) = (spot, presenter) {
            let s = &layout.seats[*seat];
            presenter.facing = s.facing;
            presenter.scale = s.scale;
            // A medallion is drawn at its root's scale; a host's character
            // reads the presenter's.
            if presenter.key.is_empty() {
                transform.scale = Vec3::splat(s.scale);
            }
        }
        if let (Some(mut sprite), Some(size)) = (sprite, size) {
            sprite.custom_size = Some(size);
        }
        // Each thing keeps its depth: a line over its ribbon shares its spot.
        let target = match motion {
            Some(motion) => &mut motion.into_inner().to,
            None => transform.into_inner(),
        };
        target.translation = pose.translation.truncate().extend(target.translation.z);
    }
    for (card, in_view, mut transform, motion) in &mut cards {
        let Some(layout) = layout_of(in_view) else { continue };
        let rest = card_rest(layout, card);
        match motion {
            Some(motion) if motion.on_arrive == crate::motion::OnArrive::Despawn => {}
            Some(mut motion) => motion.to = rest,
            None => *transform = rest,
        }
    }
}

/// A seat's presentation anchor: a host draws its character as children of
/// this entity, whose transform is the seat's anchor.
#[derive(Component, Clone, Debug)]
pub struct SeatPresenter {
    pub seat: Seat,
    pub key: String,
    /// The character faces right (+1) or left (-1).
    pub facing: f32,
    pub scale: f32,
}

/// Where a card belongs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CardSlot {
    Hole { seat: Seat, index: usize },
    Board(usize),
    /// The `index`th card that the seat laid in this round of a game of piles.
    Laid { seat: Seat, index: usize },
    /// A card of a hand, in a game of hands.
    Held(crate::hands::Held),
    /// The `index`th of the thrown cards that are drawn.
    Thrown(usize),
}

/// A physical card on the table.
#[derive(Component, Clone, Copy, Debug)]
pub struct TableCard {
    pub slot: CardSlot,
    pub face: Option<Card>,
    pub face_up: bool,
}

/// Text and marks drawn on a plain card face, hidden while it is face down.
#[derive(Component)]
pub struct FaceMark;

/// Where chips sit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PileKind {
    Stack(Seat),
    Bet(Seat),
    Pot,
}

/// Chips drawn at one place. `shown` is what is drawn, which lags the table
/// until chips in flight land.
#[derive(Component, Clone, Copy, Debug)]
pub struct ChipPile {
    pub kind: PileKind,
    pub shown: Chips,
    pub drawn: Option<Chips>,
}

/// Chips in the air, added to their pile when they land.
#[derive(Component, Clone, Copy, Debug)]
pub struct ChipFlight {
    pub to: PileKind,
    pub amount: Chips,
}

/// Fades a sprite's alpha to 0 over `duration` presentation seconds.
#[derive(Component, Clone, Copy, Debug)]
pub struct Fade {
    pub delay: f32,
    pub duration: f32,
    pub elapsed: f32,
}

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Label {
    PlateName(Seat),
    PlateStack(Seat),
    PlateAction(Seat),
    Bet(Seat),
    Pot,
    HeroHand,
    Result,
}

#[derive(Component, Clone, Copy, Debug)]
pub struct Plate(pub Seat);

#[derive(Component, Clone, Copy, Debug)]
pub struct TurnGlow(pub Seat);

#[derive(Component)]
pub struct DealerButton;

#[derive(Component)]
pub struct WinGlow;

/// Drawn over the table, never in depth: a name plate's glow and the like.
/// A spatial table draws these with its 2D camera, over its cards
/// ([`crate::spatial`]); panels (sliced sprites) and text are overlay too.
#[derive(Component, Clone, Copy, Debug)]
pub struct TableOverlay;

/// The dark band behind the result line.
#[derive(Component)]
pub struct ResultRibbon;

/// The ribbon under the hero's hand, in words.
#[derive(Component)]
pub struct HandRibbon;

/// The hand ribbon's margin around its line.
const HAND_RIBBON_PAD: Vec2 = Vec2::new(28.0, 10.0);

#[derive(Component)]
pub struct Bubble {
    pub left: f32,
}

/// Open the table for a new session: the session, and each viewer's
/// presentation of it.
pub(crate) fn open_table(
    mut commands: Commands,
    mut starts: MessageReader<StartCardSession>,
    images: Option<ResMut<Assets<Image>>>,
    skin: Option<Res<TableSkin>>,
    existing: Option<Res<CardSession>>,
    mut clock: ResMut<PresentationClock>,
    #[cfg(feature = "spatial")] mut meshes: Option<ResMut<Assets<Mesh>>>,
) {
    let Some(StartCardSession(spec)) = starts.read().last().cloned() else { return };
    // A table is drawn: an app with no images (a headless tool) cannot open one.
    let Some(mut images) = images else {
        warn!("poker: this app draws no images, so it cannot open a table");
        return;
    };
    if existing.is_some() {
        warn!("poker: a table is already open; close it before opening another");
        return;
    }
    let session = match CardSession::new(spec.clone()) {
        Ok(session) => session,
        Err(error) => {
            error!("poker: could not open the table: {error}");
            return;
        }
    };
    let skin = match skin {
        Some(skin) => skin.clone(),
        None => {
            let skin = crate::skin::placeholder_skin(&mut images);
            commands.insert_resource(skin.clone());
            skin
        }
    };
    clock.speed = spec.speed;
    for (index, view) in spec.viewers.iter().enumerate() {
        #[cfg(feature = "spatial")]
        open_view(&mut commands, &skin, &spec, view, index == 0, meshes.as_deref_mut());
        #[cfg(not(feature = "spatial"))]
        open_view(&mut commands, &skin, &spec, view, index == 0);
    }
    commands.insert_resource(session);
}

/// One viewer's presentation of the table: its entity, its cameras and its
/// scene, all on its own layer.
fn open_view(
    commands: &mut Commands,
    skin: &TableSkin,
    spec: &CardSessionSpec,
    view: &ViewSpec,
    voice: bool,
    #[cfg(feature = "spatial")] meshes: Option<&mut Assets<Mesh>>,
) {
    let hero = view.seat;
    // Until the view's size is known (in the next frame), the design frame.
    let layout = view.layout.clone().unwrap_or_else(|| TableLayout::with_corner(spec.seats.len(), hero, view.corner));
    let placed = |spot: Spot| spot.place(&layout, skin);
    let layer = RenderLayers::layer(view.layer);
    let viewer = commands.spawn_empty().id();
    let owned = (TableOwned, InView(viewer), layer.clone());
    let seen = (InView(viewer), layer.clone());

    let camera = commands
        .spawn((
            owned.clone(),
            TableCamera,
            Camera2d,
            Camera { order: view.camera_order, clear_color: ClearColorConfig::Custom(skin.backdrop_color), ..default() },
            table_projection(layout.frame),
        ))
        .id();
    // In depth: a 3D camera under the 2D one, which becomes the overlay
    // (`spatial::overlay_camera` moves it above).
    #[cfg(feature = "spatial")]
    if view.presentation.is_spatial() {
        match meshes {
            Some(meshes) => crate::spatial::open_spatial(commands, meshes, viewer, view.presentation, &layer, view.camera_order, skin.backdrop_color, layout.frame),
            None => warn!("poker: this app has no meshes, so the table is drawn flat"),
        }
    }
    // A sprite drawn at its spot's size.
    let sized = |spot: Spot, image: &Handle<Image>, color: Color| {
        let (pose, size) = placed(spot);
        (spot, Sprite { image: image.clone(), color, custom_size: size, ..default() }, pose)
    };
    if let Some(backdrop) = &skin.backdrop {
        commands.spawn((owned.clone(), sized(Spot::Backdrop, backdrop, Color::WHITE)));
    }
    commands.spawn((owned.clone(), sized(Spot::Glow, &skin.glow, Color::srgba(1.0, 0.78, 0.45, 0.22))));
    commands.spawn((owned.clone(), sized(Spot::Table, &skin.table, Color::WHITE)));
    if let Some(front) = &skin.rail_front {
        commands.spawn((owned.clone(), sized(Spot::RailFront, front, Color::WHITE)));
    }
    let piles = spec.game != TableGame::Holdem;
    // The deck the dealer deals from.
    for i in (0..3).take_while(|_| !piles) {
        commands.spawn((owned.clone(), skin.back_sprite(), Spot::Deck(i).spawn(&layout, skin)));
    }
    if spec.game == TableGame::Hands {
        for (i, card) in crate::hands::stock_cards().enumerate() {
            commands.spawn((owned.clone(), skin.back_sprite(), card, Spot::Stock(i as u8).spawn(&layout, skin)));
        }
    }
    if !piles {
        spawn_dealer_button(commands, skin, &layout, &owned, &seen);
    }

    for (seat, spec_seat) in spec.seats.iter().enumerate() {
        let s = &layout.seats[seat];
        // Every seat has its character, the human's too.
        match &spec_seat.presenter {
            PresenterSpec::Medallion => {
                commands
                    .spawn((
                        owned.clone(),
                        Sprite { image: skin.glow.clone(), color: spec_seat.color.with_alpha(0.0), custom_size: Some(Vec2::splat(10.0)), ..default() },
                        {
                            let (spot, pose) = Spot::Seat(seat).spawn(&layout, skin);
                            (spot, pose.with_scale(Vec3::splat(s.scale)))
                        },
                        SeatPresenter { seat, key: String::new(), facing: s.facing, scale: s.scale },
                    ))
                    .with_children(|m| {
                        // At the root's scale, the seat's.
                        m.spawn((
                            seen.clone(),
                            Sprite { image: skin.panel.clone(), color: spec_seat.color, custom_size: Some(Vec2::splat(150.0)), ..default() },
                            Transform::from_xyz(0.0, 110.0, 0.0),
                        ));
                        m.spawn((
                            seen.clone(),
                            Text2d::new(spec_seat.name.chars().next().map(String::from).unwrap_or_default()),
                            TextFont { font: skin.display_font.clone(), font_size: 84.0.into(), ..default() },
                            TextColor(Color::srgb(0.12, 0.08, 0.05)),
                            Transform::from_xyz(0.0, 110.0, 0.1),
                        ));
                    });
            }
            PresenterSpec::Host(key) => {
                commands.spawn((
                    owned.clone(),
                    Spot::Seat(seat).spawn(&layout, skin),
                    Visibility::default(),
                    SeatPresenter { seat, key: key.clone(), facing: s.facing, scale: s.scale },
                ));
            }
        }
        if s.hero && layout.hero_board.is_some() {
            // The nameboard: a brass edge and a dark wood face.
            let slicer = || SpriteImageMode::Sliced(TextureSlicer { border: BorderRect::all(skin.panel_border), ..default() });
            for (edge, color) in [(true, skin.palette.plate_edge), (false, skin.palette.plate.with_alpha(1.0))] {
                let (spot, mut sprite, pose) = sized(Spot::Nameboard { edge }, &skin.panel, color);
                sprite.image_mode = slicer();
                commands.spawn((owned.clone(), spot, sprite, pose));
            }
        }
        // A plate on the hero's nameboard fills it, and its action line
        // would fall under the frame. The hero's hand line, its chips and
        // the action bar say the same.
        let action_line = !(s.hero && layout.hero_board.is_some());
        spawn_plate(commands, skin, viewer, &layer, seat, Spot::Plate(seat).spawn(&layout, skin), layout.plate_size, &spec_seat.name, action_line);
        commands.spawn((
            owned.clone(),
            TurnGlow(seat),
            TableOverlay,
            Sprite { image: skin.glow.clone(), color: skin.palette.highlight.with_alpha(0.0), custom_size: Some(Vec2::new(420.0, 210.0)), ..default() },
            Spot::TurnGlow(seat).spawn(&layout, skin),
        ));
        if spec.game == TableGame::Hands {
            continue;
        }
        if piles {
            commands.spawn((
                owned.clone(),
                CardPile { seat, shown: spec_seat.stack as usize, drawn: None, due: 0.0 },
                Spot::CardPile(seat).spawn(&layout, skin),
                Visibility::default(),
            ));
            continue;
        }
        for kind in [PileKind::Stack(seat), PileKind::Bet(seat)] {
            commands.spawn((
                owned.clone(),
                ChipPile { kind, shown: if matches!(kind, PileKind::Stack(_)) { spec_seat.stack } else { 0 }, drawn: None },
                Spot::Pile(kind).spawn(&layout, skin),
                Visibility::default(),
            ));
        }
        commands.spawn((
            owned.clone(),
            Label::Bet(seat),
            Text2d::new(""),
            TextFont { font: skin.display_font.clone(), font_size: 26.0.into(), ..default() },
            TextColor(skin.palette.felt_text),
            Spot::BetLabel(seat).spawn(&layout, skin),
        ));
    }
    commands.spawn((
        owned.clone(),
        ChipPile { kind: PileKind::Pot, shown: 0, drawn: None },
        Spot::Pile(PileKind::Pot).spawn(&layout, skin),
        Visibility::default(),
    ));
    commands.spawn((
        owned.clone(),
        Label::Pot,
        Text2d::new(""),
        TextFont { font: skin.display_font.clone(), font_size: 32.0.into(), ..default() },
        TextColor(skin.palette.felt_text),
        TextLayout::justify(Justify::Center),
        Spot::PotLabel.spawn(&layout, skin),
    ));
    if hero.is_some() {
        // A ribbon fitted to the line keeps it legible where it crosses a
        // card's edge.
        let (_, rightward) = layout.hero_hand_line();
        let (anchor, justify) = if rightward { (Anchor::CENTER_LEFT, Justify::Left) } else { (Anchor::CENTER_RIGHT, Justify::Right) };
        commands.spawn((
            owned.clone(),
            HandRibbon,
            Sprite {
                image: skin.panel.clone(),
                color: skin.palette.plate.with_alpha(0.0),
                custom_size: Some(Vec2::new(300.0, 40.0)),
                image_mode: SpriteImageMode::Sliced(TextureSlicer { border: BorderRect::all(skin.panel_border), ..default() }),
                ..default()
            },
            anchor,
            Spot::HandRibbon.spawn(&layout, skin),
        ));
        commands.spawn((
            owned.clone(),
            Label::HeroHand,
            Text2d::new(""),
            TextFont { font: skin.display_font.clone(), font_size: 26.0.into(), ..default() },
            TextColor(skin.palette.gold),
            anchor,
            Spot::HandLine.spawn(&layout, skin),
            TextLayout::justify(justify),
        ));
    }
    // The result reads over a dark ribbon.
    commands.spawn((
        owned.clone(),
        ResultRibbon,
        Sprite {
            image: skin.panel.clone(),
            color: skin.palette.plate.with_alpha(0.0),
            custom_size: Some(Vec2::new(600.0, 60.0)),
            image_mode: SpriteImageMode::Sliced(TextureSlicer { border: BorderRect::all(skin.panel_border), ..default() }),
            ..default()
        },
        Spot::Result.spawn(&layout, skin),
    ));
    let (spot, mut line) = Spot::Result.spawn(&layout, skin);
    line.translation.z = depth::FLYING - 5.0;
    commands.spawn((
        owned.clone(),
        Label::Result,
        Text2d::new(""),
        TextFont { font: skin.display_font.clone(), font_size: 34.0.into(), ..default() },
        TextColor(skin.palette.gold),
        TextLayout::justify(Justify::Center),
        spot,
        line,
    ));

    let names = spec.seats.iter().map(|s| s.name.clone()).collect();
    let stacks = spec.seats.iter().map(|s| s.stack).collect();
    let mut table = TableView::new(names, stacks, hero);
    table.piles = matches!(spec.game, TableGame::Piles { .. });
    table.laid = vec![0; spec.seats.len()];
    commands.entity(viewer).insert((
        TableOwned,
        TableViewer { seat: hero, layer, camera, voice },
        table,
        layout,
        view.area,
        TableCameraOrder(view.camera_order),
        view.input.clone(),
        crate::input::ReaderMemory::default(),
        crate::ui::BetSize::default(),
        crate::puppet::SeatHands::default(),
        crate::rules::RulesView::default(),
    ));
    if view.hold_to_peek && hero.is_some() {
        commands.entity(viewer).insert(crate::peek::HoldToPeek::default());
    }
    if view.layout.is_none() {
        commands.entity(viewer).insert(crate::viewer::LayoutFit { seats: spec.seats.len(), hero, corner: view.corner, view: None });
    }
}

fn spawn_dealer_button(commands: &mut Commands, skin: &TableSkin, layout: &TableLayout, owned: &(TableOwned, InView, RenderLayers), seen: &(InView, RenderLayers)) {
    let mut button = commands.spawn((
        owned.clone(),
        DealerButton,
        Sprite { image: skin.dealer_button.clone(), custom_size: Some(skin.dealer_button_size), ..default() },
        Spot::DealerButton.spawn(layout, skin),
    ));
    if let Some(label) = &skin.dealer_button_label {
        let label = label.clone();
        button.with_children(|b| {
            b.spawn((
                seen.clone(),
                Text2d::new(label),
                TextFont { font: skin.display_font.clone(), font_size: 24.0.into(), ..default() },
                TextColor(Color::srgb(0.12, 0.1, 0.09)),
                Transform::from_xyz(0.0, 4.0, 0.1),
            ));
        });
    }
}

#[allow(clippy::too_many_arguments)]
fn spawn_plate(commands: &mut Commands, skin: &TableSkin, viewer: Entity, layer: &RenderLayers, seat: Seat, at: (Spot, Transform), size: Vec2, name: &str, action_line: bool) {
    let seen = (InView(viewer), layer.clone());
    commands
        .spawn((
            TableOwned,
            seen.clone(),
            Plate(seat),
            Sprite {
                image: skin.panel.clone(),
                color: skin.palette.plate,
                custom_size: Some(size),
                image_mode: SpriteImageMode::Sliced(TextureSlicer {
                    border: BorderRect::all(skin.panel_border),
                    center_scale_mode: SliceScaleMode::Stretch,
                    sides_scale_mode: SliceScaleMode::Stretch,
                    max_corner_scale: 1.0,
                }),
                ..default()
            },
            at,
        ))
        .with_children(|p| {
            p.spawn((
                seen.clone(),
                Label::PlateName(seat),
                Text2d::new(name.to_owned()),
                TextFont { font: skin.display_font.clone(), font_size: 25.0.into(), ..default() },
                TextColor(skin.palette.plate_text),
                Transform::from_xyz(0.0, 13.0, 0.1),
            ));
            p.spawn((
                seen.clone(),
                Label::PlateStack(seat),
                Text2d::new(""),
                TextFont { font: skin.font.clone(), font_size: 23.0.into(), ..default() },
                TextColor(skin.palette.gold),
                Transform::from_xyz(0.0, -15.0, 0.1),
            ));
            if action_line {
                p.spawn((
                    seen.clone(),
                    Label::PlateAction(seat),
                    Text2d::new(""),
                    TextFont { font: skin.display_font.clone(), font_size: 24.0.into(), ..default() },
                    TextColor(skin.palette.accent),
                    Transform::from_xyz(0.0, -size.y * 0.5 - 18.0, 0.1),
                ));
            }
        });
}

/// Spawn a card with its back up at `pose`.
pub(crate) fn spawn_card(commands: &mut Commands, stage: &Stage, slot: CardSlot, face: Option<Card>, pose: Transform) -> Entity {
    let (skin, layer) = (stage.skin, stage.layer);
    let mut entity = commands.spawn((stage.parts(), TableCard { slot, face, face_up: false }, skin.back_sprite(), pose));
    if let (CardFaces::Plain { pips, .. }, Some(card)) = (&skin.faces, face) {
        let red = card.suit.is_red();
        let ink = if red { Color::srgb(0.7, 0.15, 0.12) } else { Color::srgb(0.11, 0.1, 0.1) };
        let pip = pips[usize::from(card.suit.index())].clone();
        let half = CARD_SIZE * 0.5;
        entity.with_children(|c| {
            for (corner, flip) in [(Vec2::new(-half.x + 22.0, half.y - 28.0), false), (Vec2::new(half.x - 22.0, -half.y + 28.0), true)] {
                let rotation = if flip { Quat::from_rotation_z(std::f32::consts::PI) } else { Quat::IDENTITY };
                c.spawn((
                    layer.clone(),
                    FaceMark,
                    Visibility::Hidden,
                    Text2d::new(card.rank.face()),
                    TextFont { font: skin.display_font.clone(), font_size: 34.0.into(), ..default() },
                    TextColor(ink),
                    Transform::from_xyz(corner.x, corner.y, 0.2).with_rotation(rotation),
                ));
                let below = if flip { Vec2::new(0.0, 30.0) } else { Vec2::new(0.0, -30.0) };
                c.spawn((
                    layer.clone(),
                    FaceMark,
                    Visibility::Hidden,
                    Sprite { image: pip.clone(), custom_size: Some(Vec2::splat(24.0)), ..default() },
                    Transform::from_xyz(corner.x + below.x, corner.y + below.y, 0.2).with_rotation(rotation),
                ));
            }
            c.spawn((
                layer.clone(),
                FaceMark,
                Visibility::Hidden,
                Sprite { image: pip, custom_size: Some(Vec2::splat(64.0)), ..default() },
                Transform::from_xyz(0.0, 0.0, 0.2),
            ));
        });
    }
    entity.id()
}

/// A seat's own pile of cards, face down. `shown` lags the view while cards
/// are on their way back to it.
#[derive(Component, Clone, Copy, Debug)]
pub struct CardPile {
    pub seat: Seat,
    shown: usize,
    drawn: Option<usize>,
    /// Seconds until the cards on their way arrive.
    due: f32,
}

/// The cards of a pile that one drawn card stands for.
const CARDS_EACH: usize = 4;

/// Draw each pile as high as it has cards.
pub(crate) fn draw_card_piles(
    mut commands: Commands,
    clock: Res<PresentationClock>,
    skin: Option<Res<TableSkin>>,
    views: Query<&TableView>,
    mut piles: Query<(Entity, &mut CardPile, &InView, &RenderLayers, Option<&Children>)>,
) {
    let Some(skin) = skin else { return };
    for (entity, mut pile, in_view, layer, children) in &mut piles {
        let Some(seat) = views.get(in_view.0).ok().and_then(|view| view.seats.get(pile.seat)) else { continue };
        if pile.due > 0.0 {
            pile.due -= if clock.finish_all { f32::INFINITY } else { clock.delta };
            continue;
        }
        pile.shown = seat.stack as usize;
        if pile.drawn == Some(pile.shown) {
            continue;
        }
        pile.drawn = Some(pile.shown);
        for child in children.into_iter().flatten() {
            commands.entity(*child).despawn();
        }
        commands.entity(entity).with_children(|stack| {
            for i in 0..pile.shown.div_ceil(CARDS_EACH) {
                let up = i as f32;
                stack.spawn((layer.clone(), skin.back_sprite(), Transform::from_xyz(up * 0.8, up * 3.4, up * 0.01)));
            }
        });
    }
}

/// Show a card's face or back as its flag says.
pub(crate) fn show_card_faces(
    skin: Option<Res<TableSkin>>,
    mut cards: Query<(&TableCard, &mut Sprite, Option<&Children>), Changed<TableCard>>,
    mut marks: Query<&mut Visibility, With<FaceMark>>,
) {
    let Some(skin) = skin else { return };
    for (card, mut sprite, children) in &mut cards {
        let up = card.face_up && card.face.is_some();
        *sprite = match (up, card.face) {
            (true, Some(face)) => skin.face_sprite(face),
            _ => skin.back_sprite(),
        };
        for child in children.into_iter().flatten() {
            if let Ok(mut v) = marks.get_mut(*child) {
                *v = if up { Visibility::Inherited } else { Visibility::Hidden };
            }
        }
    }
}

/// Turn cards over. A card still travelling has its width set by its motion;
/// a card at rest has it set here, from the width it had when the flip began.
pub(crate) fn run_flips(
    clock: Res<PresentationClock>,
    mut flips: Query<(Entity, &mut Flip, &mut TableCard, &mut Transform, Has<Motion>)>,
    mut commands: Commands,
) {
    let delta = if clock.finish_all { f32::INFINITY } else { clock.delta };
    for (entity, mut flip, mut card, mut transform, moving) in &mut flips {
        flip.elapsed = (flip.elapsed + delta).min(flip.delay + flip.duration + 1.0);
        if !flip.swapped && flip.past_midpoint() {
            flip.swapped = true;
            card.face_up = flip.to_face_up;
        }
        if !moving && flip.elapsed >= flip.delay {
            let base = *flip.base_x.get_or_insert(transform.scale.x);
            transform.scale.x = base * flip.width();
        }
        if flip.done() {
            if let (false, Some(base)) = (moving, flip.base_x) {
                transform.scale.x = base;
            }
            commands.entity(entity).remove::<Flip>();
        }
    }
}

pub(crate) fn run_fades(
    mut commands: Commands,
    clock: Res<PresentationClock>,
    mut fades: Query<(Entity, &mut Fade, &mut Sprite)>,
) {
    let delta = if clock.finish_all { f32::INFINITY } else { clock.delta };
    for (entity, mut fade, mut sprite) in &mut fades {
        fade.elapsed = (fade.elapsed + delta).min(fade.delay + fade.duration + 1.0);
        let t = ((fade.elapsed - fade.delay) / fade.duration.max(1e-3)).clamp(0.0, 1.0);
        sprite.color = sprite.color.with_alpha(1.0 - t);
        if t >= 1.0 {
            commands.entity(entity).despawn();
        }
    }
}

/// One viewer's drawing of the beats.
pub(crate) struct Stage<'a> {
    skin: &'a TableSkin,
    viewer: Entity,
    layer: &'a RenderLayers,
    hero: Option<Seat>,
    /// The table's voice: this viewer's drawing sounds and reacts for all.
    voice: bool,
}

impl<'a> Stage<'a> {
    pub(crate) fn of(skin: &'a TableSkin, viewer: Entity, seen_by: &'a TableViewer) -> Self {
        Self { skin, viewer, layer: &seen_by.layer, hero: seen_by.seat, voice: seen_by.voice }
    }

    /// What each thing drawn for the viewer carries.
    fn parts(&self) -> (TableOwned, InView, RenderLayers) {
        (TableOwned, InView(self.viewer), self.layer.clone())
    }

    fn sound(&self, audio: &mut MessageWriter<TableAudioCue>, cue: TableAudioCue) {
        if self.voice {
            audio.write(cue);
        }
    }

    /// A sound later in the beat, as something lands.
    fn sound_after(&self, commands: &mut Commands, cue: TableAudioCue, after: f32) {
        if self.voice {
            commands.spawn((TableOwned, DelayedCue { cue, after }));
        }
    }

    fn react(&self, reactions: &mut MessageWriter<TableReaction>, seat: Seat, kind: ReactionKind) {
        if self.voice {
            reactions.write(TableReaction { seat, kind });
        }
    }
}

/// Move each viewer's things for each presented beat, as its seat sees it.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn draw_beats(
    mut commands: Commands,
    mut beats: MessageReader<Presented>,
    skin: Option<Res<TableSkin>>,
    viewers: Query<(Entity, &TableViewer, &TableView, &TableLayout, &crate::puppet::SeatHands, Has<crate::peek::HoldToPeek>)>,
    mut cards: Query<(Entity, &mut TableCard, &Transform, &InView), (Without<DealerButton>, Without<Gathered>)>,
    mut piles: Query<(&mut ChipPile, &Transform, &InView), Without<TableCard>>,
    mut card_piles: Query<(&mut CardPile, &InView)>,
    mut audio: MessageWriter<TableAudioCue>,
    mut reactions: MessageWriter<TableReaction>,
) {
    let Some(skin) = skin else {
        beats.clear();
        return;
    };
    let presented: Vec<Presented> = beats.read().cloned().collect();
    for (viewer, seen_by, view, layout, hands, hold_to_peek) in &viewers {
        let stage = Stage::of(&skin, viewer, seen_by);
        // The cards laid in this round of a game of piles, those of this frame's
        // beats included: a winner can take a card in the frame that it is laid.
        let mut laid: Vec<Entity> = cards
            .iter()
            .filter(|(_, card, _, v)| v.0 == viewer && matches!(card.slot, CardSlot::Laid { .. }))
            .map(|(entity, ..)| entity)
            .collect();
        for (at, Presented { beat, skipped, .. }) in presented.iter().enumerate() {
            // Fit motions into the beat; a skipped beat shows its result at once.
            let fit = if *skipped { 0.0 } else { 1.0 };
            match &beat.visible_to(stage.hero) {
                Beat::Think { seat, decision } => {
                    stage.react(&mut reactions, *seat, ReactionKind::Considering { deliberation: decision.deliberation });
                }
                Beat::Deal { order } => {
                    let n = order.len();
                    let deck = layout.deck_pose();
                    for round in 0..2 {
                        for (i, (seat, hole)) in order.iter().enumerate() {
                            let delay = (round * n + i) as f32 * 0.09 * fit;
                            let to = layout.seat_card(*seat, round);
                            let face = hole.map(|h| h[round]);
                            let card = spawn_card(&mut commands, &stage, CardSlot::Hole { seat: *seat, index: round }, face, deck);
                            commands.entity(card).insert(Motion::new(deck, to, 0.32 * fit).delay(delay).arc(26.0));
                            // Each card sounds as it lands, not the deal as one. A
                            // skipped deal lands at once: one sound for all of it.
                            if fit > 0.0 || (round == 0 && i == 0) {
                                stage.sound_after(&mut commands, TableAudioCue::Deal { cards: 1 }, delay + 0.3 * fit);
                            }
                            if Some(*seat) == stage.hero && face.is_some() && !hold_to_peek {
                                // The viewer's own cards turn over once both have arrived.
                                let reveal_at = ((2 * n) as f32 * 0.09 + 0.3 + round as f32 * 0.08) * fit;
                                commands.entity(card).insert(Flip::new(true, reveal_at, 0.26 * fit));
                                stage.sound_after(&mut commands, TableAudioCue::Flip, reveal_at + 0.1 * fit);
                            }
                        }
                    }
                    for (seat, _) in order {
                        stage.react(&mut reactions, *seat, ReactionKind::ReceivedCards);
                    }
                }
                Beat::Pile(beat) => match beat {
                    PileBeat::Piles(_) | PileBeat::Round => {}
                    PileBeat::TurnedUp { seat, .. } | PileBeat::LaidDown { seat, .. } => {
                        let (faces, count) = match beat {
                            PileBeat::TurnedUp { card, .. } => (Some(*card), 1),
                            PileBeat::LaidDown { count, .. } => (None, *count),
                            _ => unreachable!(),
                        };
                        // Beats of one frame are all in the view: count back.
                        let before = laid_before(&presented, at, *seat, view.laid[*seat], count);
                        let from = layout.pile_pose(*seat);
                        for i in 0..count {
                            let to = layout.laid_card(*seat, before + i);
                            let delay = i as f32 * 0.09 * fit;
                            let card = spawn_card(&mut commands, &stage, CardSlot::Laid { seat: *seat, index: before + i }, faces, from);
                            laid.push(card);
                            commands.entity(card).insert(Motion::new(from, to, 0.26 * fit).delay(delay).ease(Ease::OutCubic).arc(24.0));
                            stage.sound_after(&mut commands, TableAudioCue::Deal { cards: 1 }, delay + 0.22 * fit);
                            if faces.is_some() {
                                commands.entity(card).insert(Flip::new(true, 0.2 * fit, 0.22 * fit));
                                stage.sound_after(&mut commands, TableAudioCue::Flip, 0.3 * fit);
                            }
                        }
                        stage.react(&mut reactions, *seat, ReactionKind::PlayedCard);
                    }
                    PileBeat::Tied { seats, .. } => {
                        stage.sound(&mut audio, TableAudioCue::Reveal);
                        for seat in seats {
                            stage.react(&mut reactions, *seat, ReactionKind::Revealed { strong: true });
                        }
                    }
                    PileBeat::Took { seat, cards: count } => {
                        // They are looked at, gather, and go to the winner.
                        let look = 0.42 * fit;
                        for (order, card) in laid.drain(..).enumerate() {
                            commands.entity(card).insert(Gathered::After { seconds: look, by: *seat, order, fit });
                        }
                        for (mut pile, _) in card_piles.iter_mut().filter(|(pile, v)| v.0 == viewer && pile.seat == *seat) {
                            pile.due = look + 0.34 * fit;
                        }
                        stage.sound_after(&mut commands, TableAudioCue::Shuffle, look);
                        let big = *count > 2 * layout.seats.len();
                        stage.react(&mut reactions, *seat, ReactionKind::Won { amount: 0, big });
                        for (other, laid) in view.laid.iter().enumerate() {
                            if big && *laid > 1 && other != *seat {
                                stage.react(&mut reactions, other, ReactionKind::Lost);
                            }
                        }
                    }
                    PileBeat::Out { seat } => stage.react(&mut reactions, *seat, ReactionKind::Eliminated),
                    PileBeat::Over { winner } => {
                        stage.sound(&mut audio, TableAudioCue::Win { amount: 0 });
                        stage.react(&mut reactions, *winner, ReactionKind::Won { amount: 0, big: true });
                    }
                    PileBeat::Waits { seats } => {
                        if stage.hero.is_some_and(|hero| seats.contains(&hero)) {
                            audio.write(TableAudioCue::YourTurn);
                        }
                    }
                },
                Beat::Hands(table) => {
                    use crate::hands::HandsNews;
                    if let Some(cue) = crate::hands::news_sound(table.news, table.hands.len()) {
                        stage.sound(&mut audio, cue);
                    }
                    match table.news {
                        HandsNews::Threw(seat) => stage.react(&mut reactions, seat, ReactionKind::PlayedCard),
                        HandsNews::LaidDown(seat) => stage.react(&mut reactions, seat, ReactionKind::Revealed { strong: true }),
                        HandsNews::Won(seat) => stage.react(&mut reactions, seat, ReactionKind::Won { amount: 0, big: true }),
                        HandsNews::Dealt => (0..table.hands.len()).for_each(|seat| stage.react(&mut reactions, seat, ReactionKind::ReceivedCards)),
                        HandsNews::Drew(_) | HandsNews::Nothing => {}
                    }
                    if matches!(table.ask, Some((_, crate::hands::HandAsk::Draw))) {
                        audio.write(TableAudioCue::YourTurn);
                    }
                }
                Beat::Turn(legal) => {
                    if Some(legal.seat) == stage.hero {
                        // The cue for the viewer whose turn it is, from its own
                        // drawing: the voice may be another viewer's.
                        audio.write(TableAudioCue::YourTurn);
                    }
                    // A human's character weighs it up while the human decides:
                    // the same look for every hand.
                    stage.react(&mut reactions, legal.seat, ReactionKind::Considering { deliberation: 0.6 });
                }
                Beat::Event(event) => match event {
                    PokerEvent::HandStarted { button: b, .. } => {
                        // Sweep last hand's cards back to the dealer.
                        let deck = layout.deck_pose();
                        for (i, (entity, _, transform, _)) in cards.iter().filter(|c| c.3 .0 == viewer).enumerate() {
                            commands
                                .entity(entity)
                                .insert(Motion::new(*transform, deck, 0.35 * fit).delay(i as f32 * 0.02 * fit).arc(10.0).then_despawn());
                        }
                        let _ = b;
                        stage.sound(&mut audio, TableAudioCue::Shuffle);
                    }
                    PokerEvent::BlindPosted { seat, amount, .. } => {
                        move_chips(&mut commands, &stage, &mut piles, PileKind::Stack(*seat), PileKind::Bet(*seat), *amount, 0.0, 0.3 * fit);
                        stage.sound(&mut audio, TableAudioCue::ChipsBet { amount: *amount });
                    }
                    PokerEvent::HoleCards { .. } | PokerEvent::ToAct { .. } => {}
                    PokerEvent::Acted { seat, kind, put_in, street_total, all_in, .. } => {
                        if *put_in > 0 {
                            // A seated character pushes them in: they leave its hand
                            // as the push arrives.
                            let hand = hands.push.get(seat).copied();
                            let delay = if hand.is_some() { if matches!(kind, ActionKind::Call) { 0.2 } else { 0.3 } } else { 0.08 };
                            move_chips_from(&mut commands, &stage, &mut piles, PileKind::Stack(*seat), hand, PileKind::Bet(*seat), *put_in, delay * fit, 0.3 * fit);
                        }
                        match kind {
                            ActionKind::Fold => {
                                let center = Vec3::new(layout.felt_center.x, layout.felt_center.y + 60.0, depth::CARDS_ON_TABLE - 1.0);
                                for (entity, card, transform, _) in cards.iter().filter(|c| c.3 .0 == viewer) {
                                    if matches!(card.slot, CardSlot::Hole { seat: s, .. } if s == *seat) {
                                        let mut to = *transform;
                                        to.translation = to.translation.lerp(center, 0.55);
                                        to.translation.z = depth::CARDS_ON_TABLE - 1.0;
                                        to.rotate_z(0.6);
                                        // Thrown when the arm is out: its Fold pose takes about 0.2 s.
                                        let throw = 0.2 * fit;
                                        commands.entity(entity).insert((
                                            Motion::new(*transform, to, 0.35 * fit).delay(throw).arc(18.0).then_despawn(),
                                            Fade { delay: throw + 0.1 * fit, duration: 0.3 * fit, elapsed: 0.0 },
                                        ));
                                    }
                                }
                                stage.sound(&mut audio, TableAudioCue::Fold);
                                stage.react(&mut reactions, *seat, ReactionKind::Folded);
                            }
                            ActionKind::Check => {
                                stage.sound(&mut audio, TableAudioCue::Check);
                                stage.react(&mut reactions, *seat, ReactionKind::Checked);
                            }
                            ActionKind::Call => {
                                stage.sound(&mut audio, TableAudioCue::ChipsBet { amount: *put_in });
                                stage.react(&mut reactions, *seat, ReactionKind::Called { amount: *put_in, all_in: *all_in });
                            }
                            ActionKind::Bet | ActionKind::Raise => {
                                stage.sound(&mut audio, if *all_in { TableAudioCue::AllIn } else { TableAudioCue::ChipsBet { amount: *put_in } });
                                let big = *all_in || *street_total >= view.pot_total() / 2;
                                stage.react(&mut reactions, *seat, ReactionKind::Bet { to: *street_total, all_in: *all_in, big });
                                for (other, s) in view.seats.iter().enumerate() {
                                    if other != *seat && s.in_hand && !s.folded {
                                        stage.react(&mut reactions, other, ReactionKind::FacedBet { by: *seat, big });
                                    }
                                }
                            }
                        }
                    }
                    PokerEvent::BetsGathered { .. } => {
                        let mut i = 0;
                        for seat in 0..layout.seats.len() {
                            let amount = piles.iter().find(|(p, _, v)| v.0 == viewer && p.kind == PileKind::Bet(seat)).map_or(0, |(p, ..)| p.shown);
                            if amount > 0 {
                                move_chips(&mut commands, &stage, &mut piles, PileKind::Bet(seat), PileKind::Pot, amount, i as f32 * 0.05 * fit, 0.38 * fit);
                                i += 1;
                            }
                        }
                        if i > 0 {
                            stage.sound(&mut audio, TableAudioCue::Gather);
                        }
                    }
                    PokerEvent::StreetDealt { cards: dealt, .. } => {
                        let deck = layout.deck_pose();
                        let start = view.board.len() - dealt.len();
                        for (i, card) in dealt.iter().enumerate() {
                            let slot = start + i;
                            let to = layout.board_card(slot);
                            let delay = i as f32 * 0.14 * fit;
                            let entity = spawn_card(&mut commands, &stage, CardSlot::Board(slot), Some(*card), deck);
                            let travel = 0.3 * fit;
                            commands.entity(entity).insert((
                                Motion::new(deck, to, travel).delay(delay).ease(Ease::OutCubic).arc(20.0),
                                Flip::new(true, delay + travel + 0.04 * fit, 0.26 * fit),
                            ));
                            stage.sound_after(&mut commands, TableAudioCue::Deal { cards: 1 }, delay + travel * 0.9);
                            stage.sound_after(&mut commands, TableAudioCue::Flip, delay + travel + 0.12 * fit);
                        }
                    }
                    PokerEvent::Returned { seat, amount } => {
                        let from = if piles.iter().any(|(p, _, v)| v.0 == viewer && p.kind == PileKind::Bet(*seat) && p.shown >= *amount) {
                            PileKind::Bet(*seat)
                        } else {
                            PileKind::Pot
                        };
                        move_chips(&mut commands, &stage, &mut piles, from, PileKind::Stack(*seat), *amount, 0.0, 0.34 * fit);
                        stage.sound(&mut audio, TableAudioCue::ChipsBet { amount: *amount });
                    }
                    PokerEvent::Revealed { seat, hand, cards: shown } => {
                        for (entity, mut card, transform, in_view) in cards.iter_mut() {
                            let CardSlot::Hole { seat: s, index } = card.slot else { continue };
                            if in_view.0 != viewer || s != *seat || card.face_up {
                                continue;
                            }
                            // The viewer was dealt this card face down and blank:
                            // now it has a face.
                            card.face = Some(shown[index]);
                            // Lift the cards toward the middle and turn them over, a
                            // little larger so the hand reads from across the table.
                            let to = layout.shown_card(*seat, index);
                            commands.entity(entity).insert((
                                Motion::new(*transform, to, 0.45 * fit).ease(Ease::OutBack),
                                Flip::new(true, 0.08 * fit, 0.3 * fit),
                            ));
                        }
                        stage.sound(&mut audio, TableAudioCue::Reveal);
                        let strong = hand.category >= bevy_poker_core::HandCategory::Straight;
                        stage.react(&mut reactions, *seat, ReactionKind::Revealed { strong });
                    }
                    PokerEvent::PotAwarded { shares, hand, amount, .. } => {
                        if let Some(hand) = hand {
                            for (entity, card, transform, _) in cards.iter().filter(|c| c.3 .0 == viewer) {
                                if card.face.is_some_and(|f| hand.best_five.contains(&f)) {
                                    commands.entity(entity).insert((
                                        Pulse { delay: 0.0, duration: 0.55 * fit.max(0.01), elapsed: 0.0, amount: 0.12 },
                                        RestScale(transform.scale),
                                    ));
                                    commands.spawn((
                                        stage.parts(),
                                        WinGlow,
                                        Sprite { image: stage.skin.glow.clone(), color: stage.skin.palette.highlight.with_alpha(0.55), custom_size: Some(CARD_SIZE * transform.scale.truncate() * 1.6), ..default() },
                                        Transform::from_xyz(transform.translation.x, transform.translation.y, transform.translation.z - 0.5),
                                        Fade { delay: 1.0 * fit, duration: 0.6 * fit, elapsed: 0.0 },
                                    ));
                                }
                            }
                        }
                        for (i, (seat, share)) in shares.iter().enumerate() {
                            move_chips(&mut commands, &stage, &mut piles, PileKind::Pot, PileKind::Stack(*seat), *share, 0.35 * fit + i as f32 * 0.1 * fit, 0.5 * fit);
                            stage.react(&mut reactions, *seat, ReactionKind::Won { amount: *share, big: *amount >= view.seats.iter().map(|s| s.stack).sum::<Chips>() / 4 });
                        }
                        for (seat, s) in view.seats.iter().enumerate() {
                            if s.in_hand && !shares.iter().any(|(w, _)| *w == seat) && s.revealed.is_some() {
                                stage.react(&mut reactions, seat, ReactionKind::Lost);
                            }
                        }
                        stage.sound(&mut audio, TableAudioCue::Win { amount: *amount });
                    }
                    PokerEvent::HandEnded { .. } => {}
                    PokerEvent::Eliminated { seat, .. } => {
                        stage.react(&mut reactions, *seat, ReactionKind::Eliminated);
                    }
                    PokerEvent::SessionEnded { .. } => {
                        stage.sound(&mut audio, TableAudioCue::SessionOver);
                    }
                },
            }
        }
    }
}

/// How many cards `seat` had laid before the `count` of the beat at `at`,
/// when `after` have been laid by the end of `presented`.
fn laid_before(presented: &[Presented], at: usize, seat: Seat, after: usize, count: usize) -> usize {
    let later: usize = presented[at + 1..]
        .iter()
        .map(|next| match &next.beat {
            Beat::Pile(PileBeat::TurnedUp { seat: of, .. }) if *of == seat => 1,
            Beat::Pile(PileBeat::LaidDown { seat: of, count }) if *of == seat => *count,
            _ => 0,
        })
        .sum();
    after.saturating_sub(later + count)
}

/// Fly `amount` chips from one pile to another.
#[allow(clippy::too_many_arguments)]
fn move_chips(
    commands: &mut Commands,
    stage: &Stage,
    piles: &mut Query<(&mut ChipPile, &Transform, &InView), Without<TableCard>>,
    from: PileKind,
    to: PileKind,
    amount: Chips,
    delay: f32,
    duration: f32,
) {
    move_chips_from(commands, stage, piles, from, None, to, amount, delay, duration);
}

/// Move chips from one pile to another; `hand`, if given, is where they
/// leave from instead of the pile: they appear there when they set off.
#[allow(clippy::too_many_arguments)]
fn move_chips_from(
    commands: &mut Commands,
    stage: &Stage,
    piles: &mut Query<(&mut ChipPile, &Transform, &InView), Without<TableCard>>,
    from: PileKind,
    hand: Option<Vec2>,
    to: PileKind,
    amount: Chips,
    delay: f32,
    duration: f32,
) {
    let mut start = None;
    let mut end = None;
    for (mut pile, transform, in_view) in piles.iter_mut() {
        if in_view.0 != stage.viewer {
            continue;
        }
        if pile.kind == from {
            pile.shown = pile.shown.saturating_sub(amount);
            start = Some(transform.translation);
        }
        if pile.kind == to {
            end = Some(transform.translation);
        }
    }
    let (Some(start), Some(end)) = (start, end) else { return };
    let start = hand.map_or(start, |h| h.extend(start.z));
    let chips = stage.skin.chips_for(amount);
    let from_pose = Transform::from_translation(start.with_z(depth::FLYING));
    let to_pose = Transform::from_translation(end.with_z(depth::FLYING));
    commands
        .spawn((
            stage.parts(),
            ChipFlight { to, amount },
            Motion::new(from_pose, to_pose, duration).delay(delay).arc(if hand.is_some() { 12.0 } else { 30.0 }).ease(Ease::OutCubic),
            from_pose,
            if hand.is_some() { Visibility::Hidden } else { Visibility::default() },
            ShowAfter(delay),
        ))
        .with_children(|f| {
            for (i, d) in chips.iter().take(6).enumerate() {
                let mut sprite = stage.skin.chip_sprite(*d);
                sprite.custom_size = Some(stage.skin.chips.size);
                f.spawn((stage.layer.clone(), sprite, Transform::from_xyz((i % 2) as f32 * 6.0 - 3.0, i as f32 * stage.skin.chips.rise, i as f32 * 0.01)));
            }
        });
}

/// A sound for a moment later in a beat: a card turning over when it lands.
#[derive(Component)]
pub(crate) struct DelayedCue {
    pub cue: TableAudioCue,
    pub after: f32,
}

pub(crate) fn play_delayed_cues(
    mut commands: Commands,
    clock: Res<PresentationClock>,
    mut cues: Query<(Entity, &mut DelayedCue)>,
    mut audio: MessageWriter<TableAudioCue>,
) {
    for (entity, mut cue) in &mut cues {
        cue.after -= if clock.finish_all { f32::INFINITY } else { clock.delta };
        if cue.after <= 0.0 {
            // A skip shows everything at once: no burst of sounds for it.
            if !clock.finish_all {
                audio.write(cue.cue);
            }
            commands.entity(entity).despawn();
        }
    }
}

/// A laid card that a seat has won. Until it goes, it lands and turns over as
/// any other card does.
#[derive(Component, Clone, Copy, Debug)]
pub(crate) enum Gathered {
    /// It goes to the pile of `by` after `seconds`, the `order`th of its sweep.
    /// `fit` scales the motion (0 when skipped).
    After { seconds: f32, by: Seat, order: usize, fit: f32 },
    Going,
}

/// Send each won card to its winner's pile when its time has come.
pub(crate) fn gather_laid_cards(
    mut commands: Commands,
    clock: Res<PresentationClock>,
    layouts: Query<&TableLayout>,
    mut cards: Query<(Entity, &mut Gathered, &TableCard, &InView)>,
) {
    let delta = if clock.finish_all { f32::INFINITY } else { clock.delta };
    for (entity, mut gathered, card, in_view) in &mut cards {
        let Gathered::After { seconds, by, order, fit } = &mut *gathered else { continue };
        *seconds -= delta;
        if *seconds > 0.0 {
            continue;
        }
        let Ok(layout) = layouts.get(in_view.0) else { continue };
        let mut start = card_rest(layout, card);
        start.translation.z = depth::FLYING - 2.0 + *order as f32 * 0.01;
        let delay = *order as f32 * 0.025 * *fit;
        commands.entity(entity).insert(Motion::new(start, layout.pile_pose(*by), 0.34 * *fit).delay(delay).arc(18.0).then_despawn());
        if card.face_up {
            commands.entity(entity).insert(Flip::new(false, delay, 0.2 * *fit));
        }
        *gathered = Gathered::Going;
    }
}

/// Something hidden until its motion sets off.
#[derive(Component)]
pub(crate) struct ShowAfter(pub f32);

pub(crate) fn show_after(
    mut commands: Commands,
    clock: Res<PresentationClock>,
    mut hidden: Query<(Entity, &mut ShowAfter, &mut Visibility)>,
) {
    for (entity, mut after, mut visibility) in &mut hidden {
        after.0 -= if clock.finish_all { f32::INFINITY } else { clock.delta };
        if after.0 <= 0.0 {
            *visibility = Visibility::Inherited;
            commands.entity(entity).remove::<ShowAfter>();
        }
    }
}

/// Chips land: add them to their pile, in their viewer's scene.
pub(crate) fn land_chips(
    mut commands: Commands,
    flights: Query<(Entity, &ChipFlight, &InView), Without<Motion>>,
    mut piles: Query<(&mut ChipPile, &InView)>,
    viewers: Query<&TableViewer>,
    mut audio: MessageWriter<TableAudioCue>,
) {
    for (entity, flight, flown_for) in &flights {
        for (mut pile, in_view) in &mut piles {
            if in_view == flown_for && pile.kind == flight.to {
                pile.shown += flight.amount;
            }
        }
        commands.entity(entity).despawn();
        if viewers.get(flown_for.0).is_ok_and(|viewer| viewer.voice) {
            audio.write(TableAudioCue::ChipsLand);
        }
    }
}

/// Draw each pile's chips when its amount changes, on the pile's layer.
pub(crate) fn draw_piles(
    mut commands: Commands,
    skin: Option<Res<TableSkin>>,
    mut piles: Query<(Entity, &mut ChipPile, &RenderLayers, Option<&Children>)>,
) {
    let Some(skin) = skin else { return };
    for (entity, mut pile, layer, children) in &mut piles {
        if pile.drawn == Some(pile.shown) {
            continue;
        }
        pile.drawn = Some(pile.shown);
        for child in children.into_iter().flatten() {
            commands.entity(*child).despawn();
        }
        let chips = skin.chips_for(pile.shown);
        // Columns by denomination, side by side. The pot lies wide and low:
        // its label stands above it.
        let (tallest, per_row, most) = if pile.kind == PileKind::Pot { (8, 5, 10) } else { (10, 3, 8) };
        let mut columns: Vec<(usize, usize)> = Vec::new();
        for d in chips {
            match columns.last_mut() {
                Some((den, n)) if *den == d && *n < tallest => *n += 1,
                _ => columns.push((d, 1)),
            }
        }
        columns.truncate(most);
        let size = skin.chips.size;
        commands.entity(entity).with_children(|p| {
            for (c, (d, n)) in columns.iter().enumerate() {
                let col = (c % per_row) as f32;
                let row = (c / per_row) as f32;
                let x = (col - (per_row.min(columns.len()) as f32 - 1.0) * 0.5) * size.x * 0.95 + row * size.x * 0.45;
                // Later rows stand behind the first, a little higher.
                let y = row * size.y * 0.42;
                for k in 0..*n {
                    let mut sprite = skin.chip_sprite(*d);
                    sprite.custom_size = Some(size);
                    p.spawn((layer.clone(), sprite, Transform::from_xyz(x, y + k as f32 * skin.chips.rise, row * -0.5 + k as f32 * 0.01 - c as f32 * 0.001)));
                }
            }
        });
    }
}

use crate::view::amount_text;

/// Keep the words on each viewer's table in step with its view.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub(crate) fn write_labels(
    viewers: Query<(Entity, &TableView, Has<crate::peek::HoldToPeek>, Option<&crate::prompts::ControlPrompts>), With<TableViewer>>,
    bindings: Res<crate::input::TableBindings>,
    skin: Option<Res<TableSkin>>,
    mut labels: Query<(&Label, &mut Text2d, &mut TextColor, &InView)>,
    mut plates: Query<(&Plate, &mut Sprite, &InView), Without<TurnGlow>>,
    mut glows: Query<(&TurnGlow, &mut Sprite, &InView), Without<Plate>>,
    clock: Res<PresentationClock>,
    all_piles: Query<(&ChipPile, &InView)>,
    table_cards: Query<(&TableCard, &InView)>,
) {
    let Some(skin) = skin else { return };
    for (viewer, view, peeks, prompts) in &viewers {
        if view.seats.is_empty() {
            continue;
        }
        let piles = || all_piles.iter().filter(move |(_, v)| v.0 == viewer).map(|(pile, _)| pile);
        // The hand's name waits for the cards to turn over.
        let hero_face_up = table_cards
            .iter()
            .any(|(c, v)| v.0 == viewer && c.face_up && matches!(c.slot, CardSlot::Hole { seat, .. } if Some(seat) == view.hero));
        let palette = &skin.palette;
        for (label, mut text, mut color, in_view) in &mut labels {
            if in_view.0 != viewer {
                continue;
            }
            let want = match *label {
                Label::PlateName(_) => continue,
                Label::PlateStack(seat) if view.hands.is_some() => {
                    view.hands.as_ref().and_then(|table| table.tallies.get(seat).cloned()).unwrap_or_default()
                }
                Label::PlateStack(seat) => {
                    let s = &view.seats[seat];
                    match (s.busted && !s.in_hand, view.piles, s.stack) {
                        (true, ..) => "out".to_owned(),
                        (_, true, 1) => "1 card".to_owned(),
                        (_, true, cards) => format!("{cards} cards"),
                        _ => amount_text(s.stack),
                    }
                }
                Label::PlateAction(seat) => {
                    let s = &view.seats[seat];
                    if s.thinking {
                        let dots = ((clock.elapsed * 3.0) as usize % 3) + 1;
                        ".".repeat(dots)
                    } else if let Some(hand) = &s.revealed {
                        // The full name when it fits under the plate ("Three
                        // Queens"), else its kind ("Two Pair").
                        let full = hand.describe();
                        if full.len() <= 16 { full } else { hand.category.name().to_owned() }
                    } else {
                        match s.last_action {
                            Some((_, _, true)) => "ALL IN".to_owned(),
                            Some((ActionKind::Fold, ..)) => "FOLD".to_owned(),
                            Some((ActionKind::Check, ..)) => "CHECK".to_owned(),
                            Some((ActionKind::Call, ..)) => "CALL".to_owned(),
                            Some((ActionKind::Bet, to, _)) => format!("BET {}", amount_text(to)),
                            Some((ActionKind::Raise, to, _)) => format!("RAISE TO {}", amount_text(to)),
                            None => String::new(),
                        }
                    }
                }
                Label::Bet(seat) => {
                    let shown = piles().find(|p| p.kind == PileKind::Bet(seat)).map_or(0, |p| p.shown);
                    if shown > 0 { amount_text(shown) } else { String::new() }
                }
                Label::Pot => {
                    // The middle and the bets that have landed: a bet counts when
                    // its chips arrive, not when it is announced.
                    let landed: Chips = piles().filter(|p| matches!(p.kind, PileKind::Bet(_))).map(|p| p.shown).sum();
                    let total = view.middle + landed;
                    if total == 0 {
                        String::new()
                    } else if view.pots.len() > 1 {
                        let sides: Vec<String> = view.pots.iter().skip(1).map(|p| amount_text(p.amount)).collect();
                        format!("Pot {}\nside {}", amount_text(total), sides.join(" · "))
                    } else {
                        format!("Pot {}", amount_text(total))
                    }
                }
                Label::HeroHand if view.hands.is_some() => {
                    let hint = view.hands.as_ref().zip(view.hero).and_then(|(table, hero)| table.hints.get(hero).cloned());
                    hint.filter(|_| view.result.is_none()).unwrap_or_default()
                }
                // The result line names the hands; the plate keeps the hero's.
                // It says how to look at a hand that rests face down.
                Label::HeroHand if peeks && !hero_face_up && view.result.is_none() && view.hero.is_some_and(|h| view.seats[h].cards.is_some()) => {
                    let peek = crate::ui::Control::Peek;
                    let press = match prompts {
                        Some(prompts) => prompts.0.get(&peek).map(|prompt| prompt.label.clone()),
                        None => Some(crate::prompts::default_words(peek, &bindings)),
                    };
                    press.map(|press| format!("Hold {press} to look")).unwrap_or_default()
                }
                Label::HeroHand if view.result.is_some() || !hero_face_up => String::new(),
                Label::HeroHand => match view.hero.and_then(|h| view.seats[h].cards.map(|c| (h, c))) {
                    Some((_, [Some(a), Some(b)])) => bevy_poker_core::describe_holding(&[a, b], &view.board),
                    _ => String::new(),
                },
                Label::Result => view.result.clone().unwrap_or_default(),
            };
            if text.0 != want {
                text.0 = want;
            }
            if let Label::PlateAction(seat) = *label {
                let s = &view.seats[seat];
                // The action's colour says its kind at a glance: aggression
                // warm, a call or check cool, all in gold.
                color.0 = if s.revealed.is_some() && view.winners.contains(&seat) {
                    palette.gold
                } else if s.folded {
                    palette.plate_dim
                } else {
                    match s.last_action {
                        Some((_, _, true)) => palette.gold,
                        Some((ActionKind::Bet | ActionKind::Raise, ..)) => Color::srgb(1.0, 0.56, 0.4),
                        Some((ActionKind::Call | ActionKind::Check, ..)) => Color::srgb(0.68, 0.86, 0.95),
                        _ => palette.accent,
                    }
                };
            }
        }
        for (plate, mut sprite, in_view) in &mut plates {
            if in_view.0 != viewer {
                continue;
            }
            let s = &view.seats[plate.0];
            let dim = s.folded || (s.busted && !s.in_hand);
            sprite.color = if dim { palette.plate.with_alpha(0.55) } else { palette.plate };
        }
        for (glow, mut sprite, in_view) in &mut glows {
            if in_view.0 != viewer {
                continue;
            }
            let on = view.to_act == Some(glow.0) || (view.hero_turns_up && view.hero == Some(glow.0)) || view.winners.contains(&glow.0);
            // Whose turn it is should read from across the room.
            let pulse = 0.62 + 0.22 * (clock.elapsed * 4.0).sin();
            let target = if on { pulse } else { 0.0 };
            let a = sprite.color.alpha();
            sprite.color = sprite.color.with_alpha(a + (target - a) * 0.2);
        }
    }
}

/// The seat a viewer's dealer button was last sent to.
#[derive(Component)]
pub(crate) struct ButtonAt(Seat);

/// Move each viewer's dealer button to the button seat.
#[allow(clippy::type_complexity)]
pub(crate) fn place_button(
    viewers: Query<(&TableView, &TableLayout), With<TableViewer>>,
    buttons: Query<(Entity, &Transform, &InView, Option<&ButtonAt>), (With<DealerButton>, Without<Motion>)>,
    mut commands: Commands,
) {
    for (entity, transform, in_view, at) in &buttons {
        let Ok((view, layout)) = viewers.get(in_view.0) else { continue };
        let Some(seat) = view.button else { continue };
        if at.is_some_and(|at| at.0 == seat) {
            continue;
        }
        let spot = layout.seats[seat].button;
        let to = Transform::from_xyz(spot.x, spot.y, transform.translation.z);
        commands.entity(entity).insert((Motion::new(*transform, to, 0.45).arc(20.0), ButtonAt(seat)));
    }
}

/// Show speech in a bubble by the seat, in every view.
pub(crate) fn show_speech(
    mut commands: Commands,
    mut lines: MessageReader<SeatSpeech>,
    skin: Option<Res<TableSkin>>,
    viewers: Query<(Entity, &TableViewer, &TableLayout)>,
) {
    let Some(skin) = skin else {
        lines.clear();
        return;
    };
    let lines: Vec<SeatSpeech> = lines.read().cloned().collect();
    for (viewer, seen_by, layout) in &viewers {
        let layer = &seen_by.layer;
        for line in &lines {
            let Some(s) = layout.seats.get(line.seat) else { continue };
            let width = 400.0;
            let text_len = line.text.chars().count() as f32;
            let lines_needed = (text_len * 15.5 / (width - 40.0)).ceil().max(1.0);
            let height = 34.0 + lines_needed * 36.0;
            // Inside the frame, and under the row of buttons at its top.
            let mut at = s.speech;
            let half = layout.frame * 0.5;
            at.x = at.x.clamp(-half.x + width * 0.5 + 20.0, half.x - width * 0.5 - 20.0);
            at.y = at.y.min(half.y - 110.0 - height * 0.5);
            let x = at.x;
            commands
                .spawn((
                    TableOwned,
                    InView(viewer),
                    layer.clone(),
                    Bubble { left: line.seconds },
                    Sprite {
                        image: skin.panel.clone(),
                        color: skin.palette.bubble,
                        custom_size: Some(Vec2::new(width, height)),
                        image_mode: SpriteImageMode::Sliced(TextureSlicer { border: BorderRect::all(skin.panel_border), ..default() }),
                        ..default()
                    },
                    Transform::from_xyz(x, at.y, depth::BUBBLES).with_scale(Vec3::splat(0.6)),
                    Motion::new(Transform::from_xyz(x, at.y - 20.0, depth::BUBBLES).with_scale(Vec3::splat(0.6)), Transform::from_xyz(x, at.y, depth::BUBBLES), 0.25).ease(Ease::OutBack),
                ))
                .with_children(|b| {
                    b.spawn((
                        layer.clone(),
                        Text2d::new(line.text.clone()),
                        TextFont { font: skin.font.clone(), font_size: 29.0.into(), ..default() },
                        TextColor(skin.palette.bubble_text),
                        TextLayout::justify(Justify::Center),
                        TextBounds { width: Some(width - 36.0), height: None },
                        Transform::from_xyz(0.0, 0.0, 0.1),
                    ));
                });
        }
    }
}

pub(crate) fn age_bubbles(mut commands: Commands, clock: Res<PresentationClock>, mut bubbles: Query<(Entity, &mut Bubble), Without<Fade>>) {
    for (entity, mut bubble) in &mut bubbles {
        bubble.left -= clock.delta;
        if bubble.left <= 0.0 {
            commands.entity(entity).insert(Fade { delay: 0.0, duration: 0.3, elapsed: 0.0 });
        }
    }
}

/// Fit the result ribbon and the hand ribbon to their lines; without a line
/// a ribbon is clear. (Size and colour, not visibility: this runs after the
/// frame's visibility is decided.)
#[allow(clippy::type_complexity)]
pub(crate) fn fit_result_ribbon(
    skin: Option<Res<TableSkin>>,
    lines: Query<(&Label, &Text2d, &bevy::text::TextLayoutInfo, &InView)>,
    mut results: Query<(&mut Sprite, &InView), (With<ResultRibbon>, Without<HandRibbon>)>,
    mut hands: Query<(&mut Sprite, &InView), (With<HandRibbon>, Without<ResultRibbon>)>,
) {
    let Some(skin) = skin else { return };
    let fit = |sprite: &mut Sprite, line: Option<(&Text2d, &bevy::text::TextLayoutInfo)>, pad: Vec2, alpha: f32| {
        // The layout is in physical pixels, which a `Text2d` draws at
        // `1 / scale_factor` table units each.
        let size = line.map_or(Vec2::ZERO, |(_, info)| info.size / info.scale_factor.max(1e-3));
        let shown = line.is_some_and(|(text, _)| !text.0.is_empty()) && size.x > 0.0;
        let color = skin.palette.plate.with_alpha(if shown { alpha } else { 0.0 });
        if sprite.color != color {
            sprite.color = color;
        }
        let want = Some(size + pad);
        if shown && sprite.custom_size != want {
            sprite.custom_size = want;
        }
    };
    // Each ribbon fits its own viewer's line.
    let line = |kind: fn(&Label) -> bool, viewer: InView| {
        lines.iter().find(|(label, .., v)| kind(label) && **v == viewer).map(|(_, text, info, _)| (text, info))
    };
    for (mut sprite, viewer) in &mut results {
        if let Some(result) = line(|label| matches!(label, Label::Result), *viewer) {
            fit(&mut sprite, Some(result), Vec2::new(56.0, 22.0), 0.92);
        }
    }
    for (mut sprite, viewer) in &mut hands {
        fit(&mut sprite, line(|label| matches!(label, Label::HeroHand), *viewer), HAND_RIBBON_PAD * 2.0, 0.85);
    }
}


/// At the session's end the result line moves left: the end panel takes the
/// bottom right.
pub(crate) fn slide_result_aside(
    viewers: Query<(&TableView, &TableLayout), With<TableViewer>>,
    mut lines: Query<(&Label, &mut Transform, &InView), Without<ResultRibbon>>,
    mut ribbons: Query<(&mut Transform, &InView), With<ResultRibbon>>,
) {
    let x_for = |in_view: &InView| {
        let (view, layout) = viewers.get(in_view.0).ok()?;
        Some(if view.session_over.is_some() { layout.board[2].x - 440.0 } else { layout.board[2].x })
    };
    for (label, mut transform, in_view) in &mut lines {
        let Some(x) = x_for(in_view).filter(|_| matches!(label, Label::Result)) else { continue };
        if transform.translation.x != x {
            transform.translation.x = x;
        }
    }
    for (mut transform, in_view) in &mut ribbons {
        let Some(x) = x_for(in_view) else { continue };
        if transform.translation.x != x {
            transform.translation.x = x;
        }
    }
}
