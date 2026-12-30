use super::*;
use ambition_characters::perception::PerceptionMemory;

fn peer_app() -> bevy::prelude::App {
    let mut app = bevy::prelude::App::new();
    app.init_resource::<PerceptionPeers>()
        .insert_resource(ambition_characters::actor::character_catalog::CharacterCatalog::empty())
        .init_resource::<ambition_combat::authored_volumes::AuthoredAttackVolumeResolver>();
    app
}

fn collect_test_peers(
    mut peers: ResMut<PerceptionPeers>,
    bodies: Query<PeerRead>,
    rooms: LiveRooms,
    strikes: ambition_combat::moveset::MoveStrikeResolver,
) {
    collect_peer_rows(&mut peers, &bodies, &rooms, &strikes, |_| true);
}

fn collect_test_projectiles(
    mut shots: ResMut<PerceptionProjectiles>,
    live: Query<ProjectileRead, With<ambition_projectiles::LiveProjectile>>,
    rooms: LiveRooms,
    aggression: Query<&ambition_combat::components::ActorAggression>,
) {
    collect_projectile_rows(&mut shots, &live, &aggression, &rooms, |_| true);
}

#[test]
fn a_passive_room_collects_peers_only_while_a_module_requests_them() {
    use ambition_characters::actor::{BodyHealth, Health};
    use ambition_characters::brain::StateMachineCfg;
    use bevy::prelude::Update;

    let mut app = peer_app();
    app.add_systems(Update, collect_perception_peers);
    let actor = app.world_mut().spawn((
        FeatureSimEntity,
        Brain::StateMachine(StateMachineCfg::StandStill),
        ambition_combat::components::FeatureId::new("passive"),
        ae::BodyKinematics::default(),
        BodyHealth::new(Health::new(10)),
        ActorFaction::Enemy,
    )).id();
    app.update();
    assert_eq!(app.world().resource::<PerceptionPeers>().row_count(), 0);

    app.world_mut().entity_mut(actor).insert(ModuleObservation {
        demand: PerceptionRequirement::TargetBelief,
        decision: None,
    });
    app.update();
    assert!(app.world().resource::<PerceptionPeers>().peer(actor).is_some());

    app.world_mut().entity_mut(actor).remove::<ModuleObservation>();
    app.update();
    assert_eq!(app.world().resource::<PerceptionPeers>().row_count(), 0);
}

fn reach_moveset(reach: f32) -> ambition_combat::moveset::ActorMoveset {
    use ambition_entity_catalog::{MovesetContract, VolumeShape, WindowTag};
    let mut spec = ambition_characters::moveset_prefabs::simple_melee(&Default::default());
    for window in &mut spec.windows {
        if matches!(window.tag, WindowTag::Active) {
            for volume in &mut window.volumes {
                volume.shape = VolumeShape::Rect { offset: (reach - 1.0, 0.0), half_extents: (1.0, 1.0) };
            }
        }
    }
    ambition_combat::moveset::ActorMoveset(MovesetContract {
        verbs: [("attack".into(), spec.id.clone())].into(),
        moves: vec![spec],
    })
}

fn reach_app(count: usize) -> (bevy::prelude::App, Vec<bevy::prelude::Entity>) {
    use ambition_characters::actor::{BodyHealth, Health};
    use bevy::prelude::Update;
    let mut app = peer_app();
    app.add_systems(Update, collect_test_peers);
    let actors = (0..count).map(|i| app.world_mut().spawn((
        ambition_combat::components::FeatureId::new(format!("actor_{i}")),
        ae::BodyKinematics::default(), BodyHealth::new(Health::new(5)), ActorFaction::Npc,
        reach_moveset(30.0 + i as f32),
    )).id()).collect();
    (app, actors)
}

#[test]
fn a_watcher_reads_the_strike_that_the_body_can_make() {
    use ambition_combat::authored_volumes::AuthoredAttackVolumeResolver;
    use ambition_combat::moveset::MovePlayback;

    let (mut app, actors) = reach_app(1);
    let actor = actors[0];
    let reach = |app: &mut bevy::prelude::App| {
        app.update();
        app.world().resource::<PerceptionPeers>().peer(actor).unwrap().seen.attack_reach
    };
    assert_eq!(reach(&mut app), None);
    let mut spec = reach_moveset(30.0).0.moves.remove(0);
    for volume in spec.windows.iter_mut().flat_map(|window| &mut window.volumes) {
        volume.geometry = ambition_entity_catalog::VolumeGeometry::Sprite;
    }
    app.world_mut().entity_mut(actor).insert(MovePlayback::new(spec, -1.0));
    assert_eq!(reach(&mut app), Some(30.0));
    app.insert_resource(AuthoredAttackVolumeResolver::new(|_, _, _, _, _, _| {
        ae::SampledVolume::Shape(ae::CombatVolume::aabb(ae::Aabb::new(
            ae::Vec2::new(50.0, 0.0), ae::Vec2::splat(6.0),
        )))
    }));
    assert_eq!(reach(&mut app), Some(56.0));
    app.insert_resource(AuthoredAttackVolumeResolver::new(|_, _, _, _, _, _| ae::SampledVolume::Empty));
    assert_eq!(reach(&mut app), Some(0.0));
}

#[test]
fn a_viewport_examines_only_nearby_peers_and_preserves_the_visible_order() {
    use bevy::prelude::{IntoScheduleConfigs, Update};

    let (mut app, actors) = reach_app(100);
    for (index, actor) in actors.into_iter().enumerate() {
        app.world_mut().get_mut::<ae::BodyKinematics>(actor).unwrap().pos.x = index as f32 * 40.0;
    }
    app.add_systems(Update, (|perceived: PerceivedWorld| {
        let center = ae::Vec2::new(100.0, 0.0);
        let viewport_half = ae::Vec2::new(80.0, 25.0);
        let viewport = Viewport::around(center, viewport_half);
        let peers = perceived.candidates_in(None, center, Perception::Sighted { viewport_half });
        assert_eq!(peers.rows.len(), 100);
        assert_eq!(peers.examined(), 4);
        let visible = peers.iter().filter(|peer| viewport.contains(peer.seen.pos)).map(|peer| peer.entity).collect::<Vec<_>>();
        let exhaustive = perceived.peers_in(None).iter().filter(|peer| viewport.contains(peer.seen.pos)).map(|peer| peer.entity).collect::<Vec<_>>();
        assert_eq!(visible, exhaustive);
        assert_eq!(visible.len(), 4);
    }).after(collect_test_peers));
    app.update();
}

#[test]
fn perceived_reach_follows_repertoire_changes_and_body_membership() {
    use ambition_combat::moveset::ActorMoveset;
    use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance};
    let (mut app, actors) = reach_app(2);
    let [alice, bob] = actors[..] else { unreachable!() };
    for _ in 0..3 { app.update(); }
    assert_eq!(app.world().resource::<PerceptionPeers>().peer(alice).unwrap().seen.threat_reach, Some(30.0));
    app.world_mut().get_mut::<ActorMoveset>(alice).unwrap().0 = reach_moveset(85.0).0;
    app.update();
    assert_eq!(app.world().resource::<PerceptionPeers>().peer(alice).unwrap().seen.threat_reach, Some(85.0));
    app.world_mut().entity_mut(alice).insert(InRoomInstance(LiveRoomInstance::ACTIVATION.next()));
    app.world_mut().entity_mut(bob).insert(InRoomInstance(LiveRoomInstance::ACTIVATION));
    for _ in 0..3 {
        app.update();
        let peers = app.world().resource::<PerceptionPeers>();
        assert_eq!(peers.peer(alice).unwrap().seen.threat_reach, Some(85.0));
        assert_eq!(peers.peer(bob).unwrap().seen.threat_reach, Some(31.0));
    }
    app.world_mut().entity_mut(bob).remove::<ActorMoveset>();
    app.world_mut().despawn(alice);
    app.update();
    let peers = app.world().resource::<PerceptionPeers>();
    assert!(peers.peer(alice).is_none());
    assert_eq!(peers.peer(bob).unwrap().seen.threat_reach, None);
}

fn body(pos: ae::Vec2, faction: ActorFaction) -> PerceptionBody {
    PerceptionBody {
        seen: SelfView {
            pos,
            vel: ae::Vec2::ZERO,
            facing: 1.0,
            half_extent: ae::Vec2::new(12.0, 18.0),
            faction,
            gravity_down: ae::Vec2::new(0.0, 1.0),
            on_ground: true,
            running: false,
            stop_distance: 0.0,
            ground_coast_decel: 0.0,
            slash_recoil: 0.0,
            alive: true,
            can_fire: true,
            can_blink: false,
            burst: ae::BurstManeuver::None,
            can_shield: false,
            // A fresh body with its air game intact; the fixture is about what a
            // viewer SEES, and a recovery budget of zero would be a different test.
            air_jumps_left: 1,
            helpless: false,
            phase: BodyPhase::Neutral,
            phase_remaining: 0.0,
            protection_remaining: 0.0,
            tumbling: false,
            damage_taken: 0,
            health_max: 100,
        },
        launch_law: Default::default(),
        // A fixture hands in a peer list it built itself, with no row for the
        // viewer; there is nobody to exclude.
        viewer: None,
        team: None,
        grudge: None,
        unseen: Vec::new(),
    }
}

fn peer(id: &str, pos: ae::Vec2, faction: ActorFaction) -> PerceptionPeer {
    PerceptionPeer {
        seen: PerceivedActor {
            hurt_bounds: None,
            damage_to_defeat: None,
            knockback_weight: 1.0,
            id: id.to_string(),
            pos,
            vel: ae::Vec2::ZERO,
            facing: -1.0,
            half_extent: ae::Vec2::new(12.0, 18.0),
            gravity_down: Some(ae::DEFAULT_GRAVITY_DIR),
            faction,
            alive: true,
            on_ground: true,
            shield_raised: false,
            phase: BodyPhase::Neutral,
            phase_remaining: 0.0,
            attack_reach: None,
            attack_captures: false,
            threat_reach: None,
            protection_remaining: 0.0,
            tumbling: false,
            ledge_hanging: false,
            damage_taken: 0,
            health_max: 100,
            ..Default::default()
        },
        team: None,
        concealed: false,
        entity: bevy::prelude::Entity::PLACEHOLDER,
        room: None,
    }
}

/// A real room: a floor and a wall between two combatants standing on it.
fn arena_world() -> ae::World {
    let blocks = vec![
        ae::Block::solid(
            "floor",
            ae::Vec2::new(-500.0, 200.0),
            ae::Vec2::new(1000.0, 40.0),
        ),
        // A wall at x≈300, between a body at x=100 and one at x=500.
        ae::Block::solid(
            "wall",
            ae::Vec2::new(292.0, 40.0),
            ae::Vec2::new(16.0, 160.0),
        ),
    ];
    ae::World::new(
        "perception_arena",
        ae::Vec2::new(1000.0, 400.0),
        ae::Vec2::new(100.0, 180.0),
        blocks,
    )
}

#[test]
fn a_body_sees_another_bodys_ledge_as_ground() {
    let carrier = Entity::PLACEHOLDER;
    let mut ledge = ae::SurfaceChain::open("ledge", vec![
        ae::Vec2::new(610.0, 190.0),
        ae::Vec2::new(740.0, 190.0),
    ]);
    ledge.carrier = Some(carrier.to_bits());
    let world = arena_world().with_chains(vec![ledge]);
    let mut viewer = body(ae::Vec2::new(680.0, 160.0), ActorFaction::Enemy);
    viewer.seen.on_ground = false;
    let ground = |viewer: &PerceptionBody| {
        build_world_view(viewer, &[], &[], &[], &world, &[], &FactionRelations::default(),
            Perception::Omniscient, 0.0).ground_below()
    };
    assert_eq!(ground(&viewer), Some(190.0));
    viewer.viewer = Some(carrier);
    assert_eq!(ground(&viewer), None);
}

#[test]
fn the_floor_below_a_long_fall_is_available_to_the_brain() {
    let mut viewer = body(ae::Vec2::new(100.0, 40.0), ActorFaction::Enemy);
    viewer.seen.on_ground = false;
    let view = build_world_view(
        &viewer, &[], &[], &[], &arena_world(), &[], &FactionRelations::default(),
        Perception::Sighted { viewport_half: ae::Vec2::splat(40.0) }, 0.0,
    );
    assert_eq!(view.ground_below(), Some(200.0));
    assert_eq!(view.terrain.len(), 1);
}

