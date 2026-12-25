//! Does every fighter on the smash grid have a MOVESET?
//!
//! real smash movesets for the characters if they are missing them."*
//!
//! He is asking about a real gap and it is worth being precise about which gap.
//! `SmashSelect::roster` declares one `AbilitySet` for every seat, deliberately,
//! so nobody is stronger for having come from a different demo — but an ABILITY
//! is *may this body attack* and a MOVESET is *what the attack is*. Those come
//! from different places: the ability set from the roster, the action set from
//! the character's own catalog row.
//!
//! And the grid is now Ambition's Hall cast, who were authored to stand in a
//! room and talk. So this measures rather than assumes: it reports what each
//! fighter's catalog row actually resolves to, and fails only on the thing that
//! is unambiguously wrong — a fighter with no melee at all, who arrives on a
//! platform-fighter stage unable to hit anybody.
//!
//! the number is a ratchet, not a target. Authoring twelve movesets is a
//! content job; this exists so the count cannot quietly grow while it is being
//! done, and so the list is derived from the roster rather than remembered.

use ambition_platformer2d::sim::{ControlButton, ControlButtons};
use ambition_demo_smash::select::SmashRoster;
use ambition_platformer2d::character::CharacterCatalog;

/// The select grid is the roster the shipped host can seat, and every seat
/// reaches the stage able to hit. One composition answers each question:
///
/// - every id on the wish list is a character the host carries AND can seat:
///   `SmashRoster::assemble` drops an unseatable id silently, so a typo or a
///   character nobody registered leaves the grid one fighter short and the
///   screen still looks right (the registry, not the catalog: a catalog row is
///   not a registration);
/// - the grid offers only named, seatable fighters, and every fighter the host
///   can build reaches it (a stand-in steps aside for the real lineage). Both
///   directions, because each alone passes a broken filter;
/// - the match arms every seat, including two whose catalog rows are peaceful.
#[test]
fn the_smash_grid_is_the_roster_the_shipped_host_can_seat() {
    use ambition_demo_smash::select::{smash_roster_of, stand_ins_of, SlotOccupant, SmashSelect, SmashSkins};

    let mut app =
        ambition_app::app::build_visible_app_with(ambition_app::app::VisibleRenderMode::NoWindow, true, crate::common::in_the_sandbox_hub);
    // The seatable registry is filled by a `Startup` system.
    app.update();
    let pack = &ambition_demo_smash::smash_pack::PACK.prepared();
    let catalog = app.world().resource::<CharacterCatalog>();
    let registry = app.world().resource::<ambition_platformer2d::characters::prepared::PreparedCharacterRegistry>();

    let wish_list = smash_roster_of(ambition_demo_smash::smash_pack::PACK.prepared());
    assert!(wish_list.len() >= 8, "the wish list has shrunk to {}: Jon sized this grid by hand", wish_list.len());
    let uncatalogued: Vec<&str> = wish_list.iter().map(String::as_str).filter(|id| catalog.get(id).is_none()).collect();
    assert!(uncatalogued.is_empty(), "roster id(s) name no character in the shipped composition: {uncatalogued:?}");
    let unseatable: Vec<&str> = wish_list.iter().map(String::as_str).filter(|id| registry.get(id).is_none()).collect();
    assert!(
        unseatable.is_empty(),
        "the roster names fighter(s) the shipped host cannot seat, and the grid drops them silently: {unseatable:?}"
    );

    let grid = SmashRoster::assemble(pack, registry);
    assert!(grid.len() >= 8, "the assembled grid is {} fighters: too short to be the shipped host's", grid.len());
    for id in grid.ids() {
        assert!(wish_list.iter().any(|named| named == id), "`{id}` is on the grid and the roster never named it");
        assert!(registry.get(id).is_some(), "`{id}` is a portrait a player can pick and a seat the match would refuse");
    }
    let offered: Vec<&str> = grid.ids().collect();
    let dropped: Vec<&str> = wish_list
        .iter()
        .map(String::as_str)
        .filter(|id| registry.get(id).is_some())
        .filter(|id| {
            !stand_ins_of(ambition_demo_smash::smash_pack::PACK.prepared())
                .iter()
                .any(|stand_in| stand_in.copy == *id && registry.get(&stand_in.stands_in_for).is_some())
        })
        .filter(|id| !offered.contains(id))
        .collect();
    assert!(dropped.is_empty(), "buildable fighters missing from the select grid, so nobody can pick them: {dropped:?}");

    // Two seats whose catalog rows are peaceful: armed ones would prove nothing.
    let peaceful: Vec<usize> = grid
        .ids()
        .enumerate()
        .filter(|(_, id)| {
            catalog.get(id).is_some_and(|row| {
                catalog.data().action_set_presets.get(&row.default_action_set).is_some_and(|set| set.melee.is_none())
            })
        })
        .map(|(index, _)| index)
        .collect();
    assert!(peaceful.len() >= 2, "fewer than two peaceful rows on the grid: the seating check would prove nothing");
    let mut select = SmashSelect::default();
    select.set_occupant(pack, 0, SlotOccupant::Controller { device: 0 });
    select.set_pick(0, peaceful[0]);
    select.set_occupant(pack, 1, SlotOccupant::Cpu);
    select.set_pick(1, peaceful[1]);
    let roster = select
        .roster_seeded(
            pack,
            &grid,
            &Default::default(),
            0,
            ambition_platformer2d::input::sources::InputAssignmentPolicy::UnifiedPrimary,
            &Default::default(),
            Some(ambition_demo_smash::smash_seating_melee(pack)),
            ambition_demo_smash::starting_stocks(pack),
        )
        .expect("two decided seats are a match");
    for participant in &roster.participants {
        let kit = participant.action_set.as_ref().unwrap_or_else(|| panic!("seat wearing `{}` got no kit", participant.character));
        assert!(kit.melee.is_some(), "seat wearing `{}` reaches the stage unable to hit anybody", participant.character);
    }

    let forms: std::collections::BTreeSet<_> = wish_list.iter().map(String::as_str).flat_map(|id| {
        let root = catalog.form_of(id).unwrap_or(id);
        std::iter::once(root).chain(catalog.forms_of(root))
    }).filter(|id| registry.get(id).is_some()).collect();
    let skins = SmashSkins::assemble(&grid, catalog, registry);
    let mut checked = 0;
    for id in forms {
        let fighter = registry.get(id).unwrap();
        let wears_fighter_kit = wish_list.iter().any(|entry| entry == id)
            || matches!(catalog.form_of(id), Some("mary_o" | "npc_oiler"));
        let skin_base = skins.0.iter().find(|(_, looks)| looks.iter().any(|look| look == id))
            .map(|(base, _)| base.as_str());
        let gameplay = skin_base.or_else(|| fighter.skin_of.as_ref().map(|base| base.as_str()))
            .map_or(fighter, |base| registry.get(base).unwrap());
        let moves = gameplay.moveset_in(ambition_platformer2d::characters::smash_fighter::FIGHTER_DAMAGE);
        for verb in ["smash_forward", "smash_up", "smash_down"] {
            let Some(mv) = moves.as_ref().and_then(|moves| moves.move_for_verb(verb)) else {
                assert!(!wears_fighter_kit, "{id} has no {verb}");
                eprintln!("{id} has no {verb} in its own kit");
                continue;
            };
            let charge = mv.charge_policy().unwrap_or_else(|| panic!("{id} cannot charge {verb} ({})", mv.id));
            assert!(charge.hold_at_s < mv.strike_start_s(), "{id} holds {verb} after the strike starts");
            assert!(mv.charge_mult > 1.0, "{id} gets no strike payoff from charging {verb}");
            checked += 1;
        }
    }
    eprintln!("smash charge audit: {checked} resolved fighter attacks");
}

