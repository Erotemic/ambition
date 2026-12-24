//! A4: the cast's sources are authorized by PRODUCTION code, not by a test.

use ambition_characters::prepared::PreparedCharacterRegistry;
// Stepping a fixture is `finalize_and_update`, not `update`. Bevy's RUNNERS
// close the plugin-composition barrier; `App::update` does not, and character
// preparation publishes its registry there — so a fixture that only updated
// would register a cast and never publish one. Idempotent, so a helper called
// per step costs a set lookup after the first.
use ambition_platformer2d_shared_tangle::app_finalization::finalize_and_update;

use super::*;
use ambition_platformer2d_assets::materialization::*;
use ambition_platformer2d_assets::materialization::CharacterDefinitionAppExt;
use ambition_characters::actor::definition::CharacterDefinition;
use ambition_sfx::PresentationSourceId;

/// One gameplay session owning the speakers, with `ambition_platformer2d` as the primary.
fn session_app() -> App {
    let mut app = App::new();
    app.insert_resource(ambition_sprite_sheet::test_support::shared_sprites());
    app.add_plugins((CharacterMaterializationPlugin, crate::character_projection::ActorCharacterPlugin));
    app.add_systems(Update, ambition_combat::hand::reconcile_effective_repertoire);
    app.insert_resource(ambition_characters::actor::character_catalog::CharacterCatalog::empty());
    app.init_resource::<ambition_sprite_sheet::character::sheets::AuthoredSheets>();
    app.init_resource::<ambition_platformer2d_shared_tangle::lifecycle::ActiveSessionScope>();
    begin_session(&mut app, 1);
    app
}

/// Step the fixture until derived state has settled.
///
/// Two updates, not one. The shipped composition orders the projection, the
/// persona derive, the equipment overlay and the marker reconcile inside one tick
/// of `PlayerInputSet`; this fixture installs the plugins WITHOUT
/// `configure_platformer2d_simulation_phases`, so those sets carry no ordering and the reconcile
/// can run before the projection's commands have applied. Settling is the honest
/// fixture-shaped answer — asserting after one update would be asserting on
/// Bevy's arbitrary intra-set order.
fn settle(app: &mut App) {
    finalize_and_update(app);
    finalize_and_update(app);
}

/// Start a fresh gameplay session: a new scope, and a new audio authority whose
/// authorized-source map starts over with only the session owner in it.
fn begin_session(app: &mut App, owner: u64) {
    app.world_mut()
        .resource_mut::<ambition_platformer2d_shared_tangle::lifecycle::ActiveSessionScope>()
        .begin();
    let mut selection = ambition_audio::selection::ActiveAudioSelection::default();
    selection.select_gameplay(owner, "ambition", None, None, Default::default());
    app.insert_resource(selection);
}

fn is_authorized(app: &App, provider: &str) -> bool {
    app.world()
        .resource::<ambition_audio::selection::ActiveAudioSelection>()
        .is_sfx_source_authorized(&PresentationSourceId::new(provider))
}

/// Stage a character the way a session does: submit demand and let the engine
/// materializer settle it. In an app with no asset pipeline that settles as
/// `NoAssetPipeline` — a named terminal state — which still puts the character in
/// the staged cast, because a fighter whose sheet did not resolve is still in the
/// fight and still needs its cues authorized.
fn stage(app: &mut App, character_id: &str) {
    app.world_mut()
        .resource_mut::<ambition_characters::load_demand::CharacterLoadDemand>()
        .request(character_id);
}

#[test]
fn character_techniques_change_without_removing_other_body_techniques() {
    use ambition_characters::action_scheme::ActorTechniques;
    use ambition_entity_catalog::action_scheme::{ActionGate, ActionId, ActionSpec, ControlSlot};
    let technique = |id: &str, slot| ActionSpec {
        id: ActionId::new(id), slot, display_name: None, visual: None,
        gate: ActionGate::Technique(id.into()),
    };
    let mut app = session_app();
    app.register_character(CharacterDefinition::new("charged", "Charged", "demo")
        .with_techniques(vec![technique("pulse", ControlSlot::Projectile)]));
    app.register_character(CharacterDefinition::new("plain", "Plain", "demo"));
    stage(&mut app, "charged");
    stage(&mut app, "plain");
    let body = app.world_mut().spawn((
        ambition_characters::actor::CharacterForm::new("charged"),
        ambition_combat::CombatTuning::default(),
        ActorTechniques::new(vec![technique("body_special", ControlSlot::Special)]),
    )).id();
    settle(&mut app);
    let ids = |app: &App| app.world().get::<ActorTechniques>(body).unwrap().all()
        .iter().map(|action| action.id.as_str().to_owned()).collect::<Vec<_>>();
    assert_eq!(ids(&app), vec!["pulse", "body_special"]);
    app.world_mut().entity_mut(body).insert(ambition_characters::actor::CharacterForm::new("plain"));
    settle(&mut app);
    assert_eq!(ids(&app), vec!["body_special"]);
    app.world_mut().entity_mut(body).insert(ambition_characters::actor::CharacterForm::new("charged"));
    settle(&mut app);
    assert_eq!(ids(&app), vec!["pulse", "body_special"]);
}

/// The gap this closes. A secondary provider's cue was DENIED in production.
///
/// `write_from` tags a request with the emitting character's provider, and
/// `authorize_sfx_source` is what makes that tag resolvable.
#[test]
fn seating_a_cast_authorizes_every_participants_presentation_source() {
    let mut app = session_app();
    app.register_character(CharacterDefinition::new("mary_o", "Mary-O", "mary_o_demo"));
    app.register_character(CharacterDefinition::new("sanic", "Sanic", "sanic_demo"));

    // Before staging: the session owner is authorized and nobody else is.
    let selection = app
        .world()
        .resource::<ambition_audio::selection::ActiveAudioSelection>();
    assert!(
        selection
            .sfx_for_source(&PresentationSourceId::new("sanic_demo"))
            .is_none(),
        "a provider that is not in the cast must not be authorized just because it \
         registered characters — authorization is a property of THIS session's cast"
    );

    stage(&mut app, "mary_o");
    stage(&mut app, "sanic");
    finalize_and_update(&mut app);

    let selection = app
        .world()
        .resource::<ambition_audio::selection::ActiveAudioSelection>();
    for provider in ["mary_o_demo", "sanic_demo"] {
        assert!(
            selection.is_sfx_source_authorized(&PresentationSourceId::new(provider)),
            "`{provider}` is in the staged cast, so its presentation source must be \
             authorized; otherwise every cue it tags correctly is silently denied"
        );
    }
}

