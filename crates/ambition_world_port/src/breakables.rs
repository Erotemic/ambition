//! Create fresh room-owned destructibles through the native world owner.

use ambition_extension_sdk::{
    action::ReplyTo,
    wire::{WireError, WireReader},
    Port, PortKey, PortRole,
};

ambition_extension_sdk::port_choices! {
    #[derive(Default)]
    pub enum BreakableCollision {
        None = 0 => "none",
        #[default]
        Solid = 1 => "solid",
        OneWay = 2 => "one_way",
    }
}
ambition_extension_sdk::port_choices! {
    #[derive(Default)]
    pub enum BreakableTrigger {
        #[default]
        Hit = 0 => "hit",
        Stand = 1 => "stand",
        Either = 2 => "either",
    }
}
ambition_extension_sdk::port_choices! {
    pub enum BreakableFracture {
        Automatic = 0 => "automatic",
        AuthoredCuts = 1 => "authored_cuts",
        AuthoredPresentation = 2 => "authored_presentation",
        ParticlesOnly = 3 => "particles_only",
        Sever = 4 => "sever",
        SeverParts = 5 => "sever_parts",
    }
}
ambition_extension_sdk::port_choices! {
    #[derive(Default)]
    pub enum BreakableProgress {
        #[default]
        None = 0 => "none",
        Cracks = 1 => "cracks",
        Depletion = 2 => "depletion",
    }
}
ambition_extension_sdk::port_choices! {
    #[derive(Default)]
    pub enum RewardKind {
        #[default]
        None = 0 => "none",
        Currency = 1 => "currency",
        Health = 2 => "health",
        Item = 3 => "item",
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Loose {
    pub mass: f32,
    pub bounce: f32,
    pub gravity: f32,
    pub hung: bool,
    pub manual_release: bool,
}
ambition_extension_sdk::port_record! {
    Loose { mass: f32 = 1.0, bounce: f32 = 0.0, gravity: f32 = 1.0, hung: bool = false, manual_release: bool = false }
}

#[derive(Clone, Debug, PartialEq)]
pub struct BreakableNode {
    pub key: String,
    pub label: Option<String>,
    pub at: [f32; 2],
    pub size: [f32; 2],
    pub health: i32,
    pub loose: Option<Loose>,
    pub unbreakable: bool,
    pub collision: BreakableCollision,
    pub trigger: BreakableTrigger,
    pub respawn_after: Option<f32>,
    pub pogo_refresh: bool,
    pub look: Option<String>,
    pub material: Option<String>,
    pub fracture: Option<BreakableFracture>,
    pub progress: BreakableProgress,
    pub reward: RewardKind,
    pub reward_amount: i32,
    pub reward_item: Option<String>,
    pub reward_trigger: BreakableTrigger,
    pub break_banner: bool,
    pub bindings: Vec<crate::behavior::BehaviorBinding>,
}
ambition_extension_sdk::port_record! {
    BreakableNode {
        /// Unique key within this batch. Replies use request order.
        key: String,
        label: Option<String> = None,
        /// Centre in the caller's room chart, +Y down.
        at: [f32; 2],
        /// Full width and height, both positive.
        size: [f32; 2],
        health: i32 = 1,
        loose: Option<Loose> = None,
        unbreakable: bool = false,
        collision: BreakableCollision = BreakableCollision::Solid,
        trigger: BreakableTrigger = BreakableTrigger::Hit,
        /// Respawn after consumption while the room remains live. Positive seconds.
        respawn_after: Option<f32> = None,
        pogo_refresh: bool = false,
        /// Prop sheet identity. Missing art uses the normal breakable fallback.
        look: Option<String> = None,
        /// Fracture profile in the room's rules.
        material: Option<String> = None,
        /// Use the look's fracture mode when omitted.
        fracture: Option<BreakableFracture> = None,
        progress: BreakableProgress = BreakableProgress::None,
        reward: RewardKind = RewardKind::None,
        /// Currency or health quantity. From 1 to 999.
        reward_amount: i32 = 1,
        /// Catalog ID for one stackable consumable.
        reward_item: Option<String> = None,
        reward_trigger: BreakableTrigger = BreakableTrigger::Hit,
        break_banner: bool = false,
        /// Private behavior instances initialized before object publication.
        bindings: Vec<crate::behavior::BehaviorBinding> = Vec::new(),
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct CreateBreakables {
    pub reply: ReplyTo,
    pub objects: Vec<BreakableNode>,
}
ambition_extension_sdk::port_record! {
    CreateBreakables { reply: ReplyTo, objects: Vec<BreakableNode> }
}
pub struct CreateBreakablesPort;
impl Port for CreateBreakablesPort {
    const KEY: PortKey = PortKey::new("ambition.world.create_breakables", 7);
    const ROLE: PortRole = PortRole::Request;
    type Value = CreateBreakables;
    fn action(value: &Self::Value) -> Option<ambition_extension_sdk::action::ActionSubmission<'_>> {
        Some(ambition_extension_sdk::action::ActionSubmission::encoded::<Self>(value, "world.create_breakables", &value.reply))
    }
    fn encode(value: &Self::Value, out: &mut Vec<u8>) {
        ambition_extension_sdk::structure::put(value, out);
    }
    fn decode(reader: &mut WireReader<'_>) -> Result<Self::Value, WireError> {
        ambition_extension_sdk::structure::read(reader)
    }
}
ambition_extension_sdk::script_port!(CreateBreakablesPort);

/// A single impact on bounce surfaces in the caller's room.
#[derive(Clone, Debug, PartialEq)]
pub struct PogoImpact {
    pub at: [f32; 2],
    pub radius: f32,
    pub damage: i32,
}
ambition_extension_sdk::port_record! {
    PogoImpact { at: [f32; 2], radius: f32, damage: i32 }
}
pub struct PogoImpactPort;
impl Port for PogoImpactPort {
    const KEY: PortKey = PortKey::new("ambition.world.pogo_impact", 1);
    const ROLE: PortRole = PortRole::Request;
    type Value = PogoImpact;
    fn encode(value: &Self::Value, out: &mut Vec<u8>) {
        ambition_extension_sdk::structure::put(value, out);
    }
    fn decode(reader: &mut WireReader<'_>) -> Result<Self::Value, WireError> {
        ambition_extension_sdk::structure::read(reader)
    }
}
ambition_extension_sdk::script_port!(PogoImpactPort);