// Every fighter on the grid now authors a repertoire; no generic-repertoire
// migration ratchet remains.

#[test]
fn the_authored_portal_recoveries_cross_and_reach_stage_support() {
    use ambition_platformer2d::{actor, engine_core as ae, portal, sim};
    use bevy::ecs::message::Messages;

    let pack = ambition_demo_smash::smash_pack::PACK.prepared();
    for fighter in ["npc_alice", "npc_gnu_ton"] {
        let roster = ambition_demo_smash::smash_roster_with_passive_targets(
            &pack, [fighter, "sandbag_infinite"],
        );
        let mut app = crate::common::smash::live_round(roster);
        sim::enable_manual_stepping(&mut app);
        let body = crate::common::smash::seat(&mut app, 0);
        let world = app.world_mut();
        let mut rooms = world.query::<&ae::RoomGeometry>();
        let platform = rooms.iter(world).next().expect("the match has a stage").0.blocks.iter()
            .max_by(|a, b| (a.aabb.max.x - a.aabb.min.x).total_cmp(&(b.aabb.max.x - b.aabb.min.x)))
            .expect("the stage has a main platform").aabb;
        let mut bodies = world.query::<(&mut actor::MotionModel, actor::BodyClusterQueryData)>();
        let (mut model, mut clusters) = bodies.get_mut(world, body).expect("the fighter can move");
        actor::transit_body(
            &mut model,
            &mut clusters.as_clusters_mut(),
            ae::Vec2::new(platform.min.x - 90.0, platform.min.y + 80.0),
            actor::TransitVelocity::Set(ae::Vec2::new(0.0, 300.0)),
        );
        let mut crossings = world.resource::<Messages<portal::PortalBodyTransited>>().get_cursor_current();
        let mut crossed = false;
        let mut supported = false;
        for tick in 0..90 {
            sim::drive_control_frame(app.world_mut(), sim::ControlFrame {
                axis_y: if tick == 0 { -0.65 } else { 0.0 },
                buttons: ControlButtons::NONE.press_if(ControlButton::SPECIAL, tick == 0).hold_if(ControlButton::SPECIAL, tick == 0),
                ..Default::default()
            });
            app.update();
            let world = app.world();
            crossed |= crossings.read(world.resource::<Messages<portal::PortalBodyTransited>>())
                .any(|event| event.body == body);
            let kinematics = world.get::<ae::BodyKinematics>(body).expect("the fighter is in play");
            let bounds = kinematics.aabb();
            let on_platform = world.get::<ae::BodyGroundState>(body).is_some_and(|ground| ground.on_ground)
                && bounds.max.x >= platform.min.x && bounds.min.x <= platform.max.x
                && (bounds.max.y - platform.min.y).abs() < 3.0;
            let on_ledge = matches!(world.get::<actor::MotionModel>(body),
                Some(actor::MotionModel::AxisSwept(axis)) if axis.state.ledge_grab.is_some());
            if crossed && (on_platform || on_ledge) {
                supported = true;
                break;
            }
        }
        assert!(crossed && supported, "{fighter}: crossing={crossed}, support={supported}");
    }
}

