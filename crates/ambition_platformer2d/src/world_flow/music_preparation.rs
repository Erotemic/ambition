//! Prepare music for incoming, live, and selected neighboring rooms.

use std::collections::{BTreeMap, BTreeSet};

use bevy::prelude::*;

use crate::audio::{
    catalog::PreparedMusicCatalog, cue_program::PreparedMusicCues, library::KiraAudioSource,
    music::AdaptiveMusicCatalogRegistry, selection::ActiveAudioSelection,
};
use crate::boss_encounter::{BossCatalog, BossSpecRoster};
use crate::platformer::lifecycle::SessionWorldRef;
use crate::world::rooms::RoomSpec;

#[derive(Default)]
pub(super) struct RoomMusicSources {
    pub opening: BTreeSet<String>,
    anticipated: BTreeSet<String>,
}

impl RoomMusicSources {
    fn track(catalog: &PreparedMusicCatalog, id: &str) -> Option<String> {
        catalog
            .music
            .as_ref()?
            .track(id)
            .map(|track| track.resolved_asset_path())
    }

    fn state_sources(catalog: &PreparedMusicCues, cue: &str, state: &str) -> Self {
        let mut sources = Self::default();
        if let Some((cue, state)) = catalog
            .cue(cue)
            .and_then(|cue| cue.state(state).map(|state| (cue, state)))
        {
            let section = cue.section(&state.section_id).expect("prepared section");
            sources
                .opening
                .extend(section.sources.iter().map(|source| source.path.clone()));
            if let Some(next) = state.next_state.as_deref().and_then(|id| cue.state(id)) {
                let section = cue
                    .section(&next.section_id)
                    .expect("prepared continuation");
                sources
                    .anticipated
                    .extend(section.sources.iter().map(|source| source.path.clone()));
            }
        }
        sources
    }

    fn anticipate(&mut self, other: Self) {
        self.anticipated.extend(other.opening);
        self.anticipated.extend(other.anticipated);
    }

    fn paths(&self) -> impl Iterator<Item = &str> {
        self.opening
            .iter()
            .chain(&self.anticipated)
            .map(String::as_str)
    }
}

fn entry_sources(
    catalog: &PreparedMusicCatalog,
    room_id: &str,
    room_track: Option<&str>,
    phase: Option<&str>,
) -> RoomMusicSources {
    let cues = catalog.cues.as_ref();
    let binding = cues.and_then(|cues| cues.binding_for_room(room_id));
    if let Some((cues, binding)) = cues.zip(binding) {
        let mut sources = RoomMusicSources::state_sources(
            cues,
            &binding.cue_id,
            binding.entry_state.as_deref().unwrap_or(&binding.state),
        );
        if binding.entry_state.is_some() {
            sources.anticipate(RoomMusicSources::state_sources(
                cues,
                &binding.cue_id,
                &binding.state,
            ));
        }
        // A flag or a guard can change the state while the room is live.
        for state in binding.other_states() {
            sources.anticipate(RoomMusicSources::state_sources(cues, &binding.cue_id, state));
        }
        sources
    } else {
        let track = |phase: Option<&str>| {
            cues.zip(phase)
                .and_then(|(cues, phase)| cues.room_phase_track(room_id, phase))
                .or(room_track)
                .and_then(|id| RoomMusicSources::track(catalog, id))
                .or_else(|| {
                    let music = catalog.music.as_ref()?;
                    RoomMusicSources::track(catalog, &music.default_track)
                })
        };
        let mut sources = RoomMusicSources {
            opening: track(phase).into_iter().collect(),
            ..Default::default()
        };
        if cues.is_some_and(|cues| cues.room_follows_the_day(room_id)) {
            let phases = crate::time::DayPhase::ALL;
            if let Some(index) = phases.iter().position(|p| Some(p.key()) == phase) {
                let next = phases[(index + 1) % phases.len()];
                sources.anticipated.extend(track(Some(next.key())));
            }
        }
        sources
    }
}

