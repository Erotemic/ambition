use super::*;

/// The policy every roster test in this file builds under.
///
/// Occupant numbers index the offered sources, and the policy says what index
/// zero means (the first pad here, the keyboard under `JoinToClaim`). Naming
/// it once lets these tests read "slot 3 holds pad 3".
const UNIFIED: ambition_platformer2d::input::sources::InputAssignmentPolicy =
    ambition_platformer2d::input::sources::InputAssignmentPolicy::UnifiedPrimary;

/// A seat with its own moves keeps them; a seat with none takes the floor.
///
/// Both terms matter: a character that authors a repertoire must not get the
/// stage kit, and one that authors nothing (a Hall NPC's `peaceful` row) must,
/// or it would be unarmed on the stage.
#[test]
fn a_fighter_that_authors_its_own_moves_is_not_handed_the_stage_kit() {
    const ARMED: &str = "has_its_own";
    const UNARMED: &str = "authors_nothing";
    let repertoires: std::collections::BTreeSet<String> = [ARMED.to_string()].into_iter().collect();

    let fighters = SmashRoster(vec![ARMED.to_string(), UNARMED.to_string()]);
    let mut select = SmashSelect::default();
    for (slot, pick) in [(0usize, 0usize), (1, 1)] {
        select.set_occupant(&crate::smash_pack::PACK.prepared(), slot, SlotOccupant::Cpu);
        select.set_pick(slot, SlotPick::Fighter(pick));
    }
    // The fixture grants a floor, because the shipped experience does. An
    // experience that grants none seats an unarmed character unarmed.
    let roster = select
        .roster_seeded(&crate::smash_pack::PACK.prepared(), 
            &fighters,
            &Default::default(),
            7,
            UNIFIED,
            &repertoires,
            Some(ambition_platformer2d::character::MeleeActionSpec::Swipe(
                ambition_platformer2d::character::SwipeSpec {
                    windup_s: 0.22,
                    active_s: 0.08,
                    damage: 4,
                    reach_px: 34.0,
                    half_height_px: 16.0,
                    recover_s: 0.26,
                    armored: false,
                },
            )),
            crate::starting_stocks(&crate::smash_pack::PACK.prepared()),
        )
        .expect("two decided seats are a match");

    let seat_of = |id: &str| {
        roster
            .participants
            .iter()
            .find(|p| p.character.as_str() == id)
            .unwrap_or_else(|| panic!("`{id}` was not seated"))
    };
    assert!(
        seat_of(ARMED).action_set.is_none(),
        "a character with eleven authored timelines was handed the stage's \
         generic swipe, which is the whole defect §17 names"
    );
    assert!(
        seat_of(UNARMED).action_set.is_some(),
        "a character that authored no moves was seated unarmed, so the grid is \
         unplayable rather than principled"
    );
}

fn fighters() -> SmashRoster {
    SmashRoster(
        (0..6)
            .map(|index| format!("fighter_{index}"))
            .collect::<Vec<_>>(),
    )
}

/// Two people, two characters — the smallest thing that is a match.
fn two_decided() -> SmashSelect {
    let mut select = SmashSelect::default();
    select.set_occupant(&crate::smash_pack::PACK.prepared(), 0, SlotOccupant::Controller { device: 0 });
    select.set_pick(0, 0);
    select.set_occupant(&crate::smash_pack::PACK.prepared(), 1, SlotOccupant::Controller { device: 1 });
    select.set_pick(1, 1);
    select
}

#[test]
fn the_slot_button_cycles_absent_controller_cpu() {
    let mut select = SmashSelect::default();
    select.cycle_role(&crate::smash_pack::PACK.prepared(), 0, 0, &[0]);
    assert_eq!(
        select.slot(0).occupant,
        SlotOccupant::Controller { device: 0 }
    );
    select.cycle_role(&crate::smash_pack::PACK.prepared(), 0, 0, &[0]);
    assert_eq!(select.slot(0).occupant, SlotOccupant::Cpu);
    select.cycle_role(&crate::smash_pack::PACK.prepared(), 0, 0, &[0]);
    assert_eq!(select.slot(0).occupant, SlotOccupant::Absent);
}

