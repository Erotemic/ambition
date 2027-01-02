//! Check contact with enemies and power blocks in the first level.

use ambition_platformer2d::sim::{ControlButton, ControlButtons};
use ambition_demo_mary_o_app::build_demo_app;
use ambition_platformer2d::{self as ae, observation::AabbExt};
use ambition_platformer2d::sim::ControlFrame;
use ambition_platformer2d::actor::PrimaryPlayer;
use bevy::prelude::*;

/// `mary_o_tall`'s id is private to the demo's `powerups` module; the demo's own
/// `power_loop.rs` hardcodes it the same way.
const TALL_ID: &str = "mary_o_tall_classic";
/// The top of the ladder: the sheet the cinder beacon puts her in. Private to
/// `powerups` for the same reason, and hardcoded in `power_loop.rs` too.
const FIRE_ID: &str = "mary_o_fire";

/// Everything the controller may look at: where she is, how fast, how big,
/// whether she has footing, and what is coming at her. This is the information a
/// player reads off the screen — no privileged access to level state.
#[derive(Clone, Copy, Debug)]
struct Body {
    pos: Vec2,
    size: Vec2,
    on_ground: bool,
    /// Gap to the nearest live hostile ahead of her, if one is in view.
    ///
    /// She is a ONE-HIT body now, so an enemy in the path is not a tax on a
    /// health bar — it is the run. A controller that cannot see enemies cannot
    /// play this level, and pretending otherwise would make the acceptance run
    /// a proof about a level with nothing in it.
    threat_ahead: Option<f32>,
}

impl Body {
    fn feet(&self) -> f32 {
        self.pos.y + self.size.y * 0.5
    }
    /// The top of her head.  derived from her SIZE, never from the small
    /// form's half-height: a grown Mary-O's head is 8px higher than a small
    /// one's, and a bonk beat that steers off a hardcoded `pos.y - 24` keeps the
    /// jump button down for 8px after her head has already reached the block.
    fn head(&self) -> f32 {
        self.pos.y - self.size.y * 0.5
    }
    fn right(&self) -> f32 {
        self.pos.x + self.size.x * 0.5
    }
    fn is_tall(&self) -> bool {
        self.size.y > 60.0
    }
    /// Leave enough gap for input-to-rise latency plus both bodies' closing speed.
    fn should_stomp(&self) -> bool {
        self.on_ground && self.threat_ahead.is_some_and(|gap| gap < STOMP_REACH_PX)
    }
}

/// How far ahead a threat has to be before the chase commits to stomping it.
const STOMP_REACH_PX: f32 = 176.0;

/// Where every collectible in the room IS, which is the question the wand row
/// needs answered before anybody touches the pickup path.
///
/// The mount loop below patrols a stretch and waits for the wand to come to her.
fn world_items(app: &mut App) -> Vec<(String, ae::movement::Vec2)> {
    let mut query = app
        .world_mut()
        .query::<&ambition_platformer2d::item::WorldItem>();
    let world = app.world();
    query
        .iter(world)
        .map(|item| {
            (
                item.sprite.clone().unwrap_or_else(|| "?".to_string()),
                item.pos,
            )
        })
        .collect()
}

fn body(app: &mut App) -> Option<Body> {
    let mut hostiles = app.world_mut().query_filtered::<(
        &ambition_platformer2d::actor::CenteredAabb,
        &ambition_platformer2d::actor::BodyHealth,
    ), (
        With<ambition_platformer2d::actor::ActorDisposition>,
        Without<PrimaryPlayer>,
    )>();
    let threats: Vec<ae::observation::Aabb> = hostiles
        .iter(app.world())
        .filter(|(_, health)| health.alive())
        .map(|(aabb, _)| aabb.aabb())
        .collect();
    let mut q = app
        .world_mut()
        .query_filtered::<(&ae::actor::BodyKinematics, &ae::actor::BodyGroundState), With<PrimaryPlayer>>();
    q.iter(app.world()).next().map(|(kin, ground)| {
        let right = kin.pos.x + kin.size().x * 0.5;
        let feet = kin.pos.y + kin.size().y * 0.5;
        let threat_ahead = threats
            .iter()
            .filter(|t| t.max.x > right && (t.max.y - feet).abs() < 96.0)
            .map(|t| t.min.x - right)
            .filter(|gap| *gap < 220.0)
            .fold(None, |best: Option<f32>, gap| {
                Some(best.map_or(gap, |b| b.min(gap)))
            });
        Body {
            pos: kin.pos,
            size: kin.size(),
            on_ground: ground.on_ground,
            threat_ahead,
        }
    })
}

fn worn_form(app: &mut App) -> Option<String> {
    let mut q = app
        .world_mut()
        .query_filtered::<&ambition_platformer2d::character::CharacterForm, With<PrimaryPlayer>>();
    q.iter(app.world()).next().map(|w| w.id().to_string())
}

