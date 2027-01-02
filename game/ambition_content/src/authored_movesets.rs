//! Every move table this crate ships, in one list, read from the content pack.
//!
//! This is not the selectable cast. Some fighters (Mary-O, Sanic) keep their
//! tables in their own crates, and this crate cannot see them.
//!
//! The cast's authority is `SmashRoster::assemble` against a live
//! `PreparedCharacterRegistry`, then each prepared character's
//! `kit.projectable_moveset()`. That needs an app;
//! `a_recovery_mount_cannot_be_deleted_by_one_hit` uses it.
//!
//! Use this list for questions about moves this crate authors (for example
//! `moveset_sound`).

use ambition_entity_catalog::MovesetContract;

/// The move table the game ships for `character`, read from the content pack.
///
/// A fighter's tests read this, so they guard the file the game plays and not
/// a copy of it.
pub fn shipped(character: &str) -> MovesetContract {
    ambition_characters::moveset_content_schema::lowered_movesets(crate::pack::shipped())
        .and_then(|table| table.get(character))
        .cloned()
        .unwrap_or_else(|| panic!("the shipped pack carries no move table for `{character}`"))
}

/// The move table `character` fights with on a platform-fighter stage: its
/// shipped table with the damage and the verbs its `smash_fighter` facet
/// states, which is what a Smash seat applies
/// (`smash_fighter::FIGHTER_DAMAGE`). A character with no facet fights with
/// its shipped table.
///
/// A test that compares fighters in PERCENT, or asks what a fighter's button
/// plays, reads this, not [`shipped`]: the shipped table's damage and verbs
/// are the character's home game's.
pub fn on_a_platform_fighter_stage(character: &str) -> MovesetContract {
    let moveset = shipped(character);
    match ambition_characters::smash_fighter::content_schema::facet(
        crate::pack::shipped(),
        character,
    ) {
        Some(facet) => ambition_characters::move_damage::move_damage_over(&facet.move_damage, moveset)
            .and_then(|moveset| ambition_characters::move_damage::verb_moves_over(&facet.verbs, moveset))
            .unwrap_or_else(|problems| panic!("`{character}`'s fighter facet does not fit: {problems:?}")),
        None => moveset,
    }
}

/// Every move table this crate ships, one entry per distinct table, keyed by
/// the first character id that wears it.
///
/// The fighters' tables are content, read from the pack the game loads. Two ids
/// that wear one table (the two cellular automatons) appear once, so a census
/// does not count one table twice.
pub fn tables() -> Vec<(String, MovesetContract)> {
    let lowered =
        ambition_characters::moveset_content_schema::lowered_movesets(crate::pack::shipped())
            .expect("the shipped pack carries a move section");
    let mut out: Vec<(String, MovesetContract)> = Vec::new();
    for (id, contract) in lowered {
        if !out.iter().any(|(_, seen)| seen == contract) {
            out.push((id.clone(), contract.clone()));
        }
    }
    out
}

#[cfg(test)]
mod reach_tests {
    use ambition_entity_catalog::smash_capture::{CaptureAttemptParams, CAPTURE_ATTEMPT};

    /// The ordinary ceiling for a grab's reach, in pixels.
    ///
    /// A fifth of the shipped smash platform's 480px width, the same as the
    /// smash demo's ceiling. It is stated against the stage, not the body.
    const ORDINARY_REACH_PX: f32 = 96.0;

    /// What a declared TETHER may reach instead.
    ///
    /// A third of the platform: a tether may surprise, but must not cover the
    /// stage.
    const TETHER_REACH_PX: f32 = 160.0;

    /// The grabs allowed past [`ORDINARY_REACH_PX`], and why.
    ///
    /// An allowlist, not a raised ceiling. Raising the ceiling to 160 would let
    /// every fighter grow a tether without review. Naming each exception makes it
    /// a reviewed fact.
    ///
    /// Name only the authored grab. `author_standing_grab` derives the running
    /// variant by cloning the standing grab's windows, so a tether standing grab
    /// is also a tether dash grab. Listing `…_grab_dash` separately would let the
    /// two drift.
    const TETHERS: &[&str] = &[
        // The ranged fighter. Its identity is built around distance, so its grab is
        // a tether.
        "polygon_projectile_grab",
        // Its void, which borrows the same grab.
        "void_projectile_polygon_grab",
        // Geppetto can catch a fighter with his thread.
        "npc_geppetto_grab",
    ];

