//! D207 end-to-end: the admiral calls a burning flying shark and rides it.
//!
//! ⛔ IN THE SHIPPED COMPOSITION, not the demo shell. Same reason the goblin/PCA
//! census gives: the demo shell's catalog carries George and two stand-ins, so
//! `npc_pirate_admiral` cannot be seated there and a rig that tried would
//! measure an empty stage.

use ambition_platformer2d::sim::{ControlButton, ControlButtons};
use ambition_platformer2d::game_shell::{ShellCommand, ShellRouteId};

#[test]
#[ignore = "bounded live check of the authored Admiral recovery"]
fn the_admiral_cpu_regains_stage_support_after_a_ride() {
    use ambition_platformer2d::actor::FighterStocks;
    use ambition_platformer2d::characters::brain::fighter::data::SustainedRecovery;
    use ambition_platformer2d::characters::brain::{Brain, StateMachineCfg};
    use ambition_platformer2d::characters::control::ActorControl;
    use ambition_platformer2d::engine_core::{self as ae, AabbExt};
    use ambition_platformer2d::mount::{DismountReason, RideLease, RiderDismounted, RidingOn};
    use bevy::ecs::message::MessageCursor;
    use bevy::prelude::Messages;

    let pack = ambition_demo_smash::smash_pack::PACK.prepared();
    let stage = ambition_demo_smash::smash_stage(&pack);
    let floor = stage.world.blocks.iter().max_by(|a, b| a.aabb.width().total_cmp(&b.aabb.width()))
        .expect("the stage has a main platform").aabb;
    let admiral = ambition_demo_smash::SMASH_SHARK_RIDER;
    for (edge, outward, shorten_lease) in [(floor.min.x, -1.0, false), (floor.max.x, 1.0, false), (floor.min.x, -1.0, true)] {
        let mut app = crate::common::smash::live_round(ambition_demo_smash::smash_roster(&pack, [admiral, admiral]));
        let cpu = crate::common::smash::seat(&mut app, 1);
        let stocks = app.world().get::<FighterStocks>(cpu).unwrap().remaining;
        {
            let mut kin = app.world_mut().get_mut::<ae::BodyKinematics>(cpu).unwrap();
            kin.pos = ae::Vec2::new(edge + outward * 300.0, floor.min.y + 220.0);
            kin.vel = ae::Vec2::ZERO;
            kin.facing = -outward;
        }
        app.world_mut().get_mut::<ae::BodyGroundState>(cpu).unwrap().invalidate();

        let mut boarded = false;
        let mut steered = false;
        let mut shortened = false;
        let mut drifted_home = false;
        let mut landing_ticks = 0;
        let mut grounded = false;
        let mut resumed = false;
        let mut dismounts = Vec::new();
        let mut cursor = MessageCursor::<RiderDismounted>::default();
        for _ in 0..600 {
            app.update();
            let world = app.world();
            dismounts.extend(cursor.read(world.resource::<Messages<RiderDismounted>>())
                .filter(|event| event.rider == cpu).map(|event| event.reason));
            assert_eq!(world.get::<FighterStocks>(cpu).unwrap().remaining, stocks,
                "edge {edge}, short lease {shorten_lease}, boarded {boarded}, steered {steered}, dismounts {dismounts:?}");

            let kin = world.get::<ae::BodyKinematics>(cpu).unwrap();
            let feet = kin.aabb().bottom();
            let control = &world.get::<ActorControl>(cpu).unwrap().0;
            let on_ground = world.get::<ae::BodyGroundState>(cpu).unwrap().on_ground;
            let over_stage = kin.pos.x > floor.min.x && kin.pos.x < floor.max.x;
            if world.get::<RidingOn>(cpu).is_some() {
                boarded = true;
                steered |= control.velocity_target.vec().length_squared() > 0.0;
                let outside = (kin.pos.x - edge) * outward;
                if shorten_lease && !shortened && steered
                    && outside > 0.0 && outside < kin.size().x * 0.5
                    && feet < floor.min.y - kin.size().y * 0.5 {
                    let mut lease = app.world_mut().get_mut::<RideLease>(cpu).unwrap();
                    assert!(lease.remaining > 0.5, "the lease was about to expire on its own");
                    lease.remaining = f32::EPSILON;
                    shortened = true;
                }
                continue;
            }
            if !dismounts.is_empty() && !grounded && !on_ground {
                landing_ticks += 1;
                // The dismount can occur after the brain tick.
                if landing_ticks > 1 {
                    assert!(matches!(world.get::<Brain>(cpu), Some(Brain::StateMachine(
                        StateMachineCfg::Fighter { state, .. }))
                        if matches!(state.sustained_recovery, Some(SustainedRecovery::Released { .. }))),
                        "edge {edge}, short lease {shorten_lease}: recovery ended before stage contact");
                    assert!(!(control.melee_pressed() || control.special_pressed()
                        || control.jump_pressed() || control.burst_pressed()));
                }
            }
            if shortened && !over_stage && !on_ground {
                drifted_home |= control.locomotion.x * outward < 0.0;
            }
            if boarded && over_stage && (feet - floor.min.y).abs() < 2.0 && on_ground {
                grounded = true;
            }
            if grounded && matches!(world.get::<Brain>(cpu), Some(Brain::StateMachine(
                StateMachineCfg::Fighter { state, .. })) if state.sustained_recovery.is_none())
                && (control.locomotion.x.abs() > f32::EPSILON || control.melee_pressed() || control.special_pressed()) {
                resumed = true;
                break;
            }
        }
        assert!(boarded && steered && landing_ticks > 1 && grounded && resumed && (!shorten_lease || shortened && drifted_home),
            "edge {edge}, short lease {shorten_lease}, shortened {shortened}, boarded {boarded}, steered {steered}, drifted home {drifted_home}, landing ticks {landing_ticks}, grounded {grounded}, resumed {resumed}, dismounts {dismounts:?}");
        assert_eq!(dismounts, [DismountReason::LeaseExpired]);
    }
}