/// Body-generic + relational: an Enemy body and a Boss body, made mutually
/// hostile, each perceive the other as a hostile target — and the SAME builder
/// runs for a Player-faction body (guardrail #1: no enemy-only path).
#[test]
fn builds_relational_view_for_any_faction() {
    let mut relations = FactionRelations::default();
    relations.set_mutual_hostile(ActorFaction::Enemy, ActorFaction::Boss, true);
    let world = arena_world();

    let enemy = body(ae::Vec2::new(100.0, 180.0), ActorFaction::Enemy);
    let peers = vec![peer("pca", ae::Vec2::new(180.0, 180.0), ActorFaction::Boss)];
    let view = build_world_view(
        &enemy,
        &peers,
        &[],
        &[],
        &world,
        &[],
        &relations,
        Perception::Sighted {
            viewport_half: DEFAULT_VIEWPORT_HALF,
        },
        0.0,
    );
    // The Boss peer is in view and resolved hostile to the Enemy viewer.
    assert_eq!(view.actors.len(), 1);
    assert!(view.actors[0].hostile_to_self);
    assert_eq!(view.nearest_hostile().map(|a| a.id.as_str()), Some("pca"));
    // The floor + wall are clipped into the local terrain.
    assert!(
        view.terrain.iter().any(|s| s.kind == SolidKind::Solid),
        "the real floor/wall geometry is carried into the view"
    );

    // The exact same function builds a view for a PLAYER-faction body — the
    // player-robot body perceives identically (no player-centric branch). It
    // sees an Npc peer (which neither faction fights by default), and resolves
    // it as NOT a target — proving hostility is data, not the viewer's type.
    let player = body(ae::Vec2::new(100.0, 180.0), ActorFaction::Player);
    let npc_peers = vec![peer(
        "bystander",
        ae::Vec2::new(180.0, 180.0),
        ActorFaction::Npc,
    )];
    let player_view = build_world_view(
        &player,
        &npc_peers,
        &[],
        &[],
        &world,
        &[],
        &relations,
        Perception::Sighted {
            viewport_half: DEFAULT_VIEWPORT_HALF,
        },
        0.0,
    );
    assert_eq!(player_view.actors.len(), 1);
    assert!(!player_view.actors[0].hostile_to_self);
    assert_eq!(player_view.nearest_hostile().count_or_none(), 0);
}

/// §A7 grudge: a SAME-faction peer the viewer holds a grudge against is
/// perceived as hostile (so `nearest_hostile` finds a grudge-duel opponent that
/// faction hostility alone would miss) — matching `select_actor_targets`' foe set.
#[test]
fn a_grudge_makes_a_same_faction_peer_hostile() {
    let relations = FactionRelations::default(); // no Npc↔Npc hostility
    let world = arena_world();
    // Two distinct real entity handles from a throwaway ECS world.
    let mut ecs = bevy::prelude::World::new();
    let foe_entity = ecs.spawn_empty().id();
    let other_entity = ecs.spawn_empty().id();
    // Two same-faction NPCs; without a grudge neither is a foe.
    let mut viewer = body(ae::Vec2::new(100.0, 180.0), ActorFaction::Npc);
    let mut foe = peer("duel_foe", ae::Vec2::new(180.0, 180.0), ActorFaction::Npc);
    foe.entity = foe_entity;

    // No grudge → the same-faction peer is NOT a target.
    let view = build_world_view(
        &viewer,
        std::slice::from_ref(&foe),
        &[],
        &[],
        &world,
        &[],
        &relations,
        Perception::Sighted {
            viewport_half: DEFAULT_VIEWPORT_HALF,
        },
        0.0,
    );
    assert_eq!(view.actors.len(), 1);
    assert!(
        !view.actors[0].hostile_to_self,
        "same faction, no grudge → not a foe"
    );
    assert!(view.nearest_hostile().is_none());

    // Grudge against that exact entity → it becomes the perceived hostile.
    viewer.grudge = Some(ambition_combat::components::Grudge::Body(foe_entity));
    let view = build_world_view(
        &viewer,
        std::slice::from_ref(&foe),
        &[],
        &[],
        &world,
        &[],
        &relations,
        Perception::Sighted {
            viewport_half: DEFAULT_VIEWPORT_HALF,
        },
        0.0,
    );
    assert!(view.actors[0].hostile_to_self, "the grudge entity is a foe");
    assert_eq!(
        view.nearest_hostile().map(|a| a.id.as_str()),
        Some("duel_foe"),
        "nearest_hostile resolves the grudge opponent (the duel mechanism)"
    );
    // A grudge against a DIFFERENT entity does not implicate this peer.
    viewer.grudge = Some(ambition_combat::components::Grudge::Body(other_entity));
    let view = build_world_view(
        &viewer,
        std::slice::from_ref(&foe),
        &[],
        &[],
        &world,
        &[],
        &relations,
        Perception::Sighted {
            viewport_half: DEFAULT_VIEWPORT_HALF,
        },
        0.0,
    );
    assert!(
        !view.actors[0].hostile_to_self,
        "a grudge against someone else spares this peer"
    );
}

/// Line-of-fire over the REAL clipped geometry: a wall between two bodies
/// blocks the shot; an unobstructed shot is clear. This is the query reusing
/// the same solids the physics collides against.
#[test]
fn line_of_fire_uses_real_clipped_terrain() {
    let relations = FactionRelations::default();
    let world = arena_world();
    let shooter = body(ae::Vec2::new(100.0, 120.0), ActorFaction::Enemy);
    let view = build_world_view(
        &shooter,
        &[],
        &[],
        &[],
        &world,
        &[],
        &relations,
        Perception::Sighted {
            viewport_half: DEFAULT_VIEWPORT_HALF,
        },
        0.0,
    );
    // Target on the far side of the x≈300 wall, same height → blocked.
    assert!(!view.line_of_fire(ae::Vec2::new(500.0, 120.0)));
    // Target straight up (clear of floor + wall) → in line of fire.
    assert!(view.line_of_fire(ae::Vec2::new(100.0, 60.0)));
}

/// ⭐ AN OMNISCIENT BODY PERCEIVES A PEER ANYWHERE, which is what the policy has
/// always claimed and did not do: the view was built at the default extent under
/// both modes, and only the `ActorTarget` derivation ignored the box. A brain
/// that reaches its foe through `view.actors` — the fighter brain does — saw an
/// "omniscient" body as sighted at 480px.
///
/// ⛔ The twin below is the other half of the same rule and they must be read
/// together: same viewer, same peer, same distance, opposite policy, opposite
/// answer. A change that made this pass by clipping nothing at all would take
/// `peers_outside_viewport_are_not_perceived` down with it.
#[test]
fn an_omniscient_body_perceives_a_peer_far_outside_its_tactical_extent() {
    let mut relations = FactionRelations::default();
    relations.set_mutual_hostile(ActorFaction::Enemy, ActorFaction::Boss, true);
    let world = arena_world();
    let viewer = body(ae::Vec2::new(100.0, 180.0), ActorFaction::Enemy);
    let peers = vec![peer(
        "far",
        ae::Vec2::new(2000.0, 180.0),
        ActorFaction::Boss,
    )];
    let view = build_world_view(
        &viewer,
        &peers,
        &[],
        &[],
        &world,
        &[],
        &relations,
        Perception::Omniscient,
        0.0,
    );
    assert_eq!(
        view.actors.len(),
        1,
        "an omniscient body knows where every hostile is, at any distance"
    );
    assert!(
        view.nearest_hostile().is_some(),
        "and the brain reaches it through the view, not only through ActorTarget"
    );
    // The TACTICAL extent is unchanged — omniscience is a claim about where
    // bodies are, not a licence to fold a whole room's geometry into one tick.
    assert_eq!(view.viewport.half_extent, DEFAULT_VIEWPORT_HALF);
}

/// A body only perceives what is inside its viewport — a peer far outside is
/// not in the actor list (it would instead be retained by `WorldMemory`).
#[test]
fn peers_outside_viewport_are_not_perceived() {
    let mut relations = FactionRelations::default();
    relations.set_mutual_hostile(ActorFaction::Enemy, ActorFaction::Boss, true);
    let world = arena_world();
    let viewer = body(ae::Vec2::new(100.0, 180.0), ActorFaction::Enemy);
    // Far beyond DEFAULT_VIEWPORT_HALF.x = 480.
    let peers = vec![peer(
        "far",
        ae::Vec2::new(2000.0, 180.0),
        ActorFaction::Boss,
    )];
    let view = build_world_view(
        &viewer,
        &peers,
        &[],
        &[],
        &world,
        &[],
        &relations,
        Perception::Sighted {
            viewport_half: DEFAULT_VIEWPORT_HALF,
        },
        0.0,
    );
    assert!(view.actors.is_empty(), "an out-of-viewport peer is unseen");
}

/// A hostile projectile in view is flagged as a threat; a same-side one is not.
#[test]
fn projectile_threat_resolved_relationally() {
    let relations = FactionRelations::default();
    let world = arena_world();
    let player = body(ae::Vec2::new(100.0, 180.0), ActorFaction::Player);
    let shots = vec![
        // Enemy shot near the player → threatens the player.
        PerceptionProjectile {
            grudge: None,
            pos: ae::Vec2::new(160.0, 180.0),
            vel: ae::Vec2::new(-200.0, 0.0),
            damage: 1,
            faction: Some(ActorFaction::Enemy),
            team: None,
            room: None,
        },
        // Player's own shot → does not threaten the player.
        PerceptionProjectile {
            grudge: None,
            pos: ae::Vec2::new(160.0, 180.0),
            vel: ae::Vec2::new(200.0, 0.0),
            damage: 1,
            faction: Some(ActorFaction::Player),
            team: None,
            room: None,
        },
        // Environmental/ownerless shot → indiscriminate, matching damage routing.
        PerceptionProjectile {
            grudge: None,
            pos: ae::Vec2::new(140.0, 180.0),
            vel: ae::Vec2::new(-50.0, 0.0),
            damage: 1,
            faction: None,
            team: None,
            room: None,
        },
    ];
    let resident = body(player.seen.pos, ActorFaction::Npc);
    let bystander = build_world_view(
        &resident, &[], &shots, &[], &world, &[], &relations,
        Perception::Sighted { viewport_half: DEFAULT_VIEWPORT_HALF }, 0.0,
    );
    assert!(bystander.projectiles[1].hostile_to_self, "the player shot can hit a neutral resident");

    // Same authored faction but a different match team: team authority
    // outranks faction exactly as projectile damage does.
    let mut team_player = body(ae::Vec2::new(100.0, 180.0), ActorFaction::Player);
    team_player.team = Some(ambition_combat::targeting::MatchTeam::new("blue"));
    let team_shot = PerceptionProjectile {
        grudge: None,
        pos: ae::Vec2::new(150.0, 180.0),
        vel: ae::Vec2::ZERO,
        damage: 1,
        faction: Some(ActorFaction::Player),
        team: Some(ambition_combat::targeting::MatchTeam::new("red")),
        room: None,
    };
    let team_view = build_world_view(
        &team_player,
        &[],
        &[team_shot],
        &[],
        &world,
        &[],
        &relations,
        Perception::Sighted {
            viewport_half: DEFAULT_VIEWPORT_HALF,
        },
        0.0,
    );
    assert!(
        team_view.projectiles[0].hostile_to_self,
        "different match teams make the projectile threatening even when factions match"
    );

    let view = build_world_view(
        &player,
        &[],
        &shots,
        &[],
        &world,
        &[],
        &relations,
        Perception::Sighted {
            viewport_half: DEFAULT_VIEWPORT_HALF,
        },
        0.0,
    );
    assert_eq!(view.projectiles.len(), 3);
    assert_eq!(
        view.projectiles
            .iter()
            .filter(|p| p.hostile_to_self)
            .count(),
        2
    );
    assert_eq!(
        view.incoming_threats().count(),
        2,
        "both the hostile enemy shot and the ownerless environmental shot are closing; \
         the friendly shot is receding and must not be a dodge candidate",
    );
}

/// Portals are clipped to the viewport and the paired exit is resolvable from
/// the perceived value (the data S5 routes through).
#[test]
fn portals_in_view_link_to_their_pair() {
    let relations = FactionRelations::default();
    let world = arena_world();
    let viewer = body(ae::Vec2::new(100.0, 180.0), ActorFaction::Enemy);
    let near = PerceptionPortal {
        pos: ae::Vec2::new(140.0, 180.0),
        normal: ae::Vec2::new(-1.0, 0.0),
        half_extent: ae::Vec2::new(4.0, 24.0),
        channel_key: 3,
    };
    let near_pair = PerceptionPortal {
        pos: ae::Vec2::new(260.0, 180.0),
        normal: ae::Vec2::new(1.0, 0.0),
        half_extent: ae::Vec2::new(4.0, 24.0),
        channel_key: 3,
    };
    // Far outside DEFAULT_VIEWPORT_HALF.x = 480 — clipped out.
    let far = PerceptionPortal {
        pos: ae::Vec2::new(3000.0, 180.0),
        normal: ae::Vec2::new(0.0, -1.0),
        half_extent: ae::Vec2::new(24.0, 4.0),
        channel_key: 5,
    };
    let view = build_world_view(
        &viewer,
        &[],
        &[],
        &[near, near_pair, far],
        &world,
        &[],
        &relations,
        Perception::Sighted {
            viewport_half: DEFAULT_VIEWPORT_HALF,
        },
        0.0,
    );
    assert_eq!(
        view.portals.len(),
        2,
        "the far portal is clipped out of view"
    );
    let entry = view
        .portals
        .iter()
        .find(|p| p.pos == ae::Vec2::new(140.0, 180.0))
        .unwrap();
    assert_eq!(
        view.linked_portal(entry).map(|p| p.pos),
        Some(ae::Vec2::new(260.0, 180.0)),
        "entering one aperture resolves to its same-channel exit"
    );
}

