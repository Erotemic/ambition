//! Apply the scholar's fighter moves and control during the encounter.
//!
//! During a free shoulder duel, the fighter brain controls the scholar.
//! The encounter sequence continues to give orders to the giant.
//! During scripted sections the conductor controls the scholar again.
//! Both paths use the same moves adapted to the encounter's damage and launch.

use bevy::prelude::*;

use ambition_boss_encounter::{BossConfig, ConductedSequence};
use ambition_characters::actor::{BodyCombat, BodyHealth};
use ambition_characters::brain::{BossAttackIntent, BossAttackProfile, Brain, StateMachineCfg};
use ambition_combat::components::ActorTarget;
use ambition_combat::moveset::{
    cancel_move_playback, ActorMoveset, MoveEnd, MovePlayback, MoveStrikeResolver,
};
use ambition_content_modules::gnu_ton::choreography::arms;
use ambition_content_modules::gnu_ton::conductor::{Conductor, DuelOptions, GNU_TON_ID};
use ambition_content_schemas::rules::GnuTonDuelRules;
use ambition_entity_catalog::{MoveEventKind, MoveSpec, VolumeShape, WindowTag};
use ambition_platformer2d::sprite_sheet::character::PinnedRow;
use ambition_platformer2d_core::{AccelerationFrame, BodyKinematics, Vec2};
use ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame;

/// The fighter whose table he fights with.
pub const FIGHTER: &str = "npc_gnu_ton";
/// A duel move's id on his body: the table's id with this before it, so that
/// it is none of the pattern's moves.
const PREFIX: &str = "gnu_duel_";
const SHOULDER_FIGHT: &str = "gnu_ton.shoulder_fight";

/// Records which move choice the boss has started.
#[derive(Component, Clone, Debug, Default)]
#[require(DuelChoices)]
pub struct GnuTonDuel {
    /// The count of the choice that was last started.
    turn: u32,
    /// The move that plays, or is to start: its id on his body.
    playing: Option<String>,
    /// That move was seen on the body: when it is gone, it is over.
    started: bool,
    /// The duel is over, and the pattern's move that was cut is still asked
    /// for: it is not played from its middle.
    cooling: bool,
    fighter_control: Option<ScriptedBodyControl>,
    resting_fighter: Option<Brain>,
}

#[derive(Clone, Debug)]
struct ScriptedBodyControl {
    verbs: std::collections::BTreeMap<String, String>,
    fly_enabled: bool,
    gravity_scale: f32,
    movement: Option<ambition_platformer2d_core::AuthoredMovementTuning>,
}

impl ambition_platformer2d_core::snapshot::SnapshotCursor for GnuTonDuel {
    fn encode_cursor(&self, out: &mut Vec<u8>) {
        use ambition_platformer2d_core::snapshot::{put_bool, put_f32, put_str, put_u32};

        put_u32(out, self.turn);
        put_bool(out, self.playing.is_some());
        if let Some(move_id) = &self.playing {
            put_str(out, move_id);
        }
        put_bool(out, self.started);
        put_bool(out, self.cooling);
        put_bool(out, self.fighter_control.is_some());
        if let Some(pattern) = &self.fighter_control {
            put_u32(out, pattern.verbs.len() as u32);
            for (verb, move_id) in &pattern.verbs {
                put_str(out, verb);
                put_str(out, move_id);
            }
            put_bool(out, pattern.fly_enabled);
            put_f32(out, pattern.gravity_scale);
            put_bool(out, pattern.movement.is_some());
        }
        put_bool(out, self.resting_fighter.is_some());
        if let Some(fighter) = &self.resting_fighter {
            fighter.encode_cursor(out);
        }
    }
}

/// The effects of the fighter that call the fist of his giant out of a
/// portal (`gnu_ton_vfx`). They are of the platform-fighter stage. In his
/// boss fight the giant is under him and has its own punch, so a move that
/// calls the fist is a blow of his book here.
pub(super) const CALLED_FIST: &str = "gnu_fist_";

