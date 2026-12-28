//! Checkpoint restoration is temporal, not item-kind-specific.
//!
//! Items acquired after the current checkpoint return to their authored state on
//! death; items already present in the committed checkpoint remain where that
//! baseline recorded them. The test drives production pickup, checkpoint, and
//! death paths rather than mutating baseline resources directly.

use ambition_platformer2d::sim::{ControlButton, ControlButtons};
use ambition_app::{AgentAction, Platformer2dSimHarness};
use ambition_platformer2d::engine_core::ControlFrame;
use ambition_platformer2d::platformer::construction::SpawnOrigin;
use ambition_platformer2d::platformer::sim_id::SimId;
use bevy::prelude::Entity;

use crate::common::{base, fixed_60hz_room_sim, walk_through_the_door_to};

/// The hub authors several `GroundItem`s on one shelf, which is what lets this
/// fixture name TWO objects and hold them at different horizons in one life.
/// that is beat 7's whole requirement and no other authored room can meet it —
/// a one-item room can show an object reverting and an object persisting, but
/// never both at once, which is the shape an item-kind rule cannot produce.
pub(crate) const ROOM: &str = "central_hub_complex";

/// The object the player BANKS: acquired, then a checkpoint committed over it.
const REWARD: &str = "ground_gun_sword";
/// The object acquired AFTER that checkpoint, and therefore owed back on death.
///
/// picked for being inert while held. The maintainer's word was
/// "temporary/disposable", but that is a description of when it was acquired,
/// not a property the engine reads — which is exactly the point of the fixture.
const TEMPORARY: &str = "ground_grapple";

type Custody = ambition_platformer2d::held_items::ItemCustody;
type Ground = ambition_platformer2d::held_items::GroundItem;

/// Every live occurrence of `authored`, and whether each is in a hand.
///
/// a COUNT, never a lookup. "Do I still have the key" is answered by the
/// entity in your hand and says nothing about the copy the pedestal may have
/// minted beside it — and a duplicate is one of the two ways this can fail.
fn occurrences(sim: &mut Platformer2dSimHarness, authored: &SimId) -> Vec<(Entity, Custody)> {
    let mut query = sim.world_mut().query::<(Entity, &SimId, &Custody)>();
    query
        .iter(sim.world())
        .filter(|(_, sim_id, _)| *sim_id == authored)
        .map(|(entity, _, custody)| (entity, *custody))
        .collect()
}

/// Where the named authored object is lying right now.
///
/// Panics rather than returning `None`: a room that stopped authoring one of
/// these is a fixture measuring nothing, and that has to be loud.
fn resting_place(sim: &mut Platformer2dSimHarness, authored: &SimId) -> (f32, f32) {
    let mut query = sim.world_mut().query::<(&SimId, &ambition_platformer2d::engine_core::BodyKinematics, &Custody)>();
    let found: Vec<(f32, f32)> = query
        .iter(sim.world())
        .filter(|(id, _, custody)| *id == authored && custody.in_world())
        .map(|(_, ground, _)| (ground.pos.x, ground.pos.y))
        .collect();
    assert_eq!(
        found.len(),
        1,
        "'{ROOM}' must have exactly one `{}` lying in the world at this point",
        authored.as_str()
    );
    found[0]
}

/// Assert that `authored` is lying in the world, exactly once.
fn assert_returned(sim: &mut Platformer2dSimHarness, authored: &SimId, why: &str) {
    let live = occurrences(sim, authored);
    assert_eq!(
        live.len(),
        1,
        "exactly one occurrence must carry `{}`; found {live:?} ({why})",
        authored.as_str()
    );
    assert!(live[0].1.in_world(), "{why} — but it is {:?}", live[0].1);
}

/// Assert that the last checkpoint restore passed its verification. A restore
/// that fails it pauses the game and leaves the world as it applied it, so a
/// test that reads only the world can pass on a restore that failed.
fn assert_the_restore_committed(sim: &mut Platformer2dSimHarness) {
    let outcome = format!(
        "{:?}",
        ambition_platformer2d::platformer::lifecycle::session_world_component::<
            ambition_platformer2d::session::checkpoint::SessionCheckpointOutcomes,
        >(sim.world())
        .expect("the live session root carries the checkpoint coordinator")
        .latest()
    );
    assert!(outcome.starts_with("Some(Committed"), "the restore did not commit: {outcome}");
}

/// Assert that `authored` is in a hand, exactly once.
fn assert_still_held(sim: &mut Platformer2dSimHarness, authored: &SimId, why: &str) {
    let live = occurrences(sim, authored);
    assert_eq!(
        live.len(),
        1,
        "⛔ the identity must not be duplicated: suppressing the pedestal and \
         keeping the held object are ONE decision. `{}` found {live:?} ({why})",
        authored.as_str()
    );
    assert!(!live[0].1.in_world(), "{why} — but it is {:?}", live[0].1);
}

fn body(sim: &mut Platformer2dSimHarness) -> Entity {
    let mut query = sim
        .world_mut()
        .query_filtered::<Entity, ambition_platformer2d::platformer::markers::PrimaryPlayerOnly>();
    query
        .iter(sim.world())
        .next()
        .expect("the session has a primary body")
}

fn body_pos(sim: &mut Platformer2dSimHarness) -> (f32, f32) {
    let entity = body(sim);
    let kin = sim
        .world()
        .get::<ambition_platformer2d::engine_core::BodyKinematics>(entity)
        .expect("the primary body has kinematics");
    (kin.pos.x, kin.pos.y)
}

/// Stand on the authored item and press Attack until it is in hand.
///
/// The pressed pickup is edge-triggered, so the press is released between
/// attempts rather than held — holding it reads as one press and the second
/// pickup in this fixture would never fire.
fn pick_up(sim: &mut Platformer2dSimHarness, at: (f32, f32), authored: &SimId) {
    sim.teleport_player(at);
    for _ in 0..40 {
        sim.step(AgentAction {
            attack: true,
            ..base()
        });
        sim.step(base());
        if occurrences(sim, authored)
            .iter()
            .any(|(_, custody)| !custody.in_world())
        {
            return;
        }
    }
    let entity = body(sim);
    panic!(
        "pressed Attack on the authored item for 40 frames and never picked it up.\n\
         body at {:?}, item at {at:?}, occurrences {:?}\n\
         out of play: {}, holding: {:?}",
        body_pos(sim),
        occurrences(sim, authored),
        sim.world()
            .get::<ambition_platformer2d::combat::death_rules::OutOfPlay>(entity)
            .is_some(),
        sim.world()
            .get::<ambition_platformer2d::combat::held_items::HeldItem>(entity)
            .is_some(),
    );
}

/// Commit a checkpoint on the hub's east floor, clear of doors and switches.
pub(crate) fn commit_a_hub_checkpoint(sim: &mut Platformer2dSimHarness) {
    let subject = body(sim);
    let height = sim.world()
        .get::<ambition_platformer2d::engine_core::BodyKinematics>(subject)
        .expect("the primary body has kinematics")
        .size().y;
    sim.teleport_player((1200.0, 976.0 - height * 0.5));
    sim.step_n(base(), 2);
    commit_a_checkpoint(sim);
}

/// Rest at a shrine: spawn one where the body stands, press Interact, and let
/// the commit land.
///
/// the shrine is despawned again afterwards. It is a fixture prop, and one
/// left standing would re-commit a checkpoint every time a later beat presses
/// Interact for some other reason.
///
/// The shrine is put in the body's live room. A body rests only at a shrine
/// in its own room, and a shrine with no room is in the sole live room only
/// while one room is live: with two, the press found no shrine and this
/// committed nothing.
pub(crate) fn commit_a_checkpoint(sim: &mut Platformer2dSimHarness) {
    let (x, y) = body_pos(sim);
    let entity = body(sim);
    let room = sim
        .world()
        .get::<ambition_platformer2d::platformer::lifecycle::InRoomInstance>(entity)
        .copied();
    let mut shrine = sim
        .world_mut()
        .spawn(ambition_platformer2d::world::rest_points::HealShrine {
            pos: ambition_platformer2d::engine_core::Vec2::new(x, y),
            half_extent: ambition_platformer2d::engine_core::Vec2::new(48.0, 48.0),
        });
    if let Some(room) = room {
        shrine.insert(room);
    }
    shrine.insert(SimId::placement("checkpoint-test-shrine"));
    let shrine = shrine.id();
    sim.rebase_rollback_history()
        .expect("the shrine enters the fixture baseline");
    for _ in 0..8 {
        sim.step(AgentAction {
            interact: true,
            ..base()
        });
        sim.step(base());
    }
    sim.world_mut().entity_mut(shrine).despawn();
    sim.rebase_rollback_history()
        .expect("the fixture baseline releases the shrine");
    assert!(
        sim.world()
            .resource::<ambition_platformer2d::persistence::save::AmbitionGameSave>()
            .data()
            .checkpoint()
            .is_some(),
        "precondition: resting at the shrine wrote no checkpoint"
    );
}

/// No death fee in this world: the purse a restore puts back is the subject,
/// and the fee (PLAYER-DEATH) is taken after it.
pub(crate) fn waive_the_death_fee(sim: &mut Platformer2dSimHarness) {
    use ambition_platformer2d::world::scoped_rules::DeclaredRules;
    // Loud, not quiet: a waiver run before the game declared its rules
    // would waive nothing, and the purse would read the fee as the restore.
    let mut rules = sim
        .world_mut()
        .get_resource_mut::<DeclaredRules<ambition_platformer2d::combat::DeathFee>>()
        .expect("the game has declared its rules");
    let scopes: Vec<_> = rules.iter().map(|(scope, _)| scope).collect();
    for scope in scopes {
        rules.restate(scope, None);
    }
}

/// Kill the primary body through the ordinary death report and run out the
/// interlude, so the consequence the roster decides actually fires.
pub(crate) fn die(sim: &mut Platformer2dSimHarness) {
    die_and_watch(sim, |_, _| {});
}

/// [`die`], calling `watch` after each of its frames.
pub(crate) fn die_and_watch(sim: &mut Platformer2dSimHarness, mut watch: impl FnMut(&mut Platformer2dSimHarness, usize)) {
    let victim = body(sim);
    let (x, y) = body_pos(sim);
    sim.world_mut().write_message(
        ambition_platformer2d::combat::death_rules::ActorDiedMessage {
            victim,
            pos: ambition_platformer2d::engine_core::Vec2::new(x, y),
            cause: ambition_platformer2d::combat::death_rules::DeathCause {
                source: ambition_platformer2d::combat::HitSource::Hazard,
                attacker: None,
            },
        },
    );
    // The interlude counts down on the sim clock and only then asks the roster
    // for the consequence; the rebuild it requests takes several more frames.
    // So: step until the checkpoint coordinator records a new committed
    // restore, then settle. A death that commits nothing (the outcome never
    // changes) runs the whole window.
    let before = latest_restore_outcome(sim);
    let mut settle: Option<usize> = None;
    for frame in 0..240 {
        sim.step(base());
        watch(sim, frame);
        if settle.is_none() {
            let now = latest_restore_outcome(sim);
            if now != before && now.starts_with("Some(Committed") {
                settle = Some(30);
            }
        }
        if let Some(left) = settle.as_mut() {
            if *left == 0 {
                return;
            }
            *left -= 1;
        }
    }
}

/// Step until the checkpoint coordinator records a committed restore other
/// than `before`, then 30 frames for the rebuild to land; at most `max` frames.
fn step_until_a_restore_commits(sim: &mut Platformer2dSimHarness, before: &str, max: usize) {
    for _ in 0..max {
        sim.step(base());
        let now = latest_restore_outcome(sim);
        if now != before && now.starts_with("Some(Committed") {
            sim.step_n(base(), 30);
            return;
        }
    }
}

/// The checkpoint coordinator's latest restore outcome, as text; empty when
/// the world has no session root.
fn latest_restore_outcome(sim: &Platformer2dSimHarness) -> String {
    ambition_platformer2d::platformer::lifecycle::session_world_component::<
        ambition_platformer2d::session::checkpoint::SessionCheckpointOutcomes,
    >(sim.world())
    .map(|outcomes| format!("{:?}", outcomes.latest()))
    .unwrap_or_default()
}