#[test]
fn mary_os_cape_returns_a_spark_only_while_the_cape_is_open() {
    use ambition_platformer2d::{
        actor, combat::{moveset::MovePlayback, projectile_outcomes::{ProjectileOutcome, ProjectileOutcomeKind}},
        damage::BodyHitResolved, engine_core as ae, sim,
    };
    use bevy::ecs::message::Messages;

    let pack = ambition_demo_smash::smash_pack::PACK.prepared();
    for (fire_at, expect_reflection) in [(0, true), (22, false)] {
        let mut roster = ambition_demo_smash::smash_roster(&pack, ["mary_o_tall"; 2]);
        roster.participants[1].controller = actor::ControllerBinding::Human { source: actor::LocalInputSource::Pad(1) };
        let mut app = crate::common::smash::live_round(roster);
        sim::enable_manual_stepping(&mut app);
        let defender = crate::common::smash::seat(&mut app, 0);
        let shooter = crate::common::smash::seat(&mut app, 1);
        let world = app.world_mut();
        let defender_pos = world.get::<ae::BodyKinematics>(defender).unwrap().pos;
        let mut bodies = world.query::<(&mut actor::MotionModel, actor::BodyClusterQueryData)>();
        let (mut model, mut clusters) = bodies.get_mut(world, shooter).unwrap();
        actor::transit_body(
            &mut model, &mut clusters.as_clusters_mut(),
            defender_pos + ae::Vec2::new(116.0, -4.0),
            actor::TransitVelocity::Set(ae::Vec2::ZERO),
        );
        let mut outcomes = world.resource::<Messages<ProjectileOutcome>>().get_cursor_current();
        let mut receipts = world.resource::<Messages<BodyHitResolved>>().get_cursor_current();
        let mut cape = None;
        let mut reflected = false;
        let mut hit = None;
        for tick in 0..90 {
            sim::drive_slot_frame(app.world_mut(), sim::PlayerSlot(1), sim::ControlFrame {
                buttons: ControlButtons::NONE.press_if(ControlButton::SPECIAL, tick == fire_at).hold_if(ControlButton::SPECIAL, tick == fire_at),
                ..Default::default()
            });
            sim::drive_control_frame(app.world_mut(), sim::ControlFrame {
                axis_x: if tick == 0 { 1.0 } else { 0.0 },
                buttons: ControlButtons::NONE.press_if(ControlButton::SPECIAL, tick == 0).hold_if(ControlButton::SPECIAL, tick == 0),
                ..Default::default()
            });
            app.update();
            let world = app.world();
            if let Some(playing) = world.get::<MovePlayback>(defender).filter(|p| p.spec.id == "cape_spin") {
                cape = Some(playing.instance);
            }
            reflected |= outcomes.read(world.resource::<Messages<ProjectileOutcome>>()).any(|outcome| {
                outcome.kind == ProjectileOutcomeKind::Reflected
                    && outcome.previous_credit_body == Some(shooter)
                    && outcome.credit_body == Some(defender)
            });
            for receipt in receipts.read(world.resource::<Messages<BodyHitResolved>>()) {
                if receipt.source == ambition_platformer2d::combat::HitSource::Projectile
                    && receipt.resolution.damage_applied() > 0
                {
                    hit = Some((receipt.body, receipt.attacker, receipt.attacker_move_instance));
                    break;
                }
            }
            if hit.is_some() {
                break;
            }
        }
        assert!(cape.is_some(), "Mary-O must perform Cape Spin");
        assert_eq!(reflected, expect_reflection, "spark released from input on tick {fire_at}");
        if expect_reflection {
            assert_eq!(hit, Some((shooter, Some(defender), cape)));
        } else {
            assert!(hit.is_some_and(|(body, attacker, _)| body == defender && attacker == Some(shooter)));
        }
    }
}