/// No two slots hold the same input source.
///
/// Two slots that both say "a person" without saying which one let one pad
/// drive two fighters, which a single-pad setup cannot reveal.
#[test]
fn two_controller_slots_never_share_one_device() {
    let mut select = SmashSelect::default();
    let connected = [0, 1, 2, 3];
    for slot in 0..MAX_SMASH_SEATS {
        select.cycle_role(&crate::smash_pack::PACK.prepared(), slot, slot, &connected);
    }
    let devices: Vec<usize> = (0..MAX_SMASH_SEATS)
        .filter_map(|slot| select.slot(slot).occupant.device())
        .collect();
    assert_eq!(
        devices,
        vec![0, 1, 2, 3],
        "four slots claimed four sources and two of them agreed on one"
    );
}

/// A seated player may enable an empty card for another connected person.
///
/// The role button edits the roster, not ownership-by-click: P1 can turn
/// slot 1 into connected-but-unseated P2's card without P2 pressing it.
#[test]
fn a_seated_participant_can_enable_a_card_for_another_connected_source() {
    let mut select = SmashSelect::default();
    select.cycle_role(&crate::smash_pack::PACK.prepared(), 0, 0, &[0, 1]);
    assert_eq!(
        select.slot(0).occupant,
        SlotOccupant::Controller { device: 0 }
    );

    select.cycle_role(&crate::smash_pack::PACK.prepared(), 1, 0, &[0, 1]);
    assert_eq!(
        select.slot(1).occupant,
        SlotOccupant::Controller { device: 1 },
        "P1 enabled a second human card but the connected P2 source was not seated"
    );
}

/// With no unseated connected participant left, an empty card advances to CPU.
#[test]
fn an_empty_card_becomes_cpu_when_every_connected_source_is_already_seated() {
    let mut select = SmashSelect::default();
    select.cycle_role(&crate::smash_pack::PACK.prepared(), 0, 0, &[0]);
    select.cycle_role(&crate::smash_pack::PACK.prepared(), 1, 0, &[0]);
    assert_eq!(select.slot(1).occupant, SlotOccupant::Cpu);
}

/// Once a participant's old slot becomes absent, that source is available for
/// another card again.
#[test]
fn an_absent_slot_releases_its_participant_for_another_card() {
    let mut select = SmashSelect::default();
    select.cycle_role(&crate::smash_pack::PACK.prepared(), 0, 0, &[0]); // controller
    select.cycle_role(&crate::smash_pack::PACK.prepared(), 0, 0, &[0]); // cpu
    select.cycle_role(&crate::smash_pack::PACK.prepared(), 0, 0, &[0]); // absent
    select.cycle_role(&crate::smash_pack::PACK.prepared(), 1, 0, &[0]);
    assert_eq!(
        select.slot(1).occupant,
        SlotOccupant::Controller { device: 0 }
    );
}

/// Selecting a fighter is itself a valid join action for an unseated source.
#[test]
fn an_unseated_source_claims_the_first_absent_card_on_selection() {
    let mut select = SmashSelect::default();
    select.set_occupant(&crate::smash_pack::PACK.prepared(), 0, SlotOccupant::Cpu);

    let slot = select
        .slot_for_or_claim(&crate::smash_pack::PACK.prepared(), 1)
        .expect("an absent card remained for the connected source");

    assert_eq!(slot, 1);
    assert_eq!(
        select.slot(1).occupant,
        SlotOccupant::Controller { device: 1 }
    );
    assert_eq!(select.slot(1).pick, Some(SlotPick::Random));
}

/// Claiming is idempotent: a source that already owns a card keeps that card.
#[test]
fn selecting_again_does_not_move_an_existing_human_between_cards() {
    let mut select = SmashSelect::default();
    assert_eq!(select.slot_for_or_claim(&crate::smash_pack::PACK.prepared(), 1), Some(0));
    assert_eq!(select.slot_for_or_claim(&crate::smash_pack::PACK.prepared(), 1), Some(0));
    assert_eq!(select.slot(1).occupant, SlotOccupant::Absent);
}

