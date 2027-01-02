//! Cross-domain simulation assembly for world objects, matches, and gameplay effects.

use bevy::prelude::*;
use ambition_platformer2d_shared_tangle::schedule::SimScheduleExt;
#[cfg(test)]
use ambition_platformer2d_shared_tangle::schedule::ActorDecisionSet;
use ambition_platformer2d_actor::body::*;
use ambition_platformer2d_actor::body;
use ambition_combat::hazards::{advance_hazards, apply_hazard_contacts};
use ambition_platformer2d_items::chests::open_ecs_chests;
use ambition_platformer2d_items::pickups::PickupCollect;
use ambition_world_items::containers::update_ecs_falling_chests;
use crate::world_overlay::rebuild_feature_ecs_world_overlay;


/// Schedules the gameplay-effect bus chain into
/// [`ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::GameplayEffects`].
pub struct GameplayEffectsSchedulePlugin;


impl bevy::prelude::Plugin for GameplayEffectsSchedulePlugin {
    fn build(&self, app: &mut bevy::prelude::App) {
        app.add_message::<ambition_persistence::npc_provocation::NpcProvocationChanged>();
        app.add_message::<crate::activities::ActivityEndRequested>();
        let sim = app.sim_schedule();
        use ambition_platformer2d_shared_tangle::schedule::GameplayGated;
        use bevy::prelude::IntoScheduleConfigs;
        // The gameplay banner's request drain and its timer. A domain that
        // raises a banner in this phase orders `GameplayBannerSet` after its
        // own set, so the banner shows on the tick it is raised.
        app.add_systems(sim, ambition_combat::banner::gameplay_banner_systems());
        // The verbs a controlled body has only while the bag holds the item
        // that unlocks them (`ItemMeta::unlocks`), folded before integration
        // as a room's withheld verbs are.
        app.add_systems(
            sim,
            ambition_platformer2d_items::unlocks::withhold_unowned_item_verbs
                .in_set(ambition_platformer2d_shared_tangle::schedule::WorldPrepSet::BeforeIntegrate),
        );
        // Flight fuel: gliding and flying pay Mana, and an empty pool
        // withholds them (SM21). Inert without a `FlightFuel` rate.
        app.add_systems(
            sim,
            ambition_abilities::mana::burn_flight_fuel
                .in_set(ambition_platformer2d_shared_tangle::schedule::WorldPrepSet::BeforeIntegrate),
        );
        app.configure_sets(
            sim,
            ambition_combat::banner::GameplayBannerSet.in_set(
                ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::EncounterSimulation,
            ),
        );
        #[cfg(feature = "dialogue")]
        app.add_systems(
            sim,
            body::claim_the_talkers
                .run_if(|conversation: Option<bevy::prelude::Res<ambition_conversation::ActiveConversation>>| {
                    conversation.is_some_and(|conversation| conversation.is_live())
                })
                .in_set(ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::WorldPrep)
                .before(body::BodyStep::Attention),
        );
        app.add_systems(
            sim,
            (
                // ARMING a challenge is first, so the grace that
                // `tick_pending_challenges` counts down starts on the tick the
                // narrative asked for it rather than the one after.
                //
                // A challenge, a pet, a look to wear and the talkers' spacing
                // are asked for only by a conversation (the Yarn vocabulary),
                // so they sleep with dialogue where a game uses none.
                body::arm_requested_challenges
                    .run_if(ambition_platformer2d_core::a_message_waits::<body::ChallengeRequested>)
                    .in_set(ambition_platformer2d_shared_tangle::capability::CapabilitySet(ambition_platformer2d_shared_tangle::capability::Capability::Dialogue)),
                // Before the pet: a pet asked for in the conversation puts its
                // own walk on the initiator after this has moved its step,
                // so the pet's walk is the one that stays.
                #[cfg(feature = "dialogue")]
                body::space_the_talkers.in_set(ambition_platformer2d_shared_tangle::capability::CapabilitySet(ambition_platformer2d_shared_tangle::capability::Capability::Dialogue)),
                body::apply_pet_requests
                    .run_if(ambition_platformer2d_core::a_message_waits::<body::PetRequested>)
                    .in_set(ambition_platformer2d_shared_tangle::capability::CapabilitySet(ambition_platformer2d_shared_tangle::capability::Capability::Dialogue)),
                // The pet's script: the walk's arrival, the gesture's end, and
                // its interruption. After the request, so a petter already on
                // the mark starts the gesture on the tick it asked.
                body::advance_pet_beats
                    .run_if(bevy::prelude::any_with_component::<body::PetBeat>)
                    .in_set(ambition_platformer2d_shared_tangle::capability::CapabilitySet(ambition_platformer2d_shared_tangle::capability::Capability::Dialogue)),
                // The holds and the two poses, from the beats as this tick
                // leaves them: the next control gate reads the pet's state
                // and not the state one tick before it.
                body::project_pet_holds.in_set(ambition_platformer2d_shared_tangle::capability::CapabilitySet(ambition_platformer2d_shared_tangle::capability::Capability::Dialogue)),
                // A look a conversation asked a body to wear. The template is
                // applied by the wear system on the tick after.
                ambition_combat::wear::apply_wear_requests
                    .run_if(ambition_platformer2d_core::a_message_waits::<ambition_combat::wear::WearRequested>)
                    .in_set(ambition_platformer2d_shared_tangle::capability::CapabilitySet(ambition_platformer2d_shared_tangle::capability::Capability::Dialogue)),
                // The row a character rests in, when its catalog row states
                // one (the giant gnu whole, with its arms on it).
                // A pose a scene asked for (`actor.pose`) wins over the rest
                // row.
                (ambition_sprite_sheet::character::rest_row::pin_rest_rows, body::direction::pin_poses, body::furniture::pin_seated, ambition_npc_lives::activity::pin_activities, body::direction::pin_item_gestures).chain(),
                // The rows of a body that fades between its attacks; then an
                // enemy's notice beat and the windup of its swing (a fade's
                // pin is left alone).
                (ambition_combat::fade::pin_fade_rows, ambition_combat::telegraph_rows::pin_telegraph_rows).chain(),
                // Each applier of a request runs on its request.
                ambition_platformer2d_items::narrative::apply_item_grants.run_if(ambition_platformer2d_core::a_message_waits::<ambition_items::ItemGrantRequested>),
                ambition_platformer2d_items::narrative::apply_shop_transactions
                    .run_if(ambition_platformer2d_core::a_message_waits::<ambition_items::shop::ShopTransactionRequested>),
                (
                    ambition_platformer2d_items::narrative::apply_item_uses.run_if(ambition_platformer2d_core::a_message_waits::<ambition_items::ItemUseRequested>),
                    // The committed bag decides what rooms that rewind alone
                    // proposed once their ticks are confirmed, and spends each
                    // allocated cell in its body's room (CW2): before the heal
                    // applier, so the heal lands on the tick the cell is spent.
                    ambition_platformer2d_items::committed_bag::settle_bag_operations.run_if(
                        |store: Option<bevy::prelude::Res<ambition_platformer2d_items::committed_bag::HeldBagOperations>>| {
                            store.is_some_and(|store| store.busy())
                        },
                    ),
                )
                    .chain(),
                // An equip is worn (an ability) or held (a weapon, the gun).
                (
                    (
                        ambition_platformer2d_items::narrative::apply_item_equips
                            .run_if(ambition_platformer2d_core::a_message_waits::<ambition_items::ItemEquipRequested>),
                        // The worn level follows the bag's count.
                        ambition_platformer2d_items::narrative::level_worn_abilities,
                    )
                        .chain(),
                    // A costume is worn by the participant, and its body's look
                    // follows.
                    (
                        ambition_platformer2d_items::costumes::apply_costume_requests.run_if(
                            ambition_platformer2d_core::a_message_waits::<ambition_items::ItemEquipRequested>
                                .or_else(ambition_platformer2d_core::a_message_waits::<ambition_items::ItemStowRequested>),
                        ),
                        ambition_platformer2d_items::costumes::dress_participants,
                    )
                        .chain()
                        .run_if(bevy::prelude::resource_exists::<ambition_items::OwnedItems>),
                    (
                        ambition_held_items::apply_hand_requests.run_if(
                            ambition_platformer2d_core::a_message_waits::<ambition_items::ItemEquipRequested>
                                .or_else(ambition_platformer2d_core::a_message_waits::<ambition_items::ItemStowRequested>),
                        ),
                        // A stow that pocketed an object: the bag takes it on
                        // the same tick.
                        ambition_platformer2d_items::pickups::pocket_objects
                            .run_if(bevy::prelude::any_with_component::<ambition_held_items::Pocketed>),
                    )
                        .chain(),
                ),
                // AFTER EVERY WRITER OF A HEAL: projectiles (Combat), pickups
                // (FeatureCollection), chests (FeatureInteraction) and item
                // uses (above). A heal written after its apply waits a tick,
                // and a rewind to that tick clears the message, so the
                // resimulation loses the heal.
                ambition_damage::healing::apply_body_heal_requests
                    .run_if(ambition_platformer2d_core::a_message_waits::<ambition_damage::healing::BodyHealRequested>),
                (
                    crate::effect_bus::apply_flag_effects
                        .run_if(ambition_platformer2d_core::a_message_waits::<ambition_combat::events::SetFlagsRequested>),
                    crate::activities::apply_activity_ends
                        .run_if(ambition_platformer2d_core::a_message_waits::<crate::activities::ActivityEndRequested>),
                    crate::effect_bus::apply_quest_effects
                        .run_if(ambition_platformer2d_core::a_message_waits::<ambition_persistence::quest::QuestAdvanceRequested>),
                ).chain(),
                crate::effect_bus::apply_switch_effects
                    .run_if(ambition_platformer2d_core::a_message_waits::<ambition_platformer2d_interaction::switches::SwitchActivated>),
                // Deferred-challenge grace runs only in `Playing` (after the dialog
                // box closes), then emits the `Challenged` stimulus the next system
                // consumes.
                body::tick_pending_challenges
                    .run_if(bevy::prelude::any_with_component::<body::PendingChallenge>)
                    .in_set(GameplayGated)
                    .in_set(ambition_platformer2d_shared_tangle::capability::CapabilitySet(ambition_platformer2d_shared_tangle::capability::Capability::Dialogue)),
                body::apply_actor_stimuli
                    .run_if(ambition_platformer2d_core::a_message_waits::<ambition_combat::events::ActorStimulus>)
                    .in_set(body::BodyStep::HarmTaken),
                // After the flip that announces a provocation, and after the
                // release that announces its end, so both land this tick.
                crate::effect_bus::apply_npc_provocations
                    .run_if(ambition_platformer2d_core::a_message_waits::<ambition_persistence::npc_provocation::NpcProvocationChanged>)
                    .after(ambition_platformer2d_actor::body::apply_release_provocations),
                crate::effect_bus::apply_gameplay_sfx_effects
                    .run_if(ambition_platformer2d_core::a_message_waits::<ambition_combat::events::GameplaySfxRequested>),
            )
                .chain()
                .in_set(ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::GameplayEffects),
        );
    }
}