/// a MASK could not promise this, and the gap was invisible because
/// almost nobody exercised it. `MatchParticipantRoster::fighter_abilities`
/// (cite-ok: a field that has since collapsed into `rules`; the history is the
/// point) was one set, intersected:
///
/// ```text
///   character authors nothing  ->  the stage's set verbatim   (twelve of fourteen)
///   character authors a kit    ->  kit ∩ stage                (two of fourteen)
/// ```
///
/// So the stage's `ledge_grab: true` reached twelve fighters unchanged and nobody noticed the
/// rule had teeth. The one fighter on the grid whose sheet has ten ledge rows drawn for it was
/// the one who could not use them.
///
/// ⭐⭐ THE STAGE NO LONGER LEVELS — it declares a FLOOR and a CEILING, and the
/// gap between them is character identity. Jon, W8 playtest: *"Do not make Pogo
/// a universal Smash action. Robot v3 has Pogo because Robot v3 owns that
/// capability."* So the property this test asserts changed shape, from an
/// equality to a pair of containments:
///
/// ```text
///   floor ⊆ effective        nobody is short of what the stage promised
///   effective ⊆ ceiling      nobody smuggles its home game onto the stage
/// ```
///
/// ⛔ AND THE ASSERTION THIS REPLACED WAS AN EQUALITY, which is exactly the
/// world Jon rejected: it could only pass while every fighter played the same
/// kit, so it would have had to be weakened by any character keeping anything of
/// its own. ⭐ the two non-vacuity clauses are what keep the containments
/// honest — some fighter must reach the ceiling and differ from the floor (or
/// the gap is decorative), and some fighter must sit exactly on the floor (or
/// the floor is doing nothing).
///
/// it asks the ENGINE's own function. That a seat actually WEARS this
/// answer is pinned separately, on a live body, by `the_stage_kills.rs`'s
/// `a_seated_fighter_carries_the_verbs_its_character_authored_and_not_the_engines`.

