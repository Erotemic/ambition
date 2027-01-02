//! Backend-neutral rollback schema metadata.
//!
//! Gameplay domains declare typed rollback obligations through
//! `ambition_platformer2d_core::snapshot::RollbackRegistrar`. This module records the exact
//! managed schema those declarations describe; concrete rollback hosts install storage/checksum
//! machinery separately.

use std::collections::BTreeMap;
use std::fmt;

use bevy::prelude::*;

use crate::content_identity::SnapshotSchemaFingerprint;

/// Same-build rollback compatibility version.
///
/// Bump this for incompatible changes to registered state, encodings,
/// checksum projections, or deterministic simulation behavior. A stable
/// registry dump does not prove the encoded payload is unchanged. Do not
/// reuse retired wire discriminants for different operations. Peers with
/// different schema versions must not exchange rollback state.
/// 350 -> 351: `resource.day_clock` (`ambition_time::DayClock`, the time of
/// day: a day number and the seconds into it) joins the canonical rollback
/// state. One row is added and one type is encoded.
/// 351 -> 352: a fighter brain's reaction varies at each decision (the
/// view's age is drawn from its noise stream), and the brain's checksum
/// projection carries that age. Two builds on either side play different
/// CPUs from the same inputs.
/// 352 -> 353: `portal.backside` (`PortalBackside`, a body on the back of a
/// portal pair) joins the rollback state, and portal transit changes with it:
/// a crossing begins only from a portal's face, and a body that cuts a
/// portal's plane past an end of its opening is snagged and not taken.
/// 353 -> 354: a body in two places (`docs/planning/engine/portals-a-body-in-
/// two-places.md`). `boss.limb_strike_box` (`LimbStrikeBox`, the damage box a
/// boss's limb carries) joins the rollback state. A strike that reaches
/// through a portal pair hurts at its far end, a body half through is hit at
/// both, a held body is threaded and not moved by a pair, and a body in a
/// pair collides with what is in front of its far end.
/// 354 -> 355: a swept portal crossing takes a body only if it fits the
/// opening where its centre crosses (not where its step ends), the rescue only
/// a body in line with the opening, and a shot's contacts end only where that
/// crossing takes it; a glued pair carries what is in front of the far end by
/// its exact turned region, every corner mapped.
/// 355 -> 356: `boss.attack_intent` (`BossAttackIntent`) carries the authored
/// windup and strike lengths of the step's beat (two `f32`s), and a boss
/// bakes one move for each distinct beat. Each pattern step plays at its own
/// lengths; before, a move kept the lengths of its first occurrence.
/// 356 -> 357: `combat.ray_strike` (`RayStrike`, a ray's line on its strike:
/// the volume that hurts and the line that is drawn) joins the rollback state.
/// A held ray is cast through the portal pairs each tick it is asked for.
/// Also recorded at 357: `035706e4f`'s codec change, which shipped under 356
/// unrecorded: a skirmisher brain's state encodes its ranged volley (cooldown,
/// orbit phase, volley phase and aim), and `ActorControlFrame` its
/// `ranged_aim_held` bool.
/// 357 -> 358: `combat.ray_strike` is value-probed (its line and look):
/// a held ray is cast again each tick, so presence alone could not find a
/// replay that put it elsewhere.
/// 358 -> 359: `smash.placed_spring` (`PlacedSpring`) leaves the rollback
/// state. A plate is a module entity (`ability.module_entity`), whose value
/// now also carries the box bodies touch and the spawn's params, and its
/// clocks and uses are the module record `smash/spring.plate`.
/// 359 -> 360: `AxisJumpLaw` gains `SquatDecided` (wire code 2, one `f32`:
/// the short hop's fraction of the launch), the platform fighter's jump, in
/// the motion model's encoded tuning. The encoded ability tuning gains
/// `spot_dodge_endlag` (`f32`), and the axis maneuver state `air_dodge_push`
/// (`Vec2`), what an air dodge put in and still has to run down. The encoded
/// locomotion gains `launch_decay` (`f32`).
/// 360 -> 361: the encoded ability tuning gains the directional air dodge's
/// window and endlag and both air dodges' landing lags (four `f32`s), and
/// the axis maneuver state `air_dodge_directional` (`bool`).
/// `projectile.launch` (`ProjectileLaunch`, two `f32`s: base and growth)
/// enters: a shot that carries one launches like a hitbox, growing with the
/// victim's damage, instead of the fixed projectile nudge.
/// 361 -> 362: `boss.death_animation` (`BossDeathAnimation`) is
/// `body.death_beat` (`DeathBeat`), on every body that can die: the death
/// row's length, the time since the body died, and what its corpse does.
/// 362 -> 363: `boss.encounter`'s cursor encodes the boss's `scale` (one
/// `f32`): a conductor may grow its boss (`ambition.boss.scale`).
/// 363 -> 364: `actor.brain`'s cursor encodes a `MeleeBrute`'s hit and run
/// (wire tag 6: whether its swing was live, a `bool`, and how long it still
/// backs off, an `f32`).
/// 364 -> 365: `actor.worn_skin` (`WornSkin`, a clone of a character id)
/// enters: the look a Smash seat is drawn in, art only.
/// 365 -> 366: `actor.brain`'s cursor encodes more of a `MeleeBrute` (wire
/// tag 6): the route a brute that navigates follows (as Roam's), and its
/// tactics: its health last tick (`f32`), whether it closes in (`bool`), how
/// long it has held (`f32`), and how many swings it has made (`u32`).
/// The same version also covers 6c6cb479d, which landed at 365 with no bump:
/// `actor.control`'s fire request and `MovePlayback`'s aim each carry the
/// point a brain aimed at (`ActorFireRequest::at`: a `bool`, then a `Vec2`).
/// 366 -> 367: guards (`ambition_combat::guard`). `body.guard_state`
/// (`GuardState`, clone, checksummed: run, since_deflect_s, deflects,
/// broken_s) and `message.deflected_body_hit` enter, and `GuardVolumes` is
/// declared derived; `actor.brain`'s `MeleeBrute` cursor (wire tag 6) adds its
/// counter: the deflects it has seen (`u32`) and when it answers (`bool`,
/// `f32`).
/// 367 -> 368: passages and held sticks. `actor.zone_passage` (`ZonePassage`,
/// clone: a body going through a door or a gate between worlds, and the crossing
/// it records) and `actor.held_control_frame` (`HeldControlFrame`, clone: the
/// body frame a held movement stick was pressed in) enter.
/// 368 -> 369: `resource.pending_lifecycle_commit` encodes, after the pending
/// intent, the last intent withdrawn without a commit (`bool`; then the frame
/// that recorded it and the frame it left on, two `i32`s, and the intent), so
/// a rollback host retires the load opened for it once that frame is
/// confirmed.
/// 369 -> 370: a dilation's remainder moves from the Smash demo to the combat
/// engine, which now owns the countdown (`ambition.combat.dilate_time`):
/// `smash.time_dilated` leaves and `body.time_dilated` (`TimeDilated`, clone,
/// the same `f32`) enters.
/// 370 -> 371: a body's statuses (`ambition.body.hold_status`): the combat
/// engine no longer keeps a dilation's clock, its module does in its body
/// records. `body.time_dilated` leaves and `body.statuses` (`BodyStatuses`,
/// clone: the kinds a body holds) enters.
/// 371 -> 372: the homing dash is a module, its clock and direction a record
/// on the fighter (`extension.body_records`): `smash.homing_dash` leaves.
/// 372 -> 373: a counter's answer is a module's (`ambition.combat.parried`,
/// `hit_reaction`): `derived.tick_parries` (`TickParries`, the parries an
/// answer may name, rebuilt each tick) enters.
/// 373 -> 374: the delayed mark is a module (`ambition.combat.struck`): its
/// clock is a record and a status on the marked body. `smash.body_mark` and
/// `smash.seat_credit_stand_in` leave; `body.status_clocks` (`StatusClocks`,
/// clone: how much of each status is left) and `combat.credit_stand_in`
/// (`CreditStandIn`, clone: the owner of a blast whose credited body left)
/// enter.
/// 374 -> 375: the bomb and the mine are modules: each is a module entity
/// that is a held item (`ambition.world.spawn_module_item`); the bomb's fuse
/// is a record on it, and a mine arms as it ages (`ModuleEntity` gains its
/// spawner and its age). `smash.live_bomb` and `smash.placed_mine` leave.
/// 375 -> 376: the steered bolt is a module: a module entity flown by the
/// module, its heading in a module record; `smash.steered_bolt` is gone.
/// 376 -> 377: the tether is a module: its reel is a record and a status on
/// the fighter; `smash.tether_reel` is gone.
/// 377 -> 378: the portal recovery is a module: a held portal pair kept by a
/// status on the fighter; a held pair is its module's (not its entry's),
/// remembers its phase and whether it was used; `smash.move_placed_portal`
/// is gone.
/// 378 -> 379: the shark ride is a module: a summoned body may hold statuses
/// from birth, and a riderless shark's way out is a record on it and a course
/// it holds (`body.commanded_velocity`); `smash.departing_mount` is gone.
/// 379 -> 380: the gate network: its live links, open terminal, reports and
/// recent addresses (`resource.gate_network_state`) and the terminal's
/// request channel (`message.gate_terminal_intent`).
/// 380 -> 381: a summon names its calling; a companion (the puppy-slug gun's
/// slug) is built by the summon executor and marked `actor.summoned_companion`
/// (`SummonedCompanion`, clone). `ability.puppy_slug_ally` is gone.
/// 381 -> 382: `player.projectile_state` (`PlayerProjectileState`) encodes the
/// shot that waits for the cooldown (`buffered`: its kind, charge tier and the
/// time it still waits).
/// 382 -> 383: `ProjectileGameplay` encodes how a shot leaves a floor it
/// bounces on (`rebound`: its restitution and its least speed), so a peer
/// flies the hops of a Mario fireball as the firer does.
/// 384 -> 385: `resource.possession_state` stores each seat's possession and
/// gesture state. Its probe includes seat keys, timers, and input edges.
/// 385 -> 386: body recovery timers use proper time for every body. Hitstop
/// expiry uses the unscaled simulation step for every body. Observer time
/// requests follow the driven body instead of its home identity.
/// 386 -> 387: the locomotion parameters carry `dash_deflection`, the stick
/// push that dashes rather than walks (one f32 in the motion-model codec).
/// 387 -> 388: the locomotion parameters carry `walk_speed`, and the maneuver
/// state carries `air_dodge_up`, the aimed air dodge's angle (two f32s in the
/// motion-model codec).
/// 388 -> 389: the locomotion parameters carry `balance`, whether the body
/// stands by its centre of gravity (a bool and, when it does, two f32s in the
/// motion-model codec).
/// 389 -> 390: `actor.brain`'s `MeleeBrute` cursor (wire tag 6) adds its
/// notice beat (`MeleeTactics::notice_s`): whether it has seen its foe
/// (`bool`) and how long it still stands and looks (`f32`).
/// 390 -> 391: a body's encoded locomotion (`AxisLocomotion`) adds
/// `holds_facing_in_air` (`bool`), the opt-in air facing lock.
/// The same version covers the fighter brain's tactical intent in
/// `ambition_characters`' snapshot codec (66537d545), recorded with it.
/// 391 -> 392: the floor game's pictures. The maneuver state carries the
/// launch's direction (`u8`, 0 for none), which way up a prone body lies
/// (`bool`) and the getup it took (`u8`), in the motion-model codec; and
/// `BodyCombat` carries `struck_height` (`f32`), where the last accepted hit
/// landed.
/// 392 -> 393: a resolved hit updates the victim's perception memory in the
/// damage tick, before the next rollback snapshot. Derived item, gate,
/// camera-framing and fixed-step inputs have explicit owner declarations.
/// 393 -> 394: projectile allegiance captures the driving participant at launch.
/// Damage, clash and perception use that control state after the firer leaves.
/// The codec ledger also records the fighter notice and idle-health fields.
/// 394 -> 395: the scoped participant damage rule is an immutable session
/// input covered by prepared content identity. Combat owns the shared captured
/// allegiance of projectiles and detached volumes, including participant identity.
/// A fixed strike records whether it published its feature pulse.
/// 395 -> 396: damage-box requests capture room, session, round and allegiance
/// before materialization. Combat owns their channel; summons have their own
/// request. Unknown blast credit no longer creates a temporary body.
/// Extension requests capture source facts before the retirement stage.
/// 396 -> 397: scripted strikes use the shared body resolver and scoped
/// hitbox lifetime. Each player body consumes its resolved damage and uses
/// its own seat's transition hold when it records a safe position.
/// Up interaction gestures yield to jump and combat until Up is released.
/// 397 -> 398: body ability snapshots include solid-wall blink traversal.
/// Developer ability admission can lend God Blink to controlled bodies.
/// 398 -> 399: fixed strikes carry their semantic cause. Projectile splashes
/// use scoped body contacts and retain launch allegiance and move credit.
/// Axis sweeps require positive overlap across the moving axis.
/// 399 -> 400: thrown inventory bombs use scoped environmental strikes.
/// The blast can damage all bodies in range, including the thrower.
/// Resolved body hits retain the resolver's self-damage decision.
/// A shark charge crash names only the crashing body.
/// 400 -> 401: passage exits sweep the held body against its live room solids.
/// A doorway animation cannot leave a body inside the next platform.
/// Swept collision keeps every positive impact time, including near faces.
/// 401 -> 402: developer blink can hold an unrestricted placement.
/// 402 -> 403: God Blink changes destination selection only; normal physics follows.
/// 403 -> 404: transformation requests retain named clips and their wall clocks.
/// Replacing a beat releases its previous clock and invulnerability claims.
/// 404 -> 405: decisions and movement share the same entry-state body contacts.
/// 405 -> 406: body hits name resolved recipients; shells retain kick credit.
/// Strikes carry explicit per-body exclusions independently of hit history.
/// 406 -> 407: all health restoration requests name one body.
/// Item use and ability equipment requests name their acting participant.
/// 408 -> 409: session membership is independent of devices and body control.
/// 409 -> 410: shared item support and committed swallow fetch attempts.
/// 410 -> 411: pending and withdrawn lifecycle intents retain restore keys.
/// Clone snapshots keep local scopes; peer checksums use the shared projection.
/// 411 -> 412: switches retain acting bodies; terminal uses and replies belong to those bodies.
/// 412 -> 413: room preparation continuity is captured on the simulation timeline.
/// 413 -> 414: bounded melee steps end their side motion without changing fall speed.
/// Gate connections route both ways; travel intents retain their source zone.
/// Room transfers retain all selected bodies and their individual arrivals.
/// Relative arrivals retain a live body reference until the commit frame.
/// Party travel rules and exact exit agreements belong to session rollback state.
// Body material scale and orientation are persistent state.
// Portal steps retain the start pose and the host's displacement and turn.
// Root motion samples retain their interval within the world tick.
// 428 -> 429: item motion uses shared body state; custody derives world presence.
// 429 -> 430: motion records encode their departure material.
// Room capabilities scope body admission and portal geometry.
// Canonical block contacts and initial-overlap policy change contact results.
// 430 -> 431: rays query full cross-sections on each admitted chart leg.
// 431 -> 432: body material keeps wide room axes; motion records include source turns.
// Physical material replaces separate roll and support-orientation state.
// 432 -> 433: a menu's stow of a hand is a stamped request (`ItemStowRequested`).
// 433 -> 434: a seat's leave is a stamped request (`ParticipantLeaveRequested`).
// 434 -> 435: pending hits retain accepted material contact and target paths.
// 435 -> 436: authored NPC life and visit state joins the merged snapshot.
// 436 -> 437: a `Life` carries its claim on a thing and why its plan was made.
// 437 -> 438: a talked-to life stops its plan, and a failed step replans.
// 438 -> 439: each character's last life joins the snapshot and catches up.
// 439 -> 440: saved NPC lives and native portal body contacts join the merge.
// 440 -> 441: distinguish the combined save and portal snapshot.
// 441 -> 442: a skirmisher's brain cursor carries its notice beat.
// 442 -> 443: the day clock is in the save.
// 443 -> 444: a room's spent cells are logged for its rewind.
// 444 -> 445: a room's flag writes are logged for its rewind.
// 445 -> 446: a room's wave clears are logged for its rewind.
// 446 -> 447: the bookings of NPC lives are in the save.
// 447 -> 448: a room's pickups' quest causes are logged for its rewind.
// 448 -> 449: a live holder's hours are booked for the time held.
// 449 -> 450: the impact freeze keeps each held room's expiry.
// 450 -> 451: each live room's eased clock scale joins the snapshot.
// 451 -> 452: a room's hold and clock scale move onto its root, so a room
// rewind restores them.
// 452 -> 453: the conversation's changes are logged in their rooms for a
// room's rewind.
// 453 -> 454: a playing cutscene keeps the room it plays for.
// 454 -> 455: the bag log keeps what a room's conversation added to the
// bag.
// The item material basis and room cutscene log are canonical rollback state.
// 458 -> 459: the portal gun is an ordinary held item; the portal crate
// registers a `PortalGenerator` and its gestures, and no gun pickup.
// 459 -> 460: `boss.encounter`'s cursor encodes the conductor's health floor
// (`ambition.boss.health_floor`).
// 460 -> 461: a body's frame material keeps its scale and parity through a
// checkpoint save and an admitted arrival (8f3e7ab968).
// 461 -> 462: a cutscene beat can be a `Fall` (a scripted death).
// 462 -> 463: the session's `ParticipantRecovery` rule (derived, immutable).
// 463 -> 464: `RecoverAtCheckpoint` is cleared on rollback; `LifeLedger` is
// value-checksummed.
// 464 -> 465: a death's fee and its parcels (`DeathFees`), and the parcel's
// `ReturnedCoins` mark.
// 465 -> 466: an authored checkpoint asked from dialogue
// (`CheckpointEstablishRequested`, `PendingAuthoredCheckpoint`).
// 466 -> 467: what conversations moved in the bag since the checkpoint
// (`BagChangesSinceCheckpoint`).
// 467 -> 468: a save's dialogue visit names its seat (Q134), in the save's
// serde checksum.
// 468 -> 469: the cutscene trigger queue rewinds with the playback
// (`cutscene.trigger_queue`).
// 469 -> 470: `AbilitySet` encodes `ranged`, the shot permission a room can
// withhold (level 1's kit).
// 470 -> 471: a cutscene beat can be a `Command` or a `WaitFor` (story
// sequences); a directed body's `actor.leaving` zone.
// 471 -> 472: a cutscene beat can be a `CameraRelease`.
// 472 -> 473: a body a scene posed (`actor.posed`).
// 473 -> 474: the swallows' fetch is a script; `content.swallow_fetch` is gone.
// 474 -> 475: a body's form sizes, from its character's row (`body.forms`).
// 475 -> 476: a body's live numeric effects (`body.effects`); the momentum
// boost and the axis gravity pair leave `actor.motion_model`.
// 477 -> 478: the gravity turns rooms made, which a room rewind puts back
// (`resource.gravity_turns_in_rooms`).
// 478 -> 479: the death fee changes rooms made, which a room rewind puts back
// (`death.fees_in_rooms`).
// 479 -> 480: the portal phase changes rooms made, which a room rewind puts
// back (`resource.gate_portal_phases_in_rooms`).
// 480 -> 481: the portal frame history changes rooms made, which a room
// rewind puts back (`resource.portal_frames_in_rooms`).
// 481 -> 482: the switch writes rooms' presses made, which a room rewind puts
// back (`resource.switch_presses_in_rooms`; retired 2026-12-06: a room's
// switch write is held until its tick is confirmed, `HeldSaveWrites`).
// 482 -> 483: cutscene playback retains its selected game skip timing.
// 483 -> 484: contact policy, hitlag SDI, and launch tech policy rewind with bodies and shots.
// 484 -> 485: `AbilitySet` encodes `blink_slow`, the aim's time slow a worn
// row can withhold (Precision Blink's level 2).
// 485 -> 486: action mailboxes and room caller sequences join the canonical
// simulation state. Flag requests use native batches. The orchard branch adds
// the hanging-item countdown at the same version.
// 486 -> 487: the merged schema contains both sets of state.
// 487 -> 488: bounded body-query facts remain available for their replies.
// 488 -> 489: current projectile credit survives ownership transfer and reconstruction.
// 489 -> 490: captured projectile emissions cross ticks in a cloned, remapped queue.
// 490 -> 491: native hits and detached strikes retain source identity and credit.
// 491 -> 492: pending projectile emissions retain their creation reply tickets.
// 492 -> 493: observer-local pending projectile outcomes rewind with their scope.
// 493 -> 494: bag history includes quantities, room writes and retention authority.
// 494 -> 495: a technique transit remains on its body for the next tick.
// 495 -> 496: object occurrence stamps and their room counters replace mailbox
// identities. Mailboxes receive the occurrence when an action starts.
// 496 -> 497: callback delivery retains attempts, fault status, and acknowledgement state.
// 497 -> 498: action mailboxes retain unreserved submission refusals.
// 498 -> 499: typed object references and action subjects include room or session allocation scope.
// 499 -> 500: private behavior instances retain method bindings, parameters and directed call delivery.
// 500 -> 501: private object state inherits owner scope; behavior ownership has one canonical link.
// 501 -> 502: object method completions retain bounded return data with their caller.
// 502 -> 503: cost-refused invocations publish correlated native rejection before request retirement.
// 503 -> 504: runtime publication includes private state in the occurrence range and visibility boundary.
// 504 -> 505: addressed calls and outcomes share age order and one receiver budget.
// 505 -> 506: private behaviors retain resolved references from atomic native construction.
// 506 -> 507: bound external references are data; binding admission does not query foreign liveness.
// 507 -> 508: private instances retain declarative subscriptions and typed native fact delivery.
// 508 -> 509: the combined schema includes native fact journals and scripted snake shell state.
// 509 -> 510: local calls retain their admitting authority and caller-owned lifetime watches.
// 510 -> 511: native activation revisions and local call closure use replay-safe provenance.
// 511 -> 512: a technique's ask to slow the primary observer's clock rolls back with its body.
// 512 -> 513: BodyCombat encodes its paralysis timer.
// 513 -> 514: BodyCombat encodes its bury timer.
// 514 -> 515: BodyCombat encodes its freeze timer.
// 515 -> 516: BodyCombat encodes its crumple timer and the collapse it owes.
// 516 -> 517: the session root keeps the world value changes its entries have not heard.
// 517 -> 518: a scope keeps the cutscenes it asked for until they are answered.
// 518 -> 519: a body keeps the rides it summoned with a reply until they are answered.
// 519 -> 520: a subscriber keeps the retirements it has heard.
// 521 -> 522: the playing cutscenes are a list, one per room, each with its own
// skip hold (`cutscene.skip_hold` is gone); the room log keeps each room's.
// 522 -> 523: FighterStocks encodes the damage a respawn comes back on.
// 523 -> 524: a cutscene script encodes its roles, and a playing cutscene (and
// the room log's state) the bodies its roles were bound to (SS7).
// 524 -> 525: a cutscene's playback encodes whether its presentation was
// skipped (SS8).
// 525 -> 526: the interaction selection is a derived resource of gameplay
// (`derived.interact_selection`, I1).
// 526 -> 527: the mount's press projection names what each selected press
// does (`derived.mount_presses`), replacing the claimed-press list (I2).
// 527 -> 528: Mary-O's pocket quasar is its own application on the body
// (`content.mary_o_pocket_quasar`), owning the star's one interval (6b).
// 528 -> 529: `BodyEffects` encodes one application per source, its terms
// under one interval, instead of a timed instance per (source, attribute) (6c).
// Encounter lifecycle snapshots include the attempt count; music claims include each source and attempt.
// 530 -> 531: a remembered actor encodes its observed liveness and its
// evidence source and cut (OBS2).
// 531 -> 532: `ability.ride_summons` is gone; the summon executor answers a
// ride at its commit, so no pending-summon row is rewound (AC1).
// 532 -> 533: the portal generator answers each toggle
// (`message.portal_generator_toggled`), cleared on rollback (I2).
// 533 -> 534: a move playback encodes the ranged source its use was admitted
// with (`MovePlayback::ranged_source`, ACT1).
// 534 -> 535: a body's action share for the step (`derived.body_action_step`,
// ACT2) and a module's observation (`derived.module_observation`, OBS3) are
// declared derived components.
// 535 -> 536: a body's control encodes whether its attack aim came from an
// independent aim stick (`ActorControlFrame::attack_axis_from_aim_stick`, IN2).
// 536 -> 537: a body's gameplay clock dilation (`actor.clock_dilation`, the
// time-scale status) is its own canonical component, apart from its
// proper-time rate.
// 537 -> 538: a pending fireball charge encodes the seat that began it
// (`PlayerProjectileState::charge_driver`, IN5).
// 538 -> 539: the item owner retains every live and dormant mint recipe on the
// session root (`resource.retained_mint_recipes`, IR2); the save's minted rows
// are only its export.
// 539 -> 540: a body whose role states its flight over its character's (a
// boss) carries `actor.flight_stated_by_role`, which a change of form leaves
// alone (FORM-REBIND); the persona baseline's probe covers its applied form.
// 540 -> 541: an actor route's continuation is its prepared path phase
// (`actor.motion_path` encodes the phase bits, not a segment and direction;
// PATH1), and a platform path's RON carries the prepared path and phase. The
// cutscene's authored wait-until/allow-damage/camera-track beats (9071f13cc,
// b05b15fa4) had changed its bytes without a bump; this one records them.
// 541 -> 542: an actor route is its ordered target and direction
// (`actor.motion_path`), advanced from accepted arrival; the phase it carried
// for one release is gone (PATH2).
// 542 -> 543: a scripted lift's occurrence (`entity:mechanism_lift`) is an
// object GGRS reproduces, so a caller can retire the lift alone (W2).
// 543 -> 544: a scripted door (`entity:mechanism_door`, with its open state
// `entity.mechanism_door`) is an object of its own live room (W2).
// 544 -> 545: a body's sweep (`body.sweep_sample`) carries the portal links
// its travel was accepted under (open, straddled, closed), so generic transit
// does not cross what the kernel refused (portal P2/M1).
// 545 -> 546: a roaming brain's state carries its clock, its next look and
// its navigation task, and a nav follower its time left (bfb9e94fc and
// a82dd1a95 changed these bytes without a bump; this one records them).
// 546 -> 547: a body that crossed a root this tick carries the travel it made
// before the crossing (`portal.crossed_travel`, derived), so contact reads the
// tick's whole path across a portal (portal M1).
// 547 -> 548: stale wall velocity age stops at its freshness limit. The
// movement kernel can reuse a settled step from the same saved state.
// 548 -> 549: register the body animation history that advances on each tick.
// 549 -> 550: a body's sweep (`body.sweep_sample`) names the simulation step
// that made it (`tick`), so a reader can tell a skipped step's record from
// this step's travel (portal M1a). The codec-shape baseline is re-recorded
// here; 548 had changed the motion codec's shape without recording it.
// 550 -> 551: `AbilitySet` encodes the dash styles `surge_dash` and
// `phase_dash` (Dash II and III). The codec-shape baseline is re-recorded
// here; 90dfa7a6d had changed `ambition_characters`' snapshot shape without
// recording it.
// 551 -> 552: `WireState` encodes a held rope (a grapple's): `held`,
// `reel_speed`, `min_length`, `max_length`, `release_hop`. The fields are
// listed in `axis_fields!`, which the codec-shape check does not read, so its
// baseline did not move.
// 552 -> 553: Save the selected target of a strike and the ray jump settings
// of a deferred hit.
// 553 -> 554: A crushed body's `Squash` is probed by value; the baseline
// records it and the portal and obstruction rows that joined without a bump.
// 554 -> 555: `ProjectileView` leaves the derived rows; it rebuilds in
// `Update`, outside the rewinding schedule.
// 555 -> 556: a blink's minimum preparation (Q179). `AxisManeuverState`
// encodes `blink_release_pending` and `blink_pending_dir`, and
// `TraversalAbilityTuning` encodes `blink_min_preparation`. These are
// `axis_fields!` entries, which the codec-shape check does not read.
// 556 -> 557: a hit's occurrence (CLIP1). `BodyCombat` counts registered
// strikes (`struck_occurrence`), so a second hit on the same recoil row
// restarts the row, and a resimulated hit restarts it where the original did.
// 557 -> 558: a held portal pair keeps its room (portal R5).
// `HeldPortalPairs`' cursor encodes each record's lease room, which a
// retired room's ends no longer carry.
// 558 -> 559: a held portal pair's request receipt (portal R5).
// `HeldPortalPairs`' cursor encodes whether each slot's latest ask was taken.
// 559 -> 560: composed cutscenes and decisions (Monty show). A cutscene beat
// encodes `Sound` and `Branch`; a queued cutscene trigger encodes the scene a
// script composed, if it carries one.
// 560 -> 561: the stage of a scene (Monty show). A live room's root keeps
// its set pieces (`room.set_pieces`) and the `present_when` answers it last
// acted on (`room.presence`); a knocked-out body keeps its flight
// (`body.launched`). A `CameraPan` beat encodes its `zoom`.
// 561 -> 562: a scripted lift's occurrence (`entity.mechanism_lift`) saves
// the platform row it names, so a restore that recreates the entity can
// retire its lift again.
// 562 -> 563: door locks. Each lock's phase (`resource.door_lock_phases`):
// locked, open, or opening or closing with its elapsed time.
// 563 -> 564: Save the launch velocity and time of a released pickup.
// 564 -> 565: Save pending boss selections and the GNU-ton duel cursor.
// 565 -> 566: Save the surface contact from the last conducted limb pose.
// 566 -> 567: Tick module entities and apply their pulls on their room's clock.
// 567 -> 568: A direct crossing's decision (`actor.departure_decided`) waits
// for its tick to be confirmed under a room-rewinding host (XR4).
// 568 -> 569: Save the environmental profile and the route timing witness.
// 569 -> 570: A scene's departure into a live room (`actor.departed`).
// 570 -> 571: What a scene took a body over from (`actor.directed_from`).
// 571 -> 572: `AbilitySet` encodes `burst_dash` (the burst is the dash on the
// ground too, the robot's kit).
// 572 -> 573: Restore the reaction clock with the body that owns it.
// 573 -> 574: Restore the shield-break occurrence with the shield.
// 574 -> 575: Restore the floor selected by a sustained recovery.
// 576 -> 577: Restore the facts an assembly grants a body once: that its
// brain was assigned (`actor.assigned_brain`) and which of its moves drive
// the limbs of a host it rides (`limb.routing`).
// 577 -> 578: `actor.summoned_to_the_fight` is `actor.knows_the_fight`: the
// fact a summon into a fight and a match seat both state.
//
// From 578 the version moves only for what the rows cannot show: encoded bytes
// (`scripts/measure/rollback_codec_shape.py`) and a custom checksum's
// projection under an unchanged row. A row added, removed or renamed moves the
// fingerprint by itself (`mechanical_dump`); record it with
// `python3 scripts/regen/rollback_schema.py`.
// 578 -> 579: a held portal pair counts the crossings out of it.
// `HeldPortalPairs`' cursor encodes each record's crossings by its holder,
// the end it last came out of, and other bodies' crossings.
// 579 -> 580: An attack gesture can store ordinary attack intent on its own.
// 580 -> 581: The bag's checksum hashes each held item's catalog index and
// count (the catalog is content-defined; it has no 24 slots), and a cutscene
// role encodes the late casts `FirstOf` and `HeldBy`.
// 581 -> 582: A buffered special press also stores its analog aim.
// 582 -> 583: GNU-ton stores the body bindings across a controller handoff.
// 583 -> 584: GNU-ton's shoulder duel stores the fighter brain it rests.
// 584 -> 585: A live room's definition is a shared handle cloned into each
// frame and checksummed by its address, not an encoded catalog index; the
// room set's checksum hashes the activation and start room ids.
// 585 -> 586: The save's serde form, which its checksum hashes, keeps native
// domains' durable sections in one keyed map; the day clock moved into it.
// 586 -> 587: Each durable section keeps the version of its domain's shape
// (save v14, `durable_sections`).
// 587 -> 588: A crossing's arrival can be symbolic (`RoomArrival::Through`, a
// zone of the destination found at preparation), and a door passage's
// arrival records whether its far door is still to be read.
// 588 -> 589: A pending or withdrawn lifecycle intent carries its travel
// ticket, and a crossing can arrive at the symbolic spawn point
// (`RoomArrival::Spawn`).
// 589 -> 590: A cutscene's runtime keeps its open `Attempt` request, and a
// script encodes the `Attempt` beat.
// 590 -> 591: The hotel lift's panel has one holder, a body releases it by a
// cleared message (`LiftPanelReleased`), and a receipt book keeps the keys
// a full book refused.
// 591 -> 592: A script's `Attempt` beat encodes what it does when it runs
// out (`if_late`: abandon or cancel its work).
// 592 -> 593: A pending action ticket records the operation that admitted it,
// so its cancellation goes to that operation's owner.
// 593 -> 594: A scene encodes whom it holds (its room or its cast), and
// the `Say` beat.
// 594 -> 595: The `Fail` beat, and the playback's failed runs (script, room,
// tick), so a failed scene does not start again in its room instance (Q191).
// 595 -> 596: Actor control records requests to hold the current floor edge.
// 596 -> 597: Crawler motion records the remaining floor lunge time.
// 597 -> 598: A journey records its setbacks and wait, a dormant leg its
// points, estimate and wait; a persistent character's condition is its
// occurrence's (`actor.conditions`), and a body an undertaking moved keeps
// its whereabouts (`scope.keeps_its_whereabouts`).
// 598 -> 599: A floor recovery is an episode of the axis maneuver state
// (`floor_recovery`, `floor_recoveries`, ACT3), and the traversal tuning
// carries its policy (`floor_recovery`).
// 599 -> 600: The driver's policy (`actor.policy`) is a canonical codec row,
// not a probed clone: a hosted guest imports it with its body's continuation
// (HP2).
// 600 -> 601: The traversal tuning carries its ledge rules (`ledge`:
// catch budget, hang limit, release cooldown, catch protection, falling
// snap, descent threshold; ledge-interaction.md L2). The codec-shape checker
// cannot see it: an `axis_fields!` list names no primitive.
// 601 -> 602: A body's ledge state keeps the lip it let go of under a
// same-ledge lockout (`released_lip`, `released_side`), and the ledge rules
// carry the lockout switch (`same_ledge_lockout`; ledge-interaction.md L4).
// 602 -> 603: The ledge rules carry the getup choices (`climb_on_toward`,
// `mantle`, `getup_protection`; ledge-interaction.md L4).
// 603 -> 604: The ledge rules carry the catch reach band, the falling
// snap's speed, the grab-intent dead zone and whether a catch refreshes
// (ledge-interaction.md L2).
// 604 -> 605: The maneuver state keeps which way a ground roll runs
// (`dodge_roll_back`), so its endlag draws the back roll's row.
// 605 -> 606: `actor.chair_use` keeps the seat and its pose clock. An NPC
// life waits for the chair action to finish.
// 606 -> 607: `BodyCombat` keeps the strike use that opened its protection
// (`damage_invuln_use`), and `BrainProfile` says whether its driver raises a
// guard (`raises_guard`).
// 607 -> 608: `BrainProfile` says what a training dummy does (`dummy`).
// 608 -> 609: `BodyFlightState` keeps the pull of an autolink pulse and the
// seconds left of it (`link_pull`, `link_left`).
// 609 -> 610: A hit's clash policy may be `Cuttable` (a note that a strike
// cuts), a third code of `ClashPolicy`.
// 610 -> 611: The maneuver state keeps an attack pressed in the jump squat
// (`jump_squat_attack`), which makes the hop short.
// 611 -> 612: `BrainProfile` names its Smash base (`smash_base`) in place of two
// flags, and the maneuver state holds one `wall_hold` in place of a cling flag
// and a climb flag.
// 612 -> 613: A move's playback keeps the notes of its riff (`beats_played`,
// `beats_judged`).
// 613 -> 614: `HeldPortalPairs`' cursor encodes the phase that holds each pair
// and whether the pair closes on use. Both change what the pair does next.
// 614 -> 615: The AI mode cursor names the sniper, charge-crash, aerial and
// patrol modes, a body's grudge is hashed, and a move's playback hashes its
// opening stance, its fired events and its guided shots.
// 615 -> 616: `MatchTally` keeps when each seat last fell (`last_fall`), which
// places the fighters on the results card.
// 616 -> 617: `BodyFlightState` keeps the sideways speed of the support a body
// stands on, and the part of it that a body in the air took along
// (`support_run`, `frame_run`).
// 617 -> 618: A hit's source may be `Drowned`.
// 618 -> 619: `BrainProfile` says whether its driver notices only what it sees
// (`watches`).
// 619 -> 620: `RoundScopedEntity` rewinds with its entity (`scope.round`), and
// TwinTrack's experiment keeps how far its light tagger's orbit is ahead
// (`tag_orbit_lead`).
// 620 -> 621: The maneuver state holds one `evade` in place of ten dodge fields,
// and one `blink` in place of six fields of its preparation.
// 621 -> 622: A body's intent (`ActorControl`) holds its verbs as three sets of bits
// (`verbs`) in place of 24 flags, and carries each edge of a button that a person
// presses.
// 622 -> 623: A ledge hang holds the way it still has to settle (`offset`) and the
// getup that was asked for (`queued`); a getup may be a `Vault`. The ledge rules
// hold their vault, delays, times and reaches, and the tuning holds
// `wall_climb_deadzone`.
// 623 -> 624: A move's playback remembers the stick of its last six ticks
// (`recent_sticks`) and the point of a held aim (`held_aim`).
// 624 -> 625: The costume checksum includes each participant’s dyes by item.
// 625 -> 626: The body tuning holds `air_jump_falloff`.
// 626 -> 627: A fighter brain remembers the specials of its last five presses.
// 627 -> 628: The checksum of a hit no longer holds `impact_pos`: a receiver takes
// the point from the hit's own contact.
pub const GGRS_ROLLBACK_SCHEMA_VERSION: u32 = 628;