/// §A7 peers-wiring: `collect_test_peers` snapshots EVERY body (player,
/// actor, boss — all carry `BodyKinematics`) into the resource `build_world_view`
/// reads, with its source `Entity` (so a viewer excludes itself).
///
/// ⛔⛤ **THE SECOND BODY USED TO CARRY NO IDENTITY AT ALL, AND THIS ARM ASSERTED
/// THE DEFECT.** *"A body without a `FeatureId` still gets a stable non-empty
/// id"* was satisfied by `format!("e{}", entity.index())` — an ECS
/// allocation-order artefact that became the KEY of a peer-checksummed
/// `BTreeMap`. The fallback is `SimId` now and there is no third rung, so this
/// body carries one and the arm's subject survives: every body with an identity
/// is snapshotted.
/// OW1 cut 4: a viewer perceives only the bodies of its own live room.
///
/// Live rooms #0 and #1 are both live. #0 holds alice and carol, #1 holds
/// bob, and an unstamped dave. With two live rooms, dave is in neither. The
/// control is the whole population: every body is snapshotted, and
/// `peers_in` only takes it apart.
#[test]
fn a_viewer_perceives_only_the_bodies_of_its_own_live_room() {
    use ambition_characters::actor::{BodyHealth, Health};
    use ambition_platformer2d_shared_tangle::lifecycle::{
        InRoomInstance, LiveRoomInstance, RoomInstanceRoot,
    };
    use bevy::prelude::*;

    #[derive(Resource, Default)]
    struct Seen(Vec<Vec<String>>);
    fn probe(perceived: PerceivedWorld, mut seen: ResMut<Seen>) {
        let first = LiveRoomInstance::ACTIVATION;
        seen.0 = [Some(first), Some(first.next()), None]
            .into_iter()
            .map(|room| {
                let mut ids: Vec<_> = perceived.peers_in(room).iter().map(|peer| peer.seen.id.clone()).collect();
                ids.sort();
                ids
            })
            .collect();
    }

    let mut app = peer_app();
    app.init_resource::<Seen>();
    app.add_systems(Update, (collect_test_peers, probe).chain());
    let first = LiveRoomInstance::ACTIVATION;
    for room in [first, first.next()] {
        app.world_mut().spawn((RoomInstanceRoot, room));
    }
    for (id, room) in [("alice", Some(first)), ("bob", Some(first.next())), ("carol", Some(first)), ("dave", None)] {
        let mut body = app.world_mut().spawn((
            ambition_combat::components::FeatureId::new(id),
            ambition_platformer2d_core::BodyKinematics { material: Default::default(),
                pos: ae::Vec2::new(10.0, 20.0),
                vel: ae::Vec2::ZERO,
                canonical_size: ae::Vec2::new(14.0, 22.0),
                facing: 1.0,
            },
            BodyHealth::new(Health::new(5)),
            ActorFaction::Enemy,
        ));
        if let Some(room) = room {
            body.insert(InRoomInstance(room));
        }
    }
    app.update();

    assert_eq!(app.world().resource::<PerceptionPeers>().rows.len(), 4, "control: every body is snapshotted");
    assert_eq!(
        app.world().resource::<Seen>().0,
        vec![vec!["alice", "carol"], vec!["bob"], vec!["dave"]],
        "a viewer perceived a body in another live room"
    );
}

#[test]
fn collect_test_peers_snapshots_every_body() {
    use ambition_characters::actor::{BodyHealth, Health};
    use bevy::prelude::*;

    let mut app = peer_app();
    app.add_systems(Update, collect_test_peers);
    let kin = |x: f32| ambition_platformer2d_core::BodyKinematics { material: Default::default(),
        pos: ae::Vec2::new(x, 20.0),
        vel: ae::Vec2::ZERO,
        canonical_size: ae::Vec2::new(14.0, 22.0),
        facing: 1.0,
    };
    let alice = app
        .world_mut()
        .spawn((
            ambition_combat::components::FeatureId::new("alice"),
            kin(10.0),
            BodyHealth::new(Health::new(5)),
            ActorFaction::Enemy,
        ))
        .id();
    // No FeatureId — named by the `SimId` every simulated body owes, which is
    // what `ensure_sim_id` mints for one carrying an authored fact and what a
    // dynamic spawn site mints for one that does not.
    let bob = app
        .world_mut()
        .spawn((
            kin(90.0),
            BodyHealth::new(Health::new(5)),
            ActorFaction::Boss,
            ambition_platformer2d_shared_tangle::sim_id::SimId::player_slot(3),
        ))
        .id();
    app.update();

    let peers = app.world().resource::<PerceptionPeers>();
    assert_eq!(peers.rows.len(), 2, "every body is snapshotted");
    let a = peers.peer(alice).unwrap();
    assert_eq!(a.seen.id, "alice");
    assert_eq!(a.seen.pos, ae::Vec2::new(10.0, 20.0));
    assert_eq!(a.seen.faction, ActorFaction::Enemy);
    assert!(a.seen.alive);
    let b = peers.peer(bob).unwrap();
    assert_eq!(
        b.seen.id, "slot:3",
        "a `FeatureId`-less body is named by its `SimId`, not by its ECS index"
    );
    // ⛔ A KEY-SPACE RATCHET: no perceived id may be an `e123`-style ECS index.
    //
    // ⚠ **AND IT IS BELT-AND-BRACES RATHER THAN A SECOND WITNESS — MEASURED.**
    // Re-adding `.or_else(|| Some(format!("e{}", entity.index())))` reddens
    // `a_perceivable_body_with_no_canonical_identity_is_refused` and does NOT
    // redden this loop, because both bodies here HAVE identities so the fallback
    // is unreachable from them. A poison that does not fire is a finding: what
    // this loop actually covers is a future id source that renders an index for
    // a body that does have an identity, which the refusal arm cannot see.
    for peer in &peers.rows {
        let index_shaped = peer
            .seen.id
            .strip_prefix('e')
            .is_some_and(|rest| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()));
        assert!(
            !index_shaped,
            "`{}` is an ECS-index-shaped perception key. That string becomes a \
             key of `WorldMemory::actors` inside a peer-checksummed component, \
             and its iteration order also breaks the tie between two \
             equally-confident hostiles — so two peers would chase different \
             targets. Name the body from `FeatureId` or `SimId`.",
            peer.seen.id
        );
    }
    use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance};
    app.world_mut().entity_mut(alice).insert(InRoomInstance(LiveRoomInstance::ACTIVATION.next()));
    app.world_mut().entity_mut(bob).insert((InRoomInstance(LiveRoomInstance::ACTIVATION), ambition_combat::targeting::MatchTeam::new("blue")));
    app.update();
    let peers = app.world().resource::<PerceptionPeers>();
    assert_eq!(peers.peer(alice).unwrap().seen.id, "alice");
    assert_eq!(peers.peer(bob).unwrap().team.as_ref().unwrap().0, "blue");
    app.world_mut().despawn(alice);
    app.world_mut().entity_mut(bob).insert((kin(123.0), ambition_combat::targeting::MatchTeam::new("red")));
    app.update();
    let peers = app.world().resource::<PerceptionPeers>();
    assert!(peers.peer(alice).is_none());
    let bob = peers.peer(bob).unwrap();
    assert_eq!(bob.seen.id, "slot:3");
    assert_eq!(bob.seen.pos.x, 123.0);
    assert_eq!(bob.team.as_ref().unwrap().0, "red");

}

/// ⛔⛤ **A PERCEIVABLE BODY THAT NOTHING CAN NAME IS REFUSED, LOUDLY — AND FOR A
/// DAY IT WAS REMEMBERED UNDER ITS ECS INDEX INSTEAD.**
///
/// The waiver said a shipped composition builds no such body. The structure does
/// not enforce that: `ensure_sim_id` DECLINES for a `BodyKinematics` body with
/// neither `FeatureId` nor `PrimaryPlayer` and leaves the mint to the spawn site,
/// so a future spawn road can put an allocation-order artefact straight back into
/// peer-mechanical memory. Named by the GPT architecture review of 2026-09-16.
///
/// ⚠ A `debug_assert`, the same trade `ensure_sim_id`'s own decline states: the
/// guard exists exactly where a test can construct the population, and cannot
/// pause a shipped game over a body that is very likely harmless.
///
/// ⭐ **AND SKIPPING IS THE DETERMINISTIC ANSWER, WHICH THE INDEX WAS NOT.** A
/// body no peer can name is unnameable on BOTH peers, so declining to perceive it
/// AGREES between them; an index disagrees.
#[test]
#[should_panic(expected = "no canonical identity and nothing to derive one from")]
fn a_perceivable_body_with_no_canonical_identity_is_refused() {
    use ambition_characters::actor::{BodyHealth, Health};
    use bevy::prelude::*;

    let mut app = peer_app();
    app.add_systems(Update, collect_test_peers);
    app.world_mut().spawn((
        ambition_platformer2d_core::BodyKinematics { material: Default::default(),
            pos: ae::Vec2::new(10.0, 20.0),
            vel: ae::Vec2::ZERO,
            canonical_size: ae::Vec2::new(14.0, 22.0),
            facing: 1.0,
        },
        BodyHealth::new(Health::new(5)),
        ActorFaction::Enemy,
    ));
    app.update();
}

/// §A7 projectiles-wiring: `collect_test_projectiles` snapshots the single
/// live-projectile occurrence family exactly once and reads side from the frozen
/// allegiance rather than from the shot's presentation vocabulary.
#[test]
fn collect_test_projectiles_snapshots_live_projectiles_once_with_frozen_side() {
    use bevy::prelude::*;

    let mut app = App::new();
    app.init_resource::<PerceptionProjectiles>();
    app.add_systems(Update, collect_test_projectiles);
    let kin = |x: f32| ambition_platformer2d_core::BodyKinematics { material: Default::default(),
        pos: ae::Vec2::new(x, 0.0),
        vel: ae::Vec2::new(-100.0, 0.0),
        canonical_size: ae::Vec2::new(8.0, 8.0),
        facing: -1.0,
    };
    let game = |dmg: i32| ambition_projectiles::ProjectileGameplay {
        properties: Default::default(),
        guard: Default::default(),
        age: 0.0,
        max_lifetime: 2.0,
        gravity: 0.0,
        damage: dmg,
        bounces_remaining: 0,
        world_hit: ambition_projectiles::WorldHitPolicy::ExpireOnContact,
        hits_cleared_on_leg: 0,
        splash_half_extent: 0.0,
        rebound: Default::default(),
    };
    app.world_mut().spawn((
        ambition_projectiles::LiveProjectile,
        kin(200.0),
        game(3),
        ambition_combat::allegiance::AttackAllegiance {
            driver: None,
            faction: ActorFaction::Enemy,
            team: Some(ambition_combat::targeting::MatchTeam::new("red")),
        },
    ));
    app.world_mut()
        .spawn((ambition_projectiles::LiveProjectile, kin(50.0), game(2)));
    app.world_mut().spawn((
        ambition_projectiles::LiveProjectile,
        kin(300.0),
        game(4),
        ambition_combat::allegiance::AttackAllegiance::from_body(
            ActorFaction::Enemy, None,
            Some(&ambition_characters::control::DrivingParticipant(ambition_characters::control::PlayerSlot(1))),
        ),
    ));
    app.update();

    let shots = app.world().resource::<PerceptionProjectiles>();
    assert_eq!(shots.0.len(), 3, "one row per live projectile");
    assert!(
        shots.0.iter().any(|p| {
            p.faction == Some(ActorFaction::Enemy)
                && p.team.as_ref().is_some_and(|team| team.as_str() == "red")
                && p.damage == 3
        }),
        "the sided shot carries its frozen allegiance"
    );
    assert!(shots.0.iter().any(|shot| shot.faction == Some(ActorFaction::Player) && shot.damage == 4),
        "a possessed body's shot is perceived on its participant's side");
    assert!(
        shots
            .0
            .iter()
            .any(|p| p.faction.is_none() && p.team.is_none() && p.damage == 2),
        "an ownerless shot remains explicitly unsided rather than defaulting to Player"
    );
}

// ── FB1: the view-audit regressions ──

/// Both fill sites passed `size` straight through, so every body perceived itself and everyone
/// else as twice its real box.
///
/// This test pins the CONTRACT rather than the call sites: the view's
/// half-extent must equal the body's real `aabb()` half-extent.
#[test]
fn the_views_half_extent_is_a_half_extent() {
    let kin_size = ae::Vec2::new(24.0, 36.0);
    let real_half = ae::Aabb::new(ae::Vec2::ZERO, kin_size * 0.5).half_size();
    assert_eq!(
        real_half,
        kin_size * 0.5,
        "if this ever changes, both perception fill sites must change with it"
    );
    let mut b = body(ae::Vec2::new(0.0, 100.0), ActorFaction::Enemy);
    b.seen.half_extent = kin_size * 0.5;
    let world = corridor_world(50.0);
    let view = build_world_view(
        &b,
        &[],
        &[],
        &[],
        &world,
        &[],
        &FactionRelations::default(),
        Perception::Sighted {
            viewport_half: DEFAULT_VIEWPORT_HALF,
        },
        0.0,
    );
    // The observable consequence, on the value the builder actually published:
    // a HALF, never the full size, and never doubled on the way through.
    assert_eq!(
        view.self_view.half_extent, real_half,
        "the builder published {:?} for a body whose real half-extent is \
         {real_half:?} — the 2x bug is back",
        view.self_view.half_extent
    );
    // And it is a half of the SIZE, which is the mistake that was made: a fill
    // site passing `size` straight through would produce this value instead.
    assert_ne!(
        view.self_view.half_extent, kin_size,
        "poison: the view is carrying the FULL body size as a half-extent"
    );
}

