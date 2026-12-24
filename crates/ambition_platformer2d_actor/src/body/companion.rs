//! The company of a leader: a body that follows another (`actor.follow`)
//! helps it.
//!
//! - The leader and its followers are one side: their strikes pass one
//!   another ([`keep_companies`]).
//! - A follower joins its leader's fight in any room, and takes the foe that
//!   fights its leader before a nearer one (`body/rally.rs`).
//! - A follower that is hurt badly leaves the fight ([`spent`]) and mends
//!   while nothing fights it ([`mend_followers`]). It fights again when it is
//!   [`fit`].

use std::collections::BTreeMap;

use ambition_characters::actor::BodyHealth;
use ambition_combat::components::{ActorAggression, ActorDisposition};
use ambition_combat::targeting::MatchTeam;
use ambition_platformer2d_shared_tangle::sim_id::SimId;
use bevy::prelude::*;

use super::follow::followed;
use super::journey::{Journey, JourneyOutcome};

/// The prefix of a company's side.
const COMPANY: &str = "company:";

/// Ticks for a follower at rest to mend one health (2 s at 60 Hz).
const MEND_TICKS: u64 = 120;

/// The leader that a journey follows now.
pub(crate) fn leader_of(journey: &Journey) -> Option<&str> {
    (journey.outcome == JourneyOutcome::Pending).then(|| followed(&journey.place)).flatten()
}

/// Too hurt to go on with a fight: a quarter of its health or less.
pub(crate) fn spent(health: &BodyHealth) -> bool {
    health.current() * 4 <= health.max()
}

/// Well enough to join a fight: half of its health.
pub(crate) fn fit(health: &BodyHealth) -> bool {
    health.current() * 2 >= health.max()
}

/// Put each leader and its followers on one side while the follow lasts. A
/// body that a match or a scene gave a side keeps that side. (sim)
pub(crate) fn keep_companies(
    mut commands: Commands,
    followers: Query<(Entity, &Journey)>,
    bodies: Query<(Entity, &SimId)>,
    sides: Query<(Entity, &MatchTeam)>,
) {
    let mut company: BTreeMap<Entity, String> = BTreeMap::new();
    for (follower, journey) in &followers {
        let Some(leader) = leader_of(journey) else { continue };
        let Some((leader_body, _)) = bodies.iter().find(|(_, id)| id.as_str() == leader) else { continue };
        let side = format!("{COMPANY}{leader}");
        company.insert(follower, side.clone());
        company.insert(leader_body, side);
    }
    for (body, side) in &sides {
        match company.remove(&body) {
            // Its own side already, or one that another owner gave it.
            Some(wanted) if side.as_str() == wanted || !side.as_str().starts_with(COMPANY) => {}
            Some(wanted) => {
                commands.entity(body).insert(MatchTeam::new(wanted));
            }
            None if side.as_str().starts_with(COMPANY) => {
                commands.entity(body).remove::<MatchTeam>();
            }
            None => {}
        }
    }
    for (body, side) in company {
        commands.entity(body).insert(MatchTeam::new(side));
    }
}

/// A company exists, or its side is still on a body.
pub(crate) fn a_company_stands(followers: Query<&Journey>, sides: Query<&MatchTeam>) -> bool {
    followers.iter().any(|journey| leader_of(journey).is_some())
        || sides.iter().any(|side| side.as_str().starts_with(COMPANY))
}

/// A follower at rest mends, one health at a time. (sim)
pub(crate) fn mend_followers(
    tick: Option<Res<ambition_time::SimTick>>,
    mut followers: Query<(&Journey, &ActorDisposition, &ActorAggression, &mut BodyHealth)>,
) {
    if !tick.is_some_and(|tick| tick.0 % MEND_TICKS == 0) {
        return;
    }
    for (journey, disposition, aggression, mut health) in &mut followers {
        let resting = disposition.is_peaceful() && aggression.grudge.is_none();
        if resting && health.alive() && health.current() < health.max() && leader_of(journey).is_some() {
            health.heal(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::body::follow::follow_place;
    use ambition_characters::actor::Health;

    fn company() -> (App, Entity, Entity) {
        let mut app = App::new();
        app.add_systems(Update, keep_companies);
        let leader = app.world_mut().spawn(SimId::placement("scout")).id();
        let place = follow_place(&SimId::placement("scout"));
        let follower = app.world_mut().spawn((SimId::placement("bob"), Journey::to("road", place, "walks"))).id();
        (app, leader, follower)
    }

    #[test]
    fn a_leader_and_a_follower_are_one_side_while_the_follow_lasts() {
        let (mut app, leader, follower) = company();
        app.update();
        let side = app.world().get::<MatchTeam>(leader).cloned();
        assert!(side.is_some() && side == app.world().get::<MatchTeam>(follower).cloned());
        app.world_mut().entity_mut(follower).remove::<Journey>();
        app.update();
        assert!(app.world().get::<MatchTeam>(leader).is_none() && app.world().get::<MatchTeam>(follower).is_none());
    }

    #[test]
    fn a_side_that_a_match_gave_stays() {
        let (mut app, leader, _) = company();
        app.world_mut().entity_mut(leader).insert(MatchTeam::new("blue"));
        app.update();
        assert_eq!(app.world().get::<MatchTeam>(leader), Some(&MatchTeam::new("blue")));
    }

    #[test]
    fn a_spent_body_rests_until_it_is_fit() {
        let at = |current| {
            let mut health = BodyHealth::new(Health::new(10));
            health.damage(10 - current);
            health
        };
        assert!(spent(&at(2)) && !fit(&at(2)));
        assert!(!spent(&at(3)) && !fit(&at(4)), "between the two, it goes on with what it does");
        assert!(fit(&at(5)));
    }
}
