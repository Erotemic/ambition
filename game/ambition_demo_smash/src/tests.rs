//! Unit tests for the crate root, kept in a sibling file.
//!
//! The module-size gate counts inline `#[cfg(test)]` code toward its file but
//! excludes a sibling `tests.rs`.

use super::*;
use ambition_platformer2d::engine_core::AabbExt;

/// Swinging spends the respawn grant, and only that grant, on one body that
/// holds two.
///
/// Both grants are on the same fighter: the power-up it already had must
/// survive the respawn beat and the swing that ends it. (Two separate bodies
/// would pass for any implementation.)
#[test]
fn a_swing_spends_only_the_respawn_grant_on_a_body_that_holds_two() {
    use ambition_platformer2d::combat::empowerment::Empowered;
use ambition_platformer2d::character::Empowerment;
    use ambition_platformer2d::characters::actor::{BodyHealth, Health, Invulnerability};

    let mut app = bevy::prelude::App::new();
    app.add_systems(bevy::prelude::Update, a_swing_spends_the_respawn_protection);
    app.add_observer(ambition_platformer2d::combat::stocks::retract_respawn_grace_on_removal);
    let mut health = BodyHealth::new(Health {
        current: 100,
        max: 100,
        invulnerable: Default::default(),
    });
    // The body already carries a power-up when it comes back.
    health
        .health
        .invulnerable
        .set(Invulnerability::EMPOWERED, true);
    health
        .health
        .invulnerable
        .set(Invulnerability::RESPAWN, true);
    let fighter = app
        .world_mut()
        .spawn((
            health,
            Empowered::held(Empowerment::UNTOUCHABLE.with(Empowerment::HARMS_ON_CONTACT)),
            ambition_platformer2d::actor::RespawnGrace { remaining: 2.0 },
        ))
        .id();

    app.world_mut().entity_mut(fighter).insert(
        ambition_platformer2d::combat::moveset::MovePlayback::new(test_move(), 1.0),
    );
    app.update();

    let body = app.world().entity(fighter);
    assert!(
        body.get::<ambition_platformer2d::actor::RespawnGrace>()
            .is_none(),
        "the respawn grant survived the swing that spends it"
    );
    let invuln = body
        .get::<BodyHealth>()
        .expect("still a body")
        .health
        .invulnerable;
    assert!(
        !invuln.holds(Invulnerability::RESPAWN),
        "the respawn REASON outlived the grant that published it"
    );
    assert!(
        invuln.holds(Invulnerability::EMPOWERED),
        "swinging stripped a power-up this ruleset never granted — the \
         respawn beat is borrowing ownership it does not have"
    );
    assert!(
        body.get::<Empowered>().is_some(),
        "the power-up's whole component was removed with the respawn grant, \
         so every other trait it carried went with it"
    );
}

/// A minimal move for the test above: only its existence matters.
fn test_move() -> ambition_platformer2d::entity_catalog::MoveSpec {
    ambition_entity_catalog::authoring::strike(
        ambition_entity_catalog::authoring::Strike {
            id: "test_swing",
            clip: "attack",
            startup_s: 0.05,
            active_s: 0.05,
            recover_s: 0.10,
            offset: (10.0, 0.0),
            half_extents: (10.0, 10.0),
            damage: 1,
            knockback: 10.0,
            knockback_growth: 0.0,
            launch_dir: None,
            on_hit: None,
        },
    )
}

/// The platform lives exactly as long as the protection.
///
/// It has no clock of its own. The third assertion matters most: a grant that
/// expires on its own clock must take the platform with it, or a fighter that
/// never swings keeps the platform all match.
#[test]
fn the_respawn_platform_lives_exactly_as_long_as_the_grant() {
    use ambition_platformer2d::world::collision::MovingPlatformSet;

    let mut app = bevy::prelude::App::new();
    ambition_platformer2d::session::insert_live_room_component(app.world_mut(), MovingPlatformSet::default());
    hears_and_sees_effects(&mut app);
    app.add_systems(bevy::prelude::Update, hold_the_respawn_platforms);
    let fighter = app
        .world_mut()
        .spawn((
            ambition_platformer2d::actor::MatchSeat(1),
            ambition_platformer2d::engine_core::BodyKinematics {
                pos: Vec2::new(120.0, 40.0),
                ..Default::default()
            },
            ambition_platformer2d::actor::RespawnGrace {
                remaining: crate::stages::smash_stages_of(crate::smash_pack::PACK.prepared()).respawn.protection_seconds,
            },
        ))
        .id();

    app.update();
    let set = ambition_platformer2d::session::sole_live_room_component::<MovingPlatformSet>(app.world()).expect("the live room has moving platforms");
    assert_eq!(set.0.len(), 1, "a protected fighter got no platform");
    assert_eq!(set.0[0].id, respawn_platform_id(1));
    assert!(
        set.0[0].pos.y > 40.0,
        "the platform is above the fighter instead of under its feet: {:?}",
        set.0[0].pos
    );

    // The grant runs out with no swing: the component leaves, and the
    // platform must go with it.
    app.world_mut()
        .entity_mut(fighter)
        .remove::<ambition_platformer2d::actor::RespawnGrace>();
    app.update();
    assert!(
        ambition_platformer2d::session::sole_live_room_component::<MovingPlatformSet>(app.world()).expect("the live room has moving platforms").0.is_empty(),
        "the platform outlived the protection — the fighter that never \
         swings is exactly the one camping it"
    );
}

/// Each respawn platform is in the live room of the fighter it protects. Two
/// rooms are live, with one protected fighter in each. Each room's platform
/// set holds the platform of its own fighter and not the other's. When the
/// system wrote the sole live room's platforms, it did not run while two
/// rooms were live, so a protected fighter had no platform.
#[test]
fn each_respawn_platform_is_in_its_fighters_own_live_room() {
    use ambition_platformer2d::platformer::lifecycle::{InRoomInstance, LiveRoomInstance, RoomInstanceRoot};
    use ambition_platformer2d::world::collision::MovingPlatformSet;

    let mut app = bevy::prelude::App::new();
    hears_and_sees_effects(&mut app);
    app.add_systems(bevy::prelude::Update, hold_the_respawn_platforms);
    let rooms = [LiveRoomInstance::ACTIVATION, LiveRoomInstance::ACTIVATION.next()];
    let roots = rooms.map(|room| {
        app.world_mut().spawn((RoomInstanceRoot, room, MovingPlatformSet::default())).id()
    });
    for (room, seat) in rooms.into_iter().zip([1, 2]) {
        app.world_mut().spawn((
            ambition_platformer2d::actor::MatchSeat(seat),
            ambition_platformer2d::engine_core::BodyKinematics {
                pos: Vec2::new(120.0, 40.0),
                ..Default::default()
            },
            ambition_platformer2d::actor::RespawnGrace {
                remaining: crate::stages::smash_stages_of(crate::smash_pack::PACK.prepared()).respawn.protection_seconds,
            },
            InRoomInstance(room),
        ));
    }
    app.update();
    let held = roots.map(|root| {
        app.world()
            .get::<MovingPlatformSet>(root)
            .expect("the root has a platform set")
            .0
            .iter()
            .map(|platform| platform.id.clone())
            .collect::<Vec<_>>()
    });
    assert_eq!(
        held,
        [vec![respawn_platform_id(1)], vec![respawn_platform_id(2)]],
        "the respawn platforms each live room holds: seat 1 is in the first room and seat 2 in the second"
    );
}

/// It leaves every other platform alone. The stage's platforms share the
/// resource, so clearing the Vec or retaining by position would delete them.
#[test]
fn holding_a_respawn_platform_does_not_touch_the_stages_own() {
    use ambition_platformer2d::world::collision::MovingPlatformSet;
    use ambition_platformer2d::world::platforms::MovingPlatformState;

    let mut app = bevy::prelude::App::new();
    ambition_platformer2d::session::insert_live_room_component(app.world_mut(), MovingPlatformSet(vec![MovingPlatformState::from_sweep(
        "stage_lift",
        "Stage Lift",
        Vec2::new(0.0, 0.0),
        Vec2::new(64.0, 8.0),
        120.0,
        40.0,
    )]));
    hears_and_sees_effects(&mut app);
    app.add_systems(bevy::prelude::Update, hold_the_respawn_platforms);
    app.update();
    let set = ambition_platformer2d::session::sole_live_room_component::<MovingPlatformSet>(app.world()).expect("the live room has moving platforms");
    assert_eq!(set.0.len(), 1, "the stage's own platform was deleted");
    assert_eq!(set.0[0].id, "stage_lift");
}