#[test]
fn a_checkpoint_restore_keeps_saved_scale_and_reflection() {
    use ambition_platformer2d::engine_core::{frame::BodyMaterial, BodyKinematics};
    use ambition_platformer2d::persistence::{save::AmbitionGameSave, save_data::PersistedCheckpoint};
    let mut sim = fixed_60hz_room_sim(ROOM);
    sim.step_n(base(), 8);
    let (x, y) = body_pos(&mut sim);
    let material = BodyMaterial::new(0.5,
        bevy::math::Mat2::from_cols(-bevy::math::Vec2::X, bevy::math::Vec2::Y)).unwrap();
    sim.world_mut().resource_mut::<AmbitionGameSave>().data_mut().set_checkpoint(
        PersistedCheckpoint::new(ROOM, x.round() as i32, y.round() as i32).with_material(material));
    let before = latest_restore_outcome(&sim);
    sim.world_mut().write_message(ambition_platformer2d::platformer::lifecycle::ResetToCheckpoint);
    step_until_a_restore_commits(&mut sim, &before, 720);
    assert_the_restore_committed(&mut sim);
    let subject = body(&mut sim);
    assert_eq!(sim.world().get::<BodyKinematics>(subject).unwrap().material.record(), material.record());
}

/// THE FIXTURE. Seven beats, in the order the rule states them.
///
/// one test rather than seven, because the beats are a HISTORY. Beat 6's
/// claim ("still held") is only meaningful given beat 5 happened, and splitting
/// them would need each to reconstruct the world state of the last — which is
/// precisely the direct state-writing this file refuses.
#[test]
fn a_death_returns_what_was_not_banked_and_keeps_what_was() {
    let mut sim = fixed_60hz_room_sim(ROOM);
    sim.step_n(base(), 8);

    let reward = SimId::placement(REWARD);
    let temporary = SimId::placement(TEMPORARY);

    // ── C0: both objects are authored, lying where their records put them ────
    let pedestal = resting_place(&mut sim, &reward);

    // ── 2. the body acquires the reward ──────────────────────────────────────
    pick_up(&mut sim, pedestal, &reward);

    // ── 3.
    die(&mut sim);
    assert_returned(
        &mut sim,
        &reward,
        "the reward was acquired before any checkpoint, so a death owes it back \
         to the world",
    );

    // ── 4. acquire it again ──────────────────────────────────────────────────
    let pedestal_again = resting_place(&mut sim, &reward);
    pick_up(&mut sim, pedestal_again, &reward);

    // ── 5. commit C1 WITH the reward in hand ─────────────────────────────────
    commit_a_checkpoint(&mut sim);

    // ── 6. death restores C1: still held, and the pedestal stays empty ───────
    //
    // This reset re-authors an identity a hand is holding, so publication
    // declares a supersession: the candidate is verified while its predecessor
    // is still live, and publication takes the predecessor itself (it records
    // the holder when the supersession is declared). Every frame is sampled,
    // because "it closed eventually" is not "no frame boundary ever saw two".
    let mut peak = 0usize;
    let mut worst_frame = 0usize;
    let mut custody_windows = 0usize;
    let mut published_supersessions = 0usize;
    die_and_watch(&mut sim, |sim, frame| {
        let live = occurrences(sim, &reward).len();
        if live > peak {
            peak = live;
            worst_frame = frame;
        }
        // The MAX, never a sum: the record is last-writer-wins and persists.
        if let Some(verification) = sim
            .world()
            .get_resource::<ambition_platformer2d::publication::LastConstructionVerification>()
        {
            if verification.published {
                published_supersessions = published_supersessions.max(verification.supersessions);
            }
            custody_windows = custody_windows.max(verification.left_to_custodian);
        }
    });
    assert!(
        published_supersessions > 0,
        "no publication in this reset declared a supersession that published, so \
         nothing here witnesses a candidate verified while its predecessor was \
         still live"
    );
    assert_eq!(
        custody_windows, 0,
        "a supersession in custody was left to its custodian, so its handoff did \
         not record"
    );
    assert_eq!(
        peak, 1,
        "⛔ the reset was visible as {peak} holders of one identity at frame \
         {worst_frame}: a frame boundary that sees two is a duplicate \
         authoritative identity in the published world"
    );
    assert_still_held(
        &mut sim,
        &reward,
        "acquiring the reward was COMMITTED at C1, so a death must leave it in \
         hand and must not re-author it on its pedestal",
    );

    // ── 7. THE BEAT THAT KILLS THE ITEM-KIND READING. ────────────────────
    //
    // A second object is acquired AFTER C1 and never banked. One death now has
    // to reach two OPPOSITE answers about two objects of the same kind, held by
    // the same body, in the same frame — and the only thing that separates them
    // is which side of the checkpoint each acquisition fell on.
    //
    // no `KeyItem => survives` rule can produce this: both are ordinary
    // authored ground items, and a kind rule has exactly one answer for them.
    //
    // the reward has to be put down first, because a body has one hand. That
    // is a relocation, not a give-up: the reward's baseline row still says the
    // checkpoint saw it in custody, so beat 7's claim about it is that the
    // reset does NOT hand it back to the room.
    // Shield+Attack is the only input that puts a held item back in the world.
    // `AgentAction` hardcodes `shield_held: false`, so this goes through the
    // control frame directly — the same road `carried_item_crosses_rooms` uses.
    sim.step_frame(ControlFrame {
        buttons: ControlButtons::NONE.press(ControlButton::ATTACK).hold(ControlButton::SHIELD),
        ..ControlFrame::default()
    });
    sim.step_n(base(), 30);

    let temporary_pedestal = resting_place(&mut sim, &temporary);
    pick_up(&mut sim, temporary_pedestal, &temporary);
    die(&mut sim);

    assert_returned(
        &mut sim,
        &temporary,
        "the temporary object was acquired AFTER C1 and never banked, so the \
         same death that keeps the reward must take this one back",
    );
    // AND THE REWARD IS BACK IN THE HAND, not merely still one object.
    // Putting it down happened AFTER C1 and was never banked, so it is undone by
    // exactly the same rule that takes the temporary object back — the reset
    // restores the state at C1, and at C1 this was in a hand.
    //
    // counting occurrences alone would pass with the reward lying on the
    // floor, which is a different world from C1 and the wrong one.
    assert_still_held(
        &mut sim,
        &reward,
        "putting the reward down happened after C1 and was never banked, so the \
         reset owes it back to the hand it was in at C1",
    );
}

/// The room next door, used only to take an object somewhere and leave it there.
pub(crate) const NEIGHBOUR: &str = "duel_arena";

/// A BANKED OBJECT WHOSE ENTITY THE WORLD DESTROYED COMES BACK INTO THE HAND
/// THAT BANKED IT — the same occurrence, MATERIALIZED, not re-authored.
///
/// The player lost the "still acquired" property they had banked — recoverable, and wrong. What
/// closed it is materialization: the reset now reaches the record BY IDENTITY, wherever in the
/// world that record lives, and rebuilds the occurrence directly into the custodian's hand.
///
/// # The four claims, and why each of them is a different way to fail
///
/// ```text
/// same occurrence   exactly one entity answers to `SimId::placement(REWARD)`
/// in the hand       it is in CUSTODY, and of the body the checkpoint named
/// pedestal empty    the home room was rebuilt and did NOT author a second one
/// not annihilated   the count is one rather than zero
/// ```
///
/// the NON-VACUITY guard is load-bearing and is asserted, not assumed: the
/// occurrence's entity really is gone before the death. Without it the whole
/// scenario can pass while the ordinary re-assignment arm does all the work and
/// materialization is never exercised at all.
#[test]
fn a_banked_object_whose_room_unloaded_returns_to_the_hand_that_banked_it() {
    let mut sim = fixed_60hz_room_sim(ROOM);
    sim.step_n(base(), 8);

    let reward = SimId::placement(REWARD);
    let pedestal = resting_place(&mut sim, &reward);
    pick_up(&mut sim, pedestal, &reward);

    // Banked: the checkpoint sees it in hand.
    commit_a_checkpoint(&mut sim);

    // Carried next door and put down there. Custody crosses rooms, so it
    // arrives still held.
    walk_through_the_door_to(&mut sim, NEIGHBOUR);
    assert_still_held(
        &mut sim,
        &reward,
        "custody crosses a room boundary, so the object arrives still in hand",
    );
    sim.step_frame(ControlFrame {
        buttons: ControlButtons::NONE.press(ControlButton::ATTACK).hold(ControlButton::SHIELD),
        ..ControlFrame::default()
    });
    sim.step_n(base(), 30);

    // Back out again. The neighbour unloads and takes the object's ENTITY with
    // it; only the ledger's `Placed` row remembers where it lies.
    walk_through_the_door_to(&mut sim, ROOM);
    // THE NON-VACUITY GUARD. Everything below is about an occurrence with no
    // entity behind it; if one is still resident here, the reset's ordinary
    // re-assignment arm answers the whole scenario and this test proves nothing
    // about materialization.
    assert!(
        occurrences(&mut sim, &reward).is_empty(),
        "the neighbour must actually have unloaded and taken the object's ENTITY \
         with it, or this test measures nothing"
    );

    die(&mut sim);
    assert_the_restore_committed(&mut sim);

    // The death resumes at the checkpoint, which is in the room whose record
    // MINTED the reward — so the pedestal is genuinely rebuilt, and "the
    // pedestal stayed empty" is a claim about a room that actually ran its
    // authored construction rather than one nobody looked at.
    assert_eq!(
        sim.observation().active_room,
        ROOM,
        "the death must resume at the checkpoint, in the room that authors the \
         reward, or the empty-pedestal claim below is vacuous"
    );

    let live = occurrences(&mut sim, &reward);
    assert_eq!(
        live.len(),
        1,
        "⛔ exactly one occurrence must answer to this identity. ZERO means it was \
         ANNIHILATED — the baseline said a hand, the world said an unloaded room, \
         and neither could produce it. TWO means the materialization and the home \
         room's authoring disagreed about who owed it. Got {live:?}"
    );
    assert!(
        !live[0].1.in_world(),
        "⭐ the checkpoint saw this in a hand, so a death owes it back to that hand \
         — not to the pedestal it was authored on, which is a world the player had \
         already banked their way out of. Got {:?}",
        live[0].1
    );
    // read AFTER the death: a restart reuses the body, but the claim being made
    // is about the body that is playing now, which is the one the checkpoint's
    // custodian identity has to resolve to.
    let custodian = body(&mut sim);
    assert!(
        live[0].1.held_by(custodian),
        "and back into the hand the checkpoint NAMED: a restore that put it \
         anywhere else — or into nobody's hand at all — satisfies every count above"
    );
    // AND IT IS IN THE HOLDER'S LIVE ROOM. The restore built it into a hand
    // after the restore's own crossing, so no crossing stamped it. Put down
    // without a stamp, it is a room resident that leaves with any departing
    // room (`InRoomInstance::leaves_with`), also with another player's room.
    sim.step_frame(ControlFrame {
        buttons: ControlButtons::NONE.press(ControlButton::ATTACK).hold(ControlButton::SHIELD),
        ..ControlFrame::default()
    });
    sim.step_n(base(), 30);
    assert_returned(&mut sim, &reward, "precondition: the rebuilt object was put down");
    type Stamp = ambition_platformer2d::platformer::lifecycle::InRoomInstance;
    let holder_room = sim.world().get::<Stamp>(custodian).copied();
    let mut stamps = sim.world_mut().query::<(&SimId, Option<&Stamp>)>();
    let object_room: Vec<Option<Stamp>> = stamps
        .iter(sim.world())
        .filter(|(id, _)| *id == &reward)
        .map(|(_, stamp)| stamp.copied())
        .collect();
    assert!(holder_room.is_some(), "precondition: the body is in a live room");
    assert_eq!(
        object_room,
        vec![holder_room],
        "the object built again into the hand is in its holder's live room"
    );
}