/// Schedules `FeatureCollection`'s mana refill, after the item domain's
/// collection (`ItemPickupSimulationPlugin` installs the collection itself).
pub struct FeatureCollectionSchedulePlugin;


impl bevy::prelude::Plugin for FeatureCollectionSchedulePlugin {
    fn build(&self, app: &mut bevy::prelude::App) {
        let sim = app.sim_schedule();
        use ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase;
        use bevy::prelude::IntoScheduleConfigs;
        // ActorResources is rollback state. Refill it in the simulation
        // schedule. No run condition: god mode's full mana works in a
        // composition that states no refill rate.
        app.add_systems(
            sim,
            ambition_abilities::mana::regenerate_driven_mana
                .after(PickupCollect)
                .in_set(Platformer2dSimulationPhase::FeatureCollection),
        );
        // A removal volume (a stationary Void) consumes what enters it
        // (story mechanics SM7).
        app.add_systems(
            sim,
            crate::removal::consume_in_removal_volumes.in_set(Platformer2dSimulationPhase::FeatureCollection),
        );
    }
}




/// Schedules `FeatureInteraction`: switches, chests, breakables, save sync,
/// and encounter switch-index rebuild — and declares the cross-domain order
/// the phase runs in.
///
/// That is how `conversation` — 1,836 lines with zero `crate::` imports in either direction —
/// stayed pinned inside the monolith while every import measure said it was free.
///
/// the order is now
/// [`FeatureInteractionSet`](ambition_platformer2d_shared_tangle::schedule::FeatureInteractionSet), and each
/// prose rationale lives on the variant it explains rather than beside the
/// system it happened to precede. This plugin declares the total order ONCE and
/// each domain only says which phase it is in — `conversation` says so from
/// [`ambition_conversation::ConversationPlugin`], naming nothing in `features`.
pub struct FeatureInteractionSchedulePlugin;


