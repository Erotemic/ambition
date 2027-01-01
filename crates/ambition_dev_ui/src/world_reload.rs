//! Reload the map of the active game. Keep the local players and the session.
use bevy::prelude::*;

use ambition_platformer2d::publication;
use ambition_platformer2d::platformer::lifecycle::RoomResident;
use ambition_platformer2d::world::rooms as world_rooms;

use ambition_platformer2d::dev_tools::dev_tools::DeveloperTools;
use ambition_platformer2d::dev_tools::DeveloperRuntimeState;
use ambition_platformer2d::engine_core as ae;
use ambition_platformer2d::engine_core::RoomGeometry;
use ambition_platformer2d::ldtk_map as ldtk_world;
use ambition_platformer2d::platformer::developer_hotkeys::DeveloperAction;

/// Read the map and publish the new rooms before a trace can start.
#[derive(SystemSet, Clone, Copy, Debug, Hash, Eq, PartialEq)]
pub struct WorldReload;

pub(super) fn install(app: &mut App) {
    use ambition_platformer2d::platformer::schedule::Platformer2dSimulationPhase;
    use ambition_platformer2d::world::world_manifest::WorldManifest;

    // F1 also works at the title. Only the map needs a live session.
    app.init_resource::<StagedWorldCandidate>()
        .add_systems(Update, handle_debug_hotkeys.before(WorldReload))
        .add_systems(
            Update,
            (follow_the_running_world, read_the_world_reload_candidate, handle_ldtk_hot_reload)
                .chain()
                .in_set(WorldReload)
                .after(Platformer2dSimulationPhase::CoreSimulation)
                .run_if(resource_exists::<WorldManifest>)
                .run_if(ambition_platformer2d::platformer::lifecycle::session_world_exists),
        )
        .add_systems(
            PostUpdate,
            restart_local_ggrs_after_hot_reload.run_if(resource_exists::<RestartLocalGgrsAfterLdtkReload>),
        );
}

/// Presentation-side debug hotkey reader.
///
/// Runs before the player tick so preset/debug-flag mutations land
/// before the gameplay loop reads them this frame.
fn handle_debug_hotkeys(
    mut actions: MessageReader<DeveloperAction>,
    mut dev_state: ResMut<DeveloperRuntimeState>,
    mut tools: ResMut<DeveloperTools>,
) {
    for action in actions.read() {
        match action {
            DeveloperAction::ToggleDebugOverlay => dev_state.debug = !dev_state.debug,
            DeveloperAction::ToggleCombatDebug => {
                let showing = dev_state.debug
                    && tools.gizmos_enabled
                    && tools.show_feature_hitboxes
                    && tools.debug_view_mode == ambition_platformer2d::dev_tools::dev_tools::DebugViewMode::Combat;
                if showing {
                    dev_state.debug = false;
                } else {
                    dev_state.debug = true;
                    tools.gizmos_enabled = true;
                    tools.apply_debug_view_mode(ambition_platformer2d::dev_tools::dev_tools::DebugViewMode::Combat, false);
                    // Every body's and every boss's volumes, with their labels.
                    tools.show_feature_hitboxes = true;
                }
            }
            DeveloperAction::ToggleSlowMotion => dev_state.slowmo = !dev_state.slowmo,
            // F3/F4 are owned by the pre-Egui developer surface in `dev/mod.rs`.
            // Handling them here as well toggles the same boolean twice in one frame,
            // making the hotkey appear to do nothing and reintroducing the
            // BeginPass/EndPass lifecycle race that the pre-Egui owner exists to avoid.
            DeveloperAction::ToggleInspector | DeveloperAction::ToggleWorldInspector => {},
            DeveloperAction::ToggleOverviewCamera => {
                tools.overview_camera = !tools.overview_camera;
            }
            _ => {}
        }
    }
}

fn local_ggrs_restart_policy(
    ownership: Option<ambition_platformer2d::rollback::RollbackSessionOwnership>,
) -> Result<Option<ambition_platformer2d::rollback::SyncTestSettings>, &'static str> {
    match ownership {
        Some(
            ambition_platformer2d::rollback::RollbackSessionOwnership::External
            | ambition_platformer2d::rollback::RollbackSessionOwnership::Peer,
        ) => Err(
            "LDtk hot reload cannot replace an external/P2P GGRS session; peers need a coordinated content barrier",
        ),
        Some(ambition_platformer2d::rollback::RollbackSessionOwnership::LocalSyncTest { settings, .. }) => {
            // THE SAME SESSION, RESTARTED — so it inherits from the session it
            // replaces, and only the deliberate override is spelled out.
            //
            // `..settings` inverts it: preservation is the default and dropping
            // something is the thing you have to type. `check_distance: 0` is
            // that thing — a rebase is not a proof pulse.
            Ok(Some(ambition_platformer2d::rollback::SyncTestSettings {
                check_distance: 0,
                ..settings
            }))
        }
        None => Ok(None),
    }
}

