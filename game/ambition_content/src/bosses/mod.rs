//! Named Ambition boss content registration.
//!
//! Registers Ambition's boss catalog fragment and its boss behavior systems.

use ambition_platformer2d_shared_tangle::schedule::GameplayGated;
use ambition_platformer2d_shared_tangle::schedule::SimScheduleExt;
use bevy::prelude::*;

pub mod banter;
pub mod cut_rope;
pub mod fsm;
pub mod trex;
pub mod gnu_ton;
pub mod hall;
pub mod hunny;
pub mod inugami;
pub mod mockingbird;
pub mod specials;
pub mod supreme_leader;
pub mod wolfenstein;
#[cfg(feature = "ui")]
pub mod yarn;

pub use banter::tick_boss_idle_barks;
pub use cut_rope::{
    detect_cut_rope_rope_cut, emit_cut_rope_room_replay_after_the_conversation_ends,
    is_cut_rope_boss, reset_cut_rope_attempt_on_replay, reset_cut_rope_boss_arena_on_room_reset,
    reset_cut_rope_boss_attempt, spawn_cut_rope_victory_npc,
    tick_cut_rope_flavor, CutRopeBossArenaState,
    CutRopeHeavyObjectCycle, CutRopeRoomReplayRequested, PendingCutRopeRoomReplay,
    SmirkingBehemothVictoryNpc, CUT_ROPE_BOSS_ID,
    CUT_ROPE_VICTORY_NPC_ID,
};
pub use gnu_ton::gate_gnu_ton_arena_ladder;

// ⭐ READ OFF DISK IN DESKTOP DEVELOPMENT, EMBEDDED UNDER `static_content`
// (web, Android, a build without the source tree), like the move tables: a
// boss tuning edit costs a restart, not a rebuild of this crate and a relink of
// the game. See [`crate::pack::source_text`].

/// `boss_profiles.ron`: the roster, the patterns and their timings.
pub const BOSS_PROFILES_SOURCE_PATH: &str = "data/boss_profiles.ron";

/// The text of `boss_profiles.ron` this build reads.
pub fn boss_profiles_ron() -> String {
    crate::pack::pack_source_text(BOSS_PROFILES_SOURCE_PATH)
}

pub const BOSS_SEEDS_SOURCE_PATH: &str = "data/boss_seeds.ron";

/// The text of `boss_seeds.ron` this build reads.
pub fn boss_seeds_ron() -> String {
    crate::pack::pack_source_text(BOSS_SEEDS_SOURCE_PATH)
}

/// BD5's per-game fairness calibration (`boss-design.md` §3). One RON per game, so
/// re-calibrating a fight's fairness is an edit, not a recompile.
pub const BOSS_VALIDATOR_BANDS_SOURCE_PATH: &str = "data/boss_validator_bands.ron";

/// The text of `boss_validator_bands.ron` this build reads.
pub fn boss_validator_bands_ron() -> String {
    crate::pack::pack_source_text(BOSS_VALIDATOR_BANDS_SOURCE_PATH)
}

/// The validator bands the fight validator judges against, from `pack`.
///
/// The validator is an authoring tool, not an installed runtime resource: its
/// callers name the pack they judge, and the shipped game's tests pass
/// [`crate::pack::shipped`].
pub fn validator_bands_of(
    pack: &ambition_content_pack::PreparedContentPack,
) -> &ambition_boss_encounter::pattern::validator::ValidatorBands {
    ambition_boss_encounter::pattern::content_schema::lowered_validator_bands(pack)
    .expect("the bands schema lowers its calibration for every pack that compiles")
}

/// The boss seed library of `pack`.
///
/// Same move as the bands: the compiler's lowered artifact, not a re-parse.
/// The schema refuses an inverted duration band (which matches nothing, so every
/// instance silently falls outside it) and an attack claimed by two seeds.
pub fn seed_library_of(
    pack: &ambition_content_pack::PreparedContentPack,
) -> &ambition_boss_encounter::pattern::seeds::SeedLibrary {
    ambition_boss_encounter::pattern::content_schema::lowered_seed_library(pack)
        .expect("the seed schema lowers its library for every pack that compiles")
}