/// A move of the fighter's table, made for the main game and for his body, by
/// the pack's `gnu_ton_duel` (`data/ambition_rules.ron`).
fn duel_spec(spec: &MoveSpec, tuning: &GnuTonDuelRules) -> MoveSpec {
    let aerial = spec.id.starts_with("air_");
    let mut spec = spec.clone();
    spec.id = format!("{PREFIX}{}", spec.id);
    let events = spec.events.len();
    spec.events
        .retain(|event| !matches!(&event.kind, MoveEventKind::Vfx { effect, .. } if effect.starts_with(CALLED_FIST)));
    if spec.events.len() != events {
        for volume in spec.windows.iter_mut().flat_map(|window| &mut window.volumes) {
            if let VolumeShape::Rect { offset, half_extents } = &mut volume.shape {
                (*offset, *half_extents) = (tuning.book.offset, tuning.book.half_extents);
            }
            // The fist was the picture of the blow; the book's is his stroke.
            volume.vfx = Some(ambition_entity_catalog::authoring::SLASH_ARC_VFX.to_string());
            volume.geometry = ambition_entity_catalog::VolumeGeometry::Sprite;
        }
    }
    for window in &mut spec.windows {
        for volume in &mut window.volumes {
            let strike = if volume.damage >= tuning.heavy_damage { tuning.heavy } else { tuning.light };
            volume.damage = strike.hearts;
            volume.knockback = strike.launch;
            volume.knockback_growth = None;
            if let VolumeShape::Rect { offset, half_extents } = &mut volume.shape {
                offset.0 *= tuning.reach;
                half_extents.0 *= tuning.reach;
                if aerial {
                    half_extents.1 = half_extents.1.max(tuning.least_half_height);
                } else if offset.1 <= tuning.overhead {
                    offset.1 *= tuning.overhead_rise;
                    half_extents.1 *= tuning.overhead_grow;
                } else {
                    offset.1 = tuning.at_the_player;
                    half_extents.1 = (half_extents.1 * tuning.reach).max(tuning.least_half_height);
                }
            }
        }
    }
    spec
}

/// The verbs of the fighter's table that he fights with on the giant: his
/// strikes, his smashes, and the specials whose blows are volumes that
/// [`duel_spec`] makes. Not his grab, pummel and throws, nor `special_down`
/// (a counter): their damage is in their effects' parameters, in the
/// fighter's own units, and the duel does not make it. Not `special_forward`:
/// a dash with no stop at a ledge, longer than the giant's back. Not his taunt.
fn duels_with(verb: &str) -> bool {
    verb == "attack"
        || verb.starts_with("attack_")
        || verb.starts_with("smash_")
        || matches!(verb, "special" | "special_up" | "special_air_down")
}

/// The duel moves, made from the fighter's table in the pack this App plays.
fn duel_specs(pack: &crate::pack::SelectedContentPack, tuning: &GnuTonDuelRules) -> Vec<MoveSpec> {
    let table = fighter_kit(pack);
    let mut selected: std::collections::BTreeSet<&str> =
        table.verbs.iter().filter_map(|(verb, id)| duels_with(verb).then_some(id.as_str())).collect();
    let mut followups: Vec<_> = selected.iter().copied().collect();
    while let Some(id) = followups.pop() {
        if let Some(spec) = table.move_by_id(id) {
            for window in &spec.windows {
                if let WindowTag::Cancelable { into, .. } = &window.tag {
                    for next in into.iter().filter(|next| table.move_by_id(next).is_some()
                        && !table.verbs.values().any(|bound| bound == *next)) {
                        if selected.insert(next) {
                            followups.push(next);
                        }
                    }
                }
            }
        }
    }
    table.moves.iter().filter(|spec| selected.contains(spec.id.as_str())).map(|spec| {
        let mut resolved = duel_spec(spec, tuning);
        for window in &mut resolved.windows {
            if let WindowTag::Cancelable { into, .. } = &mut window.tag {
                into.retain(|id| selected.contains(id.as_str()) || table.move_by_id(id).is_none());
                for next in into.iter_mut().filter(|id| selected.contains(id.as_str())) {
                    *next = format!("{PREFIX}{next}");
                }
            }
        }
        resolved
    }).collect()
}

fn fighter_kit(pack: &crate::pack::SelectedContentPack) -> &ambition_entity_catalog::MovesetContract {
    ambition_characters::moveset_content_schema::lowered_movesets(pack.get())
        .and_then(|tables| tables.get(FIGHTER))
        .unwrap_or_else(|| panic!("the pack has no move table for `{FIGHTER}`"))
}

