//! The PRESSED collectible: pick up / use / throw held items.
//!
//! A `GroundItem` sits in the world; an empty-handed player presses `Attack`
//! while overlapping it to pick it up — the item's `HeldItemSpec` is overlaid
//! onto the player's `ActionSet` (so e.g. the axe grants its swing) and a
//! `HeldItem` component is attached. `Shield + Attack` throws the held item
//! back onto the ground ahead of the player, restoring the player's original
//! action set. One held item at a time.
//!
//! ⭐⭐ CARVED OUT OF `ambition_platformer2d_items::pickup` (D33,
//! 2026-09-03), the sibling of `ambition_world_items` (the TOUCHED half) along
//! the collect TRIGGER — touched versus pressed. What moved is the domain: its
//! components, its specs, its systems and its tests. What stayed in the kernel
//! is checkpoint policy (`restore_custody_to_checkpoint`, which reads these
//! components) and the kernel's own systems that attach to this chain (a
//! shrine, a gun, a match spawn).
//!
//! ⛔⛔ THE SCHEDULE MOVED WITH THE LOGIC. `HeldItemSimulationPlugin` configures
//! `ItemPickupSet::CoreHeldItems` — nested in `PlayerSimulation`, after
//! `BodyCustodySettled` — and chains the `HeldItemStep`s inside it, then
//! registers its systems into those steps. The kernel declares the
//! three-variant `.chain()` (`CoreHeldItems → ThrownItemEffects →
//! WieldedAbilities`) because only it names all three; a composition that
//! adds THIS plugin without the kernel's gets a correctly placed
//! `CoreHeldItems` and no chain to the other two, which is right for a unit
//! test and wrong for a game. Guarded by shape in `schedule_tests`.
//! `ambition_world_items` shipped without its phase because its carve moved
//! `add_systems` and not `configure_sets`; this one moves both.

pub mod conditions;
mod release;
mod delivery;
pub use delivery::{deliver_held_object, DeliveryRefusal};
mod hand;
pub use hand::{draw_into_hand, hand_over, held_object, prepare_stow, DrawRefusal, HandLetGo, HandTransferRefusal, LetGoFailure, PreparedStow};
mod motion;
pub use motion::ground_item_physics;
pub use release::{HeldMaterialBasis, ItemReleaseWorld, PreparedItemRelease, put_down, release_carried_item};

use bevy::prelude::*;
use ambition_platformer2d_core::replay_messages::ReplayMessageReader;

use ambition_characters::brain::HeldItemSpec;
use ambition_characters::control::ActorControl;
use ambition_combat::hand::{RepertoireQuery, RepertoireQueryItem};
use ambition_combat::held_items::{HeldItem, HeldSource};
use ambition_platformer2d_core::BodyKinematics;
use ambition_platformer2d_core::{self as ae, AabbExt};
use ambition_platformer2d_shared_tangle::lifecycle::{SessionCommands, SpawnSessionScopedExt};
use ambition_platformer2d_shared_tangle::schedule::{HeldItemStep, ItemPickupSet, SimScheduleExt};
use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance, LiveRooms};

/// The pressed-collectible domain's plugin: the schedule it owns and the
/// systems that fill it. See the module doc for what the kernel keeps.
pub struct HeldItemSimulationPlugin;

impl Plugin for HeldItemSimulationPlugin {
    fn build(&self, app: &mut App) {
        let sim = app.sim_schedule();
        ambition_platformer2d_shared_tangle::lifecycle::declare_session::<HeldItemsDomain>(app);
        // THE ITEM DOMAIN PUBLISHES ITS OWN QUESTION. Registered from the
        // domain's own plugin and naming no other domain — which is the whole
        // acceptance for the condition contract: a provider that had to be
        // listed somewhere central would not be a provider, it would be a case
        // in somebody else's match.
        {
            use ambition_platformer2d_shared_tangle::authored_logic::PublishCondition;
            app.publish_condition(conditions::is_held_descriptor(), conditions::is_held);
            app.publish_condition(conditions::held_by_a_player_descriptor(), conditions::held_by_a_player);
            use ambition_platformer2d_shared_tangle::authored_logic::PublishCommand;
            app.publish_command(delivery::deliver_descriptor(), delivery::deliver);
        }
        // The durable-room ledger (`AuthoredOccurrences`) is NOT installed here:
        // it is session lifecycle state and `LifecycleCheckpointHorizonPlugin`
        // owns it, so a composition without held-use still has one. This plugin
        // is one of its writers (`project_custody_onto_authored_occurrences`).
        // ⛔ THE SET THIS DOMAIN OWNS, configured END TO END here: its phase
        // and its custody edge. The kernel adds the edge to its two sibling
        // variants; nothing else may configure this one.
        app.configure_sets(
            sim,
            ItemPickupSet::CoreHeldItems
                .in_set(ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::PlayerSimulation)
                .after(ambition_platformer2d_shared_tangle::lifecycle::BodyCustodySettled)
                // Carrying, using and throwing items is the held-use
                // capability's work: it sleeps where the active room's game
                // uses no held items.
                .in_set(ambition_platformer2d_shared_tangle::capability::CapabilitySet(
                    ambition_platformer2d_shared_tangle::capability::Capability::HeldUse,
                )),
        );
        // ⭐ THE DOMAIN'S OWN STEPS, as a chain of SETS. `HeldItemStep` is
        // shared_tangle vocabulary so a system that is not this domain's (the
        // kernel's shrine, gun and match spawn) can say where it runs without
        // naming a leaf function.
        // The steps inside residency, which another domain's ledger producer
        // names (see `ResidencyStep`).
        app.configure_sets(
            sim,
            (
                ambition_platformer2d_shared_tangle::schedule::ResidencyStep::Follow,
                ambition_platformer2d_shared_tangle::schedule::ResidencyStep::Record,
                ambition_platformer2d_shared_tangle::schedule::ResidencyStep::Project,
            )
                .chain()
                .in_set(HeldItemStep::Residency),
        );
        app.configure_sets(
            sim,
            (
                HeldItemStep::Release,
                HeldItemStep::Pickup,
                HeldItemStep::Use,
                HeldItemStep::Throw,
                HeldItemStep::Settle,
                HeldItemStep::Physics,
                HeldItemStep::Residency,
            )
                .chain()
                .in_set(ItemPickupSet::CoreHeldItems),
        );
        // Portal carves need settled custody; residency needs this tick's hand changes.
        let prepare_presence = project_item_body_presence
            .in_set(ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::WorldPrep);
        #[cfg(feature = "portal")]
        let prepare_presence = prepare_presence.before(ambition_portal2d::PortalSet::Carves);
        app.add_systems(sim, prepare_presence);
        app.add_systems(sim, project_item_body_presence.in_set(HeldItemStep::Residency));
        app.add_systems(
            sim,
            (
                // BEFORE the pickup, and that placement is load-bearing —
                // see [`return_released_items`]. It reads a hand that has already
                // settled, so it can never mistake an item the pickup below took
                // this very tick for one nobody is holding.
                // Each pass visits items in the world (`GroundItem`, carried or
                // lying) or a holder's item (`HeldItem`); with none it is idle.
                // Residency below stays ungated.
                return_released_items
                    .run_if(any_with_component::<GroundItem>)
                    .in_set(ambition_platformer2d_shared_tangle::schedule::GameplayGated)
                    .in_set(HeldItemStep::Release),
                pickup_held_item_system
                    .run_if(any_with_component::<GroundItem>)
                    .in_set(ambition_platformer2d_shared_tangle::schedule::GameplayGated)
                    .in_set(HeldItemStep::Pickup),
                fire_held_ranged_system
                    .run_if(any_with_component::<HeldItem>)
                    .in_set(ambition_platformer2d_shared_tangle::schedule::GameplayGated)
                    .in_set(HeldItemStep::Use),
                throw_held_item_system
                    .run_if(any_with_component::<HeldItem>)
                    .in_set(ambition_platformer2d_shared_tangle::schedule::GameplayGated)
                    .in_set(HeldItemStep::Throw),
                // ⭐ SUPPORT IS RE-VALIDATED BEFORE THE STEP, so an item whose
                // platform left falls THIS tick rather than hanging for one —
                // the same reason the kernel's match spawn attaches before this
                // step — and an item whose platform MOVED goes with it.
                carry_or_wake_settled_items
                    .run_if(any_with_component::<GroundItem>)
                    .in_set(ambition_platformer2d_shared_tangle::schedule::GameplayGated)
                    .in_set(HeldItemStep::Settle),
                ground_item_physics
                    .run_if(any_with_component::<GroundItem>)
                    .in_set(ambition_platformer2d_shared_tangle::schedule::GameplayGated)
                    .in_set(HeldItemStep::Physics),
                // RESIDENCY FOLLOWS CUSTODY. Last in the chain, so it sees the
                // custody this tick actually settled on — the release derive
                // above ran first, the pickup and the throw wrote directly. And
                // deliberately UNGATED: a room transition suspends gameplay
                // between the crossing and the commit, which is precisely the
                // window in which the room sweep reads residency.
                //
                // WHERE A CARRIED OCCURRENCE CAME TO REST, strictly between
                // residency and the custody projection, and both edges are
                // load-bearing — see `record_placed_ground_items`' own doc.
                //
                // AND WHAT THE WORLD REMEMBERS ABOUT IT, immediately after
                // residency because it reads residency. Registered from here
                // and written NOWHERE near here: the system is generic lifecycle
                // vocabulary (it queries `InCustodyOf`, which knows nothing
                // about items) and this is simply the chain whose last link
                // produces its input.
                (
                    project_custody_onto_residency
                        .in_set(ambition_platformer2d_shared_tangle::schedule::ResidencyStep::Follow),
                    record_placed_ground_items
                        .in_set(ambition_platformer2d_shared_tangle::schedule::ResidencyStep::Record),
                    ambition_platformer2d_shared_tangle::lifecycle::project_custody_onto_authored_occurrences
                        .in_set(ambition_platformer2d_shared_tangle::schedule::ResidencyStep::Project),
                )
                    .chain()
                    .in_set(HeldItemStep::Residency),
            ),
        );
        // ⭐ THE TWO CUTS THAT READ A PLACED ITEM'S ROW (IR3). Between them the
        // row keeps where the item came to rest and the body keeps where it
        // is. A checkpoint commit reads this tick's pose: after item physics
        // (`CheckpointCapture` follows `CoreHeldItems`) and before the baseline
        // copies the ledger. The ended-mint compaction writes the same ledger
        // in the same set, so the two are ordered rather than left ambiguous.
        app.add_systems(
            sim,
            capture_resting_item_poses
                .in_set(ambition_platformer2d_shared_tangle::lifecycle::CheckpointCapture)
                .before(ambition_platformer2d_shared_tangle::lifecycle::compact_ended_mints_at_checkpoint)
                .before(ambition_platformer2d_shared_tangle::lifecycle::capture_occurrence_baseline)
                .run_if(ambition_platformer2d_core::a_message_waits::<
                    ambition_platformer2d_shared_tangle::lifecycle::CheckpointCommitted,
                >),
        );
        // And a room retirement, which the room transition runs once it has
        // staged a crossing, ahead of the despawns.
        app.add_systems(
            ambition_platformer2d_shared_tangle::lifecycle::RetainedPoseCapture,
            capture_resting_item_poses,
        );
    }
}

const THROW_AHEAD: f32 = 48.0;
#[cfg(test)]
const PICKUP_HALF: f32 = MINTED_ITEM_HALF_EXTENT.x;

/// The body a runtime-minted instance gets where its mint site names no other.
/// A mint has no authored record to take a size from; the recipe keeps the
/// extent its mint chose, and a recipe that names none is rebuilt at this one
/// (`MintedItemDescription::DEFAULT_HALF_EXTENT`, the same value).
pub const MINTED_ITEM_HALF_EXTENT: Vec2 =
    ambition_platformer2d_shared_tangle::lifecycle::MintedItemDescription::DEFAULT_HALF_EXTENT;

/// Custody of one persistent physical item instance.
///
/// Instance items stay alive across `world -> held -> world`; custody determines
/// whether they are resident in a room and simulated there. Currency/health remain
/// quantity pickups, and consumable `WorldItem`s still end their lifetime on use.
/// Inventory storage is count-based, so it does not preserve an instance identity.
///
/// This is rollback state because restoring the wrong custody can duplicate an item
/// between a holder and the world. The holder entity is remapped on rollback load.
///
/// The item domain saves custody and applies it again on load, so an item's
/// custody may reach the file: it states that by requiring
/// `CustodyRestoredOnLoad`, which the session's durable mirror reads.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[require(ambition_platformer2d_shared_tangle::lifecycle::CustodyRestoredOnLoad)]
pub enum ItemCustody {
    /// Lying in the world: drawn, simulated by [`ground_item_physics`], and
    /// collectible.
    #[default]
    InWorld,
    /// Carried by `holder`. The entity stays alive with all of its identity;
    /// it simply stops being a thing in the world.
    Held { holder: Entity },
}