    /// Is this move a declared tether, or the running variant the engine derives
    /// from one?
    fn declared_tether(move_id: &str) -> bool {
        TETHERS.iter().any(|tether| {
            move_id == *tether || move_id.strip_suffix("_dash") == Some(*tether)
        })
    }

    /// No authored grab reaches further than the stage allows, across every
    /// moveset this crate authors.
    ///
    /// The smash demo's
    /// `no_grab_this_demo_authors_reaches_further_than_the_stage_allows` covers
    /// only the demo's own movesets, because `ambition_demo_smash` does not
    /// depend on `ambition_content`. This test covers the movesets in
    /// `tables()`.
    #[test]
    fn no_authored_grab_reaches_further_than_the_stage_allows() {
        let mut seen = 0usize;
        let mut tethers_seen = 0usize;
        for (who, set) in super::tables() {
            for spec in &set.moves {
                for window in &spec.windows {
                    let Some(effect) = window.sustain_effect.as_ref() else {
                        continue;
                    };
                    if effect.key != CAPTURE_ATTEMPT {
                        continue;
                    }
                    let params: CaptureAttemptParams = effect
                        .params
                        .hydrate()
                        .expect("an authored capture attempt must hydrate");
                    seen += 1;
                    // The far edge of the reach box along the captor's facing.
                    let reach = params.offset.0.abs() + params.half_extents.0.abs();
                    let is_tether = declared_tether(&spec.id);
                    if is_tether {
                        tethers_seen += 1;
                    }
                    let ceiling = if is_tether {
                        TETHER_REACH_PX
                    } else {
                        ORDINARY_REACH_PX
                    };
                    assert!(
                        reach <= ceiling,
                        "{who}'s `{}` reaches {reach}px (offset {:?} + half \
                         {:?}), past the {ceiling}px ceiling. If this is a \
                         deliberate tether, add its move id to TETHERS here in \
                         the same commit that authors it; if it is a typo, this \
                         is the only thing that would have caught it",
                        spec.id,
                        params.offset,
                        params.half_extents,
                    );
                    assert!(
                        params.half_extents.0 > 0.0 && params.half_extents.1 > 0.0,
                        "{who}'s `{}` has a non-positive grab box {:?}, so it \
                         can never catch anybody",
                        spec.id,
                        params.half_extents,
                    );
                }
            }
        }
        // Population floor. This crate authors several standing grabs; finding none
        // means the capture key, the window shape or `tables()` changed.
        assert!(
            seen >= 3,
            "only {seen} authored capture attempt(s) were found across \
             {} movesets, so this guard is measuring nothing rather than passing",
            super::tables().len(),
        );
        // The allowlist must be live: an entry naming a removed move is an invisible
        // permission. Each tether contributes two moves (itself and the derived
        // running variant), so a lower count also catches a lost derivation.
        assert_eq!(
            tethers_seen,
            TETHERS.len() * 2,
            "TETHERS names {} move(s), which should appear as {} entries once \
             each derived `_dash` variant is counted, but {tethers_seen} were \
             found: {TETHERS:?}. Either an entry names a move that does not \
             exist, or `author_standing_grab` stopped deriving the running grab",
            TETHERS.len(),
            TETHERS.len() * 2,
        );
    }
}

#[cfg(test)]
mod flow_tests {
    use super::tables;