#[test]
fn every_smash_fighter_lands_between_the_stages_floor_and_its_ceiling() {
    let mut app =
        ambition_app::app::build_visible_app_with(ambition_app::app::VisibleRenderMode::NoWindow, true, crate::common::in_the_sandbox_hub);
    // One frame, for the same reason the census above needs it: the seatable
    // registry is filled by a `Startup` system.
    app.update();
    let registry = app
        .world()
        .get_resource::<ambition_platformer2d::characters::prepared::PreparedCharacterRegistry>()
        .expect("the composed host has a prepared-character registry");
    let grid = SmashRoster::assemble(&ambition_demo_smash::smash_pack::PACK.prepared(), registry);

    // The stage's own declaration, from the stage's own roster builder rather
    // than a literal. the CAST does not matter: `smash_roster` states one rule
    // for the match, which is the whole reason the fighters below can be
    // compared against a single kit.
    let rules = ambition_demo_smash::smash_roster(&ambition_demo_smash::smash_pack::PACK.prepared(), grid.ids().take(2))
        .rules
        .abilities
        .expect("the smash stage declares what a fighter on it may do");
    assert!(
        rules.is_coherent(),
        "the stage GRANTS a verb it does not PERMIT, so `apply` drops it and          every fighter below is short of the kit this stage promised: {rules:?}"
    );

    let floor = ambition_demo_smash::smash_fighter_kit(&ambition_demo_smash::smash_pack::PACK.prepared());
    let ceiling = ambition_demo_smash::smash_fighter_ceiling(&ambition_demo_smash::smash_pack::PACK.prepared());
    assert_ne!(
        floor, ceiling,
        "the stage's floor and ceiling are the same set, so this test is about \
         to assert an equality wearing a containment's clothes"
    );

    let mut short_of_the_floor: Vec<String> = Vec::new();
    let mut over_the_ceiling: Vec<String> = Vec::new();
    let mut report: Vec<String> = Vec::new();
    // NON-VACUITY, both directions. Somebody must USE the gap between the two
    // sets, and somebody must sit exactly on the floor — a grid where every
    // fighter reached the ceiling would mean the floor promised nothing, and one
    // where none did would mean the ceiling permitted nothing.
    let mut somebody_reached_past_the_floor = false;
    let mut somebody_sat_on_the_floor = false;
    for id in grid.ids() {
        let authored = registry.get(id).and_then(|prepared| prepared.abilities);
        let effective =
            ambition_platformer2d::versus_match::effective_abilities(authored, Some(rules))
                .expect("a declaring stage always answers");
        if effective == floor {
            somebody_sat_on_the_floor = true;
        } else {
            somebody_reached_past_the_floor = true;
        }
        report.push(format!(
            "  {:<34} authored={:<4} kit={}",
            id,
            authored.map_or("no", |_| "yes"),
            if effective == floor {
                "the stage's floor".to_string()
            } else if effective == ceiling {
                "the stage's ceiling".to_string()
            } else {
                format!("{effective:?}")
            },
        ));
        // `union` is the floor's containment and `intersect` is the ceiling's,
        // asked as set equalities so the failure names the fighter rather than a
        // bitfield diff.
        if effective.union(floor) != effective {
            short_of_the_floor.push(id.to_string());
        }
        if effective.intersect(ceiling) != effective {
            over_the_ceiling.push(id.to_string());
        }
    }

    assert!(
        report.len() >= 8,
        "only {} fighters resolved against this composition — the host is not \
         composing the cast and this test is about to prove nothing",
        report.len()
    );
    assert!(
        somebody_reached_past_the_floor,
        "every fighter on the grid resolved to exactly the floor, so the stage's \
         ceiling permits nothing the floor does not already grant and character \
         identity is not surviving preparation at all:\n{}",
        report.join("\n")
    );
    assert!(
        somebody_sat_on_the_floor,
        "every fighter reached past the floor, so the floor is not the thing \
         being measured and a fighter arriving short of it would not be \
         noticed:\n{}",
        report.join("\n")
    );
    assert!(
        short_of_the_floor.is_empty(),
        "{} of the smash grid arrive SHORT of the verbs the stage guarantees: \
         {short_of_the_floor:?}\n{}",
        short_of_the_floor.len(),
        report.join("\n")
    );
    assert!(
        over_the_ceiling.is_empty(),
        "{} of the smash grid arrive carrying verbs the stage does not permit: \
         {over_the_ceiling:?}\n{}\n\nThat is a home-game kit reaching the body \
         through some other door.",
        over_the_ceiling.len(),
        report.join("\n")
    );
}

