use super::*;

#[test]
fn default_environment_is_dry_normal() {
    let env = AudioEnvironment::default();
    assert_eq!(env.target, AudioEnvironmentMode::Normal);
    assert_eq!(env.wetness, 0.0);
    assert!((env.music_attenuation() - 1.0).abs() < 1e-6);
    assert!((env.sfx_attenuation() - 1.0).abs() < 1e-6);
}

#[test]
fn advance_full_step_reaches_target() {
    let mut env = AudioEnvironment::default();
    env.target = AudioEnvironmentMode::Underwater;
    env.advance(env.transition_secs);
    assert_eq!(env.wetness, 1.0);
}

#[test]
fn advance_partial_step_is_deterministic() {
    let mut env = AudioEnvironment::default();
    env.target = AudioEnvironmentMode::Underwater;
    // Half the transition window → exactly 0.5 wetness.
    env.advance(env.transition_secs * 0.5);
    assert!((env.wetness - 0.5).abs() < 1e-5, "got {}", env.wetness);
    env.advance(env.transition_secs * 0.25);
    assert!((env.wetness - 0.75).abs() < 1e-5, "got {}", env.wetness);
}

#[test]
fn the_transition_is_the_same_at_each_frame_rate() {
    let after = |frames: u32| {
        let mut env = AudioEnvironment { target: AudioEnvironmentMode::Underwater, ..AudioEnvironment::default() };
        let dt = env.transition_secs * 0.6 / frames as f32;
        (0..frames).for_each(|_| env.advance(dt));
        env.wetness
    };
    assert!((after(1) - after(60)).abs() < 1e-4, "{} against {}", after(1), after(60));
}

#[test]
fn advance_round_trip_normal_target_pulls_wetness_down() {
    let mut env = AudioEnvironment {
        target: AudioEnvironmentMode::Normal,
        wetness: 1.0,
        transition_secs: 0.5,
    };
    env.advance(0.25); // half the window
    assert!((env.wetness - 0.5).abs() < 1e-5);
    env.advance(0.5);
    assert_eq!(env.wetness, 0.0);
}

#[test]
fn advance_clamps_when_overshooting() {
    let mut env = AudioEnvironment::default();
    env.target = AudioEnvironmentMode::Underwater;
    env.advance(env.transition_secs * 10.0);
    assert_eq!(env.wetness, 1.0);
}

#[test]
fn underwater_attenuation_is_strictly_below_dry() {
    let env = AudioEnvironment {
        target: AudioEnvironmentMode::Underwater,
        wetness: 1.0,
        transition_secs: 0.35,
    };
    assert!(env.music_attenuation() < 1.0);
    assert!(env.sfx_attenuation() < 1.0);
    // Music is ducked more than SFX.
    assert!(env.music_attenuation() < env.sfx_attenuation());
}

/// Guardrail: the combined output volume must respect the user's mixer settings even while the
/// underwater effect is active. If this ever inverts (e.g.
#[test]
fn underwater_composes_with_user_settings() {
    use ambition_persistence::settings::AudioSettings;

    let dry = AudioEnvironment::default();
    let mut wet = AudioEnvironment::default();
    wet.target = AudioEnvironmentMode::Underwater;
    wet.wetness = 1.0;

    let mut settings = AudioSettings::default();
    settings.master_volume = 0.5;
    settings.music_volume = 0.5;
    settings.sfx_volume = 1.0;

    let dry_music = settings.effective_music() * dry.music_attenuation();
    let wet_music = settings.effective_music() * wet.music_attenuation();
    assert!(wet_music < dry_music, "underwater must duck music");

    // Mute should still produce silence underwater.
    let mut muted = settings;
    muted.muted = true;
    assert_eq!(muted.effective_music() * wet.music_attenuation(), 0.0);
    assert_eq!(muted.effective_sfx() * wet.sfx_attenuation(), 0.0);
}

#[test]
fn quantize_wetness_collapses_jitter() {
    let a = quantize_wetness(0.500_001);
    let b = quantize_wetness(0.500_010);
    assert_eq!(a, b);
    assert_eq!(quantize_wetness(0.0), 0.0);
    assert_eq!(quantize_wetness(1.0), 1.0);
}

#[test]
fn water_follows_the_view_and_a_dry_listener_keeps_the_shared_mix_clear() {
    use ambition_platformer2d_core as ae;
    use ambition_platformer2d_shared_tangle::markers::ControlledSubject;
    use ambition_sim_view::{LocalView, ResolvedViewSubject};
    use bevy::prelude::*;

    let mut app = App::new();
    app.init_resource::<AudioEnvironment>().add_systems(Update, detect_audio_environment);
    let dry = app.world_mut().spawn(ae::BodyEnvironmentContact::default()).id();
    let region = ae::aabb_from_min_size(ae::Vec2::new(50.0, 50.0), ae::Vec2::new(100.0, 150.0));
    let contact = ae::WaterContact {
        kind: ae::WaterKind::Clear,
        region_aabb: region,
        surface_y: 50.0,
        submersion: 1.0,
        spec: ae::WaterVolumeSpec::default(),
    };
    let wet = app.world_mut().spawn(ae::BodyEnvironmentContact { water: Some(contact), ..default() }).id();
    let view = app.world_mut().spawn((LocalView, ResolvedViewSubject::default())).id();
    app.insert_resource(ControlledSubject(Some(wet)));
    app.update();
    assert_eq!(app.world().resource::<AudioEnvironment>().target, AudioEnvironmentMode::Underwater);
    app.world_mut().resource_mut::<ControlledSubject>().0 = Some(dry);
    app.update();
    assert_eq!(app.world().resource::<AudioEnvironment>().target, AudioEnvironmentMode::Normal);
    app.world_mut().entity_mut(view).insert(ResolvedViewSubject(Some(wet)));
    let second = app.world_mut().spawn((LocalView, ResolvedViewSubject(Some(dry)))).id();
    app.update();
    assert_eq!(app.world().resource::<AudioEnvironment>().target, AudioEnvironmentMode::Normal);
    app.world_mut().despawn(second);
    app.update();
    assert_eq!(app.world().resource::<AudioEnvironment>().target, AudioEnvironmentMode::Underwater);
    app.world_mut().get_mut::<ae::BodyEnvironmentContact>(wet).unwrap().water.as_mut().unwrap().submersion = 0.2;
    app.update();
    assert_eq!(app.world().resource::<AudioEnvironment>().target, AudioEnvironmentMode::Normal);
}
