//! Tests of the moves the game ships for `npc_oiler`, Oiler at running speed.
//!
//! The table is content: `assets/data/movesets/oiler.ron`, where the design is
//! stated. These tests read it through [`crate::authored_movesets::shipped`],
//! the table the pack loads, and hold the design's intent, not its numbers: a
//! caster who out-ranges the roster, whose heavy hits land away from his body,
//! who is at power parity with the roster, and whose down-B becomes his
//! max-power form. The roster is this crate's other fighters, measured each run.

/// When the geyser's column arrives, after a windup you can see and hear (the
/// ground swells first: `oil_geyser_emerge`).
#[cfg(test)]
const GEYSER_AT_S: f32 = 0.22;

/// When the geyser lets go. `the_geyser_is_a_save_and_not_a_flight` checks the
/// arithmetic.
#[cfg(test)]
const GEYSER_ENDS_S: f32 = 1.3;

/// The rise the geyser commands, engine units per second against gravity.
/// Applied with `ImpulseMode::Set`, so a falling Oiler gets the same climb as a
/// standing one.
#[cfg(test)]
const GEYSER_SPEED: f32 = 780.0;

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_entity_catalog::{
        AttackDir, HitVolume, ImpulseMode, MoveEventKind, MoveSpec, MovesetContract, VolumeShape, WindowTag,
    };

    fn oiler() -> MovesetContract {
        crate::authored_movesets::shipped("npc_oiler")
    }

    fn find(set: &MovesetContract, id: &str) -> MoveSpec {
        set.moves
            .iter()
            .find(|m| m.id == id)
            .unwrap_or_else(|| panic!("{id} exists"))
            .clone()
    }

    fn bound(set: &MovesetContract, verb: &str) -> MoveSpec {
        set.move_for_verb(verb)
            .unwrap_or_else(|| panic!("`{verb}` names a move of the table"))
            .clone()
    }

    fn volumes(m: &MoveSpec) -> impl Iterator<Item = &HitVolume> {
        m.windows
            .iter()
            .filter(|w| matches!(w.tag, WindowTag::Active))
            .flat_map(|w| w.volumes.iter())
            .filter(|v| v.damage > 0)
    }

    /// How far ahead of his centre the volume's far edge is, along his facing.
    fn far_edge(v: &HitVolume) -> f32 {
        match v.shape {
            VolumeShape::Rect { offset, half_extents } => offset.0 + half_extents.0,
            VolumeShape::Circle { offset, radius } => offset.0 + radius,
        }
    }

    /// How far ahead of his centre the volume's near edge is.
    fn near_edge(v: &HitVolume) -> f32 {
        match v.shape {
            VolumeShape::Rect { offset, half_extents } => offset.0 - half_extents.0,
            VolumeShape::Circle { offset, radius } => offset.0 - radius,
        }
    }

    fn reach(m: &MoveSpec) -> f32 {
        volumes(m).map(far_edge).fold(0.0, f32::max)
    }

    fn growth(m: &MoveSpec) -> f32 {
        volumes(m).filter_map(|v| v.knockback_growth).fold(0.0, f32::max)
    }

    /// The most a move can deal on one use. Contiguous active windows share one
    /// hit set (strong-early, weak-late is ONE hit), so a run of them counts its
    /// best volume once; a gap starts a new hit.
    fn damage_per_use(m: &MoveSpec) -> i32 {
        let mut active: Vec<_> = m
            .windows
            .iter()
            .filter(|w| matches!(w.tag, WindowTag::Active) && w.volumes.iter().any(|v| v.damage > 0))
            .collect();
        active.sort_by(|a, b| a.start_s.total_cmp(&b.start_s));
        let mut total = 0;
        let mut run_best = 0;
        let mut run_end = f32::NEG_INFINITY;
        for w in active {
            let best = w.volumes.iter().map(|v| v.damage).max().unwrap_or(0);
            if (w.start_s - run_end).abs() < 1e-4 {
                run_best = run_best.max(best);
            } else {
                total += run_best;
                run_best = best;
            }
            run_end = w.end_s;
        }
        // A blow that stays, or that comes again, is of the same use.
        let left: i32 = m
            .events
            .iter()
            .filter_map(|event| match &event.kind {
                MoveEventKind::Effect(effect) if effect.key == ambition_entity_catalog::smash_places::LEFT_BLOW => {
                    effect.params.hydrate::<ambition_entity_catalog::smash_places::LeftBlowParams>().ok()
                }
                _ => None,
            })
            .map(|blow| blow.damage)
            .sum();
        total + run_best + left
    }

    fn median(mut xs: Vec<f32>) -> f32 {
        assert!(!xs.is_empty(), "a median of nothing");
        xs.sort_by(f32::total_cmp);
        let n = xs.len();
        if n % 2 == 1 { xs[n / 2] } else { (xs[n / 2 - 1] + xs[n / 2]) / 2.0 }
    }

    /// The roster he is measured against: every other table this crate ships
    /// that a platform fighter's buttons can play (it binds a forward tilt, a
    /// forward smash, a forward air and a grab). Neither of his own forms.
    fn roster() -> Vec<MovesetContract> {
        let fighters: Vec<MovesetContract> = crate::authored_movesets::tables()
            .into_iter()
            .filter(|(id, _)| !id.starts_with("npc_oiler"))
            .map(|(_, set)| set)
            .filter(|set| {
                ["attack", "attack_forward", "smash_forward", "attack_air_forward", "grab"]
                    .iter()
                    .all(|verb| set.move_for_verb(verb).is_some())
            })
            .collect();
        // Anti-vacuity: a filter that kept nobody makes every median a panic or a lie.
        assert!(fighters.len() >= 10, "only {} fighters to measure against", fighters.len());
        fighters
    }

    fn roster_median(verb: &str, measure: impl Fn(&MoveSpec) -> f32) -> f32 {
        median(
            roster()
                .iter()
                .filter_map(|set| set.move_for_verb(verb))
                .map(measure)
                .filter(|x| *x > 0.0)
                .collect(),
        )
    }

    /// Every press a body can make reaches a move, in both postures, and the
    /// specials that define him are there in both. The CPU kit builder and a
    /// human's stick use the same function.
    #[test]
    fn both_postures_reach_his_whole_kit() {
        let set = oiler();
        let reachable = |grounded: bool| -> std::collections::BTreeSet<String> {
            let mut ids = std::collections::BTreeSet::new();
            for base in ["attack", "smash", "special"] {
                for dir in [AttackDir::Neutral, AttackDir::Forward, AttackDir::Back, AttackDir::Up, AttackDir::Down] {
                    if let Some(m) = set.move_for_directional_verb(base, dir, grounded) {
                        ids.insert(m.id.clone());
                    }
                }
            }
            ids
        };
        let on_ground = reachable(true);
        let airborne = reachable(false);
        assert!(on_ground.len() >= 10, "a grounded Oiler reaches {on_ground:?}");
        assert!(airborne.len() >= 8, "an airborne Oiler reaches {airborne:?}");
        // The cog, the burst, the geyser and the change of form answer in the air
        // too: a caster's projectile is an aerial tool.
        for verb in ["special", "special_forward", "special_up", "special_down"] {
            let id = bound(&set, verb).id;
            assert!(
                on_ground.contains(&id) && airborne.contains(&id),
                "`{verb}` ({id}) is not reachable in both postures"
            );
        }
    }

    /// His down-B, and only his down-B, changes him into his max-power form.
    #[test]
    fn his_down_b_and_nothing_else_becomes_max_power() {
        use ambition_entity_catalog::smash_form::{ChangeFormParams, CHANGE_FORM};
        let set = oiler();
        let changers: Vec<(String, ChangeFormParams)> = set
            .moves
            .iter()
            .flat_map(|m| {
                m.events.iter().filter_map(move |e| match &e.kind {
                    MoveEventKind::Effect(effect) if effect.key == CHANGE_FORM => {
                        Some((m.id.clone(), effect.params.hydrate().expect("change-form params hydrate")))
                    }
                    _ => None,
                })
            })
            .collect();
        assert_eq!(changers.len(), 1, "one move changes his form: {changers:?}");
        let (id, params) = &changers[0];
        assert_eq!(*id, bound(&set, "special_down").id, "and it is his down-B");
        assert_eq!(params.into, "npc_oiler_buff");
    }

    /// A caster: his tools reach where the roster's normals do not.
    ///
    /// The cog crosses most of a stage, the pressure burst lands past the
    /// roster's forward tilt, and his own forward tilt and forward air outreach
    /// the roster's by half again.
    #[test]
    fn the_caster_out_ranges_the_roster() {
        use ambition_entity_catalog::smash_seeker::{SeekerParams, SEEKER};
        let set = oiler();
        let normal = roster_median("attack_forward", reach);
        println!("[oiler range] roster forward tilt reaches {normal} px");

        let cog = bound(&set, "special");
        assert_eq!(volumes(&cog).count(), 0, "the cog is the hit, not a box at his hand");
        let shot: SeekerParams = cog
            .events
            .iter()
            .find_map(|e| match &e.kind {
                MoveEventKind::Effect(effect) if effect.key == SEEKER => effect.params.hydrate().ok(),
                _ => None,
            })
            .expect("his neutral-B throws a cog");
        assert!(
            shot.speed * shot.lifetime_s >= 4.0 * normal,
            "the cog flies {} px against a median forward tilt of {normal} px",
            shot.speed * shot.lifetime_s
        );

        let burst = bound(&set, "special_forward");
        let nearest = volumes(&burst).map(near_edge).fold(f32::MAX, f32::min);
        assert!(
            nearest > normal,
            "the burst begins {nearest} px out, inside the reach of a median forward tilt ({normal} px)"
        );

        for verb in ["attack_forward", "attack_air_forward"] {
            let his = reach(&bound(&set, verb));
            let theirs = roster_median(verb, reach);
            assert!(his >= 1.5 * theirs, "his `{verb}` reaches {his} px, the roster's {theirs} px");
        }
    }

    /// His heavy hits land away from his body: a foe at his chest is not under
    /// his forward smash or his side-B. And his jab is one rap, with no string
    /// to cancel into. That is what "weak up close" means here.
    #[test]
    fn up_close_he_is_weak() {
        let set = oiler();
        let jab_reach = roster_median("attack", reach);
        for verb in ["smash_forward", "special_forward"] {
            let m = bound(&set, verb);
            let nearest = volumes(&m).map(near_edge).fold(f32::MAX, f32::min);
            assert!(
                nearest > jab_reach,
                "`{}` reaches in to {nearest} px, inside a median jab's {jab_reach} px",
                m.id
            );
        }
        let jab = bound(&set, "attack");
        assert_eq!(
            jab.windows.iter().filter(|w| matches!(w.tag, WindowTag::Active)).count(),
            1,
            "his jab is one rap"
        );
        assert!(
            !jab.windows.iter().any(|w| matches!(w.tag, WindowTag::Cancelable { .. })),
            "his jab opens no string"
        );
    }

    /// Power parity: no move of his deals more in one use, or grows harder with
    /// the victim's damage, than the roster's median forward smash. The range is
    /// what he has; the power is the roster's.
    #[test]
    fn no_move_outpowers_the_roster() {
        let set = oiler();
        let smash_damage = roster_median("smash_forward", |m| damage_per_use(m) as f32);
        let smash_growth = roster_median("smash_forward", growth);
        println!("[oiler parity] roster forward smash: {smash_damage} damage, growth {smash_growth}");
        let mut striking = 0;
        for m in &set.moves {
            if volumes(m).next().is_none() {
                continue;
            }
            striking += 1;
            assert!(
                damage_per_use(m) as f32 <= smash_damage,
                "`{}` deals {} in one use; the roster's forward smash deals {smash_damage}",
                m.id,
                damage_per_use(m)
            );
            assert!(
                growth(m) <= smash_growth + 1e-3,
                "`{}` grows at {}; the roster's forward smash grows at {smash_growth}",
                m.id,
                growth(m)
            );
        }
        assert!(striking >= 15, "only {striking} of his moves strike");
    }

    /// His facet's stage clocks are the table's own windows, so the stage retime
    /// is the identity and the frames a reader sees in `oiler.ron` are the frames
    /// he plays. A facet rewritten from another template breaks this.
    #[test]
    fn the_table_is_authored_at_the_clocks_his_facet_states() {
        let facet = ambition_characters::smash_fighter::content_schema::facet(crate::pack::shipped(), "npc_oiler")
            .expect("Oiler has a fighter facet");
        let set = oiler();
        assert!(facet.move_timing.len() >= 15, "the facet times {} moves", facet.move_timing.len());
        let close = |a: f32, b: f32| (a - b).abs() < 1e-3;
        for (id, timing) in &facet.move_timing {
            let m = find(&set, id);
            let frames = m.frame_data();
            let first = frames.active_spans.iter().map(|s| s.0).fold(f32::INFINITY, f32::min);
            let last = frames.active_spans.iter().map(|s| s.1).fold(0.0, f32::max);
            assert!(
                close(first, timing.hit_s) && close(last, timing.last_s) && close(m.duration_s, timing.total_s),
                "`{id}` is authored {first}/{last}/{} and its facet says {}/{}/{}",
                m.duration_s,
                timing.hit_s,
                timing.last_s,
                timing.total_s
            );
            if let Some(lag) = timing.landing_lag_s {
                assert!(close(m.landing_lag_s.unwrap_or(-1.0), lag), "`{id}` lands with a different lag on the stage");
            }
        }
    }

    /// Every plate he leaves (the down smash's slick) throws
    /// straight up. A plate's launch is world-fixed, not mirrored by his facing,
    /// so a sideways one would throw toward one side of the stage whichever way
    /// he faced.
    #[test]
    fn every_plate_he_leaves_throws_straight_up() {
        use ambition_entity_catalog::smash_spring::{PlaceSpringParams, PLACE_SPRING};
        let plates: Vec<(String, PlaceSpringParams)> = oiler()
            .moves
            .iter()
            .flat_map(|m| {
                m.events.iter().filter_map(move |e| match &e.kind {
                    MoveEventKind::Effect(effect) if effect.key == PLACE_SPRING => {
                        Some((m.id.clone(), effect.params.hydrate().expect("plate params hydrate")))
                    }
                    _ => None,
                })
            })
            .collect();
        assert!(!plates.is_empty(), "the down smash's slick: {plates:?}");
        for (id, plate) in plates {
            assert!(
                plate.launch.0 == 0.0 && plate.launch.1 < 0.0,
                "`{id}` leaves a plate that throws {:?} (up is negative y)",
                plate.launch
            );
        }
    }

    /// The geyser leaves no plate. A plate throws whoever touches it, its
    /// dropper too, and one left at the crest sat under him as he started to
    /// fall: it threw him a second time, from the stage through the ceiling
    /// blast line (`smash_change_form::neither_forms_up_b_*` measures the climb).
    #[test]
    fn the_geyser_leaves_no_plate_in_its_own_path() {
        use ambition_entity_catalog::smash_spring::PLACE_SPRING;
        let up = find(&oiler(), "oil_geyser");
        assert!(
            !up.events.iter().any(|e| matches!(&e.kind, MoveEventKind::Effect(effect) if effect.key == PLACE_SPRING)),
            "the geyser drops a plate in its own path"
        );
    }

    /// The geyser is a save, not a flight. He cannot re-press while it plays (no
    /// `Cancelable` window), and the move outlasts its arc, so one full cycle
    /// gains no height. No cooldown or rollback state is needed.
    #[test]
    fn the_geyser_is_a_save_and_not_a_flight() {
        let g = ambition_platformer2d::engine_core::DEFAULT_TUNING.gravity;
        let to_apex = GEYSER_SPEED / g;
        let tail = GEYSER_ENDS_S - GEYSER_AT_S;
        assert!(
            tail > 2.0 * to_apex,
            "the column climbs for {to_apex:.3}s and is handed back {tail:.3}s after the burst; \
             anything at or under {:.3}s returns Oiler higher than it found him, which is flight",
            2.0 * to_apex
        );
        let up_b = find(&oiler(), "oil_geyser");
        assert!(up_b.landing_lag_s.unwrap_or(0.0) > 0.0, "landing out of it costs");
        assert_eq!(up_b.duration_s, GEYSER_ENDS_S);
        assert!(up_b.motion_scale_at(GEYSER_ENDS_S - 0.01) < 0.5, "the ride down is helpless");
        assert!(!up_b.windows.iter().any(|w| matches!(w.tag, WindowTag::Cancelable { .. })));
    }

    /// The rise is commanded, not added, and it is his only way home. `lift_speed`
    /// is derived from `Set` impulses only, so this also shows the brain and the
    /// recovery probe can see the move.
    #[test]
    fn the_geyser_commands_its_rise_and_is_the_only_way_home() {
        let set = oiler();
        let up_b = bound(&set, "special_up");
        assert_eq!(up_b.id, "oil_geyser");
        let burst = up_b
            .events
            .iter()
            .find_map(|e| match &e.kind {
                MoveEventKind::Impulse { local, mode } => Some((e.at_s, *local, *mode)),
                _ => None,
            })
            .expect("the recovery special displaces its owner");
        assert_eq!(burst.2, ImpulseMode::Set);
        assert!(burst.1 .1 < 0.0, "the burst must point AGAINST gravity");
        assert_eq!(burst.0, GEYSER_AT_S);
        let frames = up_b.frame_data();
        assert_eq!(frames.lift_speed, GEYSER_SPEED);
        assert_eq!(frames.lift_at_s, GEYSER_AT_S);
        let others: Vec<&str> = set
            .moves
            .iter()
            .filter(|m| m.id != "oil_geyser" && m.frame_data().lift_speed > 0.0)
            .map(|m| m.id.as_str())
            .collect();
        assert!(others.is_empty(), "these moves also claim to be ways home: {others:?}");
    }

    /// Jon's note on the geyser: "so the column reads as continuous rather than
    /// as one puff". The ground swells first (the tell), then one column rises
    /// with him from the burst (the first leg of his flight draws it), and the
    /// crest breaks last and inside the move.
    #[test]
    fn the_geyser_stages_its_three_rows_in_order() {
        use ambition_platformer2d::entity_catalog::smash_flight::{FlightParams, FLIGHT};
        let up_b = find(&oiler(), "oil_geyser");
        let at = |row: &str| -> Vec<f32> {
            up_b.events
                .iter()
                .filter_map(|e| match &e.kind {
                    MoveEventKind::Vfx { effect, .. } if effect == row => Some(e.at_s),
                    _ => None,
                })
                .collect()
        };
        let (emerge, impact) = (at("oil_geyser_emerge"), at("oil_geyser_impact"));
        let (starts, flight) = up_b
            .events
            .iter()
            .find_map(|e| match &e.kind {
                MoveEventKind::Effect(effect) if effect.key == FLIGHT => {
                    Some((e.at_s, effect.params.hydrate::<FlightParams>().expect("the flight reads")))
                }
                _ => None,
            })
            .expect("he rides the column");
        assert_eq!((emerge.len(), impact.len()), (1, 1));
        assert!(emerge[0] < GEYSER_AT_S, "the swell is the tell: it arrives before the burst");
        assert_eq!(starts, GEYSER_AT_S);
        assert_eq!(flight.legs[0].vfx, "oiler_geyser_column", "one column, from the first step of his way");
        assert!(impact[0] >= starts + flight.seconds() - 1e-3, "the crest breaks last");
        assert!(impact[0] < up_b.duration_s, "and inside the move, or nothing plays it");
    }

    /// Oiler's art is his own, and it all exists: every effect a move draws (an
    /// event, the cog's trail, a plate's cue) is a row of his own sheet. An
    /// effect no shipped sheet carries never plays. `is_authored_effect` reads
    /// the baked manifests, so this asks what the renderer asks.
    #[test]
    fn the_kit_looks_like_oiler_and_the_art_all_ships() {
        let sprite_content = ambition_platformer2d::sprite_sheet::test_support::shared_sprites();
        let set = oiler();
        let mut problems: Vec<String> = Vec::new();
        let mut effects = std::collections::BTreeSet::new();
        for m in &set.moves {
            problems.extend(
                m.presentation_problems(|name| {
                    ambition_platformer2d::sprite_sheet::fx::is_authored_effect(&sprite_content, name)
                }),
            );
            for ev in &m.events {
                match &ev.kind {
                    MoveEventKind::Vfx { effect, .. } => {
                        effects.insert(effect.clone());
                    }
                    // The cog's trail and a plate's cue are drawn rows too.
                    MoveEventKind::Effect(effect) => {
                        for (path, leaf) in effect.params.leaves() {
                            if let (true, ambition_entity_catalog::ParamLeaf::Text(row)) =
                                (path == "trail_vfx" || path == "vfx", leaf)
                            {
                                effects.insert(row);
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        assert!(problems.is_empty(), "{problems:?}");
        assert!(effects.len() >= 12, "a caster's kit drawn with too few rows: {effects:?}");
        for effect in &effects {
            let authored = ambition_platformer2d::sprite_sheet::fx::authored_effect(&sprite_content, effect)
                .unwrap_or_else(|| panic!("`{effect}` ships"));
            // The geyser and the oil on the ground have sheets of their own.
            assert!(
                authored.sheet.contains("sprites/full/oiler_"),
                "`{effect}` is drawn from `{}`; Oiler has his own sheet",
                authored.sheet
            );
        }
    }

    /// Every move names a clip the sheet draws. Without the fight rows, every
    /// swing would fall down the chain to `idle`. The oracle is the baked sheet
    /// record, so this fails if the sheet is republished without them.
    #[test]
    fn every_move_names_a_row_the_published_sheet_carries() {
        let sprite_content = ambition_platformer2d::sprite_sheet::test_support::shared_sprites();
        let record =
            ambition_platformer2d::sprite_sheet::character::sheets::record_for_sheet_key(&sprite_content, "oiler")
                .expect("Oiler's sheet is baked into the binary");
        let rows: std::collections::BTreeSet<&str> = record.rows.iter().map(|row| row.animation.as_str()).collect();
        assert!(rows.contains("idle") && rows.contains("walk"), "this is not Oiler's sheet: {rows:?}");
        for m in &oiler().moves {
            let chain: Vec<&str> = std::iter::once(m.clip.clip.as_str())
                .chain(m.clip.fallbacks.iter().map(String::as_str))
                .collect();
            let drawn = chain.iter().find(|row| rows.contains(*row));
            assert!(
                drawn.is_some_and(|row| *row != "idle"),
                "`{}` draws {chain:?}, and the published sheet answers none of it before `idle`. Rows: {rows:?}",
                m.id,
            );
        }
    }
}