/// The stage opens a window for every verb it grants.
///
/// A granted verb whose tuning window is zero is a dead grant: nothing refuses
/// or logs it, and the press does nothing. [`MatchAbilities::is_coherent`] asks
/// the same about the two ability statements; this asks it against the numbers
/// the verbs run on. The pairs are hand-listed against the kit on purpose.
#[test]
fn the_stages_body_opens_a_window_for_every_verb_the_stage_grants() {
    // The body a fighter that brings nothing of its own plays with: the
    // stage's numbers over the engine's.
    let body = smash_fighter_body(&crate::smash_pack::PACK.prepared()).over(ambition_platformer2d::engine_core::DEFAULT_TUNING);
    // The ceiling, not the floor: a verb the stage only permits (pogo) still
    // needs a live window.
    let kit = smash_fighter_ceiling(&crate::smash_pack::PACK.prepared());
    let dead: Vec<&str> = [
        // (granted?, the number without which the verb does nothing, name)
        (kit.dodge, body.air_dodge_time, "dodge (in the air)"),
        (kit.dodge, body.dodge_roll_time, "dodge (on the ground)"),
        (kit.dodge, body.dodge_roll_speed, "dodge (on the ground)"),
        (kit.double_jump, f32::from(body.air_jumps), "double_jump"),
        (kit.fast_fall, body.fast_fall_speed, "fast_fall"),
        (kit.shield, body.parry_window_time, "shield (the parry)"),
        (
            kit.ledge_grab,
            body.ledge_momentum.window,
            "ledge_grab (the momentum carry)",
        ),
        (kit.pogo, body.pogo_speed, "pogo"),
        (kit.wall_jump, body.wall_jump_x, "wall_jump"),
        (kit.wall_cling, body.wall_slide_speed, "wall_cling"),
    ]
    .into_iter()
    .filter(|(granted, window, _)| *granted && *window <= 0.0)
    .map(|(_, _, verb)| verb)
    .collect();
    assert!(
        dead.is_empty(),
        "the stage ALLOWS {dead:?} and supplies a body in which the verb \
         does nothing — see `MatchParticipantRoster::fighter_body`"
    );
    // Non-vacuity: every window above is non-zero in `DEFAULT_TUNING` except
    // the air dodge (0.0 by design), so this proves the stage's numbers apply.
    assert_eq!(
        ambition_platformer2d::engine_core::DEFAULT_TUNING.air_dodge_time,
        0.0,
        "the engine opened an air-dodge window by default, which changes \
         every exploration body in the game and makes this test vacuous"
    );
    assert!(
        body.air_dodge_time > 0.0,
        "the stage's body no longer opens the one window the engine \
         deliberately leaves shut"
    );
}

/// A fighter that authors the wall jump and the wall cling keeps them in a
/// Smash match, and a fighter that does not author them does not get them
/// (S0.7). Before, the ceiling admitted neither, so the two default fighters
/// (robot v3 and v2 author `WallMobility`) lost them at the stage.
#[test]
fn a_fighter_keeps_the_wall_verbs_it_authors_and_no_other_fighter_gets_them() {
    use ambition_platformer2d::engine_core::{AbilityGrant, AbilitySet};
    let rules = smash_roster(&crate::smash_pack::PACK.prepared(), ["player_robot_v3", "player_robot_v2"])
        .rules
        .abilities
        .expect("the smash stage declares what a fighter on it may do");
    let effective = |grants: &[AbilityGrant]| {
        let authored = grants.iter().fold(AbilitySet::NONE, |set, grant| set.union(grant.to_set()));
        ambition_platformer2d::versus_match::effective_abilities(Some(authored), Some(rules))
            .expect("a declaring stage always answers")
    };
    let climber = effective(&[AbilityGrant::RunJump, AbilityGrant::WallMobility]);
    assert!(
        climber.wall_jump && climber.wall_cling,
        "a fighter that authors the wall verbs lost them at the stage: {climber:?}"
    );
    // Control: the same fighter without the grant has neither.
    let walker = effective(&[AbilityGrant::RunJump]);
    assert!(
        !walker.wall_jump && !walker.wall_cling,
        "the stage gave the wall verbs to a fighter that does not author them: {walker:?}"
    );
}

/// The roster declares the body. The test above measures the constant; this
/// checks the stage declares it, which a deletion would not break at compile.
#[test]
fn the_roster_supplies_the_fighters_body() {
    let roster = smash_roster(&crate::smash_pack::PACK.prepared(), ["player_robot_v3", "player_robot_v2"]);
    assert_eq!(
        roster.rules.body,
        Some(smash_fighter_body(&crate::smash_pack::PACK.prepared())),
        "the stage grants a platform fighter's verbs and supplies no body \
         to run them on"
    );
}

/// A stocks roster declares the pair the engine insists on.
#[test]
fn the_roster_declares_stocks_for_every_seat() {
    let roster = smash_roster(&crate::smash_pack::PACK.prepared(), ["player_robot_v3", "player_robot_v2"]);
    assert_eq!(roster.rules.stocks, Some(starting_stocks(&crate::smash_pack::PACK.prepared())));
    assert_eq!(roster.participants.len(), 2);
    assert!(
        roster.rules.opens_suspended,
        "a fighter that can act during the countdown gets a free hit"
    );
}

/// Seat 0 is the human; everyone else is a CPU, so the demo plays with one
/// controller.
#[test]
fn the_first_seat_is_the_player_and_the_rest_are_cpus() {
    let roster = smash_roster(&crate::smash_pack::PACK.prepared(), ["a", "b", "c"]);
    assert!(matches!(
        roster.participants[0].controller,
        ControllerBinding::Human {
            source: ambition_platformer2d::actor::LocalInputSource::Pad(0)
        }
    ));
    for participant in &roster.participants[1..] {
        assert!(matches!(
            participant.controller,
            ControllerBinding::Cpu { .. }
        ));
    }
}

/// Every seat is its own side, so a free-for-all can have a last side
/// standing.
#[test]
fn every_seat_is_its_own_side() {
    let roster = smash_roster(&crate::smash_pack::PACK.prepared(), ["a", "b", "c", "d"]);
    let sides: std::collections::BTreeSet<_> = roster
        .participants
        .iter()
        .filter_map(|participant| participant.team.clone())
        .collect();
    assert_eq!(
        sides.len(),
        4,
        "seats share a side, so this match cannot end: the last-side-standing \
         rule never sees fewer than two"
    );
}

/// Sudden death is fought by the tied sides; the rest are out.
///
/// A non-contender must not get an even restart, and it must not stay at its
/// own low damage either, or the side that lost the tiebreak would enter the
/// round ahead. So it is eliminated with the same `FighterEliminated` an
/// exhausted fighter gets; `take_eliminated_fighters_out_of_play` clears it,
/// and `last_side_standing` decides among the contenders.
#[test]
fn only_the_tied_sides_are_carried_into_the_sudden_death_round() {
    use ambition_platformer2d::runtime::stocks_match::SuddenDeathBegan;
    use ambition_platformer2d::characters::actor::{BodyHealth, Health};
    use ambition_platformer2d::combat::stocks::FighterEliminated;
    use ambition_platformer2d::combat::targeting::MatchTeam;

    let mut app = bevy::prelude::App::new();
    app.add_message::<SuddenDeathBegan>();
    app.init_resource::<ambition_platformer2d::presentation::HudReadouts>();
    app.add_systems(bevy::prelude::Update, open_the_sudden_death_round);

    // Three sides, seated as the roster seats them, each with its damage at
    // the timeout.
    let seat = |app: &mut bevy::prelude::App, index: usize, damage: i32| {
        let mut health = BodyHealth::new(Health {
            current: 100,
            max: 100,
            invulnerable: Default::default(),
        });
        health.set_damage_taken(damage);
        app.world_mut()
            .spawn((
                ambition_platformer2d::versus_match::MatchSeat(index),
                MatchTeam(format!("seat{index}")),
                health,
                // Two stocks each: a timed tie happens at any stock count
                // (the tiebreak arms tie at two), so the round must set one.
                ambition_platformer2d::combat::components::FighterStocks::new(2),
                ambition_platformer2d::combat::components::ActiveCombatant,
            ))
            .id()
    };
    let tied_a = seat(&mut app, 0, 80);
    let tied_b = seat(&mut app, 1, 80);
    let behind = seat(&mut app, 2, 12);

    // The engine's message naming the level sides. The labels come from
    // `side_label`, as in the fold that named them.
    app.world_mut().write_message(SuddenDeathBegan {
        starting_damage: 150,
        contenders: vec![
            ambition_platformer2d::combat::stocks::side_label(
                0,
                Some(&MatchTeam("seat0".to_string())),
            ),
            ambition_platformer2d::combat::stocks::side_label(
                1,
                Some(&MatchTeam("seat1".to_string())),
            ),
        ],
    });
    app.update();

    let damage_on = |app: &bevy::prelude::App, body| {
        app.world()
            .get::<BodyHealth>(body)
            .expect("the fighter still has a body")
            .damage_taken()
    };
    assert_eq!(
        (damage_on(&app, tied_a), damage_on(&app, tied_b)),
        (150, 150),
        "a tied side did not go to the authored sudden-death damage"
    );
    assert!(
        app.world().get::<FighterEliminated>(tied_a).is_none()
            && app.world().get::<FighterEliminated>(tied_b).is_none(),
        "a side that was TIED was retired from the round it is the point of"
    );

    assert!(
        app.world().get::<FighterEliminated>(behind).is_some(),
        "the side the clock had already put behind is still in the match, so \
         it gets to fight for a win the timeout had denied it"
    );
    assert_eq!(
        damage_on(&app, behind),
        12,
        "a retired side was ALSO put on the starting damage — the two arms \
         are exclusive, and doing both would leave a body that is out of the \
         match carrying the round's percent"
    );

    // One stock each: that is what makes it sudden death. Otherwise the first
    // KO spends a stock, eliminates nobody, and the respawn resets the damage.
    let stocks_of = |app: &bevy::prelude::App, body: bevy::prelude::Entity| {
        app.world()
            .get::<ambition_platformer2d::combat::components::FighterStocks>(body)
            .map(|s| s.remaining)
    };
    assert_eq!(
        (stocks_of(&app, tied_a), stocks_of(&app, tied_b)),
        (Some(1), Some(1)),
        "a contender entered sudden death still holding the stocks it had, so \
         the first knockout costs a stock instead of the round"
    );

    // Retirement is both halves, as in `spend_fighter_stocks`: the marker and
    // the removal of `ActiveCombatant`. A marker alone leaves a body with
    // attack state and a place on the anti-clump board.
    assert!(
        app.world()
            .get::<ambition_platformer2d::combat::components::ActiveCombatant>(behind)
            .is_none(),
        "a side retired by the timeout is still an ActiveCombatant — that is a \
         SECOND, weaker definition of leaving the match than the one stock \
         exhaustion uses"
    );
    assert!(
        app.world()
            .get::<ambition_platformer2d::combat::components::ActiveCombatant>(tied_a)
            .is_some(),
        "a CONTENDER stopped being an active combatant, so the round has \
         nobody left to fight it"
    );
}