/// Ambition's immutable App-local boss contribution.
///
/// All of it is compiled content, covered by the pack fingerprint: the roster
/// (`boss_profiles.ron`), the encounter files, the sheet layouts
/// (`boss_sheets.ron`), the art keys (`boss_art_keys.ron`: the sprite file of
/// each sheet no boss character draws, and the rows each special and each
/// geometry strike claims), the seed library and the calibration. A boss's own
/// sheet is its character's image.
///
/// The fragment is built from the pack the caller names: a composition passes
/// its selected pack ([`register`]), a reload its candidate (`crate::reload`).
pub fn boss_catalog_fragment_from(sprite_content: &ambition_platformer2d::sprite_sheet::SpriteContent,
    pack: &ambition_content_pack::PreparedContentPack,
) -> Result<ambition_boss_encounter::BossCatalogFragment, String> {
    // The schema additionally refuses what `from_ron` accepted: a row whose `id`
    // disagrees with its map KEY. Every runtime path looks a boss up by key and
    // then reads `profile.id` for its sheet, music and barks — so a mismatch
    // means the boss is found under one name and draws as another, with each
    // half individually valid and nothing reporting it.
    let behaviors = ambition_boss_encounter::pattern::content_schema::lowered_boss_profiles(pack)
        .ok_or("the pack carries no lowered boss roster")?
        .clone();
    if behaviors.is_empty() {
        return ambition_boss_encounter::BossCatalogFragment::from_prepared(
            crate::AMBITION_CONTENT_PROVIDER,
            None::<&str>,
            None::<&str>,
            behaviors,
            Default::default(),
            "{}",
            Default::default(),
        ).map_err(|error| error.to_string());
    }
    let encounters = ambition_boss_encounter::pattern::content_schema::lowered_boss_encounters(pack)
        .ok_or("the pack carries no lowered boss encounters")?
        .clone();
    // A boss wears its character's image: the catalog draws each boss sheet
    // from the character the behaviour is an instance of.
    let characters = ambition_characters::actor::character_catalog::content_schema::lowered_catalog(pack)
        .ok_or("the pack carries no lowered character catalog")?;
    let fragment = ambition_boss_encounter::BossCatalogFragment::from_lowered_with_characters(
        crate::AMBITION_CONTENT_PROVIDER,
        Some("clockwork_warden"),
        Some("gradient_sentinel"),
        behaviors,
        encounters,
        ambition_content_pack::lowered_rules::<ambition_boss_encounter::BossSheets>(pack, ambition_boss_encounter::pattern::content_schema::BOSS_SHEETS_SCHEMA)
            .ok_or("the pack carries no lowered boss sheets")?.clone(),
        ambition_content_pack::lowered_rules::<ambition_boss_encounter::BossArtKeys>(pack, ambition_boss_encounter::pattern::content_schema::BOSS_ART_KEYS_SCHEMA)
            .ok_or("the pack carries no lowered boss art keys")?.clone(),
        Some(characters),
    )
    .map_err(|error| error.to_string())?
    // The conducted bosses are built with their conductors, and the behemoth
    // with the payload it frees.
    .with_birth_kit(gnu_ton::GNU_TON_ID, "ambition.gnu_ton.birth.v1", sprite_content, gnu_ton::birth)
    .with_birth_kit(fsm::conductor::FSM_ID, "ambition.fsm.birth.v1", sprite_content, fsm::birth)
    .with_birth_kit(trex::TREX_ID, "ambition.trex.birth.v1", sprite_content, trex::birth)
    .with_birth_kit(hunny::HUNNY_ID, "ambition.hunny.birth.v1", sprite_content, hunny::birth)
    .with_birth_kit(mockingbird::MOCKINGBIRD_ID, "ambition.mockingbird.birth.v1", sprite_content, mockingbird::birth)
    .with_birth_kit(wolfenstein::WOLFENSTEIN_ID, "ambition.wolfenstein.birth.v1", sprite_content, wolfenstein::birth)
    .with_birth_kit(supreme_leader::SUPREME_LEADER_ID, "ambition.supreme_leader.birth.v1", sprite_content, supreme_leader::birth)
    .with_birth_kit(inugami::INUGAMI_ID, "ambition.inugami.birth.v1", sprite_content, inugami::birth)
    .with_birth_kit(cut_rope::CUT_ROPE_BOSS_ID, "ambition.cut_rope.birth.v1", sprite_content, cut_rope::birth);
    Ok(fragment)
}