impl bevy::prelude::Plugin for FeatureInteractionSchedulePlugin {
    fn build(&self, app: &mut bevy::prelude::App) {
        let sim = app.sim_schedule();
        use ambition_platformer2d_shared_tangle::schedule::FeatureInteractionSet;

        // the conversation domain installs itself: the authority, the
        // cut-bark port channel, its own narrative payload, its presentation
        // pair, and its three sim systems placed by PHASE. Nothing about
        // conversation is registered here any more.
        // (`ConversationPlugin` is a member of `PlatformerEnginePlugins`, so a
        // composition can leave dialogue out; this plugin only orders its phases.)
        // The cut-bark channel is conversation's to PRODUCE, and this plugin
        // consumes it (`speak_conversation_cut_barks`). A consumer registers what
        // it reads (registration is idempotent), or a composition that leaves
        // dialogue out fails the reader's parameter validation on tick one.
        #[cfg(feature = "dialogue")]
        app.add_message::<ambition_conversation::ConversationCutBark>();
        // the ledger payloads that are NOT conversation's. The ledger is
        // the record of what the narrative — which runs outside the simulation —
        // told the simulation, stamped with the tick it applies from. A rewind
        // restores what the simulation DECIDED; erasing what it was TOLD is how
        // the replay reaches a different answer.
        //
        // one per payload, and the list IS the classification — the
        // counterpart to the table in `crate::dialog::yarn_bindings`. A
        // gameplay-bearing Yarn command has a ledger here or it has no replay
        // story; a presentation-facing one must NOT be here, because deferring
        // a sound to a simulation tick would delay it for no reason. Content
        // registers its own vocabulary the same way, so this names no content.
        //
        // these stay here on purpose, and it is a seam rather than a
        // leftover. A payload belongs to whoever CONSUMES it: three of these
        // are `features` types that a carved-out conversation crate could not
        // name at all, and the other three are applied by `features::bus` and
        // `ambition_platformer2d_items::narrative`. Conversation provides the ledger MECHANISM
        // and registers only `ConversationEnded`, the payload it both defines
        // and consumes.
        #[cfg(feature = "dialogue")]
        app.add_plugins((
            // Authored flag writes now ride `RunAuthoredCommand`'s ledger, installed once by
            // the conversation plugin. the CHANNEL is untouched — chests, pickups and
            // interactions still write it from inside the simulation, and `sim_core_resources`
            // registers it.
            ambition_conversation::NarrativeInputPlugin::<ambition_platformer2d_actor::body::ChallengeRequested>::default(),
            ambition_conversation::NarrativeInputPlugin::<ambition_platformer2d_actor::body::BrainCommand>::default(),
            ambition_conversation::NarrativeInputPlugin::<ambition_platformer2d_actor::body::ReleaseProvocation>::default(),
            ambition_conversation::NarrativeInputPlugin::<ambition_platformer2d_actor::body::PetRequested>::default(),
            ambition_conversation::NarrativeInputPlugin::<ambition_combat::wear::WearRequested>::default(),
            ambition_conversation::NarrativeInputPlugin::<ambition_items::ItemGrantRequested>::default(),
            // `<<checkpoint>>`: a dialogue banks what it gave (Q164).
            ambition_conversation::NarrativeInputPlugin::<ambition_platformer2d_shared_tangle::lifecycle::CheckpointEstablishRequested>::default(),
            ambition_conversation::NarrativeInputPlugin::<ambition_items::shop::ShopTransactionRequested>::default(),
        ));
        // Without conversations the channels stay: a script, a menu or a
        // body writes them too, and their readers validate on tick one.
        #[cfg(not(feature = "dialogue"))]
        {
            app.add_message::<ambition_platformer2d_actor::body::ChallengeRequested>();
            app.add_message::<ambition_platformer2d_actor::body::BrainCommand>();
            app.add_message::<ambition_platformer2d_actor::body::ReleaseProvocation>();
            app.add_message::<ambition_platformer2d_actor::body::PetRequested>();
            app.add_message::<ambition_combat::wear::WearRequested>();
            app.add_message::<ambition_items::ItemGrantRequested>();
            app.add_message::<ambition_platformer2d_shared_tangle::lifecycle::CheckpointEstablishRequested>();
            app.add_message::<ambition_items::shop::ShopTransactionRequested>();
        }
        app.add_plugins((
            // A menu uses a consumable through the host-intent ledger.
            ambition_platformer2d_shared_tangle::host_intents::HostIntentPlugin::<ambition_items::ItemUseRequested>::default(),
            // A menu equips an ability, a weapon or the portal gun, and stows
            // what a hand holds, through the same ledger.
            ambition_platformer2d_shared_tangle::host_intents::HostIntentPlugin::<ambition_items::ItemEquipRequested>::default(),
            ambition_platformer2d_shared_tangle::host_intents::HostIntentPlugin::<ambition_items::ItemStowRequested>::default(),
            // A gate terminal's dial, hangup and close, through the same ledger.
            ambition_platformer2d_shared_tangle::host_intents::HostIntentPlugin::<ambition_platformer2d_world::rooms::GateTerminalIntent>::default(),
        ));

        // THE ORDER, SAID OUT LOUD. Every reason each boundary exists is
        // on the `FeatureInteractionSet` variant; the shape of the statement is
        // the part that belongs here.
        //
        // `.chain()` over the whole list, deliberately — `(A, B).before(C)`
        // would order both A and B before C and say nothing about A vs B, which
        // is exactly the gap that let ten systems look ordered while three of the
        // eleven pairwise contracts were unstated. A chain is a total order.
        //
        // the `ApplyDeferred` boundaries survive. The old per-system chain inserted a sync
        // point between every pair; Bevy inserts sync points on dependency edges after sets are
        // flattened to their members, so the set-level chain reproduces them at every phase
        // boundary.
        app.configure_sets(
            sim,
            (
                FeatureInteractionSet::NarrativeIntake,
                FeatureInteractionSet::Actuate,
                FeatureInteractionSet::Continuity,
                FeatureInteractionSet::CutBarkCast,
                FeatureInteractionSet::HoldProjection,
                FeatureInteractionSet::WorldObjects,
                FeatureInteractionSet::SwitchIndex,
            )
                .chain()
                .in_set(ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::FeatureInteraction),
        );

        app.add_systems(
            sim,
            interact_ecs_actors_and_switches.in_set(FeatureInteractionSet::Actuate),
        );
        // What each driven body's Interact press is for (interaction I1):
        // selected here, with the gameplay that executes it, from the
        // domains' own availability, once this tick's input has settled which
        // body each seat drives. The prompt draws it, and the contextual
        // consumers act on it: the mount boards or leaves what is selected
        // (`MountsCommandeered`), and the portal's colour toggle (in
        // `PlayerSimulation`) yields to any selection.
        app.init_resource::<ambition_platformer2d_interaction::InteractSelection>()
            .init_resource::<ambition_mount::MountPresses>()
            .add_systems(
                sim,
                (
                    ambition_platformer2d_actor::body::select_interactions
                        .in_set(ambition_platformer2d_interaction::InteractSelectionSet)
                        .in_set(ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::PlayerInput)
                        .after(ambition_characters::control::PrimarySlotInputCommit),
                    ambition_platformer2d_actor::body::project_mount_presses
                        .after(ambition_platformer2d_interaction::InteractSelectionSet)
                        .before(ambition_mount::MountsCommandeered),
                    // What a press does to a chest, for the selection, which
                    // names no chest type.
                    ambition_world_items::containers::offer_chests
                        .run_if(bevy::prelude::any_with_component::<ambition_world_items::containers::ChestFeature>)
                        .in_set(ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::PlayerInput)
                        .after(ambition_characters::control::PrimarySlotInputCommit)
                        .before(ambition_platformer2d_interaction::InteractSelectionSet),
                ),
            );
        // A script's walk to a mark, on the blanked frame: a held body is
        // walked by the script and not by the stick. In the gate, so every
        // consumer of finished control reads the walk.
        app.add_systems(
            sim,
            ambition_platformer2d_actor::control::drive_commanded_moves
                .run_if(bevy::prelude::any_with_component::<ambition_characters::control::CommandedMove>)
                .after(ambition_platformer2d_actor::control::blank_scripted_control_frames)
                .in_set(ambition_platformer2d_shared_tangle::schedule::PlayerInputSet::ControlGate),
        );
        // A script's drive (a held velocity), on the same blanked frame, after
        // the walk: a body with both is driven.
        app.add_systems(
            sim,
            ambition_platformer2d_actor::control::drive_commanded_velocities
                .run_if(bevy::prelude::any_with_component::<ambition_characters::control::CommandedVelocity>)
                .after(ambition_platformer2d_actor::control::drive_commanded_moves)
                .in_set(ambition_platformer2d_shared_tangle::schedule::PlayerInputSet::ControlGate),
        );
        // A traveler on a ladder: after the walk and the drive, because the
        // ladder is the last word on where it goes.
        app.add_systems(
            sim,
            ambition_platformer2d_actor::body::ladder::climb_ladders
                .after(ambition_platformer2d_actor::control::drive_commanded_velocities)
                .in_set(ambition_platformer2d_shared_tangle::schedule::PlayerInputSet::ControlGate),
        );
        // The cast half of the conversation break. It sits in a set the
        // conversation ordering vocabulary declares and this domain fills —
        // the temporal twin of the `ConversationCutBark` message port.
        #[cfg(feature = "dialogue")]
        app.add_systems(
            sim,
            ambition_platformer2d_actor::body::speak_conversation_cut_barks
                .run_if(ambition_platformer2d_core::a_message_waits::<ambition_conversation::ConversationCutBark,
                    >,
                )
                .in_set(FeatureInteractionSet::CutBarkCast),
        );
        // The breakables domain's systems run between the chests and the
        // returns, in `BreakSlot`; its plugin places them (`BreakablesPlugin`).
        app.add_systems(
            sim,
            open_ecs_chests
                .in_set(FeatureInteractionSet::WorldObjects)
                .before(ambition_platformer2d_shared_tangle::schedule::BreakSlot),
        );
        app.add_systems(
            sim,
            (
                // Q152: a collected pickup comes back when its regrowth is due.
                ambition_platformer2d_items::regrowth::regrow_pickups,
                // A prop takes what a hand let go into it, before its
                // placement is asked if a new one is due.
                ambition_platformer2d_items::wells::wells_take_items
                    .run_if(|wells: Res<ambition_items::wells::ItemWellRegistry>| !wells.is_empty()),
                // A palm grows its coconut again once it is taken.
                ambition_platformer2d_items::regrowth::regrow_ground_items,
                // Q154: a collected pickup authored `Never` is gone for good.
                ambition_platformer2d_items::pickups::record_consumed_pickups,
                update_ecs_falling_chests.run_if(any_with_component::<ambition_world_items::containers::FallingChest>),
            )
                .chain()
                .in_set(FeatureInteractionSet::WorldObjects)
                .after(open_ecs_chests)
                .after(ambition_platformer2d_shared_tangle::schedule::BreakSlot),
        );
        // The return records the mirrors above write, kept true across a
        // replay, a restore, a rewind and a room's retirement.
        if !app.is_plugin_added::<ambition_world_returns::WorldReturnsPlugin>() {
            app.add_plugins(ambition_world_returns::WorldReturnsPlugin);
        }
        // A room is built without the occurrences still gone (OW5): at a
        // restore, as the plugin's two consequences will leave the schedule.
        ambition_platformer2d_construction::register_commit_fact_source(
            app,
            "session_root.world_time_schedule",
            |world, moment, facts| {
                use ambition_platformer2d_construction::CommitMoment;
                facts.set_scheduled_returns(match moment {
                    CommitMoment::Now => ambition_world_returns::remaining_scheduled_returns(world),
                    CommitMoment::AfterRetiring(retiring) => {
                        ambition_world_returns::remaining_after_retiring(world, retiring)
                    }
                    CommitMoment::AfterAFreshRun => Default::default(),
                    CommitMoment::AfterTheRestore(replay) => {
                        ambition_world_returns::remaining_after_restore(world, replay)
                    }
                });
            },
        );
        // The consumed occurrences' owners, for a checkpoint restore at its
        // publication.
        app.add_systems(
            ambition_combat::events::RestoreConsequences,
            ambition_platformer2d_items::pickups::disown_consumed_pickups_on_restore
                .in_set(ambition_combat::events::RestoreConsequenceSet::ReplayContent),
        );
        // Q151: who owns each one-time pickup consumed since the checkpoint.
        // The restore's acceptance pins the owned rows into the ledger it
        // restores, and its admission takes the dying participant out.
        app.init_resource::<ambition_platformer2d_items::pickups::ConsumedSinceCheckpoint>();
        // The domain below rewinds this record in every game, so it is there
        // also in a game that leaves the costumes out.
        app.init_resource::<ambition_platformer2d_items::costumes::ParticipantCostumes>();
        // The next session's file is its baseline.
        ambition_platformer2d_shared_tangle::lifecycle::declare_session::<ambition_platformer2d_items::PickupsDomain>(app);
        // The save flags and switches rooms that rewind alone wrote, held
        // until their tick is confirmed (CW3): a rewound room drops those it
        // held after the tick it was saved at, and a replay reads the save
        // as of each replayed tick.
        ambition_platformer2d_shared_tangle::lifecycle::register_room_write_log::<ambition_platformer2d_shared_tangle::lifecycle::HeldSaveWrites>(app);
        ambition_platformer2d_shared_tangle::lifecycle::register_room_write_retractor(
            app,
            "resource.held_save_writes",
            crate::effect_bus::retract_held_save_writes,
        );
        ambition_platformer2d_shared_tangle::lifecycle::register_room_replay_view(
            app,
            "resource.held_save_writes",
            crate::effect_bus::present_save_for_replay,
        );
        // After the tick's gameplay, so a settled flag is read from the next
        // tick; never inside a room replay, which settles nothing.
        app.add_systems(
            sim,
            crate::effect_bus::settle_held_room_writes
                .run_if(bevy::prelude::not(bevy::prelude::resource_exists::<ambition_platformer2d_shared_tangle::lifecycle::RoomReplay>))
                .run_if(crate::effect_bus::room_writes_wait)
                .after(ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::ResetProcessing)
                .in_set(ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::FeatureViewSync),
        );
        // The quest events acts in rooms queued (a pickup's `ItemCollected`),
        // held like their flags where rooms rewind alone (CW3).
        ambition_platformer2d_shared_tangle::lifecycle::register_room_write_log::<crate::effect_bus::HeldQuestEvents>(app);
        ambition_platformer2d_shared_tangle::lifecycle::register_room_write_retractor(
            app,
            "resource.held_quest_events",
            crate::effect_bus::retract_held_quest_events,
        );
        // What a world object's consumption took from or added to the bag:
        // a rewound room puts back what it took after the tick it was saved
        // at, and takes out what it added (ISL-2d). Cell grants and uses and
        // merchant deals from a room that rewinds alone are proposals the
        // committed bag decides once their tick is confirmed (CW2, CW3); a
        // rewound room drops its own.
        app.init_resource::<ambition_platformer2d_items::committed_bag::HeldBagOperations>();
        ambition_platformer2d_shared_tangle::lifecycle::register_room_write_retractor(
            app,
            "resource.held_bag_operations",
            ambition_platformer2d_items::committed_bag::retract_room,
        );
        app.add_message::<ambition_platformer2d_shared_tangle::lifecycle::SessionScopeActivated>();
        app.add_systems(
            bevy::prelude::Update,
            ambition_platformer2d_items::committed_bag::forget
                .in_set(ambition_platformer2d_shared_tangle::lifecycle::SessionScopeSet::Activate)
                .run_if(bevy::prelude::on_message::<ambition_platformer2d_shared_tangle::lifecycle::SessionScopeActivated>),
        );
        // The day clock's jumps, so a rewind of one room keeps another's.
        ambition_platformer2d_shared_tangle::lifecycle::register_room_write_log::<crate::world_facts::ClockJumpsInRooms>(app);
        ambition_platformer2d_shared_tangle::lifecycle::register_room_write_retractor(
            app,
            "resource.clock_jumps_in_rooms",
            crate::world_facts::ClockJumpsInRooms::retract_room,
        );
        ambition_platformer2d_shared_tangle::lifecycle::register_room_replay_view(
            app,
            "resource.clock_jumps_in_rooms",
            crate::world_facts::ClockJumpsInRooms::present_for_replay,
        );
        ambition_platformer2d_shared_tangle::lifecycle::register_room_write_log::<ambition_platformer2d_items::narrative::BagUsesInRooms>(app);
        ambition_platformer2d_shared_tangle::lifecycle::register_room_write_retractor(
            app,
            "resource.bag_uses_in_rooms",
            |world, room, saved_at| {
                // Installed above, with this retractor.
                let mut log = world.resource_mut::<ambition_platformer2d_items::narrative::BagUsesInRooms>();
                let (items, gains) = (log.retract_room_spends(room, saved_at), log.retract_room_gains(room, saved_at));
                if let Some(mut bag) = world.get_resource_mut::<ambition_items::OwnedItems>() {
                    for (item, count) in items {
                        bag.put_back(item, count);
                    }
                    // What a conversation in the room added leaves again.
                    for (item, count) in gains {
                        bag.take(item, count);
                    }
                }
            },
        );
        // A room rewound puts back the terminal rows it wrote after the tick
        // it was saved at, in both stores, and then takes out the mints it
        // made (ISL-2d). In that order, in one retractor: a mint made and
        // ended in the window gets its `Placed` row back first, then leaves.
        ambition_platformer2d_shared_tangle::lifecycle::register_room_write_retractor(
            app,
            "resource.authored_occurrences",
            |world, room, saved_at| {
                world.resource_scope(|world, mut since: Mut<ambition_platformer2d_items::pickups::ConsumedSinceCheckpoint>| {
                    let occurrences =
                        world.get_resource_mut::<ambition_platformer2d_shared_tangle::lifecycle::AuthoredOccurrences>();
                    since.retract_room(occurrences.map(Mut::into_inner), room, saved_at);
                });
                if let Some(mut occurrences) =
                    world.get_resource_mut::<ambition_platformer2d_shared_tangle::lifecycle::AuthoredOccurrences>()
                {
                    occurrences.retract_room_mints(room, saved_at);
                }
            },
        );
        app
            .add_systems(
                sim,
                ambition_platformer2d_items::pickups::forget_consumed_pickups_at_checkpoint
                    .in_set(ambition_platformer2d_shared_tangle::lifecycle::CheckpointCapture)
                    .run_if(ambition_platformer2d_core::a_message_waits::<ambition_platformer2d_shared_tangle::lifecycle::CheckpointCommitted,
                    >,
                ),
            )
            // An occurrence lying in a live room that ended there, read after
            // the placement producers wrote this tick's rows and before the
            // custody leg retracts an `InCustody` row.
            .add_systems(
                sim,
                ambition_platformer2d_items::pickups::record_ended_occurrences
                    .in_set(ambition_platformer2d_shared_tangle::schedule::GameplayGated)
                    .in_set(ambition_platformer2d_shared_tangle::schedule::HeldItemStep::Residency)
                    .after(ambition_platformer2d_shared_tangle::schedule::ResidencyStep::Record)
                    .before(ambition_platformer2d_shared_tangle::schedule::ResidencyStep::Project),
            )
            .add_systems(
                sim,
                ambition_platformer2d_items::pickups::disown_consumed_pickups_on_restore
                    .run_if(ambition_combat::events::a_replay_is_admitted)
                    .in_set(ambition_platformer2d_shared_tangle::lifecycle::ContentRoomReplayResetSet,
                    ),
            );
        // ⭐ The encounter switch index registers itself from
        // `ambition_encounter_features` now (2026-09-03). `FeatureInteractionSet`
        // is `shared_tangle` vocabulary, so the owning crate can name its own
        // slot without this crate naming the owning crate.
    }
}