    /// Every shipped flow still runs the trace it was authored for (A12).
    ///
    /// `ambition_combat`'s flow tests use hand-built graphs, and `problems()` is
    /// structural only (dangling edges, unreachable `Finish`). This runs each
    /// shipped flow through the interpreter.
    ///
    /// Every road of every flow is checked, because these are all `Wait`-shaped.
    /// The timeout road (the whiff) must emit nothing: an `on_timeout` pointed at
    /// the `Emit` instead of `Finish` would give a free grab on a miss.
    ///
    /// The expected table is exact and must cover the discovered set, so a new
    /// authored flow fails this test until its trace is written down.
    #[test]
    fn every_shipped_flow_still_runs_the_trace_it_was_authored_for() {
        use ambition_combat::moveset::{advance_move_playback, MoveEventMessage, MovePlayback};
        use ambition_entity_catalog::MoveEventKind;
        use bevy::prelude::*;

        // A road is a contact state, not a boolean. The oni's flow branches on
        // `Blocked` after waiting on `Overlapped`, so it has three roads.
        // `MoveContact::overlapped` is `landed || connected || blocked`, so a blocked
        // road needs no separate landed flag.
        #[derive(Clone, Copy)]
        struct Road {
            what: &'static str,
            landed: bool,
            connected: bool,
            blocked: bool,
        }
        const WHIFFED: Road = Road {
            what: "touched nothing",
            landed: false,
            connected: false,
            blocked: false,
        };
        const CONNECTED: Road = Road {
            what: "connected with a body",
            landed: true,
            connected: true,
            blocked: false,
        };
        const BLOCKED: Road = Road {
            what: "was eaten by a guard",
            landed: true,
            connected: false,
            blocked: true,
        };

        let grab = ambition_entity_catalog::smash_capture::CAPTURE_ATTEMPT;
        let teleport = ambition_entity_catalog::smash_teleport::TELEPORT;

        // Every shipped flow, every road, and what it emits there.
        let expected: std::collections::BTreeMap<&str, Vec<(Road, Vec<&str>)>> = [
            (
                // The goblin's tackle: wait on the connect, grab, finish. A landed charge
                // grabs; a whiff must stay empty-handed.
                "headlong_charge",
                vec![
                    (CONNECTED, vec![grab]),
                    (WHIFFED, vec![]),
                    // A blocked charge must not grab. Waiting on the overlap would give the
                    // goblin a grab for running into a shield; this asserts the move's
                    // comment.
                    (BLOCKED, vec![]),
                ],
            ),
            (
                // The oni leader's iaijutsu: wait on the overlap, branch on the guard,
                // teleport behind them, finish.
                "iaijutsu",
                vec![
                    (BLOCKED, vec![teleport]),
                    // He does not escape a hit that landed: the branch's `otherwise` is
                    // `Finish`.
                    (CONNECTED, vec![]),
                    (WHIFFED, vec![]),
                ],
            ),
        ]
        .into_iter()
        .collect();

        /// What the flow emitted, in order.
        ///
        /// Use a `MessageReader` in a system, not a cursor per tick. A fresh cursor
        /// starts at the oldest buffered message, and bevy keeps messages for two
        /// frames, so each emission would be counted twice. Only the roads that emit
        /// can catch that, which is why the exact trace is pinned.
        #[derive(bevy::prelude::Resource, Default)]
        struct Seen(Vec<String>);

        fn capture(
            mut reader: bevy::prelude::MessageReader<MoveEventMessage>,
            mut seen: bevy::prelude::ResMut<Seen>,
        ) {
            for ev in reader.read() {
                if let MoveEventKind::Effect(effect) = &ev.kind {
                    seen.0.push(effect.key.clone());
                }
            }
        }

        /// One flow, driven through the real interpreter.
        fn trace(spec: &ambition_entity_catalog::MoveSpec, road: Road) -> Vec<String> {
            let mut app = App::new();
            app.add_message::<MoveEventMessage>();
            app.add_message::<ambition_combat::events::HitEvent>();
            app.add_message::<ambition_vfx::VfxInRoom>();
            app.add_message::<ambition_sfx::OwnedSfxMessage>();
            app.add_message::<ambition_vfx::vfx::DebrisBurstMessage>();
            app.init_resource::<ambition_time::WorldTime>();
            app.insert_resource(
                ambition_characters::actor::character_catalog::CharacterCatalog::empty(),
            );
            app.init_resource::<ambition_combat::authored_volumes::AuthoredAttackVolumeResolver>();
            {
                let mut time = app.world_mut().resource_mut::<ambition_time::WorldTime>();
                time.set_sim_dt(1.0 / 60.0);
                time.set_wall_dt(1.0 / 60.0);
            }
            app.init_resource::<Seen>();
            app.add_systems(Update, (advance_move_playback, capture).chain());

            let mut pb = MovePlayback::new(spec.clone(), 1.0);
            // The contact fact the flow branches on, set up front in the same fields
            // the strike seam and damage road write in production.
            pb.landed_hit = road.landed;
            pb.connected_hit = road.connected;
            pb.blocked_hit = road.blocked;
            let body = app
                .world_mut()
                .spawn((
                    // `advance_move_playback` narrows to combat bodies: with no
                    // faction the query does not match and the flow never runs.
                    ambition_characters::actor::ActorFaction::Player,
                    ambition_platformer2d_core::BodyKinematics::default(),
                    ambition_platformer2d_core::CenteredAabb::from_center_size(
                        ambition_platformer2d_core::Vec2::ZERO,
                        ambition_platformer2d_core::Vec2::new(20.0, 40.0),
                    ),
                    pb,
                ))
                .id();
            let _ = body;

            // Long enough for every authored timeout here (0.30s) to expire and
            // for the move to play out.
            for _ in 0..120 {
                app.update();
            }
            app.world().resource::<Seen>().0.clone()
        }

        let mut found: std::collections::BTreeSet<String> = Default::default();
        let mut wrong: Vec<String> = Vec::new();
        for (_, contract) in tables() {
            for mv in &contract.moves {
                if mv.flow.is_none() {
                    continue;
                }
                found.insert(mv.id.clone());
                let Some(roads) = expected.get(mv.id.as_str()) else {
                    continue;
                };
                for (road, want) in roads {
                    let got = trace(mv, *road);
                    if got != *want {
                        wrong.push(format!(
                            "{}: when the strike {}, expected {want:?} and it ran {got:?}",
                            mv.id, road.what
                        ));
                    }
                }
            }
        }

        assert!(
            wrong.is_empty(),
            "a shipped flow no longer runs the trace it was authored for:\n  {}",
            wrong.join("\n  ")
        );

        // Ratchet in both directions: a flow with no expectation is not covered,
        // and an expectation for a move with no flow is stale.
        let want: std::collections::BTreeSet<String> =
            expected.keys().map(|k| (*k).to_string()).collect();
        assert_eq!(
            found, want,
            "the set of shipped flows and the set this test pins have drifted \
             apart — a new authored flow needs its trace written down here, and a \
             removed one needs its line taken out"
        );
        // Anti-vacuity: an empty roster would satisfy both assertions above.
        assert!(
            found.len() >= 2,
            "this crate authors fewer than two flows, so the walk found almost \
             nothing and the guard is reporting on an empty population"
        );
    }