// ───────────────────────────────────────────────────────────────────────────
// THE OTHER HALF OF THE HORIZON: AN OCCURRENCE NO RECORD DESCRIBES
//
// Everything above is about AUTHORED occurrences — a room states `ground_axe`
// lies here, so a checkpoint that remembers one in a hand can always reach the
// record that minted it. That bounds materialization by *"some room authors a
// record with this id"*, and the boundary has a real inhabitant on the other
// side: a RUNTIME-MINTED instance. It is room-scoped and carryable, so it can
// enter the custody baseline, and no record anywhere can rebuild it.
//
// the production road that mints one is the inventory leg. `OwnedItems`
// is a COUNT TABLE — a quantity, not an object — and the inventory menu equips
// straight out of it, so the body ends up holding a spec with no world instance
// behind it. Throwing that turns the quantity into an INSTANCE, and
// `throw_held_item_system` mints `SimId::spawned(thrower, counter.next())` with
// a `SpawnOrigin::Dynamic` naming the thrower. Its own comment calls that arm
// "the visible edge of the unclosed inventory leg".
// ───────────────────────────────────────────────────────────────────────────

type Item = ambition_platformer2d::item::Item;

/// The item this pair MINTS: a held weapon equipped out of the bag's count
/// table, so there is no object behind the hand until a throw makes one. Its
/// throw is Shield+Attack ([`throw_what_the_hand_holds`]); a plain Attack
/// swings it. (The Javelin, thrown by a plain Attack, was removed from the
/// game on 2026-11-10.)
fn minted_item() -> Item { ambition_platformer2d::items::test_item("gunsword") }

/// Shield+Attack: the throw that throws anything a hand holds.
/// `AgentAction` hardcodes `shield_held: false`, so this goes through the
/// control frame directly.
fn throw_what_the_hand_holds(sim: &mut Platformer2dSimHarness) {
    sim.step_frame(ControlFrame {
        buttons: ControlButtons::NONE.press(ControlButton::ATTACK).hold(ControlButton::SHIELD),
        ..ControlFrame::default()
    });
}

/// Every live occurrence the SIMULATION minted, by identity.
///
/// it asks the `SpawnOrigin`, never the spelling of the id. `SimId`'s own
/// doc is explicit that the string is a legibility convenience and that nothing
/// may recover a fact from it — provenance is a component precisely so a change
/// to the id grammar cannot silently change what reconstruction believes. A test
/// that pattern-matched `"slot:0/0"` would be asserting the grammar.
fn dynamic_occurrences(sim: &mut Platformer2dSimHarness) -> Vec<SimId> {
    let mut query = sim.world_mut().query::<(&SimId, &SpawnOrigin, &Ground)>();
    let mut found: Vec<SimId> = query
        .iter(sim.world())
        .filter(|(_, origin, _)| matches!(origin, SpawnOrigin::Dynamic { .. }))
        .map(|(sim_id, _, _)| sim_id.clone())
        .collect();
    found.sort();
    found
}

/// Turn a QUANTITY into an INSTANCE on the production road, and return the
/// identity the simulation minted for it.
///
/// Three beats, all of them the game's own:
///
/// ```text
/// 1. entitlement   ItemGrantRequested — the `<<give_item>>` channel
/// 2. custody       equip_held_spec    — THE take-custody operation, shared by
///                                       the inventory menu and the world pickup
/// 3. the mint      a pressed Attack   — throw_held_item_system finds no object
///                                       behind the hand and mints one
/// ```
///
/// beat 2 calls the production verb directly rather than driving the menu
/// UI, for the same reason this file constructs the shrine: the claim under
/// test is what the CHECKPOINT does with a minted instance, and the inventory
/// grid's cursor navigation is a different subsystem that no other test here
/// drives. `equip_held_spec` is not a test shim — `menu::effects` reaches this
/// exact function with these exact arguments, and it is the one place a body
/// comes to hold anything.
///
/// beat 3 is NOT called directly, and that is the part that must not be
/// faked. The mint is the thing under test.
fn mint_a_dynamic_item(sim: &mut Platformer2dSimHarness) -> SimId {
    use ambition_platformer2d::item::ItemGrantRequested;
    use ambition_platformer2d::item::OwnedItems;
    use bevy::ecs::system::RunSystemOnce;

    let before = dynamic_occurrences(sim);

    // ── 1. entitlement, through the channel `<<give_item>>` uses ─────────────
    sim.world_mut().write_message(ItemGrantRequested {
        participant: None,
        item: minted_item(),
        count: 1,
    });
    sim.step_n(base(), 4);
    assert!(
        sim.world().resource::<OwnedItems>().has(minted_item()),
        "the grant channel must have put the item in the catalog, or there is \
         nothing to equip out of"
    );

    // ── 2. equip out of the count table ─────────────────────────────────────
    sim.world_mut()
        .run_system_once(equip_the_minted_item)
        .expect("the equip runs");
    sim.step_n(base(), 2);
    let player = body(sim);
    assert!(
        sim.world()
            .get::<ambition_platformer2d::combat::held_items::HeldItem>(player)
            .is_some(),
        "the body must be holding the equipped spec"
    );
    // THE NON-VACUITY GUARD FOR THE WHOLE ROAD: there is NO OBJECT behind
    // this hand. If the equip had produced one, the throw would hand that object
    // back instead of minting, and neither fixture below would exercise a
    // runtime mint at all.
    assert_eq!(
        dynamic_occurrences(sim),
        before,
        "equipping out of the catalog must not create a world instance — that is \
         the whole reason throwing one has to mint"
    );

    // ── 3. throw it: the mint ───────────────────────────────────────────────
    throw_what_the_hand_holds(sim);
    // Long enough for the arc to finish and the object to settle, so the pickup
    // below has a resting position to stand on.
    sim.step_n(base(), 120);

    let after = dynamic_occurrences(sim);
    let minted: Vec<SimId> = after
        .into_iter()
        .filter(|id| !before.contains(id))
        .collect();
    assert_eq!(
        minted.len(),
        1,
        "throwing an item with no object behind the hand must mint exactly one \
         instance; before {before:?}"
    );
    minted.into_iter().next().expect("one mint")
}

/// The inventory menu's equip, as a one-shot system.
///
/// This is the body of `MenuAction::Equip` in `menu::effects` with the portal
/// fork removed: resolve the catalog item's spec, then hand it to the ONE
/// take-custody operation.
fn equip_the_minted_item(
    mut commands: bevy::prelude::Commands,
    items: ambition_platformer2d::items::ItemCatalogRead,
    mut bodies: bevy::prelude::Query<
        (Entity, ambition_platformer2d::combat::hand::RepertoireQuery),
        ambition_platformer2d::platformer::markers::PrimaryPlayerOnly,
    >,
) {
    let (player, mut repertoire) = bodies.single_mut().expect("one primary body");
    let spec = ambition_platformer2d::held_items::held_spec_for_item(items.get(), ambition_platformer2d::characters::held_items::test_held_items(), minted_item())
        .expect("the gun-sword is a wired weapon with a held spec");
    ambition_platformer2d::held_items::equip_held_spec(
        &mut commands,
        player,
        &mut repertoire,
        ambition_platformer2d::combat::held_items::HeldItem::stored(spec),
    );
}

/// Restore a missing runtime item before frame zero, then load that baseline.
#[test]
fn a_confirmed_restore_materializes_banked_custody_before_the_new_baseline() {
    use ambition_app::{AmbitionSim, TimestepMode};
    use ambition_platformer2d::item::OwnedItems;
    use ambition_platformer2d::item_runtime::pickup::minted_horizon::MintedItemBaseline;
    use ambition_platformer2d::platformer::lifecycle::session_world_component;
    use ambition_platformer2d::session::checkpoint::{
        CheckpointRestoreOutcome, SessionCheckpointOutcomes,
    };
    use bevy::ecs::system::RunSystemOnce;

    const ROOM: &str = "switch_lab";

    let mut sim = Platformer2dSimHarness::new_with_options(
        crate::common::sandbox_options()
            .with_timestep(TimestepMode::fixed_60hz())
            .with_required_start_room(ROOM)
            .with_sync_test_rollback_settings(4, 10),
    )
    .expect("the confirmed host builds");
    let before = dynamic_occurrences(&mut sim);
    sim.world_mut().resource_mut::<OwnedItems>().grant(
        ambition_platformer2d::items::test_item_catalog(),
        minted_item(),
        1,
    );
    sim.world_mut()
        .run_system_once(equip_the_minted_item)
        .unwrap();
    sim.rebase_rollback_history()
        .expect("the equipped quantity enters the baseline");
    throw_what_the_hand_holds(&mut sim);
    // Until the throw has minted its object, then long enough for the arc to
    // finish and the object to settle where the pickup will stand.
    for _ in 0..120 {
        sim.step(base());
        if dynamic_occurrences(&mut sim).len() > before.len() {
            break;
        }
    }
    sim.step_n(base(), 40);
    let minted: Vec<_> = dynamic_occurrences(&mut sim)
        .into_iter()
        .filter(|id| !before.contains(id))
        .collect();
    assert_eq!(
        minted.len(),
        1,
        "the throw must create one runtime occurrence"
    );
    let minted = minted.into_iter().next().unwrap();

    let at = resting_place(&mut sim, &minted);
    sim.teleport_player(at);
    sim.rebase_rollback_history()
        .expect("pickup starts at the item's position");
    for _ in 0..40 {
        sim.step(AgentAction {
            attack: true,
            ..base()
        });
        if occurrences(&mut sim, &minted)
            .iter()
            .any(|(_, custody)| !custody.in_world())
        {
            break;
        }
    }
    assert_still_held(&mut sim, &minted, "pickup before the checkpoint");
    let consumed = SimId::placement("checkpoint-test-consumed");
    sim.world_mut()
        .resource_mut::<ambition_platformer2d::item_runtime::pickups::ConsumedSinceCheckpoint>()
        .record(
            consumed.clone(),
            ROOM.to_string(),
            vec![ambition_platformer2d::characters::control::PlayerSlot::PRIMARY],
            None,
        );
    commit_a_checkpoint(&mut sim);
    assert!(
        sim.world()
            .resource::<ambition_platformer2d::item_runtime::pickups::ConsumedSinceCheckpoint>()
            .owners(&consumed)
            .is_none(),
        "the checkpoint did not clear consumption history"
    );
    assert!(
        session_world_component::<MintedItemBaseline>(sim.world())
            .unwrap()
            .description_of(&minted)
            .is_some(),
        "the checkpoint did not bank the runtime recipe"
    );

    throw_what_the_hand_holds(&mut sim);
    sim.step_n(base(), 10);
    assert_returned(
        &mut sim,
        &minted,
        "the banked object is released before removal",
    );
    let old = occurrences(&mut sim, &minted);
    assert_eq!(old.len(), 1);
    sim.world_mut().entity_mut(old[0].0).despawn();
    let floor = {
        let world = sim.world_mut();
        let geometry = world
            .query::<&ambition_platformer2d::engine_core::RoomGeometry>()
            .single(world)
            .expect("one live room");
        geometry.0.size.y + geometry.0.edges.fall
    };
    let player = body(&mut sim);
    {
        let mut kin = sim
            .world_mut()
            .get_mut::<ambition_platformer2d::engine_core::BodyKinematics>(player)
            .unwrap();
        kin.pos.y = floor + kin.size().y;
        kin.vel = Default::default();
    }
    sim.rebase_rollback_history()
        .expect("the missing item enters the pre-restore baseline");
    assert!(occurrences(&mut sim, &minted).is_empty());
    let before = session_world_component::<SessionCheckpointOutcomes>(sim.world())
        .unwrap()
        .latest()
        .cloned();
    let sessions_before = sim.rollback_execution_stats().unwrap().sessions_installed;
    sim.step(base());
    let mut committed = false;
    for _ in 0..240 {
        sim.step(base());
        sim.rollback_health()
            .expect("the restore stays deterministic");
        let outcome = session_world_component::<SessionCheckpointOutcomes>(sim.world())
            .unwrap()
            .latest()
            .cloned();
        if outcome != before {
            assert!(
                matches!(outcome, Some(CheckpointRestoreOutcome::Committed { .. })),
                "the restore did not commit: {outcome:?}"
            );
            committed = true;
            break;
        }
    }
    assert!(committed, "the confirmed host did not finish the restore");
    assert_still_held(
        &mut sim,
        &minted,
        "the committed restore must apply its queued materialization",
    );
    let boundary = sim.rollback_execution_stats().unwrap();
    assert!(
        boundary.sessions_installed > sessions_before,
        "the restore did not install frame zero"
    );

    // Long enough for the sync test to load the restored baseline several
    // times (its check distance is 4).
    for _ in 0..20 {
        sim.step(base());
        sim.rollback_health()
            .expect("the restored baseline stays deterministic");
        assert_still_held(
            &mut sim,
            &minted,
            "a later load must retain the restored occurrence",
        );
        let instance = occurrences(&mut sim, &minted)[0].0;
        assert!(
            matches!(
                sim.world().get::<SpawnOrigin>(instance),
                Some(SpawnOrigin::Dynamic { .. })
            ),
            "the restored item lost its runtime provenance"
        );
    }
    let later = sim.rollback_execution_stats().unwrap();
    assert_eq!(
        later.sessions_installed, boundary.sessions_installed,
        "another rebase replaced the baseline under examination"
    );
    assert!(
        later.lifetime_load_runs > boundary.lifetime_load_runs,
        "no rollback loaded the restored baseline"
    );
}