/// Assemble the boss catalog of `pack` without constructing a Bevy App.
///
/// Pure content tests and the content validator use this helper so they
/// exercise the same provider fragment as production composition rather than
/// installing process state.
pub fn boss_catalog_of(sprite_content: &ambition_platformer2d::sprite_sheet::SpriteContent,
    pack: &ambition_content_pack::PreparedContentPack,
) -> ambition_boss_encounter::BossCatalog {
    let mut registry = ambition_boss_encounter::BossCatalogRegistry::default();
    registry
        .register(boss_catalog_fragment_from(&sprite_content, pack).unwrap_or_else(|error| {
            panic!("Ambition boss content should form one valid catalog fragment: {error}")
        }))
        .expect("Ambition boss fragment should register");
    registry
        .assemble()
        .expect("Ambition boss fragment should assemble")
}

/// The boss catalog of Ambition's SHIPPED pack: for a test or a validator whose
/// subject is the shipped product, not a composition.
pub fn shipped_boss_catalog(sprite_content: &ambition_platformer2d::sprite_sheet::SpriteContent) -> ambition_boss_encounter::BossCatalog {
    boss_catalog_of(&sprite_content, crate::pack::shipped())
}

/// Contribute Ambition's immutable boss fragment, lowered from the App's
/// selected pack, to one Bevy App.
///
/// Registration is idempotent for the same provider payload, so a host may
/// call this before building its asset catalog and later add
/// [`AmbitionBossContentPlugin`] without coordinating install order.
pub fn register(app: &mut App) {
    let pack = crate::pack::select(app.world_mut());
    app.init_resource::<ambition_platformer2d::sprite_sheet::SpriteContent>();
    let sprite_content = app.world().resource::<ambition_platformer2d::sprite_sheet::SpriteContent>().clone();
    use ambition_boss_encounter::BossCatalogAppExt as _;
    app.register_boss_catalog_fragment(boss_catalog_fragment_from(&sprite_content, &pack).unwrap_or_else(|error| {
        panic!("Ambition boss content should form one valid catalog fragment: {error}")
    }));
}

/// Registers Ambition's boss fragment, initializes the live encounter
/// registry resource, and installs the cut-rope Yarn vocabulary + mirror feed.
pub struct AmbitionBossContentPlugin;

impl ambition_platformer2d_core::snapshot::DomainDeclaration for AmbitionBossContentPlugin {
    fn rollback_rows<R: ambition_platformer2d_core::snapshot::RollbackRegistrar>(registrar: &mut R) {
        register_rollback_state(registrar);
    }
}

fn register_rollback_state(
    registrar: &mut impl ambition_platformer2d_core::snapshot::RollbackRegistrar,
) {
    registrar
        .rollback_component_cursor::<gnu_ton::duel::GnuTonDuel>(
            "ambition_content::bosses",
            "content.gnu_ton_duel",
        )
        // Checksummed, not presence-only: the value decides which prop the cycle
        // chose, and `reset_cut_rope_boss_arena_on_room_reset` advances it on the
        // sim schedule.
        .rollback_resource_clone_checksum::<CutRopeHeavyObjectCycle>(
            "ambition_content::bosses",
            "content.cut_rope_heavy_object_cycle",
            "heavy-object cycle index",
            CutRopeHeavyObjectCycle::checksum,
        )
        .rollback_resource_clone_checksum_with_schema_detail::<PendingCutRopeRoomReplay>(
            "ambition_content::bosses",
            "content.pending_cut_rope_room_replay",
            "the dialogue-authored room replay, latched until the conversation ends",
            |pending| u64::from(pending.requested),
        )
        .clear_message_on_rollback::<CutRopeRoomReplayRequested>(
            "ambition_content::bosses",
            "message.cut_rope_room_replay_requested",
        );
    // The Flying Spaghetti Monster's conductor is a procedural module
    // (`ambition_content_modules::fsm`): its memory is a record in the
    // extension host's `extension.body_records`, its facing the boss domain's
    // `boss.conducted_facing`, and its shocks the combat domain's held boxes.
    // GNU-ton's conductor is a procedural module too
    // (`ambition_content_modules::gnu_ton::conductor`), and its memory is a
    // record in the same store. Its fists' and shocks' hit volumes are held
    // boxes.
    // The cut-rope celebrant's identity. The victory road spawns it only when
    // none has this marker, so a restored celebrant without it would be
    // spawned a second time.
    registrar.rollback_component_clone::<SmirkingBehemothVictoryNpc>(
        "ambition_content::bosses",
        "content.cut_rope_victory_npc",
    );
}