/// Schedules `WorldPrep`: LDtk hot-reload, feature-world overlay rebuild,
/// and per-frame hazard/actor/boss ticks before player simulation reads them.
/// Register the DAMAGE-facing publication of every body's damageable volumes.
///
/// Extracted from `WorldPrepSchedulePlugin` so the ordering is expressed exactly once, and so a
/// test can assert the production wiring instead of asserting a copy of it.
///
/// This is the SECOND invocation of `refresh_body_damageable_volumes`; the first
/// runs in `WorldPrep` before the collision overlay and loose item contacts.
pub fn register_damage_facing_volume_publication(app: &mut bevy::prelude::App) {
    use ambition_platformer2d_shared_tangle::schedule::SimScheduleExt;
    let sim = app.sim_schedule();
    // ⛔⛔ **BOSSES JOIN THE BARRIER, AND UNTIL A2a THEY DID NOT.** A boss
    // published its volumes exactly once, in `WorldPrep`, chained BEFORE
    // the boss brain / `project_boss_attack_state_from_move` /
    // `drive_boss_animators` — so the published value described the PREVIOUS
    // frame's attack state and animation frame, and every damage-side consumer
    // recomputed the geometry itself rather than read a stale publication.
    // Three recomputations of one fact, and the publisher's authored-hurtbox
    // override reached none of them.
    //
    // ⭐ THIS IS THE SAME WINDOW THOSE CONSUMERS WERE HAND-ROLLING: after
    // `Playback`, where `BossAttackState`'s active fields and
    // `BossAnimationFrameSample` are settled, and before `Resolve`, which reads
    // them. Publishing here is what lets the consumers stop asking.
    // A domain that states an input of this sample (the boss domain states a
    // boss's hurt parts) orders before `DamageFacingVolumesPublished`.
    app.add_systems(
        sim,
        refresh_body_damageable_volumes
            .in_set(ambition_combat::components::DamageFacingVolumesPublished)
            .in_set(ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::Combat,
            )
            // Victim geometry is published between the move clock and the damage pass: AFTER
            // `Playback`, because a move's first active frame must not publish the previous frame's
            // volumes, and BEFORE `Resolve`, because that is what reads them.
            .after(ambition_platformer2d_shared_tangle::schedule::CombatSet::Playback)
            .before(ambition_platformer2d_shared_tangle::schedule::CombatSet::Resolve)
            // ⛔ ~~The one intra-crate edge that is genuinely between two
            // systems~~ — IT IS A PHASE NOW. The dependency is unchanged and
            // real (the character runtime resolves the silhouette this reads);
            // what changed is that `ambition_combat` publishes
            // `BodyHurtboxesResolved` and the runtime installs the resolver into
            // it, so this states a MEMBERSHIP rather than reaching into another
            // crate's private system list for a name.
            .after(ambition_combat::hurtbox_resolution::BodyHurtboxesResolved),
    );
    // Each guard where its art draws it this tick (`ambition_combat::guard`),
    // in the same window as the body volumes and for the same reason: after
    // the move and pose clocks, before the sweep that asks the guards first.
    app.add_systems(
        sim,
        (ambition_combat::guard::tick_guard_states, ambition_combat::guard::publish_guard_volumes,
        )
            .chain()
            .in_set(ambition_combat::components::DamageFacingVolumesPublished)
            .in_set(ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::Combat,
            )
            .after(ambition_platformer2d_shared_tangle::schedule::CombatSet::Playback)
            .before(ambition_platformer2d_shared_tangle::schedule::CombatSet::Resolve)
            .after(ambition_combat::hurtbox_resolution::BodyHurtboxesResolved),
    );
}
/// Compose world facts, body execution, and match outcomes in their simulation phases.
pub struct WorldPrepSchedulePlugin;
impl Plugin for WorldPrepSchedulePlugin {
    fn build(&self, app: &mut App) {
        let sim = app.sim_schedule();
        app.add_plugins(ambition_platformer2d_actor::body::BodySimulationPlugin);
        app.add_plugins(ambition_npc_lives::NpcLivesPlugin);
        // The authored difficulty rung over each fighter brain, in the same
        // decision preparation set.
        app.add_plugins(ambition_combat::brain::fighter::ladder::FighterLadderPlugin);
        ambition_platformer2d_world::platforms::install_moving_platform_simulation(app, sim);
        // A rail section's state limits its trains before they advance (SM17).
        app.add_systems(
            sim,
            crate::trains::keep_timetables
                .before(crate::trains::hold_rail_sections)
                .before(ambition_platformer2d_world::platforms::MovingPlatformStep)
                .in_set(ambition_platformer2d_shared_tangle::schedule::WorldPrepSet::BeforeIntegrate),
        );
        app.add_systems(
            sim,
            crate::trains::stand_up_at_stops
                .after(crate::trains::hold_rail_sections)
                .before(ambition_platformer2d_world::platforms::MovingPlatformStep)
                .in_set(ambition_platformer2d_shared_tangle::schedule::GameplayGated)
                .in_set(ambition_platformer2d_shared_tangle::schedule::WorldPrepSet::BeforeIntegrate),
        );
        app.add_systems(
            sim,
            crate::trains::start_placed_bodies
                .after(crate::trains::keep_timetables)
                .before(ambition_platformer2d_world::platforms::MovingPlatformStep)
                .in_set(ambition_platformer2d_shared_tangle::schedule::WorldPrepSet::BeforeIntegrate),
        );
        app.add_systems(
            sim,
            crate::trains::voices_follow_their_platforms
                .after(crate::trains::stand_up_at_stops)
                .after(crate::trains::start_placed_bodies)
                .before(ambition_platformer2d_world::platforms::MovingPlatformStep)
                .in_set(ambition_platformer2d_shared_tangle::schedule::WorldPrepSet::BeforeIntegrate),
        );
        app.add_systems(
            sim,
            crate::room_schedule::carry_crossing_bodies
                .after(ambition_platformer2d_world::platforms::MovingPlatformStep)
                .in_set(ambition_platformer2d_shared_tangle::schedule::GameplayGated)
                .in_set(ambition_platformer2d_shared_tangle::schedule::WorldPrepSet::BeforeIntegrate),
        );
        app.add_systems(
            sim,
            crate::trains::hold_rail_sections
                .before(ambition_platformer2d_world::platforms::MovingPlatformStep)
                .in_set(ambition_platformer2d_shared_tangle::schedule::WorldPrepSet::BeforeIntegrate),
        );
        // What F1 and headless inspection read of the walls (GOBS-1).
        ambition_platformer2d_world::geometry_observers::install(app);
        app.add_systems(
            sim,
            crate::fall_rescue::rescue_falling_bodies
                .after(ambition_mount::MountsSteeredByRiders)
                .before(ambition_platformer2d_world::platforms::MovingPlatformStep)
                .in_set(ambition_platformer2d_shared_tangle::schedule::WorldPrepSet::BeforeIntegrate),
        );
        // AE6: the rules a MATCH plays under, resolved from its declaration
        // folded over those baselines — so a stage never writes them. In
        // WorldPrep because every reader is later (PlayerSimulation/Combat),
        // and a resolution landing after them would hand the hit kernel last
        // tick's rules on the one tick they differ.
        app.init_resource::<ambition_combat::rules::ResolvedCombatTuning>();
        app.add_systems(
            sim,
            crate::combat_rules::project_combat_rules
                .in_set(ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::WorldPrep),
        );
        // S4: spend a stock per KO. `CombatSet:Settle` is the phase for "everything that reads
        // this tick's damage outcome rather than producing it", which is exactly what this is —
        // the KO was decided in Resolve, and spending is bookkeeping over it.
        app.init_resource::<ambition_match::StocksMatchSettled>();
        app.init_resource::<ambition_match::SuddenDeathEntered>();
        app.init_resource::<ambition_match::MatchTally>();
        app.add_message::<ambition_damage::BodyHitResolved>();
        app.add_message::<ambition_combat::capture::CaptureDamaged>();
        app.add_message::<ambition_combat::stocks::FighterStockSpent>();
        // Both are stamped with a match whose peer projection is the
        // session-relative ordinal, so a stale stamp would read as the next
        // session's first match: see `match_lifecycle::reset_match_with_each_session`.
        ambition_platformer2d_shared_tangle::lifecycle::declare_session::<ambition_match::MatchDomain>(app);
        app.add_message::<crate::stocks_match::SuddenDeathBegan>();
        // the same rule as `BodyHitResolved` below, applied to the clock.
        // `state_the_matchs_pace` writes a `ClockScaleRequest` and this plugin
        // is what schedules it, so this plugin registers it — a fixture that
        // composes the ruleset without the runtime's time-control assembly
        // would otherwise die on the first tick of a match. `add_message` is
        // idempotent, so the composition that already registers it is
        // unaffected (`transform_beat` does exactly this for the same reason).
        app.add_message::<ambition_time::time_control::ClockScaleRequest>();
        // AN INSTRUMENT REGISTERS WHAT IT READS.
        //
        // found by running `ladder_probe --features causal`, which panicked on the first tick
        // with "Message not initialized". The inspector could not be enabled for the game it
        // was built to inspect.
        //
        // this is the READER half of the rule already learned on the writer
        // side: a knockout is acted on by the SIMULATION and must fail loud, but
        // an INSTRUMENT must degrade. `add_message` is idempotent, so a
        // composition that already registers these is unaffected and one that
        // does not gets an empty stream instead of a panic — the honest reading
        // of "nothing knocked anybody out this tick".
        #[cfg(feature = "causal")]
        {
            app.add_message::<ambition_combat::stocks::BodyKnockedOut>();
            app.add_message::<ambition_combat::stocks::FighterStockSpent>();
            app.add_message::<ambition_combat::stocks::StocksMatchDecided>();
            app.add_message::<ambition_damage::BodyReactionApplied>();
        }
        // `decide_stocks_match` READS this, so a composition that installs the
        // stocks loop must have the channel or the system fails parameter
        // validation before it can run. Idempotent, so the host registering it
        // beside `StocksMatchDecided` costs nothing.
        app.add_message::<ambition_combat::stocks::FighterRespawnDue>();
        // A returning fighter's protection. The engine owns its clock and its
        // retraction, so a ruleset that grants it cannot forget either. Both
        // are inert on a body without `RespawnGrace`.
        app.add_systems(
            sim,
            ambition_combat::stocks::tick_respawn_grace
                .run_if(any_with_component::<ambition_combat::stocks::RespawnGrace>)
                .in_set(ambition_platformer2d_shared_tangle::capability::CapabilitySet(ambition_platformer2d_shared_tangle::capability::Capability::MatchStocks,
                    ),
                )
                .in_set(ambition_combat::stocks::RespawnGraceTicked)
                .after(ambition_combat::stocks::FighterRespawnsDue)
                .in_set(ambition_platformer2d_shared_tangle::schedule::CombatSet::Settle),
        );
        app.add_observer(ambition_combat::stocks::retract_respawn_grace_on_removal);
        app.add_systems(
            sim,
            (
                // The stock systems sleep where a game has no stocks match
                // (`Capability::MatchStocks`). The causal observers below
                // record every hit, and stay awake.
                ambition_combat::stocks::spend_fighter_stocks
                    .run_if(ambition_platformer2d_core::a_message_waits::<ambition_combat::stocks::BodyKnockedOut>)
                    .in_set(ambition_platformer2d_shared_tangle::capability::CapabilitySet(ambition_platformer2d_shared_tangle::capability::Capability::MatchStocks))
                    .in_set(ambition_combat::stocks::FighterStocksSpent),
                // Before the decision: after it, a ruleset may despawn the
                // fighter that fell, and its seat with it.
                crate::stocks_match::tally_the_match
                    .run_if(resource_exists::<ambition_match::ActiveMatch>)
                    .in_set(ambition_platformer2d_shared_tangle::capability::CapabilitySet(ambition_platformer2d_shared_tangle::capability::Capability::MatchStocks))
                    .before(ambition_combat::stocks::MatchOutcomeDecided),
                // D192: the return is decided AFTER the spend and BEFORE any
                // ruleset places a body. An interval of zero still resolves on
                // this tick, so a mode that authored no beat is unchanged.
                //
                // D201: this no longer TICKS anything — the window it reads is
                // advanced by `tick_death_interlude`, which every death in the
                // process already shares. What is ordered here is the
                // CONSEQUENCE, and it still has to sit between the spend that
                // opens the window and the ruleset that places the body.
                ambition_combat::stocks::respawn_when_the_interlude_closes
                    .run_if(bevy::prelude::any_with_component::<ambition_combat::stocks::PendingRespawn>)
                    .in_set(ambition_platformer2d_shared_tangle::capability::CapabilitySet(ambition_platformer2d_shared_tangle::capability::Capability::MatchStocks))
                    .in_set(ambition_combat::stocks::FighterRespawnsDue)
                    .after(ambition_combat::stocks::FighterStocksSpent),
                crate::stocks_match::decide_stocks_match
                    .in_set(ambition_platformer2d_shared_tangle::capability::CapabilitySet(ambition_platformer2d_shared_tangle::capability::Capability::MatchStocks))
                    .in_set(ambition_combat::stocks::MatchOutcomeDecided),
                // Reading the latch on the frame BEFORE the one that sets it would let the
                // winner play on for one tick, which is the window a final KO happens in.
                crate::stocks_match::state_the_matchs_pace.run_if(resource_exists::<ambition_match::ActiveMatch>).in_set(ambition_platformer2d_shared_tangle::capability::CapabilitySet(ambition_platformer2d_shared_tangle::capability::Capability::MatchStocks)),
                // The causal OBSERVER, last in the chain so it reads this tick's
                // decision rather than the previous one. It holds no authority
                // over any of the above — it reads their messages — which is why
                // it can sit inside the ruleset's own chain safely.
                #[cfg(feature = "causal")]
                ambition_combat::causal::record_stock_lifecycle,
                // The damage observers are the runtime's (`causal::record_hit_*`),
                // installed in `CombatSet::Settle` after this chain.
            )
                .chain()
                .in_set(ambition_platformer2d_shared_tangle::schedule::CombatSet::Settle),
        );
        // Accumulating sim-time for brain perception (reaction latency).
        app.add_plugins(ambition_platformer2d_shared_tangle::lifecycle::SessionElapsedPlugin);
        // ⭐ THE WORLD-SOURCE HOT-RELOAD WATCHER MOVED OUT, resource and system
        // together, to `ambition_dev_tools::DevToolsSimPlugin` — the crate that
        // owns it. A simulation package registering a developer facility is the
        // dependency-direction defect this campaign is about; the reasons the
        // watcher runs in `Update` rather than the sim moved with it.
        app.add_systems(
            sim,
            (
                // A domain that states an input of this sample (a boss's hurt
                // parts) orders before `WorldPrepVolumesPublished`.
                refresh_body_damageable_volumes
                    .in_set(ambition_combat::components::WorldPrepVolumesPublished),
                // A breakable's volumes publish between these two, from the
                // breakables domain's plugin.
                rebuild_feature_ecs_world_overlay
                    .in_set(ambition_platformer2d_shared_tangle::schedule::FeatureWorldOverlaySet),
                advance_hazards
                    .run_if(any_with_component::<ambition_combat::hazard_runtime::HazardFeature>)
                    .in_set(ambition_combat::hazards::HazardTickSet),
                // Actor targeting/decision, movement, read-model projection, and contact
                // damage are registered below on their owning phase sets.
                // Ambient NPC chatter (parrot squawks, etc.) on its own timer.
                tick_npc_idle_barks.in_set(body::BodyStep::IdleBarks),
            )
                .chain()
                .in_set(ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::WorldPrep),
        );
        // A domain's overlay geometry (a breakable's block) goes in where the
        // overlay's own pass made it: after the clear, before the hazards read
        // the world.
        app.configure_sets(
            sim,
            ambition_platformer2d_shared_tangle::schedule::OverlaySlot
                .in_set(ambition_platformer2d_shared_tangle::schedule::FeatureWorldOverlaySet)
                .in_set(ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::WorldPrep)
                .after(rebuild_feature_ecs_world_overlay)
                .before(advance_hazards),
        );
        // The boss domain's tick and animator install themselves
        // (`ambition_boss_encounter::BossEncounterSimulationPlugin`).
        // ── The SECOND publication of every body's damageable volumes ──
        //
        // Same function, same rule, later phase. The `WorldPrep` copy above feeds the pogo
        // derivation and the feature-world collision overlay, which are rebuilt in that set;
        // this copy exists because DAMAGE resolves in `Combat`, and a body's `CenteredAabb` is
        // written by its own integrator — an actor's in `WorldPrep`, the PLAYER's in
        // `PlayerSimulation`.
        //
        // `in_set(CoreSimulation)` keeps it inside `GameplaySimulationRoot`, so the
        // session gate covers it like everything else.
        register_damage_facing_volume_publication(app);
        // Hazard contacts read the settled path (`BodyPathSet`), against where
        // the hazard moved to this tick.
        app.add_systems(
            sim,
            apply_hazard_contacts
                .run_if(any_with_component::<ambition_combat::hazard_runtime::HazardFeature>)
                .in_set(ambition_platformer2d_shared_tangle::schedule::BodyPathSet::Contacts)
                .after(ambition_combat::hazards::HazardTickSet),
        );
    }
}