/// A: A RUNTIME-MINTED INSTANCE BANKED AT A CHECKPOINT COMES BACK TO THE HAND,
/// EVEN AFTER THE WORLD DESTROYED IT.
///
/// The authored twin of this scenario is
/// `a_banked_object_whose_room_unloaded_returns_to_the_hand_that_banked_it`, and
/// the difference is the whole point: there, the reset reaches the record that
/// authored the object. Here there is no record. Nothing in any room describes
/// this instance, and the only thing that can rebuild it is the description the
/// checkpoint captured of it — provenance plus the authored id of its spec.
///
/// ```text
/// mint      equip out of the count table, throw it → SimId::spawned + Dynamic
/// acquire   the ordinary pressed pickup
/// bank      a real shrine rest, with it in hand
/// destroy   carry it next door, drop it, LEAVE so that room unloads
/// die       and it is back in the hand, same identity, exactly once
/// ```
#[test]
fn a_banked_runtime_mint_returns_to_the_hand_that_banked_it() {
    let mut sim = fixed_60hz_room_sim(ROOM);
    sim.step_n(base(), 8);

    let minted = mint_a_dynamic_item(&mut sim);

    let landed = resting_place(&mut sim, &minted);
    pick_up(&mut sim, landed, &minted);
    assert_still_held(
        &mut sim,
        &minted,
        "the minted instance is picked up like any other object in the world",
    );

    // Banked: the checkpoint sees the mint in hand, and captures both the
    // custody row and the description that can rebuild it.
    commit_a_checkpoint(&mut sim);

    // Carried next door and put down there.
    walk_through_the_door_to(&mut sim, NEIGHBOUR);
    assert_still_held(
        &mut sim,
        &minted,
        "custody crosses a room boundary, so the mint arrives still in hand",
    );
    sim.step_frame(ControlFrame {
        buttons: ControlButtons::NONE.press(ControlButton::ATTACK).hold(ControlButton::SHIELD),
        ..ControlFrame::default()
    });
    sim.step_n(base(), 30);
    // dropping it must RETURN the object, not mint a second one: there is an
    // instance behind the hand now, and the throw's whole first arm exists to
    // hand it back.
    assert_returned(
        &mut sim,
        &minted,
        "putting the mint down returns the object it already is",
    );

    // Back out again. The neighbour unloads and takes the entity with it.
    walk_through_the_door_to(&mut sim, ROOM);
    // THE NON-VACUITY GUARD. Everything below is about an occurrence with no
    // entity behind it; if one were still resident, the ordinary re-assignment
    // arm would answer the scenario and this would prove nothing.
    assert!(
        occurrences(&mut sim, &minted).is_empty(),
        "the neighbour must actually have unloaded and taken the minted object's \
         ENTITY with it, or this test measures nothing"
    );

    die(&mut sim);
    assert_the_restore_committed(&mut sim);

    let live = occurrences(&mut sim, &minted);
    assert_eq!(
        live.len(),
        1,
        "⛔ exactly one occurrence must answer to `{}`. ZERO means it was \
         ANNIHILATED — the checkpoint said a hand, the world said an unloaded \
         room, and no authored record could ever have described it. Got {live:?}",
        minted.as_str()
    );
    assert!(
        !live[0].1.in_world(),
        "⭐ the checkpoint saw this in a hand, so a death owes it back to that \
         hand. Got {:?}",
        live[0].1
    );
    let custodian = body(&mut sim);
    assert!(
        live[0].1.held_by(custodian),
        "and back into the hand the checkpoint NAMED"
    );
    // AND IT COMES BACK RECONSTRUCTABLE. A rebuilt instance that stated
    // no provenance would be invisible to the NEXT capture — it would survive
    // exactly one death and then be unrecoverable — and `SpawnOrigin::Dynamic`'s
    // own doc refuses to let "dynamic, parent unknown" be spelled at all.
    assert!(
        dynamic_occurrences(&mut sim).contains(&minted),
        "the materialized instance must state the same dynamic provenance the \
         original did, or the checkpoint can only ever restore it once"
    );
}

/// B: A RUNTIME MINT ACQUIRED AFTER THE CHECKPOINT IS GONE AFTER A DEATH,
/// whether it is still in the hand or its entity is already gone.
///
/// The one in the hand reaches the ordinary retraction arm with no authored
/// record behind it, so the despawn cannot be softened into "let the room
/// re-author it". The one left next door is the half that stops the cheap wrong
/// answer: its entity was destroyed with the room it was left in, so the only
/// thing standing between it and a resurrection is that the commit-time
/// snapshot never saw it. "Rebuild everything the engine remembers minting" is
/// the forbidden design, a growing registry of every instance that ever
/// existed. Each identity is asserted absent EVERYWHERE, not merely from the
/// hand.
#[test]
fn a_runtime_mint_acquired_after_the_checkpoint_is_gone_after_a_death() {
    let mut sim = fixed_60hz_room_sim(ROOM);
    sim.step_n(base(), 8);

    // ── the checkpoint FIRST, with empty hands ──────────────────────────────
    commit_a_hub_checkpoint(&mut sim);

    // ── a mint carried next door and left there ─────────────────────────────
    let left = mint_a_dynamic_item(&mut sim);
    let landed = resting_place(&mut sim, &left);
    pick_up(&mut sim, landed, &left);
    walk_through_the_door_to(&mut sim, NEIGHBOUR);
    sim.step_frame(ControlFrame {
        buttons: ControlButtons::NONE.press(ControlButton::ATTACK).hold(ControlButton::SHIELD),
        ..ControlFrame::default()
    });
    sim.step_n(base(), 30);
    walk_through_the_door_to(&mut sim, ROOM);
    assert!(
        occurrences(&mut sim, &left).is_empty(),
        "the neighbour must actually have unloaded and taken the minted object's \
         ENTITY with it, or the death below decides nothing about rebuilding"
    );

    // ── and a mint still in the hand at the death ───────────────────────────
    let held = mint_a_dynamic_item(&mut sim);
    let landed = resting_place(&mut sim, &held);
    pick_up(&mut sim, landed, &held);
    assert_still_held(
        &mut sim,
        &held,
        "the mint must be in hand at the moment of death, or the retraction claim \
         is vacuous",
    );

    die(&mut sim);

    assert!(
        occurrences(&mut sim, &held).is_empty(),
        "⛔ `{}` was minted AFTER the checkpoint and held at the death, so a death \
         owes it to nobody — not to the hand, and not to any floor. Found {:?}",
        held.as_str(),
        occurrences(&mut sim, &held)
    );
    assert!(
        occurrences(&mut sim, &left).is_empty(),
        "⛔ `{}` was minted AFTER the checkpoint, so the checkpoint never saw it. \
         Coming back means the engine rebuilds from a record of everything it \
         ever minted rather than from a snapshot of what was true at the commit. \
         Found {:?}",
        left.as_str(),
        occurrences(&mut sim, &left)
    );
    let player = body(&mut sim);
    assert!(
        sim.world()
            .get::<ambition_platformer2d::combat::held_items::HeldItem>(player)
            .is_none(),
        "and the hand is empty: retracting the object without retracting the \
         hand leaves the body wielding a ghost it can never put down"
    );
}

/// A runtime-minted item that was present at the checkpoint is rebuilt at its
/// recorded resting place after its room entity is destroyed.
///
/// The room unload is required so this exercises reconstruction rather than an
/// already-resident entity. Runtime mints resolve through the item catalog, and
/// reinstatement is settled during room construction because the checkpoint reset
/// may run while a different room is active.
#[test]
fn a_mint_banked_where_it_fell_comes_back_where_it_fell() {
    let mut sim = fixed_60hz_room_sim(ROOM);
    sim.step_n(base(), 8);

    let minted = mint_a_dynamic_item(&mut sim);

    // PICKED UP AND PUT DOWN AGAIN, and that is not ceremony. The whereabouts ledger tracks
    // only occurrences it ALREADY remembers — the condition is `remembers(sim_id)`, so the
    // population is exactly "things somebody carried", never "every object in the room". Its own
    // doc refuses to be the universal instance registry that would take.
    let landed = resting_place(&mut sim, &minted);
    pick_up(&mut sim, landed, &minted);
    assert_still_held(&mut sim, &minted, "the mint is picked up like any object");
    sim.step_frame(ControlFrame {
        buttons: ControlButtons::NONE.press(ControlButton::ATTACK).hold(ControlButton::SHIELD),
        ..ControlFrame::default()
    });
    sim.step_n(base(), 30);
    assert_returned(
        &mut sim,
        &minted,
        "putting it down must RETURN the object, not mint a second one",
    );
    let fell_at = resting_place(&mut sim, &minted);

    // Banked while it lies there: the checkpoint sees an object in nobody's
    // custody and must still be able to describe it.
    commit_a_checkpoint(&mut sim);

    // DIE WITHOUT LEAVING, so the room resets IN PLACE. The death road
    // writes `ResetToCheckpoint` and the room is torn down and rebuilt around
    // the body — `room-reset reasons=[Manual]` — which is exactly the rebuild
    // whose reinstatement debt this arm settles. Walking next door and back
    // would test the same thing through a door the fixture cannot re-cross
    // (six eliminations recorded above); staying put needs no door at all.
    die(&mut sim);
    sim.step_n(base(), 90);

    assert_returned(
        &mut sim,
        &minted,
        "a mint banked where it fell must survive its room being rebuilt — it is \
         described by nobody else, and no authored record can rebuild what the \
         simulation invented",
    );
    let back_at = resting_place(&mut sim, &minted);
    assert!(
        (back_at.0 - fell_at.0).abs() < 8.0 && (back_at.1 - fell_at.1).abs() < 8.0,
        "it came back at {back_at:?} rather than where it fell, {fell_at:?} — a \
         rebuild at the origin is the materializer's `Vec2::ZERO` arm, which is \
         honest only for something a hand supplies the position for"
    );
}

/// One entitlement manifests exactly one object, and a death puts the
/// entitlement back.
///
/// A granted quantity is `stored`, and the throw that mints an instance from it
/// spends the row, so the inventory grid, which offers only what the bag holds,
/// cannot equip a phantom and throw it again. Spending it is safe because a
/// death that takes the object back puts the row back too.
///
/// ```text
/// grant     one gun-sword, through the <<give_item>> channel
/// bank      a real shrine rest, with the entitlement unspent
/// mint      equip and throw: the row is spent, the object exists
/// die       and the row is back, because the object is gone with it
/// ```
#[test]
fn a_death_puts_back_the_entitlement_its_mint_spent() {
    use ambition_platformer2d::item::ItemGrantRequested;
    use ambition_platformer2d::item::OwnedItems;
    use bevy::ecs::system::RunSystemOnce;

    let mut sim = fixed_60hz_room_sim(ROOM);
    sim.step_n(base(), 8);

    sim.world_mut().write_message(ItemGrantRequested {
        participant: None,
        item: minted_item(),
        count: 1,
    });
    sim.step_n(base(), 4);

    commit_a_hub_checkpoint(&mut sim);
    assert!(
        sim.world().resource::<OwnedItems>().has(minted_item()),
        "the checkpoint must see the entitlement, or this measures nothing"
    );

    let before = dynamic_occurrences(&mut sim);
    let _ = sim
        .world_mut()
        .run_system_once(equip_the_minted_item)
        .expect("the equip verb runs");
    throw_what_the_hand_holds(&mut sim);
    sim.step_n(base(), 120);
    assert!(
        !sim.world().resource::<OwnedItems>().has(minted_item()),
        "the mint did not spend the row: the entitlement survived its own mint, so \
         the grid can offer it again and throw a second object"
    );
    let minted: Vec<SimId> = dynamic_occurrences(&mut sim)
        .into_iter()
        .filter(|id| !before.contains(id))
        .collect();
    assert_eq!(
        minted.len(),
        1,
        "one granted gun-sword manifested {} objects: {minted:?}",
        minted.len()
    );

    die(&mut sim);
    sim.step_n(base(), 90);

    assert!(
        sim.world().resource::<OwnedItems>().has(minted_item()),
        "the death retracted the minted instance and did NOT put the quantity \
         back — the player lost a gun-sword for having thrown it, which is the \
         annihilation the checkpoint baseline exists to prevent"
    );
}