/// A host that knows the opening room can start its music load at the title.
#[derive(Resource)]
pub struct TitleRoomMusic {
    pub provider_id: String,
    pub room_id: String,
    pub track: Option<String>,
}

pub(super) fn prepare_title_music(
    title: Option<Res<TitleRoomMusic>>,
    registry: Option<Res<crate::audio::catalog::AudioCatalogRegistry>>,
    catalogs: Option<Res<AdaptiveMusicCatalogRegistry>>,
    cycle: Option<Res<crate::time::DayCycle>>,
    mut preparation: ResMut<RoomMusicPreparation>,
) {
    let Some(title) = title else { return };
    let provider = title.provider_id.as_str();
    let catalog = PreparedMusicCatalog {
        provider_id: title.provider_id.clone(),
        music: registry.and_then(|r| r.music_for(provider).cloned()),
        cues: catalogs.and_then(|r| r.catalog_for(provider).cloned()),
    };
    let phase = crate::platformer_audio::music::room_phase(cycle.as_deref(), None);
    preparation.title = entry_sources(&catalog, &title.room_id, title.track.as_deref(), phase).opening;
}

pub(super) fn room_music_sources(
    catalog: &PreparedMusicCatalog,
    room: &RoomSpec,
    // `None` in a composition without the boss domain: its rooms place no boss.
    bosses: Option<&BossCatalog>,
    waves: Option<&crate::encounter::EncounterWaveBook>,
    phase: Option<&str>,
) -> RoomMusicSources {
    let cues = catalog.cues.as_ref();
    let mut sources = entry_sources(catalog, &room.id, room.metadata.music_track.as_deref(), phase);
    // A place in the room with music of its own is a walk away.
    sources.anticipated.extend(
        room.look_zones
            .iter()
            .filter_map(|zone| RoomMusicSources::track(catalog, zone.music_track.as_deref()?)),
    );
    let states = room.look_zones.iter().filter_map(|zone| crate::world::rooms::cue_state(zone.music_track.as_deref()?));
    for (cues, (cue, state)) in states.filter_map(|named| Some((cues?, named))) {
        sources.anticipate(RoomMusicSources::state_sources(cues, cue, state));
    }
    // A sting (a death, a flag) cuts in at once wherever the game claims it,
    // and the hold it plays over is as long as the cue. They are few and short.
    sources.anticipated.extend(
        catalog.music.iter().flat_map(|music| &music.tracks)
            .filter(|track| track.one_shot)
            .map(|track| track.resolved_asset_path()),
    );
    let mut fight = |adaptive: Option<(&str, &str)>, track: &str| {
        if let Some(path) = room
            .metadata
            .fight_music_track
            .as_deref()
            .and_then(|id| RoomMusicSources::track(catalog, id))
        {
            sources.anticipated.insert(path);
        } else if let Some((cues, (cue, state))) = cues.zip(adaptive) {
            sources.anticipate(RoomMusicSources::state_sources(cues, cue, state));
        } else if let Some((cues, binding, state)) =
            cues.and_then(|cues| {
                let binding = cues.binding_for_room(&room.id)?;
                binding
                    .fight_state
                    .as_deref()
                    .map(|state| (cues, binding, state))
            })
        {
            sources.anticipate(RoomMusicSources::state_sources(
                cues,
                &binding.cue_id,
                state,
            ));
        } else if let Some(path) = RoomMusicSources::track(catalog, track) {
            sources.anticipated.insert(path);
        }
    };
    for (boss, bosses) in room.boss_spawns.iter().filter_map(|boss| Some((boss, bosses?))) {
        let behavior = crate::boss_encounter::behavior::authored_boss_behavior(
            bosses,
            &boss.name,
            &boss.payload.brain,
        );
        let seed = bosses
            .encounter(&behavior.id)
            .cloned()
            .unwrap_or_else(crate::boss_encounter::BossEncounterSpec::gradient_sentinel);
        let binding = cues.and_then(|cues| cues.binding_for_boss(&behavior.id));
        for (phase, track) in [("Intro", &seed.music_intro), ("Phase1", &seed.music_phase1)] {
            fight(
                binding.and_then(|binding| {
                    binding
                        .state_in(phase)
                        .map(|state| (binding.cue_id.as_str(), state))
                }),
                track,
            );
        }
    }
    for encounter in crate::engine_preset::room_wave_encounters(room, waves)
    {
        let binding = cues.and_then(|cues| cues.binding_for_encounter(&encounter.id));
        fight(
            binding.map(|binding| (binding.cue_id.as_str(), binding.starting_state.as_str())),
            &encounter.music_track,
        );
        if let Some((binding, state)) =
            binding.and_then(|binding| binding.wave_states.first().map(|state| (binding, state)))
        {
            fight(Some((&binding.cue_id, state)), &encounter.music_track);
        }
    }
    sources
}