/// The provider comes from whichever declaration exists — including a character
/// that lives ONLY on the registration seam.
///
/// The catalog owners map is built by catalog-fragment assembly, so a
/// registered-only character has no entry there. If authorization consulted only
/// that map, the newest and most deliberately-declared characters would be exactly
/// the ones whose cues got dropped.
#[test]
fn a_registered_only_character_still_names_its_provider() {
    let mut app = session_app();
    app.register_character(CharacterDefinition::new("sanic", "Sanic", "sanic_demo"));
    stage(&mut app, "sanic");
    finalize_and_update(&mut app);

    assert!(app
        .world()
        .resource::<ambition_audio::selection::ActiveAudioSelection>()
        .is_sfx_source_authorized(&PresentationSourceId::new("sanic_demo")),);
}

/// A later session does not authorize the previous session's cast.
///
/// The load ledger is append-only across rooms AND across sessions, so reading the
/// cast off it meant every character the process had ever loaded was authorized in
/// every subsequent fight. `select_gameplay` builds a fresh authorized-source map;
/// this is what makes that reset mean something.
#[test]
fn a_new_session_does_not_inherit_the_previous_casts_providers() {
    let mut app = session_app();
    app.register_character(CharacterDefinition::new("mary_o", "Mary-O", "mary_o_demo"));
    app.register_character(CharacterDefinition::new("sanic", "Sanic", "sanic_demo"));

    stage(&mut app, "mary_o");
    finalize_and_update(&mut app);
    assert!(is_authorized(&app, "mary_o_demo"), "session one's cast");

    // A different fight, with a different fighter.
    begin_session(&mut app, 2);
    stage(&mut app, "sanic");
    finalize_and_update(&mut app);

    assert!(is_authorized(&app, "sanic_demo"), "session two's cast");
    assert!(
        !is_authorized(&app, "mary_o_demo"),
        "Mary-O is not in this fight. Authorizing her provider anyway is how a \
         fifty-character roster ends up authorizing fifty providers after an \
         evening of play — and it makes the two-characters-authorize-two-providers \
         invariant untestable in a long-running process"
    );
    let states = app
        .world()
        .resource::<ambition_platformer2d_assets::materialization::CharacterLoadStates>();
    assert!(
        states.staged_tokens().any(|token| token == "mary_o"),
        "the load HISTORY still remembers her — it is a diagnostic ledger, and \
         forgetting what failed to load two rooms ago is a different bug"
    );
}

/// A fighter the select screen stages between two sessions is in the next fight.
///
/// Smash stages its roster on the select screen, where no session is live, and
/// the match's session begins after. The second match after a quit-to-title or
/// a finished match lost every fighter's cues when the cast kept the ended
/// session's scope and the new session dropped what the frontend had staged.
#[test]
fn a_cast_staged_between_sessions_belongs_to_the_next_session() {
    let mut app = session_app();
    app.register_character(CharacterDefinition::new("mary_o", "Mary-O", "mary_o_demo"));
    app.register_character(CharacterDefinition::new("sanic", "Sanic", "sanic_demo"));
    stage(&mut app, "mary_o");
    finalize_and_update(&mut app);
    assert!(is_authorized(&app, "mary_o_demo"), "session one's cast");

    // Back to the select screen: no session is live while the roster is staged.
    app.world_mut()
        .resource_mut::<ambition_platformer2d_shared_tangle::lifecycle::ActiveSessionScope>()
        .clear();
    finalize_and_update(&mut app);
    stage(&mut app, "sanic");
    finalize_and_update(&mut app);

    begin_session(&mut app, 2);
    finalize_and_update(&mut app);
    assert!(
        is_authorized(&app, "sanic_demo"),
        "the fighter staged on the select screen is silent in the match it was staged for"
    );
    assert!(!is_authorized(&app, "mary_o_demo"), "session one's fighter is not in this fight");
}

/// A character nobody claims is skipped, not guessed at.
///
/// The load ledger already reports unknown characters with a reason; inventing a
/// provider here would authorize a source no emitter will ever tag, and a second
/// complaint about one fact is how a log stops being read.
#[test]
fn an_unclaimed_character_authorizes_nothing() {
    let mut app = session_app();
    stage(&mut app, "someone_elses_fighter");
    finalize_and_update(&mut app);

    let selection = app
        .world()
        .resource::<ambition_audio::selection::ActiveAudioSelection>();
    assert!(selection
        .sfx_for_source(&PresentationSourceId::new("someone_elses_fighter"))
        .is_none());
}