fn handle_ldtk_hot_reload(
    mut commands: ambition_platformer2d::platformer::lifecycle::SessionCommands<'_, '_>,
    // The world the running session's provider read, when a reload was asked
    // for (`read_the_world_reload_candidate`).
    mut candidate: ResMut<StagedWorldCandidate>,
    // ⛔ READ ONLY. A hot reload does not write the live geometry or the room
    // set here (A10 stages them behind the room transaction's verdict — see
    // `replace_live_world`), so these are shared borrows, and the reload's
    // writes land in the staged closures on each publication's own verdict.
    //
    // The room of the primary seat is the room the reload keeps the player
    // in, and its publication brings the new room set. Each other live room
    // is rebuilt from that set after it (OW1: the gate to one live room is
    // gone). Before, these were the one-live-room reads, and a reload asked
    // for while two rooms were live waited.
    primary_room: world_rooms::PrimaryLiveRoomSpec,
    live_rooms: world_rooms::LiveRoomSpecs,
    // ⛔ A GUARD. A live room whose root has no geometry has no room authority
    // to replace, and the publication of that room would be refused when it
    // is applied.
    room_roots: Query<
        (&world_rooms::LiveRoomInstance, Has<RoomGeometry>),
        With<ambition_platformer2d::session::RoomInstanceRoot>,
    >,
    // ⛔ A GUARD. A live room that cannot be described cannot open its
    // transaction; see where the plans of the later rooms are prepared.
    describable: ambition_platformer2d::platformer::construction::DescribableRooms,
    mut ldtk_reload: ResMut<ambition_platformer2d::dev_tools::WorldSourceHotReload>,
    tuning: Res<ambition_platformer2d::engine_core::ActiveMovementTuning>,
    // RESIDENTS of the room being replaced — an object in a body's custody rides
    // the reload with its holder, exactly as it rides a room transition. See
    // `RoomResident`.
    room_visuals: Query<
        (
            Entity,
            Option<&ambition_platformer2d::platformer::lifecycle::RetiredByOwner>,
            Option<&ambition_platformer2d::platformer::lifecycle::InRoomInstance>,
        ),
        RoomResident,
    >,
    // ⛔ READ-FOR-THE-PLAN ONLY. The reload needs the body's CURRENT place and
    // size to ask the transaction for a safe spawn in the candidate world; it no
    // longer re-seats the body from here. The transit, the safety position and
    // the combat timers are written behind this publication's verdict — see the
    // queued closure in `reload_ldtk_world_from_disk` — so a REFUSED candidate
    // moves nothing. PRIMARY-only: a single-player dev flow.
    mut player_q: Query<
        ae::BodyClusterQueryData,
        ambition_platformer2d::platformer::markers::PrimaryPlayerOnly,
    >,
    catalogs: (
        Res<ambition_platformer2d::characters::actor::character_catalog::CharacterCatalog>,
        Res<ambition_platformer2d::construction::placements::PlacementLoweringRegistry>,
        Res<ambition_platformer2d::publication::construction::RoomContentStagingRegistry>,
        Res<ambition_platformer2d::construction::ActorConstructionRegistry>,
        Option<
            Res<ambition_platformer2d::characters::actor::character_catalog::BrainProfileRegistry>,
        >,
        // ⭐⭐ **WHAT THE LIVE GENERATION FROZE — AND THE ONLY ROAD BY WHICH A
        // MECHANICAL REGISTRY REACHES THIS RELOAD.** `Res<AuthoredSheets>`,
        // `Res<BossCatalog>`, `Res<PreparedCharacterRegistry>`,
        // `Res<AuthoredBrainOverride>` and `Res<AuthoredPopulationCap>` used to
        // sit in this tuple and be handed to the room build as the candidate's
        // mechanics. They are gone rather than merely unused, because a
        // `SystemParam` a road still holds is one edit away from being spent:
        // that is the same argument that took them out of the reset and
        // transition roads. See the construction site for why the frozen ones
        // are the correct answer for a WORLD-only reload.
        // And the cast and boss catalog frozen beside them
        // (`ActiveSessionCast`, `ActiveSessionBosses`, their owners).
        (
            Option<Res<ambition_platformer2d::construction::mechanics::SessionMechanics>>,
            Option<Res<ambition_platformer2d::characters::prepared::ActiveSessionCast>>,
            Option<Res<ambition_platformer2d::boss_encounter::ActiveSessionBosses>>,
        ),
    ),
    mut content_identity: (
        // A GUARD AND A READ: the reload builds its candidate from the active
        // content, and publishes the next one through `publish_session_content`
        // behind the room's verdict, not through this parameter.
        ambition_platformer2d::platformer::lifecycle::SessionWorldRef<
            ambition_platformer2d::runtime::PreparedContent,
        >,
        // ⛤ A GUARD TOO, and `Ref` for the same reason as `_room_geometry`
        // above: the note at the call site already says this one is *"no longer
        // handed in"* because a `&mut` there *"would be a second road to the same
        // component"* — and it was still asking for one here.
        ambition_platformer2d::platformer::lifecycle::SessionWorldRef<
            ambition_platformer2d::runtime::PreparedContentIdentity,
        >,
        ResMut<ambition_platformer2d::runtime::ContentEpochSequence>,
        Option<Res<ambition_platformer2d::rollback::RollbackRegistry>>,
        Option<Res<ambition_platformer2d::rollback::RollbackSessionOwnership>>,
    ),
) {
    if candidate.0.is_none() {
        return;
    }

    let (Some(live_room), Some(current_room)) = (primary_room.room(), primary_room.spec()) else {
        return;
    };
    // `pending` stays, so auto-apply applies it when each room has its geometry.
    if let Some((without, _)) = room_roots.iter().find(|(_, has_geometry)| !has_geometry) {
        ldtk_reload.mark_deferred(format!(
            "live room {without} has no geometry yet; the reload applies when it has"
        ));
        return;
    }
    // ⭐ EVERY OTHER LIVE ROOM IS REBUILT TOO. A reload replaces the room set.
    // A live room that it did not rebuild would keep the content of the old
    // generation under the new set's definition of its room. In the order of
    // the live instances, so that two runs stage them in the same order.
    let mut other_rooms: Vec<OtherLiveRoom> = live_rooms
        .live_rooms()
        .filter(|(live, _)| *live != live_room)
        .map(|(live, definition)| OtherLiveRoom {
            live,
            room_id: live_rooms.rooms().spec(definition).id.clone(),
        })
        .collect();
    other_rooms.sort_by_key(|other| other.live);

    let restart_local_ggrs = match local_ggrs_restart_policy(content_identity.4.as_deref().copied())
    {
        Ok(restart) => restart,
        Err(error) => {
            eprintln!("LDtk hot reload rejected: {error}");
            candidate.0 = None;
            ldtk_reload.mark_failed(vec![error.to_owned()]);
            return;
        }
    };

    // the SETTINGS are no longer carried across the reload: the session owner holds the policy,
    // and a content reload does not change it.
    //
    // ⛔⛤ **AND THE RESTART IS THE RELOAD'S LAST UNCONDITIONAL EFFECT, CLOSED
    // 2026-09-15.** This used to call `stop_session_deferred` and insert the
    // marker HERE, before a single root was built. MEASURED: a REFUSED reload
    // left the running game with `session_is_active == false` — the world it was
    // playing intact, and its rollback timeline torn down for a room that does
    // not exist. It travels into the reload as a request now and is inserted
    // behind the publication's verdict with the rest of the effects.
    //
    // ⭐ The deferred stop went with it rather than moving: the `PostUpdate`
    // owner ALREADY stops a live session before releasing ownership, and nothing
    // simulates between this system and that one — `FixedUpdate` runs before
    // `Update`, not between `Update` and `PostUpdate`. Two stops were one
    // authority too many.
    let restart_local_ggrs = restart_local_ggrs.is_some();
    if let Ok(mut cluster_item) = player_q.single_mut() {
        let Some(session_scope) = commands.spawn_scope() else {
            return;
        };
        let candidate_source = match candidate.0.take() {
            Some(Ok(source)) => source,
            Some(Err(errors)) => {
                for error in &errors {
                    eprintln!("LDtk hot reload rejected: {error}");
                }
                ldtk_reload.mark_failed(errors);
                return;
            }
            None => return,
        };
        let mut clusters = cluster_item.as_clusters_mut();
        let snapshot_schema = content_identity
            .3
            .as_deref()
            .cloned()
            .unwrap_or_default()
            .schema_fingerprint();
        // ⛔⛤ `room_set` IS A `SessionWorldRef` NOW, AND THE
        // INSTRUMENT HAD TO BE FIXED BEFORE THE SOURCE COULD BE. It and the LDtk
        // index had stayed
        // `SessionWorldMut` on a pair of parameters this system only READS, for
        // one reason, written down at the time: demoting them would have taken
        // `RoomSet` to ZERO mutable-reach sites in the session-world census while
        // the room publication still replaced it. That is a program bent to keep
        // an instrument's number up — Bevy was told this system takes an
        // exclusive access it does not take, which serialises it against real
        // writers and tells a reader the signature is a writer's.
        // ⇒ The publication's own write is visible now: `apply_world_replacement`
        // spells it `session_world_component_mut_at::<RoomSet>(world, root)`
        // instead of a bare `world.get_mut`, so the census counts the authority
        // rather than this proxy for it.
        let result = reload_ldtk_world_from_disk(
            &mut commands,
            primary_room.rooms(),
            current_room,
            Some(live_room),
            other_rooms,
            &mut clusters,
            tuning.0,
            &room_visuals,
            candidate_source,
            &catalogs.0,
            &catalogs.1,
            &catalogs.2,
            &catalogs.3,
            catalogs.4.as_deref(),
            catalogs.5 .0.as_deref(),
            catalogs.5 .1.as_deref(),
            catalogs.5 .2.as_deref(),
            &content_identity.0,
            // ⚠ `content_identity.1` (the prepared IDENTITY) is no longer handed
            // in: the reload writes it behind the room's verdict now, through the
            // session root, and a `&mut` here would be a second road to the same
            // component. It stays a `SessionWorldMut` at this system's signature
            // because a reload in a session with no prepared content is one this
            // system must not attempt.
            &mut content_identity.2,
            snapshot_schema,
            session_scope,
            restart_local_ggrs,
            &describable,
        );
        match result {
            Ok(active_room) => {
                // ⛔⛤ **STAGED IS NOT APPLIED.** `Ok` here means the reload
                // DECLARED its candidate room and queued its effects; whether
                // that room published is decided later in this same flush. The
                // status the developer reads is written by the reload's own
                // verdict-gated effect, alongside every other effect — marking it
                // applied here reported a REFUSED reload as a successful one, and
                // that is the one message a developer uses to decide whether the
                // world in front of them is the world on disk.
                eprintln!("LDtk hot reload staged for active room '{active_room}'");
            }
            Err(errors) => {
                for error in &errors {
                    eprintln!("LDtk hot reload rejected: {error}");
                }
                ldtk_reload.mark_failed(errors);
            }
        }
    }
    // When no player entity exists, hot-reload is silently skipped.
    // The game always has a player entity during normal play; this
    // branch only fires in unusual teardown states.
}