/// A corridor at y=100 whose vertical opening is `gap` px, walled above/below.
fn corridor_world(gap: f32) -> ae::World {
    let half = gap * 0.5;
    let blocks = vec![
        ae::Block::solid(
            "ceil",
            ae::Vec2::new(-500.0, 100.0 - half - 200.0),
            ae::Vec2::new(1000.0, 200.0),
        ),
        ae::Block::solid(
            "floor",
            ae::Vec2::new(-500.0, 100.0 + half),
            ae::Vec2::new(1000.0, 200.0),
        ),
    ];
    ae::World::new(
        "corridor",
        ae::Vec2::new(1000.0, 600.0),
        ae::Vec2::ZERO,
        blocks,
    )
}

/// The stage is not viewport-clipped. A fighter can see the blastzones;
/// L1's `Recovery`/`EdgeGuard` are undecidable otherwise. The viewport here is
/// far smaller than the room.
#[test]
fn the_view_carries_the_whole_stage_not_the_viewport() {
    let world = arena_world();
    let view = build_world_view(
        &body(ae::Vec2::new(0.0, 180.0), ActorFaction::Enemy),
        &[],
        &[],
        &[],
        &world,
        &[],
        &FactionRelations::default(),
        Perception::Sighted {
            viewport_half: ae::Vec2::splat(40.0), // a tiny viewport
        },
        0.0,
    );
    assert_eq!(view.stage.bounds.min, ae::Vec2::ZERO);
    assert_eq!(view.stage.bounds.max, world.size);
    assert!(view.stage.bounds.max.x > view.viewport.half_extent.x * 2.0);
}

/// The move-phase reader's priority order: hitstun beats a swing (a body
/// knocked out of its own attack is reeling, not attacking), and a swing beats
/// a raised shield.
#[test]
fn hitstun_outranks_a_swing_and_a_swing_outranks_a_shield() {
    use ambition_characters::actor::BodyCombat;
    let shield_up = ae::BodyShieldState {
        active: true,
        ..Default::default()
    };

    let mut reeling = BodyCombat::default();
    reeling.hitstun_timer = 0.4;
    assert_eq!(
        body_phase(Some(&reeling), None, Some(&shield_up)),
        (BodyPhase::Hitstun, 0.4)
    );

    reeling.sleep_timer = 1.0;
    assert_eq!(body_phase(Some(&reeling), None, None), (BodyPhase::Hitstun, 1.0));
    reeling.hitstun_timer = 0.0;
    assert_eq!(body_phase(Some(&reeling), None, None), (BodyPhase::Hitstun, 1.0));
    assert_eq!(
        body_phase(Some(&BodyCombat::default()), None, Some(&shield_up)),
        (BodyPhase::Shielding, 0.0)
    );
    assert_eq!(
        body_phase(None, None, None),
        (BodyPhase::Neutral, 0.0),
        "a body with no combat components is neutral, not unknown"
    );
}

/// A swing in its recovery reports the time left in it: that is the window a
/// whiff opens, and the whole punish read stands on it.
#[test]
fn a_swing_in_recovery_reports_the_time_left_in_it() {
    let mut swing = ambition_combat::components::MeleeSwing::new(ambition_combat::AttackSpec {
        intent: ambition_combat::AttackIntent::Forward,
        startup_seconds: 0.2,
        active_seconds: 0.1,
        recovery_seconds: 0.5,
        hitbox_offset: ae::Vec2::ZERO,
        hitbox_half_size: ae::Vec2::ONE,
        self_impulse: ae::Vec2::ZERO,
        knockback: ae::Vec2::ZERO,
    });
    swing.elapsed = 0.4;
    let (phase, remaining) = body_phase(None, Some(&swing), None);
    assert_eq!(phase, BodyPhase::AttackRecovery);
    assert!((remaining - 0.4).abs() < 1e-4, "0.8 s in all, 0.4 s gone: {remaining}");
}

#[test]
fn i_frames_are_perceivable_because_the_body_flashes() {
    use ambition_characters::actor::BodyCombat;
    let mut c = BodyCombat::default();
    assert_eq!(body_protection_remaining(Some(&c)), 0.0);
    c.damage_invuln_timer = 0.2;
    assert_eq!(body_protection_remaining(Some(&c)), c.damage_invuln_timer);
}

trait CountOrNone {
    /// Tiny test helper: count an `Option<&T>` as 0 or 1 without importing extra
    /// machinery — keeps the `nearest_hostile() == None` assertion terse.
    fn count_or_none(self) -> usize;
}

impl<T> CountOrNone for Option<T> {
    fn count_or_none(self) -> usize {
        self.map(|_| 1).unwrap_or(0)
    }
}

/// Two seats on different teams are foes even when they share a faction.
///
/// `damage_lands_between` gives the TEAM relation precedence over factions;
/// perception did not, so it disagreed with the damage rule about who the enemy
/// is. In a free-for-all — every seat its own team, which is what a 4-player
/// smash authors — `faction_for` alternates Player/Enemy by seat index, so seats
/// 0 and 2 share a faction on different teams. They could hit each other and
/// could not SEE each other, and a brain with no perceived foe stands still.
#[test]
fn a_different_team_is_hostile_even_on_the_same_faction() {
    use ambition_combat::targeting::MatchTeam;

    let world = arena_world();
    let relations = FactionRelations::default();

    let mut me = body(ae::Vec2::new(0.0, 0.0), ActorFaction::Player);
    me.team = Some(MatchTeam::new("seat 1"));
    let mut them = peer("them", ae::Vec2::new(50.0, 0.0), ActorFaction::Player);
    them.team = Some(MatchTeam::new("seat 3"));

    let view = build_world_view(
        &me,
        &[them.clone()],
        &[],
        &[],
        &world,
        &[],
        &relations,
        Perception::Sighted {
            viewport_half: DEFAULT_VIEWPORT_HALF,
        },
        0.0,
    );
    assert!(
        view.actors[0].hostile_to_self,
        "a different team is a foe; the damage rule already says so"
    );

    // And the converse: the same team is NOT, whatever the factions say.
    let mut ally = peer("ally", ae::Vec2::new(50.0, 0.0), ActorFaction::Enemy);
    ally.team = Some(MatchTeam::new("seat 1"));
    let view = build_world_view(
        &me,
        &[ally],
        &[],
        &[],
        &world,
        &[],
        &relations,
        Perception::Sighted {
            viewport_half: DEFAULT_VIEWPORT_HALF,
        },
        0.0,
    );
    assert!(
        !view.actors[0].hostile_to_self,
        "a teammate is not a target, and reading factions instead would make \
         every 2v2 a free-for-all in the brain's eyes"
    );
}

/// ⛔⛔ **A VIEWER MUST NOT PERCEIVE ITSELF.**
///
/// This is the entire job the deleted `peers_seen_by` was doing, and deleting it
/// is what removed ~16.8k struct-and-`String` clones per tick from the hall.
/// Every viewer now reads the SAME shared snapshot — which contains its own row
/// — and self-exclusion is one comparison against `PerceptionBody::viewer`
/// inside `build_world_view`.
///
/// Get it wrong and a body perceives itself as another actor: `nearest_hostile`
/// can return the viewer, a grudge-holder becomes hostile to itself, and every
/// distance query has a zero in it. Nothing panics. The brains simply act on a
/// world with a duplicate of themselves in it.
mod a_viewer_is_not_its_own_peer {
    use super::*;
    use bevy::prelude::*;

    /// Two REAL entities, because `Entity::PLACEHOLDER` is what every other
    /// fixture in this file uses and a test where viewer and peer are the same
    /// placeholder cannot tell exclusion from an empty list.
    fn two_entities() -> (Entity, Entity) {
        let mut world = World::new();
        (world.spawn_empty().id(), world.spawn_empty().id())
    }

    #[test]
    fn the_viewers_own_row_is_excluded_from_the_shared_snapshot() {
        let (me, other) = two_entities();
        let world = arena_world();
        let relations = FactionRelations::default();

        let mut viewer = body(ae::Vec2::new(100.0, 180.0), ActorFaction::Enemy);
        viewer.viewer = Some(me);

        // The shared snapshot, exactly as `PerceivedWorld::peers()` hands it
        // over: it contains the viewer.
        let mut my_row = peer("me", ae::Vec2::new(100.0, 180.0), ActorFaction::Enemy);
        my_row.entity = me;
        let mut their_row = peer("them", ae::Vec2::new(180.0, 180.0), ActorFaction::Player);
        their_row.entity = other;
        let snapshot = vec![my_row, their_row];

        let view = build_world_view(
            &viewer,
            &snapshot,
            &[],
            &[],
            &world,
            &[],
            &relations,
            Perception::Omniscient,
            0.0,
        );

        assert_eq!(
            view.actors.len(),
            1,
            "the viewer's own row must not reach the brain; got {:?}",
            view.actors.iter().map(|a| &a.id).collect::<Vec<_>>()
        );
        assert_eq!(view.actors[0].id, "them");
    }

    /// Premise guard: exclusion must remove ONE row, not the population.
    ///
    /// Without this, a filter that dropped everything — or a `viewer` that
    /// matched every peer because they all share `Entity::PLACEHOLDER` — would
    /// pass the arm above.
    #[test]
    fn a_viewer_with_no_row_in_the_snapshot_excludes_nobody() {
        let (me, other) = two_entities();
        let world = arena_world();
        let relations = FactionRelations::default();

        let mut viewer = body(ae::Vec2::new(100.0, 180.0), ActorFaction::Enemy);
        viewer.viewer = Some(me);

        let mut their_row = peer("them", ae::Vec2::new(180.0, 180.0), ActorFaction::Player);
        their_row.entity = other;

        let view = build_world_view(
            &viewer,
            &[their_row],
            &[],
            &[],
            &world,
            &[],
            &relations,
            Perception::Omniscient,
            0.0,
        );
        assert_eq!(view.actors.len(), 1, "nobody to exclude, so nobody is");
    }
}

/// ⛔⛔ A BRAIN THAT STOPS PERCEIVING MUST NOT KEEP WHAT IT LAST BELIEVED.
///
/// ⚠ **AND THIS IS A UNIT TEST ON PURPOSE — the behavioural one was PRICED AND
/// DECLINED, not forgotten.** The regression a reviewer would want is
/// end-to-end: observe a hostile, `BrainCommand` to StandStill, tick, switch
/// back, assert the old hostile is not recovered. Running the invariant in situ
/// means driving `tick_actor_brains`, whose parameter list alone is **145 lines**
/// (`update.rs:223-368`) — `PerceivedWorld`, `WorldTime`, `GameplayElapsed` and
/// a dozen more authorities — and NOTHING in the tree drives it today: the only
/// mentions outside its own file are three comments and one registration. The
/// `BrainCommand` harness next door runs `apply_brain_commands` alone and cannot
/// reach it.
///
/// ⇒ A fixture for that is out of proportion to a three-line helper, and a
/// fixture built badly would assert less than the arms below while looking like
/// more. What it would take to make it cheap, so this is actionable rather than
/// refused: a harness that can tick ONE actor through `ActorDecisionSet::Decide`.
/// If someone builds that for another reason, this is the first test to add to it.
///
/// `believed_target` is the only thing that ages a `PerceptionMemory`, and the
/// `None` gate skips it — so before this invariant existed, a body switched to
/// StandStill mid-match froze its belief, and switching back resurrected a
/// hostile that had died or left the room. Deterministic, so not a desync; a
/// cognition-lifecycle defect, which is worse because it looks like the AI
/// remembering something.
#[test]
fn a_requirement_of_none_empties_a_belief_it_stopped_maintaining() {
    use ambition_characters::perception::PerceptionRequirement as Need;

    let mut memory = PerceptionMemory::default();
    // Populate it the way the real road does: a hostile in view, remembered.
    let view = ambition_characters::perception::WorldView {
        self_view: ambition_characters::perception::SelfView {
            pos: ae::Vec2::ZERO,
            faction: ActorFaction::Enemy,
            ..Default::default()
        },
        viewport: ambition_characters::perception::Viewport::around(
            ae::Vec2::ZERO,
            ae::Vec2::splat(300.0),
        ),
        actors: vec![ambition_characters::perception::PerceivedActor {
            id: "boss".into(),
            pos: ae::Vec2::new(100.0, 0.0),
            faction: ActorFaction::Boss,
            hostile_to_self: true,
            alive: true,
            ..Default::default()
        }],
        ..Default::default()
    };
    memory.0.update(&view, 0, 1.0 / 60.0);
    assert!(
        memory.0.last_known_hostile().is_some(),
        "premise: the body believes in a hostile before its brain changes"
    );

    // ── A requirement that still perceives leaves the belief alone ───────────
    assert!(!super::enforce_empty_belief_for_none(
        Need::TargetBelief,
        Some(&mut memory)
    ));
    assert!(
        memory.0.last_known_hostile().is_some(),
        "a body that still perceives must keep pursuing what it remembers"
    );

    // ── `None` empties it ───────────────────────────────────────────────────
    assert!(super::enforce_empty_belief_for_none(
        Need::None,
        Some(&mut memory)
    ));
    assert!(
        memory.0.is_empty(),
        "a brain that stopped perceiving must not keep a stale hostile to \
         resurrect when it starts again"
    );

    // ⚠ AND IT MUST NOT WRITE AGAIN. `PerceptionMemory` arrives as a `Mut<_>`;
    // an unconditional clear would mark the component changed every tick for
    // every `None` body — 129 of them in the hall — for a no-op.
    assert!(
        !super::enforce_empty_belief_for_none(Need::None, Some(&mut memory)),
        "an already-empty belief must not be rewritten"
    );
}

