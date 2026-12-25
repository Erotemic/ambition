//! Move events, resolved: the moveset runtime only names an event, and
//! [`dispatch_move_events`] turns each one into the sound, the content
//! technique or the shot it names.

use super::*;

/// Consume [`MoveEventMessage`]s — the moveset runtime is content-free, it only
/// NAMES events; this resolves them:
/// - `Sfx { cue }` → play the cue at the owner's position.
/// - `Effect { key }` → BRIDGE to the existing content-technique seam by writing
///   the SAME `ActorActionMessage::Special { Special(key) }` the brain special path
///   emits, so every content `Technique` consumer fires unchanged. This is the
///   exact seam the boss's `Special(key)` profiles reuse once the boss folds onto
///   the moveset — a data-driven move fires a content technique with zero new
///   plumbing (fable review §A1, Path B).
/// - `Ranged` → BRIDGE to the shared projectile request seam by writing the SAME
///   `ActorActionMessage::Ranged` the flat `frame.fire` resolver emits, so the
///   mature `spawn_projectiles_from_brain_actions` consumer (body-side
///   fire-rate, recoil, muzzle, visual kind) fires the shot unchanged. The shot's
///   direction is SAMPLED LIVE from the owner's current `fire` intent at THIS event
///   frame (option A — a moveset shot still tracks a strafing target, unlike a
///   facing-locked `MovePlayback`); with no live intent it falls back to forward.
pub fn dispatch_move_events(
    mut events: ReplayMessageReader<MoveEventMessage>,
    positions: Query<&ae::BodyKinematics>,
    looks: Query<(
        &ambition_characters::actor::CharacterForm,
        Option<&ambition_characters::actor::WornSkin>,
    )>,
    ranged_owners: Query<(
        &ActorControl,
        // A3: the owner's worn equipment, so a worn Move/Verb-scoped modifier
        // scales the shot's damage/speed at fire (trigger-resolve).
        Option<&ambition_characters::equipment::WornEquipment>,
    )>,
    mut sfx: SfxWriter,
    // Presentation's `process_fx_requests` fans one request into the effect + the cue its own
    // name addresses, so a move's author states the picture and gets the sound.
    mut fx_requests: MessageWriter<ambition_vfx::FxRequest>,
    mut paired: bevy::prelude::Local<Vec<(Entity, u32, ambition_vfx::FxId)>>,
    mut actions: MessageWriter<ActorActionMessage>,
    mut vfx: ambition_vfx::VfxWriter,
    features: Query<&crate::components::FeatureId>,
    // The effect of a move is drawn in the live room of the body that moves.
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
) {
    paired.clear();
    for ev in events.read() {
        match &ev.kind {
            MoveEventKind::Sfx { cue } => {
                let pos = positions
                    .get(ev.owner)
                    .map(|k| k.pos)
                    .unwrap_or(ae::Vec2::ZERO);
                let request = SfxMessage::Play {
                    id: SfxId::new(cue),
                    emitter: (pos).into(),
                };
                // Heard in the mover's live room.
                let mut sfx = sfx.in_space(ambition_vfx::sfx_space(rooms.of(ev.owner)));
                if ev.presentation_source.is_unscoped() {
                    sfx.write(request);
                } else {
                    sfx.write_from(ev.presentation_source.clone(), request);
                }
            }
            MoveEventKind::Vfx {
                effect, by_form, scale, sfx, follows, ..
            } => {
                // CM5 per-move cosmetic effect. there is no table here any
                // more: the authored NAME goes on the wire as its hash, and
                // presentation resolves it against the rows the shipped FX
                // sheets actually carry. An id no sheet has is a counted miss
                // at draw time (SFX's policy), never a panic on the RL-hot path.
                let pos = positions
                    .get(ev.owner)
                    .map(|k| k.pos)
                    .unwrap_or(ae::Vec2::ZERO)
                    + ev.world_offset;
                // `FxRequest`'s own doc states the property: the bank ships one
                // `vfx.<family>.<row>` cue per authored row, so *"an emitter that says which
                // effect has already said which sound"*.
                //
                // A fighter's author had to remember a backend detail, and several characters grew
                // a test whose whole job was checking they had.
                //
                // the `.loop` cues are why the OVERRIDE arm is not
                // speculative: a sustained effect wants a looping variant of its
                // own row's sound, which is a real thing to say. An authored
                // `sfx: None` means *say what the art says* — and that is what
                // 74 of those 145 calls were laboriously spelling out.
                let effect = if by_form.is_empty() {
                    effect
                } else {
                    looks.get(ev.owner).ok()
                        .and_then(|(form, skin)| by_form.get(skin.map_or_else(|| form.id(), |skin| skin.id())))
                        .unwrap_or(effect)
                };
                let mut request =
                    ambition_vfx::FxRequest::new(rooms.of(ev.owner), pos, ambition_vfx::FxId::new(effect))
                        .with_scale(*scale)
                        .from_source(ev.presentation_source.clone())
                        // the pose derived beside the OFFSET, so the artwork and the place it
                        // lands cannot disagree about facing.
                        .with_pose(ev.world_pose);
                if let Some(cue) = sfx {
                    request = request.with_sfx(SfxId::new(cue));
                } else {
                    // One move can draw the same effect at several points
                    // in one step. Play its paired cue once for that use.
                    let key = (ev.owner, ev.move_instance, request.fx);
                    if paired.contains(&key) {
                        request.sfx = ambition_vfx::FxSound::Silent;
                    } else {
                        paired.push(key);
                    }
                }
                if *follows {
                    request = request.following(ev.owner);
                }
                fx_requests.write(request);
            }
            MoveEventKind::Effect(effect) => {
                // Bridge to the content-technique seam by the effect KEY, and
                // thread the opaque `effect.params` through the `Special`
                // channel (A1 / R2.2) so the keyed technique can hydrate its own
                // typed params. A paramless effect carries the empty default, so
                // every existing content-const technique stays byte-identical.
                actions.write(ActorActionMessage { action_interval: ev.action_interval,
                    actor: ev.owner,
                    request: ActionRequest::Special {
                        spec: SpecialActionSpec::Special(effect.key.clone()),
                        params: effect.params.clone(),
                    },
                    // ⛔⛤ THE PROVENANCE TRAVELS WITH THE REQUEST. A keyed
                    // technique may spawn a projectile that flies for seconds;
                    // the bolt's damage result has to name THIS use of the
                    // move, not whatever plays when it lands. The value is
                    // `ev.move_instance` — stamped where the event was emitted,
                    // with the emitting playback in hand. Re-reading the
                    // owner's playback inside the technique IS the defect.
                    move_instance: Some(ev.move_instance),
                });
            }
            MoveEventKind::Ranged => {
                // The source this use was ADMITTED with, stamped on the event
                // by its emitter (ACT1); live aim supplies the direction. A
                // move that drew a weapon (`MoveSpec::equips`) bound that
                // weapon at acceptance, so the gun-sword still fires the
                // gun-sword. ⛔ NOT re-read from the body here: a form or
                // equipment change during windup would fire the new source
                // under this use's admission, or skip the promised shot.
                let Ok((control, worn)) = ranged_owners.get(ev.owner) else {
                    continue;
                };
                let Some(ranged) = ev.ranged.clone() else {
                    continue; // admitted with no ranged source — the move fires nothing
                };
                let mut spec = ranged.source;
                // The move's table states the shot's damage in its own game
                // (`MoveSpec::shot_damage`); the weapon's is its own game's.
                if let Some(damage) = ranged.shot_damage {
                    spec.damage = damage;
                }
                // A3 trigger-resolve: fold worn equipment modifiers into THIS shot's
                // speed/damage. No worn equipment (the common case) returns the spec
                // unchanged — parity by construction.
                let spec = match worn {
                    Some(worn) => ambition_characters::equipment::resolved_ranged(
                        spec,
                        worn,
                        &ev.move_id,
                        RANGED_VERB,
                    ),
                    None => spec,
                };
                // THE CHARGE BECOMES THE SHOT, at the one place a shot is
                // built. A move that froze its timeline on a held Special
                // released with a fraction, and `at_charge` is what turns that
                // fraction into damage, speed, size and the look a player reads
                // it by. A shot that authors no ladder — every ranged action
                // that existed before charging did — comes back unchanged.
                let spec = match ranged.charge_fraction {
                    Some(fraction) => spec.at_charge(fraction),
                    None => spec,
                };
                let kin = positions.get(ev.owner).ok();
                let origin = kin.map(|k| k.pos).unwrap_or(ae::Vec2::ZERO);
                // Aim priority: a live fire edge, then the aim captured when the
                // move started, then body-facing in the controlled-body frame.
                // Startup usually clears the initiating edge before the fire frame.
                let fire = control.0.fire.or(ranged.started_aim).unwrap_or_else(|| {
                    ambition_characters::actor::control::ActorFireRequest::controlled_body_local(
                        ae::Vec2::new(kin.map(|k| k.facing.signum()).unwrap_or(1.0), 0.0),
                    )
                });
                actions.write(ActorActionMessage { action_interval: None,
                    actor: ev.owner,
                    request: ActionRequest::Ranged {
                        // ⭐ THE MOVE WAS ACCEPTED, so this shot is owed. The
                        // weapon's recharge was spent at `start_move`; the
                        // consumer must not ask again.
                        //
                        // ⛔ AND THE INSTANCE COMES FROM THE EVENT, NOT FROM A
                        // FRESH LOOKUP. `ev.move_instance` was stamped where the
                        // event was emitted, with the emitting playback in hand;
                        // asking `playbacks.get(ev.owner)` here would read
                        // whatever is playing when the event DRAINS, which is
                        // the defect this carries the value to avoid.
                        commitment: RangedCommitment::CommittedMove {
                            instance: ev.move_instance,
                            mirrored: ranged.mirrored,
                        },
                        spec,
                        origin,
                        fire,
                    },
                    // The same instance the commitment above carries. The
                    // commitment answers *may this shot spend?*; this field
                    // answers *whose move earned the hit?* — two questions, one
                    // number, and they must not be allowed to disagree.
                    move_instance: Some(ev.move_instance),
                });
            }
            // UNREACHABLE BY CONSTRUCTION, and named rather than swept into
            // a wildcard. An `Impulse` is a velocity write on the owner, so
            // `advance_move_playback` applies it at the authored instant and
            // never publishes it — there is nothing here to resolve. The arm
            // exists so that the NEXT variant somebody adds still has to come
            // past this match and say what it means, which a `_ => {}` would
            // quietly excuse it from.
            MoveEventKind::Impulse { .. } => {}
            // UNREACHABLE BY CONSTRUCTION: a turn is a write on the owner's
            // facing, applied at the authored instant.
            MoveEventKind::TurnAround => {}
            // UNREACHABLE BY CONSTRUCTION, and named for the reason the arm
            // above is. A `GravityModifier` is a write on the owner's own
            // movement policy, so `advance_move_playback` applies it at the
            // authored instant and never publishes it.
            MoveEventKind::GravityModifier { .. } => {}
            // UNREACHABLE BY CONSTRUCTION, for the same reason: a hold is a
            // write on the owner's movement policy.
            MoveEventKind::HoldVelocity { .. } => {}
            // Playback applies this operation to the owner's movement model.
            MoveEventKind::ReleaseGrip => {}
            MoveEventKind::Dissolve { way, seconds } => {
                vfx.write_in(rooms.of(ev.owner), ambition_vfx::vfx::VfxMessage::BodyDissolve {
                    owner: ev.owner,
                    feature_id: features.get(ev.owner).ok().map(|id| id.as_str().to_owned()),
                    arrives: *way == ambition_entity_catalog::DissolveWay::Together,
                    seconds: *seconds,
                });
            }
        }
    }
}
