//! A Texas Hold'em table for Bevy.
//!
//! Send [`StartCardSession`] to sit down at a table. The table
//! ([`bevy_poker_core`]) decides everything at once; the plugin presents what
//! it decided one beat at a time ([`director`]), moving cards and chips across
//! the table ([`scene`]), and stops at a human seat's turn for its action bar
//! ([`ui`], [`input`]). Each viewer ([`viewer`]) sees the table from its own
//! seat, in its own part of the window. When the session ends and the
//! players close the table, the host receives [`CardSessionFinished`].
//!
//! The host chooses the look ([`skin::TableSkin`]), the seats' places
//! ([`layout::TableLayout`]), and who sits where. It hears sound cues
//! ([`TableAudioCue`]) and character reactions ([`TableReaction`]) to play its
//! own sounds and animations, and it may give a seat words to say
//! ([`SeatSpeech`]). Nothing here knows the host's game.

pub mod director;
pub mod hands;
pub mod input;
pub mod layout;
pub mod motion;
pub mod peek;
pub mod prompts;
pub mod puppet;
pub mod rules;
pub mod scene;
pub mod session;
pub mod skin;
#[cfg(feature = "spatial")]
pub mod spatial;
pub mod ui;
pub mod view;
pub mod viewer;

use bevy::prelude::*;
pub use bevy_poker_core as core;
use bevy_poker_core::{Chips, Seat};

pub use director::{Director, Presented};
pub use input::{Binding, TableBindings, TableInputSource, Press};
pub use layout::{SeatLayout, TableLayout};
pub use peek::{HoldToPeek, TablePeek};
pub use prompts::{ControlPrompts, HintPicture, Prompt};
pub use puppet::{Puppet, PuppetFaceDef, PuppetLibrary, PuppetPose, PuppetSheet, PuppetSheetDef, PuppetSheetLoader, SeatHands};
pub use rules::{RuleLine, RulesPage, RulesView};
pub use scene::{SeatPresenter, TableCamera};
pub use session::{TablePresentation, 
    TableCommand, CardSession, CardSessionFinished, CardSessionSpec, ViewSpec, PresenterSpec, SeatKind, SeatSpec,
    StartCardSession, TableGame, WayOut,
};
pub use skin::TableSkin;
pub use hands::{HandAsk, HandPlay, HandsNews, HandsView, SeatHand};
pub use view::{Beat, PileBeat, TableView};
pub use viewer::{InView, LayoutFit, TableCameraOrder, TableDisplayInsets, TableViewer, ViewArea};

/// Everything the plugin spawns for a table; removed when it closes.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct TableOwned;

/// A sound the table wants played, at the moment its thing happens.
#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub enum TableAudioCue {
    Shuffle,
    /// Cards landing where they were dealt: one cue as each card lands.
    Deal { cards: usize },
    Flip,
    Reveal,
    Check,
    Fold,
    ChipsBet { amount: Chips },
    ChipsLand,
    Gather,
    AllIn,
    Win { amount: Chips },
    YourTurn,
    SessionOver,
}

/// What a seat's character has reason to react to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ReactionKind {
    ReceivedCards,
    /// It turned up or laid down a card of its own pile.
    PlayedCard,
    /// It is thinking about its action; `deliberation` 0 (obvious) to 1 (close).
    Considering { deliberation: f32 },
    Checked,
    Called { amount: Chips, all_in: bool },
    Bet { to: Chips, all_in: bool, big: bool },
    /// Another seat bet or raised into it.
    FacedBet { by: Seat, big: bool },
    Folded,
    Revealed { strong: bool },
    Won { amount: Chips, big: bool },
    Lost,
    Eliminated,
}

/// A seat's character should react.
#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub struct TableReaction {
    pub seat: Seat,
    pub kind: ReactionKind,
}

/// A player used one of the table's controls, by any device: a click, a
/// tap, a key or a pad button. For the host's interface sounds; the table's
/// own sounds come as [`TableAudioCue`]s when the action is presented.
#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub struct ControlUsed(pub ui::Control);

/// Words for a seat to say, shown in a bubble for `seconds`.
#[derive(Message, Clone, Debug, PartialEq)]
pub struct SeatSpeech {
    pub seat: Seat,
    pub text: String,
    pub seconds: f32,
}