pub(crate) fn install_conduct_observations(app: &mut App) {
    use ambition_extension_host::ExtensionAppExt as _;
    app.install_extension_context_observation::<ambition_content_modules::gnu_ton::conductor::AppleTreesPort>(
        ambition_content_modules::gnu_ton::conductor::CONDUCT_PHASE,
        "ambition_content",
        gnu_ton::conductor::apple_trees,
    );
    app.install_extension_context_observation::<ambition_content_modules::gnu_ton::conductor::EscortBackPort>(
        ambition_content_modules::gnu_ton::conductor::CONDUCT_PHASE,
        "ambition_content",
        gnu_ton::conductor::escort_back,
    );
    app.install_extension_observation::<ambition_content_modules::gnu_ton::conductor::DuelChoicePort>(
        ambition_content_modules::gnu_ton::conductor::CONDUCT_PHASE,
        "ambition_content",
        gnu_ton::duel::duel_choices,
    );
    app.install_extension_observation::<ambition_content_modules::gnu_ton::conductor::EscapeTransitPort>(
        ambition_content_modules::gnu_ton::conductor::CONDUCT_PHASE,
        "ambition_content",
        gnu_ton::conductor::escape_transit,
    );
    app.install_extension_observation::<ambition_content_modules::gnu2::ScholarReadyPort>(
        ambition_content_modules::gnu_ton::conductor::CONDUCT_PHASE,
        "ambition_content",
        gnu_ton::conductor::scholar_ready,
    );
}