pub use ambition_platformer2d_core::rollback_kind::RollbackEntryKind;

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct RollbackRegistrationDescriptor {
    pub name: String,
    pub owner: String,
    pub kind: RollbackEntryKind,
    pub type_name: String,
    pub detail: String,
}

#[derive(Resource, Debug, Default)]
pub struct RollbackRegistry {
    entries: BTreeMap<String, RollbackRegistrationDescriptor>,
    /// Each [`wire_type_identity`] present, with the name of one entry that has
    /// it. Every entry of one identity has the same type (a second type is
    /// refused as a collision), so one representative answers for all of them.
    /// An index rather than a scan: every App registers hundreds of rows, and
    /// re-deriving every identity per registration was a third of the time of
    /// the bare SDK host test.
    identities: BTreeMap<String, String>,
    /// Memoised [`Self::schema_fingerprint`]. See that method for why.
    ///
    /// ⭐ SOUND BECAUSE `entries` HAS EXACTLY ONE MUTATION SITE — the `insert` in
    /// `try_register` — which clears this and extends `identities`. A second
    /// mutation path would have to do both, which is why `entries` stays private.
    fingerprint: std::sync::OnceLock<SnapshotSchemaFingerprint>,
}

// ⛔ HAND-WRITTEN because `OnceLock` is not `Clone`. A clone starts with an EMPTY
// memo rather than copying it: same value on next demand, and no risk of a clone
// carrying a fingerprint its own entries no longer justify.
impl Clone for RollbackRegistry {
    fn clone(&self) -> Self {
        Self {
            entries: self.entries.clone(),
            identities: self.identities.clone(),
            fingerprint: std::sync::OnceLock::new(),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RollbackRegistrationError {
    EmptyName,
    EmptyOwner,
    Conflict {
        name: String,
        existing: RollbackRegistrationDescriptor,
        incoming: RollbackRegistrationDescriptor,
    },
    /// Two DIFFERENT Rust types reduce to the same `wire_type_identity`.
    ///
    /// This is what keeps v20's narrower identity sound. The fingerprint hashes
    /// the type's final segment so that relocating a type is not a wire-format
    /// change — and that is only truthful while final segments are unique. Two
    /// crates each registering a `Cooldown` would hash equal, and a peer that
    /// had them the other way round would be declared compatible.
    ///
    ///  registering ONE type under several stable names is not this. The whole
    /// point of a stable name is that it identifies the registration; 39 of the
    /// live rows do exactly that, and they carry identical type names.
    TypeIdentityCollision {
        identity: String,
        existing: RollbackRegistrationDescriptor,
        incoming: RollbackRegistrationDescriptor,
    },
}

impl fmt::Display for RollbackRegistrationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyName => write!(f, "rollback registration name must not be empty"),
            Self::EmptyOwner => write!(f, "rollback registration owner must not be empty"),
            Self::Conflict {
                name,
                existing,
                incoming,
            } => write!(
                f,
                "conflicting rollback registration '{name}': existing {existing:?}, incoming {incoming:?}"
            ),
            Self::TypeIdentityCollision {
                identity,
                existing,
                incoming,
            } => write!(
                f,
                "two different types share the rollback wire identity '{identity}', which the \
                 schema fingerprint cannot tell apart: existing {existing:?}, incoming {incoming:?}. \
                 Since v20 the fingerprint hashes a type's FINAL SEGMENT so that moving a type \
                 between crates or modules is not a wire-format change, and that stays sound only \
                 while final segments are unique. Rename one of the two types."
            ),
        }
    }
}

