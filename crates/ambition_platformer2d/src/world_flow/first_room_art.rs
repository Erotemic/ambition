//! Prepare the first room's local media before session activation.

use std::collections::BTreeMap;
use std::sync::Arc;

use bevy::prelude::{DetectChanges, MessageWriter, Res, ResMut, Resource};

use crate::publication::construction::RoomContentStagingRegistry;
use crate::asset_manager::image_stages::RenderWorldPresent;
use crate::game_shell::PREPARE_FIRST_ROOM_ART_WORK_ID;
use crate::load::{
    LoadCommand, LoadFailure, LoadId, LoadWorkId, LoadWorkState, UnitProgress,
};
use crate::provider::PreparedPlatformerSessions;
use crate::world::rooms::RoomSpec;

use super::room_transition_assets::{
    build_room_asset_manifest, inspect_demanded_characters, inspect_room_asset_manifest,
    room_encounter_characters, selects_the_same_images,
    RoomAssetManifest, RoomResidencyOwners, RoomTransitionAssetContext,
};

/// One published session whose first room's art this host is preparing.
struct FirstRoomArtJob {
    #[cfg(feature = "audio")]
    music: Vec<bevy::prelude::Handle<crate::audio::library::KiraAudioSource>>,
    room: Arc<RoomSpec>,
    /// The room's cast plus the starting character: what the reveal waits to
    /// see REALIZED, not only demanded.
    demanded_characters: Vec<String>,
    manifest: RoomAssetManifest,
    /// The quality the manifest's images were demanded under. A change before
    /// the session's activation is authorized demands the room again (A7).
    selected_under: crate::render::quality::ResolvedVisualQuality,
    /// The answer was a failure, which a reselection does not reopen.
    failed: bool,
    updates: u32,
    /// Updates spent waiting only on GPU uploads, for the completion line.
    waited_on_gpu_updates: u32,
}

/// The jobs in flight, by the transaction that published the session, and the
/// ones already answered — a published record outlives its answer by the
/// frames between `Complete` and activation, and must not be re-asked.
#[derive(Resource, Default)]
pub(crate) struct FirstRoomArtJobs {
    by_load: BTreeMap<LoadId, FirstRoomArtJob>,
    answered: std::collections::BTreeSet<LoadId>,
}

/// Run condition of [`prepare_first_room_art_system`]: a session is
/// published, or a job of one that left the store is still to be dropped.
pub(crate) fn first_room_art_is_owed(
    sessions: Option<Res<PreparedPlatformerSessions>>,
    jobs: Res<FirstRoomArtJobs>,
) -> bool {
    sessions.is_some_and(|sessions| sessions.published().next().is_some())
        || !jobs.by_load.is_empty()
        || !jobs.answered.is_empty()
}