fn wears(app: &mut App, id: &str) -> bool {
    let mut q = app
        .world_mut()
        .query_filtered::<&ambition_platformer2d::item::WornEquipment, With<PrimaryPlayer>>();
    q.iter(app.world()).next().is_some_and(|w| w.wears(id))
}

fn health(app: &mut App) -> Option<i32> {
    let mut q = app
        .world_mut()
        .query_filtered::<&ambition_platformer2d::actor::BodyHealth, With<PrimaryPlayer>>();
    q.iter(app.world()).next().map(|h| h.current())
}

fn level(app: &mut App) -> (i8, i64, f32) {
    let mut q = app
        .world_mut()
        .query::<&ambition_demo_mary_o::MaryOLevelState>();
    let s = q
        .iter(app.world())
        .next()
        .expect("the level owner exists once the demo is playable");
    (s.lives, s.score as i64, s.time_remaining)
}

// ── Input vocabulary ──────────────────────────────────────────────────────

fn idle() -> ControlFrame {
    ControlFrame::default()
}

/// Move horizontally. `run` sustains the run button (the Attack slot) — she walks at half
/// throttle without it, and pits B and C are NOT walkable, so the open stretches
/// are run-gated while the precision beats are deliberately walked.
fn move_x(dir: f32, run: bool) -> ControlFrame {
    ControlFrame {
        axis_x: dir,
        right_pressed: dir > 0.0,
        left_pressed: dir < 0.0,
        buttons: ControlButtons::NONE.hold_if(ControlButton::ATTACK, run),
        ..ControlFrame::default()
    }
}

/// Hold jump through the whole ascent. `RunJump` carries `variable_jump`, so
/// releasing while still rising cuts velocity to 0.54x — a released jump loses
/// 46% of the apex and will not clear pit C.
fn with_jump(mut f: ControlFrame) -> ControlFrame {
    f.set_pressed(ControlButton::JUMP, true);
    f.set_held(ControlButton::JUMP, true);
    f
}

/// Which beat of the flag sequence is live. Mirrored to a local enum so the
/// test does not need the demo's payload fields.
#[derive(Debug, PartialEq)]
enum FlagPhaseKind {
    Idle,
    Running,
    Tallied,
}

/// Run right until `target_x`, clearing any pit that comes up on the way and
/// hopping anything that stops her.
///
/// The stall rule is what gets her up the stair pyramid: the kernel has no
/// auto-step, so a 32px riser is a wall until she jumps it. Rather than encode
/// the pyramid's geometry, notice that she stopped making progress and jump —
/// which is what a player does, and it costs nothing on open ground.
fn run_right_to(app: &mut App, target_x: f32, pits: &[(f32, f32)], budget: usize) -> bool {
    let mut last_x = f32::MIN;
    let mut stalled = 0u32;
    drive(app, budget, |b| {
        if b.pos.x >= target_x {
            return None;
        }
        if b.pos.x - last_x < 0.5 {
            stalled += 1;
        } else {
            stalled = 0;
        }
        last_x = b.pos.x;
        if stalled > 4 && b.on_ground {
            stalled = 0;
            return Some(with_jump(move_x(1.0, true)));
        }
        // An enemy in the path is dealt with the only way a one-hit body can:
        // from ABOVE. Walking into it is the end of the attempt.
        if b.should_stomp() {
            return Some(with_jump(move_x(1.0, false)));
        }
        Some(approach_and_clear(b, pits))
    })
}

fn step(app: &mut App, frame: ControlFrame) {
    app.world_mut()
        .resource_mut::<ambition_platformer2d::scripted_input::ScriptedControls>()
        .0 = frame;
    app.update();
}

// ── Level landmarks, read from the authored room ──────────────────────────
//
// `T`, the column tables and the surface height are private to the demo, so the
// spans come from the room's own named blocks. If the level is re-authored this
// run follows it rather than walking into a wall.

fn block(name: &str) -> ae::observation::Aabb {
    block_of(name).aabb
}

/// The whole authored block, so a probe can ask about its IDENTITY and not only
/// its rectangle — "was this one struck" is a question about its `GeoId`.
/// The first ?-block the LEVEL authors.
fn first_power_block() -> ae::movement::Block {
    let room = ambition_demo_mary_o::level_1_1(&ambition_demo_mary_o::rules::mary_o_rules_of(ambition_demo_mary_o::pack::PACK.prepared()));
    room.world
        .blocks
        .iter()
        .find(|b| {
            ambition_demo_mary_o::ldtk_vocabulary::block_look_of(&b.name)
                == Some(ambition_demo_mary_o::ldtk_vocabulary::MaryOBlockLook::Question)
        })
        .expect("level 1-1 authors a ?-block")
        .clone()
}