/// ⭐⭐ A SUMMON'S DEATH IS NOT WRITTEN DOWN — the bug Jon hit in play, and the
/// only one in this file that a fresh save cannot reproduce.
///
/// ⛔⛔ WHAT WENT WRONG. A summoned body inherits its character's
/// `RespawnPolicy`, which DEFAULTS to `DeadStaysDead`: on death, set the save
/// flag `enemy_<id>_dead` forever. That is a sentence about a PLACEMENT — one
/// authored actor, in one room, that the player killed. A summon has no room, is
/// built fresh on every press, and every instance shares ONE `config.id`. So the
/// first recovery shark that ever died wrote `enemy_smash_ride_shark_dead`, and
/// the save mirror of the day — which ran EVERY SIM TICK, not on load — zeroed
/// the pool of every shark summoned afterwards on its first tick.
///
/// ⛔⛔ AND IT IS INVISIBLE FROM THE LOG. Nothing hit the shark, so no `lethal
/// blow` line exists to point at; the mount is simply dead the tick after the
/// rider boards it, and the link enforcer can only report that the pool reached
/// zero. Jon's log reads exactly that, five times, at five different positions.
///
/// ⭐ THE FLAG IS SET BY HAND HERE because a test that first kills a shark would
/// be measuring the WRITE and the READ at once, and the write is the half that
/// is easy to move. This states the world a returning player wakes up in: the
/// save already carries the flag.
#[test]
fn a_shark_summoned_into_a_save_that_remembers_a_dead_one_is_still_alive() {
    use ambition_demo_smash::select::{SlotOccupant, SmashRoster, SmashSelect};
    use ambition_platformer2d::characters::actor::BodyHealth;
    use ambition_platformer2d::engine_core::ControlFrame;
    use ambition_platformer2d::mount::RidingOn;
    use ambition_platformer2d::persistence::save::AmbitionGameSave;
    use bevy::prelude::*;

    let mut app = crate::common::smash::shipped_host();
    app.world_mut()
        .write_message(ShellCommand::GoTo(ShellRouteId::new(
            ambition_demo_smash::SMASH_SELECT_ROUTE,
        )));
    for _ in 0..120 {
        app.update();
    }
    let admiral_index = {
        let grid = app
            .world()
            .get_resource::<SmashRoster>()
            .expect("the select screen assembled its grid");
        grid.0
            .iter()
            .position(|id| id == ambition_demo_smash::SMASH_SHARK_RIDER)
            .unwrap_or_else(|| panic!("the shark rider is not on the grid: {:?}", grid.0))
    };
    {
        let mut select = app
            .world_mut()
            .get_resource_mut::<SmashSelect>()
            .expect("the select screen has its state");
        select.set_occupant(&ambition_demo_smash::smash_pack::PACK.prepared(), 0, SlotOccupant::Controller { device: 0 });
        select.set_pick(0, admiral_index);
        // ⛔ A SECOND PERSON WHO NEVER TOUCHES THE PAD, not a CPU. The last arm
        // below reads the shark's WHOLE damage meter as "not combat", which is
        // only a reading while no combat reaches it. A CPU admiral does: since the
        // rider sits in the shark's saddle rather than hovering 40 px above its
        // box, the rival's swings and shots at the rider land on the shark (a
        // projectile for 8 at tick 74). The occupant is the premise; the census
        // below states it.
        select.set_occupant(&ambition_demo_smash::smash_pack::PACK.prepared(), 1, SlotOccupant::Controller { device: 1 });
        select.set_pick(1, admiral_index);
        assert!(
            select.ready(),
            "two decided seats did not make a startable match"
        );
    }
    app.world_mut()
        .insert_resource(ambition_demo_smash::select_screen::StartRequested(true));
    crate::common::smash::wait_for_live_round(&mut app);
    // ⛔⛔ THE FLAG THE OLD POLICY WOULD HAVE WRITTEN, keyed the way the death
    // path keys it: `enemy_<config.id>_dead`, and the summon's `config.id` is the
    // `SummonSpec` id — one fixed string for every shark this move ever makes.
    // It is written after the match starts, because the save belongs to the
    // experience that plays (Q129): a flag written on the title screen is in
    // Ambition's save, and the match does not read that save.
    assert_ne!(
        app.world()
            .resource::<ambition_platformer2d::persistence::save::SaveOwner>()
            .current(),
        ambition_platformer2d::persistence::save::SANDBOX_SAVE_OWNER,
        "the match did not take its own save, so the flag below goes to Ambition's"
    );
    {
        let mut save = app
            .world_mut()
            .get_resource_mut::<AmbitionGameSave>()
            .expect("the shipped composition carries a save");
        save.data_mut().set_flag(
            &format!(
                "enemy_{}_dead",
                ambition_demo_smash::shark_ride::SHARK_ID
            ),
            true,
        );
    }
    // ⛔ THE PREMISE: the flag is in the save the match reads. Without it every
    // arm below passes for the wrong reason — there is nothing to be poisoned BY.
    assert!(
        app.world()
            .get_resource::<AmbitionGameSave>()
            .expect("the save is still there")
            .data()
            .flag(&format!(
                "enemy_{}_dead",
                ambition_demo_smash::shark_ride::SHARK_ID
            )),
        "the match save does not keep the dead flag, so this test is riding a \
         shark nothing was ever going to kill"
    );

    let seat0 = crate::common::smash::seat(&mut app, 0);
    let up_special = ControlFrame {
        axis_y: -1.0,
        buttons: ControlButtons::NONE.press(ControlButton::SPECIAL).hold(ControlButton::SPECIAL),
        ..Default::default()
    };
    ambition_platformer2d::sim::drive_control_frame(app.world_mut(), up_special);
    app.update();
    for _ in 0..9 {
        ambition_platformer2d::sim::drive_control_frame(
            app.world_mut(),
            ControlFrame {
                buttons: ControlButtons::NONE.hold(ControlButton::SPECIAL),
                ..up_special
            },
        );
        app.update();
    }
    for _ in 0..20 {
        app.update();
    }

    let mount = app
        .world()
        .get::<RidingOn>(seat0)
        .map(|riding| riding.mount)
        .expect(
            "the admiral is not on a shark in a save that remembers a dead one — \
             which is the failure Jon reported in play, and the reason no test \
             saw it is that every test here starts from a save that has never \
             lost a shark",
        );
    let pool = app
        .world()
        .get::<BodyHealth>(mount)
        .copied()
        .expect("the shark he is riding has a health pool");
    assert!(
        pool.current() > 0,
        "the summoned shark is at {}/{} on the tick after it was built — a save \
         flag from a PREVIOUS shark's death is deciding this one's liveness, and \
         no survivability number can answer that",
        pool.current(),
        pool.max()
    );

    // ⛔⛔ AND IT STAYS ALIVE, because the sweep that zeroes it runs every sim
    // tick rather than once at load: a body that survived construction can still
    // be killed on tick two, and asserting only at the moment of boarding would
    // pass against a bug that arrives one frame later.
    let mut strikes_on_the_shark = Vec::new();
    for tick in 0..90 {
        ambition_platformer2d::sim::drive_control_frame(app.world_mut(), ControlFrame::default());
        app.update();
        let world = app.world();
        let Some(shark) = world
            .get::<ambition_platformer2d::combat::components::CenteredAabb>(mount)
            .map(|body| body.aabb())
        else {
            continue;
        };
        strikes_on_the_shark.extend(
            world
                .resource::<bevy::ecs::message::Messages<ambition_platformer2d::combat::HitEvent>>()
                .iter_current_update_messages()
                .filter(|hit| {
                    hit.target == ambition_platformer2d::combat::events::HitTarget::Body(mount)
                        || hit.volume.intersects_aabb(shark)
                })
                .map(|hit| (tick, hit.source, hit.damage)),
        );
    }
    assert!(
        app.world().get::<RidingOn>(seat0).is_some(),
        "the admiral was put off within a second and a half of boarding a shark \
         summoned into a poisoned save"
    );
    // ⛔ THE PREMISE OF THE LAST ARM: no hit of any kind reached the shark, so a
    // point of damage on its meter is a write that did not come from combat.
    assert!(
        strikes_on_the_shark.is_empty(),
        "combat reached the shark — (tick, source, damage) = {strikes_on_the_shark:?} \
         — so its damage meter cannot tell a save write from a blow"
    );
    let pool = app
        .world()
        .get::<BodyHealth>(mount)
        .copied()
        .expect("the shark he is still riding has a health pool");
    assert_eq!(
        pool.damage_taken(),
        0,
        "nothing struck the shark and it has taken {} damage, so its pool is \
         being written by something that is not combat",
        pool.damage_taken()
    );
}