/// A live room a reload rebuilds after the room of the primary seat.
struct OtherLiveRoom {
    live: world_rooms::LiveRoomInstance,
    room_id: String,
}

/// Stage one later live room of a reload as a held publication, checked
/// against `projected`: the new room set, whose live-room counter has moved
/// past each mint before this room. It promotes nothing; the reload commits
/// or refuses it with the other rooms.
fn stage_held_live_room(
    world: &mut World,
    replaces: world_rooms::LiveRoomInstance,
    plan: &publication::RoomConstructionPlan,
    residents: Vec<(Entity, bool)>,
    projected: world_rooms::RoomSet,
    mints: world_rooms::LiveRoomInstance,
) -> publication::PublicationHandle {
    let mut queue = bevy::ecs::world::CommandQueue::default();
    let publication = {
        let mut commands = Commands::new(&mut queue, world);
        plan.replace_live_world_held(
            &mut commands,
            residents,
            None,
            Some(projected),
            None,
            Some(publication::LiveRoomSuccession::replacing(replaces, mints)),
            Vec::new(),
        )
    };
    queue.apply(world);
    publication
}

/// The violations a room's last verification recorded, for a status line.
fn verification_reasons(world: &World, room: &str) -> Vec<String> {
    world
        .get_resource::<ambition_platformer2d::publication::LastConstructionVerification>()
        .filter(|verification| verification.room_id == room)
        .map(|verification| {
            verification
                .violations
                .iter()
                .map(|v| format!("{v:?}"))
                .chain(verification.projection_violations.iter().map(|v| format!("{v:?}")))
                .chain(verification.staged_violations.iter().map(|v| format!("{v:?}")))
                .collect()
        })
        .unwrap_or_default()
}

#[derive(Resource, Clone, Copy, Debug)]
struct RestartLocalGgrsAfterLdtkReload;

/// Rebind the cheap local baseline after the Update-stage content transaction
/// and its deferred session removal have both committed.
fn restart_local_ggrs_after_hot_reload(world: &mut World) {
    let Some(_restart) = world.remove_resource::<RestartLocalGgrsAfterLdtkReload>() else {
        return;
    };

    #[cfg(feature = "dev_tools")]
    crate::rollback_observatory::reset_for_content_reload(world);
    if ambition_platformer2d::rollback::session_is_active(world) {
        ambition_platformer2d::rollback::stop_session(world);
    }
    // Releasing ownership is the whole of what this path owes: `maintain_local_session` sees no
    // session on the next frame and starts one, with the SAME policy and the SAME frozen seating,
    // because neither of those is what a content reload changed.
    world
        .resource_mut::<ambition_platformer2d::rollback::local_session::LocalSessionOwnership>()
        .release();
    info!("LDtk hot reload released the local GGRS baseline; the session owner will rebase it");
}

struct WorldReloadTransaction {
    /// The provider's candidate world, before it is put into the player's room.
    source: ambition_platformer2d::runtime::PreparedPlatformerSource,
    next_room_set: world_rooms::RoomSet,
    next_spec: world_rooms::RoomSpec,
    safe_player_pos: ae::Vec2,
}