/// A third player joins on random and the match stays ready. `ready()` still
/// needs every participating slot to hold a pick; joining supplies one.
#[test]
fn a_third_player_joins_on_random_and_the_match_is_still_ready() {
    let mut select = two_decided();
    assert!(select.ready());

    select.set_occupant(&crate::smash_pack::PACK.prepared(), 2, SlotOccupant::Controller { device: 2 });
    assert_eq!(
        select.slot(2).pick,
        Some(SlotPick::Random),
        "a slot that just joined was left with nothing chosen"
    );
    assert!(
        select.ready(),
        "a player who joined and took random cannot start the match, so random \
         is not a decision the screen believes in"
    );
    assert_eq!(select.blocker(), None);

    // Naming a fighter afterwards is an ordinary re-pick.
    select.set_pick(2, 3);
    assert_eq!(select.slot(2).pick, Some(SlotPick::Fighter(3)));
    assert!(select.ready());
}

/// One decided slot is not a match: `last_side_standing` refuses to call a
/// sole survivor a winner, so the match could never finish.
#[test]
fn a_single_decided_slot_never_starts_a_battle() {
    let mut select = SmashSelect::default();
    select.set_occupant(&crate::smash_pack::PACK.prepared(), 0, SlotOccupant::Controller { device: 0 });
    select.set_pick(0, 0);
    assert!(!select.ready());
    assert!(select.roster(&crate::smash_pack::PACK.prepared(), &fighters(), UNIFIED).is_none());
}

/// Two CPUs are a match, and a person can join them.
#[test]
fn two_cpus_are_a_match_and_a_person_can_join_them() {
    let mut select = SmashSelect::default();
    for slot in [0, 1] {
        select.set_occupant(&crate::smash_pack::PACK.prepared(), slot, SlotOccupant::Cpu);
        select.seed_pick(slot, &fighters());
    }
    assert_eq!(select.cpus(), 2);
    assert!(
        select.ready(),
        "a CPU-vs-CPU match could not start, which Jon asked for by name"
    );
    assert_eq!(
        select.blocker(),
        None,
        "the screen named an obstacle to a match that is allowed to start"
    );
    assert_eq!(
        select
            .roster(&crate::smash_pack::PACK.prepared(), &fighters(), UNIFIED)
            .expect("two decided CPUs are a match")
            .participants
            .len(),
        2
    );

    // A person joining does not displace them.
    select.set_occupant(&crate::smash_pack::PACK.prepared(), 2, SlotOccupant::Controller { device: 0 });
    select.set_pick(2, 2);
    assert!(select.ready());
    assert_eq!(
        select
            .roster(&crate::smash_pack::PACK.prepared(), &fighters(), UNIFIED)
            .expect("one player and two CPUs is a match")
            .participants
            .len(),
        3
    );
}

/// Human↔CPU keeps the current character, but `Absent` is a lifecycle
/// boundary. Rejoining starts from Random rather than reviving stale selection.
#[test]
fn absent_clears_the_pick_and_rejoin_starts_on_random() {
    let mut select = SmashSelect::default();
    select.cycle_role(&crate::smash_pack::PACK.prepared(), 0, 0, &[0]);
    select.set_pick(0, 5);
    select.cycle_role(&crate::smash_pack::PACK.prepared(), 0, 0, &[0]); // → CPU
    assert_eq!(select.slot(0).pick, Some(SlotPick::Fighter(5)));
    select.cycle_role(&crate::smash_pack::PACK.prepared(), 0, 0, &[0]); // → absent
    assert_eq!(select.slot(0).pick, None);

    select.cycle_role(&crate::smash_pack::PACK.prepared(), 0, 0, &[0]); // → controller again
    assert_eq!(
        select.slot(0).pick,
        Some(SlotPick::Random),
        "rejoining an absent slot revived an old character instead of Random"
    );
}