/// AND THE PLATFORMER PROTAGONISTS DO NOT TAKE THE FIGHTER'S KIT HOME.
///
/// ability in their games"* (the ledge grab), and then *"Sanic should never have
/// fly, blink, or wall climb in any iteration"*.
///
/// the other half of the test above, and the reason both are needed. A
/// character reaches a body down two different roads and they are not the same
/// road:
///
/// ```text
///   its own game    catalog GRANT LIST -> the session's avatar   (`session/setup`)
///   a smash seat    character DEFINITION under the match's `MatchAbilities`
/// ```
///
/// So "everybody on the grid has the fighter's kit" and "the platformer
/// protagonists have their own at home" are both satisfiable, and each is one
/// edit away from breaking the other. Asserting them in one file is what makes
/// the split legible instead of a coincidence.
///
/// He was carrying flight, blink, wall climb, a ledge grab, swim, glide, dodge and a shield around
/// his own speedway; his control gate resolves Attack and Utility onto spin dash and transform, so
/// nothing on screen ever said so.
///
/// The super form is included too: transformation changes speed, not available verbs.
#[test]
fn the_platformer_protagonists_keep_their_own_kits_at_home() {
    let mut app =
        ambition_app::app::build_visible_app_with(ambition_app::app::VisibleRenderMode::NoWindow, true, crate::common::in_the_sandbox_hub);
    app.update();
    let catalog = app
        .world()
        .get_resource::<CharacterCatalog>()
        .expect("the composed host has an assembled character catalog");

    for id in [
        "mary_o", "sanic", "super_sanic",
        ambition_demo_sanic::AVECICICIC_CHARACTER_ID,
        ambition_demo_sanic::CHARGED_AVECICICIC_CHARACTER_ID,
    ] {
        let kit = catalog.ability_set(id).unwrap_or_else(|| {
            panic!(
                "`{id}` authors no grant list, so its own game hands it the dev \
                 sandbox set — which is `sandbox_all`: flight, blink, wall climb \
                 and a ledge grab included"
            )
        });
        assert!(
            !kit.ledge_grab,
            "`{id}` can grab a ledge in its own game: {kit:?}"
        );
        assert!(
            !kit.fly && !kit.fly_toggle,
            "`{id}` can fly in its own game: {kit:?}"
        );
        assert!(
            !kit.blink
                && !kit.precision_blink
                && !kit.blink_through_soft_walls
                && !kit.blink_through_hard_walls,
            "`{id}` can blink in its own game: {kit:?}"
        );
        assert!(
            !kit.wall_climb,
            "`{id}` can climb walls in its own game: {kit:?}"
        );
        // NON-VACUITY: a kit of nothing would satisfy every line above and
        // would mean the character cannot move.
        assert!(
            kit.move_horizontal && kit.jump,
            "`{id}`'s authored kit cannot run and jump, so this asserted the \
             absence of verbs on a body that has none of them: {kit:?}"
        );
    }
}

/// THE PLATFORM FIGHTER'S BODY REACHES NO GAME THAT DID NOT ASK FOR ONE. ( slice 1b)
///
/// the whole risk of a stage-supplied body is a floor LEAKING. The
/// numbers `smash_fighter_body()` carries are wrong everywhere else and the engine
/// says so in its own defaults: a jump squat is a different game's jump (Mary-O's
/// SMB1 convergence needs the leap on the press tick), an air dodge steals the
/// airborne burst press from every exploration body, and a tumble floor makes a
/// wandering enemy stand up after every hit.
///
/// a supply is opt-in by CONSTRUCTION, and this asserts the construction
/// rather than a sample of its consequences: a match receives a body only
/// where its own roster declares one, so the two facts that matter are that the
/// DEFAULT is no supply, and that the stage next door — the other match in this
/// host — declares none.
#[test]
fn the_smash_stages_body_reaches_no_game_that_did_not_ask_for_one() {
    use ambition_platformer2d::engine_core as ae;

    assert!(
        ambition_platformer2d::actor::MatchParticipantRoster::default()
            .rules
            .body
            .is_none(),
        "a roster now supplies a fighter's body by DEFAULT, so every scripted \
         encounter, boss and fixture in the engine just became a platform fighter"
    );
    assert!(
        ambition_app::app::versus::versus_roster(&ambition_app::app::versus_fighters::PACK.prepared(), 1)
            .rules
            .body
            .is_none(),
        "the versus stage supplies a body it never declared — its cast is two \
         characters authored FOR it, and a duel wants none of a platform \
         fighter's extras"
    );

    // AND THE ENGINE DEFAULT IS STILL THE ENGINE'S. The cheapest way to
    // make the grid census above pass is to move these four numbers, and doing
    // it would change Mary-O, the exploration protagonist and every wandering
    // enemy in the game at once. Each is zero (or the explorer's recoil) for a
    // reason written at `DEFAULT_TUNING`.
    assert_eq!(ae::DEFAULT_TUNING.air_dodge_time, 0.0);
    assert_eq!(ae::DEFAULT_TUNING.tumble_speed, 0.0);
    assert_eq!(ae::DEFAULT_TUNING.jump_squat_time, 0.0);
    assert_eq!(
        ae::DEFAULT_TUNING.slash_recoil,
        ae::SLASH_RECOIL,
        "the engine default lost the exploration protagonist's melee recoil — \
         the smash stage authors 0.0 for ITSELF, and that is the point"
    );
}