/// A13. A body's cues are attributed to ITS character's provider.
///
/// `write_from` had exactly one caller — the moveset timeline — so jump, dash,
/// damage and death all took their source from the single global
/// `SfxEmissionContext` and were attributed to whoever owned the session. In a
/// crossover fight that means Sanic's jump plays out of Ambition's bank.
///
/// This asserts the DERIVATION only: the same body, two different characters, two
/// different sources — and no component at all for a body wearing nothing, which
/// is materially different from an empty source.
///
/// What each emitter is credited with is asserted where that emitter runs:
/// `fight_tests:a_dying_body_dies_in_its_own_voice` for the death branch,
/// `two_provider_characters_trade_damage_through_the_real_damage_path` for the move timeline,
/// and [`a_projectile_keeps_its_firers_source_after_the_firer_is_gone`] for a bolt. A cue with
/// no such test is a cue nobody has checked.
#[test]
fn a_body_emits_under_its_own_characters_provider() {
    let mut app = session_app();
    app.register_character(CharacterDefinition::new("sanic", "Sanic", "sanic_demo"));
    app.register_character(CharacterDefinition::new("mary_o", "Mary-O", "mary_o_demo"));

    let sanic_body = app
        .world_mut()
        .spawn(ambition_characters::actor::CharacterForm::new("sanic"))
        .id();
    let mary_body = app
        .world_mut()
        .spawn(ambition_characters::actor::CharacterForm::new("mary_o"))
        .id();
    let bare_body = app.world_mut().spawn_empty().id();
    finalize_and_update(&mut app);
    // Guard against the whole test being vacuous: if the derivation never ran, all
    // three lookups would be `None` and the two positive assertions below would be
    // the only thing failing — which reads as a wiring bug, not as "nothing ran".
    assert!(
        app.world()
            .get::<ambition_sfx::BodyPresentationSource>(sanic_body)
            .is_some(),
        "the derivation system did not run at all"
    );

    let source_of = |app: &App, entity| {
        app.world()
            .get::<ambition_sfx::BodyPresentationSource>(entity)
            .map(|source| source.id().as_str().to_string())
    };
    assert_eq!(source_of(&app, sanic_body).as_deref(), Some("sanic_demo"));
    assert_eq!(source_of(&app, mary_body).as_deref(), Some("mary_o_demo"));
    assert_eq!(
        source_of(&app, bare_body),
        None,
        "a body wearing no character gets NO component: absent means `ask the \
         session`, which is the honest answer for a hazard, and is a different \
         fact from `belongs to nobody`"
    );
}

/// Putting on a different identity re-attributes the body's cues.
///
/// The whole point of deriving this every tick rather than at spawn: possession,
/// transformation, and an assist swap all change who a body sounds like.
#[test]
fn changing_worn_identity_changes_the_bodys_source() {
    let mut app = session_app();
    app.register_character(CharacterDefinition::new("sanic", "Sanic", "sanic_demo"));
    app.register_character(CharacterDefinition::new("mary_o", "Mary-O", "mary_o_demo"));
    let body = app
        .world_mut()
        .spawn(ambition_characters::actor::CharacterForm::new("sanic"))
        .id();
    finalize_and_update(&mut app);

    app.world_mut()
        .entity_mut(body)
        .insert(ambition_characters::actor::CharacterForm::new("mary_o"));
    finalize_and_update(&mut app);

    assert_eq!(
        app.world()
            .get::<ambition_sfx::BodyPresentationSource>(body)
            .map(|source| source.id().as_str().to_string())
            .as_deref(),
        Some("mary_o_demo"),
    );
}

/// G1: a projectile lands in the voice of whoever fired it — including after
/// that body is gone.
///
/// The impact and the detonation are emitted by the BOLT, so an attribution that
/// chased the owner back through `ProjectileOwner` at impact time attributed every
/// orphaned shot to the session. Stamping at spawn is what makes the bolt's own
/// provenance outlive its firer, and the second half of this test is the whole
/// reason for the stamp rather than the lookup.
#[test]
fn a_projectile_keeps_its_firers_source_after_the_firer_is_gone() {
    let mut app = session_app();
    app.register_character(CharacterDefinition::new("sanic", "Sanic", "sanic_demo"));
    let firer = app
        .world_mut()
        .spawn(ambition_characters::actor::CharacterForm::new("sanic"))
        .id();
    finalize_and_update(&mut app);

    let bolt = app
        .world_mut()
        .spawn(ambition_projectiles::ProjectileOwner(firer))
        .id();
    finalize_and_update(&mut app);

    let source_of = |app: &App, entity| {
        app.world()
            .get::<ambition_sfx::BodyPresentationSource>(entity)
            .map(|source| source.id().as_str().to_string())
    };
    assert_eq!(
        source_of(&app, bolt).as_deref(),
        Some("sanic_demo"),
        "the bolt must inherit its firer's source at spawn"
    );

    app.world_mut().entity_mut(firer).despawn();
    finalize_and_update(&mut app);
    finalize_and_update(&mut app);

    assert_eq!(
        source_of(&app, bolt).as_deref(),
        Some("sanic_demo"),
        "and must KEEP it once the firer is gone — a shot in flight when its \
         character dies still impacts in that character's voice. This is also the \
         assertion that the per-tick derivation does not retract a source it did \
         not grant: it owns bodies, not everything that carries the component"
    );
}

/// G5: within one session the cast ACCUMULATES, and that is the contract.
///
/// Pinned rather than left to be inferred, because "this session's cast" reads like
/// a live roster and is not one. `ActiveAudioSelection` has no revoke — a source is
/// added by `authorize_sfx_source` and the map is only cleared by starting a new
/// session — so a cast that shrank could not un-authorize anybody, and a resource
/// that shrank would imply a revocation nothing performs.
///
/// The counterpart is [`a_new_session_does_not_inherit_the_previous_casts_providers`]:
/// the session is where this resets, and that is the boundary the fifty-character
/// roster problem actually lives on.
#[test]
fn a_second_room_in_one_session_adds_to_the_cast_rather_than_replacing_it() {
    let mut app = session_app();
    app.register_character(CharacterDefinition::new("mary_o", "Mary-O", "mary_o_demo"));
    app.register_character(CharacterDefinition::new("sanic", "Sanic", "sanic_demo"));

    stage(&mut app, "mary_o");
    finalize_and_update(&mut app);
    // A later room in the SAME session, staging somebody else.
    stage(&mut app, "sanic");
    finalize_and_update(&mut app);

    let states = app
        .world()
        .resource::<ambition_platformer2d_assets::materialization::CharacterLoadStates>();
    assert_eq!(
        states.cast().ids().collect::<Vec<_>>(),
        ["mary_o", "sanic"],
        "one session's capability set is the union of what it staged"
    );
    assert!(is_authorized(&app, "mary_o_demo") && is_authorized(&app, "sanic_demo"));
}