/// ⭐⭐ THE ACCEPTANCE ROOM THE ATTENTION PLAN ASKS FOR — *"a room where `kept`
/// tracks population"* — and the proof that the HALL is not it.
///
/// `bounded-perception-and-attention.md` states the criterion and forbids
/// justifying attention work without it: *"A sparse gallery of 200 would still
/// keep ~14 each and prove nothing. The criterion is not '200 bodies', it is a
/// room where kept tracks population."* GPT 5.6's 2026-09-02 review reached the
/// same conclusion independently and asked for the benchmark before any
/// top-K/group compression is built.
///
/// This is that instrument at the cheapest honest level: `build_world_view` is a
/// pure function over slices, so a dense population needs no `App`, no schedule
/// and no fixture of `tick_actor_brains`'s 145-line signature. It measures the
/// ONE number the criterion is about — how many actors a viewer keeps — across
/// populations, in both a SPARSE arrangement (bodies spread far apart, the
/// hall's shape) and a DENSE one (bodies inside one another's viewports).
///
/// ⛔ IT ASSERTS THE SHAPE, NOT A CONSTANT. `offered` (visible peers)
/// saturating in the sparse arm is what makes hall measurements
/// uninformative; `offered` growing in the dense arm is the regime a budget is
/// for — and since 2026-09-03 the budget EXISTS, so the dense arm also shows it
/// working: `kept` (actors carried exactly) stays at `TACTICAL_ATTENTION`
/// while `offered` climbs, and the difference is counted in the remainder. A
/// test that pinned exact counts would break on any viewport tuning and would
/// say nothing about either.
#[test]
fn offered_saturates_when_bodies_are_spread_grows_when_dense_and_the_budget_caps_kept() {
    use ambition_characters::perception::TACTICAL_ATTENTION;
    let relations = {
        let mut r = FactionRelations::default();
        r.set_mutual_hostile(ActorFaction::Enemy, ActorFaction::Boss, true);
        r
    };
    let world = arena_world();
    let viewer = body(ae::Vec2::new(0.0, 180.0), ActorFaction::Enemy);

    // (offered, kept) for the viewer, given `count` peers laid out `spacing`
    // apart along the floor, centred on the viewer: offered = visible peers,
    // kept = the actors the view carries exactly.
    let attend = |count: usize, spacing: f32| -> (usize, usize) {
        let peers: Vec<_> = (0..count)
            .map(|i| {
                let offset = (i as f32 - count as f32 / 2.0) * spacing;
                peer(
                    &format!("p{i}"),
                    ae::Vec2::new(offset, 180.0),
                    ActorFaction::Boss,
                )
            })
            .collect();
        let view = build_world_view(
            &viewer,
            &peers,
            &[],
            &[],
            &world,
            &[],
            &relations,
            Perception::Sighted {
                viewport_half: DEFAULT_VIEWPORT_HALF,
            },
            0.0,
        );
        (view.actors.len() + view.remainder.actors, view.actors.len())
    };

    // ── SPARSE: the hall's shape. The viewport bounds the offered set, so
    //    population stops mattering long before 200. ───────────────────────────
    let sparse: Vec<(usize, usize)> = [16usize, 64, 130, 200]
        .iter()
        .map(|n| attend(*n, 120.0))
        .collect();
    assert!(
        sparse[3].0 <= sparse[1].0 + 2,
        "a SPARSE room's offered set must saturate -- that is why a hall \
         measurement cannot justify attention work. (offered, kept) at 16/64/130/200 = {sparse:?}"
    );

    // ── DENSE: bodies inside one another's viewports. Offered tracks
    //    population — the room the plan says must exist — and the budget caps
    //    what is carried exactly. ──────────────────────────────────────────────
    let dense: Vec<(usize, usize)> = [16usize, 64, 130, 200]
        .iter()
        .map(|n| attend(*n, 4.0))
        .collect();
    assert!(
        dense[3].0 > dense[0].0 * 4,
        "the DENSE arrangement must make OFFERED track population, or this \
         instrument cannot show a budget flattening it. (offered, kept) at 16/64/130/200 = {dense:?}"
    );
    assert!(
        dense[3].0 > sparse[3].0 * 3,
        "dense must differ from sparse at the same population, or the two arms \
         are measuring the same room: dense {} vs sparse {}",
        dense[3].0,
        sparse[3].0
    );
    assert!(
        dense.iter().all(|(_, kept)| *kept <= TACTICAL_ATTENTION)
            && dense[3].1 == TACTICAL_ATTENTION,
        "the budget flattens KEPT at TACTICAL_ATTENTION while offered climbs: {dense:?}"
    );

    println!(
        "attention acceptance -- (offered, kept) per viewer at 16/64/130/200\n  \
         sparse (120px apart): {sparse:?}\n  dense  (4px apart):   {dense:?}"
    );
}

/// The density knob reaches the bodies it is meant to, and is INERT unset.
///
/// ⭐⭐ THE KNOB EXISTS BECAUSE THE ROOM CANNOT ASK THE QUESTION.
/// `bounded-perception-and-attention.md` measures `kept` saturating at ~14.4
/// across 65 → 130 bodies and says the hall *"CANNOT demonstrate why attention
/// is needed — its geometry already solves it"*. Density is the regime the
/// budget is for, and widening the viewport at fixed population is how an
/// existing room reaches it.
///
/// ⛔ THE INERT ARM IS THE ONE THAT MATTERS. A measurement knob that changed the
/// shipped default would silently re-tune every actor in the game, and the tell
/// would be a behaviour change nobody attributed to a benchmark.
#[test]
fn the_perception_extent_knob_is_inert_unset_and_reaches_every_body_when_set() {
    use ambition_characters::perception::PerceptionExtentOverride;
    use ambition_platformer2d_core::Vec2;

    fn extent_given(published: Option<PerceptionExtentOverride>) -> Vec2 {
        use bevy::ecs::system::RunSystemOnce;
        let mut app = bevy::prelude::App::new();
        if let Some(published) = published {
            app.insert_resource(published);
        }
        let extent = app
            .world_mut()
            .run_system_once(|senses: super::SenseExtent| senses.resolve())
            .expect("the extent reads");
        match super::perception_of(false, extent) {
            Some(Perception::Sighted { viewport_half }) => viewport_half,
            other => panic!("an unseated body in a direct composition is sighted, not {other:?}"),
        }
    }

    // No resource at all — every shipped run.
    assert_eq!(
        extent_given(None),
        DEFAULT_VIEWPORT_HALF,
        "with nothing published the body must get the shipped viewport"
    );
    // Published but empty — the knob installed and not asked for.
    assert_eq!(
        extent_given(Some(PerceptionExtentOverride::NONE)),
        DEFAULT_VIEWPORT_HALF,
        "an override of None is not an override"
    );
    // Asked for.
    let wide = Vec2::new(1920.0, 1280.0);
    assert_eq!(
        extent_given(Some(PerceptionExtentOverride(Some(wide)))),
        wide,
        "the published extent must reach the body, or a density sweep measures \
         the shipped viewport at every point and reports a flat curve"
    );
    assert_ne!(
        wide, DEFAULT_VIEWPORT_HALF,
        "premise: the wide arm differs from the default, so the assertion above \
         cannot pass by both being the same number"
    );
}

/// ⛔⛔ THE CHEAP BELIEF ROAD MUST AGREE WITH THE VIEW IT REPLACES, ALWAYS.
///
/// Seven of the nine brain templates declare `PerceptionRequirement::TargetBelief`
/// and read only `target_pos` / `target_alive`, so increment 2 answers them from
/// `nearest_hostile_peer` instead of building a whole `WorldView`. The saving is
/// real — at the hall's density ~14 `PerceivedActor` constructions to use one,
/// and 113 at the density a melee reaches — and it is worth NOTHING if the two
/// roads can disagree.
///
/// ⛔ THE DIVERGENCE THIS PINS IS NOT HYPOTHETICAL. "In view" and "hostile" are
/// two rules with, between them, a viewport, a self-exclusion, a team
/// precedence, a faction relation and a personal grudge. A cheap road that
/// restated any of them would be a second authority; this test is what says
/// they were EXTRACTED rather than copied.
#[test]
fn a_cheap_belief_agrees_with_the_view_it_replaces() {
    let mut relations = FactionRelations::default();
    relations.set_mutual_hostile(ActorFaction::Enemy, ActorFaction::Boss, true);
    let world = arena_world();
    let perception = Perception::Sighted {
        viewport_half: DEFAULT_VIEWPORT_HALF,
    };

    let viewer = body(ae::Vec2::new(100.0, 180.0), ActorFaction::Enemy);
    let peers = vec![
        // An ally, in view: never the answer.
        peer("friend", ae::Vec2::new(110.0, 180.0), ActorFaction::Enemy),
        // The nearest hostile IN VIEW — 450 away, inside the 480x320 half-extent.
        peer(
            "in_view_foe",
            ae::Vec2::new(550.0, 180.0),
            ActorFaction::Boss,
        ),
        // ⛔⛔ NEARER THAN THAT (340) AND OUTSIDE THE VIEWPORT (dy 340 > 320).
        // The geometry is the whole point of this row: an out-of-view peer that
        // is also the FARTHEST cannot detect a forgotten viewport filter, because
        // `min_by` rejects it anyway. A first version of this test put the
        // out-of-view foe at x=5000 and claimed to catch exactly that — poisoning
        // the filter away left it GREEN. It has to be closer than the right
        // answer for its exclusion to be observable.
        peer(
            "out_of_view_foe",
            ae::Vec2::new(100.0, 520.0),
            ActorFaction::Boss,
        ),
    ];

    let view = build_world_view(
        &viewer,
        &peers,
        &[],
        &[],
        &world,
        &[],
        &relations,
        perception,
        0.0,
    );
    let full = view.nearest_hostile().map(|a| a.pos);
    let cheap = super::nearest_hostile_peer(&viewer, &peers, &relations, perception)
        .nearest_hostile
        .map(|p| p.seen.pos);

    assert_eq!(
        full,
        Some(ae::Vec2::new(550.0, 180.0)),
        "premise: the full road picks the nearest IN-VIEW foe, not the nearer \
         one outside the viewport"
    );
    assert_eq!(
        cheap, full,
        "the cheap belief road and the WorldView must name the SAME hostile; \
         they share `peer_is_visible_to_body` and `peer_is_hostile_to_body` \
         precisely so this cannot drift"
    );

    // ⛔⛔ AND THE CENSUS COUNT MUST AGREE TOO. `[census] perception`'s `kept` IS
    // `world_view.actors.len()` — everything VISIBLE, allies included, not the
    // hostiles. Routing seven of nine templates onto a road that reported only
    // its target would silently drop `kept` toward zero, and the instrument that
    // priced this whole increment would start understating the population it
    // measures. This is the arm that keeps the measurement honest after the
    // optimisation it justified.
    let cheap_kept =
        super::nearest_hostile_peer(&viewer, &peers, &relations, perception).visible_count;
    assert_eq!(
        cheap_kept,
        view.actors.len(),
        "the cheap road's visible count is the census's `kept`; it counts \
         everything in view, not just the foe"
    );
    assert!(
        cheap_kept > 1,
        "premise: the fixture has an ally and two foes in view, so a road that \
         counted only hostiles — or only the target — would differ here"
    );

    // ⭐ AND AGREEING ON "NOBODY" IS HALF THE CONTRACT. Perceiving no foe is a
    // real answer (idle), not a missing one, and a cheap road that returned the
    // nearest PEER rather than the nearest HOSTILE would still pass the arm
    // above while failing here.
    let only_allies = vec![peer(
        "friend",
        ae::Vec2::new(110.0, 180.0),
        ActorFaction::Enemy,
    )];
    let empty_view = build_world_view(
        &viewer,
        &only_allies,
        &[],
        &[],
        &world,
        &[],
        &relations,
        perception,
        0.0,
    );
    assert_eq!(empty_view.nearest_hostile().map(|a| a.pos), None, "premise");
    assert_eq!(
        super::nearest_hostile_peer(&viewer, &only_allies, &relations, perception)
            .nearest_hostile
            .map(|p| p.seen.pos),
        None,
        "an ally is not a target on either road"
    );
}

/// A GRUDGE crosses faction, on the cheap road too.
///
/// ⭐ THE ARM A HAND-WRITTEN HOSTILITY CHECK FAILS. Faction hostility alone
/// would miss a same-faction duel opponent, and `select_actor_targets` and the
/// damage road both honour the grudge — so a belief road that did not would
/// point a brain at nobody while it was being attacked.
#[test]
fn a_cheap_belief_sees_a_same_faction_grudge_the_way_the_view_does() {
    let relations = FactionRelations::default();
    let world = arena_world();
    let perception = Perception::Sighted {
        viewport_half: DEFAULT_VIEWPORT_HALF,
    };

    let rival = bevy::prelude::Entity::from_raw_u32(77).expect("a valid test entity");
    let mut viewer = body(ae::Vec2::new(100.0, 180.0), ActorFaction::Enemy);
    viewer.grudge = Some(ambition_combat::components::Grudge::Body(rival));

    // Same faction as the viewer, and no faction hostility is configured.
    let mut foe = peer(
        "duel_rival",
        ae::Vec2::new(160.0, 180.0),
        ActorFaction::Enemy,
    );
    foe.entity = rival;
    let peers = vec![foe];

    let view = build_world_view(
        &viewer,
        &peers,
        &[],
        &[],
        &world,
        &[],
        &relations,
        perception,
        0.0,
    );
    assert_eq!(
        view.nearest_hostile().map(|a| a.pos),
        Some(ae::Vec2::new(160.0, 180.0)),
        "premise: the full road honours the grudge across faction"
    );
    assert_eq!(
        super::nearest_hostile_peer(&viewer, &peers, &relations, perception)
            .nearest_hostile
            .map(|p| p.seen.pos),
        Some(ae::Vec2::new(160.0, 180.0)),
        "and so must the cheap one — this is the rule a restated check loses"
    );
}