/// A pick with no fighter behind it costs a seat, not a wrong fighter.
///
/// The roster is a composition fact, so it can be smaller than an index a
/// decided screen holds. Clamping would seat somebody nobody chose; a panic
/// would end the match over one card.
#[test]
fn a_pick_past_the_end_of_the_roster_loses_its_seat_rather_than_inventing_one() {
    let mut select = SmashSelect::default();
    select.set_occupant(&crate::smash_pack::PACK.prepared(), 0, SlotOccupant::Controller { device: 0 });
    select.set_pick(0, 0);
    select.set_occupant(&crate::smash_pack::PACK.prepared(), 1, SlotOccupant::Controller { device: 1 });
    select.set_pick(1, 1);
    select.set_occupant(&crate::smash_pack::PACK.prepared(), 2, SlotOccupant::Cpu);
    select.set_pick(2, 999);

    let roster = select
        .roster(&crate::smash_pack::PACK.prepared(), &fighters(), UNIFIED)
        .expect("two seats with real fighters are still a match");
    assert_eq!(
        roster.participants.len(),
        2,
        "a pick nothing in the roster answers put a fighter on the stage anyway"
    );
}

/// The roster is the screen's decision, and exists only once it is one.
#[test]
fn the_roster_carries_every_decided_slot_on_its_own_side() {
    let mut select = two_decided();
    select.set_occupant(&crate::smash_pack::PACK.prepared(), 3, SlotOccupant::Controller { device: 3 });
    select.set_pick(3, 2);

    let roster = select
        .roster(&crate::smash_pack::PACK.prepared(), &fighters(), UNIFIED)
        .expect("three decided slots are a match");
    assert_eq!(roster.participants.len(), 3);
    assert_eq!(roster.rules.stocks, Some(starting_stocks(&crate::smash_pack::PACK.prepared())));
    assert!(roster.rules.opens_suspended);

    // Slot 3's device is 3, not 2: the roster is indexed by the source held,
    // not by how many people showed up.
    let devices: Vec<u8> = roster
        .participants
        .iter()
        .filter_map(|participant| match participant.controller {
            crate::ControllerBinding::Human {
                source: ambition_platformer2d::actor::LocalInputSource::Pad(pad),
            } => Some(pad),
            _ => None,
        })
        .collect();
    assert_eq!(
        devices,
        vec![0, 1, 3],
        "the roster renumbered the slots, so a player's controller drives \
         somebody else's fighter"
    );
}

/// Every id this demo declares is one its own catalog carries. Otherwise the
/// match refuses the seat at spawn, after the screen said "go".
#[test]
fn every_own_fighter_is_declared_by_this_demo() {
    for id in OWN_FIGHTERS {
        let pack = crate::smash_pack::PACK.prepared();
        let catalog = ambition_platformer2d::characters::actor::character_catalog::lowered_catalog(&pack)
        .expect("the smash pack states its cast");
        assert!(
            catalog.characters.contains_key(*id),
            "'{id}' is one of this demo's own fighters and no catalog row declares it"
        );
    }
}

// The grid-filter test lives in `ambition_app` as
// `smash_roster_movesets::the_smash_grid_is_the_roster_the_shipped_host_can_seat`: the
// filter needs a real `PreparedCharacterRegistry` (a composition), which this
// crate cannot fill. It asserts both directions.

// A duplicate roster id, and a roster without the demo's own fighters, are
// refused at admission (`rules::SmashRules::problems`, witnessed by
// `rules::tests::smashs_rules_are_its_pack_file`).

/// A screen nobody touched decides nothing.
#[test]
fn an_untouched_screen_is_not_a_match() {
    let select = SmashSelect::default();
    assert!(!select.ready());
    assert!(select.roster(&crate::smash_pack::PACK.prepared(), &fighters(), UNIFIED).is_none());
    assert_eq!(select.participating(), 0);
    assert!(select.blocker().is_some());
}

/// Four is the ceiling, and a fifth slot is not a panic.
#[test]
fn a_slot_past_the_ceiling_is_ignored_rather_than_a_crash() {
    let mut select = SmashSelect::default();
    select.cycle_role(&crate::smash_pack::PACK.prepared(), MAX_SMASH_SEATS, 0, &[0]);
    select.set_pick(MAX_SMASH_SEATS, 0);
    select.seed_pick(MAX_SMASH_SEATS, &fighters());
    assert_eq!(select.participating(), 0);
}