/// A death undoes a purchase made since the checkpoint whole: the goods leave
/// the bag and the coins come back to the wallet. The control is a purchase
/// before the checkpoint, in the same life: the checkpoint holds it, and the
/// death keeps both its halves.
#[test]
fn a_death_undoes_a_purchase_since_the_checkpoint_whole() {
    use ambition_platformer2d::characters::actor::BodyWallet;
    use ambition_platformer2d::item::shop::{ShopSide, ShopTransactionRequested};
    use ambition_platformer2d::item::OwnedItems;

    let purse = |sim: &mut Platformer2dSimHarness| {
        let entity = body(sim);
        sim.world().get::<BodyWallet>(entity).map_or(0, |wallet| wallet.balance)
    };
    let bombs =
        |sim: &mut Platformer2dSimHarness| sim.world().resource::<OwnedItems>().count(ambition_platformer2d::items::test_item("bomb"));
    let buy_a_bomb = |sim: &mut Platformer2dSimHarness| {
        sim.world_mut().write_message(ShopTransactionRequested {
            participant: None,
            item: ambition_platformer2d::items::test_item("bomb"),
            price: 6,
            side: ShopSide::Buy,
        });
        sim.step_n(base(), 2);
    };
    let mut sim = fixed_60hz_room_sim(ROOM);
    sim.step_n(base(), 8);
    let entity = body(&mut sim);
    sim.world_mut().entity_mut(entity).insert(BodyWallet { balance: 20 });
    waive_the_death_fee(&mut sim);
    sim.step_n(base(), 2);
    let at_start = bombs(&mut sim);

    buy_a_bomb(&mut sim);
    commit_a_checkpoint(&mut sim);
    let banked = (bombs(&mut sim), purse(&mut sim));
    assert_eq!(
        banked,
        (at_start + 1, 14),
        "premise: the banked purchase spent 6 of 20 coins for one bomb"
    );

    buy_a_bomb(&mut sim);
    assert_eq!(
        (bombs(&mut sim), purse(&mut sim)),
        (at_start + 2, 8),
        "premise: the purchase after the checkpoint spent 6 more coins for one more bomb"
    );
    die(&mut sim);
    sim.step_n(base(), 90);
    assert_eq!(
        (bombs(&mut sim), purse(&mut sim)),
        banked,
        "(bombs, coins) after a death: the purchase since the checkpoint must be \
         undone whole (its bomb gone, its 6 coins back) and the banked one kept whole"
    );
}

/// The boss whose profile authors a `signature_gauntlet`, and the id that
/// gauntlet reaches the world under.
const GAUNTLET_BOSS: &str = "banked_gauntlet_boss";
const GAUNTLET: &str = "volley";

/// The gauntlet the BOSS dropped, told apart from the ones the world authors by
/// its provenance — and carrying whatever identity it has.
///
/// ⛔ `SpawnOrigin::Dynamic` IS THE DISCRIMINATOR, not the spec id. `sandbox.ldtk`
/// authors a `volley` ground item of its own, so "a volley exists" is true before
/// the boss dies.
fn dropped_gauntlet(sim: &mut Platformer2dSimHarness) -> Vec<Option<SimId>> {
    let mut query = sim
        .world_mut()
        .query::<(&Ground, Option<&SimId>, Option<&SpawnOrigin>)>();
    query
        .iter(sim.world())
        .filter(|(ground, _, origin)| {
            ground.spec.id == GAUNTLET && matches!(origin, Some(SpawnOrigin::Dynamic { .. }))
        })
        .map(|(_, sim_id, _)| sim_id.cloned())
        .collect()
}

/// E: A BOSS'S SIGNATURE GAUNTLET, BANKED AT A CHECKPOINT, COMES BACK TO THE
/// HAND THAT BANKED IT.
///
/// ⛔⛔ THIS IS THE ACCEPTANCE FOR AN IDENTITY, AND IT WAS UNREACHABLE UNTIL THE
/// KILL ROAD HAD A FIXTURE. Every boss drop is spawned inside `apply_actor_hit`'s
/// kill branch, so a force-kill produces none; `kill_boss_with_a_real_hit`
/// waits for a vulnerable phase and delivers a real `HitEvent`.
///
/// The beats, and what each one would have failed at before `SimId::death_drop`:
///
/// ```text
/// drop      a real kill leaves the gauntlet on the floor — with an identity,
///           where it used to carry provenance and none
/// acquire   the ordinary pressed pickup
/// bank      a real shrine rest, with it in hand: the CAPTURE that could not
///           see it, because both baselines query `&SimId`
/// die       the restore keeps it in the hand the checkpoint names, and keeps
///           the defeat that minted it
/// ```
///
/// The object in the hand survives the death as the same entity. The arm that
/// builds a banked object again from its description is held by
/// `a_banked_runtime_mint_returns_to_the_hand_that_banked_it`.
///
/// ⇒ So this is not a second test of the mint. It is the only test of what the
/// mint was FOR: the reward for beating a boss surviving a death that the
/// checkpoint says happened after you earned it.
#[test]
fn a_boss_gauntlet_banked_at_a_checkpoint_returns_to_the_hand_that_banked_it() {
    let mut sim = fixed_60hz_room_sim(ROOM);
    sim.step_n(base(), 30);

    assert!(
        dropped_gauntlet(&mut sim).is_empty(),
        "precondition: no DROPPED gauntlet yet — the authored ones are a \
         different road and are excluded by provenance"
    );

    // On the player, so the pickup does not cross a door: a crossing takes
    // the boss out with its room, and the death then has no defeat to
    // retract. The defeat is recorded when the death settles, in the tick of
    // the kill, so the checkpoint banks the defeat with its drop. When it was
    // recorded at the end of a 2.2 s death outro, this checkpoint banked the
    // gauntlet and not its defeat, and the death retracted both (Q51).
    crate::boss_lifecycle::spawn_mockingbird(&mut sim, GAUNTLET_BOSS);
    crate::boss_lifecycle::kill_boss_with_a_real_hit(&mut sim, GAUNTLET_BOSS, 600);
    sim.step_n(base(), 120);

    let dropped = dropped_gauntlet(&mut sim);
    assert_eq!(
        dropped.len(),
        1,
        "a defeated boss with an authored `signature_gauntlet` drops exactly one"
    );
    let occurrence = dropped[0]
        .clone()
        .expect("the drop carries the identity every durable road is keyed by");

    let resting = resting_place(&mut sim, &occurrence);
    pick_up(&mut sim, resting, &occurrence);
    commit_a_checkpoint(&mut sim);
    assert_still_held(&mut sim, &occurrence, "banked with it in hand");

    // ⭐ THE TWO BASELINES, ASSERTED BEFORE THE DEATH. Without these, "the
    // gauntlet did not come back" cannot tell a capture that never saw it from a
    // restore that could not rebuild it — and they want different fixes.
    let custody_rows: Vec<String> = ambition_platformer2d::platformer::lifecycle::session_world_component::<ambition_platformer2d::platformer::lifecycle::CustodyBaseline>(sim.world()).unwrap()
        .rows()
        .map(|(held, by)| format!("{} <- {}", held.as_str(), by.as_str()))
        .collect();
    assert!(
        custody_rows
            .iter()
            .any(|row| row.starts_with(occurrence.as_str())),
        "the checkpoint's custody baseline has no row for the gauntlet, so          nothing will ask for it back; rows were {custody_rows:?}"
    );

    let minted: Vec<String> = ambition_platformer2d::platformer::lifecycle::session_world_component::<ambition_platformer2d::item_runtime::pickup::minted_horizon::MintedItemBaseline>(sim.world()).unwrap()
        .rows()
        .map(|(id, description)| format!("{} = {}", id.as_str(), description.held_item))
        .collect();
    assert!(
        minted
            .iter()
            .any(|row| row.starts_with(occurrence.as_str())),
        "the checkpoint's MINTED baseline has no recipe for the gauntlet, so the \
         restore has a custody row it cannot act on; rows were {minted:?}"
    );

    die(&mut sim);
    assert_the_restore_committed(&mut sim);
    assert!(
        matches!(
            sim.world()
                .resource::<ambition_platformer2d::persistence::save::AmbitionGameSave>()
                .data()
                .boss(GAUNTLET_BOSS),
            ambition_platformer2d::persistence::save_data::PersistedEncounterState::Cleared
        ),
        "the checkpoint banked the defeat, so the death keeps the boss cleared"
    );

    let after = occurrences(&mut sim, &occurrence);
    assert_eq!(
        after.len(),
        1,
        "exactly one live occurrence: zero means the reward was destroyed with \
         the attempt and nothing could rebuild it; two means the restore \
         duplicated it. got {after:?}"
    );
    assert!(
        !after[0].1.in_world(),
        "and it is back in the HAND that banked it, not lying where it fell — \
         the checkpoint recorded custody, so custody is what is restored"
    );
}

