//! Sustained (looping) SFX: a cue held under a key until it is stopped.
//!
//! A loop is accepted exactly as a one-shot is ([`SfxSourceResolver`]), then
//! played `looped()` on the SFX channel with a handle kept under its
//! [`SfxLoopKey`], so a later request can stop it with a fade.
//!
//! Holding is idempotent and restated by its emitter each frame it is wanted,
//! so the cases that silence a loop without a `Stop` heal themselves: the SFX
//! channel is stopped on an audio-context change, and the next hold starts the
//! loop again. A loop whose owner is no longer the live context is stopped
//! here, so the end of a session never leaves one running.

use std::collections::BTreeMap;

use ambition_sfx::{OwnedSfxLoopMessage, SfxId, SfxLoopKey, SfxLoopRequest};
use bevy::ecs::message::Messages;
use bevy::prelude::{MessageReader, Res, ResMut, Resource};
use bevy_kira_audio::prelude::{
    AudioControl, PlaybackState,
};

use crate::bank_asset::SfxSourceResolver;

/// The fade a loop gets when its context ends under it.
const CONTEXT_END_FADE_SECS: f32 = 0.25;

/// One held loop.
#[derive(Clone, Debug)]
pub struct HeldSfxLoop {
    pub id: SfxId,
    pub source: ambition_sfx::PresentationSourceId,
    pub voice: crate::spatial::SfxVoice,
}

/// The loops playing now, by key.
#[derive(Resource, Default, Debug)]
pub struct SfxLoopPlayback {
    pub(crate) held: BTreeMap<SfxLoopKey, HeldSfxLoop>,
    pub(crate) fading: Vec<crate::spatial::SfxVoice>,
    /// Loops started (or restarted) since the app began: a stable diagnostic.
    pub started: u64,
}

impl SfxLoopPlayback {
    pub fn held(&self, key: SfxLoopKey) -> Option<&HeldSfxLoop> {
        self.held.get(&key)
    }

    pub fn len(&self) -> usize {
        self.held.len()
    }

    pub fn is_empty(&self) -> bool {
        self.held.is_empty()
    }

    pub fn has_voices(&self) -> bool {
        !self.held.is_empty() || !self.fading.is_empty()
    }
}

/// Run condition of [`audio_play_sfx_loops`]: a request waits, or a loop is held.
pub fn a_loop_request_waits_or_a_loop_is_held(
    messages: Option<Res<Messages<OwnedSfxLoopMessage>>>,
    loops: Res<SfxLoopPlayback>,
) -> bool {
    messages.is_some_and(|messages| !messages.is_empty()) || !loops.is_empty()
}

impl SfxLoopPlayback {
    fn stop(&mut self, mut held: HeldSfxLoop, fade: f32, now: std::time::Duration) {
        held.voice.request_stop(fade, now);
        self.fading.push(held.voice);
    }
}