/// EVERY FIGHTER'S GROWTH IS IN THE STAGE'S UNITS — not just the stand-ins'.
///
/// the guard for this existed and swept the wrong population.
/// `ambition_demo_smash:moveset`'s
/// `an_authored_growth_is_the_stage_declaration_in_the_stage_units` iterates the stand-in table,
/// which is the ELEVEN-VERB FALLBACK the two robot stand-ins carry.
///
/// What it looks for is a UNIT SLIP, and the slip is expensive: a volume's
/// `knockback_growth` is absolute px/s per point, while the ruleset's is a
/// FRACTION of the move's base. Both are `f32`, both are called "growth", and an
/// authored move outranks the ruleset — so fraction-shaped numbers make a move
/// grow ~40× slower than the stage declared while every test stays green. That
/// is twice now that it surfaced as *"there does not seem to be any knockback"*.
///
/// a BAND, not an equality, and the original guard's own doc says why: *"A move MAY
/// deliberately differ — that is what authoring is for — but it has to differ by a factor a reader
/// can see, not by a unit."* Its `< 0.01` tolerance forbade the very latitude that sentence grants.
/// A fighter being tuned sits within a small multiple of the declaration; a unit slip is 40×.
/// MEASURED 2026-09-14 over the 360 authored STRIKE volumes the roster carries (throws are
/// capture-beat payloads and are NOT in this corpus): the widest is 2.49× and the top three are
/// up-smashes deliberately retuned to cross the stage's vertical blast line, which needs a launch
/// of ~1238 and is unreachable at the declared ratio for any base the roster uses.
#[test]
fn every_fighters_growth_is_a_tuning_choice_and_never_a_unit_slip() {
    /// How far from the declaration an authored growth may sit and still be
    /// read as a deliberate choice. Four is wider than any fighter needs (the
    /// widest today is 2.49) and far tighter than the ~40 a unit slip produces,
    /// so it discriminates the two without policing taste.
    ///
    /// ⛔ THIS NUMBER IS A CLAIM ABOUT THE CORPUS AND IT ROTS. It read "1.05"
    /// while the tree already held 1.375 (`npc_oiler/convergence`), and three
    /// retuned up-smashes then took it to 2.49. Re-measure it when you change a
    /// growth; do not trust the sentence.
    const MAX_TUNING_FACTOR: f32 = 4.0;

    let mut app =
        ambition_app::app::build_visible_app_with(ambition_app::app::VisibleRenderMode::NoWindow, true, crate::common::in_the_sandbox_hub);
    app.update();
    let registry =
        app.world()
            .resource::<ambition_platformer2d::characters::prepared::PreparedCharacterRegistry>();
    let grid = SmashRoster::assemble(&ambition_demo_smash::smash_pack::PACK.prepared(), registry);
    let declared = ambition_demo_smash::smash_combat_rules().knockback_growth;

    let mut volumes_seen = 0usize;
    let mut fighters_seen = 0usize;
    let mut offenders: Vec<String> = Vec::new();

    for id in grid.ids() {
        let Some(prepared) = registry.get(id) else {
            continue;
        };
        let Some(moveset) = prepared.kit.projectable_moveset() else {
            continue;
        };
        let mut this_fighter = 0usize;
        for mv in &moveset.moves {
            for volume in mv.windows.iter().flat_map(|w| w.volumes.iter()) {
                // A volume that launches nothing has no base to grow from, so
                // the ratio is undefined rather than wrong.
                if volume.knockback <= 0.0 {
                    continue;
                }
                // Unauthored growth defers to the ruleset's `base *
                // ruleset_growth`, and a stated zero is FIXED knockback — a
                // deliberate choice, not a unit slip. Every fighter carries
                // seven prefab-derived swings (`attack`, `attack_up`, the
                // aerials) that author no growth at all, and flagging those
                // would have made this guard fire on the whole grid for the one
                // case that needs no fixing. The slip this hunts is an AUTHORED
                // NON-ZERO number in the wrong unit.
                let Some(authored) = volume.knockback_growth.filter(|g| *g > 0.0) else {
                    continue;
                };
                this_fighter += 1;
                let expected = volume.knockback * declared;
                let ratio = authored / expected;
                if ratio < 1.0 / MAX_TUNING_FACTOR || ratio > MAX_TUNING_FACTOR {
                    offenders.push(format!(
                        "{id}/{} launches at {} and grows {}/point, but the stage \
                         declares {declared} of base = {expected}/point ({ratio:.3}× off)",
                        mv.id, volume.knockback, authored,
                    ));
                }
            }
        }
        if this_fighter > 0 {
            fighters_seen += 1;
            volumes_seen += this_fighter;
        }
    }

    // the non-vacuity half, and it is the point of widening the sweep. The
    // guard this replaces passed for years while looking at one table nobody
    // fights with. A sweep that reached no fighter, or one fighter, would pass
    // here for exactly the same reason.
    assert!(
        fighters_seen >= 10,
        "the growth sweep reached only {fighters_seen} fighters with launching \
         volumes — it is measuring a population, and this one is too small to be \
         the grid"
    );
    assert!(
        volumes_seen >= 100,
        "the growth sweep examined {volumes_seen} launching volumes across the \
         whole grid, which is fewer than one fighter's kit"
    );
    assert!(
        offenders.is_empty(),
        "a growth that is off by a FACTOR is the fraction-vs-absolute unit slip, \
         and it silently opts the move out of the percent loop:\n  {}",
        offenders.join("\n  ")
    );
}