fn block_of(name: &str) -> ae::movement::Block {
    let room = ambition_demo_mary_o::level_1_1(&ambition_demo_mary_o::rules::mary_o_rules_of(ambition_demo_mary_o::pack::PACK.prepared()));
    room.world
        .blocks
        .iter()
        .find(|b| b.name == name)
        .unwrap_or_else(|| panic!("level 1-1 authors a block named {name}"))
        .clone()
}

/// The three bottomless gaps, as (left lip, right lip), derived from the ground
/// slabs rather than restated.
fn pits() -> Vec<(f32, f32)> {
    //  the ground runs are painted into an IntGrid and carry no authored
    // name. This named `ground_open_teach` and its three siblings — how the
    // level was BUILT. A pit is a gap in the slab she walks on, which is what it
    // always meant and what survives repainting.
    //
    // The ground run is by far the widest block in the level, and a point inside
    // it is unambiguous — no falling, no stacking, nothing to infer.
    let room = ambition_demo_mary_o::level_1_1(&ambition_demo_mary_o::rules::mary_o_rules_of(ambition_demo_mary_o::pack::PACK.prepared()));
    let widest = room
        .world
        .blocks
        .iter()
        .filter(|b| !matches!(b.kind, ae::movement::BlockKind::Hazard))
        .max_by(|a, b| {
            (a.aabb.max.x - a.aabb.min.x)
                .partial_cmp(&(b.aabb.max.x - b.aabb.min.x))
                .expect("finite")
        })
        .expect("the level has ground");
    let row = (widest.aabb.min.y + widest.aabb.max.y) * 0.5;
    //  exact spans, not samples. A 32px sampler reports the first EMPTY
    // sample as the lip, so every pit's left edge came back 32px late — and this
    // list is what the scripted run uses to time its jumps, so she jumped late
    // and fell in. Merge the solid spans at `row` and the gaps between them are
    // the pits, to the pixel.
    let mut spans: Vec<(f32, f32)> = room
        .world
        .blocks
        .iter()
        .filter(|b| {
            !matches!(b.kind, ae::movement::BlockKind::Hazard)
                && b.aabb.min.y <= row
                && b.aabb.max.y >= row
        })
        .map(|b| (b.aabb.min.x, b.aabb.max.x))
        .collect();
    spans.sort_by(|a, b| a.0.partial_cmp(&b.0).expect("finite"));
    let mut merged: Vec<(f32, f32)> = Vec::new();
    for (lo, hi) in spans {
        match merged.last_mut() {
            Some(last) if lo <= last.1 + 0.5 => last.1 = last.1.max(hi),
            _ => merged.push((lo, hi)),
        }
    }
    let pits: Vec<(f32, f32)> = merged.windows(2).map(|w| (w[0].1, w[1].0)).collect();
    pits
}

/// Land on a narrow ledge from beside it: jump, then feed rightward input ONLY
/// while airborne above the ledge's top face and still short of the target x.
/// A running jump covers 260px and would sail straight over a 32px block.
fn mount(b: Body, target_x: f32, ledge_top: f32) -> ControlFrame {
    if b.on_ground {
        return with_jump(move_x(0.0, false));
    }
    if b.feet() < ledge_top - 2.0 {
        with_jump(move_x(
            ((target_x - b.pos.x) / 24.0).clamp(-1.0, 1.0),
            false,
        ))
    } else {
        with_jump(move_x(0.0, false))
    }
}

/// Run right, and commit to a jump when the next pit's lip is close enough that
/// a running arc clears it. `extra_clearance` pulls the launch earlier for pit C,
/// whose left lip carries a ?-block 96px overhead that a lip-edge launch
/// head-bonks — killing the arc and dropping her in.
fn approach_and_clear(b: Body, pits: &[(f32, f32)]) -> ControlFrame {
    for &(left, right) in pits {
        if b.right() > right {
            continue; // already across
        }
        let width = right - left;
        // Pit C is the only one whose lip is roofed; launch a body-length early.
        let overhead = width > 150.0;
        let launch_at = if overhead { left - 60.0 } else { left - 18.0 };
        if b.pos.x >= launch_at && b.on_ground {
            return with_jump(move_x(1.0, true));
        }
        if !b.on_ground {
            return with_jump(move_x(1.0, true));
        }
        break;
    }
    move_x(1.0, true)
}

fn drive(
    app: &mut App,
    frames: usize,
    mut choose: impl FnMut(Body) -> Option<ControlFrame>,
) -> bool {
    for _ in 0..frames {
        let Some(b) = body(app) else {
            app.update();
            continue;
        };
        match choose(b) {
            Some(frame) => step(app, frame),
            None => return true,
        }
    }
    false
}

fn settle_until_playable(app: &mut App) {
    for _ in 0..600 {
        app.update();
        if let Some(b) = body(app) {
            if b.on_ground {
                return;
            }
        }
    }
    panic!("the demo never activated a playable body on the ground");
}