/// A second body supports the item in this body's custody.
/// The load hangs below the midpoint of the two bodies.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct SupportedCarry {
    pub supporter: Entity,
}

/// Derived sling geometry in world coordinates. This is not simulation state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SupportedCarryGeometry {
    pub bodies: [Entity; 2],
    pub anchor: Vec2,
    pub attachments: [Vec2; 2],
}

impl SupportedCarry {
    pub fn anchor(primary: &BodyKinematics, supporter: &BodyKinematics, down: Vec2) -> Vec2 {
        (primary.pos + supporter.pos) * 0.5
            + down * (primary.size().y.max(supporter.size().y) * 0.5 + 8.0)
    }
}

impl bevy::ecs::entity::MapEntities for SupportedCarry {
    fn map_entities<M: bevy::ecs::entity::EntityMapper>(&mut self, mapper: &mut M) {
        self.supporter = mapper.get_mapped(self.supporter);
    }
}

impl ItemCustody {
    /// True while the item is a thing in the world — the condition every
    /// world-facing reader (physics, pickup, the drawn view, the harness's
    /// observation) checks before it touches an item.
    pub fn in_world(&self) -> bool {
        matches!(self, Self::InWorld)
    }

    /// True iff `body` is the one carrying this item. How the throw finds the
    /// object a hand is holding without the hand having to remember an entity.
    pub fn held_by(&self, body: Entity) -> bool {
        matches!(self, Self::Held { holder } if *holder == body)
    }
}

/// Resolve an item's position from its custody.
/// A stored item uses its holder's attachment. Its retained physical body
/// records the last independent world state and supplies the missing-holder fallback.
#[derive(bevy::ecs::system::SystemParam)]
pub struct ItemWorldPos<'w, 's> {
    holders: Query<'w, 's, &'static ae::BodyKinematics>,
    supports: Query<'w, 's, &'static SupportedCarry>,
    rooms: LiveRooms<'w, 's>,
    landmarks: ambition_combat::body_landmarks::BodyLandmarks<'w, 's>,
}

/// Where `body` holds a weapon or an item, in the world, on this tick.
///
/// It is the hand the body's rig or its art puts there
/// ([`BodyLandmarks::gesture_hand`], ruling Q41). A body that publishes no
/// hand, or states no art scale, answers with the fixed hand offset
/// ([`ambition_mount::rider_hand_world_pos`]), mapped by physical material.
///
/// ONE answer for three readers, so that they agree: the muzzle of a weapon
/// that fires from the hand, the place of a held item, and the prop the
/// presentation draws over the hand.
///
/// [`BodyLandmarks::gesture_hand`]: ambition_combat::body_landmarks::BodyLandmarks::gesture_hand
pub fn holding_hand_world(
    landmarks: &ambition_combat::body_landmarks::BodyLandmarks,
    body: Entity,
    kin: &ae::BodyKinematics,
) -> Result<Vec2, ae::frame::NumericFault> {
    use ambition_combat::body_landmarks::LandmarkPose;
    hand_or_fixed(landmarks.gesture_hand_in_world(body, LandmarkPose::ThisTick, kin), kin)
}

/// Use the fixed canonical hand only when the body has no landmark.
fn hand_or_fixed(
    hand: Result<Option<Vec2>, ae::frame::NumericFault>,
    kin: &ae::BodyKinematics,
) -> Result<Vec2, ae::frame::NumericFault> {
    match hand? {
        Some(hand) => Ok(hand),
        None => kin.material_map()?.point(ambition_mount::rider_hand_world_pos(
            Vec2::ZERO, kin.facing, kin.canonical_size.y)),
    }
}

impl ItemWorldPos<'_, '_> {
    /// The shared load position, when both bodies are present.
    pub fn supported_anchor(&self, holder: Entity, down: Vec2) -> Result<Option<Vec2>, ae::frame::NumericFault> {
        Ok(self.supported_geometry(holder, down)?.map(|geometry| geometry.anchor))
    }

    pub fn supported_geometry(&self, holder: Entity, down: Vec2) -> Result<Option<SupportedCarryGeometry>, ae::frame::NumericFault> {
        let Ok(link) = self.supports.get(holder) else { return Ok(None); };
        if self.rooms.of(holder) != self.rooms.of(link.supporter) { return Ok(None); }
        let (Ok(primary), Ok(supporter)) = (self.holders.get(holder), self.holders.get(link.supporter)) else { return Ok(None); };
        Ok(Some(SupportedCarryGeometry {
            bodies: [holder, link.supporter],
            anchor: SupportedCarry::anchor(primary, supporter, down),
            attachments: [self.support_attachment(holder, primary)?, self.support_attachment(link.supporter, supporter)?],
        }))
    }

    fn support_attachment(&self, body: Entity, kin: &BodyKinematics) -> Result<Vec2, ae::frame::NumericFault> {
        use ambition_characters::actor::Landmark;
        use ambition_combat::body_landmarks::LandmarkPose;
        for foot in [Landmark::FootNear, Landmark::FootFar] {
            if let Some(point) = self.landmarks.in_world(body, foot, LandmarkPose::ThisTick, kin)? { return Ok(point); }
        }
        self.landmarks.place_rig_point(body, Vec2::ZERO, kin)
    }

    /// The item's root-chart position. A stale holder uses the retained body.
    pub fn of(&self, custody: &ItemCustody, body: &BodyKinematics) -> Result<Vec2, ae::frame::NumericFault> {
        match custody {
            ItemCustody::InWorld => Ok(body.pos),
            ItemCustody::Held { holder } => match self.holders.get(*holder) {
                Ok(kin) => match self.supported_anchor(*holder, Vec2::Y)? {
                    Some(anchor) => Ok(anchor),
                    None => holding_hand_world(&self.landmarks, *holder, kin),
                },
                Err(_) => Ok(body.pos),
            },
        }
    }
}

impl bevy::ecs::entity::MapEntities for ItemCustody {
    fn map_entities<M: bevy::ecs::entity::EntityMapper>(&mut self, mapper: &mut M) {
        if let Self::Held { holder } = self {
            *holder = mapper.get_mapped(*holder);
        }
    }
}

/// One persistent item occurrence. Shared body components own its motion.
#[derive(Component, Clone, Debug)]
#[require(ItemCustody, HeldMaterialBasis, BodyKinematics, ae::SweepSample)]
#[non_exhaustive]
pub struct GroundItem {
    pub spec: HeldItemSpec,
    /// The canonical half extent chosen when this occurrence was made: part of
    /// its recipe (IR1). Its body's `canonical_size` starts as twice this, and
    /// a reconstruction builds it again at this extent, not at a universal one.
    pub half_extent: Vec2,
}

/// The item and its initial physical state enter the world together.
#[derive(Bundle)]
pub struct GroundItemBundle {
    item: GroundItem,
    body: BodyKinematics,
    sweep: ae::SweepSample,
}

impl GroundItem {
    pub fn at_rest(spec: HeldItemSpec, pos: Vec2, half_extent: Vec2) -> GroundItemBundle {
        Self::released(spec, pos, Vec2::ZERO, half_extent)
    }

    pub fn released(spec: HeldItemSpec, pos: Vec2, vel: Vec2, half_extent: Vec2) -> GroundItemBundle {
        let body = BodyKinematics { pos, vel, canonical_size: half_extent * 2.0, ..Default::default() };
        let sweep = ae::SweepSample::at_tick_end(body, Vec2::ZERO);
        GroundItemBundle { item: Self { spec, half_extent }, body, sweep }
    }
}

/// Custody determines whether the retained body has independent world geometry.
pub fn project_item_body_presence(
    mut commands: Commands,
    items: Query<(Entity, &ItemCustody, Has<ae::BodyInStorage>), With<GroundItem>>,
) {
    for (entity, custody, stored) in &items {
        if custody.in_world() && stored { commands.entity(entity).remove::<ae::BodyInStorage>(); }
        if !custody.in_world() && !stored { commands.entity(entity).insert(ae::BodyInStorage); }
    }
}

pub const GROUND_ITEM_GRAVITY: f32 = 1400.0;

/// A throw's launch in the thrower's local frame (`x` = facing side, `y` =
/// toward the feet), for each direction of the stick, as in Smash: forward
/// (also a centred stick), back, up and down. Back throws behind the body and
/// does not turn it.
const THROW_FORWARD: Vec2 = Vec2::new(440.0, -200.0);
const THROW_UP: Vec2 = Vec2::new(0.0, -700.0);
const THROW_DOWN: Vec2 = Vec2::new(0.0, 560.0);
/// A smash throw (the stick flicked with the press, as a smash attack is) is
/// this much faster than a tilt throw in the same direction.
const SMASH_THROW_SCALE: f32 = 1.7;
/// The part of the thrower's own velocity the item keeps: a throw on the run
/// goes further, and a throw while falling falls with you.
const THROW_MOMENTUM: f32 = 0.5;

/// THIS ITEM REACHED A BODY THIS TICK, AND HOW FAST IT WAS GOING.
///
/// ⭐⭐ THE OTHER HARD CONTACT. `SettledItem` says an item stopped against the
/// collision world; this says it arrived at a fighter. Jon's rule for the live
/// bomb is *"4 seconds or if it hits something with enough velocity, whichever
/// comes first"* — and a fighter is something, so a bomb thrown into somebody's
/// chest kept its fuse for as long as "impact" meant "touched a block"
///.
///
/// ⛔ IT DOES NOT STOP THE ITEM. A body is not a wall: the first attempt settled
/// the item on contact, which made every fighter a shelf and left a minted drop
/// resting 47px above the floor it used to land on.
///
/// ⛔ REPUBLISHED EVERY TICK by the system that owns item motion, so a consumer
/// reads this tick's contact and never a stale one. `SettledItem` needs no such
/// rule because the stop it records ends the item's motion.
///
/// ⛔ THE SPEED, NOT A BOOLEAN, for the same reason `SettledItem` carries one:
/// the difference between a hit and a placement is how fast it arrived, and each
/// consumer sets its own bar.
///
/// ⛔ AND WHICH BODIES. The swept path is the only place that knows them: a
/// fast item crosses a whole body in one tick and is past it at the end, so a
/// consumer that looks for a body where the item is now finds none, or finds a
/// body the item did not touch.
#[derive(Component, Clone, Debug, PartialEq)]
pub struct ItemStruckBody {
    pub impact_speed: f32,
    /// Every body the item's path entered this tick, in entity order.
    pub bodies: Vec<Entity>,
}

/// THIS ITEM IS AT REST ON SOMETHING and does not need stepping.
///
/// ⭐⭐ AN EXPLICIT FACT, because the alternative was asking `vel == ZERO` to
/// mean two states at once — *supported and sleeping* AND *a free body with no
/// initial impulse* — and the second one arrives the moment anything places an
/// item without throwing it. The match spawner and the Z-drop both do exactly
/// that, each with a comment saying gravity would take over; it did not, and they
/// hung in the air.
///
/// ⛔⛔ AND SIMPLY DELETING THE EARLY-OUT DOES NOT WORK — measured twice.
/// Stepping every item drops the whole AUTHORED population out of the world: an
/// authored placement is put down at rest and is not necessarily standing on
/// collision geometry the penetration predicate can see, so a room rebuild came
/// back with ZERO ground items where it had fifteen. Authored placements carry
/// this marker; things somebody threw, dropped or spawned do not.
#[derive(bevy::prelude::Component, Clone, Copy, Debug, Default)]
pub struct SettledItem {
    /// How fast the item was travelling on the tick geometry stopped it.
    ///
    /// ⭐⭐ PUBLISHED BY THE STEP THAT DESTROYS IT, which is the only place the
    /// answer exists. `ground_item_physics` applies gravity, finds the move
    /// blocked, and zeroes `vel` — so by the time any consumer runs, the speed
    /// the item hit at is gone. A consumer that reconstructs it from its own
    /// memory of last tick is wrong twice: a thrown item collides on its FIRST
    /// free tick, when the remembered speed is still the zero it had in a hand,
    /// and a falling one can cross a speed threshold on the gravity of the very
    /// tick it lands.
    ///
    /// ⭐ `0.0` MEANS "SETTLED WITHOUT IMPACT" and that is the honest default:
    /// an authored placement is put down at rest carrying this marker and never
    /// struck anything (see the note above).
    pub impact_speed: f32,
}

/// THIS ITEM HANGS WHERE IT GREW, as an apple hangs on its tree, and drops
/// when it ripens: [`carry_or_wake_settled_items`] keeps it settled, support
/// or none, until its time is out, and then asks for its support as it asks
/// of any settled item (an apple in mid-air falls the way its room pulls).
///
/// The countdown is at the item's room's pace, as the support step is, so a
/// held room's apples wait and bullet time slows them. Letting go of an item
/// that was picked off its tree ([`put_down`]) ends it: a thrown apple does
/// not hang again where it lands.
#[derive(bevy::prelude::Component, Clone, Copy, Debug, PartialEq)]
pub struct HangingItem {
    /// Seconds until it drops.
    pub seconds_left: f32,
    /// Seconds it hangs in all, for a picture that ripens over the wait.
    pub seconds: f32,
}