/// ⭐⭐ **A REFUSED RESET CHANGES NOTHING, AND IS NOT LOST.**
///
/// ⛔⛔ THE DEFECT THIS REPLACES (F9), measured 2026-09-08 before A1c: three
/// domains read the raw `ResetToCheckpoint` themselves —
/// `restore_occurrence_baseline`, `restore_custody_to_checkpoint` and
/// `restore_owned_items_to_checkpoint` — and none of them could see whether the
/// room intent that reset asked for had been ADMITTED. With an unrelated
/// lifecycle intent holding the earliest-sticky slot, the refused reset rolled
/// the entitlement ledger back AND DESTROYED the object acquired after the
/// checkpoint: custody restoration took it out of the hand, and the road that
/// would put it back on its pedestal is the room reconstruction the refusal
/// cancelled. The two halves of one restore ran on opposite sides of an
/// admission neither consulted, and the object survived in neither.
///
/// ⭐ NO ORDERING EDGE COULD HAVE FIXED THAT. The domains did not need a
/// differently ordered read of the same unaccepted request; they needed an
/// ANSWER. `AdmittedCheckpointRestore` is that answer, written only by the
/// session coordinator and only with an `Admission` in hand.
///
/// ⛔ AND THE SECOND HALF IS WHY THIS IS NOT JUST "REFUSE HARDER". A reset that
/// merely evaporated on refusal would satisfy every assertion in the first half
/// and lose the player's death. The request is remembered; when the incumbent
/// releases the slot it is admitted, and the restore lands in full.
#[test]
fn a_refused_reset_changes_no_domain_state_and_is_not_lost() {
    use ambition_platformer2d::session::lifecycle_commit::{
        LifecycleIntent, PendingLifecycleCommit, RoomTransitionIntent,
    };
    use ambition_platformer2d::item::{ItemGrantRequested, OwnedItems};
    use ambition_platformer2d::platformer::lifecycle::ResetToCheckpoint;

    let mut sim = fixed_60hz_room_sim(ROOM);
    sim.step_n(base(), 8);

    let reward = SimId::placement(REWARD);

    // ── BANKED: the bag as it stands, and the reward lying on its pedestal ──
    //
    // A stackable() entitlement, deliberately. `minted_item()` is unique-category
    // and `grant` clamps it at one, so a second grant of it would leave the live
    // bag identical to the banked one and the measurement below would be a
    // no-op wearing a restore's clothes.
    fn stackable() -> ambition_platformer2d::item::Item { ambition_platformer2d::items::test_item("healthcell") }
    commit_a_hub_checkpoint(&mut sim);
    let banked = sim.world().resource::<OwnedItems>().count(stackable());

    // ── AFTER THE CHECKPOINT: one more of it, and the reward in hand ─────────
    sim.world_mut().write_message(ItemGrantRequested {
        participant: None,
        item: stackable(),
        count: 1,
    });
    sim.step_n(base(), 4);
    let pedestal = resting_place(&mut sim, &reward);
    pick_up(&mut sim, pedestal, &reward);
    assert_eq!(
        sim.world().resource::<OwnedItems>().count(stackable()),
        banked + 1,
        "the live bag must DIFFER from the banked one, or a restore and a no-op \
         are indistinguishable"
    );
    assert_still_held(
        &mut sim,
        &reward,
        "the reward was acquired after the checkpoint, so the live custody \
         relation differs from the banked one",
    );

    // ── THE SLOT IS ALREADY SOMEBODY ELSE'S ──────────────────────────────────
    //
    // A crossing recorded on an earlier frame that has not yet reached its
    // commit. `record` is earliest-sticky, so anything asking now is refused.
    // The subject is a body that does not exist: this incumbent exists to
    // OCCUPY the slot, and giving it a real avatar would let the eager host
    // start staging a room and confuse what the measurement below is about.
    let incumbent = LifecycleIntent::Transition(RoomTransitionIntent {
        disposition: Default::default(),
        source_zone: None,
                initiator: ambition_platformer2d::session::lifecycle_commit::RoomBodyTransfer {
                    requirement: ambition_platformer2d::session::lifecycle_commit::BodyTransferRequirement::InPlay,
                    subject: ambition_platformer2d::platformer::lifecycle::LiveBodyId::new(SimId::placement("an_operation_that_is_not_this_reset"), None),
                    arrival: ambition_platformer2d::session::lifecycle_commit::RoomArrival::At(ambition_platformer2d::engine_core::Vec2::new(64.0, 64.0)),
                    participant: None,
                },
                companions: Vec::new(),
        target_room: NEIGHBOUR.to_string(),
        edge_exit: false,
        zone_sfx: None,
    });
    assert!(sim
        .world_mut()
        .resource_mut::<PendingLifecycleCommit>()
        .record(0, incumbent.clone())
        .admitted());

    // ── THE RAW RESET, WHICH THE SLOT REFUSES ────────────────────────────────
    sim.world_mut().write_message(ResetToCheckpoint);
    sim.step(base());

    assert_eq!(
        sim.world()
            .resource::<PendingLifecycleCommit>()
            .peek()
            .map(|pending| &pending.kind),
        Some(&incumbent),
        "the incumbent lost the slot, so this fixture is not measuring a refused \
         reset at all"
    );
    assert_eq!(
        sim.observation().active_room,
        ROOM,
        "the refused reset changed the active room, which the slot should have \
         made impossible"
    );
    assert_eq!(
        sim.world().resource::<OwnedItems>().count(stackable()),
        banked + 1,
        "the refused reset rolled the entitlement ledger back to the checkpoint \
         — for a room reconstruction that never happened"
    );
    assert_still_held(
        &mut sim,
        &reward,
        "the refused reset took the object out of the hand. Nothing put it back: \
         the road that would is the room reconstruction the refusal cancelled",
    );

    // ── THE INCUMBENT COMMITS, AND THE REMEMBERED REQUEST LANDS ──────────────
    sim.world_mut()
        .resource_mut::<PendingLifecycleCommit>()
        .take();
    sim.step_n(base(), 90);

    assert_eq!(
        sim.world().resource::<OwnedItems>().count(stackable()),
        banked,
        "the reset was refused once and then forgotten — the player's death \
         restored nothing at all, which is worse than the defect this replaces"
    );
    assert_returned(
        &mut sim,
        &reward,
        "the admitted reset returned the object acquired after the checkpoint to \
         the world, this time WITH the room reconstruction that authors it",
    );
}

/// ⛔⛔ **THE OCCURRENCE REDUCER'S OWN WITNESS, and it needs a row the rebuild
/// CANNOT REGENERATE.**
///
/// Measured 2026-09-08 while landing A1c/3a: with
/// `reduce_occurrences_to_baseline` disabled, not one test in the 595-test suite
/// reddened. Every observable consequence of that write had been flowing through
/// room preparation, which now reads the operation's own pinned population
/// instead. The write is still required — the durable save records this ledger
/// and the next door crossing prepares from it — so that was a coverage hole,
/// not dead code.
///
/// ⛔ AND THE OBVIOUS FIXTURE PASSES ITS OWN POISON. Asserting the live ledger
/// equals the banked one after a death is satisfied by CONVERGENCE:
/// `project_custody_onto_authored_occurrences` and `record_placed_ground_items`
/// republish rows from the world the rebuild produced, so any row the rebuilt
/// room can regenerate comes back whether the reducer ran or not.
///
/// ⭐ SO THE SUBJECT IS A ROW ABOUT ANOTHER ROOM. An object carried out of the
/// room being rebuilt and left next door is remembered as
/// `Placed { room: <elsewhere> }`, and no amount of rebuilding THIS room can
/// republish it — the object is not here to be seen. That is the row the
/// baseline exists for, and restoring it is the reducer's alone.
///
/// `Consumed` rows have their own producers now (`record_consumed_pickups`,
/// `record_ended_occurrences`) and their own witnesses below; this one is
/// about a `Placed` row in another room.
#[test]
fn a_reset_restores_a_whereabouts_row_about_a_room_it_is_not_rebuilding() {
    use ambition_platformer2d::platformer::lifecycle::{
        AuthoredOccurrences, OccurrenceWhereabouts,
    };

    let mut sim = fixed_60hz_room_sim(ROOM);
    sim.step_n(base(), 8);
    let reward = SimId::placement(REWARD);

    // ── CARRY IT NEXT DOOR AND LEAVE IT THERE ────────────────────────────────
    let pedestal = resting_place(&mut sim, &reward);
    pick_up(&mut sim, pedestal, &reward);
    walk_through_the_door_to(&mut sim, NEIGHBOUR);
    // Shield+Attack is the only input that puts a held item back in the world.
    sim.step_frame(ControlFrame {
        buttons: ControlButtons::NONE.press(ControlButton::ATTACK).hold(ControlButton::SHIELD),
        ..ControlFrame::default()
    });
    sim.step_n(base(), 30);
    walk_through_the_door_to(&mut sim, ROOM);

    let elsewhere = |sim: &Platformer2dSimHarness| {
        sim.world()
            .resource::<AuthoredOccurrences>()
            .whereabouts(&reward)
            .cloned()
    };
    // ⛔ THE PREMISE. Without a row naming the OTHER room, everything below is
    // about a row the rebuild could have republished by itself.
    let banked_row = elsewhere(&sim);
    assert!(
        matches!(
            &banked_row,
            Some(OccurrenceWhereabouts::Placed { room, .. }) if room == NEIGHBOUR
        ),
        "the ledger must remember `{REWARD}` lying in '{NEIGHBOUR}' while the \
         session stands in '{ROOM}', or this fixture is not about a row the \
         rebuild cannot regenerate. It says {banked_row:?}"
    );

    commit_a_checkpoint(&mut sim);

    // ── AFTER THE CHECKPOINT: fetch it back, so the row moves ────────────────
    walk_through_the_door_to(&mut sim, NEIGHBOUR);
    let dropped_at = resting_place(&mut sim, &reward);
    pick_up(&mut sim, dropped_at, &reward);
    walk_through_the_door_to(&mut sim, ROOM);
    assert_ne!(
        elsewhere(&sim),
        banked_row,
        "carrying it home did not move the ledger row, so a restore and a no-op \
         are indistinguishable below"
    );

    // ── THE DEATH, WHICH REBUILDS `ROOM` AND NOT `NEIGHBOUR` ─────────────────
    die(&mut sim);
    sim.step_n(base(), 90);

    assert_eq!(
        elsewhere(&sim),
        banked_row,
        "the reset rebuilt '{ROOM}' but left the ledger saying `{REWARD}` is \
         somewhere the checkpoint does not put it. Rebuilding '{ROOM}' cannot \
         republish a row about '{NEIGHBOUR}' — restoring it is the occurrence \
         reducer's job and nothing else's. The durable save records this value \
         and the next crossing into '{NEIGHBOUR}' prepares from it"
    );
}

/// Q151 and "Alice's actions inside Bob's room": Alice banks a checkpoint
/// with the gun-sword in hand, puts it down in Bob's live room, goes back to
/// the hub and dies. Her restore puts it back in her hand. Bob's room stays
/// live, so the copy on its floor must go: the identity is held once, and the
/// ledger says it is in custody. The control is the drop itself, before the
/// death: one copy, lying in Bob's room.
#[test]
fn a_death_takes_back_what_was_put_down_in_another_players_room() {
    use ambition_platformer2d::platformer::lifecycle::{AuthoredOccurrences, OccurrenceWhereabouts};

    // Bob holds `switch_lab`; Alice is in the hub.
    let (mut sim, _) = crate::two_players_two_live_rooms::alice_leaves_bob_for_a_replay();
    assert_eq!(sim.observation().active_room, ROOM, "precondition: Alice is in the hub");
    let reward = SimId::placement(REWARD);
    let pedestal = resting_place(&mut sim, &reward);
    pick_up(&mut sim, pedestal, &reward);
    commit_a_checkpoint(&mut sim);

    assert_eq!(crate::common::walk_through_the_door_to(&mut sim, "switch_lab"), "switch_lab");
    sim.step_n(base(), 10);
    // Shield+Attack is the only input that puts a held item back in the world.
    sim.step_frame(ControlFrame {
        buttons: ControlButtons::NONE.press(ControlButton::ATTACK).hold(ControlButton::SHIELD),
        ..ControlFrame::default()
    });
    sim.step_n(base(), 30);
    let row = |sim: &Platformer2dSimHarness| {
        sim.world()
            .resource::<AuthoredOccurrences>()
            .whereabouts(&reward)
            .cloned()
    };
    let live = occurrences(&mut sim, &reward);
    assert!(
        live.len() == 1 && live[0].1.in_world(),
        "control: after the drop, one copy lies in the world: {live:?}"
    );
    assert!(
        matches!(row(&sim), Some(OccurrenceWhereabouts::Placed { ref room, .. }) if room == "switch_lab"),
        "control: the ledger puts it in Bob's room: {:?}",
        row(&sim)
    );

    assert_eq!(crate::common::walk_through_the_door_to(&mut sim, ROOM), ROOM);
    sim.step_n(base(), 10);
    die(&mut sim);
    sim.step_n(base(), 90);

    assert_still_held(
        &mut sim,
        &reward,
        "Alice banked it in hand, so her death puts it back there, and Bob's live room keeps no copy",
    );
    assert_eq!(
        row(&sim),
        Some(OccurrenceWhereabouts::InCustody),
        "the ledger after the death"
    );
}

/// The gun-swords after Alice's death, counted in the bag and in the world, and
/// the same count just before her death. Alice is in the hub and Bob holds
/// `switch_lab`. A gun-sword is in the bag at the checkpoint. Alice equips it
/// from the bag and throws it in `throw_in`, which mints the object and spends
/// the quantity, then she goes back to the hub and dies there. When
/// `carried_back`, she picks the object up again before she goes back, so it
/// is in her hand when she dies.
fn minted_items_after_a_death_with_the_throw_in(throw_in: &str, carried_back: bool) -> (u32, u32) {
    let counts = totals(quantities_across_deaths(Thrown {
        item: minted_item(),
        into: throw_in,
        carried_back,
        bob_leaves: false,
        deaths: 1,
        alice_goes_back: false,
    }));
    (counts[1], counts[0])
}