#[cfg(test)]
mod actor_decision_phase_tests {
    use super::*;
    use bevy::ecs::schedule::graph::Direction;
    use bevy::ecs::schedule::{NodeId, ScheduleGraph, Schedules, SystemKey, SystemSetKey};

    const DECISION_PHASES: [ActorDecisionSet; 5] = [
        ActorDecisionSet::Targeting,
        ActorDecisionSet::Prepare,
        ActorDecisionSet::Observe,
        ActorDecisionSet::Decide,
        ActorDecisionSet::Publish,
    ];

    const DECISION_MEMBERSHIP: [(&str, ActorDecisionSet); 13] = [
        ("dissolve_settled_grudges", ActorDecisionSet::Targeting),
        ("select_actor_targets", ActorDecisionSet::Targeting),
        ("assess_dormancy", ActorDecisionSet::Prepare),
        ("project_authored_fighter_ladder", ActorDecisionSet::Prepare),
        ("collect_perception_peers", ActorDecisionSet::Observe),
        ("collect_perception_projectiles", ActorDecisionSet::Observe),
        ("observe_actor_decision_inputs", ActorDecisionSet::Observe),
        ("snapshot_body_contact", ActorDecisionSet::Observe),
        ("observe_elbow_room", ActorDecisionSet::Observe),
        ("advise_navigation", ActorDecisionSet::Observe),
        ("tick_actor_brains", ActorDecisionSet::Decide),
        ("publish_actor_decision_frames", ActorDecisionSet::Publish),
        ("play_beat_cues", ActorDecisionSet::Publish),
    ];