/// Put the provider's candidate world into the player's room and check that it
/// can be played there. Nothing here writes the world.
fn prepare_world_reload_transaction(
    source: ambition_platformer2d::runtime::PreparedPlatformerSource,
    running: &world_rooms::RoomSet,
    current_room_id: &str,
    preserved_pos: ae::Vec2,
    player_size: ae::Vec2,
) -> Result<WorldReloadTransaction, Vec<String>> {
    let mut next_room_set = source.room_set().clone();
    // The reloaded set activates into the room the player is in, so the
    // replacement world is normalized to it (a prepared fact, not `start`).
    if next_room_set.set_activation_by_id(current_room_id).is_none() {
        return Err(vec![format!(
            "the world reload would delete the current room '{current_room_id}'. Move the player elsewhere or restore that room before applying."
        )]);
    }
    let next_spec = next_room_set.activation_spec().clone();

    for warning in next_room_set.layout_warnings() {
        bevy::log::debug!(target: "ambition_platformer2d::room_layout", "world reload: {warning}");
    }
    // A door that the edit made dead. One that the running world has already
    // does not hold back an edit of another place.
    let known = running.dead_exits();
    let hard_errors: Vec<String> =
        next_room_set.dead_exits().into_iter().filter(|exit| !known.contains(exit)).map(|exit| format!("{exit}.")).collect();
    if !hard_errors.is_empty() {
        return Err(hard_errors);
    }

    let safe_player_pos =
        world_rooms::validated_spawn(&next_spec.world, preserved_pos, player_size)
            .ok_or_else(|| vec![format!("Room '{current_room_id}' has no clear space for the player.")])?;
    Ok(WorldReloadTransaction {
        source,
        next_room_set,
        next_spec,
        safe_player_pos,
    })
}

/// The developer asked for a world reload (F11, or auto-apply over a saved
/// file): read the running session's world with its provider's reader, for
/// [`handle_ldtk_hot_reload`] to publish. Exclusive, because a reader reads
/// what its provider needs from the World.
fn read_the_world_reload_candidate(
    world: &mut World,
    mut cursor: Local<bevy::ecs::message::MessageCursor<DeveloperAction>>,
) {
    let mut requested = false;
    let mut toggles = 0_u32;
    if let Some(messages) = world.get_resource::<bevy::ecs::message::Messages<DeveloperAction>>() {
        for action in cursor.read(messages) {
            match action {
                DeveloperAction::ToggleLdtkAutoApply => toggles += 1,
                DeveloperAction::ApplyLdtkReload => requested = true,
                _ => {}
            }
        }
    }
    let Some(mut watch) = world.get_resource_mut::<ambition_platformer2d::dev_tools::WorldSourceHotReload>() else {
        return;
    };
    for _ in 0..toggles {
        watch.auto_apply = !watch.auto_apply;
        watch.last_status = format!(
            "saved edits {}",
            if watch.auto_apply { "enabled" } else { "disabled" }
        );
    }
    if !(requested || (watch.pending && watch.auto_apply)) {
        return;
    }
    let paths = watch.watched();
    if paths.is_empty() {
        eprintln!(
            "world reload asked for but nothing is watched; the active asset profile \
             or the running world's provider has no file to read"
        );
        watch.pending = false;
        return;
    }
    if world.get_resource::<StagedWorldCandidate>().is_some_and(|staged| staged.0.is_some()) {
        return;
    }
    let Some(active) = ambition_platformer2d::platformer::lifecycle::session_world_component::<
        ambition_platformer2d::runtime::PreparedContent,
    >(world)
    .map(|content| content.source().clone()) else {
        return;
    };
    let provider = active.catalogs().world_provider.clone();
    let reader = world
        .get_resource::<ambition_platformer2d::provider::WorldReloadSources>()
        .and_then(|sources| sources.of(&provider))
        .map(|source| source.read);
    let read = match reader {
        Some(read) => read(world, &paths, &active),
        None => Err(vec![format!(
            "the world of `{provider}` states no reload source; restart the game to play an edit"
        )]),
    };
    world.get_resource_or_insert_with(StagedWorldCandidate::default).0 = Some(read);
}

/// The world a reload read, waiting for [`handle_ldtk_hot_reload`].
#[derive(Resource, Default)]
struct StagedWorldCandidate(
    Option<Result<ambition_platformer2d::runtime::PreparedPlatformerSource, Vec<String>>>,
);

/// The watch follows the running session's world provider: it reads that
/// provider's file, or names why there is none.
fn follow_the_running_world(
    content: ambition_platformer2d::platformer::lifecycle::SessionWorldRef<
        ambition_platformer2d::runtime::PreparedContent,
    >,
    sources: Option<Res<ambition_platformer2d::provider::WorldReloadSources>>,
    mut watch: ResMut<ambition_platformer2d::dev_tools::WorldSourceHotReload>,
) {
    let provider = &content.source().catalogs().world_provider;
    if watch.world_provider.as_deref() == Some(provider.as_str()) {
        return;
    }
    let files = sources.as_deref().and_then(|sources| sources.of(provider)).map(|source| source.files.clone()).unwrap_or_default();
    watch.follow(
        provider,
        files,
        format!("world reload inactive: `{provider}` states no world file to watch"),
    );
}