fn boot() -> App {
    let mut app = build_demo_app();
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_secs_f32(1.0 / 60.0),
    ));
    // the ordering lives in ONE place now — after the participant pipeline's routing stage and
    // before the frame→tick latch.
    ambition_platformer2d::scripted_input::drive_the_local_participant(&mut app);
    app
}

/// Assert that scripted input survives the composed participant pipeline.
/// Probe `ControlFrame` immediately after `Update`: the scripted delivery counter
/// observes the slot table from `FixedUpdate` and can lag the first press. The
/// scripted writer is ordered after normal input routing so a composed input
/// feature cannot erase the test press.
#[track_caller]
fn assert_scripted_input_reaches_the_sim(app: &mut App) {
    let probe = ControlFrame {
        aim_x: 1.0,
        ..ControlFrame::default()
    };
    for _ in 0..20 {
        step(app, probe);
        if app.world().resource::<ControlFrame>().aim_x > 0.5 {
            step(app, ControlFrame::default());
            return;
        }
    }
    panic!(
        "a scripted press did not survive into the simulation, so every assertion \
         after this point would pass on a body nobody was driving"
    );
}

/// One named Solid Snake's box and phase. Keyed by id, NOT "the first one the
/// query yields" — that is hash order, so it names a different snake from frame
/// to frame and can watch the wrong body entirely.
fn snake_by_id(
    app: &mut App,
    id: &str,
) -> Option<(ae::observation::Aabb, ambition_demo_mary_o::snake::SnakeShell)> {
    let mut q = app.world_mut().query::<(
        bevy::prelude::Entity,
        &ambition_platformer2d::actor::FeatureId,
        &ambition_platformer2d::actor::CenteredAabb,
    )>();
    let (snake, aabb) = q
        .iter(app.world())
        .find(|(_, feature_id, _)| feature_id.as_str() == id)
        .map(|(snake, _, aabb)| (snake, aabb.aabb()))?;
    Some((aabb, ambition_demo_mary_o::snake::shell_of(app.world(), snake)?))
}

/// The id of SOME staged snake, and its state.
///
/// A snake's placement is authored now, so its id carries the LDtk iid — and there is no
/// numbering to guess. What the tests actually need is *a* snake: a body with the snake brain.
fn some_snake(
    app: &mut App,
) -> Option<(String, ae::observation::Aabb, ambition_demo_mary_o::snake::SnakeShell)> {
    let snakes = ambition_demo_mary_o::snake::snakes(app.world_mut());
    let mut q = app.world_mut().query::<(
        &ambition_platformer2d::actor::FeatureId,
        &ambition_platformer2d::actor::CenteredAabb,
    )>();
    let mut found: Vec<_> = snakes
        .into_iter()
        .filter_map(|(snake, shell)| {
            let (feature_id, aabb) = q.get(app.world(), snake).ok()?;
            Some((feature_id.as_str().to_string(), aabb.aabb(), shell))
        })
        .collect();
    // Sorted so a test that picks "the first" picks the same one every run.
    found.sort_by(|a, b| a.0.cmp(&b.0));
    found.into_iter().next()
}

/// Landing on a Solid Snake is a STOMP, never a hit.
///
/// The shell rule classifies from body positions; the contact pass is documented to read
/// post-movement positions. Order the shell rule before the movement phase and the two disagree by
/// one frame of falling — on the landing frame the contact pass sees the overlap while the shell
/// rule still saw her in the air, so the snake stays armed and landing on it hurts.
///
/// No scripted input is needed (and so no skip): she is dropped, and gravity is
/// the whole experiment.
#[test]
fn landing_on_a_snake_stomps_it_instead_of_hurting_her() {
    let mut app = boot();
    settle_until_playable(&mut app);

    let (id, snake, phase) = some_snake(&mut app).expect("level 1-1 stages Solid Snakes");
    let id = id.as_str();
    assert_eq!(
        phase,
        ambition_demo_mary_o::snake::SnakeShell::Walking,
        "the snake starts as a live walker"
    );
    let hp_before = health(&mut app).expect("she has a health pool");

    // Put her directly above it, high enough to be in free fall by the time she
    // arrives — a stationary body resting on the head would prove nothing about
    // the frame the contact first appears.
    {
        let mut kin = app
            .world_mut()
            .query_filtered::<&mut ae::actor::BodyKinematics, With<PrimaryPlayer>>()
            .single_mut(app.world_mut())
            .expect("the controlled body");
        kin.pos = ae::movement::Vec2::new(snake.center().x, snake.min.y - 160.0);
        kin.vel = ae::movement::Vec2::ZERO;
    }

    let mut stomped = false;
    for _ in 0..240 {
        step(&mut app, idle());
        assert_eq!(
            health(&mut app),
            Some(hp_before),
            "she must not take a scratch for landing on a snake"
        );
        if snake_by_id(&mut app, id).is_some_and(|(_, phase)| {
            !matches!(phase, ambition_demo_mary_o::snake::SnakeShell::Walking)
        }) {
            stomped = true;
            break;
        }
    }
    assert!(
        stomped,
        "falling onto a walking snake must put it into its shell"
    );
}