impl Plugin for AmbitionBossContentPlugin {
    fn build(&self, app: &mut App) {
        let sim = app.sim_schedule();
        ambition_platformer2d::extension::add_shipped_script(
            app,
            "game/ambition_content/rhai/gram_reaper.rhai",
            include_str!("../../rhai/gram_reaper.rhai"),
        );
        ambition_platformer2d::extension::add_shipped_script(
            app,
            "game/ambition_content/rhai/new_car.rhai",
            include_str!("../../rhai/new_car.rhai"),
        );
        // Compose all authored boss behavior, encounter, sheet, and special-row
        // data into this App. The same provider fragment serves standalone and
        // multi-game hosts without process-global install order.
        register(app);
        // The conductors' observations are extension ports; a host without
        // the extension host runs no conductor module to observe them.
        if app.is_plugin_added::<ambition_extension_host::ExtensionHostPlugin>() {
            install_conduct_observations(app);
        }
        // Its one death: the moon. With the other fights' authored kills,
        // after this tick's hits are resolved; the blow lands on the next.
        use ambition_platformer2d::runtime::ScopedSystemsAppExt as _;
        app.add_scoped_systems(
            sim,
            crate::AMBITION_RULES,
            mockingbird::strike_it_with_the_moon
                // It strikes a boss; with none standing there is nothing to strike.
                .run_if(any_with_component::<ambition_boss_encounter::BossConfig>)
                .in_set(GameplayGated)
                .in_set(ambition_platformer2d_shared_tangle::schedule::CombatSet::ContentFlavor),
        );

        app.add_systems(Update, inugami::frame_the_pursuit.before(ambition_sim_view::camera_snapshot::CameraObservationSet));
        app.add_systems(Update, gnu_ton::conductor::frame_exhibition.before(ambition_sim_view::camera_snapshot::CameraObservationSet));

        // Cut-rope arena state is CONTENT state — owned and initialized here,
        // never by the host's sim plugin (anti-god rule 5).
        app.init_resource::<CutRopeBossArenaState>();
        app.init_resource::<CutRopeHeavyObjectCycle>();
        ambition_platformer2d_shared_tangle::lifecycle::declare_session::<cut_rope::CutRopeDomain>(app);
        app.init_resource::<PendingCutRopeRoomReplay>();
        // Content's own narrative vocabulary, registered the same way the
        // engine registers its own — which is the whole reason the ledger is
        // generic. `<<reset_cut_rope_room>>` is a gameplay-bearing choice
        // (a room replay despawns the world), so it crosses the boundary with a
        // stamped record rather than by setting a resource from `Update`.
        app.add_plugins(ambition_conversation::NarrativeInputPlugin::<
            CutRopeRoomReplayRequested,
        >::default());
        // The same registration for `SetFlagsRequested`. `cmd_watch_cut_rope_video`
        // in this module's `yarn.rs` takes a `NarrativeInputWriter<SetFlagsRequested>`,
        // whose `ledger` field is a plain `ResMut<NarrativeInputLedger<M>>`. Without
        // this plugin the one-shot system cannot resolve its parameters and the
        // authored `<<watch_cut_rope_video>>` records nothing.
        //
        // The message channel is registered in the engine's sim resources, so a
        // "is the message registered?" check passes; only this plugin creates the
        // ledger resource.
        app.add_plugins(ambition_conversation::NarrativeInputPlugin::<
            ambition_combat::SetFlagsRequested,
        >::default());
        // The duel, cycle and replay state is content-owned rollback state,
        // declared with the schema recorder and, under a rollback host, its
        // backend.
        ambition_platformer2d::engine::declare_domain_rows::<AmbitionBossContentPlugin>(app);

        // The named per-boss special-attack Techniques (state attachment +
        // schedule into the engine's `CombatSet::ContentSpecials` slot) are
        // a self-contained content domain unit.
        app.add_plugins(specials::BossSpecialContentPlugin);

        // Content hangs its room-reset + dialogue-followup work on the
        // engine's labeled slots — the host anchors the SLOTS into its
        // chains; it never names these systems (E5-finish de-weave):
        // - room re-entry/reset: restore the cut-rope arena's persisted state.
        // - dialogue followup: the "try again" beat emits the engine's
        //   generic `RoomReplayRequested` once the dialog closes.
        // Each answers a reset, replay or conversation in Ambition's rooms, so
        // they sleep while another game plays.
        app.add_scoped_systems(
            sim,
            crate::AMBITION_RULES,
            (
                // Off room replays: it advances the heavy-object cycle, a world
                // value, which a replay that admits the same reset again would
                // advance twice.
                reset_cut_rope_boss_arena_on_room_reset
                    .run_if(ambition_combat::events::a_replay_is_admitted)
                    .run_if(not(resource_exists::<ambition_platformer2d_shared_tangle::lifecycle::RoomReplay>))
                    .in_set(ambition_platformer2d_shared_tangle::lifecycle::ContentRoomResetSet),
                emit_cut_rope_room_replay_after_the_conversation_ends
                    .run_if(cut_rope::a_cut_rope_replay_is_chosen_or_pending)
                    .in_set(ambition_platformer2d_shared_tangle::lifecycle::ContentDialogueFollowupSet),
                // The content half of an in-place room replay: clear the cut-rope
                // boss's per-attempt state. The host anchors this slot before its
                // generic replay consumer (which owns the player/world reset).
                reset_cut_rope_attempt_on_replay
                    .run_if(ambition_combat::events::a_replay_is_admitted)
                    .in_set(ambition_platformer2d_shared_tangle::lifecycle::ContentRoomReplayResetSet),
            ),
        );
        // The same two, for a checkpoint restore at its publication.
        app.add_systems(
            ambition_combat::events::RestoreConsequences,
            (
                reset_cut_rope_boss_arena_on_room_reset
                    .in_set(ambition_combat::events::RestoreConsequenceSet::RoomReset)
                    .in_set(ambition_platformer2d_shared_tangle::lifecycle::ContentRoomResetSet),
                reset_cut_rope_attempt_on_replay
                    .in_set(ambition_combat::events::RestoreConsequenceSet::ReplayContent),
            ),
        );

        // Cut-rope post-damage flavor (rope-cut detection → gate, hazard→
        // visual mirror + impact flavor, prop visuals). Runs in the engine's
        // `CombatSet::ContentFlavor` slot (after feature-hit resolution so it
        // observes this frame's alive-flag transitions); the slot's position
        // in the combat chain is configured by the app's `CombatSchedulePlugin`.
        // Grouped into a `.chain()` to preserve the former inline ordering.
        app.add_scoped_systems(
            sim,
            crate::AMBITION_RULES,
            (
                detect_cut_rope_rope_cut.in_set(GameplayGated),
                tick_cut_rope_flavor.in_set(GameplayGated),
                // The rope and anvil drawn as the arena's state says.
                #[cfg(feature = "render")]
                cut_rope::sync_cut_rope_boss_arena_prop_visuals,
            )
                .chain()
                .run_if(cut_rope::a_cut_rope_arena_is_live_or_held)
                .in_set(ambition_platformer2d_shared_tangle::schedule::CombatSet::ContentFlavor),
        );

        // Content progression systems hang on the engine's labeled Progression
        // slots — the host anchors each slot into the Progression chain at the
        // exact former position; this plugin never depends on that position, only
        // on the slot (E-track progression de-weave, same shape as the room-reset
        // and combat-flavor slots above).
        app.add_scoped_systems(
            sim,
            crate::AMBITION_RULES,
            // Victory NPC spawn — after the boss chain frees the payload,
            // before the save mirrors run.
            spawn_cut_rope_victory_npc
                .run_if(cut_rope::a_release_waits_or_an_arena_is_live)
                .in_set(ambition_boss_encounter::ContentEncounterVictorySet),
        );

        // GNU-ton arena gate: a derived collision-overlay contributor (hides the
        // retreat ladder while the boss is alive; opens the floor-gate on defeat).
        // The gnu's back is the mount domain's (`ambition_mount::BackLedge`).
        // `FeatureWorldOverlayContributions` runs it after the overlay rebuild
        // and before every body that collides with the overlay, like the lock
        // walls, so this frame's collision sees the derived geometry.
        app.add_scoped_systems(
            sim,
            crate::AMBITION_RULES,
            gate_gnu_ton_arena_ladder
                .run_if(gnu_ton::the_gnu_ton_arena_is_live)
                .in_set(ambition_platformer2d_shared_tangle::schedule::FeatureWorldOverlayContributions)
                .before(ambition_combat::hazards::HazardTickSet)
                .in_set(ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::WorldPrep),
        );
        // The duel on the giant's back: after his conductor chose (its record
        // is written in `boss_conduct`), and before the boss's move starts.
        app.add_scoped_systems(
            sim,
            crate::AMBITION_RULES,
            (
                gnu_ton::duel::observe_duel_choices.in_set(
                    ambition_extension_host::ExtensionSet::Collect(
                        ambition_content_modules::gnu_ton::conductor::CONDUCT_PHASE,
                    ),
                ),
                gnu_ton::duel::duel_gnu_ton
                    .run_if(any_with_component::<ambition_boss_encounter::BossConfig>)
                    .after(ambition_extension_host::ExtensionSet::Lower(ambition_content_modules::gnu_ton::conductor::CONDUCT_PHASE))
                    .before(ambition_platformer2d_shared_tangle::schedule::CombatSet::Trigger),
                // Drawn as his body is at the end of the tick's combat: the
                // move that started, played or ended in it.
                gnu_ton::duel::draw_fighter_gnu_ton
                    .run_if(any_with_component::<ambition_boss_encounter::BossConfig>)
                    .after(gnu_ton::duel::duel_gnu_ton)
                    .after(ambition_platformer2d_shared_tangle::schedule::CombatSet::Settle),
            ),
        );
        // Beaten, GNU-ton yields at the end of his finale (its record is
        // written in `boss_conduct`). Before that phase, so no conductor runs
        // on the tick he yields.
        app.add_scoped_systems(
            sim,
            crate::AMBITION_RULES,
            gnu_ton::at_rest::yield_after_the_finale
                .run_if(any_with_component::<ambition_boss_encounter::BossConfig>)
                .before(ambition_extension_host::ExtensionSet::Phase(ambition_content_modules::gnu_ton::conductor::CONDUCT_PHASE)),
        );
        // Set GNU-ton's retreat command before the AI writes movement input.
        app.add_scoped_systems(
            sim,
            crate::AMBITION_RULES,
            gnu_ton::prelude::flee_to_the_hall
                .in_set(ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::WorldPrep),
        );
        #[cfg(feature = "portal_render")]
        app.add_scoped_systems(
            sim,
            crate::AMBITION_RULES,
            gnu_ton::fist_lines::light_fist_lines
                .in_set(ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::WorldPrep),
        );
        // The Flying Spaghetti Monster's conductor is the `fsm` procedural
        // module, a conducted boss: the extension composition runs it in
        // `boss_conduct` (after every non-boss body has integrated) and turns
        // the god to the side it chose in `BossSteerSlot`. GNU-ton's conductor is
        // the `gnu_ton` conductor module, in the same phase, which runs after
        // the riders are synced to their mounts.

        // Cut-rope Yarn vocabulary: installed on the DialogueRunner via the
        // dialog runtime's content-bindings seam, plus the per-frame extras
        // feed (after the generic mirror refresh so the snapshot Yarn reads
        // is consistent within the tick).
        #[cfg(feature = "ui")]
        {
            app.init_resource::<ambition_dialog::YarnContentBindings>();
            app.world_mut()
                .resource_mut::<ambition_dialog::YarnContentBindings>()
                .installers
                .push(yarn::install_cut_rope_yarn_bindings);
            // Same gate as its sibling, for the same reason: it takes a write guard
            // on the Yarn mirror's `RwLock` and allocates two `String`s, for a value
            // only a live `<<if>>` reads. Its `save.is_none()` bail is the rare path.
            app.add_systems(
                Update,
                yarn::mirror_cut_rope_heavy_object
                    .after(ambition_dialog::YarnStateMirrorRefreshed)
                    .run_if(crate::yarn_vocabulary::a_conversation_is_live),
            );
        }
    }
}