/// A body whose character is NOT registered keeps whatever built it.
///
/// The projection fills in from the registry; it does not clear. A catalog-built
/// actor in a composition with an empty registry must be untouched, which is the
/// ordinary state of every actor in the game today.
#[test]
fn an_unregistered_character_leaves_the_body_as_its_spawn_built_it() {
    let mut app = session_app();
    let actor = app
        .world_mut()
        .spawn(ambition_characters::actor::CharacterForm::new(
            "somebody_elses_fighter",
        ))
        .id();
    finalize_and_update(&mut app);

    assert!(app
        .world()
        .get::<ambition_combat::moveset::ActorMoveset>(actor)
        .is_none());
}

/// Recharacterization retracts moveset and melee-routing state that the new
/// character does not author.
#[test]
fn wearing_a_quieter_character_retracts_the_previous_ones_moves() {
    use ambition_entity_catalog::{ClipBinding, MoveGates, MoveSpec, MovesetContract};

    let mut app = session_app();
    let swat = MoveSpec {
        display_name: None,
        landing_lag_s: None,
        autocancel_after_s: None,
        sprite_spin_hz: None,
        equips: None,
        shot_damage: None, beats: None,
        id: "swat".to_string(),
        clip: ClipBinding {
            clip: "swat".to_string(),
            fallbacks: vec![],
        },
        duration_s: 0.2,
        events: vec![],
        windows: vec![],
        gates: MoveGates::default(),
        start_impulse: None,
        charge_mult: 1.0,
        move_charge: None,
        charge_gesture: ambition_entity_catalog::ChargeGesture::default(),
        repeat: None,
        flow: None,
        source_motion: None,
    };
    app.register_character(
        CharacterDefinition::new("armed", "Armed", "demo").with_moveset(MovesetContract {
            verbs: std::collections::BTreeMap::from([(
                ambition_combat::moveset::ATTACK_VERB.to_string(),
                "swat".to_string(),
            )]),
            moves: vec![swat],
        }),
    );
    app.register_character(CharacterDefinition::new("unarmed", "Unarmed", "demo"));

    let body = app
        .world_mut()
        .spawn(ambition_characters::actor::CharacterForm::new("armed"))
        .id();
    settle(&mut app);
    assert!(
        app.world()
            .get::<ambition_combat::moveset::ActorMoveset>(body)
            .is_some(),
        "the armed form projects its moveset"
    );

    assert!(
        ambition_combat::moveset::routes_melee(
            app.world()
                .get::<ambition_combat::moveset::ActorMoveset>(body)
                .unwrap()
        ),
        "a moveset authoring `attack` routes melee through the move timeline"
    );

    app.world_mut()
        .entity_mut(body)
        .insert(ambition_characters::actor::CharacterForm::new("unarmed"));
    settle(&mut app);

    // NOT `is_none()`, which is what this asserted when it was written.
    //
    // `ActorMoveset` must SURVIVE the identity change, because `apply_worn_character_gameplay`
    // takes it as a required query column: a body that loses the component stops matching the
    // PERSONA DERIVE ENTIRELY and never gets a name, an action set or an identity kit again.
    // This fixture could not see it, because it installs `CharacterRuntimePlugin` alone and the
    // persona derive is not in it — the exact shape of the trap.
    //
    // Replacing the VALUE on a swap belongs to the persona derive, which is the
    // single writer for a worn body; that half is pinned in
    // `wearing_a_quieter_character_replaces_the_previous_moveset` beside it, and
    // routing is read from the value itself (`routes_melee` / `routes_ranged`).
    assert!(
        app.world()
            .get::<ambition_combat::moveset::ActorMoveset>(body)
            .is_some(),
        "the component the persona derive requires must not be removed by a \
         projection; the persona derive is the writer that replaces its VALUE"
    );
    assert_eq!(
        app.world()
            .get::<super::ProjectedCharacterKit>(body)
            .map(|kit| kit.id.as_str()),
        Some("unarmed"),
        "the projection must record the CURRENT identity, or the next swap \
         retracts against the wrong definition"
    );
}

/// Routing is read from the moveset VALUE, so a swap moves it both ways in one
/// step — the case a one-directional "insert if present" marker missed.
#[test]
fn routing_follows_the_moveset_value() {
    use ambition_combat::moveset::{routes_melee, routes_ranged, ActorMoveset};
    use ambition_entity_catalog::{ClipBinding, MoveGates, MoveSpec, MovesetContract};

    fn contract(verb: &str) -> ActorMoveset {
        ActorMoveset(MovesetContract {
            verbs: std::collections::BTreeMap::from([(verb.to_string(), "m".to_string())]),
            moves: vec![MoveSpec {
                display_name: None,
                landing_lag_s: None,
                autocancel_after_s: None,
                sprite_spin_hz: None,
                equips: None,
                shot_damage: None, beats: None,
                id: "m".to_string(),
                clip: ClipBinding {
                    clip: "m".to_string(),
                    fallbacks: vec![],
                },
                duration_s: 0.2,
                events: vec![],
                windows: vec![],
                gates: MoveGates::default(),
                start_impulse: None,
                charge_mult: 1.0,
                move_charge: None,
                charge_gesture: ambition_entity_catalog::ChargeGesture::default(),
                repeat: None,
                flow: None,
                source_motion: None,
            }],
        })
    }

    let melee = contract(ambition_combat::moveset::ATTACK_VERB);
    assert!(routes_melee(&melee));
    assert!(!routes_ranged(&melee));
    let ranged = contract(ambition_combat::moveset::RANGED_VERB);
    assert!(
        !routes_melee(&ranged),
        "melee routing outlived a moveset with no `attack` verb"
    );
    assert!(
        routes_ranged(&ranged),
        "a moveset authoring `ranged` was not routed through the move timeline, so \
         the shot falls back to the flat emitter and never samples live aim"
    );
}