/// The order of the table's work in a frame.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TableSystems {
    /// Read input and commands; open a table.
    Input,
    /// Advance the table.
    Drive,
    /// Present beats and draw them.
    Present,
    /// Everything drawn from the view.
    Draw,
}

/// Also true one time after the table closes, for what shows an open table and
/// has to go back.
fn a_table_is_open_or_just_closed(table: Option<Res<session::CardSession>>, mut was_open: Local<bool>) -> bool {
    let open = table.is_some();
    std::mem::replace(&mut *was_open, open) || open
}

pub struct CardTablePlugin;

impl Plugin for CardTablePlugin {
    fn build(&self, app: &mut App) {
        // A headless app has no asset server, and draws no puppets.
        if app.world().contains_resource::<AssetServer>() {
            app.init_asset::<PuppetSheetDef>().register_asset_loader(PuppetSheetLoader);
        }
        app.init_resource::<motion::PresentationClock>()
            .init_resource::<Director>()
            .init_resource::<input::TableBindings>()
            .add_message::<StartCardSession>()
            .add_message::<TableCommand>()
            .add_message::<CardSessionFinished>()
            .add_message::<Presented>()
            .add_message::<TableAudioCue>()
            .add_message::<TableReaction>()
            .add_message::<SeatSpeech>()
            .add_message::<TablePeek>()
            .add_message::<ControlUsed>()
            .configure_sets(
                Update,
                (TableSystems::Input, TableSystems::Drive, TableSystems::Present, TableSystems::Draw).chain(),
            )
            // About forty systems do nothing without a table. Only the input
            // phase opens one.
            .configure_sets(
                Update,
                (TableSystems::Drive, TableSystems::Present, TableSystems::Draw).run_if(a_table_is_open_or_just_closed),
            )
            .add_systems(
                Update,
                (
                    (
                        motion::tick_clock,
                        scene::open_table,
                        viewer::fit_layouts,
                        scene::place_by_layout,
                        viewer::frame_cameras,
                        ui::build_controls,
                        ui::press_controls,
                        hands::press_the_cards,
                        // Only where there is a keyboard and a mouse to read.
                        input::read_input.run_if(
                            resource_exists::<ButtonInput<KeyCode>>
                                .and_then(resource_exists::<bevy::ecs::message::Messages<bevy::input::mouse::MouseWheel>>),
                        ),
                        peek::hold_to_peek.run_if(resource_exists::<ButtonInput<KeyCode>>),
                    )
                        .chain()
                        .in_set(TableSystems::Input),
                    session::drive.in_set(TableSystems::Drive),
                    (director::direct, scene::draw_beats, hands::lay_out_hands, puppet::attach_puppets, puppet::direct_puppets, puppet::toggle_faces)
                        .chain()
                        .in_set(TableSystems::Present),
                    (
                        puppet::play_puppets,
                        puppet::hold_cards,
                        puppet::shade_out_of_hand,
                        scene::show_after,
                        scene::play_delayed_cues,
                        (scene::gather_laid_cards, motion::run_motions).chain(),
                        (peek::turn_the_hand, scene::run_flips).chain(),
                        scene::land_chips,
                        (scene::draw_piles, scene::draw_card_piles, hands::draw_the_stock).chain(),
                        motion::run_pulses,
                        scene::run_fades,
                        scene::show_card_faces,
                        scene::write_labels,
                        scene::slide_result_aside,
                        scene::place_button,
                        scene::show_speech,
                        scene::age_bubbles,
                        ui::update_controls,
                        (ui::scale_controls, rules::draw_the_rules).chain(),
                        prompts::draw_hints,
                    )
                        .chain()
                        .in_set(TableSystems::Draw),
                ),
            )
            .init_resource::<TableDisplayInsets>()
            .add_systems(Update, viewer::place_cameras.in_set(TableSystems::Draw))
            // The ribbon fits the line's layout, made in this frame's PostUpdate.
            .add_systems(PostUpdate, scene::fit_result_ribbon.after(bevy::sprite::update_text2d_layout));
        #[cfg(feature = "spatial")]
        if app.world().contains_resource::<AssetServer>() {
            spatial::plugin(app);
        }
    }
}

#[cfg(test)]
mod tests;
