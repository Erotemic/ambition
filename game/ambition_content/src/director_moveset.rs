//! Tests of the moves the game ships for `director`.
//!
//! The table is content: `assets/data/movesets/director.ron`. These tests read it
//! through [`crate::authored_movesets::shipped`], the table the pack loads.

#[cfg(test)]
mod tests {

    /// The swap is complete: the verb points at the new move, the move is in the
    /// table, and the archetype's rise is removed, not left unreachable.
    #[test]
    fn the_director_recovers_by_teleporting_and_the_archetypes_rise_is_gone() {
        let set = crate::authored_movesets::shipped("director");
        assert_eq!(
            set.verbs.get("special_up").map(String::as_str),
            Some("director_revision"),
            "his up-B must be the teleport"
        );
        assert!(
            set.moves.iter().any(|m| m.id == "director_revision"),
            "…and the move it names must be in the table"
        );
        assert!(
            !set.moves.iter().any(|m| m.id == "director_rising_edge"),
            "…and the archetype's spinning rise must not be left behind \
             unreachable, where every census that walks `moves` reports it as \
             part of his kit"
        );
    }

    /// He must be free before the thought fades, or a whiff pins him through his
    /// own punish window. The guard states the relationship between the two
    /// numbers, not either number.
    #[test]
    fn his_thought_outlives_the_move_that_threw_it() {
        let set = crate::authored_movesets::shipped("director");
        assert_eq!(
            set.verbs.get("special_forward").map(String::as_str),
            Some("director_train_of_thought"),
            "his side-B must be the steered thought"
        );
        let move_spec = set
            .moves
            .iter()
            .find(|m| m.id == "director_train_of_thought")
            .expect("…and the move it names must be in the table");
        let bolt: ambition_entity_catalog::smash_bolt::SteeredBoltParams = move_spec
            .events
            .iter()
            .find_map(|event| match &event.kind {
                ambition_entity_catalog::MoveEventKind::Effect(effect)
                    if effect.key
                        == ambition_entity_catalog::smash_bolt::STEERED_BOLT =>
                {
                    effect.params.hydrate().ok()
                }
                _ => None,
            })
            .expect("his side-B throws a bolt");
        assert!(
            bolt.lifetime_s > move_spec.duration_s,
            "the thought fades at {}s inside a {}s move, so he is pinned watching \
             nothing",
            bolt.lifetime_s,
            move_spec.duration_s,
        );

        // It carries him: `self_launch` must beat the bolt's speed, or it would be
        // slower than walking.
        assert!(
            bolt.self_launch > bolt.speed,
            "the thunder jacket ({}) is slower than the bolt ({})",
            bolt.self_launch,
            bolt.speed,
        );

        // The archetype's lunge is removed, not left unreachable.
        assert!(
            !set.moves.iter().any(|m| m.id == "director_vector_lunge"),
            "the displaced lunge is still in the table"
        );
    }

    /// His down-B is the guitar solo. Each note the player can press on is a
    /// note that hits, and all five presses in time pay a little more, not
    /// most of the move.
    #[test]
    fn the_directors_solo_hits_on_each_note_that_a_press_can_play() {
        let set = crate::authored_movesets::shipped("director");
        assert_eq!(set.verbs.get("special_down").map(String::as_str), Some("director_guitar_solo"));
        let solo = set.moves.iter().find(|m| m.id == "director_guitar_solo").expect("the solo is in the table");
        let beats = solo.beats.as_ref().expect("the solo has beats");
        assert_eq!(beats.problems(solo.duration_s), Vec::<String>::new());
        let strikes: Vec<_> = solo.windows.iter().filter(|window| !window.volumes.is_empty()).collect();
        assert_eq!(
            strikes.iter().map(|window| window.start_s).collect::<Vec<_>>(),
            beats.beats.iter().map(|beat| beat.at_s).collect::<Vec<_>>(),
        );
        let base: i32 = strikes.iter().map(|window| window.volumes[0].damage).sum();
        let extra: u32 = beats
            .beats
            .iter()
            .map(|beat| {
                let strike: ambition_entity_catalog::smash_riposte::RiposteStrikeParams =
                    beat.on_time.params.hydrate().expect("a press in time is a strike");
                strike.damage
            })
            .sum();
        assert!(extra > 0 && (extra as i32) < base, "{extra} more on {base}");

        // It is the riff of the toy guitar, with Smash's numbers.
        assert_eq!(solo.equips.as_deref(), Some("toy_guitar"));
        let guitar = ambition_characters::brain::held_item_by_id("toy_guitar").expect("the item is registered");
        let played = ambition_characters::moveset_prefabs::attack_move_from_melee(&guitar.melee.expect("it is played"));
        let notes = |riff: &ambition_entity_catalog::MoveBeats| {
            riff.beats.iter().map(|beat| (beat.at_s, beat.lane, beat.cue.clone())).collect::<Vec<_>>()
        };
        assert_eq!(notes(beats), notes(played.beats.as_ref().expect("a riff has beats")));
        assert_eq!((solo.duration_s, &solo.clip.clip), (played.duration_s, &played.clip.clip));
    }

    /// The down swap took the grounded half and left the aerial one. His
    /// borrowed down-special is `DownSpecial::ByPosture` (two moves on two
    /// verbs), so replacing `special_down` must keep his air-down.
    #[test]
    fn the_solo_displaced_the_ground_low_arc_and_spared_the_falling_edge() {
        let set = crate::authored_movesets::shipped("director");
        // Name the id the borrowed table currently provides, not a historical one;
        // a renamed id would make this check pass without testing anything.
        assert!(
            !set.moves.iter().any(|m| m.id == "director_riposte"),
            "the displaced grounded down-B is still in the table, where every \
             census that walks `moves` reports it as part of his kit"
        );
        assert!(
            set.moves.iter().any(|m| m.id == "director_falling_edge"),
            "his AERIAL down-special went with it — that verb was never replaced"
        );
    }

    /// It is still a recovery. `UpSpecial::Standard` sets `gates.recovery` on
    /// the move it lowers; a replacement inserted after that must carry the cost,
    /// or he gets an unlimited teleport.
    #[test]
    fn the_replacement_still_spends_the_airtimes_recovery() {
        let set = crate::authored_movesets::shipped("director");
        let up = set
            .moves
            .iter()
            .find(|m| m.id == "director_revision")
            .expect("his up-B is in the table");
        assert_ne!(
            up.gates.recovery,
            ambition_entity_catalog::RecoveryUse::None,
            "an up-B that costs nothing is flight"
        );
    }
}