/// One throw of a quantity of the shared bag, and what comes after it.
#[derive(Clone, Copy, Debug)]
struct Thrown<'a> {
    /// The item, one of which is in the bag at the checkpoint.
    item: Item,
    /// The room Alice throws it in: the hub, or Bob's `switch_lab`.
    into: &'a str,
    /// Alice picks the object up again before she goes back to the hub.
    carried_back: bool,
    /// Bob goes to the hub after the throw, so `switch_lab` retires and the
    /// object lies there dormant.
    bob_leaves: bool,
    /// How many times Alice dies in the hub.
    deaths: usize,
    /// After the deaths, Alice goes into the room she threw it in, so that
    /// room is live and built.
    alice_goes_back: bool,
}

/// Where one quantity is: in the bag, as a live object, and as a ledger row
/// that places it in a room that is not live (a dormant object).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Quantity {
    bag: u32,
    live: u32,
    dormant: u32,
}

/// How many there are, wherever they are.
fn totals(readings: Vec<Quantity>) -> Vec<u32> {
    readings.into_iter().map(|q| q.bag + q.live + q.dormant).collect()
}

/// Alice, in the hub with Bob in `switch_lab`, banks a checkpoint with one
/// `item` in the bag, equips it, and throws it in room `into`, which mints
/// one object; with `carried_back` she picks it up again; and she goes back
/// to the hub. Returns the world and the minted object.
fn throw_after_a_checkpoint(item: Item, into: &str, carried_back: bool) -> (Platformer2dSimHarness, SimId) {
    use ambition_platformer2d::item::ItemGrantRequested;
    use ambition_platformer2d::item::OwnedItems;
    use bevy::ecs::system::RunSystemOnce;
    let (mut sim, _) = crate::two_players_two_live_rooms::alice_leaves_bob_for_a_replay();
    assert_eq!(sim.observation().active_room, ROOM, "precondition: Alice is in the hub");
    // The demo's bag starts with a stock of bombs; this story counts one.
    sim.world_mut().resource_mut::<OwnedItems>().take(item, u32::MAX);
    sim.world_mut().write_message(ItemGrantRequested {
        participant: None,
        item: item,
        count: 1,
    });
    sim.step_n(base(), 4);
    commit_a_checkpoint(&mut sim);
    assert_eq!(
        (sim.world().resource::<OwnedItems>().count(item), dynamic_occurrences(&mut sim).len()),
        (1, 0),
        "precondition: the checkpoint has one, in the bag"
    );
    if into != ROOM {
        assert_eq!(crate::common::walk_through_the_door_to(&mut sim, into), into);
        sim.step_n(base(), 10);
    }
    sim.world_mut()
        .run_system_once(
            move |mut commands: bevy::prelude::Commands,
                  items: ambition_platformer2d::items::ItemCatalogRead,
                  mut bodies: bevy::prelude::Query<
                (Entity, ambition_platformer2d::combat::hand::RepertoireQuery),
                ambition_platformer2d::platformer::markers::PrimaryPlayerOnly,
            >| {
                let (player, mut repertoire) = bodies.single_mut().expect("one primary body");
                let spec = ambition_platformer2d::held_items::held_spec_for_item(items.get(), ambition_platformer2d::characters::held_items::test_held_items(), item)
                    .expect("the item is a wired weapon with a held spec");
                ambition_platformer2d::held_items::equip_held_spec(&mut commands, player, &mut repertoire, ambition_platformer2d::combat::held_items::HeldItem::stored(spec));
            },
        )
        .expect("the equip verb runs");
    throw_what_the_hand_holds(&mut sim);
    // The minted object, seen on any frame of the flight: a bomb is gone
    // when its fuse ends.
    let mut object = None;
    for _ in 0..120 {
        sim.step(base());
        object = object.or_else(|| dynamic_occurrences(&mut sim).into_iter().next());
    }
    assert_eq!(
        sim.world().resource::<OwnedItems>().count(item),
        0,
        "precondition: the throw spent the quantity"
    );
    let object = object.expect("precondition: the throw minted one object");
    if carried_back {
        let at = resting_place(&mut sim, &object);
        pick_up(&mut sim, at, &object);
    }
    if into != ROOM {
        assert_eq!(crate::common::walk_through_the_door_to(&mut sim, ROOM), ROOM);
        sim.step_n(base(), 10);
    }
    (sim, object)
}

/// The quantity of `thrown.item`, in the bag, in the world and in the rooms
/// that are not live (a ledger row that places the object, with no live
/// object): just before the first death, then after each death, then (with
/// `alice_goes_back`) in the room it was thrown in.
fn quantities_across_deaths(thrown: Thrown) -> Vec<Quantity> {
    quantities_and_mint_marks_across_deaths(thrown).0
}

/// (row, mint mark) of a thrown object in one ledger.
type MintMark = (bool, bool);

/// [`quantities_across_deaths`], and the object's (row, mint mark) in the live
/// ledger just before the first death and in the ledger that death's restore
/// pins, read on the first frame the restore is accepted, before any later
/// producer can mark the live object again.
fn quantities_and_mint_marks_across_deaths(thrown: Thrown) -> (Vec<Quantity>, MintMark, Option<MintMark>) {
    use ambition_platformer2d::item::OwnedItems;
    use ambition_platformer2d::session::checkpoint::AcceptedCheckpointRestore;
    use ambition_platformer2d::platformer::lifecycle::{AuthoredOccurrences, OccurrenceWhereabouts};

    let (mut sim, object) = throw_after_a_checkpoint(thrown.item, thrown.into, thrown.carried_back);
    let item = thrown.item;
    let count = |sim: &mut Platformer2dSimHarness, object: Option<&SimId>| {
        let live = dynamic_occurrences(sim);
        let dormant = object.is_some_and(|object| {
            !live.contains(object)
                && matches!(
                    sim.world().resource::<AuthoredOccurrences>().whereabouts(object),
                    Some(OccurrenceWhereabouts::Placed { .. })
                )
        });
        Quantity {
            bag: sim.world().resource::<OwnedItems>().count(item),
            live: live.len() as u32,
            dormant: u32::from(dormant),
        }
    };

    if thrown.bob_leaves {
        let (hub, _) = crate::two_players_two_live_rooms::where_they_are(&mut sim);
        crate::two_players_two_live_rooms::bob_goes_to_the_hub(&mut sim, hub.expect("Alice is in a live room"));
        assert_eq!(
            crate::two_players_two_live_rooms::live_rooms(&mut sim).len(),
            1,
            "precondition: Bob's room retired when he left it"
        );
    }
    let mark = |ledger: &AuthoredOccurrences| (ledger.whereabouts(&object).is_some(), ledger.is_mint(&object));
    let before = mark(sim.world().resource::<AuthoredOccurrences>());
    let mut pinned = None;
    let mut counts = vec![count(&mut sim, Some(&object))];
    for death in 0..thrown.deaths {
        die_and_watch(&mut sim, |sim, _| {
            if death > 0 || pinned.is_some() {
                return;
            }
            pinned = ambition_platformer2d::platformer::lifecycle::session_world_component::<AcceptedCheckpointRestore>(
                sim.world(),
            )
            .and_then(AcceptedCheckpointRestore::accepted)
            .and_then(|accepted| accepted.lifecycle.as_ref())
            .map(|inputs| mark(inputs.occurrences.remembered()));
        });
        sim.step_n(base(), 90);
        counts.push(count(&mut sim, Some(&object)));
    }
    if thrown.alice_goes_back {
        assert_eq!(crate::common::walk_through_the_door_to(&mut sim, thrown.into), thrown.into);
        sim.step_n(base(), 10);
        counts.push(count(&mut sim, Some(&object)));
    }
    (counts, before, pinned)
}

/// What Alice threw into Bob's live room after the checkpoint stays there,
/// and her death does not also put it back in the bag. The throw turned a
/// quantity of the shared bag into an object in his room, and his room is
/// not built again, so a restore of the checkpoint's bag makes the gun-sword
/// twice (review 2026-10-05, P3: a mutation of the shared bag needs its
/// owners and its sign). The control is the same throw in Alice's own room,
/// which her death builds again: the object goes and the quantity comes back.
///
/// The spend belongs to the object, not to the room it was made in. If Alice
/// takes the object back out of Bob's room and dies with it in her hand, her
/// death takes the object back (it was minted after the checkpoint), so the
/// quantity comes back too. A spend owned by the participants in the room of
/// the throw would stay spent there, and the gun-sword would be gone.
#[test]
fn a_death_does_not_put_back_in_the_bag_what_was_thrown_into_another_players_room() {
    let (alone, alone_before) = minted_items_after_a_death_with_the_throw_in(ROOM, false);
    assert_eq!(
        (alone, alone_before),
        (1, 1),
        "control: a throw in Alice's own room, undone by her death"
    );
    let (carried, carried_before) = minted_items_after_a_death_with_the_throw_in("switch_lab", true);
    assert_eq!(
        (carried, carried_before),
        (1, 1),
        "a gun-sword thrown into Bob's room and carried out again in Alice's hand, after her death"
    );
    // Thrown into Bob's live room and left there, and Alice dies TWICE. The
    // first restore keeps the spend, because the object stays in his room; it
    // must also keep the spend recorded, or the second restore of the same
    // checkpoint puts the quantity back while the object stays. And it keeps
    // the row's mint mark: the checkpoint compaction drops only a consumed
    // MINT, and the mark is in the peer checksum and the save.
    let (shared, before, pinned) = quantities_and_mint_marks_across_deaths(Thrown {
        item: minted_item(),
        into: "switch_lab",
        carried_back: false,
        bob_leaves: false,
        deaths: 2,
        alice_goes_back: false,
    });
    assert_eq!(
        totals(shared),
        [1, 1, 1],
        "gun-swords in the bag and the world, thrown into Bob's live room: before \
         Alice's deaths, then after each. More than 1: a death put it back in the \
         bag while the object stayed in his room"
    );
    assert_eq!(
        (before, pinned),
        ((true, true), Some((true, true))),
        "((row, mint mark) in the live ledger before the death, the same in the \
         ledger the restore pins): the restore dropped the gun-sword's row or its mark"
    );
}

/// A New Game gives the bag the composition began with (`StartingBag`), not
/// Ambition's starter set. A composition that begins with an empty bag is stood
/// in for by an empty `StartingBag`; the App's own starting bag is not empty, so
/// a New Game that left the bag alone, or handed out the starter set, fails.
#[test]
fn a_new_game_gives_the_bag_the_composition_began_with() {
    use ambition_platformer2d::item_runtime::starting_bag::StartingBag;
    let mut sim = fixed_60hz_room_sim(ROOM);
    sim.step_n(base(), 10);
    assert_ne!(
        sim.world().resource::<StartingBag>().bag().clone(),
        Default::default(),
        "precondition: the App's starting bag is not empty, so the arm can tell"
    );
    assert_ne!(
        sim.world().resource::<ambition_platformer2d::items::OwnedItems>().clone(),
        Default::default(),
        "precondition: the live bag is not empty before the New Game"
    );
    sim.world_mut().insert_resource(StartingBag::of(Default::default()));
    let before = latest_restore_outcome(&sim);
    sim.world_mut()
        .write_message(ambition_platformer2d::session::reset::NewGameRequested);
    let mut outcome = before.clone();
    for _ in 0..240 {
        sim.step(base());
        outcome = latest_restore_outcome(&sim);
        if outcome != before {
            break;
        }
    }
    assert!(outcome.starts_with("Some(Committed"), "precondition: the New Game committed: {outcome}");
    sim.step_n(base(), 4);
    assert_eq!(
        sim.world().resource::<ambition_platformer2d::items::OwnedItems>().clone(),
        ambition_platformer2d::items::OwnedItems::default(),
        "a New Game in a composition that begins with an empty bag gave it items"
    );
}

/// A thrown object can END: a bomb explodes. Review 2026-10-05, finding 2:
/// the spend of a bomb that exploded in Bob's live room stands, because the
/// explosion happened in a room Alice's death does not take back. The spend
/// was kept only while its object was an entity, so her death put the bomb
/// back in the bag after it had exploded. The control is the same bomb in
/// Alice's own room, which her death builds again: the quantity comes back.
///
/// Counted in the bag, the world and the dormant rows, so an exploded bomb is
/// none: also its ledger row, which placed it where it exploded.
#[test]
fn a_death_does_not_put_back_in_the_bag_a_bomb_that_exploded_in_another_players_room() {
    let thrown = |into, deaths| Thrown {
        item: ambition_platformer2d::items::test_item("bomb"),
        into,
        carried_back: false,
        bob_leaves: false,
        deaths,
        alice_goes_back: false,
    };
    assert_eq!(
        totals(quantities_across_deaths(thrown(ROOM, 1))),
        [0, 1],
        "control: bombs before and after Alice's death, when it exploded in her own room"
    );
    assert_eq!(
        totals(quantities_across_deaths(thrown("switch_lab", 2))),
        [0, 0, 0],
        "bombs before Alice's deaths and after each, when it exploded in Bob's live room"
    );
}