impl HangingItem {
    /// An item that hangs `seconds` from now.
    pub fn for_seconds(seconds: f32) -> Self {
        Self { seconds_left: seconds, seconds }
    }

    /// How far through its wait it is, from 0 (just grown) to 1 (ripe).
    pub fn ripeness(&self) -> f32 {
        if self.seconds <= 0.0 { 1.0 } else { (1.0 - self.seconds_left / self.seconds).clamp(0.0, 1.0) }
    }
}

/// HOW A LOOSE ITEM MOVES: its weight, and how it meets a surface.
///
/// An item without this component falls at [`GROUND_ITEM_GRAVITY`] and stops
/// on support without rebound. An item with it falls at `gravity_scale` of
/// that, and bounces off each surface: it keeps `bounce` of its speed into
/// the surface (back out of it) and `slide` of its speed along the surface. It
/// settles when it meets a floor and leaves it slower than `rest_speed`.
///
/// The domain that owns the item gives it this component before the item's
/// first step, and gives it again each tick it is missing (the bomb:
/// `ambition_abilities::ranged::bomb::weigh_bombs`). So it is a property
/// of the item, derived before each step, and not rollback state.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct ItemBody {
    /// Gravity on the item, as a multiple of [`GROUND_ITEM_GRAVITY`].
    pub gravity_scale: f32,
    /// The part of the speed into a surface that the item keeps, back out of
    /// the surface. `0` stops it on the surface.
    pub bounce: f32,
    /// The part of the speed along a surface that the item keeps at each
    /// contact with it.
    pub slide: f32,
    /// Below this canonical speed, an item that meets a floor settles, px/s.
    pub rest_speed: f32,
}

/// Apply an accepted body-impact response to a loose item's motion.
/// The game supplies the retained speed fraction and its upper limit.
pub fn rebound_item(body: &mut BodyKinematics, retained: f32, speed_limit: f32) {
    let velocity = body.vel.as_dvec2();
    let speed = (velocity.length() * f64::from(retained)).min(f64::from(speed_limit));
    body.vel = (-velocity.normalize_or_zero() * speed).as_vec2();
}

/// A loose item met a solid surface this tick, at this physical impact speed.
///
/// The surface twin of [`ItemStruckBody`]. It is the physical speed into the surface
/// (the part of the velocity along the surface normal): a bomb that skids
/// along a floor did not strike it.
///
/// ⛔ REPUBLISHED EVERY TICK by [`ground_item_physics`], as `ItemStruckBody`
/// is, so a consumer reads this tick's contact and never a stale one.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct ItemStruckSurface {
    pub impact_speed: f32,
}

/// Carry supported material with its surface, or wake it when support leaves.
/// A refused support query keeps the accepted body and its settled state.
pub fn carry_or_wake_settled_items(
    mut commands: Commands,
    time: Res<ambition_time::WorldTime>,
    collision: ambition_platformer2d_world::collision::CollisionWorld,
    // At each item's room's pace (ISL-1b): a held room's items wait.
    freeze: ambition_platformer2d_shared_tangle::lifecycle::RoomFreeze,
    gravity: ambition_platformer2d_shared_tangle::gravity::GravityCtx,
    portals: motion::ItemGeometry,
    mut settled: Query<(Entity, &mut BodyKinematics, &mut ae::SweepSample, &ItemCustody, Has<ItemStruckSurface>, Option<&mut HangingItem>), (With<SettledItem>, With<GroundItem>)>,
) {
    let live = freeze.live();
    let shared_dt = time.sim_dt();
    if shared_dt <= 0.0 { return; }
    let geometry = portals.geometry.as_deref();
    let solids = SolidsByRoom::build(&collision, settled.iter().map(|(entity, ..)| live.of(entity)));
    #[cfg(feature = "portal")]
    let placed = if solids.0.is_empty() {
        ambition_portal2d::PortalsByRoom::default()
    } else {
        ambition_portal2d::PortalsByRoom::collect(portals.placed.iter(), &portals.rooms)
    };
    #[cfg(not(feature = "portal"))]
    let _ = &portals.marker;
    for (entity, mut item, mut sweep, custody, struck_surface, hanging) in &mut settled {
        let dt = shared_dt * freeze.scale_of(entity);
        if dt <= 0.0 { continue; }
        if struck_surface { commands.entity(entity).remove::<ItemStruckSurface>(); }
        if !custody.in_world() { continue; }
        let before = *item;
        *sweep = ae::SweepSample::at_tick_end(before, Vec2::ZERO);
        let room = live.of(entity);
        if let Some(mut hanging) = hanging {
            hanging.seconds_left = (hanging.seconds_left - dt).max(0.0);
            if hanging.seconds_left > 0.0 {
                // Still on its stem: at rest where it grew, whatever is under it.
                *sweep = ae::SweepSample::at_rest(before, Vec2::ZERO);
                continue;
            }
            // Ripe: from this tick it is a settled item like any other.
            commands.entity(entity).remove::<HangingItem>();
        }
        let Some(world) = solids.raw(room) else { continue; };
        let down = gravity.dir_for(room, item.aabb());
        // Portal rates are published per shared second; the item spends its
        // room's pace of each one (portal R2).
        let admission = geometry.and_then(|geometry| geometry.motion_for(entity, room)).map(|policy|
            match ae::frame::thread::ClockRate::new(freeze.scale_of(entity)) {
                Ok(clock) => policy.on_clock(clock),
                Err(_) => policy,
            });
        let prepared = (|| -> Result<Option<ae::movement::PreparedBodyPose>, ae::frame::thread::Refusal> {
            let numeric = |reason| ae::frame::thread::Refusal { path: vec![], link: None,
                reason: ae::frame::thread::RefusalReason::Numeric(reason) };
            let reach = before.material.at(Vec2::ZERO).and_then(|map| map.length(2.0)).map_err(numeric)?;
            // The platform snapshot is at tick end. Query its previous pose.
            let Some(hit) = world.material_support(before, down, reach, 0.0, admission)? else { return Ok(None); };
            let velocity = hit.collider.velocity_in_root(&hit.contact, dt, admission)?;
            let pos = ae::frame::Sim2::IDENTITY.point_from_wide(before.pos.as_dvec2()
                + velocity.as_dvec2() * f64::from(dt)).map_err(numeric)?;
            let desired = BodyKinematics { pos, ..before };
            let prior = ae::SweepSample::at_rest(before, down);
            ae::movement::prepare_body_translation(world, &before, Some(&prior), desired, admission, &[]).map(Some)
        })();
        match prepared {
            Ok(Some(prepared)) => {
                let mut accepted = before;
                let mut record = ae::SweepSample::at_rest(before, down);
                prepared.commit(&mut accepted, Some(&mut record));
                // A support that carries the item into a pair carries it
                // through, as a flight does: the item owner takes the
                // crossing at the point its root reaches the mouth and the
                // item leaves the exit at the mapped carry. What is left of
                // the tick it stays at the exit; its support is behind it,
                // so it wakes into flight next tick.
                #[cfg(feature = "portal")]
                let crossed = (|| -> Result<Option<(BodyKinematics, ae::SweepSample, ambition_portal2d::PreparedPortalTransfer)>, ae::frame::thread::Refusal> {
                    let Some(tuning) = portals.tuning.as_deref() else { return Ok(None); };
                    let all = placed.in_room(room);
                    if all.is_empty() { return Ok(None); }
                    let numeric = |reason| ae::frame::thread::Refusal { path: vec![], link: None,
                        reason: ae::frame::thread::RefusalReason::Numeric(reason) };
                    let domain = before.canonical_material().map_err(numeric)?;
                    let cast = record.material_cast(&domain)?;
                    let backside = portals.backside.get(entity).ok().copied();
                    let Some(crossing) = ambition_portal2d::first_portal_crossing_through(&cast, all, backside, 1.0)
                        .map_err(|refusal| ae::frame::thread::Refusal { path: vec![], link: None, reason: refusal.reason })? else {
                        return Ok(None);
                    };
                    let at = BodyKinematics { pos: crossing.root.point, ..accepted };
                    let (transfer, _) = ambition_portal2d::prepare_body_crossing(at, None, crossing, all, admission, 0, tuning)?;
                    let travelled = ae::SweepSample { time: [record.time[0], crossing.root.world_time],
                        curr: crossing.root.point, ..record };
                    Ok(Some((*transfer.body(), travelled, transfer)))
                })();
                #[cfg(feature = "portal")]
                match crossed {
                    Ok(Some((arrived, travelled, transfer))) => {
                        let cooldown = portals.tuning.as_deref().map_or(0.0, |tuning| tuning.teleport_cooldown_s);
                        ambition_portal2d::commit_body_transfer(&mut commands, entity, &mut accepted, None, None, transfer, cooldown);
                        record = ae::SweepSample { time: [travelled.time[1], 1.0], ..ae::SweepSample::at_rest(arrived, down) };
                    }
                    Ok(None) => {}
                    Err(refusal) => {
                        // The carry would cross a pair it may not: the item
                        // keeps its place, as a refused support query does.
                        bevy::log::debug!(target: "ambition_portal::refusal", body=?entity, ?refusal,
                            "settled item carry refused at a portal");
                        *sweep = ae::SweepSample::at_tick_end(before, down);
                        continue;
                    }
                }
                item.set_if_neq(accepted);
                *sweep = record;
            }
            Ok(None) => {
                *sweep = ae::SweepSample::at_rest(before, down);
                commands.entity(entity).remove::<SettledItem>();
            }
            Err(refusal) => {
                *sweep = ae::SweepSample::at_tick_end(before, down);
                bevy::log::trace!(?entity, ?refusal, "item support refused");
            }
        }
    }
}

/// The composed solids of each live room the items of one system are in,
/// built once per room. With one live room it is the one world `solids()`
/// gave.
struct SolidsByRoom<'a>(Vec<(Option<LiveRoomInstance>, Option<std::borrow::Cow<'a, ae::World>>)>);