/// ⭐⭐ THE MOUNTED ROAD CARRIES THE HIT'S OWN LAUNCH, NOT SOME LAUNCH.
///
/// ⛔⛔ THE ARM THAT USED TO STAND HERE COULD NOT FAIL. The launch half of
/// `a_flinch_leaves_the_admiral_aboard_and_a_launch_takes_him_off` asserts
/// `released.x.abs() > 50` four frames after the dismount — and four frames of
/// gravity plus whatever the release itself imparts clears fifty comfortably, so
/// it stayed green with the deferral reverted. Its own comment says so. That
/// left the kernel's rule proven only inside the kernel, where the assembled
/// game could still be wiring it up wrong and nothing would say.
///
/// ⭐ SO ASK FOR EQUIVALENCE, WHICH IS THE ACTUAL CLAIM. The same admiral takes
/// the same strike, once airborne under his own jump and once airborne on the
/// shark, and the velocity he owns on the first tick he owns his displacement
/// must be the SAME velocity. Not "nonzero", not "lateral" — the same. Measured,
/// both roads produce `(-1884.04, -1884.04)` to the last decimal, because a
/// launch is ASSIGNED rather than accumulated and the deferral changes only
/// WHICH TICK it is assigned on.
///
/// ⛔ AND SAMPLED ON THE RELEASE TICK, which is what makes it discriminating.
/// Gravity adds about fifteen per frame; wait four and the difference between a
/// preserved launch and an erased one is buried. With
/// `MotionStepContext::pose_owned_externally`'s deferral reverted the mounted arm
/// releases at exactly `(0, 0)` — the saddle pinned the velocity the kernel had
/// already spent — and this fails on the first component it compares.
#[test]
fn a_mounted_launch_carries_the_same_travel_as_an_unmounted_one() {
    let (free, free_damage, _) = one_strong_hit(false);
    let (ridden, ridden_damage, frames) = one_strong_hit(true);
    // ⛔ THE SAME HIT ON THE SAME BODY, or the two velocities are answers to
    // different questions: knockback scales with the damage the victim is
    // already carrying.
    assert_eq!(
        free_damage, ridden_damage,
        "the two arms took different damage ({free_damage} vs {ridden_damage}), \
         so their launches are not comparable"
    );
    assert!(
        free.x.abs() > 500.0 && free.y.abs() > 500.0,
        "the unmounted arm did not take a real launch ({free:?}), so the \
         comparison below has no reference"
    );
    assert!(
        frames > 0,
        "the mounted admiral was never in the saddle when the strike landed, so \
         this is two copies of the unmounted road"
    );
    let apart = (ridden - free).length() / free.length();
    assert!(
        apart < 0.01,
        "the mounted admiral came off carrying {ridden:?} where the unmounted one \
         took {free:?} — {:.0}% apart. A launch is ASSIGNED, so the saddle may \
         change WHEN the body flies and never HOW FAR: a mounted road that \
         produces its own number has spent the hit into a velocity something \
         else overwrote.",
        apart * 100.0
    );
}