    /// Every held item a move creates has an art entry. Without one,
    /// `HeldItemArt` resolves to the placeholder quad.
    ///
    /// The scan is structural: `ParamValue` is a `ron::Value`, so this walks
    /// every authored effect's params for a field named `item_id`, whatever the
    /// technique. A new move is covered automatically.
    ///
    /// This checks registration only, not that the PNG exists. Sprites are
    /// generated and gitignored, so a file check would fail on a fresh checkout.
    /// `scripts/checks/check_published_sheets_are_present.py` checks presence.
    #[test]
    fn every_held_item_a_move_creates_has_art() {
        use bevy::prelude::App;

        // What the roster asks for: every `item_id` any authored effect names.
        fn item_ids_in(params: &ambition_entity_catalog::ParamValue) -> Vec<String> {
            let ron::Value::Map(map) = &params.0 else {
                return Vec::new();
            };
            map.iter()
                .filter(|(key, _)| {
                    matches!(key, ron::Value::String(name) if name == "item_id")
                })
                .filter_map(|(_, value)| match value {
                    ron::Value::String(id) => Some(id.clone()),
                    _ => None,
                })
                .collect()
        }

        // Use `MoveSpec::effect_refs`, which is exhaustive by destructure. It covers
        // all sites (window sustains, events, volume `on_hit`, flow `Emit`), and a
        // new site is a compile error there.
        let mut wanted: std::collections::BTreeSet<String> = Default::default();
        for (_, contract) in tables() {
            for mv in &contract.moves {
                for (_site, effect) in mv.effect_refs() {
                    wanted.extend(item_ids_in(&effect.params));
                }
            }
        }

        // Anti-vacuity: a renamed field would make the walk find nothing.
        assert!(
            !wanted.is_empty(),
            "no authored effect names an `item_id`, so this guard is comparing \
             an empty set against the manifest"
        );

        // What the game draws.
        let mut app = App::new();
        app.add_plugins(crate::items::AmbitionItemRosterPlugin);
        let drawn: std::collections::BTreeSet<String> = app
            .world()
            .get_resource::<ambition_platformer2d::platformer::held_item_art::HeldItemArtManifest>()
            .map(|manifest| manifest.entries().map(|e| e.item_id.clone()).collect())
            .unwrap_or_default();
        assert!(
            !drawn.is_empty(),
            "the item roster plugin registered no held-item art at all, so every \
             id below would be reported missing for the wrong reason"
        );

        let missing: Vec<&String> = wanted.difference(&drawn).collect();
        assert!(
            missing.is_empty(),
            "these held items are created by a move and have no art, so they draw \
             the placeholder quad: {missing:?}"
        );
    }