/// Pressing jump as she comes down on a Solid Snake, as a player does to
/// bounce high off it, is still a stomp (Jon, 2026-10-30: "Stomping on solid
/// snake now hurts her instead of its koopa-like behavior"). The press lands
/// on the tick her feet reach its back, so she is already rising when the
/// contact is read.
#[test]
fn pressing_jump_as_she_lands_on_a_snake_still_stomps_it() {
    let mut app = boot();
    settle_until_playable(&mut app);
    let (id, snake, _) = some_snake(&mut app).expect("level 1-1 stages Solid Snakes");
    let hp_before = health(&mut app).expect("she has a health pool");
    {
        let mut kin = app
            .world_mut()
            .query_filtered::<&mut ae::actor::BodyKinematics, With<PrimaryPlayer>>()
            .single_mut(app.world_mut())
            .expect("the controlled body");
        kin.pos = ae::movement::Vec2::new(snake.center().x, snake.min.y - 160.0);
        kin.vel = ae::movement::Vec2::ZERO;
    }
    let mut stomped = false;
    for tick in 0..240 {
        // Jump is mashed over the last few frames of the fall.
        let feet = {
            let mut q = app.world_mut().query_filtered::<&ae::actor::BodyKinematics, With<PrimaryPlayer>>();
            let kin = q.single(app.world()).expect("her body");
            kin.pos.y + kin.size().y * 0.5
        };
        let near = feet > snake.min.y - 40.0 && feet < snake.max.y;
        step(&mut app, if near && tick % 2 == 0 { with_jump(idle()) } else { idle() });
        assert_eq!(health(&mut app), Some(hp_before), "pressing jump as she landed on a snake hurt her (tick {tick})");
        if snake_by_id(&mut app, id.as_str())
            .is_some_and(|(_, phase)| !matches!(phase, ambition_demo_mary_o::snake::SnakeShell::Walking))
        {
            stomped = true;
            break;
        }
    }
    assert!(stomped, "landing on a walking snake with jump pressed must put it into its shell");
}

/// A small Mary-O dies to one hit, and the level restarts.
///
/// Every part of that was unreachable: her body carried the host's twenty-point
/// pool, so a contact hit cost 5% of a life bar; and her `Death` row was bound
/// to a sheet row the generator named `dead` while the runtime looks for
/// `death`, so nothing could have drawn it even at zero HP.
///
/// Driven through the real app: walk her INTO a snake from the side (a side
/// contact is the one thing that hurts) and watch the whole beat.
#[test]
fn a_small_mary_o_dies_to_one_hit_and_the_level_restarts() {
    let mut app = boot();
    settle_until_playable(&mut app);

    assert_eq!(
        health(&mut app),
        Some(1),
        "she authors a one-hit body: armor absorbs, then the next hit is fatal"
    );

    let (_, snake, _) = some_snake(&mut app).expect("level 1-1 stages Solid Snakes");
    let lives_before = level(&mut app).0;

    // She goes at the snake's own centre: level with it, overlapping it, feet BELOW its top, which
    // is a side contact and cannot be read as landing on it.
    {
        let mut kin = app
            .world_mut()
            .query_filtered::<&mut ae::actor::BodyKinematics, With<PrimaryPlayer>>()
            .single_mut(app.world_mut())
            .expect("the controlled body");
        kin.pos = snake.center();
        kin.vel = ae::movement::Vec2::ZERO;
    }

    let mut saw_death_pose = false;
    let mut died = false;
    for _ in 0..600 {
        step(&mut app, idle());
        let dying = app
            .world_mut()
            .query_filtered::<&ambition_platformer2d::actor::BodyAnimFacts, With<PrimaryPlayer>>()
            .single(app.world())
            .map(|anim| anim.death_anim_timer > 0.0)
            .unwrap_or(false);
        saw_death_pose |= dying;
        if level(&mut app).0 < lives_before {
            died = true;
            break;
        }
    }
    assert!(died, "a side contact with no armor left must kill her");
    assert!(
        saw_death_pose,
        "and it must be VISIBLE — the death row plays before the level restarts"
    );

    // The beat holds, and only then does the level come back.
    let restarted = drive(&mut app, 600, |b| {
        if b.pos.distance(ae::movement::Vec2::new(snake.center().x, snake.max.y)) > 200.0 {
            return None;
        }
        Some(idle())
    });
    assert!(
        restarted,
        "past the death beat the level restarts and puts her back at spawn; \
         she is at {:?}",
        body(&mut app)
    );
}

// ── "No way to get the fire flower" ───────────────────────────────────────