/// Two fighters do not come back to the same point.
///
/// The layout is symmetric about the centre and stays on the platform, so an
/// eight-seat roster is still a fair start.
#[test]
fn every_seat_comes_back_to_its_own_point_on_the_platform() {
    let centre = stage_centre(&crate::smash_pack::PACK.prepared());
    let seats: Vec<Vec2> = (0..8).map(|seat| respawn_placement(&crate::smash_pack::PACK.prepared(), centre, seat)).collect();

    for (a, first) in seats.iter().enumerate() {
        for second in seats.iter().skip(a + 1) {
            assert!(
                (first.x - second.x).abs() >= crate::stages::smash_stages_of(crate::smash_pack::PACK.prepared()).respawn.seat_spacing - 0.01,
                "two seats respawn within {}px of each \
                 other, which is narrower than a standing body: {first:?} vs {second:?}",
                crate::stages::smash_stages_of(crate::smash_pack::PACK.prepared()).respawn.seat_spacing
            );
        }
    }

    // Symmetric about the centre: seats 0 and 1 straddle it evenly.
    assert!(
        ((seats[0].x - centre.x) + (seats[1].x - centre.x)).abs() < 0.01,
        "the first two seats are not symmetric about the stage centre"
    );

    // Every seat is over the platform, not past its lip.
    let half = smash_stage(&crate::smash_pack::PACK.prepared()).world.blocks[0].aabb.width() / 2.0;
    for (seat, at) in seats.iter().enumerate() {
        assert!(
            (at.x - centre.x).abs() < half,
            "seat {seat} respawns {:.0}px from centre, past the {half:.0}px platform edge",
            (at.x - centre.x).abs()
        );
        assert!(
            at.y < centre.y,
            "seat {seat} respawns at or below the stage"
        );
    }
}

/// A respawn is above the stage, not on it: a fighter that comes back on the
/// floor comes back inside the opponent.
///
/// The height is this test's subject; the column belongs to
/// `every_seat_comes_back_to_its_own_point_on_the_platform`.
#[test]
fn a_respawn_is_above_the_stage_centre() {
    let centre = Vec2::new(400.0, 300.0);
    let respawn = respawn_placement(&crate::smash_pack::PACK.prepared(), centre, 0);
    assert!(
        (respawn.x - centre.x).abs() <= crate::stages::smash_stages_of(crate::smash_pack::PACK.prepared()).respawn.seat_spacing,
        "a respawn is within a seat spacing of the centre, not off across the stage"
    );
    assert!(
        respawn.y < centre.y,
        "the respawn is at or below the stage floor, so a returning fighter \
         materialises inside whatever is standing there"
    );
}

/// The stage is a platform surrounded by nothing; every other room is a box
/// you cannot leave.
#[test]
fn the_stage_is_a_platform_you_can_be_knocked_off() {
    let room = smash_stage(&crate::smash_pack::PACK.prepared());
    assert_eq!(room.id, SMASH_STAGE_ROOM_ID);
    assert_eq!(
        room.world.blocks.len(),
        1,
        "a fighter stage with walls is a room, and a body knocked into one \
         comes back — the emptiness IS the mechanic"
    );
    let platform = room.world.blocks[0].aabb;
    assert!(
        platform.width() < room.world.size.x,
        "the platform spans the stage, so there is no off to be knocked"
    );
}

/// The blast envelope is authored from the fighting platform.
///
/// The room rectangle is an implementation seam, not the thing whose size
/// should determine knockout timing. Pin the normalized Final Destination
/// proportions directly so a future room resize cannot silently move the
/// death lines relative to the ledges.
#[test]
fn the_stage_and_blast_envelope_keep_their_authored_proportions() {
    let room = smash_stage(&crate::smash_pack::PACK.prepared());
    let world = &room.world;
    let platform = world.blocks[0].aabb;
    let side_margin = world
        .edges
        .side
        .expect("the smash stage authors side blast lines");
    let ceiling_margin = world
        .edges
        .rise
        .expect("the smash stage authors a ceiling blast line");

    let left_ledge_to_blast = platform.left() + side_margin;
    let right_ledge_to_blast = (world.size.x - platform.right()) + side_margin;
    let surface_to_ceiling_blast = platform.top() + ceiling_margin;
    let surface_to_fall_blast = (world.size.y - platform.top()) + world.edges.fall;

    let width = platform.width();
    assert_eq!(left_ledge_to_blast, width);
    assert_eq!(right_ledge_to_blast, width);
    assert_eq!(surface_to_ceiling_blast, width * 1.125);
    assert_eq!(surface_to_fall_blast, width * 0.875);
    assert_eq!(world.size.x + side_margin * 2.0, width * 3.0);
    assert_eq!(world.size.y + ceiling_margin + world.edges.fall, width * 2.0);
}

/// The room carries the demo's MODE, so its rules sleep everywhere else.
#[test]
fn the_stage_carries_the_smash_mode() {
    assert_eq!(smash_stage(&crate::smash_pack::PACK.prepared()).metadata.mode.as_deref(), Some(SMASH_MODE));
}

/// A respawn lands above the platform, not the stage's middle. They coincide
/// here; a future stage may separate them.
#[test]
fn a_respawn_lands_over_the_platform() {
    let room = smash_stage(&crate::smash_pack::PACK.prepared());
    let platform = room.world.blocks[0].aabb;
    let respawn = respawn_placement(&crate::smash_pack::PACK.prepared(), stage_centre(&crate::smash_pack::PACK.prepared()), 0);
    assert!(
        respawn.x >= platform.left() && respawn.x <= platform.right(),
        "a respawning fighter is dropped past the edge of the platform it is \
         supposed to come back to"
    );
    assert!(
        respawn.y < platform.top(),
        "the respawn is not above the stage"
    );
}

/// Run `announce_the_winner` over one settled match and hand back the
/// announce slot's text, or `None` if nothing was written to it.
///
/// It models production: a `StocksMatchSettled` latch stamped against the
/// active match, which the reader compares. Writing `StocksMatchDecided` would
/// test nothing, because the card does not read it. No
/// `ConfirmedFrameBoundary` is inserted: an absent boundary confirms
/// everything (the eager host).
fn announced_outcome(outcome: ambition_platformer2d::actor::MatchVerdict) -> Option<String> {
    use bevy::prelude::*;

    let mut app = App::new();
    app.init_resource::<ambition_platformer2d::presentation::HudReadouts>();
    let active = ambition_platformer2d::versus_match::ActiveMatch::for_test(2);
    let mut settled =
        ambition_platformer2d::versus_match::StocksMatchSettled::default();
    settled.settle(&active, outcome);
    app.insert_resource(active);
    app.insert_resource(settled);
    app.add_systems(Update, announce_the_winner);
    app.update();

    app.world()
        .resource::<ambition_platformer2d::presentation::HudReadouts>()
        .get(&SMASH_ANNOUNCE_HUD_SLOT.into())
        .map(ambition_platformer2d::presentation::HudReadout::text)
}