/// `CharacterCatalogGeneration` existed for a day with no production reader — X4
/// was marked done on the strength of a counter nothing compared against. The
/// projection early-exits when the worn id is unchanged, so replacing the cast
/// underneath a body left it wearing the PREVIOUS cast's moves while every check
/// stayed green, because the id it wore was still the id it wore.
///
/// Same id, new cast, different moves: the exact case the id-only comparison
/// could not see. This test fails on the version of `project_prepared_character_definitions`
/// that compared ids alone — verified by reverting the comparison before trusting
/// the green.
#[test]
fn replacing_the_cast_reprojects_a_body_wearing_the_same_character() {
    use ambition_entity_catalog::{ClipBinding, MoveGates, MoveSpec, MovesetContract};

    fn one_move(id: &str) -> MovesetContract {
        MovesetContract {
            verbs: std::collections::BTreeMap::from([(
                ambition_combat::moveset::ATTACK_VERB.to_string(),
                id.to_string(),
            )]),
            moves: vec![MoveSpec {
                display_name: None,
                landing_lag_s: None,
                autocancel_after_s: None,
                sprite_spin_hz: None,
                equips: None,
                shot_damage: None, beats: None,
                id: id.to_string(),
                clip: ClipBinding {
                    clip: id.to_string(),
                    fallbacks: vec![],
                },
                duration_s: 0.2,
                events: vec![],
                windows: vec![],
                gates: MoveGates::default(),
                start_impulse: None,
                charge_mult: 1.0,
                move_charge: None,
                charge_gesture: ambition_entity_catalog::ChargeGesture::default(),
                repeat: None,
                flow: None,
                source_motion: None,
            }],
        }
    }

    fn projected_move(app: &App, body: Entity) -> Option<String> {
        app.world()
            .get::<ambition_combat::moveset::ActorMoveset>(body)
            .and_then(|moveset| moveset.0.moves.first())
            .map(|spec| spec.id.clone())
    }

    let mut app = session_app();
    app.register_character(
        CharacterDefinition::new("hero", "Hero", "demo").with_moveset(one_move("old_swing")),
    );
    let body = app
        .world_mut()
        .spawn(ambition_characters::actor::CharacterForm::new("hero"))
        .id();
    settle(&mut app);
    assert_eq!(
        projected_move(&app, body).as_deref(),
        Some("old_swing"),
        "the first cast must reach the body at all, or the replacement below \
         would pass vacuously"
    );

    // THE CAST IS REPLACED. Same id, same display name, different moves — a hot
    // reload, or a second composition's registry landing on a running session.
    let replacement = ambition_characters::prepared::prepare_and_finalize_for_test(
        CharacterDefinition::new("hero", "Hero", "demo").with_moveset(one_move("new_swing")),
        &ambition_characters::prepared::CharacterBindings::default(),
    )
    .prepared;
    app.world_mut()
        .resource_mut::<PreparedCharacterRegistry>()
        .insert_prepared(replacement);
    settle(&mut app);

    assert_eq!(
        projected_move(&app, body).as_deref(),
        Some("new_swing"),
        "the body kept the retired cast's moves. Its worn id never changed, so an \
         id-only comparison reports 'already projected' — which is why the cast \
         generation has to be part of what the body remembers, not merely a \
         counter something could compare if it thought to"
    );
}

/// A character that becomes UNAUTHORED in a new cast loses what it granted.
///
/// For a same-id replacement whose new definition authors nothing, the lookup returns the new,
/// empty definition — so nothing is retracted and the body keeps the retired hurtbox document
/// forever, with the projection reporting success.
///
/// Historical ownership is not a property of the new authority.
#[test]
fn a_character_that_stops_authoring_hurtboxes_has_them_retracted() {
    use ambition_entity_catalog::HurtboxDoc;

    fn doc() -> HurtboxDoc {
        HurtboxDoc {
            default: None,
            poses: std::collections::BTreeMap::new(),
            moves: std::collections::BTreeMap::new(),
        }
    }

    let mut app = session_app();
    app.register_character(
        CharacterDefinition::new("armored", "Armored", "demo").with_hurtboxes(doc()),
    );
    let body = app
        .world_mut()
        .spawn(ambition_characters::actor::CharacterForm::new("armored"))
        .id();
    settle(&mut app);
    assert!(
        app.world()
            .get::<ambition_combat::hurtbox_resolution::AuthoredHurtboxes>(body)
            .is_some(),
        "the first cast must grant the hurtbox doc at all"
    );

    // Same id, new cast, authoring NOTHING.
    let stripped = ambition_characters::prepared::prepare_and_finalize_for_test(
        CharacterDefinition::new("armored", "Armored", "demo"),
        &ambition_characters::prepared::CharacterBindings::default(),
    )
    .prepared;
    app.world_mut()
        .resource_mut::<PreparedCharacterRegistry>()
        .insert_prepared(stripped);
    settle(&mut app);

    assert!(
        app.world()
            .get::<ambition_combat::hurtbox_resolution::AuthoredHurtboxes>(body)
            .is_none(),
        "the body kept the retired cast's authored hurtboxes: retraction asked the \
         NEW registry what the OLD definition granted, and the new one grants \
         nothing, so it removed nothing"
    );
}

/// A one-joint rig with one clip, enough to be granted and retracted.
fn one_joint_rig() -> ambition_characters::actor::BodyRigDefinition {
    use ambition_characters::actor::body_rig::{JointPose, RigClip, RigJoint};
    ambition_characters::actor::BodyRigDefinition {
        joints: vec![RigJoint {
            name: "torso".to_string(),
            parent: None,
        }],
        attachments: Vec::new(),
        hurt_parts: Vec::new(),
        clips: std::collections::BTreeMap::from([(
            "idle".to_string(),
            RigClip {
                looping: true,
                frame_duration_s: 0.1,
                frames: vec![vec![JointPose {
                    translation: (0.0, -10.0),
                    rotation: 0.0,
                    scale: (1.0, 1.0),
                }]],
            },
        )]),
    }
}