#[derive(Resource, Default)]
pub(super) struct RoomMusicPreparation {
    title: BTreeSet<String>,
    incoming: BTreeMap<crate::load::LoadId, (String, RoomMusicSources)>,
    rooms: BTreeMap<String, RoomMusicSources>,
    phase: Option<String>,
    sources: BTreeMap<String, Handle<KiraAudioSource>>,
}

impl RoomMusicPreparation {
    fn reconcile(&mut self, wanted: BTreeSet<String>, server: &AssetServer) {
        self.sources.retain(|path, _| wanted.contains(path));
        for path in wanted {
            self.sources
                .entry(path.clone())
                .or_insert_with(|| server.load(path));
        }
    }
}

pub(super) fn prepare_room_music(
    sessions: Option<Res<crate::provider::PreparedPlatformerSessions>>,
    rooms: Option<crate::world::rooms::LiveRoomSpecs>,
    frozen: Option<SessionWorldRef<PreparedMusicCatalog>>,
    // The boss catalog the running session was frozen with.
    session_bosses: Option<Res<crate::boss_encounter::ActiveSessionBosses>>,
    // Absent in a composition without the boss domain.
    bosses: Option<Res<BossCatalog>>,
    waves: Option<Res<crate::encounter::EncounterWaveBook>>,
    prefetch: Res<super::room_transition_assets::RoomPreparationPrefetchState>,
    transition: Option<Res<crate::runtime::room_transition::RoomTransitionLoadState>>,
    selection: Option<Res<ActiveAudioSelection>>,
    catalogs: Option<Res<AdaptiveMusicCatalogRegistry>>,
    day: Option<Res<crate::time::DayClock>>,
    cycle: Option<Res<crate::time::DayCycle>>,
    server: Option<Res<AssetServer>>,
    // A composition that installs no audio backend never initialises the
    // audio asset type, and the server panics on a load of an uninitialised
    // type. With no audio there is nothing to keep warm.
    audio_sources: Option<Res<Assets<KiraAudioSource>>>,
    mut preparation: ResMut<RoomMusicPreparation>,
    mut direct: Local<Option<PreparedMusicCatalog>>,
) {
    let Some(server) = server else { return };
    if audio_sources.is_none() {
        return;
    }
    let phase = crate::platformer_audio::music::room_phase(cycle.as_deref(), day.as_deref());
    let phase_changed = preparation.phase.as_deref() != phase;
    if phase_changed || cycle.as_ref().is_some_and(|cycle| cycle.is_changed()) || waves.as_ref().is_some_and(|waves| waves.is_changed()) {
        preparation.incoming.clear();
        preparation.rooms.clear();
        preparation.phase = phase.map(str::to_owned);
    }
    if sessions
        .as_ref()
        .is_some_and(|sessions| sessions.is_changed())
    {
        preparation.incoming.clear();
    }
    let mut pending = BTreeSet::new();
    let mut wanted = BTreeSet::new();
    if let Some(sessions) = sessions {
        for (transaction, prepared) in sessions.published() {
            let load = transaction.barrier.load_id.clone();
            pending.insert(load.clone());
            let room = prepared.opening().room_set().activation_spec();
            if preparation.incoming.get(&load).is_some_and(|(id, _)| id != &room.id) {
                preparation.incoming.remove(&load);
            }
            let (_, sources) = preparation.incoming.entry(load).or_insert_with(|| {
                (room.id.clone(), room_music_sources(
                    &prepared.music,
                    room,
                    prepared.bosses.as_ref().map(|bosses| &bosses.0),
                    waves.as_deref(),
                    crate::platformer_audio::music::room_phase(cycle.as_deref(), None),
                ))
            });
            wanted.extend(sources.paths().map(str::to_owned));
        }
    }
    preparation
        .incoming
        .retain(|load, _| pending.contains(load));
    let mut direct_changed = false;
    if let Some(selection) = selection
        .as_ref()
        .filter(|selection| selection.owner() == Some(crate::sfx::AudioContextOwner::Direct))
    {
        if direct.is_none()
            || selection.is_changed()
            || catalogs
                .as_ref()
                .is_some_and(|catalogs| catalogs.is_changed())
        {
            direct_changed = true;
            *direct = selection
                .provider_id()
                .map(|provider| PreparedMusicCatalog {
                    provider_id: provider.into(),
                    music: selection.music().cloned(),
                    cues: catalogs
                        .as_deref()
                        .and_then(|catalogs| catalogs.catalog_for(provider))
                        .cloned(),
                });
        }
    } else {
        direct_changed = direct.is_some();
        *direct = None;
    }
    if direct_changed
        || frozen
            .as_deref()
            .is_some_and(|catalog| catalog.is_changed())
        || rooms.as_ref().is_some_and(|rooms| rooms.set_is_changed())
        || session_bosses
            .as_ref()
            .is_some_and(|session_bosses| session_bosses.is_changed())
        || (frozen.is_none() && bosses.as_ref().is_some_and(|bosses| bosses.is_changed()))
    {
        preparation.rooms.clear();
    }
    let catalog = frozen
        .as_deref()
        .map(|catalog| &**catalog)
        .or(direct.as_ref());
    let bosses = if frozen.is_some() {
        session_bosses.as_deref().map(|session_bosses| &session_bosses.0)
    } else {
        bosses.as_deref()
    };
    let mut resident = BTreeSet::new();
    if let Some((rooms, catalog)) = rooms.as_ref().zip(catalog) {
        // The live rooms, the prefetched targets and the crossing's target,
        // by address. A room already prepared is not resolved again, so a
        // room a source resolves is generated once, not on every frame.
        let mut known: std::collections::BTreeMap<String, Option<crate::world::rooms::LiveRoomDefinition>> = rooms
            .live_definitions()
            .map(|definition| (definition.id().to_string(), Some(definition.clone())))
            .collect();
        for id in &prefetch.selected_targets {
            known.entry(id.clone()).or_insert(None);
        }
        if let Some(target) = transition
            .as_deref()
            .and_then(|transition| transition.active.as_ref())
            .and_then(|active| active.target_room.as_ref())
        {
            known.insert(target.id().to_string(), Some(target.clone()));
        }
        for (id, definition) in known {
            if !preparation.rooms.contains_key(&id) {
                let Some(definition) = definition.or_else(|| rooms.rooms().resolve(&id).ok()) else {
                    continue;
                };
                let sources = room_music_sources(catalog, definition.spec(), bosses, waves.as_deref(), phase);
                preparation.rooms.insert(id.clone(), sources);
            }
            resident.insert(id.clone());
            wanted.extend(preparation.rooms[&id].paths().map(str::to_owned));
        }
    }
    preparation.rooms.retain(|room, _| resident.contains(room));
    if preparation.incoming.is_empty() && preparation.rooms.is_empty() {
        wanted.extend(preparation.title.iter().cloned());
    }
    preparation.reconcile(wanted, &server);
}

#[cfg(test)]
mod tests;