/// The card says who won.
///
/// Asserted against the readout the stage declares and the HUD renders, not
/// by calling `victory_banner`, so it tests the wiring. A readout is a map
/// insert, so writing it twice is harmless.
#[test]
fn deciding_the_match_shows_a_card_naming_the_winner() {
    // The wording comes from `victory_banner`. No bodies are seated, so the
    // card falls back to the side label; that fallback is part of the claim.
    use ambition_platformer2d::actor::MatchVerdict;
    let seat_two = MatchVerdict::Winner("seat 2".to_string());
    assert_eq!(
        announced_outcome(seat_two.clone()).as_deref(),
        Some(victory_banner(&crate::smash_pack::PACK.prepared(), &seat_two, Some("seat 2")).as_str()),
        "the ending wrote no announce card, so the stage says nothing about \
         who won"
    );
}

/// The two winnerless endings stay distinct, and only one gets a card.
///
/// A draw and a no contest both have no winner, so `winner.is_none()` cannot
/// tell them apart; `MatchVerdict` does. A mutual ring-out gets a card; an
/// abandoned match does not (Jon's call). The no-contest wording is still
/// proven by `every_ending_has_its_own_words`, so restoring the card is one
/// line.
#[test]
fn a_draw_is_announced_and_an_abandoned_match_is_not() {
    use ambition_platformer2d::actor::MatchVerdict;
    let drawn = announced_outcome(MatchVerdict::Draw).expect("a draw is still an ending");
    assert!(
        drawn.contains("Draw"),
        "a draw was announced as something else: {drawn}"
    );
    assert_eq!(
        announced_outcome(MatchVerdict::NoContest),
        None,
        "an abandoned match still put a result card up, so the press to leave \
         is still behind a readout the player has to sit through"
    );
}

/// The demo is something a player can enter: a roster, a stage and a ruleset,
/// assembled and routable.
#[test]
fn a_host_composing_this_plugin_can_route_to_the_stage() {
    use ambition_platformer2d::game_shell::{
        MinimalShellPlugins, ShellExperienceId, ShellExperienceRegistry, ShellRouteCatalog,
        ShellRouteId,
    };
    use bevy::prelude::*;

    let mut app = App::new();
    app.add_plugins(MinimalShellPlugins);
    app.add_plugins(ambition_platformer2d::load::AmbitionLoadPlugin);
    app.add_plugins(SmashExperiencePlugin);

    let registration = app
        .world()
        .resource::<ShellExperienceRegistry>()
        .get(&ShellExperienceId::new(SMASH_EXPERIENCE))
        .expect("a host that composed this plugin lists the smash experience");
    assert_eq!(
        registration.launch_route.as_str(),
        SMASH_SELECT_ROUTE,
        "a launcher row for this demo opens CHARACTER SELECT; entering at the \
         stage would seat whoever the host happened to have lying around"
    );
    let select = app
        .world()
        .resource::<ShellRouteCatalog>()
        .get(&ShellRouteId::new(SMASH_SELECT_ROUTE))
        .expect("the select screen is a registered route, not an app's home only");
    assert_eq!(
        select.experience.as_str(),
        SMASH_SELECT_EXPERIENCE,
        "the screen is a frontend experience of its own: under the gameplay id \
         the shell would try to activate a session that has nothing prepared"
    );
    assert!(
        select.preparation.is_none(),
        "nothing is loading on a character select"
    );

    let route = app
        .world()
        .resource::<ShellRouteCatalog>()
        .get(&ShellRouteId::new(SMASH_GAMEPLAY_ROUTE))
        .expect("the session route is registered");
    assert!(
        route.preparation.is_some(),
        "the route has no preparation, so entering it would drop a player into \
         a stage whose content was never prepared"
    );

    let authored = app
        .world()
        .resource::<ambition_platformer2d::provider::PlatformerAuthoredCatalogRegistry>()
        .get(SMASH_EXPERIENCE)
        .expect("the host sees this demo's authored catalogs");
    assert_eq!(authored.starting_character, SMASH_CHARACTER_ID);
}

/// The stage declares a DI budget for its own rooms and for no other room.
///
/// Without a declaration `di_max_angle` falls to the engine baseline `0.0`,
/// and a launched fighter has no influence. The scope matters as much: a
/// budget that governed other rooms would follow the player into Ambition's
/// PvE.
#[test]
fn the_stage_declares_its_di_budget_for_its_own_rooms_only() {
    use ambition_platformer2d::combat::rules::CombatRules;
    use ambition_platformer2d::world::scoped_rules::DeclaredRules;
    use ambition_platformer2d::game_shell::MinimalShellPlugins;
    use bevy::prelude::*;

    assert!(
        crate::smash_combat_rules().di_max_angle > 0.0,
        "⛔ a zero budget makes `di_adjust` a no-op, so declaring the rules at all would be \
         theatre — DI would be off and every test still green"
    );
    // The same trap, one field over.
    assert!(
        crate::smash_combat_rules().knockback_growth > 0.0,
        "⛔ a platform fighter whose launch does not grow with percent is a \
         fighting game with no comeback and no kill: every basic swing here \
         is prefab-derived and authors `knockback_growth: 0.0`, so this declaration \
         is the ONLY thing that makes a worn opponent fly"
    );

    let mut app = App::new();
    app.add_plugins(MinimalShellPlugins);
    app.add_plugins(ambition_platformer2d::load::AmbitionLoadPlugin);
    app.add_plugins(SmashExperiencePlugin);

    let declared = app.world().resource::<DeclaredRules<CombatRules>>();
    assert_eq!(
        declared.governing(ambition_platformer2d::world::scoped_rules::ActiveRoom::live(Some(SMASH_MODE))).copied(),
        Some(crate::smash_combat_rules()),
        "a Smash stage must play under the rules Smash declares"
    );
    for elsewhere in [None, Some("mary_o"), Some("ambition_versus")] {
        assert_eq!(
            declared.governing(ambition_platformer2d::world::scoped_rules::ActiveRoom::live(elsewhere)).copied(),
            None,
            "⛔ the stage's DI budget governs a room it does not own ({elsewhere:?}) and \
             follows the player into a game that authored none"
        );
    }
    // The heavy-hit line is the pack's too.
    let strike_weight = app
        .world()
        .resource::<DeclaredRules<ambition_platformer2d::combat::strike_weight::StrikeWeightRules>>();
    assert_eq!(
        strike_weight.governing(ambition_platformer2d::world::scoped_rules::ActiveRoom::live(Some(SMASH_MODE))).copied(),
        crate::smash_room_rules().strike_weight,
        "a Smash stage must land heavy where Smash's `room_rules.ron` says"
    );
    assert!(crate::smash_room_rules().strike_weight.is_some(), "Smash states a heavy-hit line");
}