/// ⛔⛔ PURSUIT MUST SURVIVE THE CHEAP ROAD — the defect the routing invites.
///
/// `perceive_for_decision` composes two steps for a `TargetBelief` body: fold
/// memory from borrowed peers, then `belief_from_nearest`. A `TacticalWorld`
/// body composes `build_world_view` + `believed_target`, which folds the
/// attended view. This asserts the two native roads agree below the attention
/// cap, including the arm that matters, where the foe has LEFT the viewport and
/// only memory can answer.
///
/// ⚠ A body that can still SEE its foe agrees on both roads no matter how badly
/// the fold is wired, because `nearest_hostile` answers before memory is
/// consulted. Only the lost-sight arm can catch a dropped fold.
#[test]
fn a_target_belief_body_still_pursues_a_foe_it_has_lost_sight_of() {
    let mut relations = FactionRelations::default();
    relations.set_mutual_hostile(ActorFaction::Enemy, ActorFaction::Boss, true);
    let world = arena_world();
    let perception = Perception::Sighted {
        viewport_half: DEFAULT_VIEWPORT_HALF,
    };
    let dt = 1.0 / 60.0;

    let viewer = body(ae::Vec2::new(100.0, 180.0), ActorFaction::Enemy);
    let in_view = vec![peer("foe", ae::Vec2::new(300.0, 180.0), ActorFaction::Boss)];
    // Far outside the 480x320 half-extent: the same foe, no longer perceivable.
    let gone = vec![peer(
        "foe",
        ae::Vec2::new(4000.0, 180.0),
        ActorFaction::Boss,
    )];

    // The two native roads: the tactical view and the cheap target belief.
    let decide = |need, peers: &[PerceptionPeer], memory: &mut PerceptionMemory| {
        super::perceive_for_decision(
            need,
            &viewer,
            &PeerCandidates::all(peers),
            &[],
            &world,
            &[],
            &relations,
            perception,
            0.0,
            0,
            dt,
            Some(memory),
        )
        .1
    };
    use ambition_characters::perception::PerceptionRequirement as Need;
    let full_belief = |peers: &[PerceptionPeer], memory: &mut PerceptionMemory| {
        decide(Need::TacticalWorld, peers, memory)
    };
    let cheap_belief = |peers: &[PerceptionPeer], memory: &mut PerceptionMemory| {
        decide(Need::TargetBelief, peers, memory)
    };

    let mut full_mem = PerceptionMemory::default();
    let mut cheap_mem = PerceptionMemory::default();

    // Seen: both roads name the foe where it stands.
    let seen_full = full_belief(&in_view, &mut full_mem);
    let seen_cheap = cheap_belief(&in_view, &mut cheap_mem);
    assert_eq!(
        seen_full,
        Some(Some(ae::Vec2::new(300.0, 180.0))),
        "premise: a visible foe is believed where it is"
    );
    assert_eq!(seen_cheap, seen_full, "in view, the roads must agree");

    // ⭐ LOST: only the remembered position can answer, and it must still be the
    // place the foe was last SEEN — not its current, unperceived position.
    let lost_full = full_belief(&gone, &mut full_mem);
    let lost_cheap = cheap_belief(&gone, &mut cheap_mem);
    assert_eq!(
        lost_full,
        Some(Some(ae::Vec2::new(300.0, 180.0))),
        "premise: the old road pursues the last known position (invariant I6)"
    );
    assert_eq!(
        lost_cheap, lost_full,
        "the cheap road must pursue too — a dropped fold shows up HERE and \
         nowhere else, because a body that can see its foe never consults memory"
    );
}

/// OBS1: the tactical attention cap bounds the direct evidence a body
/// admits, not only the rich view it builds.
///
/// A sighted body with empty memory sees 17 live foes. It refreshes memory
/// for exactly the 16 attention admits, and its next crew call names exactly
/// those 16 — on both native roads: a `TargetBelief` body builds no view but
/// admits the same evidence a `TacticalWorld` body's view attends to. Below the cap every visible foe is admitted. A foe
/// outside the viewport is never admitted. (A peer in another live room is
/// not offered at all: `a_viewer_perceives_only_the_bodies_of_its_own_live_room`.)
///
/// A legitimate prior memory of the foe that attention now leaves out is
/// retained: it decays under the usual policy and stays a pursuit candidate,
/// but it is not refreshed as if seen and not called out as a fresh sighting.
#[test]
fn the_tactical_attention_cap_bounds_the_evidence_a_body_admits() {
    use ambition_characters::perception::{PerceptionRequirement as Need, TACTICAL_ATTENTION};
    use std::collections::BTreeSet;
    let mut relations = FactionRelations::default();
    relations.set_mutual_hostile(ActorFaction::Enemy, ActorFaction::Boss, true);
    let world = arena_world();
    let perception = Perception::Sighted { viewport_half: DEFAULT_VIEWPORT_HALF };
    let dt = 1.0 / 60.0;
    let viewer = body(ae::Vec2::new(100.0, 180.0), ActorFaction::Enemy);
    let foes = |n: usize| -> Vec<PerceptionPeer> {
        let mut peers: Vec<PerceptionPeer> = (0..n)
            .map(|i| {
                peer(
                    &format!("foe{i:02}"),
                    ae::Vec2::new(130.0 + 10.0 * i as f32, 180.0),
                    ActorFaction::Boss,
                )
            })
            .collect();
        peers.push(peer("beyond", ae::Vec2::new(4000.0, 180.0), ActorFaction::Boss));
        peers
    };
    for need in [Need::TacticalWorld, Need::TargetBelief] {
    let decide = |peers: &[PerceptionPeer], memory: &mut PerceptionMemory, step: u64| {
        super::perceive_for_decision(
            need,
            &viewer,
            &PeerCandidates::all(peers),
            &[],
            &world,
            &[],
            &relations,
            perception,
            step as f32 * dt,
            step,
            dt,
            Some(memory),
        )
    };
    let remembered = |memory: &PerceptionMemory| -> BTreeSet<String> {
        memory.0.entries().map(|(id, _)| id.to_string()).collect()
    };
    // The calls made on the step after `seen_at`.
    let called = |memory: &PerceptionMemory, seen_at: u64| -> BTreeSet<String> {
        let mut calls = Vec::new();
        crew_calls(
            bevy::prelude::Entity::PLACEHOLDER,
            None,
            viewer.seen.pos,
            Some(ActorFaction::Enemy),
            perception,
            &memory.0,
            Some(seen_at),
            &mut calls,
        );
        calls.into_iter().map(|call| call.foe).collect()
    };
    let expected = |n: usize| -> BTreeSet<String> { (0..n).map(|i| format!("foe{i:02}")).collect() };

    // Above the cap: 17 visible foes, 16 admitted.
    let crowd = foes(TACTICAL_ATTENTION + 1);
    let mut memory = PerceptionMemory::default();
    let (view, believed) = decide(&crowd, &mut memory, 1);
    let attended = expected(TACTICAL_ATTENTION);
    if need == Need::TacticalWorld {
        assert_eq!(view.actors.len(), TACTICAL_ATTENTION, "premise: the rich view is capped");
        assert_eq!(view.remainder.actors, 1, "premise: the farthest foe is counted, not kept");
        let viewed: BTreeSet<String> = view.actors.iter().map(|a| a.id.clone()).collect();
        assert_eq!(viewed, attended);
    } else {
        assert!(view.actors.is_empty(), "premise: the cheap road builds no view");
    }
    assert_eq!(believed, Some(Some(crowd[0].seen.pos)), "{need:?}: the belief is the nearest foe");
    assert_eq!(
        remembered(&memory),
        attended,
        "{need:?}: memory refreshed a foe the attention budget left out"
    );
    assert_eq!(called(&memory, 1), attended, "{need:?}: the crew call named an unattended foe");

    // Below the cap: every visible foe is admitted, the far one is not.
    let few = foes(5);
    let mut memory = PerceptionMemory::default();
    decide(&few, &mut memory, 1);
    assert_eq!(remembered(&memory), expected(5), "below the cap a visible foe was not admitted");
    assert_eq!(called(&memory, 1), expected(5));

    // Prior memory outside today's attention: retained and decaying.
    let last = format!("foe{TACTICAL_ATTENTION:02}");
    let alone: Vec<PerceptionPeer> = crowd.iter().filter(|p| p.seen.id == last).cloned().collect();
    let mut memory = PerceptionMemory::default();
    decide(&alone, &mut memory, 1);
    assert_eq!(memory.0.get(&last).map(|m| m.confidence), Some(1.0), "premise: it was seen");
    decide(&crowd, &mut memory, 2);
    let kept = memory.0.get(&last).expect("the cap erased an old memory as if forgotten");
    assert!(kept.confidence < 1.0, "the cap refreshed an unattended foe as if seen");
    assert_eq!(kept.last_seen, dt, "the unattended foe was stamped as seen now");
    assert!(
        !called(&memory, 2).contains(&last),
        "an unattended foe was called out as a fresh sighting"
    );
    }
}

/// Memory is bounded in rows as well as in time. A body that meets a fresh
/// squad of 16 foes every second outruns the three-second decay; it keeps
/// `RETAINED_AT_MOST` rows, and the ones it drops are its least confident.
/// A remembered foe outranks a remembered friend however faded, so the
/// pursuit target is never evicted for an ally.
#[test]
fn a_body_keeps_at_most_its_retention_budget_of_memories() {
    use ambition_characters::perception::{PerceptionRequirement as Need, TACTICAL_ATTENTION, WorldMemory};
    let mut relations = FactionRelations::default();
    relations.set_mutual_hostile(ActorFaction::Enemy, ActorFaction::Boss, true);
    let world = arena_world();
    let perception = Perception::Sighted { viewport_half: DEFAULT_VIEWPORT_HALF };
    let dt = 1.0 / 60.0;
    let viewer = body(ae::Vec2::new(100.0, 180.0), ActorFaction::Enemy);
    let squad = |wave: usize, faction: ActorFaction| -> Vec<PerceptionPeer> {
        (0..TACTICAL_ATTENTION)
            .map(|i| {
                peer(
                    &format!("w{wave}_{i:02}"),
                    ae::Vec2::new(130.0 + 10.0 * i as f32, 180.0),
                    faction,
                )
            })
            .collect()
    };
    let mut memory = PerceptionMemory::default();
    let mut step = 0_u64;
    let mut seen_for = |peers: &[PerceptionPeer], memory: &mut PerceptionMemory, ticks: u64| {
        for _ in 0..ticks {
            step += 1;
            super::perceive_for_decision(
                Need::TargetBelief,
                &viewer,
                &PeerCandidates::all(peers),
                &[],
                &world,
                &[],
                &relations,
                perception,
                step as f32 * dt,
                step,
                dt,
                Some(memory),
            );
        }
    };
    // Wave 0 is friends; waves 1..=3 are foes, one second apart.
    seen_for(&squad(0, ActorFaction::Enemy), &mut memory, 60);
    for wave in 1..=3 {
        seen_for(&squad(wave, ActorFaction::Boss), &mut memory, 60);
    }
    let rows: Vec<String> = memory.0.entries().map(|(id, _)| id.to_string()).collect();
    assert_eq!(rows.len(), WorldMemory::RETAINED_AT_MOST, "{rows:?}");
    assert!(
        rows.iter().all(|id| !id.starts_with("w0_")),
        "a fading friend displaced a remembered foe: {rows:?}"
    );
    assert!(
        rows.iter().all(|id| !id.starts_with("w1_")),
        "the oldest foes outlived fresher ones: {rows:?}"
    );
    assert!(memory.0.last_known_hostile().is_some());
}