/// The ?-blocks that level TOWARD the lantern, left to right.
///
///  asked of the CONTENTS, not the look. 1-1 authors five blocks wearing
/// the ?-look and two of them hold `AlwaysQuasar`, which is not on the ladder at
/// all (any form takes a quasar). [`first_power_block`] matches the LOOK, so
/// which block it names depends on the order the converter emits entities in;
/// this asks the question the ladder actually cares about.
fn ladder_blocks() -> Vec<ae::movement::Block> {
    use ambition_demo_mary_o::ldtk_vocabulary::{MaryOBlockContents, MaryOPickup};
    let room = ambition_demo_mary_o::level_1_1(&ambition_demo_mary_o::rules::mary_o_rules_of(ambition_demo_mary_o::pack::PACK.prepared()));
    let mut blocks: Vec<ae::movement::Block> = room
        .world
        .blocks
        .iter()
        .filter(|b| {
            ambition_demo_mary_o::ldtk_vocabulary::block_of(&b.name).is_some_and(|authored| {
                authored.contents == MaryOBlockContents::Toward(MaryOPickup::Lantern)
            })
        })
        .cloned()
        .collect();
    blocks.sort_by(|a, b| a.aabb.min.x.partial_cmp(&b.aabb.min.x).expect("finite"));
    blocks
}

/// Has this block given up its reward? The game's own record, same as the run
/// above uses — a block is spent by being struck, so this is the honest "did the
/// bonk land" and not a proxy for it.
fn is_spent(app: &App, block: &ae::movement::Block) -> bool {
    app.world()
        .get_resource::<ambition_demo_mary_o::powerups::SpentPowerBlocks>()
        .is_some_and(|spent| spent.is_spent(live_room(app.world()), &block.id))
}

/// Where the item wearing this sprite is, if one is in the world.
fn item_at(app: &mut App, sprite: &str) -> Option<ae::movement::Vec2> {
    world_items(app)
        .into_iter()
        .find(|(id, _)| id.as_str() == sprite)
        .map(|(_, pos)| pos)
}

/// Stand under a block and head-bonk it.
///
/// She jumps only from directly beneath the column and steers nothing while
/// airborne, which is what makes the strike inevitable rather than tuned: the
/// block is solid, so a body rising under it stops against its underside
/// whatever the jump was worth. The hold is released off the MEASUREMENT (her
/// head against the underside) rather than a frame count, so the beat stays
/// correct for a body whose height changes — the whole point here, since a grown
/// Mary-O's head is 8px higher than a small one's.
///
/// Returns as soon as the block records the strike, so a failure is a real
/// failure and not a budget that ran out one frame early.
fn bonk_from_beneath(app: &mut App, block: &ae::movement::Block, frames: usize) -> bool {
    let centre = block.aabb.center().x;
    let underside = block.aabb.max.y;
    for _ in 0..frames {
        if is_spent(app, block) {
            return true;
        }
        let Some(b) = body(app) else {
            app.update();
            continue;
        };
        // A live walker in the same stretch comes first, exactly as it does in
        // the run above: from the side it costs her the form this beat is about.
        let frame = if b.should_stomp() {
            with_jump(move_x(1.0, false))
        } else if b.on_ground && (b.pos.x - centre).abs() < 8.0 {
            // Under it: straight up. Steering while airborne is what carries her
            // over the block instead of into its underside.
            with_jump(move_x(0.0, false))
        } else if b.on_ground {
            move_x((centre - b.pos.x).clamp(-1.0, 1.0), false)
        } else if (b.pos.x - centre).abs() > block.aabb.half_size().x {
            // Airborne beside the block (a stomp bounce carries her run
            // speed): steer back under it, or she keeps going past.
            move_x((centre - b.pos.x).clamp(-1.0, 1.0), false)
        } else if b.head() > underside {
            with_jump(move_x(0.0, false))
        } else {
            move_x(0.0, false)
        };
        step(app, frame);
    }
    is_spent(app, block)
}

/// Walk into a travelling pickup until it equips. The wand walks and turns
/// at walls, so this steers at wherever it has got to — clamped short of
/// `limit_x`, because the pickup will happily walk into a pit and following it
/// there is not what is being tested.
fn chase_until_worn(
    app: &mut App,
    sprite: &str,
    row_id: &str,
    limit_x: f32,
    frames: usize,
) -> bool {
    for _ in 0..frames {
        if wears(app, row_id) {
            return true;
        }
        let target = item_at(app, sprite).map(|pos| pos.x).unwrap_or(limit_x);
        let Some(b) = body(app) else {
            app.update();
            continue;
        };
        let frame = if b.should_stomp() {
            with_jump(move_x(1.0, false))
        } else {
            let target = target.min(limit_x);
            move_x(((target - b.pos.x) / 8.0).clamp(-1.0, 1.0), false)
        };
        step(app, frame);
    }
    wears(app, row_id)
}