impl std::error::Error for RollbackRegistrationError {}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RollbackRegistrationOutcome {
    /// The descriptor was inserted and the active GGRS host should install its
    /// runtime snapshot/checksum machinery.
    Inserted,
    /// The exact descriptor was already present.
    Idempotent,
    /// The descriptor was inserted for schema/content identity, but this host
    /// does not run GGRS and therefore must not install rollback machinery.
    RecordedOnly,
}

/// The part of a type's name that a CARVE leaves alone.
///
///  the final segment, and not the module path below the crate, which is what the answer
/// was until the diff it cited was read.
///
/// Every path INSIDE the name is shortened, not only the outermost one, so a
/// generic keeps its constructor: `Vec<foo::Bar>` is `Vec<Bar>` and not `Bar>`.
/// No registration is generic today; taking a single `rsplit` would quietly give
/// `Vec<X>` and `VecDeque<X>` one identity, and this is a hash whose entire job
/// is telling wire formats apart.
fn wire_type_identity(type_name: &str) -> String {
    let mut out = String::with_capacity(type_name.len());
    let mut path = String::new();
    for ch in type_name.chars() {
        if ch.is_alphanumeric() || ch == '_' || ch == ':' {
            path.push(ch);
        } else {
            out.push_str(final_segment(&path));
            path.clear();
            out.push(ch);
        }
    }
    out.push_str(final_segment(&path));
    out
}