#[cfg(test)]
mod conduct_limb_tests;
#[cfg(test)]
mod conduct_trigger_tests;

#[cfg(test)]
mod apple_rain_animation_key_tests {
    use ambition_characters::brain::BossAttackProfile;

    /// `apple_rain`'s hurtbox row is reachable ONLY through the profile
    /// identity, and that is what blocks the boss-animator fold.
    ///
    /// The fold's first slice wants to replace four
    /// `sample.profile == Some(profile)` checks with a key comparison, so
    /// `BossAnimationFrameSample` can drop `BossAttackProfile` and become
    /// character-generic. For every profile the ENGINE names, the sample writer's
    /// key still lands inside the profile's own key list, so the swap would be
    /// safe (`every_authored_sample_row_names_a_row_its_strike_claims`).
    ///
    /// `apple_rain` is the exception, and it is CONTENT, which is why the
    /// engine could not answer it. It is a `Special`, so its key list comes
    /// from this crate's `boss_art_keys.ron` — and it is not in that map.
    /// The profile therefore claims NOTHING, while its authored hurtbox
    /// sample row (`hurtbox_sample_rows`, read by
    /// `BossCatalog::hurtbox_sample_row`) is `"head_down"`.
    ///
    /// So today the hurtbox row is found only because the profile matched:
    /// `runtime_animation_keys` pushes the sample's own key into the list when
    /// `sample.profile == Some(profile)`. A key-based rule would look for
    /// `"head_down"` in an EMPTY list, miss, and fall back to elapsed-time
    /// sampling — a different hurtbox on a live boss.
    ///
    /// Two ways out, and this test fails on either so nobody does it silently:
    /// give `apple_rain` its rows in `boss_art_keys.ron`, or keep the
    /// profile identity. It is deliberately not asserting which.
    #[test]
    fn apple_rain_claims_no_animation_rows_which_is_why_the_fold_is_blocked() {
    let sprite_content = ambition_platformer2d::sprite_sheet::test_support::shared_sprites();
        let catalog = super::shipped_boss_catalog(&sprite_content);
        let profile = BossAttackProfile::Special("apple_rain".to_string());
        let claimed =
            ambition_boss_encounter::behavior::boss_animation_keys_for_profile(&catalog, &profile);
        assert!(
            claimed.is_empty(),
            "`apple_rain` now claims {claimed:?}. If that list contains \
             \"head_down\" — its authored hurtbox sample row \
             — then the last blocker on the boss-animator fold's first slice is \
             gone and the profile identity can be replaced by a key comparison. \
             Update the fold's row in the 72h queue rather than just this test"
        );
    }
}