/// ⛔⛤ **THE PARAMETERS THIS NO LONGER TAKES ARE THE POINT OF THE CHANGE.** The
/// player's `MotionModel`, safety and combat state, `DialogState`, the transition
/// cooldown, `DeveloperRuntimeState`, the game assets and the visual-quality
/// budget were all `&mut`/`&` here, and every one of them was written or read
/// BEFORE anyone knew whether the candidate room published. They are reached from
/// the staged closure now, which runs only on this publication's own verdict, so
/// the SIGNATURE no longer claims a reload that has not been verified.
///
/// ⛤ `room_set` IS A SHARED BORROW SINCE 2026-09-18, for the same reason as the
/// list above: this function reads the current room's id off `current_room`, and every
/// write lands in the staged closure on the publication's own verdict. A `&mut`
/// here claimed a write that happens somewhere else. The candidate LDtk index is
/// built from the reloaded project alone, so the live one is not read.
fn reload_ldtk_world_from_disk(
    commands: &mut Commands,
    room_set: &world_rooms::RoomSet,
    // The room the live room is: the one a reload must keep the player in.
    current_room: &world_rooms::RoomSpec,
    live_room: Option<world_rooms::LiveRoomInstance>,
    // The live rooms other than `live_room`. Each is rebuilt from the new set
    // after the first room publishes.
    other_rooms: Vec<OtherLiveRoom>,
    clusters: &mut ae::BodyClustersMut<'_>,
    tuning: ae::MovementTuning,
    room_visuals: &Query<
        (
            Entity,
            Option<&ambition_platformer2d::platformer::lifecycle::RetiredByOwner>,
            Option<&ambition_platformer2d::platformer::lifecycle::InRoomInstance>,
        ),
        RoomResident,
    >,
    // The running provider's world as its file now states it.
    candidate_source: ambition_platformer2d::runtime::PreparedPlatformerSource,
    character_catalog: &ambition_platformer2d::characters::actor::character_catalog::CharacterCatalog,
    placement_lowering: &ambition_platformer2d::construction::placements::PlacementLoweringRegistry,
    content_staging: &ambition_platformer2d::publication::construction::RoomContentStagingRegistry,
    construction_recipes: &ambition_platformer2d::construction::ActorConstructionRegistry,
    // The published controller policies a PLACEMENT may name. NOT part of
    // `SessionMechanics` — no generation freezes them, on any road, which is why
    // the live transition takes them from the App too.
    brain_profiles: Option<
        &ambition_platformer2d::characters::actor::character_catalog::BrainProfileRegistry,
    >,
    // The live generation's FROZEN mechanics — see the construction site below.
    // `Option` because the resource is absent before any generation activates,
    // and that case is a REFUSAL rather than a fallback, exactly as
    // `for_live_session` demands of every other live rebuild road.
    session_mechanics: Option<
        &ambition_platformer2d::construction::mechanics::SessionMechanics,
    >,
    // The cast frozen with them; refused with them when absent.
    session_cast: Option<&ambition_platformer2d::characters::prepared::ActiveSessionCast>,
    // And the boss catalog frozen with them.
    session_bosses: Option<&ambition_platformer2d::boss_encounter::ActiveSessionBosses>,
    prepared_content: &ambition_platformer2d::runtime::PreparedContent,
    epochs: &mut ambition_platformer2d::runtime::ContentEpochSequence,
    snapshot_schema: ambition_platformer2d::runtime::SnapshotSchemaFingerprint,
    session_scope: ambition_platformer2d::platformer::lifecycle::SessionSpawnScope,
    // ⛔ A REQUEST, NOT A DONE DEED. The local rollback baseline is rebased only
    // if the candidate room publishes; see the caller.
    restart_local_ggrs: bool,
    // Whether each later live room can open its transaction, asked before the
    // first room is staged.
    describable: &ambition_platformer2d::platformer::construction::DescribableRooms<'_, '_>,
) -> Result<String, Vec<String>> {
    let current_room_id = current_room.id.clone();
    let preserved_pos = clusters.kinematics.pos;
    let transaction = prepare_world_reload_transaction(
        candidate_source,
        room_set,
        &current_room_id,
        preserved_pos,
        clusters.kinematics.size(),
    )?;

    // The index the candidate installs, when its format has one: it is written
    // to the session behind the publication's verdict, below.
    let candidate_index = transaction.source.installed_ldtk_index().cloned();
    let candidate_source = transaction.source.with_world(
        transaction.next_room_set.clone(),
        RoomGeometry(transaction.next_spec.world.clone()),
    );
    let candidate_content = ambition_platformer2d::provider::prepare_world_replacement_candidate(
        prepared_content,
        candidate_source,
        snapshot_schema,
    )
    .map_err(|error| vec![error.to_string()])?;

    // ⛔⛤ **THE COMMITTED GENERATION IS DECIDED HERE, BEFORE THE ROOM IS
    // PREPARED — IT USED TO BE DECIDED AFTER, AND THE ROOTS PAID FOR IT.**
    //
    // MEASURED 2026-09-13: the plan was prepared against `prepared_content.epoch()`
    // (generation N) and `ActiveContentBinding` was published as N+1 afterwards,
    // so a materially changed reload ended with content N+1 live and every rebuilt
    // root's `TransactionId` naming **N**. `TransactionId` is canonical rollback
    // state and `ConstructionScope::transaction()` is literally
    // `binding ⊗ room ⊗ session`, so that is a provenance discrepancy inside the
    // timeline, not a label.
    //
    // ⚠ **THIS MOVES AN ALLOCATION ABOVE A PREFLIGHT THAT CAN STILL FAIL, AND
    // THAT IS DELIBERATE AND MEASURED.** The rule it relaxes — *"everything above
    // this line is non-mutating"* — protects *"a refused reload changes nothing
    // OBSERVABLE"*. A `ContentEpochSequence` value is not observable:
    // it is NOT rollback-registered, no production code compares epochs with `<`
    // or `>` (they are equality-only identities), and a provider test already
    // calls `with_epoch(ContentEpoch(9))` on a sequence that never allocated 9.
    // ⇒ A refused reload leaves a GAP in the counter, and gaps are already legal.
    let committed_content = if candidate_content.fingerprint() == prepared_content.fingerprint()
        && candidate_content.snapshot_schema() == prepared_content.snapshot_schema()
    {
        // An equivalent reload is not a replacement at all: it publishes the
        // generation already live, so both bindings stay N and nothing below can
        // express a split.
        prepared_content.clone()
    } else {
        candidate_content.with_epoch(epochs.allocate())
    };
    let live_binding = ambition_platformer2d::publication::ActiveContentBinding::content(
        prepared_content.epoch(),
        // ⭐ THE PEER HALF, FROM THE SAME VALUE THAT CARRIES THE EPOCH.
        // `PreparedContent` exposes `epoch()` and `fingerprint()` side by side,
        // so a site that can state the local generation can always state which
        // content it is a generation OF.
        ambition_platformer2d::session::PeerContentIdentity::from_bytes(
            *prepared_content.fingerprint().as_bytes(),
        ),
    );

    // ⛔⛤ **A WORLD-ONLY RELOAD IS NOT A NEW MECHANICAL GENERATION, AND ITS OWN
    // CANDIDATE IDENTITY SAYS SO.** `prepare_world_replacement_candidate` (above)
    // copies every fingerprint section that does not start with `world.` out of
    // the ACTIVE `PreparedContent`, so the candidate published here CLAIMS the
    // live session's cast, sheets, bosses, forced brains and population cap. If
    // the room were then built from whatever the App happens to be holding now,
    // the reload would publish identity A over a world built from mechanics B —
    // exactly the split `SessionMechanics` exists to prevent, since App
    // registries differing from the frozen generation is a SUPPORTED state.
    //
    // ⇒ The mechanics come from the live generation. A mechanical change is a
    // full generation replacement, which recomputes the mechanical sections of
    // the fingerprint and publishes a new `SessionMechanics` with them; it is
    // not something a world reload may smuggle.
    let live_mechanics =
        ambition_platformer2d::construction::mechanics::GenerationMechanics::for_live_session(
            session_mechanics,
            session_cast,
            session_bosses.map(|bosses| bosses as &dyn ambition_platformer2d::construction::RoleRowPlanner),
        )
        .ok_or_else(|| {
            vec![
                "ldtk reload refused: no active generation to rebuild the room from \
                 (SessionMechanics is absent, so the candidate's claim that the \
                 mechanics are unchanged has nothing to be unchanged FROM)"
                    .to_string(),
            ]
        })?;

    let construction = ambition_platformer2d::publication::construction::ActorConstructionContext::for_content_replacement(
        construction_recipes,
        character_catalog,
        &live_mechanics,
        // ⛔ THE WORLD IT IS BEING COMMITTED INTO, which is still N. The
        // boundary compares against this, so the preflight's own generation
        // is not refused as stale by the generation it is introducing —
        // `ActiveContentBinding` is published AFTER the commit, deliberately,
        // and every LATER transaction must state the new one.
        live_binding.0,
        // ⛔ AND THE INCOMING GENERATION — the one this reload is publishing.
        // Every root the plan mints is stamped with it, which is what makes a
        // rebuilt root's `TransactionId` name the content it is actually made
        // of. It equals the live epoch exactly when the reload is equivalent.
        //
        // ⭐ THE TWO ARE INDEPENDENT ONLY HERE, and asking for them by the
        // name `for_content_replacement` is what makes that visible. Three
        // ordinary roads used to reach the same two-binding signature and
        // three of them filled the incoming half wrong.
        ambition_platformer2d::platformer::construction::ContentBinding::content(
            committed_content.epoch(),
            ambition_platformer2d::session::PeerContentIdentity::from_bytes(
                *committed_content.fingerprint().as_bytes(),
            ),
        ),
        brain_profiles,
        // A hot reload replaces the authored content wholesale, so the
        // dispositions of occurrences minted from the OLD definitions say
        // nothing about the new ones. Rebuilt from the records alone.
        None,
    );
    let construction_plan = publication::RoomConstructionPlan::prepare_definition(
        transaction.next_room_set.activation_definition(),
        placement_lowering,
        content_staging,
        // ⛔ THE FROZEN BOSSES, ON THE SAME GROUNDS AS EVERY OTHER MECHANICAL
        // REGISTRY BELOW — and this is what the other two live rebuild roads
        // already pass here (`room_transition/loading.rs`, `session/reset`).
        // This slot fed the App's `Res<BossCatalog>`, so a world-only reload
        // could have built the room's boss FEATURES from the App while its
        // actors came from the generation.
        live_mechanics.bosses(),
        session_scope,
        construction,
    )
    .map_err(|error| vec![error.to_string()])?;

    // ⛔ **ALL THE PLANS, BEFORE THE FIRST ROOM IS STAGED.** A reload with N
    // live rooms is N publications, which are held until every room passed
    // (the queued closure below), so a room refused later refuses them all.
    // Each thing that can fail without the world is still done here, for
    // each live room: a failure refuses the whole reload with the room named
    // before anything is built.
    //
    // ⛔ AND ONE THING THAT FAILS WITH THE WORLD: a live room that two bodies
    // of one identity are in cannot be described, so its transaction cannot
    // open. It is asked here, of the world now. A fault that comes after this
    // question is refused by the hold.
    let mut other_plans = Vec::with_capacity(other_rooms.len());
    for other in &other_rooms {
        describable
            .describe(
                session_scope,
                ambition_platformer2d::platformer::lifecycle::TransactionRooms::only(other.live),
            )
            .map_err(|error| {
                vec![format!(
                    "the live room '{}' (live room {}) cannot be described, so no room was \
                     reloaded: {error}",
                    other.room_id, other.live
                )]
            })?;
        let Some(definition) = transaction.next_room_set.definition_by_id(&other.room_id) else {
            return Err(vec![format!(
                "LDtk reload would delete the live room '{}' (live room {}). Move the \
                 player in it elsewhere or restore that activeArea before applying.",
                other.room_id, other.live
            )]);
        };
        let plan = publication::RoomConstructionPlan::prepare_definition(
            definition,
            placement_lowering,
            content_staging,
            live_mechanics.bosses(),
            session_scope,
            construction,
        )
        .map_err(|error| {
            vec![format!(
                "the live room '{}' (live room {}) cannot be rebuilt from the reloaded \
                 world, so no room was reloaded: {error}",
                other.room_id, other.live
            )]
        })?;
        other_plans.push((other.live, plan));
    }

    // Commit exactly the prepared construction artifact rather than
    // rediscovering spawn decisions here.
    // The residents of the live room being replaced, and no other live room's.
    //
    // ⚠ A resident with no stamp leaves with ANY room (`leaves_with`), so the
    // first room takes it. `claimed` keeps a later room from naming it again.
    let mut claimed = std::collections::BTreeSet::new();
    let mut residents_of = |room: Option<world_rooms::LiveRoomInstance>| {
        let residents: Vec<(Entity, bool)> = room_visuals
            .iter()
            .filter(|(entity, _, stamp)| {
                !claimed.contains(entity)
                    && ambition_platformer2d::platformer::lifecycle::InRoomInstance::leaves_with(
                        *stamp, room,
                    )
            })
            .map(|(entity, physics_entity, _)| (entity, physics_entity.is_some()))
            .collect();
        claimed.extend(residents.iter().map(|(entity, _)| *entity));
        residents
    };
    let outgoing = residents_of(live_room);
    let other_rooms: Vec<(world_rooms::LiveRoomInstance, publication::RoomConstructionPlan, Vec<(Entity, bool)>)> =
        other_plans
            .into_iter()
            .map(|(live, plan)| {
                let residents = residents_of(Some(live));
                (live, plan, residents)
            })
            .collect();
    let active_room = construction_plan.room_id().to_string();
    // ⚠ A hot reload replaces the room SET as well as the active room, which is
    // why `next_rooms` is `Some` here and `None` at the two walk-within-a-set
    // callers. The staged replacement applies the set first and then seats
    // the live room's definition, because the index is into the NEW set.
    // The set each later room is checked against: the new set, with the
    // counter the session holds after the first room mints.
    let mut projected = transaction.next_room_set.clone();
    projected.inherit_live_room_counter(room_set);
    if live_room.is_some() {
        projected.mint_live_room(room_set.next_live_room());
    }
    let publication = construction_plan.replace_live_world_held(
        commands,
        outgoing,
        None,
        Some(transaction.next_room_set),
        // ⚠ A HOT RELOAD RE-SEATS ITS BODY ITSELF, below, with `transit_body` at
        // `TransitVelocity::Keep` — a repair of the body's place in a world it
        // never left, not an arrival through a door. It is NOT an arrival this
        // replacement performs, which is why this stays `None`; it is queued
        // behind the same verdict as the rest of this road's post-commit writes
        // (`ldtk_index`, `prepared_identity`, `prepared_content`).
        None,
        // The rebuilt room is the session's next live room.
        live_room.map(|replaces| {
            publication::LiveRoomSuccession::replacing(replaces, room_set.next_live_room())
        }),
        Vec::new(),
    );
    // ⛔⛤ **THE GENERATION THE SESSION RUNS UNDER MOVES ONLY IF THE ROOM
    // PUBLISHED.** These four writes — the live content binding, the installed
    // LDtk index, and the prepared content and its identity — are the statement
    // *"the session is now this generation"*. Made unconditionally, a REFUSED
    // reload left the session claiming a generation whose room does not exist:
    // the old room's contents running under the new epoch's name, and every
    // later room transaction refused as stale against a binding nothing built.
    //
    // ⚠ **THEY READ THIS PUBLICATION'S OWN VERDICT.** The reload holds the
    // handle `replace_live_world` returned, so the question is *"did MY
    // publication succeed"* rather than *"did the last room with this name"*.
    let candidate_index = candidate_index;
    let committed_content = committed_content;
    let commit_generation = move |world: &mut bevy::prelude::World| {
        use ambition_platformer2d::platformer::lifecycle::session_world_component_mut;
        // ⛔ THE LOCAL ROLLBACK BASELINE IS REBASED ONLY BY A RELOAD THAT
        // HAPPENED. The `PostUpdate` owner stops the live session and releases
        // ownership; the session owner then starts a new one with the same policy
        // and the same frozen seating, because neither is what a content reload
        // changed.
        if restart_local_ggrs {
            world.insert_resource(RestartLocalGgrsAfterLdtkReload);
        }
        // ⛔ ON THE SESSION ROOT. The reload's own generation belongs to the
        // session it reloaded, not to the process — see `ActiveContentBinding`.
        // The content, its identity and its binding move by the one road a
        // running session changes generation by.
        ambition_platformer2d::runtime::publish_session_content(world, committed_content);
        if let (Some(candidate_index), Some(mut index)) = (
            candidate_index,
            session_world_component_mut::<ldtk_world::LdtkRuntimeIndex>(world),
        ) {
            *index = candidate_index;
        }
    };

    // ⛔⛤ **AND SO DOES EVERY OTHER EFFECT OF THIS RELOAD — MOVED BEHIND THE
    // VERDICT 2026-09-14 ON REVIEW.** The body transit, the mechanical transient
    // resets and the presentation spawns all ran unconditionally right here, so a
    // REFUSED candidate left the old room live with the player re-seated, the
    // dialogue closed, combat timers zeroed and the candidate's backdrop already
    // spawned over it. The room's own last-good-world property was intact and the
    // OPERATION's was not.
    //
    // ⚠ **PRESENTATION IS A PROJECTION OF THE PUBLISHED ROOM**, not of the
    // attempt: this reload spawns no presentation. The per-live-room presenters
    // dress the room after it publishes, and a refused candidate never becomes
    // a live room, so nothing dresses it.
    let safe_player_pos = transaction.safe_player_pos;
    let air_jumps = tuning.air_jumps;
    let rehome_and_dress = move |world: &mut bevy::prelude::World| {
        // The repaired placement is a discrete TRANSIT (ADR 0024 authority):
        // momentum kept for a same-spot reload, contacts/attachment reconciled
        // against the replaced geometry.
        let mut bodies = world.query_filtered::<(
            ae::BodyClusterQueryData,
            &mut ae::MotionModel,
            &mut ambition_platformer2d::platformer::safe_position::PlayerSafetyState,
            &mut ambition_platformer2d::characters::actor::BodyCombat,
        ), ambition_platformer2d::platformer::markers::PrimaryPlayerOnly>();
        if let Ok((mut item, mut motion_model, mut safety, mut combat)) = bodies.single_mut(world) {
            let mut clusters = item.as_clusters_mut();
            ae::movement::transit_body(
                &mut motion_model,
                &mut clusters,
                safe_player_pos,
                ae::movement::TransitVelocity::Keep,
            );
            ae::refresh_movement_resources_clusters(
                clusters.abilities,
                &mut *clusters.dash,
                &mut *clusters.jump,
                &mut *clusters.dodge,
                air_jumps,
                // A dev transit re-seats the body somewhere safe; that answers
                // for anything it had committed.
                ae::RecoveryRefresh::Answered,
            );
            safety.last_safe_pos = safe_player_pos;
            combat.hitstop_timer = 0.0;
            combat.hitstun_timer = 0.0;
            combat.recoil_lock_timer = 0.0;
        }
        // The home body of a joined seat stays too: it is owned by the session
        // and not by its room, so the reload does not build it again. Each one
        // moves to a clear place in the new geometry of its own room, as the
        // primary body does in the room the reload published first.
        let others: Vec<(Entity, ae::Vec2, ae::Vec2)> = world
            .query_filtered::<(Entity, &ae::BodyKinematics), (
                With<ambition_platformer2d::platformer::markers::PlayerEntity>,
                Without<ambition_platformer2d::platformer::markers::PrimaryPlayer>,
            )>()
            .iter(world)
            .map(|(body, kinematics)| (body, kinematics.pos, kinematics.size()))
            .collect();
        for (body, at, size) in others {
            let Some(clear) = world_rooms::live_room_spec_of(world, body)
                .and_then(|spec| world_rooms::validated_spawn(&spec.world, at, size))
            else {
                continue;
            };
            if clear.distance(at) < 0.01 {
                continue;
            }
            let mut seated = world.query::<(ae::BodyClusterQueryData, &mut ae::MotionModel)>();
            if let Ok((mut item, mut motion_model)) = seated.get_mut(world, body) {
                ae::movement::transit_body(
                    &mut motion_model,
                    &mut item.as_clusters_mut(),
                    clear,
                    ae::movement::TransitVelocity::Keep,
                );
            }
        }
        #[cfg(feature = "dialogue")]
        if let Some(mut dialogue) =
            world.get_resource_mut::<ambition_platformer2d::dialog::DialogState>()
        {
            dialogue.close();
        }
        if let Some(mut cooldown) = ambition_platformer2d::platformer::lifecycle::session_world_component_mut::<
            ambition_platformer2d::platformer::safe_position::RoomTransitionCooldown,
        >(world) {
            // The dev reload moves the primary player: the primary seat waits.
            cooldown.hold(0, 0.10);
        }
        if let Some(mut dev) = world.get_resource_mut::<DeveloperRuntimeState>() {
            dev.preset_flash = 1.0;
        }

        // The room that published is a live room, so presentation gives it its
        // static visuals, parallax and LDtk levels by itself
        // (`present_live_room_visuals`, `present_live_room_parallax`,
        // `present_ldtk_levels_per_live_room`). Spawning them here too drew the
        // room twice.
    };

    // ⛔⛤ **AND THE DEVELOPER-FACING STATUS IS AN EFFECT LIKE ANY OTHER.** It is
    // the only one a human reads, so a reload that was refused and still said
    // *"world reload applied to 'X' (#3)"* is the failure mode that makes every
    // other guarantee on this road unobservable. It reports THIS publication's
    // verdict, which `settle_publication` returns.
    let status_room = active_room.clone();
    // `refused` names a later room that was refused, with its violations.
    // Then no room was published: the first room is held until each room
    // passed.
    let report_status = move |world: &mut bevy::prelude::World,
                              published: bool,
                              refused: Option<(String, Vec<String>)>| {
        let reasons = verification_reasons(world, &status_room);
        let Some(mut ldtk_reload) = world
            .get_resource_mut::<ambition_platformer2d::dev_tools::WorldSourceHotReload>()
        else {
            return;
        };
        if published {
            ldtk_reload.mark_applied(&status_room);
        } else if let Some((room, reasons)) = refused {
            let mut lines = vec![format!(
                "the live room '{room}' was refused, so no room was reloaded and the \
                 running world is unchanged"
            )];
            lines.extend(reasons);
            ldtk_reload.mark_failed(lines);
        } else {
            let reasons = if reasons.is_empty() {
                vec![format!(
                    "the reload's room '{status_room}' was refused; the running world is unchanged"
                )]
            } else {
                reasons
            };
            ldtk_reload.mark_failed(reasons);
        }
    };

    // ⛔ **ALL THE ROOMS OR NONE.** The first room is held after its check,
    // and each later room is staged and checked against `projected`, the set
    // and counter the session will hold when the rooms before it are
    // committed. Only when every room passed is any room promoted. A room
    // refused anywhere refuses each held room by the refusal road, so the
    // world is not left with some rooms on the new generation and some on
    // the old.
    //
    // ⭐ Queued rather than written: the closure runs when this frame's commands
    // apply, which is after `transaction::close` has recorded the first room's
    // verdict. It is one exclusive call, so no system runs between two rooms.
    commands.queue(move |world: &mut bevy::prelude::World| {
        use ambition_platformer2d::publication as held;
        if !held::publication_is_held(world, publication) {
            held::retire_publication(world, publication);
            report_status(world, false, None);
            return;
        }
        let mut checked = vec![publication];
        let mut refused = None;
        let mut projected = projected;
        for (replaces, plan, residents) in other_rooms {
            let mints = projected.next_live_room();
            let later = stage_held_live_room(world, replaces, &plan, residents, projected.clone(), mints);
            if held::publication_is_held(world, later) {
                projected.mint_live_room(mints);
                checked.push(later);
            } else {
                refused = Some((plan.room_id().to_string(), verification_reasons(world, plan.room_id())));
                held::retire_publication(world, later);
                break;
            }
        }
        if refused.is_some() {
            for publication in checked {
                held::refuse_held_publication(world, publication);
                held::retire_publication(world, publication);
            }
            report_status(world, false, refused);
            return;
        }
        for publication in checked {
            held::commit_held_publication(world, publication);
            held::retire_publication(world, publication);
        }
        // ⛔ THE ROOMS FIRST, THE GENERATION LAST. Each plan states the
        // generation it is committed INTO, which is N for all the rooms of
        // this reload; the live binding moves to N+1 here, one time.
        commit_generation(world);
        rehome_and_dress(world);
        report_status(world, true, None);
    });

    Ok(active_room)
}