impl<'a> SolidsByRoom<'a> {
    fn build(
        collision: &'a ambition_platformer2d_world::collision::CollisionWorld,
        rooms: impl IntoIterator<Item = Option<LiveRoomInstance>>,
    ) -> Self {
        let mut built: Vec<(Option<LiveRoomInstance>, Option<std::borrow::Cow<'a, ae::World>>)> = Vec::new();
        for room in rooms {
            if built.iter().any(|(seen, _)| *seen == room) {
                continue;
            }
            let solids = collision
                .room(room.map(InRoomInstance).as_ref())
                .and_then(|collision| collision.solids());
            built.push((room, solids));
        }
        Self(built)
    }

    fn raw(&self, room: Option<LiveRoomInstance>) -> Option<&ae::World> {
        self.0.iter().find(|(seen, _)| *seen == room).and_then(|(_, solids)| solids.as_deref())
    }
}

/// An accepted arrival names where the items its bodies carry come back
/// (REL4).
///
/// A carried item's stored body is where it is put down if its holder is gone
/// ([`return_released_items`]); the hand draws it, and nothing else reads that
/// body while it is held. A crossing that moves the holder into another room's
/// chart left it in the chart it was taken in, so an orphan landed at the old
/// room's coordinates in the new room. At the arrival the stored position
/// becomes the holder's arrival position, which the transfer admitted for the
/// holder. Only the position: the stored material stays paired with its
/// [`HeldMaterialBasis`], so a release still applies the holder's scale change
/// once.
pub fn arrive_carried_items(world: &mut World, holders: &std::collections::BTreeSet<Entity>) {
    let arrived: std::collections::BTreeMap<Entity, Vec2> = holders
        .iter()
        .filter_map(|holder| world.get::<BodyKinematics>(*holder).map(|body| (*holder, body.pos)))
        .collect();
    if arrived.is_empty() {
        return;
    }
    let mut carried = world.query_filtered::<(&ItemCustody, &mut BodyKinematics), With<GroundItem>>();
    for (custody, mut body) in carried.iter_mut(world) {
        let ItemCustody::Held { holder } = *custody else { continue };
        if let Some(at) = arrived.get(&holder).filter(|at| body.pos != **at) {
            body.pos = *at;
        }
    }
}

/// Return an item to world custody when its holder no longer holds that item spec.
///
/// This runs before pickup command application so it reads settled hand state and cannot
/// immediately undo a same-tick pickup. The entity/`SimId` is preserved; release places
/// the item at the holder and clears velocity.
///
/// An item whose holder no longer exists (a stock lost, a body despawned) goes back into
/// the world where it was taken, under gravity: the one way an object outlives its
/// holder. A death that mints its body's weapon (`drops_held_item`) mints nothing for a
/// body that carries an object, so the object is not doubled.
pub fn return_released_items(
    mut commands: Commands,
    // The hand, and where the body is standing. `Option<&HeldItem>` rather than
    // `Has<..>`: an equip-SWAP leaves the body holding a DIFFERENT item, so
    // "there is a hand" is not the question — "is this object the thing in it"
    // is, and only the spec id can answer that.
    // ⛔⛔ AND WHETHER A MOVE IS HOLDING SOMETHING ELSE FOR A MOMENT. A brandish
    // OVERWRITES `HeldItem` with a temporary move weapon (the admiral's
    // gun-sword) and remembers what it displaced — so during those frames the
    // hand does not name the object this body has CUSTODY of, and comparing
    // against it dropped the real object on the floor. The move then ended and
    // rebuilt `HeldItem` from its remembered id, leaving the body logically
    // holding an item that was also lying in the world: ONE object, two owners
    //.
    holders: Query<(
        &BodyKinematics,
        Option<&HeldItem>,
        Option<&SupportedCarry>,
        Option<&ambition_combat::held_items::MoveBrandishedItem>,
    )>,
    mut carried: Query<(Entity, &GroundItem, &BodyKinematics, &mut ItemCustody, &HeldMaterialBasis)>,
    release_world: ItemReleaseWorld,
) {
    for (entity, item, body, mut custody, basis) in &mut carried {
        let ItemCustody::Held { holder } = *custody else {
            continue;
        };
        let Ok((kin, held, support, brandished)) = holders.get(holder) else {
            // The holder is gone, so nothing can say where its hand was: the
            // object comes back where its stored body names, the place of its
            // last binding or arrival (`arrive_carried_items`), admitted in
            // the item's room now. A refusal leaves it pending in custody of
            // the absent holder, and the next tick asks again.
            match release_world.prepare_orphan_release(entity, body) {
                Ok(prepared) => prepared.put_down(&mut commands, entity, &mut custody),
                Err(refusal) => warn_once!(?refusal, "an orphaned item's placement was refused; it waits"),
            }
            continue;
        };
        // Still the object in that hand — nothing to do. Compared by SPEC ID
        // rather than by "is there a hand at all", because an equip-SWAP leaves
        // the body holding a DIFFERENT item and orphans the old one just as
        // thoroughly as a Stow does.
        // ⭐ THE QUESTION IS CUSTODY, NOT WHAT IS VISIBLY IN THE HAND. While a
        // move is brandishing, the body's custody answer is what the brandish
        // DISPLACED; the drawn weapon is an overlay with no custody of its own.
        // Outside a brandish the two are the same string, which is why this read
        // like a hand comparison for so long.
        let in_custody = match brandished {
            Some(brandish) => brandish.previous.as_ref().map(|held| held.id()),
            None => held.map(|held| held.id()),
        };
        if in_custody == Some(item.spec.id.as_str()) {
            continue;
        }
        // The body let go: the object lands where that body is standing.
        let pos = support.filter(|support| release_world.rooms.of(holder) == release_world.rooms.of(support.supporter))
            .and_then(|support| holders.get(support.supporter).ok())
            .map_or(kin.pos, |(partner, ..)| SupportedCarry::anchor(kin, partner, Vec2::Y));
        match put_down(&mut commands, entity, body, &mut custody, *basis, kin, &release_world, pos) {
            Ok(()) => { commands.entity(holder).remove::<SupportedCarry>(); }
            Err(refusal) => warn!(?refusal, "item put-down refused"),
        }
    }
}

/// Derive room residency from item custody.
///
/// An item held by a travelling/nonresident holder follows that holder via
/// `InCustodyOf`; an item held by a room-resident fixture remains resident; an
/// `InWorld` item is resident in the active room. This projection is recomputed each
/// tick from rollback-authoritative `ItemCustody`, including transition frames, so it
/// needs no independent rollback state.
pub fn project_custody_onto_residency(
    mut commands: Commands,
    items: Query<
        (
            Entity,
            &ItemCustody,
            Option<&ambition_platformer2d_shared_tangle::lifecycle::InCustodyOf>,
        ),
        With<GroundItem>,
    >,
    // Residency follows the holder's actual `RoomResident` status, not merely
    // room scope. This makes nested custody transitive. A missing holder is
    // treated as resident so an orphaned item is retired with the room.
    // An orphan is released by `return_released_items` on the next tick.
    existing: Query<()>,
    residents: Query<(), ambition_platformer2d_shared_tangle::lifecycle::RoomResident>,
) {
    use ambition_platformer2d_shared_tangle::lifecycle::{CustodyDurability, InCustodyOf};
    for (entity, custody, suspended) in &items {
        let holder = match *custody {
            ItemCustody::InWorld => None,
            ItemCustody::Held { holder } => {
                // A holder that is GONE: the object is an orphan and stays
                // resident, so the room it is in still retires it. A holder that
                // exists and is a ROOM RESIDENT — a room fixture's hand — keeps
                // the object resident too. Anything else is a holder that
                // travels: the session-scoped home avatar, or a room-scoped body
                // whose own residency is suspended by custody.
                if existing.get(holder).is_err() || residents.get(holder).is_ok() {
                    None
                } else {
                    Some(holder)
                }
            }
        };
        match (holder, suspended) {
            // Already says what it should say.
            (Some(holder), Some(InCustodyOf { custodian, .. })) if *custodian == holder => {}
            (Some(holder), _) => {
                // ⭐ RESTORED: this domain SAVES `ItemCustody` and applies it
                // again on load, so the occurrence row is one the loader can
                // answer for. Stated here rather than inferred by the save from
                // a marker it happens to find on the subject.
                commands.entity(entity).insert(InCustodyOf {
                    custodian: holder,
                    durability: CustodyDurability::Restored,
                });
            }
            (None, Some(_)) => {
                commands.entity(entity).remove::<InCustodyOf>();
            }
            (None, None) => {}
        }
    }
}

/// WHERE A CARRIED OCCURRENCE CAME TO REST — the second producer of the
/// whereabouts ledger, and the first one that outlives the thing it describes.
///
/// Custody answers *"in a hand"*, which suppresses re-authoring for exactly as
/// long as the hand exists. An object PUT DOWN is in nobody's custody, so
/// custody can say nothing about it — and the room it was dropped in destroys it
/// on unload, after which the world's only memory of where it was is this row.
///
/// it tracks only occurrences the ledger ALREADY remembers. The condition
/// is `remembers(sim_id)`, which on the tick a hand empties is still the
/// outgoing `InCustody` row — so the population is exactly "things somebody
/// carried, and runtime mints", never "every object in the room". A runtime
/// mint is admitted where it lies (`AuthoredOccurrences::admit_mints`):
/// nothing authored it, so no record can rebuild it when its room is live
/// again (OW3). A producer that recorded every
/// authored occurrence's position would be the universal instance registry this
/// ledger exists to not be, and would rewrite an enemy's row on every step it
/// took.
///
/// item-domain producer, generic vocabulary. The ledger's rows are
/// occurrence-generic; a producer must read a POSITION, and there is no generic
/// position for a simulated occurrence — so the producers live with the families
/// that have one. Room transition still knows nothing about items.
pub fn record_placed_ground_items(
    room_set: Option<ambition_platformer2d_world::rooms::LiveRoomSpecs>,
    items: Query<
        (
            Entity,
            &ambition_platformer2d_shared_tangle::sim_id::SimId,
            &BodyKinematics,
            &ItemCustody,
            // A runtime mint (`Dynamic`) enters the ledger where it lies; see
            // `AuthoredOccurrences::admit_mints`. An authored item does not:
            // its record rebuilds it.
            Option<&ambition_platformer2d_shared_tangle::construction::SpawnOrigin>,
        ),
        With<ambition_platformer2d_shared_tangle::lifecycle::RoomScopedEntity>,
    >,
    occurrences: Option<
        ResMut<ambition_platformer2d_shared_tangle::lifecycle::AuthoredOccurrences>,
    >,
    // The tick a mint enters on: a rewind of its room takes it out (ISL-2d).
    tick: Option<Res<ambition_time::SimTick>>,
) {
    let (Some(room_set), Some(mut occurrences)) = (room_set, occurrences) else {
        return;
    };
    // The mints the ledger does not hold yet, by room. Admitted before the
    // placements below, so a mint is placed in the tick it appears.
    let mut mints: std::collections::BTreeMap<
        String,
        std::collections::BTreeMap<ambition_platformer2d_shared_tangle::sim_id::SimId, Vec2>,
    > = std::collections::BTreeMap::new();
    let mut marks: Vec<ambition_platformer2d_shared_tangle::sim_id::SimId> = Vec::new();
    let mut entered = Vec::new();
    for (entity, sim_id, ground, custody, origin) in &items {
        let minted = matches!(
            origin,
            Some(ambition_platformer2d_shared_tangle::construction::SpawnOrigin::Dynamic { .. })
        );
        // The mark is PROVENANCE and is kept for a mint in ANY custody and with
        // any row: a mint carried the tick it was made enters the ledger as
        // `InCustody`, and still ends as a mint (`compact_ended_mints`).
        if minted && !occurrences.is_mint(sim_id) {
            marks.push(sim_id.clone());
            if let (Some(room), Some(tick)) = (room_set.live().of(entity), tick.as_deref()) {
                entered.push((
                    ambition_platformer2d_shared_tangle::lifecycle::RoomWrite { room, tick: tick.0 },
                    sim_id.clone(),
                ));
            }
        }
        if !minted || !custody.in_world() || occurrences.remembers(sim_id) {
            continue;
        }
        let Some(definition) = room_set.definition_of(entity) else {
            continue;
        };
        let room = &room_set.rooms().spec(definition).id;
        mints.entry(room.clone()).or_default().insert(sim_id.clone(), ground.pos);
    }
    occurrences.mark_mints(marks);
    occurrences.note_mints_entered(entered);
    for (room, admitted) in mints {
        occurrences.admit_mints(&room, admitted);
    }
    // An item put down comes to rest in the live room it is in, so with two
    // live rooms both rooms' placements are recorded (OW1 cut 7d). BTreeMaps,
    // not the query's order: this value reaches a construction plan, and an
    // archetype-ordered read here is a determinism bug that reproduces
    // perfectly on one machine.
    //
    // ⭐ ONLY THE TICK IT COMES TO REST (IR3). A row already `Placed` is not
    // written again while its item moves: the live pose is the body's, and
    // a ledger that followed it copied every dormant row, hashed them again
    // and rebuilt the retained recipes on every moving tick.
    // [`capture_resting_item_poses`] writes the pose into the row at the cuts
    // that read it: a checkpoint commit and an accepted room retirement.
    let mut rooms: std::collections::BTreeMap<
        String,
        std::collections::BTreeMap<ambition_platformer2d_shared_tangle::sim_id::SimId, Vec2>,
    > = std::collections::BTreeMap::new();
    for (entity, sim_id, ground, custody, _) in &items {
        if !custody.in_world() {
            continue;
        }
        // AN OCCURRENCE COMES TO REST ONLY OUT OF A HAND, and that is an
        // invariant, not a filter. An object cannot change rooms without being
        // carried: picked up in A (the row becomes `InCustody`), carried, put
        // down in B (this writes `Placed { B }`). A `Placed` row naming another
        // room is a stale duplicate the world should not be holding.
        // `republish_placements` refuses `None` and `Consumed` itself; whether a
        // `Placed` row elsewhere is a relocation needs the custody history this
        // producer sees, so the refusal of it stays here.
        if !matches!(
            occurrences.whereabouts(sim_id),
            Some(ambition_platformer2d_shared_tangle::lifecycle::OccurrenceWhereabouts::InCustody)
        ) {
            continue;
        }
        let Some(definition) = room_set.definition_of(entity) else {
            continue;
        };
        let room = &room_set.rooms().spec(definition).id;
        rooms.entry(room.clone()).or_default().insert(sim_id.clone(), ground.pos);
    }
    for (room, placed) in rooms {
        republish_room_placements(&mut occurrences, &room, placed);
    }
}

/// Write each placement into the ledger. Empty refusals by construction: the
/// caller offers only rows the ledger holds as live. Checked rather than
/// discarded so that the day a second producer appears, or a filter drifts,
/// the loss is loud instead of an object that quietly stops existing when its
/// room unloads.
fn republish_room_placements(
    occurrences: &mut ambition_platformer2d_shared_tangle::lifecycle::AuthoredOccurrences,
    room: &str,
    placed: std::collections::BTreeMap<ambition_platformer2d_shared_tangle::sim_id::SimId, Vec2>,
) {
    let refused = occurrences.republish_placements(room, placed);
    debug_assert!(
        refused.is_empty(),
        "the ledger refused placements this producer should never have offered: {refused:?}"
    );
}

/// The live pose of each item lying in a live room whose ledger row places it
/// in that room (IR3): the value the row holds at a cut, read from the body
/// that owns it between cuts.
///
/// An item's center, as [`record_placed_ground_items`] records it. Rows of
/// other kinds, items in a hand, and a row naming another room are not read.
#[derive(bevy::ecs::system::SystemParam)]
pub struct RestingItemPoses<'w, 's> {
    room_set: Option<ambition_platformer2d_world::rooms::LiveRoomSpecs<'w, 's>>,
    items: Query<
        'w,
        's,
        (Entity, &'static ambition_platformer2d_shared_tangle::sim_id::SimId, &'static BodyKinematics, &'static ItemCustody),
        With<ambition_platformer2d_shared_tangle::lifecycle::RoomScopedEntity>,
    >,
}

impl RestingItemPoses<'_, '_> {
    /// Each placed item's live center, by the room its row names. Only the
    /// rows `ledger` places in a live room are looked up.
    pub fn of(
        &self,
        ledger: &ambition_platformer2d_shared_tangle::lifecycle::AuthoredOccurrences,
    ) -> std::collections::BTreeMap<String, std::collections::BTreeMap<ambition_platformer2d_shared_tangle::sim_id::SimId, Vec2>> {
        let mut poses: std::collections::BTreeMap<String, std::collections::BTreeMap<_, _>> =
            std::collections::BTreeMap::new();
        let Some(room_set) = self.room_set.as_ref() else {
            return poses;
        };
        // Nothing is placed in a live room on most ticks: no item is visited.
        let placed_live = room_set
            .live_rooms()
            .any(|(_, definition)| ledger.placed_in(&room_set.rooms().spec(definition).id).next().is_some());
        if !placed_live {
            return poses;
        }
        for (entity, sim_id, body, custody) in &self.items {
            if !custody.in_world() {
                continue;
            }
            let Some(definition) = room_set.definition_of(entity) else {
                continue;
            };
            let room = &room_set.rooms().spec(definition).id;
            if matches!(
                ledger.whereabouts(sim_id),
                Some(ambition_platformer2d_shared_tangle::lifecycle::OccurrenceWhereabouts::Placed { room: recorded, .. })
                    if recorded == room
            ) {
                poses.entry(room.clone()).or_default().insert(sim_id.clone(), body.pos);
            }
        }
        poses
    }
}

/// Write each placed item's live pose into its ledger row (IR3), at a cut
/// that reads the row: a checkpoint commit, and an accepted room retirement
/// (`RetainedPoseCapture`). A row already at the pose is not written, so the
/// shared rows are copied only when an item moved since the last cut.
pub fn capture_resting_item_poses(
    poses: RestingItemPoses,
    occurrences: Option<ResMut<ambition_platformer2d_shared_tangle::lifecycle::AuthoredOccurrences>>,
) {
    let Some(mut occurrences) = occurrences else {
        return;
    };
    let mut moved = poses.of(&occurrences);
    for (room, placed) in moved.iter_mut() {
        placed.retain(|sim_id, at| {
            !matches!(
                occurrences.whereabouts(sim_id),
                Some(ambition_platformer2d_shared_tangle::lifecycle::OccurrenceWhereabouts::Placed {
                    room: recorded,
                    at: recorded_at,
                }) if recorded == room && recorded_at == at
            )
        });
    }
    moved.retain(|_, placed| !placed.is_empty());
    for (room, placed) in moved {
        republish_room_placements(&mut occurrences, &room, placed);
    }
}

/// Authored axe held item: a keep-on-use heavy melee swing (placeholder tuning).
pub fn axe_spec() -> HeldItemSpec {
    ambition_characters::brain::held_item_by_id("axe").expect("axe is a built-in held item")
}

/// Authored javelin held item: a *pure throwable* (no melee/ranged verb), so
/// using it (`Attack` while holding) throws it — the `ThrowOnUse` behavior.
pub fn javelin_spec() -> HeldItemSpec {
    ambition_characters::brain::held_item_by_id("javelin").expect("javelin is a built-in held item")
}

/// The laser gun-sword as a *player* held item — the same authored `gun_sword`
/// the pirates carry (`ambition_characters::brain::held_item_by_id`). Picking it up replaces
/// the player's melee swing with the item's *ranged* verb, so `Attack` fires a
/// laser bolt instead of swinging — the unification the pirates will share once
/// their dedicated sniper mode is dropped (see TODO).
pub fn gunsword_spec() -> HeldItemSpec {
    ambition_characters::brain::held_item_by_id("gun_sword")
        .expect("gun_sword is a built-in held item")
}

/// Resolve a catalog [`ambition_items::Item`]'s held-item spec, for equipping from
/// a non-pickup source (the inventory menu). The three wired weapons each have a
/// spec; everything else returns `None`.
pub fn held_spec_for_item(
    catalog: &ambition_items::ItemCatalog,
    item: ambition_items::Item,
) -> Option<HeldItemSpec> {
    catalog
        .held_item_id(item)
        .and_then(ambition_characters::brain::held_item_by_id)
}

/// Resolve an item's authored ID through the canonical held-item table.
///
/// Durable inventory stores the ID, not a second copy of the spec.
/// Every caller must resolve the same authored item definition.
pub fn held_spec_by_id(id: &str) -> Option<HeldItemSpec> {
    ambition_characters::brain::held_item_by_id(id)
}

/// TAKE custody of a held item — one operation, both ends.
///
/// Attach [`HeldItem`] and re-derive the body's repertoire for the hand it now
/// has. Every way a body comes to hold a weapon calls this: the world
/// pickup ([`pickup_held_item_system`]) and the inventory menu. There is no
/// second place that writes half of it.
///
/// ⛔ NOTHING ELSE IS WRITTEN. This used to name a catalog slot on
/// `OwnedItems` as well — a process-global mirror of "some body holds X" that
/// four seats could not share (I1, 2026-09-02). The hand IS the record; a
/// reader that wants the catalog's view of it projects with [`item_in_hand`].
///
/// `grant` belongs to the sites that confer a quantity with no object — `<<give_item>>`, the
/// shop, ability drops.
///
/// `held` states what the hand's item is ([`HeldSource`]): the caller knows
/// whether it took an object, a bag's quantity or the body's own equipment.
pub fn equip_held_spec(
    commands: &mut Commands,
    player: Entity,
    repertoire: &mut RepertoireQueryItem<'_, '_>,
    held: HeldItem,
) {
    // The hand becomes exactly this item: a body holds one thing, and every
    // caller has emptied the hand (or found it empty) before taking custody.
    repertoire.refold(ambition_characters::repertoire::Hand::Holding(&held.spec));
    commands.entity(player).insert(held);
}

/// A body takes an item that lies in the world into its empty hand: the one
/// take of a ground item, for a press and for an errand alike.
pub fn take_ground_item(
    commands: &mut Commands,
    body: Entity,
    repertoire: &mut RepertoireQueryItem<'_, '_>,
    item: Entity,
    ground: &GroundItem,
    item_body: &BodyKinematics,
    custody: &mut ItemCustody,
    holder_kin: &BodyKinematics,
) {
    commands.entity(item).insert(HeldMaterialBasis(holder_kin.material));
    // CUSTODY: the ONE take-custody operation, shared with the inventory menu.
    equip_held_spec(commands, body, repertoire, HeldItem::occurrence(ground.spec.clone()));
    *custody = ItemCustody::Held { holder: body };
    // ⭐ THE RELEASE IS OVER, so the fact it recorded is retracted —
    // and `arm_thrown_bombs` puts out the fuse on the same tick,
    // because it is chained ahead of the ticker. Catching a live bomb
    // is now a defined outcome rather than a race the ticker wins.
    commands.entity(item).remove::<ReleasedAs>();
    // A carried item is not in flight. This is no longer what keeps
    // the fuse honest — `ReleasedAs` is — but a held object with a
    // stale world velocity would resume mid-arc the moment it is put
    // back down.
    let resting = BodyKinematics { vel: Vec2::ZERO, ..*item_body };
    commands.entity(item).insert((resting, ae::SweepSample::at_tick_end(resting, Vec2::ZERO)));
}

/// Empty a body's hand of whatever it holds as ONE transition, so the
/// repertoire is folded once for the hand it is left with rather than once per
/// queued removal.
pub fn empty_hand(
    commands: &mut Commands,
    player: Entity,
    repertoire: &mut RepertoireQueryItem<'_, '_>,
) {
    repertoire.refold(ambition_characters::repertoire::Hand::Empty);
    commands.entity(player).remove::<(HeldItem, SupportedCarry)>();
}

/// [`empty_hand`] for a caller holding the whole `World`: the repertoire is
/// folded for the empty hand, and the hand and any shared carry it led end
/// together, so the supporter is free again.
pub fn empty_hand_in_world(world: &mut World, body: Entity) {
    ambition_combat::hand::refold_in_world_with_held(world, body, None);
    if let Ok(mut entity) = world.get_entity_mut(body) {
        entity.remove::<(HeldItem, SupportedCarry)>();
    }
}

/// The catalog [`Item`](ambition_items::Item) a body's hand holds, if the
/// hand holds something the catalog has a row for: a [`HeldItem`] whose id
/// maps through `ItemCatalog::item_by_held_item_id` (the pirates' `gun_sword_heavy` maps
/// to nothing and reads as an empty hand, as it always did). The ONE
/// projection every menu-side "is it equipped" reads.
pub fn item_in_hand(
    catalog: &ambition_items::ItemCatalog,
    held: Option<&HeldItem>,
) -> Option<ambition_items::Item> {
    held.and_then(|held| catalog.item_by_held_item_id(held.id()))
}

/// Put what a menu asked for in the participant's hand, or empty it. (sim)
///
/// The hand's own applier of [`ambition_items::ItemEquipRequested`] (for a
/// held item; an ability is worn by
/// `ambition_platformer2d_items::narrative::apply_item_equips`) and of
/// [`ambition_items::ItemStowRequested`]. Each request acts on the one body
/// its participant drives, on the tick it is stamped for, so a rewind across
/// it replays it and a seat changes only its own hand. Of one participant's
/// requests on one tick, the last equip wins over a stow. An item that is not
/// owned is refused with a log.
pub fn apply_hand_requests(world: &mut World, mut reads: Local<Option<HandReads>>) {
    use std::collections::BTreeMap;
    let reads = reads.get_or_insert_with(|| HandReads::new(world));
    // What each participant's hand ends the tick holding: `None` empty.
    let mut wanted: BTreeMap<ambition_characters::control::PlayerSlot, Option<ambition_items::Item>> = BTreeMap::new();
    let mut bodies: BTreeMap<ambition_characters::control::PlayerSlot, Option<Entity>> = BTreeMap::new();
    {
        let (mut equips, mut stows, items, drivers, owned) = reads.get_mut(world).expect("the hand's requests are installed");
        let catalog = items.get();
        for stow in stows.read() {
            wanted.insert(stow.participant, None);
        }
        for equip in equips.read() {
            if held_spec_for_item(catalog, equip.item).is_none() {
                // An ability, or nothing a hand holds: not this applier's.
                continue;
            }
            // Refused here, so it does not undo a stow of the same tick.
            if !owned.has(equip.item) {
                warn!("an equip of {:?} into a hand was asked for, and it is not owned", equip.item);
                continue;
            }
            wanted.insert(equip.participant, Some(equip.item));
        }
        for participant in wanted.keys() {
            let mut driving = drivers.iter().filter(|(_, driver)| driver.0 == *participant);
            let body = match (driving.next(), driving.next()) {
                (Some((body, _)), None) => Some(body),
                _ => None,
            };
            bodies.insert(*participant, body);
        }
    }
    for (participant, item) in wanted {
        let Some(body) = bodies[&participant] else {
            warn!("a hand request of {participant:?} was refused: it drives no one body");
            continue;
        };
        match world.run_system_cached_with(change_hand, (body, item)) {
            Ok(Ok(_)) => {}
            Ok(Err(refusal)) => warn!("a hand request of {participant:?} for {item:?} was refused: {}", refusal.code()),
            Err(error) => warn!(%error, "the hand could not take a request of {participant:?}"),
        }
    }
}

/// The stamped requests [`apply_hand_requests`] reads.
pub type HandReads = bevy::ecs::system::SystemState<(
    ReplayMessageReader<'static, 'static, ambition_items::ItemEquipRequested>,
    ReplayMessageReader<'static, 'static, ambition_items::ItemStowRequested>,
    ambition_items::ItemCatalogRead<'static>,
    Query<'static, 'static, (Entity, &'static ambition_characters::control::DrivingParticipant)>,
    Res<'static, ambition_items::OwnedItems>,
)>;

/// Why the hand refused a change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandRefusal {
    /// The body has no hand (no repertoire).
    NoHand,
    /// The item is not one a hand holds.
    NotHeld,
    /// The bag does not hold the item.
    NotOwned,
    /// What the hand carries could not be put down.
    NoRoomToRelease,
    /// The hand holds the body's own equipment or a move's prop, which is
    /// not the participant's to put away or replace.
    NotTheParticipants,
}

impl HandRefusal {
    /// The refusal's code in an action result.
    pub fn code(self) -> &'static str {
        match self {
            Self::NoHand => "no_hand",
            Self::NotHeld => "not_held_in_a_hand",
            Self::NotOwned => "not_owned",
            Self::NoRoomToRelease => "no_room_to_release",
            Self::NotTheParticipants => "hand_holds_its_own",
        }
    }
}

/// What a hand change did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandChange {
    /// The hand holds the item now, or is empty now.
    Changed,
    /// The hand already held that, or was already empty.
    Unchanged,
}