/// The random square is a cell, and it is the last one.
///
/// Both directions, because each alone passes a broken mapping. Fighters
/// keeping their index is the load-bearing half: random first would re-point
/// every portrait-by-position in the screen, walkthrough and host tests.
#[test]
fn the_grid_is_the_fighters_plus_a_random_square_at_the_end() {
    let fighters = fighters();
    assert_eq!(fighters.cell_count(), fighters.len() + 1);
    for index in 0..fighters.len() {
        assert_eq!(
            fighters.cell(index),
            Some(SlotPick::Fighter(index)),
            "cell {index} stopped naming the fighter it used to"
        );
    }
    assert_eq!(
        fighters.cell(fighters.random_cell()),
        Some(SlotPick::Random)
    );
    assert_eq!(
        fighters.cell(fighters.cell_count()),
        None,
        "a click past the end of the grid chose something"
    );
}

#[test]
fn a_new_participant_starts_on_the_random_square() {
    let fighters = fighters();
    let mut select = SmashSelect::default();
    select.set_occupant(&crate::smash_pack::PACK.prepared(), 0, SlotOccupant::Cpu);
    select.seed_pick(0, &fighters);
    assert_eq!(select.slot(0).pick, Some(SlotPick::Random));
    assert!(
        select
            .slot(0)
            .locked_pick()
            .is_some_and(SlotPick::is_random),
        "a slot on random does not read as decided, so the match waits forever"
    );
}

/// RANDOM RESOLVES TO A REAL FIGHTER, AND ONLY WHEN THE MATCH STARTS.
///
/// The roster is where the draw happens, so everything downstream (the plan,
/// activation, the rollback window) sees ordinary character ids.
#[test]
fn a_random_seat_draws_a_real_fighter_at_the_start_and_not_before() {
    let fighters = fighters();
    let mut select = SmashSelect::default();
    for slot in [0, 1] {
        select.set_occupant(&crate::smash_pack::PACK.prepared(), slot, SlotOccupant::Cpu);
        select.set_pick(slot, SlotPick::Random);
    }

    // Before the start there is no fighter to name.
    assert!(select.slot(0).pick.is_some_and(SlotPick::is_random));

    let roster = select
        .roster_seeded(&crate::smash_pack::PACK.prepared(), &fighters, &Default::default(), 12_345, UNIFIED, &Default::default(), None, crate::starting_stocks(&crate::smash_pack::PACK.prepared()))
        .expect("two decided seats are a match");
    assert_eq!(roster.participants.len(), 2);
    for participant in &roster.participants {
        assert!(
            fighters
                .0
                .iter()
                .any(|id| id.as_str() == participant.character.as_str()),
            "a random seat drew `{}`, which is not on the grid",
            participant.character
        );
    }

    // Seeded, not ambient (ADR 0023): the same seed draws the same match.
    let again = select
        .roster_seeded(&crate::smash_pack::PACK.prepared(), &fighters, &Default::default(), 12_345, UNIFIED, &Default::default(), None, crate::starting_stocks(&crate::smash_pack::PACK.prepared()))
        .expect("the same screen is still a match");
    assert_eq!(
        again.participants[0].character, roster.participants[0].character,
        "the same seed drew a different fighter"
    );

    // A different seed may differ. Requiring it to differ would assert that
    // no hash collision happens on a small grid.
    let other = select
        .roster_seeded(&crate::smash_pack::PACK.prepared(), &fighters, &Default::default(), 99, UNIFIED, &Default::default(), None, crate::starting_stocks(&crate::smash_pack::PACK.prepared()))
        .expect("the same screen is still a match");
    assert_eq!(other.participants.len(), 2);
}