#[derive(Component, Default, PartialEq)]
pub(in crate::bosses) struct DuelChoices(DuelOptions);

pub(in crate::bosses) fn duel_choices(world: &World, scholar: Entity) -> Option<DuelOptions> {
    world.get::<DuelChoices>(scholar).map(|choices| choices.0)
}

/// Score the permitted strikes before the conductor chooses an action.
pub(in crate::bosses) fn observe_duel_choices(
    strikes: MoveStrikeResolver,
    mut scholars: Query<(
        Entity,
        &BodyKinematics,
        &ActorTarget,
        &ActorMoveset,
        Option<&ResolvedMotionFrame>,
        Option<&MovePlayback>,
        Has<ConductedSequence>,
        &mut DuelChoices,
    )>,
    bodies: Query<(&BodyKinematics, Option<&ResolvedMotionFrame>, Option<&MovePlayback>, Option<&BodyCombat>)>,
) {
    for (scholar, me, target, moves, frame, playback, fighter_control, mut choices) in &mut scholars {
        let committed = playback.is_some_and(|playing| {
            playing.spec.id.starts_with(PREFIX) && !playing.finished()
        });
        if fighter_control {
            choices.set_if_neq(DuelChoices(DuelOptions { committed, ..Default::default() }));
            continue;
        }
        let score_choices = || {
            let foe_entity = target.entity?;
            let (foe, foe_frame, foe_move, foe_combat) = bodies.get(foe_entity).ok()?;
            let world_basis = AccelerationFrame::new(Vec2::Y);
            let basis = frame.map_or_else(
                || world_basis,
                ResolvedMotionFrame::basis,
            );
            let offset = basis.to_local(foe.pos - me.pos);
            if offset.x.abs() > 160.0 || offset.y.abs() > 140.0 {
                return None;
            }
            let geometry = strikes.for_owner(scholar, me.canonical_size)?;
            let extent = world_basis.project_half_extents(foe.half_extent(), basis);
            let relative_vel = basis.to_local(foe.vel - me.vel).clamp_length_max(300.0);
            let protected_for = foe_combat.map_or(0.0, |combat| combat.damage_invuln_timer);
            let best = |indices: std::ops::Range<usize>, velocity: Vec2| {
                indices
                    .filter_map(|index| {
                        let id = arms::DUEL_MOVES[index].0;
                        let spec = moves.0.moves.iter().find(|spec| spec.id.strip_prefix(PREFIX) == Some(id))?;
                        let contact = geometry.first_contact(
                            spec, protected_for..=spec.duration_s, offset.x.signum(),
                            offset, velocity, extent,
                        )?;
                        Some((index as u32 + 1, contact + spec.duration_s * 0.4))
                    })
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .map_or(0, |(choice, _)| choice)
            };
            let incoming = foe_move.is_some_and(|playing| {
                let foe_basis = foe_frame.map_or(world_basis, ResolvedMotionFrame::basis);
                strikes.for_owner(foe_entity, foe.canonical_size).is_some_and(|attack| {
                    attack.contact_time(
                        playing,
                        arms::GUARD_LOOKAHEAD,
                        foe_basis.to_local(me.pos - foe.pos),
                        foe_basis.to_local(me.vel - foe.vel).clamp_length_max(300.0),
                        world_basis.project_half_extents(me.half_extent(), foe_basis),
                    ).is_some()
                })
            });
            Some(DuelOptions {
                ground: best(0..arms::DASH_ATTACK, basis.to_local(foe.vel).clamp_length_max(300.0)),
                air: best(arms::DASH_ATTACK + 1..arms::DUEL_MOVES.len(), relative_vel),
                incoming,
                protected: protected_for > 0.0,
                ..Default::default()
            })
        };
        let mut options = score_choices().unwrap_or_default();
        options.committed = committed;
        choices.set_if_neq(DuelChoices(options));
    }
}