/// THE HAND'S ONE CHANGE: `body`'s hand ends holding `item`, or empty for
/// `None`. Whatever it carries is put down first (an admitted release), then
/// the hand is emptied and takes the new item. The menu's stamped requests
/// ([`apply_hand_requests`]) and a script's `equip` and `stow` both come here.
#[allow(clippy::too_many_arguments)]
pub fn change_hand(
    In((body, item)): In<(Entity, Option<ambition_items::Item>)>,
    mut commands: Commands,
    mut owned: ResMut<ambition_items::OwnedItems>,
    items: ambition_items::ItemCatalogRead,
    mut hands: Query<RepertoireQuery>,
    kinematics: Query<&BodyKinematics>,
    supports: Query<&SupportedCarry>,
    mut carried: Query<(Entity, &GroundItem, &BodyKinematics, &mut ItemCustody, &HeldMaterialBasis)>,
    release_world: ItemReleaseWorld,
) -> Result<HandChange, HandRefusal> {
    let catalog = items.get();
    let spec = match item {
        None => None,
        Some(item) => {
            let spec = held_spec_for_item(catalog, item).ok_or(HandRefusal::NotHeld)?;
            if !owned.has(item) {
                return Err(HandRefusal::NotOwned);
            }
            Some(spec)
        }
    };
    let mut repertoire = hands.get_mut(body).map_err(|_| HandRefusal::NoHand)?;
    // POSSESSION MOVES NO GOODS. A seat driving a pirate does not put the
    // pirate's own gun-sword into the bag, nor swap it out of existence.
    if repertoire.held.is_some_and(|held| matches!(held.source, HeldSource::Own | HeldSource::Prop)) {
        return Err(HandRefusal::NotTheParticipants);
    }
    let carrying = carried.iter().any(|(_, _, _, custody, _)| custody.held_by(body));
    let unchanged = match &spec {
        Some(spec) => repertoire.held.is_some_and(|held| held.id() == spec.id.as_str() && held.source.is_stored()),
        None => repertoire.held.is_none() && !carrying,
    };
    if unchanged {
        return Ok(HandChange::Unchanged);
    }
    // A STOW POCKETS A STOCK. An object of an item the bag stacks (a bomb
    // picked up off the floor), with room for one more, goes into the bag
    // instead of onto the floor. The bag receives the quantity HERE, in the
    // same change that lets go of the object, so the room it counted is the
    // room it fills: a second stow into the last free place finds it full
    // and puts its object down. The object is marked, and the item domain
    // ends it this tick (`ambition_platformer2d_items::pickups::pocket_objects`).
    let mut pockets: Vec<(Entity, ambition_items::Item)> = Vec::new();
    let pocket_of = |ground: &GroundItem, pockets: &[(Entity, ambition_items::Item)]| {
        let item = catalog.item_by_held_item_id(ground.spec.id.as_str())?;
        let pending = pockets.iter().filter(|(_, pocketed)| *pocketed == item).count() as u32;
        let fits = catalog.stack(item).is_some_and(|stack| stack > 1 && owned.count(item).saturating_add(pending) < stack);
        (spec.is_none() && fits).then_some(item)
    };
    let prepared = (|| {
        let mut releases = Vec::new();
        for (item, ground, stored, custody, basis) in &carried {
            if !custody.held_by(body) { continue; }
            if let Some(stock) = pocket_of(ground, &pockets) {
                pockets.push((item, stock));
                continue;
            }
            let holder = kinematics.get(body).map_err(|_| ae::frame::thread::Refusal {
                path: Vec::new(), link: None, reason: ae::frame::thread::RefusalReason::MissingMaterial,
            })?;
            let pos = supports.get(body).ok()
                .filter(|support| release_world.rooms.of(body) == release_world.rooms.of(support.supporter))
                .and_then(|support| kinematics.get(support.supporter).ok())
                .map_or(holder.pos, |partner| SupportedCarry::anchor(holder, partner, Vec2::Y));
            releases.push((item, release_world.prepare_release(body, Some(item), holder, stored, *basis, pos, Vec2::ZERO)?));
        }
        Ok::<_, ae::frame::thread::Refusal>(releases)
    })();
    let releases = match prepared {
        Ok(releases) => releases,
        Err(refusal) => {
            debug!(?refusal, "hand change refused");
            return Err(HandRefusal::NoRoomToRelease);
        }
    };
    for (item, released) in releases {
        if let Ok((_, _, _, mut custody, _)) = carried.get_mut(item) {
            released.put_down(&mut commands, item, &mut custody);
        }
    }
    for (object, stock) in pockets {
        // Counted above against the same bag, so it fits.
        let received = owned.grant(catalog, stock, 1);
        debug_assert_eq!(received, 1, "a pocket the stow counted room for");
        commands.entity(object).insert(Pocketed { by: body });
    }
    // The hand holds one thing: empty it, then take the new one. An equip
    // from the bag holds one of its quantities, not a new object.
    empty_hand(&mut commands, body, &mut repertoire);
    if let Some(spec) = spec {
        equip_held_spec(&mut commands, body, &mut repertoire, HeldItem::stored(spec));
    }
    Ok(HandChange::Changed)
}

