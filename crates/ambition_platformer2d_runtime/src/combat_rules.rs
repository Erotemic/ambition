//! Project match rules into the live combat tuning.

use bevy::prelude::{Commands, Res};

/// Rebuild each live room's [`RoomCombatTuning`] from that room's declared
/// rules and the baseline, and [`ResolvedCombatTuning`](ambition_combat::rules::ResolvedCombatTuning) from the rules that
/// govern no room.
///
/// Per live room, not from THE live room (OW1): with two rooms live, the
/// one-room read gave no room, so both rooms played under the rules of none
/// (a 3-damage robot hit in Alice's Ambition room was classed light because
/// Bob held another room).
///
/// [`RoomCombatTuning`]: ambition_combat::rules::RoomCombatTuning
///
/// Runs in `Platformer2dSimulationPhase::WorldPrep`, which is before every reader: the damage
/// paths are in `PlayerSimulation`/`Combat`, and a resolution landing after them
/// would give the hit kernel last tick's rules on the tick a match opens — the
/// one tick where they differ.
pub fn project_combat_rules(
    mut commands: Commands,
    declared: ambition_platformer2d_world::governing_rules::GoverningRules<ambition_combat::rules::CombatRules>,
    // The room's line between light and heavy hits: a rule of its own, so a
    // game that declares no combat ruleset can still draw it.
    strike_weight: ambition_platformer2d_world::governing_rules::GoverningRules<
        ambition_combat::strike_weight::StrikeWeightRules,
    >,
    // The room's share of each move's landing lag: a rule of its own too.
    landing_lag: ambition_platformer2d_world::governing_rules::GoverningRules<ambition_combat::landing_lag::LandingLagRules>,
    // The room's hit feel: its hitlag law replaces the ruleset's.
    hit_feel: ambition_platformer2d_world::governing_rules::GoverningRules<ambition_combat::hit_feel::HitFeelRules>,
    // What the room states of its feel.
    feel: ambition_platformer2d_world::governing_rules::GoverningRules<ambition_combat::feel::RoomFeel>,
    baseline_feel: Option<Res<ambition_combat::feel::FeelTuning>>,
    baseline_ff: Option<Res<ambition_combat::targeting::FriendlyFire>>,
    participant_rule: Option<ambition_platformer2d_shared_tangle::lifecycle::SessionWorldRef<
        ambition_combat::targeting::ParticipantFriendlyFire,
    >>,
    // What the match being played says over its ruleset.
    roster: Option<Res<ambition_match::MatchParticipantRoster>>,
    rule_rooms: ambition_platformer2d_world::governing_rules::LiveRuleRooms,
    roots: bevy::prelude::Query<
        (
            bevy::prelude::Entity,
            &ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance,
            Option<&ambition_combat::rules::RoomCombatTuning>,
        ),
        bevy::prelude::With<ambition_platformer2d_shared_tangle::lifecycle::RoomInstanceRoot>,
    >,
    current: Option<Res<ambition_combat::rules::ResolvedCombatTuning>>,
) {
    // `Option` on both baselines: a minimal headless world that never stands
    // up the tuning resources still resolves, and `resolve_over` says what an
    // absent baseline stands at.
    let resolve = |room: ambition_platformer2d_world::scoped_rules::ActiveRoom<'_>| {
        let mut resolved = ambition_combat::rules::ResolvedCombatTuning::resolve_over(
            declared.in_room(room).copied(),
            baseline_feel.as_deref(),
            baseline_ff.as_deref(),
        )
        .with_strike_weight(strike_weight.in_room(room).copied())
        .with_landing_lag(landing_lag.in_room(room).copied())
        .with_hit_feel(hit_feel.in_room(room).copied())
        .with_feel(feel.in_room(room).copied());
        resolved.participant_friendly_fire = participant_rule.as_ref()
            .filter(|rule| rule.scope.governs(room))
            .map(|rule| rule.enabled);
        // Only where a combat ruleset governs: a match is played there, and
        // another live room keeps its own answer.
        if let (Some(allies), Some(_)) = (roster.as_ref().and_then(|roster| roster.rules.friendly_fire), declared.in_room(room)) {
            resolved.friendly_fire = allies;
        }
        resolved
    };
    // Written only when the answer moves, so a reader can ask what changed.
    let of_no_room = resolve(ambition_platformer2d_world::scoped_rules::ActiveRoom::NoRoom);
    if current.as_deref() != Some(&of_no_room) {
        commands.insert_resource(of_no_room);
    }
    for (root, room, standing) in &roots {
        let tuning = ambition_combat::rules::RoomCombatTuning(resolve(rule_rooms.of(*room)));
        if standing != Some(&tuning) {
            commands.entity(root).insert(tuning);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_combat::rules::RoomCombatTuning;
    use ambition_platformer2d_world::scoped_rules::{DeclaredRules, RulesScope};
    use ambition_combat::strike_weight::StrikeWeightRules;
    use ambition_platformer2d_shared_tangle::lifecycle::{
        session_world_component, LiveRoomInstance, RoomInstanceRoot, SessionRoot, SessionScopeId,
    };
    use ambition_platformer2d_world::rooms::{RoomSet, RoomSpec};
    use bevy::ecs::system::RunSystemOnce as _;
    use bevy::prelude::{App, Update};

    fn room(id: &str, mode: Option<&str>) -> RoomSpec {
        let mut room = RoomSpec::new(
            id,
            ambition_platformer2d_core::World::new(
                id,
                ambition_platformer2d_core::Vec2::new(320.0, 240.0),
                ambition_platformer2d_core::Vec2::new(16.0, 16.0),
                Vec::new(),
            ),
        );
        room.metadata.mode = mode.map(str::to_owned);
        room
    }

    /// Two live rooms of two games hold two lines between light and heavy
    /// hits at once: Ambition's room is heavy at 3, Smash's at 12, and the
    /// rules of no room draw no line. When the rules were resolved from THE
    /// live room, both rooms held the rules of no room.
    #[test]
    fn two_live_rooms_of_two_games_hold_their_own_heavy_lines() {
        let mut app = App::new();
        let mut lines = DeclaredRules::<StrikeWeightRules>::default();
        lines.declare(RulesScope::UntaggedRooms, StrikeWeightRules::heavy_at(3));
        lines.declare(RulesScope::Mode("smash"), StrikeWeightRules::heavy_at(12));
        app.insert_resource(lines)
            .add_systems(Update, project_combat_rules);
        let world = app.world_mut();
        world.init_resource::<ambition_combat::feel::FeelTuning>();
        let slow = ambition_combat::feel::RoomFeel { bullet_time_scale: Some(0.5), ..Default::default() };
        world.get_resource_or_init::<DeclaredRules<_>>().declare(RulesScope::Mode("smash"), slow);
        ambition_platformer2d_world::game_look::state_game_look(world, RulesScope::Mode("smash"), Some(
            &ambition_platformer2d_world::game_look::GameLook {
                left_out: vec![ambition_platformer2d_world::game_look::EnginePart::Dialogue],
                ..Default::default()
            },
        ));
        app.world_mut().spawn((
            SessionRoot(SessionScopeId(1)),
            ambition_combat::targeting::ParticipantFriendlyFire {
                scope: RulesScope::UntaggedRooms, enabled: true,
            },
            RoomSet::from_parts_or_panic(
                "hall",
                vec![room("hall", None), room("stage", Some("smash"))],
                Vec::new(),
            ),
        ));
        ambition_platformer2d_world::rooms::seat_sole_live_room_by_id(app.world_mut(), "hall")
            .expect("the fixture set holds its room");
        let first = *ambition_platformer2d_shared_tangle::lifecycle::sole_live_room_component::<
            LiveRoomInstance,
        >(app.world())
        .expect("the hall is live");
        let stage = session_world_component::<RoomSet>(app.world())
            .and_then(|rooms| rooms.definition_by_id("stage"))
            .expect("the fixture set holds the stage");
        app.world_mut().spawn((RoomInstanceRoot, first.next(), stage));
        app.update();
        let world = app.world_mut();
        // The feel and the parts of the screen are of each room's game too.
        use ambition_platformer2d_world::game_look::{EnginePart, EngineParts};
        let (slow, drawn) = world
            .run_system_once(move |feels: ambition_combat::feel::Feels, parts: EngineParts| {
                let rooms = [first, first.next()];
                (rooms.map(|room| feels.in_room(Some(room)).bullet_time_scale), rooms.map(|room| parts.draws_in(EnginePart::Dialogue, room)))
            })
            .unwrap();
        assert_eq!((slow, drawn), ([0.125, 0.5], [true, false]));
        let mut rooms: Vec<(LiveRoomInstance, Option<StrikeWeightRules>)> = world
            .query::<(&LiveRoomInstance, &RoomCombatTuning)>()
            .iter(world)
            .map(|(room, tuning)| (*room, tuning.0.strike_weight))
            .collect();
        rooms.sort_by_key(|(room, _)| *room);
        let policies: Vec<_> = world.query::<(&LiveRoomInstance, &RoomCombatTuning)>()
            .iter(world).map(|(room, tuning)| (*room, tuning.0.damage_policy().participants)).collect();
        assert!(policies.contains(&(first, Some(true))));
        assert!(policies.contains(&(first.next(), None)));
        let roomless = world
            .resource::<ambition_combat::rules::ResolvedCombatTuning>()
            .strike_weight;
        assert_eq!(
            (rooms, roomless),
            (
                vec![
                    (first, Some(StrikeWeightRules::heavy_at(3))),
                    (first.next(), Some(StrikeWeightRules::heavy_at(12))),
                ],
                None,
            ),
            "(each live room's line, the line of no room)"
        );
    }
}