/// An object that ended is not built again where it ended. A bomb exploded in
/// Bob's room; Bob leaves, so the room retires, and Alice goes in. A row placing
/// the bomb where it exploded would have the room build it again after the bag
/// had spent it. That a retired room's dormant mint IS built again on re-entry
/// is held by `a_save_remembers_where_you_left_things::a_gauntlet_no_checkpoint_saw_is_still_where_it_was_left`.
#[test]
fn an_object_that_ended_is_not_built_again_when_its_room_is_live_again() {
    let gone = Quantity { bag: 0, live: 0, dormant: 0 };
    assert_eq!(
        quantities_across_deaths(Thrown {
            item: ambition_platformer2d::items::test_item("bomb"),
            into: "switch_lab",
            carried_back: false,
            bob_leaves: true,
            deaths: 0,
            alice_goes_back: true,
        }),
        [gone, gone],
        "the bomb that exploded, while its room is not live, then when Alice is in it"
    );
}

/// A thrown object can lie in a room that is not live: Bob leaves the room
/// the gun-sword lies in. The spend then follows the object's ledger row, not
/// the object, which is no entity. Alice's restore puts back the ledger it
/// pinned, which has no row for a gun-sword thrown after the checkpoint, so the
/// gun-sword goes, and its quantity comes back to the bag: one gun-sword, in the
/// bag, also after a second death and in the room when Alice goes in.
///
/// ⚠ This is the ledger's rule, and the spend reads it. A dormant object
/// that a spared participant left is taken back by another participant's
/// death, where a one-time pickup he consumed in that room stays consumed
/// (Q151). If the ledger comes to keep his dormant rows, this arm changes
/// with it and the bag keeps the spend.
#[test]
fn a_death_takes_back_a_minted_item_whose_room_is_not_live_with_its_row() {
    let dormant = Quantity { bag: 0, live: 0, dormant: 1 };
    let in_the_bag = Quantity { bag: 1, live: 0, dormant: 0 };
    assert_eq!(
        quantities_across_deaths(Thrown {
            item: minted_item(),
            into: "switch_lab",
            carried_back: false,
            bob_leaves: true,
            deaths: 2,
            alice_goes_back: true,
        }),
        [dormant, in_the_bag, in_the_bag, in_the_bag],
        "the gun-sword before Alice's deaths, after each, then in its room"
    );
}

/// Where the gun-sword is, as (copies held by Bob, copies held by another
/// body, copies lying in the world, the ledger row).
fn the_reward_with_bob(sim: &mut Platformer2dSimHarness, bob: Entity) -> (usize, usize, usize, String) {
    use ambition_platformer2d::platformer::lifecycle::AuthoredOccurrences;
    let reward = SimId::placement(REWARD);
    let live = occurrences(sim, &reward);
    let holder = |entity: Entity| {
        sim.world()
            .get::<ambition_platformer2d::platformer::lifecycle::InCustodyOf>(entity)
            .map(|custody| custody.custodian)
    };
    let by_bob = live.iter().filter(|(entity, _)| holder(*entity) == Some(bob)).count();
    let lying = live.iter().filter(|(_, custody)| custody.in_world()).count();
    let row = match sim.world().resource::<AuthoredOccurrences>().whereabouts(&reward) {
        Some(row) => format!("{row:?}").split([' ', '{', '(']).next().unwrap_or_default().to_owned(),
        None => "none".to_owned(),
    };
    (by_bob, live.len() - by_bob - lying, lying, row)
}

/// What Bob does with the gun-sword he took in Alice's room after her
/// checkpoint.
#[derive(Clone, Copy, Debug)]
enum BobWith {
    /// Bob carries it out to `duel_arena`; then Alice dies.
    CarriedOut,
    /// Bob carries it to `duel_arena` and puts it down there; then Alice dies.
    PutDownNextDoor,
    /// Alice and Bob die in her room on one tick, it in his hand: a wipe.
    DiedHolding,
}

/// Q151, the open line of BAG-RECORD-HORIZON: Bob holds an object in
/// Alice's room when she dies. Alice banks a checkpoint in the hub, with the
/// gun-sword on its pedestal; Bob (seat 1) joins beside her and takes it.
/// A death with Bob in play in her room sends nothing back (COOP-RECOVERY:
/// she returns alone), so each arm has her die alone in it, or both at once.
///
/// - [`BobWith::CarriedOut`]: the hub goes back. Bob is spared and holds it
///   in a spared room, so he keeps it, as a pickup a spared participant took
///   stays taken; the pedestal stays empty.
/// - [`BobWith::PutDownNextDoor`]: it lies in a spared room, so it stays
///   there, and the pedestal stays empty: one copy.
/// - [`BobWith::DiedHolding`]: a full-party wipe spares nobody, so the hub
///   goes back whole:
///   the gun-sword is on its pedestal, with no ledger row, and Bob comes back
///   with an empty hand.
///
/// Control, each arm: before Alice's death Bob holds the one copy.
#[test]
fn a_death_with_bob_holding_an_object_in_the_room_keeps_one_copy() {
    use crate::a_second_seat_joins_the_session::{bodies_of_the_seat, join, kill, put_body_at, seat_one_goes_through_the_door};
    let mut readings = Vec::new();
    for arm in [BobWith::CarriedOut, BobWith::PutDownNextDoor, BobWith::DiedHolding] {
        let mut sim = fixed_60hz_room_sim(ROOM);
        sim.step_n(base(), 10);
        commit_a_hub_checkpoint(&mut sim);
        let (bob, _) = join(&mut sim, 4).expect("seat 1 pressed Jump and no body was built");
        sim.drive_seat(1, ControlFrame::default());
        sim.step_n(base(), 5);
        let (x, y) = resting_place(&mut sim, &SimId::placement(REWARD));
        put_body_at(&mut sim, bob, ambition_platformer2d::engine_core::Vec2::new(x, y));
        sim.drive_seat(1, ControlFrame { buttons: ControlButtons::NONE.press(ControlButton::ATTACK), ..ControlFrame::default() });
        sim.step(base());
        sim.drive_seat(1, ControlFrame::default());
        sim.step_n(base(), 3);
        assert_eq!(
            the_reward_with_bob(&mut sim, bob),
            (1, 0, 0, "InCustody".to_owned()),
            "{arm:?}, control: Bob took the gun-sword before Alice's death"
        );
        let alice = body(&mut sim);
        // The restore outcome the wait below must see replaced.
        let before = latest_restore_outcome(&sim);
        match arm {
            BobWith::CarriedOut => {
                assert!(
                    seat_one_goes_through_the_door(&mut sim, bob, ROOM, NEIGHBOUR),
                    "precondition: Bob crossed to {NEIGHBOUR}"
                );
                kill(&mut sim, alice);
            }
            BobWith::PutDownNextDoor => {
                assert!(
                    seat_one_goes_through_the_door(&mut sim, bob, ROOM, NEIGHBOUR),
                    "precondition: Bob crossed to {NEIGHBOUR}"
                );
                // Shield+Attack is the only input that puts a held item back
                // in the world.
                sim.drive_seat(
                    1,
                    ControlFrame { buttons: ControlButtons::NONE.press(ControlButton::ATTACK).hold(ControlButton::SHIELD), ..ControlFrame::default() },
                );
                sim.step(base());
                sim.drive_seat(1, ControlFrame::default());
                sim.step_n(base(), 30);
                assert_eq!(
                    the_reward_with_bob(&mut sim, bob),
                    (0, 0, 1, "Placed".to_owned()),
                    "precondition: Bob put it down in {NEIGHBOUR}"
                );
                kill(&mut sim, alice);
            }
            BobWith::DiedHolding => {
                // Both on one tick: neither is in play when the other's beat
                // closes.
                for victim in [alice, bob] {
                    let at = sim.world().get::<ambition_platformer2d::engine_core::BodyKinematics>(victim).expect("a body").pos;
                    sim.world_mut().write_message(ambition_platformer2d::combat::death_rules::ActorDiedMessage {
                        victim,
                        pos: at,
                        cause: ambition_platformer2d::combat::death_rules::DeathCause {
                            source: ambition_platformer2d::combat::HitSource::Hazard,
                            attacker: None,
                        },
                    });
                }
                sim.step(base());
            }
        }
        step_until_a_restore_commits(&mut sim, &before, 400);
        let bob = bodies_of_the_seat(&mut sim).first().copied().unwrap_or(bob);
        readings.push(the_reward_with_bob(&mut sim, bob));
    }
    assert_eq!(
        readings,
        vec![
            (1, 0, 0, "InCustody".to_owned()),
            (0, 0, 1, "Placed".to_owned()),
            (0, 0, 1, "none".to_owned()),
        ],
        "(held by Bob, held by another, lying, ledger row) after Alice's death, \
         for [Bob carried it out, Bob put it down next door, Bob died with it]"
    );
}

/// The precedence in [`a_death_with_bob_holding_an_object_in_the_room_keeps_one_copy`]:
/// Alice banks a checkpoint with the gun-sword in her hand, puts it down,
/// and Bob takes it next door to `duel_arena`. Her death puts it back in her
/// hand, as it does when it lies in Bob's room
/// ([`a_death_takes_back_what_was_put_down_in_another_players_room`]): the
/// banked custody is older than the spared room's claim. One copy, held by
/// Alice. Control: before her death, Bob holds the one copy.
#[test]
fn a_death_takes_back_from_bobs_hand_what_alice_banked_in_hers() {
    use crate::a_second_seat_joins_the_session::{bodies_of_the_seat, join, kill, put_body_at, seat_one_goes_through_the_door};
    let reward = SimId::placement(REWARD);
    let mut sim = fixed_60hz_room_sim(ROOM);
    sim.step_n(base(), 10);
    let pedestal = resting_place(&mut sim, &reward);
    pick_up(&mut sim, pedestal, &reward);
    commit_a_checkpoint(&mut sim);
    let (bob, _) = join(&mut sim, 4).expect("seat 1 pressed Jump and no body was built");
    sim.drive_seat(1, ControlFrame::default());
    sim.step_n(base(), 5);
    // Shield+Attack is the only input that puts a held item back in the world.
    sim.step_frame(ControlFrame {
        buttons: ControlButtons::NONE.press(ControlButton::ATTACK).hold(ControlButton::SHIELD),
        ..ControlFrame::default()
    });
    sim.step_n(base(), 30);
    let (x, y) = resting_place(&mut sim, &reward);
    put_body_at(&mut sim, bob, ambition_platformer2d::engine_core::Vec2::new(x, y));
    sim.drive_seat(1, ControlFrame { buttons: ControlButtons::NONE.press(ControlButton::ATTACK), ..ControlFrame::default() });
    sim.step(base());
    sim.drive_seat(1, ControlFrame::default());
    sim.step_n(base(), 3);
    assert!(
        seat_one_goes_through_the_door(&mut sim, bob, ROOM, NEIGHBOUR),
        "precondition: Bob crossed to {NEIGHBOUR}"
    );
    assert_eq!(
        the_reward_with_bob(&mut sim, bob),
        (1, 0, 0, "InCustody".to_owned()),
        "control: Bob holds the gun-sword Alice put down, next door"
    );
    let alice = body(&mut sim);
    kill(&mut sim, alice);
    sim.step_n(base(), 400);
    let bob = bodies_of_the_seat(&mut sim).first().copied().unwrap_or(bob);
    assert_eq!(
        the_reward_with_bob(&mut sim, bob),
        (0, 1, 0, "InCustody".to_owned()),
        "(held by Bob, held by another, lying, ledger row) after Alice's death"
    );
    assert_still_held(&mut sim, &reward, "Alice banked it in hand, so her death puts it back there");
}