/// A moving jump onto the block itself.
///
/// `mount` above launches from a STANDSTILL and steers in the air, which is
/// right for the pipe (a 64px rise onto a 64px-wide mouth) and cannot work here,
/// and the arithmetic says why. A standing jump leaves the ground at 435 px/s
/// (band 1 of her phased-gravity law), runs weak gravity until it decays to
/// `held_phase_min_upward_speed`, and apexes about 145px up — while a ?-block's
/// top face is 128px over the run she walks. That is 17px of margin: her feet
/// are above the face for roughly a quarter-second, and neutral air preserves
/// momentum exactly (`air_coast_decel: 0`), so a jump that started still has
/// only `air_accel` to cross the gap with and covers about 12px of it.
///
/// So she LEAVES the ground moving, the way a player does it, and steers only
/// once she is clear of the face — the reversal on the far side of the target is
/// what stops her over a 32-pixel platform rather than past it.
///
/// `side` is which side of the block she attempts it from: `-1` left, `+1`
/// right. `backing` is the first stretch of an attempt, walking out to the
/// run-up.
fn hop_onto(b: Body, block: ae::observation::Aabb, launch_gap: f32, side: f32, backing: bool) -> ControlFrame {
    let centre = block.center().x;
    // Where she leaves the ground, and where the run-up starts.
    let mark = centre + side * launch_gap;
    let start = centre + side * (launch_gap + 48.0);
    if b.on_ground {
        if backing {
            return move_x(((start - b.pos.x) / 8.0).clamp(-1.0, 1.0), false);
        }
        // Charging at the block. She leaves the ground the moment she crosses
        // the mark, so the launch carries her walking speed into the band that
        // decides how high the jump goes.
        let past_mark = (b.pos.x - mark) * side < 0.0;
        let charge = move_x(-side, false);
        return if past_mark { with_jump(charge) } else { charge };
    }
    if b.feet() < block.min.y - 2.0 {
        // Clear of the face: steer FOR the block. Past it the input flips and
        // `air_reverse_accel` brings her back over it.
        with_jump(move_x(((centre - b.pos.x) / 24.0).clamp(-1.0, 1.0), false))
    } else {
        // Still beside it: keep the launch momentum, add nothing to it.
        with_jump(move_x(0.0, false))
    }
}

/// Climb onto the block to take what is sitting on it. The beacon is
/// `ItemMotionPlan::still()` — it waits on its block like the classic flower —
/// so unlike the wand it never comes to her and there is nothing to chase.
///
/// Returns `false` only after every run-up on both sides has been tried, which
/// is what makes a failure here a statement about the LEVEL rather than about
/// one hand-picked number.
fn mount_until_worn(app: &mut App, block: &ae::movement::Block, row_id: &str, frames: usize) -> bool {
    const ATTEMPTS: [(f32, f32); 8] = [
        (-1.0, 56.0),
        (1.0, 56.0),
        (-1.0, 72.0),
        (1.0, 72.0),
        (-1.0, 88.0),
        (1.0, 88.0),
        (-1.0, 104.0),
        (1.0, 104.0),
    ];
    const FRAMES_PER_ATTEMPT: usize = 120;
    // The first stretch of each attempt walks out to the run-up start.
    const BACKING_FRAMES: usize = 40;
    for frame_index in 0..frames {
        if wears(app, row_id) {
            return true;
        }
        let Some(b) = body(app) else {
            app.update();
            continue;
        };
        let attempt = frame_index / FRAMES_PER_ATTEMPT;
        let (side, launch_gap) = ATTEMPTS[attempt % ATTEMPTS.len()];
        let backing = frame_index % FRAMES_PER_ATTEMPT < BACKING_FRAMES;
        step(app, hop_onto(b, block.aabb, launch_gap, side, backing));
    }
    wears(app, row_id)
}