    const MOVEMENT_MEMBERSHIP: [(
        &str,
        ambition_platformer2d_shared_tangle::schedule::WorldPrepSet,
    ); 7] = [
        (
            "tick_capture_holds",
            ambition_platformer2d_shared_tangle::schedule::WorldPrepSet::BeforeIntegrate,
        ),
        (
            "steer_mount_from_rider",
            ambition_platformer2d_shared_tangle::schedule::WorldPrepSet::BeforeIntegrate,
        ),
        (
            "rescue_falling_bodies",
            ambition_platformer2d_shared_tangle::schedule::WorldPrepSet::BeforeIntegrate,
        ),
        (
            "advance_moving_platforms",
            ambition_platformer2d_shared_tangle::schedule::WorldPrepSet::BeforeIntegrate,
        ),
        (
            "integrate_sim_bodies",
            ambition_platformer2d_shared_tangle::schedule::WorldPrepSet::Integrate,
        ),
        (
            "maintain_existing_capture_pose",
            ambition_platformer2d_shared_tangle::schedule::WorldPrepSet::AfterIntegrate,
        ),
        (
            "apply_actor_contact_damage",
            ambition_platformer2d_shared_tangle::schedule::WorldPrepSet::ContactDamage,
        ),
    ];

    fn composed_app() -> App {
        let mut app = App::new();
        crate::schedule::configure_platformer2d_simulation_phases(&mut app);
        app.add_plugins(WorldPrepSchedulePlugin);
        // The player schedule installs the causal observers.
        #[cfg(feature = "causal")]
        app.add_plugins(crate::player_schedule::PlayerSchedulePlugin);
        app
    }