/// RELEASE custody of a held item — the twin of [`equip_held_spec`].
///
/// Detach [`HeldItem`] and re-derive the repertoire for the emptied hand. The
/// body stops holding it here and nowhere else.
///
/// Physical instances leave custody through an admitted release. Menu requests
/// prepare that release before this operation changes the hand.
pub fn unequip_held(
    commands: &mut Commands,
    player: Entity,
    repertoire: &mut RepertoireQueryItem<'_, '_>,
) {
    repertoire.refold_with_held(None);
    commands.entity(player).remove::<(HeldItem, SupportedCarry)>();
}

/// EVERY BODY WHOSE PRESSES ARE SOMEBODY'S — the population a press-gated item
/// action acts on.
///
/// ⭐⭐ ONE ANSWER FOR EVERY ITEM VERB, because three of them asked the same
/// question separately and all three got it wrong the same way. Pickup, throw and
/// held-weapon fire each read `ControlledSubject`, which is ONE entity — correct
/// for the adventure game, where you drive one body, and wrong for a Smash stage
/// with two people on the couch. The second seat could not pick anything up, and
/// what it looked like from the sofa is a bomb that ignores you
///.
///
/// ⛔ IT IS A UNION, NOT A REPLACEMENT. `ControlledSubject` is still the answer
/// for a possessed body in a room with no match around it, and `DrivingParticipant`
/// is the answer for a seat. Dropping either would move the defect rather than
/// fix it.
///
/// ⛔⛔ ORDERED BY STABLE IDENTITY, NEVER BY QUERY ORDER. Two bodies standing on
/// one bomb is exactly the case this population exists for, and Bevy iteration
/// order is not a fact a resimulation reproduces — bevy_ggrs destroys and
/// recreates rollback entities, so the raw id a rewind sees is not the one the
/// confirmed timeline saw (ADR 0023). Whoever gets the bomb has to be decided by
/// something both timelines agree on.
#[derive(bevy::ecs::system::SystemParam)]
pub struct DrivenBodies<'w, 's> {
    /// ⚠ `Option`: a composition with no possession road registers no
    /// `ControlledSubject`, and "nobody is driving a possessed body here" is an
    /// ordinary answer rather than a reason to panic the app. The seat half
    /// below still answers on its own.
    controlled: Option<Res<'w, ambition_platformer2d_shared_tangle::markers::ControlledSubject>>,
    seats: Query<
        'w,
        's,
        (
            Entity,
            Option<&'static ambition_platformer2d_shared_tangle::sim_id::SimId>,
        ),
        With<ambition_characters::control::DrivingParticipant>,
    >,
}

impl DrivenBodies<'_, '_> {
    /// The driven bodies, deduplicated, in an order a rewind reproduces.
    pub fn entities(&self) -> Vec<Entity> {
        let mut seated: Vec<(Option<String>, Entity)> = self
            .seats
            .iter()
            .map(|(entity, sim)| (sim.map(|id| id.as_str().to_string()), entity))
            .collect();
        seated.sort_by(|a, b| a.0.cmp(&b.0));
        let mut out: Vec<Entity> = Vec::with_capacity(seated.len() + 1);
        // The possessed subject first: a body somebody is DRIVING outranks a
        // seat it may also occupy, and putting it first keeps the single-subject
        // adventure road byte-identical to what it was.
        if let Some(subject) = self.controlled.as_deref().and_then(|held| held.0) {
            out.push(subject);
        }
        for (_, entity) in seated {
            if !out.contains(&entity) {
                out.push(entity);
            }
        }
        out
    }
}

/// A hand can take this item only through an assigned fetch errand.
#[derive(Component, Clone, Copy)]
pub struct ErrandPickupOnly;

/// A story's object (a ground item's `errand_only_where_placed`): while it
/// lies in the room its author placed it in (its `SpawnOrigin::Authored`
/// source), a press does not take it, only an assigned fetch errand. In
/// another room any hand takes it. It is a rule, not a state: the pickup reads
/// where the item lies each time.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct ErrandOnlyWherePlaced;

/// Whether an item lies in the room its author placed it in: the live room
/// `room` instantiates its `SpawnOrigin::Authored` source.
fn lies_where_placed(
    origin: Option<&ambition_platformer2d_shared_tangle::construction::SpawnOrigin>,
    room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
    specs: Option<&ambition_platformer2d_world::rooms::LiveRoomSpecs>,
) -> bool {
    let Some(ambition_platformer2d_shared_tangle::construction::SpawnOrigin::Authored { source, .. }) = origin else {
        return false;
    };
    room.and_then(|room| specs?.definition_in(room)).is_some_and(|definition| definition.spec().id == *source)
}

/// `Attack` while empty-handed and overlapping a `GroundItem` picks it up:
/// stash the current action set, overlay the item's verbs, attach `HeldItem`.
///
/// SUBJECT-GENERIC (like `fire_held_ranged_system`): it acts on the
/// [`ControlledSubject`](ambition_platformer2d_shared_tangle::markers::ControlledSubject)
/// — the body you are DRIVING physically grabs the item — reading that body's own
/// `ActorControl` (brain output), not a player-identity-specific input path. The
/// held item is EXPLICITLY owned by the controlled body; the catalog grant lands
/// on the global `OwnedItems` home inventory. One item at a time: a body already
/// holding an item (or the portal gun) can't grab another.
///
/// this is a PRESS-gated action, and that is why it stays on one subject
/// while the touch-collectors are body-generic. Picking a weapon off the floor
/// spends an Attack press on a specific body's `ActorControl`; walking into a
/// coin spends nothing. The `ControlledSubject` here is not a player-centrism
/// leftover — it is "the body whose press this is". The touch-collect fork lives
/// in `body::pickups`.
///
/// it does not DESTROY the item. See [`ItemCustody`].
pub fn pickup_held_item_system(
    mut commands: Commands,
    driven: DrivenBodies,
    mut bodies: Query<(&mut ActorControl, &BodyKinematics, RepertoireQuery)>,
    mut grounds: Query<
        (Entity, &GroundItem, &BodyKinematics, &mut ItemCustody, Option<&ambition_platformer2d_shared_tangle::construction::SpawnOrigin>, Has<ErrandOnlyWherePlaced>),
        Without<ErrandPickupOnly>,
    >,
    // A body picks up only an item in its own live room (OW1 cut 4).
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    specs: Option<ambition_platformer2d_world::rooms::LiveRoomSpecs>,
) {
    for player in driven.entities() {
        let Ok((mut control, kin, mut repertoire)) = bodies.get_mut(player) else {
            continue;
        };
        // One item at a time.
        if repertoire.held.is_some() {
            continue;
        }
        // Gameplay authority is the body's brain-resolved `ActorControl`.
        if !control.0.melee_pressed {
            continue;
        }
        // The reach of the body is its collision box, as its last step turned it.
        let player_aabb = kin.aabb();
        for (item, ground, item_body, mut custody, origin, kept) in &mut grounds {
            // Only an item that is IN THE WORLD, in the body's live room, can
            // be grabbed.
            if !custody.in_world() || rooms.of(item) != rooms.of(player) {
                continue;
            }
            if kept && lies_where_placed(origin, rooms.of(item), specs.as_ref()) {
                continue;
            }
            let ground_aabb = item_body.aabb();
            // AMBITION_REVIEW(discrete_ok): CC2 §3.3 GroundItem pickup — gated on a
            // deliberate `melee_pressed` while overlapping (the button-press branch
            // above), not a path-dependent auto-collect. You cannot fly THROUGH and
            // grab it, so there is no tunnel to sweep. An auto-collect (touch-to-grab
            // ring/coin) would instead route through `cast::aabb_path_contacts`.
            if player_aabb.strict_intersects(ground_aabb) {
                // A player who picked a weapon up after the last shrine and died got the object back on
                // its pedestal AND kept the row; the inventory menu would then equip the phantom and
                // mint a SECOND weapon on the first throw, and the durable save wrote it to disk on the
                // way past.
                //
                // the object is the record. `OwnedItems::count` PROJECTS the hand
                // (via the equipped slot `equip_held_spec` writes below), so the grid
                // still shows the axe you are carrying — derived, retracted by the
                // same reset that retracts the object, and impossible to disagree
                // with. See [`OwnedItems`](ambition_items::OwnedItems)'s own docs.
                //
                take_ground_item(&mut commands, player, &mut repertoire, item, ground, item_body, &mut custody, kin);
                // The Attack press is *consumed* by the pickup so the same press
                // doesn't also fire the just-equipped item this frame. Clear the
                // brain-resolved `ActorControl` (the subject-generic held-item / ability
                // systems — blink/grapple/gun — read `melee_pressed` there). Raw slot
                // input is immutable intent for this tick; action consumers arbitrate
                // on body state and commit by spending the semantic control edge.
                control.0.melee_pressed = false;
                break;
            }
        }
    }
}