fn final_segment(path: &str) -> &str {
    path.rsplit("::").next().unwrap_or(path)
}

impl RollbackRegistry {
    pub fn try_register(
        &mut self,
        descriptor: RollbackRegistrationDescriptor,
    ) -> Result<RollbackRegistrationOutcome, RollbackRegistrationError> {
        // The protocol every canonical registry answers, read from
        // `ambition_registry_core` (2026-09-03): blank identity refused by
        // name, a second registration classified as idempotent or conflict,
        // never silently replaced. The wire-identity collision below is this
        // registry's own extra rule on top of it.
        if let Err(empty) = ambition_registry_core::require_non_empty(&[
            ("name", &descriptor.name),
            ("owner", &descriptor.owner),
        ]) {
            return Err(match empty.field {
                "name" => RollbackRegistrationError::EmptyName,
                _ => RollbackRegistrationError::EmptyOwner,
            });
        }
        match ambition_registry_core::classify(self.entries.get(&descriptor.name), &descriptor) {
            ambition_registry_core::Classification::Idempotent => {
                return Ok(RollbackRegistrationOutcome::Idempotent);
            }
            ambition_registry_core::Classification::Conflict { existing } => {
                return Err(RollbackRegistrationError::Conflict {
                    name: descriptor.name.clone(),
                    existing: existing.clone(),
                    incoming: descriptor,
                });
            }
            ambition_registry_core::Classification::New => {}
        }
        // What keeps v20's narrower identity sound. The fingerprint hashes
        // `wire_type_identity` so that relocating a type is not a wire-format
        // change; two crates each registering a `Cooldown` would then hash equal,
        // and a peer that had the two the other way round would be declared
        // compatible with this one. The duplicate-NAME refusal above does not
        // reach it — these arrive under different stable names, which is exactly
        // the case that looks legitimate.
        let identity = wire_type_identity(&descriptor.type_name);
        let collision = self
            .identities
            .get(&identity)
            .map(|name| &self.entries[name])
            .filter(|existing| existing.type_name != descriptor.type_name)
            .cloned();
        if let Some(existing) = collision {
            return Err(RollbackRegistrationError::TypeIdentityCollision {
                identity,
                existing,
                incoming: descriptor,
            });
        }
        self.identities
            .entry(identity)
            .or_insert_with(|| descriptor.name.clone());
        self.entries.insert(descriptor.name.clone(), descriptor);
        // The memo describes the entry set that just changed.
        self.fingerprint = std::sync::OnceLock::new();
        Ok(RollbackRegistrationOutcome::Inserted)
    }