#[cfg(test)]
mod encounter_book_tests {
    /// The nine encounter files reach the runtime through the COMPILER.
    ///
    /// This is the probe that the merged book is what the catalog actually holds.
    ///
    /// it asserts the ARTIFACT and the CATALOG agree, not just that both
    /// exist. "The book has nine entries" would pass over a builder that
    /// ignored it and reparsed, which is the exact defect being closed.
    #[test]
    fn the_encounter_book_the_runtime_loads_is_the_one_the_compiler_merged() {
    let sprite_content = ambition_platformer2d::sprite_sheet::test_support::shared_sprites();
        let book = ambition_boss_encounter::pattern::content_schema::lowered_boss_encounters(
            crate::pack::shipped(),
        )
        .expect("the encounter schema merges its files for every pack that compiles");
        let files = crate::pack::declared_source_paths()
            .into_iter()
            .filter(|path| path.starts_with("data/boss_encounters/"))
            .count();
        assert_eq!(book.len(), files, "one merged entry per authored file");
        let catalog = super::shipped_boss_catalog(&sprite_content);
        for (id, spec) in book {
            assert_eq!(
                catalog.encounter(id),
                Some(spec),
                "encounter `{id}` in the catalog must BE the compiler's merged value, not a \
                 second parse that happens to agree today"
            );
        }
    }
}