/// Put the scholar under fighter control during a free shoulder duel.
#[allow(clippy::type_complexity)]
pub fn duel_gnu_ton(
    mut commands: Commands,
    pack: Res<crate::pack::SelectedContentPack>,
    tuning: Res<crate::tuning::AmbitionTuning>,
    characters: Res<ambition_characters::prepared::PreparedCharacterRegistry>,
    ladders: ambition_platformer2d_world::governing_rules::RulesOf<
        ambition_characters::brain::fighter::FighterBrainLadder,
    >,
    mut scholars: Query<(
        Entity,
        &BossConfig,
        &BodyHealth,
        &ambition_extension_host::BodyRecords,
        &mut ActorMoveset,
        &mut BossAttackIntent,
        Option<&mut MovePlayback>,
        Option<&mut GnuTonDuel>,
        Option<&mut PinnedRow>,
        (
            &mut Brain,
            &mut ambition_platformer2d_core::BodyFlightState,
            &mut ambition_platformer2d_core::AbilityContributions,
            &mut ambition_platformer2d_core::ActorSurfaceState,
            Option<&ambition_platformer2d_core::AuthoredMovementTuning>,
            Option<&ConductedSequence>,
            Has<ambition_mount::Mounted>,
            Has<ambition_characters::control::CommandedVelocity>,
            Option<&mut ambition_combat::components::CombatTuning>,
        ),
    )>,
) {
    use ambition_platformer2d_core as ae;
    use ae::{claim_pose_hold, release_pose_hold, AbilityContribution, AbilitySet, PoseHold};
    use ambition_combat::components::PressesEnterAtStrike;
    use ambition_characters::brain::fighter::{profile_for_level, FighterCfg, FighterState};

    for (entity, config, health, records, mut moveset, mut intent, mut playback, duel, row,
        (mut brain, mut flight, mut verbs, mut surface, movement, sequence, mounted, driven, combat)) in &mut scholars
    {
        if config.behavior.id != GNU_TON_ID {
            continue;
        }
        let Some(mut duel) = duel else {
            // His strikes are drawn with the fighter's art (his stroke of ink).
            commands.entity(entity).insert((GnuTonDuel::default(), ambition_characters::actor::StrikesAs(FIGHTER.into())));
            continue;
        };
        // His body has the duel moves beside the pattern's.
        // Made when a body has none of them, from the pack, and kept by no
        // one but the body: this system is in the schedule that rewinds.
        if moveset.0.moves.iter().all(|spec| !spec.id.starts_with(PREFIX)) {
            moveset.0.moves.extend(duel_specs(&pack, &tuning.0.gnu_ton_duel));
        }
        let conductor = records.get(&Conductor::KEY).and_then(|record| Conductor::from_record(record).ok()).filter(|_| health.alive());
        let fighting = conductor.as_ref().is_some_and(Conductor::fighter_duel);
        // A fighter takes a blow as a fighter: a launch, hitstun and hitlag.
        // Under the conductor he takes it standing, as each boss does. The
        // response is derived from the control owner on each tick.
        if let Some(mut combat) = combat {
            let blows = if fighting {
                ambition_combat::components::BlowResponse::Staggers
            } else {
                ambition_combat::components::BlowResponse::Stands
            };
            if combat.blows != blows {
                combat.blows = blows;
            }
        }
        if fighting {
            if sequence.is_none() {
                if let Some(pb) = playback.as_mut() {
                    cancel_move_playback(&mut commands, entity, pb, MoveEnd::Interrupted);
                }
                let fighter = duel.resting_fighter.take().unwrap_or_else(|| {
                    let cfg = FighterCfg::new(profile_for_level(tuning.0.gnu_ton_duel.fighter_level, ladders.of(entity)));
                    let mut state = FighterState::new(&cfg, 1);
                    if cfg.profile.apm_cap > 0.0 {
                        state.apm.elapsed_ticks = (60.0 * cfg.tick_hz / cfg.profile.apm_cap).ceil() as u32;
                    }
                    state.ticks_until_decision = 2;
                    Brain::StateMachine(StateMachineCfg::Fighter {
                        cfg: Box::new(cfg), state: Box::new(state),
                    })
                });
                let bindings = fighter_kit(&pack).verbs.iter().filter_map(|(verb, id)| {
                    let converted = format!("{PREFIX}{id}");
                    moveset.0.move_by_id(&converted).is_some().then(|| (verb.clone(), converted))
                }).collect();
                let previous = std::mem::replace(&mut *brain, fighter);
                let Brain::StateMachine(StateMachineCfg::BossPattern { cfg, state }) = previous else {
                    *brain = previous;
                    continue;
                };
                let fighter_movement = ae::MovementTuning::default();
                let fighter_movement = characters.get(FIGHTER)
                    .and_then(|character| character.fighter_body)
                    .map_or(fighter_movement, |body| body.over(fighter_movement));
                commands.entity(entity)
                    .insert((ConductedSequence { cfg, cursor: state }, ae::AuthoredMovementTuning(fighter_movement)))
                    .remove::<PressesEnterAtStrike>();
                duel.fighter_control = Some(ScriptedBodyControl {
                    verbs: std::mem::replace(&mut moveset.0.verbs, bindings),
                    fly_enabled: flight.fly_enabled,
                    gravity_scale: surface.gravity_scale,
                    movement: movement.copied(),
                });
                flight.fly_enabled = false;
                surface.gravity_scale = 1.0;
                release_pose_hold(&mut commands, entity, PoseHold::Ride);
                duel.playing = None;
                duel.started = false;
            }
            verbs.set_terms(SHOULDER_FIGHT, &[
                AbilityContribution::Lend(AbilitySet {
                    move_horizontal: true, jump: true, variable_jump: true, double_jump: true,
                    fast_fall: true, dodge: true, shield: true, ..AbilitySet::NONE
                }),
                AbilityContribution::Ceiling(AbilitySet { fly: false, ..AbilitySet::ALL }),
            ]);
            intent.clear();
            continue;
        }
        verbs.set_terms(SHOULDER_FIGHT, &[]);
        if let (Some(sequence), Some(pattern)) = (sequence, duel.fighter_control.take()) {
            let previous = std::mem::replace(&mut *brain, Brain::StateMachine(StateMachineCfg::BossPattern {
                cfg: sequence.cfg.clone(),
                state: sequence.cursor.clone(),
            }));
            if let Brain::StateMachine(StateMachineCfg::Fighter { cfg, state }) = previous {
                let mut fresh = FighterState::new(&cfg, state.noise);
                fresh.habits = state.habits;
                fresh.apm = state.apm;
                fresh.ticks_until_decision = 2;
                duel.resting_fighter = Some(Brain::StateMachine(StateMachineCfg::Fighter {
                    cfg, state: Box::new(fresh),
                }));
            }
            let mut scholar = commands.entity(entity);
            scholar.remove::<ConductedSequence>().insert(PressesEnterAtStrike);
            if let Some(tuning) = pattern.movement {
                scholar.insert(tuning);
            } else {
                scholar.remove::<ae::AuthoredMovementTuning>();
            }
            moveset.0.verbs = pattern.verbs;
            flight.fly_enabled = pattern.fly_enabled;
            surface.gravity_scale = pattern.gravity_scale;
            if mounted && !driven {
                claim_pose_hold(&mut commands, entity, PoseHold::Ride);
            }
            if let Some(pb) = playback.as_mut() {
                cancel_move_playback(&mut commands, entity, pb, MoveEnd::Interrupted);
                playback = None;
            }
        }
        let (fights, chosen) = conductor.as_ref().map_or((false, None), Conductor::duel);
        // A blow launched him: his move is stopped, whatever part of it plays.
        if conductor.as_ref().is_some_and(Conductor::reels) {
            if let Some(pb) = playback.as_mut().filter(|pb| pb.spec.id.starts_with(PREFIX)) {
                cancel_move_playback(&mut commands, entity, pb, MoveEnd::Interrupted);
                playback = None;
            }
        }

        if !fights {
            // A move of the duel that still plays is stopped.
            if let Some(pb) = playback.as_mut().filter(|pb| pb.spec.id.starts_with(PREFIX)) {
                cancel_move_playback(&mut commands, entity, pb, MoveEnd::Interrupted);
            }
            if duel.playing.take().is_some() || duel.started {
                duel.started = false;
                duel.cooling = true;
            }
            // The pattern's move that the duel cut is not played from its
            // middle: wait for its next tell, or for no move.
            if duel.cooling {
                if intent.active_profile.is_some() && intent.telegraph_profile.is_none() {
                    intent.clear();
                } else {
                    duel.cooling = false;
                }
            }
            continue;
        }

        // He fights: the pattern's move is not played.
        duel.cooling = true;
        if let Some(pb) = playback.as_mut().filter(|pb| !pb.spec.id.starts_with(PREFIX)) {
            cancel_move_playback(&mut commands, entity, pb, MoveEnd::Interrupted);
            playback = None;
        }
        // The move that plays is over when it is gone from the body.
        let on_body = playback.as_ref().map(|pb| pb.spec.id.clone());
        if duel.started && on_body.is_none() {
            duel.playing = None;
            duel.started = false;
        }
        match chosen {
            // A new choice, and no move plays: it starts.
            Some((id, turn)) if turn != duel.turn && duel.playing.is_none() => {
                duel.turn = turn;
                duel.playing = Some(format!("{PREFIX}{id}"));
                duel.started = false;
            }
            // He chose no move (a blow landed on him): his move stops if it
            // has not struck yet.
            None => {
                if let Some(pb) = playback.as_mut() {
                    let strikes_at = pb.spec.windows.iter().find(|w| matches!(w.tag, WindowTag::Active)).map_or(0.0, |w| w.start_s);
                    if pb.t < strikes_at {
                        cancel_move_playback(&mut commands, entity, pb, MoveEnd::Interrupted);
                        playback = None;
                    }
                }
                if playback.is_none() {
                    duel.playing = None;
                    duel.started = false;
                }
            }
            _ => {}
        }
        match duel.playing.clone() {
            Some(id) => {
                duel.started |= on_body.as_deref() == Some(id.as_str());
                // The duel plays the move's first beat: no authored lengths.
                *intent = BossAttackIntent {
                    telegraph_profile: Some(BossAttackProfile::Special(id)),
                    ..Default::default()
                };
            }
            None => intent.clear(),
        }
        if let (Some(pb), Some(mut row)) = (playback.as_ref(), row) {
            pin_move(&mut row, pb);
        }
    }
}