/// THE SMASH STAGE READS THE FIGHTER'S CLOCKS, AND HOME DOES NOT. The pointed
/// polygon's facet states the Smash-stage nair at 46 frames with 7 of landing
/// lag and an aerial swing; its moveset (the home game) keeps the 19-frame
/// nair. Every selectable fighter whose facet states clocks lands an aerial
/// with lag on this stage. Poison: `move_timing_over` left out of
/// `moveset_in`, red at the first assertion.
#[test]
fn the_smash_stage_reads_each_fighters_move_clocks_and_home_keeps_its_own() {
    use ambition_platformer2d::characters::smash_fighter::FIGHTER_DAMAGE;
    use ambition_platformer2d::entity_catalog::MoveEventKind;
    let mut app =
        ambition_app::app::build_visible_app_with(ambition_app::app::VisibleRenderMode::NoWindow, true, crate::common::in_the_sandbox_hub);
    app.update();
    let registry = app
        .world()
        .resource::<ambition_platformer2d::characters::prepared::PreparedCharacterRegistry>();
    let polygon = registry.get("pointed_polygon").expect("the pointed polygon is prepared");
    let stage = polygon.moveset_in(FIGHTER_DAMAGE).expect("it has moves");
    let nair_id = stage.verbs.get("attack_air").cloned().expect("its stage names a nair");
    let nair = stage.move_by_id(&nair_id).expect("its nair");
    // The sword template (Marth / Lucina, Jon 2026-10-29): 46 frames, 7 of lag.
    assert!((nair.duration_s - 46.0 / 60.0).abs() < 0.01, "Smash-stage nair lasts {} s, not 46 frames", nair.duration_s);
    assert!((nair.landing_lag_s.expect("lag") - 7.0 / 60.0).abs() < 0.01);
    assert!(
        nair.events.iter().any(|event| matches!(&event.kind, MoveEventKind::Sfx { cue } if cue == "swing.aerial")),
        "a silent nair gets the aerial swing: {:?}",
        nair.events
    );
    let home = polygon.authored_moveset.as_ref().expect("authored").move_by_id(&nair_id).expect("home nair");
    assert!(home.duration_s < 0.4, "home nair keeps its own clock ({} s)", home.duration_s);

    let grid = SmashRoster::assemble(&ambition_demo_smash::smash_pack::PACK.prepared(), registry);
    let mut without_lag = Vec::new();
    for id in grid.ids() {
        let Some(prepared) = registry.get(id) else { continue };
        let Some(moveset) = prepared.moveset_in(FIGHTER_DAMAGE) else { continue };
        let Some(nair_id) = moveset.verbs.get("attack_air") else { continue };
        let Some(spec) = moveset.move_by_id(nair_id) else { continue };
        if spec.landing_lag_s.is_none() {
            without_lag.push(id.to_string());
        }
    }
    // Sanic has no facet, George is Rust-authored, Mary-O, Fia and the four
    // easter eggs play borrowed tables: those keep their own clocks for now.
    let allowed = [ambition_demo_sanic::AVECICICIC_CHARACTER_ID, "smash_george_booul", "mary_o_tall", "npc_fia", "director", "performer", "officer", "medic"];
    without_lag.retain(|id| !allowed.contains(&id.as_str()));
    assert!(without_lag.is_empty(), "nair without landing lag on the Smash stage: {without_lag:?}");
}