/// The rig is granted with the body and retracted with the character that
/// granted it: a body that changes to a character with no rig keeps no hands,
/// head or hurt parts from the one it wore before.
#[test]
fn a_character_that_stops_authoring_a_body_rig_has_it_retracted() {
    let mut app = session_app();
    app.register_character(
        CharacterDefinition::new("jointed", "Jointed", "demo").with_body_rig(one_joint_rig()),
    );
    let body = app
        .world_mut()
        .spawn(ambition_characters::actor::CharacterForm::new("jointed"))
        .id();
    settle(&mut app);
    let rig = app
        .world()
        .get::<ambition_combat::body_rig::BodyRig>(body)
        .expect("the cast must grant the rig at all");
    assert_eq!(rig.0.joint_names(), ["torso"]);
    assert!(app.world().get::<ambition_combat::body_rig::BodyRigPose>(body).is_some());

    let stripped = ambition_characters::prepared::prepare_and_finalize_for_test(
        CharacterDefinition::new("jointed", "Jointed", "demo"),
        &ambition_characters::prepared::CharacterBindings::default(),
    )
    .prepared;
    app.world_mut()
        .resource_mut::<PreparedCharacterRegistry>()
        .insert_prepared(stripped);
    settle(&mut app);

    assert!(
        app.world().get::<ambition_combat::body_rig::BodyRig>(body).is_none()
            && app.world().get::<ambition_combat::body_rig::BodyRigPose>(body).is_none(),
        "the body kept the retired character's rig after the new cast stopped granting one"
    );
}

/// A rig that does not validate is reported on the prepared definition and not
/// granted: the body is built without articulated geometry rather than with a
/// rig nothing can solve.
#[test]
fn a_malformed_body_rig_is_reported_and_not_granted() {
    let mut broken = one_joint_rig();
    broken.joints[0].parent = Some("pelvis".to_string());
    let prepared = ambition_characters::prepared::prepare_and_finalize_for_test(
        CharacterDefinition::new("broken", "Broken", "demo").with_body_rig(broken),
        &ambition_characters::prepared::CharacterBindings::default(),
    )
    .prepared;
    assert!(prepared.body_rig.is_none());
    let unresolved: Vec<&str> = prepared.unresolved_references().collect();
    assert!(
        unresolved
            .iter()
            .any(|line| line.contains("body rig") && line.contains("pelvis")),
        "the refusal must name the rig and the bad reference: {unresolved:?}"
    );
}

/// `CharacterDefinition.body` has existed since §4.11 with no consumer anywhere
/// in the repository: a provider could author `SpriteAuthored { world_per_pixel }`
/// and receive a body of some other size entirely. `SpritePosedBody` — which
/// carries exactly that number and drives the collision box, sprite quad and
/// offset off the art every tick — was inserted from ONE place: a bespoke
/// app-side system in the Mary-O snake matching on a display name. Body geometry
/// was still declared through a second seam, which is the problem
/// `register_character` exists to delete.
#[test]
fn a_character_authoring_a_sprite_body_gets_a_posed_body() {

    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
    let mut app = session_app();
    let mut shaped = CharacterDefinition::new("serpent", "Serpent", "demo").with_sheet("robot");
    shaped.body = Some(
        ambition_characters::actor::definition::BodySource::SpriteAuthored {
            world_per_pixel: 2.5,
        },
    );
    app.register_character(shaped);
    app.register_character(CharacterDefinition::new("plain", "Plain", "demo").with_sheet("robot"));

    // The body's own box before any character owned its geometry, distinct
    // from both the engine default and the sheet's, so "put back" is visible.
    let own_box = ambition_platformer2d_core::Vec2::new(40.0, 60.0);
    let body = app
        .world_mut()
        .spawn((
            ambition_characters::actor::CharacterForm::new("serpent"),
            ambition_platformer2d_core::BodyBaseSize { base_size: own_box },
            ambition_platformer2d_core::BodyKinematics {
                canonical_size: own_box,
                ..Default::default()
            },
        ))
        .id();
    settle(&mut app);

    let posed = app
        .world()
        .get::<ambition_sprite_sheet::character::SpritePosedBody>(body)
        .expect("an authored sprite body must reach the body it describes");
    assert_eq!(
        posed.target, "robot",
        "the posed body reads the AUTHORED sheet"
    );
    assert_eq!(
        posed.world_per_pixel, 2.5,
        "and the authored scale, which is the whole of what this field says"
    );
    // The standing identity box arrives WITH the posed body, from the sheet's
    // `Idle` pose; the pose pass projects poses and does not restore it.
    let standing = ambition_sprite_sheet::character::sheets::posed_body_geometry(&sprite_content,
        "robot",
        ambition_sprite_sheet::character::CharacterAnim::Idle,
        2.5,
    )
    .expect("the baked `robot` sheet resolves a posed body");
    assert_eq!(
        app.world()
            .get::<ambition_platformer2d_core::BodyBaseSize>(body)
            .map(|base| base.base_size),
        Some(standing.collision),
        "the granted body does not stand in its sheet's Idle box",
    );

    // The art's pose owns the live collider while the character is worn. This
    // fixture runs no pose pass, so stand the body in that pose by hand; the
    // retraction below must undo it.
    app.world_mut()
        .get_mut::<ambition_platformer2d_core::BodyKinematics>(body)
        .expect("the fixture body has kinematics")
        .canonical_size = standing.collision;

    // And it is RETRACTED on a change of identity, like every other grant this
    // system makes — otherwise a body that becomes a plain character keeps
    // resolving its box off the previous one's art.
    app.world_mut()
        .entity_mut(body)
        .insert(ambition_characters::actor::CharacterForm::new("plain"));
    settle(&mut app);
    assert!(
        app.world()
            .get::<ambition_sprite_sheet::character::SpritePosedBody>(body)
            .is_none(),
        "the previous character's posed body survived an identity change, so the \
         body keeps deriving its collision box from art it no longer wears"
    );
    // ...and so is every geometry fact granted WITH it: the box it displaced
    // comes back, and what the body never carried goes.
    let world = app.world();
    assert_eq!(
        world
            .get::<ambition_platformer2d_core::BodyBaseSize>(body)
            .map(|base| base.base_size),
        Some(own_box),
        "the body still stands in the previous character's Idle box after the \
         character that owned it left: only the marker was retracted",
    );
    assert_eq!(
        world
            .get::<ambition_platformer2d_core::BodyKinematics>(body)
            .map(|kin| kin.size()),
        Some(own_box),
        "the live collider kept the previous character's pose, and no pose pass \
         runs for it any more",
    );
    assert!(
        world
            .get::<ambition_combat::components::ActorSpriteOffset>(body)
            .is_none(),
        "the previous character's quad offset survived on a body that never carried one",
    );
    // THE HAND-OVER between the two grant roads. The plain character has a
    // sheet and no posed body, so its art is drawn from the box: the quad is
    // the frame fitted to the box that came back, not the serpent's quad.
    let serpent_quad = standing.render;
    let fitted = drawn_fit(&sprite_content, "robot", own_box);
    assert_ne!(fitted, serpent_quad, "premise: the two quads differ");
    assert_eq!(
        world
            .get::<ambition_combat::components::ActorRenderSize>(body)
            .map(|quad| quad.0),
        Some(fitted),
        "a body that changed from a posed character to one drawn from its box does not state \
         the frame fitted to the box it stands in (the posed quad was {serpent_quad:?})",
    );
}