#[cfg(test)]
mod hot_reload_session_tests {
    use super::*;
    use ambition_platformer2d::rollback::{RollbackSessionOwnership, SyncTestSettings};

    #[test]
    fn f1_action_toggles_the_app_debug_overlay_both_directions() {
        let bindings = ambition_platformer2d::host::developer_keys::DeveloperHotkeyBindings::default();
        assert_eq!(
            bindings.chord_for(DeveloperAction::ToggleDebugOverlay),
            Some(ambition_platformer2d::host::developer_keys::DeveloperKeyChord::key(KeyCode::F1))
        );

        let mut app = App::new();
        app.add_message::<DeveloperAction>();
        app.init_resource::<DeveloperRuntimeState>();
        app.init_resource::<DeveloperTools>();
        app.add_systems(Update, handle_debug_hotkeys);

        assert!(!app.world().resource::<DeveloperRuntimeState>().debug);
        app.world_mut()
            .write_message(DeveloperAction::ToggleDebugOverlay);
        app.update();
        assert!(app.world().resource::<DeveloperRuntimeState>().debug);

        app.world_mut()
            .write_message(DeveloperAction::ToggleDebugOverlay);
        app.update();
        assert!(!app.world().resource::<DeveloperRuntimeState>().debug);
    }

    #[test]
    fn local_sync_test_reload_returns_to_a_zero_distance_baseline() {
        let restart = local_ggrs_restart_policy(Some(RollbackSessionOwnership::LocalSyncTest {
            owner: ambition_platformer2d::rollback::SyncTestOwner::LocalMaintainer,
            settings: SyncTestSettings {
                check_distance: 6,
                max_prediction_window: 8,
                ..SyncTestSettings::for_players(1)
            },
        }))
        .expect("local developer sessions may be rebased")
        .expect("an active local session needs a replacement");

        assert_eq!(restart.check_distance, 0);
        assert_eq!(restart.max_prediction_window, 8);
    }