/// Smash's rules are its `assets/data/room_rules.ron`, read when the pack
/// compiles: the game plays what the file says, and an edit to the file is a
/// different rule with no Rust build.
#[test]
fn smashs_rules_are_its_room_rules_file() {
    use ambition_platformer2d::combat::room_rules::{lowered_room_rules, ROOM_RULES_SCHEMA};
    use ambition_platformer2d::content::EmbeddedPack;

    let authored = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/data/room_rules.ron"))
        .expect("Smash's room rules file is readable");
    let root = std::env::temp_dir().join(format!("smash_room_rules_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("data")).unwrap();
    std::fs::write(
        root.join("pack.ron"),
        format!(
            r#"(id: "smash_room_rules_probe", version: "0.1.0", namespace: "probe", requires: [],
                sources: [(path: "data/room_rules.ron", schema: "{ROOM_RULES_SCHEMA}", version: 1)])"#
        ),
    )
    .unwrap();
    let rules_of = |text: &str| {
        std::fs::write(root.join("data/room_rules.ron"), text).unwrap();
        let pack = EmbeddedPack::rooted(Box::leak(root.display().to_string().into_boxed_str()), None);
        let prepared = pack.compile().unwrap_or_else(|failure| panic!("{}", failure.render()));
        lowered_room_rules(&prepared).expect("the probe pack lowers room rules").clone()
    };

    assert_eq!(rules_of(&authored), crate::smash_room_rules(), "the game plays the file");

    let scale = "victim_percent_knockback_scale: Some(1.25),";
    assert_eq!(authored.matches(scale).count(), 1, "the probe edits one line of the file");
    let edited = rules_of(&authored.replace(scale, "victim_percent_knockback_scale: Some(1.5),"));
    assert_eq!(edited.combat.and_then(|combat| combat.victim_percent_knockback_scale), Some(1.5));
    let _ = std::fs::remove_dir_all(&root);
}

/// Run the preparation source as the system it is, with one stage choice.
/// The seam takes a system that may read the provider's resources.
fn prepared_world_for(
    choice: crate::SmashStageChoice,
) -> ambition_platformer2d::runtime::PreparedPlatformerSource {
    use bevy::ecs::system::RunSystemOnce as _;
    let mut world = bevy::prelude::World::new();
    world.insert_resource(choice);
    world
        .run_system_once(crate::smash_prepared_session_world)
        .expect("the preparation source runs as a system")
}

/// The choice picks the starting stage, and every stage stays in the set.
/// A source that returned only the chosen room would pass the geometry
/// assertion and make the others unreachable.
#[test]
fn the_stage_choice_decides_which_stage_the_match_prepares() {
    use crate::SmashStageChoice as Stage;
    let flat = prepared_world_for(Stage::of(&crate::smash_pack::PACK.prepared(), crate::SMASH_STAGE_ROOM_ID));
    let platforms = prepared_world_for(Stage::of(&crate::smash_pack::PACK.prepared(), crate::SMASH_PLATFORM_STAGE_ROOM_ID));

    assert_eq!(
        flat.geometry().0.blocks.len(),
        1,
        "the flat choice did not prepare the single-surface stage"
    );
    assert_eq!(
        platforms.geometry().0.blocks.len(),
        4,
        "the platforms choice prepared a stage without its three tiers"
    );
    let narrow = prepared_world_for(Stage::of(&crate::smash_pack::PACK.prepared(), crate::SMASH_NARROW_STAGE_ROOM_ID));
    assert_eq!(
        narrow.geometry().0.blocks.len(),
        1,
        "the narrow choice is a single surface like the flat one, only shorter"
    );

    // The narrow stage: less ground, same envelope.
    let width = |w: &crate::ae::World| w.blocks[0].aabb.max.x - w.blocks[0].aabb.min.x;
    assert!(
        width(&narrow.geometry().0) < width(&flat.geometry().0),
        "the narrow stage is not narrower than the flat one"
    );

    // The same blast geometry for all three. `smash_stage_room` makes this
    // structural; the check still catches a future stage built by hand with
    // the public `RoomSpec::new` instead of the builder.
    for (name, other) in [("platforms", &platforms), ("narrow", &narrow)] {
        assert_eq!(
            flat.geometry().0.edges.side,
            other.geometry().0.edges.side,
            "{name} moved the side blast line, so it cannot be compared with flat"
        );
        assert_eq!(
            flat.geometry().0.edges.fall,
            other.geometry().0.edges.fall,
            "{name} moved the fall blast line, so it cannot be compared with flat"
        );
    }

    // The default is still the stage recorded measurements used.
    assert_eq!(Stage::default(), Stage::of(&crate::smash_pack::PACK.prepared(), crate::SMASH_STAGE_ROOM_ID));
}

/// The stages the select screen offers, their labels and their order are the
/// pack's `smash_stages.ron`, and the prepared match holds each of them.
#[test]
fn the_offered_stages_are_the_stages_file() {
    let offered = crate::stages::smash_stages_of(crate::smash_pack::PACK.prepared()).offered.clone();
    assert_eq!(
        crate::SmashStageChoice::all(&crate::smash_pack::PACK.prepared()).iter().map(|stage| stage.room_id().to_string()).collect::<Vec<_>>(),
        offered,
        "the select screen does not offer the file's `offered` list in its order"
    );
    for stage in crate::SmashStageChoice::all(&crate::smash_pack::PACK.prepared()) {
        assert_eq!(stage.label(&crate::smash_pack::PACK.prepared()), crate::stages::smash_stages_of(crate::smash_pack::PACK.prepared()).stages[stage.room_id()].label);
        let blocks = |world: &crate::ae::World| {
            world.blocks.iter().map(|block| (block.name.clone(), block.aabb.min, block.aabb.max)).collect::<Vec<_>>()
        };
        let prepared = prepared_world_for(stage);
        assert_eq!(
            blocks(&prepared.geometry().0),
            blocks(&crate::smash_stage_room(&crate::smash_pack::PACK.prepared(), stage.room_id()).world),
            "the match prepared for `{}` does not start on its row",
            stage.room_id()
        );
    }

    // A stage the file adds and offers: `smashs_stages_are_its_pack_file`.
}

/// The stocks button offers the rules' `stock_choices`, in their order, and
/// the match's own count (`stocks` in match_rules.ron) is one of them: the
/// button starts there.
#[test]
fn the_stock_choices_are_the_rules_file() {
    let offered = &crate::rules::smash_rules_of(crate::smash_pack::PACK.prepared()).stock_choices;
    assert_eq!(
        crate::SmashStockChoice::all(&crate::smash_pack::PACK.prepared()).iter().map(|choice| choice.count()).collect::<Vec<_>>(),
        *offered,
        "the stocks button does not offer the rules' `stock_choices` in their order"
    );
    assert!(
        offered.contains(&crate::starting_stocks(&crate::smash_pack::PACK.prepared())),
        "match_rules.ron starts a match on {} stocks, which `stock_choices` {offered:?} does not offer",
        crate::starting_stocks(&crate::smash_pack::PACK.prepared())
    );
    assert_eq!(crate::SmashStockChoice::default().count(), crate::starting_stocks(&crate::smash_pack::PACK.prepared()));
    // A lap of the button visits each count once and comes back.
    let mut walk = crate::SmashStockChoice::default();
    let mut seen = Vec::new();
    for _ in 0..offered.len() {
        seen.push(walk.count());
        walk = walk.next(&crate::smash_pack::PACK.prepared());
    }
    assert_eq!(walk, crate::SmashStockChoice::default(), "the stocks button does not come back after a lap");
    seen.sort();
    let mut sorted = offered.clone();
    sorted.sort();
    assert_eq!(seen, sorted, "the stocks button cannot reach every count");
}

/// The clock button offers the rules' `clock_choices_seconds`, and the match's
/// own clock (`time_limit_ticks` in match_rules.ron) is one of them: the button
/// starts there, and its default sets exactly that clock.
#[test]
fn the_clock_choices_are_the_rules_file() {
    let offered = &crate::rules::smash_rules_of(crate::smash_pack::PACK.prepared()).clock_choices_seconds;
    assert_eq!(crate::SmashClockChoice::all(&crate::smash_pack::PACK.prepared()).iter().map(|choice| choice.seconds()).collect::<Vec<_>>(), *offered);
    assert_eq!(crate::SmashClockChoice::default().ticks(), crate::smash_time_limit_ticks(&crate::smash_pack::PACK.prepared()));
    assert!(offered.contains(&crate::SmashClockChoice::default().seconds()), "{offered:?} does not offer match_rules.ron's clock");
    assert_eq!(crate::SmashClockChoice::of(&crate::smash_pack::PACK.prepared(), 480).label(), "8:00");
    let mut walk = crate::SmashClockChoice::default();
    for _ in 0..offered.len() {
        walk = walk.next(&crate::smash_pack::PACK.prepared());
    }
    assert_eq!(walk, crate::SmashClockChoice::default(), "the clock button does not come back after a lap");
}

#[test]
fn every_stage_is_reachable_by_the_cycle_and_names_itself_uniquely() {
    use std::collections::BTreeSet;

    let all = crate::SmashStageChoice::all(&crate::smash_pack::PACK.prepared());
    assert!(all.len() >= 3, "the stage-breadth checkpoint wants several");

    // Distinct labels, or `--stage <name>` is ambiguous; distinct room ids,
    // or two stages are the same room.
    let labels: BTreeSet<String> =
        all.iter().map(|s| s.label(&crate::smash_pack::PACK.prepared()).to_ascii_lowercase()).collect();
    assert_eq!(labels.len(), all.len(), "two stages share a label: {labels:?}");
    let rooms: BTreeSet<&str> = all.iter().map(|s| s.room_id()).collect();
    assert_eq!(rooms.len(), all.len(), "two stages share a room id: {rooms:?}");

    // Walking `next()` from the default visits every stage and comes back,
    // as the select screen's single button does.
    let mut seen = BTreeSet::new();
    let mut walk = crate::SmashStageChoice::default();
    for _ in 0..all.len() {
        seen.insert(walk.room_id());
        walk = walk.next(&crate::smash_pack::PACK.prepared());
    }
    assert_eq!(
        walk,
        crate::SmashStageChoice::default(),
        "the cycle does not return to its start after one lap"
    );
    assert_eq!(seen, rooms, "the button cannot reach every authored stage");
}

/// The prepared source carries the stage, not a default room.
///
/// A closure that returns the wrong room fails nowhere: the player just lands
/// in another level.
#[test]
fn the_prepared_session_is_the_smash_stage() {
    let prepared = prepared_world_for(crate::SmashStageChoice::default());
    assert_eq!(
        prepared.starting_character().character_id.as_str(),
        SMASH_CHARACTER_ID
    );
    assert_eq!(
        prepared.geometry().0.blocks.len(),
        1,
        "the prepared geometry is not the one-platform stage"
    );
    assert_eq!(
        prepared.geometry().0.edges.side,
        Some(crate::stages::smash_stages_of(crate::smash_pack::PACK.prepared()).blast.side),
        "the prepared geometry lost the stage's blast margins, so a fighter \
         knocked off would drift instead of dying"
    );
}

/// The match declares what 100% means, so a crossover fighter cannot bring its
/// own.
///
/// A character with no vitals gets a one-hit pool. Under `DeathPolicy::
/// Unbounded` it never kills, so only the percent is wrong (a 140-damage hit
/// read 14000%). A per-character fix missed fighters from other games (Mary-O
/// and Sanic author `max_health: 1`). So this asserts on the roster; the
/// character-side write is deleted.
#[test]
fn the_match_declares_the_pool_every_fighters_percent_is_read_against() {
    let mut roster = ambition_platformer2d::actor::MatchParticipantRoster::of(["mary_o", "sanic"]);
    apply_smash_match_rules(&crate::smash_pack::PACK.prepared(), &mut roster, starting_stocks(&crate::smash_pack::PACK.prepared()));
    assert_eq!(
        roster.rules.health_pool,
        Some(smash_percent_reference(&crate::smash_pack::PACK.prepared())),
        "a stocks match that does not declare its own pool reads each seat's \
         percent against whatever that character's HOME GAME authored"
    );
    // The reference makes percent comparable across characters; one would
    // make every hit read in the thousands.
    assert!(
        smash_percent_reference(&crate::smash_pack::PACK.prepared()) >= 50,
        "a percent reference of {} makes a single hit \
         read in the hundreds, which is the 14000% bug in a smaller hat",
        smash_percent_reference(&crate::smash_pack::PACK.prepared())
    );
}

/// The catalog the demo registers: the one its pack compiled.
fn shipped_catalog() -> ambition_platformer2d::characters::actor::character_catalog::CharacterCatalog {
    use ambition_platformer2d::characters::actor::character_catalog::{lowered_catalog, CharacterCatalog};
    CharacterCatalog::from_data(
        lowered_catalog(&crate::smash_pack::PACK.prepared())
            .expect("the smash pack states its cast")
            .clone(),
    )
}

/// The CPU card's levels are published policies, and a card nobody touched
/// plays at the level the stage's own `duelist` policy does.
#[test]
fn the_cpu_level_button_offers_published_levels_starting_on_the_duelist() {
    let catalog = shipped_catalog();
    let profiles = &catalog.data().autonomous_profiles;
    let rules = crate::rules::smash_rules_of(crate::smash_pack::PACK.prepared());
    for level in &rules.cpu_levels {
        let key = format!("{SMASH_DUELIST_BRAIN}_l{level}");
        let profile = profiles
            .get(&key)
            .unwrap_or_else(|| panic!("the level button offers {level}, and no policy publishes `{key}`"));
        assert_eq!(profile.fighter_level, *level, "`{key}` publishes another level");
    }
    for dummy in &rules.dummies {
        assert!(profiles.contains_key(&dummy.policy), "the button offers `{}`, which no policy publishes", dummy.policy);
    }
    let duelist = profiles.get(SMASH_DUELIST_BRAIN).expect("the stage publishes its CPU policy");
    assert_eq!(
        rules.default_cpu_level, duelist.fighter_level,
        "a fresh CPU card plays at a level the stage's own CPU does not"
    );
}

/// Every difficulty this demo can ask for is a published policy.
///
/// `smash_roster_at_levels` builds `duelist_l{level}` keys that must resolve as
/// `autonomous_profiles`. On a miss, `seat_brain_profile` finds nothing and
/// preparation refuses the seat loudly.
#[test]
fn every_authored_difficulty_is_a_published_controller_policy() {
    let catalog = shipped_catalog();
    let profiles = &catalog.data().autonomous_profiles;
    for level in [1u8, 3, 5, 6, 9] {
        let key = format!("{SMASH_DUELIST_BRAIN}_l{level}");
        let profile = profiles.get(&key).unwrap_or_else(|| {
            panic!(
                "`smash_roster_at_levels` builds the key `{key}`, and no policy \
                 publishes it — that seat is refused. Published: {:?}",
                profiles.keys().collect::<Vec<_>>()
            )
        });
        assert_eq!(
            profile.fighter_level, level,
            "`{key}` publishes level {} — the ladder was the ONLY thing the \
             six deleted archetype rows differed in, so getting it wrong \
             loses the entire content of that deletion",
            profile.fighter_level
        );
        assert_eq!(
            profile.template,
            ambition_platformer2d::characters::brain::CharacterBrainTemplate::Fighter,
            "`{key}` is not a Fighter, so this seat is not a fighter"
        );
    }
    // And the unlevelled name the default seats use.
    assert!(
        profiles.contains_key(SMASH_DUELIST_BRAIN),
        "the bare `duelist` policy is gone, so an ordinary CPU seat is refused"
    );
}

/// The `duelist` preset resolves to the fighter brain. An unresolved preset
/// stands still, which looks the same as a brain that was never installed.
#[test]
fn the_duelist_preset_is_a_fighter_brain() {
    let catalog = shipped_catalog();
    assert!(
        catalog.has_brain_preset("duelist"),
        "the catalog does not know the `duelist` preset at all, so every \
         fighter asking for it silently stands still"
    );
    let brain = ambition_platformer2d::character::build_brain_from_preset(&(catalog),
            "duelist",
            &ambition_platformer2d::character::BrainBuildContext::at(
                0.0,
            ),
        )
        .expect("the `duelist` preset builds a brain");
    assert_eq!(
        brain.label(),
        "fighter",
        "`duelist` resolved to `{}` — a preset that does not resolve falls \
         back to standing still, and a fighter that stands still looks \
         exactly like one with no brain at all",
        brain.label()
    );
}

/// Every verdict has words, and the winner's are a name, not a side label,
/// when the caller can resolve one.
#[test]
fn every_ending_has_its_own_words() {
    use ambition_platformer2d::actor::MatchVerdict;
    // The words are the pack's (`smash_text.ron`); the code chooses the line
    // and fills its name.
    let text = crate::text::smash_text_of(crate::smash_pack::PACK.prepared());
    let seat = MatchVerdict::Winner("seat 2".to_string());
    assert_eq!(
        victory_banner(&crate::smash_pack::PACK.prepared(), &seat, Some("Robot v3")),
        text.fill("banner.winner", &[("name", &"Robot v3")]),
        "the card printed the SIDE when a name was available, which is what \
         Jon was looking at when he asked about `seat 2 wins`"
    );
    assert_eq!(
        victory_banner(&crate::smash_pack::PACK.prepared(), &seat, None),
        text.fill("banner.winner", &[("name", &"seat 2")]),
        "with no name resolved, the side is the honest answer"
    );
    assert!(victory_banner(&crate::smash_pack::PACK.prepared(), &seat, Some("Robot v3")).contains("Robot v3"), "the shipped card does not name the winner");
    assert_eq!(victory_banner(&crate::smash_pack::PACK.prepared(), &MatchVerdict::Draw, None), text.line("banner.draw"));
    assert_eq!(victory_banner(&crate::smash_pack::PACK.prepared(), &MatchVerdict::NoContest, None), text.line("banner.no_contest"));
    assert_ne!(text.line("banner.draw"), text.line("banner.no_contest"), "a draw and a no contest read the same");
}

/// Walking off the respawn platform ends the protection, as in Smash.
///
/// The sibling below pins that the block does not follow the body. This pins
/// that a platform you stepped off does not stay for the whole grace window.
#[test]
fn walking_off_the_respawn_platform_ends_the_protection() {
    use ambition_platformer2d::world::collision::MovingPlatformSet;

    let mut app = bevy::prelude::App::new();
    ambition_platformer2d::session::insert_live_room_component(app.world_mut(), MovingPlatformSet::default());
    use bevy::prelude::IntoScheduleConfigs as _;
    hears_and_sees_effects(&mut app);
    app.add_systems(
        bevy::prelude::Update,
        (
            hold_the_respawn_platforms,
            leaving_the_platform_spends_the_respawn_protection,
        )
            .chain(),
    );
    let fighter = app
        .world_mut()
        .spawn((
            ambition_platformer2d::actor::MatchSeat(1),
            ambition_platformer2d::engine_core::BodyKinematics {
                pos: Vec2::new(120.0, 40.0),
                ..Default::default()
            },
            ambition_platformer2d::actor::RespawnGrace {
                remaining: crate::stages::smash_stages_of(crate::smash_pack::PACK.prepared()).respawn.protection_seconds,
            },
        ))
        .id();

    app.update();
    assert!(
        app.world()
            .entity(fighter)
            .contains::<ambition_platformer2d::actor::RespawnGrace>(),
        "precondition: standing on the platform keeps the grant",
    );

    // A step just past the half-width, the boundary the rule is about.
    // Moving 200px would pass even for a "leave the stage" rule.
    app.world_mut()
        .entity_mut(fighter)
        .get_mut::<ambition_platformer2d::engine_core::BodyKinematics>()
        .unwrap()
        .pos = Vec2::new(120.0 + crate::respawn_platform_size(&crate::smash_pack::PACK.prepared()).x * 0.5 + 1.0, 40.0);
    app.update();

    assert!(
        !app.world()
            .entity(fighter)
            .contains::<ambition_platformer2d::actor::RespawnGrace>(),
        "a fighter that walked off its respawn platform keeps the protection, so \
         the platform stays in play for the whole window — which is what 'the \
         platform moves with you' looks like from the outside",
    );
}

/// The control arm: falling toward the platform is not leaving it. The rule
/// is horizontal, so the grant survives the fall it exists to protect.
#[test]
fn falling_toward_the_respawn_platform_keeps_the_protection() {
    use ambition_platformer2d::world::collision::MovingPlatformSet;

    let mut app = bevy::prelude::App::new();
    ambition_platformer2d::session::insert_live_room_component(app.world_mut(), MovingPlatformSet::default());
    use bevy::prelude::IntoScheduleConfigs as _;
    hears_and_sees_effects(&mut app);
    app.add_systems(
        bevy::prelude::Update,
        (
            hold_the_respawn_platforms,
            leaving_the_platform_spends_the_respawn_protection,
        )
            .chain(),
    );
    let fighter = app
        .world_mut()
        .spawn((
            ambition_platformer2d::actor::MatchSeat(1),
            ambition_platformer2d::engine_core::BodyKinematics {
                pos: Vec2::new(120.0, 40.0),
                ..Default::default()
            },
            ambition_platformer2d::actor::RespawnGrace {
                remaining: crate::stages::smash_stages_of(crate::smash_pack::PACK.prepared()).respawn.protection_seconds,
            },
        ))
        .id();
    app.update();

    // Straight down a long way, same column.
    app.world_mut()
        .entity_mut(fighter)
        .get_mut::<ambition_platformer2d::engine_core::BodyKinematics>()
        .unwrap()
        .pos = Vec2::new(120.0, 400.0);
    app.update();

    assert!(
        app.world()
            .entity(fighter)
            .contains::<ambition_platformer2d::actor::RespawnGrace>(),
        "descending onto your own platform is not leaving it",
    );
}

/// The respawn platform stays where it was placed.
///
/// If its centre followed `kin.pos`, a brain's distance to the edge would be a
/// constant 48px and it would veto every verb (`D-BRAIN-PLATFORM-FLOOR`). A
/// respawn platform is somewhere you leave.
#[test]
fn the_respawn_platform_stays_where_it_was_placed() {
    use ambition_platformer2d::world::collision::MovingPlatformSet;

    let mut app = bevy::prelude::App::new();
    ambition_platformer2d::session::insert_live_room_component(app.world_mut(), MovingPlatformSet::default());
    hears_and_sees_effects(&mut app);
    app.add_systems(bevy::prelude::Update, hold_the_respawn_platforms);
    let fighter = app
        .world_mut()
        .spawn((
            ambition_platformer2d::actor::MatchSeat(1),
            ambition_platformer2d::engine_core::BodyKinematics {
                pos: Vec2::new(120.0, 40.0),
                ..Default::default()
            },
            ambition_platformer2d::actor::RespawnGrace {
                remaining: crate::stages::smash_stages_of(crate::smash_pack::PACK.prepared()).respawn.protection_seconds,
            },
        ))
        .id();

    app.update();
    let placed = ambition_platformer2d::session::sole_live_room_component::<MovingPlatformSet>(app.world()).expect("the live room has moving platforms").0[0].pos;

    // The fighter walks off it.
    app.world_mut()
        .entity_mut(fighter)
        .get_mut::<ambition_platformer2d::engine_core::BodyKinematics>()
        .unwrap()
        .pos = Vec2::new(320.0, 40.0);
    app.update();

    let set = ambition_platformer2d::session::sole_live_room_component::<MovingPlatformSet>(app.world()).expect("the live room has moving platforms");
    assert_eq!(set.0.len(), 1, "the platform vanished or was duplicated");
    assert_eq!(
        set.0[0].pos, placed,
        "the platform followed the fighter 200px. A floor defined as `wherever \
         I am` can never be walked off, and every ledge question asked against \
         it answers the same thing forever"
    );
}

/// The platformed stage has three one-way tiers above its solid floor.
///
/// The sign matters: `y` grows downward, so a tier above the stage has a
/// smaller `y`. Backwards, the tiers are buried and invisible in the floor.
#[test]
fn the_platform_stage_puts_three_one_way_tiers_above_its_solid_floor() {
    use ambition_platformer2d::engine_core::BlockKind;

    let stage = crate::smash_platform_stage(&crate::smash_pack::PACK.prepared());
    let blocks = &stage.world.blocks;

    let solid: Vec<_> = blocks
        .iter()
        .filter(|b| matches!(b.kind, BlockKind::Solid { .. }))
        .collect();
    let one_way: Vec<_> = blocks
        .iter()
        .filter(|b| matches!(b.kind, BlockKind::OneWay))
        .collect();
    assert_eq!(solid.len(), 1, "the main stage surface is one solid block");
    assert_eq!(one_way.len(), 3, "three drop-through tiers");

    let floor_top = solid[0].aabb.min.y;
    for tier in &one_way {
        assert!(
            tier.aabb.max.y < floor_top,
            "tier `{}` is at y {}..{}, not ABOVE the floor at {floor_top} — y \
             grows downward, so a platform above the stage has the SMALLER y",
            tier.name,
            tier.aabb.min.y,
            tier.aabb.max.y
        );
    }

    // The original stage is untouched: one solid block, no tiers.
    let flat = crate::smash_stage(&crate::smash_pack::PACK.prepared());
    assert_eq!(flat.world.blocks.len(), 1);
    assert!(!flat
        .world
        .blocks
        .iter()
        .any(|b| matches!(b.kind, BlockKind::OneWay)));
}

/// Every tier is reachable.
///
/// The single-jump apex is 88.2px and the ceiling (an air jump at the apex)
/// is 148.3px. A platform nobody can reach fails no assertion and renders
/// fine. Recomputed from the engine's constants, so retuning gravity or jump
/// speed breaks this.
#[test]
fn the_tiers_sit_inside_the_fighters_measured_jump_arc() {
    use ambition_platformer2d::engine_core::{DOUBLE_JUMP_SPEED, GRAVITY, JUMP_SPEED};

    // The engine's own formula, from `FighterBodyAuthoring::jump_speed`.
    let apex = |v: f32| v * v / (2.0 * GRAVITY);
    let single = apex(JUMP_SPEED);
    let with_air_jump = single + apex(DOUBLE_JUMP_SPEED);

    // Each tier's rise is from the floor's top to the tier's top, as the
    // pack's `smash_stages.ron` places them.
    let stage = crate::smash_platform_stage(&crate::smash_pack::PACK.prepared());
    let floor_top = stage.world.blocks[0].aabb.min.y;
    let rises: Vec<f32> = stage.world.blocks.iter().skip(1).map(|tier| floor_top - tier.aabb.min.y).collect();
    let low = rises.iter().copied().fold(f32::INFINITY, f32::min);
    let high = rises.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    assert_eq!(rises.len(), 3, "the platformed stage has three tiers");

    assert!(
        low < single,
        "the low tier at {low}px is above the {single:.1}px single-jump apex, so \
         reaching it needs an air jump — that is the TOP tier's job"
    );
    assert!(
        high > single,
        "the top tier at {high}px is inside a single jump, so the two tiers ask the \
         same question of the player"
    );
    assert!(
        high < with_air_jump,
        "the top tier at {high}px is above the {with_air_jump:.1}px ceiling — it is \
         scenery, not a platform"
    );
}

/// Every track Smash's code names is one its pack declares. A track the pack
/// does not declare is silence. The stage plays the registry's default, which
/// admission refuses when the registry does not declare it.
#[test]
fn every_track_its_code_names_is_declared_by_its_pack() {
    let audio = crate::smash_pack::PACK.audio(crate::SMASH_EXPERIENCE);
    let music = audio.music().expect("the pack states its music");
    assert!(
        music.track(crate::SMASH_SELECT_TRACK).is_some(),
        "Smash plays `{}` over its select screen and its pack does not declare it",
        crate::SMASH_SELECT_TRACK
    );
    let rules = crate::rules::smash_rules_of(crate::smash_pack::PACK.prepared());
    for id in std::iter::once(&rules.winner_music.anyone).chain(rules.winner_music.fighters.values()) {
        assert!(music.track(id).is_some_and(|track| track.one_shot), "`{id}` is not a one-shot track of the pack");
    }
}

/// Smash's match rules are its `assets/data/match_rules.ron`, read when the
/// pack compiles: every roster carries what the file says, and an edit to the
/// file is a different rule with no Rust build.
#[test]
fn smashs_match_rules_are_its_match_rules_file() {
    use ambition_platformer2d::content::EmbeddedPack;
    use ambition_platformer2d::versus_match::match_rules::{lowered_match_rules, MATCH_RULES_SCHEMA};

    let authored = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/data/match_rules.ron"))
        .expect("Smash's match rules file is readable");
    let root = std::env::temp_dir().join(format!("smash_match_rules_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("data")).unwrap();
    std::fs::write(
        root.join("pack.ron"),
        format!(
            r#"(id: "smash_match_rules_probe", version: "0.1.0", namespace: "probe", requires: [],
                sources: [(path: "data/match_rules.ron", schema: "{MATCH_RULES_SCHEMA}", version: 1)])"#
        ),
    )
    .unwrap();
    let rules_of = |text: &str| {
        std::fs::write(root.join("data/match_rules.ron"), text).unwrap();
        let pack = EmbeddedPack::rooted(Box::leak(root.display().to_string().into_boxed_str()), None);
        let prepared = pack.compile().unwrap_or_else(|failure| panic!("{}", failure.render()));
        *lowered_match_rules(&prepared).expect("the probe pack lowers match rules")
    };

    let played = rules_of(&authored);
    assert_eq!(played, crate::smash_match_rules(&crate::smash_pack::PACK.prepared()), "the game reads the file");
    let roster = crate::smash_roster(&crate::smash_pack::PACK.prepared(), ["smash_duelist_a", "smash_duelist_b"]);
    assert_eq!(roster.rules.body, played.body, "a roster carries the file's fighter body");
    assert_eq!(roster.rules.time_limit_ticks, played.time_limit_ticks, "and its clock");

    let turnaround = "turnaround_time: 0.05,";
    assert_eq!(authored.matches(turnaround).count(), 1, "the probe edits one line of the file");
    let edited = rules_of(&authored.replace(turnaround, "turnaround_time: 0.1,"));
    assert_eq!(edited.body.map(|body| body.turnaround_time), Some(0.1));
    let _ = std::fs::remove_dir_all(&root);
}

/// ⭐ Every schema of the demo's pack takes part in its live reload: a host
/// that composes the demo watches the pack, and each schema is read where it
/// is used or stated again at the publication. A schema added to the pack
/// with neither is named here, before its edit is refused at run time.
#[test]
fn every_schema_of_the_pack_reloads_between_sessions() {
    use bevy::prelude::*;
    let mut app = App::new();
    app.add_plugins(ambition_platformer2d::game_shell::MinimalShellPlugins);
    app.add_plugins(ambition_platformer2d::load::AmbitionLoadPlugin);
    app.add_plugins(crate::SmashExperiencePlugin);
    let unwatched = app
        .world()
        .resource::<ambition_platformer2d::content::live_reload::EmbeddedPackWatches>()
        .unwatched(&crate::smash_pack::PACK);
    assert!(unwatched.is_empty(), "these schemas cost a restart: {unwatched:?}");
}

/// SD-02: a fighter that loses a stock comes back with its own air jumps, not
/// the engine's default. Three fighters author 0, 1 and 3 air jumps, spend
/// them, and respawn.
#[test]
fn a_respawn_gives_each_fighter_its_own_air_jumps() {
    use ambition_platformer2d::engine_core as ae;
    use ambition_platformer2d::platformer::lifecycle::{insert_live_room_component, InRoomInstance, LiveRoomInstance};

    let mut app = bevy::prelude::App::new();
    app.add_message::<ambition_platformer2d::actor::FighterRespawnDue>();
    app.add_systems(bevy::prelude::Update, place_respawning_fighters);
    insert_live_room_component(app.world_mut(), ae::RoomGeometry(smash_stage(&crate::smash_pack::PACK.prepared()).world.clone()));
    let mut abilities = ae::AbilitySet::basic();
    abilities.double_jump = true;
    let fighters: Vec<(u8, bevy::prelude::Entity)> = [0_u8, 1, 3]
        .into_iter()
        .enumerate()
        .map(|(seat, air_jumps)| {
            let mut params = ae::AxisSweptParams::default();
            params.locomotion.air_jumps = air_jumps;
            let body = app
                .world_mut()
                .spawn((
                    (
                        ae::BodyAbilities { abilities },
                        ae::BodyKinematics::default(),
                        ae::BodyBaseSize::default(),
                        ae::BodyGroundState::default(),
                        ae::BodyWallState::default(),
                        ae::BodyJumpState::fresh(0),
                        ae::BodyDashState::default(),
                        ae::BodyFlightState::default(),
                    ),
                    (
                        ae::BodyBlinkState::default(),
                        ae::BodyLedgeState::default(),
                        ae::BodyDodgeState::default(),
                        ae::BodyShieldState::default(),
                        ae::BodyModeState::default(),
                        ae::BodyEnvironmentContact::default(),
                        ae::BodyActionBuffer::default(),
                        ae::BodyRestartLatch::default(),
                    ),
                    ambition_platformer2d::actor::MotionModel::axis_swept(params),
                    ambition_platformer2d::actor::MatchSeat(seat),
                    InRoomInstance(LiveRoomInstance::ACTIVATION),
                    // Every seeded body carries its reactions; the respawn clears them.
                    ambition_platformer2d::characters::actor::BodyCombat::default(),
                ))
                .id();
            (air_jumps, body)
        })
        .collect();
    for (_, body) in &fighters {
        app.world_mut().write_message(ambition_platformer2d::actor::FighterRespawnDue { body: *body });
    }
    app.update();
    for (air_jumps, body) in fighters {
        assert_eq!(
            app.world().get::<ae::BodyJumpState>(body).expect("a fighter").air_jumps_available,
            air_jumps,
            "a fighter authored with {air_jumps} air jumps comes back with them"
        );
    }
}

/// SD-03: time spent paused does not count toward the result delay. The
/// winner card stays up while the game is paused for longer than the delay;
/// once it resumes, the stage returns to select after the delay.
#[test]
fn a_paused_result_card_waits_for_the_game() {
    use ambition_platformer2d::game_shell::{
        ActiveShellExperience, ShellActivationId, ShellCommand, ShellExperienceId, ShellRouteId, ShellRouter,
    };
    use ambition_platformer2d::platformer::schedule::GameMode;
    use bevy::prelude::*;

    let mut app = App::new();
    app.add_plugins(bevy::state::app::StatesPlugin).init_state::<GameMode>();
    app.init_resource::<ambition_platformer2d::presentation::HudReadouts>()
        .init_resource::<ShellRouter>()
        .init_resource::<Time>()
        .add_message::<ShellCommand>();
    app.world_mut().resource_mut::<ShellRouter>().active = Some(ActiveShellExperience {
        activation_id: ShellActivationId(1),
        route_id: ShellRouteId::new(SMASH_GAMEPLAY_ROUTE),
        experience_id: ShellExperienceId::new(SMASH_EXPERIENCE),
        parameters: Default::default(),
        load_authorization: None,
        prepared_session: None,
    });
    let active = ambition_platformer2d::versus_match::ActiveMatch::for_test(2);
    let mut settled = ambition_platformer2d::versus_match::StocksMatchSettled::default();
    settled.settle(&active, ambition_platformer2d::actor::MatchVerdict::Winner("seat 1".to_string()));
    app.insert_resource(active).insert_resource(settled);
    app.add_systems(Update, return_to_the_select_screen_when_the_match_ends);
    let delay = crate::rules::smash_rules_of(crate::smash_pack::PACK.prepared()).return_to_select_seconds;
    let step = |app: &mut App, seconds: f32| {
        app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f32(seconds));
        app.update();
    };
    let gone_to_select = |app: &mut App| {
        let messages = app.world().resource::<Messages<ShellCommand>>();
        messages.get_cursor().read(messages).any(|command| matches!(command, ShellCommand::GoTo(route) if route.as_str() == SMASH_SELECT_ROUTE))
    };
    // The card arms on the first frame.
    step(&mut app, 0.0);
    app.world_mut().resource_mut::<NextState<GameMode>>().set(GameMode::Paused);
    for _ in 0..4 {
        step(&mut app, delay);
    }
    assert!(!gone_to_select(&mut app), "paused for four delays, the stage stays on its result card");
    app.world_mut().resource_mut::<NextState<GameMode>>().set(GameMode::Playing);
    step(&mut app, delay * 0.5);
    assert!(!gone_to_select(&mut app), "half the delay after the pause, the card is still up");
    step(&mut app, delay * 0.6);
    assert!(gone_to_select(&mut app), "the whole unpaused delay later, the stage goes back to select");
}

/// The channels the respawn platform's light and sound go out on.
fn hears_and_sees_effects(app: &mut bevy::prelude::App) {
    app.add_message::<ambition_platformer2d::sfx::OwnedSfxMessage>();
    app.add_message::<ambition_platformer2d::vfx::vfx::VfxInRoom>();
}
