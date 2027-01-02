//! Ambition game-content registration.
//!
//! Visible and headless builds register the same named quests, bosses,
//! dialogue, characters, authored catalogs, and game-specific adapters here.
//! Runtime mechanisms and asset/world bootstrapping remain in app assembly.

use bevy::prelude::*;

/// Install Ambition's named content into the simulation app.
pub struct AmbitionContentPlugin;

impl Plugin for AmbitionContentPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ambition_encounter::music::NarrativeMusicRequest>();
        // ⭐ THE APP'S PACK, SELECTED FIRST. Every family below derives from this
        // one value, so no two families of this App can read different packs. An
        // App that chose a pack before composition keeps it; otherwise the
        // process's shipped pack is selected here (`pack::select`). Selection is
        // not publication: a later reload revises the families that
        // participate in it (`reload.rs`); this install happens once.
        let pack = crate::pack::select(app.world_mut());

        ambition_platformer2d::extension::add_shipped_script(app,
            "game/ambition_content/rhai/switch_lab.rhai", include_str!("../rhai/switch_lab.rhai"), &[]);
        // The ballroom's game show, on stage (`math.yarn` deals the rounds).
        ambition_platformer2d::extension::add_shipped_script(app,
            "game/ambition_content/rhai/monty_show.rhai", include_str!("../rhai/monty_show.rhai"), &[("show.rhai", include_str!("../rhai/show.rhai"))]);
        // The cooking contest of Brothlehem (`noodle.yarn` calls the rivals).
        ambition_platformer2d::extension::add_shipped_script(app,
            "game/ambition_content/rhai/kitchen_arena.rhai", include_str!("../rhai/kitchen_arena.rhai"), &[("show.rhai", include_str!("../rhai/show.rhai"))]);
        ambition_platformer2d::extension::add_shipped_script(app,
            "game/ambition_content/rhai/barrow_wheelworks.rhai", include_str!("../rhai/barrow_wheelworks.rhai"), &[]);
        // The crystals and lenses of Hylbert's spectral wing.
        ambition_platformer2d::extension::add_shipped_script(app,
            "game/ambition_content/rhai/basis_lens.rhai", include_str!("../rhai/basis_lens.rhai"), &[]);

        // Named projectile presentation used by Ambition content.
        super::projectiles::register(app);

        // Ambition's own tuning (`data/ambition_rules.ron`).
        super::tuning::register(app);

        // Its NPC lives (`data/npc_lives.ron`): the executor's book.
        super::npc_lives::register(app);


        // What a thrown item does to the body it strikes (the coconut).
        super::items::thrown_impact::register(app);

        // The gear a body can wear (`data/worn_gear.ron`). The simulation
        // reads it (a conductor puts gear on a body), so it is here and not
        // with the item art of the presentation.
        super::items::worn_gear::register(app);

        // Named motion techniques used by the player kit.
        super::input_techniques::register(app);

        // The prop sheets its rooms name (`data/prop_sheets/`).
        super::prop_sheets::register(app);
        use ambition_platformer2d_shared_tangle::schedule::SimScheduleExt as _;
        let sim = app.sim_schedule();
        app.add_systems(
            sim,
            crate::prop_sheets::sound_controls
                .after(ambition_platformer2d_interaction::switches::SwitchActivationDrained)
                .in_set(ambition_platformer2d_shared_tangle::schedule::GameplayGated),
        );

        // The gate portals its rooms hold (`data/gate_portals.ron`).
        super::gate_portals::register(app);
        // The locks on its doors (`data/door_locks.ron`).
        super::door_locks::register(app);
        // What each held item does in the hand (`data/held_items.ron`).
        super::reload::publish_held_items(app.world_mut(), &pack);
        // Rows that scripts read (`data/script_tables.ron`).
        super::reload::publish_script_tables(app.world_mut(), &pack);
        // The props that take what a hand lets go into them (`data/item_wells.ron`).
        super::items::wells::register(app);
        // The gate network its rings form (`data/gate_network.ron`).
        super::gate_network::register(app);
        super::developer_triggers::register(app);
        super::gate_sickness::install(app);
        super::sky::warp::install(app);
        super::imagination_ship::install(app);
        super::break_remains::install(app);
        // The gate terminal's local state and its input claim.
        super::gate_terminal::register(app);
        // The hotel lift's panel: the keypad's input claim and drive.
        super::hotel::express::register(app);
        super::hotel::lift::register(app);

        // App-local authored audio registries.
        super::audio_registries::register(app);

        // The catalog fragment, the robot lineage and the declared cast.
        super::character_catalog::register_cast(app);

        // The reload transaction's publication half. `reload::request_reload`
        // stages a cast revision and asks the shell to re-prepare; this lets the
        // revision through when the route activates, and discards it when the
        // preparation fails. Without it, staged edits would never be published or
        // discarded.
        // `reload::register` owns how it is installed (the run condition and the
        // ordering against provider session construction); do not repeat either
        // here.
        super::reload::register(app);

        // App-local world manifest shared by runtime and presentation readers.
        super::worlds::select(app.world_mut());


        // The bag is the sim core's (`sim_core_resources`) and starts empty.
        // The starter set is the first bag of the Ambition EXPERIENCE, which
        // declares it (`provider.rs`, `with_initial_inventory`), so a session
        // of another experience in this App does not begin with it.
        // The item catalog, the pause menu's equipment page and the encounter
        // wave book are App-local and published from the pack by the same
        // functions a content reload uses, so startup and reload read each
        // file one way.
        crate::reload::publish_item_catalog(app.world_mut(), &pack);
        crate::reload::publish_inventory_grid(app.world_mut(), &pack);
        crate::reload::publish_encounter_waves(app.world_mut(), &pack);

        // Register Ambition's adaptive music catalog under its content provider.
        #[cfg(feature = "audio")]
        {
            // A pack with no cue file registers none; the provider's
            // preparation then refuses a session that expects adaptive cues.
            if let Some(cue_catalog) = crate::music::music_cue_catalog_from(&pack) {
                use ambition_audio::music::AdaptiveMusicCatalogAppExt;
                app.register_adaptive_music_catalog(crate::AMBITION_CONTENT_PROVIDER, cue_catalog);
            }
        }

        // The rules of Ambition's own rooms. `UntaggedRooms`: in the multi-game
        // host, each hosted game tags its rooms with its mode and states its
        // own rules there, so a Smash stage does not inherit "put the level
        // back" (ADR 0033).
        ambition_combat::room_rules::declare_room_rules(
            app,
            ambition_platformer2d_world::scoped_rules::RulesScope::UntaggedRooms,
            ambition_combat::room_rules::lowered_room_rules(&pack)
                .cloned()
                .expect("Ambition's pack has a `room_rules` source, and a pack that compiles lowers it"),
        );

        crate::reload::declare_pack_rules(app.world_mut(), &pack);

        crate::reload::publish_ignition_looks(app.world_mut(), &pack);
        crate::reload::publish_particle_looks(app.world_mut(), &pack);
        crate::reload::publish_rooflines(app.world_mut(), &pack);

        // Ambition's people are on the player's side (Jon, 2026-10-30: "NPCs in
        // dangerous areas that are aligned with you need to help you fight").
        // An NPC with a kit joins the player's fight in a room authored
        // `dangerous` (the actor kernel's rally), and its swings spare the
        // player. The player is not an NPC's ally in turn: a blow the player
        // strikes still lands, and provokes as before.
        {
            use ambition_characters::actor::ActorFaction;
            // Host configuration: composed here and installed, never written
            // in a session (`check_host_configuration_has_no_session_writer`).
            let mut relations = app
                .world()
                .get_resource::<ambition_combat::targeting::FactionRelations>()
                .cloned()
                .unwrap_or_default();
            relations.set_allied(ActorFaction::Npc, ActorFaction::Player, true);
            app.insert_resource::<ambition_combat::targeting::FactionRelations>(relations);
        }

        // Ambition's doors and gates play a passage: the door opens and you walk
        // through it; you leap into a gate and it ripples (Jon, 2026-10-19).
        // Its own rooms only, so a hosted game keeps the instant crossing.
        {
            use ambition_platformer2d_world::scoped_rules::DeclareRulesExt as _;
            app.declare_rules(
                ambition_platformer2d_world::scoped_rules::RulesScope::UntaggedRooms,
                ambition_platformer2d_session::rooms::passage::ZonePassageRules,
            );
        }

        // Spectator duel staging is room-construction content.
        app.init_resource::<ambition_platformer2d::publication::construction::RoomContentStagingRegistry>();
        let duel = app.world().resource::<super::tuning::AmbitionTuning>().0.duel.clone();
        super::duel_arena::register_duel_content_staging(
            &mut app
                .world_mut()
                .resource_mut::<ambition_platformer2d::publication::construction::RoomContentStagingRegistry>(),
            &duel,
        );
        #[cfg(feature = "ui")]
        {
            use ambition_dialog::YarnBindingsAppExt as _;
            app.add_yarn_binding(super::duel_arena::install_duel_yarn_binding)
                .add_yarn_binding(super::hotel::wing_stays::install_shifting_wing_yarn_binding);
            app.init_resource::<super::hotel::wing_stays::PendingWingStays>();
            ambition_platformer2d_shared_tangle::lifecycle::declare_session::<super::hotel::wing_stays::WingStaysSession>(app);
            app.add_systems(Update, super::hotel::wing_stays::record_begun_wing_stays);
            // the game's OWN vocabulary, pushed through the same seam as the two content
            // installers beside it.
            app.add_yarn_binding(super::yarn_vocabulary::install_game_bindings);
            // The per-frame mirror the Yarn `<<if>>` functions read. It joins the
            // CONSUMER side of `YarnStateMirrorRefreshed`, which is where a
            // game's own mirror belongs — the engine's set has one member and it
            // is not this.
            app.add_systems(
                bevy::prelude::Update,
                super::yarn_vocabulary::refresh_yarn_state_mirror
                    // Only while a conversation is live: the mirror's only reader is a
                    // Yarn `<<if>>`. The gate is conversation liveness, not dialog-box
                    // presence, because a presentation gate is one frame late (see the
                    // system's docs).
                    .run_if(super::yarn_vocabulary::a_conversation_is_live)
                    .in_set(ambition_dialog::YarnStateMirrorRefreshed)
                    .after(ambition_dialog::YarnPresentationCueCleared),
            );
        }
        // `<<duel>>` stages two fighters, which is a simulation act reached from
        // the non-rewound Yarn runner — so the request is stamped against the
        // conversation and released on the tick it belongs to. Registered
        // unconditionally: the ledger and its release are `ui`-free, and only
        // the command that fills it is behind the runner.
        app.add_plugins(ambition_conversation::NarrativeInputPlugin::<
            ambition_platformer2d_actor_spawn::SpawnActorRequest,
        >::default());

        app.add_plugins(super::quests::AmbitionQuestContentPlugin);
        app.add_plugins(super::room_look_state::RoomLookStatePlugin);
        app.add_plugins(super::bosses::AmbitionBossContentPlugin);
        app.add_plugins(super::encounters::AmbitionEncounterContentPlugin);
        app.add_plugins(super::dialogue::AmbitionDialogueContentPlugin);

        // Intro story content and visible-build presentation rows.
        app.add_plugins(crate::intro::IntroPlugin);
        // People nearby talking to each other, heard while the player plays.
        app.add_plugins(crate::overheard::OverheardPlugin);
        // Temper's health plates: each in the bag raises Scout's pool.
        app.add_plugins(crate::health_plates::HealthPlatesPlugin);
        // The primeval trail: the scenery its rooms name.
        app.add_plugins(crate::primeval::PrimevalPlugin);
        // Ambition's day: the clock's cycle and the light of a sunlit room.
        app.add_plugins(crate::day_cycle::AmbitionDayPlugin);
        // `AMBITION_AUTOPLAY=ambition`: this game's policy, run only when a
        // host selected it (`scripted_input::install_autoplay`).
        crate::autoplay::register(app);

        // Ambition-specific portal adapters; the reusable portal core is installed
        // separately in `add_simulation_plugins`.
        #[cfg(feature = "portal")]
        app.add_plugins(super::portal::AmbitionPortalAdaptersPlugin);
    }
}