    /// An authored portal rise must land inside the visible stage.
    ///
    /// Alice's up-B once opened its exit 320 px above her, past the smash
    /// ruleset's 240 px ceiling blast margin, so it was outside the playable box.
    ///
    /// The bound is `blast.rise` of the Smash pack's `data/smash_stages.ron`.
    /// This crate cannot depend on the demo, so the test reads the file.
    ///
    /// The rise value itself (150) is tuning and is not pinned.
    #[test]
    fn an_authored_portal_rise_stays_inside_the_stage() {
        use ambition_entity_catalog::smash_portal::{PortalPairParams, PORTAL_PAIR};

        #[derive(serde::Deserialize)]
        struct Stages {
            blast: Blast,
        }
        #[derive(serde::Deserialize)]
        struct Blast {
            rise: f32,
        }
        let stages: Stages = ron::from_str(include_str!("../../ambition_demo_smash/assets/data/smash_stages.ron"))
            .expect("the Smash pack's stages file states its blast margins");
        let ceiling_blast_margin = stages.blast.rise;

        // Scan the timeline's events, not window sustains: `author_portal_pair`
        // attaches the pair as a `MoveEvent` at a time.
        let mut checked = 0usize;
        for (fighter, contract) in tables() {
            for mv in &contract.moves {
                for event in &mv.events {
                    let ambition_entity_catalog::MoveEventKind::Effect(effect) =
                        &event.kind
                    else {
                        continue;
                    };
                    if effect.key != PORTAL_PAIR {
                        continue;
                    }
                    let params: PortalPairParams =
                        effect.params.hydrate().expect("portal pair params hydrate");
                    checked += 1;
                    assert!(
                        params.rise < ceiling_blast_margin,
                        "{fighter}/{}: opens its exit {} px up, and the ruleset's \
                         ceiling blast margin is {ceiling_blast_margin}. The \
                         destination is outside the playable box — a recovery \
                         that KOs whoever takes it, and off the screen besides.",
                        mv.id,
                        params.rise,
                    );
                }
            }
        }

        // Anti-vacuity: no portal pair means the roster dropped the move.
        assert!(
            checked >= 1,
            "no shipped move authors a portal pair, so this guard is checking an \
             empty set"
        );
    }

    /// Every cancel target resolves, and the roster uses the conditional cancel.
    ///
    /// A `Cancelable` window's `into` list shares one namespace: literal move
    /// ids, verbs, and the classes `cancel_class_names()` derives from
    /// `cancel_names_for`. A name in none of these is dead: the window opens, the
    /// press is looked up, and nothing answers.
    ///
    /// The second half requires at least one customer of
    /// `CancelCondition::OnHit` / `OnWhiff` / `OnBlock`, so the capability is
    /// exercised.
    #[test]
    fn every_cancel_target_resolves_and_a_confirm_is_authored() {
        use ambition_entity_catalog::{
            base_verb_of, cancel_class_names, cancel_names_for, CancelCondition, WindowTag,
        };

        let mut dead: Vec<String> = Vec::new();
        let mut confirms = 0usize;
        let mut windows = 0usize;
        for (fighter, contract) in tables() {
            let ids: std::collections::BTreeSet<&str> =
                contract.moves.iter().map(|m| m.id.as_str()).collect();
            // The class names come from `cancel_class_names()`, derived from
            // `cancel_names_for`, so this guard and the catalog's validator ask one
            // question. It includes `smash`, `grab` and `taunt`.
            //
            // Do not seed this with the raw bound verbs (`contract.verbs.keys()`).
            // `trigger_moveset_moves` asks `cancel_names_for(base_verb_of(verb), ..)`,
            // so a `special_forward` press offers `["special"]` and never the
            // directional spelling.
            let mut verbs: std::collections::BTreeSet<&str> = Default::default();
            for verb in contract.verbs.keys() {
                let base = base_verb_of(verb);
                verbs.insert(base);
                for name in cancel_names_for(base, false) {
                    verbs.insert(name);
                }
                for name in cancel_names_for(base, true) {
                    verbs.insert(name);
                }
            }
            for mv in &contract.moves {
                for window in &mv.windows {
                    let WindowTag::Cancelable { into, condition, .. } = &window.tag else {
                        continue;
                    };
                    windows += 1;
                    if !matches!(condition, CancelCondition::Always) {
                        confirms += 1;
                    }
                    for target in into {
                        let known = cancel_class_names().contains(&target.as_str())
                            || verbs.contains(target.as_str())
                            || ids.contains(target.as_str());
                        if !known {
                            dead.push(format!(
                                "{fighter}/{}: cancels into `{target}`, which is not a move id \
                                 in that contract, not one of its verbs, and not a cancel class",
                                mv.id
                            ));
                        }
                    }
                }
            }
        }

        assert!(
            dead.is_empty(),
            "cancel windows naming nothing:\n  {}",
            dead.join("\n  ")
        );
        // Anti-vacuity: a roster with no cancel windows would pass forever.
        assert!(
            windows >= 1,
            "no shipped move authors a Cancelable window, so this guard walked \
             nothing"
        );
        assert!(
            confirms >= 1,
            "no shipped move authors a CONDITIONAL cancel. `OnHit`, `OnWhiff` and \
             `OnBlock` exist, and the genre is built on them — a roster that only \
             ever cancels on `Always` swings its second punch into a raised \
             shield, which hands the defender a free punish and takes the read \
             out of the exchange."
        );
    }