    /// A reload must not evict player two.
    ///
    /// The rebase preserved `max_prediction_window` and rebuilt everything else
    /// from `..Default::default()`, whose player count is ONE — so a couch
    /// session of two to four silently became single-player after any LDtk hot
    /// reload, with seats 1..3 keeping their bodies and leaving the rollback
    /// session. `check_distance` going to zero is deliberate (a fresh baseline);
    /// WHO IS PLAYING is not a baseline, it is topology.
    #[test]
    fn a_reload_keeps_every_local_player_in_the_session() {
        let restart = local_ggrs_restart_policy(Some(RollbackSessionOwnership::LocalSyncTest {
            owner: ambition_platformer2d::rollback::SyncTestOwner::LocalMaintainer,
            settings: SyncTestSettings {
                check_distance: 6,
                max_prediction_window: 8,
                players: 4,
            },
        }))
        .expect("local developer sessions may be rebased")
        .expect("an active local session needs a replacement");

        assert_eq!(
            restart.players,
            4,
            "the reload dropped {} of the 4 local players; a couch session must \
             not lose seats to a content reload",
            4 - restart.players
        );
        // And the deliberate reset is still deliberate.
        assert_eq!(restart.check_distance, 0);
    }

    #[test]
    fn external_ggrs_reload_requires_a_coordinated_barrier() {
        let error = local_ggrs_restart_policy(Some(RollbackSessionOwnership::External))
            .expect_err("one peer must not replace an external session");
        assert!(error.contains("coordinated content barrier"));
    }

    #[test]
    fn non_ggrs_reload_needs_no_session_restart() {
        assert_eq!(
            local_ggrs_restart_policy(None).expect("no session is a direct reload"),
            None
        );
    }
}