/// The quad the renderer draws the art of `sheet` at for a body that stands in
/// `standing`: its own rule (`sprite_render_size`), from a spec this test
/// loads. Not the function the grant calls.
fn drawn_fit(sprite_content: &ambition_sprite_sheet::SpriteContent, sheet: &str, standing: ambition_platformer2d_core::Vec2) -> ambition_platformer2d_core::Vec2 {
    use ambition_sprite_sheet::character::sheets::{sprite_render_size, try_load_spec_for_target, SheetTuning};
    let spec = try_load_spec_for_target(&sprite_content, sheet, &SheetTuning::default())
        .unwrap_or_else(|| panic!("the baked `{sheet}` sheet is published"));
    sprite_render_size(&spec, standing)
}

/// A body whose art is drawn from its box states the quad of the character it
/// wears NOW: the frame of that character's sheet fitted to the box the body
/// stands in, which is what the renderer draws.
///
/// These characters have a sheet and no standing height (no catalog row), so
/// a re-wear keeps the box and fits their art to it. A character with a
/// standing height brings its own box (Q159; the shipped arm is
/// `a_player_that_changes_form_takes_the_size_of_that_form`).
#[test]
fn a_body_drawn_from_its_box_states_the_quad_of_the_character_it_wears() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
    let quad = |app: &App, body: Entity| {
        app.world()
            .get::<ambition_combat::components::ActorRenderSize>(body)
            .map(|quad| quad.0)
    };
    let wear = |app: &mut App, body: Entity, character: &str| {
        app.world_mut()
            .entity_mut(body)
            .insert(ambition_characters::actor::CharacterForm::new(character));
        settle(app);
    };
    let mut app = session_app();
    app.register_character(CharacterDefinition::new("guide", "Guide", "demo").with_sheet("kernel_guide"));
    app.register_character(CharacterDefinition::new("dog", "Dog", "demo").with_sheet("companion_dog"));
    app.register_character(CharacterDefinition::new("bare", "Bare", "demo"));
    let standing = ambition_platformer2d_core::Vec2::new(30.0, 48.0);
    let (guide, dog) = (drawn_fit(&sprite_content, "kernel_guide", standing), drawn_fit(&sprite_content, "companion_dog", standing));
    assert!((guide - dog).length() > 1.0, "premise: the two characters are drawn at two quads: {guide:?}, {dog:?}");
    let body = app
        .world_mut()
        .spawn((
            ambition_characters::actor::CharacterForm::new("guide"),
            ambition_platformer2d_core::BodyBaseSize { base_size: standing },
            ambition_platformer2d_core::BodyKinematics {
                canonical_size: standing,
                ..Default::default()
            },
        ))
        .id();
    settle(&mut app);
    assert_eq!(quad(&app, body), Some(guide), "the first wear");

    // The re-wear: the box is kept, and the quad is the dog's.
    wear(&mut app, body, "dog");
    assert_eq!(quad(&app, body), Some(dog), "the body wears the dog and states another character's quad");
    assert_eq!(
        app.world()
            .get::<ambition_platformer2d_core::BodyBaseSize>(body)
            .map(|base| base.base_size),
        Some(standing),
        "premise: a character with no standing height keeps the box",
    );

    // The same character again changes nothing.
    wear(&mut app, body, "dog");
    assert_eq!(quad(&app, body), Some(dog), "the same character again");

    // A character with no sheet has no art to draw: no quad.
    wear(&mut app, body, "bare");
    assert_eq!(quad(&app, body), None, "a body that wears no sheet states a quad");

    // And back, from no quad.
    wear(&mut app, body, "guide");
    assert_eq!(quad(&app, body), Some(guide), "a wear from a character with no sheet");
}