/// Drive `prepare-first-room-art` for every published, not yet activated
/// platformer session.
pub(crate) fn prepare_first_room_art_system(sprite_content: bevy::prelude::Res<crate::sprite_sheet::SpriteContent>,
    sessions: Option<Res<PreparedPlatformerSessions>>,
    content_staging: Option<Res<RoomContentStagingRegistry>>,
    #[cfg(feature = "audio")] backend: Option<Res<crate::audio::AudioBackendState>>,
    #[cfg(feature = "audio")] cycle: Option<Res<crate::time::DayCycle>>,
    #[cfg(feature = "audio")] mut browser: Option<ResMut<crate::audio::web_unlock::BrowserAudioStartup>>,
    #[cfg(feature = "audio")] bank_catalog: Option<Res<crate::audio::bank_asset::SfxBankAssetCatalog>>,
    #[cfg(feature = "audio")] banks: Option<Res<crate::audio::bank_asset::SfxBankResource>>,
    #[cfg(feature = "audio")] failures: Option<Res<crate::audio::bank_asset::FailedSfxBankLoads>>,
    mut jobs: ResMut<FirstRoomArtJobs>,
    loads: Option<Res<crate::load::LoadCoordinator>>,
    mut context: RoomTransitionAssetContext,
    mut commands: MessageWriter<LoadCommand>,
) {
    let Some(sessions) = sessions else {
        return;
    };
    // A record that left the store — activated, retried, or cancelled — takes
    // its job with it; the item's state belongs to a barrier that is gone.
    let live: std::collections::BTreeSet<LoadId> = sessions
        .published()
        .map(|(transaction, _)| transaction.barrier.load_id.clone())
        .collect();
    jobs.by_load.retain(|load_id, _| live.contains(load_id));
    jobs.answered.retain(|load_id| live.contains(load_id));
    // A job whose images were demanded under another quality is demanded again,
    // answered or not, until the session's activation is authorized: a settled
    // answer proves only the images it named.
    let reselected: Vec<(LoadId, bool)> = match context.quality.as_deref() {
        Some(quality) => sessions
            .published()
            .filter_map(|(transaction, prepared)| {
                let load_id = &transaction.barrier.load_id;
                let job = jobs.by_load.get(load_id)?;
                let authorized = loads.as_deref().is_some_and(|loads| {
                    loads.commit_authorized(load_id, &transaction.barrier.barrier_id)
                });
                let room_changed = job.room.id != prepared.opening().active_room_id();
                (!job.failed && !authorized && (room_changed || !selects_the_same_images(&job.selected_under, quality)))
                    .then(|| (load_id.clone(), room_changed))
            })
            .collect(),
        None => Vec::new(),
    };
    // The entry music the old job holds is the same for any quality; it moves
    // to the rebuilt job instead of being dropped and loaded again.
    #[cfg(feature = "audio")]
    let mut carried_music = BTreeMap::new();
    for (load_id, _room_changed) in reselected {
        if let Some(_job) = jobs.by_load.remove(&load_id) {
            #[cfg(feature = "audio")]
            if !_room_changed {
                carried_music.insert(load_id.clone(), _job.music);
            }
        }
        jobs.answered.remove(&load_id);
    }
    let (Some(catalog), Some(asset_server), Some(quality)) = (
        context.catalog.as_deref(),
        context.asset_server.as_deref(),
        context.quality.as_deref(),
    ) else {
        return;
    };
    let empty_registry = Default::default();
    let selection_may_change = live.len() > 1
        || context.assets.as_ref().is_some_and(|assets| assets.is_changed())
        || context.boss_catalog.as_ref().is_some_and(|catalog| catalog.is_changed());

    for (transaction, prepared) in sessions.published() {
        // The cast THIS prepared session froze: its first room is built from
        // it, so its art is demanded from it (not from whatever the App holds).
        let registry = prepared.cast.cast().unwrap_or(&empty_registry);
        let load_id = transaction.barrier.load_id.clone();
        if loads.as_deref().is_some_and(|loads| {
            loads.commit_authorized(&load_id, &transaction.barrier.barrier_id)
        }) {
            continue;
        }
        let was_answered = jobs.answered.contains(&load_id);
        let work_id = LoadWorkId::new(PREPARE_FIRST_ROOM_ART_WORK_ID);
        let source = prepared.opening();
        let job = match jobs.by_load.get_mut(&load_id) {
            Some(job) if job.failed => continue,
            Some(job) => job,
            None if was_answered => continue,
            None => {
                let (Some(assets), Some(layouts), Some(states)) = (
                    context.assets.as_deref_mut(),
                    context.layouts.as_deref_mut(),
                    context.character_load_states.as_deref_mut(),
                ) else {
                    continue;
                };
                let room = source.room_set().activation_spec();
                let mut staged_actor_names: Vec<String> = match content_staging
                    .as_deref()
                    .map(|staging| staging.try_requests_for(room))
                {
                    Some(Ok(requests)) => {
                        super::room_transition_assets::first_room_staged_names(room, requests)
                    }
                    Some(Err(error)) => {
                        commands.write(LoadCommand::SetWorkState {
                            load_id: load_id.clone(),
                            work_id,
                            state: LoadWorkState::Failed(
                                LoadFailure::new(
                                    "The first room's cast could not be staged",
                                    format!("room '{}': content staging failed: {error}", room.id),
                                )
                                .retryable(false),
                            ),
                        });
                        jobs.answered.insert(load_id);
                        continue;
                    }
                    None => Vec::new(),
                };
                // The home body wears the starting character into the room; the
                // room's placements never list the player, and pre-activation
                // there is no body whose `CharacterForm` would ask. Folded into
                // the staged names so ONE list demands it, waits for its
                // realization AND puts its pages in the manifest (a transition
                // re-demands a worn sheet only when it retired one).
                let mut worn: Vec<String> = match source.initial_body() {
                    crate::session::initial_body::InitialBodyPolicy::SpawnCharacter(
                        starting,
                    ) => vec![starting
                        .effective_id(&prepared.report.starting_character)
                        .to_string()],
                    crate::session::initial_body::InitialBodyPolicy::NoInitialBody => {
                        Vec::new()
                    }
                };
                if !worn.is_empty() {
                    context.join_art.include_next_seat(&mut worn, true);
                }
                staged_actor_names.extend(worn.iter().cloned());
                let waves = context.encounter_waves.as_deref();
                staged_actor_names.extend(room_encounter_characters(room, waves));
                let staged_actor_names = super::room_transition_assets::room_character_tokens(room, &staged_actor_names);
                // Whatever an earlier session left realized and this room, the
                // worn body or its neighbours do not own leaves here, before the
                // first reveal — the same ownership rule a room commit applies.
                let room_set = source.room_set();
                let mut claimed: Vec<String> = super::room_transition_assets::residency_claims(
                    context.roster.as_deref(),
                    context.actor_worn.iter(),
                );
                claimed.extend(context.skins.iter().map(|skin| skin.id().to_owned()));
                let owners = RoomResidencyOwners::for_room(
                    room_set,
                    &room_set.activation_definition(),
                    &staged_actor_names,
                    &worn,
                    claimed.iter().map(String::as_str),
                    waves,
                    context.boss_catalog.as_deref(),
                    context.live_bosses.as_deref(),
                );
                let (manifest, demanded_characters) = build_room_asset_manifest(&sprite_content,
                    room,
                    &[],
                    &context.props,
                    &staged_actor_names,
                    assets,
                    catalog,
                    asset_server,
                    layouts,
                    quality,
                    states,
                    registry,
                    &context.authored_sheets,
                    context.boss_catalog.as_deref(),
                    &worn,
                    Some(&owners),
                );
                jobs.by_load
                    .entry(load_id.clone())
                    .or_insert(FirstRoomArtJob {
                        #[cfg(feature = "audio")]
                        music: carried_music.remove(&load_id).unwrap_or_else(|| backend.as_ref().map_or_else(Vec::new, |_| {
                            super::music_preparation::room_music_sources(
                                &prepared.music, room, prepared.bosses.as_ref().map(|bosses| &bosses.0), None,
                                crate::platformer_audio::music::room_phase(cycle.as_deref(), None),
                            ).opening.into_iter().map(|path| asset_server.load(path)).collect()
                        })),
                        room: Arc::new(room.clone()),
                        demanded_characters,
                        manifest,
                        selected_under: quality.clone(),
                        failed: false,
                        updates: 0,
                        waited_on_gpu_updates: 0,
                    })
            }
        };
        let Some(assets) = context.assets.as_deref() else { continue; };
        let selection_changed = selection_may_change && job.manifest.refresh_selection(
            &job.room, &job.demanded_characters, assets, context.boss_catalog.as_deref(),
        );
        let mut readiness = inspect_room_asset_manifest(
            asset_server,
            context.images.as_deref(),
            RenderWorldPresent::from_option(context.render_world.as_deref()),
            context.prepared_here.as_deref(),
            &job.manifest,
        );
        inspect_demanded_characters(
            &job.demanded_characters,
            assets,
            context.character_load_states.as_deref(),
            &mut readiness,
        );

        #[cfg(feature = "audio")]
        let mut missing_music: Vec<String> = Vec::new();
        #[cfg(feature = "audio")]
        for handle in &job.music {
            if browser.as_ref().is_some_and(|state| state.skip_music) {
                break;
            }
            let label = handle.path().map_or_else(|| "entry music".to_string(),
                |path| format!("entry music {path}"));
            readiness.total += 1;
            match asset_server.get_load_state(handle.id()) {
                Some(bevy::asset::LoadState::Loaded) => readiness.settled += 1,
                // The game runs without its music (a checkout with no
                // generated songs). A room without a song opens in silence.
                Some(bevy::asset::LoadState::Failed(error)) => {
                    readiness.settled += 1;
                    if let Some(state) = browser.as_deref_mut() {
                        state.music_pending = true;
                        state.failed = true;
                        if let Some(path) = handle.path().filter(|_| state.retry) {
                            asset_server.reload(path.clone());
                        }
                    }
                    missing_music.push(format!("{label}: {error}"));
                }
                _ => {
                    if let Some(state) = browser.as_deref_mut() {
                        state.music_pending = true;
                    }
                    readiness.pending.push(label);
                }
            }
        }
        #[cfg(feature = "audio")]
        if let Some(state) = browser.as_deref_mut().filter(|_| !was_answered && readiness.failed.is_empty()) {
            let provider = prepared.music.provider_id.as_str();
            let bank = bank_catalog.as_ref().and_then(|catalog| {
                catalog.iter().find(|(id, _)| *id == provider)
            });
            if let Some((_, path)) = bank.filter(|_| !state.skip_effects
                && !banks.as_ref().is_some_and(|banks| banks.provider(provider).is_some()))
            {
                state.bank_pending = true;
                if failures.as_ref().is_some_and(|failures| failures.failed(provider)) {
                    state.failed = true;
                    if state.retry {
                        asset_server.reload(path.to_owned());
                    }
                }
            }
            let needs_device = !state.skip_music || !state.skip_effects;
            if state.music_pending || state.bank_pending || (needs_device && !state.running) {
                state.waiting = true;
                readiness.total += 1;
                readiness.pending.push("browser audio".into());
            }
        }
        if was_answered && !selection_changed && readiness.is_ready() {
            continue;
        }
        job.updates = job.updates.saturating_add(1);
        let state = if !readiness.failed.is_empty() {
            // The screen shows the title only. This line is where a phone
            // (`adb logcat`) says which asset it was.
            bevy::log::error!(
                "[first-room-art] room '{}' refused: failed {}",
                job.room.id,
                readiness.failed.join(", ")
            );
            LoadWorkState::Failed(
                LoadFailure::new(
                    "A required asset for the first room failed to load",
                    format!(
                        "room '{}': failed {}",
                        job.room.id,
                        readiness.failed.join(", ")
                    ),
                )
                .retryable(false),
            )
        } else if readiness.is_ready() {
            #[cfg(feature = "audio")]
            if !missing_music.is_empty() {
                bevy::log::warn!(
                    "[first-room-art] room '{}' opens without {}",
                    job.room.id,
                    missing_music.join(", ")
                );
            }
            bevy::log::info!(
                "[first-room-art] room '{}' ready after {} updates ({} of them waiting only on \
                 GPU uploads): {} assets, {} characters",
                job.room.id,
                job.updates,
                job.waited_on_gpu_updates,
                readiness.total,
                job.demanded_characters.len(),
            );
            LoadWorkState::Complete
        } else {
            if readiness
                .pending
                .iter()
                .all(|label| label.ends_with("(gpu upload)"))
            {
                job.waited_on_gpu_updates = job.waited_on_gpu_updates.saturating_add(1);
            }
            LoadWorkState::Running {
                progress: Some(UnitProgress::new(
                    readiness.settled as f32,
                    readiness.total.max(1) as f32,
                )),
            }
        };
        let failed = matches!(state, LoadWorkState::Failed(_));
        job.failed = failed;
        let done = state.is_complete() || failed;
        commands.write(LoadCommand::SetWorkState {
            load_id: load_id.clone(),
            work_id,
            state,
        });
        if done {
            // Hold the entry music until the session adopts its playback handle.
            jobs.answered.insert(load_id);
        } else if was_answered {
            jobs.answered.remove(&load_id);
        }
    }
}