/// Drive one admiral to the same strong hit, mounted or not, and report the
/// velocity he carries once he is nobody's passenger.
///
/// ⭐ ONE FUNCTION FOR BOTH ARMS so the roads differ in exactly one thing. The
/// hit is byte-identical; the only statement the caller makes is whether the
/// admiral pressed up-B first.
fn one_strong_hit(mounted: bool) -> (ambition_platformer2d::engine_core::Vec2, i32, usize) {
    use ambition_platformer2d::actor::MatchSeat;
    use ambition_platformer2d::mount::RidingOn;
    use bevy::prelude::*;

    // Both seats the admiral: seat 0 is the human this test drives, and seat 1
    // is a CPU that simply has to exist for the match to stage.
    let mut app = crate::common::smash::live_round(ambition_demo_smash::smash_roster(&ambition_demo_smash::smash_pack::PACK.prepared(), [
        "npc_pirate_admiral",
        "npc_pirate_admiral",
    ]));
    let seat = |app: &mut App, want: usize| -> Entity {
        let world = app.world_mut();
        let mut q = world.query::<(Entity, &MatchSeat)>();
        q.iter(world)
            .find(|(_, s)| s.0 == want)
            .map(|(entity, _)| entity)
            .expect("the match seats this fighter")
    };
    let victim = seat(&mut app, 0);
    let rival = seat(&mut app, 1);
    crate::common::smash::stand_down_rivals(&mut app, 0);

    if mounted {
        let up_special = ambition_platformer2d::engine_core::ControlFrame {
            axis_y: -1.0,
            buttons: ControlButtons::NONE.press(ControlButton::SPECIAL).hold(ControlButton::SPECIAL),
            ..Default::default()
        };
        ambition_platformer2d::sim::drive_control_frame(app.world_mut(), up_special);
        app.update();
        for _ in 0..9 {
            ambition_platformer2d::sim::drive_control_frame(
                app.world_mut(),
                ambition_platformer2d::engine_core::ControlFrame {
                    buttons: ControlButtons::NONE.hold(ControlButton::SPECIAL),
                    ..up_special
                },
            );
            app.update();
        }
        for _ in 0..20 {
            app.update();
        }
        assert!(
            app.world().get::<RidingOn>(victim).is_some(),
            "the mounted arm never boarded"
        );
    } else {
        // ⭐ AIRBORNE EITHER WAY, so the two arms differ by the SADDLE and not by
        // the floor. A grounded body answers a launch through its support; the
        // mounted one is in the air, and comparing those two would be comparing
        // the ground game.
        let jump = ambition_platformer2d::engine_core::ControlFrame {
            buttons: ControlButtons::NONE.press(ControlButton::JUMP).hold(ControlButton::JUMP),
            ..Default::default()
        };
        ambition_platformer2d::sim::drive_control_frame(app.world_mut(), jump);
        app.update();
        for _ in 0..20 {
            ambition_platformer2d::sim::drive_control_frame(
                app.world_mut(),
                ambition_platformer2d::engine_core::ControlFrame {
                    buttons: ControlButtons::NONE.hold(ControlButton::JUMP),
                    ..jump
                },
            );
            app.update();
        }
        assert!(
            !app.world()
                .get::<ambition_platformer2d::engine_core::BodyGroundState>(victim)
                .is_some_and(|g| g.on_ground),
            "the unmounted arm never left the floor"
        );
    }

    let before = app
        .world()
        .get::<ambition_platformer2d::characters::actor::BodyHealth>(victim)
        .map_or(0, |h| h.damage_taken());
    {
        let world = app.world_mut();
        let pos = world
            .get::<ambition_platformer2d::actor::BodyKinematics>(victim)
            .expect("the victim has kinematics")
            .pos;
        world.spawn((
            ambition_platformer2d::combat::strike::Hitbox { status: None,
                properties: Default::default(),
                owner: rival,
                source: ambition_platformer2d::vfx::HitSide::Enemy,
                anchor: ambition_platformer2d::combat::strike::HitboxAnchor::World { center: pos },
                half_extent: ambition_platformer2d::engine_core::Vec2::new(60.0, 60.0),
                shape: None,
                facing: 1.0,
                damage: 14,
                knockback: ambition_platformer2d::combat::strike::HitboxKnockback::FeelScale(6.0),
                launch_dir: Some(
                    ambition_platformer2d::combat::strike::HitboxLaunch::OwnerLocal(
                        ambition_platformer2d::engine_core::Vec2::new(1.0, -1.0),
                    ),
                ),
                frame_down: ambition_platformer2d::engine_core::Vec2::new(0.0, 1.0),
                reaction: None,
                strike_sfx: None,
                guard: Default::default(),
            },
            ambition_platformer2d::combat::strike::HitboxHits::default(),
        ));
    }
    // Sampled on the tick the admiral is FREE and moving: for the unmounted arm
    // that is the tick after the hit; for the mounted one it is the tick after
    // the saddle lets go. Both are "the first tick this body owns its own
    // displacement", which is what the kernel's deferral is about.
    let mut frames = 0usize;
    for i in 0..60 {
        app.update();
        if app.world().get::<RidingOn>(victim).is_none() {
            frames = i;
            break;
        }
    }
    app.update();
    let vel = app
        .world()
        .get::<ambition_platformer2d::engine_core::BodyKinematics>(victim)
        .map(|kin| kin.vel)
        .expect("the victim has kinematics");
    let after = app
        .world()
        .get::<ambition_platformer2d::characters::actor::BodyHealth>(victim)
        .map_or(0, |h| h.damage_taken());
    (vel, after - before, frames)
}