/// THE ATTENTION BUDGET BINDS: a crowd of forty visible peers yields exactly
/// `TACTICAL_ATTENTION` actors, hostiles before friends and nearer before
/// farther, and the remainder counts what was left out — with the nearest
/// hostile the capped view names being the one the uncapped scan names.
///
/// Poison: drop the hostile-first key and a near friend displaces the
/// farthest kept foe (the hostile count below moves); drop the id tiebreak
/// and the shuffled arm differs.
#[test]
fn a_crowd_is_attended_to_hostiles_first_and_the_rest_is_counted() {
    use ambition_characters::perception::TACTICAL_ATTENTION;
    let mut relations = FactionRelations::default();
    relations.set_mutual_hostile(ActorFaction::Enemy, ActorFaction::Boss, true);
    let world = arena_world();
    let perception = Perception::Sighted {
        viewport_half: DEFAULT_VIEWPORT_HALF,
    };
    let viewer = body(ae::Vec2::new(0.0, 0.0), ActorFaction::Enemy);
    // 20 foes at 10, 20, ... 200 px and 20 friends at 5, 15, ... 195 px —
    // every friend NEARER than the foe after it, so distance alone would keep
    // ten of each and hostile-first keeps sixteen foes.
    let mut peers: Vec<PerceptionPeer> = (1..=20)
        .map(|i| {
            peer(
                &format!("foe_{i:02}"),
                ae::Vec2::new(10.0 * i as f32, 0.0),
                ActorFaction::Boss,
            )
        })
        .chain((1..=20).map(|i| {
            peer(
                &format!("pal_{i:02}"),
                ae::Vec2::new(10.0 * i as f32 - 5.0, 0.0),
                ActorFaction::Enemy,
            )
        }))
        .collect();
    let view = build_world_view(&viewer, &peers, &[], &[], &world, &[], &relations, perception, 0.0);
    assert_eq!(view.actors.len(), TACTICAL_ATTENTION);
    assert!(
        view.actors.iter().all(|a| a.hostile_to_self),
        "sixteen foes outrank every nearer friend: {:?}",
        view.actors.iter().map(|a| a.id.as_str()).collect::<Vec<_>>()
    );
    assert_eq!(
        view.nearest_hostile().map(|a| a.pos),
        Some(ae::Vec2::new(10.0, 0.0)),
        "the capped view names the same nearest foe the uncapped scan would"
    );
    assert_eq!(view.remainder.actors, 40 - TACTICAL_ATTENTION);
    assert_eq!(view.remainder.hostiles, 20 - TACTICAL_ATTENTION);
    assert_eq!(
        view.remainder.nearest_unattended_hostile_dist_sq,
        Some(170.0 * 170.0),
        "foe_17 is the nearest foe that did not make the cut"
    );

    // Input order does not change who is kept, or in what order.
    let kept: Vec<String> = view.actors.iter().map(|a| a.id.clone()).collect();
    peers.reverse();
    peers.swap(3, 29);
    let shuffled = build_world_view(&viewer, &peers, &[], &[], &world, &[], &relations, perception, 0.0);
    assert_eq!(
        shuffled.actors.iter().map(|a| a.id.clone()).collect::<Vec<_>>(),
        kept,
        "attention is a deterministic function of the peers, not of their order"
    );
    assert_eq!(shuffled.remainder, view.remainder);
}

/// Below the cap nothing changes: every visible peer is carried, in the
/// peers' own order, and the remainder is zero — which is every shipped room
/// today (`kept` saturates at ~14).
#[test]
fn below_the_attention_cap_the_view_is_what_it_always_was() {
    let mut relations = FactionRelations::default();
    relations.set_mutual_hostile(ActorFaction::Enemy, ActorFaction::Boss, true);
    let world = arena_world();
    let perception = Perception::Sighted {
        viewport_half: DEFAULT_VIEWPORT_HALF,
    };
    let viewer = body(ae::Vec2::new(0.0, 0.0), ActorFaction::Enemy);
    let peers: Vec<PerceptionPeer> = [
        ("far_foe", 200.0, ActorFaction::Boss),
        ("near_pal", 20.0, ActorFaction::Enemy),
        ("near_foe", 40.0, ActorFaction::Boss),
    ]
    .into_iter()
    .map(|(id, x, faction)| peer(id, ae::Vec2::new(x, 0.0), faction))
    .collect();
    let view = build_world_view(&viewer, &peers, &[], &[], &world, &[], &relations, perception, 0.0);
    assert_eq!(
        view.actors.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(),
        vec!["far_foe", "near_pal", "near_foe"],
        "uncapped: the peers' own order, friends included"
    );
    assert_eq!(view.remainder, Default::default());
}

/// ⛔⛤ **A SESSION THAT CANNOT SAY WHAT ITS ACTORS SEE MUST NOT GIVE THEM THE
/// BEST SENSES IN THE GAME — REVIEW, 2026-09-13.**
///
/// A SHELL-ROUTED session with no `SessionMechanics` has lost the generation
/// that describes the viewport, and a range derived from the App instead is the
/// fail-open `perception_extent_for` exists to close. The review found the
/// refusal read as `Omniscient`, so an actor whose session was between
/// generations could see the whole level. Now [`perception_of`] answers `None`
/// and the brain tick skips the body.
///
/// ⭐ The CONTROL is the load-bearing arm: a fixture with no session gate is the
/// direct-entry composition, which is entitled to the App's value. Without it,
/// "refuses" is satisfied by a version that refuses everything and deletes
/// bounded perception from every test in this file. The seat arm says a seated
/// fighter decides in every state, as it always did.
#[test]
fn a_session_that_cannot_decide_senses_takes_the_body_out_of_the_decision() {
    use ambition_platformer2d_shared_tangle::lifecycle::SessionGatedSimulation;
    use bevy::ecs::system::RunSystemOnce;

    fn senses(shell_routed: bool, seated: bool) -> Option<Perception> {
        let mut app = bevy::prelude::App::new();
        if shell_routed {
            // ⛔ THE COMPOSITION-MODE DISCRIMINATOR, and it is the whole subject.
            app.insert_resource(SessionGatedSimulation);
        }
        let extent = app
            .world_mut()
            .run_system_once(|senses: super::SenseExtent| senses.resolve())
            .expect("the extent reads");
        super::perception_of(seated, extent)
    }

    // ⭐ THE CONTROL FIRST.
    let decided = senses(false, false);
    assert!(
        matches!(decided, Some(Perception::Sighted { .. })),
        "a composition that owes no generation was refused its senses, which \
         would delete bounded perception from every fixture in this file: \
         {decided:?}"
    );

    // ⛔ THE SUBJECT: shell-routed, no `SessionMechanics`.
    let undecided = senses(true, false);
    assert_eq!(
        undecided, None,
        "a shell session with no generation gave an actor senses ({undecided:?}); \
         it must be out of the decision instead"
    );

    // The seat does not depend on the extent.
    for shell_routed in [false, true] {
        assert_eq!(
            senses(shell_routed, true),
            Some(Perception::Omniscient),
            "a seated match fighter must keep omniscient senses (shell-routed: \
             {shell_routed})"
        );
    }
}

/// OW1 cut 4: a crew call is heard only in the caller's live room.
///
/// The caller and the listener stand at one local position, allies, and the
/// caller saw a foe. The control puts both in #0 and the listener hears it.
/// The subject puts the listener in #1, and it hears nothing.
#[test]
fn a_crew_call_is_not_heard_in_another_live_room() {
    use ambition_characters::perception::{SeenActor, WorldMemory};
    use ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance;
    let first = LiveRoomInstance::ACTIVATION;
    let heard_in = |listener_room: LiveRoomInstance| {
        let mut world = bevy::prelude::World::new();
        let (caller, listener) = (world.spawn_empty().id(), world.spawn_empty().id());
        let pos = ae::Vec2::new(100.0, 100.0);
        let mut seen = WorldMemory::default();
        seen.update_from_seen(
            0.0,
            1,
            1.0 / 60.0,
            std::iter::once(SeenActor {
                id: "foe",
                pos,
                vel: ae::Vec2::ZERO,
                faction: ActorFaction::Player,
                hostile_to_self: true,
                alive: true,
            }),
        );
        let mut calls = Vec::new();
        crew_calls(
            caller,
            Some(first),
            pos,
            Some(ActorFaction::Enemy),
            Perception::Sighted { viewport_half: DEFAULT_VIEWPORT_HALF },
            &seen,
            Some(1),
            &mut calls,
        );
        let mut heard = WorldMemory::default();
        hear_crew(&calls, listener, Some("listener"), Some(listener_room), pos, Some(ActorFaction::Enemy), &mut heard);
        heard.get("foe").is_some()
    };
    assert!(heard_in(first), "control: an ally in the caller's room hears the call");
    assert!(!heard_in(first.next()), "an ally in another live room heard the call");
}

/// OBS2: an observed death disconfirms pursuit; a death nobody observed does
/// not. Driven through both native roads (`perceive_for_decision`).
///
/// A foe seen alive and then seen dead is no target. A foe seen alive that
/// leaves view and dies there is still pursued at its last known position:
/// the body has no evidence of the death. A nearer corpse does not hide a
/// farther living foe, and the attended corpse still reaches memory.
#[test]
fn an_observed_death_disconfirms_pursuit_and_an_unobserved_one_does_not() {
    use ambition_characters::perception::PerceptionRequirement as Need;
    let mut relations = FactionRelations::default();
    relations.set_mutual_hostile(ActorFaction::Enemy, ActorFaction::Boss, true);
    let world = arena_world();
    let perception = Perception::Sighted { viewport_half: DEFAULT_VIEWPORT_HALF };
    let dt = 1.0 / 60.0;
    let viewer = body(ae::Vec2::new(100.0, 180.0), ActorFaction::Enemy);
    let at = |id: &str, x: f32, alive: bool| {
        let mut row = peer(id, ae::Vec2::new(x, 180.0), ActorFaction::Boss);
        row.seen.alive = alive;
        row
    };
    let decide = |need, peers: &[PerceptionPeer], memory: &mut PerceptionMemory, step: u64| {
        super::perceive_for_decision(
            need,
            &viewer,
            &PeerCandidates::all(peers),
            &[],
            &world,
            &[],
            &relations,
            perception,
            step as f32 * dt,
            step,
            dt,
            Some(memory),
        )
        .1
    };
    let there = Some(Some(ae::Vec2::new(300.0, 180.0)));
    for need in [Need::TargetBelief, Need::TacticalWorld] {
        let mut memory = PerceptionMemory::default();
        assert_eq!(decide(need, &[at("foe", 300.0, true)], &mut memory, 1), there, "{need:?}: premise");
        assert_eq!(
            decide(need, &[at("foe", 300.0, false)], &mut memory, 2),
            Some(None),
            "{need:?}: a foe seen dead is still pursued"
        );

        let mut memory = PerceptionMemory::default();
        decide(need, &[at("foe", 300.0, true)], &mut memory, 1);
        assert_eq!(
            decide(need, &[at("foe", 4000.0, false)], &mut memory, 2),
            there,
            "{need:?}: an offscreen death was revealed to the body"
        );

        let mut memory = PerceptionMemory::default();
        assert_eq!(
            decide(need, &[at("corpse", 150.0, false), at("living", 400.0, true)], &mut memory, 1),
            Some(Some(ae::Vec2::new(400.0, 180.0))),
            "{need:?}: a nearer corpse was acquired over a living foe"
        );
        assert!(
            memory.0.get("corpse").is_some_and(|row| !row.alive),
            "{need:?}: the attended death did not reach memory"
        );
    }
}

/// OBS2: old memory cannot mint a fresh firsthand crew report.
///
/// A sharing caller sees a foe at step 5. A participant then drives it, so it
/// stops folding and its sight keeps confidence 1. Moved within the same room
/// at step 7, it calls nothing: only a sight from the preceding step is a
/// report. Controls: the same caller reports on step 6; an autonomous caller
/// that lost sight reports nothing; one that still sees reports; a row it only
/// heard is never retold.
#[test]
fn stale_memory_cannot_mint_a_fresh_crew_report() {
    use ambition_characters::perception::{SeenActor, WorldMemory};
    let dt = 1.0 / 60.0;
    let perception = Perception::Sighted { viewport_half: DEFAULT_VIEWPORT_HALF };
    let here = ae::Vec2::new(100.0, 100.0);
    let moved = ae::Vec2::new(400.0, 100.0);
    let foe = SeenActor {
        id: "foe",
        pos: ae::Vec2::new(200.0, 100.0),
        vel: ae::Vec2::ZERO,
        faction: ActorFaction::Player,
        hostile_to_self: true,
        alive: true,
    };
    let mut world = bevy::prelude::World::new();
    let (caller, listener) = (world.spawn_empty().id(), world.spawn_empty().id());
    let calls_at = |memory: &WorldMemory, pos: ae::Vec2, now: u64| {
        let mut calls = Vec::new();
        crew_calls(caller, None, pos, Some(ActorFaction::Enemy), perception, memory, now.checked_sub(1), &mut calls);
        calls
    };
    let mut memory = WorldMemory::default();
    memory.update_from_seen(5.0 * dt, 5, dt, std::iter::once(foe));

    assert_eq!(calls_at(&memory, here, 6).len(), 1, "control: a fresh sight is reported");
    assert_eq!(memory.get("foe").map(|row| row.confidence), Some(1.0), "premise: frozen at full confidence");
    assert!(calls_at(&memory, moved, 7).is_empty(), "a frozen sight was reported as fresh");

    let mut lost = memory.clone();
    lost.update_from_seen(6.0 * dt, 6, dt, std::iter::empty());
    assert!(calls_at(&lost, here, 7).is_empty(), "control: a lost sight is not reported");
    let mut still = memory.clone();
    still.update_from_seen(6.0 * dt, 6, dt, std::iter::once(foe));
    assert_eq!(calls_at(&still, here, 7).len(), 1, "control: a continued sight is reported");

    let mut heard = WorldMemory::default();
    hear_crew(&calls_at(&memory, here, 6), listener, Some("listener"), None, here, Some(ActorFaction::Enemy), &mut heard);
    assert!(heard.get("foe").is_some(), "premise: the listener heard the call");
    assert!(calls_at(&heard, here, 6).is_empty(), "hearsay was retold as firsthand");
}