/// The length of a tick, for the clock of a row with no clock of its own (s).
const TICK_S: f32 = 1.0 / 60.0;

/// Under the shared fighter he is drawn as a fighter body is: in his move,
/// else in the rows the actor road draws his body in
/// ([`ambition_sim_view::ActorRoadBody`]). His conductor draws him in its own
/// rows in its scripted beats, and asks for no row while he fights.
pub fn draw_fighter_gnu_ton(
    tick: Res<ambition_time::SimTick>,
    mut scholars: Query<(
        &BossConfig,
        &ambition_extension_host::BodyRecords,
        Option<&MovePlayback>,
        &mut PinnedRow,
        ambition_sim_view::ActorRoadBody,
    )>,
) {
    for (config, records, playback, mut row, body) in &mut scholars {
        let fighting = config.behavior.id == GNU_TON_ID
            && body.health.alive()
            && records.get(&Conductor::KEY)
                .and_then(|record| Conductor::from_record(record).ok())
                .is_some_and(|conductor| conductor.fighter_duel());
        if !fighting {
            continue;
        }
        match playback.filter(|pb| !pb.settled()) {
            Some(pb) => pin_move(&mut row, pb),
            None => body.pin_as_actor(&mut row, tick.get() as f32 * TICK_S),
        }
    }
}