/// Which way a body let go of what it was holding.
///
/// One enum rather than a bool, because the two are different DECISIONS and a
/// third (a soft toss, a hand-off) would be a variant rather than a second
/// parameter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Release {
    /// Forward and up — an attack.
    Throw,
    /// Straight down where the body stands — the genre's Z-drop.
    Drop,
}

/// How the object now lying in the world got there, stamped by the ONE release
/// transaction and removed the moment a body takes custody again.
///
/// ⛔⛔ THE FUSES USED TO INFER THIS FROM VELOCITY, and a velocity does not know
/// who moved it. `arm_thrown_bombs` armed any `bomb` whose `vel != ZERO`, so a
/// bomb the room authored at rest armed itself the instant `ground_item_physics`
/// gave it gravity — ordinary falling read as "a player threw this". The other
/// direction failed too: catching an armed bomb zeroed the velocity but left the
/// lit `BombFuse`, and the ticker did not care whose hand it was in, so it
/// counted down and detonated in custody.
///
/// ⭐ `Release` ALREADY DECIDED THIS and had nowhere to say it. The throw/drop
/// distinction was computed, used to pick a launch vector, and thrown away; the
/// fuses then guessed it back from the consequence. This is that decision made
/// durable, which is what lets the heuristic be deleted rather than patched.
///
/// ⚠ A `Drop` DOES NOT ARM. A Z-drop is handing the item to the floor, not an
/// attack — the same answer the velocity test gave for a drop, now for the
/// stated reason rather than because a drop happens to launch at zero.
///
/// Rollback state: it decides whether an object in the world is going to
/// explode, and it lives on a `GroundItem`, which is a rollback anchor.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReleasedAs(pub Release);

/// A carried object a stow pocketed into the bag: the hand let go of it, the
/// bag already received its quantity ([`change_hand`]), and the item domain
/// ends the object this tick (`pocket_objects`). It lives no longer than the
/// tick it is written on.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pocketed {
    /// The body whose stow pocketed it.
    pub by: Entity,
}

/// Which way a [`BagSpend`] moved one quantity between the bag and an object.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BagExchange {
    /// A throw made one of the bag into an object: the bag lost it.
    Spent,
    /// An object was pocketed into the bag: the bag gained it, and the object
    /// ended.
    Pocketed,
}

/// One quantity of the shared bag that a throw made into an object, or that
/// an object pocketed became.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BagSpend {
    pub item: ambition_items::Item,
    pub exchange: BagExchange,
    /// The object the quantity became, or the object pocketed. The spend
    /// stands while what the object became stands (for a pocket, its end): a restore that keeps the object, or keeps its
    /// end (an exploded bomb's `Consumed` row), keeps the spend, and a
    /// restore that takes the object back puts the quantity back.
    pub object: ambition_platformer2d_shared_tangle::sim_id::SimId,
    /// The room the throw was made in and the tick: a rewind of that room to
    /// before the tick puts the quantity back in the bag (ISL-2d). `None`
    /// for a throw outside a live room.
    pub written: Option<ambition_platformer2d_shared_tangle::lifecycle::RoomWrite>,
}

/// The quantities of the shared bag that throws made into objects, and that
/// pocketed objects became, since the last committed checkpoint (review
/// 2026-10-05, P3).
///
/// A checkpoint restore puts back the checkpoint's bag. The object of a throw
/// can stay after that restore, in a live room that another participant
/// holds, and then the quantity exists twice. So the spend is recorded where
/// it happens, with the object that owns it, and the restore keeps the spend
/// of each object it keeps.
///
/// Rollback state with a real value: a throw writes it on a tick.
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct BagSpendsSinceCheckpoint {
    spends: Vec<BagSpend>,
}

impl BagSpendsSinceCheckpoint {
    pub fn record(&mut self, spend: BagSpend) {
        self.spends.push(spend);
    }

    pub fn spends(&self) -> &[BagSpend] {
        &self.spends
    }

    /// `room` rewinds to `saved_at`: take out the spends it made after that
    /// tick, and return them, so their quantities go back in the bag. Its
    /// replay spends again what it throws again.
    pub fn retract_room(
        &mut self,
        room: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance,
        saved_at: u64,
    ) -> Vec<BagSpend> {
        let retracted = |spend: &BagSpend| spend.written.is_some_and(|written| written.retracted_by(room, saved_at));
        if !self.spends.iter().any(retracted) {
            return Vec::new();
        }
        let (taken, kept) = std::mem::take(&mut self.spends).into_iter().partition(retracted);
        self.spends = kept;
        taken
    }

    /// The spends that `kept` keeps, in the order they were made.
    pub fn keeping(&self, kept: impl Fn(&BagSpend) -> bool) -> Self {
        Self {
            spends: self.spends.iter().filter(|spend| kept(spend)).cloned().collect(),
        }
    }

    /// Forget every spend: a checkpoint commit makes them part of the
    /// baseline. A restore keeps the ones it keeps.
    pub fn forget_all(&mut self) {
        if !self.spends.is_empty() {
            self.spends.clear();
        }
    }

    /// Entity-free value projection: two peers that disagree about what a
    /// restore keeps spent have diverged.
    pub fn checksum(&self) -> u64 {
        use ambition_platformer2d_core::snapshot::{checksum_bytes, put_str, put_u64};
        let mut bytes = Vec::new();
        put_u64(&mut bytes, self.spends.len() as u64);
        for spend in &self.spends {
            put_u64(&mut bytes, spend.item.index() as u64);
            put_u64(&mut bytes, u64::from(spend.exchange == BagExchange::Pocketed));
            put_str(&mut bytes, spend.object.as_str());
        }
        checksum_bytes(&bytes)
    }
}

/// Let go of the held item: restore the stashed action set, detach `HeldItem`,
/// and put the item back into the world. Fires on `Grab` (a [`Release::Drop`],
/// where the body stands), on `Shield + Attack` for any item, or on a plain
/// `Attack` for a pure throwable (throw-on-use) — the last two being a
/// [`Release::Throw`], ahead of the body.
///
/// "put back", not "spawn". The object the body took custody of is still
/// alive and still carries its identity, so the throw resets its
/// [`ItemCustody`] and writes the launch onto it. A fresh instance is minted
/// only when the hand's [`HeldSource`] says it holds no object: one of the
/// bag's quantities (spent here, or the release is refused) or the body's own
/// equipment. That mint takes a `SimId::spawned` under the thrower.
///
/// SUBJECT-GENERIC: acts on the
/// [`ControlledSubject`](ambition_platformer2d_shared_tangle::markers::ControlledSubject)
/// — the body you drive throws the item it holds — reading that body's own
/// `ActorControl`, not a player-identity-specific input path.
///
/// and it CONSUMES the press, exactly as the pickup does. A held weapon
/// owns the Attack press (`trigger_moveset_moves` arbitrates that from
/// `HeldItem`), but a throw is the one item action that ENDS the holding: it
/// removes `HeldItem` in `PlayerSimulation`, and the move trigger looks in
/// `Combat`, one phase later — so on the throw tick the trigger would find an
/// empty hand and hand the very same press to the wearer's jab. Marking the
/// press spent where it is spent is what makes "one press, one action" hold
/// across the phase boundary; the alternative is an ordering constraint between
/// two phases that exist to be independent.
///
/// ⭐ A THROW HAS A DIRECTION AND A STRENGTH, read from the press the way an
/// attack's are: the body's gesture interpreter classifies it. This runs before
/// the interpreter's own system this tick (`PlayerSimulation` before `Combat`),
/// so it asks the interpreter on a COPY of the body's gesture state with this
/// tick's input, which is the answer the interpreter gives later in the tick.
/// One set of flick thresholds, not a second one for items.
pub fn throw_held_item_system(
    mut commands: SessionCommands,
    driven: DrivenBodies,
    gravity: ambition_platformer2d_shared_tangle::gravity::GravityCtx,
    // With the live room the thrower is in: a minted throw lands there.
    mut bodies: Query<
        (
            &mut ActorControl,
            &BodyKinematics,
            RepertoireQuery,
            Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>,
            (
                &ambition_characters::actor::attack_gesture::AttackGestureState,
                &ambition_characters::actor::attack_gesture::AttackGestureTuning,
                Option<&ambition_platformer2d_core::BodyGroundState>,
            ),
        ),
        With<HeldItem>,
    >,
    // The hand's let-go: the object it carries, where it can go, and what a
    // hand with no object makes.
    mut hands: HandLetGo,
) {
    // With no session there is no driven body, so there is nothing to release.
    if commands.spawn_scope().is_none() {
        return;
    }
    for player in driven.entities() {
        let Ok((mut control, kin, mut repertoire, room, (gesture, tuning, ground))) = bodies.get_mut(player) else {
            continue;
        };
        let Some(held) = repertoire.held else {
            continue;
        };
        // A move's prop is the move's: it is never let go as an object, and
        // the press stays the move's.
        if held.source == HeldSource::Prop {
            continue;
        }
        // ⭐ TWO WAYS TO LET GO, AND THEY DIFFER ONLY IN THE LAUNCH.
        //
        // A THROW sends the item forward and up; a Z-DROP (Grab, while holding) lets
        // it go where the body is standing, with nothing added. Both are the SAME
        // custody transition, `Held → InWorld`.
        let release = if control.0.grab_pressed {
            control.0.grab_pressed = false;
            Release::Drop
        } else if control.0.melee_pressed
        // Shield+Attack throws anything; plain Attack throws only items whose
        // authored `use_behavior` opts in, leaving `UseSystem` abilities to
        // their own systems.
        && (control.0.shield_held || held.spec.throws_on_plain_attack())
        {
            // The throw IS this press's action — see the note on the signature.
            control.0.melee_pressed = false;
            Release::Throw
        } else {
            // ⛔⛔ `continue`, NOT `return`: this loop is over every DRIVEN body.
            continue;
        };
        let facing = if kin.facing >= 0.0 { 1.0 } else { -1.0 };
        let reference = ae::AccelerationFrame::new(gravity.dir_for(room.map(|stamp| stamp.0), kin.aabb()));
        let control_facing = kin.material.project_facing(facing, reference.side);
        // The press as an attack: its direction and its strength.
        let aimed = {
            let mut probe = *gesture;
            let frame = &control.0;
            ambition_characters::actor::attack_gesture::resolve_attack_gesture(
                &mut probe,
                *tuning,
                frame.attack_axis,
                control_facing,
                ground.map(|g| g.on_ground).unwrap_or(true),
                true,
                frame.melee_held,
                false,
                frame.melee_strength_hint,
            )
            .pressed
        };
        // Offsets and speeds use the thrower's canonical material units.
        let (throw_pos, throw_vel) = match release {
            Release::Throw => {
                let (from, launch) = throw_launch(aimed, facing, kin.canonical_size);
                let mapped = kin.material.at(kin.pos).and_then(|map| Ok((map.point(from)?, map.vector(launch)?)));
                let (from, launch) = match mapped {
                    Ok(mapped) => mapped,
                    Err(fault) => { warn!(?fault, "item throw refused"); continue; }
                };
                (from, launch + kin.vel * THROW_MOMENTUM)
            }
            // ⭐ WHERE THE BODY IS, WITH NOTHING ADDED: a drop lands where you are.
            Release::Drop => (kin.pos, Vec2::ZERO),
        };
        // The hand says what it holds, and so what letting go makes
        // (`HandLetGo::let_go`). A refusal for want of room keeps the hand.
        if let Err(failure) = hands.let_go(&mut commands, player, &mut repertoire, kin, room, throw_pos, throw_vel, release) {
            warn!("a hand let go of nothing: {}", failure.code());
        }
    }
}