/// A card's portrait cycles its fighter's skins, the seat wears the one the
/// card shows, and choosing another fighter starts it on its own look.
#[test]
fn a_card_dresses_its_fighter_in_a_skin_and_a_new_pick_undresses_it() {
    let fighters = SmashRoster(vec!["goblin".to_string(), "robot".to_string()]);
    let skins = SmashSkins(
        [("goblin".to_string(), vec!["goblin_raider".to_string(), "goblin_squat".to_string()])]
            .into_iter()
            .collect(),
    );
    let mut select = SmashSelect::default();
    select.set_occupant(&crate::smash_pack::PACK.prepared(), 0, SlotOccupant::Cpu);
    select.set_pick(0, SlotPick::Fighter(0));
    select.set_occupant(&crate::smash_pack::PACK.prepared(), 1, SlotOccupant::Cpu);
    select.set_pick(1, SlotPick::Fighter(1));

    let seated = |select: &SmashSelect| {
        select
            .roster_seeded(&crate::smash_pack::PACK.prepared(), &fighters, &skins, 1, UNIFIED, &Default::default(), None, crate::starting_stocks(&crate::smash_pack::PACK.prepared()))
            .expect("two decided seats are a match")
            .participants
            .iter()
            .map(|p| p.skin.as_ref().map(|skin| skin.to_string()))
            .collect::<Vec<_>>()
    };
    assert_eq!(seated(&select), vec![None, None], "a card starts on the fighter's own look");

    // Own look, raider, squat, and round again.
    select.cycle_skin(0, skins.count("goblin"));
    assert_eq!(seated(&select)[0].as_deref(), Some("goblin_raider"));
    select.cycle_skin(0, skins.count("goblin"));
    assert_eq!(seated(&select)[0].as_deref(), Some("goblin_squat"));
    select.cycle_skin(0, skins.count("goblin"));
    assert_eq!(seated(&select)[0], None);

    // A fighter with no skins stays in its own look.
    select.cycle_skin(1, skins.count("robot"));
    assert_eq!(seated(&select)[1], None);

    // Another fighter is not the goblin: it starts in its own look.
    select.cycle_skin(0, skins.count("goblin"));
    select.set_pick(0, SlotPick::Fighter(1));
    assert_eq!(select.slot(0).skin, 0);
    // Choosing the same fighter again keeps its look.
    select.set_pick(0, SlotPick::Fighter(0));
    select.cycle_skin(0, skins.count("goblin"));
    select.set_pick(0, SlotPick::Fighter(0));
    assert_eq!(seated(&select)[0].as_deref(), Some("goblin_raider"));
}

/// A palette is `<fighter>_<palette>`. The first of a list that the fighter has and that nobody wears is the one.
#[test]
fn a_palette_is_found_by_the_name_of_the_fighter() {
    let skins = SmashSkins(std::collections::BTreeMap::from([(
        "ada".to_string(),
        vec!["ada_old_coat".to_string(), "ada_red".to_string(), "ada_wine".to_string()],
    )]));
    let red = ["ember", "red", "wine"].map(str::to_string);
    assert_eq!(skins.in_palette("ada", &red, &[]), Some("ada_red"));
    assert_eq!(skins.in_palette("ada", &red, &["ada_red".to_string()]), Some("ada_wine"));
    assert_eq!(skins.in_palette("ada", &["blue".to_string()], &[]), None);
    assert_eq!(skins.in_palette("bea", &red, &[]), None);
}

/// A team colours the look that the card shows: the own look of the fighter, or
/// the chosen skin. A chosen skin with no team colour stays.
#[test]
fn a_team_colours_the_skin_that_the_player_chose() {
    let pack = crate::smash_pack::PACK.prepared();
    let fighters = SmashRoster(vec!["goblin".to_string(), "robot".to_string()]);
    let ids = |ids: &[&str]| ids.iter().map(|id| id.to_string()).collect::<Vec<_>>();
    let skins = SmashSkins(std::collections::BTreeMap::from([
        ("goblin".to_string(), ids(&["goblin_crimson", "goblin_raider", "goblin_squat"])),
        ("goblin_raider".to_string(), ids(&["goblin_raider_crimson"])),
    ]));
    let mut select = SmashSelect::default();
    for slot in 0..2 {
        select.set_occupant(&pack, slot, SlotOccupant::Cpu);
        select.set_pick(slot, SlotPick::Fighter(slot));
    }
    // The first team is the red one: `crimson` is its first palette.
    select.slots[0].team = 1;
    let worn = |select: &SmashSelect| {
        select
            .roster_seeded(&pack, &fighters, &skins, 1, UNIFIED, &Default::default(), None, crate::starting_stocks(&pack))
            .expect("two decided seats are a match")
            .participants[0]
            .skin
            .as_ref()
            .map(|skin| skin.to_string())
    };
    for look in ["goblin_crimson", "goblin_crimson", "goblin_raider_crimson", "goblin_squat"] {
        assert_eq!(worn(&select).as_deref(), Some(look), "skin {}", select.slot(0).skin);
        select.cycle_skin(0, skins.count("goblin"));
    }
}
