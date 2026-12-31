//! Panels that a script opens, and what the player takes at any panel.

use crate::inventory::InventoryTerms;
use ambition_extension_sdk::wire::{WireError, WireReader};
use ambition_extension_sdk::{Port, PortKey, PortRole};

/// One row that a script gives.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GivenRow {
    pub key: String,
    pub text: String,
    pub detail: String,
    pub icon: String,
    pub off: String,
    pub trade: InventoryTerms,
    pub closes: bool,
}

ambition_extension_sdk::port_record! {
    GivenRow {
        /// The row's name, 1 to 20 of `a-z`, `0-9` and `_`.
        key: String,
        /// What the player reads; `detail` is a second line.
        text: String,
        detail: String = String::new(),
        /// `item.<id>`, or the path of a picture.
        icon: String = String::new(),
        /// Why the row can not be taken now. Empty: it can.
        off: String = String::new(),
        /// What taking the row exchanges: all of it, or nothing.
        trade: InventoryTerms = InventoryTerms::default(),
        /// The panel closes when the row is taken.
        closes: bool = false,
    }
}

/// The request `open_panel`.
#[derive(Clone, Debug, PartialEq)]
pub struct OpenPanelRequest {
    pub body: String,
    pub panel: String,
    pub title: String,
    pub text: String,
    pub columns: u32,
    pub purse: bool,
    pub rows: Vec<GivenRow>,
}

ambition_extension_sdk::port_record! {
    OpenPanelRequest {
        /// The player's body, by its id. Empty: the body of the entry.
        body: String = String::new(),
        /// The panel's name, 1 to 20 of `a-z`, `0-9` and `_`.
        panel: String,
        /// The words over the rows. With no `rows` they are the file's.
        title: String = String::new(),
        text: String = String::new(),
        /// How many rows stand side by side, 1 to 8.
        columns: u32 = 1,
        /// Show the player's coins.
        purse: bool = false,
        /// At most 64 rows. Empty: the panel of this name in `panels.ron`.
        rows: Vec<GivenRow> = Vec::new(),
    }
}

/// Port card:
///
/// * **Operation** — open a panel for a player. The same name
///   again changes the rows of the open panel, and the cursor stays.
/// * **Owner** — `ambition_platformer2d_runtime::panels`.
/// * **Scope** — a body that a player drives, in the live room of the entry.
/// * **Refused, with a line in the log** — for another body, for a panel that
///   does not exist, and for rows that a file could not have.
/// * **Time** — each body phase.
pub struct OpenPanelPort;

impl Port for OpenPanelPort {
    const KEY: PortKey = PortKey::new("ambition.panel.open", 1);
    const ROLE: PortRole = PortRole::Request;
    type Value = OpenPanelRequest;
    fn encode(value: &Self::Value, out: &mut Vec<u8>) {
        ambition_extension_sdk::structure::put(value, out);
    }
    fn decode(reader: &mut WireReader<'_>) -> Result<Self::Value, WireError> {
        ambition_extension_sdk::structure::read(reader)
    }
}
ambition_extension_sdk::script_port!(OpenPanelPort);

/// What a player did at a panel.
#[derive(Clone, Debug, PartialEq)]
pub struct PanelChosen {
    pub panel: String,
    pub key: String,
}

ambition_extension_sdk::port_record! {
    PanelChosen {
        panel: String,
        /// The row that was taken, or `left` when the panel closed.
        key: String,
    }
}

/// The trigger `panel_chosen`. Its selector is the panel's name, and it runs
/// for the body of the player, on the tick after the press.
pub struct PanelChosenPort;

impl Port for PanelChosenPort {
    const KEY: PortKey = PortKey::new("ambition.panel.chosen", 1);
    const ROLE: PortRole = PortRole::Trigger;
    type Value = PanelChosen;
    fn encode(value: &Self::Value, out: &mut Vec<u8>) {
        ambition_extension_sdk::structure::put(value, out);
    }
    fn decode(reader: &mut WireReader<'_>) -> Result<Self::Value, WireError> {
        ambition_extension_sdk::structure::read(reader)
    }
}
ambition_extension_sdk::script_port!(PanelChosenPort);