pub fn audio_play_sfx_loops(
    mut messages: MessageReader<OwnedSfxLoopMessage>,
    mut resolver: SfxSourceResolver,
    output: crate::spatial::SfxVoiceOutput,
    mut loops: ResMut<SfxLoopPlayback>,
) {
    // A loop of a context that is no longer live ends with it.
    let ended: Vec<SfxLoopKey> = loops
        .held
        .iter()
        .filter(|(_, held)| {
            !resolver
                .selection()
                .accepts_request_owner(Some(held.voice.owner))
        })
        .map(|(key, _)| *key)
        .collect();
    for key in ended {
        if let Some(held) = loops.held.remove(&key) {
            loops.stop(held, CONTEXT_END_FADE_SECS, output.now());
        }
    }

    for owned in messages.read() {
        match owned.request {
            SfxLoopRequest::Hold {
                key,
                id,
                emitter,
                fade_in_secs,
            } => {
                if let Some(held) = loops.held.get_mut(&key) {
                    // Stopped under us (the channel stops on a context change).
                    let silenced = held.voice.instance().is_some_and(|handle| {
                        output.channel.state(handle) == PlaybackState::Stopped
                    });
                    if held.id == id
                        && held.source == owned.source
                        && owned.owner == Some(held.voice.owner)
                        && !silenced
                    {
                        held.voice.emitter = emitter;
                        continue;
                    }
                }
                let Some(accepted) = resolver.accept(owned.owner, &owned.source, id) else {
                    continue;
                };
                if let Some(held) = loops.held.remove(&key) {
                    loops.stop(held, fade_in_secs, output.now());
                }
                let duration = resolver.duration(&accepted.resolved.handle);
                let voice = output.start(
                    accepted.owner,
                    accepted.resolved.handle,
                    emitter,
                    duration,
                    Some(fade_in_secs),
                    1.0,
                    1.0,
                );
                loops.held.insert(
                    key,
                    HeldSfxLoop {
                        id,
                        source: owned.source.clone(),
                        voice,
                    },
                );
                loops.started = loops.started.saturating_add(1);
            }
            SfxLoopRequest::Stop { key, fade_out_secs } => {
                if !resolver.selection().accepts_request_owner(owned.owner) {
                    continue;
                }
                if !loops
                    .held
                    .get(&key)
                    .is_some_and(|held| held.source == owned.source)
                {
                    continue;
                }
                if let Some(held) = loops.held.remove(&key) {
                    loops.stop(held, fade_out_secs, output.now());
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use ambition_sfx::{AudioContextOwner, OwnedSfxLoopMessage, SfxId, SfxLoopKey, SfxLoopRequest};
    use bevy::asset::{AssetApp, AssetPlugin};
    use bevy::prelude::{App, MinimalPlugins, Update};
    use bevy_kira_audio::prelude::{AudioChannel, AudioInstance, AudioSource as KiraAudioSource};

    use super::{audio_play_sfx_loops, SfxLoopPlayback};
    use crate::bank_asset::SfxBankAssetPlugin;
    use crate::library::SfxChannel;
    use crate::output::AudioOutputMode;
    use crate::selection::ActiveAudioSelection;
    use crate::spec::{SfxRegistry, SfxSpec, WaveformSpec};

    const HUM: &str = "fixture.hum";
    const KEY: SfxLoopKey = SfxLoopKey(7);

    fn select(app: &mut App, owner: u64) {
        let registry = SfxRegistry {
            silent: Vec::new(),
            variation: Default::default(),
            sample_rate: 44_100,
            sfx: vec![SfxSpec {
                cue: None,
                id: Some(HUM.into()),
                waveform: Some(WaveformSpec::Sine),
                sample: None,
                frequency: 110.0,
                frequency_end: 110.0,
                duration: 0.5,
                volume: 0.5,
                attack: 0.0,
                release: 0.02,
                noise: 0.0,
            }],
        };
        let mut selection = ActiveAudioSelection::default();
        selection.select_gameplay(owner, "fixture", None, Some(registry), BTreeSet::new());
        app.insert_resource(selection);
    }

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(AssetPlugin::default())
            .add_plugins(SfxBankAssetPlugin)
            .init_asset::<KiraAudioSource>()
            .init_asset::<AudioInstance>()
            .insert_resource(AudioChannel::<SfxChannel>::default())
            .insert_resource(AudioOutputMode::Recording)
            .add_message::<OwnedSfxLoopMessage>()
            .init_resource::<SfxLoopPlayback>()
            .add_systems(Update, audio_play_sfx_loops);
        select(&mut app, 1);
        app
    }

    fn send(app: &mut App, owner: u64, request: SfxLoopRequest) {
        app.world_mut().write_message(OwnedSfxLoopMessage {
            owner: Some(AudioContextOwner::Gameplay(owner)),
            source: "fixture".into(),
            request,
        });
    }

    fn hold(app: &mut App, owner: u64) {
        send(
            app,
            owner,
            SfxLoopRequest::Hold {
                key: KEY,
                id: SfxId::new(HUM),
                fade_in_secs: 1.0,
                emitter: ambition_sfx::SfxEmitter::Global,
            },
        );
    }

    /// A hold restated every frame starts its loop once; a stop ends it.
    #[test]
    fn a_held_loop_starts_once_and_a_stop_ends_it() {
        let mut app = app();
        for _ in 0..3 {
            hold(&mut app, 1);
            app.update();
        }
        let loops = app.world().resource::<SfxLoopPlayback>();
        assert_eq!(loops.held(KEY).map(|held| held.id), Some(SfxId::new(HUM)));
        assert_eq!(
            loops.started, 1,
            "restating a hold does not start a second loop"
        );

        send(
            &mut app,
            1,
            SfxLoopRequest::Stop {
                key: KEY,
                fade_out_secs: 0.5,
            },
        );
        app.update();
        assert!(app.world().resource::<SfxLoopPlayback>().is_empty());
    }

    /// A loop whose session ended is stopped, even though its emitter (which
    /// ran in that session) never sent a stop; and a hold from that ended
    /// session is refused.
    #[test]
    fn a_loop_ends_with_its_audio_context() {
        let mut app = app();
        hold(&mut app, 1);
        app.update();
        assert!(!app.world().resource::<SfxLoopPlayback>().is_empty());

        select(&mut app, 2);
        hold(&mut app, 1);
        app.update();
        assert!(
            app.world().resource::<SfxLoopPlayback>().is_empty(),
            "the ended session's loop is gone"
        );
    }
    #[test]
    fn a_quiet_landing_keeps_its_strength_as_the_listener_moves() {
        use crate::{audio_play_sfx_messages, spatial::{SfxOneShots, update_sfx_attenuation}};
        use ambition_sfx::{OwnedSfxMessage, SfxListeners, SfxMessage};
        use bevy::{prelude::{IntoScheduleConfigs, Vec2}, time::TimeUpdateStrategy};
        let mut app = app();
        let registry = SfxRegistry {
            silent: Vec::new(),
            variation: Default::default(),
            sample_rate: 44_100,
            sfx: vec![SfxSpec {
                cue: Some(crate::spec::SoundCueKey::Land), id: None,
                waveform: Some(WaveformSpec::Sine),
                sample: None, frequency: 110.0, frequency_end: 90.0,
                duration: 0.5, volume: 0.5, attack: 0.0, release: 0.02, noise: 0.0,
            }],
        };
        app.world_mut().resource_mut::<ActiveAudioSelection>()
            .select_gameplay(1, "fixture", None, Some(registry), BTreeSet::new());
        app.insert_resource(TimeUpdateStrategy::ManualDuration(std::time::Duration::from_millis(16)));
        app.add_message::<OwnedSfxMessage>();
        app.add_systems(Update, audio_play_sfx_messages.before(audio_play_sfx_loops));
        app.add_systems(Update, update_sfx_attenuation.after(audio_play_sfx_loops));
        app.world_mut().resource_mut::<SfxListeners>().0 = vec![Vec2::ZERO];
        app.world_mut().write_message(OwnedSfxMessage {
            group: None,
            owner: Some(AudioContextOwner::Gameplay(1)), source: "fixture".into(),
            request: SfxMessage::Land { pos: Vec2::ZERO, strength: 0.1 },
            space: None,
        });
        app.update();
        let gain = |app: &App| app.world().resource::<SfxOneShots>().voices[0].gain;
        assert!((gain(&app) - 0.1).abs() < 1e-6);
        app.world_mut().resource_mut::<SfxListeners>().0[0] = Vec2::new(880.0, 0.0);
        app.update();
        assert!((gain(&app) - 0.05).abs() < 1e-6);
        app.world_mut().resource_mut::<SfxListeners>().0[0] = Vec2::ZERO;
        app.update();
        assert!((gain(&app) - 0.1).abs() < 1e-6);
        assert_eq!(app.world().resource::<crate::SfxPlaybackState>().accepted_playbacks, 1);
    }

    /// A sound made in one room's space is silent to a listener in another
    /// room's space at the same coordinates, for as long as it plays.
    #[test]
    fn a_landing_in_one_room_is_not_heard_from_another_at_the_same_place() {
        use crate::{audio_play_sfx_messages, spatial::{SfxOneShots, update_sfx_attenuation}};
        use ambition_sfx::{OwnedSfxMessage, SfxListeners, SfxMessage, SfxSpace};
        use bevy::{prelude::{IntoScheduleConfigs, Vec2}, time::TimeUpdateStrategy};
        let mut app = app();
        let registry = SfxRegistry {
            silent: Vec::new(),
            variation: Default::default(),
            sample_rate: 44_100,
            sfx: vec![SfxSpec {
                cue: Some(crate::spec::SoundCueKey::Land), id: None,
                waveform: Some(WaveformSpec::Sine),
                sample: None, frequency: 110.0, frequency_end: 90.0,
                duration: 0.5, volume: 0.5, attack: 0.0, release: 0.02, noise: 0.0,
            }],
        };
        app.world_mut().resource_mut::<ActiveAudioSelection>()
            .select_gameplay(1, "fixture", None, Some(registry), BTreeSet::new());
        app.insert_resource(TimeUpdateStrategy::ManualDuration(std::time::Duration::from_millis(16)));
        app.add_message::<OwnedSfxMessage>();
        app.add_systems(Update, audio_play_sfx_messages.before(audio_play_sfx_loops));
        app.add_systems(Update, update_sfx_attenuation.after(audio_play_sfx_loops));
        app.world_mut().resource_mut::<SfxListeners>().listen(Vec2::ZERO, Some(SfxSpace(2)));
        app.world_mut().write_message(OwnedSfxMessage {
            group: None,
            owner: Some(AudioContextOwner::Gameplay(1)), source: "fixture".into(),
            request: SfxMessage::Land { pos: Vec2::ZERO, strength: 1.0 },
            space: Some(SfxSpace(1)),
        });
        app.update();
        let gain = |app: &App| app.world().resource::<SfxOneShots>().voices[0].gain;
        assert_eq!(gain(&app), 0.0, "another room's listener heard it");
        app.world_mut().resource_mut::<SfxListeners>().listen(Vec2::ZERO, Some(SfxSpace(1)));
        app.update();
        assert!(gain(&app) > 0.0, "its own room's listener does not hear it");
    }

    /// A note asked for over a track with a score is moved into the chord of
    /// the bar and starts on the grid. With no track it is as authored.
    #[test]
    fn a_tuned_cue_plays_in_the_chord_and_on_the_beat_of_the_track() {
        use crate::{audio_play_sfx_messages, music::state::MusicDirectorState, spatial::SfxOneShots, SfxPlaybackState};
        use crate::spec::{MusicRegistry, MusicScore, MusicTrack, SfxBeat, SfxTunedRule};
        use ambition_sfx::{OwnedSfxMessage, SfxEmitter, SfxMessage};
        use bevy::{prelude::IntoScheduleConfigs, time::TimeUpdateStrategy};
        use std::time::Duration;

        let mut app = app();
        let mut registry = app.world().resource::<ActiveAudioSelection>()
            .sfx_for_source(&"fixture".into()).unwrap().clone();
        registry.variation.default.pitch_semitones = 1.0;
        registry.variation.tuned = vec![SfxTunedRule { prefix: HUM.into(), tones: "D".into(), beat: SfxBeat::Leads }];
        let music = MusicRegistry {
            default_track: "song".into(),
            tracks: vec![MusicTrack {
                id: "song".into(),
                display_name: "Song".into(),
                asset_path: None,
                one_shot: false,
                score: Some(MusicScore { bpm: 120.0, beats_per_bar: 4.0, bars: vec!["D F A".into(), "A C# E".into()] }),
            }],
        };
        app.world_mut().resource_mut::<ActiveAudioSelection>()
            .select_gameplay(1, "fixture", Some(music), Some(registry), BTreeSet::new());
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs(2)));
        app.add_message::<OwnedSfxMessage>();
        app.add_systems(Update, audio_play_sfx_messages.before(audio_play_sfx_loops));
        let mut play = |director: Option<MusicDirectorState>| {
            match director {
                Some(director) => app.insert_resource(director),
                None => { app.world_mut().remove_resource::<MusicDirectorState>(); &mut app }
            };
            app.world_mut().write_message(OwnedSfxMessage {
                group: None,
                owner: Some(AudioContextOwner::Gameplay(1)),
                source: "fixture".into(),
                request: SfxMessage::Play { id: SfxId::new(HUM), emitter: SfxEmitter::Global },
                space: None,
            });
            app.world_mut().resource_mut::<SfxOneShots>().voices.clear();
            app.update();
            let now = app.world().resource::<bevy::time::Time<bevy::time::Real>>().elapsed();
            let voice = &app.world().resource::<SfxOneShots>().voices[0];
            let record = app.world().resource::<SfxPlaybackState>().last_played.clone().unwrap();
            (record.playback_rate, voice.starts_at().saturating_sub(now).as_secs_f64())
        };
        assert_eq!(play(None), (1.0, 0.0), "a note does not vary");
        let (rate, wait) = play(Some(MusicDirectorState::at("song", 0.3)));
        assert_eq!(rate, 1.0, "D is in the first bar");
        assert!((wait - 0.075).abs() < 1e-6, "{wait}");
        let (rate, _) = play(Some(MusicDirectorState::at("song", 2.3)));
        assert!((rate - 2f64.powf(-1.0 / 12.0)).abs() < 1e-9, "D goes to C#: {rate}");
    }

    #[test]
    fn crowded_sounds_share_voices_and_keep_the_best_audible_impact() {
        use crate::{
            audio_play_sfx_messages, spatial::{SfxOneShots, update_sfx_attenuation},
            SfxPlaybackState,
        };
        use ambition_sfx::{OwnedSfxMessage, SfxGroup, SfxListeners, SfxMessage, SfxSpace};
        use bevy::{prelude::{IntoScheduleConfigs, Vec2}, time::TimeUpdateStrategy};
        use std::time::Duration;

        let mut app = app();
        let mut registry = app.world().resource::<ActiveAudioSelection>()
            .sfx_for_source(&"fixture".into()).unwrap().clone();
        let heavy = SfxId::from_static("fixture.heavy");
        registry.sfx.push(SfxSpec { id: Some("fixture.heavy".into()), ..registry.sfx[0].clone() });
        app.world_mut().resource_mut::<ActiveAudioSelection>()
            .select_gameplay(1, "fixture", None, Some(registry), BTreeSet::new());
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(20)));
        app.add_message::<OwnedSfxMessage>();
        app.add_systems(Update, audio_play_sfx_messages.before(audio_play_sfx_loops));
        app.add_systems(Update, update_sfx_attenuation.after(audio_play_sfx_loops));
        let mut listeners = app.world_mut().resource_mut::<SfxListeners>();
        let here = SfxSpace(1);
        let there = SfxSpace(2);
        listeners.listen(Vec2::ZERO, Some(here));
        listeners.listen(Vec2::ZERO, Some(there));
        let play = |app: &mut App, id, group, pos, space| {
            app.world_mut().write_message(OwnedSfxMessage {
                owner: Some(AudioContextOwner::Gameplay(1)),
                source: "fixture".into(),
                request: SfxMessage::Play { id, emitter: ambition_sfx::SfxEmitter::point(pos) },
                group,
                space: Some(space),
            });
        };
        let group = |priority| Some(SfxGroup { id: SfxGroup::IMPACT, priority });
        let light = SfxId::new(HUM);
        let burst = |app: &mut App| {
            for _ in 0..300 {
                play(app, light, group(0), Vec2::ZERO, here);
            }
            play(app, heavy, group(1), Vec2::new(500.0, 0.0), here);
            play(app, heavy, group(2), Vec2::new(5000.0, 0.0), here);
        };
        burst(&mut app);
        play(&mut app, light, group(0), Vec2::ZERO, there);
        for _ in 0..300 {
            play(&mut app, light, None, Vec2::ZERO, here);
        }
        app.update();
        let playback = |app: &App| app.world().resource::<SfxPlaybackState>().clone();
        let first = playback(&app);
        assert_eq!(first.accepted_playbacks, 3);
        assert_eq!(first.suppressed_playbacks, 600);
        assert!(first.played_this_pass.iter().any(|record| record.id == heavy && record.gain > 0.0));
        assert_eq!(first.played_this_pass.iter().filter(|record| record.id == heavy).count(), 1);

        burst(&mut app);
        app.update();
        assert_eq!(playback(&app).accepted_playbacks, 3);
        app.update();
        burst(&mut app);
        app.update();
        assert_eq!(playback(&app).accepted_playbacks, 4);
        for _ in 0..2 {
            app.update();
        }
        burst(&mut app);
        app.update();
        assert_eq!(playback(&app).accepted_playbacks, 4, "the two live impacts fill the family");

        for family in 0..100 {
            play(&mut app, light, Some(SfxGroup {
                id: SfxId::new(&format!("fixture.family.{family}")),
                priority: 0,
            }), Vec2::ZERO, here);
        }
        app.update();
        assert_eq!(app.world().resource::<SfxOneShots>().voices.len(), 24);
        assert_eq!(playback(&app).accepted_playbacks, 24);
    }

    #[test]
    fn one_shots_and_held_loops_follow_listener_motion_without_restarting() {
        use crate::{
            audio_play_sfx_messages,
            spatial::{update_sfx_attenuation, SfxOneShots},
        };
        use ambition_sfx::{
            OwnedSfxMessage, SfxEmitter, SfxFalloff, SfxListeners, SfxMessage, SfxShape,
        };
        use bevy::{
            prelude::{IntoScheduleConfigs, Vec2},
            time::TimeUpdateStrategy,
        };
        let mut app = app();
        app.insert_resource(TimeUpdateStrategy::ManualDuration(
            std::time::Duration::from_millis(16),
        ));
        app.add_message::<OwnedSfxMessage>();
        app.add_systems(Update, audio_play_sfx_messages.before(audio_play_sfx_loops));
        app.add_systems(Update, update_sfx_attenuation.after(audio_play_sfx_loops));
        app.world_mut().resource_mut::<SfxListeners>().0 = vec![Vec2::ZERO];
        let emitter = SfxEmitter::Spatial {
            shape: SfxShape::Point(Vec2::ZERO),
            falloff: SfxFalloff::new(10.0, 110.0),
            space: None,
        };
        app.world_mut().write_message(OwnedSfxMessage {
            group: None,
            owner: Some(AudioContextOwner::Gameplay(1)),
            source: "fixture".into(),
            request: SfxMessage::Play {
                id: SfxId::new(HUM),
                emitter,
            },
            space: None,
        });
        send(
            &mut app,
            1,
            SfxLoopRequest::Hold {
                key: KEY,
                id: SfxId::new(HUM),
                emitter,
                fade_in_secs: 1.0,
            },
        );
        app.update();
        for (position, gain) in [(0.0, 1.0), (60.0, 0.5), (210.0, 0.0), (0.0, 1.0)] {
            app.world_mut().resource_mut::<SfxListeners>().0[0] = Vec2::new(position, 0.0);
            app.update();
            let shots = app.world().resource::<SfxOneShots>();
            assert_eq!(shots.voices.len(), 1);
            assert_eq!(shots.voices[0].gain, gain);
            let loops = app.world().resource::<SfxLoopPlayback>();
            assert_eq!(loops.held(KEY).unwrap().voice.gain, gain);
            assert_eq!(loops.started, 1);
        }
        app.world_mut().resource_mut::<SfxListeners>().0[0] = Vec2::new(60.0, 0.0);
        app.world_mut()
            .resource_mut::<crate::SfxMix>()
            .effective_sfx = 0.25;
        app.update();
        assert_eq!(app.world().resource::<SfxOneShots>().voices[0].gain, 0.125);
        assert_eq!(
            app.world()
                .resource::<SfxLoopPlayback>()
                .held(KEY)
                .unwrap()
                .voice
                .gain,
            0.125
        );
        app.world_mut()
            .resource_mut::<crate::SfxMix>()
            .effective_sfx = 0.0;
        app.update();
        assert_eq!(app.world().resource::<SfxOneShots>().voices[0].gain, 0.0);
        assert_eq!(
            app.world()
                .resource::<SfxLoopPlayback>()
                .held(KEY)
                .unwrap()
                .voice
                .gain,
            0.0
        );
        app.world_mut()
            .resource_mut::<crate::SfxMix>()
            .effective_sfx = 1.0;
        app.world_mut().resource_mut::<SfxListeners>().0[0] = Vec2::ZERO;
        // A new hold changes the source position, not the loop's identity.
        send(
            &mut app,
            1,
            SfxLoopRequest::Hold {
                key: KEY,
                id: SfxId::new(HUM),
                emitter: Vec2::splat(5000.0).into(),
                fade_in_secs: 1.0,
            },
        );
        app.update();
        let loops = app.world().resource::<SfxLoopPlayback>();
        assert_eq!(loops.held(KEY).unwrap().voice.gain, 0.0);
        assert_eq!(loops.started, 1);

        // A menu cue has no world position and stays audible with no listener.
        app.world_mut().resource_mut::<SfxListeners>().0.clear();
        app.world_mut().write_message(OwnedSfxMessage {
            group: None,
            owner: Some(AudioContextOwner::Gameplay(1)),
            source: "fixture".into(),
            request: SfxMessage::Play {
                id: SfxId::new(HUM),
                emitter: SfxEmitter::Global,
            },
            space: None,
        });
        app.update();
        assert_eq!(
            app.world().resource::<SfxOneShots>().voices.last().unwrap().gain,
            1.0
        );
        send(
            &mut app,
            1,
            SfxLoopRequest::Hold {
                key: KEY,
                id: SfxId::new(HUM),
                emitter: SfxEmitter::Global,
                fade_in_secs: 1.0,
            },
        );
        app.update();
        send(
            &mut app,
            1,
            SfxLoopRequest::Stop {
                key: KEY,
                fade_out_secs: 0.3,
            },
        );
        app.update();
        assert_eq!(app.world().resource::<SfxLoopPlayback>().fading.len(), 1);
        app.world_mut()
            .resource_mut::<crate::SfxMix>()
            .effective_sfx = 0.0;
        app.update();
        assert_eq!(
            app.world().resource::<SfxLoopPlayback>().fading[0].gain,
            0.0
        );
        for _ in 0..40 {
            app.update();
        }
        assert!(app.world().resource::<SfxLoopPlayback>().fading.is_empty());
        assert!(
            app.world().resource::<SfxOneShots>().voices.is_empty(),
            "finished one-shots are released"
        );
    }
}