    /// Every named refusal variant resolves to a move that exists.
    ///
    /// `MoveGates::when_refused` holds a move id, and an unknown id falls back to
    /// "no fallback" so a typo cannot crash a match. The failure is then a dead
    /// button, so it needs a guard.
    ///
    /// The variant need not own a verb. The goblin's uncharged dive is reachable
    /// only through this field, so the check is membership in `moves` (what
    /// `move_by_id` searches).
    ///
    /// Checked across the whole crate so a variant on any fighter is covered.
    #[test]
    fn every_named_move_variant_resolves() {
        let mut dangling: Vec<String> = Vec::new();
        let mut named = 0usize;
        for (fighter, contract) in tables() {
            for mv in &contract.moves {
                let Some(target) = mv.gates.when_refused.as_deref() else {
                    continue;
                };
                named += 1;
                if contract.move_by_id(target).is_none() {
                    dangling.push(format!(
                        "{fighter}/{}: when_refused names `{target}`, which no move in \
                         that contract carries",
                        mv.id
                    ));
                }
                if target == mv.id {
                    dangling.push(format!(
                        "{fighter}/{}: names ITSELF as its refusal variant. One hop, and \
                         the hop lands on the move that was just refused, so this is a \
                         dead button written the long way",
                        mv.id
                    ));
                }
            }
        }
        assert!(
            dangling.is_empty(),
            "refusal variants that cannot resolve:\n  {}",
            dangling.join("\n  ")
        );
        // Anti-vacuity: this would also pass if the last authored variant were
        // deleted.
        assert!(
            named >= 1,
            "no move in any shipped roster authors `when_refused`, so this guard \
             is validating an empty set"
        );
    }

    /// Every authored flow in every shipped roster validates.
    ///
    /// `TechniqueFlow::problems()` exists because each failure is silent at
    /// runtime: a transition past the end, no reachable `Finish`, a `Wait` that
    /// never times out, a cycle, a stranded node. Each gives a move that does only
    /// part of its job.
    ///
    /// The per-fighter tests cover only their own flow; this covers the whole
    /// crate.
    #[test]
    fn every_authored_flow_in_the_shipped_rosters_validates() {
        let mut broken: Vec<String> = Vec::new();
        let mut flows = 0usize;
        for (fighter, contract) in tables() {
            for mv in &contract.moves {
                let Some(flow) = mv.flow.as_ref() else {
                    continue;
                };
                flows += 1;
                for problem in flow.problems() {
                    broken.push(format!("{fighter}/{}: {problem}", mv.id));
                }
            }
        }
        assert!(
            broken.is_empty(),
            "authored flows that cannot run:\n  {}",
            broken.join("\n  ")
        );
        // Anti-vacuity: a census that walks no flows passes forever.
        assert!(
            flows >= 2,
            "only {flows} authored flow(s) found across every shipped roster, so \
             this guard is validating an empty set"
        );
    }
}

#[cfg(test)]
mod stance_coupling {
    use super::tables;
    use ambition_entity_catalog::AttackDir;