    /// The composed schedule with the boss domain, which installs its own
    /// systems into the runtime's sets.
    fn composed_app_with_bosses() -> App {
        let mut app = composed_app();
        app.add_plugins(ambition_boss_encounter::BossEncounterSimulationPlugin);
        app
    }

    fn system_key(graph: &ScheduleGraph, leaf: &str) -> SystemKey {
        let mut found = None;
        for (key, system, _) in graph.systems.iter() {
            let name = format!("{}", system.name());
            if name.rsplit("::").next() == Some(leaf) {
                assert!(
                    found.is_none(),
                    "{leaf} resolved to more than one sim system; phase membership is ambiguous"
                );
                found = Some(key);
            }
        }
        found.unwrap_or_else(|| panic!("{leaf} must be scheduled by WorldPrepSchedulePlugin"))
    }

    fn assert_membership<S>(graph: &ScheduleGraph, leaf: &str, set: S)
    where
        S: SystemSet + Copy + std::fmt::Debug,
    {
        let system_key = system_key(graph, leaf);
        let set_key = graph
            .system_sets
            .get_key(set.intern())
            .unwrap_or_else(|| panic!("{set:?} must be a registered SystemSet"));
        assert!(
            phase_ancestors(graph, system_key).contains(&set_key),
            "{leaf} must run in {set:?}, and no chain of set memberships puts it there"
        );
    }

    /// Every set that contains `system`, directly or through other sets.
    ///
    /// ⛔⛔ THIS USED TO BE A SINGLE `contains_edge`, AND THE DIFFERENCE IS THE
    /// WHOLE CAPABILITY-PLUGIN PATTERN. When `ambition_mount` grew its own
    /// `install_mount_pose_systems`, `steer_mount_from_rider` stopped being a
    /// direct member of `BeforeIntegrate` and became a member of
    /// `MountsSteeredByRiders`, which this layer places IN `BeforeIntegrate`. It
    /// runs in exactly the same phase; only the number of hops changed. A
    /// one-edge check reads that as the system having left the phase.
    ///
    /// ⇒ The question worth guarding is "does this run in that phase", and
    /// membership is transitive. ⚠ What is NOT relaxed: a system in no phase at
    /// all still fails, and so does one whose set is placed in a DIFFERENT phase
    /// — see `a_system_outside_the_phase_is_still_caught`.
    fn phase_ancestors(graph: &ScheduleGraph, system: SystemKey) -> Vec<SystemSetKey> {
        let hierarchy = graph.hierarchy().graph();
        let mut seen: Vec<SystemSetKey> = Vec::new();
        let mut frontier = vec![NodeId::System(system)];
        while let Some(node) = frontier.pop() {
            for parent in hierarchy.neighbors_directed(node, Direction::Incoming) {
                if let NodeId::Set(key) = parent {
                    if !seen.contains(&key) {
                        seen.push(key);
                        frontier.push(parent);
                    }
                }
            }
        }
        seen
    }

    /// ⭐⭐ THE POISON FOR THE RELAXATION ABOVE, and it is the reason the
    /// relaxation is allowed to exist.
    ///
    /// `assert_membership` was widened from ONE hierarchy edge to any chain of
    /// them, so that a capability installing its own systems into its own
    /// published set still counts as running in the phase this layer places that
    /// set in. ⛔ A widened check is the classic way a guard dies quietly: the
    /// obvious over-widening — "walk far enough and everything is inside
    /// everything" — would make it pass for any system in the schedule at all.
    ///
    /// ⇒ So this pins the two failures that must survive: a system that belongs
    /// to NO set anywhere, and a system whose set sits in a DIFFERENT phase. If
    /// either of these ever passes, the transitive walk has stopped
    /// discriminating and every assertion above it is decoration.
    #[test]
    fn a_system_outside_the_phase_is_still_caught() {
        use ambition_platformer2d_shared_tangle::schedule::WorldPrepSet;
        use bevy::prelude::IntoScheduleConfigs as _;

        #[derive(bevy::prelude::SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
        struct SomeOtherSet;

        fn orphan_system() {}
        fn wrongly_placed_system() {}

        let mut app = composed_app();
        let sim = app.sim_schedule();
        app.add_systems(sim, orphan_system);
        app.add_systems(sim, wrongly_placed_system.in_set(SomeOtherSet));
        app.configure_sets(sim, SomeOtherSet.in_set(WorldPrepSet::ContactDamage));

        let schedules = app.world().resource::<Schedules>();
        let schedule = schedules.get(sim).expect("sim schedule must exist");
        let graph = schedule.graph();

        let before_integrate = graph
            .system_sets
            .get_key(WorldPrepSet::BeforeIntegrate.intern())
            .expect("the phase is registered");

        // ⚠ NOT "has no ancestors at all" — the first draft of this asserted that
        // and failed, correctly. Bevy gives EVERY system its own automatic
        // `SystemTypeSet`, so a system in no authored set still reports one
        // ancestor. ⇒ The claim worth making is about AUTHORED PHASES, which is
        // also the only thing `assert_membership` is ever asked about.
        let orphan = system_key(graph, "orphan_system");
        assert!(
            !phase_ancestors(graph, orphan).contains(&before_integrate),
            "a system in no authored set is being reported as a member of a phase, \
             so the walk is inventing membership"
        );

        let misplaced = system_key(graph, "wrongly_placed_system");
        let ancestors = phase_ancestors(graph, misplaced);
        assert!(
            !ancestors.contains(&before_integrate),
            "a system placed in ContactDamage is being reported as a member of \
             BeforeIntegrate, so the transitive walk no longer discriminates \
             between phases"
        );
        let contact_damage = graph
            .system_sets
            .get_key(WorldPrepSet::ContactDamage.intern())
            .expect("the phase is registered");
        assert!(
            ancestors.contains(&contact_damage),
            "and the positive half: a two-hop membership must still be FOUND, or \
             the walk has been narrowed back to one edge"
        );
    }

    #[test]
    fn actor_decision_authority_phases_are_explicitly_ordered() {
        let mut app = composed_app();
        let sim = app.sim_schedule();
        let schedules = app.world().resource::<Schedules>();
        let schedule = schedules.get(sim).expect("sim schedule must exist");
        let graph = schedule.graph();

        let world_prep = graph
            .system_sets
            .get_key(ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::WorldPrep.intern())
            .expect("WorldPrep must be registered");
        for phase in DECISION_PHASES {
            let phase_key = graph
                .system_sets
                .get_key(phase.intern())
                .unwrap_or_else(|| panic!("{phase:?} must be registered"));
            assert!(
                graph
                    .hierarchy()
                    .graph()
                    .contains_edge(NodeId::Set(world_prep), NodeId::Set(phase_key)),
                "{phase:?} must remain inside WorldPrep"
            );
        }

        for pair in DECISION_PHASES.windows(2) {
            let before = graph
                .system_sets
                .get_key(pair[0].intern())
                .unwrap_or_else(|| panic!("{:?} must be registered", pair[0]));
            let after = graph
                .system_sets
                .get_key(pair[1].intern())
                .unwrap_or_else(|| panic!("{:?} must be registered", pair[1]));
            assert!(
                graph
                    .dependency()
                    .graph()
                    .contains_edge(NodeId::Set(before), NodeId::Set(after)),
                "actor decision edge {:?} -> {:?} must be explicit",
                pair[0],
                pair[1]
            );
        }

        let publish = graph
            .system_sets
            .get_key(ActorDecisionSet::Publish.intern())
            .expect("Publish must be registered");
        let before_integrate = graph
            .system_sets
            .get_key(
                ambition_platformer2d_shared_tangle::schedule::WorldPrepSet::BeforeIntegrate
                    .intern(),
            )
            .expect("BeforeIntegrate must be registered");
        assert!(
            graph
                .dependency()
                .graph()
                .contains_edge(NodeId::Set(publish), NodeId::Set(before_integrate)),
            "autonomous control publication must finish before movement preconditions begin"
        );
    }