    pub fn descriptors(&self) -> impl Iterator<Item = &RollbackRegistrationDescriptor> {
        self.entries.values()
    }

    /// Stable human-readable representation; byte-identical under equivalent
    /// plugin/registration insertion orders.
    pub fn deterministic_dump(&self) -> String {
        let rows: Vec<String> = self
            .entries
            .values()
            .map(|entry| {
                ambition_registry_core::canonical_row(&[
                    &entry.name,
                    &entry.owner,
                    entry.kind.canonical_name(),
                    &entry.type_name,
                    &entry.detail,
                ])
            })
            .collect();
        ambition_registry_core::canonical_section(
            Some(&format!("ggrs-rollback-schema-v{GGRS_ROLLBACK_SCHEMA_VERSION}")),
            rows.iter().map(String::as_str),
        )
    }

    /// What the schema actually IS, with every organisational label removed.
    ///
    /// [`Self::deterministic_dump`] carries `owner` and the type's full path because a human
    /// reading a conflict wants to know which module registered a thing and where the type
    /// lives.
    ///
    /// Both moves require the schema fingerprint to stay unchanged — which was impossible while
    /// the fingerprint hashed who registered a row. `owner` left in v5; `wire_type_identity`
    /// is the second half of that decision, in v20.
    pub fn schema_dump(&self) -> String {
        let rows: Vec<String> = self
            .entries
            .values()
            // ⛔⛤ THE ONLY FILTER IN THIS DUMP, AND IT IS THE PEER QUESTION.
            // `deterministic_dump` keeps every entry because it describes what
            // this build registered; this one describes what a peer can observe,
            // and a registration outside the schema identity is not part of
            // that. Measured 2026-09-16: without this, `--features causal` moved
            // the fingerprint (494 -> 497 rows) for a simulation that is
            // mechanically identical, so two such peers would refuse each other
            // for no mechanical reason.
            .filter(|entry| entry.kind.in_peer_schema_identity())
            .map(|entry| {
                ambition_registry_core::canonical_row(&[
                    &entry.name,
                    entry.kind.canonical_name(),
                    &wire_type_identity(&entry.type_name),
                    &entry.detail,
                ])
            })
            .collect();
        ambition_registry_core::canonical_section(
            Some(&format!("ggrs-rollback-schema-v{GGRS_ROLLBACK_SCHEMA_VERSION}")),
            rows.iter().map(String::as_str),
        )
    }