/// A body its spawn built keeps the quad the spawn stated (the seed's, for
/// the same character), and the quad still goes with that character.
#[test]
fn a_quad_the_spawn_stated_stands_until_the_body_wears_another_character() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
    let mut app = session_app();
    app.register_character(CharacterDefinition::new("guide", "Guide", "demo").with_sheet("kernel_guide"));
    app.register_character(CharacterDefinition::new("dog", "Dog", "demo").with_sheet("companion_dog"));
    let standing = ambition_platformer2d_core::Vec2::new(30.0, 48.0);
    let built = ambition_platformer2d_core::Vec2::new(50.0, 52.0);
    let body = app
        .world_mut()
        .spawn((
            ambition_characters::actor::CharacterForm::new("guide"),
            ambition_platformer2d_core::BodyBaseSize { base_size: standing },
            ambition_platformer2d_core::BodyKinematics {
                canonical_size: standing,
                ..Default::default()
            },
            ambition_combat::components::ActorRenderSize(built),
        ))
        .id();
    settle(&mut app);
    let quad = |app: &App| {
        app.world()
            .get::<ambition_combat::components::ActorRenderSize>(body)
            .map(|quad| quad.0)
    };
    assert_eq!(quad(&app), Some(built), "the grant replaced the quad the spawn stated");
    app.world_mut()
        .entity_mut(body)
        .insert(ambition_characters::actor::CharacterForm::new("dog"));
    settle(&mut app);
    assert_eq!(
        quad(&app),
        Some(drawn_fit(&sprite_content, "companion_dog", standing)),
        "the body wears the dog and keeps the quad its spawn stated for the guide",
    );
}

/// A carried component lives as long as the body wears a character that
/// carries it.
///
/// ⛔ The grant inserted it and nothing took it back, so a body that changed
/// from a Solid Snake to another character kept `SnakeShell`, and the snake's
/// rules, which enroll a body by that component, kept driving it.
///
/// The four cases: the grant writes the default; the same character granted
/// again keeps the body's state; a change to another character that carries
/// the same type keeps it too (the type is the game's, and both characters
/// state it); a change to a character that does not carry it removes it.
#[test]
fn a_carried_component_goes_when_the_body_stops_wearing_a_character_that_carries_it() {
    #[derive(bevy::prelude::Component, Clone, Copy, Debug, Default, PartialEq)]
    struct Shell(u8);
    let carried = ambition_platformer2d_core::CarriedComponent::of::<Shell>;

    let mut app = session_app();
    app.register_character(CharacterDefinition::new("shelled", "Shelled", "demo").carrying(carried()));
    app.register_character(
        CharacterDefinition::new("also_shelled", "Also Shelled", "demo").carrying(carried()),
    );
    app.register_character(CharacterDefinition::new("plain", "Plain", "demo"));
    let body = app
        .world_mut()
        .spawn(ambition_characters::actor::CharacterForm::new("shelled"))
        .id();
    settle(&mut app);
    assert_eq!(app.world().get::<Shell>(body), Some(&Shell(0)), "the grant writes the default");

    *app.world_mut().get_mut::<Shell>(body).unwrap() = Shell(7);
    // The same character, granted again by a new cast.
    let again = ambition_characters::prepared::prepare_and_finalize_for_test(
        CharacterDefinition::new("shelled", "Shelled", "demo").carrying(carried()),
        &ambition_characters::prepared::CharacterBindings::default(),
    )
    .prepared;
    app.world_mut()
        .resource_mut::<PreparedCharacterRegistry>()
        .insert_prepared(again);
    settle(&mut app);
    assert_eq!(
        app.world().get::<Shell>(body),
        Some(&Shell(7)),
        "granting the same character again reset the state it carries"
    );

    app.world_mut()
        .entity_mut(body)
        .insert(ambition_characters::actor::CharacterForm::new("also_shelled"));
    settle(&mut app);
    assert_eq!(
        app.world().get::<Shell>(body),
        Some(&Shell(7)),
        "a change to another character that carries the same type lost its state"
    );

    app.world_mut()
        .entity_mut(body)
        .insert(ambition_characters::actor::CharacterForm::new("plain"));
    settle(&mut app);
    assert_eq!(
        app.world().get::<Shell>(body),
        None,
        "the body stopped wearing every character that carries `Shell` and kept it"
    );
}

/// A character's form sizes are its catalog row's (`forms`): the projection
/// grants them with the character, and a body that changes to a character
/// whose row states none goes back to the engine's.
#[test]
fn a_rows_form_sizes_go_with_the_character_a_body_wears() {
    let mut app = session_app();
    let catalog: ambition_characters::actor::character_catalog::CharacterCatalogData = ron::from_str(
        r#"(
        brain_presets: { "idle": StandStill },
        action_set_presets: { "peaceful": (move_style: Walk) },
        characters: {
            "balled": (
                display_name: "Balled", manifest: "a.ron",
                tier: MainHall, body_kind: Standard, composition: None,
                default_brain: "idle", default_action_set: "peaceful", tags: [],
                forms: Some((morph_ball: (size: (10.0, 10.0)))),
            ),
        },
    )"#,
    )
    .expect("the row reads");
    app.insert_resource(ambition_characters::actor::character_catalog::CharacterCatalog::from_data(catalog));
    app.register_character(CharacterDefinition::new("balled", "Balled", "demo"));
    app.register_character(CharacterDefinition::new("plain", "Plain", "demo"));
    let body = app.world_mut().spawn(ambition_characters::actor::CharacterForm::new("balled")).id();
    settle(&mut app);
    let forms = app.world().get::<ambition_platformer2d_core::BodyForms>(body).copied();
    assert_eq!(
        forms.map(|forms| forms.morph_ball),
        Some(ambition_platformer2d_core::FormBox::fixed(10.0, 10.0)),
        "the row's ball is on the body"
    );
    app.world_mut().entity_mut(body).insert(ambition_characters::actor::CharacterForm::new("plain"));
    settle(&mut app);
    assert!(
        app.world().get::<ambition_platformer2d_core::BodyForms>(body).is_none(),
        "a character whose row states no forms leaves the engine's"
    );
}