    #[test]
    fn actor_decision_systems_are_members_of_their_authority_phases() {
        let mut app = composed_app();
        let sim = app.sim_schedule();
        let schedules = app.world().resource::<Schedules>();
        let graph = schedules.get(sim).expect("sim schedule must exist").graph();

        for (leaf, phase) in DECISION_MEMBERSHIP {
            assert_membership(graph, leaf, phase);
        }

    }

    /// `drive_boss_animators` is under the GATE and under NO PHASE.
    ///
    /// ⛔⛤ **THE PHASE IS THE DEFECT, NOT THE FIX.** `b9f2ece18` gave this
    /// system `.in_set(WorldPrep)` to buy it the `simulation_authorized` gate.
    /// It also runs `.after(project_boss_attack_state_from_move)`, which is
    /// `.in_set(CombatSet::Playback)` — LATER in the sim schedule than
    /// `WorldPrep`. That orders one system both before and after Playback, and
    /// the fixed loop retries the broken schedule forever: MEASURED ~27 MB/s for
    /// the first minute, ~234 MB/s after, 64,629,160 kB of anonymous RSS in
    /// 316 s, global OOM.
    ///
    /// ⇒ So the guard is TWO-SIDED. The positive half alone would pass with the
    /// phase re-added, because `WorldPrep` is itself inside
    /// `GameplaySimulationRoot`.
    ///
    /// ⚠ **THERE IS DELIBERATELY NO POISON THAT REBUILDS THE CYCLE.** A poison
    /// here would have to construct the runaway to prove the guard sees it, and
    /// that costs whoever runs it their machine. The relaxation this check rests
    /// on — transitive `phase_ancestors` — already has its poison in
    /// `a_system_outside_the_phase_is_still_caught`, which pins that a system in
    /// a DIFFERENT phase still fails. This test inherits that discrimination
    /// rather than re-earning it.
    #[test]
    fn the_boss_animator_takes_the_gate_and_not_a_phase() {
        use ambition_platformer2d_shared_tangle::schedule::{
            GameplaySimulationRoot, Platformer2dSimulationPhase,
        };

        let mut app = composed_app_with_bosses();
        let sim = app.sim_schedule();
        let schedules = app.world().resource::<Schedules>();
        let graph = schedules.get(sim).expect("sim schedule must exist").graph();

        assert_membership(graph, "drive_boss_animators", GameplaySimulationRoot);

        let world_prep = graph
            .system_sets
            .get_key(Platformer2dSimulationPhase::WorldPrep.intern())
            .expect("WorldPrep must be a registered SystemSet");
        let ancestors = phase_ancestors(graph, system_key(graph, "drive_boss_animators"));
        assert!(
            !ancestors.contains(&world_prep),
            "drive_boss_animators acquired WorldPrep ancestry again. It orders \
             .after(project_boss_attack_state_from_move), which is in \
             CombatSet::Playback — LATER than WorldPrep — so this is a dependency \
             cycle, and the fixed loop retries it until the machine dies."
        );
    }

    /// The boss steps sleep where the room's game has no named bosses: they
    /// are in the boss capability's set, whose condition asks the room's game.
    #[test]
    fn the_boss_steps_are_in_the_boss_capability() {
        use ambition_platformer2d_shared_tangle::capability::{Capability, CapabilitySet};

        let mut app = composed_app_with_bosses();
        let sim = app.sim_schedule();
        let schedules = app.world().resource::<Schedules>();
        let graph = schedules.get(sim).expect("sim schedule must exist").graph();
        for leaf in ["update_ecs_bosses", "drive_boss_animators", "trigger_boss_attack_moves",
            "project_boss_attack_state_from_move", "state_boss_pattern_situations", "publish_boss_attack_intents",
        ] {
            assert_membership(graph, leaf, CapabilitySet(Capability::BossEncounters));
        }
    }

    #[test]
    fn actor_movement_systems_are_members_of_named_world_prep_phases() {
        let mut app = composed_app();
        let sim = app.sim_schedule();
        let schedules = app.world().resource::<Schedules>();
        let graph = schedules.get(sim).expect("sim schedule must exist").graph();

        for (leaf, phase) in MOVEMENT_MEMBERSHIP {
            assert_membership(graph, leaf, phase);
        }

        #[cfg(feature = "causal")]
        assert_membership(
            graph,
            "record_movement_operations",
            ambition_platformer2d_shared_tangle::schedule::WorldPrepSet::AfterIntegrate,
        );
    }

    /// CONTACT DAMAGE RUNS AFTER THE POSES IT READS, AND BEFORE THE BARKS THAT
    /// REACT TO IT.
    ///
    /// ⛔ THE SUBJECT IS THE SET, NOT ONE SYSTEM, and deliberately: contact
    /// damage depends on POSES BEING SETTLED, which is a property of the whole
    /// phase — a system-to-system edge names one contributor to it and goes
    /// stale the moment another joins. So it is asserted in the two halves that
    /// compose it: membership, and the ordering between the sets.
    #[test]
    fn contact_damage_runs_after_settled_poses_and_before_the_barks() {
        let mut app = composed_app();
        let sim = app.sim_schedule();
        let schedules = app.world().resource::<Schedules>();
        let graph = schedules.get(sim).expect("sim schedule must exist").graph();

        // Half one: the captive constraint is inside the phase that settles poses.
        assert_membership(
            graph,
            "maintain_existing_capture_pose",
            ambition_platformer2d_shared_tangle::schedule::WorldPrepSet::AfterIntegrate,
        );
        assert_membership(
            graph,
            "apply_actor_contact_damage",
            ambition_platformer2d_shared_tangle::schedule::WorldPrepSet::ContactDamage,
        );

        // Half two: that phase is ordered ahead of contact damage's.
        let set_key = |set: ambition_platformer2d_shared_tangle::schedule::WorldPrepSet| {
            graph
                .system_sets
                .get_key(set.intern())
                .unwrap_or_else(|| panic!("{set:?} must be registered"))
        };
        let settled =
            set_key(ambition_platformer2d_shared_tangle::schedule::WorldPrepSet::AfterIntegrate);
        let contact_set =
            set_key(ambition_platformer2d_shared_tangle::schedule::WorldPrepSet::ContactDamage);
        assert!(
            graph
                .dependency()
                .graph()
                .contains_edge(NodeId::Set(settled), NodeId::Set(contact_set)),
            "contact damage must be ordered after the phase that settles poses"
        );
        //  the zero floor: the reverse edge must NOT exist, or the pair
        // would be ordered both ways and this would measure nothing.
        assert!(
            !graph
                .dependency()
                .graph()
                .contains_edge(NodeId::Set(contact_set), NodeId::Set(settled)),
            "the two phases are ordered in BOTH directions"
        );

        // And the tail edge, which is an ordinary singleton-to-singleton order.
        let contact = system_key(graph, "apply_actor_contact_damage");
        let idle_barks = system_key(graph, "tick_npc_idle_barks");
        //  the edge lands on `tick_npc_idle_barks`'s OWN `SystemTypeSet`,
        // not on its system node: that is what `.before(some_fn)` compiles to,
        // and it is why an assertion written as system-to-system cannot pass for
        // an ordering expressed that way. Asked as "is contact damage ordered
        // ahead of a set that idle barks belongs to", which is true for both
        // spellings.
        let ordered_ahead = graph
            .dependency()
            .graph()
            .neighbors_directed(
                NodeId::System(contact),
                bevy::ecs::schedule::graph::Direction::Outgoing,
            )
            .any(|node| match node {
                NodeId::System(system) => system == idle_barks,
                NodeId::Set(set) => graph
                    .hierarchy()
                    .graph()
                    .contains_edge(NodeId::Set(set), NodeId::System(idle_barks)),
            });
        assert!(
            ordered_ahead,
            "contact damage must be ordered ahead of the idle barks that read it"
        );
    }
}