/// OBS2: a crew report cannot make its subject target itself, and delivery
/// order does not change belief.
///
/// A caller holds a grudge against its crew mate `mate`, so it reports `mate`
/// as its foe, beside an ordinary foe. A third ally adopts both reports: that
/// is the crew's assistance policy. `mate` itself hears the ordinary foe and
/// refuses the report about itself. Two callers' reports delivered in either
/// order give the same memory.
#[test]
fn a_crew_report_never_makes_its_subject_target_itself() {
    use ambition_characters::perception::{SeenActor, WorldMemory};
    let dt = 1.0 / 60.0;
    let perception = Perception::Sighted { viewport_half: DEFAULT_VIEWPORT_HALF };
    let here = ae::Vec2::new(100.0, 100.0);
    let mut world = bevy::prelude::World::new();
    let [first_caller, second_caller, third, mate] = [(); 4].map(|_| world.spawn_empty().id());
    let sight = |id, x: f32| SeenActor {
        id,
        pos: ae::Vec2::new(x, 100.0),
        vel: ae::Vec2::ZERO,
        faction: ActorFaction::Enemy,
        hostile_to_self: true,
        alive: true,
    };
    let calls_of = |caller, seen: &[SeenActor<'static>]| {
        let mut memory = WorldMemory::default();
        memory.update_from_seen(dt, 1, dt, seen.iter().copied());
        let mut calls = Vec::new();
        crew_calls(caller, None, here, Some(ActorFaction::Enemy), perception, &memory, Some(1), &mut calls);
        calls
    };
    let first = calls_of(first_caller, &[sight("mate", 150.0), sight("foe", 300.0)]);
    let second = calls_of(second_caller, &[sight("foe", 300.0), sight("zeta", 250.0)]);
    let hear = |listener, listener_id, calls: &[CrewCall]| {
        let mut memory = WorldMemory::default();
        hear_crew(calls, listener, Some(listener_id), None, here, Some(ActorFaction::Enemy), &mut memory);
        memory
    };

    let ally = hear(third, "third", &first);
    assert!(
        ally.get("mate").is_some_and(|row| row.hostile_to_self),
        "the third ally lost the crew's assistance"
    );
    assert!(ally.get("foe").is_some_and(|row| row.hostile_to_self));
    let subject = hear(mate, "mate", &first);
    assert!(subject.get("mate").is_none(), "a report made its subject its own foe");
    assert!(subject.get("foe").is_some(), "control: the subject still hears the other foe");

    let forward: Vec<CrewCall> = first.iter().chain(&second).cloned().collect();
    let backward: Vec<CrewCall> = second.iter().chain(&first).rev().cloned().collect();
    let entries = |memory: &WorldMemory| format!("{:?}", memory.entries().collect::<Vec<_>>());
    let (a, b) = (hear(third, "third", &forward), hear(third, "third", &backward));
    assert_eq!(entries(&a), entries(&b), "delivery order changed the belief");
    assert_eq!(
        a.last_known_hostile().map(|row| row.pos),
        b.last_known_hostile().map(|row| row.pos)
    );
}

/// Tactical memory is room-local (GPT review of OW1 cut 5).
///
/// A body remembers hostile `x` at P in live room #0. It is retagged to live
/// room #1, where it sees no hostile. The subject: its belief is "nobody",
/// because P is a place in #0 and no foe was seen there in #1. The control:
/// the same body that stays in #0 and sees nobody pursues P. The duplicate:
/// #1 holds its own `x`; seen at Q and then lost, the belief is Q, and P does
/// not come back.
#[test]
fn a_memory_from_another_live_room_is_not_a_pursuit_target() {
    use ambition_characters::perception::SeenActor;
    let p = ae::Vec2::new(100.0, 0.0);
    let q = ae::Vec2::new(-80.0, 0.0);
    let dt = 1.0 / 60.0;
    let sighted = Perception::Sighted {
        viewport_half: ae::Vec2::splat(300.0),
    };
    let x_at = |pos| SeenActor {
        id: "x",
        pos,
        vel: ae::Vec2::ZERO,
        faction: ActorFaction::Enemy,
        hostile_to_self: true,
        alive: true,
    };
    let nobody = || std::iter::empty::<SeenActor<'static>>();
    let remembered_in_first = || {
        let mut memory = PerceptionMemory::default();
        memory.0.enter_room(Some(0));
        memory.0.update_from_seen(0.0, 0, dt, std::iter::once(x_at(p)));
        memory
    };

    // Control: the body stays in #0 and pursues where it last saw `x`.
    let mut stays = remembered_in_first();
    assert!(!stays.0.enter_room(Some(0)), "staying in a room forgot its memory");
    stays.0.update_from_seen(dt, 0, dt, nobody());
    assert_eq!(
        belief_from_nearest(sighted, None, Some(&mut stays)),
        Some(Some(p)),
        "control: a body that stayed in its room lost a foe it only stopped seeing"
    );

    // Subject: retagged to #1, it sees nobody, and P is not a target.
    let mut moved = remembered_in_first();
    assert!(moved.0.enter_room(Some(1)), "the retag forgot nothing");
    moved.0.update_from_seen(dt, 0, dt, nobody());
    assert_eq!(
        belief_from_nearest(sighted, None, Some(&mut moved)),
        Some(None),
        "a position remembered in live room #0 became a pursuit target in #1"
    );

    // Duplicate: #1's own `x` is seen at Q and lost. The belief is Q.
    moved.0.update_from_seen(2.0 * dt, 0, dt, std::iter::once(x_at(q)));
    moved.0.update_from_seen(3.0 * dt, 0, dt, nobody());
    assert_eq!(
        belief_from_nearest(sighted, None, Some(&mut moved)).flatten().map(|pos| pos.x),
        Some(q.x),
        "the `x` in live room #1 was confused with the `x` remembered in #0"
    );
    assert_eq!(moved.0.room(), Some(1));
}

/// THE VIEW MARKS EXACTLY THE GATES OPEN FOR THIS BODY (GATE-PER-ACTOR, Q54).
///
/// The builder gets the body's open gates from `RoomCollision::gates_open_for`,
/// the rule the integrator reads too. A solid it names is open for the body;
/// every other solid is not. The control is an empty open set.
#[test]
fn the_view_marks_only_the_gates_open_for_this_body() {
    let relations = FactionRelations::default();
    let world = arena_world();
    let viewer = body(ae::Vec2::new(100.0, 180.0), ActorFaction::Enemy);
    let perception = Perception::Sighted {
        viewport_half: DEFAULT_VIEWPORT_HALF,
    };
    let open_of = |open: &[&str]| {
        let view = build_world_view(&viewer, &[], &[], &[], &world, open, &relations, perception, 0.0);
        let mut open: Vec<bool> = view.terrain.iter().map(|solid| solid.open_for_self).collect();
        open.sort();
        open
    };
    assert_eq!(open_of(&[]), vec![false, false], "control: no gate is open");
    assert_eq!(open_of(&["wall"]), vec![false, true], "the named gate, and only it, is open");
}

/// Ground braking uses speed along the side axis, even when gravity turns.
#[test]
fn ground_stop_distance_is_along_the_bodys_side_axis() {
    let model = ae::MotionModel::default();
    let screen_down = ground_stop_distance(&model, ae::Vec2::new(500.0, 0.0), ae::Vec2::new(0.0, 1.0));
    assert!(screen_down > 0.0, "the control: a run of 500 px/s needs ground to stop");
    for down in [ae::Vec2::new(1.0, 0.0), ae::Vec2::new(-1.0, 0.0), ae::Vec2::new(0.0, -1.0)] {
        let frame = ae::AccelerationFrame::new(down);
        assert_eq!(
            ground_stop_distance(&model, frame.side * 500.0, down),
            screen_down,
            "a run of 500 px/s along the side axis of gravity {down:?}"
        );
        assert_eq!(
            ground_stop_distance(&model, frame.down * 500.0, down),
            0.0,
            "a speed along gravity {down:?} itself was read as a run"
        );
    }
}

/// The death line a view publishes is the kernel's out-of-bounds gate as a box:
/// the room plus the margins the world authored, open along an edge the world
/// never closed. Smash's numbers, and then a platformer corridor.
#[test]
fn the_death_envelope_is_the_room_plus_its_authored_margins() {
    let size = ae::Vec2::new(640.0, 480.0);
    let down = ae::Vec2::new(0.0, 1.0);
    let smash = ae::World::new("smash", size, ae::Vec2::ZERO, Vec::new())
        .with_fall_out_margin(240.0)
        .with_side_out_margin(400.0)
        .with_rise_out_margin(240.0);
    let line = death_envelope(&smash, down);
    assert_eq!(line.min, ae::Vec2::new(-400.0, -240.0));
    assert_eq!(line.max, ae::Vec2::new(1040.0, 720.0));

    let corridor =
        ae::World::new("corridor", size, ae::Vec2::ZERO, Vec::new()).with_fall_out_margin(240.0);
    let line = death_envelope(&corridor, down);
    assert_eq!(
        line.max.y, 720.0,
        "the pit floor is the one edge every world has"
    );
    assert_eq!(
        line.min.x,
        f32::NEG_INFINITY,
        "a side the world never closed is open"
    );
    assert_eq!(line.max.x, f32::INFINITY);
    assert_eq!(
        line.min.y,
        f32::NEG_INFINITY,
        "no rise margin: a body can rise forever"
    );
}

/// A body struck by a foe it never saw remembers that foe as hostile, where it
/// stood: its brain then turns and pursues. A strike from nobody (a hazard, the
/// blast zone) or from itself names no foe.
#[test]
fn a_resolved_hit_makes_an_unseen_striker_a_remembered_foe() {
    use ambition_characters::actor::{BodyHealth, Health};
    use ambition_combat::hitbox::ResolvedBodyHit;
    use bevy::prelude::*;

    let mut app = App::new();
    app.add_message::<ResolvedBodyHit>();
    app.add_systems(Update, remember_who_struck_it);
    app.world_mut().spawn((
        ambition_platformer2d_shared_tangle::lifecycle::SessionRoot(
            ambition_platformer2d_shared_tangle::lifecycle::SessionScopeId(1),
        ),
        ambition_time::GameplayElapsed(2.0),
    ));
    let body = |id: &str, x: f32, faction: ActorFaction| {
        (
            ambition_combat::components::FeatureId::new(id),
            ambition_platformer2d_core::BodyKinematics {
                material: Default::default(),
                pos: ae::Vec2::new(x, 20.0),
                vel: ae::Vec2::ZERO,
                canonical_size: ae::Vec2::new(14.0, 22.0),
                facing: 1.0,
            },
            BodyHealth::new(Health::new(5)),
            faction,
        )
    };
    let victim = app.world_mut().spawn((body("fighter", 0.0, ActorFaction::Enemy), PerceptionMemory::default())).id();
    let striker = app.world_mut().spawn(body("shooter", -900.0, ActorFaction::Player)).id();
    let hit = |attacker| ResolvedBodyHit {
        victim,
        attacker,
        hitlag_seconds: 0.0,
        damage: 1,
        source: ambition_combat::HitSource::Projectile,
        attacker_move_instance: None,
        interrupted_move: None,
    };
    let memory = |app: &App| app.world().get::<PerceptionMemory>(victim).unwrap().0.clone();

    app.world_mut().write_message(hit(None));
    app.world_mut().write_message(hit(Some(victim)));
    app.update();
    assert!(memory(&app).last_known_hostile().is_none(), "a strike from nobody or from itself named a foe");

    app.world_mut().write_message(hit(Some(striker)));
    app.update();
    let remembered = memory(&app);
    let row = remembered.get("shooter").expect("the unseen striker is remembered");
    assert!(row.hostile_to_self, "the striker is not remembered as a foe");
    assert_eq!(row.pos, ae::Vec2::new(-900.0, 20.0), "the striker is not remembered where it stood");
    assert_eq!(remembered.last_known_hostile().map(|foe| foe.pos), Some(row.pos));
}

/// A guard that watches notices a foe ahead of it and not at its back, and
/// when it has noticed, it turns. Something solid hides the foe each time.
#[test]
fn a_watching_guard_does_not_see_behind_it_or_through_a_wall() {
    let mut relations = FactionRelations::default();
    relations.set_mutual_hostile(ActorFaction::Enemy, ActorFaction::Boss, true);
    let mut open = arena_world();
    open.blocks.clear();
    let mut walled = open.clone();
    walled.blocks.push(ae::Block::solid("cabinet", ae::Vec2::new(380.0, 100.0), ae::Vec2::new(40.0, 160.0)));
    let guard = body(ae::Vec2::new(300.0, 180.0), ActorFaction::Enemy);
    let at = |x: f32| [peer("scout", ae::Vec2::new(x, 180.0), ActorFaction::Boss)];
    let hidden = |peers: &[PerceptionPeer], world: &ae::World, memory: Option<&PerceptionMemory>| {
        !super::unseen_foes(&guard, &PeerCandidates::all(peers), &relations, world, memory).is_empty()
    };
    assert!(!hidden(&at(500.0), &open, None), "ahead, in the open");
    assert!(hidden(&at(100.0), &open, None), "at its back");
    assert!(hidden(&at(500.0), &walled, None), "behind the cabinet");

    let mut noticed = PerceptionMemory::default();
    noticed.0.update_from_seen(0.0, 0, 0.1, std::iter::once(ambition_characters::perception::SeenActor {
        id: "scout", pos: ae::Vec2::new(500.0, 180.0), vel: ae::Vec2::ZERO, faction: ActorFaction::Boss,
        hostile_to_self: true, alive: true,
    }));
    assert!(!hidden(&at(100.0), &open, Some(&noticed)), "it turns after a foe it has noticed");
    assert!(hidden(&at(500.0), &walled, Some(&noticed)), "it still does not see through the cabinet");
}