#[cfg(test)]
mod sheet_body_tests {
    /// A boss is built with the body its sheet draws, in every build.
    ///
    /// A later tick used to refine the body, and only when the sprite registry
    /// resource was installed. So a headless build fought the authored box and
    /// a visible build fought the sheet's body. The sheet table is baked, so
    /// construction answers once for both.
    #[test]
    fn a_boss_is_built_with_the_body_its_sheet_draws() {
    let sprite_content = ambition_platformer2d::sprite_sheet::test_support::shared_sprites();
        use ambition_platformer2d_core::{Aabb, AabbExt, Vec2};

        let catalog = super::shipped_boss_catalog(&sprite_content);
        let boss = ambition_boss_encounter::BossClusterScratch::new(&sprite_content,
            &catalog,
            "boss_clockwork_warden",
            "clockwork_warden",
            Aabb::new(Vec2::new(500.0, 400.0), Vec2::new(60.0, 60.0)),
            ambition_entity_catalog::placements::BossBrain::Dormant,
        );
        let metrics = boss
            .status
            .sprite_metrics
            .as_ref()
            .expect("the clockwork warden's sheet publishes body metrics");
        let drawn = ambition_combat::body_geometry::bounding_aabb(
            &ambition_combat::body_geometry::world_space_body_aabbs_from_parts(
                &metrics.body_pixel_parts,
                metrics.body_pixel_bbox,
                metrics.frame_width,
                metrics.frame_height,
                boss.kin.pos,
                metrics.sprite_render_size,
            ),
        )
        .expect("the sheet's body has parts");
        assert_eq!(boss.kin.size(), drawn.half_size() * 2.0);
        assert_eq!(boss.as_ref().combat_size(), boss.kin.size());
    }

    /// Every authored boss takes its body from the sheet it wears.
    ///
    /// Three bosses draw the shared `boss` sheet and author no `sprite_target`.
    /// Their metrics were looked up by their own id, which no sheet publishes,
    /// so they fought a centred authored box instead of the drawn body.
    #[test]
    fn every_authored_boss_takes_its_body_from_the_sheet_it_wears() {
    let sprite_content = ambition_platformer2d::sprite_sheet::test_support::shared_sprites();
        use ambition_platformer2d_core::{Aabb, Vec2};

        let catalog = super::shipped_boss_catalog(&sprite_content);
        let bodiless: Vec<String> = catalog
            .encounter_specs()
            .map(|spec| spec.id.clone())
            .filter(|id| {
                ambition_boss_encounter::BossClusterScratch::new(&sprite_content,
                    &catalog,
                    format!("boss_{id}"),
                    id.clone(),
                    Aabb::new(Vec2::new(500.0, 400.0), Vec2::new(60.0, 60.0)),
                    ambition_entity_catalog::placements::BossBrain::Dormant,
                )
                .status
                .sprite_metrics
                .is_none()
            })
            .collect();
        assert!(
            bodiless.is_empty(),
            "these bosses were built without the body of the sheet they wear: {bodiless:?}"
        );
    }
}

#[cfg(test)]
mod character_reference_tests {
    /// A boss names the character it is an instance of, and a name no
    /// character row answers is refused when the pack is prepared, before any
    /// room builds the boss.
    #[test]
    fn a_boss_naming_no_character_row_is_refused_when_the_pack_is_prepared() {
        let mut edited = false;
        let refused = crate::pack::compile_pack_with(|path, text| {
            if path == super::BOSS_PROFILES_SOURCE_PATH && text.contains(r#"character: "npc_marshal_gallus","#) {
                edited = true;
                return text.replacen(
                    r#"character: "npc_marshal_gallus","#,
                    r#"character: "npc_marshal_galus","#,
                    1,
                );
            }
            text
        })
        .expect_err("a boss that names no character row compiled");
        assert!(edited, "the shipped roster no longer names Gallus's character");
        let report = format!("{refused:?}");
        assert!(report.contains("npc_marshal_galus"), "the refusal does not name the missing character: {report}");
    }
}