    /// The peer schema identity: [`Self::schema_dump`]'s rows with each
    /// row's prose `detail` replaced by its mechanism token
    /// ([`ambition_platformer2d_core::rollback_kind::mechanism_of`]). The
    /// schema fingerprint hashes this (`Q122`: the mechanical identity hashes
    /// mechanical facts, not explanatory prose). `schema_dump` keeps the prose
    /// for readers and the recorded baseline.
    pub fn mechanical_dump(&self) -> String {
        let rows: Vec<String> = self
            .entries
            .values()
            .filter(|entry| entry.kind.in_peer_schema_identity())
            .map(|entry| {
                ambition_registry_core::canonical_row(&[
                    &entry.name,
                    entry.kind.canonical_name(),
                    &wire_type_identity(&entry.type_name),
                    ambition_platformer2d_core::rollback_kind::mechanism_of(
                        entry.kind,
                        &entry.detail,
                    ),
                ])
            })
            .collect();
        ambition_registry_core::canonical_section(
            Some(&format!("ggrs-rollback-schema-v{GGRS_ROLLBACK_SCHEMA_VERSION}")),
            rows.iter().map(String::as_str),
        )
    }

    /// ⛔⛔ MEMOISED SINCE 2026-08-29, BECAUSE IT WAS COSTING 292us OF EVERY FRAME.
    /// `enforce_session_contract` calls this once per frame to notice a schema
    /// that changed under a live session. Uncached that meant building the entire
    /// schema DUMP as a ~40KB `String` — the same table
    /// `rollback_schema_baseline.txt` records — and blake3ing it, 60+ times a
    /// second, to detect a change that can only happen when `entries` is mutated:
    /// **8.29s of a four-minute hardware run, the second largest recurring zone
    /// in the trace.**
    ///
    /// ⭐ The VALUE is unchanged, which is the point — this is a pure memo, so
    /// every existing schema/baseline test still pins the same fingerprint and
    /// no new correctness surface appears. `try_register` clears it.
    pub fn schema_fingerprint(&self) -> SnapshotSchemaFingerprint {
        if let Some(memo) = self.fingerprint.get() {
            return memo.clone();
        }
        let computed = self.compute_schema_fingerprint();
        // A racing caller may have filled it first; either value is identical.
        let _ = self.fingerprint.set(computed.clone());
        computed
    }