    /// The one link from the attack kit to movement scoring is inert on this
    /// roster.
    ///
    /// `generate_options` scores movement with
    /// `movement_options(&view, situation, !lifts.is_empty())`, a boolean from the
    /// attack kit via `lifting_candidates`. For every shipped fighter it is the
    /// same whether the kit is resolved standing or running, so a kit change
    /// cannot change movement scoring through it.
    ///
    /// That can change. A fighter whose only lifting move is a smash or a tilt
    /// would make it fire when a run pre-empts that press. This guard catches
    /// that.
    #[test]
    fn no_shipped_fighter_changes_its_lift_availability_with_stance() {
        use ambition_platformer2d::entity_catalog as cat;
        let dirs = [
            AttackDir::Neutral,
            AttackDir::Forward,
            AttackDir::Back,
            AttackDir::Up,
            AttackDir::Down,
        ];

        // The kit in one stance, resolved as the press road resolves it: a run
        // pre-empts the smash gesture and forces the base to attack; a special never
        // takes that road.
        let kit_lifts = |set: &ambition_entity_catalog::MovesetContract,
                         running: bool|
         -> Vec<String> {
            let mut seen: Vec<String> = Vec::new();
            let mut lifts: Vec<String> = Vec::new();
            for (verb_name, basic_or_smash) in [
                (cat::ATTACK_VERB, true),
                (cat::SMASH_VERB, true),
                (cat::SPECIAL_VERB, false),
            ] {
                for d in dirs {
                    let running_now = running && basic_or_smash;
                    let resolve = if running_now { cat::ATTACK_VERB } else { verb_name };
                    let Some(spec) = set.move_for_attack(resolve, d, true, running_now) else {
                        continue;
                    };
                    if seen.contains(&spec.id) {
                        continue;
                    }
                    seen.push(spec.id.clone());
                    if spec.frame_data().recovery_route.offers_a_way_home() {
                        lifts.push(spec.id.clone());
                    }
                }
            }
            lifts.sort();
            lifts
        };

        let mut fires: Vec<String> = Vec::new();
        let mut walked = 0usize;
        let mut with_lifts = 0usize;
        for (owner, set) in tables() {
            walked += 1;
            let standing = kit_lifts(&set, false);
            let running = kit_lifts(&set, true);
            if !standing.is_empty() {
                with_lifts += 1;
            }
            if standing.is_empty() != running.is_empty() {
                fires.push(format!(
                    "{owner}: standing lifts {standing:?}, running lifts {running:?}"
                ));
            }
        }

        assert!(
            fires.is_empty(),
            "a fighter's LIFT AVAILABILITY now depends on its stance, so the attack \
             kit reaches movement scoring through `!lifts.is_empty()` and a kit \
             change can move the body. Re-derive anything that concluded the \
             coupling was inert:\n  {}",
            fires.join("\n  ")
        );

        // Anti-vacuity, both halves: a roster nobody walked, and a roster where
        // nobody lifts. "No lifts either way" is a different finding from "the same
        // lifts either way".
        assert!(
            walked >= 15,
            "only {walked} fighters walked; this guard is reporting on almost nothing"
        );
        assert!(
            with_lifts >= 5,
            "only {with_lifts} of {walked} fighters have ANY lifting move standing, \
             so `!lifts.is_empty()` is false almost everywhere and agreeing across \
             stances says nothing"
        );
    }
}

#[cfg(test)]
mod void_fighter_damage {
    /// The void fighters deal Ambition's damage, health and not percent, in
    /// everything their kit does: every hitbox, every throw and pummel, the
    /// mine and the bomb, and each shot, at 1 to 3 (a tilt's 1 to a smash
    /// attack's 3). The polygons they borrow keep their percent.
    #[test]
    fn every_damage_a_void_fighter_deals_is_ambitions_health() {
        use ambition_characters::move_damage::{damage_slots, damage_values};
        for (void, polygon) in [
            ("void_pointed_polygon", "pointed_polygon"),
            ("void_pugnacious_polygon", "pugnacious_polygon"),
            ("void_projectile_polygon", "projectile_polygon"),
        ] {
            let table = super::shipped(void);
            let mut dealt = Vec::new();
            for spec in &table.moves {
                let values = damage_values(spec);
                assert_eq!(values.len(), damage_slots(spec), "{void}: `{}`", spec.id);
                for value in &values {
                    assert!(
                        value.is_some_and(|value| (1..=3).contains(&value)),
                        "{void}: `{}` deals {value:?} (`None`: a shot at its weapon's damage)",
                        spec.id
                    );
                }
                dealt.push((spec.id.clone(), values));
            }
            let named = |suffix: &str| dealt.iter().any(|(id, values)| id.ends_with(suffix) && !values.is_empty());
            assert!(named("_throw_back") && named("_pummel"), "{void}: its throws are in its table: {dealt:?}");
            let polygon_throw = super::shipped(polygon)
                .moves
                .into_iter()
                .find(|spec| spec.id.ends_with("_throw_back"))
                .expect("the polygon's back throw");
            assert!(
                damage_values(&polygon_throw).iter().all(|value| value.is_some_and(|value| value > 3)),
                "premise: {polygon}'s throw deals Smash percent: {:?}",
                damage_values(&polygon_throw)
            );
        }
        let mine = super::shipped("void_projectile_polygon")
            .moves
            .into_iter()
            .find(|spec| spec.id == "void_projectile_polygon_smash_down")
            .expect("the stomp that leaves the mine");
        assert_eq!(damage_slots(&mine), 2, "premise: the stomp, then its mine");
    }
}

