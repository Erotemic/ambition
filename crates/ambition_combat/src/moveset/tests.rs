use super::*;
use crate::brain::fighter::decision::tick_fighter;
// Named here because this is where they are used.
use crate::events::HitEvent;
use crate::hitbox::{apply_hitbox_damage, Hitbox, HitboxAnchor};
use ambition_characters::brain::action_set::MeleeActionSpec;
use ambition_entity_catalog::{
    CancelCondition, ChargeSustain, ClipBinding, EffectRef, HitVolume, MoveEvent, MoveWindow,
};
use ambition_sfx::SfxMessage;
use ambition_platformer2d_core::AabbExt;
use ambition_vfx::vfx::DebrisBurstMessage;
use ambition_vfx::vfx::VfxMessage;
use ambition_vfx::vfx::VfxInRoom;
use bevy::prelude::*;

/// The attack direction is facing-relative, not screen-relative. The aim axis arrives
/// screen-local (`+x` = screen-right), but a forward press must read `Forward` no matter which way
/// you face — and a press toward your BACK must read `Back`.
#[test]
fn attack_dir_is_relative_to_facing() {
    // Facing RIGHT (+1): screen-right is forward, screen-left is back.
    assert_eq!(
        attack_dir_from_axis(ae::LocalAxes::new(1.0, 0.0), 1.0),
        AttackDir::Forward
    );
    assert_eq!(
        attack_dir_from_axis(ae::LocalAxes::new(-1.0, 0.0), 1.0),
        AttackDir::Back
    );

    // Facing LEFT (-1): the mirror.
    assert_eq!(
        attack_dir_from_axis(ae::LocalAxes::new(-1.0, 0.0), -1.0),
        AttackDir::Forward
    );
    assert_eq!(
        attack_dir_from_axis(ae::LocalAxes::new(1.0, 0.0), -1.0),
        AttackDir::Back
    );

    // Vertical is gravity-local and facing-independent: Up (toward the head) is
    // `y < 0` under either facing; Down is `y > 0`.
    for facing in [1.0, -1.0] {
        assert_eq!(
            attack_dir_from_axis(ae::LocalAxes::new(0.0, -1.0), facing),
            AttackDir::Up
        );
        assert_eq!(
            attack_dir_from_axis(ae::LocalAxes::new(0.0, 1.0), facing),
            AttackDir::Down
        );
    }

    // A neutral (no-aim) press is the plain jab regardless of facing.
    assert_eq!(
        attack_dir_from_axis(ae::LocalAxes::ZERO, 1.0),
        AttackDir::Neutral
    );
    assert_eq!(
        attack_dir_from_axis(ae::LocalAxes::ZERO, -1.0),
        AttackDir::Neutral
    );
}

/// What this test suite pretends a renderer can draw.
///
///  a STUB, and deliberately so: the real answer is the rows of the shipped FX
/// spritesheets (`ambition_sprite_sheet::fx::is_authored_effect`), and this
/// crate must not link a presentation-asset crate to expand a prefab — a
/// headless RL build expands prefabs and has no image decoder. What is under
/// test here is the registry's REFUSAL, not the vocabulary: an id the oracle
/// rejects must not survive expansion. The vocabulary itself is pinned where it
/// lives, against the sheets.
fn drawable(effect: &str) -> bool {
    matches!(
        effect,
        "classic_burst" | "burst_round" | "shockwave" | "smoke_burst" | "starburst" | "sonic_boom"
    )
}

#[test]
fn prefab_registry_expands_sword_slash_from_simple_melee_with_zero_new_code() {
    // A2 / R2.3: `sword_slash` is the `simple_melee` prefab + params, minted
    // by name at roster install — no bespoke builder.
    let reg = MovePrefabRegistry::with_engine_prefabs();
    assert!(!reg.is_empty());
    let params = ambition_entity_catalog::ParamValue::parse(
        "(windup_s: 0.2, active_s: 0.08, recover_s: 0.3, damage: 4, reach_px: 60.0)",
    )
    .unwrap();
    let sword = reg
        .expand("simple_melee", &params, "sword_slash", drawable)
        .expect("simple_melee expands");
    assert_eq!(
        sword.id, "sword_slash",
        "expand renames to the roster move id"
    );
    // The authored damage/reach flowed into the Active window's hit volume.
    let active = sword
        .windows
        .iter()
        .find(|w| matches!(w.tag, WindowTag::Active))
        .expect("charge has an Active window");
    assert_eq!(active.volumes.len(), 1);
    assert_eq!(active.volumes[0].damage, 4);
    assert!((sword.duration_s - 0.58).abs() < 1e-5, "0.2+0.08+0.3");
}

#[test]
fn prefab_registry_rejects_unknown_key_and_bad_params() {
    let reg = MovePrefabRegistry::with_engine_prefabs();
    let empty = ambition_entity_catalog::ParamValue::default();
    assert!(
        reg.expand("not_a_prefab", &empty, "x", drawable).is_err(),
        "typo'd key"
    );
    // Wrong type for a field fails at expand (install) time.
    let bad = ambition_entity_catalog::ParamValue::parse("(damage: \"lots\")").unwrap();
    assert!(
        reg.expand("simple_melee", &bad, "x", drawable).is_err(),
        "bad params"
    );
    // Empty params hydrate to the prefab defaults (every field defaults).
    assert!(reg
        .expand("simple_charge", &empty, "smash", drawable)
        .is_ok());
}

/// CM5: a prefab row authors its OWN swing sfx + a cosmetic burst, so the
/// move sounds and looks distinct with zero code. Parity when omitted.
#[test]
fn per_move_presentation_is_authored_on_the_prefab_row() {
    let reg = MovePrefabRegistry::with_engine_prefabs();

    // Default row: the engine-default swing cue, no cosmetic burst (parity).
    let default = reg
        .expand(
            "simple_melee",
            &ambition_entity_catalog::ParamValue::default(),
            "jab",
            drawable,
        )
        .unwrap();
    let sfx_cues: Vec<&str> = default
        .events
        .iter()
        .filter_map(|e| match &e.kind {
            MoveEventKind::Sfx { cue } => Some(cue.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(sfx_cues, vec![SWING_SFX_CUE], "default swing cue");
    assert!(
        !default
            .events
            .iter()
            .any(|e| matches!(e.kind, MoveEventKind::Vfx { .. })),
        "an unauthored row emits no cosmetic burst (parity)"
    );

    // Authored row: a heavy smash with its own thud + a shockwave burst.
    let smash = reg
        .expand(
            "simple_melee",
            &ambition_entity_catalog::ParamValue::parse(
                "(swing_sfx: Some(\"boss.slam\"), swing_vfx: Some(\"shockwave\"))",
            )
            .unwrap(),
            "smash",
            drawable,
        )
        .expect("authored presentation expands");
    assert!(
        smash.events.iter().any(|e| matches!(
            &e.kind,
            MoveEventKind::Sfx { cue } if cue == "boss.slam"
        )),
        "the authored cue replaced the default"
    );
    assert!(
        smash.events.iter().any(|e| matches!(
            &e.kind,
            MoveEventKind::Vfx { effect, .. } if effect == "shockwave"
        )),
        "the authored cosmetic burst rides the timeline"
    );
}

/// CM5: a typo'd cosmetic vfx id fails at expand (startup validation), the
/// same gate a bad prefab key hits — never a silent missing effect.
#[test]
fn a_typod_cosmetic_vfx_id_is_rejected_at_expansion() {
    let reg = MovePrefabRegistry::with_engine_prefabs();
    let bad = ambition_entity_catalog::ParamValue::parse("(swing_vfx: Some(\"kaboom\"))").unwrap();
    let err = reg
        .expand("simple_melee", &bad, "x", drawable)
        .expect_err("an unknown cosmetic id must fail validation");
    assert!(
        err.contains("kaboom") && err.contains("unknown cosmetic effect"),
        "the error names the offending id: {err}"
    );
}

/// CM5: the content-free dispatcher turns a `Vfx` event into a PAIRED effect
/// request at the owner's position.
///
/// That bypass is what made every authored burst a hand-written PAIR across fourteen fighter
/// tables; 74 of 145 authored `sfx(…)` calls existed only to restate a sound this request
/// derives.
///
///  the sound is deliberately NOT asserted here, and the reason is a crate
/// boundary worth stating: `process_fx_requests` — which fans a request into the
/// effect plus its cue — lives in `ambition_render` and is installed by the
/// host, not by this crate. So the honest claim at THIS seam is *"the dispatcher
/// asks for the pairing, with the right name, position and owner"*; that the
/// pairing then happens is `a_requests_presentation_source_reaches_the_cue_it_pairs`
/// next to the fan-out itself.
#[test]
fn move_event_dispatch_asks_for_a_paired_cosmetic_effect() {
    use bevy::prelude::*;

    #[derive(Resource, Default)]
    struct Seen(Vec<ambition_vfx::FxRequest>);

    fn capture(mut requests: MessageReader<ambition_vfx::FxRequest>, mut seen: ResMut<Seen>) {
        seen.0.clear();
        seen.0.extend(requests.read().cloned());
    }

    let mut app = App::new();
    app.add_message::<MoveEventMessage>();
    app.add_message::<ambition_sfx::OwnedSfxMessage>();
    app.add_message::<ambition_vfx::FxRequest>();
    app.add_message::<ambition_vfx::vfx::VfxInRoom>();
    app.add_message::<ActorActionMessage>();
    app.init_resource::<Seen>();
    let owner = app
        .world_mut()
        .spawn(ae::BodyKinematics { material: Default::default(),
            pos: ae::Vec2::new(10.0, 20.0),
            vel: ae::Vec2::ZERO,
            canonical_size: ae::Vec2::new(16.0, 24.0),
            facing: 1.0,
        })
        .id();
    app.add_systems(Update, (dispatch_move_events, capture).chain());
    let first = MoveEventMessage {
        action_interval: None,
        ranged: None,
        // A fixture plays one authored use. Instance 0 is the first.
        move_instance: 0,
        world_offset: ae::Vec2::ZERO,
        owner,
        move_id: "smash".into(),
        presentation_source: ambition_sfx::PresentationSourceId::unscoped(),
        kind: MoveEventKind::Vfx {
            // This test is about the NAME reaching the wire.
            effect: "starburst".to_string(),
            by_form: [("base".into(), "red_burst".into())].into(),
            at: (0.0, 0.0),
            scale: 1.0,
            sfx: None,
            follows: false,
        },
        world_pose: ambition_vfx::FxPose::UPRIGHT,
    };
    app.world_mut().write_message(first.clone());
    app.update();
    let asked = app
        .world()
        .resource::<Seen>()
        .0
        .first()
        .cloned()
        .expect("the Vfx event asked for no effect at all");
    assert_eq!(
        asked.fx,
        ambition_vfx::FxId::new("starburst"),
        "the Vfx event put the authored NAME on the wire — no enum in between",
    );
    assert!(
        asked.sfx == ambition_vfx::FxSound::Paired,
        "the request named an OVERRIDE cue, so the move would still be dictating \
         its own sound instead of taking the one its art already addresses"
    );

    // The two sides of a strike share one sound. A later pulse
    // of the same strike has its own sound.
    let mut other_side = first.clone();
    other_side.world_offset.x = 40.0;
    app.world_mut().write_message(first);
    app.world_mut().write_message(other_side);
    app.update();
    let pair = &app.world().resource::<Seen>().0;
    assert_eq!(pair.len(), 2);
    assert_eq!(pair[0].sfx, ambition_vfx::FxSound::Paired);
    let second = &pair[1];
    assert_eq!(second.pos.x, asked.pos.x + 40.0);
    assert_eq!(second.sfx, ambition_vfx::FxSound::Silent);

    //  and the OTHER arm, because it is the one the corpus needs: ten shipped
    // effect rows pack their sound only as `<cue>.loop`, so a sustained burst
    // says which cue on the burst itself rather than pairing itself with a
    // second event. `sfx: None` above is "say what the art says"; this is "say
    // this instead".
    app.world_mut()
        .entity_mut(owner)
        .insert(ambition_characters::actor::CharacterForm::new("base"));
    app.world_mut()
        .resource_mut::<Messages<MoveEventMessage>>()
        .write(MoveEventMessage { action_interval: None, ranged: None,
            // A fixture plays one authored use. Instance 0 is the first.
            move_instance: 0,
            world_offset: ae::Vec2::ZERO,
            owner,
            move_id: "smash".into(),
            presentation_source: ambition_sfx::PresentationSourceId::unscoped(),
            kind: MoveEventKind::Vfx {
                effect: "starburst".to_string(),
                by_form: [("base".into(), "red_burst".into())].into(),
                at: (0.0, 0.0),
                scale: 1.0,
                sfx: Some("vfx.explosion.starburst.loop".to_string()),
                follows: false,
            },
            world_pose: ambition_vfx::FxPose::UPRIGHT,
        });
    app.update();
    assert_eq!(
        app.world().resource::<Seen>().0[0].fx,
        ambition_vfx::FxId::new("red_burst"),
    );
    assert_eq!(
        app.world()
            .resource::<Seen>()
            .0
            .first()
            .map(|r| r.sfx),
        Some(ambition_vfx::FxSound::Cue(ambition_sfx::SfxId::new("vfx.explosion.starburst.loop"))),
        "an authored override never reached the request, so a sustained burst \
         could only be expressed as a hand-written pair again",
    );

    app.world_mut()
        .entity_mut(owner)
        .insert(ambition_characters::actor::WornSkin("charged".into()));
    app.world_mut().write_message(MoveEventMessage {
        action_interval: None,
        ranged: None,
        move_instance: 1,
        world_offset: ae::Vec2::ZERO,
        owner,
        move_id: "smash".into(),
        presentation_source: ambition_sfx::PresentationSourceId::unscoped(),
        kind: MoveEventKind::Vfx {
            effect: "starburst".into(),
            by_form: [("base".into(), "red_burst".into())].into(),
            at: (0.0, 0.0),
            scale: 1.0,
            sfx: None,
            follows: false,
        },
        world_pose: ambition_vfx::FxPose::UPRIGHT,
    });
    app.update();
    assert_eq!(
        app.world().resource::<Seen>().0[0].fx,
        ambition_vfx::FxId::new("starburst"),
    );
}

/// The cosmetic effect of a move is asked for in the live room of the body
/// that moves (view half, cut V2f). Two rooms are live, and a body in each
/// plays a move with a `Vfx` event. Each request names the room of its own
/// body. A request that names no room is drawn in no room while two are
/// live.
/// A move that dissolves its owner asks presentation for it by the owner and
/// its feature id: a character is drawn by the visual with that id.
#[test]
fn a_dissolve_names_the_body_that_it_takes_apart() {
    use ambition_entity_catalog::DissolveWay;
    use bevy::prelude::*;

    let mut app = App::new();
    app.add_message::<MoveEventMessage>();
    app.add_message::<ambition_sfx::OwnedSfxMessage>();
    app.add_message::<ambition_vfx::FxRequest>();
    app.add_message::<ambition_vfx::vfx::VfxInRoom>();
    app.add_message::<ActorActionMessage>();
    app.add_systems(Update, dispatch_move_events);
    let owner = app.world_mut().spawn(crate::components::FeatureId::new("clause")).id();
    for way in [DissolveWay::Apart, DissolveWay::Together] {
        app.world_mut().write_message(MoveEventMessage {
            action_interval: None,
            ranged: None,
            move_instance: 0,
            world_offset: ae::Vec2::ZERO,
            owner,
            move_id: "step".into(),
            presentation_source: ambition_sfx::PresentationSourceId::unscoped(),
            kind: MoveEventKind::Dissolve { way, seconds: 0.2 },
            world_pose: ambition_vfx::FxPose::UPRIGHT,
        });
    }
    app.update();
    let asked: Vec<_> = app
        .world_mut()
        .resource_mut::<Messages<ambition_vfx::vfx::VfxInRoom>>()
        .drain()
        .map(|message| match message.vfx {
            ambition_vfx::VfxMessage::BodyDissolve { owner, feature_id, arrives, seconds } => (owner, feature_id, arrives, seconds),
            other => panic!("{other:?}"),
        })
        .collect();
    let id = Some("clause".to_owned());
    assert_eq!(asked, [(owner, id.clone(), false, 0.2), (owner, id, true, 0.2)]);
}

#[test]
fn a_moves_cosmetic_effect_is_asked_for_in_its_owners_live_room() {
    use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance, RoomInstanceRoot};
    use bevy::prelude::*;

    #[derive(Resource, Default)]
    struct Seen(Vec<(f32, Option<LiveRoomInstance>)>);

    fn capture(mut requests: MessageReader<ambition_vfx::FxRequest>, mut seen: ResMut<Seen>) {
        for request in requests.read() {
            assert_eq!(request.sfx, ambition_vfx::FxSound::Paired);
            seen.0.push((request.pos.x, request.room));
        }
    }

    let mut app = App::new();
    app.add_message::<MoveEventMessage>();
    app.add_message::<ambition_sfx::OwnedSfxMessage>();
    app.add_message::<ambition_vfx::FxRequest>();
    app.add_message::<ambition_vfx::vfx::VfxInRoom>();
    app.add_message::<ActorActionMessage>();
    app.init_resource::<Seen>();
    app.add_systems(Update, (dispatch_move_events, capture).chain());
    let live = [LiveRoomInstance::ACTIVATION, LiveRoomInstance::ACTIVATION.next()];
    for room in live {
        app.world_mut().spawn((RoomInstanceRoot, room));
    }
    // One body in each room, each at its own x so a request tells its owner.
    for (room, x) in live.into_iter().zip([100.0, 200.0]) {
        let owner = app
            .world_mut()
            .spawn((
                ae::BodyKinematics { material: Default::default(),
                    pos: ae::Vec2::new(x, 20.0),
                    vel: ae::Vec2::ZERO,
                    canonical_size: ae::Vec2::new(16.0, 24.0),
                    facing: 1.0,
                },
                InRoomInstance(room),
            ))
            .id();
        app.world_mut()
            .resource_mut::<Messages<MoveEventMessage>>()
            .write(MoveEventMessage { action_interval: None, ranged: None,
                move_instance: 0,
                world_offset: ae::Vec2::ZERO,
                owner,
                move_id: "smash".into(),
                presentation_source: ambition_sfx::PresentationSourceId::unscoped(),
                kind: MoveEventKind::Vfx {
                    effect: "starburst".to_string(),
                    by_form: Default::default(),
                    at: (0.0, 0.0),
                    scale: 1.0,
                    sfx: None,
                    follows: false,
                },
                world_pose: ambition_vfx::FxPose::UPRIGHT,
            });
    }
    app.update();
    assert_eq!(
        app.world().resource::<Seen>().0,
        vec![(100.0, Some(live[0])), (200.0, Some(live[1]))],
        "(the x of each effect request, the live room it names): each names the room of its own body"
    );
}

#[test]
fn authored_melee_adapter_matches_the_simple_melee_prefab() {
    // The MeleeActionSpec path and the prefab produce the same move for the
    // same timeline — the adapter is byte-identical to the generalized core.
    use ambition_characters::brain::action_set::SwipeSpec;
    let spec = MeleeActionSpec::Swipe(SwipeSpec {
        windup_s: 0.15,
        active_s: 0.1,
        recover_s: 0.18,
        damage: 2,
        reach_px: 40.0,
        half_height_px: ambition_characters::brain::action_set::SWING_HALF_HEIGHT_PX,
        armored: false,
    });
    let via_adapter = attack_move_from_melee(&spec);
    let via_prefab = simple_melee(&SimpleMeleeParams {
        windup_s: 0.15,
        active_s: 0.1,
        recover_s: 0.18,
        damage: 2,
        reach_px: 40.0,
        knockback: 120.0,
        ..Default::default()
    });
    assert_eq!(via_adapter, via_prefab);
}

/// CM8: the authored contact sound flows from the melee spec onto the strike
/// volume — the first link of the authoring chain volume → hitbox → event →
/// victim reaction. This is what lets a roster row give a character its own hit
/// sound so a sword and a claw are heard apart.
#[test]
fn an_authored_hit_sfx_rides_the_swing_volume() {
    let active_volume = |m: &MoveSpec| {
        m.windows
            .iter()
            .find(|w| matches!(w.tag, WindowTag::Active))
            .and_then(|w| w.volumes.first())
            .cloned()
            .expect("the Active window carries the strike volume")
    };

    let with_sound = simple_melee(&SimpleMeleeParams {
        hit_sfx: Some("player.slash".to_string()),
        ..Default::default()
    });
    assert_eq!(
        active_volume(&with_sound).hit_sfx.as_deref(),
        Some("player.slash"),
        "the spec's authored contact sound reaches the volume"
    );

    // An unauthored swing carries no strike sound — the victim's own default
    // hurt sound plays instead (parity with pre-CM8).
    let plain = simple_melee(&SimpleMeleeParams::default());
    assert_eq!(active_volume(&plain).hit_sfx, None);
}

/// The seed move: SwipeSpec-as-data (0.28 windup / 0.08 active with one
/// forward rect volume / recovery), one timed Sfx event on the swing.
/// ONE MOVE USE STALES ONCE, WHATEVER IT CATCHES.
///
///  the false→true edge of `MovePlayback::landed_hit` already meant exactly
/// "this use connected" — it had to, for the OnHit/OnWhiff cancel windows — so
/// counting there needs no new state and no second system.
///
///  the second half is the poison. A recorder that simply refused to
/// record twice ever would satisfy the first assertion and break the mechanic:
/// staling is per USE, so throwing the same move again has to count again.
#[test]
fn a_swing_that_catches_two_bodies_stales_the_move_once() {
    let mut app = App::new();
    app.add_message::<crate::hitbox::LandedBodyHit>();
    app.add_message::<crate::hitbox::ParriedBodyHit>();
    app.add_message::<crate::guard::DeflectedBodyHit>();
    app.add_systems(Update, mark_move_playback_landed_hits);

    let attacker = app
        .world_mut()
        .spawn((
            MovePlayback::new(swat(), 1.0),
            crate::stale::BodyStaleMoves::default(),
        ))
        .id();
    let hitbox = app.world_mut().spawn_empty().id();
    let hash = crate::stale::stale_move_hash("swat");
    let instance = app.world().get::<MovePlayback>(attacker).unwrap().instance;

    let land_on = |app: &mut App, victims: usize| {
        for _ in 0..victims {
            let victim = app.world_mut().spawn_empty().id();
            app.world_mut().write_message(crate::hitbox::LandedBodyHit {
                hitbox,
                attacker,
                victim,
                volume: ae::CombatVolume::Circle {
                    center: ae::Vec2::ZERO,
                    radius: 8.0,
                },
                contact: ae::Vec2::ZERO,
                attacker_move_instance: Some(instance),
            });
        }
        app.update();
    };
    let worn = |app: &App| {
        app.world()
            .get::<crate::stale::BodyStaleMoves>(attacker)
            .expect("the attacker kept its stale ring")
            .occurrences(hash)
    };

    // ONE swing, TWO bodies.
    land_on(&mut app, 2);
    assert_eq!(
        worn(&app),
        1,
        "a swing that caught two fighters staled the move twice — staling counts \
         move USES, and one swing is one use however many it reaches"
    );

    //  a SECOND use of the same move, and it must count again.
    app.world_mut()
        .entity_mut(attacker)
        .insert(MovePlayback::new(swat(), 1.0));
    land_on(&mut app, 1);
    assert_eq!(
        worn(&app),
        2,
        "throwing the same move a second time did not wear it further, so the \
         recorder is one-shot rather than per-use"
    );
}

/// Attaching it through `#[require]` on the moveset carrier is what lets it leave that bundle
/// without any spawn road having to remember it — and there are two of those roads, which is
/// exactly how a carry list starts.
#[test]
fn a_moveset_brings_its_own_stale_ring() {
    let mut app = App::new();
    let body = app.world_mut().spawn(ActorMoveset(Default::default())).id();
    assert!(
        app.world()
            .get::<crate::stale::BodyStaleMoves>(body)
            .is_some(),
        "inserting a moveset did not bring the stale ring, so staling is silently \
         off for every body whose spawn road does not name it"
    );
    //  and the floor: a body with no moveset does not pay for one.
    let bare = app.world_mut().spawn_empty().id();
    assert!(
        app.world()
            .get::<crate::stale::BodyStaleMoves>(bare)
            .is_none(),
        "a body that cannot attack is carrying combat history anyway"
    );
}

fn swat() -> MoveSpec {
    let doc = ambition_entity_catalog::EntityCatalogDoc::parse(
        r#"(
            schema_version: 1,
            entities: [(
                id: "seed",
                contracts: (moveset: Some((
                    verbs: {"attack": "swat"},
                    moves: [(
                        id: "swat",
                        clip: (clip: "slash", fallbacks: ["idle"]),
                        duration_s: 0.68,
                        windows: [
                            (start_s: 0.0, end_s: 0.28, tag: Startup, volumes: []),
                            (start_s: 0.28, end_s: 0.36, tag: Active, volumes: [
                                (shape: Rect(offset: (28.0, 0.0), half_extents: (16.0, 12.0)),
                                 damage: 2, knockback: 40.0),
                            ]),
                            (start_s: 0.36, end_s: 0.68, tag: Recovery, volumes: []),
                        ],
                        events: [(at_s: 0.28, kind: Sfx(cue: "swing_light"))],
                    )],
                ))),
            )],
        )"#,
    )
    .unwrap();
    assert!(doc.validate().is_empty());
    doc.entity("seed")
        .unwrap()
        .contracts
        .moveset
        .as_ref()
        .unwrap()
        .move_for_verb("attack")
        .unwrap()
        .clone()
}

#[test]
fn a_swimmer_can_use_the_swim_attack_while_grounded() {
    let standing = swat();
    let mut swimming = standing.clone();
    swimming.id = "sweep".into();
    swimming.windows[1].volumes[0].shape = ambition_entity_catalog::VolumeShape::Rect {
        offset: (15.0, 0.0),
        half_extents: (7.0, 5.0),
    };
    let moveset = ActorMoveset(MovesetContract {
        verbs: [
            ("attack".into(), standing.id.clone()),
            ("attack_swim".into(), swimming.id.clone()),
        ].into(),
        moves: vec![standing, swimming],
    });
    let request = MoveRequest {
        verb: RequestedVerb::Attack(AttackStrength::Normal),
        direction: AttackDir::Forward,
        grounded: true,
        running: false,
        swimming: true,
        getup: None,
        held: HeldMelee::Unarmed,
    };
    assert_eq!(request.select(&moveset.0).spec.unwrap().id, "sweep");
    assert_eq!(moveset.forward_strike_reach(true, false, true, HeldMelee::Unarmed).unwrap().far_side, 22.0);
    assert_eq!(MoveRequest { swimming: false, ..request }.select(&moveset.0).spec.unwrap().id, "swat");
    assert_eq!(moveset.forward_strike_reach(true, false, false, HeldMelee::Unarmed).unwrap().far_side, 44.0);
}

/// ACT3: a press the movement step took as the getup or ledge attack
/// selects the body's move for that way out, whatever its direction or
/// strength, and nothing else does. A moveset that binds no such attack
/// answers the press with its ordinary attack. A smash press taken as the
/// getup attack is not a smash.
#[test]
fn a_getup_press_selects_the_getup_attack() {
    let standing = swat();
    let mut rising = standing.clone();
    rising.id = "rise".into();
    let mut lip = standing.clone();
    lip.id = "lip".into();
    let moveset = ActorMoveset(MovesetContract {
        verbs: [
            ("attack".into(), standing.id.clone()),
            (ambition_entity_catalog::ATTACK_GETUP_VERB.into(), rising.id.clone()),
            (ambition_entity_catalog::ATTACK_LEDGE_VERB.into(), lip.id.clone()),
        ]
        .into(),
        moves: vec![standing.clone(), rising, lip],
    });
    let request = MoveRequest {
        verb: RequestedVerb::Attack(AttackStrength::Normal),
        direction: AttackDir::Forward,
        grounded: true,
        running: true,
        swimming: false,
        getup: Some(GetupFrom::Floor),
        held: HeldMelee::Unarmed,
    };
    let selected = request.select(&moveset.0);
    assert_eq!(selected.spec.unwrap().id, "rise");
    assert!(selected.getup_attack && !selected.running_attack);
    let smash = MoveRequest { verb: RequestedVerb::Attack(AttackStrength::Smash), direction: AttackDir::Up, ..request }.select(&moveset.0);
    assert_eq!(smash.spec.unwrap().id, "rise");
    assert!(smash.getup_attack, "a smash press taken as the getup attack reports it");
    assert_eq!(MoveRequest { getup: None, running: false, ..request }.select(&moveset.0).spec.unwrap().id, "swat");
    let ledge = MoveRequest { getup: Some(GetupFrom::Ledge), grounded: false, ..request }.select(&moveset.0);
    assert_eq!(ledge.spec.unwrap().id, "lip", "the ledge attack is the ledge's own move");
    assert!(ledge.getup_attack);
    let without = ActorMoveset(MovesetContract { verbs: [("attack".into(), standing.id.clone())].into(), moves: vec![standing] });
    let fallback = MoveRequest { running: false, ..request }.select(&without.0);
    assert_eq!(fallback.spec.unwrap().id, "swat", "a moveset with no getup attack answers with its attack");
    assert!(!fallback.getup_attack);
}

/// ACT3, at the trigger: the attack press starts the getup move only when
/// this tick's movement step stood the body up on it (`GetupAttack`), and the
/// press starts one move. On a ledge the press starts the ledge move only
/// when the step took it as the ledge attack (`LedgeGetupAttack`); while the
/// kernel otherwise holds the hang or its getup, the press starts nothing.
#[test]
fn the_trigger_starts_the_getup_attack_the_step_selected() {
    let hang = |climbing, getup_kind| ae::BodyMotionFacts {
        ledge: Some(ae::LedgeFacts { climbing, getup_kind, progress: 0.0 }),
        ..Default::default()
    };
    let cases = [
        ("stood up", Some(ae::MovementOp::GetupAttack), None, Some("rise")),
        ("pressed", None, None, Some("swat")),
        ("ledge attack", Some(ae::MovementOp::LedgeGetupAttack), Some(hang(true, ae::LedgeGetupKind::Attack)), Some("lip")),
        ("hanging", None, Some(hang(false, ae::LedgeGetupKind::Climb)), None),
        ("climbing", None, Some(hang(true, ae::LedgeGetupKind::Climb)), None),
    ];
    for (case, op, facts, expected) in cases {
        let mut app = trigger_app();
        let body = spawn_pressing_body(&mut app);
        let mut rising = swat();
        rising.id = "rise".into();
        let mut lip = swat();
        lip.id = "lip".into();
        let mut contract = swat_moveset();
        contract.verbs.insert(ambition_entity_catalog::ATTACK_GETUP_VERB.into(), rising.id.clone());
        contract.verbs.insert(ambition_entity_catalog::ATTACK_LEDGE_VERB.into(), lip.id.clone());
        contract.moves.extend([rising, lip]);
        let mut step = ae::BodyFrameOutput::default();
        step.events.operations.extend(op);
        app.world_mut().entity_mut(body).insert((ActorMoveset(contract), step));
        if let Some(facts) = facts {
            app.world_mut().entity_mut(body).insert(facts);
        }
        app.update();
        assert_eq!(playing_id(&app, body).as_deref(), expected, "{case}");
        let world = app.world_mut();
        let occurrence = world.get::<MoveOccurrence>(body).map(|occurrence| occurrence.0);
        // The first move a body starts is its occurrence 0.
        assert_eq!(occurrence, expected.map(|_| 0), "{case}: the press did not start exactly one move");
    }
}

/// The same seed move as a full repertoire, reachable by the `"special"` AND
/// `"attack"` verbs — the shape a body carries in an `ActorMoveset`.
fn swat_moveset() -> MovesetContract {
    MovesetContract {
        verbs: [
            ("special".to_string(), "swat".to_string()),
            ("attack".to_string(), "swat".to_string()),
        ]
        .into_iter()
        .collect(),
        moves: vec![swat()],
    }
}

#[derive(Resource, Default)]
struct Captured {
    hits: Vec<HitEvent>,
    events: Vec<MoveEventMessage>,
    slashes: Vec<VfxMessage>,
}

fn capture(
    mut cap: ResMut<Captured>,
    mut hits: MessageReader<HitEvent>,
    mut evs: MessageReader<MoveEventMessage>,
    mut vfx: MessageReader<VfxInRoom>,
) {
    //  victims only. A body-owned melee also publishes the unresolved half
    // of the same strike — the geometry broadcast for breakables and bosses,
    // which name no body. Every assertion in this module counts hits ON a body,
    // so folding the two together would make a one-victim swing look like
    // fourteen hits (one per active tick).
    cap.hits.extend(
        hits.read()
            .filter(|e| matches!(e.target, crate::events::HitTarget::Body(_)))
            .cloned(),
    );
    cap.events.extend(evs.read().cloned());
    cap.slashes.extend(vfx.read().map(|m| m.vfx.clone()));
}

/// A body-local blade, which is what the seam returns: `+x` forward, `+y`
/// toward the feet, origin at the body centre. The strike path places it.
fn test_blade_resolver(
    _catalog: &ambition_characters::actor::character_catalog::CharacterCatalog,
    _cid: Option<&str>,
    animation: &str,
    collision: ae::Vec2,
    _drawn_quad: Option<ae::Vec2>,
    _clip_phase: Option<ambition_entity_catalog::ClipPhase>,
) -> ae::SampledVolume {
    (animation == "attack_side").then(|| {
        let hx = collision.x * 0.8;
        let hy = collision.y * 0.4;
        ae::CombatVolume::convex(vec![
            ae::Vec2::new(-hx, -hy),
            ae::Vec2::new(hx, -hy),
            ae::Vec2::new(hx * 1.4, 0.0),
            ae::Vec2::new(hx, hy),
            ae::Vec2::new(-hx, hy),
        ])
    })
    .into()
}

fn app_with_victim() -> (App, Entity) {
    // The authored-blade path resolves through the install seam exactly like production.
    let mut app = App::new();
    app.insert_resource(ambition_characters::actor::character_catalog::CharacterCatalog::empty());
    app.insert_resource(
        super::super::authored_volumes::AuthoredAttackVolumeResolver::new(test_blade_resolver),
    );
    app.add_message::<HitEvent>();
    app.add_message::<crate::hitbox::LandedBodyHit>();
    app.add_message::<crate::hitbox::ParriedBodyHit>();
    app.add_message::<crate::guard::DeflectedBodyHit>();
    app.add_message::<ambition_sfx::OwnedSfxMessage>();
    app.add_message::<VfxInRoom>();
    app.add_message::<DebrisBurstMessage>();
    app.add_message::<MoveEventMessage>();
    app.add_message::<ambition_vfx::vfx::VfxInRoom>();
    app.init_resource::<Captured>();
    app.init_resource::<WorldTime>();
    app.world_mut().resource_mut::<WorldTime>().set_sim_dt(0.016);
    app.world_mut().resource_mut::<WorldTime>().set_wall_dt(0.016);
    app.add_systems(
        Update,
        (
            advance_move_playback,
            apply_hitbox_damage,
            // CM4: the connect fact for OnHit/OnWhiff cancels, in its
            // production position (right after damage resolution).
            mark_move_playback_landed_hits,
            capture,
        )
            .chain(),
    );
    let victim = app
        .world_mut()
        .spawn((
            ambition_platformer2d_shared_tangle::markers::PlayerEntity,
            ActorFaction::Player,
            ambition_platformer2d_core::BodyKinematics {
                pos: ae::Vec2::new(128.0, 100.0),
                canonical_size: ae::Vec2::new(28.0, 46.0),
                facing: -1.0,
                ..Default::default()
            },
            // The published combat footprint every body carries (§A6).
            ae::CenteredAabb::from_center_size(
                ae::Vec2::new(128.0, 100.0),
                ae::Vec2::new(28.0, 46.0),
            ),
            ambition_platformer2d_core::BodyMotionFacts::default(),
            ambition_platformer2d_core::BodyShieldState::default(),
            ambition_characters::actor::BodyCombat::default(),
        ))
        .id();
    (app, victim)
}

fn spawn_attacker(app: &mut App, pos: ae::Vec2, body: ae::Vec2, spec: MoveSpec) -> Entity {
    app.world_mut()
        .spawn((
            ae::CenteredAabb::new(pos, body),
            // The playback system resolves the owner's gravity frame from
            // its authoritative kinematics, like every real actor carries.
            ae::BodyKinematics { material: Default::default(),
                pos,
                vel: ae::Vec2::ZERO,
                canonical_size: body,
                facing: 1.0,
            },
            ActorFaction::Enemy,
            MovePlayback::new(spec, 1.0),
        ))
        .id()
}

/// An attacker mid-move whose SMASH CHARGE is already held to its authored
/// maximum — the state a fully-charged release is in.
///
/// ⛔ `spawn_attacker` above inserts an UNCHARGED playback, and that is correct
/// for every other fixture here. A charge test built on it never enters charge
/// mode at all: before the payoff had one authority, such a fixture still read
/// a full multiplier off the move's timeline, so it passed while asserting a
/// mechanism it never exercised.
fn spawn_charged_attacker(app: &mut App, pos: ae::Vec2, body: ae::Vec2, spec: MoveSpec) -> Entity {
    let mut playback = MovePlayback::new(spec, 1.0)
        .charged_by_gesture(Some(ambition_entity_catalog::ChargeGesture::Smash));
    // A move authoring no payoff resolves no policy and stays uncharged, which
    // is the parity half of the caller's question rather than a broken fixture.
    if let Some(charge) = playback.charge.as_mut() {
        charge.held_s = charge.policy.max_hold_s;
    }
    app.world_mut()
        .spawn((
            ae::CenteredAabb::new(pos, body),
            ae::BodyKinematics { material: Default::default(),
                pos,
                vel: ae::Vec2::ZERO,
                canonical_size: body,
                facing: 1.0,
            },
            ActorFaction::Enemy,
            playback,
        ))
        .id()
}

fn run_seconds(app: &mut App, seconds: f32) {
    let steps = (seconds / 0.016).ceil() as usize;
    for _ in 0..steps {
        app.update();
    }
}

///  A move event authored AT the start of the move must still fire.
///
///  nothing caught it because every fixture in this file authors a NON-ZERO
/// event time — `one_tick_sfx_move` below uses `0.01`. The boundary was the one
/// value the production config actually uses.
#[test]
fn an_event_authored_at_the_first_instant_is_not_pre_fired() {
    let mut spec = simple_melee(&SimpleMeleeParams {
        windup_s: 0.0,
        ..SimpleMeleeParams::default()
    });
    spec.events = vec![MoveEvent {
        at_s: 0.0,
        kind: MoveEventKind::Sfx {
            cue: "player.robot.slash.air".to_string(),
        },
    }];
    let playback = MovePlayback::new(spec, 1.0);
    assert!(
        !playback.fired[0],
        "an event at t=0 was pre-marked fired, so it can never sound"
    );
}

/// ACT2: a body in hitlag gives its move the same frozen step its travel
/// takes. The timeline stands still and the move's event waits; once the
/// freeze lifts the clock resumes from where it stood.
#[test]
fn a_move_stands_still_while_its_owner_is_in_hitlag() {
    let (mut app, _victim) = app_with_victim();
    let attacker = spawn_attacker(
        &mut app,
        ae::Vec2::new(0.0, 100.0),
        ae::Vec2::new(28.0, 46.0),
        one_tick_sfx_move("act2.freeze"),
    );
    app.world_mut().entity_mut(attacker).insert(ambition_characters::actor::BodyCombat {
        hitstop_timer: 0.1,
        ..Default::default()
    });
    run_seconds(&mut app, 0.05);
    let held = app.world().get::<MovePlayback>(attacker).expect("move live");
    assert_eq!(held.t, 0.0, "the move advanced through its owner's hitlag");
    assert!(!held.fired[0], "an event fired while the move was frozen");
    app.world_mut()
        .get_mut::<ambition_characters::actor::BodyCombat>(attacker)
        .expect("combat")
        .hitstop_timer = 0.0;
    app.update();
    let released = app.world().get::<MovePlayback>(attacker).expect("move live");
    assert!(
        (released.t - 0.016).abs() < 1e-6,
        "the released move spent {} s, not one step",
        released.t
    );
    assert!(released.fired[0], "the event did not fire once the freeze lifted");
}

fn one_tick_sfx_move(cue: &str) -> MoveSpec {
    let mut spec = simple_melee(&SimpleMeleeParams::default());
    spec.events = vec![MoveEvent {
        at_s: 0.01,
        kind: MoveEventKind::Sfx {
            cue: cue.to_string(),
        },
    }];
    spec
}

#[test]
fn a_move_releases_a_crawlers_grip_at_the_authored_beat() {
    fn attached(app: &App, body: Entity) -> bool {
        let model = app.world().get::<ae::MotionModel>(body).unwrap();
        matches!(model, ae::MotionModel::AdhesiveCrawler(crawler) if crawler.state.is_attached())
    }

    let (mut app, _) = app_with_victim();
    let mut spec = simple_melee(&SimpleMeleeParams::default());
    spec.events = vec![ron::from_str("(at_s: 0.025, kind: ReleaseGrip)").unwrap()];
    let body = spawn_attacker(&mut app, ae::Vec2::ZERO, ae::Vec2::new(24.0, 40.0), spec);
    let mut crawler = ae::AdhesiveCrawlerMotion::default();
    crawler.state = ae::CrawlerState::attached(ae::Vec2::Y);
    app.world_mut().entity_mut(body).insert(ae::MotionModel::AdhesiveCrawler(crawler));
    app.update();
    assert!(attached(&app, body));
    app.update();
    assert!(!attached(&app, body));
}

#[test]
fn ending_side_motion_preserves_fall_in_the_owners_gravity_frame() {
    for gravity in [ae::Vec2::Y, ae::Vec2::X, ae::Vec2::new(0.6, 0.8)] {
        let (mut app, _) = app_with_victim();
        let mut spec = simple_melee(&SimpleMeleeParams::default());
        spec.events = vec![MoveEvent {
            at_s: 0.01,
            kind: MoveEventKind::Impulse {
                local: (0.0, 0.0),
                mode: ambition_entity_catalog::ImpulseMode::SetSide,
            },
        }];
        let body = spawn_attacker(&mut app, ae::Vec2::ZERO, ae::Vec2::new(24.0, 40.0), spec);
        let basis = ae::AccelerationFrame::new(gravity);
        app.world_mut().get_mut::<ae::BodyKinematics>(body).unwrap().vel =
            basis.to_world(ae::Vec2::new(800.0, -180.0));
        let mut frame = ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame::default();
        frame.publish_resolved_frame(ae::MotionFrame::from_direction(gravity, 900.0));
        app.world_mut().entity_mut(body).insert(frame);
        app.update();
        let local = basis.to_local(app.world().get::<ae::BodyKinematics>(body).unwrap().vel);
        assert!(local.x.abs() < 1e-3, "the move kept its rush: {local:?}");
        assert!((local.y + 180.0).abs() < 1e-3, "the side stop changed its fall: {local:?}");
    }
}

/// A timed self-motion event is in its owner's own units: an `Add` burst
/// scales with the body and leaves the velocity it already had alone, and a
/// `SetSide` target scales while keeping the fall. The start impulse takes the
/// same conversion (`a_start_impulse_is_in_the_bodys_own_units`).
#[test]
fn a_timed_impulse_is_in_the_owners_own_units() {
    for scale in [0.5_f32, 1.0, 2.0] {
        for (mode, expect_side) in [
            (ambition_entity_catalog::ImpulseMode::Add, 30.0 + 200.0 * scale),
            (ambition_entity_catalog::ImpulseMode::SetSide, 200.0 * scale),
        ] {
            let (mut app, _) = app_with_victim();
            let mut spec = simple_melee(&SimpleMeleeParams::default());
            spec.events = vec![MoveEvent {
                at_s: 0.01,
                kind: MoveEventKind::Impulse { local: (200.0, -100.0), mode },
            }];
            let body = spawn_attacker(&mut app, ae::Vec2::ZERO, ae::Vec2::new(24.0, 40.0), spec);
            {
                let mut kin = app.world_mut().get_mut::<ae::BodyKinematics>(body).unwrap();
                kin.material = ae::frame::BodyMaterial::new(scale, bevy::math::Mat2::IDENTITY).unwrap();
                kin.vel = ae::Vec2::new(30.0, 70.0);
            }
            app.update();
            let vel = app.world().get::<ae::BodyKinematics>(body).unwrap().vel;
            let facing = app.world().get::<MovePlayback>(body).unwrap().facing;
            let expect_down = match mode {
                ambition_entity_catalog::ImpulseMode::Add => 70.0 - 100.0 * scale,
                _ => 70.0,
            };
            assert!(
                (vel.x * facing - expect_side).abs() < 1e-3 && (vel.y - expect_down).abs() < 1e-3,
                "scale {scale} {mode:?}: {vel:?}, wanted side {expect_side} down {expect_down}"
            );
        }
    }
}

/// Authored move events capture their CHARACTER PROVIDER at the move clock,
/// before the event enters the external-effect quarantine. A crossover match
/// can therefore play Sanic and Mary-O cues under one session owner without
/// guessing from whichever provider supplies the session's background music.
#[test]
fn move_events_capture_character_provider_presentation_sources() {
    let (mut app, _victim) = app_with_victim();
    // No `BodyPresentationSource` is published in this fixture, so the
    // attribution comes from the prepared cast directly.
    app.insert_resource(ambition_characters::prepared::prepare_cast_for_test(
        &ambition_characters::actor::character_catalog::CharacterCatalog::empty(),
        [
            ambition_characters::actor::definition::CharacterDefinition::new(
                "sanic", "Sanic", "sanic",
            ),
            ambition_characters::actor::definition::CharacterDefinition::new(
                "mary_o", "Mary-O", "mary_o",
            ),
        ],
    ));

    let worn = spawn_attacker(
        &mut app,
        ae::Vec2::new(70.0, 100.0),
        ae::Vec2::new(16.0, 24.0),
        one_tick_sfx_move("sanic.spin"),
    );
    app.world_mut()
        .entity_mut(worn)
        .insert(ambition_characters::actor::CharacterForm::new("sanic"));

    let actor = spawn_attacker(
        &mut app,
        ae::Vec2::new(170.0, 100.0),
        ae::Vec2::new(16.0, 24.0),
        one_tick_sfx_move("mary_o.jump"),
    );
    app.world_mut()
        .entity_mut(actor)
        .insert(ambition_characters::actor::CharacterForm::new("mary_o"));

    app.update();

    let messages = app.world().resource::<Messages<MoveEventMessage>>();
    let mut cursor = messages.get_cursor();
    let sources: std::collections::BTreeSet<String> = cursor
        .read(messages)
        .map(|message| message.presentation_source.as_str().to_string())
        .collect();
    assert_eq!(
        sources,
        std::collections::BTreeSet::from(["mary_o".to_string(), "sanic".to_string()])
    );
}

/// ⛔⛤ THE DAMAGE BOX IS SHAPED BY THE CHARACTER THE BODY IS **WEARING**.
///
/// `trigger_moveset_moves`' manifest lookup decides the SHAPE OF THE DAMAGE BOX,
/// and it once asked a sprite id copied onto `CombatTuning` before the worn
/// character, so a transformed body swung the hit polygon of the character it
/// used to be. The copy is gone; this pins that the seam asks the worn id.
///
/// ⭐ THIS ASKS THE SEAM'S OWN QUESTION rather than comparing two polygons. The
/// resolver is an injected closure, so recording WHICH ID IT IS ASKED FOR needs no
/// sheet, no catalog and no art.
#[test]
fn the_strike_poly_comes_from_the_character_the_body_wears() {
    use std::sync::{Arc, Mutex};

    let asked: Arc<Mutex<Vec<Option<String>>>> = Arc::new(Mutex::new(Vec::new()));
    let (mut app, _victim) = app_with_victim();
    {
        let sink = Arc::clone(&asked);
        app.insert_resource(
            crate::authored_volumes::AuthoredAttackVolumeResolver::from_closure(
                move |catalog, cid, animation, collision, drawn_quad, clip_phase| {
                    sink.lock().expect("the sink is not poisoned")
                        .push(cid.map(str::to_string));
                    test_blade_resolver(catalog, cid, animation, collision, drawn_quad, clip_phase)
                },
            ),
        );
    }
    let attacker = spawn_attacker(
        &mut app,
        ae::Vec2::new(100.0, 100.0),
        ae::Vec2::new(30.0, 48.0),
        simple_melee(&SimpleMeleeParams::default()),
    );
    app.world_mut()
        .entity_mut(attacker)
        .insert(ambition_characters::actor::CharacterForm::new("sanic"));

    // Cross the windup into the active window, where the volume resolves.
    run_seconds(&mut app, 0.14);

    let asked = asked.lock().expect("the sink is not poisoned").clone();
    assert!(
        !asked.is_empty(),
        "the manifest seam was never reached, so this fixture measures nothing: \
         a bladed (`vfx`-tagged) Active window has to open before any id is asked for"
    );
    assert!(
        asked.iter().all(|id| id.as_deref() == Some("sanic")),
        "the strike volume resolved against something other than the character \
         the body wears. A body that transformed keeps the old character's hit \
         polygon: {asked:?}"
    );
}

/// The strike scales an authored blade by the quad the body is DRAWN at.
///
/// A blade is drawn in frame pixels, so its world size is the art's quad. The
/// resolver re-derived that quad from the catalog join at hit time, which
/// answers for a different box than the renderer draws: measured 2026-09-25,
/// 40 of 302 worn bodies across the shipped rooms were drawn at a quad the join
/// did not give, among them `super_sanic`, whose authored blades resolved 3.5%
/// smaller than the art. Asked of the injected resolver, like the worn id above.
#[test]
fn the_strike_poly_is_scaled_by_the_quad_the_body_is_drawn_at() {
    use std::sync::{Arc, Mutex};

    let asked: Arc<Mutex<Vec<Option<ae::Vec2>>>> = Arc::new(Mutex::new(Vec::new()));
    let (mut app, _victim) = app_with_victim();
    {
        let sink = Arc::clone(&asked);
        app.insert_resource(
            crate::authored_volumes::AuthoredAttackVolumeResolver::from_closure(
                move |catalog, cid, animation, collision, drawn_quad, clip_phase| {
                    sink.lock().expect("the sink is not poisoned").push(drawn_quad);
                    test_blade_resolver(catalog, cid, animation, collision, drawn_quad, clip_phase)
                },
            ),
        );
    }
    // Deliberately not the collision box nor any fit of it, so a strike that
    // derives a quad cannot pass by coincidence.
    let drawn = ae::Vec2::new(71.0, 83.0);
    let attacker = spawn_attacker(
        &mut app,
        ae::Vec2::new(100.0, 100.0),
        ae::Vec2::new(30.0, 48.0),
        simple_melee(&SimpleMeleeParams::default()),
    );
    app.world_mut().entity_mut(attacker).insert((
        ambition_characters::actor::CharacterForm::new("sanic"),
        crate::components::ActorRenderSize(drawn),
    ));

    run_seconds(&mut app, 0.14);

    let asked = asked.lock().expect("the sink is not poisoned").clone();
    assert!(
        !asked.is_empty(),
        "the manifest seam was never reached, so this fixture measures nothing"
    );
    assert!(
        asked.iter().all(|quad| *quad == Some(drawn)),
        "the strike scaled its authored blade by a quad other than the one the \
         body is drawn at: {asked:?}"
    );
}

/// §7.1 + §7.2 (the bespoke-path parity restored onto the moveset):
/// a bladed (`vfx`-tagged) swing whose clip has an AUTHORED manifest
/// hitbox swings THAT blade — the live hitbox carries the sprite's convex
/// hull, not `simple_melee`'s synthetic rect — and the slash VFX is drawn
/// from the SAME resolved volume, exactly once, at the Active edge.
#[test]
fn bladed_swing_resolves_the_authored_blade_and_draws_its_slash() {
    let (mut app, _victim) = app_with_victim();
    // No `ActorConfig` → the player manifest root; `simple_melee`'s clip
    // is `attack_side`, the authored blade row (a convex poly).
    spawn_attacker(
        &mut app,
        ae::Vec2::new(100.0, 100.0),
        ae::Vec2::new(30.0, 48.0),
        simple_melee(&SimpleMeleeParams::default()),
    );
    // Cross the 0.12s windup into the active window.
    run_seconds(&mut app, 0.14);
    let volumes: Vec<_> = {
        let mut q = app.world_mut().query::<(Entity, &Hitbox)>();
        q.iter(app.world()).map(|(entity, hitbox)| (entity, hitbox.shape.clone())).collect()
    };
    assert_eq!(volumes.len(), 1, "the active window's volume is live");
    assert!(
        matches!(volumes[0].1, Some(ae::VolumeShape::Convex { .. })),
        "the swing carries the AUTHORED convex blade, got {:?}",
        volumes[0].1,
    );
    let cap = app.world().resource::<Captured>();
    let slashes: Vec<_> = cap
        .slashes
        .iter()
        .filter(|m| matches!(m, VfxMessage::Slash { .. }))
        .collect();
    assert_eq!(slashes.len(), 1, "one slash VFX at the Active edge");
    if let VfxMessage::Slash {
        kind, pose, shape, strike, ..
    } = slashes[0]
    {
        assert_eq!(*strike, volumes[0].0);
        assert_eq!(*kind, ambition_vfx::vfx::SlashKind::Arc);
        assert_eq!(*pose, ambition_vfx::vfx::SlashPose::Side);
        let ae::SwingShape::Sweep {
            origin,
            dir,
            length,
            near_half,
            far_half,
        } = *shape
        else {
            panic!("a forward blade arc is a sweep, got {shape:?}");
        };
        assert!(
            dir.x > 0.0,
            "the slash points along the strike (facing +x), got {dir:?}",
        );
        //  BODY-LOCAL. The cue carries the swing in the attacker's frame so
        // presentation can re-place it on a moving body every frame; a
        // world-space origin here would mean the effect is nailed to the ground
        // while the hitbox that drew it follows the owner.
        assert!(
            origin.length() < 200.0,
            "the origin is relative to the attacker, not the world: {origin:?}",
        );
        // The cue carries the SWING's own proportions, not a bounding square.
        // `test_blade_resolver`'s blade spans 2.4x the body half-width forward
        // and 2x the body's 0.4-height across — a 1.5:1 shape — and the cue
        // should say 1.5:1. The scalar this replaced could only ever say 1:1.
        // This is the assertion that fails if anyone reduces the volume to
        // `.bounds()` on the way out again.
        let aspect = length / (far_half * 2.0);
        assert!(
            (aspect - 1.5).abs() < 0.05,
            "the quad takes the blade's proportions (expected ~1.5:1): \
             length {length}, width {}",
            far_half * 2.0,
        );
        assert_eq!(
            near_half, far_half,
            "this fixture blade is a nosed rectangle, not a flaring arc — it \
             does not widen, and the cue should not invent a flare",
        );
    }
}

/// §7.1 fallback: a bladed swing whose clip authors NO manifest row keeps
/// the synthetic rect (payload intact — the hit still lands) and still
/// draws its slash. Nothing regresses for unmanifested characters.
#[test]
fn unauthored_clip_falls_back_to_the_synthetic_rect_and_still_slashes() {
    let (mut app, _victim) = app_with_victim();
    let mut spec = simple_melee(&SimpleMeleeParams {
        reach_px: 60.0,
        ..Default::default()
    });
    // A clip no sprite ever authors → manifest miss. (Even `attack_up`
    // resolves a real upward hull now, so use a nonsense row.)
    spec.clip.clip = "no_such_authored_row".to_string();
    spec.clip.fallbacks.clear();
    spawn_attacker(
        &mut app,
        ae::Vec2::new(100.0, 100.0),
        ae::Vec2::new(30.0, 48.0),
        spec,
    );
    run_seconds(&mut app, 0.14);
    let shapes: Vec<Option<ae::VolumeShape>> = {
        let mut q = app.world_mut().query::<&Hitbox>();
        q.iter(app.world()).map(|h| h.shape.clone()).collect()
    };
    assert_eq!(shapes.len(), 1);
    assert!(
        shapes[0].is_none(),
        "manifest miss → the synthetic rect path (shape None), got {:?}",
        shapes[0],
    );
    let cap = app.world().resource::<Captured>();
    assert_eq!(
        cap.slashes
            .iter()
            .filter(|m| matches!(m, VfxMessage::Slash { .. }))
            .count(),
        1,
        "the fallback swing still draws its slash",
    );
    assert_eq!(cap.hits.len(), 1, "the fallback rect still lands its hit");
}

/// The AERIALS bind `air_*` clips, not `attack_air*` — that rename is what lets
/// them resolve their authored hit polys — and the pose match only knew the
/// grounded names, so the up-air and the down-air drew the horizontal crescent.
/// Rotation hid it: the art pointed the right way, and was the wrong art.
///
/// Restore either arm below to `_ => Side` and this goes red; that is the only
/// thing standing between the aerials and one generic swoosh.
#[test]
fn the_aerials_select_their_own_slash_pose_not_the_side_arc() {
    for (clip, expected) in [
        ("air_up", ambition_vfx::vfx::SlashPose::Up),
        ("air_down", ambition_vfx::vfx::SlashPose::Down),
    ] {
        let (mut app, _victim) = app_with_victim();
        let mut spec = simple_melee(&SimpleMeleeParams::default());
        spec.clip.clip = clip.to_string();
        spec.clip.fallbacks.clear();
        spawn_attacker(
            &mut app,
            ae::Vec2::new(100.0, 100.0),
            ae::Vec2::new(30.0, 48.0),
            spec,
        );
        run_seconds(&mut app, 0.14);
        let cap = app.world().resource::<Captured>();
        let slash = cap
            .slashes
            .iter()
            .find(|m| matches!(m, VfxMessage::Slash { .. }))
            .unwrap_or_else(|| panic!("the `{clip}` attack should emit a slash VFX"));
        if let VfxMessage::Slash { pose, .. } = slash {
            assert_eq!(*pose, expected, "`{clip}` draws its own row");
        }
    }
}

#[test]
fn upward_attack_selects_the_upward_slash_pose() {
    let (mut app, _victim) = app_with_victim();
    let mut spec = simple_melee(&SimpleMeleeParams::default());
    spec.clip.clip = "attack_up".to_string();
    spec.clip.fallbacks.clear();
    spawn_attacker(
        &mut app,
        ae::Vec2::new(100.0, 100.0),
        ae::Vec2::new(30.0, 48.0),
        spec,
    );
    run_seconds(&mut app, 0.14);
    let cap = app.world().resource::<Captured>();
    let slash = cap
        .slashes
        .iter()
        .find(|m| matches!(m, VfxMessage::Slash { .. }))
        .expect("the upward attack should emit a slash VFX");
    if let VfxMessage::Slash { pose, .. } = slash {
        assert_eq!(*pose, ambition_vfx::vfx::SlashPose::Up);
    }
}

/// core: the authored timeline drives the REAL damage path. No hit during startup; the active
/// window spawns the volume and the standing victim takes the authored damage; the window's
/// exit despawns the box; move completion removes the component. The timed event fires once.
#[test]
fn data_driven_move_lands_a_hit_through_the_real_path() {
    let (mut app, _victim) = app_with_victim();
    let attacker = spawn_attacker(
        &mut app,
        ae::Vec2::new(100.0, 100.0),
        ae::Vec2::new(15.0, 24.0),
        swat(),
    );

    // Startup: nothing live, nothing hit, no event yet.
    run_seconds(&mut app, 0.20);
    {
        let cap = app.world().resource::<Captured>();
        assert!(cap.hits.is_empty(), "no hit during startup");
        assert!(cap.events.is_empty(), "no event during startup");
    }
    assert_eq!(count_hitboxes(&mut app), 0);

    // Cross into the active window: volume live, hit lands, event fired.
    run_seconds(&mut app, 0.12);
    assert_eq!(count_hitboxes(&mut app), 1, "active window volume is live");
    {
        let cap = app.world().resource::<Captured>();
        assert_eq!(cap.hits.len(), 1, "the swat landed exactly once");
        assert_eq!(cap.events.len(), 1, "swing event fired exactly once");
        assert!(matches!(
            &cap.events[0].kind,
            MoveEventKind::Sfx { cue } if cue == "swing_light"
        ));
    }

    // Past the window: box despawned. Past the move: component removed.
    run_seconds(&mut app, 0.1);
    assert_eq!(count_hitboxes(&mut app), 0, "window exit despawns the box");
    run_seconds(&mut app, 0.3);
    assert!(
        app.world().get::<MovePlayback>(attacker).is_none(),
        "finished move retires its playback"
    );
    let cap = app.world().resource::<Captured>();
    assert_eq!(cap.hits.len(), 1, "no double hit across the whole move");
}

/// B1 (fable review §B1): a moveset volume's authored offset is BODY-LOCAL (side, down); the
/// spawned `FollowOwner` hitbox must rotate it into the owner's gravity frame at spawn, so the SAME
/// move lands its box in the same BODY-relative place under every gravity.
#[test]
fn moveset_hitboxes_keep_canonical_shape_and_follow_physical_material() {
    // Authored body-local rect: forward (side +28) AND above the head
    // (down −20), non-square half so a 90° rotation is observable.
    fn overhead_swat() -> MoveSpec {
        let doc = ambition_entity_catalog::EntityCatalogDoc::parse(
            r#"(
                schema_version: 1,
                entities: [(
                    id: "seed",
                    contracts: (moveset: Some((
                        verbs: {"attack": "overhead"},
                        moves: [(
                            id: "overhead",
                            clip: (clip: "slash", fallbacks: ["idle"]),
                            duration_s: 0.68,
                            windows: [
                                (start_s: 0.0, end_s: 0.28, tag: Startup, volumes: []),
                                (start_s: 0.28, end_s: 0.36, tag: Active, volumes: [
                                    (shape: Rect(offset: (28.0, -20.0), half_extents: (16.0, 12.0)),
                                     damage: 2, knockback: 40.0),
                                ]),
                                (start_s: 0.36, end_s: 0.68, tag: Recovery, volumes: []),
                            ],
                            events: [],
                        )],
                    ))),
                )],
            )"#,
        )
        .unwrap();
        doc.entity("seed")
            .unwrap()
            .contracts
            .moveset
            .as_ref()
            .unwrap()
            .move_for_verb("attack")
            .unwrap()
            .clone()
    }

    // Spawn under `gravity` (facing +1), run into the 0.28–0.36 active window,
    // and read the live `FollowOwner` hitbox's world-frame offset + half.
    fn spawn_and_read(gravity: ae::Vec2) -> (ae::Vec2, ae::Vec2) {
        let (mut app, _victim) = app_with_victim();
        let attacker = spawn_attacker(
            &mut app,
            ae::Vec2::new(100.0, 100.0),
            ae::Vec2::new(15.0, 24.0),
            overhead_swat(),
        );
        // Set the reference and physical pose independently.
        let mut frame =
            ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame::default();
        frame.publish_resolved_frame(ae::MotionFrame::from_direction(gravity, 900.0));
        app.world_mut().entity_mut(attacker).insert(frame);
        app.world_mut().get_mut::<ae::BodyKinematics>(attacker).unwrap().material =
            ae::frame::BodyMaterial::new(1.0, bevy::math::Mat2::from_cols(
                ae::Vec2::new(gravity.y, -gravity.x), gravity,
            )).unwrap();
        run_seconds(&mut app, 0.31); // t ≈ 0.32, inside the active window
        let mut state = app.world_mut().query::<&Hitbox>();
        let hb = state
            .iter(app.world())
            .next()
            .expect("active window spawns the volume");
        match hb.anchor {
            HitboxAnchor::FollowOwner { local_offset } => {
                assert_eq!(local_offset, ae::Vec2::new(28.0, -20.0));
                assert_eq!(hb.half_extent, ae::Vec2::new(16.0, 12.0));
                let kin = app.world().get::<ae::BodyKinematics>(attacker).unwrap();
                let bounds = hb.world_volume(Some(kin)).unwrap().bounds();
                (bounds.center() - kin.pos, bounds.half_size())
            },
            _ => panic!("a moveset volume must anchor FollowOwner"),
        }
    }

    // ⚠ DERIVED FROM THE KNOB, NOT RETYPED. The strike road grows an authored
    // ⭐ THE SUBJECT IS GRAVITY INVARIANCE, not the absolute size: the authored
    // numbers below are the move's own and the assertions compare across gravity
    // directions, so a geometry change moves all four arms together.
    let authored_local = ae::Vec2::new(28.0, -20.0); // facing +1
    let authored_half = ae::Vec2::new(16.0, 12.0);
    for dir in [
        ae::Vec2::new(0.0, 1.0),  // down (baseline)
        ae::Vec2::new(1.0, 0.0),  // right
        ae::Vec2::new(0.0, -1.0), // up
        ae::Vec2::new(-1.0, 0.0), // left
    ] {
        let (world_offset, world_half) = spawn_and_read(dir);
        let frame = ae::AccelerationFrame::new(dir);
        // Recover the canonical offset from the placed physical volume.
        let recovered = frame.to_local(world_offset);
        assert!(
            (recovered - authored_local).length() < 1e-3,
            "dir {dir:?}: the body-local strike offset must be gravity-invariant; \
             got {recovered:?}, want {authored_local:?}"
        );
        // The physical envelope follows the material axes.
        let expected_half = frame.to_world_half(authored_half);
        assert!(
            (world_half - expected_half).length() < 1e-3,
            "dir {dir:?}: half-extent must rotate with gravity; got {world_half:?}, \
             want {expected_half:?}"
        );
    }
}

/// CM3: a fully-charged release scales the spawned hitbox's damage AND
/// knockback by `charge_mult`; `1.0` is byte-parity.
#[test]
fn a_charged_release_scales_the_spawned_hitbox() {
    fn charge_move(mult: f32) -> MoveSpec {
        let ron = format!(
            r#"(
                schema_version: 1,
                entities: [(
                    id: "seed",
                    contracts: (moveset: Some((
                        verbs: {{"attack": "smash"}},
                        moves: [(
                            id: "smash",
                            clip: (clip: "slash", fallbacks: ["idle"]),
                            duration_s: 0.5,
                            charge_mult: {mult},
                            landing_lag_s: None,
                            autocancel_after_s: None,
                            sprite_spin_hz: None,
                            equips: None,
                            shot_damage: None, beats: None,
                            windows: [
                                (start_s: 0.0, end_s: 0.2, tag: Startup, volumes: []),
                                (start_s: 0.2, end_s: 0.4, tag: Active, volumes: [
                                    (shape: Rect(offset: (28.0, 0.0), half_extents: (16.0, 12.0)),
                                     damage: 5, knockback: 100.0),
                                ]),
                            ],
                        )],
                    ))),
                )],
            )"#
        );
        let doc = ambition_entity_catalog::EntityCatalogDoc::parse(&ron).unwrap();
        doc.entity("seed")
            .unwrap()
            .contracts
            .moveset
            .as_ref()
            .unwrap()
            .move_for_verb("attack")
            .unwrap()
            .clone()
    }
    let read = |mult: f32| -> (i32, f32) {
        let (mut app, _v) = app_with_victim();
        // ⛔ THE FIXTURE HAS TO ENTER CHARGE MODE. This used to spawn an
        // ORDINARY playback and run the clock past the Startup window, calling
        // that "fully charged" — but a use with no `MoveCharge` never charged
        // anything, and the doubling it observed came from the timeline road
        // that has since been deleted. It asserted the right outcome through
        // the wrong mechanism, which is why deleting the road turned it red.
        spawn_charged_attacker(
            &mut app,
            ae::Vec2::new(100.0, 100.0),
            ae::Vec2::new(15.0, 24.0),
            charge_move(mult),
        );
        // Into the Active window (t ≈ 0.26), where the volume spawns.
        run_seconds(&mut app, 0.25);
        let mut q = app.world_mut().query::<&Hitbox>();
        let hb = q
            .iter(app.world())
            .next()
            .expect("the active window spawns the volume");
        let knockback = match hb.knockback {
            crate::strike::HitboxKnockback::LaunchSpeed { base, growth } => {
                assert_eq!(growth, None, "charge fixture authors no growth");
                base
            }
            other => panic!("moveset melee must author a launch speed, got {other:?}"),
        };
        (hb.damage, knockback)
    };
    assert!(
        charge_move(2.0).charge_policy().is_some(),
        "the paying fixture resolves no charge policy, so nothing below can \
         observe a charge being paid"
    );
    // Parity: unit mult leaves the authored values exactly.
    assert_eq!(read(1.0), (5, 100.0));
    // Full charge at 2.0 doubles both.
    let (dmg, kb) = read(2.0);
    assert_eq!(dmg, 10, "damage doubles at full charge");
    assert!(
        (kb - 200.0).abs() < 1e-3,
        "knockback doubles at full charge: {kb}"
    );
}

///  A LIVE STRIKE KEEPS THE ORIENTATION ITS MOVE STARTED WITH.
///
/// Locomotion facing is mutable and changes for reasons that have nothing to do
/// with the swing in flight — a stick nudge, a wall contact, a brain retarget.
/// If an active hitbox read it, a fighter could turn mid-animation and have the
/// blade teleport to the other side of its own body, hitting somebody it never
/// swung at and missing the one it did.
///
/// `MovePlayback` captures `facing` at move start and every strike volume is
/// mirrored through THAT, never through `BodyKinematics::facing`. The mechanism
/// already existed; nothing pinned it, which is how it would have been
/// refactored away by a well-meaning "use the body's facing, it's right there".
///
///  the vacuity guard is the second half: the body's facing must actually
/// have flipped, or this asserts nothing.
#[test]
fn a_live_strike_keeps_the_facing_its_move_started_with() {
    let (mut app, victim) = app_with_victim();
    // The victim sits to the RIGHT of the attacker (`app_with_victim` places it
    // at x=128; the attacker spawns at x=100 looking +x).
    let attacker = spawn_attacker(
        &mut app,
        ae::Vec2::new(100.0, 100.0),
        ae::Vec2::new(12.0, 18.0),
        swat(),
    );

    // Into the startup window, before the Active edge — the strike is committed
    // but no volume is live yet, which is exactly when a turn is most tempting.
    run_seconds(&mut app, 0.10);
    assert!(
        app.world().resource::<Captured>().hits.is_empty(),
        "the fixture must still be winding up, or the turn below happens too late"
    );

    // Turn the BODY around, the way locomotion would.
    {
        let mut kin = app
            .world_mut()
            .get_mut::<ae::BodyKinematics>(attacker)
            .unwrap();
        kin.facing = -1.0;
    }
    //  the vacuity half: the turn really happened, and the move did NOT adopt it.
    assert_eq!(
        app.world()
            .get::<ae::BodyKinematics>(attacker)
            .unwrap()
            .facing,
        -1.0,
        "the body must genuinely be facing the other way"
    );
    assert_eq!(
        app.world().get::<MovePlayback>(attacker).unwrap().facing,
        1.0,
        "the MOVE keeps the orientation it committed to — this is the snapshot"
    );

    run_seconds(&mut app, 0.40);
    let cap = app.world().resource::<Captured>();
    assert_eq!(
        cap.hits.len(),
        1,
        "the swing still lands on the body it was aimed at, despite the turn"
    );
    assert_eq!(cap.hits[0].target, crate::events::HitTarget::Body(victim));
}

/// decomposability proof: the SAME MoveSpec value bound to a second, differently-shaped actor
/// lands the same hit — re-binding is data.
#[test]
fn rebinding_the_same_move_to_another_actor_is_data_only() {
    let (mut app, _victim) = app_with_victim();
    // A "goblin": different body, different position, same move data.
    spawn_attacker(
        &mut app,
        ae::Vec2::new(156.0, 100.0), // attacks leftward…
        ae::Vec2::new(12.0, 18.0),
        swat(),
    );
    // …so flip its facing to reach the victim at x=128.
    let goblin = app
        .world_mut()
        .query_filtered::<Entity, With<MovePlayback>>()
        .iter(app.world())
        .next()
        .unwrap();
    app.world_mut()
        .get_mut::<MovePlayback>(goblin)
        .unwrap()
        .facing = -1.0;

    run_seconds(&mut app, 0.40);
    let cap = app.world().resource::<Captured>();
    assert_eq!(
        cap.hits.len(),
        1,
        "the goblin lands the player-authored move with zero Rust changes"
    );
}

/// After 0.32s of world time the undilated attacker has already hit; the dilated one is still
/// in startup with a proportionally smaller phase. Its hit arrives ~4x later, and the volume's
/// world-time life stretches with it.
#[test]
fn dilated_owner_slows_windows_and_picture_together() {
    let (mut app, _victim) = app_with_victim();
    let dilated = spawn_attacker(
        &mut app,
        ae::Vec2::new(100.0, 100.0),
        ae::Vec2::new(15.0, 24.0),
        swat(),
    );
    app.world_mut()
        .entity_mut(dilated)
        .insert(ProperTimeScale(0.25));

    run_seconds(&mut app, 0.32);
    {
        let cap = app.world().resource::<Captured>();
        assert!(cap.hits.is_empty(), "dilated attacker is still winding up");
        let playback = app.world().get::<MovePlayback>(dilated).unwrap();
        // ~0.32s world → ~0.08s proper → phase ~0.12, picture in startup.
        assert!(
            playback.phase() < 0.28 / 0.68,
            "picture is slaved to the slow clock"
        );
    }

    // Four times the world time reaches the same proper-time window.
    run_seconds(&mut app, 1.0);
    let cap = app.world().resource::<Captured>();
    assert_eq!(cap.hits.len(), 1, "the dilated swat lands, just later");
}

fn count_hitboxes(app: &mut App) -> usize {
    app.world_mut().query::<&Hitbox>().iter(app.world()).count()
}

/// A two-window (two Active spans) move authored as data — a light poke into a
/// heavier follow-up, the shape of the player-robot's "Theorem Chain".
fn two_hit_combo() -> MoveSpec {
    let doc = ambition_entity_catalog::EntityCatalogDoc::parse(
        r#"(
            schema_version: 1,
            entities: [(
                id: "combo",
                contracts: (moveset: Some((
                    verbs: {"special": "chain"},
                    moves: [(
                        id: "chain",
                        clip: (clip: "slash", fallbacks: ["idle"]),
                        duration_s: 0.72,
                        windows: [
                            (start_s: 0.0, end_s: 0.14, tag: Startup, volumes: []),
                            (start_s: 0.14, end_s: 0.22, tag: Active, volumes: [
                                (shape: Rect(offset: (28.0, 0.0), half_extents: (18.0, 14.0)),
                                 damage: 2, knockback: 90.0),
                            ]),
                            (start_s: 0.22, end_s: 0.36, tag: Recovery, volumes: []),
                            (start_s: 0.36, end_s: 0.46, tag: Active, volumes: [
                                (shape: Rect(offset: (30.0, 0.0), half_extents: (20.0, 16.0)),
                                 damage: 3, knockback: 160.0),
                            ]),
                            (start_s: 0.46, end_s: 0.72, tag: Recovery, volumes: []),
                        ],
                    )],
                ))),
            )],
        )"#,
    )
    .unwrap();
    assert!(
        doc.validate().is_empty(),
        "the two-hit combo is well-formed"
    );
    doc.entity("combo")
        .unwrap()
        .contracts
        .moveset
        .as_ref()
        .unwrap()
        .move_for_verb("special")
        .unwrap()
        .clone()
}

/// A held "beam": a 0.30s window that SUSTAINS an `Effect` every active frame.
fn beam_move() -> MoveSpec {
    let doc = ambition_entity_catalog::EntityCatalogDoc::parse(
        r#"(
            schema_version: 1,
            entities: [(
                id: "caster",
                contracts: (moveset: Some((
                    verbs: {"special": "beam"},
                    moves: [(
                        id: "beam",
                        clip: (clip: "special", fallbacks: ["idle"]),
                        duration_s: 0.40,
                        windows: [
                            (start_s: 0.0, end_s: 0.30, tag: Active, volumes: [],
                             sustain_effect: Some((key: "beam_tick"))),
                            (start_s: 0.30, end_s: 0.40, tag: Recovery, volumes: []),
                        ],
                    )],
                ))),
            )],
        )"#,
    )
    .unwrap();
    assert!(doc.validate().is_empty());
    doc.entity("caster")
        .unwrap()
        .contracts
        .moveset
        .as_ref()
        .unwrap()
        .move_for_verb("special")
        .unwrap()
        .clone()
}

/// The HELD-special primitive (fable review §A1, the shape the boss fold needs):
/// a window carrying a `sustain_effect` emits its `Effect` EVERY frame it is
/// active (not one-shot), and STOPS the frame the window ends — so a consuming
/// technique gets the continuous "active this tick" signal the boss's
/// apple_rain-style specials run on. Pins the per-frame sustain.
#[test]
fn a_sustained_effect_window_emits_its_effect_every_active_frame() {
    let (mut app, _victim) = app_with_victim();
    let _caster = spawn_attacker(
        &mut app,
        ae::Vec2::new(400.0, 100.0), // far from the victim — no hits, just the sustain
        ae::Vec2::new(15.0, 24.0),
        beam_move(),
    );
    // Run PAST the sustain window (0.30s) but within the move (0.40s).
    run_seconds(&mut app, 0.36);
    let cap = app.world().resource::<Captured>();
    let beam_ticks = cap
        .events
        .iter()
        .filter(|e| matches!(&e.kind, MoveEventKind::Effect(effect) if effect.key == "beam_tick"))
        .count();
    // ~0.30s / 0.016 ≈ 18 active frames; robustly many, and it stopped (the
    // move is 0.40s but the sustain window ended at 0.30s → not every frame).
    assert!(
        (15..=19).contains(&beam_ticks),
        "the sustain fired once per active frame (~18), got {beam_ticks}"
    );
}

/// Pins that the moveset runtime expresses combos, not just single swings.
#[test]
fn a_two_window_move_lands_two_distinct_hits() {
    let (mut app, _victim) = app_with_victim();
    let _attacker = spawn_attacker(
        &mut app,
        ae::Vec2::new(104.0, 100.0),
        ae::Vec2::new(15.0, 24.0),
        two_hit_combo(),
    );
    // Run the whole move. Two Active windows → two hits.
    run_seconds(&mut app, 0.75);
    let cap = app.world().resource::<Captured>();
    assert_eq!(
        cap.hits.len(),
        2,
        "the two-window combo lands exactly two distinct hits"
    );
    assert_eq!(cap.hits[0].damage, 2, "first window's authored damage");
    assert_eq!(cap.hits[1].damage, 3, "second window's authored damage");
}

/// This is the insert the moveset runtime was missing; without it the whole system was dead in
/// the shipping game.
#[test]
fn a_control_verb_edge_triggers_the_moveset_move_and_lands_it() {
    // Self-contained app: the full production chain registered ONCE
    // (trigger → advance → damage → capture) + a victim in reach.
    let mut app = App::new();
    app.insert_resource(ambition_characters::actor::character_catalog::CharacterCatalog::empty());
    app.init_resource::<crate::authored_volumes::AuthoredAttackVolumeResolver>();
    app.add_message::<HitEvent>();
    app.add_message::<crate::hitbox::LandedBodyHit>();
    app.add_message::<crate::hitbox::ParriedBodyHit>();
    app.add_message::<crate::guard::DeflectedBodyHit>();
    app.add_message::<ambition_sfx::OwnedSfxMessage>();
    app.add_message::<VfxInRoom>();
    app.add_message::<DebrisBurstMessage>();
    app.add_message::<MoveEventMessage>();
    app.add_message::<ambition_vfx::vfx::VfxInRoom>();
    app.init_resource::<Captured>();
    app.init_resource::<WorldTime>();
    app.world_mut().resource_mut::<WorldTime>().set_sim_dt(0.016);
    app.world_mut().resource_mut::<WorldTime>().set_wall_dt(0.016);
    app.add_systems(
        Update,
        (
            resolve_attack_gestures,
            buffer_combat_action_presses,
            trigger_moveset_moves,
            advance_move_playback,
            apply_hitbox_damage,
            capture,
        )
            .chain(),
    );
    app.world_mut().spawn((
        ambition_platformer2d_shared_tangle::markers::PlayerEntity,
        ActorFaction::Player,
        ambition_platformer2d_core::BodyKinematics {
            pos: ae::Vec2::new(128.0, 100.0),
            canonical_size: ae::Vec2::new(28.0, 46.0),
            facing: -1.0,
            ..Default::default()
        },
        ae::CenteredAabb::from_center_size(ae::Vec2::new(128.0, 100.0), ae::Vec2::new(28.0, 46.0)),
        ambition_platformer2d_core::BodyMotionFacts::default(),
        ambition_platformer2d_core::BodyShieldState::default(),
        ambition_characters::actor::BodyCombat::default(),
    ));
    // A body that OWNS a repertoire and is pressing `special` this frame — but
    // is NOT hand-given a MovePlayback. The trigger must start the move.
    let mut frame = ambition_characters::actor::control::ActorControlFrame::neutral();
    frame.set_special_pressed(true);
    app.world_mut().spawn((
        ae::CenteredAabb::new(ae::Vec2::new(100.0, 100.0), ae::Vec2::new(15.0, 24.0)),
        ae::BodyKinematics { material: Default::default(),
            pos: ae::Vec2::new(100.0, 100.0),
            vel: ae::Vec2::ZERO,
            canonical_size: ae::Vec2::new(15.0, 24.0),
            facing: 1.0,
        },
        ActorFaction::Enemy,
        ActorMoveset(swat_moveset()),
        ActorControl(frame),
    ));

    run_seconds(&mut app, 0.5);
    let cap = app.world().resource::<Captured>();
    assert_eq!(
        cap.hits.len(),
        1,
        "the special verb edge triggered the move and it landed its hit"
    );
    assert_eq!(cap.events.len(), 1, "the move's timed Sfx event fired once");
}

/// Side input can arrive before the body turns.
#[test]
fn a_side_special_turns_and_plays_in_either_direction() {
    let mut app = App::new();
    app.add_message::<MoveEventMessage>();
    app.add_message::<ambition_vfx::vfx::VfxInRoom>();
    app.init_resource::<WorldTime>();
    app.world_mut().resource_mut::<WorldTime>().set_sim_dt(0.016);
    app.world_mut().resource_mut::<WorldTime>().set_wall_dt(0.016);
    app.add_systems(
        Update,
        (
            resolve_attack_gestures,
            // ⛔ THE REAL CHAIN, and the middle link is not optional. Input
            // leniency sits BETWEEN interpretation and the action authority in
            // production, and it is where a special press acquires its meaning —
            // a fixture that skips it is asking the trigger to read a raw frame
            // no shipped body ever hands it.
            buffer_combat_action_presses,
            trigger_moveset_moves,
        )
            .chain(),
    );

    app.insert_resource(crate::rules::ResolvedCombatTuning {
        special_turn: true,
        ..Default::default()
    });
    let moveset = MovesetContract {
        verbs: std::collections::BTreeMap::from([
            (SPECIAL_VERB.to_string(), "neutral_special".to_string()),
            ("special_forward".to_string(), "forward_special".to_string()),
        ]),
        moves: vec![gesture_test_move("neutral_special"), gesture_test_move("forward_special")],
    };
    for (axis, expected, facing) in [
        (ae::LocalAxes::X, "forward_special", 1.0),
        (-ae::LocalAxes::X, "forward_special", -1.0),
        (ae::LocalAxes::ZERO, "neutral_special", 1.0),
    ] {
        let mut frame = ambition_characters::actor::control::ActorControlFrame::neutral();
        frame.set_special_pressed(true);
        frame.attack_axis = axis;
        let body = app.world_mut().spawn((
            ae::BodyKinematics { facing: 1.0, ..Default::default() },
            ActorFaction::Enemy,
            ActorMoveset(moveset.clone()),
            ActorControl(frame),
        )).id();
        app.update();
        assert_eq!(app.world().get::<MovePlayback>(body).unwrap().spec.id, expected);
        assert_eq!(app.world().get::<ae::BodyKinematics>(body).unwrap().facing, facing);
        app.world_mut().despawn(body);
    }
}

fn gesture_test_move(id: &str) -> MoveSpec {
    MoveSpec {
        display_name: None,
        id: id.to_string(),
        clip: ClipBinding {
            clip: id.to_string(),
            fallbacks: vec![],
        },
        duration_s: 0.3,
        windows: vec![],
        events: vec![],
        gates: Default::default(),
        start_impulse: None,
        charge_mult: 1.0,
        move_charge: None,
        charge_gesture: ambition_entity_catalog::ChargeGesture::Smash,
        repeat: None,
        landing_lag_s: None,
        autocancel_after_s: None,
        sprite_spin_hz: None,
        equips: None,
        shot_damage: None, beats: None,
        flow: None,
        source_motion: None,
    }
}

fn trigger_gesture_move(include_smash: bool, strong: bool) -> String {
    let mut app = App::new();
    // `buffer_combat_action_presses` decays its windows on the owner's own
    // clock, so the chain needs one.
    app.init_resource::<WorldTime>();
    app.add_systems(
        Update,
        (
            resolve_attack_gestures,
            // ⛔ THE REAL CHAIN, and the middle link is not optional. Input
            // leniency sits BETWEEN interpretation and the action authority in
            // production, and it is where a special press acquires its meaning —
            // a fixture that skips it is asking the trigger to read a raw frame
            // no shipped body ever hands it.
            buffer_combat_action_presses,
            trigger_moveset_moves,
        )
            .chain(),
    );
    let mut verbs = std::collections::BTreeMap::from([(
        "attack_forward".to_string(),
        "forward_tilt".to_string(),
    )]);
    let mut moves = vec![gesture_test_move("forward_tilt")];
    if include_smash {
        verbs.insert("smash_forward".to_string(), "forward_smash".to_string());
        moves.push(gesture_test_move("forward_smash"));
    }

    let mut frame = ambition_characters::actor::control::ActorControlFrame::neutral();
    frame.set_melee_pressed(true);
    // Above the directional deadzone but below the flick threshold, so this is
    // a tilt unless the explicit device-independent strong hint is present.
    frame.attack_axis = ae::LocalAxes::new(0.6, 0.0);
    frame.melee_strength_hint = if strong {
        ambition_platformer2d_core::AttackStrengthHint::Smash
    } else {
        ambition_platformer2d_core::AttackStrengthHint::Auto
    };
    let body = app
        .world_mut()
        .spawn((
            ae::BodyKinematics {
                facing: 1.0,
                ..Default::default()
            },
            ActorMoveset(MovesetContract { verbs, moves }),
            ActorControl(frame),
        ))
        .id();
    app.update();
    app.world()
        .get::<MovePlayback>(body)
        .expect("the semantic attack edge starts a move")
        .spec
        .id
        .clone()
}

#[test]
fn attack_gesture_selects_tilt_or_smash_from_the_same_direction() {
    assert_eq!(trigger_gesture_move(true, false), "forward_tilt");
    assert_eq!(trigger_gesture_move(true, true), "forward_smash");
}

#[test]
fn strong_attack_falls_back_to_the_ordinary_directional_move() {
    assert_eq!(
        trigger_gesture_move(false, true),
        "forward_tilt",
        "existing movesets need not author a smash vocabulary"
    );
}

/// A move authoring `start_impulse` lunges the body toward its facing at
/// trigger — the self-motion the flat directional swings applied at
/// `start_attack`, now move DATA the player-melee fold rides.
#[test]
fn a_move_start_impulse_lunges_the_body_toward_facing() {
    let (vel, played_toward) = lunge_facing_left(false);
    // facing = -1 → forward is -x; default gravity → no rotation.
    assert!(
        (vel.x + 150.0).abs() < 1.0,
        "the move lunged the body toward its facing, vel={vel:?}"
    );
    assert!(
        vel.y.abs() < 1.0,
        "a horizontal lunge adds no vertical velocity, vel={vel:?}"
    );
    assert_eq!(played_toward, -1.0);
}

/// A body with no left/right variant plays its move toward `+x` whichever way
/// it faces: the lunge and the playback that places its volumes both follow the
/// drawn side, or the swing would land where the art is not.
#[test]
fn an_unmirrored_body_plays_its_move_the_way_it_is_drawn() {
    let (vel, played_toward) = lunge_facing_left(true);
    assert!((vel.x - 150.0).abs() < 1.0, "it lunged toward +x, vel={vel:?}");
    assert_eq!(played_toward, 1.0, "its volumes are placed toward +x");
}

/// The start lunge is authored in canonical body units and lands in the body's
/// own: a half-size body lunges half as fast, a double-size one twice.
#[test]
fn a_start_impulse_is_in_the_bodys_own_units() {
    for scale in [0.5_f32, 1.0, 2.0] {
        let (vel, _) = lunge_facing_left_at(false, scale);
        assert!((vel.x + 150.0 * scale).abs() < 1e-3, "scale {scale}: vel={vel:?}");
        assert!(vel.y.abs() < 1e-3, "scale {scale}: vel={vel:?}");
    }
}

/// Trigger a 150 px/s-lunge move on a body facing left, and return the
/// velocity it took and the facing its playback was started with.
fn lunge_facing_left(unmirrored: bool) -> (ae::Vec2, f32) {
    lunge_facing_left_at(unmirrored, 1.0)
}

fn lunge_facing_left_at(unmirrored: bool, scale: f32) -> (ae::Vec2, f32) {
    let mut app = App::new();
    app.add_message::<MoveEventMessage>();
    app.add_message::<ambition_vfx::vfx::VfxInRoom>();
    app.init_resource::<WorldTime>();
    app.world_mut().resource_mut::<WorldTime>().set_sim_dt(0.016);
    app.world_mut().resource_mut::<WorldTime>().set_wall_dt(0.016);
    app.add_systems(
        Update,
        (
            resolve_attack_gestures,
            // ⛔ THE REAL CHAIN, and the middle link is not optional. Input
            // leniency sits BETWEEN interpretation and the action authority in
            // production, and it is where a special press acquires its meaning —
            // a fixture that skips it is asking the trigger to read a raw frame
            // no shipped body ever hands it.
            buffer_combat_action_presses,
            trigger_moveset_moves,
        )
            .chain(),
    );
    let mv = MoveSpec {
        display_name: None,
        id: ATTACK_VERB.into(),
        clip: ClipBinding {
            clip: "x".into(),
            fallbacks: vec![],
        },
        duration_s: 0.3,
        windows: vec![],
        events: vec![],
        gates: Default::default(),
        start_impulse: Some((150.0, 0.0)),
        charge_mult: 1.0,
        move_charge: None,
        charge_gesture: ambition_entity_catalog::ChargeGesture::Smash,
        repeat: None,
        landing_lag_s: None,
        autocancel_after_s: None,
        sprite_spin_hz: None,
        equips: None,
        shot_damage: None, beats: None,
        flow: None,
        source_motion: None,
    };
    let mut verbs = std::collections::BTreeMap::new();
    verbs.insert(ATTACK_VERB.to_string(), ATTACK_VERB.to_string());
    let mut frame = ambition_characters::actor::control::ActorControlFrame::neutral();
    frame.set_melee_pressed(true);
    let body = app
        .world_mut()
        .spawn((
            ae::BodyKinematics {
                material: ae::frame::BodyMaterial::new(scale, bevy::math::Mat2::IDENTITY).unwrap(),
                pos: ae::Vec2::ZERO,
                vel: ae::Vec2::ZERO,
                canonical_size: ae::Vec2::new(28.0, 46.0),
                facing: -1.0,
            },
            ActorFaction::Enemy,
            ActorMoveset(MovesetContract {
                verbs,
                moves: vec![mv],
            }),
            ActorControl(frame),
        ))
        .id();
    if unmirrored {
        app.world_mut().entity_mut(body).insert(ae::Unmirrored);
    }
    app.update();
    let vel = app.world().get::<ae::BodyKinematics>(body).unwrap().vel;
    let playback = app
        .world()
        .get::<MovePlayback>(body)
        .expect("the move started");
    (vel, playback.facing)
}

/// Phase-0 keystone: the EFFECT dispatch — the moveset runtime only NAMES
/// events; `dispatch_move_events` resolves an `Sfx{cue}` to a positioned
/// `SfxMessage` and BRIDGES an `Effect{key}` to the SAME
/// `ActorActionMessage::Special{Special(key)}` the brain special path emits, so
/// a data-driven move fires a content technique with zero new plumbing (the
/// exact seam the boss `Special(key)` profiles reuse).
#[test]
fn move_event_dispatch_bridges_sfx_to_sound_and_effect_to_special() {
    use ambition_characters::brain::ActorActionMessage;
    let mut app = App::new();
    app.add_message::<MoveEventMessage>();
    app.add_message::<ambition_vfx::vfx::VfxInRoom>();
    app.add_message::<ambition_sfx::OwnedSfxMessage>();
    app.add_message::<ActorActionMessage>();
    // The dispatcher asks for PAIRED effects now, so the channel it writes has to exist or the
    // system fails parameter validation.
    app.add_message::<ambition_vfx::FxRequest>();
    app.add_message::<ambition_vfx::vfx::VfxInRoom>();
    app.add_systems(Update, dispatch_move_events);
    let owner = app
        .world_mut()
        .spawn(ae::BodyKinematics { material: Default::default(),
            pos: ae::Vec2::new(42.0, 7.0),
            vel: ae::Vec2::ZERO,
            canonical_size: ae::Vec2::new(16.0, 24.0),
            facing: 1.0,
        })
        .id();
    app.world_mut()
        .resource_mut::<Messages<MoveEventMessage>>()
        .write(MoveEventMessage { action_interval: None, ranged: None,
            // A fixture plays one authored use. Instance 0 is the first.
            move_instance: 0,
            world_offset: ae::Vec2::ZERO,
            owner,
            move_id: "sig".into(),
            presentation_source: ambition_sfx::PresentationSourceId::new("sanic.moves"),
            kind: MoveEventKind::Sfx {
                cue: "pca.signature".into(),
            },
            world_pose: ambition_vfx::FxPose::UPRIGHT,
        });
    app.world_mut()
        .resource_mut::<Messages<MoveEventMessage>>()
        .write(MoveEventMessage { action_interval: None, ranged: None,
            // A fixture plays one authored use. Instance 0 is the first.
            move_instance: 0,
            world_offset: ae::Vec2::ZERO,
            owner,
            move_id: "sig".into(),
            presentation_source: ambition_sfx::PresentationSourceId::unscoped(),
            kind: MoveEventKind::Effect(EffectRef {
                key: "pca_glider".into(),
                // A1: authored params must SURVIVE the bridge so the keyed
                // technique can hydrate them.
                params: ambition_entity_catalog::ParamValue::parse("(rise: 320.0)")
                    .expect("param RON parses"),
            }),
            world_pose: ambition_vfx::FxPose::UPRIGHT,
        });
    app.update();

    let sfx: Vec<ambition_sfx::OwnedSfxMessage> = app
        .world_mut()
        .resource_mut::<Messages<ambition_sfx::OwnedSfxMessage>>()
        .drain()
        .collect();
    assert_eq!(sfx.len(), 1, "the Sfx event played one sound");
    assert_eq!(sfx[0].source.as_str(), "sanic.moves");
    assert!(
        matches!(sfx[0].request, SfxMessage::Play { emitter, .. } if emitter.position() == Some(ae::Vec2::new(42.0, 7.0))),
        "played at the owner's position"
    );
    let acts: Vec<ActorActionMessage> = app
        .world_mut()
        .resource_mut::<Messages<ActorActionMessage>>()
        .drain()
        .collect();
    assert_eq!(
        acts.len(),
        1,
        "the Effect event bridged to one Special action"
    );
    assert_eq!(acts[0].actor, owner);
    let ActionRequest::Special { spec, params } = &acts[0].request else {
        panic!("the Effect event bridged to a Special action");
    };
    assert!(matches!(spec, SpecialActionSpec::Special(k) if k == "pca_glider"));
    // The authored params rode through the bridge and hydrate on the far
    // side (the first real consumer — a G3 limb technique / demo move —
    // reads them exactly this way).
    #[derive(serde::Deserialize)]
    struct GliderParams {
        rise: f32,
    }
    let hydrated: GliderParams = params.hydrate().expect("params hydrate");
    assert_eq!(
        hydrated.rise, 320.0,
        "authored params survived the dispatch"
    );
}

/// A move started with an UPWARD aim fires upward, not sideways.
///
///  the aimed case was the broken one, and the fallback hid it.
/// `ActorControl.fire` is an EDGE cleared every tick, and a ranged move has
/// startup — so by the time its authored fire frame arrives the request that
/// triggered it is gone, and the handler fell through to the body's horizontal
/// FACING. That repairs left-versus-right and flattens every aim that
/// was up, down or diagonal.
///
///  the sibling test above cannot see this: it supplies a live `fire` on
/// the event frame, which is the tier that always worked. The distinguishing
/// input is a playback whose aim was captured at START with NO live edge now —
/// so that is what this drives.
#[test]
fn a_move_started_aiming_up_fires_up_after_its_request_is_cleared() {
    use ambition_characters::brain::action_set::{ActionSet, RangedActionSpec};
    use ambition_characters::brain::ActorActionMessage;
    use ambition_characters::control::ActorControl;
    let mut app = App::new();
    app.add_message::<MoveEventMessage>();
    app.add_message::<ambition_vfx::vfx::VfxInRoom>();
    app.add_message::<ambition_sfx::OwnedSfxMessage>();
    app.add_message::<ActorActionMessage>();
    // The dispatcher asks for PAIRED effects now, so the channel it writes has to exist or the
    // system fails parameter validation.
    app.add_message::<ambition_vfx::FxRequest>();
    app.add_message::<ambition_vfx::vfx::VfxInRoom>();
    app.add_systems(Update, dispatch_move_events);

    let up = ae::Vec2::new(0.0, -1.0);
    let owner = app
        .world_mut()
        .spawn((
            ae::BodyKinematics { material: Default::default(),
                pos: ae::Vec2::new(100.0, 50.0),
                vel: ae::Vec2::ZERO,
                canonical_size: ae::Vec2::new(16.0, 24.0),
                facing: 1.0,
            },
            ActionSet {
                ranged: Some(RangedActionSpec::bolt(240.0, 3)),
                ..Default::default()
            },
            // No live fire edge — it was cleared during the move's startup, which
            // is the whole point.
            ActorControl::default(),
            // Any authored move will do — the aim is what is under test, and
            // `swat()` is the fixture the rest of this file already builds.
            MovePlayback::new(swat(), 1.0)
                .with_aim(Some(ambition_characters::actor::control::ActorFireRequest::world_space(up))),
        ))
        .id();
    app.world_mut()
        .resource_mut::<Messages<MoveEventMessage>>()
        .write(MoveEventMessage { action_interval: None, ranged: Some(RangedUse {
            // The emitter stamps the aim the use STARTED with on its event.
            started_aim: Some(ambition_characters::actor::control::ActorFireRequest::world_space(up)),
            ..RangedActionSpec::bolt(240.0, 3).into()
        }),
            // A fixture plays one authored use. Instance 0 is the first.
            move_instance: 0,
            world_offset: ae::Vec2::ZERO,
            owner,
            move_id: "fire".into(),
            presentation_source: ambition_sfx::PresentationSourceId::unscoped(),
            kind: MoveEventKind::Ranged,
            world_pose: ambition_vfx::FxPose::UPRIGHT,
        });
    app.update();

    let acts: Vec<ActorActionMessage> = app
        .world_mut()
        .resource_mut::<Messages<ActorActionMessage>>()
        .drain()
        .collect();
    assert_eq!(acts.len(), 1, "the Ranged event bridged to one action");
    match &acts[0].request {
        ActionRequest::Ranged { fire, .. } => {
            let (dir, dir_policy) = (fire.dir, fire.dir_policy);
            assert_eq!(
                dir, up,
                "the move was started aiming UP and fired {dir:?} — the startup \
                 cleared the request and the shot fell back to facing"
            );
            assert!(
                matches!(dir_policy, ae::GameplayFramePolicy::WorldSpace),
                "the aim's FRAME travels with it: a world-space up is not a \
                 body-local up under non-default gravity"
            );
        }
        other => panic!("expected a Ranged action, got {other:?}"),
    }
}

/// ⛔⛔ THE SHOT NAMES THE USE OF THE MOVE THAT FIRED IT. THE VALUE COMES FROM
/// THE EVENT. IT DOES NOT COME FROM THE PLAYBACK OF THE OWNER.
///
/// A12: a damage result with no move instance goes to the move that the
/// attacker plays at the time of the hit. A shot can land after its move stops.
/// Move A fires and stops. Move B then gets the `connected_hit`.
///
/// ⭐ MEASURED 2026-09-10. The fighter `officer` has a shot move and a
/// conditional cancel. The defect is possible in the shipped content.
///
/// ⚠ THIS FIXTURE MAKES THE TWO SOURCES DIFFERENT ON PURPOSE. The live playback
/// of the owner is instance 7. The event gives instance 3. A correct dispatcher
/// carries 3. A dispatcher that reads the playback again carries 7.
///
/// ⇒ This is the full defence. Other code in this tree reads a stamped fact
/// from the owner at read time. That code is correct for its own subject. A
/// copy of that code here causes the defect again. This test then fails.
#[test]
fn a_moves_shot_carries_the_instance_from_the_event_not_the_live_playback() {
    use ambition_characters::brain::action_set::{ActionSet, RangedActionSpec};

    let mut app = App::new();
    app.add_message::<MoveEventMessage>();
    app.add_message::<ambition_vfx::vfx::VfxInRoom>();
    app.add_message::<ambition_sfx::OwnedSfxMessage>();
    app.add_message::<ActorActionMessage>();
    app.add_message::<ambition_vfx::FxRequest>();
    app.add_message::<ambition_vfx::vfx::VfxInRoom>();
    app.add_systems(Update, dispatch_move_events);

    let mut playback = MovePlayback::new(swat(), 1.0);
    // The instance of the next move. A second read finds this value.
    playback.instance = 7;
    let owner = app
        .world_mut()
        .spawn((
            ae::BodyKinematics { material: Default::default(),
                pos: ae::Vec2::new(100.0, 50.0),
                vel: ae::Vec2::ZERO,
                canonical_size: ae::Vec2::new(16.0, 24.0),
                facing: 1.0,
            },
            ActionSet {
                ranged: Some(RangedActionSpec::bolt(240.0, 3)),
                ..Default::default()
            },
            ActorControl::default(),
            playback,
        ))
        .id();
    app.world_mut()
        .resource_mut::<Messages<MoveEventMessage>>()
        .write(MoveEventMessage { action_interval: None, ranged: Some(RangedUse {
            mirrored: true,
            ..RangedActionSpec::bolt(240.0, 3).into()
        }),
            // The use that fires the shot. It is not 7 on purpose.
            move_instance: 3,
            world_offset: ae::Vec2::ZERO,
            owner,
            move_id: "fire".into(),
            presentation_source: ambition_sfx::PresentationSourceId::unscoped(),
            kind: MoveEventKind::Ranged,
            world_pose: ambition_vfx::FxPose::UPRIGHT,
        });
    app.update();

    let acts: Vec<ActorActionMessage> = app
        .world_mut()
        .resource_mut::<Messages<ActorActionMessage>>()
        .drain()
        .collect();
    assert_eq!(acts.len(), 1, "the Ranged event bridged to one action");
    match &acts[0].request {
        ActionRequest::Ranged { commitment, .. } => assert_eq!(
            *commitment,
            RangedCommitment::CommittedMove { instance: 3, mirrored: true },
            "the shot must name the move use the EVENT carried (3). Instance 7 \
             is the owner's live playback, so a 7 here means the dispatcher \
             re-read the playback instead of carrying the value — which is the \
             defect this field exists to close, moved one link later."
        ),
        other => panic!("expected a Ranged action, got {other:?}"),
    }
}

/// Ranged subsumption (option A): a `MoveEventKind::Ranged` fire event BRIDGES to
/// the SAME `ActorActionMessage::Ranged` the flat `frame.fire` resolver emits —
/// carrying the owner's authored `ActionSet.ranged` spec and SAMPLING its LIVE
/// aim at the event frame — so the shared projectile-request consumer fires the
/// shot unchanged and a moveset shot still tracks a strafing target.
#[test]
fn move_event_dispatch_bridges_ranged_to_a_live_aimed_shot() {
    use ambition_characters::actor::control::ActorFireRequest;
    use ambition_characters::brain::action_set::{ActionSet, RangedActionSpec, RangedStyle};
    use ambition_characters::brain::ActorActionMessage;
    use ambition_characters::control::ActorControl;
    let mut app = App::new();
    app.add_message::<MoveEventMessage>();
    app.add_message::<ambition_vfx::vfx::VfxInRoom>();
    app.add_message::<ambition_sfx::OwnedSfxMessage>();
    app.add_message::<ActorActionMessage>();
    // The dispatcher asks for PAIRED effects now, so the channel it writes has to exist or the
    // system fails parameter validation.
    app.add_message::<ambition_vfx::FxRequest>();
    app.add_message::<ambition_vfx::vfx::VfxInRoom>();
    app.add_systems(Update, dispatch_move_events);

    let mut control = ActorControl::default();
    // Live aim this frame: a world-space up-right shot toward a strafing target.
    control.0.fire = Some(ActorFireRequest::world_space(
        ae::Vec2::new(0.6, -0.8),
    ));
    let owner = app
        .world_mut()
        .spawn((
            ae::BodyKinematics { material: Default::default(),
                pos: ae::Vec2::new(100.0, 50.0),
                vel: ae::Vec2::ZERO,
                canonical_size: ae::Vec2::new(16.0, 24.0),
                facing: 1.0,
            },
            ActionSet {
                ranged: Some(RangedActionSpec::bolt(240.0, 3)),
                ..Default::default()
            },
            control,
        ))
        .id();
    app.world_mut()
        .resource_mut::<Messages<MoveEventMessage>>()
        .write(MoveEventMessage { action_interval: None, ranged: Some(RangedActionSpec::bolt(240.0, 3).into()),
            // A fixture plays one authored use. Instance 0 is the first.
            move_instance: 0,
            world_offset: ae::Vec2::ZERO,
            owner,
            move_id: "fire".into(),
            presentation_source: ambition_sfx::PresentationSourceId::unscoped(),
            kind: MoveEventKind::Ranged,
            world_pose: ambition_vfx::FxPose::UPRIGHT,
        });
    app.update();

    let acts: Vec<ActorActionMessage> = app
        .world_mut()
        .resource_mut::<Messages<ActorActionMessage>>()
        .drain()
        .collect();
    assert_eq!(
        acts.len(),
        1,
        "the Ranged event bridged to one Ranged action"
    );
    match &acts[0].request {
        ActionRequest::Ranged {
            spec, origin, fire, ..
        } => {
            let dir = &fire.dir;
            assert!(matches!(
                spec,
                RangedActionSpec {
                    style: RangedStyle::Bolt,
                    damage: 3,
                    ..
                }
            ));
            assert_eq!(*origin, ae::Vec2::new(100.0, 50.0), "origin = owner pos");
            assert_eq!(*dir, ae::Vec2::new(0.6, -0.8), "dir SAMPLED from live aim");
        }
        other => panic!("expected ActionRequest::Ranged, got {other:?}"),
    }
}

/// A body with no live aim fires the way it is FACING, not world-right.
///
/// `frame.fire` is an edge — `clear_edges()` nulls it every tick — and a ranged move has startup,
/// so by the time its fire frame arrives the intent that started it is usually gone. Reported from
/// play as "Maryo's fireball only shoots to her right, not the way she is facing".
#[test]
fn a_ranged_move_without_live_aim_fires_along_the_bodys_facing() {
    use ambition_characters::brain::action_set::{ActionSet, RangedActionSpec};
    use ambition_characters::brain::ActorActionMessage;
    use ambition_characters::control::ActorControl;
    for facing in [-1.0f32, 1.0] {
        let mut app = App::new();
        app.add_message::<MoveEventMessage>();
        app.add_message::<ambition_vfx::vfx::VfxInRoom>();
        app.add_message::<ambition_sfx::OwnedSfxMessage>();
        app.add_message::<ActorActionMessage>();
        // The dispatcher asks for PAIRED effects now, so the channel it writes has to exist or
        // the system fails parameter validation.
        app.add_message::<ambition_vfx::FxRequest>();
    app.add_message::<ambition_vfx::vfx::VfxInRoom>();
        app.add_systems(Update, dispatch_move_events);

        // No `control.0.fire`: the intent was cleared before the fire frame.
        let owner = app
            .world_mut()
            .spawn((
                ae::BodyKinematics { material: Default::default(),
                    pos: ae::Vec2::new(100.0, 50.0),
                    vel: ae::Vec2::ZERO,
                    canonical_size: ae::Vec2::new(16.0, 24.0),
                    facing,
                },
                ActionSet {
                    ranged: Some(RangedActionSpec::bolt(240.0, 3)),
                    ..Default::default()
                },
                ActorControl::default(),
            ))
            .id();
        app.world_mut()
            .resource_mut::<Messages<MoveEventMessage>>()
            .write(MoveEventMessage { action_interval: None, ranged: Some(RangedActionSpec::bolt(240.0, 3).into()),
                // A fixture plays one authored use. Instance 0 is the first.
                move_instance: 0,
                world_offset: ae::Vec2::ZERO,
                owner,
                move_id: "fire".into(),
                presentation_source: ambition_sfx::PresentationSourceId::unscoped(),
                kind: MoveEventKind::Ranged,
                world_pose: ambition_vfx::FxPose::UPRIGHT,
            });
        app.update();

        let acts: Vec<ActorActionMessage> = app
            .world_mut()
            .resource_mut::<Messages<ActorActionMessage>>()
            .drain()
            .collect();
        match &acts[0].request {
            ActionRequest::Ranged { fire, .. } => assert_eq!(
                fire.dir.x.signum(),
                facing,
                "a body facing {facing} fired along {:?}",
                fire.dir
            ),
            other => panic!("expected ActionRequest::Ranged, got {other:?}"),
        }
    }
}

#[test]
fn a_fire_intent_triggers_the_ranged_move() {
    use ambition_characters::actor::control::ActorFireRequest;
    use ambition_characters::brain::action_set::RangedActionSpec;
    use ambition_characters::control::ActorControl;

    let contract = build_actor_moveset(None, None, Some(&RangedActionSpec::bolt(240.0, 3)), None)
        .expect("a ranged weapon → a moveset with a fire move");
    let fire = contract
        .move_for_verb(RANGED_VERB)
        .expect("the ranged verb maps to the fire move");
    assert_eq!(fire.id, RANGED_VERB);
    assert!(
        fire.windows.iter().all(|w| w.volumes.is_empty()),
        "a shot carries no melee hit volume — the projectile is the damage"
    );
    assert_eq!(
        fire.events
            .iter()
            .filter(|e| e.kind == MoveEventKind::Ranged)
            .count(),
        1,
        "exactly one fire event"
    );

    let mut app = App::new();
    // `buffer_combat_action_presses` decays its windows on the owner's own
    // clock, so the chain needs one.
    app.init_resource::<WorldTime>();
    app.add_systems(
        Update,
        (
            resolve_attack_gestures,
            // ⛔ THE REAL CHAIN, and the middle link is not optional. Input
            // leniency sits BETWEEN interpretation and the action authority in
            // production, and it is where a special press acquires its meaning —
            // a fixture that skips it is asking the trigger to read a raw frame
            // no shipped body ever hands it.
            buffer_combat_action_presses,
            trigger_moveset_moves,
        )
            .chain(),
    );
    let mut control = ActorControl::default();
    control.0.fire = Some(ActorFireRequest::world_space(
        ae::Vec2::new(1.0, 0.0),
    ));
    let body = app
        .world_mut()
        .spawn((
            ActorMoveset(contract),
            control,
            ae::BodyKinematics { material: Default::default(),
                pos: ae::Vec2::ZERO,
                vel: ae::Vec2::ZERO,
                canonical_size: ae::Vec2::new(16.0, 24.0),
                facing: 1.0,
            },
        ))
        .id();
    app.update();
    let pb = app
        .world()
        .get::<MovePlayback>(body)
        .expect("the fire intent started the ranged move");
    assert_eq!(pb.spec.id, RANGED_VERB);
}

/// ⭐⭐ THE WEAPON IS ASKED WHERE THE MOVE IS ACCEPTED, and the answer is the
/// move's, not the projectile's.
///
/// The recharge used to be enforced at the projectile spawner, a quarter of a
/// second and one whole windup after the fighter had committed: the move
/// started, the charge animation played, the muzzle flashed, and the shot was
/// dropped. Measured 2026-08-23 in the duel arena, that was the fate of 22 of
/// 28 authored ranged events.
///
/// ⛔ THE ARMS STRADDLE THE COMPARISON `RangedRefire::ready`, because a gate
/// that only ever sees a cold weapon cannot tell "refuses correctly" from
/// "never refuses". The third arm is the premise: with no fire intent nothing
/// starts and nothing is spent, so the second arm's `0.5` is attributable to
/// the accepted move rather than to the tick.
#[test]
fn a_recharging_weapon_refuses_the_firing_move_and_acceptance_spends_it() {
    use ambition_characters::actor::control::ActorFireRequest;
    use ambition_characters::brain::action_set::{ActionSet, RangedActionSpec};
    use ambition_characters::control::ActorControl;

    /// One arm: a firing body whose weapon has `cooldown` seconds left, ticked
    /// through the REAL chain. Returns (did the move start, weapon left).
    fn arm(cooldown: f32, fire_intent: bool) -> (bool, f32) {
        let contract =
            build_actor_moveset(None, None, Some(&RangedActionSpec::bolt(240.0, 3)), None)
                .expect("a ranged weapon → a moveset with a fire move");
        let mut app = App::new();
        app.init_resource::<WorldTime>();
        app.add_systems(
            Update,
            (
                resolve_attack_gestures,
                buffer_combat_action_presses,
                trigger_moveset_moves,
            )
                .chain(),
        );
        let mut control = ActorControl::default();
        if fire_intent {
            control.0.fire = Some(ActorFireRequest::world_space(
                ae::Vec2::new(1.0, 0.0),
            ));
        }
        let body = app
            .world_mut()
            .spawn((
                ActorMoveset(contract),
                control,
                // The WEAPON's own recharge, authored on the action — not the
                // move's duration and not a constant in the spawner.
                ActionSet {
                    ranged: Some(RangedActionSpec::bolt(240.0, 3).with_refire(0.5)),
                    ..Default::default()
                },
                crate::components::RangedRefire {
                    remaining: cooldown,
                    armed: cooldown,
                },
                ae::BodyKinematics { material: Default::default(),
                    pos: ae::Vec2::ZERO,
                    vel: ae::Vec2::ZERO,
                    canonical_size: ae::Vec2::new(16.0, 24.0),
                    facing: 1.0,
                },
            ))
            .id();
        app.update();
        (
            app.world().get::<MovePlayback>(body).is_some(),
            app.world()
                .get::<crate::components::RangedRefire>(body)
                .unwrap()
                .remaining,
        )
    }

    let (started, left) = arm(0.0, true);
    assert!(started, "a ready weapon starts the firing move");
    assert_eq!(
        left, 0.5,
        "accepting the move SPENDS the weapon, so the shot the timeline reaches \
         0.26s from now cannot be refused and no second firing move can slip in \
         during the windup"
    );

    let (started, left) = arm(0.3, true);
    assert!(
        !started,
        "a recharging weapon must refuse the MOVE — letting it start means \
         committing the fighter to a windup whose shot gets dropped downstream"
    );
    assert_eq!(
        left, 0.3,
        "a refused move spends nothing: the recharge already running is the \
         only clock, and a refusal must not extend it"
    );

    let (started, left) = arm(0.0, false);
    assert!(!started, "no fire intent, no move");
    assert_eq!(
        left, 0.0,
        "nothing was accepted, so nothing was spent — this is what makes the \
         0.5 above the ACCEPTED MOVE's doing rather than the tick's"
    );
}

/// A weapon with as many shots in flight as it authors refuses the firing
/// move where the move is accepted, the same as a recharging weapon.
///
/// The arms straddle the count: one shot under the limit fires, the limit
/// refuses. Two more arms show what is counted: the same number of shots owned
/// by another body, or owned by this body and not fired by its weapon (a
/// thrown item), leave the weapon free.
#[test]
fn a_weapon_at_its_live_shot_limit_refuses_the_firing_move() {
    use ambition_characters::actor::control::ActorFireRequest;
    use ambition_characters::brain::action_set::{ActionSet, RangedActionSpec};
    use ambition_characters::control::ActorControl;

    #[derive(Clone, Copy)]
    enum Shots {
        Weapon,
        SomebodyElses,
        NotTheWeapons,
    }

    /// Did the firing move start, with `count` shots of `kind` in flight and a
    /// limit of two?
    fn arm(count: usize, kind: Shots) -> bool {
        let spec = RangedActionSpec::bolt(240.0, 3).with_refire(0.0).with_max_live(2);
        let contract = build_actor_moveset(None, None, Some(&spec), None)
            .expect("a ranged weapon → a moveset with a fire move");
        let mut app = App::new();
        app.init_resource::<WorldTime>();
        app.add_systems(
            Update,
            (
                resolve_attack_gestures,
                buffer_combat_action_presses,
                trigger_moveset_moves,
            )
                .chain(),
        );
        let mut control = ActorControl::default();
        control.0.fire = Some(ActorFireRequest::world_space(ae::Vec2::new(1.0, 0.0)));
        let body = app
            .world_mut()
            .spawn((
                ActorMoveset(contract),
                control,
                ActionSet {
                    ranged: Some(spec),
                    ..Default::default()
                },
                crate::components::RangedRefire::default(),
                ae::BodyKinematics { material: Default::default(),
                    pos: ae::Vec2::ZERO,
                    vel: ae::Vec2::ZERO,
                    canonical_size: ae::Vec2::new(16.0, 24.0),
                    facing: 1.0,
                },
            ))
            .id();
        let other = app.world_mut().spawn_empty().id();
        for _ in 0..count {
            match kind {
                Shots::Weapon => {
                    app.world_mut().spawn((
                        ambition_projectiles::ProjectileOwner(body),
                        ambition_projectiles::WeaponShot,
                    ));
                }
                Shots::SomebodyElses => {
                    app.world_mut().spawn((
                        ambition_projectiles::ProjectileOwner(other),
                        ambition_projectiles::WeaponShot,
                    ));
                }
                Shots::NotTheWeapons => {
                    app.world_mut().spawn(ambition_projectiles::ProjectileOwner(body));
                }
            }
        }
        app.update();
        app.world().get::<MovePlayback>(body).is_some()
    }

    assert!(arm(1, Shots::Weapon), "one shot in flight, a limit of two: it fires");
    assert!(!arm(2, Shots::Weapon), "two shots in flight, a limit of two: it must not fire");
    assert!(
        arm(2, Shots::SomebodyElses),
        "another body's shots do not use up this weapon"
    );
    assert!(
        arm(2, Shots::NotTheWeapons),
        "this body's shots that its weapon did not fire do not use up the weapon"
    );
}

/// The observer sees a strike even when a special supplies its own animation.
#[test]
fn a_ranged_move_does_not_project_a_phantom_melee_swing() {
    use ambition_characters::brain::action_set::{MeleeActionSpec, RangedActionSpec, SwipeSpec};
    // Same body carries both a melee AND a ranged move (both verbs).
    let contract = build_actor_moveset(
        None,
        Some(&MeleeActionSpec::Swipe(SwipeSpec::STRIKER_DEFAULT)),
        Some(&RangedActionSpec::rock(300.0, 1)),
        None,
    )
    .expect("melee + ranged → a moveset");
    let fire = contract.move_for_verb(RANGED_VERB).unwrap().clone();
    let attack = contract.move_for_verb(ATTACK_VERB).unwrap().clone();
    let mut special = attack.clone();
    special.id = "special".to_string();

    let moveset = ActorMoveset(contract);
    let mut world = World::new();
    let actor = world.spawn(moveset).id();
    let mut query = world.query::<MeleeSwingQuery>();
    let mut read = |spec| {
        world.entity_mut(actor).insert(MovePlayback::new(spec, 1.0));
        let row = query.get(&world, actor).unwrap();
        (row.swing().is_some(), row.observed_swing().is_some())
    };
    use ambition_entity_catalog::smash_capture::{author_standing_grab, grab_shell, CaptureAttemptParams};
    let grab = author_standing_grab(
        grab_shell("grab", "grab", 0.1, 0.05, 0.2),
        CaptureAttemptParams {
            tether: true,
            offset: (48.0, 0.0),
            half_extents: (36.0, 10.0),
            hold_offset: (32.0, 0.0),
        },
    );
    assert_eq!(read(grab), (false, true), "a grab has a visible windup without a melee strike");
    assert_eq!(read(special), (false, true), "a special with a strike has a visible windup");
    assert_eq!(read(fire), (false, false), "a projectile cast gives no melee warning");
    assert_eq!(read(attack), (true, true));
}

/// Routing derives from the melee VERB family, not from requiring a base
/// `attack` entry. A directional-only fighter is a valid moveset and must still
/// route through the melee read-model.
#[test]
fn a_directional_only_smash_route_routes_melee() {
    let smash = gesture_test_move("forward_smash");
    let contract = MovesetContract {
        verbs: std::collections::BTreeMap::from([("smash_forward".to_string(), smash.id.clone())]),
        moves: vec![smash],
    };

    assert!(
        routes_melee(&ActorMoveset(contract)),
        "any attack/smash verb family routes through the melee read-model"
    );
}

/// A dedicated smash verb is still a melee read-model even though its move id
/// need not begin with `attack`. Gameplay no longer depends on this projection,
/// but animation/movement observers must still see the body as mid-swing.
#[test]
fn a_smash_verb_projects_the_melee_read_model() {
    let smash = gesture_test_move("forward_smash");
    let contract = MovesetContract {
        verbs: std::collections::BTreeMap::from([("smash_forward".to_string(), smash.id.clone())]),
        moves: vec![smash.clone()],
    };

    assert!(
        melee_swing_of(
            Some(&MovePlayback::new(smash, 1.0)),
            Some(&ActorMoveset(contract))
        )
        .is_some(),
        "a smash-bound move must present as a melee swing"
    );
}

// -----------------------------------------------------------------------
// CM4 — cancel tables: the timeline IS the cancel table.
// -----------------------------------------------------------------------

/// A minimal trigger-only harness: the ONE trigger seam + a body holding a
/// verb on its control frame while a move plays.
fn trigger_app() -> App {
    let mut app = App::new();
    // `buffer_combat_action_presses` decays its windows on the owner's own
    // clock, so the chain needs one.
    app.init_resource::<WorldTime>();
    app.add_systems(
        Update,
        (
            resolve_attack_gestures,
            // ⛔ THE REAL CHAIN, and the middle link is not optional. Input
            // leniency sits BETWEEN interpretation and the action authority in
            // production, and it is where a special press acquires its meaning —
            // a fixture that skips it is asking the trigger to read a raw frame
            // no shipped body ever hands it.
            buffer_combat_action_presses,
            trigger_moveset_moves,
        )
            .chain(),
    );
    app
}

fn pressing_attack() -> ActorControl {
    let mut frame = ambition_characters::actor::control::ActorControlFrame::default();
    frame.set_melee_pressed(true);
    ActorControl(frame)
}

fn spawn_mover(app: &mut App, playing: MoveSpec, control: ActorControl) -> Entity {
    app.world_mut()
        .spawn((
            ActorMoveset(swat_moveset()),
            control,
            ae::BodyKinematics { material: Default::default(),
                pos: ae::Vec2::new(100.0, 100.0),
                vel: ae::Vec2::ZERO,
                canonical_size: ae::Vec2::new(15.0, 24.0),
                facing: 1.0,
            },
            MovePlayback::new(playing, 1.0),
        ))
        .id()
}

/// ⛔⛔ THE INVARIANT B1 RESTS ON, ASSERTED RATHER THAN DOCUMENTED.
///
/// `MoveOccurrence`'s doc says *"never removed"*, and a doc comment is a claim.
/// A grep turned it into a fact once; **nothing re-runs that grep.**
///
/// ⛔ THE ASYMMETRY IS THE WHOLE REPAIR:
/// * `MovePlayback` IS removed when a move ends (`moveset/mod.rs:662`), and must
///   be — that is what makes a body idle.
/// * `MoveOccurrence` must NEVER be removed — that is what makes an idle gap
///   keep its count instead of restarting at zero.
///
/// ⇒ So the one-directional invariant is: **a body carrying `MovePlayback`
/// carries `MoveOccurrence`.** Only `start_move` inserts either, and it inserts
/// both, so a playback without a counter means something took the counter away.
///
/// ⚠ EVERY OTHER WITNESS SURVIVES THIS ROTTING. The idle-gap witness builds a
/// body from scratch and never tears one down, so a teardown path that removes
/// components in bulk — a despawn-and-rebuild, a `retain`, a reset that clears a
/// marker set — restores the aliasing defect with the whole suite green.
fn every_playing_body_kept_its_occurrence(world: &mut World) {
    // ⛔⛔ THE FLOOR COUNTS THE POPULATION THE INVARIANT IS ABOUT, which is
    // bodies carrying `MovePlayback` — not bodies, and not entities. With no
    // body mid-move the orphan query is empty and this guard passes while
    // examining nothing.
    //
    // ⚠ MEASURED THE HARD WAY 2026-09-10, in A4's double-tick instrument: its
    // anti-vacuity floor counted mutable BORROWS while the finding was about
    // MOVEMENT, and passed comfortably over 479 borrows and 10 movements. **A
    // floor can guard the wrong quantity and pass loudly.** The test is to state
    // the finding in one sentence and check the floor's quantity appears in it:
    // *"a body carrying a PLAYBACK kept its counter"* — so the floor counts
    // playbacks.
    let mut playing = world.query_filtered::<Entity, With<MovePlayback>>();
    let mid_move = playing.iter(world).count();
    assert!(
        mid_move > 0,
        "no body is mid-move, so this guard examined an empty population. It \
         reports on bodies carrying `MovePlayback`, and with none present it \
         cannot fail — call it after a move has started."
    );

    let mut q = world.query_filtered::<Entity, (With<MovePlayback>, Without<MoveOccurrence>)>();
    let orphans: Vec<Entity> = q.iter(world).collect();
    assert!(
        orphans.is_empty(),
        "{} body(ies) carry `MovePlayback` and NO `MoveOccurrence`: {orphans:?}. \
         Only `start_move` inserts either and it inserts both, so the counter was \
         REMOVED. A body that loses it restarts at zero on its next move, and two \
         uses that share a number credit each other's hits — the A12 defect, back \
         without a single test going red.",
        orphans.len()
    );
}

/// ⭐ THE PROPERTY HOLDS THROUGH A MOVE, AN IDLE GAP, AND THE NEXT MOVE.
#[test]
fn a_body_that_has_started_a_move_never_loses_its_occurrence() {
    let mut app = trigger_app();
    let body = app
        .world_mut()
        .spawn((
            ActorMoveset(swat_moveset()),
            pressing_attack(),
            ae::BodyKinematics { material: Default::default(),
                pos: ae::Vec2::new(100.0, 100.0),
                vel: ae::Vec2::ZERO,
                canonical_size: ae::Vec2::new(15.0, 24.0),
                facing: 1.0,
            },
        ))
        .id();

    app.update();
    every_playing_body_kept_its_occurrence(app.world_mut());
    let first = app
        .world()
        .get::<MoveOccurrence>(body)
        .expect("the accepted move gave this body a counter")
        .0;

    // THE IDLE GAP. `end_move` removes the playback; the counter must stay.
    app.world_mut().entity_mut(body).remove::<MovePlayback>();
    assert!(
        app.world().get::<MoveOccurrence>(body).is_some(),
        "the counter went away with the playback. It is on the BODY precisely so \
         it outlives the move."
    );

    app.update();
    every_playing_body_kept_its_occurrence(app.world_mut());
    let second = app.world().get::<MoveOccurrence>(body).unwrap().0;
    assert_ne!(first, second, "the second move reused the first move's number");
}

/// ⛔⛔ POISON THE PROPERTY, NOT THE ARM.
///
/// Deleting the assertion proves the assertion is load-bearing; it proves
/// nothing about whether the assertion can SEE the failure. This removes
/// `MoveOccurrence` from a body that is mid-move — the shape a bulk teardown
/// would produce — and the guard must fail.
///
/// ⚠ THIS IS THE "DETECTION, NOT ATTRIBUTION" LESSON POINTED AT ITSELF: a
/// control that only fires when you break the guard tests the guard. A control
/// that fires when you break the PROPERTY tests the invariant.
#[test]
#[should_panic(expected = "NO `MoveOccurrence`")]
fn removing_the_occurrence_mid_move_is_caught() {
    let mut app = trigger_app();
    let body = app
        .world_mut()
        .spawn((
            ActorMoveset(swat_moveset()),
            pressing_attack(),
            ae::BodyKinematics { material: Default::default(),
                pos: ae::Vec2::new(100.0, 100.0),
                vel: ae::Vec2::ZERO,
                canonical_size: ae::Vec2::new(15.0, 24.0),
                facing: 1.0,
            },
        ))
        .id();
    app.update();
    assert!(
        app.world().get::<MovePlayback>(body).is_some(),
        "the fixture must be mid-move before the counter is taken, or the guard \
         is asked about a body it does not cover"
    );

    app.world_mut().entity_mut(body).remove::<MoveOccurrence>();
    every_playing_body_kept_its_occurrence(app.world_mut());
}

/// ⛔ AND THE FLOOR ITSELF IS POISONED, because a floor is a guard and inherits
/// every way a guard can be silent.
///
/// An empty world satisfies *"no playing body lost its counter"* perfectly. If
/// the floor did not refuse, this guard would pass on a fixture that never
/// started a move — which is how a guard ends up certifying a population it
/// never had.
#[test]
#[should_panic(expected = "examined an empty population")]
fn the_guard_refuses_a_world_with_no_body_mid_move() {
    let mut app = trigger_app();
    every_playing_body_kept_its_occurrence(app.world_mut());
}

/// ⛔⛤ WITNESS 1 — TWO MOVES WITH AN IDLE TICK BETWEEN THEM MUST NOT SHARE AN
/// OCCURRENCE.
///
/// ⛔⛔ THE DEFECT THIS FAILS ON. `end_move` removes `MovePlayback`, and the
/// start road for a body with nothing playing used to pass `replacing: None`,
/// which produced instance 0. So move A and move B — A finished, one idle tick,
/// B started — BOTH had occurrence 0. A shot or a strike volume stamped by A
/// landed during B, `verdict_belongs_to` compared 0 against 0, and B collected
/// a `connected_hit` it never earned, with the OnHit escape that follows.
///
/// ⭐⭐ THE FIXTURE SUPPLIES NEITHER NUMBER, WHICH IS THE POINT. The system
/// mints both. A test that writes two different instances by hand has assumed
/// the property it is meant to test — that is how the defect above survived a
/// green test that set playback 7 against event 3, numbers its author chose.
///
/// ⇒ It asserts only that the two differ. Their values are the runtime's
/// business, so this stays true if the counter's base or width ever changes.
#[test]
fn two_moves_separated_by_an_idle_tick_do_not_share_an_occurrence() {
    let mut app = trigger_app();
    // ⚠ NO `MovePlayback`. `spawn_mover` starts a body mid-move, and a body
    // that is already playing takes the cancel road — the one road that always
    // worked, because it had a live playback to count from.
    let body = app
        .world_mut()
        .spawn((
            ActorMoveset(swat_moveset()),
            pressing_attack(),
            ae::BodyKinematics { material: Default::default(),
                pos: ae::Vec2::new(100.0, 100.0),
                vel: ae::Vec2::ZERO,
                canonical_size: ae::Vec2::new(15.0, 24.0),
                facing: 1.0,
            },
        ))
        .id();

    app.update();
    let first = app
        .world()
        .get::<MovePlayback>(body)
        .expect("the press started a move")
        .instance;

    // THE MOVE ENDS. `end_move` removes the playback; this is that state, and
    // it is the state every move passes through on its way to the next one.
    app.world_mut().entity_mut(body).remove::<MovePlayback>();

    // A tick with the body idle, so the next press cannot be read as a cancel.
    app.update();
    let second = app
        .world()
        .get::<MovePlayback>(body)
        .expect("the next press started a second move")
        .instance;

    assert_ne!(
        first, second,
        "two uses on one body share occurrence {first}. A verdict earned by the \
         first now credits the second: `verdict_belongs_to` compares these \
         numbers and nothing else."
    );
}

/// The `swat` move with a SUSTAINED effect on its Active window — the shape a
/// boss `Special(key)` profile compiles to (`attack_moveset.rs` puts the
/// special key in `sustain_effect`, not in the timeline events).
fn sustained_effect_moveset(key: &str) -> MovesetContract {
    let mut spec = swat();
    let active = spec
        .windows
        .iter_mut()
        .find(|w| matches!(w.tag, WindowTag::Active))
        .expect("the seed move has an Active window");
    active.sustain_effect = Some(ambition_entity_catalog::EffectRef::new(key));
    MovesetContract {
        verbs: [("attack".to_string(), "swat".to_string())]
            .into_iter()
            .collect(),
        moves: vec![spec],
    }
}

/// The full chain a boss special travels: press -> `trigger_moveset_moves`
/// mints the occurrence -> `advance_move_playback` emits the sustained
/// `Effect` -> `dispatch_move_events` bridges it to
/// `ActorActionMessage::Special`, which is what a content technique reads.
fn effect_bridge_app(moveset: MovesetContract) -> (App, Entity) {
    let mut app = App::new();
    app.insert_resource(ambition_characters::actor::character_catalog::CharacterCatalog::empty());
    app.insert_resource(
        super::super::authored_volumes::AuthoredAttackVolumeResolver::new(test_blade_resolver),
    );
    app.add_message::<MoveEventMessage>();
    app.add_message::<VfxInRoom>();
    app.add_message::<ambition_sfx::OwnedSfxMessage>();
    app.add_message::<ambition_vfx::FxRequest>();
    app.add_message::<ambition_vfx::vfx::VfxInRoom>();
    app.add_message::<ambition_characters::brain::ActorActionMessage>();
    app.init_resource::<WorldTime>();
    app.world_mut().resource_mut::<WorldTime>().set_sim_dt(0.3);
    app.world_mut().resource_mut::<WorldTime>().set_wall_dt(0.3);
    app.add_systems(
        Update,
        (
            resolve_attack_gestures,
            buffer_combat_action_presses,
            trigger_moveset_moves,
            advance_move_playback,
            dispatch_move_events,
        )
            .chain(),
    );
    let body = app
        .world_mut()
        .spawn((
            ActorMoveset(moveset),
            pressing_attack(),
            // ⛔ NOT DECORATION. `advance_move_playback` asks for
            // `&ActorFaction`, so a body without one is not in its query at
            // all: the move plays, no window ever opens, and the channel this
            // test reads stays empty for a reason that has nothing to do with
            // the property under test.
            ActorFaction::Enemy,
            ae::BodyKinematics { material: Default::default(),
                pos: ae::Vec2::new(100.0, 100.0),
                vel: ae::Vec2::ZERO,
                canonical_size: ae::Vec2::new(15.0, 24.0),
                facing: 1.0,
            },
        ))
        .id();
    (app, body)
}

/// Every `Special` action bridged from a move this tick, as
/// `(key, move_instance)`.
fn bridged_specials(app: &mut App) -> Vec<(String, Option<u32>)> {
    app.world_mut()
        .resource_mut::<Messages<ambition_characters::brain::ActorActionMessage>>()
        .drain()
        .filter_map(|m| match &m.request {
            ActionRequest::Special {
                spec: SpecialActionSpec::Special(key),
                ..
            } => Some((key.clone(), m.move_instance)),
            _ => None,
        })
        .collect()
}

/// ⛔⛤ WITNESS — A12 BLOCKER 2. THE `Effect -> Special` ROAD MUST CARRY THE USE
/// OF THE MOVE THAT AUTHORED IT.
///
/// ⛔⛔ THE DEFECT THIS FAILS ON. A boss `Special(key)` profile compiles to a
/// move whose Active window carries a `sustain_effect`. That effect bridges to
/// `ActorActionMessage::Special`, a content technique reads it and spawns
/// projectiles that fly for SECONDS (`overfit_volley`'s bolts live 2.4s). The
/// bridge dropped the occurrence, so the technique had nothing to give
/// `ProjectileSpawnRequest`, every such shot carried `move_instance: None`, and
/// `verdict_belongs_to` admits `None` against ANY playback — so a bolt fired by
/// move A and landing during move B credited B. That is the same A12 defect the
/// `Ranged` branch beside it already fixed; only this road still had it.
///
/// ⭐⭐ THE FIXTURE SUPPLIES NEITHER NUMBER. `trigger_moveset_moves` mints both
/// occurrences and the runtime carries them. A test that writes an instance by
/// hand asserts the arithmetic it chose, not the plumbing — which is exactly how
/// the `move_instance: 0` fixture in
/// `move_event_dispatch_bridges_sfx_to_sound_and_effect_to_special` stayed green
/// across the whole life of this defect. It reads the field it is handed.
///
/// ⇒ Two uses, an idle tick between them, and the assertion is that the two
/// bridged actions do not name the same use.
#[test]
fn two_uses_of_an_effect_move_bridge_to_two_different_occurrences() {
    let (mut app, body) = effect_bridge_app(sustained_effect_moveset("overfit_volley"));

    // One tick starts the move AND opens its sustained window: the tick is
    // 0.3s and the Active window is [0.28, 0.36), so the effect is owed the
    // same tick the press lands.
    app.update();
    let first_playing = app
        .world()
        .get::<MovePlayback>(body)
        .expect("the press started a move")
        .instance;
    let first = bridged_specials(&mut app);
    assert_eq!(
        first.len(),
        1,
        "the sustained effect bridged to exactly one Special action, got {first:?}"
    );
    assert_eq!(first[0].0, "overfit_volley");
    assert_eq!(
        first[0].1,
        Some(first_playing),
        "the bridged action names the use that was PLAYING when the effect fired. \
         `None` here is the defect: a technique that spawns a 2.4s projectile has \
         nothing to stamp it with, and the shot is credited to whatever move is \
         playing when it lands."
    );

    // THE MOVE ENDS. `end_move` removes the playback; this is the state every
    // move passes through on its way to the next one, and the state a bolt
    // still in flight outlives.
    app.world_mut().entity_mut(body).remove::<MovePlayback>();
    app.update();

    let second_playing = app
        .world()
        .get::<MovePlayback>(body)
        .expect("the held press started a second move")
        .instance;
    let second = bridged_specials(&mut app);
    assert_eq!(
        second.len(),
        1,
        "the second use bridged to exactly one Special action, got {second:?}"
    );
    assert_eq!(second[0].1, Some(second_playing));

    assert_ne!(
        first[0].1, second[0].1,
        "two uses of one move bridged to the SAME occurrence {:?}. A projectile \
         fired by the first now earns the second's verdict — `verdict_belongs_to` \
         compares these numbers and nothing else.",
        first[0].1
    );
}

/// A distinct playing move so the replacement is observable by id, with an
/// optional cancel window appended to its timeline.
fn playing_move(cancel: Option<MoveWindow>) -> MoveSpec {
    let mut spec = swat();
    spec.id = "first".to_string();
    if let Some(w) = cancel {
        spec.windows.push(w);
    }
    spec
}

fn cancel_window(into: &[&str], condition: CancelCondition) -> MoveWindow {
    MoveWindow {
        start_s: 0.0,
        end_s: 0.68,
        tag: WindowTag::Cancelable {
            into: into.iter().map(|s| s.to_string()).collect(),
            condition,
            press: None,
        },
        volumes: vec![],
        sustain_effect: None,
        motion_scale: 1.0,
    }
}

/// D-CANCEL-ONBLOCK'S ACCEPTANCE: a blocked move does NOT confirm an `OnHit`
/// cancel, and an `OnBlock` window does.
///
/// ⭐⭐ THE THREE OUTCOMES, ASKED OF THE SAME THREE CONDITIONS. Until 2026-08-31
/// there was one bool, it meant OVERLAP, and a blocked strike therefore read as
/// a hit: `OnHit` confirmed, the move wore itself out on the stale queue, and
/// `OnBlock` could not exist because it had nothing of its own to ask.
///
/// ⛔ THE BLOCKED ROW IS THE POINT. It must permit NEITHER `OnHit` NOR `OnWhiff`
/// — a guarded move touched something and connected with nothing — which is
/// exactly why `OnWhiff` could never have stood in for the missing variant.
#[test]
fn the_three_contact_outcomes_permit_three_different_cancels() {
    use ambition_entity_catalog::MoveContact;

    let whiffed = MoveContact::default();
    let connected = MoveContact {
        overlapped: true,
        connected: true,
        blocked: false,
    };
    let blocked = MoveContact {
        overlapped: true,
        connected: false,
        blocked: true,
    };

    for (name, contact, on_hit, on_whiff, on_block) in [
        ("whiff", whiffed, false, true, false),
        ("connect", connected, true, false, false),
        ("block", blocked, false, false, true),
    ] {
        assert_eq!(
            CancelCondition::OnHit.permits(contact),
            on_hit,
            "`OnHit` on a {name}"
        );
        assert_eq!(
            CancelCondition::OnWhiff.permits(contact),
            on_whiff,
            "`OnWhiff` on a {name} — a blocked move touched something, so it is \
             not a whiff and must not get the whiff escape"
        );
        assert_eq!(
            CancelCondition::OnBlock.permits(contact),
            on_block,
            "`OnBlock` on a {name}"
        );
        assert!(
            CancelCondition::Always.permits(contact),
            "`Always` on a {name}"
        );
    }
}

/// ⛔⛔ **A12: A LATE VERDICT MUST NOT BE CREDITED TO THE MOVE THAT REPLACED THE
/// ONE THAT EARNED IT.** The acceptance row is "late contact feedback cannot
/// mutate another move occurrence", and for a day the runtime could not honour it
/// as written: `mark_move_playback_resolved_hits` keyed on the ATTACKER ENTITY
/// alone, and neither `ResolvedBodyHit` nor `BlockedBodyHit` carried an
/// occurrence, so a verdict landed on whichever use was wearing the playback.
///
/// ✔ **CLOSED 2026-09-10.** The occurrence now travels with the strike —
/// `AttackerMoveInstance` on the volume, `attacker_move_instance` on the hit
/// event and on both verdict channels — and the credit is refused when it does
/// not match. This test ran `#[ignore]`d for exactly as long as the defect stood.
///
/// ⚠ **`Option<u32>`, AND HALF OF THE OPTION IS THE ADMISSION.** `None` means "no
/// move claimed this" — contact attrition, a hazard, the blast zone, an ability's
/// own volume — and those verdicts must STILL reach the playback. Tightening the
/// rule to a bare `instance == Some(pb.instance)` passes every arm below while
/// silently stopping the credit for every unclaimed verdict in the game, with
/// nothing going red. `a_verdict_no_move_claims_reaches_no_move` is the arm
/// that refuses to let that happen.
///
/// Both ends of the window are the code's own statements, not inferences:
///
/// - `ResolvedBodyHit` resolves ONE FRAME LATE against a player victim.
///   `connected_hit`'s doc: *"the same frame the overlap is seen on the actor
///   road every match fighter takes, the next frame for a player victim."*
/// - A replacement playback can appear IN THE SAME UPDATE. `instance`'s doc:
///   *"A self-cancel replaces a playback with a FRESH one of the same move in
///   the same update — `jab → jab` with no tick between them."*
///
/// ⛔ **AND THE ROAD I FIRST BLAMED CANNOT DO IT — CHECKED, NOT ASSUMED.** The
/// obvious story is an OnHit cancel firing on the overlap frame and stranding
/// the verdict on the successor. It is wrong: `CancelCondition::OnHit` is
/// `contact.connected`, so an OnHit cancel WAITS FOR the very verdict it would
/// strand — by the time it can fire, that verdict has already been credited to
/// the move that earned it. ⇒ The reachable replacements are the ones that do
/// not consult the verdict: a `CancelCondition::Always` window (shipped content
/// authors these), or simply jab #1 ENDING and jab #2 starting before the
/// verdict drains.
///
/// ⚠ WHAT REMAINS UNPROVEN is that a shipped configuration reaches it in a
/// running match; this fixture measures the MECHANISM. The queue row carries
/// that distinction — do not quote this test as a live in-game defect.
///
/// ⚠ WHAT A STALE CONNECT BUYS, if it lands: `connected_hit` feeds
/// `MovePlayback::contact()`, which feeds BOTH `cancel_permits` /
/// `cancel_successors` — so the successor becomes OnHit-cancellable having
/// touched nothing — and `FlowSignal::Connected`, so an authored flow takes its
/// "it worked" road on a strike that never landed.
///
/// ⭐ AND THE REPOSITORY ALREADY FIXED THIS ONCE, ON THE OTHER SIDE OF THE
/// GLASS. `instance` exists because an observer comparing move IDS "credit[ed]
/// the FIRST instance's contact to the second" in the inspector. That is this
/// bug, in the read model. The runtime's own contact fields never learned it.
///
/// ⛔⛔ THIS TEST PROVES ROUTING, NOT IDENTITY, AND IT CANNOT PROVE IDENTITY.
/// It hands the two playbacks their numbers — `first` and `first + 1` — so the
/// distinctness under test is supplied by the fixture. It answers *"does a
/// verdict naming use N reach the playback wearing N"*, which is a real
/// question and is what it is kept for.
///
/// ⇒ It CANNOT answer *"does the runtime give two uses different numbers"*. A
/// version of this test written with `succeeding(Some(first))` passed for the
/// whole life of a defect where two real uses both got 0. See
/// `two_moves_separated_by_an_idle_tick_do_not_share_an_occurrence`, which lets
/// the SYSTEM mint both numbers and asserts nothing about their values.
#[test]
fn a_late_connect_is_not_credited_to_the_move_that_replaced_the_one_that_earned_it() {
    use crate::hitbox::{BlockedBodyHit, ResolvedBodyHit};

    let mut app = App::new();
    app.add_message::<ResolvedBodyHit>();
    app.add_message::<BlockedBodyHit>();
    app.add_systems(Update, mark_move_playback_resolved_hits);

    let fighter = app.world_mut().spawn(MovePlayback::new(swat(), 1.0)).id();
    let victim = app.world_mut().spawn_empty().id();

    // FRAME N. Jab #1 is playing and its strike has overlapped a player victim.
    // Nothing is on the verdict channel yet — that road resolves next frame.
    app.update();
    let first = app.world().get::<MovePlayback>(fighter).unwrap().instance;

    // …and on that same overlap frame the fighter cancels into jab #2. Same
    // move, same body, fresh playback; only the instance says they are two.
    app.world_mut()
        .entity_mut(fighter)
        .insert(MovePlayback::new(swat(), 1.0).at_occurrence(first + 1));

    // FRAME N+1. Jab #1's verdict arrives, naming the only thing the channel can
    // name: the attacker.
    app.world_mut().write_message(ResolvedBodyHit { interrupted_move: None,
        damage: 7,
        victim,
        attacker: Some(fighter),
        hitlag_seconds: 0.05,
        source: crate::HitSource::Melee,
        // ⭐ NAMING THE USE THAT EARNED IT — jab #1 — which is the whole of the
        // fix. Before the channel carried this the verdict could only name the
        // attacker, and `mark_move_playback_resolved_hits` had nothing to
        // compare against the playback now wearing the body.
        attacker_move_instance: Some(first),
    });
    app.update();

    let pb = app.world().get::<MovePlayback>(fighter).unwrap();
    assert_eq!(
        pb.instance,
        first.wrapping_add(1),
        "the premise: the body is on its SECOND use of the move, so there is an \
         occurrence for the verdict to be misattributed to"
    );
    assert!(
        !pb.contact().connected,
        "jab #2 is wearing jab #1's connect. It touched nothing, and it is now \
         OnHit-cancellable and its flow's `Connected` signal is true — the \
         channel names an attacker and no occurrence, so the verdict lands on \
         whichever use happens to be wearing the playback when it arrives"
    );
}

/// ⭐ THE CONTROL FOR THE ROW ABOVE, and without it that test passes on a world
/// where the verdict never arrives at all. Same fixture, same two frames, NO
/// self-cancel: the verdict must reach the move that earned it.
#[test]
fn a_late_connect_does_reach_the_move_that_earned_it_when_nothing_replaced_it() {
    use crate::hitbox::{BlockedBodyHit, ResolvedBodyHit};

    let mut app = App::new();
    app.add_message::<ResolvedBodyHit>();
    app.add_message::<BlockedBodyHit>();
    app.add_systems(Update, mark_move_playback_resolved_hits);

    let fighter = app.world_mut().spawn(MovePlayback::new(swat(), 1.0)).id();
    let victim = app.world_mut().spawn_empty().id();

    app.update();
    let playing = app.world().get::<MovePlayback>(fighter).unwrap().instance;
    app.world_mut().write_message(ResolvedBodyHit { interrupted_move: None,
        damage: 7,
        victim,
        attacker: Some(fighter),
        hitlag_seconds: 0.05,
        source: crate::HitSource::Melee,
        // ⭐ THE SAME USE THAT IS STILL PLAYING, so this arm exercises the
        // MATCH. Left at `None` it would pass through the "no move claimed
        // this" admission instead, and prove nothing about the comparison the
        // sibling test above is for.
        attacker_move_instance: Some(playing),
    });
    app.update();

    assert!(
        app.world()
            .get::<MovePlayback>(fighter)
            .unwrap()
            .contact()
            .connected,
        "a verdict one frame late does not reach its own move even with nothing \
         replacing it, so the sibling test proves nothing about occurrences"
    );
}

/// ⛔⛤ **A VERDICT NO MOVE CLAIMS REACHES NO MOVE. THIS TEST USED TO ASSERT THE
/// OPPOSITE, AND WAS RIGHT TO, UNTIL Q101 WAS RULED.**
///
/// It read *"a verdict no move claims STILL REACHES the playback"* and guarded
/// `is_none_or`: `None` credited whatever move the attacker happened to be
/// playing. That was the deliberate, documented behaviour — the arm existed
/// precisely so that tightening the rule could not happen by accident. ⭐ **It
/// worked. The tightening had to come and argue.**
///
/// ⛔⛔ **THE RULING (Q101, 2026-09-10).** `Connected` is a fact owned by a
/// specific move occurrence. An outcome may modify it only if that outcome
/// carries provenance naming that occurrence. **`None` means NO move claims the
/// outcome, and therefore it cannot modify ANY move's `Connected` state.**
///
/// ⇒ Crediting by *"whoever is playing right now"* is not an authority at all —
/// it attributes by **coincidence of timing**. Under single authority a verdict
/// either NAMES its author or names nobody.
///
/// ⚠ **AND THIS IS A BEHAVIOUR CHANGE, NOT A BUG FIX.** The population it moves
/// is enumerated on `verdict_belongs_to`: empowerment, an enemy-integration
/// road, `blink` / `dive` / `mark_recall`, and a snake shell. Each of those now
/// credits no move unless it propagates the occurrence of the move that invoked
/// it — which is a LOCAL question with a local answer, and the point of the
/// ruling: the moveset runtime learns nothing about any ability.
#[test]
fn a_verdict_no_move_claims_reaches_no_move() {
    use crate::hitbox::{BlockedBodyHit, ResolvedBodyHit};

    let mut app = App::new();
    app.add_message::<ResolvedBodyHit>();
    app.add_message::<BlockedBodyHit>();
    app.add_systems(Update, mark_move_playback_resolved_hits);

    let fighter = app.world_mut().spawn(MovePlayback::new(swat(), 1.0)).id();
    let victim = app.world_mut().spawn_empty().id();
    app.update();

    app.world_mut().write_message(ResolvedBodyHit { interrupted_move: None,
        damage: 7,
        victim,
        attacker: Some(fighter),
        hitlag_seconds: 0.05,
        source: crate::HitSource::Melee,
        // NOBODY CLAIMS IT: not "instance 0", but "no move earned this".
        attacker_move_instance: None,
    });
    app.update();

    assert!(
        !app.world()
            .get::<MovePlayback>(fighter)
            .unwrap()
            .contact()
            .connected,
        "an unclaimed verdict credited the move that happened to be playing. \
         `None` means no move earned this hit, so it may modify no move's \
         `Connected` -- crediting the current one attributes by coincidence of \
         timing, which is the defect the occurrence rule exists to remove"
    );
}

/// …and the playback LEARNS those outcomes from the damage road's own channels.
///
/// ⛔ THE OVERLAP AND THE VERDICT ARRIVE ON DIFFERENT SYSTEMS, on purpose:
/// `mark_move_playback_landed_hits` runs immediately after `apply_hitbox_damage`
/// so the overlap marks its own frame, and the block is not known until the
/// damage road drains those events. This is the second half.
#[test]
fn a_playback_learns_connect_and_block_from_the_resolvers_own_channels() {
    use crate::hitbox::{BlockedBodyHit, ResolvedBodyHit};

    let mut app = App::new();
    app.add_message::<ResolvedBodyHit>();
    app.add_message::<BlockedBodyHit>();
    app.add_systems(Update, mark_move_playback_resolved_hits);

    let struck = app.world_mut().spawn(MovePlayback::new(swat(), 1.0)).id();
    let guarded = app.world_mut().spawn(MovePlayback::new(swat(), 1.0)).id();
    let untouched = app.world_mut().spawn(MovePlayback::new(swat(), 1.0)).id();
    let victim = app.world_mut().spawn_empty().id();

    app.world_mut().write_message(ResolvedBodyHit { interrupted_move: None,
        damage: 7,
        victim,
        attacker: Some(struck),
        hitlag_seconds: 0.05,
        source: crate::HitSource::Melee,
            // ⚠ NAMED, because this test's subject is the CHANNEL, not the
            // occurrence rule. It used to pass `None` as a convenience; after
            // Q101 an unclaimed verdict reaches no move at all, so a `None`
            // here would test the refusal instead of the wiring.
            attacker_move_instance: Some(0),
    });
    app.world_mut().write_message(BlockedBodyHit {
        victim,
        attacker: Some(guarded),
            // ⚠ NAMED, because this test's subject is the CHANNEL, not the
            // occurrence rule. It used to pass `None` as a convenience; after
            // Q101 an unclaimed verdict reaches no move at all, so a `None`
            // here would test the refusal instead of the wiring.
            attacker_move_instance: Some(0),
    });
    // ⛔ AND ONE WITH NO ATTACKER — a hazard or the blast zone. It must reach no
    // playback at all rather than the first one the query yields.
    app.world_mut().write_message(ResolvedBodyHit { interrupted_move: None,
        damage: 7,
        victim,
        attacker: None,
        hitlag_seconds: 0.0,
        source: crate::HitSource::Hazard,
            // ⚠ NAMED, because this test's subject is the CHANNEL, not the
            // occurrence rule. It used to pass `None` as a convenience; after
            // Q101 an unclaimed verdict reaches no move at all, so a `None`
            // here would test the refusal instead of the wiring.
            attacker_move_instance: Some(0),
    });
    app.update();

    let contact = |e| app.world().get::<MovePlayback>(e).unwrap().contact();
    assert!(
        contact(struck).connected,
        "the connect did not reach its move"
    );
    assert!(!contact(struck).blocked);
    assert!(contact(guarded).blocked, "the block did not reach its move");
    assert!(
        !contact(guarded).connected,
        "a BLOCKED strike reported a connect, which is the defect this row is \
         about: its `OnHit` cancel would confirm"
    );
    assert!(
        !contact(untouched).connected && !contact(untouched).blocked,
        "an attacker-less resolution reached a playback it has nothing to do with"
    );
}

/// PARITY PIN: with no `Cancelable` window authored, a verb press during a
/// playing move is rejected exactly as before CM4 — the playback keeps
/// playing the same move.
#[test]
fn no_cancel_window_rejects_a_new_move_byte_identically() {
    let mut app = trigger_app();
    let body = spawn_mover(&mut app, playing_move(None), pressing_attack());
    app.update();
    let pb = app
        .world()
        .get::<MovePlayback>(body)
        .expect("still playing");
    assert_eq!(pb.spec.id, "first", "the playing move is untouched");
}

/// A covering `Always` cancel window naming `any_attack` lets the pressed
/// attack REPLACE the playing move same-frame.
#[test]
fn cancel_window_starts_the_new_move_same_frame() {
    let mut app = trigger_app();
    let body = spawn_mover(
        &mut app,
        playing_move(Some(cancel_window(
            &["any_attack"],
            CancelCondition::Always,
        ))),
        pressing_attack(),
    );
    app.update();
    let pb = app.world().get::<MovePlayback>(body).expect("playing");
    assert_eq!(pb.spec.id, "swat", "canceled into the attack move");
    assert_eq!(pb.t, 0.0, "the new move starts from its own zero");
}

/// A cancel window that names something ELSE (a specific other id) refuses
/// the attack — `into` membership is the gate, not the window's existence.
#[test]
fn cancel_window_gates_on_the_into_list() {
    let mut app = trigger_app();
    let body = spawn_mover(
        &mut app,
        playing_move(Some(cancel_window(&["jump"], CancelCondition::Always))),
        pressing_attack(),
    );
    app.update();
    let pb = app.world().get::<MovePlayback>(body).expect("playing");
    assert_eq!(pb.spec.id, "first", "an attack is not a jump");
}

/// `OnHit` opens only after the move CONNECTED (the combo confirm); a whiff
/// stays locked, and so does an OVERLAP a guard ate.
///
/// ⛔⛔ THE MIDDLE ARM IS NEW, 2026-08-31, AND IT IS THE DEFECT THIS TEST USED TO
/// AGREE WITH. It set `landed_hit` — the OVERLAP — and expected the combo to
/// open, which is exactly what let an ordinary held guard confirm an `OnHit`
/// cancel. The overlap alone must now leave the window shut.
#[test]
fn on_hit_cancel_requires_a_connect_not_an_overlap() {
    let mut app = trigger_app();
    let body = spawn_mover(
        &mut app,
        playing_move(Some(cancel_window(&["any_attack"], CancelCondition::OnHit))),
        pressing_attack(),
    );
    app.update();
    assert_eq!(
        app.world().get::<MovePlayback>(body).unwrap().spec.id,
        "first",
        "whiffing: OnHit stays locked"
    );
    // The strike OVERLAPPED and a guard ate it: touched, not connected.
    {
        let mut pb = app.world_mut().get_mut::<MovePlayback>(body).unwrap();
        pb.landed_hit = true;
        pb.blocked_hit = true;
    }
    app.update();
    assert_eq!(
        app.world().get::<MovePlayback>(body).unwrap().spec.id,
        "first",
        "a BLOCKED strike opened the combo. `landed_hit` means OVERLAP, and the \
         guard is what `connected_hit` exists to tell apart"
    );

    // …and the connect does open it.
    {
        let mut pb = app.world_mut().get_mut::<MovePlayback>(body).unwrap();
        pb.blocked_hit = false;
        pb.connected_hit = true;
    }
    app.update();
    assert_eq!(
        app.world().get::<MovePlayback>(body).unwrap().spec.id,
        "swat",
        "the connect fact opens the combo"
    );
}

/// `OnWhiff` is the inverse: open while the move has NOT connected, locked
/// once it has (a bail-out window, not a combo window).
#[test]
fn on_whiff_cancel_locks_after_a_connect() {
    let mut app = trigger_app();
    let body = spawn_mover(
        &mut app,
        playing_move(Some(cancel_window(
            &["any_attack"],
            CancelCondition::OnWhiff,
        ))),
        pressing_attack(),
    );
    app.world_mut()
        .get_mut::<MovePlayback>(body)
        .unwrap()
        .landed_hit = true;
    app.update();
    assert_eq!(
        app.world().get::<MovePlayback>(body).unwrap().spec.id,
        "first",
        "a connected move refuses its whiff escape"
    );
}

/// A `jump` cancel entry ENDS the move on the jump the body spent — the
/// playback is removed (the locomotion path performed the jump from the same
/// frame, before the trigger); no new move starts. A press the movement step
/// did not spend leaves the move playing.
#[test]
fn jump_cancel_ends_the_move_early() {
    for (spent, ended) in [(true, true), (false, false)] {
        let mut app = trigger_app();
        let mut frame = ambition_characters::actor::control::ActorControlFrame::default();
        frame.set_jump_pressed(true);
        let body = spawn_mover(
            &mut app,
            playing_move(Some(cancel_window(&["jump"], CancelCondition::Always))),
            ActorControl(frame),
        );
        let mut step = ae::BodyFrameOutput::default();
        if spent {
            step.events.operations.push(ae::MovementOp::Jump);
        }
        app.world_mut().entity_mut(body).insert(step);
        app.update();
        assert_eq!(
            app.world().get::<MovePlayback>(body).is_none(),
            ended,
            "spent {spent}: the jump edge ended the move only when the body jumped"
        );
    }
}

/// The connect fact is set by the REAL hit path: an attacker whose Active
/// window overlaps a victim gets `landed_hit = true` the frame the hit
/// resolves (the harness runs `mark_move_playback_landed_hits` in its
/// production position).
#[test]
fn the_real_hit_path_sets_the_landed_fact() {
    let (mut app, _victim) = app_with_victim();
    let attacker = spawn_attacker(
        &mut app,
        ae::Vec2::new(100.0, 100.0),
        ae::Vec2::new(15.0, 24.0),
        swat(),
    );
    run_seconds(&mut app, 0.20);
    assert!(
        !app.world()
            .get::<MovePlayback>(attacker)
            .unwrap()
            .landed_hit,
        "startup: nothing connected yet"
    );
    run_seconds(&mut app, 0.12);
    assert!(
        app.world()
            .get::<MovePlayback>(attacker)
            .unwrap()
            .landed_hit,
        "the active-window connect set the fact"
    );
}

/// A3 behavioral grant, through the real moveset derivation: equipping the
/// flower-analog (a `Ranged` grant) overlays `ActionSet.ranged`, and
/// `build_actor_moveset` derives a `"ranged"` verb → a `simple_ranged`-backed
/// move. Unequip is its inverse. This is the exit-test assertion "verb map gains
/// the ranged move; unequip removes it".
#[test]
fn a3_flower_grant_adds_and_removes_a_ranged_verb_in_the_derived_moveset() {
    use ambition_characters::brain::action_set::{ActionSet, RangedActionSpec};
    use ambition_characters::equipment::{
        apply_equipment_grants, EquipmentGrant, EquipmentRow, WornEquipment,
    };

    let flower = EquipmentRow {
        id: "fire_flower".to_string(),
        grants: vec![EquipmentGrant::Ranged(RangedActionSpec::bolt(420.0, 6))],
        ..Default::default()
    };
    let mut worn = WornEquipment::default();
    worn.equip(flower);

    // A peaceful body: no ranged verb in its derived moveset.
    let actions = ActionSet::peaceful();
    let before = build_actor_moveset(None, actions.melee.as_ref(), actions.ranged.as_ref(), None);
    assert!(
        before.map_or(true, |m| m.move_for_verb(RANGED_VERB).is_none()),
        "no flower, no ranged move"
    );

    // Equip the flower: the grant confers the ranged verb, and the moveset
    // derivation turns it into a fireable move.
    let mut equipped = ActionSet::peaceful();
    apply_equipment_grants(&mut equipped, &worn);
    let moveset = build_actor_moveset(
        None,
        equipped.melee.as_ref(),
        equipped.ranged.as_ref(),
        None,
    )
    .expect("a ranged verb yields a moveset");
    assert!(
        moveset.move_for_verb(RANGED_VERB).is_some(),
        "the flower's ranged verb is in the derived moveset"
    );

    // Unequip: rebuild from the emptied worn set — the verb is gone (nothing was
    // baked to outlive the row).
    worn.unequip("fire_flower");
    let mut after = ActionSet::peaceful();
    apply_equipment_grants(&mut after, &worn);
    let moveset = build_actor_moveset(None, after.melee.as_ref(), after.ranged.as_ref(), None);
    assert!(
        moveset.map_or(true, |m| m.move_for_verb(RANGED_VERB).is_none()),
        "unequip removes the ranged move"
    );
}

/// The A3 equip contract, through the one repertoire fold: a grant-free row is
/// read-time only (the repertoire is the identity's), and a grant-bearing row
/// adds its verb while the identity's own verbs survive.
#[test]
fn a3_a_plain_row_changes_no_repertoire_and_a_granting_row_adds_its_verb() {
    use ambition_characters::brain::action_set::{ActionSet, IdentityKit, RangedActionSpec};
    use ambition_characters::equipment::{EquipmentGrant, EquipmentRow, WornEquipment};
    use ambition_characters::repertoire::{Hand, effective_repertoire};
    use ambition_entity_catalog::MovesetContract;

    let mut signature = MovesetContract::default();
    signature
        .verbs
        .insert("special".to_string(), "chain".to_string());
    let identity = IdentityKit {
        action_set: ActionSet::peaceful(),
        moveset: signature,
    };

    // A grant-free grow-cap analog: worn, and the repertoire is the identity's.
    let grow_cap = EquipmentRow {
        id: "grow_cap".to_string(),
        ..Default::default()
    };
    let mut worn = WornEquipment::default();
    worn.equip(grow_cap);
    let plain = effective_repertoire(&identity, Some(&worn), Hand::Empty);
    assert!(plain.action_set.ranged.is_none(), "no grant, no action-set change");
    assert_eq!(plain.moveset, identity.moveset, "a grant-free row wires no moveset");
    assert!(worn.wears("grow_cap"), "but it is recorded as worn");

    // A grant-bearing spark-blossom analog: "ranged" is added AND the
    // signature verb is kept.
    worn.equip(EquipmentRow {
        id: "spark_blossom".to_string(),
        grants: vec![EquipmentGrant::Ranged(RangedActionSpec::bolt(420.0, 6))],
        ..Default::default()
    });
    let granted = effective_repertoire(&identity, Some(&worn), Hand::Empty);
    assert!(
        granted.moveset.move_for_verb(RANGED_VERB).is_some(),
        "the granted ranged verb is fireable"
    );
    assert!(
        granted.moveset.verbs.contains_key("special"),
        "the body's existing signature verb survives the equip"
    );
    assert!(granted.action_set.ranged.is_some(), "the grant overlaid the action set");
}

/// The accumulator lives on the persistent `MovePlayback`; the derived swing must COPY it
/// so that a reader of the swing sees the targets that the strike already hit.
#[test]
fn the_derived_swing_carries_the_hit_dedup_accumulator() {
    let swing = simple_melee(&SimpleMeleeParams::default());
    let moveset = ActorMoveset(MovesetContract {
        verbs: std::collections::BTreeMap::from([(ATTACK_VERB.to_string(), swing.id.clone())]),
        moves: vec![swing.clone()],
    });
    let mut playback = MovePlayback::new(swing, 1.0);
    playback.hit_targets = vec!["enemy:already_struck".to_string()];
    let swing = melee_swing_of(Some(&playback), Some(&moveset)).expect("a melee move gives a swing");
    assert_eq!(
        swing.hit_targets,
        vec!["enemy:already_struck".to_string()],
        "the projected swing must carry the move's persistent hit-dedup set, or \
         every active tick re-hits the same target (multi-hit / SFX spam)"
    );
}

///  An aerial is a COMMITMENT: land mid-move and pay for it, land after
/// the auto-cancel point and land clean.
///
/// The platform-fighter rule that makes spacing an aerial a decision rather
/// than a free action. Three cases, and the third is the poison — a move that
/// authors nothing must land exactly the way it always did, because this
/// mechanic is opt-in and every shipped move has opted out.
#[test]
fn landing_out_of_an_aerial_costs_its_authored_lag_unless_it_autocancelled() {
    use ambition_platformer2d_core::BodyGroundState;

    // (authored lag, authored autocancel, move clock at touchdown) -> lag paid
    let paid = |lag: Option<f32>, autocancel: Option<f32>, t: f32| -> f32 {
        let mut app = App::new();
        app.add_systems(Update, super::resolve_aerial_landings);
        let mut spec = swat();
        spec.landing_lag_s = lag;
        spec.autocancel_after_s = autocancel;
        let mut playback = MovePlayback::new(spec, 1.0);
        playback.t = t;
        let body = app
            .world_mut()
            .spawn((
                playback,
                BodyGroundState::default(),
                ambition_characters::actor::BodyCombat::default(),
            ))
            .id();
        // Tick one: still airborne, so no edge.
        app.update();
        assert!(
            app.world().get::<MovePlayback>(body).is_some(),
            "an airborne move must survive a tick that is not a landing"
        );
        // Tick two: touch down.
        app.world_mut()
            .get_mut::<BodyGroundState>(body)
            .unwrap()
            .on_ground = true;
        app.update();
        app.world()
            .get::<ambition_characters::actor::BodyCombat>(body)
            .expect("the body survives its own landing")
            .landing_lag_timer
    };

    assert!((paid(Some(0.25), Some(0.50), 0.10) - 0.25).abs() < 1e-6);
    assert_eq!(paid(Some(0.25), Some(0.50), 0.60), 0.0);
    // No auto-cancel authored: the lag applies whenever the move is running.
    assert!((paid(Some(0.25), None, 0.60) - 0.25).abs() < 1e-6);
    //  the poison. A move that authors no landing lag lands the way every
    // move in the game lands today. Opt-in means opt-in.
    assert_eq!(paid(None, None, 0.10), 0.0);
    assert_eq!(paid(None, Some(0.50), 0.10), 0.0);
}

///  A move begun ON THE GROUND never "lands".
///
/// The landing EDGE is what costs, not the grounded state — otherwise a jab, a
/// down-tilt and every other grounded move would pay an aerial's lag on the
/// frame it started. This is why the previous grounded-ness rides on the
/// playback rather than being re-derived from the body.
#[test]
fn a_grounded_move_never_pays_landing_lag() {
    use ambition_platformer2d_core::BodyGroundState;

    let mut app = App::new();
    app.add_systems(Update, super::resolve_aerial_landings);
    let mut spec = swat();
    spec.landing_lag_s = Some(0.25);
    let body = app
        .world_mut()
        .spawn((
            MovePlayback::new(spec, 1.0),
            BodyGroundState {
                head_contact: false,
                on_ground: true,
                ..Default::default()
            },
            ambition_characters::actor::BodyCombat::default(),
        ))
        .id();
    for _ in 0..4 {
        app.update();
    }
    assert_eq!(
        app.world()
            .get::<ambition_characters::actor::BodyCombat>(body)
            .unwrap()
            .landing_lag_timer,
        0.0,
        "standing on the floor is not landing"
    );
    assert!(
        app.world().get::<MovePlayback>(body).is_some(),
        "and the grounded move is not cancelled by the ground it started on"
    );
}

/// A three-keyframe hitbox track: one swing whose shape sweeps forward across
/// its active portion, authored as contiguous `Active` windows.
///
/// Each keyframe reaches further than the last, so the victim standing at the
/// far end is only overlapped by the LAST one — which is the point of a track,
/// and also what makes the double-hit failure mode invisible to a test whose
/// victim stands under every segment.
fn swept_track(reaches: [f32; 3], segment_s: f32) -> MoveSpec {
    let windup = 0.05;
    let mut spec = simple_melee(&SimpleMeleeParams {
        windup_s: windup,
        active_s: segment_s * 3.0,
        recover_s: 0.05,
        ..Default::default()
    });
    let volume = |reach: f32| HitVolume { status: None,
        depicted_by_owner: false,
        properties: Default::default(),
        shape: ambition_entity_catalog::VolumeShape::Rect {
            offset: (reach, 0.0),
            half_extents: (8.0, 20.0),
        },
        damage: 5,
        knockback: 0.0,
        knockback_growth: None,
        launch_dir: None,
        on_hit: None,
        //  no `vfx` tag: a bladed volume would resolve the fixture manifest
        // blade and every keyframe would swing the SAME authored hull, which is
        // exactly the geometry this test varies.
        vfx: None,
        geometry: ambition_entity_catalog::VolumeGeometry::Moveset,
        hit_sfx: None,
        reaction: None,
        guard: Default::default(),
    };
    spec.windows = vec![MoveWindow {
        start_s: 0.0,
        end_s: windup,
        tag: WindowTag::Startup,
        volumes: vec![],
        sustain_effect: None,
        motion_scale: 1.0,
    }];
    for (i, reach) in reaches.iter().enumerate() {
        let start = windup + segment_s * i as f32;
        spec.windows.push(MoveWindow {
            start_s: start,
            end_s: start + segment_s,
            tag: WindowTag::Active,
            volumes: vec![volume(*reach)],
            sustain_effect: None,
            motion_scale: 1.0,
        });
    }
    let last = windup + segment_s * 3.0;
    spec.windows.push(MoveWindow {
        start_s: last,
        end_s: spec.duration_s,
        tag: WindowTag::Recovery,
        volumes: vec![],
        sustain_effect: None,
        motion_scale: 1.0,
    });
    spec.events.clear();
    spec
}

///  one swing is one hit, however many keyframes it was sampled at.
///
/// The victim sits inside every segment of the track, so each of the three
/// windows spawns a box that overlaps it. Without the contiguity handoff each
/// box carries its own fresh `HitboxHits` and the swing lands THREE times —
/// a four-keyframe sword arc would deal quadruple damage, which is what makes
/// authored tracks unusable rather than merely wrong.
#[test]
fn a_contiguous_hitbox_track_lands_one_hit_per_victim() {
    let (mut app, victim) = app_with_victim();
    // Victim at x=128, attacker at x=100 with a 30-wide body: reaches of
    // 20/26/32 px all overlap the victim's 28-wide box.
    spawn_attacker(
        &mut app,
        ae::Vec2::new(100.0, 100.0),
        ae::Vec2::new(30.0, 48.0),
        swept_track([20.0, 26.0, 32.0], 0.05),
    );
    run_seconds(&mut app, 0.30);

    let hits: Vec<_> = app
        .world()
        .resource::<Captured>()
        .hits
        .iter()
        .filter(|e| e.target == crate::events::HitTarget::Body(victim))
        .collect();
    assert_eq!(
        hits.len(),
        1,
        "⛔ a swept track re-hit once per keyframe: {} hits",
        hits.len()
    );
}

#[test]
fn owner_depiction_applies_only_to_the_authored_volume() {
    let (mut app, _) = app_with_victim();
    let mut spec = swept_track([20.0, 26.0, 32.0], 0.10);
    let volumes = &mut spec.windows[1].volumes;
    let mut depicted = volumes[0].clone();
    depicted.depicted_by_owner = true;
    volumes.push(depicted);
    spawn_attacker(
        &mut app,
        ae::Vec2::new(100.0, 100.0),
        ae::Vec2::new(30.0, 48.0),
        spec,
    );
    run_seconds(&mut app, 0.10);

    let world = app.world_mut();
    let mut strikes = world.query_filtered::<Has<crate::strike::DepictedByOwner>, With<StrikeVolume>>();
    let mut flags: Vec<_> = strikes.iter(world).collect();
    flags.sort_unstable();
    assert_eq!(flags, [false, true]);
}

///  POISON: a GAP still rehits. A genuine multi-hit move — a drill, a rapid jab — is
/// authored as Active windows with space between them, because that is physically what it is:
/// the box goes away and comes back.
#[test]
fn a_gap_between_active_windows_is_a_fresh_strike() {
    let (mut app, victim) = app_with_victim();
    let mut spec = swept_track([20.0, 20.0, 20.0], 0.05);
    // Push the second and third keyframes later, opening a gap after the first.
    for window in spec.windows.iter_mut() {
        if matches!(window.tag, WindowTag::Active) && window.start_s > 0.05 {
            window.start_s += 0.05;
            window.end_s += 0.05;
        }
    }
    spec.duration_s += 0.10;
    spawn_attacker(
        &mut app,
        ae::Vec2::new(100.0, 100.0),
        ae::Vec2::new(30.0, 48.0),
        spec,
    );
    run_seconds(&mut app, 0.45);

    let hits = app
        .world()
        .resource::<Captured>()
        .hits
        .iter()
        .filter(|e| e.target == crate::events::HitTarget::Body(victim))
        .count();
    assert!(
        hits >= 2,
        "⛔ a gap means the strike ENDED; the next window is a new one, got {hits} hits"
    );
}

/// AN AUTHORED EFFECT FACES THE WAY THE FIGHTER DOES.
///
///  this asserts the pose travels WITH the offset, from one derivation. A
/// pose computed anywhere else could disagree with the position it decorates,
/// which is why both come out of the same expression.
#[test]
fn an_authored_effect_is_mirrored_by_the_facing_its_offset_already_used() {
    let facing_right = ambition_vfx::FxPose::of(1.0, 0.0);
    let facing_left = ambition_vfx::FxPose::of(-1.0, 0.0);

    assert!(
        !facing_right.mirror,
        "a right-facing move mirrored its art, so every effect in the game is \
         now backwards"
    );
    assert!(
        facing_left.mirror,
        "a LEFT-facing move drew its art unmirrored — this is the defect: the \
         offset is mirrored and the picture is not"
    );

    //  non-vacuity: the identity must really be identity, or the assertions
    // above are comparing a pose against a pose that means nothing.
    assert!(
        !ambition_vfx::FxPose::UPRIGHT.mirror && ambition_vfx::FxPose::UPRIGHT.angle == 0.0,
        "UPRIGHT is not the identity, so every emitter that never had an \
         opinion just acquired one"
    );

    //  and the angle is carried, not dropped — a body under sideways gravity
    // stands its effects up the same way it stands itself up.
    let rolled = ambition_vfx::FxPose::of(1.0, std::f32::consts::FRAC_PI_2);
    assert!(
        (rolled.angle - std::f32::consts::FRAC_PI_2).abs() < 1e-6,
        "the frame's rotation did not survive into the pose, so an effect stays \
         world-upright under a gravity flip while its owner does not"
    );
}

// ─── capture context ─────────────────────────────────────────────────────────

/// The four capture moves plus an ordinary jab and special, so a test can ask
/// which one a press reached.
fn capture_context_moveset() -> MovesetContract {
    MovesetContract {
        verbs: std::collections::BTreeMap::from([
            (ATTACK_VERB.to_string(), "jab".to_string()),
            (SPECIAL_VERB.to_string(), "neutral_special".to_string()),
            (GRAB_VERB.to_string(), "grab".to_string()),
            (CAPTURE_PUMMEL_VERB.to_string(), "pummel".to_string()),
            (CAPTURE_THROW_FORWARD_VERB.to_string(), "fthrow".to_string()),
        ]),
        moves: vec![
            gesture_test_move("jab"),
            gesture_test_move("neutral_special"),
            gesture_test_move("grab"),
            gesture_test_move("pummel"),
            gesture_test_move("fthrow"),
        ],
    }
}

/// The same cast with every capture move GATED GROUNDED, which is how the smash
/// capture kit actually authors them (`SmashCaptureRepertoire::bound`).
fn grounded_capture_moveset() -> MovesetContract {
    let mut contract = capture_context_moveset();
    for spec in &mut contract.moves {
        if matches!(spec.id.as_str(), "grab" | "pummel" | "fthrow") {
            spec.gates.stance = ambition_entity_catalog::MoveStance::Grounded;
        }
    }
    contract
}

/// Build an app with the trigger chain, a captor carrying `frame`, and — when
/// `held` — a captive already in that captor's hold. Returns the captor.
fn capture_context_app(
    frame: ambition_characters::actor::control::ActorControlFrame,
    held: bool,
) -> (App, Entity) {
    capture_context_app_in(frame, held, capture_context_moveset(), None)
}

/// The same, with an explicit contract and an explicit stance. `grounded: None`
/// leaves the body without a `BodyGroundState` at all, which the selector reads
/// as grounded — the default the simpler fixture above relies on.
fn capture_context_app_in(
    frame: ambition_characters::actor::control::ActorControlFrame,
    held: bool,
    contract: MovesetContract,
    grounded: Option<bool>,
) -> (App, Entity) {
    let mut app = App::new();
    app.add_message::<MoveEventMessage>();
    app.add_message::<ambition_vfx::vfx::VfxInRoom>();
    app.init_resource::<WorldTime>();
    app.world_mut().resource_mut::<WorldTime>().set_sim_dt(0.016);
    app.world_mut().resource_mut::<WorldTime>().set_wall_dt(0.016);
    app.add_systems(
        Update,
        (
            resolve_attack_gestures,
            // ⛔ THE REAL CHAIN, and the middle link is not optional. Input
            // leniency sits BETWEEN interpretation and the action authority in
            // production, and it is where a special press acquires its meaning —
            // a fixture that skips it is asking the trigger to read a raw frame
            // no shipped body ever hands it.
            buffer_combat_action_presses,
            trigger_moveset_moves,
        )
            .chain(),
    );
    let captor = app
        .world_mut()
        .spawn((
            ae::BodyKinematics {
                facing: 1.0,
                ..Default::default()
            },
            ActorFaction::Enemy,
            ActorMoveset(contract),
            ActorControl(frame),
        ))
        .id();
    if let Some(on_ground) = grounded {
        app.world_mut()
            .entity_mut(captor)
            .insert(ambition_platformer2d_core::BodyGroundState {
                head_contact: false,
                on_ground,
                ..Default::default()
            });
    }
    if held {
        // ⭐ THE RULESET'S HALF RIDES BESIDE THE RELATION, which is the shape
        // production builds: `acquire_captures` inserts both. Armed, because
        // these fixtures ask what a captor's PRESS resolves to, not whether the
        // stick has been re-centred since the grab.
        app.world_mut().spawn((
            crate::capture::CapturedBy {
                captor,
                hold_offset_local: ae::Vec2::new(16.0, 0.0),
                hold_point: None,
            },
            ambition_characters::smash_hold_state::SmashHoldState {
                throw_armed: true,
                ..Default::default()
            },
        ));
    }
    app.update();
    (app, captor)
}

fn played(app: &App, body: Entity) -> Option<String> {
    app.world()
        .get::<MovePlayback>(body)
        .map(|pb| pb.spec.id.clone())
}

/// The same fixture with a RAISED GUARD, so the out-of-shield roads can be
/// asked about. Nothing else differs: no policy is declared, which is the
/// unrestricted case every body had before out-of-shield rules existed.
fn shielding_app(frame: ambition_characters::actor::control::ActorControlFrame) -> (App, Entity) {
    let mut app = App::new();
    app.add_message::<MoveEventMessage>();
    app.add_message::<ambition_vfx::vfx::VfxInRoom>();
    app.init_resource::<WorldTime>();
    app.world_mut().resource_mut::<WorldTime>().set_sim_dt(0.016);
    app.world_mut().resource_mut::<WorldTime>().set_wall_dt(0.016);
    app.add_systems(
        Update,
        (resolve_attack_gestures, trigger_moveset_moves).chain(),
    );
    let body = app
        .world_mut()
        .spawn((
            ae::BodyKinematics {
                facing: 1.0,
                ..Default::default()
            },
            ActorFaction::Enemy,
            ActorMoveset(capture_context_moveset()),
            ActorControl(frame),
            ambition_platformer2d_core::BodyShieldState {
                active: true,
                ..Default::default()
            },
            // ⛔ the frame carries `shield_held` too: the grab reads the BUTTON,
            // not the body state, so a fixture that raised only the latter would
            // be testing the thing that was wrong.
        ))
        .id();
    app.update();
    (app, body)
}

/// ⭐ ATTACK ON A RAISED GUARD IS A GRAB. Jon, 2026-08-23: *"if you are
/// shielding and press a, that should trigger a grab."* It is the genre's rule
/// and it is how most players grab at all.
///
/// ⛔ THE FALSIFIER IS THE SAME PRESS WITH THE GUARD DOWN, below: without it
/// this test passes on a body that would have grabbed anyway.
#[test]
fn attack_on_a_raised_guard_grabs() {
    let mut frame = ambition_characters::actor::control::ActorControlFrame::neutral();
    frame.set_melee_pressed(true);
    frame.set_shield_held(true);
    let (app, body) = shielding_app(frame);
    assert_eq!(
        played(&app, body).as_deref(),
        Some("grab"),
        "attack from behind a guard did not grab - it reached the attack arm, which \
         only lets an UP-aimed press out of shield, so shield+A did nothing at all"
    );
}

/// ⛔ AND THE SAME PRESS WITH NO GUARD IS AN ORDINARY ATTACK, not a grab. The
/// guard is what makes it a grab; a body that grabbed on every neutral press
/// would have no jab.
#[test]
fn the_same_attack_with_no_guard_is_not_a_grab() {
    let mut frame = ambition_characters::actor::control::ActorControlFrame::neutral();
    frame.set_melee_pressed(true);
    let (app, body) = capture_context_app(frame, false);
    assert_ne!(
        played(&app, body).as_deref(),
        Some("grab"),
        "a neutral attack press with the guard DOWN resolved a grab, so the guard is \
         not what is deciding"
    );
}

/// A FREE BODY'S GRAB PRESS STARTS ITS GRAB.
#[test]
fn a_free_body_pressing_grab_plays_its_grab_move() {
    let mut frame = ambition_characters::actor::control::ActorControlFrame::neutral();
    frame.set_grab_pressed(true);
    let (app, captor) = capture_context_app(frame, false);
    assert_eq!(played(&app, captor).as_deref(), Some("grab"));
}

/// HOLDING SOMEBODY, NEUTRAL ATTACK IS A PUMMEL AND NOT A JAB.
///
/// The same press that swings a jab when free must reach the pummel when a
/// captive is held — that is the whole content of "capture is a context".
#[test]
fn a_captor_pressing_attack_pummels_rather_than_jabbing() {
    let mut frame = ambition_characters::actor::control::ActorControlFrame::neutral();
    frame.set_melee_pressed(true);
    let (held_app, captor) = capture_context_app(frame.clone(), true);
    assert_eq!(played(&held_app, captor).as_deref(), Some("pummel"));

    let (free_app, free) = capture_context_app(frame, false);
    assert_eq!(
        played(&free_app, free).as_deref(),
        Some("jab"),
        "the fixture is wrong: this press must reach the jab when nobody is held, \
         or the test above proves nothing about the context"
    );
}

#[test]
fn a_grab_can_cancel_into_a_pummel_only_after_the_captive_reaches_the_grip() {
    use ambition_characters::smash_hold_state::SmashHoldState;
    for (held, reeling, expected) in [
        (false, false, "grab"),
        (true, true, "grab"),
        (true, false, "pummel"),
    ] {
        let (mut app, body) = capture_context_app(
            ambition_characters::actor::control::ActorControlFrame::neutral(),
            held,
        );
        if reeling {
            let world = app.world_mut();
            let mut states = world.query::<&mut SmashHoldState>();
            states.single_mut(world).unwrap().reel_delta = ae::Vec2::new(40.0, 0.0);
        }
        let mut grab = gesture_test_move("grab");
        grab.windows.push(cancel_window(
            &[CAPTURE_PUMMEL_VERB],
            CancelCondition::Always,
        ));
        app.world_mut().entity_mut(body).insert(MovePlayback::new(grab, 1.0));
        set_frame(&mut app, body, |f| f.set_melee_pressed(true));
        app.update();
        assert_eq!(played(&app, body).as_deref(), Some(expected));
    }
}

/// FORWARD + ATTACK IS THE THROW.
#[test]
fn a_captor_pressing_forward_attack_throws() {
    let mut frame = ambition_characters::actor::control::ActorControlFrame::neutral();
    frame.set_melee_pressed(true);
    frame.attack_axis = ae::LocalAxes::X;
    let (app, captor) = capture_context_app(frame, true);
    assert_eq!(played(&app, captor).as_deref(), Some("fthrow"));
}

/// ⭐ A DIRECTION ALONE THROWS — no attack press. Jon, 2026-08-23: *"Throw
/// should not require you to press attack and a direction. just pressing the
/// direction after you grab should trigger the throw."*
///
/// That is the genre's rule: a held opponent is thrown by tilting the stick, and
/// Attack is what pummels. The pair above and below stay green because the
/// aimed attack press is consulted FIRST and keeps its exact meaning — this is
/// a second road to the same move, not a replacement.
#[test]
fn a_captor_holding_forward_throws_without_pressing_attack() {
    let mut frame = ambition_characters::actor::control::ActorControlFrame::neutral();
    // The stick, and nothing else. No `melee_pressed`.
    frame.attack_axis = ae::LocalAxes::X;
    let (app, captor) = capture_context_app(frame, true);
    assert_eq!(
        played(&app, captor).as_deref(),
        Some("fthrow"),
        "holding forward while gripping a captive did not throw - a throw still \
         needs the attack button it should not need"
    );
}

/// ⛔ AND A NEUTRAL STICK IS NOT A THROW. With no direction there is nothing to
/// throw toward, so a captor standing still keeps its grip rather than
/// resolving some default throw.
///
/// This is the falsifier for the test above: a change that made "holding a
/// captive" alone resolve a throw would pass it and fail this.
#[test]
fn a_captor_holding_nothing_keeps_its_grip() {
    let frame = ambition_characters::actor::control::ActorControlFrame::neutral();
    let (app, captor) = capture_context_app(frame, true);
    assert_eq!(
        played(&app, captor),
        None,
        "a captor with a neutral stick and no press resolved a move anyway"
    );
}

/// AN UNAUTHORED THROW DOES NOTHING — IT DOES NOT BECOME A PUMMEL.
///
/// This fighter has no up-throw. A player who presses up+attack and gets a
/// pummel has been told the fighter has a bad up-throw; getting nothing tells
/// them it has none, which is the truth. A silent substitution is how a roster
/// grows moves nobody authored.
#[test]
fn an_unauthored_throw_direction_plays_nothing_at_all() {
    let mut frame = ambition_characters::actor::control::ActorControlFrame::neutral();
    frame.set_melee_pressed(true);
    frame.attack_axis = ae::LocalAxes::new(0.0, -1.0);
    let (app, captor) = capture_context_app(frame, true);
    assert_eq!(
        played(&app, captor),
        None,
        "an up press with no authored up-throw reached a move anyway"
    );
}

/// CAPTURE CONTEXT REPLACES THE MENU — a special press finds nothing.
///
/// If it fell through, every ordinary verb would need its own "unless holding"
/// clause and a captor could fire a projectile with somebody in its hands.
#[test]
fn a_captor_cannot_reach_its_ordinary_special() {
    let mut frame = ambition_characters::actor::control::ActorControlFrame::neutral();
    frame.set_special_pressed(true);
    let (app, captor) = capture_context_app(frame.clone(), true);
    assert_eq!(
        played(&app, captor),
        None,
        "a body holding a captive reached its ordinary special"
    );

    let (free_app, free) = capture_context_app(frame, false);
    assert_eq!(
        played(&free_app, free).as_deref(),
        Some("neutral_special"),
        "the fixture is wrong: this press must reach the special when free"
    );
}

// A held weapon owns the Attack press; the wearer's normal attack must not run beside it.

/// A body with its own `attack` verb, pressing it, nothing playing.
fn spawn_pressing_body(app: &mut App) -> Entity {
    app.world_mut()
        .spawn((
            ActorMoveset(swat_moveset()),
            pressing_attack(),
            ae::BodyKinematics { material: Default::default(),
                pos: ae::Vec2::new(100.0, 100.0),
                vel: ae::Vec2::ZERO,
                canonical_size: ae::Vec2::new(15.0, 24.0),
                facing: 1.0,
            },
        ))
        .id()
}

fn playing_id(app: &App, body: Entity) -> Option<String> {
    app.world()
        .get::<MovePlayback>(body)
        .map(|pb| pb.spec.id.clone())
}

/// The gun-sword's one verb is a shot, so the press leaves this seam entirely
/// (`fire_held_ranged_system` answers it) — and crucially the wearer's jab does
/// NOT run beside it.
#[test]
fn a_ranged_weapon_in_hand_silences_the_wearers_jab() {
    let mut app = trigger_app();
    let bare = spawn_pressing_body(&mut app);
    let armed = spawn_pressing_body(&mut app);
    app.world_mut()
        .entity_mut(armed)
        .insert(crate::held_items::HeldItem::own(
            ambition_characters::held_items::test_held_item("gun_sword"),
        ));
    app.update();

    assert_eq!(
        playing_id(&app, bare).as_deref(),
        Some("swat"),
        "the control: an empty hand still swings the wearer's own attack"
    );
    assert_eq!(
        playing_id(&app, armed),
        None,
        "the jab ran while the gun-sword was held — two claimants on one press"
    );
}

/// A weapon that DOES author a swing answers with its own, not the wearer's.
///
/// Held the way every pickup holds it: the item lands with the fold's live
/// moveset, and the press reads that.
#[test]
fn a_melee_weapon_in_hand_answers_with_its_own_swing() {
    let mut app = trigger_app();
    let armed = spawn_pressing_body(&mut app);
    let axe = ambition_characters::brain::HeldItemSpec {
        script: None,
        id: "test_axe".into(),
        melee: Some(ambition_characters::brain::MeleeActionSpec::Swipe(
            ambition_characters::brain::SwipeSpec::STRIKER_DEFAULT,
        )),
        ranged: None,
        use_behavior: ambition_characters::brain::HeldUseBehavior::Auto,
        rebinds: Default::default(),
    };
    // The wearer also authors a forward tilt, which the weapon's generated
    // family does not name — so only releasing the wearer's melee verbs keeps
    // it from answering a forward press.
    let mut wearer = swat_moveset();
    let mut tilt = swat();
    tilt.id = "wearer_tilt".into();
    wearer.verbs.insert("attack_forward".into(), tilt.id.clone());
    wearer.moves.push(tilt);
    // And a ranged move of its own, which a melee-only axe replaces with none.
    let mut shot = swat();
    shot.id = "wearer_shot".into();
    wearer.verbs.insert(RANGED_VERB.into(), shot.id.clone());
    wearer.moves.push(shot);
    let identity = ambition_characters::brain::action_set::IdentityKit::of(
        ambition_characters::brain::ActionSet::peaceful(),
        wearer,
    );
    let live = ambition_characters::repertoire::effective_repertoire(
        &identity,
        None,
        ambition_characters::repertoire::Hand::Holding(&axe),
    );
    let forward = live
        .moveset
        .move_for_directional_verb(ATTACK_VERB, AttackDir::Forward, true)
        .map(|m| m.id.clone());
    assert!(
        forward.is_some() && forward.as_deref() != Some("wearer_tilt"),
        "a forward press while holding the axe reached {forward:?}, not the axe's swing",
    );
    assert!(
        live.moveset.move_for_verb(RANGED_VERB).is_none() && live.action_set.ranged.is_none(),
        "holding a melee-only axe left the wearer's ranged move executable",
    );
    app.world_mut().entity_mut(armed).insert((
        ActorMoveset(live.moveset),
        crate::held_items::HeldItem::own(axe),
    ));
    app.update();

    let played = playing_id(&app, armed).expect("a weapon with a swing answers the press");
    assert_ne!(
        played, "swat",
        "the wearer's own repertoire answered while a weapon was in hand"
    );
}

/// Capture verbs require a grounded body before and during a hold.
/// An air variant can select a hit move outside the capture repertoire.
#[test]
fn an_airborne_body_reaches_no_grounded_only_capture_move() {
    let press = |grab: bool| {
        let mut frame = ambition_characters::actor::control::ActorControlFrame::neutral();
        if grab {
            frame.set_grab_pressed(true);
        } else {
            frame.set_melee_pressed(true);
        }
        frame
    };

    // FREE, airborne: the grab does not start.
    let (app, captor) =
        capture_context_app_in(press(true), false, grounded_capture_moveset(), Some(false));
    assert_eq!(
        played(&app, captor),
        None,
        "an airborne press started a grab the capture kit declares grounded-only"
    );

    // HOLDING, airborne: the pummel does not start either.
    let (app, captor) =
        capture_context_app_in(press(false), true, grounded_capture_moveset(), Some(false));
    assert_eq!(
        played(&app, captor),
        None,
        "a captor carried into the air still pummelled, so the capture branch \
         never read the gate its own repertoire authored"
    );

    //  NON-VACUITY, and it is the whole test. Every assertion above passes if
    // the fixture simply never starts a move — so the same presses, same
    // contract, on the GROUND must reach exactly the moves they name.
    let (app, captor) =
        capture_context_app_in(press(true), false, grounded_capture_moveset(), Some(true));
    assert_eq!(
        played(&app, captor).as_deref(),
        Some("grab"),
        "a grounded press stopped reaching its own grab"
    );
    let (app, captor) =
        capture_context_app_in(press(false), true, grounded_capture_moveset(), Some(true));
    assert_eq!(
        played(&app, captor).as_deref(),
        Some("pummel"),
        "a grounded captor stopped reaching its own pummel"
    );
}

// ─────────────────────────────────────────────────────────────────────────────
// Combat action input buffer.
//
// The invariant under test is the LIFECYCLE, never the window length: a press
// the action authority refuses is re-proposed until it is accepted or expires,
// it is accepted at most once, and the press that is replayed is the press that
// was made.
// ─────────────────────────────────────────────────────────────────────────────

/// A body with one buffering verb chain and nothing else, so a refusal is
/// unambiguously the trigger's and not some other gate's.
fn buffer_app(moveset: MovesetContract, buffer_s: f32) -> (App, Entity) {
    let mut app = App::new();
    app.add_message::<MoveEventMessage>();
    app.add_message::<ambition_vfx::vfx::VfxInRoom>();
    app.init_resource::<WorldTime>();
    app.world_mut().resource_mut::<WorldTime>().set_sim_dt(0.016);
    app.world_mut().resource_mut::<WorldTime>().set_wall_dt(0.016);
    app.add_systems(
        Update,
        (
            resolve_attack_gestures,
            buffer_combat_action_presses,
            trigger_moveset_moves,
        )
            .chain(),
    );
    let body = app
        .world_mut()
        .spawn((
            ae::BodyKinematics { material: Default::default(),
                pos: ae::Vec2::ZERO,
                vel: ae::Vec2::ZERO,
                canonical_size: ae::Vec2::new(16.0, 32.0),
                facing: 1.0,
            },
            ActorMoveset(moveset),
            ActorControl(ambition_characters::actor::control::ActorControlFrame::neutral()),
        ))
        .id();
    app.world_mut()
        .get_mut::<AttackGestureTuning>(body)
        .expect("ActorControl requires the gesture tuning")
        .action_buffer_s = buffer_s;
    (app, body)
}

/// A move with no `Cancelable` window: it refuses every replacement for its
/// whole duration, which is what "endlag" means to the trigger.
fn uncancelable(id: &str) -> MoveSpec {
    MoveSpec {
        display_name: None,
        id: id.to_string(),
        clip: ClipBinding {
            clip: id.to_string(),
            fallbacks: vec![],
        },
        duration_s: 1.0,
        windows: vec![],
        events: vec![],
        gates: Default::default(),
        start_impulse: None,
        charge_mult: 1.0,
        move_charge: None,
        charge_gesture: ambition_entity_catalog::ChargeGesture::Smash,
        repeat: None,
        landing_lag_s: None,
        autocancel_after_s: None,
        sprite_spin_hz: None,
        equips: None,
        shot_damage: None, beats: None,
        flow: None,
        source_motion: None,
    }
}

fn set_frame(
    app: &mut App,
    body: Entity,
    edit: impl FnOnce(&mut ambition_characters::actor::control::ActorControlFrame),
) {
    let mut control = app.world_mut().get_mut::<ActorControl>(body).unwrap();
    edit(&mut control.0);
}

fn playing(app: &App, body: Entity) -> Option<String> {
    app.world()
        .get::<MovePlayback>(body)
        .map(|pb| pb.spec.id.clone())
}

#[test]
fn a_press_before_a_catch_waits_for_control_to_return() {
    use ambition_characters::control::{ControlHold, ControlHolds};
    let (mut app, body) = buffer_app(swat_moveset(), 0.5);
    app.world_mut().entity_mut(body).insert(ambition_characters::actor::BodyCombat::default());
    app.world_mut().entity_mut(body).insert(ae::BodyShieldState {
        drop_lag_timer: 0.1,
        ..Default::default()
    });
    set_frame(&mut app, body, |f| f.set_melee_pressed(true));
    app.update();
    assert_eq!(playing(&app, body), None);

    set_frame(&mut app, body, |f| f.set_melee_pressed(false));
    app.world_mut().entity_mut(body).insert(ControlHolds::only(ControlHold::Relationship));
    app.world_mut().get_mut::<ae::BodyShieldState>(body).unwrap().drop_lag_timer = 0.0;
    app.update();
    assert_eq!(playing(&app, body), None);

    app.world_mut().entity_mut(body).remove::<ControlHolds>();
    app.update();
    assert_eq!(playing(&app, body).as_deref(), Some("swat"));
}

/// The whole point: an attack pressed while the body cannot act starts on the
/// first tick it can, and starts EXACTLY ONE move.
#[test]
fn a_refused_attack_press_is_replayed_once_when_the_authority_accepts_it() {
    let (mut app, body) = buffer_app(swat_moveset(), 0.5);
    app.world_mut()
        .entity_mut(body)
        .insert(MovePlayback::new(uncancelable("endlag"), 1.0));
    set_frame(&mut app, body, |f| {
        f.set_melee_pressed(true);
        f.set_melee_held(true);
    });
    app.update();

    assert_eq!(
        playing(&app, body).as_deref(),
        Some("endlag"),
        "the trigger must still refuse the press: this fixture is about a press \
         that arrives while a move is refusing replacement"
    );
    assert!(
        app.world()
            .get::<ae::BodyActionBuffer>(body)
            .unwrap()
            .attack
            > 0.0,
        "the refused press left no buffered window, so it was dropped exactly \
         as it was before the buffer was fed"
    );

    // The button is long since up, and the move ends.
    set_frame(&mut app, body, |f| {
        f.set_melee_pressed(false);
        f.set_melee_held(false);
    });
    app.world_mut().entity_mut(body).remove::<MovePlayback>();
    app.update();

    assert_eq!(
        playing(&app, body).as_deref(),
        Some("swat"),
        "the buffered press did not start the move on the first tick the \
         authority could accept it"
    );
    assert_eq!(
        app.world()
            .get::<ae::BodyActionBuffer>(body)
            .unwrap()
            .attack,
        0.0,
        "accepting the action must SPEND the slot"
    );

    // ... and it is spent: the next opening starts nothing.
    app.world_mut().entity_mut(body).remove::<MovePlayback>();
    app.update();
    assert_eq!(
        playing(&app, body),
        None,
        "one press started two moves — the buffered proposal outlived its \
         acceptance"
    );
    assert!(
        app.world()
            .get::<AttackGestureState>(body)
            .unwrap()
            .buffered_press
            .is_none(),
        "the intent outlived its clock; the two are one fact"
    );
}

/// Leniency is a WINDOW, not a queue. A press older than the window is a press
/// the player got wrong.
#[test]
fn a_press_older_than_the_window_is_never_spent() {
    let (mut app, body) = buffer_app(swat_moveset(), 0.05);
    app.world_mut()
        .entity_mut(body)
        .insert(MovePlayback::new(uncancelable("endlag"), 1.0));
    set_frame(&mut app, body, |f| f.set_melee_pressed(true));
    app.update();
    set_frame(&mut app, body, |f| f.set_melee_pressed(false));

    // 0.05s of window against 0.016s ticks: four more ticks bury it.
    for _ in 0..4 {
        app.update();
    }
    assert_eq!(
        app.world()
            .get::<ae::BodyActionBuffer>(body)
            .unwrap()
            .attack,
        0.0,
        "the window did not decay"
    );

    app.world_mut().entity_mut(body).remove::<MovePlayback>();
    app.update();
    assert_eq!(
        playing(&app, body),
        None,
        "a press from before the window started a move anyway"
    );
}

/// The buffer replays the PRESS, not the stick. A press classified as a smash
/// stays a smash even after the flick that classified it has aged out — which
/// is exactly what re-reading the live input at spend time would lose.
#[test]
fn a_buffered_smash_is_still_a_smash_after_its_flick_expires() {
    let moveset = MovesetContract {
        verbs: [
            (ATTACK_VERB.to_string(), "jab".to_string()),
            ("smash_forward".to_string(), "fsmash".to_string()),
        ]
        .into_iter()
        .collect(),
        moves: vec![uncancelable("jab"), uncancelable("fsmash")],
    };
    let (mut app, body) = buffer_app(moveset, 0.5);
    app.world_mut()
        .entity_mut(body)
        .insert(MovePlayback::new(uncancelable("endlag"), 1.0));

    // A forward flick, then the press inside its window: a forward smash.
    set_frame(&mut app, body, |f| f.attack_axis = ae::LocalAxes::X);
    app.update();
    set_frame(&mut app, body, |f| f.set_melee_pressed(true));
    app.update();
    set_frame(&mut app, body, |f| f.set_melee_pressed(false));

    // The stick stays forward, so the flick can never re-arm, and its four-tick
    // window runs out. A press resolved HERE would be a forward TILT.
    for _ in 0..6 {
        app.update();
    }

    app.world_mut().entity_mut(body).remove::<MovePlayback>();
    app.update();
    assert_eq!(
        playing(&app, body).as_deref(),
        Some("fsmash"),
        "the buffered press was re-resolved against the stale stick instead of \
         being replayed, so a buffered smash came out as a tilt"
    );
}

/// The grab is a bare edge with no intent to carry, and it buffers through the
/// same window and the same spend.
#[test]
fn a_refused_grab_press_is_replayed_and_spent() {
    let moveset = MovesetContract {
        verbs: [(GRAB_VERB.to_string(), "grab".to_string())]
            .into_iter()
            .collect(),
        moves: vec![uncancelable("grab")],
    };
    let (mut app, body) = buffer_app(moveset, 0.5);
    app.world_mut()
        .entity_mut(body)
        .insert(MovePlayback::new(uncancelable("endlag"), 1.0));
    set_frame(&mut app, body, |f| f.set_grab_pressed(true));
    app.update();
    set_frame(&mut app, body, |f| f.set_grab_pressed(false));
    assert!(app.world().get::<ae::BodyActionBuffer>(body).unwrap().grab > 0.0);

    app.world_mut().entity_mut(body).remove::<MovePlayback>();
    app.update();
    assert_eq!(playing(&app, body).as_deref(), Some("grab"));
    assert_eq!(
        app.world().get::<ae::BodyActionBuffer>(body).unwrap().grab,
        0.0,
        "accepting the grab must spend its slot"
    );
}

/// A body whose ruleset turns leniency off behaves exactly as it did before the
/// buffer was fed: the press is spendable only on the tick it arrives.
#[test]
fn a_zero_window_restores_the_drop_it_replaced() {
    let (mut app, body) = buffer_app(swat_moveset(), 0.0);
    app.world_mut()
        .entity_mut(body)
        .insert(MovePlayback::new(uncancelable("endlag"), 1.0));
    set_frame(&mut app, body, |f| f.set_melee_pressed(true));
    app.update();
    set_frame(&mut app, body, |f| f.set_melee_pressed(false));
    app.world_mut().entity_mut(body).remove::<MovePlayback>();
    app.update();
    assert_eq!(
        playing(&app, body),
        None,
        "a zero window still queued the press"
    );
}

// ─────────────────────────────────────────────────────────────────────────────
// True hold/release smash charge.
//
// The invariants are the STATE MACHINE — freeze, accrue, release once, freeze
// the payoff — and the two ends of the authored range. The numbers below are
// the fixture's own authoring, never a feel judgement.
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔⛔ STRICTLY INSIDE THE WINDUP, and it used to be `0.10` — the same instant
/// `CHARGE_ACTIVE_AT_S` opens the strike. Active membership is
/// `start_s <= t < end_s`, so a charge frozen there stands inside a live hitbox,
/// which is the whole defect `a_held_charge_has_no_live_strike_and_releases_into_one`
/// exists to refuse. The fixture authored it, so the fixture reproduced it.
const CHARGE_HOLD_AT_S: f32 = 0.05;
/// Where the fixture's strike goes live — FLUSH against the windup, because
/// that is how a smash is ordinarily authored and it is the shape that made the
/// derived hold point illegal.
const CHARGE_ACTIVE_AT_S: f32 = 0.10;
const CHARGE_MAX_HOLD_S: f32 = 0.20;
const CHARGE_MULT: f32 = 2.0;

/// A forward smash: startup, one active window, recovery — with a charge policy
/// short enough to run in a handful of 0.016s ticks.
fn charging_smash() -> MoveSpec {
    MoveSpec {
        display_name: None,
        id: "fsmash".to_string(),
        clip: ClipBinding {
            clip: "fsmash".to_string(),
            fallbacks: vec![],
        },
        duration_s: 0.30,
        windows: vec![
            MoveWindow {
                start_s: 0.0,
                end_s: CHARGE_ACTIVE_AT_S,
                tag: WindowTag::Startup,
                volumes: vec![],
                sustain_effect: None,
                motion_scale: 1.0,
            },
            MoveWindow {
                start_s: CHARGE_ACTIVE_AT_S,
                end_s: 0.16,
                tag: WindowTag::Active,
                volumes: vec![HitVolume { status: None,
                    depicted_by_owner: false,
                    properties: Default::default(),
                    hit_sfx: None,
                    shape: ambition_entity_catalog::VolumeShape::Rect {
                        offset: (24.0, 0.0),
                        half_extents: (16.0, 12.0),
                    },
                    damage: 5,
                    knockback: 100.0,
                    knockback_growth: None,
                    launch_dir: None,
                    on_hit: None,
                    vfx: None,
                    geometry: ambition_entity_catalog::VolumeGeometry::Moveset,
                    reaction: None,
                    guard: Default::default(),
                }],
                sustain_effect: None,
                motion_scale: 1.0,
            },
            MoveWindow {
                start_s: 0.16,
                end_s: 0.30,
                tag: WindowTag::Recovery,
                volumes: vec![],
                sustain_effect: None,
                motion_scale: 1.0,
            },
        ],
        events: vec![],
        gates: Default::default(),
        start_impulse: None,
        charge_mult: CHARGE_MULT,
        move_charge: Some(ambition_entity_catalog::MoveChargeSpec {
            hold_at_s: CHARGE_HOLD_AT_S,
            max_hold_s: CHARGE_MAX_HOLD_S,
            stores: false,
            roots: true,
            sustain: ChargeSustain::WhileHeld,
        }),
        charge_gesture: ambition_entity_catalog::ChargeGesture::Smash,
        repeat: None,
        landing_lag_s: None,
        autocancel_after_s: None,
        sprite_spin_hz: None,
        equips: None,
        shot_damage: None, beats: None,
        flow: None,
        source_motion: None,
    }
}

/// The whole production chain a press travels, so a charge is exercised the way
/// a fighter actually charges one rather than by hand-driving the playback.
fn smash_charge_app() -> (App, Entity) {
    let mut app = App::new();
    app.insert_resource(ambition_characters::actor::character_catalog::CharacterCatalog::empty());
    app.init_resource::<crate::authored_volumes::AuthoredAttackVolumeResolver>();
    app.add_message::<HitEvent>();
    app.add_message::<crate::hitbox::LandedBodyHit>();
    app.add_message::<crate::hitbox::ParriedBodyHit>();
    app.add_message::<crate::guard::DeflectedBodyHit>();
    app.add_message::<ambition_sfx::OwnedSfxMessage>();
    app.add_message::<MoveEventMessage>();
    app.add_message::<ambition_vfx::vfx::VfxInRoom>();
    app.init_resource::<WorldTime>();
    app.world_mut().resource_mut::<WorldTime>().set_sim_dt(0.016);
    app.world_mut().resource_mut::<WorldTime>().set_wall_dt(0.016);
    app.add_systems(
        Update,
        (
            resolve_attack_gestures,
            buffer_combat_action_presses,
            trigger_moveset_moves,
            advance_move_playback,
        )
            .chain(),
    );
    let moveset = MovesetContract {
        verbs: [
            ("smash_forward".to_string(), "fsmash".to_string()),
            (ATTACK_VERB.to_string(), "jab".to_string()),
            ("attack_forward".to_string(), "fsmash".to_string()),
        ]
        .into_iter()
        .collect(),
        moves: vec![charging_smash(), uncancelable("jab")],
    };
    let body = app
        .world_mut()
        .spawn((
            ae::BodyKinematics { material: Default::default(),
                pos: ae::Vec2::ZERO,
                vel: ae::Vec2::ZERO,
                canonical_size: ae::Vec2::new(16.0, 32.0),
                facing: 1.0,
            },
            ActorFaction::Player,
            ActorMoveset(moveset),
            ActorControl(ambition_characters::actor::control::ActorControlFrame::neutral()),
        ))
        .id();
    (app, body)
}

/// Press Attack forward as a SMASH on this tick. `hold` decides whether the
/// button is still down afterwards.
fn press_smash(app: &mut App, body: Entity, hold: bool) {
    set_frame(app, body, |f| {
        f.attack_axis = ae::LocalAxes::X;
        f.set_melee_pressed(true);
        f.melee_strength_hint = ambition_platformer2d_core::AttackStrengthHint::Smash;
        f.set_melee_held(hold);
        f.set_melee_released(!hold);
    });
    app.update();
    set_frame(app, body, |f| {
        f.set_melee_pressed(false);
        f.melee_strength_hint = ambition_platformer2d_core::AttackStrengthHint::Auto;
        f.set_melee_released(false);
    });
}

fn charge_of(app: &App, body: Entity) -> MoveCharge {
    app.world()
        .get::<MovePlayback>(body)
        .expect("the smash is still playing")
        .charge
        .expect("this use entered charge mode")
}

fn scale_of(app: &App, body: Entity) -> f32 {
    app.world()
        .get::<MovePlayback>(body)
        .expect("the smash is still playing")
        .charge_scale()
}

/// A tap is the floor of the range: the timeline reaches the hold point, sees
/// no held button, and fires with no charge at all.
#[test]
fn a_tapped_smash_releases_at_the_minimum_multiplier() {
    let (mut app, body) = smash_charge_app();
    press_smash(&mut app, body, false);
    for _ in 0..8 {
        app.update();
    }
    let charge = charge_of(&app, body);
    assert_eq!(
        charge.released_fraction,
        Some(0.0),
        "a tap bought charge it never held"
    );
    assert!(
        (scale_of(&app, body) - 1.0).abs() < 1e-5,
        "a tapped smash must land at the identity multiplier"
    );
    assert!(
        app.world()
            .get::<MovePlayback>(body)
            .unwrap()
            .smash_charge_fraction()
            .is_none(),
        "a released move must publish no charge for presentation to pulse on"
    );
}

/// The mechanic itself: while the button is down the move's own clock stands
/// still at the authored hold point and the charge grows instead.
#[test]
fn a_held_smash_freezes_its_timeline_and_accumulates_charge() {
    let (mut app, body) = smash_charge_app();
    press_smash(&mut app, body, true);
    for _ in 0..8 {
        app.update();
    }
    let frozen_t = app.world().get::<MovePlayback>(body).unwrap().t;
    assert!(
        (frozen_t - CHARGE_HOLD_AT_S).abs() < 1e-4,
        "the timeline did not stop at the authored hold point (t = {frozen_t})"
    );
    let first = charge_of(&app, body).held_s;
    assert!(first > 0.0, "the hold bought no charge");
    for _ in 0..3 {
        app.update();
    }
    assert!(
        charge_of(&app, body).held_s > first,
        "the charge stopped growing while the button was still down"
    );
    assert_eq!(
        app.world().get::<MovePlayback>(body).unwrap().t,
        frozen_t,
        "the clock moved while the charge was still building"
    );
    let published = app
        .world()
        .get::<MovePlayback>(body)
        .unwrap()
        .smash_charge_fraction()
        .expect("a charging body publishes its fraction");
    assert!(
        (0.0..=1.0).contains(&published),
        "the published charge fraction must be normalized, got {published}"
    );
}

/// The other end of the range, and the auto-release: holding past the maximum
/// fires the move at exactly the authored cap and never above it.
#[test]
fn a_full_hold_auto_releases_at_exactly_the_authored_cap() {
    let (mut app, body) = smash_charge_app();
    press_smash(&mut app, body, true);
    // The button is NEVER let go: reaching the maximum has to fire the move by
    // itself, and stopping on that tick is how the payoff is read before the
    // timeline finishes and the component is removed.
    let mut released = None;
    for _ in 0..40 {
        app.update();
        let Some(pb) = app.world().get::<MovePlayback>(body) else {
            break;
        };
        if let Some(charge) = pb.charge {
            if !charge.charging() {
                released = Some((charge.fraction(), pb.charge_scale()));
                break;
            }
        }
    }
    let (fraction, scale) = released.expect("the hold never auto-released at its maximum");
    assert!(
        (fraction - 1.0).abs() < 1e-5,
        "a full hold must be a full charge, got {fraction}"
    );
    assert!(
        (scale - CHARGE_MULT).abs() < 1e-5,
        "a full hold must land exactly the authored cap, got {scale}"
    );
}

/// One use, one payoff. The fraction is frozen at release and applies uniformly
/// to every hit the move still has left, so a multi-hit smash cannot charge
/// itself further between pulses.
#[test]
fn the_released_fraction_is_frozen_for_the_rest_of_the_move() {
    let (mut app, body) = smash_charge_app();
    press_smash(&mut app, body, true);
    // Hold briefly, then let go part-way through the charge.
    for _ in 0..10 {
        app.update();
    }
    set_frame(&mut app, body, |f| {
        f.set_melee_held(false);
        f.set_melee_released(true);
    });
    app.update();
    set_frame(&mut app, body, |f| f.set_melee_released(false));

    let at_release = charge_of(&app, body);
    let frozen = at_release
        .released_fraction
        .expect("letting go must freeze the payoff");
    assert!(
        frozen > 0.0 && frozen < 1.0,
        "the fixture meant to release PART-WAY; got {frozen}"
    );
    let scale = scale_of(&app, body);

    // Run the rest of the move — startup remainder, active, recovery.
    for _ in 0..8 {
        app.update();
        let Some(pb) = app.world().get::<MovePlayback>(body) else {
            break;
        };
        assert_eq!(
            pb.charge.unwrap().released_fraction,
            Some(frozen),
            "the payoff moved after release: later timeline progress is still \
             being read as charge"
        );
        assert!((pb.charge_scale() - scale).abs() < 1e-6);
    }
}

/// ⛔⛔ ...AND A CHARGING TRAPDOOR TRAVELS. The freeze is one mechanic and it
/// serves two moves: a smash holds a WINDUP, and the Performer's trapdoor holds a
/// second of travel under the stage. Jon asked for both in his own words — *"they
/// should not be able to walk or move"* for the first, *"I do want the player to
/// be able to control where they move"* for the second — so the policy says
/// which it is instead of the runtime inferring it from the gesture.
///
/// ⛔ THE SAME FIXTURE AND THE SAME PRESS as the rooted arm below, with ONE
/// field changed. A test that built its own app could pass while agreeing with
/// the bug, because what is being pinned is that `roots` reaches
/// `motion_scale_now` through the live playback — not that the field exists.
#[test]
fn a_charge_whose_policy_does_not_root_leaves_the_body_its_steering() {
    let (mut app, body) = smash_charge_app();
    // The one difference from the rooted arm: this policy holds travel.
    {
        let mut moveset = app
            .world_mut()
            .get_mut::<ActorMoveset>(body)
            .expect("the fixture body carries a moveset");
        for m in &mut moveset.0.moves {
            if let Some(policy) = m.move_charge.as_mut() {
                policy.roots = false;
            }
        }
    }
    press_smash(&mut app, body, true);
    for _ in 0..6 {
        app.update();
    }
    let held = app
        .world()
        .get::<MovePlayback>(body)
        .expect("the smash is playing")
        .clone();
    assert!(
        held.charge.is_some_and(|c| c.charging()),
        "the premise: the clock is frozen at the hold point, t = {}",
        held.t,
    );
    assert!(
        !held.rooted_by_charge(),
        "a policy that does not root reported a rooted body",
    );
    assert_eq!(
        held.motion_scale_now(),
        held.spec.motion_scale_at(held.t),
        "a non-rooting freeze took {} of the body's steering; the move's own \
         authored lock is the only authority while it holds",
        held.motion_scale_now(),
    );
}

/// ⛔ A CHARGING FIGHTER DOES NOT WALK. Jon, 2026-08-23: *"when the character is
/// charging their smash attack, they should not be able to walk or move."*
///
/// The steering lock is a fact about CHARGING, not about a move's authoring: a
/// smash's Startup window carries the default `motion_scale: 1.0` like every
/// other window, so before this the body kept full steering while its clock
/// stood still and could walk the whole stage in its windup pose.
///
/// ⚠ The three states are asserted together because only their CONTRAST says
/// the rule is about the freeze rather than about the move: on the way to the
/// hold point the body is still swinging and keeps its authored motion, at the
/// hold point it is rooted, and after release it has its authored motion back.
#[test]
fn a_frozen_charge_roots_the_body_and_a_released_one_does_not() {
    let (mut app, body) = smash_charge_app();
    press_smash(&mut app, body, true);
    app.update();

    let playback = |app: &App| {
        app.world()
            .entity(body)
            .get::<MovePlayback>()
            .expect("the smash is playing")
            .clone()
    };

    // Held long enough to be sitting on the hold point. `press_smash(.., true)`
    // leaves `melee_held` set, so simply stepping keeps the button down.
    for _ in 0..6 {
        app.update();
    }
    let held = playback(&app);
    assert!(
        held.rooted_by_charge(),
        "the premise: the timeline is frozen at the hold point, t = {}",
        held.t
    );
    assert_eq!(
        held.motion_scale_now(),
        0.0,
        "a body frozen in its charge kept {} of its steering - it can walk while charging",
        held.motion_scale_now()
    );

    // Let go: the swing resumes and the body gets its authored motion back.
    set_frame(&mut app, body, |f| {
        f.set_melee_pressed(false);
        f.set_melee_held(false);
    });
    for _ in 0..3 {
        app.update();
    }
    let released = playback(&app);
    assert!(
        !released.rooted_by_charge(),
        "the charge was released, so nothing should still be rooting the body"
    );
    assert_eq!(
        released.motion_scale_now(),
        released.spec.motion_scale_at(released.t),
        "after release the move's OWN authored motion lock is the only authority again"
    );
}

/// A move reached through another verb plays its plain timeline. Chargeability
/// is a fact about the PRESS, not about the multiplier the move happens to
/// author.
#[test]
fn a_non_smash_use_of_the_same_move_never_charges() {
    let (mut app, body) = smash_charge_app();
    // A forward TILT: same direction, same resolved move (`attack_forward` maps
    // to `fsmash` in this fixture), no smash strength. The stick is deflected
    // PART-WAY — past the directional deadzone, short of the flick threshold —
    // which is exactly how a person throws a tilt.
    set_frame(&mut app, body, |f| {
        f.attack_axis = ae::LocalAxes::new(
            ambition_characters::actor::attack_gesture::TILT_DEFLECTION,
            0.0,
        );
        f.set_melee_pressed(true);
        f.set_melee_held(true);
    });
    app.update();
    let pb = app
        .world()
        .get::<MovePlayback>(body)
        .expect("the tilt started a move");
    assert_eq!(
        pb.spec.id, "fsmash",
        "the fixture meant to reach the SAME move"
    );
    assert!(
        pb.charge.is_none(),
        "a tilt froze its timeline: charge mode is being entered from the \
         multiplier instead of from the gesture"
    );
    // ... and it never freezes.
    set_frame(&mut app, body, |f| f.set_melee_pressed(false));
    // 0.30s of move against 0.016s ticks.
    for _ in 0..25 {
        app.update();
        if app.world().get::<MovePlayback>(body).is_none() {
            return;
        }
    }
    panic!("the un-charged use never finished its timeline");
}

/// A dilated fighter charges as slowly as it swings: the charge spends the
/// owner's proper time, which is the same clock the move's windows advance on.
#[test]
fn charge_accrues_in_the_owners_proper_time() {
    let mut held = Vec::new();
    for scale in [1.0f32, 0.5] {
        let (mut app, body) = smash_charge_app();
        app.world_mut()
            .entity_mut(body)
            .insert(ambition_time::ProperTimeScale(scale));
        press_smash(&mut app, body, true);
        for _ in 0..10 {
            app.update();
        }
        held.push(charge_of(&app, body).held_s);
    }
    assert!(
        held[0] > held[1] * 1.5,
        "a half-speed fighter charged nearly as fast as a normal one \
         ({:?}) — the charge is not on the owner's clock",
        held
    );
}

/// The charge is rollback state, so it must reach the session checksum: two
/// peers whose held smash differs land different damage from the same move.
#[test]
fn the_charge_is_part_of_the_playback_checksum() {
    use ambition_platformer2d_core::snapshot::SnapshotResolve;
    let encode = |pb: &MovePlayback| {
        let mut out = Vec::new();
        pb.encode_ref(&mut out);
        out
    };
    let base = MovePlayback::new(charging_smash(), 1.0)
        .charged_by_gesture(Some(ambition_entity_catalog::ChargeGesture::Smash));
    let mut longer = base.clone();
    longer.charge.as_mut().unwrap().held_s = 0.12;
    let mut released = base.clone();
    released.charge.as_mut().unwrap().released_fraction = Some(0.6);
    assert_ne!(
        encode(&base),
        encode(&longer),
        "how long a smash has been held is invisible to the checksum"
    );
    assert_ne!(
        encode(&base),
        encode(&released),
        "the frozen payoff is invisible to the checksum"
    );
    assert_ne!(
        encode(&base),
        encode(&MovePlayback::new(charging_smash(), 1.0)),
        "whether a use charges at all is invisible to the checksum"
    );
}

// ─────────────────────────────────────────────────────────────────────────────
// Move invulnerability and super armor.
//
// `WindowTag::Invuln` and `WindowTag::Armor` were authoring vocabulary the
// runtime consumed nowhere. What is pinned here is that each becomes a fact the
// EXISTING rule reads — one eligibility gate, one reaction — and that both
// retract when the window closes.
// ─────────────────────────────────────────────────────────────────────────────

/// Invuln over `[0.0, 0.1)`, Armor over `[0.1, 0.2)`, plain after that.
fn defended_move() -> MoveSpec {
    let window = |start_s: f32, end_s: f32, tag: WindowTag| MoveWindow {
        start_s,
        end_s,
        tag,
        volumes: vec![],
        sustain_effect: None,
        motion_scale: 1.0,
    };
    MoveSpec {
        display_name: None,
        id: "defended".to_string(),
        clip: ClipBinding {
            clip: "defended".to_string(),
            fallbacks: vec![],
        },
        duration_s: 0.3,
        windows: vec![
            window(0.0, 0.1, WindowTag::Invuln),
            window(0.1, 0.2, WindowTag::Armor),
        ],
        events: vec![],
        gates: Default::default(),
        start_impulse: None,
        charge_mult: 1.0,
        move_charge: None,
        charge_gesture: ambition_entity_catalog::ChargeGesture::Smash,
        repeat: None,
        landing_lag_s: None,
        autocancel_after_s: None,
        sprite_spin_hz: None,
        equips: None,
        shot_damage: None, beats: None,
        flow: None,
        source_motion: None,
    }
}

fn defense_app() -> (App, Entity) {
    let mut app = App::new();
    app.add_systems(Update, project_move_defense_windows);
    let body = app
        .world_mut()
        .spawn((
            ambition_characters::actor::BodyCombat::default(),
            ambition_characters::actor::BodyHealth::restored(
                ambition_characters::actor::Health::new(100),
                0,
                Default::default(),
            ),
        ))
        .id();
    (app, body)
}

/// ⛔⛤ **THE ARMOR HALF RETURNS THE POLICY, NOT `is_armed()`.** When
/// `BodyCombat::armored: bool` became `ArmorPolicy`, the obvious migration of
/// this helper was `.armor.is_armed()` — and that is WEAKER than what it
/// replaced: `is_armed()` is true for a THRESHOLD policy too, so an authored
/// `Armor` window that lowered to `Damage { .. }` would read as correct here.
/// A bool-shaped fact became a three-valued one and the assertion has to follow
/// it. ⇒ Returning the policy is what lets
/// `the_authored_defensive_windows_answer_for_exactly_their_own_spans` still say
/// SUPER and the threshold test say `Damage`.
fn defense_of(
    app: &App,
    body: Entity,
) -> (bool, ambition_characters::actor::ArmorPolicy) {
    let world = app.world();
    (
        world
            .get::<ambition_characters::actor::BodyHealth>(body)
            .unwrap()
            .health
            .invulnerable
            .holds(ambition_characters::actor::Invulnerability::MOVE),
        world
            .get::<ambition_characters::actor::BodyCombat>(body)
            .unwrap()
            .armor,
    )
}

fn defense_window(start_s: f32, end_s: f32, tag: WindowTag) -> MoveWindow {
    MoveWindow {
        start_s,
        end_s,
        tag,
        volumes: vec![],
        sustain_effect: None,
        motion_scale: 1.0,
    }
}

/// **S0.5: an authored THRESHOLD window reaches the body as a threshold, with
/// its number.**
///
/// ⛔⛤ THE HALF THAT MATTERS IS THE NUMBER. A projection that carried the KIND
/// and dropped the threshold would pass any "is it armoured" check and then
/// absorb — or fail to absorb — every hit, because `absorbs` reads the number
/// and nothing else. So this asserts the whole policy, not that armor is armed.
///
/// ⚠ AND IT GOES THROUGH `project_move_defense_windows`, the production system,
/// rather than calling `MovePlayback::armor_now` — the authoring vocabulary
/// existing is not the same fact as the runtime reading it.
#[test]
fn an_authored_threshold_window_reaches_the_body_with_its_number() {
    use ambition_characters::actor::ArmorPolicy;
    let mut spec = defended_move();
    spec.id = "threshold_defended".to_string();
    spec.windows = vec![defense_window(0.1, 0.2, WindowTag::ArmorUnder { damage: 10 })];

    let (mut app, body) = defense_app();
    app.world_mut()
        .entity_mut(body)
        .insert(MovePlayback::new_at(spec, 1.0, 0.15));
    app.update();
    assert_eq!(
        defense_of(&app, body),
        (false, ArmorPolicy::Damage { breaks_at: 10 }),
        "the authored threshold did not reach the body intact"
    );
}

/// ⛔ WHEN TWO ARMOR WINDOWS OVERLAP, THE STRONGER WINS — not the first
/// authored one.
///
/// Overlapping armor windows are an authoring accident, and resolving one by
/// ORDER would make the same pair behave differently depending on which was
/// written first, which is not a rule anybody could author against.
#[test]
fn overlapping_armour_windows_resolve_to_the_stronger_one() {
    use ambition_characters::actor::ArmorPolicy;
    let mut spec = defended_move();
    spec.id = "doubly_defended".to_string();
    // Threshold FIRST in authored order, so "the stronger wins" and "the first
    // wins" cannot both explain a pass.
    spec.windows = vec![
        defense_window(0.1, 0.2, WindowTag::ArmorUnder { damage: 10 }),
        defense_window(0.1, 0.2, WindowTag::Armor),
    ];

    let (mut app, body) = defense_app();
    app.world_mut()
        .entity_mut(body)
        .insert(MovePlayback::new_at(spec, 1.0, 0.15));
    app.update();
    assert_eq!(defense_of(&app, body), (false, ArmorPolicy::Super));
}

/// Each authored window is in force for exactly its own span, and the body is
/// plain outside both — read off the two facts the rest of combat consults, not
/// off the timeline.
#[test]
fn the_authored_defensive_windows_answer_for_exactly_their_own_spans() {
    let (mut app, body) = defense_app();
    use ambition_characters::actor::ArmorPolicy;
    for (t, expected) in [
        (0.05, (true, ArmorPolicy::None)),
        // ⭐ SUPER, not merely "armed": a plain authored `Armor` window is the
        // compatibility path S0.5's contract preserves by name, and the three
        // shipped armoured moves depend on it meaning exactly what it did.
        (0.15, (false, ArmorPolicy::Super)),
        (0.25, (false, ArmorPolicy::None)),
    ] {
        app.world_mut()
            .entity_mut(body)
            .insert(MovePlayback::new_at(defended_move(), 1.0, t));
        app.update();
        assert_eq!(
            defense_of(&app, body),
            expected,
            "at t = {t} the move's authored windows resolved (invuln, armored) \
             = {:?}",
            defense_of(&app, body)
        );
    }
}

/// ⭐ A grant cleared only when somebody remembers is a grant that never
/// clears. The projection runs for every combat body, move or no move, so the
/// move ENDING is what retracts it.
#[test]
fn a_move_that_ends_takes_its_grants_with_it() {
    let (mut app, body) = defense_app();
    app.world_mut()
        .entity_mut(body)
        .insert(MovePlayback::new_at(defended_move(), 1.0, 0.05));
    app.update();
    assert_eq!(
        defense_of(&app, body),
        (true, ambition_characters::actor::ArmorPolicy::None)
    );

    // The move is over — the component is gone, exactly as
    // `advance_move_playback` leaves it.
    app.world_mut().entity_mut(body).remove::<MovePlayback>();
    app.update();
    assert_eq!(
        defense_of(&app, body),
        (false, ambition_characters::actor::ArmorPolicy::None),
        "a body with no move at all is still holding the last one's \
         intangibility"
    );
}

/// Chargeability, intangibility and armor are per-USE facts of the move that is
/// playing; a body playing an ordinary move is granted nothing.
#[test]
fn an_ordinary_move_grants_neither() {
    let (mut app, body) = defense_app();
    app.world_mut()
        .entity_mut(body)
        .insert(MovePlayback::new(uncancelable("plain"), 1.0));
    app.update();
    assert_eq!(
        defense_of(&app, body),
        (false, ambition_characters::actor::ArmorPolicy::None)
    );
}

// ─────────────────────────────────────────────────────────────────────────────
// The jab chain and the flurry.
//
// Both are authored: a chain is a cancel table read forwards, and a loop is a
// stretch of one move's own timeline. Neither knows a fighter.
// ─────────────────────────────────────────────────────────────────────────────

/// The full production chain INCLUDING the clock, because a chain and a loop
/// are both questions about where the move's own timeline is.
fn playing_app(moveset: MovesetContract) -> (App, Entity) {
    let mut app = App::new();
    app.insert_resource(ambition_characters::actor::character_catalog::CharacterCatalog::empty());
    app.init_resource::<crate::authored_volumes::AuthoredAttackVolumeResolver>();
    app.add_message::<HitEvent>();
    app.add_message::<crate::hitbox::LandedBodyHit>();
    app.add_message::<crate::hitbox::ParriedBodyHit>();
    app.add_message::<crate::guard::DeflectedBodyHit>();
    app.add_message::<ambition_sfx::OwnedSfxMessage>();
    app.add_message::<MoveEventMessage>();
    app.add_message::<ambition_vfx::vfx::VfxInRoom>();
    app.init_resource::<WorldTime>();
    app.world_mut().resource_mut::<WorldTime>().set_sim_dt(0.016);
    app.world_mut().resource_mut::<WorldTime>().set_wall_dt(0.016);
    // ⛔⛔ THE PRODUCTION PHASE GRAPH, NOT A BAG OF SYSTEMS. `combat_schedule`
    // orders `CombatSet::Trigger` — the first three — before
    // `CombatSet::Playback`, which runs `advance_move_playback` and then
    // `apply_special_turn_flicks`. This chain is that order.
    //
    // ⭐ IT IS THE HARNESS'S JOB BECAUSE AN UNORDERED ARM PROVES THE WRONG
    // THING. `apply_special_turn_flicks` used to be added by one test into bare
    // `Update` with no constraint against the chain, so Bevy was free to run the
    // post-press recognizer BEFORE the press that opens its window — and the
    // same-frame Back+Special defect (the press counted a second time as its own
    // post-press flick) was invisible to it for exactly that reason.
    app.add_systems(
        Update,
        (
            resolve_attack_gestures,
            buffer_combat_action_presses,
            trigger_moveset_moves,
            advance_move_playback,
            apply_special_turn_flicks,
        )
            .chain(),
    );
    let body = app
        .world_mut()
        .spawn((
            ae::BodyKinematics { material: Default::default(),
                pos: ae::Vec2::ZERO,
                vel: ae::Vec2::ZERO,
                canonical_size: ae::Vec2::new(16.0, 32.0),
                facing: 1.0,
            },
            ActorFaction::Player,
            ActorMoveset(moveset),
            ActorControl(ambition_characters::actor::control::ActorControlFrame::neutral()),
        ))
        .id();
    app.world_mut()
        .get_mut::<AttackGestureTuning>(body)
        .expect("ActorControl requires the gesture tuning")
        .action_buffer_s = 0.0;
    (app, body)
}

fn chain_link(
    id: &str,
    into: &[&str],
    repeat: Option<ambition_entity_catalog::MoveLoop>,
) -> MoveSpec {
    let mut windows = vec![MoveWindow {
        start_s: 0.0,
        end_s: 0.10,
        tag: WindowTag::Active,
        volumes: vec![],
        sustain_effect: None,
        motion_scale: 1.0,
    }];
    if !into.is_empty() {
        windows.push(MoveWindow {
            start_s: 0.05,
            end_s: 0.30,
            tag: WindowTag::Cancelable {
                into: into.iter().map(|s| (*s).to_string()).collect(),
                condition: ambition_entity_catalog::CancelCondition::Always,
                press: None,
            },
            volumes: vec![],
            sustain_effect: None,
            motion_scale: 1.0,
        });
    }
    MoveSpec {
        display_name: None,
        id: id.to_string(),
        clip: ClipBinding {
            clip: id.to_string(),
            fallbacks: vec![],
        },
        duration_s: 0.30,
        windows,
        events: vec![],
        gates: Default::default(),
        start_impulse: None,
        charge_mult: 1.0,
        move_charge: None,
        charge_gesture: ambition_entity_catalog::ChargeGesture::Smash,
        repeat,
        landing_lag_s: None,
        autocancel_after_s: None,
        sprite_spin_hz: None,
        equips: None,
        shot_damage: None, beats: None,
        flow: None,
        source_motion: None,
    }
}

/// ⭐ A FOLLOW-UP PRESS TAKES THE SUCCESSOR, and the route ends where the
/// authoring stops naming one.
///
/// Every fighter had one jab and it was a full commitment every time, because a
/// second press inside the cancel window resolved to the same verb and
/// restarted jab 1. The window already named where to go; nothing read it
/// forwards.
#[test]
fn a_follow_up_press_walks_the_authored_jab_chain() {
    let moveset = MovesetContract {
        verbs: [(ATTACK_VERB.to_string(), "jab".to_string())]
            .into_iter()
            .collect(),
        moves: vec![
            chain_link("jab", &["jab2"], None),
            chain_link("jab2", &["jab3"], None),
            chain_link("jab3", &[], None),
        ],
    };
    let (mut app, body) = playing_app(moveset);
    for expected in ["jab", "jab2", "jab3"] {
        set_frame(&mut app, body, |f| f.set_melee_pressed(true));
        app.update();
        set_frame(&mut app, body, |f| f.set_melee_pressed(false));
        assert_eq!(
            playing(&app, body).as_deref(),
            Some(expected),
            "the press should have reached {expected}"
        );
        // Into the successor's own cancel window before the next press.
        for _ in 0..4 {
            app.update();
        }
    }
    // jab3 names nobody: the route is over and a fourth press restarts it.
    set_frame(&mut app, body, |f| f.set_melee_pressed(true));
    app.update();
    assert_eq!(
        playing(&app, body).as_deref(),
        Some("jab3"),
        "a move that nominates no successor should refuse the press outright, \
         not walk somewhere the author never named"
    );
}

/// ⭐⭐ A HELD BUTTON WALKS THE STRING, WITH ONE PRESS AND NO MASH.
///
/// The genre's own input for continuing a jab: hold Attack and the string
/// advances. It matters more than taste here because it is the input this
/// game's BODIES produce. `MovePlayback`'s other two sustained mechanics both
/// read `ResolvedAttackGesture::held` — the smash charge waits on it, the flurry
/// loop repeats on it — and the chain read the press EDGE alone. Measured
/// 2026-08-23 over a 90-second George mirror: the two fighter brains hold Attack
/// for 960 body-ticks and produce ONE fresh neutral jab press in the whole
/// match, and the trace of that single jab shows `held: None` on every tick
/// after the one it started on. The chain's only entrance was an input nobody
/// gives.
#[test]
fn a_held_button_walks_the_string_with_no_second_press() {
    let moveset = MovesetContract {
        verbs: [(ATTACK_VERB.to_string(), "jab".to_string())]
            .into_iter()
            .collect(),
        moves: vec![
            chain_link("jab", &["jab2"], None),
            chain_link("jab2", &["jab3"], None),
            chain_link("jab3", &[], None),
        ],
    };
    let (mut app, body) = playing_app(moveset);
    // ONE press, then the button simply stays down.
    set_frame(&mut app, body, |f| {
        f.set_melee_pressed(true);
        f.set_melee_held(true);
    });
    app.update();
    set_frame(&mut app, body, |f| {
        f.set_melee_pressed(false);
        f.set_melee_held(true);
    });
    let mut walked = vec![playing(&app, body).unwrap_or_default()];
    for _ in 0..24 {
        app.update();
        if let Some(id) = playing(&app, body) {
            if walked.last() != Some(&id) {
                walked.push(id);
            }
        }
    }
    assert_eq!(
        walked,
        vec!["jab".to_string(), "jab2".to_string(), "jab3".to_string()],
        "a held button should walk the authored string; it played {walked:?}"
    );
}

#[test]
fn a_held_forward_attack_repeats_its_authored_branch() {
    let with_forward = |id, neutral, forward: &str| {
        let mut step = chain_link(id, &[neutral], None);
        let mut branch = step.windows[1].clone();
        branch.tag = WindowTag::Cancelable {
            into: vec![forward.into()],
            condition: ambition_entity_catalog::CancelCondition::Always,
            press: Some(AttackDir::Forward),
        };
        step.windows.push(branch);
        step
    };
    let (mut app, body) = playing_app(MovesetContract {
        verbs: [
            (ATTACK_VERB.to_string(), "rise".to_string()),
            ("attack_forward".to_string(), "rise".to_string()),
        ]
        .into_iter()
        .collect(),
        moves: vec![
            with_forward("rise", "fall", "fall"),
            with_forward("fall", "thrust", "rise"),
            chain_link("thrust", &[], None),
        ],
    });
    set_frame(&mut app, body, |f| {
        f.attack_axis = ae::LocalAxes::new(0.5, 0.0);
        f.set_melee_pressed(true);
        f.set_melee_held(true);
    });
    app.update();
    let mut walked = vec![playing(&app, body).expect("forward starts the rise")];
    set_frame(&mut app, body, |f| f.set_melee_pressed(false));
    for _ in 0..24 {
        app.update();
        if let Some(id) = playing(&app, body) {
            if walked.last() != Some(&id) {
                walked.push(id);
            }
        }
    }
    assert!(walked.starts_with(&["rise".into(), "fall".into(), "rise".into(), "fall".into()]));
    assert!(!walked.iter().any(|id| id == "thrust"));
    set_frame(&mut app, body, |f| f.set_melee_held(false));
    for _ in 0..30 {
        app.update();
    }
    assert_eq!(playing(&app, body), None);
}

/// ⭐ A STRING BRANCHES BY THE STICK. A cancel window authored for a
/// direction (`Cancelable::press`) names the step a press aimed that way
/// takes, ahead of the tilt the press would otherwise play. A neutral press
/// still takes the undirected step, and a direction the window has no branch
/// for plays its own tilt.
#[test]
fn a_directed_press_takes_the_branch_its_window_names() {
    let mut first = chain_link("arc", &["level", "any_attack"], None);
    first.windows.push(MoveWindow {
        start_s: 0.05,
        end_s: 0.30,
        tag: WindowTag::Cancelable {
            into: vec!["rise".to_string()],
            condition: ambition_entity_catalog::CancelCondition::Always,
            press: Some(AttackDir::Up),
        },
        volumes: vec![],
        sustain_effect: None,
        motion_scale: 1.0,
    });
    let moveset = MovesetContract {
        verbs: [
            (ATTACK_VERB.to_string(), "arc".to_string()),
            ("attack_up".to_string(), "up_tilt".to_string()),
            ("attack_down".to_string(), "down_tilt".to_string()),
        ]
        .into_iter()
        .collect(),
        moves: vec![
            first,
            chain_link("level", &[], None),
            chain_link("rise", &[], None),
            chain_link("up_tilt", &[], None),
            chain_link("down_tilt", &[], None),
        ],
    };
    let second_step = |axis: ae::LocalAxes| {
        let (mut app, body) = playing_app(moveset.clone());
        set_frame(&mut app, body, |f| f.set_melee_pressed(true));
        app.update();
        assert_eq!(playing(&app, body).as_deref(), Some("arc"), "premise: the first step");
        // Half deflection: enough to name a direction, short of a flick, so
        // the press is a tilt and not a smash.
        set_frame(&mut app, body, |f| {
            f.set_melee_pressed(false);
            f.attack_axis = axis;
        });
        for _ in 0..4 {
            app.update();
        }
        set_frame(&mut app, body, |f| {
            f.set_melee_pressed(true);
            f.attack_axis = axis;
        });
        app.update();
        playing(&app, body)
    };
    assert_eq!(second_step(ae::LocalAxes::new(0.0, -0.5)).as_deref(), Some("rise"), "up takes the up branch");
    assert_eq!(second_step(ae::LocalAxes::ZERO).as_deref(), Some("level"), "neutral takes the undirected step");
    assert_eq!(second_step(ae::LocalAxes::new(0.0, 0.5)).as_deref(), Some("down_tilt"), "a direction with no branch plays its tilt");
}

/// ⛔ AND A HOLD MAY NOT START ONE. The sustain continues what is already
/// playing and nothing else — a held button that could open a move would turn
/// every fighter into an auto-attacker the moment somebody rested a thumb.
#[test]
fn a_held_button_never_starts_a_move_by_itself() {
    let moveset = MovesetContract {
        verbs: [(ATTACK_VERB.to_string(), "jab".to_string())]
            .into_iter()
            .collect(),
        moves: vec![
            chain_link("jab", &["jab2"], None),
            chain_link("jab2", &[], None),
        ],
    };
    let (mut app, body) = playing_app(moveset);
    set_frame(&mut app, body, |f| f.set_melee_held(true));
    for _ in 0..20 {
        app.update();
    }
    assert_eq!(
        playing(&app, body),
        None,
        "a held button with nothing playing started a move"
    );
}

/// ⛔⛔ A HOLD REACHES A SUCCESSOR BY MOVE ID, NEVER BY VERB.
///
/// A cancel window's `into` list mixes two things: MOVE IDS, which are the rest
/// of a string, and VERB NAMES, which are a ROUTE into another part of the
/// vocabulary. George Boo'l's jab names `smash` and `special` — his one way from
/// his fast half to his slow half, bought by connecting. A route is a deliberate
/// DIRECTED press; if a hold could take one, resting on the button after a jab
/// would throw a smash.
#[test]
fn a_hold_cannot_buy_a_route_named_by_verb() {
    let moveset = MovesetContract {
        verbs: [
            (ATTACK_VERB.to_string(), "jab".to_string()),
            (SMASH_VERB.to_string(), "smash_forward".to_string()),
        ]
        .into_iter()
        .collect(),
        // The window names the VERB, exactly as George's does.
        moves: vec![
            chain_link("jab", &["smash"], None),
            chain_link("smash_forward", &[], None),
        ],
    };
    let (mut app, body) = playing_app(moveset);
    set_frame(&mut app, body, |f| {
        f.set_melee_pressed(true);
        f.set_melee_held(true);
    });
    app.update();
    set_frame(&mut app, body, |f| {
        f.set_melee_pressed(false);
        f.set_melee_held(true);
    });
    for _ in 0..12 {
        app.update();
        assert_ne!(
            playing(&app, body).as_deref(),
            Some("smash_forward"),
            "a held button bought a verb-named route"
        );
    }
}

/// A move that nominates nothing chains nowhere — the press restarts it exactly
/// as it always did.
#[test]
fn a_move_with_no_named_successor_still_restarts() {
    let moveset = MovesetContract {
        verbs: [(ATTACK_VERB.to_string(), "jab".to_string())]
            .into_iter()
            .collect(),
        // Cancelable into ITSELF: the pre-chain authoring, which must keep
        // meaning "press again and throw it again".
        moves: vec![chain_link("jab", &["jab"], None)],
    };
    let (mut app, body) = playing_app(moveset);
    set_frame(&mut app, body, |f| f.set_melee_pressed(true));
    app.update();
    set_frame(&mut app, body, |f| f.set_melee_pressed(false));
    for _ in 0..4 {
        app.update();
    }
    let t_before = app.world().get::<MovePlayback>(body).unwrap().t;
    set_frame(&mut app, body, |f| f.set_melee_pressed(true));
    app.update();
    let pb = app.world().get::<MovePlayback>(body).unwrap();
    assert_eq!(pb.spec.id, "jab");
    assert!(
        pb.t < t_before,
        "a self-naming cancel window stopped restarting its own move"
    );
}

/// ⭐ THE FLURRY LOOPS WHILE THE BUTTON IS DOWN and leaves on the release, into
/// whatever the move authors after the loop — one timeline, not a second move.
#[test]
fn a_held_flurry_repeats_its_authored_window_and_exits_on_release() {
    let looped = ambition_entity_catalog::MoveLoop {
        from_s: 0.02,
        to_s: 0.08,
        max_s: 1.0,
    };
    let moveset = MovesetContract {
        verbs: [(ATTACK_VERB.to_string(), "rapid".to_string())]
            .into_iter()
            .collect(),
        moves: vec![chain_link("rapid", &[], Some(looped))],
    };
    let (mut app, body) = playing_app(moveset);
    set_frame(&mut app, body, |f| {
        f.set_melee_pressed(true);
        f.set_melee_held(true);
    });
    app.update();
    set_frame(&mut app, body, |f| f.set_melee_pressed(false));
    // Well past `to_s`, and past the move's own duration: only the loop can
    // keep it alive this long.
    for _ in 0..30 {
        app.update();
    }
    let pb = app
        .world()
        .get::<MovePlayback>(body)
        .expect("the held flurry ended while the button was still down");
    assert!(
        pb.t < looped.to_s + 1e-3,
        "the clock ran past the loop's end while held (t = {})",
        pb.t
    );
    assert!(pb.looped_s > 0.0, "no lap was ever counted");

    // Let go: the move leaves the loop and finishes.
    set_frame(&mut app, body, |f| {
        f.set_melee_held(false);
        f.set_melee_released(true);
    });
    for _ in 0..30 {
        app.update();
        if app.world().get::<MovePlayback>(body).is_none() {
            return;
        }
    }
    panic!("the flurry never left its loop after the button came up");
}

/// A press in the finisher does not send the move back into the loop it left.
/// The clock past the loop's end was read as a crossing on every tick.
#[test]
fn a_press_in_the_finisher_does_not_go_back_into_the_loop() {
    let looped = ambition_entity_catalog::MoveLoop { from_s: 0.02, to_s: 0.08, max_s: 1.0 };
    let moveset = MovesetContract {
        verbs: [(ATTACK_VERB.to_string(), "rapid".to_string())].into_iter().collect(),
        moves: vec![chain_link("rapid", &[], Some(looped))],
    };
    let (mut app, body) = playing_app(moveset);
    set_frame(&mut app, body, |f| {
        f.set_melee_pressed(true);
        f.set_melee_held(true);
    });
    app.update();
    set_frame(&mut app, body, |f| {
        f.set_melee_pressed(false);
        f.set_melee_held(false);
        f.set_melee_released(true);
    });
    let clock = |app: &App| app.world().get::<MovePlayback>(body).map(|pb| (pb.t, pb.looped_s));
    let mut out = None;
    for _ in 0..30 {
        app.update();
        out = clock(&app).filter(|(t, _)| *t > looped.to_s);
        if out.is_some() {
            break;
        }
    }
    let (left_at, laps) = out.expect("the released flurry reaches its finisher");
    set_frame(&mut app, body, |f| {
        f.set_melee_released(false);
        f.set_melee_pressed(true);
        f.set_melee_held(true);
    });
    app.update();
    if let Some((t, looped_s)) = clock(&app) {
        assert!(t > left_at, "the press sent the clock from {left_at} back to {t}");
        assert_eq!(looped_s, laps, "a lap was counted after the loop ended");
    }
}

/// The other exit, and the reason it exists: a held button is not a stall.
#[test]
fn a_flurry_held_forever_still_ends() {
    let looped = ambition_entity_catalog::MoveLoop {
        from_s: 0.02,
        to_s: 0.08,
        max_s: 0.20,
    };
    let moveset = MovesetContract {
        verbs: [(ATTACK_VERB.to_string(), "rapid".to_string())]
            .into_iter()
            .collect(),
        moves: vec![chain_link("rapid", &[], Some(looped))],
    };
    let (mut app, body) = playing_app(moveset);
    set_frame(&mut app, body, |f| {
        f.set_melee_pressed(true);
        f.set_melee_held(true);
    });
    app.update();
    set_frame(&mut app, body, |f| f.set_melee_pressed(false));
    for _ in 0..90 {
        app.update();
        if app.world().get::<MovePlayback>(body).is_none() {
            return;
        }
    }
    panic!("a flurry held past its authored maximum never ended, so holding the button is a stall");
}

// ─────────────────────────────────────────────────────────────────────────────
// Sweetspot and sourspot.
//
// One move, two authored volumes, and a victim that must take exactly one of
// them — the one the author wrote first.
// ─────────────────────────────────────────────────────────────────────────────

/// A move whose Active window authors `volumes` in the given order.
fn two_spot_move(id: &str, volumes: Vec<HitVolume>) -> MoveSpec {
    let mut spec = uncancelable(id);
    spec.duration_s = 0.3;
    spec.windows = vec![MoveWindow {
        start_s: 0.0,
        end_s: 0.2,
        tag: WindowTag::Active,
        volumes,
        sustain_effect: None,
        motion_scale: 1.0,
    }];
    spec
}

fn spot(offset: (f32, f32), damage: i32) -> HitVolume {
    HitVolume { status: None,
        depicted_by_owner: false,
        properties: Default::default(),
        hit_sfx: None,
        shape: ambition_entity_catalog::VolumeShape::Rect {
            offset,
            half_extents: (30.0, 30.0),
        },
        damage,
        knockback: 100.0,
        knockback_growth: None,
        launch_dir: None,
        on_hit: None,
        vfx: None,
        geometry: ambition_entity_catalog::VolumeGeometry::Moveset,
        reaction: None,
        guard: Default::default(),
    }
}

/// The full chain plus damage resolution, with one victim standing where BOTH
/// volumes reach it.
fn two_spot_app(volumes: Vec<HitVolume>) -> (App, Entity) {
    let moveset = MovesetContract {
        verbs: [(ATTACK_VERB.to_string(), "two_spots".to_string())]
            .into_iter()
            .collect(),
        moves: vec![two_spot_move("two_spots", volumes)],
    };
    let (mut app, body) = playing_app(moveset);
    app.init_resource::<Captured>();
    app.add_systems(
        Update,
        (apply_hitbox_damage, capture)
            .chain()
            .after(advance_move_playback),
    );
    app.world_mut().spawn((
        ActorFaction::Enemy,
        // ⚠ PLACED IN THE SPACE THE VOLUMES ACTUALLY OCCUPY. The strike road
        // standing at an AUTHORED coordinate is not where the fixture thinks it
        // is. Deriving the placement keeps the premise — this body is inside
        // these spots — true at any value of the knob.
        ae::CenteredAabb::from_center_size(
            ae::Vec2::new(24.0, 0.0),
            ae::Vec2::new(20.0, 40.0),
        ),
        ambition_platformer2d_core::BodyMotionFacts::default(),
        ambition_platformer2d_core::BodyShieldState::default(),
        ambition_characters::actor::BodyCombat::default(),
        ambition_characters::actor::BodyHealth::restored(
            ambition_characters::actor::Health::new(100),
            0,
            Default::default(),
        ),
    ));
    (app, body)
}

fn swing_and_collect(app: &mut App, body: Entity) -> Vec<i32> {
    set_frame(app, body, |f| f.set_melee_pressed(true));
    app.update();
    set_frame(app, body, |f| f.set_melee_pressed(false));
    for _ in 0..12 {
        app.update();
    }
    app.world()
        .resource::<Captured>()
        .hits
        .iter()
        .filter(|h| matches!(h.target, crate::events::HitTarget::Body(_)))
        .map(|h| h.damage)
        .collect()
}

/// ⭐ ONE SWING IS ONE HIT, and it is the volume the author wrote first.
///
/// Measured before this rule existed: a single press with a tip and a base
/// overlapping one body produced TWO damage events and two knockbacks, 15 then
/// 4. A move with a good and a bad way to land it read as "land it twice",
/// which is what made the sweetspot vocabulary unusable rather than merely
/// missing.
#[test]
fn a_body_reached_by_both_spots_takes_only_the_first_authored_one() {
    let (mut app, body) = two_spot_app(vec![spot((20.0, 0.0), 15), spot((22.0, 0.0), 4)]);
    assert_eq!(
        swing_and_collect(&mut app, body),
        vec![15],
        "one swing landed more than one of its own volumes on one body"
    );
}

/// The order is the AUTHORING, not the damage: reverse the list and the weak
/// one wins, because an author who writes the base first meant the base.
#[test]
fn reversing_the_authored_order_reverses_which_spot_lands() {
    let (mut app, body) = two_spot_app(vec![spot((22.0, 0.0), 4), spot((20.0, 0.0), 15)]);
    assert_eq!(
        swing_and_collect(&mut app, body),
        vec![4],
        "the arbitration is picking by damage or by query order rather than by \
         the order the move lists its volumes in"
    );
}

/// ⛔ AND A MOVE THAT IS GENUINELY MULTI-HIT IS UNTOUCHED. Volumes that do not
/// overlap the same body still each land: the rule stands down a loser only
/// where a better-ranked sibling actually REACHES the victim, so a drill whose
/// two boxes cover different bodies is not quietly halved.
#[test]
fn volumes_that_do_not_both_reach_the_body_both_still_land() {
    let (mut app, body) = two_spot_app(vec![spot((20.0, 0.0), 15), spot((400.0, 0.0), 4)]);
    // A SECOND body, standing in the far volume and nowhere near the near one.
    app.world_mut().spawn((
        ActorFaction::Enemy,
        // Same derivation as the near body: the FAR spot is authored at 400 and
        // placed at 400 * the knob.
        ae::CenteredAabb::from_center_size(
            ae::Vec2::new(400.0, 0.0),
            ae::Vec2::new(20.0, 40.0),
        ),
        ambition_platformer2d_core::BodyMotionFacts::default(),
        ambition_platformer2d_core::BodyShieldState::default(),
        ambition_characters::actor::BodyCombat::default(),
        ambition_characters::actor::BodyHealth::restored(
            ambition_characters::actor::Health::new(100),
            0,
            Default::default(),
        ),
    ));
    let mut landed = swing_and_collect(&mut app, body);
    landed.sort_unstable();
    assert_eq!(
        landed,
        vec![4, 15],
        "each body should take the one volume that reaches IT — the rule is \
         standing a volume down globally instead of per victim"
    );
}

// ─────────────────────────────────────────────────────────────────────────────
// THE STRIKE PULSE — one continuous Active interval, one per-victim ledger.
//
// ⭐⭐ The sweetspot arbitration resolves a TIE: which of two volumes takes a
// body reached by BOTH on one tick. That is not "one swing lands once", and the
// tests above cannot tell the two apart because they stand the victim where
// both volumes overlap at once. These stand it where only ONE reaches, and move
// it.
// ─────────────────────────────────────────────────────────────────────────────

/// A narrow spot, so a body can be inside one and outside its sibling.
fn narrow_spot(offset: (f32, f32), damage: i32) -> HitVolume {
    HitVolume { status: None,
        depicted_by_owner: false,
        properties: Default::default(),
        hit_sfx: None,
        shape: ambition_entity_catalog::VolumeShape::Rect {
            offset,
            half_extents: (8.0, 30.0),
        },
        damage,
        knockback: 100.0,
        knockback_growth: None,
        launch_dir: None,
        on_hit: None,
        vfx: None,
        geometry: ambition_entity_catalog::VolumeGeometry::Moveset,
        reaction: None,
        guard: Default::default(),
    }
}

/// The two-spot chain with the victim's position under the caller's control,
/// and a move whose Active stretch is authored by the caller.
fn pulse_app(spec: MoveSpec, victim_x: f32) -> (App, Entity, Entity) {
    let moveset = MovesetContract {
        verbs: [(ATTACK_VERB.to_string(), spec.id.clone())]
            .into_iter()
            .collect(),
        moves: vec![spec],
    };
    let (mut app, body) = playing_app(moveset);
    app.init_resource::<Captured>();
    app.add_systems(
        Update,
        (apply_hitbox_damage, capture)
            .chain()
            .after(advance_move_playback),
    );
    let victim = app
        .world_mut()
        .spawn((
            ActorFaction::Enemy,
            ae::CenteredAabb::from_center_size(
                ae::Vec2::new(victim_x, 0.0),
                ae::Vec2::new(8.0, 40.0),
            ),
            ambition_platformer2d_core::BodyMotionFacts::default(),
            ambition_platformer2d_core::BodyShieldState::default(),
            ambition_characters::actor::BodyCombat::default(),
            ambition_characters::actor::BodyHealth::restored(
                ambition_characters::actor::Health::new(100),
                0,
                Default::default(),
            ),
        ))
        .id();
    (app, body, victim)
}

fn stand_at(app: &mut App, victim: Entity, x: f32) {
    let mut aabb = app
        .world_mut()
        .get_mut::<ae::CenteredAabb>(victim)
        .expect("the victim publishes a footprint");
    aabb.center = ae::Vec2::new(x, 0.0);
}

/// Swing, then walk the victim through `stations` — one tick each.
fn swing_across(app: &mut App, body: Entity, victim: Entity, stations: &[f32]) -> Vec<i32> {
    set_frame(app, body, |f| f.set_melee_pressed(true));
    app.update();
    set_frame(app, body, |f| f.set_melee_pressed(false));
    for x in stations {
        // Authored coordinates in, effective space out — see `pulse_app`.
        stand_at(app, victim, *x);
        app.update();
    }
    for _ in 0..12 {
        app.update();
    }
    app.world()
        .resource::<Captured>()
        .hits
        .iter()
        .filter(|h| matches!(h.target, crate::events::HitTarget::Body(_)))
        .map(|h| h.damage)
        .collect()
}

/// A move whose Active stretch is TWO CONTIGUOUS windows with DIFFERENT volume
/// counts and orders — the case the by-index handoff could not express.
fn two_keyframe_move(id: &str, first: Vec<HitVolume>, second: Vec<HitVolume>) -> MoveSpec {
    let mut spec = uncancelable(id);
    spec.duration_s = 0.4;
    spec.windows = vec![
        MoveWindow {
            start_s: 0.0,
            end_s: 0.05,
            tag: WindowTag::Active,
            volumes: first,
            sustain_effect: None,
            motion_scale: 1.0,
        },
        MoveWindow {
            start_s: 0.05,
            end_s: 0.25,
            tag: WindowTag::Active,
            volumes: second,
            sustain_effect: None,
            motion_scale: 1.0,
        },
    ];
    spec
}

/// ⭐⭐ SOUR THEN SWEET IS ONE HIT.
///
/// The victim is struck by the far volume on one tick and steps into the near
/// one on the next. Before the pulse ledger the near volume's OWN ledger was
/// empty and no sibling reached the body at that instant, so the same swing
/// landed a second time for a second damage and a second knockback.
#[test]
fn stepping_from_the_sour_spot_into_the_sweet_one_is_still_one_hit() {
    let (mut app, body, victim) = pulse_app(
        two_spot_move(
            "two_spots",
            vec![narrow_spot((0.0, 0.0), 15), narrow_spot((60.0, 0.0), 4)],
        ),
        60.0,
    );
    assert_eq!(
        swing_across(&mut app, body, victim, &[60.0, 60.0, 0.0, 0.0]),
        vec![4],
        "one swing landed twice across ticks: the sour spot, then the sweet one"
    );
}

/// ⭐⭐ AND SWEET THEN SOUR, which is the same defect the other way round and
/// would survive a fix that only remembered the BEST hit.
#[test]
fn stepping_from_the_sweet_spot_into_the_sour_one_is_still_one_hit() {
    let (mut app, body, victim) = pulse_app(
        two_spot_move(
            "two_spots",
            vec![narrow_spot((0.0, 0.0), 15), narrow_spot((60.0, 0.0), 4)],
        ),
        0.0,
    );
    assert_eq!(
        swing_across(&mut app, body, victim, &[0.0, 0.0, 60.0, 60.0]),
        vec![15],
        "one swing landed twice across ticks: the sweet spot, then the sour one"
    );
}

/// ⛔⛔ AND ACROSS A KEYFRAME THAT CHANGES THE VOLUME COUNT AND ORDER.
///
/// The predecessor handed a closing window's ledgers to the next one BY VOLUME
/// INDEX — "volume `v` hands to volume `v`" — so a swing that authors one
/// volume in its first keyframe and two in its second gave the first's memory to
/// whichever volume happened to be written first, and the other started empty.
/// The pulse owns the ledger, so the ordinal cannot matter.
#[test]
fn a_keyframe_that_changes_its_volumes_does_not_reset_the_pulse() {
    let (mut app, body, victim) = pulse_app(
        two_keyframe_move(
            "two_keyframes",
            // One volume, far out.
            vec![narrow_spot((60.0, 0.0), 4)],
            // Two volumes, near one FIRST — so index 0 is a different volume in
            // the second keyframe than it was in the first.
            vec![narrow_spot((0.0, 0.0), 15), narrow_spot((60.0, 0.0), 4)],
        ),
        60.0,
    );
    assert_eq!(
        swing_across(&mut app, body, victim, &[60.0, 0.0, 0.0, 0.0]),
        vec![4],
        "the pulse's ledger did not survive a keyframe whose volume list changed \
         shape, so the swing landed again out of the new window"
    );
}

/// ⭐ AND A REAL GAP EARNS A SECOND HIT, which is what a multi-hit IS.
///
/// the poison for all three above: a fix that simply never let a move
/// hit twice would pass them and delete the drill, the rapid jab and every
/// pulsing move in the genre.
#[test]
fn a_gap_in_active_time_starts_a_new_pulse_and_hits_again() {
    let mut spec = uncancelable("two_pulses");
    spec.duration_s = 0.5;
    spec.windows = vec![
        MoveWindow {
            start_s: 0.0,
            end_s: 0.05,
            tag: WindowTag::Active,
            volumes: vec![narrow_spot((0.0, 0.0), 15)],
            sustain_effect: None,
            motion_scale: 1.0,
        },
        // THE GAP: no Active coverage between 0.05 and 0.20.
        MoveWindow {
            start_s: 0.20,
            end_s: 0.35,
            tag: WindowTag::Active,
            volumes: vec![narrow_spot((0.0, 0.0), 15)],
            sustain_effect: None,
            motion_scale: 1.0,
        },
    ];
    let (mut app, body, victim) = pulse_app(spec, 0.0);
    assert_eq!(
        swing_across(&mut app, body, victim, &[0.0, 0.0, 0.0, 0.0]),
        vec![15, 15],
        "a move whose Active stretch has a GAP in it is a multi-hit, and its \
         second pulse must reach a body its first already hit"
    );
}

/// ⭐⭐ D196: A BUFFERED SPECIAL IS REPLAYED VERBATIM, NOT RE-READ OFF THE STICK.
///
/// ⛔⛔ `BodyActionBuffer::special` was a bare TIMER while the attack slot beside
/// it carried a whole intent, and the buffer's own doc already said why that is
/// wrong: *"a buffered press must be replayed verbatim rather than reinterpreted
/// from the live stick later."* Replay called `attack_dir_from_axis` on the LIVE
/// frame, so:
///
/// ```text
///   press Up+Special while the action is refused  -> buffered
///   let the stick centre                          -> the axis is Neutral now
///   the refusal lifts                             -> a NEUTRAL special comes out
/// ```
///
/// Out of shield it was worse: the out-of-shield rule asks whether the press
/// RISES, so a buffered up-special replayed off a centred stick no longer even
/// QUALIFIED as one.
#[test]
fn a_buffered_up_special_replays_as_an_up_special_after_the_stick_centres() {
    let make = |id: &str, duration_s: f32| MoveSpec {
        display_name: None,
        id: id.to_string(),
        clip: ClipBinding {
            clip: id.to_string(),
            fallbacks: vec![],
        },
        duration_s,
        windows: vec![],
        events: vec![],
        gates: Default::default(),
        start_impulse: None,
        charge_mult: 1.0,
        move_charge: None,
        charge_gesture: ambition_entity_catalog::ChargeGesture::Smash,
        repeat: None,
        landing_lag_s: None,
        autocancel_after_s: None,
        sprite_spin_hz: None,
        equips: None,
        shot_damage: None, beats: None,
        flow: None,
        source_motion: None,
    };
    let moveset = MovesetContract {
        verbs: std::collections::BTreeMap::from([
            (ATTACK_VERB.to_string(), "jab".to_string()),
            (SPECIAL_VERB.to_string(), "neutral_special".to_string()),
            ("special_up".to_string(), "up_special".to_string()),
        ]),
        moves: vec![
            make("jab", 0.05),
            make("neutral_special", 0.3),
            make("up_special", 0.3),
        ],
    };
    let (mut app, body) = playing_app(moveset);
    // A real leniency window, so the refused press survives to be replayed.
    app.world_mut()
        .get_mut::<AttackGestureTuning>(body)
        .expect("ActorControl requires the gesture tuning")
        .action_buffer_s = 0.20;

    // The body commits to a jab, so the special below is REFUSED rather than
    // accepted — a move is playing and it authors no cancel window.
    set_frame(&mut app, body, |f| f.set_melee_pressed(true));
    app.update();
    assert_eq!(
        app.world()
            .get::<MovePlayback>(body)
            .map(|pb| pb.spec.id.clone()),
        Some("jab".to_string()),
        "the fixture never started the move that refuses the special"
    );

    // UP + SPECIAL, into the refusal. `-y` is up: the axis is gravity-relative.
    set_frame(&mut app, body, |f| {
        f.set_melee_pressed(false);
        f.set_special_pressed(true);
        f.attack_axis = ae::LocalAxes::new(0.0, -1.0);
        f.locomotion = ae::LocalAxes::new(-0.4, -0.8);
    });
    app.update();
    assert_eq!(
        app.world()
            .get::<MovePlayback>(body)
            .map(|pb| pb.spec.id.clone()),
        Some("jab".to_string()),
        "the special was ACCEPTED during the jab, so this fixture never exercised \
         the buffer at all"
    );

    // The stick centres and the button comes up. Everything the replay could
    // read off the live frame now says NEUTRAL.
    set_frame(&mut app, body, |f| {
        f.set_special_pressed(false);
        f.attack_axis = ae::LocalAxes::ZERO;
        f.locomotion = ae::LocalAxes::ZERO;
    });
    for _ in 0..6 {
        app.update();
        if app
            .world()
            .get::<MovePlayback>(body)
            .is_some_and(|pb| pb.spec.id != "jab")
        {
            break;
        }
    }

    assert_eq!(
        app.world()
            .get::<MovePlayback>(body)
            .map(|pb| (pb.spec.id.as_str(), pb.aimed_stick)),
        Some(("up_special", Some(ae::Vec2::new(-0.4, -0.8)))),
        "the buffered special keeps the direction and aim from the press"
    );
}

/// ⛔⛔ A USE THAT NEVER ENTERED CHARGE MODE PAYS NOTHING, at every instant a
/// strike could spawn.
///
/// The deleted road read `charge_mult` against how far the clock had run
/// through the leading Startup window. That sounds like a partial payoff and is
/// not one: a strike volume only spawns INSIDE an Active window, Active begins
/// where that Startup window ends, and the fraction clamps — so the timeline
/// reading was the FULL multiplier on every hit of every non-charging use.
///
/// ⭐ THE ASSERTION SWEEPS THE ACTIVE WINDOW rather than sampling `t = 0`,
/// which is the sample that made the old road look like an interpolation.
#[test]
fn a_move_used_without_the_smash_gesture_lands_at_unit_scale() {
    let spec = charging_smash();
    assert!(
        spec.charge_mult > 1.0,
        "the fixture authors no payoff, so this cannot observe one being denied"
    );
    let mut pb = MovePlayback::new(spec, 1.0).charged_by_gesture(None);
    let mut sampled = 0;
    while !pb.finished() {
        assert_eq!(
            pb.charge_scale(),
            1.0,
            "a use that never charged is paying the smash multiplier at t={}",
            pb.t
        );
        sampled += 1;
        pb.t += 1.0 / 60.0;
    }
    assert!(
        sampled > 1,
        "the sweep never advanced, so it proved nothing"
    );
}

/// The other direction, or the fix above would just have deleted the payoff:
/// a real smash gesture held to full still pays the whole multiplier.
#[test]
fn a_held_smash_gesture_still_pays_its_multiplier() {
    let mut pb = MovePlayback::new(charging_smash(), 1.0)
        .charged_by_gesture(Some(ambition_entity_catalog::ChargeGesture::Smash));
    let charge = pb
        .charge
        .expect("the fixture authors a policy, so a smash charges");
    assert_eq!(pb.charge_scale(), 1.0, "an untouched charge is a tap");
    pb.charge = Some({
        let mut full = charge;
        full.held_s = CHARGE_MAX_HOLD_S;
        full
    });
    assert!(
        (pb.charge_scale() - CHARGE_MULT).abs() < 1e-6,
        "a fully held smash no longer pays: {}",
        pb.charge_scale()
    );
}

/// ⛔⛔ A HELD CHARGE HAS NO LIVE STRIKE, ON EVERY HELD TICK — and the strike
/// appears only on release, on entering Active.
///
/// The defect this pins was structural rather than authored: the derived hold
/// point came from the leading Startup window's `end_s`, ordinary smash
/// authoring lays Active directly against Startup, and Active membership is
/// `start_s <= t < end_s`. So the freeze landed on the FIRST ACTIVE INSTANT and
/// a fighter could stand in a charge with a live hitbox already spawned, for as
/// long as it liked.
///
/// ⭐ IT HOLDS THE BUTTON THE WAY A HAND DOES. `ResolvedAttackGesture::held` is
/// what the playback reads to keep charging, so this fixture writes that and
/// then CLEARS it — a charge released by a real release, not by a field poked
/// to its maximum.
///
/// ⭐ AND IT DOES NOT TRUST THE AUTHORING: the move lays its Active window flush
/// against its Startup, which is the shape that produced the bug, so a hold
/// point drifting back to the window edge fails here rather than being hidden
/// by a fixture that left a gap.
#[test]
fn a_held_charge_has_no_live_strike_and_releases_into_one() {
    use ambition_characters::actor::attack_gesture::{AttackGestureIntent, ResolvedAttackGesture};

    let spec = charging_smash();
    let startup_end = spec
        .windows
        .iter()
        .find(|w| matches!(w.tag, ambition_entity_catalog::WindowTag::Startup))
        .map(|w| w.end_s)
        .expect("the fixture authors a windup");
    let first_active = spec
        .windows
        .iter()
        .filter(|w| matches!(w.tag, ambition_entity_catalog::WindowTag::Active))
        .map(|w| w.start_s)
        .fold(f32::MAX, f32::min);
    assert_eq!(
        startup_end, first_active,
        "the fixture leaves a gap between windup and strike, so it cannot \
         observe a freeze landing inside one"
    );

    let (mut app, _victim) = app_with_victim();
    let attacker = spawn_attacker(
        &mut app,
        ae::Vec2::new(100.0, 100.0),
        ae::Vec2::new(15.0, 24.0),
        spec,
    );
    let held = AttackGestureIntent {
        direction: AttackDir::Forward,
        strength: ambition_characters::actor::attack_gesture::AttackStrength::Smash,
        posture: ambition_characters::actor::attack_gesture::AttackPosture::Grounded,
        phase: ambition_characters::actor::attack_gesture::AttackInputPhase::Hold,
    };
    app.world_mut().entity_mut(attacker).insert((
        MovePlayback::new(charging_smash(), 1.0)
            .charged_by_gesture(Some(ambition_entity_catalog::ChargeGesture::Smash)),
        ResolvedAttackGesture {
            pressed: None,
            held: Some(held),
            released: None,
            special: None,
            special_held: false,
        },
    ));

    let live_strikes = |app: &mut App| -> usize {
        let mut q = app.world_mut().query::<&StrikeVolume>();
        q.iter(app.world()).filter(|v| v.owner == attacker).count()
    };

    // ── held ────────────────────────────────────────────────────────────────
    // ⛔ SHORTER THAN `max_hold_s`, deliberately. A full charge is LOADED, not
    // stored — the move fires itself at the authored maximum whether or not the
    // button is down — so a longer hold here would be observing the auto-release
    // rather than the hold.
    let mut rooted_ticks = 0;
    for _ in 0..12 {
        app.update();
        let Some(pb) = app.world().entity(attacker).get::<MovePlayback>() else {
            panic!("the move fired before its authored maximum with the button down");
        };
        if pb.rooted_by_charge() {
            rooted_ticks += 1;
            let t = pb.t;
            assert!(
                t < first_active,
                "the charge froze at t={t}, and the first strike goes live at \
                 {first_active}"
            );
            assert_eq!(
                live_strikes(&mut app),
                0,
                "a fighter is holding a charge with a live strike volume \
                 already spawned"
            );
        }
    }
    assert!(
        rooted_ticks > 3,
        "the charge never rooted, so nothing above observed a held charge \
         ({rooted_ticks} rooted tick(s))"
    );
    assert_eq!(
        live_strikes(&mut app),
        0,
        "the whole hold produced a live strike"
    );

    // ── released ────────────────────────────────────────────────────────────
    app.world_mut()
        .entity_mut(attacker)
        .insert(ResolvedAttackGesture {
            pressed: None,
            held: None,
            released: None,
            special: None,
            special_held: false,
        });
    let mut saw_strike = false;
    for _ in 0..120 {
        app.update();
        let Some(pb) = app.world().entity(attacker).get::<MovePlayback>() else {
            break;
        };
        let t = pb.t;
        if live_strikes(&mut app) > 0 {
            saw_strike = true;
            assert!(
                t >= first_active,
                "a strike volume exists at t={t}, before the first Active \
                 window opens at {first_active}"
            );
        }
    }
    assert!(
        saw_strike,
        "releasing the charge never produced a strike at all, so the freeze is \
         eating the swing rather than delaying it"
    );
}

/// ⛔⛔ A DIRECTION HELD BEFORE THE GRAB IS NOT A THROW COMMAND.
///
/// You walk into a grab, so the stick that reached it is already pointing
/// somewhere. Reading the live axis on the first captive tick threw the victim
/// the instant the capture landed — no pummel, no choice, and no way to hold
/// somebody while you decided. The genre's rule is *press a direction after the
/// grab connects*, and a press needs a baseline.
///
/// ⭐ THE REAL ARMING SYSTEM IS IN THE CHAIN. `arm_smash_throw_edge` is what
/// sets the edge in production, and it is what sets it here — a fixture that
/// poked `throw_armed` itself would prove only that the field is readable.
#[test]
fn a_direction_held_through_the_grab_does_not_throw_until_it_is_pressed_again() {
    use ambition_characters::actor::control::ActorControlFrame;

    let mut app = App::new();
    app.add_message::<MoveEventMessage>();
    app.add_message::<ambition_vfx::vfx::VfxInRoom>();
    app.init_resource::<WorldTime>();
    app.world_mut().resource_mut::<WorldTime>().set_sim_dt(0.016);
    app.world_mut().resource_mut::<WorldTime>().set_wall_dt(0.016);
    app.add_systems(
        Update,
        (
            crate::capture::systems::arm_smash_throw_edge,
            resolve_attack_gestures,
            buffer_combat_action_presses,
            trigger_moveset_moves,
        )
            .chain(),
    );

    // Walking into the grab: forward on the stick before it connects.
    let mut frame = ActorControlFrame::default();
    frame.attack_axis = ae::LocalAxes::X;
    let captor = app
        .world_mut()
        .spawn((
            ae::BodyKinematics {
                facing: 1.0,
                ..Default::default()
            },
            ActorFaction::Enemy,
            ActorMoveset(capture_context_moveset()),
            ActorControl(frame),
        ))
        .id();
    app.world_mut().spawn((
        crate::capture::CapturedBy {
            captor,
            hold_offset_local: ae::Vec2::new(16.0, 0.0),
            hold_point: None,
        },
        // As acquisition writes it. THE FIXTURE DOES NOT ARM THIS.
        ambition_characters::smash_hold_state::SmashHoldState::default(),
    ));

    let set_axis = |app: &mut App, axis: ae::LocalAxes| {
        let mut entity = app.world_mut().entity_mut(captor);
        let mut control = entity
            .get_mut::<ActorControl>()
            .expect("the captor carries a control frame");
        control.0.attack_axis = axis;
    };

    // ── still holding forward ───────────────────────────────────────────────
    for _ in 0..8 {
        app.update();
        assert_eq!(
            played(&app, captor),
            None,
            "a direction that was already held when the grab connected threw \
             the captive; the captor never pressed anything"
        );
        set_axis(&mut app, ae::LocalAxes::X);
    }

    // ── back to neutral: the edge arms ──────────────────────────────────────
    set_axis(&mut app, ae::LocalAxes::ZERO);
    app.update();
    assert_eq!(
        played(&app, captor),
        None,
        "centring the stick threw the captive — neutral is not a direction"
    );

    // ── and now a direction IS a press ──────────────────────────────────────
    set_axis(&mut app, ae::LocalAxes::X);
    app.update();
    assert_eq!(
        played(&app, captor).as_deref(),
        Some("fthrow"),
        "a direction pressed after the capture did not throw, so the edge \
         armed and then refused the press it was armed for"
    );
}

/// ⛔ THE ATTACK PRESS DOES NOT WAIT FOR THE EDGE, and it must not: a press IS
/// an edge — the input event, not the stick's position — so Attack+direction
/// throws exactly as it always did and Attack alone still pummels. Both are
/// asked here on a capture that has NEVER been armed, which is the state every
/// grab starts in and the state that would break them if the gate were put in
/// the wrong place.
#[test]
fn an_attack_press_throws_and_pummels_on_a_capture_that_never_armed() {
    use ambition_characters::actor::control::ActorControlFrame;

    let build = |axis: ae::LocalAxes| {
        let mut app = App::new();
        app.add_message::<MoveEventMessage>();
        app.add_message::<ambition_vfx::vfx::VfxInRoom>();
        app.init_resource::<WorldTime>();
        app.world_mut().resource_mut::<WorldTime>().set_sim_dt(0.016);
        app.world_mut().resource_mut::<WorldTime>().set_wall_dt(0.016);
        app.add_systems(
            Update,
            (
                crate::capture::systems::arm_smash_throw_edge,
                resolve_attack_gestures,
                buffer_combat_action_presses,
                trigger_moveset_moves,
            )
                .chain(),
        );
        let mut frame = ActorControlFrame::default();
        frame.attack_axis = axis;
        frame.set_melee_pressed(true);
        let captor = app
            .world_mut()
            .spawn((
                ae::BodyKinematics {
                    facing: 1.0,
                    ..Default::default()
                },
                ActorFaction::Enemy,
                ActorMoveset(capture_context_moveset()),
                ActorControl(frame),
            ))
            .id();
        app.world_mut().spawn((
            crate::capture::CapturedBy {
                captor,
                hold_offset_local: ae::Vec2::new(16.0, 0.0),
                hold_point: None,
            },
            ambition_characters::smash_hold_state::SmashHoldState::default(),
        ));
        app.update();
        played(&app, captor)
    };

    assert_eq!(
        build(ae::LocalAxes::X).as_deref(),
        Some("fthrow"),
        "Attack+forward stopped throwing on an unarmed capture — the edge was \
         put in front of the press road as well as the stick road"
    );
    assert_eq!(
        build(ae::LocalAxes::ZERO).as_deref(),
        Some("pummel"),
        "a neutral attack press stopped pummelling"
    );
}

/// ⭐⭐ A HELPLESS FIGHTER CANNOT START A MOVE — at the MOVE-START AUTHORITY.
///
/// ⛔⛔ THE DEFECT THIS PINS, found by review 2026-08-24: `body_is_helpless` was
/// consulted only by the movement kernel, which gates an `InputState`.
/// `trigger_moveset_moves` reads `ActorControl` and `ResolvedAttackGesture` and
/// never sees an `InputState` at all — so a fighter that had spent its recovery
/// could not jump or air-dodge and could still throw aerials and specials. The
/// rule was enforced on the road that did not need it.
///
/// ⭐ THE THREE TERMS ARE ASSERTED SEPARATELY, because each alone is a different
/// legal state: airborne inside no episode is every jump; grounded is a fighter
/// between stocks; and airborne-in-episode while the RECOVERY still plays is the
/// recovery itself, which must not cancel the move that spent the charge.
///
/// ⛔⛔ AND THE TERM IS THE EPISODE, NOT THE COUNT. This fixture used to set
/// `recovery_charges: 0` and call that helpless, which is a resource reading a
/// hit cannot end — so a fighter handed its air dodge back by a launch was still
/// forbidden to use it. A body that has zero charges and never spent one THIS
/// AIRTIME is not helpless, and saying so is the change.
#[test]
fn a_helpless_fighter_starts_no_move_through_the_real_trigger() {
    let started = |helpless: bool, grounded: bool, playing: Option<MoveSpec>| {
        let (mut app, body) = smash_charge_app();
        app.world_mut()
            .entity_mut(body)
            .insert(ae::BodyJumpState {
                recovery_charges: if helpless { 0 } else { 1 },
                post_recovery_helpless: helpless,
                ..Default::default()
            })
            .insert(ae::BodyGroundState {
                on_ground: grounded,
                ..Default::default()
            });
        if let Some(spec) = playing {
            app.world_mut()
                .entity_mut(body)
                .insert(MovePlayback::new(spec, 1.0));
            // The playing move must not be the thing we detect, so clear it from
            // the answer below by asking only whether a NEW move replaced it.
        }
        press_smash(&mut app, body, false);
        app.world()
            .get::<MovePlayback>(body)
            .map(|pb| pb.spec.id.clone())
    };

    // The control: an ordinary airborne fighter with its recovery still in hand
    // starts its move.
    assert_eq!(
        started(false, false, None).as_deref(),
        Some("fsmash"),
        "an ordinary fighter could not start a move at all, so the refusals \
         below are measuring a broken fixture"
    );
    // GROUNDED is not helpless, however the episode stands — that is every
    // fighter between the landing and the refresh.
    assert_eq!(
        started(true, true, None).as_deref(),
        Some("fsmash"),
        "a fighter STANDING with a spent charge was refused, so nobody can act \
         between landing and the refresh"
    );

    // ⛔ THE ONE THAT WAS BROKEN.
    assert_eq!(
        started(true, false, None),
        None,
        "a fighter that spent its recovery and is still airborne started a move \
         — helplessness gates the movement kernel and not the move authority, \
         which is the whole of what it forbids"
    );

    // ⛔⛔ AND ZERO CHARGES ALONE IS NOT HELPLESSNESS. A fighter can hold no
    // recovery without being inside the episode — a damage-only tick, a hit an
    // armored fighter ate, or a windbox all leave the charge spent without
    // arming anything, which is exactly the state this arm describes. (A
    // FLINCHING strike is the one hit that lifts both; see
    // `post_recovery_helpless`.)
    let (mut app, body) = smash_charge_app();
    app.world_mut()
        .entity_mut(body)
        .insert(ae::BodyJumpState {
            recovery_charges: 0,
            post_recovery_helpless: false,
            ..Default::default()
        })
        .insert(ae::BodyGroundState {
            on_ground: false,
            ..Default::default()
        });
    press_smash(&mut app, body, false);
    assert_eq!(
        app.world()
            .get::<MovePlayback>(body)
            .map(|pb| pb.spec.id.clone())
            .as_deref(),
        Some("fsmash"),
        "a fighter with no recovery left but no OPEN EPISODE was refused — the \
         gate is reading the resource again, so a hit that ends helplessness \
         hands back a dodge nobody may use"
    );

    // …and the recovery it is still throwing is not cancelled by its own rule.
    let mut recovery = uncancelable("polygon_up_b");
    recovery.gates.recovery = ambition_entity_catalog::RecoveryUse::SpendAndFreefall;
    assert_eq!(
        started(true, false, Some(recovery)).as_deref(),
        Some("polygon_up_b"),
        "the recovery that spent the charge was interrupted by the helplessness \
         it produces, so a fighter cancels its own way home"
    );
}

/// ⭐ THE CRUDE SPIN, and the two things it must NOT do.
///
/// `sprite_spin_hz` is presentation authored on a move, and its whole value is
/// being free: a pure function of the move clock, so it rewinds with `t` and is
/// not rollback state anybody has to register.
///
/// ⛔ THE SECOND ASSERTION IS THE LOAD-BEARING ONE. A move that authors no spin
/// must be drawn exactly as it always was — this field arrived on every
/// `MoveSpec` in the game, and a default that mirrored anything would flip the
/// whole cast.
#[test]
fn an_authored_spin_mirrors_on_the_move_clock_and_an_unauthored_one_never_does() {
    let mut spinning = uncancelable("spin");
    spinning.duration_s = 1.0;
    spinning.sprite_spin_hz = Some(10.0);
    let still = uncancelable("still");

    let mirrored_at = |spec: &MoveSpec, t: f32| {
        let mut pb = MovePlayback::new(spec.clone(), 1.0);
        pb.t = t;
        pb.sprite_mirrored_now()
    };

    // At 10 Hz the sprite spends half of each 0.1s period flipped.
    assert!(!mirrored_at(&spinning, 0.0), "the move starts unmirrored");
    assert!(
        mirrored_at(&spinning, 0.07),
        "the first half-period did not flip"
    );
    assert!(!mirrored_at(&spinning, 0.12), "it never flipped back");
    // …and it keeps going, rather than latching after one cycle.
    assert!(
        mirrored_at(&spinning, 0.57),
        "the spin stopped part-way through"
    );

    for t in [0.0, 0.07, 0.12, 0.57, 0.9] {
        assert!(
            !mirrored_at(&still, t),
            "a move that authored no spin was drawn mirrored at t={t} — this \
             field is on every MoveSpec in the game"
        );
    }
}

/// ⭐⭐ THE WHOLE CHARGE CHAIN, DETERMINISTICALLY, WITH NO MATCH IN IT.
///
/// The claim "a CPU charges its smashes" was guarded only by
/// `the_cpu_charges_a_smash_and_techs_a_landing_in_some_match`, which plays
/// three ninety-second matches and asks whether a charge appeared in any of
/// them. That test is real and worth keeping, but it cannot say WHERE a break
/// is: it has gone red for a dodge-semantics change and for a charge-payoff
/// change, neither of which touches charging, and each time the reading was
/// "the sampled matches stopped producing openings".
///
/// This walks the production chain end to end instead:
///
/// ```text
///   fighter brain, in Advantage      (the opponent is in hitstun)
///        ↓ melee_pressed + melee_strength_hint
///   resolve_attack_gestures           → AttackStrength::Smash
///        ↓
///   trigger_moveset_moves             → MovePlayback, charged_by_gesture
///        ↓ Attack still held
///   the clock reaches the hold point  → MoveCharge arms, fraction rises
///        ↓ release
///   the frozen fraction pays the hit
/// ```
///
/// A break anywhere in it fails HERE, on a fixture with one opponent that never
/// moves and a brain with no reaction delay and no noise.
#[test]
fn a_fighter_brain_charges_a_smash_through_the_real_chain() {
    use ambition_characters::actor::control::ActorControlFrame;
    use ambition_characters::brain::fighter::{FighterBrainProfile, FighterCfg, FighterState};
    use ambition_characters::perception::{BodyPhase, PerceivedActor, SelfView, WorldView};

    // No reaction delay, no APM cap, no execution noise: every tick of this is
    // the policy, not the sampling.
    let cfg = FighterCfg::new(FighterBrainProfile {
        level: 5,
        reaction_ms: 0.0,
        apm_cap: 0.0,
        execution_noise: 0.0,
        rollout_depth: 0,
        rollout_k: 0,
        utility_weights: Default::default(),
        tactics: false,
    });
    let mut state = FighterState::new(&cfg, 0x5EED);

    // The opponent is IN HITSTUN and within reach: `Situation::Advantage`, which
    // is the one situation whose charge budget is a full hold.
    let view = WorldView {
        self_view: SelfView {
            pos: ae::Vec2::new(300.0, 300.0),
            gravity_down: ae::Vec2::new(0.0, 1.0),
            faction: ActorFaction::Player,
            alive: true,
            on_ground: true,
            ..Default::default()
        },
        actors: vec![PerceivedActor {
            id: "foe".to_string(),
            pos: ae::Vec2::new(340.0, 300.0),
            faction: ActorFaction::Enemy,
            hostile_to_self: true,
            alive: true,
            on_ground: true,
            phase: BodyPhase::Hitstun,
            ..Default::default()
        }],
        // ⛔ A REAL STAGE. A default `StageView` has zero-sized bounds, and the
        // brain normalises positions against them — the fixture's first output
        // frame carried `locomotion.x = NaN`, which loses every comparison it
        // is in, so the policy silently declined to press anything at all.
        stage: ambition_characters::perception::StageView {
            bounds: ae::Aabb::new(ae::Vec2::new(400.0, 300.0), ae::Vec2::new(400.0, 300.0)),
        },
        ..Default::default()
    };
    // ⛔ THE KIT IS THE POINT. A brain selects from `attack_kit`, so an idle
    // snapshot carries no smash to select and the assertion below would be
    // measuring an empty repertoire rather than a policy. The candidate is
    // built from the SAME `charging_smash()` spec the body plays, so the frame
    // data the brain reasons about and the timeline the charge freezes on are
    // one authoring.
    use ambition_characters::brain::attack_kit::{
        ActionLegality, AttackBinding, AttackCandidate, AttackVerb,
    };
    let mut snapshot = ambition_characters::brain::BrainSnapshot::idle();
    snapshot.attack_kit = vec![AttackCandidate {
        move_id: charging_smash().id.clone(),
        frames: charging_smash().frame_data(),
        binding: AttackBinding {
            verb: AttackVerb::Smash,
            direction: AttackDir::Forward,
        },
        legality: ActionLegality::Now,
        wear: ambition_characters::brain::attack_kit::MoveWear::FRESH,
        run_stance: false,
    }];
    snapshot.actor_pos = ae::Vec2::new(300.0, 300.0);
    snapshot.actor_facing = 1.0;
    snapshot.actor_on_ground = true;
    snapshot.target_pos = ae::Vec2::new(340.0, 300.0);
    snapshot.target_alive = true;
    snapshot.alive = true;

    // ── the body half: the SAME frames the brain emits, into the real chain ──
    let (mut app, body) = smash_charge_app();

    let mut out = ActorControlFrame::neutral();
    let mut pressed_smash = false;
    let mut armed_charge = false;
    let mut peak_fraction = 0.0f32;
    let mut rooted_ticks = 0usize;
    for _ in 0..240 {
        tick_fighter(&cfg, &mut state, &snapshot, Some(&view), &mut out);
        pressed_smash |= out.melee_pressed()
            && out.melee_strength_hint == ambition_platformer2d_core::AttackStrengthHint::Smash;
        let published = out.clone();
        set_frame(&mut app, body, move |f| *f = published.clone());
        app.update();
        if let Some(pb) = app.world().get::<MovePlayback>(body) {
            if let Some(charge) = pb.charge {
                armed_charge = true;
                peak_fraction = peak_fraction.max(charge.fraction());
                if pb.rooted_by_charge() {
                    rooted_ticks += 1;
                }
            }
        }
    }

    assert!(
        pressed_smash,
        "the brain never asked for a SMASH against an opponent in hitstun at \
         melee range, so nothing below can observe a charge"
    );
    assert!(
        armed_charge,
        "a smash the brain pressed never resolved a `MoveCharge` — the gesture \
         reached the body without its SMASH strength, or the move resolved no \
         charge policy"
    );
    assert!(
        rooted_ticks > 0,
        "the charge armed but the timeline never froze, so the body walked \
         straight through the hold point"
    );
    assert!(
        peak_fraction > 0.0,
        "the charge froze but never accrued: the brain let go of Attack before \
         the clock reached the hold point, which is the exact defect \
         `hold_ticks` exists to prevent ({rooted_ticks} rooted tick(s))"
    );
}

/// ⛔⛔ A RECOVERY IS ONCE PER AIRTIME, AND WITHOUT THAT A PLATFORM FIGHTER HAS
/// NO BOTTOM BLASTZONE.
///
/// Measured at the source 2026-08-24: `MoveSpec` carries no cooldown, no cost
/// and no per-airtime rule, and `MoveGates` knew only `grounded` — which cannot
/// tell the second use in one airtime from the first. A fighter authoring a
/// rising special could press it forever and could only be killed by a launch
/// that outran its own recovery.
///
/// ⭐ ALL THREE STATES, because a budget is a fence and a fence needs both
/// sides: an ordinary move never asks; a recovery with charges left is allowed;
/// the same recovery with none is refused.
#[test]
fn a_recovery_is_refused_once_its_budget_is_spent() {
    use ambition_entity_catalog::{MoveGates, MoveSpec};

    let recovery = |gates: MoveGates| MoveSpec {
        gates,
        ..ambition_entity_catalog::authoring::strike(
            ambition_entity_catalog::authoring::Strike {
                id: "rise",
                clip: "attack_up",
                startup_s: 0.05,
                active_s: 0.05,
                recover_s: 0.10,
                offset: (0.0, -10.0),
                half_extents: (10.0, 10.0),
                damage: 1,
                knockback: 10.0,
                knockback_growth: 0.0,
                launch_dir: None,
                on_hit: None,
            },
        )
    };
    let spends = recovery(MoveGates {
        recovery: ambition_entity_catalog::RecoveryUse::SpendAndFreefall,
        ..Default::default()
    });
    let ordinary = recovery(MoveGates::default());

    assert!(
        super::afford_recovery(&spends, Some(1)),
        "a fighter with a recovery left was refused one"
    );
    assert!(
        !super::afford_recovery(&spends, Some(0)),
        "a fighter with NO recovery left got another — it can never be killed \
         off the side or the bottom"
    );
    assert!(
        super::afford_recovery(&ordinary, Some(0)),
        "an ordinary move asked the recovery budget, so an exhausted fighter \
         cannot jab"
    );
    assert!(
        super::afford_recovery(&spends, None),
        "a body with no jump cluster is a bare fixture, not a fighter with an \
         exhausted budget"
    );
}

/// The one resource these fixtures price moves in.
const TEST_METER: ambition_resource_spec::ResourceId =
    ambition_resource_spec::ResourceId::from_static("test.meter");

/// A price of `amount` in [`TEST_METER`]; zero is free.
fn test_price(amount: f32) -> Vec<ambition_resource_spec::ResourceCost> {
    if amount > 0.0 {
        vec![ambition_resource_spec::ResourceCost::new(TEST_METER, amount)]
    } else {
        Vec::new()
    }
}

/// A bank holding [`TEST_METER`] at `current` of 100.
fn test_bank(current: f32) -> ambition_platformer2d_core::resources::ActorResources {
    let mut bank = ambition_platformer2d_core::resources::ActorResources::declared(&[
        ambition_resource_spec::ResourceDeclaration::new(
            TEST_METER,
            100.0,
            ambition_resource_spec::ResourceStart::Empty,
        ),
    ])
    .expect("valid")
    .expect("declared");
    bank.level_of_mut(&TEST_METER).expect("held").refill(current);
    bank
}

/// ⛔⛔ A MOVE THAT COSTS METER IS REFUSED WHEN THE BODY CANNOT PAY — AND THE
/// REFUSAL IS AT ACCEPTANCE, WHERE THE MOVE IS STILL REFUSABLE.
///
/// ⭐ THE WIRING IS THE CLAIM, NOT THE PREDICATE. `afford_meter` is four lines
/// and reading it proves nothing: what can silently rot is whether the system
/// CALLS it, and whether starting the move actually debits the meter. So this
/// drives the real `trigger_moveset_moves` and asserts on the world — a body
/// that cannot pay must end the tick with NO `MovePlayback` at all, which is the
/// difference between a refusal and the silent no-op `MoveGates`' own doc warns
/// about: *"a rule enforced after acceptance is not a rule, it is a silent
/// failure with a comment."*
#[test]
fn a_move_that_costs_meter_is_refused_when_the_body_cannot_pay() {
    use ambition_entity_catalog::{MoveGates, MoveSpec, MovesetContract};

    let priced = |cost: f32| MoveSpec {
        gates: MoveGates {
            costs: test_price(cost),
            ..Default::default()
        },
        ..swat()
    };
    let contract = |cost: f32| MovesetContract {
        verbs: [("special".to_string(), "swat".to_string())]
            .into_iter()
            .collect(),
        moves: vec![priced(cost)],
    };

    // ── the predicate, all four states: a fence needs both sides, a free move,
    // and a body with no meter at all.
    assert!(
        super::afford_meter(&priced(30.0), Some(&test_bank(30.0))),
        "exactly enough was refused — a cost has to be payable AT its price"
    );
    assert!(
        !super::afford_meter(&priced(30.0), Some(&test_bank(29.9))),
        "a body short of the price got the move anyway, so the cost is decoration"
    );
    assert!(
        super::afford_meter(&priced(0.0), Some(&test_bank(0.0))),
        "a FREE move consulted the meter, so an empty fighter cannot jab"
    );
    assert!(
        !super::afford_meter(&priced(30.0), None),
        "a body with no meter paid a priced move: a missing resource read as free"
    );
    let other = ambition_platformer2d_core::resources::ActorResources::declared(&[
        ambition_resource_spec::ResourceDeclaration::new(
            ambition_resource_spec::ResourceId::from_static("test.other"),
            100.0,
            ambition_resource_spec::ResourceStart::Full,
        ),
    ])
    .expect("valid")
    .expect("declared");
    assert!(
        !super::afford_meter(&priced(30.0), Some(&other)),
        "a body paid a price in a resource it does not hold, out of one it does: \
         the price did not name what it spends"
    );

    // ── the wiring: two identical worlds that differ only in the meter.
    let run = |meter: f32, cost: f32| -> (bool, f32) {
        let mut app = App::new();
        app.insert_resource(
            ambition_characters::actor::character_catalog::CharacterCatalog::empty(),
        );
        app.init_resource::<crate::authored_volumes::AuthoredAttackVolumeResolver>();
        app.add_message::<HitEvent>();
        app.add_message::<crate::hitbox::LandedBodyHit>();
        app.add_message::<crate::hitbox::ParriedBodyHit>();
        app.add_message::<crate::guard::DeflectedBodyHit>();
        app.add_message::<ambition_sfx::OwnedSfxMessage>();
        app.add_message::<VfxInRoom>();
        app.add_message::<DebrisBurstMessage>();
        app.add_message::<MoveEventMessage>();
        app.add_message::<ambition_vfx::vfx::VfxInRoom>();
        app.init_resource::<WorldTime>();
        app.world_mut().resource_mut::<WorldTime>().set_sim_dt(0.016);
        app.world_mut().resource_mut::<WorldTime>().set_wall_dt(0.016);
        app.add_systems(
            Update,
            (
                resolve_attack_gestures,
                buffer_combat_action_presses,
                trigger_moveset_moves,
            )
                .chain(),
        );
        let mut frame = ambition_characters::actor::control::ActorControlFrame::neutral();
        frame.set_special_pressed(true);
        let mana = test_bank(meter);
        let body = app
            .world_mut()
            .spawn((
                ae::CenteredAabb::new(ae::Vec2::new(100.0, 100.0), ae::Vec2::new(15.0, 24.0)),
                ae::BodyKinematics { material: Default::default(),
                    pos: ae::Vec2::new(100.0, 100.0),
                    vel: ae::Vec2::ZERO,
                    canonical_size: ae::Vec2::new(15.0, 24.0),
                    facing: 1.0,
                },
                ActorFaction::Enemy,
                ActorMoveset(contract(cost)),
                ActorControl(frame),
                mana,
            ))
            .id();
        app.update();
        let started = app.world().get::<MovePlayback>(body).is_some();
        let left = app
            .world()
            .get::<ambition_platformer2d_core::resources::ActorResources>(body)
            .expect("the body kept its meter")
            .level_of(&TEST_METER)
            .expect("held")
            .current;
        (started, left)
    };

    let (rich_started, rich_left) = run(40.0, 30.0);
    assert!(
        rich_started,
        "a fighter who COULD pay was refused, so the gate refuses everyone"
    );
    assert_eq!(
        rich_left, 10.0,
        "the move started and the meter was not debited — the cost is a comment"
    );

    let (poor_started, poor_left) = run(29.0, 30.0);
    assert!(
        !poor_started,
        "a fighter short of the price STARTED the move — this is the silent \
         no-op `MoveGates` names: the cues play and the rule does nothing"
    );
    assert_eq!(
        poor_left, 29.0,
        "a refused move still charged the meter, which is worse than free"
    );

    // ⛔ POISON GUARD. Every assertion above would also hold if the fixture
    // never started ANY move — a body that presses into a broken harness looks
    // exactly like a body correctly refused.
    let (free_started, _) = run(0.0, 0.0);
    assert!(
        free_started,
        "poison: this fixture starts no move even when the move is FREE, so the \
         refusal assertions above prove nothing about the meter"
    );

    // ⛔⛔ AND THE CANCEL ROAD, WHICH THE THREE RUNS ABOVE DO NOT REACH. Measured
    // 2026-09-05: deleting the cancel road's copy of this check left all 605
    // tests in this crate green. That is precisely the defect the trigger site's
    // own comment warns about — *"a gate enforced on only one of two entry paths
    // is a gate somebody will walk around without meaning to"* — except on the
    // GUARD side, which is the half nobody notices.
    //
    // ⇒ A body already playing a move whose window cancels INTO the priced one,
    // pressing special, short of the price. It must keep the move it has.
    let cancel_road = |meter: f32| -> bool {
        let mut app = App::new();
        app.insert_resource(
            ambition_characters::actor::character_catalog::CharacterCatalog::empty(),
        );
        app.init_resource::<crate::authored_volumes::AuthoredAttackVolumeResolver>();
        app.add_message::<HitEvent>();
        app.add_message::<crate::hitbox::LandedBodyHit>();
        app.add_message::<crate::hitbox::ParriedBodyHit>();
        app.add_message::<crate::guard::DeflectedBodyHit>();
        app.add_message::<ambition_sfx::OwnedSfxMessage>();
        app.add_message::<VfxInRoom>();
        app.add_message::<DebrisBurstMessage>();
        app.add_message::<MoveEventMessage>();
        app.add_message::<ambition_vfx::vfx::VfxInRoom>();
        app.init_resource::<WorldTime>();
        app.world_mut().resource_mut::<WorldTime>().set_sim_dt(0.016);
        app.world_mut().resource_mut::<WorldTime>().set_wall_dt(0.016);
        app.add_systems(
            Update,
            (
                resolve_attack_gestures,
                buffer_combat_action_presses,
                trigger_moveset_moves,
            )
                .chain(),
        );
        let mut frame = ambition_characters::actor::control::ActorControlFrame::neutral();
        frame.set_special_pressed(true);
        let mana = test_bank(meter);
        // The move being cancelled OUT of: cancelable into "swat" for its whole
        // life, so the window is open on the tick the press lands.
        let playing = ambition_entity_catalog::authoring::cancelable(
            uncancelable("holding"),
            0.0,
            9.0,
            &["swat"],
            ambition_entity_catalog::CancelCondition::Always,
        );
        let body = app
            .world_mut()
            .spawn((
                ae::CenteredAabb::new(ae::Vec2::new(100.0, 100.0), ae::Vec2::new(15.0, 24.0)),
                ae::BodyKinematics { material: Default::default(),
                    pos: ae::Vec2::new(100.0, 100.0),
                    vel: ae::Vec2::ZERO,
                    canonical_size: ae::Vec2::new(15.0, 24.0),
                    facing: 1.0,
                },
                ActorFaction::Enemy,
                ActorMoveset(contract(30.0)),
                ActorControl(frame),
                mana,
                MovePlayback::new(playing, 1.0),
            ))
            .id();
        app.update();
        app.world()
            .get::<MovePlayback>(body)
            .is_some_and(|pb| pb.spec.id == "swat")
    };
    assert!(
        !cancel_road(29.0),
        "a fighter short of the price CANCELLED into the move anyway — the \
         trigger road refuses it and the cancel road hands it over, which is \
         the cheaper of the two roads to walk"
    );
    assert!(
        cancel_road(40.0),
        "poison: this fixture never cancels into the priced move even when the \
         body can pay, so the refusal above proves nothing"
    );
}

/// ⛔⛔ A REFUSED PRICED MOVE RUNS ITS AUTHORED VARIANT INSTEAD OF NOTHING —
/// AND ON BOTH ROADS.
///
/// The meter gate above is right to REFUSE (`MoveGates`' own doc: a rule
/// enforced after acceptance "is not a rule, it is a silent failure with a
/// comment"), but a refusal with nothing behind it is a DEAD BUTTON, and a
/// player cannot tell that from a dropped input. `MoveGates::when_refused` is
/// the authored answer: the press always produces a move.
///
/// ⭐ THREE ARMS, BECAUSE TWO WOULD PASS ON A BROKEN IMPLEMENTATION. "Rich plays
/// the priced move" and "poor plays the variant" are both satisfied by a system
/// that ignores the price and plays whatever it resolved — so the third arm
/// removes the fallback and requires the DEAD BUTTON back. A fallback that
/// cannot be switched off is not a fallback, it is the gate not working.
///
/// ⛔ AND THE CANCEL ROAD, for the reason the meter test beside this one gives
/// in its own words: deleting that road's copy of the meter check once left
/// every test in this crate green. A fallback on one of two entry paths is the
/// same defect wearing the opposite sign — a fighter who gets the cheap dive by
/// pressing and NOTHING by cancelling.
#[test]
fn a_refused_priced_move_falls_through_to_its_authored_variant() {
    use ambition_entity_catalog::{MoveGates, MoveSpec, MovesetContract};

    // The cheap stand-in is a DIFFERENT move with its own id, bound to no verb:
    // it is reachable only through the fallback, which is what makes "the
    // variant ran" an unambiguous observation.
    let cheap = || MoveSpec {
        id: "swat_cheap".to_string(),
        ..swat()
    };
    let contract = |fallback: Option<&str>| MovesetContract {
        verbs: [("special".to_string(), "swat".to_string())]
            .into_iter()
            .collect(),
        moves: vec![
            MoveSpec {
                gates: MoveGates {
                    costs: test_price(30.0),
                    when_refused: fallback.map(str::to_string),
                    ..Default::default()
                },
                ..swat()
            },
            cheap(),
            // A fallback priced ABOVE anything the fixture holds. It exists so
            // the guard can watch the variant being REFUSED in its turn — see
            // the fourth arm.
            MoveSpec {
                id: "swat_dear".to_string(),
                gates: MoveGates {
                    costs: test_price(100.0),
                    ..Default::default()
                },
                ..swat()
            },
        ],
    };

    let world = |meter: f32, fallback: Option<&str>, cancelling: bool| -> (Option<String>, f32) {
        let mut app = App::new();
        app.insert_resource(
            ambition_characters::actor::character_catalog::CharacterCatalog::empty(),
        );
        app.init_resource::<crate::authored_volumes::AuthoredAttackVolumeResolver>();
        app.add_message::<HitEvent>();
        app.add_message::<crate::hitbox::LandedBodyHit>();
        app.add_message::<crate::hitbox::ParriedBodyHit>();
        app.add_message::<crate::guard::DeflectedBodyHit>();
        app.add_message::<ambition_sfx::OwnedSfxMessage>();
        app.add_message::<VfxInRoom>();
        app.add_message::<DebrisBurstMessage>();
        app.add_message::<MoveEventMessage>();
        app.add_message::<ambition_vfx::vfx::VfxInRoom>();
        app.init_resource::<WorldTime>();
        app.world_mut().resource_mut::<WorldTime>().set_sim_dt(0.016);
        app.world_mut().resource_mut::<WorldTime>().set_wall_dt(0.016);
        app.add_systems(
            Update,
            (
                resolve_attack_gestures,
                buffer_combat_action_presses,
                trigger_moveset_moves,
            )
                .chain(),
        );
        let mut frame = ambition_characters::actor::control::ActorControlFrame::neutral();
        frame.set_special_pressed(true);
        let mana = test_bank(meter);
        let mut body = app.world_mut().spawn((
            ae::CenteredAabb::new(ae::Vec2::new(100.0, 100.0), ae::Vec2::new(15.0, 24.0)),
            ae::BodyKinematics { material: Default::default(),
                pos: ae::Vec2::new(100.0, 100.0),
                vel: ae::Vec2::ZERO,
                canonical_size: ae::Vec2::new(15.0, 24.0),
                facing: 1.0,
            },
            ActorFaction::Enemy,
            ActorMoveset(contract(fallback)),
            ActorControl(frame),
            mana,
        ));
        if cancelling {
            // ⚠ The window names the PRESS (`swat`) and has never heard of
            // `swat_cheap` — which is the point: the cancel window is asked
            // about what the player reached for, and the gates decide which of
            // the two specs that press produces.
            body.insert(MovePlayback::new(
                ambition_entity_catalog::authoring::cancelable(
                    uncancelable("holding"),
                    0.0,
                    9.0,
                    &["swat"],
                    ambition_entity_catalog::CancelCondition::Always,
                ),
                1.0,
            ));
        }
        let body = body.id();
        app.update();
        let playing = app
            .world()
            .get::<MovePlayback>(body)
            .map(|pb| pb.spec.id.clone())
            .filter(|id| id != "holding");
        let left = app
            .world()
            .get::<ambition_platformer2d_core::resources::ActorResources>(body)
            .expect("the body kept its meter")
            .level_of(&TEST_METER)
            .expect("held")
            .current;
        (playing, left)
    };

    for cancelling in [false, true] {
        let road = if cancelling { "cancel" } else { "trigger" };

        // ── PAID: the priced move itself, and the meter actually debited.
        let (played, left) = world(40.0, Some("swat_cheap"), cancelling);
        assert_eq!(
            played.as_deref(),
            Some("swat"),
            "{road} road: a fighter who COULD pay got `{played:?}` instead of the \
             priced move — the fallback is firing when the price is met, which \
             makes the expensive move unreachable"
        );
        assert_eq!(
            left, 10.0,
            "{road} road: the priced move started and the meter was not debited"
        );

        // ── REFUSED: the variant, and NOT a single point spent on it.
        let (played, left) = world(29.0, Some("swat_cheap"), cancelling);
        assert_eq!(
            played.as_deref(),
            Some("swat_cheap"),
            "{road} road: a fighter short of the price got `{played:?}`. The \
             authored variant is what a refused press is supposed to produce; \
             `None` here is the dead button this field exists to end"
        );
        assert_eq!(
            left, 29.0,
            "{road} road: the FALLBACK charged the priced move's cost — the \
             variant must be free unless it prices itself"
        );

        // ── NO FALLBACK AUTHORED: the dead button is preserved on purpose.
        let (played, left) = world(29.0, None, cancelling);
        assert_eq!(
            played, None,
            "{road} road: a move with NO `when_refused` still produced \
             `{played:?}`. Every assertion above would pass on a system that \
             plays some other move whenever it refuses one, and that is not a \
             gate — a move without an authored variant must still refuse."
        );
        assert_eq!(
            left, 29.0,
            "{road} road: a refused move with no variant still charged the meter"
        );

        // ── THE VARIANT IS GATED TOO, and this arm is here because the other
        // three do not need it to pass. Deleting the fallback's own affordance
        // check left all of them green: a back door that only opens when the
        // front one is shut still opens. ⇒ A fallback nobody can afford must be
        // refused exactly as a directly-pressed move is.
        let (played, left) = world(29.0, Some("swat_dear"), cancelling);
        assert_eq!(
            played, None,
            "{road} road: the fallback `swat_dear` costs 100 and the body holds              29, and it played anyway (`{played:?}`). A variant that skips the              gates is a back door around every price in the moveset — author a              cheap move, name it as the fallback of an expensive one, and the              expensive one is free."
        );
        assert_eq!(
            left, 29.0,
            "{road} road: an unaffordable fallback was refused and still              charged the meter"
        );
    }
}

/// ... AND BEING RE-SEATED GIVES IT BACK. Landing, catching the ledge, being
/// grabbed and a respawn all run the landing-class refresh.
///
/// ⚠ NOT THE ONLY ROAD ANY MORE, and this doc said it was: a FLINCHING strike
/// also hands the charge back (Jon, 2026-08-26 — *"once hitstun ends, you can
/// act again, INCLUDING using your up-B again"*), which lives in
/// `apply_body_hit_reaction` rather than here. What is still true is that the
/// hits which do NOT flinch — damage-only, armored, windbox — refund nothing, so
/// a fighter being edge-guarded by chip damage gets no recovery out of it.
#[test]
fn the_landing_class_refresh_restores_the_recovery_budget() {
    let abilities = ae::BodyAbilities::default();
    let mut dash = ae::BodyDashState::default();
    let mut dodge = ae::BodyDodgeState::default();
    let mut jump = ae::BodyJumpState {
        recovery_charges: 0,
        ..Default::default()
    };
    ae::refresh_movement_resources_clusters(
        &abilities,
        &mut dash,
        &mut jump,
        &mut dodge,
        1,
        ae::RecoveryRefresh::Answered,
    );
    assert_eq!(
        jump.recovery_charges,
        ae::DEFAULT_RECOVERY_CHARGES,
        "being re-seated did not give the recovery back, so one trip offstage \
         retires the fighter"
    );
    assert!(
        ae::DEFAULT_RECOVERY_CHARGES > 0,
        "poison: the default is zero, so the assertion above would hold for a \
         refresh that restores nothing"
    );
}

// ── A CHARGE BELONGS TO A GESTURE ────────────────────────────────────────────
//
// The mechanic was hardcoded to the smash gesture. It is now a match between
// what the press RESOLVED to and what the move ASKED for, which is what lets a
// held neutral special charge without a smash borrowing its freeze — and these
// four guard both directions of that match plus the button it reads.

/// The charge-shot shape: a chargeable move that pays in a PROJECTILE, so it
/// authors a policy and deliberately no multiplier.
fn charging_special() -> MoveSpec {
    let mut spec = charging_smash();
    spec.id = "charge_shot".to_string();
    spec.charge_gesture = ambition_entity_catalog::ChargeGesture::Special;
    // ⛔ THE POISON IS HERE. `charge_policy()` used to require a multiplier, and
    // a fixture that kept one would still charge with the widening reverted —
    // the test would pass over the code it exists to defend. A shot's payoff is
    // the thing it fires; there is no melee volume for a multiplier to scale.
    spec.charge_mult = 1.0;
    spec
}

#[test]
fn a_move_that_charges_on_special_freezes_for_a_special_press_and_not_a_smash() {
    let smash = Some(ambition_entity_catalog::ChargeGesture::Smash);
    let special = Some(ambition_entity_catalog::ChargeGesture::Special);

    assert!(
        MovePlayback::new(charging_special(), 1.0)
            .charged_by_gesture(special)
            .charge
            .is_some(),
        "a special press did not charge the move that asked for one"
    );
    assert!(
        MovePlayback::new(charging_special(), 1.0)
            .charged_by_gesture(smash)
            .charge
            .is_none(),
        "a SMASH gesture froze a move that charges on Special"
    );
    // ...and the original binding is untouched, or the widening would have been
    // a swap rather than an addition.
    assert!(
        MovePlayback::new(charging_smash(), 1.0)
            .charged_by_gesture(smash)
            .charge
            .is_some(),
        "a smash gesture stopped charging a smash"
    );
    assert!(
        MovePlayback::new(charging_smash(), 1.0)
            .charged_by_gesture(special)
            .charge
            .is_none(),
        "a special press froze a smash"
    );
    // Every verb that charges nothing.
    assert!(
        MovePlayback::new(charging_smash(), 1.0)
            .charged_by_gesture(None)
            .charge
            .is_none(),
        "a borrowed use froze a timeline"
    );
}

/// An explicitly authored policy is enough on its own.
///
/// ⛔ THE POISON: `charging_special` sets `charge_mult` to `1.0`, so this
/// can only pass if `charge_policy` reads the authored policy. Revert the
/// widening and it fails.
#[test]
fn an_authored_policy_charges_without_a_damage_multiplier() {
    let spec = charging_special();
    assert_eq!(
        spec.charge_mult, 1.0,
        "the fixture pays a multiplier, so this cannot observe one being unnecessary"
    );
    let policy = spec
        .charge_policy()
        .expect("a move that authors a hold point and a maximum holds");
    assert_eq!(policy.hold_at_s, CHARGE_HOLD_AT_S);
    assert_eq!(policy.max_hold_s, CHARGE_MAX_HOLD_S);
    // And a move that authors NEITHER still charges nothing.
    let mut plain = charging_special();
    plain.move_charge = None;
    assert!(
        plain.charge_policy().is_none(),
        "a move with no multiplier and no policy charges anyway"
    );
}

/// The HOLD reads the button the move names, through the real system chain.
#[test]
fn a_special_charge_is_held_by_the_special_button_and_not_the_attack_button() {
    let hold_ticks = |special_held: bool, attack_held: bool| -> f32 {
        let mut app = App::new();
        app.init_resource::<WorldTime>();
        app.world_mut().resource_mut::<WorldTime>().set_sim_dt(1.0 / 60.0);
        app.world_mut().resource_mut::<WorldTime>().set_wall_dt(1.0 / 60.0);
        app.insert_resource(
            ambition_characters::actor::character_catalog::CharacterCatalog::empty(),
        );
        app.init_resource::<crate::authored_volumes::AuthoredAttackVolumeResolver>();
        app.add_message::<HitEvent>();
        app.add_message::<crate::hitbox::LandedBodyHit>();
    app.add_message::<crate::hitbox::ParriedBodyHit>();
    app.add_message::<crate::guard::DeflectedBodyHit>();
        app.add_message::<ambition_sfx::OwnedSfxMessage>();
        app.add_message::<MoveEventMessage>();
        app.add_message::<ambition_vfx::vfx::VfxInRoom>();
        app.add_systems(Update, advance_move_playback);
        let held = ambition_characters::actor::attack_gesture::AttackGestureIntent {
            direction: ambition_characters::actor::attack_gesture::AttackDir::Neutral,
            strength: ambition_characters::actor::attack_gesture::AttackStrength::Smash,
            posture: ambition_characters::actor::attack_gesture::AttackPosture::Grounded,
            phase: ambition_characters::actor::attack_gesture::AttackInputPhase::Hold,
        };
        let body = app
            .world_mut()
            .spawn((
                ae::BodyKinematics::default(),
                ActorFaction::Enemy,
                MovePlayback::new(charging_special(), 1.0)
                    .charged_by_gesture(Some(ambition_entity_catalog::ChargeGesture::Special)),
                ResolvedAttackGesture {
                    pressed: None,
                    held: attack_held.then_some(held),
                    released: None,
                    special: None,
                    special_held,
                },
            ))
            .id();
        // Past the hold point, then a few ticks of whatever the buttons say.
        for _ in 0..8 {
            app.update();
        }
        app.world()
            .entity(body)
            .get::<MovePlayback>()
            .and_then(|pb| pb.charge)
            .map_or(0.0, |charge| charge.held_s)
    };

    assert!(
        hold_ticks(true, false) > 0.0,
        "holding Special did not accrue a charge on a move that charges on Special"
    );
    // ⛔ THE POISON. Read the attack button here — the field this mechanic was
    // written against — and the finger on the wrong button charges the shot.
    assert_eq!(
        hold_ticks(false, true),
        0.0,
        "holding ATTACK charged a shot that asked for Special"
    );
    assert_eq!(
        hold_ticks(false, false),
        0.0,
        "a released button charged anyway"
    );
}

/// THE CHARGE REACHES THE SHOT, through the real dispatch seam.
///
/// The two halves are tested apart above — a special press freezes the
/// timeline, and `RangedActionSpec::at_charge` scales a spec — and neither says
/// they are WIRED. This drives the actual `MoveEventKind::Ranged` arm with a
/// released charge on the playback and reads what the projectile consumer would
/// have been handed.
#[test]
fn a_released_charge_reaches_the_ranged_action_the_dispatcher_emits() {
    use ambition_characters::brain::action_set::RangedActionSpec;
    use ambition_characters::brain::action_set::{ActionSet, ProjectileFlight, RangedCharge};
    use ambition_characters::brain::ActorActionMessage;
    use ambition_characters::control::ActorControl;

    let cannon = RangedActionSpec::bolt(500.0, 4)
        .with_flight(ProjectileFlight::STRAIGHT)
        .with_charge(RangedCharge {
            damage_mult: 3.0,
            speed_mult: 1.5,
            size_mult: 2.0,
            launch_mult: 1.0,
            visuals: vec!["pellet".into(), "ball".into()],
        });

    // `held_s` at the policy's maximum — a charge held to full and released.
    let fired_at = |held_s: Option<f32>| -> (i32, f32, Option<String>) {
        let mut app = App::new();
        app.add_message::<MoveEventMessage>();
        app.add_message::<ambition_vfx::vfx::VfxInRoom>();
        app.add_message::<ambition_sfx::OwnedSfxMessage>();
        app.add_message::<ActorActionMessage>();
        app.add_message::<ambition_vfx::FxRequest>();
    app.add_message::<ambition_vfx::vfx::VfxInRoom>();
        app.add_systems(Update, dispatch_move_events);

        let mut playback = MovePlayback::new(charging_special(), 1.0)
            .charged_by_gesture(held_s.map(|_| ambition_entity_catalog::ChargeGesture::Special));
        if let (Some(held), Some(charge)) = (held_s, playback.charge.as_mut()) {
            charge.held_s = held;
        }
        // The emitter stamps the use's charge on its event (`RangedUse`).
        let charge_fraction = playback.charge_fraction();
        let owner = app
            .world_mut()
            .spawn((
                ae::BodyKinematics { material: Default::default(),
                    pos: ae::Vec2::ZERO,
                    vel: ae::Vec2::ZERO,
                    canonical_size: ae::Vec2::new(16.0, 24.0),
                    facing: 1.0,
                },
                ActionSet {
                    ranged: Some(cannon.clone()),
                    ..Default::default()
                },
                ActorControl::default(),
                playback,
            ))
            .id();
        app.world_mut()
            .resource_mut::<Messages<MoveEventMessage>>()
            .write(MoveEventMessage { action_interval: None, ranged: Some(RangedUse { charge_fraction, ..cannon.clone().into() }),
                // A fixture plays one authored use. Instance 0 is the first.
                move_instance: 0,
                world_offset: ae::Vec2::ZERO,
                owner,
                move_id: "charge_shot".into(),
                presentation_source: ambition_sfx::PresentationSourceId::unscoped(),
                kind: MoveEventKind::Ranged,
                world_pose: ambition_vfx::FxPose::UPRIGHT,
            });
        app.update();
        let acts: Vec<ActorActionMessage> = app
            .world_mut()
            .resource_mut::<Messages<ActorActionMessage>>()
            .drain()
            .collect();
        assert_eq!(acts.len(), 1, "the fire event bridged to one action");
        match &acts[0].request {
            ActionRequest::Ranged { spec, .. } => (spec.damage, spec.speed, spec.visual.clone()),
            other => panic!("expected a Ranged action, got {other:?}"),
        }
    };

    // ⛔ THE POISON. A use that never charged must arrive untouched — every
    // ranged move in the game takes this path, and a fraction leaking in here
    // would silently re-tune the whole cast.
    let (damage, speed, visual) = fired_at(None);
    assert_eq!((damage, speed), (4, 500.0), "an uncharged shot was scaled");
    assert_eq!(visual, None, "an uncharged shot picked a tier");

    let (damage, speed, visual) = fired_at(Some(0.0));
    assert_eq!((damage, speed), (4, 500.0), "a tapped charge paid a hold");
    assert_eq!(visual.as_deref(), Some("pellet"));

    let (damage, speed, visual) = fired_at(Some(CHARGE_MAX_HOLD_S));
    assert_eq!(damage, 12, "a full charge did not reach the shot");
    assert!((speed - 750.0).abs() < 1e-3, "{speed}");
    assert_eq!(visual.as_deref(), Some("ball"), "the tier did not travel");
}

/// RECOVERY ENDS AT THE LIP — but only where a world asked for it.
///
/// Four arms. The one that matters most is the second: this is an opt-in rule,
/// and a world that declared nothing must keep paying its lag wherever it is,
/// because nothing outside a platform fighter was tuned expecting recovery to
/// vanish at a ledge.
#[test]
fn landing_recovery_cancels_when_the_ground_goes_away_only_where_declared() {
    use ambition_platformer2d_core::BodyGroundState;

    // (rule declared, grounded at the tick) -> lag still owed afterwards
    let remaining = |declared: Option<bool>, grounded: bool| -> f32 {
        let mut app = App::new();
        app.insert_resource(crate::rules::ResolvedCombatTuning {
            edge_cancel_recovery: declared.unwrap_or(false),
            ..Default::default()
        });
        app.add_systems(Update, super::edge_cancel_landing_recovery);
        let body = app
            .world_mut()
            .spawn((
                BodyGroundState {
                    on_ground: grounded,
                    ..Default::default()
                },
                ambition_characters::actor::BodyCombat {
                    landing_lag_timer: 0.25,
                    ..Default::default()
                },
            ))
            .id();
        app.update();
        app.world()
            .get::<ambition_characters::actor::BodyCombat>(body)
            .expect("the body survives a tick")
            .landing_lag_timer
    };

    // ARM 1 — THE CANCEL. Declared, and the ground is gone.
    assert_eq!(
        remaining(Some(true), false),
        0.0,
        "a declared edge cancel left the body still paying its landing lag"
    );

    // ARM 2 — AND NOT OTHERWISE. Same airborne body, no declaration.
    assert_eq!(
        remaining(None, false),
        0.25,
        "an undeclared world had its landing lag cancelled anyway"
    );
    assert_eq!(
        remaining(Some(false), false),
        0.25,
        "a world that declared FALSE had its landing lag cancelled anyway"
    );

    // ARM 3 — A GROUNDED BODY KEEPS PAYING, which is the whole point of the
    // lag. Without this arm a rule that simply zeroed every timer would pass.
    assert_eq!(
        remaining(Some(true), true),
        0.25,
        "the lag was cancelled for a body still standing on the ground"
    );
}

/// A MOVE THROWN OUT OF A TURNAROUND COMES OUT THE NEW WAY — the pivot.
///
/// ⭐ THE SAME RULE THE REVERSE AERIAL RUSH USES: a turnaround is finished by
/// whatever you commit to out of it. Jumping resolves it in the movement
/// kernel; acting resolves its DIRECTION here. That is what a pivot grab is,
/// and it needs no move of its own — the existing forward move simply points
/// the other way.
///
/// ⛔ THE WIRING, not `attack_dir_from_axis` — that pure rule is already
/// covered by `attack_dir_is_relative_to_facing`, and it would pass whether or
/// not the selector ever consults the turnaround.
#[test]
fn a_move_thrown_out_of_a_turnaround_points_the_new_way() {
    let started = |turning: bool| -> Option<String> {
        let moveset = MovesetContract {
            verbs: std::collections::BTreeMap::from([
                ("attack_forward".to_string(), "fwd".to_string()),
                ("attack_back".to_string(), "back".to_string()),
            ]),
            moves: vec![gesture_test_move("fwd"), gesture_test_move("back")],
        };
        let (mut app, body) = playing_app(moveset);
        app.world_mut()
            .entity_mut(body)
            .insert(ambition_platformer2d_core::BodyMotionFacts {
                turning_around: turning,
                ..Default::default()
            });
        // Facing RIGHT, stick pressed LEFT: the way a body that just asked to
        // turn around is holding it.
        let mut frame = ambition_characters::actor::control::ActorControlFrame::neutral();
        frame.set_melee_pressed(true);
        frame.attack_axis = ae::LocalAxes::new(-1.0, 0.0);
        *app.world_mut().get_mut::<ActorControl>(body).unwrap() = ActorControl(frame);
        app.update();
        app.world()
            .get::<MovePlayback>(body)
            .map(|p| p.spec.id.clone())
    };

    // BASELINE: not turning, so a leftward press while facing right is a BACK
    // attack. Without this arm the pivot arm could pass on a body that always
    // threw the forward move.
    assert_eq!(
        started(false).as_deref(),
        Some("back"),
        "a leftward press while facing right was not a back attack"
    );

    // THE PIVOT: mid-turnaround the same press comes out FORWARD, because the
    // body has already committed to facing that way.
    assert_eq!(
        started(true).as_deref(),
        Some("fwd"),
        "a move thrown out of a turnaround still pointed the old way — no pivot"
    );
}

/// ⭐⭐ THE THREE TECHNIQUES ARE TWO TOGGLES, AND THE INPUT PICKS THEM.
///
/// Each qualifying input flips the facing; a lateral FLICK inside the window an
/// accepted special opens also reverses the lateral drift.
///
/// ```text
/// back BEFORE the press       flip                   → turnaround-B
/// back flick AFTER the press  flip + reverse drift   → B-reverse
/// both                        flip twice (= no flip)
///                             + reverse drift        → WAVEBOUNCE
/// ```
///
/// ⛔⛔ THESE ARMS USED TO BE RULE COMBINATIONS, and that was the defect: the
/// drift reversal was applied to EVERY back-special, which is the B-reverse
/// final state with no way for one gesture to ask for a different one. The rules
/// still gate — a game that declares no special turn gets none — but WHICH
/// technique comes out is now the player's.
#[test]
fn the_special_turn_techniques_are_chosen_by_the_input_order() {
    /// Press the special with `press_dir` (facing-relative), then optionally
    /// flick the stick to `flick` on the next tick. Reports (facing, drift).
    fn outcome(declared: bool, press_dir: f32, flick: Option<f32>) -> (f32, f32) {
        let moveset = MovesetContract {
            verbs: std::collections::BTreeMap::from([
                ("special_back".to_string(), "back_b".to_string()),
                ("special".to_string(), "neutral_b".to_string()),
            ]),
            moves: vec![gesture_test_move("back_b"), gesture_test_move("neutral_b")],
        };
        let (mut app, body) = playing_app(moveset);
        app.insert_resource(crate::rules::ResolvedCombatTuning {
            special_turn: declared,
            special_turn_reverses_drift: declared,
            ..Default::default()
        });
        // Facing RIGHT and drifting RIGHT.
        {
            let mut kin = app.world_mut().get_mut::<ae::BodyKinematics>(body).unwrap();
            kin.facing = 1.0;
            kin.vel = ae::Vec2::new(200.0, 0.0);
        }
        let mut frame = ambition_characters::actor::control::ActorControlFrame::neutral();
        frame.set_special_pressed(true);
        frame.attack_axis = ae::LocalAxes::new(press_dir, 0.0);
        frame.locomotion = ae::LocalAxes::new(press_dir, 0.0);
        *app.world_mut().get_mut::<ActorControl>(body).unwrap() = ActorControl(frame);
        app.update();
        if let Some(flick) = flick {
            // ⛔⛔ THE FRAME ARRIVES DAMPED, which is what a rooted special
            // publishes: `update.rs` writes the post-integration frame back onto
            // the component, so `locomotion` is ZERO for the whole of a
            // `motion_scale: 0.0` tail — and that is how this repository authors
            // a commitment. The flick has to be read off what the player is
            // HOLDING or the technique is impossible on exactly those moves.
            let mut after = ambition_characters::actor::control::ActorControlFrame::neutral();
            after.locomotion = ae::LocalAxes::new(flick, 0.0);
            let after = after.damped_by_move_motion(0.0);
            *app.world_mut().get_mut::<ActorControl>(body).unwrap() = ActorControl(after);
            app.update();
        }
        let kin = app.world().get::<ae::BodyKinematics>(body).unwrap();
        (kin.facing, kin.vel.x)
    }

    // UNDECLARED: a special comes out the way you face and your drift is your
    // own, however the stick moves. Every world in this repo that says nothing.
    assert_eq!(
        outcome(false, -1.0, Some(1.0)),
        (1.0, 200.0),
        "a world declaring no special turn had its fighter turned anyway"
    );

    // TURNAROUND-B: back before the press, nothing after.
    //
    // ⛔⛔ AND THIS ARM IS THE SAME-FRAME REGRESSION, now that the harness runs
    // the real Trigger → Playback order. `outcome` presses Back and Special on
    // ONE tick — the fresh gesture a player actually makes — so the recognizer
    // sees that same stick later in the same tick. With the press seeding
    // `prev_lateral_sign`, it is not an edge and nothing more happens. Without
    // the seed it was: the facing flipped a second time and the drift reversed,
    // making this `(1.0, -200.0)` — a WAVEBOUNCE out of a plain turnaround.
    assert_eq!(
        outcome(true, -1.0, None),
        (-1.0, 200.0),
        "a back special did not turn the fighter, or it moved drift nobody asked \
         it to — the drift half is a FLICK's to buy now"
    );

    assert_eq!(
        outcome(true, 0.0, Some(1.0)),
        (1.0, 200.0),
        "a forward step after a neutral special must keep the launch direction"
    );

    // B-REVERSE: press forward, flick back. Facing turns AND drift reverses.
    assert_eq!(
        outcome(true, 1.0, Some(-1.0)),
        (-1.0, -200.0),
        "a flick inside the window bought neither the turn nor the drift"
    );

    // WAVEBOUNCE: back before AND a flick after — two flips is no flip, and the
    // drift still reverses. The outcome no rule combination could reach.
    assert_eq!(
        outcome(true, -1.0, Some(1.0)),
        (1.0, -200.0),
        "back-then-flick did not compose: a wavebounce reverses momentum and \
         leaves the fighter facing the way it was"
    );
}

/// THE B-REVERSE WINDOW IS COUNTED IN INPUT TICKS, AT ANY TIME SCALE.
///
/// ⛔⛔ IT USED TO BE SECONDS ON THE SCALED CLOCK. `AttackGestureTuning::flick_window_ticks`
/// was divided by a hardcoded 60.0 into an `f32` and then aged by
/// `WorldTime::sim_dt()` — which hitstop, pause and bullet time all scale — while
/// the ordinary attack flick the same knob authors counts integer ticks. So one
/// authored number meant two different things, and a match running at half speed
/// handed the player twice the ticks of B-reverse opportunity.
///
/// ⭐ THE ARMS STRADDLE THE BOUNDARY, because an arm that only flicks early
/// passes under both clocks. `special_turn_window_ticks` is 4 and it counts
/// SUBSEQUENT ticks, so a flick on the 4th tick after the press still turns and
/// one on the 5th does not — and that pair of answers must not move with
/// `scaled_dt`.
#[test]
fn the_b_reverse_window_is_the_same_number_of_ticks_at_every_time_scale() {
    /// Press Special forward, wait `wait` neutral ticks, then flick Back.
    /// Reports whether the drift reversed — the flick's own half of the turn.
    fn flick_after(scaled_dt: f32, wait: u32) -> bool {
        let moveset = MovesetContract {
            verbs: std::collections::BTreeMap::from([(
                "special".to_string(),
                "neutral_b".to_string(),
            )]),
            moves: vec![gesture_test_move("neutral_b")],
        };
        let (mut app, body) = playing_app(moveset);
        // The SCALED clock only — `wall_dt` is the unscaled one, and a window
        // that had quietly moved to it would pass this test while still being
        // the wrong clock for an input window.
        app.world_mut().resource_mut::<WorldTime>().set_sim_dt(scaled_dt);
        app.insert_resource(crate::rules::ResolvedCombatTuning {
            special_turn: true,
            special_turn_reverses_drift: true,
            ..Default::default()
        });
        {
            let mut kin = app.world_mut().get_mut::<ae::BodyKinematics>(body).unwrap();
            kin.facing = 1.0;
            kin.vel = ae::Vec2::new(200.0, 0.0);
        }
        let mut press = ambition_characters::actor::control::ActorControlFrame::neutral();
        press.set_special_pressed(true);
        *app.world_mut().get_mut::<ActorControl>(body).unwrap() = ActorControl(press);
        app.update();
        for _ in 0..wait {
            let idle = ambition_characters::actor::control::ActorControlFrame::neutral()
                .damped_by_move_motion(0.0);
            *app.world_mut().get_mut::<ActorControl>(body).unwrap() = ActorControl(idle);
            app.update();
        }
        let mut back = ambition_characters::actor::control::ActorControlFrame::neutral();
        back.locomotion = ae::LocalAxes::new(-1.0, 0.0);
        let back = back.damped_by_move_motion(0.0);
        *app.world_mut().get_mut::<ActorControl>(body).unwrap() = ActorControl(back);
        app.update();
        app.world().get::<ae::BodyKinematics>(body).unwrap().vel.x < 0.0
    }

    for (label, dt) in [
        ("full speed", 0.016),
        ("half speed", 0.008),
        ("hitstop", 0.0),
    ] {
        assert!(
            flick_after(dt, 3),
            "at {label} a flick on the 4th tick after the press was refused, and \
             the window is authored to be open there"
        );
        assert!(
            !flick_after(dt, 4),
            "at {label} a flick on the 5th tick after the press still turned the \
             fighter — `special_turn_window_ticks` is FOUR and it counts ticks \
             AFTER the press, so this one is late however slowly the match runs"
        );
    }
}

/// THE DOUBLE-JUMP CANCEL TAKES BACK WHAT THE JUMP PUT IN — NO MORE.
///
/// ⛔⛔ THE ARMS THAT MATTER ARE THE PARTIAL AND THE ZERO. `air_jump_rise_owned`
/// is an AMOUNT, so the cancel sheds `min(owned, actual rise)` rather than
/// zeroing the climb: a fighter whose jump gravity has half-eaten keeps the
/// half it did not buy, and one riding a pure launch keeps all of it. The bool
/// this replaced could only say yes or no, and it said yes to any rise under
/// the body's jump speed for the whole airtime after an air jump — so an aerial
/// deleted the opponent's knockback.
#[test]
fn an_aerial_sheds_only_the_rise_its_own_jump_owns() {
    let rise_after = |declared: bool, owned: f32, grounded: bool| -> f32 {
        let moveset = MovesetContract {
            verbs: std::collections::BTreeMap::from([(
                "attack_air".to_string(),
                "nair".to_string(),
            )]),
            moves: vec![gesture_test_move("nair")],
        };
        let (mut app, body) = playing_app(moveset);
        app.insert_resource(crate::rules::ResolvedCombatTuning {
            double_jump_cancel: declared,
            ..Default::default()
        });
        app.world_mut().entity_mut(body).insert((
            ambition_platformer2d_core::BodyMotionFacts {
                air_jump_rise_owned: owned,
                ..Default::default()
            },
            ambition_platformer2d_core::BodyGroundState {
                on_ground: grounded,
                ..Default::default()
            },
        ));
        // Climbing at 300px/s (negative y is up).
        app.world_mut()
            .get_mut::<ae::BodyKinematics>(body)
            .unwrap()
            .vel = ae::Vec2::new(0.0, -300.0);
        let mut frame = ambition_characters::actor::control::ActorControlFrame::neutral();
        frame.set_melee_pressed(true);
        *app.world_mut().get_mut::<ActorControl>(body).unwrap() = ActorControl(frame);
        app.update();
        -app.world().get::<ae::BodyKinematics>(body).unwrap().vel.y
    };

    // ARM 1 — DECLARED, airborne, the whole climb bought by its own jump.
    assert_eq!(
        rise_after(true, 300.0, false),
        0.0,
        "the aerial did not cancel the jump it was thrown out of"
    );

    // ⛔⛔ ARM 2 — THE PARTIAL. The jump put in 120 of this 300 climb; the other
    // 180 is somebody else's and must survive. A predicate cannot express this
    // arm at all, which is why the fact became a quantity.
    assert_eq!(
        rise_after(true, 120.0, false),
        180.0,
        "the cancel took the whole climb when the jump had only put 120 into it \
         — the rest was an opponent's launch"
    );

    // ARM 3 — UNDECLARED: every world in this repo keeps its full arc.
    assert_eq!(
        rise_after(false, 300.0, false),
        300.0,
        "an undeclared world had its double jump cancelled anyway"
    );

    // ARM 4 — OWNS NOTHING: a pure launch, or a jump gravity already finished.
    assert_eq!(
        rise_after(true, 0.0, false),
        300.0,
        "a climb the body did not own was cancelled — that is somebody's launch"
    );

    // ARM 5 — GROUNDED presses are not aerials, whatever the body owns.
    assert_eq!(
        rise_after(true, 300.0, true),
        300.0,
        "a grounded press cancelled a jump"
    );
}

/// AND IT SHEDS THE BODY'S OWN RISE, NOT WORLD Y.
///
/// ⛔⛔ The consumer read `kin.vel.y`, which is the rise axis only while gravity
/// points down the screen. Under SIDEWAYS gravity a fighter's up IS world X, so
/// the old line shed its lateral DRIFT and left the climb untouched — the exact
/// inversion, in the one situation the frame exists for. The sibling arms above
/// run under default gravity, where the two coincide, so they cannot see this.
#[test]
fn a_double_jump_cancel_sheds_the_bodys_own_rise_under_rotated_gravity() {
    let moveset = MovesetContract {
        verbs: std::collections::BTreeMap::from([("attack_air".to_string(), "nair".to_string())]),
        moves: vec![gesture_test_move("nair")],
    };
    let (mut app, body) = playing_app(moveset);
    app.insert_resource(crate::rules::ResolvedCombatTuning {
        double_jump_cancel: true,
        ..Default::default()
    });
    app.world_mut().entity_mut(body).insert((
        ambition_platformer2d_core::BodyMotionFacts {
            air_jump_rise_owned: 300.0,
            ..Default::default()
        },
        ambition_platformer2d_core::BodyGroundState {
            on_ground: false,
            ..Default::default()
        },
    ));

    // GRAVITY PULLS ALONG +X, so the body's RISE axis is world -X and its
    // side/drift axis is world Y.
    let gravity = ae::Vec2::new(1.0, 0.0);
    let mut resolved =
        ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame::default();
    resolved.publish_resolved_frame(ae::MotionFrame::from_direction(gravity, 900.0));
    app.world_mut().entity_mut(body).insert(resolved);

    // Climbing at 300 along its own up (world -X) and drifting at 200 along its
    // own side (world Y). Both non-zero, so each assertion below is real.
    {
        let mut kin = app.world_mut().get_mut::<ae::BodyKinematics>(body).unwrap();
        kin.facing = 1.0;
        kin.vel = ae::Vec2::new(-300.0, 200.0);
    }
    let mut frame = ambition_characters::actor::control::ActorControlFrame::neutral();
    frame.set_melee_pressed(true);
    *app.world_mut().get_mut::<ActorControl>(body).unwrap() = ActorControl(frame);
    app.update();

    let kin = app.world().get::<ae::BodyKinematics>(body).unwrap();
    assert!(
        kin.vel.x.abs() < 1.0,
        "the climb along the body's OWN up came out at {:.1} instead of 0 — the \
         cancel is shedding world Y, so under this gravity it took the drift and \
         left the rise",
        kin.vel.x
    );
    assert!(
        (kin.vel.y - 200.0).abs() < 1.0,
        "the drift along the body's side changed from 200 to {:.1} — the cancel \
         reached into a component the jump never authored",
        kin.vel.y
    );
}

/// ⛔⛔ AND A REFUSED AERIAL CHANGES NO PHYSICS.
///
/// The cancel used to run in the middle of attack resolution, BEFORE the
/// playing move was asked whether it permits a cancel. A press during a
/// non-cancelable move therefore killed the fighter's rise and then started
/// nothing at all — a proposal with a side effect, the same defect the
/// special-turn was repaired for one commit earlier.
#[test]
fn an_aerial_a_playing_move_refuses_does_not_cancel_the_jump() {
    let moveset = MovesetContract {
        verbs: std::collections::BTreeMap::from([("attack_air".to_string(), "nair".to_string())]),
        moves: vec![gesture_test_move("nair")],
    };
    let (mut app, body) = playing_app(moveset);
    app.insert_resource(crate::rules::ResolvedCombatTuning {
        double_jump_cancel: true,
        ..Default::default()
    });
    app.world_mut().entity_mut(body).insert((
        ambition_platformer2d_core::BodyMotionFacts {
            air_jump_rise_owned: 300.0,
            ..Default::default()
        },
        ambition_platformer2d_core::BodyGroundState {
            on_ground: false,
            ..Default::default()
        },
    ));
    // ALREADY PLAYING a move that authorises no cancel — `gesture_test_move`
    // carries no cancel windows, so this refuses the press below.
    let playing = gesture_test_move("nair");
    app.world_mut()
        .entity_mut(body)
        .insert(MovePlayback::new(playing, 1.0));
    app.world_mut()
        .get_mut::<ae::BodyKinematics>(body)
        .unwrap()
        .vel = ae::Vec2::new(0.0, -300.0);

    let mut frame = ambition_characters::actor::control::ActorControlFrame::neutral();
    frame.set_melee_pressed(true);
    *app.world_mut().get_mut::<ActorControl>(body).unwrap() = ActorControl(frame);
    let started_at = app.world().get::<MovePlayback>(body).map(|p| p.t);
    app.update();

    assert_eq!(
        app.world()
            .get::<MovePlayback>(body)
            .map(|p| p.t == started_at.unwrap()),
        Some(false),
        "the fixture's playing move did not advance, so nothing was actually \
         running to refuse the press"
    );
    assert_eq!(
        -app.world().get::<ae::BodyKinematics>(body).unwrap().vel.y,
        300.0,
        "a press the playing move REFUSED still killed the fighter's rise — a \
         rejected attack changed physics"
    );
}

/// A WAVEBOUNCE REVERSES THE FIGHTER'S OWN LEFT/RIGHT — NOT WORLD X.
///
/// ⛔⛔ It reversed `kin.vel.x` unconditionally, which happens to be the right
/// axis only while gravity points down the screen. Under SIDEWAYS gravity a
/// fighter's left/right IS world Y, so the old line reversed the component the
/// move must leave alone and left the drift untouched — the exact inversion, in
/// the one situation the frame exists for. The old fixture drifted along world X
/// under default gravity, where the two axes coincide, so it could not see this.
#[test]
fn a_wavebounce_reverses_the_bodys_own_side_axis_under_rotated_gravity() {
    let moveset = MovesetContract {
        verbs: std::collections::BTreeMap::from([(
            "special_back".to_string(),
            "back_b".to_string(),
        )]),
        moves: vec![gesture_test_move("back_b")],
    };
    let (mut app, body) = playing_app(moveset);
    app.insert_resource(crate::rules::ResolvedCombatTuning {
        special_turn: true,
        special_turn_reverses_drift: true,
        ..Default::default()
    });

    // GRAVITY PULLS ALONG +X, so the body's side axis is world Y and its
    // "falling" axis is world X — the two are swapped relative to the default.
    let gravity = ae::Vec2::new(1.0, 0.0);
    let mut resolved =
        ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame::default();
    resolved.publish_resolved_frame(ae::MotionFrame::from_direction(gravity, 900.0));
    app.world_mut().entity_mut(body).insert(resolved);

    // Drifting along its OWN side axis (world Y) at 200, and falling along world
    // X at 90. Both components are non-zero so each assertion below is real.
    {
        let mut kin = app.world_mut().get_mut::<ae::BodyKinematics>(body).unwrap();
        kin.facing = 1.0;
        kin.vel = ae::Vec2::new(90.0, 200.0);
    }
    let mut frame = ambition_characters::actor::control::ActorControlFrame::neutral();
    frame.set_special_pressed(true);
    frame.attack_axis = ae::LocalAxes::new(-1.0, 0.0);
    frame.locomotion = ae::LocalAxes::new(-1.0, 0.0);
    *app.world_mut().get_mut::<ActorControl>(body).unwrap() = ActorControl(frame);
    app.update();
    // ⛔ AND THE FLICK IS WHAT BUYS THE DRIFT NOW. The press alone is a
    // turnaround-B; this is the half that reaches for the velocity, which is
    // the half whose AXIS this test is about.
    let mut after = ambition_characters::actor::control::ActorControlFrame::neutral();
    after.locomotion = ae::LocalAxes::new(1.0, 0.0);
    let after = after.damped_by_move_motion(0.0);
    *app.world_mut().get_mut::<ActorControl>(body).unwrap() = ActorControl(after);
    app.update();

    let kin = app.world().get::<ae::BodyKinematics>(body).unwrap();
    assert!(
        (kin.vel.y + 200.0).abs() < 1.0,
        "the drift along the body's OWN side axis came out at {:.1} instead of -200 — \
         the wavebounce is reversing world X, so under this gravity it turned the \
         wrong component entirely",
        kin.vel.y
    );
    assert!(
        (kin.vel.x - 90.0).abs() < 1.0,
        "the component along GRAVITY changed from 90 to {:.1} — a wavebounce turned \
         the body's fall, which is a launch it does not own",
        kin.vel.x
    );
}

/// ⛔⛔ AND THE PIVOT PICKED THE MOVE THE NEW WAY AND THEN MIRRORED IT THE OLD.
///
/// `resolve_attack_gestures` resolves the attack DIRECTION against `-kin.facing`
/// while the body is turning, which is what makes a pivot grab need no move of
/// its own. But the body still HOLDS the old facing, and `start_move` snapshots
/// `kin.facing` into the playback — the value every hit volume is mirrored by
/// and every `start_impulse` is multiplied by. So the correct move came out
/// pointing backwards: the right name, the wrong geometry.
///
/// ⭐ THE SIBLING ARM BELOW CANNOT SEE THIS — it asserts which move STARTED,
/// which was always right. The playback's facing is the half nothing read.
#[test]
fn a_move_thrown_out_of_a_turnaround_is_mirrored_the_new_way() {
    let started_facing = |turning: bool| -> f32 {
        let moveset = MovesetContract {
            verbs: std::collections::BTreeMap::from([("attack".to_string(), "jab".to_string())]),
            moves: vec![gesture_test_move("jab")],
        };
        let (mut app, body) = playing_app(moveset);
        app.world_mut()
            .entity_mut(body)
            .insert(ambition_platformer2d_core::BodyMotionFacts {
                turning_around: turning,
                ..Default::default()
            });
        // Facing RIGHT and pressing LEFT — a body mid-turnaround holds the stick
        // the way it is turning.
        set_frame(&mut app, body, |f| {
            f.attack_axis = ae::LocalAxes::new(-1.0, 0.0);
            f.set_melee_pressed(true);
        });
        app.update();
        app.world()
            .get::<MovePlayback>(body)
            .expect("the press started a move")
            .facing
    };

    assert_eq!(
        started_facing(false),
        1.0,
        "a body that is NOT turning threw its move backwards, so the arm below \
         is measuring the fixture rather than the pivot"
    );
    assert_eq!(
        started_facing(true),
        -1.0,
        "the pivot picked the move by the NEW facing and then mirrored it by the \
         OLD one — the right move came out pointing the way the body had already \
         stopped facing"
    );

    // ⛔⛔ AND A REFUSED PRESS TURNS NOBODY. The flip is committed where the move
    // starts, not where the gesture is resolved — the same rule the special-turn
    // and the double-jump cancel were repaired for.
    let moveset = MovesetContract {
        verbs: std::collections::BTreeMap::from([("attack".to_string(), "jab".to_string())]),
        moves: vec![gesture_test_move("jab")],
    };
    let (mut app, body) = playing_app(moveset);
    app.world_mut()
        .entity_mut(body)
        .insert(ambition_platformer2d_core::BodyMotionFacts {
            turning_around: true,
            ..Default::default()
        });
    // ALREADY PLAYING a move that authorises no cancel, so the press below is
    // refused.
    app.world_mut()
        .entity_mut(body)
        .insert(MovePlayback::new(gesture_test_move("jab"), 1.0));
    set_frame(&mut app, body, |f| {
        f.attack_axis = ae::LocalAxes::new(-1.0, 0.0);
        f.set_melee_pressed(true);
    });
    app.update();
    assert_eq!(
        app.world().get::<ae::BodyKinematics>(body).unwrap().facing,
        1.0,
        "a press the playing move REFUSED still turned the fighter around — a \
         rejected attack changed the body"
    );
}

/// ⛔⛔ THE SWING'S DIRECTION WAS RECONSTRUCTED FROM MOVE-ID SPELLING.
///
/// `synth_swing_from_move` matched the id against a seven-entry canonical
/// vocabulary (`attack_up`, `attack_air_back`, …) and fell through to `Forward`.
/// No shipped fighter spells its moves that way — Pointed authors
/// `polygon_tilt_up`, Pugnacious `polygon_brawler_air_back` — so ALL of them
/// synthesised `Forward`, and animation, the HUD and the gizmos were told the
/// same wrong thing. The comment above it claimed the opposite.
///
/// ⭐ THE DIRECTION IS CAPTURED WHERE IT IS KNOWN and rides the playback. This
/// drives the REAL gesture chain, so it fails if the capture is dropped anywhere
/// between the press and the read model.
///
/// ⛔ THE MOVE IDS HERE ARE DELIBERATELY UNSPELLABLE by the parser that was
/// deleted: a fixture using `attack_up` would have passed before the fix.
#[test]
fn the_read_model_swing_takes_its_direction_from_the_gesture_not_the_move_id() {
    let intent_after = |dir: ae::LocalAxes, grounded: bool| -> AttackIntent {
        let moveset = MovesetContract {
            verbs: std::collections::BTreeMap::from([
                ("attack".to_string(), "polygon_jab".to_string()),
                ("attack_up".to_string(), "polygon_tilt_up".to_string()),
                (
                    "attack_air_back".to_string(),
                    "polygon_brawler_air_back".to_string(),
                ),
            ]),
            moves: vec![
                gesture_test_move("polygon_jab"),
                gesture_test_move("polygon_tilt_up"),
                gesture_test_move("polygon_brawler_air_back"),
            ],
        };
        let (mut app, body) = playing_app(moveset);
        app.world_mut()
            .entity_mut(body)
            .insert(ambition_platformer2d_core::BodyGroundState {
                on_ground: grounded,
                ..Default::default()
            });
        // ⭐ THE REAL READ MODEL, not the field. What consumers read is
        // `melee_swing_of(..).spec.intent`, and asserting on the playback alone
        // would pin the capture while leaving the read model free to keep
        // spelling out the move id — which is exactly what it was doing.
        set_frame(&mut app, body, |f| {
            f.attack_axis = dir;
            f.set_melee_pressed(true);
        });
        app.update();
        assert!(
            app.world().get::<MovePlayback>(body).is_some(),
            "the press started no move, so the read model below is about nothing"
        );
        melee_swing_of(
            app.world().get::<MovePlayback>(body),
            app.world().get::<ActorMoveset>(body),
        )
        .expect("a melee move gives a swing")
        .spec
        .intent
    };

    // UP TILT, authored `polygon_tilt_up`.
    assert_eq!(
        intent_after(ae::LocalAxes::new(0.0, -1.0), true),
        AttackIntent::Up,
        "an up tilt read as {:?} — the read model is still spelling out the \
         move id, and no shipped fighter names its moves that way",
        intent_after(ae::LocalAxes::new(0.0, -1.0), true)
    );

    // BACK AIR, authored `polygon_brawler_air_back`. Facing right, aiming left.
    assert_eq!(
        intent_after(ae::LocalAxes::new(-1.0, 0.0), false),
        AttackIntent::AirBack,
        "a back air read as something else"
    );

    // And the plain jab is still the neutral it always was.
    assert_eq!(
        intent_after(ae::LocalAxes::ZERO, true),
        AttackIntent::Neutral,
        "a neutral jab picked up a direction nobody asked for"
    );
}

/// AND THE PIVOT IS NOT A TILT RULE — A SMASH THROWN OUT OF A TURNAROUND ALSO
/// COMES OUT THE NEW WAY.
///
/// ⭐ THE PARITY ROW "PIVOT SMASH" ASKED FOR NOTHING BUT THIS. It was written
/// blocked on "the ground-turnaround phase in §4", and warned: *do not invent
/// pivot timing only inside attack selection*. Once the phase existed the pivot
/// went in at `resolve_attack_gestures` — the ONE place a facing is folded into
/// an aim — so every attack family inherits it and the smash needs no rule of
/// its own. This arm is the evidence for that claim rather than a second
/// mechanism.
#[test]
fn a_smash_thrown_out_of_a_turnaround_points_the_new_way() {
    let started = |turning: bool| -> Option<String> {
        let moveset = MovesetContract {
            verbs: std::collections::BTreeMap::from([
                ("smash_forward".to_string(), "fsmash".to_string()),
                ("smash_back".to_string(), "bsmash".to_string()),
            ]),
            moves: vec![gesture_test_move("fsmash"), gesture_test_move("bsmash")],
        };
        let (mut app, body) = playing_app(moveset);
        app.world_mut()
            .entity_mut(body)
            .insert(ambition_platformer2d_core::BodyMotionFacts {
                turning_around: turning,
                ..Default::default()
            });
        // Facing RIGHT, smashing LEFT — the way a body that just asked to turn
        // around is holding it. ⛔ A SMASH IS A FLICK THEN A PRESS: the strength
        // comes from a direction arriving just before the button, so pressing
        // both on one tick is a TILT and this fixture would measure nothing.
        set_frame(&mut app, body, |f| {
            f.attack_axis = ae::LocalAxes::new(-1.0, 0.0)
        });
        app.update();
        set_frame(&mut app, body, |f| {
            f.attack_axis = ae::LocalAxes::new(-1.0, 0.0);
            f.set_melee_pressed(true);
        });
        app.update();
        app.world()
            .get::<MovePlayback>(body)
            .map(|p| p.spec.id.clone())
    };

    // BASELINE, without which the pivot arm would pass on a body that always
    // threw the forward smash.
    assert_eq!(
        started(false).as_deref(),
        Some("bsmash"),
        "a leftward smash while facing right was not a BACK smash"
    );
    assert_eq!(
        started(true).as_deref(),
        Some("fsmash"),
        "a smash thrown out of a turnaround still pointed the old way — the pivot \
         reaches tilts but not smashes, which means it was built at the selector \
         rather than where facing is resolved"
    );
}

/// A SPECIAL THAT NEVER STARTS MUST NOT TURN THE FIGHTER.
///
/// ⛔⛔ THE PROPOSAL/ACCEPTANCE BOUNDARY. The special-turn arm flipped `facing`
/// and reversed drift while still RESOLVING which move a press would start, and
/// the resolution can come back `None` — a fighter with no authored special for
/// that direction. So pressing Back+Special turned the body and threw nothing,
/// and holding the press turned it again on every buffered tick.
///
/// ⭐ THE RULE THIS PINS IS GENERAL: proposing may compute, only accepting may
/// mutate. `facing`, `vel` and resource counters are the body's, and a press
/// that starts no move has spent nothing.
#[test]
fn a_back_special_that_starts_no_move_leaves_the_body_alone() {
    // A moveset with NO special at all — every other verb present, so the press
    // is understood and simply has nothing to run.
    let moveset = MovesetContract {
        verbs: std::collections::BTreeMap::from([(
            "attack_forward".to_string(),
            "fwd".to_string(),
        )]),
        moves: vec![gesture_test_move("fwd")],
    };
    let (mut app, body) = playing_app(moveset);
    app.insert_resource(crate::rules::ResolvedCombatTuning {
        special_turn: true,
        special_turn_reverses_drift: true,
        ..Default::default()
    });
    {
        let mut kin = app.world_mut().get_mut::<ae::BodyKinematics>(body).unwrap();
        kin.facing = 1.0;
        kin.vel = ae::Vec2::new(200.0, 0.0);
    }

    let mut frame = ambition_characters::actor::control::ActorControlFrame::neutral();
    frame.set_special_pressed(true);
    frame.attack_axis = ae::LocalAxes::new(-1.0, 0.0);
    *app.world_mut().get_mut::<ActorControl>(body).unwrap() = ActorControl(frame);
    // Several ticks: a buffered press that mutates would do it repeatedly, which
    // is worse than doing it once and is what a single-tick arm would miss.
    for _ in 0..4 {
        app.update();
    }

    assert!(
        app.world().get::<MovePlayback>(body).is_none(),
        "the fixture started a move, so it cannot say anything about a press that \
         starts none"
    );
    let kin = app.world().get::<ae::BodyKinematics>(body).unwrap();
    assert_eq!(
        kin.facing, 1.0,
        "a Back+Special that started NO move turned the fighter anyway — the turn \
         is applied while the move is still being resolved, and the resolution \
         came back empty"
    );
    assert!(
        (kin.vel.x - 200.0).abs() < 1.0,
        "a Back+Special that started no move reversed the drift anyway (vel.x is \
         {:.1}, was 200)",
        kin.vel.x
    );
}

/// A ROLL'S RECOVERY REFUSES MOVES; A SPOT DODGE'S DOES NOT EXIST.
///
/// ⛔⛔ `dodge_roll_endlag` WAS CANONICAL STATE NOTHING CONSULTED — rollback
/// state, ticked every frame, published as a fact, read by animation and the
/// brain, and refusing nothing. A roll's punish window was recorded and not
/// implemented, so a fighter could roll and attack out of the recovery it had
/// just bought.
///
/// ⭐ THE GATE WAS BLOCKED ON A REAL PRECONDITION AND IT IS NOW MET. The kernel
/// used to arm this timer off `dodge_roll_timer`'s expiry, which the SPOT DODGE
/// shares, so gating here silenced fighters that had only spot-dodged. HEAD arms
/// it only for a roll (`!state.spot_dodging`), which is what makes the refusal
/// safe — and the launch test that failure was recorded against passes now.
#[test]
fn a_roll_recovery_refuses_a_move_and_a_spot_dodge_owes_nothing() {
    let started = |endlag: bool| -> Option<String> {
        let moveset = MovesetContract {
            verbs: std::collections::BTreeMap::from([(
                "attack_forward".to_string(),
                "fwd".to_string(),
            )]),
            moves: vec![gesture_test_move("fwd")],
        };
        let (mut app, body) = playing_app(moveset);
        app.world_mut()
            .entity_mut(body)
            .insert(ambition_platformer2d_core::BodyMotionFacts {
                dodge_roll_endlag: endlag,
                ..Default::default()
            });
        let mut frame = ambition_characters::actor::control::ActorControlFrame::neutral();
        frame.set_melee_pressed(true);
        frame.attack_axis = ae::LocalAxes::new(1.0, 0.0);
        *app.world_mut().get_mut::<ActorControl>(body).unwrap() = ActorControl(frame);
        app.update();
        app.world()
            .get::<MovePlayback>(body)
            .map(|p| p.spec.id.clone())
    };

    // ⛔ THE CONTROL FIRST: without it a gate that refused EVERYTHING would pass.
    assert_eq!(
        started(false).as_deref(),
        Some("fwd"),
        "a body owing no roll recovery could not attack at all, so the refusal \
         below proves nothing"
    );
    assert_eq!(
        started(true).as_deref(),
        None,
        "a fighter attacked out of the roll recovery it had just bought — the \
         punish window is published and nothing refuses on it"
    );
}

// ── THE STORED CHARGE ────────────────────────────────────────────────────
//
// Samus/Mewtwo parity, which is two properties: a full charge WAITS instead of
// firing itself, and an interrupted one is BANKED for the next press. Both are
// off by default, so each arm below has to author `stores: true` — and the
// paired arm that leaves it false is what stops these from passing against an
// implementation that always stores.

/// The charging smash, but with a policy that banks.
use bevy::ecs::system::RunSystemOnce as _;

fn storing_smash() -> MoveSpec {
    let mut spec = charging_smash();
    spec.move_charge = Some(ambition_entity_catalog::MoveChargeSpec {
        hold_at_s: CHARGE_HOLD_AT_S,
        max_hold_s: CHARGE_MAX_HOLD_S,
        stores: true,
        roots: true,
        sustain: ChargeSustain::WhileHeld,
    });
    spec
}

fn storing_charge_app() -> (App, Entity) {
    let (mut app, body) = smash_charge_app();
    let mut moveset = app
        .world_mut()
        .get_mut::<ActorMoveset>(body)
        .expect("the harness body carries a moveset");
    for spec in &mut moveset.0.moves {
        if spec.id == "fsmash" {
            *spec = storing_smash();
        }
    }
    (app, body)
}

fn banked(app: &App, body: Entity) -> Option<f32> {
    app.world()
        .get::<super::StoredMoveCharge>(body)
        .map(|stored| stored.held_s)
}

/// Hold past the maximum and the shot does NOT go off by itself.
#[test]
fn a_storing_charge_waits_at_maximum_instead_of_firing_itself() {
    let (mut app, body) = storing_charge_app();
    press_smash(&mut app, body, true);
    // Well past `CHARGE_MAX_HOLD_S` — the point at which an ordinary smash
    // releases whether or not the button is down.
    for _ in 0..90 {
        app.update();
    }
    let charge = charge_of(&app, body);
    assert!(
        charge.charging(),
        "a stored shot at maximum must WAIT for the button, and this one fired \
         itself"
    );
    assert!(
        (charge.fraction() - 1.0).abs() < 1e-3,
        "…at a FULL charge, and it is at {}",
        charge.fraction()
    );
}

/// ⛔ THE PAIRED ARM. The same hold on a policy that does NOT store still fires
/// itself at the maximum — so the test above is about `stores` and not about
/// the maximum having quietly stopped working.
#[test]
fn a_non_storing_charge_still_fires_itself_at_maximum() {
    let (mut app, body) = smash_charge_app();
    press_smash(&mut app, body, true);
    for _ in 0..90 {
        app.update();
    }
    assert!(
        app.world().get::<MovePlayback>(body).is_none() || !charge_of(&app, body).charging(),
        "an ordinary smash held past its maximum must release on its own"
    );
}

/// Interrupted mid-charge, the hold is banked and the NEXT press resumes it.
#[test]
fn an_interrupted_charge_is_banked_and_the_next_press_resumes_it() {
    let (mut app, body) = storing_charge_app();
    press_smash(&mut app, body, true);
    // Long enough to be well into the fill and nowhere near full.
    for _ in 0..12 {
        app.update();
    }
    let accrued = charge_of(&app, body).held_s;
    assert!(
        accrued > 0.0,
        "the hold must have accrued something to bank"
    );

    // INTERRUPTED — the move is torn down through the one teardown path, which
    // is what a hit, a grab or a landing does to it.
    let mut playback = app
        .world_mut()
        .get_mut::<MovePlayback>(body)
        .expect("the smash is still playing")
        .clone();
    app.world_mut()
        .run_system_once(move |mut commands: Commands| {
            super::cancel_move_playback(
                &mut commands,
                body,
                &mut playback,
                super::MoveEnd::Interrupted,
            );
        })
        .expect("the teardown runs");
    assert_eq!(
        banked(&app, body),
        Some(accrued),
        "an interrupted charge must be banked, not lost"
    );

    // The next press starts from the bank rather than from zero.
    press_smash(&mut app, body, true);
    let resumed = charge_of(&app, body);
    assert!(
        resumed.held_s >= accrued,
        "the next press must resume from the bank ({accrued}), and it started \
         at {}",
        resumed.held_s
    );
}

/// ⛔ FIRING SPENDS IT. A shot that went off is the payoff; leaving the bank
/// behind would hand the fighter a permanently full charge after one hold.
#[test]
fn firing_the_shot_spends_the_bank() {
    let (mut app, body) = storing_charge_app();
    press_smash(&mut app, body, true);
    for _ in 0..12 {
        app.update();
    }
    // Let go: the charge RELEASES and the move plays out to its end, which
    // tears it down through the same path.
    set_frame(&mut app, body, |f| {
        f.set_melee_held(false);
        f.set_melee_released(true);
    });
    for _ in 0..90 {
        app.update();
    }
    assert_eq!(
        banked(&app, body),
        None,
        "a shot that went off must leave no bank behind"
    );
}

/// ⛔ THE BANK IS KEYED BY MOVE ID, so a stored power ball cannot come out of a
/// forward smash.
#[test]
fn a_bank_made_by_one_move_does_not_feed_another() {
    let (mut app, body) = storing_charge_app();
    app.world_mut()
        .entity_mut(body)
        .insert(super::StoredMoveCharge {
            move_id: "some_other_move".to_string(),
            held_s: CHARGE_MAX_HOLD_S,
        });
    press_smash(&mut app, body, true);
    let charge = charge_of(&app, body);
    assert!(
        charge.held_s < CHARGE_MAX_HOLD_S,
        "a bank belonging to another move must not seed this one, and this \
         charge started at {}",
        charge.held_s
    );
}

/// A KO'd fighter does NOT come back holding the shot it was charging.
///
/// ⛔⛔ THE TEARDOWN USED TO INFER STORAGE FROM THE PLAYBACK ALONE: *"a charge
/// that never RELEASED is a shot that never went off, so the move was
/// interrupted and what it had is banked."* True of a clank, a grab, a landing.
/// FALSE of a death — and death goes through the SAME canonical teardown, so a
/// fighter knocked out mid-charge respawned with the charge banked and carried
/// it across a stock boundary.
///
/// ⭐ THE PAIRED ARM IS THE ONE ABOVE. `an_interrupted_charge_is_banked_...`
/// proves the bank still happens; without that pair, "clear it on death" and
/// "never bank at all" are the same test.
#[test]
fn a_charge_interrupted_by_leaving_play_is_not_banked() {
    let (mut app, body) = storing_charge_app();
    press_smash(&mut app, body, true);
    for _ in 0..12 {
        app.update();
    }
    let accrued = charge_of(&app, body).held_s;
    assert!(
        accrued > 0.0,
        "premise: the hold must have accrued something, or 'not banked' is \\
         vacuous — there would be nothing to bank either way"
    );

    let mut playback = app
        .world_mut()
        .get_mut::<MovePlayback>(body)
        .expect("the smash is still playing")
        .clone();
    app.world_mut()
        .run_system_once(move |mut commands: Commands| {
            super::cancel_move_playback(
                &mut commands,
                body,
                &mut playback,
                super::MoveEnd::LeftPlay,
            );
        })
        .expect("the teardown runs");

    assert_eq!(
        banked(&app, body),
        None,
        "a fighter that left play banked its charge — it will respawn holding a \\
         shot it never put away, across a stock boundary"
    );
}

/// Leaving play clears a charge banked EARLIER, not just the one in flight.
///
/// ⛔ THE HALF THAT IS NOT ABOUT THE CURRENT MOVE. An already-banked
/// `StoredMoveCharge` had no death or reset cleanup anywhere, so a fighter who
/// stowed a shot and then died kept it — the teardown only ever looked at the
/// playback it was tearing down.
#[test]
fn leaving_play_clears_a_charge_that_was_already_banked() {
    let (mut app, body) = storing_charge_app();
    press_smash(&mut app, body, true);
    for _ in 0..12 {
        app.update();
    }
    let mut playback = app
        .world_mut()
        .get_mut::<MovePlayback>(body)
        .expect("the smash is still playing")
        .clone();
    let stow = playback.clone();
    app.world_mut()
        .run_system_once(move |mut commands: Commands| {
            let mut stow = stow.clone();
            super::cancel_move_playback(
                &mut commands,
                body,
                &mut stow,
                super::MoveEnd::Interrupted,
            );
        })
        .expect("the stow runs");
    assert!(
        banked(&app, body).is_some(),
        "premise: there must BE a bank before this arm can prove it is cleared"
    );

    // A later death, with no charging move of its own in hand.
    app.world_mut()
        .run_system_once(move |mut commands: Commands| {
            super::cancel_move_playback(
                &mut commands,
                body,
                &mut playback,
                super::MoveEnd::LeftPlay,
            );
        })
        .expect("the teardown runs");
    assert_eq!(
        banked(&app, body),
        None,
        "the bank survived a death that happened after it was stowed"
    );
}

/// ⭐⭐ THE DELIBERATE STOW — a fighter decides to put the charge away.
///
/// ⛔⛔ BANKING ONLY HAPPENED TO YOU. A charge was banked whenever something
/// INTERRUPTED the hold, so the way to keep one was to be hit; there was no way
/// to choose it. Sitting on a full charge waiting to be interrupted is not the
/// plan the move exists for.
///
/// ⛔ THE GUARD IS THE BUTTON, which is the genre's answer and needs nothing new
/// on the body. ⛔ And the gate is the AUTHORED POLICY: the paired arm below
/// holds the guard over a charge that does NOT store and gets no bank, so this
/// is about `stores` rather than about shield cancelling anything.
///
/// The whole flow, in order: partial charge → stow → the bank exists and the
/// move is over → the next press RESUMES from the bank rather than from zero.
#[test]
fn holding_the_guard_puts_a_storing_charge_away_and_the_next_press_resumes_it() {
    let (mut app, body) = storing_charge_app();
    app.add_systems(Update, super::stow_a_stored_charge_on_guard);
    press_smash(&mut app, body, true);
    for _ in 0..12 {
        app.update();
    }
    let accrued = charge_of(&app, body).held_s;
    assert!(
        accrued > 0.0,
        "the hold accrued nothing, so there is no charge to put away"
    );
    assert_eq!(banked(&app, body), None, "nothing is banked yet");

    // THE DECISION. Guard up, and it is the only thing that changes.
    set_frame(&mut app, body, |f| f.set_shield_held(true));
    app.update();

    assert_eq!(
        playing(&app, body),
        None,
        "the move is still running after the fighter put its charge away"
    );
    let stowed = banked(&app, body).expect("the guard press banked nothing");
    assert!(
        (stowed - accrued).abs() < 0.05,
        "the bank holds {stowed}s where the charge stood at {accrued}s — a stow \
         must put away the shot the player was holding, not a different one"
    );

    // AND THE NEXT PRESS RESUMES IT. Guard down, press again, and the charge
    // starts from the bank instead of from zero.
    set_frame(&mut app, body, |f| f.set_shield_held(false));
    press_smash(&mut app, body, true);
    app.update();
    let resumed = charge_of(&app, body).held_s;
    assert!(
        resumed >= stowed - 0.05,
        "the next press started at {resumed}s with {stowed}s in the bank — a \
         stored charge that does not come back is a charge you threw away"
    );
}

/// ⛔ THE PAIRED ARM. The same guard press over a charge whose policy does NOT
/// store banks nothing — so the arm above is about `stores`, not about the
/// guard cancelling every charge into a bank.
#[test]
fn the_guard_banks_nothing_from_a_charge_that_does_not_store() {
    let (mut app, body) = smash_charge_app();
    app.add_systems(Update, super::stow_a_stored_charge_on_guard);
    press_smash(&mut app, body, true);
    for _ in 0..12 {
        app.update();
    }
    assert!(
        charge_of(&app, body).held_s > 0.0,
        "poison: nothing accrued, so the arm below cannot tell a refused stow \
         from an empty charge"
    );
    set_frame(&mut app, body, |f| f.set_shield_held(true));
    app.update();
    assert_eq!(
        banked(&app, body),
        None,
        "an ordinary smash was banked by a guard press; only a policy that says \
         `stores` has a bank to put a shot in"
    );
}

// ---------------------------------------------------------------------------
// THE AIM LATCH — what an AIMED SPECIAL is aimed by.
//
// ⭐⭐ THE MECHANIC THESE ARMS DEFEND is the genre's aimed teleport: a small
// window in which any direction the player gives aims the move, and straight UP
// when they give none. Two halves have to hold for that to be true, and each
// one failed on its own before this existed — the stick has to be READABLE
// during a committed move, and a direction given inside the window has to
// SURVIVE being released.
//
// ⛔⛔ EVERY ARM RUNS THE REAL `advance_move_playback`. The latch is one
// assignment; what was wrong was never the assignment but WHICH FIELD it read,
// and only the real system reads the real field.
// ---------------------------------------------------------------------------

/// A rooted special — the shape EVERY aimed special has. `hitless_special`
/// authors `motion_scale: 0.0` across the whole timeline, which is how this
/// repository writes a commitment, and it is exactly the authoring that makes
/// the damped stick unreadable.
fn rooted_special() -> MoveSpec {
    ambition_entity_catalog::authoring::hitless_special("committed", "special_up", 0.18, 0.48)
}

/// The stick as a body actually carries it INSIDE a rooted move: the intent the
/// player is holding, damped to nothing by the move's own motion lock.
///
/// ⛔ THROUGH `damped_by_move_motion`, not by hand-zeroing `locomotion`. That
/// function is what the integrator really calls, and it is the one place that
/// records the undamped value — a fixture that zeroed the field itself would
/// have handed the latch a stick production never gives it.
fn rooted_stick(local: ae::Vec2) -> ambition_characters::actor::control::ActorControlFrame {
    ambition_characters::actor::control::ActorControlFrame {
        locomotion: ae::LocalAxes::from_vec(local),
        ..ambition_characters::actor::control::ActorControlFrame::neutral()
    }
    .damped_by_move_motion(0.0)
}

/// Play a rooted special for one tick per frame in `sticks` and report the aim
/// latch it left behind.
fn latch_after(
    sticks: &[ambition_characters::actor::control::ActorControlFrame],
) -> Option<ae::Vec2> {
    let mut app = App::new();
    app.insert_resource(ambition_characters::actor::character_catalog::CharacterCatalog::empty());
    app.init_resource::<crate::authored_volumes::AuthoredAttackVolumeResolver>();
    app.add_message::<HitEvent>();
    app.add_message::<crate::hitbox::LandedBodyHit>();
    app.add_message::<crate::hitbox::ParriedBodyHit>();
    app.add_message::<crate::guard::DeflectedBodyHit>();
    app.add_message::<ambition_sfx::OwnedSfxMessage>();
    app.add_message::<MoveEventMessage>();
    app.add_message::<ambition_vfx::vfx::VfxInRoom>();
    app.init_resource::<WorldTime>();
    app.world_mut().resource_mut::<WorldTime>().set_sim_dt(0.016);
    app.world_mut().resource_mut::<WorldTime>().set_wall_dt(0.016);
    app.add_systems(Update, advance_move_playback);
    let body = app
        .world_mut()
        .spawn((
            ae::BodyKinematics {
                canonical_size: ae::Vec2::new(16.0, 32.0),
                facing: 1.0,
                ..Default::default()
            },
            ActorFaction::Player,
            // ⛔ NO SEED. `with_aimed_stick` is the press's own half; these arms
            // are about what the WINDOW collects, so the latch starts empty and
            // every value in it got there through the system under test.
            MovePlayback::new(rooted_special(), 1.0),
            ActorControl(ambition_characters::actor::control::ActorControlFrame::neutral()),
        ))
        .id();
    for frame in sticks {
        app.world_mut().get_mut::<ActorControl>(body).unwrap().0 = *frame;
        app.update();
    }
    app.world()
        .get::<MovePlayback>(body)
        .expect("the special is still playing")
        .aimed_stick
}

/// ⛔⛔ THE DEFECT, NAMED. A committed move damps `locomotion` to zero for its
/// whole duration, so the latch has to read the UNDAMPED axis or an aimed
/// special cannot be aimed at all — which is what shipped: the Director's
/// teleport read `locomotion`, found nothing, fell back to FACING and fired him
/// sideways off the stage every time.
#[test]
fn a_rooted_move_latches_the_stick_the_player_is_holding_not_the_one_it_may_move_by() {
    let up = ae::Vec2::new(0.0, -1.0);
    let frame = rooted_stick(up);
    // The premise this arm rests on: the field a naive read would use IS zero
    // here. Without this the assertion below passes against an implementation
    // that reads `locomotion` on a body that was never damped.
    assert_eq!(
        frame.locomotion.vec(),
        ae::Vec2::ZERO,
        "poison: the fixture is not damped, so this arm cannot tell the two \
         axes apart"
    );
    assert_eq!(
        latch_after(&[frame, frame, frame]),
        Some(up),
        "a player holding UP through a committed move latched nothing — the \
         latch is reading the axis the move already zeroed"
    );
}

/// ⭐⭐ THE WINDOW. A direction given and RELEASED inside the move still aimed
/// it. This is the whole of what Jon asked for — *"a small window to input any
/// direction and the user can aim the teleport like that"* — and it is the half
/// a live read at the acting frame cannot do: eleven frames after the press,
/// the flick is long over.
#[test]
fn a_direction_released_inside_the_window_still_aimed_the_move() {
    let left = ae::Vec2::new(-1.0, 0.0);
    let neutral = rooted_stick(ae::Vec2::ZERO);
    assert_eq!(
        latch_after(&[rooted_stick(left), neutral, neutral, neutral]),
        Some(left),
        "letting go of the stick retracted an aim the player had already given"
    );
}

/// ⛔ THE PAIRED ARM, and it is what makes the default reachable: a stick that
/// never left neutral latches NOTHING, so the technique reading this is free to
/// state its own fallback. A latch that quietly seeded itself with facing would
/// make every "no aim" arm downstream untestable.
#[test]
fn a_stick_that_never_left_neutral_latches_nothing() {
    let neutral = rooted_stick(ae::Vec2::ZERO);
    assert_eq!(
        latch_after(&[neutral, neutral, neutral]),
        None,
        "a player who asked for nothing was recorded as asking for something"
    );
}

/// ⛔⛔ THE LAST DIRECTION WINS, which is what makes the window an AIM rather
/// than a record of the press. A player who pushes up to buy the up-special and
/// then steers left inside the window has asked for left.
#[test]
fn a_later_direction_in_the_window_replaces_an_earlier_one() {
    let up = ae::Vec2::new(0.0, -1.0);
    let left = ae::Vec2::new(-1.0, 0.0);
    assert_eq!(
        latch_after(&[rooted_stick(up), rooted_stick(left)]),
        Some(left),
        "the first direction of the window stuck, so the window cannot be aimed"
    );
}

/// ⛔⛔ THE DEADZONE IS A MAGNITUDE, so it gets an arm on each side of it. A
/// stick resting a little off centre must not aim a recovery — that is the
/// failure mode a deadzone exists for, and it is invisible to an arm that only
/// ever pushes the stick fully.
#[test]
fn a_stick_under_the_bodys_deadzone_is_not_a_direction() {
    let tuning = ambition_characters::actor::attack_gesture::AttackGestureTuning::default();
    let under = tuning.directional_deadzone - 0.1;
    let over = tuning.directional_deadzone + 0.1;
    assert_eq!(
        latch_after(&[rooted_stick(ae::Vec2::new(under, 0.0))]),
        None,
        "a stick resting inside the deadzone aimed the move"
    );
    assert_eq!(
        latch_after(&[rooted_stick(ae::Vec2::new(over, 0.0))]),
        Some(ae::Vec2::new(over, 0.0)),
        "a stick past the deadzone did not aim the move"
    );
}

/// ⭐⭐ THE PRESS IS THE FIRST SAMPLE IN THE WINDOW. An up-special exists
/// because the player pushed up, and the component that collects the window is
/// inserted through `Commands` — so the first tick that could sample the stick
/// is already a tick late, and a fighter who pressed and released inside that
/// tick would have aimed nothing.
///
/// ⛔ THE REAL PRESS CHAIN, gesture → buffer → trigger, because what is being
/// asserted is that the ACCEPTANCE carries the aim, not that a constructor can.
///
/// ⛔ AND THE FIXTURE PUSHES ONE STICK, not two. `brain/player.rs` assigns the
/// same local axis to `attack_axis` and `locomotion`; a fixture that aimed the
/// press with one and the window with the other would be inventing a body no
/// controller produces.
#[test]
fn the_press_that_bought_an_up_special_is_the_first_thing_in_its_aim_window() {
    let mut app = App::new();
    app.add_message::<MoveEventMessage>();
    app.add_message::<ambition_vfx::vfx::VfxInRoom>();
    app.init_resource::<WorldTime>();
    app.world_mut().resource_mut::<WorldTime>().set_sim_dt(0.016);
    app.world_mut().resource_mut::<WorldTime>().set_wall_dt(0.016);
    app.add_systems(
        Update,
        (
            resolve_attack_gestures,
            buffer_combat_action_presses,
            trigger_moveset_moves,
        )
            .chain(),
    );
    let moveset = MovesetContract {
        verbs: std::collections::BTreeMap::from([(
            "special_up".to_string(),
            "committed".to_string(),
        )]),
        moves: vec![rooted_special()],
    };
    // UP is toward the head, which is local `-y`.
    let up = ae::Vec2::new(0.0, -1.0);
    let mut frame = ambition_characters::actor::control::ActorControlFrame::neutral();
    frame.set_special_pressed(true);
    frame.attack_axis = ae::LocalAxes::from_vec(up);
    frame.locomotion = ae::LocalAxes::from_vec(up);
    let body = app
        .world_mut()
        .spawn((
            ae::BodyKinematics {
                facing: 1.0,
                ..Default::default()
            },
            ActorFaction::Enemy,
            ActorMoveset(moveset),
            ActorControl(frame),
        ))
        .id();
    app.update();
    let playback = app
        .world()
        .get::<MovePlayback>(body)
        .expect("the up-special was accepted");
    assert_eq!(
        playback.spec.id, "committed",
        "poison: the wrong move started"
    );
    assert_eq!(
        playback.aimed_stick,
        Some(up),
        "the press that bought the up-special did not seed its aim window, so a \
         fighter who taps and lets go inside one tick has aimed nothing"
    );
}

/// ⛔ THE PAIRED ARM. A special pressed with the stick at rest starts its window
/// EMPTY, which is what leaves the technique free to state its own default —
/// straight up, for a teleport recovery.
#[test]
fn a_special_pressed_with_a_resting_stick_opens_an_empty_aim_window() {
    let mut app = App::new();
    app.add_message::<MoveEventMessage>();
    app.add_message::<ambition_vfx::vfx::VfxInRoom>();
    app.init_resource::<WorldTime>();
    app.world_mut().resource_mut::<WorldTime>().set_sim_dt(0.016);
    app.world_mut().resource_mut::<WorldTime>().set_wall_dt(0.016);
    app.add_systems(
        Update,
        (
            resolve_attack_gestures,
            buffer_combat_action_presses,
            trigger_moveset_moves,
        )
            .chain(),
    );
    let moveset = MovesetContract {
        verbs: std::collections::BTreeMap::from([(
            SPECIAL_VERB.to_string(),
            "committed".to_string(),
        )]),
        moves: vec![rooted_special()],
    };
    let mut frame = ambition_characters::actor::control::ActorControlFrame::neutral();
    frame.set_special_pressed(true);
    let body = app
        .world_mut()
        .spawn((
            ae::BodyKinematics {
                facing: 1.0,
                ..Default::default()
            },
            ActorFaction::Enemy,
            ActorMoveset(moveset),
            ActorControl(frame),
        ))
        .id();
    app.update();
    assert_eq!(
        app.world()
            .get::<MovePlayback>(body)
            .expect("the neutral special was accepted")
            .aimed_stick,
        None,
        "a resting stick seeded an aim, which would make the technique's own \
         default unreachable"
    );
}

/// ⛔⛔ "ANY ACTION PRESS" MEANT ATTACK OR SPECIAL, AND NOTHING ELSE.
///
/// `ChargeSustain::UntilPressedAgain`'s comment has long said the Performer ends
/// her trapdoor beat by *"pressing a non-move action"*, with movement — the
/// stick, the jump, the dash — deliberately excluded. The check read the
/// RESOLVED ATTACK GESTURE, which carries Attack and Special and nothing else,
/// so the component it consulted could not express the rule it was asserting: a
/// grab, a taunt, a projectile or an Interact left the freeze running.
///
/// ⭐ THE RULE IS NAMED ONCE NOW, on the body-semantic frame that can express
/// it: `ActorControlFrame::action_press_that_is_not_movement`.
///
/// ⛔ AND THE CONTRAST IS HALF THE TEST. A fix that ended the beat on ANY input
/// would end it on the steering the beat exists for, so the movement arm below
/// must stay green.
mod until_pressed_again_ends_on_any_action {
    use super::*;

    /// Bring a body to a held `UntilPressedAgain` freeze, then hand the caller
    /// the app to press something into.
    fn frozen_under_the_trapdoor() -> (App, Entity) {
        let (mut app, body) = smash_charge_app();
        {
            let mut moveset = app
                .world_mut()
                .get_mut::<ActorMoveset>(body)
                .expect("the fixture body carries a moveset");
            for m in &mut moveset.0.moves {
                if let Some(policy) = m.move_charge.as_mut() {
                    policy.sustain = ambition_entity_catalog::ChargeSustain::UntilPressedAgain;
                    policy.max_hold_s = 10.0;
                }
            }
        }
        // Press and RELEASE: an `UntilPressedAgain` freeze holds itself, so the
        // button coming up must not end it.
        press_smash(&mut app, body, false);
        for _ in 0..6 {
            app.update();
        }
        let held = app
            .world()
            .get::<MovePlayback>(body)
            .expect("the move is playing")
            .clone();
        assert!(
            held.charge.is_some_and(|c| c.charging()),
            "the premise: the freeze must be holding ITSELF with the button up, \
             t = {}",
            held.t
        );
        (app, body)
    }

    fn still_frozen(app: &App, body: Entity) -> bool {
        app.world()
            .get::<MovePlayback>(body)
            .and_then(|pb| pb.charge)
            .is_some_and(|c| c.charging())
    }

    #[test]
    fn a_grab_ends_it() {
        let (mut app, body) = frozen_under_the_trapdoor();
        set_frame(&mut app, body, |f| f.set_grab_pressed(true));
        app.update();
        assert!(!still_frozen(&app, body), "a grab left the freeze running");
    }

    #[test]
    fn a_taunt_ends_it() {
        let (mut app, body) = frozen_under_the_trapdoor();
        set_frame(&mut app, body, |f| f.set_taunt_pressed(true));
        app.update();
        assert!(!still_frozen(&app, body), "a taunt left the freeze running");
    }

    #[test]
    fn a_projectile_ends_it() {
        let (mut app, body) = frozen_under_the_trapdoor();
        set_frame(&mut app, body, |f| f.set_projectile_pressed(true));
        app.update();
        assert!(
            !still_frozen(&app, body),
            "a projectile press left the freeze running"
        );
    }

    #[test]
    fn an_interact_ends_it() {
        let (mut app, body) = frozen_under_the_trapdoor();
        set_frame(&mut app, body, |f| f.set_interact_pressed(true));
        app.update();
        assert!(
            !still_frozen(&app, body),
            "an interact left the freeze running"
        );
    }

    /// ⛔ THE CONTRAST. Steering under the stage is the whole reason the beat
    /// lasts a second; none of it may end anything. Green before this change and
    /// after — that is the point of it.
    #[test]
    fn steering_jumping_dashing_and_blinking_do_not_end_it() {
        for (label, edit) in [
            (
                "locomotion",
                (|f: &mut ambition_characters::actor::control::ActorControlFrame| {
                    f.locomotion = ae::LocalAxes::X;
                })
                    as fn(&mut ambition_characters::actor::control::ActorControlFrame),
            ),
            ("jump", |f| f.set_jump_pressed(true)),
            ("dash", |f| f.set_burst_pressed(true)),
            ("fast fall", |f| f.set_fast_fall_pressed(true)),
            ("blink", |f| f.set_blink_pressed(true)),
            ("pogo", |f| f.set_pogo_pressed(true)),
            ("fly toggle", |f| f.set_fly_toggle_pressed(true)),
        ] {
            let (mut app, body) = frozen_under_the_trapdoor();
            set_frame(&mut app, body, edit);
            app.update();
            assert!(
                still_frozen(&app, body),
                "{label} ended the freeze — it is how she MOVES down there"
            );
        }
    }
}

/// THE AUTHORED FLOW: what happens next, based on what happened before.
mod technique_flow {
    use super::*;
    use ambition_entity_catalog::{FlowNode, FlowSignal, TechniqueFlow};

    #[derive(Resource, Default)]
    struct FlowEffects(Vec<String>);

    fn capture_effects(
        mut reader: MessageReader<MoveEventMessage>,
        mut cap: ResMut<FlowEffects>,
    ) {
        for ev in reader.read() {
            if let MoveEventKind::Effect(effect) = &ev.kind {
                cap.0.push(effect.key.clone());
            }
        }
    }

    fn effect(key: &str, then: u16) -> FlowNode {
        FlowNode::Emit {
            effect: ambition_entity_catalog::EffectRef {
                key: key.to_string(),
                params: ambition_entity_catalog::ParamValue::default(),
            },
            then,
        }
    }

    /// A move that plays a flow and nothing else: the timeline is empty so the
    /// only thing under test is the flow.
    /// ⭐ `validate` is FALSE for exactly one fixture: the cyclic flow, which
    /// `problems()` correctly rejects for having no reachable `Finish`. That the
    /// authoring validator catches it is the point — the runtime budget exists
    /// for the cycles it cannot catch, and the only way to test the budget is to
    /// hand the interpreter something the validator would have refused.
    fn move_with_validity(
        flow: TechniqueFlow,
        validate: bool,
    ) -> ambition_entity_catalog::MoveSpec {
        // Built from the shared melee helper rather than parsed: `ron` is an
        // OPTIONAL dependency of this crate, so a RON fixture here compiles
        // under some feature sets and not others.
        let mut spec = simple_melee(&SimpleMeleeParams::default());
        spec.id = "flow_move".to_string();
        spec.duration_s = 5.0;
        spec.events.clear();
        if validate {
            assert_eq!(
                flow.problems(),
                Vec::<String>::new(),
                "the fixture flow is invalid before the interpreter ever sees it"
            );
        }
        spec.flow = Some(flow);
        spec
    }

    fn run(flow: TechniqueFlow, ticks: usize, connected: bool) -> (Vec<String>, u16) {
        run_inner(flow, ticks, connected, true)
    }

    fn run_inner(
        flow: TechniqueFlow,
        ticks: usize,
        connected: bool,
        validate: bool,
    ) -> (Vec<String>, u16) {
        let mut app = App::new();
        app.add_message::<MoveEventMessage>();
        app.add_message::<HitEvent>();
        app.add_message::<VfxInRoom>();
        app.add_message::<ambition_sfx::OwnedSfxMessage>();
        app.add_message::<DebrisBurstMessage>();
        app.init_resource::<FlowEffects>();
        app.init_resource::<WorldTime>();
        app.insert_resource(
            ambition_characters::actor::character_catalog::CharacterCatalog::empty(),
        );
        app.init_resource::<crate::authored_volumes::AuthoredAttackVolumeResolver>();
        app.world_mut().resource_mut::<WorldTime>().set_sim_dt(0.1);
        app.world_mut().resource_mut::<WorldTime>().set_wall_dt(0.1);
        app.add_systems(Update, (advance_move_playback, capture_effects).chain());
        let mut pb = MovePlayback::new(move_with_validity(flow, validate), 1.0);
        // The fact the flow branches on, stated up front — this is the same
        // field `mark_move_playback_landed_hits` writes in production.
        pb.connected_hit = connected;
        pb.landed_hit = connected;
        let body = app
            .world_mut()
            .spawn((
                // `advance_move_playback` narrows to combat bodies: without a
                // faction the query does not match and the flow never runs —
                // which is how the first version of this fixture "passed" the
                // interpreter without ever reaching it.
                ActorFaction::Player,
                ambition_platformer2d_core::BodyKinematics::default(),
                ae::CenteredAabb::from_center_size(ae::Vec2::ZERO, ae::Vec2::new(20.0, 40.0)),
                pb,
            ))
            .id();
        for _ in 0..ticks {
            app.update();
        }
        let node = app
            .world()
            .get::<MovePlayback>(body)
            .map(|pb| pb.flow_node)
            .unwrap_or_default();
        (app.world().resource::<FlowEffects>().0.clone(), node)
    }

    /// What the move looks like from outside after `ticks`, which is the only
    /// vantage the two acceptance rows below can be asked from.
    ///
    /// ⛔ `alive` IS THE COMPONENT'S PRESENCE, NOT A FLAG. `cancel_move_playback`
    /// is the one teardown path and it ends with
    /// `commands.entity(owner).remove::<MovePlayback>()`, so "the move is over"
    /// is literally "the playback is gone" — the same fact every downstream
    /// system reads. ⚠ Which is why `node` and `t` are `Option`: `run` above
    /// reads the cursor with `unwrap_or_default()`, and a torn-down move would
    /// report node 0 — indistinguishable from a flow parked on its first node.
    struct FlowProbe {
        node: Option<u16>,
        t: Option<f32>,
        alive: bool,
    }

    fn probe(flow: TechniqueFlow, ticks: usize, connected: bool) -> FlowProbe {
        let mut app = App::new();
        app.add_message::<MoveEventMessage>();
        app.add_message::<HitEvent>();
        app.add_message::<VfxInRoom>();
        app.add_message::<ambition_sfx::OwnedSfxMessage>();
        app.add_message::<DebrisBurstMessage>();
        app.init_resource::<FlowEffects>();
        app.init_resource::<WorldTime>();
        app.insert_resource(
            ambition_characters::actor::character_catalog::CharacterCatalog::empty(),
        );
        app.init_resource::<crate::authored_volumes::AuthoredAttackVolumeResolver>();
        app.world_mut().resource_mut::<WorldTime>().set_sim_dt(0.1);
        app.world_mut().resource_mut::<WorldTime>().set_wall_dt(0.1);
        app.add_systems(Update, (advance_move_playback, capture_effects).chain());
        let mut pb = MovePlayback::new(move_with_validity(flow, true), 1.0);
        pb.connected_hit = connected;
        pb.landed_hit = connected;
        let body = app
            .world_mut()
            .spawn((
                ActorFaction::Player,
                ambition_platformer2d_core::BodyKinematics::default(),
                ae::CenteredAabb::from_center_size(ae::Vec2::ZERO, ae::Vec2::new(20.0, 40.0)),
                pb,
            ))
            .id();
        for _ in 0..ticks {
            app.update();
        }
        let live = app.world().get::<MovePlayback>(body);
        FlowProbe {
            node: live.map(|pb| pb.flow_node),
            t: live.map(|pb| pb.t),
            alive: live.is_some(),
        }
    }

    /// The fixture's Active window, from `simple_melee`'s defaults: windup 0.12,
    /// active 0.10. Everything after this is recovery, by the same arithmetic
    /// `synth_swing_from_move` uses (`duration - startup - active`).
    const ACTIVE_ENDS_S: f32 = 0.22;
    /// `move_with_validity` overrides the prefab's duration.
    const FIXTURE_DURATION_S: f32 = 5.0;

    /// ⛔⛔ **`Finish` STOPS THE FLOW; IT DOES NOT END THE MOVE.** The two are
    /// separate authorities and the interpreter's `FlowNode::Finish => break`
    /// exits the per-tick node loop *only* — the TIMELINE ends the move, at
    /// `MovePlayback::finished()`, which is `t >= spec.duration_s` and knows
    /// nothing about flows.
    ///
    /// ⭐ THIS WAS TRUE BY CONSTRUCTION AND WITNESSED BY NOTHING, which is the
    /// whole reason it is here. `FlowNode`'s own doc states it as fact — "`Finish`
    /// stops flow activity; it does not remove the move's recovery" — and a
    /// comment that sounds checked is the comment nobody re-checks. The edit that
    /// makes this assertion false is a one-liner somebody would plausibly write
    /// as a tidy-up: teaching `finished()` (or the teardown branch that calls it)
    /// to also end on a flow that has reached `Finish`. The cost is a move whose
    /// recovery vanishes the instant its flow runs out of nodes — every
    /// flow-authored move becoming cancellable early, silently, on landing.
    #[test]
    fn a_finished_flow_leaves_the_move_playing_out_its_recovery() {
        // The flow is over on tick one: emit, then Finish.
        let flow = TechniqueFlow {
            nodes: vec![effect("smash.teleport", 1), FlowNode::Finish],
        };

        // Ten ticks at dt=0.1 ⇒ t=1.0s, which is past the Active window and
        // therefore inside recovery, with 4 seconds of move still owed.
        let mid = probe(flow.clone(), 10, false);
        assert!(
            mid.alive,
            "the flow reached Finish on tick one and the move was torn down with \
             it — a move's recovery is owed by its timeline, not by whether its \
             flow still has nodes to visit"
        );
        assert_eq!(mid.node, Some(1), "the cursor is parked on Finish");
        let t = mid.t.expect("alive");
        assert!(
            t > ACTIVE_ENDS_S && t < FIXTURE_DURATION_S,
            "the sample has to land inside recovery for this to say anything: \
             t={t} against an Active window ending at {ACTIVE_ENDS_S} and a \
             duration of {FIXTURE_DURATION_S}"
        );

        // ⭐ THE OTHER HALF, so this cannot pass by the move never ending at all.
        // Fifty ticks is exactly `duration_s`, where `finished()` turns true.
        // ⭐ THE OTHER HALF, so this cannot pass by the move never ending at all.
        //
        // ⚠ SIXTY TICKS, NOT FIFTY, AND THE REASON IS WORTH KEEPING: fifty steps
        // of 0.1 accumulate to 4.9999976, not 5.0, so `finished()` — `t >=
        // duration_s` — is still FALSE at the tick the arithmetic says is the
        // last one. Measured, after this arm failed asserting the opposite. The
        // move ends on tick 51, when `t` is clamped by `.min(duration_s)`.
        // Bracketing the boundary rather than landing on it keeps this arm about
        // Finish instead of about float accumulation.
        let after = probe(flow, 60, false);
        assert!(
            !after.alive,
            "the timeline is well past {FIXTURE_DURATION_S}s and the move is \
             still playing, so the arm above proves nothing about Finish"
        );
    }

    /// ⛔⛔ **AN UNFINISHED `Wait` DOES NOT EXTEND THE MOVE.** A flow parked on a
    /// signal that never arrives holds its cursor and nothing else: the move ends
    /// on its own duration with the flow still waiting, and every `Emit` past
    /// that `Wait` never fires. ⇒ That is the real cost of an unbounded wait —
    /// the authored sequence silently does half its job — and it is why
    /// `FlowNode::Wait`'s timeout is mandatory rather than a convenience.
    ///
    /// ⚠ THE TIMEOUT HERE IS DELIBERATELY LONGER THAN THE MOVE (99s against 5s),
    /// so the timeout edge is unreachable and the only thing that can end this
    /// move is the timeline. A timeout shorter than the duration would let this
    /// test pass through `on_timeout` and never touch the claim.
    #[test]
    fn a_move_ends_on_its_timeline_with_its_flow_still_waiting() {
        let flow = TechniqueFlow {
            nodes: vec![
                FlowNode::Wait {
                    on: FlowSignal::Connected,
                    timeout_s: 99.0,
                    then: 1,
                    on_timeout: 2,
                },
                effect("smash.teleport", 2),
                FlowNode::Finish,
            ],
        };

        // `connected: false`, so the signal the wait is parked on never becomes
        // true and the 99s patience never runs out inside a 5s move.
        let mid = probe(flow.clone(), 10, false);
        assert_eq!(
            mid.node,
            Some(0),
            "the premise: the flow is still parked on the Wait, not advanced by \
             its signal or released by its timeout"
        );

        // Sixty rather than fifty for the reason the sibling test measures: the
        // accumulated clock is a hair under `duration_s` at tick 50.
        let after = probe(flow.clone(), 60, false);
        assert!(
            !after.alive,
            "the move outlived its own duration because its flow was still \
             waiting — a flow parked on a signal must not hold the move open, \
             or an authored wait becomes an unbounded one at the timeline's \
             expense"
        );

        // ⭐ THE CONTROL, and it is what makes the arm above about WAITING rather
        // than about moves ending. Same flow, same tick count, signal TRUE: the
        // wait releases, the flow runs to Finish — and the move still ends at
        // exactly the same moment, because the flow never had any say in it.
        let released = probe(flow, 10, true);
        assert_eq!(
            released.node,
            Some(2),
            "with the signal satisfied the wait advances and the flow reaches \
             Finish, so tick 10 is long enough for this flow to matter"
        );
        assert!(
            released.alive,
            "and finishing the flow early did not end the move either"
        );
    }

    /// A flow EMITS, and what it emits is an ordinary effect.
    ///
    /// ⭐ The point of the rung: `Emit` writes the same `MoveEventMessage` a
    /// timeline event does, so a flow reaches every technique the game
    /// publishes without the flow knowing any of them.
    #[test]
    fn a_flow_emits_its_authored_effect() {
        let (keys, node) = run(
            TechniqueFlow {
                nodes: vec![effect("smash.teleport", 1), FlowNode::Finish],
            },
            1,
            false,
        );
        assert_eq!(
            keys,
            vec!["smash.teleport".to_string()],
            "the flow's `Emit` did not reach the effect channel"
        );
        assert_eq!(node, 1, "the cursor did not advance past the emit");
    }

    /// ⛔⛔ A FLOW GETS **ONE** CONTACT DECISION PER OCCURRENCE, AND A SECOND
    /// `Wait` ON CONTACT PASSES WITHOUT A SECOND HIT.
    ///
    /// `MovePlayback`'s contact flags are per-OCCURRENCE latches: `landed_hit`,
    /// `connected_hit` and `blocked_hit` are set true by the strike seam and by
    /// `mark_move_playback_resolved_hits`, and nothing clears them until the move
    /// ends. `contact()` derives `overlapped` from all three. ⇒ Once anything has
    /// been touched, EVERY later `Wait { on: Overlapped }` in the same flow is
    /// already satisfied and falls through on the tick it is reached.
    ///
    /// ⭐ THE DESIGN CONSEQUENCE, which is why this is pinned rather than left to
    /// be discovered: **a multi-beat combo confirm is not authorable.** "Hit,
    /// then hit AGAIN, then finish" needs per-BEAT contact, and the signal
    /// vocabulary is per-occurrence. Both flows the roster ships are
    /// single-decision, and that is a consequence of this rather than a
    /// coincidence of taste.
    ///
    /// ⚠ THIS TEST PINS BEHAVIOUR IT DOES NOT ENDORSE. If per-beat contact ever
    /// arrives, this test SHOULD fail — and its failure is the reminder that the
    /// flow docs, `TechniqueFlow::problems()` and this note all describe the old
    /// rule. It is a boundary marker, not a guarantee.
    ///
    /// ⛔ AND THE WHIFF ARM IS WHAT MAKES IT A MEASUREMENT. Without it, "both
    /// effects fired" is equally true of a flow that ignores its waits entirely,
    /// which is a different and much worse defect.
    #[test]
    fn a_second_wait_on_contact_passes_on_the_first_hit() {
        let two_beats = || TechniqueFlow {
            nodes: vec![
                FlowNode::Wait {
                    on: FlowSignal::Overlapped,
                    timeout_s: 0.05,
                    then: 1,
                    on_timeout: 4,
                },
                effect("smash.first_beat", 2),
                // The second confirm an author would write for a combo: "and if
                // THAT one touches too…". It cannot ask that question.
                FlowNode::Wait {
                    on: FlowSignal::Overlapped,
                    timeout_s: 0.05,
                    then: 3,
                    on_timeout: 4,
                },
                effect("smash.second_beat", 4),
                FlowNode::Finish,
            ],
        };

        let (hit, _) = run(two_beats(), 1, true);
        assert_eq!(
            hit,
            vec![
                "smash.first_beat".to_string(),
                "smash.second_beat".to_string()
            ],
            "ONE contact should satisfy both waits, because the signal is a \
             per-occurrence latch. If this now fails with only the first beat, \
             contact has become per-beat and a combo confirm just became \
             authorable — update the flow docs and this note."
        );

        // ⛔ THE CONTROL: with no contact at all the first wait times out, so
        // neither beat fires. Without this, the assertion above is satisfied by
        // a flow that never waits for anything.
        let (whiff, _) = run(two_beats(), 3, false);
        assert!(
            whiff.is_empty(),
            "a flow that touched nothing still emitted {whiff:?}, so its waits \
             are not waiting and the latch above proves nothing"
        );
    }

    /// A branch takes the CONNECT road only when the move connected.
    ///
    /// ⛔ THE HIT-CONFIRM, which is the whole reason a move wants a flow. Both
    /// directions are asserted from the same flow, because a branch that always
    /// went one way would pass either half alone.
    #[test]
    fn a_branch_reads_the_move_s_own_contact() {
        let hit_confirm = || TechniqueFlow {
            nodes: vec![
                FlowNode::Branch {
                    on: FlowSignal::Connected,
                    then: 1,
                    otherwise: 2,
                },
                effect("smash.followup", 3),
                effect("smash.recover", 3),
                FlowNode::Finish,
            ],
        };
        let (hit, _) = run(hit_confirm(), 1, true);
        let (whiff, _) = run(hit_confirm(), 1, false);
        assert_eq!(hit, vec!["smash.followup".to_string()]);
        assert_eq!(whiff, vec!["smash.recover".to_string()]);
    }

    /// A wait that is never satisfied takes its timeout road.
    ///
    /// ⛔ THE REASON THE TIMEOUT IS MANDATORY: without it this flow would hold
    /// the fighter in its special until something else interrupted them.
    #[test]
    fn a_wait_that_is_never_satisfied_times_out() {
        let flow = TechniqueFlow {
            nodes: vec![
                FlowNode::Wait {
                    on: FlowSignal::Connected,
                    timeout_s: 0.25,
                    then: 1,
                    on_timeout: 2,
                },
                effect("smash.caught", 3),
                effect("smash.gave_up", 3),
                FlowNode::Finish,
            ],
        };
        // One tick is 0.1s: the wait survives two and expires on the third.
        let (early, node) = run(flow.clone(), 2, false);
        assert!(early.is_empty(), "the wait fired early: {early:?}");
        assert_eq!(node, 0, "the cursor left the wait before its timeout");
        let (late, _) = run(flow, 3, false);
        assert_eq!(late, vec!["smash.gave_up".to_string()]);
    }

    /// A flow that loops with no wait STOPS instead of hanging the simulation.
    ///
    /// ⛔⛔ THE FAILURE THIS PREVENTS IS NOT A WRONG MOVE, IT IS A FROZEN GAME.
    /// `Emit` and `Branch` both resolve within the tick, so a cycle through them
    /// spins forever inside one frame. The authoring validator cannot catch it —
    /// such a flow reaches `Finish` on paper, so `problems()` is happy — which is
    /// exactly why the budget is enforced here as well.
    #[test]
    fn a_flow_that_loops_without_waiting_cannot_hang_the_tick() {
        let (keys, _) = run_inner(
            TechniqueFlow {
                nodes: vec![effect("smash.spin", 1), effect("smash.spin", 0), FlowNode::Finish],
            },
            1,
            false,
            false,
        );
        assert!(
            keys.len() <= 3,
            "a cyclic flow emitted {} times in ONE tick — the step budget is not \
             holding and a move can hang the simulation",
            keys.len()
        );
    }
}

/// ⭐⭐ AN AUTHORED `GravityModifier` BEAT REACHES THE OWNER'S MOVEMENT POLICY,
/// AND THE REGIME OUTLIVES THE MOVE.
///
/// Row 7's authoring half. The claim under test is the campaign's rule made
/// checkable: a move ASKS for a locomotion regime by naming a scale and a
/// duration, and the movement domain owns the clock — so the modifier is still
/// running after the move that opened it has ended, and no second beat, system
/// or "off" event is owed by anybody.
///
/// ⛔ THE THIRD ASSERTION IS THE ONE THAT WOULD CATCH A REWRITE. A window tag
/// would satisfy the first two and fail this one, because a window cannot
/// outlast its move — and "make it a window" is the obvious simplification a
/// later reader will propose.
#[test]
fn an_authored_gravity_beat_reaches_the_movement_policy_and_outlives_the_move() {
    let mut app = App::new();
    app.insert_resource(ambition_characters::actor::character_catalog::CharacterCatalog::empty());
    app.init_resource::<crate::authored_volumes::AuthoredAttackVolumeResolver>();
    app.add_message::<HitEvent>();
    app.add_message::<crate::hitbox::LandedBodyHit>();
    app.add_message::<crate::hitbox::ParriedBodyHit>();
    app.add_message::<crate::guard::DeflectedBodyHit>();
    app.add_message::<ambition_sfx::OwnedSfxMessage>();
    app.add_message::<VfxInRoom>();
    app.add_message::<DebrisBurstMessage>();
    app.add_message::<MoveEventMessage>();
    app.add_message::<ambition_vfx::vfx::VfxInRoom>();
    app.init_resource::<WorldTime>();
    app.world_mut().resource_mut::<WorldTime>().set_sim_dt(0.05);
    app.world_mut().resource_mut::<WorldTime>().set_wall_dt(0.05);
    app.add_systems(Update, advance_move_playback);

    // A SHORT move — 0.05s of startup and nothing else — that opens a two
    // second parasol on its first beat. The mismatch is the point.
    let spec = ambition_entity_catalog::authoring::gravity_modifier(
        ambition_entity_catalog::authoring::hitless_special("parasol", "special", 0.0, 0.05),
        0.0,
        0.25,
        2.0,
    );
    let body = app
        .world_mut()
        .spawn((
            ae::BodyKinematics {
                pos: ae::Vec2::new(100.0, 100.0),
                canonical_size: ae::Vec2::new(15.0, 24.0),
                facing: 1.0,
                ..Default::default()
            },
            ActorFaction::Enemy,
            ae::MotionModel::default(),
            MovePlayback::new(spec, 1.0),
        ))
        .id();

    let modifier = |app: &App| {
        app.world()
            .get::<ae::MotionModel>(body)
            .expect("the body kept its motion model")
            .gravity_modifier(app.world().get::<ae::BodyEffects>(body).expect("every body carries its effects"))
    };

    assert_eq!(
        modifier(&app),
        1.0,
        "poison: the body was already under a modifier before the beat fired, \
         so the assertion below would hold for a beat that did nothing"
    );

    app.update();
    assert_eq!(
        modifier(&app),
        0.25,
        "the authored beat did not reach the owner's movement policy — the \
         move asked for a regime and nothing heard it"
    );

    // The move is 0.05s long and the parasol is 2.0s. Run well past the end of
    // the move and nowhere near the end of the regime.
    for _ in 0..10 {
        app.update();
    }
    assert!(
        app.world().get::<MovePlayback>(body).is_none(),
        "poison: the move is still playing after 0.55s of a 0.05s timeline, so \
         'outlives the move' is not what the next assertion is testing"
    );
    assert_eq!(
        modifier(&app),
        0.25,
        "the regime died with the move — a window tag would do this, and the \
         whole reason this is an EVENT with a duration is that a parasol opened \
         in a 0.3s animation has to hold its owner up afterwards"
    );
}

/// ⭐⭐ A FLOW BRANCHES ON WHAT HAPPENED — the claim the whole `TechniqueFlow`
/// rung exists for, driven through the real `advance_move_playback`.
///
/// The catalog-side tests prove the vocabulary parses and validates; the ninja's
/// own test proves the flow is AUTHORED with the right signal. ⛔ Neither asks
/// the engine anything, and "the request exists" is the exact question that cost
/// three moves their damage earlier today. ⇒ This asserts the OUTCOME: a blocked
/// strike emits the escape and a connected one does not.
///
/// ⭐ ALL THREE ARMS, because a branch with one arm tested is a branch nobody has
/// checked. Blocked escapes; connected does not; a whiff that never overlaps does
/// not either — and the third is the one a timeout could silently break.
#[test]
fn a_flow_takes_the_blocked_road_and_only_the_blocked_road() {
    use ambition_entity_catalog::{EffectRef, FlowNode, FlowSignal, ParamValue, TechniqueFlow};

    const ESCAPE: &str = "test.escape";
    const CONNECTED: &str = "test.connected";
    const WHIFFED: &str = "test.whiffed";

    let flowed = |contact: (bool, bool, bool)| -> Vec<String> {
        let mut spec = swat();
        spec.duration_s = 2.0;
        spec.flow = Some(TechniqueFlow {
            // ⛔⛔ EVERY ROAD EMITS ITS OWN MARKER, and the first version of this
            // test did not. With only the escape observable, the WHIFF arm
            // asserted "the escape did not fire" — which is equally true of a
            // flow that timed out correctly and of one STUCK at the wait
            // forever. ⇒ Poisoning the timeout to never fire left the test
            // GREEN. A distinct marker per road makes the three outcomes
            // distinguishable, which is the only thing that makes the third arm
            // an assertion rather than a coincidence.
            nodes: vec![
                FlowNode::Wait {
                    on: FlowSignal::Overlapped,
                    timeout_s: 0.20,
                    then: 1,
                    on_timeout: 4,
                },
                FlowNode::Branch {
                    on: FlowSignal::Blocked,
                    then: 2,
                    otherwise: 3,
                },
                FlowNode::Emit {
                    effect: EffectRef {
                        key: ESCAPE.to_string(),
                        params: ParamValue::default(),
                    },
                    then: 5,
                },
                FlowNode::Emit {
                    effect: EffectRef {
                        key: CONNECTED.to_string(),
                        params: ParamValue::default(),
                    },
                    then: 5,
                },
                FlowNode::Emit {
                    effect: EffectRef {
                        key: WHIFFED.to_string(),
                        params: ParamValue::default(),
                    },
                    then: 5,
                },
                FlowNode::Finish,
            ],
        });

        let mut app = App::new();
        app.insert_resource(
            ambition_characters::actor::character_catalog::CharacterCatalog::empty(),
        );
        app.init_resource::<crate::authored_volumes::AuthoredAttackVolumeResolver>();
        app.add_message::<HitEvent>();
        app.add_message::<crate::hitbox::LandedBodyHit>();
        app.add_message::<crate::hitbox::ParriedBodyHit>();
        app.add_message::<crate::guard::DeflectedBodyHit>();
        app.add_message::<ambition_sfx::OwnedSfxMessage>();
        app.add_message::<VfxInRoom>();
        app.add_message::<DebrisBurstMessage>();
        app.add_message::<MoveEventMessage>();
        app.add_message::<ambition_vfx::vfx::VfxInRoom>();
        app.init_resource::<WorldTime>();
        app.world_mut().resource_mut::<WorldTime>().set_sim_dt(0.05);
        app.world_mut().resource_mut::<WorldTime>().set_wall_dt(0.05);
        app.add_systems(Update, advance_move_playback);

        let mut playback = MovePlayback::new(spec, 1.0);
        playback.landed_hit = contact.0;
        playback.connected_hit = contact.1;
        playback.blocked_hit = contact.2;
        app.world_mut().spawn((
            ae::BodyKinematics {
                pos: ae::Vec2::new(100.0, 100.0),
                canonical_size: ae::Vec2::new(15.0, 24.0),
                facing: 1.0,
                ..Default::default()
            },
            ActorFaction::Enemy,
            playback,
        ));
        // ⛔ ENOUGH TICKS TO REACH THE TIMEOUT — 8 x 0.05s against a 0.20s
        // patience. The first version ran ONE update, so the whiff road was
        // unreachable and "the escape did not fire" was true for a reason that
        // had nothing to do with the branch. A fixture that cannot reach an arm
        // is not testing that arm.
        //
        // ⛔⛔ AND THE HARVEST IS PER TICK, NOT AT THE END. `Messages` are
        // double-buffered: an effect emitted on tick 1 is GONE by tick 8, so
        // reading once at the end saw an empty list and reported that the
        // blocked road was never taken. ⇒ Two fixture defects in a row, both of
        // which a negative-only assertion would have swallowed — "the escape did
        // not fire" is satisfied by a flow that never ran, by a fixture that
        // cannot reach the arm, AND by a harvest that threw the answer away.
        let mut seen: Vec<String> = Vec::new();
        for _ in 0..8 {
            app.update();
            let messages = app.world().resource::<Messages<MoveEventMessage>>();
            let mut cursor = messages.get_cursor();
            seen.extend(cursor.read(messages).filter_map(|m| match &m.kind {
                ambition_entity_catalog::MoveEventKind::Effect(effect) => Some(effect.key.clone()),
                _ => None,
            }));
        }
        seen
    };

    // BLOCKED: overlapped and blocked. The escape fires.
    assert!(
        flowed((true, false, true)).contains(&ESCAPE.to_string()),
        "a BLOCKED strike did not take the escape road — the flow's whole \
         purpose is that a shielded move is not a free punish"
    );
    // CONNECTED: overlapped, not blocked. The escape must NOT fire.
    let connected = flowed((true, true, false));
    assert!(
        connected.contains(&CONNECTED.to_string()),
        "a CONNECTED strike took neither road ({connected:?}) — the branch did \
         not resolve at all"
    );
    assert!(
        !connected.contains(&ESCAPE.to_string()),
        "a CONNECTED strike escaped too, so the move is safe on everything \
         rather than safe on shield — the branch is not reading `Blocked`"
    );
    // WHIFF: nothing overlapped at all. ⛔ THE POSITIVE ASSERTION IS THE REAL
    // ONE — the timeout road must be TAKEN, not merely "the escape did not
    // happen", which a flow frozen at the wait satisfies just as well.
    let whiffed = flowed((false, false, false));
    assert!(
        whiffed.contains(&WHIFFED.to_string()),
        "a WHIFF never reached the timeout road ({whiffed:?}) — the flow is stuck \
         at the wait, and a fighter stuck in a special is what the mandatory \
         timeout exists to prevent"
    );
    assert!(
        !whiffed.contains(&ESCAPE.to_string()),
        "a WHIFF reached the escape, so a swing that touched nothing is unpunishable"
    );
}

/// ⛔⛔ A CONNECTED STRIKE IS ALWAYS AN OVERLAP, SO A `Wait { on: Overlapped }`
/// CANNOT HANG ON A HIT THAT LANDED.
///
/// `landed_hit` is set by the strike seam; `connected_hit` and `blocked_hit` are
/// set by `mark_move_playback_resolved_hits`, a different system reading a
/// different message. Nothing structural made a resolved hit also an overlap —
/// and a `debug_assert` of the implication reddened an existing test on its first
/// run, which is how we know it was not merely theoretical.
///
/// ⭐ `MovePlayback::contact()` now DERIVES `overlapped` instead of mirroring
/// `landed_hit`, so the state a flow could freeze on is unrepresentable rather
/// than detected. A peer predicted this failure from the vocabulary alone before
/// anybody had reached it from the runtime.
#[test]
fn a_resolved_hit_is_always_an_overlap_so_a_wait_cannot_freeze() {
    let mut playback = MovePlayback::new(swat(), 1.0);

    // The shape the fixture produced: resolved, never recorded as an overlap.
    playback.landed_hit = false;
    playback.connected_hit = true;
    assert!(
        playback.contact().overlapped,
        "a CONNECTED strike reported no overlap, so a flow waiting on `Overlapped` \
         hangs forever on the move that hit — the fighter freezes mid-special and \
         the authored timeout is the only thing that ever ends it"
    );

    playback.connected_hit = false;
    playback.blocked_hit = true;
    assert!(
        playback.contact().overlapped,
        "a BLOCKED strike reported no overlap, so a flow branching on a block \
         never reaches the branch"
    );

    // ⛔ THE CONTROL. Deriving must not make EVERY move look like it touched
    // something — a whiff is the case the whole staling and punish game rests on.
    playback.blocked_hit = false;
    assert!(
        !playback.contact().overlapped,
        "poison: a move that connected with nothing still reports an overlap, so \
         `Overlapped` is now always true and a whiff is unpunishable"
    );
}

/// A melee swing a BRAIN starts arms the body's floor from the brain's
/// authored pace; the same body driven by a participant arms nothing.
///
/// Every brain swing gate reads that floor as `attack_cooldown_remaining`, so
/// an unarmed floor leaves them all open and an authored pace does nothing.
#[test]
fn a_brain_started_swing_arms_its_authored_pace_and_a_driven_one_does_not() {
    let policy = crate::actor_tuning::ActorPolicy(ambition_characters::brain::BrainProfile {
        attack_cooldown_s: 0.5,
        ..Default::default()
    });
    let spawn = |app: &mut App, driven: bool| {
        let mut body = app.world_mut().spawn((
            ActorMoveset(swat_moveset()),
            pressing_attack(),
            ae::BodyKinematics { material: Default::default(),
                pos: ae::Vec2::new(100.0, 100.0),
                vel: ae::Vec2::ZERO,
                canonical_size: ae::Vec2::new(15.0, 24.0),
                facing: 1.0,
            },
            crate::components::BodyMelee::default(),
            policy,
            ambition_characters::brain::Brain::stand_still(),
        ));
        if driven {
            body.insert(ambition_characters::control::DrivingParticipant(
                ambition_characters::control::PlayerSlot::PRIMARY,
            ));
        }
        body.id()
    };
    let mut app = trigger_app();
    let autonomous = spawn(&mut app, false);
    let driven = spawn(&mut app, true);
    app.update();

    for body in [autonomous, driven] {
        assert!(
            app.world().get::<MovePlayback>(body).is_some(),
            "the swing did not start, so this test examined no arming"
        );
    }
    assert_eq!(
        app.world().get::<crate::components::BodyMelee>(autonomous).unwrap().cooldown,
        0.5,
        "a brain's swing must arm the floor its profile authors"
    );
    assert_eq!(
        app.world().get::<crate::components::BodyMelee>(driven).unwrap().cooldown,
        0.0,
        "a participant-driven swing must not inherit the brain's pace"
    );
}

/// S0.3: the volume's guard policy reaches the live strike, where the parry
/// and the guard read it (`Hitbox::meets_guard`, `Hitbox::hit_guard`).
#[test]
fn a_volumes_guard_policy_rides_its_live_strike() {
    let guards_of = |guard: ambition_entity_catalog::VolumeGuard| {
        let (mut app, _victim) = app_with_victim();
        let mut spec = ambition_characters::moveset_prefabs::simple_melee(
            &ambition_characters::moveset_prefabs::SimpleMeleeParams::default(),
        );
        for window in &mut spec.windows {
            for volume in &mut window.volumes {
                volume.guard = guard;
            }
        }
        spawn_attacker(&mut app, ae::Vec2::new(100.0, 100.0), ae::Vec2::new(30.0, 48.0), spec);
        run_seconds(&mut app, 0.14);
        let mut q = app.world_mut().query::<&Hitbox>();
        q.iter(app.world()).map(|h| h.guard).collect::<Vec<_>>()
    };
    use ambition_entity_catalog::VolumeGuard;
    assert_eq!(guards_of(VolumeGuard::Unblockable), vec![VolumeGuard::Unblockable]);
    // Control: the ordinary volume spawns the ordinary strike.
    assert_eq!(guards_of(VolumeGuard::default()), vec![VolumeGuard::default()]);
}

/// Playback that returns while a body remains out of play loses its volumes too.
#[test]
fn any_body_that_leaves_play_loses_its_move_however_it_left() {
    let mut app = App::new();
    app.add_systems(Update, end_moves_for_bodies_out_of_play);
    let body = app.world_mut().spawn_empty().id();
    for restored in [false, true] {
        let volume = app.world_mut().spawn_empty().id();
        let mut playback = MovePlayback::new(swat(), 1.0);
        playback.live_boxes.push((0, volume));
        app.world_mut().entity_mut(body).insert(playback);
        if !restored {
            app.update();
            assert!(app.world().get::<MovePlayback>(body).is_some());
            assert!(app.world().get_entity(volume).is_ok());
            app.world_mut().entity_mut(body).insert(crate::death_rules::OutOfPlay);
        }
        app.update();
        assert!(app.world().get::<MovePlayback>(body).is_none());
        assert!(app.world().get_entity(volume).is_err());
    }
}

#[test]
fn a_defeated_body_loses_its_move_and_cannot_start_another() {
    use ambition_characters::actor::{BodyHealth, Health};

    let (mut app, body) = buffer_app(swat_moveset(), 0.5);
    app.add_systems(Update, end_moves_for_bodies_out_of_play.before(trigger_moveset_moves));
    app.world_mut().entity_mut(body).insert(BodyHealth::new(Health::new(1)));
    set_frame(&mut app, body, |frame| frame.set_melee_pressed(true));
    app.update();
    assert_eq!(playing(&app, body).as_deref(), Some("swat"));

    let strike = app.world_mut().spawn_empty().id();
    app.world_mut().get_mut::<MovePlayback>(body).unwrap().live_boxes.push((0, strike));
    app.world_mut().get_mut::<BodyHealth>(body).unwrap().damage(1);
    set_frame(&mut app, body, |frame| frame.set_melee_pressed(false));
    app.update();
    assert_eq!(playing(&app, body), None);
    assert!(app.world().get_entity(strike).is_err());

    set_frame(&mut app, body, |frame| frame.set_melee_pressed(true));
    app.update();
    assert_eq!(playing(&app, body), None);
}

/// ACT1: a reaction that interrupted the victim's move ends THAT use of it.
/// The verdict names the occurrence, so one read after the victim started
/// another move leaves the new one playing.
#[test]
fn an_interrupting_reaction_ends_the_victims_move_and_only_that_use() {
    use crate::hitbox::{BlockedBodyHit, ResolvedBodyHit};

    let mut app = App::new();
    app.add_message::<ResolvedBodyHit>();
    app.add_message::<BlockedBodyHit>();
    app.add_systems(Update, mark_move_playback_resolved_hits);
    let victim = app.world_mut().spawn(MovePlayback::new(swat(), 1.0)).id();
    app.update();
    let first = app.world().get::<MovePlayback>(victim).unwrap().instance;
    let verdict = |interrupted_move| ResolvedBodyHit {
        interrupted_move,
        damage: 3,
        victim,
        attacker: None,
        hitlag_seconds: 0.05,
        source: crate::HitSource::Melee,
        attacker_move_instance: None,
    };

    // A connect that did not interrupt (armor, a gust) leaves the move.
    app.world_mut().write_message(verdict(None));
    app.update();
    assert!(app.world().get::<MovePlayback>(victim).is_some(), "a non-interrupting connect ended the move");

    // A stale verdict naming the earlier use leaves the replacement.
    app.world_mut()
        .entity_mut(victim)
        .insert(MovePlayback::new(swat(), 1.0).at_occurrence(first + 1));
    app.world_mut().write_message(verdict(Some(first)));
    app.update();
    assert_eq!(
        app.world().get::<MovePlayback>(victim).map(|pb| pb.instance),
        Some(first + 1),
        "a verdict for the earlier use cancelled the move that replaced it"
    );

    app.world_mut().write_message(verdict(Some(first + 1)));
    app.update();
    assert!(app.world().get::<MovePlayback>(victim).is_none(), "the interrupted use is still playing");
}

/// ACT1: a press during a hard reaction lock starts nothing and spends
/// nothing; still inside its buffer window, it starts exactly once when the
/// lock ends. Hitstun without the lock leaves the attack, which is Ambition's
/// fight-back rule.
#[test]
fn a_press_during_a_hard_lock_waits_in_its_buffer_and_hitstun_alone_does_not_refuse() {
    let (mut app, body) = buffer_app(swat_moveset(), 0.5);
    app.world_mut().entity_mut(body).insert(ambition_characters::actor::BodyCombat {
        recoil_lock_timer: 1.0,
        ..Default::default()
    });
    set_frame(&mut app, body, |f| {
        f.set_melee_pressed(true);
        f.set_melee_held(true);
    });
    app.update();
    assert_eq!(playing(&app, body), None, "a recoil-locked body started a move");
    assert!(
        app.world().get::<ae::BodyActionBuffer>(body).unwrap().attack > 0.0,
        "the refused press was spent instead of buffered"
    );

    set_frame(&mut app, body, |f| {
        f.set_melee_pressed(false);
        f.set_melee_held(false);
    });
    app.world_mut().entity_mut(body).insert(ambition_characters::actor::BodyCombat {
        hitstun_timer: 1.0,
        ..Default::default()
    });
    app.update();
    assert_eq!(
        playing(&app, body).as_deref(),
        Some("swat"),
        "the buffered press did not start once the lock ended (hitstun alone remains)"
    );
}

/// ACT1: a ranged move fires the source it was ADMITTED with. The body's
/// weapon is replaced by B during the windup; the shot that leaves is A's,
/// and its numbers prove it.
#[test]
fn a_ranged_move_fires_the_source_it_was_admitted_with() {
    use ambition_characters::actor::control::ActorFireRequest;
    use ambition_characters::brain::action_set::{ActionSet, RangedActionSpec};
    use ambition_characters::control::ActorControl;

    let a = RangedActionSpec::bolt(240.0, 3);
    let b = RangedActionSpec::bolt(500.0, 9);
    let contract = build_actor_moveset(None, None, Some(&a), None).expect("a ranged moveset");
    let mut app = App::new();
    app.insert_resource(ambition_characters::actor::character_catalog::CharacterCatalog::empty());
    app.insert_resource(
        super::super::authored_volumes::AuthoredAttackVolumeResolver::new(test_blade_resolver),
    );
    app.add_message::<MoveEventMessage>();
    app.add_message::<VfxInRoom>();
    app.add_message::<ambition_sfx::OwnedSfxMessage>();
    app.add_message::<ambition_vfx::FxRequest>();
    app.add_message::<ambition_vfx::vfx::VfxInRoom>();
    app.add_message::<ambition_characters::brain::ActorActionMessage>();
    app.init_resource::<WorldTime>();
    app.world_mut().resource_mut::<WorldTime>().set_sim_dt(0.016);
    app.world_mut().resource_mut::<WorldTime>().set_wall_dt(0.016);
    app.add_systems(
        Update,
        (
            resolve_attack_gestures,
            buffer_combat_action_presses,
            trigger_moveset_moves,
            advance_move_playback,
            dispatch_move_events,
        )
            .chain(),
    );
    let mut control = ActorControl::default();
    control.0.fire = Some(ActorFireRequest::world_space(ae::Vec2::new(1.0, 0.0)));
    let body = app
        .world_mut()
        .spawn((
            ActorMoveset(contract),
            control,
            ActionSet { ranged: Some(a.clone()), ..Default::default() },
            ActorFaction::Enemy,
            ae::BodyKinematics { material: Default::default(),
                pos: ae::Vec2::ZERO,
                vel: ae::Vec2::ZERO,
                canonical_size: ae::Vec2::new(16.0, 24.0),
                facing: 1.0,
            },
        ))
        .id();
    app.update();
    assert!(app.world().get::<MovePlayback>(body).is_some(), "the fire intent started the ranged move");
    // The swap: a form or equipment change hands the body weapon B mid-windup.
    app.world_mut().get_mut::<ActionSet>(body).unwrap().ranged = Some(b);
    app.world_mut().get_mut::<ActorControl>(body).unwrap().0.fire = None;
    let mut fired = Vec::new();
    for _ in 0..120 {
        app.update();
        fired.extend(
            app.world_mut()
                .resource_mut::<Messages<ambition_characters::brain::ActorActionMessage>>()
                .drain()
                .filter_map(|m| match m.request {
                    ActionRequest::Ranged { spec, .. } => Some(spec.damage),
                    _ => None,
                }),
        );
    }
    assert_eq!(fired, vec![a.damage], "the shot did not leave with the admitted source's numbers");
}

/// ACT1: the offer is the trigger's own admission, asked without spending:
/// a body that can pay is offered the pressed move, one that cannot is offered
/// its authored variant, and a locked body is offered nothing.
#[test]
fn an_offer_names_the_move_the_trigger_would_start_and_spends_nothing() {
    use ambition_entity_catalog::{MoveGates, MoveSpec, MovesetContract};

    let contract = MovesetContract {
        verbs: [("special".to_string(), "swat".to_string())].into_iter().collect(),
        moves: vec![
            MoveSpec {
                gates: MoveGates {
                    costs: test_price(30.0),
                    when_refused: Some("swat_cheap".to_string()),
                    ..Default::default()
                },
                ..swat()
            },
            MoveSpec { id: "swat_cheap".to_string(), ..swat() },
        ],
    };
    let priced = contract.move_by_id("swat").unwrap();
    let rich = test_bank(50.0);
    let poor = test_bank(0.0);
    let offer = |bank: &ambition_platformer2d_core::resources::ActorResources, locked: bool| {
        MoveAdmission {
            locked,
            recovery_charges: None,
            body_is_held: false,
            ceiling_grip: false,
            overhead_anchor_distance: None,
            refire: None,
            body_ranged: None,
            items: ambition_characters::held_items::HeldItemCatalog::empty(),
            live_shots: 0,
            bank: Some(bank),
            out_of_shield: None,
        }
        .offer(priced, &contract)
        .map(|offered| offered.id.clone())
    };
    assert_eq!(offer(&rich, false).as_deref(), Some("swat"));
    assert_eq!(offer(&poor, false).as_deref(), Some("swat_cheap"), "the variant is offered as itself");
    assert_eq!(offer(&rich, true), None, "a locked body is offered nothing");
    assert_eq!(rich, test_bank(50.0), "an offer spent the meter");
}

/// ACT1 step 4: an attack press acts out of a tumble only through the move it
/// starts. The kernel used to end the tumble on the bare press, before the
/// trigger could refuse it, so a locked body kept the escape without the move.
#[test]
fn only_an_accepted_move_acts_out_of_a_tumble() {
    let after_a_press = |locked: bool| {
        let (mut app, body) = buffer_app(swat_moveset(), 0.5);
        let mut model = ae::MotionModel::axis_swept(ae::AxisSweptParams::default());
        let ae::MotionModel::AxisSwept(axis) = &mut model else { unreachable!() };
        // Tumbling, and past the launch's helpless window.
        axis.state.tumble_until_landing = true;
        axis.state.tumble_timer = 0.0;
        app.world_mut().entity_mut(body).insert(model);
        if locked {
            app.world_mut().entity_mut(body).insert(ambition_characters::actor::BodyCombat {
                recoil_lock_timer: 1.0,
                ..Default::default()
            });
        }
        set_frame(&mut app, body, |f| {
            f.set_melee_pressed(true);
            f.set_melee_held(true);
        });
        app.update();
        let ae::MotionModel::AxisSwept(axis) = app.world().get::<ae::MotionModel>(body).unwrap() else {
            unreachable!()
        };
        (playing(&app, body), axis.state.tumble_until_landing)
    };
    assert_eq!(after_a_press(false), (Some("swat".to_string()), false), "an accepted swat acts out");
    assert_eq!(after_a_press(true), (None, true), "a refused press kept the tumble's escape");
}

/// An Active window whose sprite sample is authored empty strikes nothing and
/// is resolved ONCE per visit: the empty answer is completed work, so the
/// absence of a live box does not send the window back to the resolver on
/// every tick. The victim stands where the same move's blade lands.
#[test]
fn an_empty_window_strikes_nothing_and_resolves_once_per_visit() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    let asked = Arc::new(AtomicUsize::new(0));
    let (mut app, _victim) = app_with_victim();
    {
        let asked = Arc::clone(&asked);
        app.insert_resource(crate::authored_volumes::AuthoredAttackVolumeResolver::from_closure(
            move |_, _, _, _, _, _| {
                asked.fetch_add(1, Ordering::Relaxed);
                ae::SampledVolume::Empty
            },
        ));
    }
    let spec = simple_melee(&SimpleMeleeParams::default());
    let visits: usize = spec
        .windows
        .iter()
        .filter(|w| is_strike_window(w))
        .map(|w| w.volumes.len())
        .sum();
    assert!(visits > 0, "the fixture opens a sprite-sourced Active window");
    let attacker = spawn_attacker(&mut app, ae::Vec2::new(100.0, 100.0), ae::Vec2::new(30.0, 48.0), spec);

    for _ in 0..60 {
        app.update();
        let playback = app.world().get::<MovePlayback>(attacker);
        assert!(
            playback.is_none_or(|pb| pb.live_boxes.is_empty()),
            "an authored empty sample spawned a strike volume"
        );
    }
    assert_eq!(asked.load(Ordering::Relaxed), visits, "each empty window resolves once per visit");
    assert!(app.world().resource::<Captured>().hits.is_empty(), "an empty window hit the victim");
}

/// Q193: an attack pressed as the guard comes down is carried through the
/// guard's release, not lost. The drop lag (0.18 s) outlasts the buffer
/// window (0.1667 s); while the guard is releasing, the buffered press does
/// not age. The control: the same press with no release expires on time.
#[test]
fn a_press_during_the_guards_release_outlives_the_buffer_window() {
    use ambition_characters::control::ActorControl;
    fn buffered_after(drop_lag: f32, ticks: usize) -> bool {
        let mut app = App::new();
        let mut time = WorldTime::default();
        time.set_sim_dt(1.0 / 60.0);
        app.insert_resource(time);
        app.add_systems(Update, (resolve_attack_gestures, buffer_combat_action_presses).chain());
        let mut frame = ambition_characters::actor::control::ActorControlFrame::neutral();
        frame.set_melee_pressed(true);
        let body = app
            .world_mut()
            .spawn((
                ae::BodyKinematics { facing: 1.0, ..Default::default() },
                ActorControl(frame),
                ae::BodyShieldState { drop_lag_timer: drop_lag, ..Default::default() },
            ))
            .id();
        app.update();
        app.world_mut().get_mut::<ActorControl>(body).unwrap().0 =
            ambition_characters::actor::control::ActorControlFrame::neutral();
        for _ in 0..ticks {
            app.update();
        }
        app.world().get::<AttackGestureState>(body).is_some_and(|state| state.buffered_press.is_some())
    }
    // 12 ticks is 0.2 s, past the 0.1667 s window.
    assert!(!buffered_after(0.0, 12), "control: with no guard release the press expires with its window");
    assert!(buffered_after(0.3, 12), "a press made as the guard came down expired during its release");
}

/// A peer that already fired a move's event does not fire it again, and a
/// move begun in the air is another move: two peers that disagree on either
/// disagree in the checksum.
#[test]
fn what_a_move_already_fired_and_its_stance_are_in_its_checksum() {
    use ambition_platformer2d_core::snapshot::SnapshotResolve as _;
    let bytes = |change: fn(&mut MovePlayback)| {
        let mut playback = MovePlayback::new(chain_link("jab", &[], None), 1.0);
        playback.fired = vec![false; 2];
        change(&mut playback);
        let mut out = Vec::new();
        playback.encode_ref(&mut out);
        out
    };
    let plain = bytes(|_| {});
    assert_ne!(plain, bytes(|playback| playback.fired[1] = true));
    assert_ne!(plain, bytes(|playback| playback.started_grounded = !playback.started_grounded));
}

/// A stick that springs back to the middle gives weak and wrong directions on
/// its way. They do not turn an aim that was already given, and a stick that
/// is rolled along its rim is followed at once.
#[test]
fn a_stick_that_springs_back_does_not_turn_the_aim() {
    let mut playback = MovePlayback::new(spring_back_spec(), 1.0).with_aimed_stick(Some(ae::Vec2::new(0.0, -1.0)));
    let diagonal = ae::Vec2::new(0.7, -0.7);
    playback.latch_aim(Some(diagonal));
    assert_eq!(playback.aimed_stick, Some(diagonal), "a rolled stick is followed at once");
    for weak in [ae::Vec2::new(0.5, -0.1), ae::Vec2::new(0.3, 0.2)] {
        playback.latch_aim(Some(weak));
        assert_eq!(playback.aimed_stick, Some(diagonal));
    }
    for _ in 0..20 {
        playback.latch_aim(None);
    }
    assert_eq!(playback.aimed_stick, Some(diagonal), "a stick at rest takes nothing back");
    let meant = ae::Vec2::new(-0.5, 0.0);
    for _ in 0..crate::moveset::AIM_MEMORY_TICKS {
        playback.latch_aim(Some(meant));
    }
    assert_eq!(playback.aimed_stick, Some(meant), "a small tilt that is held is an aim");
}

fn spring_back_spec() -> MoveSpec {
    ambition_entity_catalog::authoring::hitless_special("aimed", "special_up", 0.18, 0.48)
}