    /// HAS THIS REGISTRY ALREADY COMPUTED ITS FINGERPRINT?
    ///
    /// ⭐ THE INSTRUMENT THAT CATCHES A DEFEATED MEMO. The memo is per-instance
    /// and a clone starts empty, so a hot-path caller that reads the fingerprint
    /// off a CLONE recomputes it every single time while every value-based test
    /// still passes. Asking the world's own registry whether it is memoised is
    /// the one question that separates "the cache exists" from "the cache is the
    /// thing being read". Callers outside a test have no reason for it.
    pub fn fingerprint_is_memoised(&self) -> bool {
        self.fingerprint.get().is_some()
    }

    fn compute_schema_fingerprint(&self) -> SnapshotSchemaFingerprint {
        let mut hasher = blake3::Hasher::new();
        hasher.update(b"ambition.ggrs-rollback-schema\0");
        hasher.update(&GGRS_ROLLBACK_SCHEMA_VERSION.to_le_bytes());
        let dump = self.mechanical_dump();
        hasher.update(&(dump.len() as u64).to_le_bytes());
        hasher.update(dump.as_bytes());
        SnapshotSchemaFingerprint::from_bytes(*hasher.finalize().as_bytes())
    }
}

pub fn descriptor<T: 'static>(
    owner: &'static str,
    name: &'static str,
    kind: RollbackEntryKind,
    detail: &'static str,
) -> RollbackRegistrationDescriptor {
    descriptor_owned::<T>(owner, name, kind, detail.to_string())
}

/// [`descriptor`] for a detail this crate COMPOSES rather than quotes.
///
/// The recorded `detail` is two halves: how the value is stored (the backend's
/// half — "bevy_ggrs clone snapshot") and what the checksum sees (the domain's
/// half). A domain that registers its own state through
/// [`ambition_platformer2d_core::snapshot::RollbackRegistrar`] supplies only the
/// second half, precisely so a crate with no `bevy_ggrs` dependency never has to
/// write the word; this joins them back into the exact string the schema baseline
/// records.
pub fn descriptor_owned<T: 'static>(
    owner: &'static str,
    name: &'static str,
    kind: RollbackEntryKind,
    detail: String,
) -> RollbackRegistrationDescriptor {
    RollbackRegistrationDescriptor {
        name: name.to_string(),
        owner: owner.to_string(),
        kind,
        type_name: std::any::type_name::<T>().to_string(),
        detail,
    }
}