/// A GROWN Mary-O bonks a ?-block and ends up wearing the fire flower.
///
/// This is the decision procedure for that report, and either result closes it: if it passes, the
/// level CAN hand it over and nothing in the game says so; if it fails, the level cannot.
///
/// The three claims it makes, in the order they can fail:
///
/// 1. 1-1 authors more than one ladder block. Nothing pays the beacon to a
///    small Mary-O, so a level with one ?-block can never produce one however
///    well it is played.
/// 2. A block struck by a GROWN body pays the BEACON, not another wand. That
///    is `next_rung_toward` seen from outside — the rung is chosen from what she
///    wears, and nothing had ever asked it that question through the real
///    movement kernel.
/// 3. She can reach what it paid. The beacon does not travel; it waits on
///    the block that produced it, so collecting it is a second platforming act
///    and the one the report is most likely to have been about.
#[test]
fn a_grown_mary_o_bonks_a_question_block_and_wears_the_fire_flower() {
    use ambition_demo_mary_o::powerups::{
        CINDER_BEACON_ID, CINDER_BEACON_SPRITE, STAR_WAND_ID, STAR_WAND_SPRITE,
    };

    let mut app = boot();
    settle_until_playable(&mut app);
    assert_scripted_input_reaches_the_sim(&mut app);
    // This run's claims are about the block ladder, so the walkers are taken
    // out of the question, as `scripted_level_run` takes them out of the pipe
    // run. The controller stomps by the phase of its hops. That stomped a
    // walker 28 px wide; it meets the leading edge of one 56 px wide
    // (2026-10-08, the enemies doubled) and the attempt ends under the first
    // block. `course_playthrough` is the run that plays against the walkers.
    {
        let mut q = app
            .world_mut()
            .query_filtered::<&mut ambition_platformer2d::actor::BodyHealth, With<PrimaryPlayer>>();
        let world = app.world_mut();
        for mut health in q.iter_mut(world) {
            health.health.invulnerable.set(
                ambition_platformer2d::actor::Invulnerability::SCRIPTED,
                true,
            );
        }
    }

    let ladder = ladder_blocks();
    assert!(
        ladder.len() >= 2,
        "1-1 must author at least TWO blocks that level toward the lantern, or \
         the fire form is unreachable in it by construction: a small Mary-O is \
         paid the wand by the first one, so the beacon needs a second. Authored: \
         {:?}",
        ladder.iter().map(|b| b.name.clone()).collect::<Vec<_>>()
    );
    let first = ladder[0].clone();
    let second = ladder[1].clone();
    let pits = pits();
    // Chasing the wand stops at the first pit's lip: the pickup walks, and the
    // pit is not what this run is testing.
    let safe_x = pits
        .first()
        .map(|&(left, _)| left - 24.0)
        .unwrap_or(f32::MAX);
    eprintln!(
        "ladder blocks {:?}; pits {pits:?}",
        ladder.iter().map(|b| b.aabb).collect::<Vec<_>>()
    );

    // ── HARNESS: get grown, through the real ladder ───────────────────────
    let struck_first = bonk_from_beneath(&mut app, &first, 400);
    assert!(
        struck_first,
        "HARNESS: she never struck the first ladder block, so this run has said \
         nothing about the flower. She is at {:?} and the underside is {:.1}",
        body(&mut app),
        first.aabb.max.y
    );
    let took_the_wand = chase_until_worn(&mut app, STAR_WAND_SPRITE, STAR_WAND_ID, safe_x, 600);
    assert!(
        took_the_wand,
        "HARNESS: she never caught the wand the first block paid, so she cannot \
         arrive at the second one grown. She is at {:?}, items are {:?}",
        body(&mut app),
        world_items(&mut app)
    );
    assert_eq!(
        worn_form(&mut app).as_deref(),
        Some(TALL_ID),
        "HARNESS: the wand is what makes her grown"
    );

    // ── HARNESS: carry the form to the second block ───────────────────────
    let reached = run_right_to(&mut app, second.aabb.center().x, &pits, 1200);
    assert!(
        reached,
        "HARNESS: she stalled on the way to the second ladder block at {:?}",
        body(&mut app)
    );
    let still_grown = body(&mut app).expect("she is in the world").is_tall();
    assert!(
        still_grown,
        "HARNESS: something took the wand off her between the two blocks, so the \
         block she is about to hit will pay a WAND and this run cannot answer the \
         question. Worn form is {:?}",
        worn_form(&mut app)
    );

    // ── THE MEASUREMENT ───────────────────────────────────────────────────
    let struck_while_grown = bonk_from_beneath(&mut app, &second, 400);
    assert!(
        struck_while_grown,
        "a GROWN Mary-O must be able to strike a ?-block at all — the blocks sit \
         four tiles over the run she walks, and her head clears the underside by \
         more when she is tall than when she is small. She is at {:?}",
        body(&mut app)
    );
    let paid = item_at(&mut app, CINDER_BEACON_SPRITE);
    assert!(
        paid.is_some(),
        "the block a GROWN Mary-O struck must pay the BEACON — the rung is chosen \
         from what she wears, and a second wand here would mean the fire form is \
         unreachable however well the level is played. Items in the world: {:?}",
        world_items(&mut app)
    );
    eprintln!("the grown bonk paid a beacon at {paid:?}");

    let wore_it = mount_until_worn(&mut app, &second, CINDER_BEACON_ID, 1000);
    assert!(
        wore_it,
        "and she must be able to REACH it: the beacon waits on the block that \
         paid it, so getting it means climbing onto that block. She is at {:?} \
         and it is at {paid:?}",
        body(&mut app)
    );
    assert_eq!(
        worn_form(&mut app).as_deref(),
        Some(FIRE_ID),
        "wearing the beacon puts her in the fire form"
    );
    assert!(
        body(&mut app).expect("she is in the world").is_tall(),
        "and the fire form is the same height as the grown one — the beacon is a \
         step up the ladder, never a step off it"
    );
}

/// The live room the course is in: this fixture is one room, and a block is
/// spent in its own live room.
fn live_room(world: &World) -> ambition_platformer2d::session::LiveRoomInstance {
    *ambition_platformer2d::session::sole_live_room_component(world).expect("the course is one live room")
}