/// He is drawn in the move: its row or a fallback, on the move's phase, as
/// the actor road draws a move (`ClipRequest::for_move`).
fn pin_move(row: &mut PinnedRow, pb: &MovePlayback) {
    let mut names: Vec<&str> = vec![pb.spec.clip.clip.as_str()];
    names.extend(pb.spec.clip.fallbacks.iter().map(String::as_str));
    row.pin_phase(&names, pb.phase());
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The duel makes a fighter's move by the pack's `gnu_ton_duel`: an edit
    /// to a heavy move's hearts in `data/ambition_rules.ron` is what his heavy
    /// moves deal, with no Rust build. The light moves are the control.
    #[test]
    fn the_duel_makes_his_moves_by_the_pack_file() {
        const HEAVY: &str = "heavy: (hearts: 2, launch: 1.7),";
        let damages = |edit: Option<&'static str>| {
            let pack = crate::pack::compile_pack_with(|path, text| match edit {
                Some(to) if path == "data/ambition_rules.ron" => {
                    assert_eq!(text.matches(HEAVY).count(), 1, "the edit anchor");
                    text.replace(HEAVY, to)
                }
                _ => text,
            })
            .unwrap_or_else(|failure| panic!("{}", failure.render()));
            let tuning = ambition_content_schemas::rules::lowered_ambition_rules(&pack).expect("the pack states its tuning");
            let specs = duel_specs(&crate::pack::SelectedContentPack(std::sync::Arc::new(pack)), &tuning.gnu_ton_duel);
            let mut damages: Vec<i32> =
                specs.iter().flat_map(|spec| &spec.windows).flat_map(|window| &window.volumes).map(|volume| volume.damage).collect();
            damages.sort();
            damages.dedup();
            damages
        };
        assert_eq!(damages(None), vec![1, 2], "the shipped file: light moves deal 1 heart, heavy ones 2");
        assert_eq!(damages(Some("heavy: (hearts: 5, launch: 1.7),")), vec![1, 5], "the edited file is what his heavy moves deal");
    }

    /// A move that calls the fist of his giant strikes with the pack's `book`
    /// box, at the duel's `reach`: an edit to the box in
    /// `data/ambition_rules.ron` is the blow, with no Rust build.
    #[test]
    fn the_book_is_the_pack_files_box() {
        const BOOK: &str = "book: (offset: (42.0, -4.0), half_extents: (30.0, 24.0)),";
        const RISE: &str = "overhead_rise: 1.6,";
        let widths = |edit: Option<(&'static str, &'static str)>| {
            let pack = crate::pack::compile_pack_with(|path, text| match edit {
                Some((from, to)) if path == "data/ambition_rules.ron" => {
                    assert_eq!(text.matches(from).count(), 1, "the edit anchor");
                    text.replace(from, to)
                }
                _ => text,
            })
            .unwrap_or_else(|failure| panic!("{}", failure.render()));
            let tuning = ambition_content_schemas::rules::lowered_ambition_rules(&pack).expect("the pack states its tuning");
            let specs = duel_specs(&crate::pack::SelectedContentPack(std::sync::Arc::new(pack)), &tuning.gnu_ton_duel);
            let boxes = specs
                .iter()
                .flat_map(|spec| &spec.windows)
                .flat_map(|window| &window.volumes)
                .filter_map(|volume| match volume.shape {
                    VolumeShape::Rect { offset, half_extents } => Some((offset, half_extents.0)),
                    _ => None,
                })
                .collect::<Vec<_>>();
            (boxes, tuning.gnu_ton_duel.reach)
        };
        let near = |(a, b): (f32, f32), (c, d): (f32, f32)| (a - c).abs() < 1e-3 && (b - d).abs() < 1e-3;
        let (shipped, reach) = widths(None);
        let (edited, _) = widths(Some((BOOK, "book: (offset: (50.0, -4.0), half_extents: (36.0, 24.0)),")));
        let flat = |boxes: Vec<((f32, f32), f32)>| boxes.into_iter().map(|(offset, half)| (offset.0, half)).collect::<Vec<_>>();
        let (lifted, _) = widths(Some((RISE, "overhead_rise: 2.0,")));
        // A blow over his head rises by the file's `overhead_rise`.
        let rose = shipped
            .iter()
            .zip(&lifted)
            .filter(|((before, _), (after, _))| (after.1 - before.1 * 2.0 / 1.6).abs() < 1e-3 && before.1 != 0.0)
            .count();
        assert!(rose > 0, "no blow over his head rose by the edited `overhead_rise`");
        let (shipped, edited) = (flat(shipped), flat(edited));
        assert_eq!(shipped.len(), edited.len(), "the edit changed which volumes the duel makes");
        let mut books = 0;
        for (before, after) in shipped.iter().zip(&edited) {
            if near(*before, (42.0 * reach, 30.0 * reach)) {
                books += 1;
                assert!(near(*after, (50.0 * reach, 36.0 * reach)), "a book blow became {after:?}, not the edited box at reach {reach}");
            } else {
                assert!(near(*before, *after), "a volume that is not the book moved from {before:?} to {after:?}");
            }
        }
        assert!(books > 0, "no duel move strikes with the book, so this test proves nothing");
    }
}