/// Why a hand that holds no object made nothing when it let go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LetGoRefusal {
    /// The hand held one of the bag's quantities and the bag has none left:
    /// another body threw the last one, or something spent it.
    StockSpent,
    /// The hand holds an object, or a move's prop: nothing is made for it.
    NothingToMake,
}

impl LetGoRefusal {
    pub fn code(self) -> &'static str {
        match self {
            Self::StockSpent => "stock_spent",
            Self::NothingToMake => "nothing_to_make",
        }
    }
}

/// What letting go of a hand that holds no object settled.
pub struct SettledLetGo {
    /// The identity and provenance of the object it becomes. `None` for a
    /// body with no identity.
    pub minted: Option<(
        ambition_platformer2d_shared_tangle::sim_id::SimId,
        ambition_platformer2d_shared_tangle::construction::SpawnOrigin,
    )>,
    /// The hand takes the next of its stock.
    pub rearm: bool,
}

/// THE ONE RULE FOR WHAT A HAND WITH NO OBJECT MAKES WHEN IT LETS GO.
///
/// The hand's [`HeldSource`] decides: one of the bag's quantities is spent,
/// exactly one, or nothing is made; the body's own equipment is made once and
/// costs no store. An object in custody and a move's prop are not this rule's
/// (an object is put down by [`release_carried_item`]; a prop is never let go).
/// The player's throw, a scene's throw and a script's release all settle here.
#[derive(bevy::ecs::system::SystemParam)]
pub struct HandMaterials<'w, 's> {
    // N3.1: a dynamically-spawned sim entity takes `(spawner SimId,
    // per-spawner counter)`, never a global counter.
    identities: Query<'w, 's, (
        &'static ambition_platformer2d_shared_tangle::sim_id::SimId,
        &'static mut ambition_platformer2d_shared_tangle::sim_id::SimIdCounter,
    )>,
    owned: Option<ResMut<'w, ambition_items::OwnedItems>>,
    items: ambition_items::ItemCatalogRead<'w>,
    // Each quantity a mint spends, with the object it became, and the tick
    // it is spent on: a rewind of the thrower's room puts it back.
    spends: Option<ResMut<'w, BagSpendsSinceCheckpoint>>,
    tick: Option<Res<'w, ambition_time::SimTick>>,
}

impl HandMaterials<'_, '_> {
    /// Settle what `body`'s hand, holding `held`, makes when it lets go.
    /// A refusal changes nothing: the caller empties the stale hand.
    pub fn settle(
        &mut self,
        body: Entity,
        held: &HeldItem,
        room: Option<&InRoomInstance>,
        release: Release,
    ) -> Result<SettledLetGo, LetGoRefusal> {
        let item = self.items.get().item_by_held_item_id(held.spec.id.as_str());
        match held.source {
            HeldSource::Occurrence | HeldSource::Prop => return Err(LetGoRefusal::NothingToMake),
            // A BAG'S QUANTITY IS SPENT, OR NOTHING IS MADE.
            HeldSource::Stored => {
                let spent = match (self.owned.as_deref_mut(), item) {
                    (Some(owned), Some(item)) => owned.spend_one(item),
                    _ => false,
                };
                if !spent {
                    return Err(LetGoRefusal::StockSpent);
                }
            }
            HeldSource::Own => {}
        }
        let minted = self.identities.get_mut(body).ok().map(|(id, mut counter)| {
            let sequence = counter.next();
            (
                ambition_platformer2d_shared_tangle::sim_id::SimId::spawned(id, sequence),
                ambition_platformer2d_shared_tangle::construction::SpawnOrigin::Dynamic { parent: id.clone(), sequence },
            )
        });
        let mut rearm = false;
        if let (HeldSource::Stored, Some(item)) = (held.source, item) {
            if let (Some(spends), Some((object, _))) = (self.spends.as_deref_mut(), minted.as_ref()) {
                spends.record(BagSpend {
                    item,
                    exchange: BagExchange::Spent,
                    object: object.clone(),
                    written: room.zip(self.tick.as_deref()).map(|(room, tick)| {
                        ambition_platformer2d_shared_tangle::lifecycle::RoomWrite { room: room.0, tick: tick.0 }
                    }),
                });
            }
            // ⭐ A STOCK RE-ARMS THE HAND on a throw while the bag holds more.
            // A drop lets go of the stock.
            rearm = release == Release::Throw && self.owned.as_deref().is_some_and(|owned| owned.count(item) > 0);
        }
        Ok(SettledLetGo { minted, rearm })
    }
}

/// Put the object a settled let-go made into the world, released.
pub fn spawn_let_go(
    commands: &mut Commands,
    scope: ambition_platformer2d_shared_tangle::lifecycle::SessionSpawnScope,
    spec: HeldItemSpec,
    released: PreparedItemRelease,
    release: Release,
    minted: Option<(
        ambition_platformer2d_shared_tangle::sim_id::SimId,
        ambition_platformer2d_shared_tangle::construction::SpawnOrigin,
    )>,
    room: Option<InRoomInstance>,
) {
    let body = released.body;
    let mut thrown = commands.spawn_room_in_session(
        scope.in_room(room.map(|room| room.0)),
        (
            GroundItem::released(spec, body.pos, body.vel, MINTED_ITEM_HALF_EXTENT),
            ReleasedAs(release),
            Name::new("Ground item: let go"),
        ),
    );
    thrown.insert((body, ae::SweepSample::at_tick_end(body, Vec2::ZERO)));
    if let Some((sim_id, origin)) = minted {
        thrown.insert((sim_id, origin));
    }
}

/// Where a throw leaves the body and how fast, in the thrower's local frame,
/// for the press `aimed` (none: a forward tilt throw). An up throw leaves over
/// the head and a down throw from the body's centre, so neither starts inside
/// the floor or the ceiling it is aimed at more than the body itself does.
fn throw_launch(
    aimed: Option<ambition_characters::actor::attack_gesture::AttackGestureIntent>,
    facing: f32,
    body: Vec2,
) -> (Vec2, Vec2) {
    use ambition_characters::actor::attack_gesture::{AttackDir, AttackStrength};
    let direction = aimed.map_or(AttackDir::Neutral, |aimed| aimed.direction);
    let scale = match aimed.map(|aimed| aimed.strength) {
        Some(AttackStrength::Smash) => SMASH_THROW_SCALE,
        _ => 1.0,
    };
    let (from, launch) = match direction {
        AttackDir::Neutral | AttackDir::Forward => (
            Vec2::new(facing * THROW_AHEAD, 0.0),
            Vec2::new(facing * THROW_FORWARD.x, THROW_FORWARD.y),
        ),
        AttackDir::Back => (
            Vec2::new(-facing * THROW_AHEAD, 0.0),
            Vec2::new(-facing * THROW_FORWARD.x, THROW_FORWARD.y),
        ),
        AttackDir::Up => (Vec2::new(0.0, -body.y * 0.5), THROW_UP),
        AttackDir::Down => (Vec2::ZERO, THROW_DOWN),
    };
    (from, launch * scale)
}

// ---------------------------------------------------------------------------
// Held *ranged* items (the gun-sword, the fireball): `Attack` fires the item's
// authored `RangedActionSpec` on the ONE projectile road.
//
// ⛔⛔ THERE USED TO BE A SECOND PROJECTILE SIMULATION HERE. `HeldProjectile`
// stepped itself: its own raycast against solids, its own body/boss/breakable
// hit test, its own range gate, its own fireball explosion, its own rollback
// registration — a second world-collision implementation and a second place
// anti-tunnelling had to be fixed (K2, `controlled-character-actor-kernel.md`).
// A held item's shot is now an `ActorActionMessage::Ranged`, exactly what a
// brain's ranged action is, and `spawn_projectiles_from_brain_actions` →
// `step_projectiles` carry it: swept world contact, the victim ledger, shields
// and parries, feature resolution, and — new to that road, absorbed from here —
// the landing splash (`ProjectileFlight::splash_half_extent`).

/// Held-item id of the Fireball ability. Its shot is authored to burst where it
/// lands (`ProjectileFlight::with_splash`), which is the whole difference from
/// the gun-sword's bolt.
pub const FIREBALL_ID: &str = "fireball";

/// Body-generic ability aim in the CONTROLLED BODY'S LOCAL frame, taken from the
/// brain-resolved [`ActorControlFrame::aim`] (the brain already crossed the input
/// seam via the aim frame mode), falling back to local facing when neutral. It reads
/// the body's `ActorControl` (present on any controlled body — home body or
/// possessed actor), so an ability fires from whichever body is being driven.
pub fn ability_aim_local(
    control: &ambition_characters::actor::control::ActorControlFrame,
    facing: f32,
) -> Vec2 {
    // Resolve the brain-authored fallback chain: the aim stick, else the movement
    // stick (`locomotion` — so you can
    // steer a held-item cast with the direction you're moving), else facing.
    if control.aim.length() > 0.1 {
        control.aim.vec()
    } else if control.locomotion.length() > 0.1 {
        control.locomotion.vec()
    } else {
        Vec2::new(facing, 0.0)
    }
}

/// [`ability_aim_local`] rotated into world space for the body's gravity frame.
pub fn ability_aim_world(
    control: &ambition_characters::actor::control::ActorControlFrame,
    facing: f32,
    gravity_dir: Vec2,
) -> Vec2 {
    ae::AccelerationFrame::new(gravity_dir).to_world(ability_aim_local(control, facing))
}

/// `Attack` while holding a *ranged* item fires it along the aim direction, as
/// the brain road would: the request names the world-space direction and the
/// item's own `RangedActionSpec`, and the projectile spawner does the rest —
/// muzzle, cue, recoil, look, flight. `Shield + Attack` is the throw/drop
/// gesture, so don't fire on it.
///
/// Recoil is a property of the weapon, not of the holder (Q40 in
/// `maintainer-decisions.md`): the body that fires gets the discharge's
/// authored recoil, a player-driven body too. So this road sends the item's
/// discharge unchanged.
pub fn fire_held_ranged_system(
    driven: DrivenBodies,
    bodies: Query<(
        &ActorControl,
        &BodyKinematics,
        &ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame,
        &HeldItem,
    )>,
    mut actions: MessageWriter<ambition_characters::brain::ActorActionMessage>,
) {
    for subject in driven.entities() {
        let Ok((control, kin, resolved_frame, held)) = bodies.get(subject) else {
            continue;
        };
        let c = control.0;
        if !c.melee_pressed || c.shield_held {
            continue;
        }
        let Some(ranged) = held.spec.ranged.clone() else {
            continue;
        };
        let frame = resolved_frame.basis();
        let dir = frame
            .to_world(ability_aim_local(&c, kin.facing))
            .normalize_or_zero();
        if dir == Vec2::ZERO {
            continue;
        }
        let discharge = ranged.discharge.clone().unwrap_or_default();
        let spec = ranged.with_discharge(discharge);
        actions.write(ambition_characters::brain::ActorActionMessage { action_interval: None,
            actor: subject,
            request: ambition_characters::brain::action_set::ActionRequest::Ranged {
                spec,
                origin: kin.pos,
                fire: ambition_characters::actor::control::ActorFireRequest::world_space(dir),
                // A press is an attempt: the spec's own refire gate applies,
                // as it does to every other body that fires this weapon.
                commitment: ambition_characters::brain::action_set::RangedCommitment::Attempt,
            },
            move_instance: None,
        });
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod hand_request_tests;

#[cfg(test)]
mod schedule_tests;

mod rollback_registration;
pub use rollback_registration::register_rollback_state;

/// This domain's part in the rewind and the session ([`DomainDeclaration`](ambition_platformer2d_core::snapshot::DomainDeclaration)).
pub struct HeldItemsDomain;

impl ambition_platformer2d_core::snapshot::DomainDeclaration for HeldItemsDomain {
    fn rollback_rows<R: ambition_platformer2d_core::snapshot::RollbackRegistrar>(registrar: &mut R) {
        register_rollback_state(registrar);
    }
    /// The next session's file is its baseline, so a retraction there must
    /// take back none of this session's spends. A leaving participant's
    /// bodies put down what they hold, or the leave is refused.
    fn session<S: ambition_platformer2d_core::snapshot::SessionRegistrar>(session: &mut S) {
        session
            .reset_with_each_session::<BagSpendsSinceCheckpoint>()
            .prepare_participant_leave(release::release_what_leaving_bodies_hold);
    }
}