/// Record one schema descriptor on an app, independent of the active rollback backend.
///
/// Backend installation deliberately has a separate idempotence authority: a row may
/// already have been recorded by a capability plugin before a concrete rollback host
/// installs its typed snapshot machinery. Therefore callers must not interpret an
/// `Idempotent` schema row as evidence that a backend registration already exists.
pub fn record_descriptor(
    app: &mut App,
    descriptor: RollbackRegistrationDescriptor,
) -> RollbackRegistrationOutcome {
    app.init_resource::<RollbackRegistry>();
    app.world_mut()
        .resource_mut::<RollbackRegistry>()
        .try_register(descriptor)
        .unwrap_or_else(|error| panic!("{error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⭐⭐ THE GUARD ON THE FINGERPRINT MEMO, AND IT IS THE WHOLE REASON THE MEMO
    /// IS SAFE. `schema_fingerprint` caches into a `OnceLock`; if `try_register`
    /// ever stops clearing it, this registry would keep reporting a fingerprint
    /// its own entries no longer justify — and a stale schema fingerprint is
    /// exactly what `enforce_session_contract` exists to catch, so the failure
    /// would be silent AND load-bearing.
    #[test]
    fn registering_after_reading_the_fingerprint_changes_it() {
        let mut registry = RollbackRegistry::default();
        registry
            .try_register(entry("a", "owner", "detail"))
            .expect("first registration");
        // Read it FIRST, so the memo is populated before the mutation.
        let before = registry.schema_fingerprint();
        // ...and reading twice must agree, or the memo is not a memo.
        assert_eq!(
            before,
            registry.schema_fingerprint(),
            "two reads with no mutation between them disagreed"
        );

        registry
            .try_register(entry("b", "owner", "detail"))
            .expect("second registration");
        assert_ne!(
            before,
            registry.schema_fingerprint(),
            "a registration after the fingerprint was memoised did not change it — \
             the memo is stale, and a stale schema fingerprint is what \
             enforce_session_contract cannot afford to be wrong about"
        );
    }

    /// A CLONE must not inherit a memo, because a clone that is then mutated
    /// would otherwise answer for entries it no longer has.
    #[test]
    fn a_clone_agrees_with_its_source_and_still_notices_its_own_changes() {
        let mut registry = RollbackRegistry::default();
        registry
            .try_register(entry("a", "owner", "detail"))
            .expect("registration");
        let _ = registry.schema_fingerprint();
        let mut copy = registry.clone();
        assert_eq!(
            registry.schema_fingerprint(),
            copy.schema_fingerprint(),
            "a clone of the same entries must fingerprint the same"
        );
        copy.try_register(entry("b", "owner", "detail"))
            .expect("registration on the clone");
        assert_ne!(
            registry.schema_fingerprint(),
            copy.schema_fingerprint(),
            "the clone changed and still reported the source's fingerprint"
        );
    }

    fn entry(name: &str, owner: &str, detail: &str) -> RollbackRegistrationDescriptor {
        RollbackRegistrationDescriptor {
            name: name.to_owned(),
            owner: owner.to_owned(),
            kind: RollbackEntryKind::Derived,
            type_name: "test::Type".to_owned(),
            detail: detail.to_owned(),
        }
    }

    #[test]
    fn schema_is_insertion_order_independent() {
        let mut a = RollbackRegistry::default();
        a.try_register(entry("z", "provider-b", "second")).unwrap();
        a.try_register(entry("a", "provider-a", "first")).unwrap();

        let mut b = RollbackRegistry::default();
        b.try_register(entry("a", "provider-a", "first")).unwrap();
        b.try_register(entry("z", "provider-b", "second")).unwrap();

        assert_eq!(a.deterministic_dump(), b.deterministic_dump());
        assert_eq!(a.schema_fingerprint(), b.schema_fingerprint());
    }

    #[test]
    fn identical_registration_is_idempotent() {
        let descriptor = entry("same", "provider", "same");
        let mut registry = RollbackRegistry::default();
        assert_eq!(
            registry.try_register(descriptor.clone()).unwrap(),
            RollbackRegistrationOutcome::Inserted
        );
        assert_eq!(
            registry.try_register(descriptor).unwrap(),
            RollbackRegistrationOutcome::Idempotent
        );
        assert_eq!(registry.descriptors().count(), 1);
    }

    fn typed_entry(name: &str, type_name: &str) -> RollbackRegistrationDescriptor {
        RollbackRegistrationDescriptor {
            name: name.to_owned(),
            owner: "test-owner".to_owned(),
            kind: RollbackEntryKind::Derived,
            type_name: type_name.to_owned(),
            detail: "test-only descriptor".to_owned(),
        }
    }

    fn registry_of(rows: &[(&str, &str)]) -> RollbackRegistry {
        let mut registry = RollbackRegistry::default();
        for (name, type_name) in rows {
            registry.try_register(typed_entry(name, type_name)).unwrap();
        }
        registry
    }

    /// Where a type LIVES is not part of the wire format (v20).
    ///
    /// Only the final segment survived either move.
    #[test]
    fn relocating_a_type_leaves_the_fingerprint_alone() {
        let before = registry_of(&[
            (
                "actor.anim_override",
                "ambition_platformer2d_actor::body::actor_clusters::ActorAnimOverride",
            ),
            (
                "player.blink_camera_state",
                "ambition_platformer2d_actor::avatar::components::PlayerBlinkCameraState",
            ),
        ]);
        let after = registry_of(&[
            (
                "actor.anim_override",
                "ambition_sprite_sheet::character::anim::ActorAnimOverride",
            ),
            (
                "player.blink_camera_state",
                "ambition_platformer2d_shared_tangle::camera_ease::PlayerBlinkCameraState",
            ),
        ]);
        assert_eq!(
            before.schema_fingerprint(),
            after.schema_fingerprint(),
            "moving a rollback-registered type to another crate and another \
             module moved the schema fingerprint. Nothing a peer can observe \
             changed, so two peers running byte-identical snapshot logic would \
             refuse to agree — which makes every carve in the decomposition \
             campaign a netplay compatibility break."
        );

        // POISON. Without it this test is equally green for a fingerprint that
        // hashes nothing about the type at all, and dropping `type_name` from
        // the dump entirely was a real alternative — it costs the last signal
        // that a DIFFERENT Rust type got registered under an existing name.
        let renamed = registry_of(&[
            (
                "actor.anim_override",
                "ambition_sprite_sheet::character::anim::ActorAnimOverride",
            ),
            (
                "player.blink_camera_state",
                "ambition_platformer2d_shared_tangle::camera_ease::PlayerBlinkEaseState",
            ),
        ]);
        assert_ne!(
            after.schema_fingerprint(),
            renamed.schema_fingerprint(),
            "a stable name that changed which TYPE it registers left the \
             fingerprint alone, so the dump is no longer hashing the type in \
             any form."
        );
    }

    /// What makes the narrower identity sound.
    ///
    /// Two `Cooldown`s in two crates hash equal once the final segment is the
    /// identity, so a peer holding them the other way round would be declared
    /// compatible. The second half asserts the guard is not merely strict: one
    /// type registered under two stable names is the ordinary case, and 39 of
    /// the live rows are it.
    #[test]
    fn two_types_sharing_a_final_segment_are_rejected_and_one_type_twice_is_not() {
        let mut registry = RollbackRegistry::default();
        registry
            .try_register(typed_entry(
                "ability.cooldown",
                "ambition_combat::ability::Cooldown",
            ))
            .unwrap();

        let error = registry
            .try_register(typed_entry(
                "weapon.cooldown",
                "ambition_projectiles::weapon::Cooldown",
            ))
            .unwrap_err();
        assert!(
            matches!(
                error,
                RollbackRegistrationError::TypeIdentityCollision { .. }
            ),
            "two different types whose names end in `Cooldown` were accepted, \
             and the fingerprint cannot tell them apart: {error}"
        );

        registry
            .try_register(typed_entry(
                "ability.cooldown_mirror",
                "ambition_combat::ability::Cooldown",
            ))
            .expect(
                "registering ONE type under a second stable name is not a \
                 collision — the stable name is what identifies a registration, \
                 and refusing this would reject 39 of the live rows",
            );
    }

    fn spelled(kind: RollbackEntryKind, detail: &str) -> RollbackRegistry {
        let mut registry = RollbackRegistry::default();
        registry
            .try_register(RollbackRegistrationDescriptor {
                name: "row".to_owned(),
                owner: "test-owner".to_owned(),
                kind,
                type_name: "test::Type".to_owned(),
                detail: detail.to_owned(),
            })
            .unwrap();
        registry
    }

    /// `Q122`: the fingerprint is the mechanical identity, so rewording a
    /// row's prose leaves it alone. A custom checksum's description and a
    /// derived row's reason are prose; the code they describe is what the
    /// schema version answers for.
    #[test]
    fn rewording_a_row_leaves_the_fingerprint_alone() {
        for (kind, before, after) in [
            (
                RollbackEntryKind::ResourceCloneCustomChecksum,
                "bevy_ggrs clone snapshot + quest identity, progression and pending-advance checksum projection",
                "bevy_ggrs clone snapshot + quest identity and progression checksum projection",
            ),
            (
                RollbackEntryKind::Derived,
                "republished every tick",
                "rebuilt from its sources every tick",
            ),
        ] {
            assert_eq!(
                spelled(kind, before).schema_fingerprint(),
                spelled(kind, after).schema_fingerprint(),
                "a {kind:?} row whose prose changed moved the fingerprint"
            );
        }
    }

    /// The other half: a row on a different MECHANISM of the same kind moves
    /// the fingerprint. An unhashed clone and a clone probed for localization
    /// are both `component-clone`, and only the road tells them apart.
    #[test]
    fn a_row_on_another_mechanism_moves_the_fingerprint() {
        use ambition_platformer2d_core::rollback_kind::spelling;
        let unhashed = spelling::COMPONENT_CLONE_UNHASHED;
        let probed = spelling::COMPONENT_CLONE_PROBED_FOR_LOCALIZATION;
        let set = spelling::COMPONENT_CLONE_ENTITY_SET_REMAPPED;
        assert_eq!((unhashed.kind, probed.kind, set.kind), (probed.kind, set.kind, unhashed.kind));
        let fingerprints = [unhashed, probed, set].map(|road| spelled(road.kind, road.detail).schema_fingerprint());
        assert!(
            fingerprints[0] != fingerprints[1] && fingerprints[1] != fingerprints[2] && fingerprints[0] != fingerprints[2],
            "three component-clone roads share a fingerprint"
        );
    }

    #[test]
    fn conflicting_registration_is_transactional() {
        let mut registry = RollbackRegistry::default();
        registry
            .try_register(entry("same", "provider-a", "old"))
            .unwrap();
        let before = registry.deterministic_dump();
        let error = registry
            .try_register(entry("same", "provider-b", "new"))
            .unwrap_err();
        assert!(matches!(error, RollbackRegistrationError::Conflict { .. }));
        assert_eq!(registry.deterministic_dump(), before);
    }
}