/// ⭐⭐ WHAT A BODY THE SADDLE OWNS STILL ADVANCES — the `PoseOwnedExternally`
/// contract, stated as behaviour.
///
/// D255/R12. The marker meant four things and said none of them: zero the stick,
/// clear the movement verbs, defer a tumbling launch's travel, and otherwise run
/// the ordinary kernel — while `sync_riders_to_mounts` overwrites position,
/// velocity, facing and the ground fact afterwards. Two authorities compute a
/// displacement and one of them wins, which is the arrangement the marker was
/// introduced to remove.
///
/// ⛔⛔ AND THE SPECULATIVE HARMS DO NOT HAPPEN — measured before writing this,
/// with the stick jammed toward the stage edge for 299 mounted ticks: ZERO ledge
/// grabs, ZERO gait facts, and grounded on exactly the one tick he boards from.
/// The kernel's pass is WASTED, not WRONG. Decomposing the kernel to fix that
/// would have been a repair to a defect nobody has.
///
/// ⇒ SO WHAT WAS MISSING IS THE WRITING-DOWN. Every one of those properties held
/// by luck — by the pin's `invalidate()`, by the cleared stick — and nothing said
/// which were guaranteed. This arm is the guarantee:
///
/// ```text
/// DISPLACEMENT   the constraint's, wholly. Velocity is ZERO on every mounted
///                tick, so no integration of the kernel's survives to the next.
/// GROUND         the constraint's: a body in a saddle is not standing on
///                anything, whatever a fabricated sweep would have said.
/// LEDGES         unreachable. A rider cannot catch what it is not travelling
///                past under its own power.
/// GAIT           unpublished. `running`/`dashing` describe a body driving
///                itself, and this one is not.
/// CLOCKS         STILL RUNNING, and that is the half `out_of_play` gets wrong
///                for its own good reasons — a rider swings from the saddle, so
///                hitstun has to decay or the flinch that put it there never
///                ends.
/// ```
#[test]
fn a_saddled_body_advances_its_clocks_and_none_of_its_displacement() {
    use ambition_platformer2d::mount::RidingOn;
    use bevy::prelude::*;

    // Both seats the admiral: seat 0 is the human this test drives, and seat 1
    // is a CPU that simply has to exist for the match to stage.
    let mut app = crate::common::smash::live_round(ambition_demo_smash::smash_roster(&ambition_demo_smash::smash_pack::PACK.prepared(), [
        "npc_pirate_admiral",
        "npc_pirate_admiral",
    ]));
    let seat0 = crate::common::smash::seat(&mut app, 0);
    // A hit on the rider ends the ride, so the other seat stands still.
    let seat1 = crate::common::smash::seat(&mut app, 1);
    app.world_mut().entity_mut(seat1).insert(ambition_platformer2d::characters::brain::Brain::StateMachine(
        ambition_platformer2d::characters::brain::StateMachineCfg::StandStill,
    ));

    let up_special = ambition_platformer2d::engine_core::ControlFrame {
        axis_y: -1.0,
        buttons: ControlButtons::NONE.press(ControlButton::SPECIAL).hold(ControlButton::SPECIAL),
        ..Default::default()
    };
    ambition_platformer2d::sim::drive_control_frame(app.world_mut(), up_special);
    app.update();
    for _ in 0..9 {
        ambition_platformer2d::sim::drive_control_frame(
            app.world_mut(),
            ambition_platformer2d::engine_core::ControlFrame {
                buttons: ControlButtons::NONE.hold(ControlButton::SPECIAL),
                ..up_special
            },
        );
        app.update();
    }
    // Wait for the catch before sending the mount's steering input.
    for _ in 0..75 {
        if app.world().get::<RidingOn>(seat0).is_some() {
            break;
        }
        ambition_platformer2d::sim::drive_control_frame(app.world_mut(), Default::default());
        app.update();
    }
    // Steer HARD toward the stage edge for the whole ride: a rider that can
    // catch a ledge it should not is only visible where there is a ledge.
    // ⛔⛔ GUARD HELD, NOT JUMP. Clearing the movement verbs is the half of this
    // contract with a consequence the constraint cannot undo — a snap fixes a
    // position, not a spent evade — so the arm that measures it has to actually
    // hold one. ⚠ Jump was the obvious press and it is the WRONG one: jump is
    // how a rider bails out of the saddle, so holding it ended the ride on tick
    // one and the whole arm measured a pirate standing on the floor.
    let steer = ambition_platformer2d::engine_core::ControlFrame {
        axis_x: -1.0,
        axis_y: 1.0,
        buttons: ControlButtons::NONE.hold(ControlButton::SHIELD),
        ..Default::default()
    };
    let dodge_spent = |app: &App| {
        app.world()
            .get::<ambition_platformer2d::engine_core::BodyDodgeState>(seat0)
            .is_some_and(|dodge| dodge.air_dodge_spent)
    };
    let mut riding_ticks = 0;
    let mut ledge_ticks = 0;
    let mut ground_ticks: Vec<usize> = Vec::new();
    let mut gait_ticks = 0;
    let mut moving_ticks = 0;
    let mut carried = 0.0_f32;
    let mut started_at = None;
    for _ in 0..300 {
        ambition_platformer2d::sim::drive_control_frame(app.world_mut(), steer);
        app.update();
        let Some(mount) = app.world().get::<RidingOn>(seat0).map(|r| r.mount) else {
            continue;
        };
        riding_ticks += 1;
        let kin = app
            .world()
            .get::<ambition_platformer2d::engine_core::BodyKinematics>(seat0)
            .expect("a rider has kinematics");
        let here = kin.pos;
        started_at.get_or_insert(here);
        carried = carried.max(here.distance(started_at.expect("set above")));
        if kin.vel != ambition_platformer2d::engine_core::Vec2::ZERO {
            moving_ticks += 1;
        }
        // ⛔ THE RIDER IS WHERE THE MOUNT IS. Not asserted as an offset — that
        // number is the saddle's and belongs to the mount crate's own tests —
        // but as a bound: a rider whose own integration survived would drift
        // out of the saddle within a few ticks of a 260px/s flight.
        let mount_pos = app
            .world()
            .get::<ambition_platformer2d::engine_core::BodyKinematics>(mount)
            .expect("the mount has kinematics")
            .pos;
        assert!(
            here.distance(mount_pos) < 96.0,
            "the rider is {:.0}px from its mount — the saddle is not the only \
             authority on where it is",
            here.distance(mount_pos)
        );
        let facts = app
            .world()
            .get::<ambition_platformer2d::engine_core::BodyMotionFacts>(seat0);
        if facts.is_some_and(|f| f.ledge.is_some()) {
            ledge_ticks += 1;
        }
        if facts.is_some_and(|f| f.running || f.dashing || f.initial_dashing) {
            gait_ticks += 1;
        }
        if app
            .world()
            .get::<ambition_platformer2d::engine_core::BodyGroundState>(seat0)
            .is_some_and(|g| g.on_ground)
        {
            ground_ticks.push(riding_ticks - 1);
        }
    }

    // ⛔ THE PREMISE: he rode, and he rode SOMEWHERE. Every count below is zero
    // for a test that measured a pirate standing on the floor.
    assert!(
        riding_ticks > 60,
        "only {riding_ticks} mounted ticks were observed, so the counts below \
         are about almost nothing"
    );
    assert!(
        carried > 100.0,
        "the ride moved him {carried:.0}px — a saddle that goes nowhere would \
         satisfy every assertion here for the wrong reason"
    );

    assert_eq!(
        moving_ticks, 0,
        "the rider ended {moving_ticks} of {riding_ticks} mounted ticks carrying \
         velocity. The saddle owns displacement; a nonzero velocity is the \
         kernel's own integration surviving into the next tick, which is the \
         second authority `PoseOwnedExternally` exists to remove"
    );
    assert!(
        ground_ticks.is_empty(),
        "the rider was grounded after the catch on mounted ticks {ground_ticks:?}"
    );
    // ⚠ THESE TWO ARE CONSEQUENCES, NOT INDEPENDENT GUARANTEES, and saying so is
    // the point. Poison-checked: restoring the live stick leaves both at zero,
    // because `running` needs `on_ground` and a ledge needs a body travelling
    // past one — both of which the ground fact above already denies. They are
    // kept as guards against a future change that hands either back, and they
    // measure nothing about the stick clearing, which the jump arm below does.
    assert_eq!(
        ledge_ticks, 0,
        "the rider caught a ledge {ledge_ticks} times while somebody else was \
         flying it past one"
    );
    assert_eq!(
        gait_ticks, 0,
        "the rider published a gait on {gait_ticks} mounted ticks; `running` and \
         `dashing` describe a body driving itself"
    );

    // ⭐ THE VERB HALF, and it is the one with a consequence. He held the guard
    // and a direction for the whole ride — grounded that is a roll, airborne it
    // is an air dodge — and a saddle can put a body back where it belongs and
    // cannot give a spent evade back.
    assert!(
        !dodge_spent(&app),
        "the rider spent its air dodge while somebody else owned its pose"
    );
}