#[cfg(test)]
mod windows_hold_a_tick {
    use super::tables;

    /// EVERY LIVE WINDOW HOLDS A SIMULATION TICK. A window is live while
    /// `start_s <= t < end_s` at the 60 Hz step's `t`, so a short window whose
    /// edges are 4-decimal roundings of tick times can hold none at all:
    /// max-power Oiler's grab (0.1167-0.1333 s) never caught anybody, because
    /// tick 7 (0.11667 s) falls just under its start and tick 8 (0.13333 s)
    /// just past its end. A strike or a catch that is never live is a button
    /// that does nothing, and nothing else reports it.
    #[test]
    fn every_live_window_of_every_shipped_move_holds_a_tick() {
        let dt = 1.0f32 / 60.0;
        let mut dead = Vec::new();
        for (character, set) in tables() {
            for m in &set.moves {
                for w in &m.windows {
                    let live = !w.volumes.is_empty() || w.sustain_effect.is_some();
                    if !live {
                        continue;
                    }
                    let ticks = (0..=((m.duration_s / dt) as i32 + 1))
                        .filter(|k| {
                            let t = *k as f32 * dt;
                            w.start_s <= t && t < w.end_s
                        })
                        .count();
                    if ticks == 0 {
                        dead.push(format!("{character} `{}` {:.4}-{:.4} s", m.id, w.start_s, w.end_s));
                    }
                }
            }
        }
        assert!(dead.is_empty(), "windows no 60 Hz tick falls in:\n  {}", dead.join("\n  "));
    }
}

#[cfg(test)]
mod stage_fighters {
    use super::{on_a_platform_fighter_stage, shipped};

    #[test]
    fn every_fighter_answers_the_repertoire_on_stage() {
        let pack = crate::pack::shipped();
        for (id, _) in ambition_characters::moveset_content_schema::lowered_movesets(pack).unwrap() {
            if ambition_characters::smash_fighter::content_schema::facet(pack, id).is_none() {
                continue;
            }
            let table = on_a_platform_fighter_stage(id);
            for verb in ambition_entity_catalog::smash_repertoire::REPERTOIRE_VERBS {
                // A fighter can omit the neutral special or use one down special in both postures.
                if matches!(*verb, "special" | "special_air_down") && !table.verbs.contains_key(*verb) {
                    continue;
                }
                assert!(table.move_for_verb(verb).is_some(), "{id} has no move for {verb}");
            }
        }
    }

    #[test]
    fn both_oiler_tables_use_the_clocks_of_their_fighter_facets() {
        let close = |a: f32, b: f32| (a - b).abs() < 1e-3;
        for character in ["npc_oiler", "npc_oiler_buff"] {
            let facet = ambition_characters::smash_fighter::content_schema::facet(crate::pack::shipped(), character).unwrap();
            let table = shipped(character);
            for (id, timing) in &facet.move_timing {
                let m = table.move_by_id(id).unwrap_or_else(|| panic!("{character} has no {id}"));
                let frames = m.frame_data();
                let first = frames.active_spans.iter().map(|s| s.0).fold(f32::INFINITY, f32::min);
                let last = frames.active_spans.iter().map(|s| s.1).fold(0.0, f32::max);
                assert!(close(first, timing.hit_s) && close(last, timing.last_s) &&
                    close(frames.total_s, timing.total_s), "{character} {id} has different clocks");
                if let Some(lag) = timing.landing_lag_s {
                    assert!(close(m.landing_lag_s.unwrap_or(-1.0), lag), "{character} {id} has different landing lag");
                }
            }
        }
    }
}