/// The short side of the stage is behind the car when the driver jumps.
#[test]
fn a_patrol_car_keeps_its_course_and_lands_after_the_driver_jumps() {
    a_car_keeps_its_course_and_lands_after_the_driver_jumps("officer");
}

#[test]
fn a_taxicab_keeps_its_course_and_lands_after_the_driver_jumps() {
    a_car_keeps_its_course_and_lands_after_the_driver_jumps("npc_ramen_nujan");
}

fn a_car_keeps_its_course_and_lands_after_the_driver_jumps(driver: &str) {
    use ambition_platformer2d::actor::BodyKinematics;
    use ambition_platformer2d::engine_core::{BodyGroundState, ControlFrame};
    use ambition_platformer2d::mount::RidingOn;
    use crate::common::smash::{live_round, seat, stand_down_rivals};

    let pack = ambition_demo_smash::smash_pack::PACK.prepared();
    let mut app = live_round(ambition_demo_smash::smash_roster(&pack, [driver, "director"]));
    stand_down_rivals(&mut app, 0);
    let rider = seat(&mut app, 0);
    let rival = seat(&mut app, 1);
    let start = app.world().get::<BodyKinematics>(rider).unwrap().pos.x;
    app.world_mut().get_mut::<BodyKinematics>(rival).unwrap().pos.x = start - 100.0;
    let mut car = None;
    let mut descending = false;
    for tick in 0..75 {
        let input = ControlFrame {
            axis_x: if car.is_none() { 1.0 } else { 0.0 },
            buttons: ControlButtons::NONE
                .press_if(ControlButton::SPECIAL, tick == 0)
                .hold_if(ControlButton::SPECIAL, car.is_none())
                .press_if(ControlButton::JUMP, car.is_some() && app.world().get::<RidingOn>(rider).is_some()),
            ..Default::default()
        };
        ambition_platformer2d::sim::drive_control_frame(app.world_mut(), input);
        app.update();
        let Some(vehicle) = car else {
            if let Some(ride) = app.world().get::<RidingOn>(rider) {
                car = Some(ride.mount);
                assert!(app.world().get::<BodyKinematics>(ride.mount).unwrap().vel.y < 0.0);
            }
            continue;
        };
        let body = app.world().get::<BodyKinematics>(vehicle).expect("the car survives the jump");
        assert!(body.vel.x > 0.0);
        descending |= body.vel.y > 0.0;
        if descending && app.world().get::<BodyGroundState>(vehicle).unwrap().on_ground {
            assert!(app.world().get::<RidingOn>(rider).is_none());
            return;
        }
    }
    panic!("the car did not complete its arc");
}
