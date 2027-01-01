//! A body that leads a player keeps the player's pace.
//!
//! The other half of a follow ([`super::follow`]). A body leads when it goes
//! somewhere and a player goes the same way close behind it. While it leads it
//! keeps a small lead at the player's speed, goes a little faster than the player
//! can when the player comes near, and waits when the player falls behind. If the
//! player does not come it goes on: nobody's day stops for a player who went
//! elsewhere. A guide ([`super::journey::Journey::guides`]) leads from the start and
//! waits for as long as the player is in its room.
//!
//! [`keep_the_lead`] decides, before the navigation advisor. The advisor tells
//! the pace to the brain, and the stride to the step.

use bevy::prelude::*;

use ambition_characters::actor::BodyHealth;
use ambition_characters::brain::Brain;
use ambition_characters::control::{brain_binding::BrainBinding, CommandedMove, ControlHolds, DrivingParticipant};
use ambition_platformer2d_core as ae;
use ambition_platformer2d_shared_tangle::{
    frame_env::ResolvedMotionFrame,
    lifecycle::{LiveRoomInstance, LiveRooms, RoomFreeze, SceneHold},
    markers::PlayerEntity,
    sim_id::SimId,
};

use super::direction::Leaving;
use super::follow::followed;
use super::journey::{Journey, JourneyOutcome};
use super::visit::{Visit, VisitOutcome, VisitOwner};

/// Minimum clearance for a companion (px).
const LEAD: f32 = 130.0;
/// Farther ahead than this it stops and turns to the player (px).
const WAIT_AT: f32 = 300.0;
/// It goes on when the player is this near (px).
const GO_AT: f32 = 180.0;
/// A player this near behind it, who goes the same way for [`NOTICED_TICKS`], is led (px).
const NOTICED: f32 = 240.0;
const NOTICED_TICKS: u32 = 20;
/// It waits this long, and then goes on and does not wait again for [`GOES_ON_TICKS`].
const WAIT_TICKS: u32 = 480;
const GOES_ON_TICKS: u32 = 1200;
/// It stops leading a player this far away (px), or one who goes the other way for [`LOST_TICKS`].
const LOST: f32 = 600.0;
const LOST_TICKS: u32 = 120;
/// How much faster than the player's top speed it can go.
const AHEAD: f32 = 1.15;
/// The pace that a px of missing lead adds (1/s).
const CLOSING: f32 = 2.0;
/// The most that a body with short legs goes over its own top speed.
const STRIDE_MAX: f32 = 1.75;
/// Slower than this is no direction (px/s).
const GOES: f32 = 20.0;
/// This near its door, a body is at the door (px).
const AT_DOOR: f32 = 96.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeadPhase {
    /// The player goes the same way behind it. It does not lead yet.
    Noticed,
    Leads,
    /// It stands and looks at the player.
    Waits,
    /// The player did not come: it goes at its own pace.
    GoesOn,
}

/// What a body does about the player behind it. Rollback state.
#[derive(Component, Clone, Debug, PartialEq)]
pub struct Leading {
    pub player: SimId,
    pub phase: LeadPhase,
    /// Ticks of this phase; while it leads, ticks that the player goes the other way.
    pub ticks: u32,
    /// Its pace now (px/s), while it leads.
    pub pace: Option<f32>,
    /// How much longer than its own its steps are now, at least 1.
    pub stride: f32,
    /// Where the player is.
    pub player_at: ae::Vec2,
}

impl Leading {
    fn of(player: &SimId, phase: LeadPhase, player_at: ae::Vec2) -> Self {
        Self { player: player.clone(), phase, ticks: 0, pace: None, stride: 1.0, player_at }
    }

    pub fn waits(&self) -> bool {
        self.phase == LeadPhase::Waits
    }

    pub fn probe(&self) -> u64 {
        let named = ae::snapshot::checksum_bytes(self.player.as_str().as_bytes());
        let numbers = [self.pace.unwrap_or(-1.0), self.stride, self.player_at.x, self.player_at.y];
        numbers.iter().fold(named ^ (self.phase as u64) << 40 ^ u64::from(self.ticks), |sum, number| {
            ae::navigation::mix(sum ^ u64::from(number.to_bits()))
        })
    }
}

/// A party member takes its pace from a companion or catches up with the group.
#[derive(Component, Clone, Debug, PartialEq)]
pub struct Company {
    pub player: SimId,
    pub slot: u8,
    pub catching: bool,
}

impl Company {
    const SPACING: f32 = 56.0;

    pub fn lead_for(slot: usize) -> f32 { 80.0 + Self::SPACING * slot as f32 }

    pub fn lead(&self) -> f32 { Self::lead_for(usize::from(self.slot)) }

    // When all members run at the limit, their places relative to the
    // companion cannot separate them. Leave room for each slot ahead.
    fn shortfall(&self, other: &Company, ahead: f32) -> f32 {
        if other.slot <= self.slot || ahead < -Self::SPACING {
            return 0.0;
        }
        (other.lead() - self.lead() - ahead).max(0.0)
    }

    // A member behind the companion needs the full catch-up pace
    // to open a gap without leaving the rear behind.
    fn stride_limit(&self, gap: f32) -> f32 {
        if !self.catching && gap < 0.0 { STRIDE_MAX } else { 1.5 }
    }

    fn road_speed(&self, want: f32, walk: f32, shortfall: f32) -> f32 {
        (want - CLOSING * shortfall).max(walk * 0.5)
    }

    fn waits(&self, gap: f32) -> bool {
        !self.catching && gap >= self.lead() + 480.0
    }

    fn speed(&self, see: Sight, walk: f32, top: f32) -> f32 {
        let excess = see.gap - self.lead();
        if self.catching { return walk * 1.35; }
        if excess >= 300.0 { return walk * 0.5; }
        let limit = if see.gap < 0.0 { 1.35 } else { AHEAD };
        (see.player_speed - CLOSING * excess).max(walk).min((limit * top).max(walk))
    }
}

/// The two bodies along the heading of the one that leads.
#[derive(Clone, Copy, Debug)]
struct Sight {
    /// How far the body is ahead of the player; negative when the player is ahead.
    gap: f32,
    distance: f32,
    /// The player's speed along the heading.
    player_speed: f32,
    moves: bool,
    at_door: bool,
}

/// The next state of a body that a player is behind, or `None` when it leads nobody.
fn next(now: Option<&Leading>, player: &SimId, player_at: ae::Vec2, see: Sight, guides: bool) -> Option<Leading> {
    let Some(now) = now.filter(|now| now.player == *player) else {
        let phase = if guides { LeadPhase::Leads } else { LeadPhase::Noticed };
        return (guides || keeps_company(see)).then(|| Leading::of(player, phase, player_at));
    };
    let to = |phase| Some(Leading::of(player, phase, player_at));
    let stay = |ticks| Some(Leading { ticks, player_at, ..now.clone() });
    if see.distance > LOST && !guides {
        return None;
    }
    match now.phase {
        LeadPhase::Noticed if !keeps_company(see) => None,
        LeadPhase::Noticed if now.ticks + 1 >= NOTICED_TICKS => to(LeadPhase::Leads),
        LeadPhase::Noticed => stay(now.ticks + 1),
        LeadPhase::Leads => {
            let away = if see.player_speed < -GOES { now.ticks + 1 } else { 0 };
            if away >= LOST_TICKS && !guides {
                return None;
            }
            // A player who turned back is not one who fell behind.
            let too_far = away == 0 && if see.at_door { see.distance > GO_AT } else { see.gap > 0.0 && see.distance > WAIT_AT };
            if too_far { to(LeadPhase::Waits) } else { stay(away) }
        }
        LeadPhase::Waits if see.distance < GO_AT || see.gap < 0.0 => to(LeadPhase::Leads),
        LeadPhase::Waits if now.ticks + 1 >= WAIT_TICKS && !guides => to(LeadPhase::GoesOn),
        LeadPhase::Waits => stay(now.ticks.saturating_add(1)),
        LeadPhase::GoesOn if see.distance < GO_AT => to(LeadPhase::Leads),
        LeadPhase::GoesOn if now.ticks + 1 >= GOES_ON_TICKS => None,
        LeadPhase::GoesOn => stay(now.ticks + 1),
    }
}

fn keeps_company(see: Sight) -> bool {
    // Two bodies can leave a door in the opposite order. They can
    // resume the walk if they still move together at close range.
    see.moves && see.player_speed > GOES
        && see.distance < if see.gap > 0.0 { NOTICED } else { GO_AT }
}

/// The pace of a body that leads: the player's speed and what the lead misses,
/// and a little over the player's top speed at most. It strolls ahead of a
/// player who goes slowly, and walks on from one who stands, to where it waits.
fn pace(see: Sight, walk: f32, player_top: f32) -> f32 {
    let slowest = if see.player_speed > GOES { walk.min(0.5 * see.player_speed) } else { walk };
    // Leave time to brake and take off when a runner follows.
    let gap = LEAD.max(0.7 * see.player_speed).min(NOTICED);
    (see.player_speed.max(0.0) + CLOSING * (gap - see.gap)).max(slowest).min((AHEAD * player_top).max(walk))
}

/// Say for each body that goes somewhere if it leads a player, and how fast.
/// A resident on its own rounds does not: it is not going anywhere with you.
#[allow(clippy::type_complexity)]
pub fn keep_the_lead(
    mut commands: Commands,
    rooms: LiveRooms,
    freeze: RoomFreeze,
    holds: Query<(&LiveRoomInstance, &SceneHold)>,
    mut bodies: Query<
        (
            Entity,
            &ae::BodyKinematics,
            &ae::BodyGroundState,
            &ae::movement::MotionModel,
            &ResolvedMotionFrame,
            &Brain,
            &BodyHealth,
            Option<&Visit>,
            Option<&Journey>,
            Option<&Leaving>,
            Option<&BrainBinding>,
            Option<&mut Leading>,
            Option<&Company>,
        ),
        (
            Without<DrivingParticipant>,
            Without<ControlHolds>,
            Without<CommandedMove>,
            Or<(With<Visit>, With<Journey>, With<Leading>)>,
        ),
    >,
    players: Query<(Entity, &SimId, &ae::BodyKinematics, &ae::movement::MotionModel), With<PlayerEntity>>,
    party: Query<(Entity, &Company, &ae::BodyKinematics, &Journey)>,
    travelers: Query<(Entity, &SimId, &ae::BodyKinematics, &ae::movement::MotionModel)>,
) {
    for (body, at, ground, model, frame, brain, health, visit, journey, leaving, binding, leading, company) in &mut bodies {
        if freeze.scale_of(body) <= 0.0 {
            continue;
        }
        let journey = journey.filter(|journey| journey.outcome == JourneyOutcome::Pending);
        let guides = journey.is_some_and(|journey| journey.guides);
        let goes = visit.filter(|visit| {
            visit.outcome == VisitOutcome::Pending
                && visit.reply.is_none()
                && !matches!(visit.owner, VisitOwner::Life { .. })
        });
        let room = rooms.of(body);
        let goes = goes.filter(|_| {
            !holds.iter().any(|(at, hold)| hold.0 && Some(*at) == room)
                && health.alive()
                && !binding.is_some_and(BrainBinding::is_provoked)
                && !journey.is_some_and(|journey| followed(&journey.place).is_some() || (journey.commitment.is_some() && company.is_none()))
        });
        let next = goes.and_then(|visit| {
            let side = frame.get().side();
            let own = at.vel.dot(side);
            let heading = if own.abs() > GOES { own.signum() } else { (visit.place - at.pos).dot(side).signum() };
            let (_, player, there, player_model) = if let Some(c) = company {
                travelers.iter().find(|(other, id, ..)| c.player == **id && rooms.of(*other) == room)
            } else {
                players.iter().filter(|(player, ..)| rooms.of(*player) == room).min_by(|a, b| {
                    a.2.pos.distance_squared(at.pos).total_cmp(&b.2.pos.distance_squared(at.pos)).then_with(|| a.1.cmp(b.1))
                })
            }?;
            let see = Sight {
                gap: heading * (at.pos - there.pos).dot(side),
                distance: at.pos.distance(there.pos),
                player_speed: heading * there.vel.dot(side),
                moves: own.abs() > GOES,
                at_door: leaving.is_some() && at.pos.distance(visit.place) < AT_DOOR,
            };
            let mut next = if let Some(company) = company {
                let hurt = health.current() <= health.max() / 2;
                let waits = company.waits(see.gap) || (hurt && !company.catching && see.gap >= 40.0);
                Leading::of(player, if waits { LeadPhase::Waits } else { LeadPhase::Leads }, there.pos)
            } else {
                next(leading.as_deref(), player, there.pos, see, guides)?
            };
            // Between two legs, on the ground: a jump is not cut short.
            if next.waits() && !ground.on_ground {
                next.phase = LeadPhase::Leads;
            }
            next.stride = 1.0;
            next.pace = (next.phase == LeadPhase::Leads).then(|| {
                let own_top = model.unboosted_top_speed() * at.material.scale();
                let walk = brain.travel_pace().unwrap_or(own_top).min(own_top);
                let top = player_model.unboosted_top_speed() * there.material.scale();
                // A solo guide needs clear space to brake and start a jump.
                // A party uses the centers of its assigned places.
                let mut want = if let Some(c) = company {
                    c.speed(see, walk, top)
                } else {
                    let clearance = see.gap - 0.5 * (at.size().x + there.size().x);
                    pace(Sight { gap: clearance, ..see }, walk, top)
                };
                // Keep one body width and the stopping distance before a jump or a stop.
                let approach = at.size().x + model.ground_coast_distance(want);
                let far_to_walk = brain.leg_approach(side).is_some_and(|end| (end - at.pos).dot(side).abs() > approach);
                if far_to_walk && ground.on_ground && own_top > 0.0 {
                    let limit = company.map_or(STRIDE_MAX, |c| c.stride_limit(see.gap));
                    if let (Some(c), Some(trip)) = (company.filter(|c| !c.catching), journey) {
                        let shortfall = party.iter().filter_map(|(other, member, kin, road)| {
                            if member.catching || road.commitment != trip.commitment || rooms.of(other) != room {
                                return None;
                            }
                            let offset = kin.pos - at.pos;
                            // Bodies on separate floors can pass one another.
                            if offset.dot(frame.down()).abs() > at.size().y.max(kin.size().y) {
                                return None;
                            }
                            Some(c.shortfall(member, heading * offset.dot(side)))
                        }).fold(0.0_f32, f32::max);
                        want = c.road_speed(want.min(own_top * limit), walk, shortfall);
                    }
                    next.stride = (want / own_top).clamp(1.0, limit);
                }
                // The stick can ask for at most the full run. The stride
                // supplies the extra speed and ends before a maneuver.
                (want / next.stride).min(own_top)
            });
            Some(next)
        });
        match (next, leading) {
            (Some(next), Some(mut leading)) => {
                leading.set_if_neq(next);
            }
            (Some(next), None) => {
                commands.entity(body).insert(next);
            }
            (None, Some(_)) => {
                commands.entity(body).remove::<Leading>();
            }
            (None, None) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    /// A leader that starts 150 px ahead of the player on a flat floor, both to the right.
    struct Walk {
        leader: f32,
        player: f32,
        top: f32,
        leading: Option<Leading>,
        guides: bool,
    }

    impl Walk {
        fn new(top: f32) -> Self {
            Self { leader: 150.0, player: 0.0, top, leading: None, guides: false }
        }

        /// One tick with the player at this speed. The speed of the leader.
        fn tick(&mut self, player_speed: f32) -> f32 {
            let see = Sight {
                gap: self.leader - self.player,
                distance: (self.leader - self.player).abs(),
                player_speed,
                moves: self.leading.as_ref().is_none_or(|leading| !leading.waits()),
                at_door: false,
            };
            let id = SimId::placement("player");
            self.leading = next(self.leading.as_ref(), &id, ae::Vec2::new(self.player, 0.0), see, self.guides);
            let speed = match self.leading.as_ref().map(|leading| leading.phase) {
                Some(LeadPhase::Waits) => 0.0,
                Some(LeadPhase::Leads) => pace(see, 150.0, 200.0).min(self.top * STRIDE_MAX),
                _ => 150.0,
            };
            self.leader += speed * DT;
            self.player += player_speed * DT;
            speed
        }

        fn gap(&self) -> f32 {
            self.leader - self.player
        }

        fn phase(&self) -> Option<LeadPhase> {
            self.leading.as_ref().map(|leading| leading.phase)
        }
    }

    #[test]
    fn the_party_keeps_separate_places_then_waits_for_its_companion() {
        let party: Vec<_> = (0..5).map(|slot| Company {
            player: SimId::player_slot(0), slot, catching: false,
        }).collect();
        let mut gaps: Vec<_> = party.iter().map(|c| c.lead() - 70.0).collect();
        for tick in 0..1200 {
            let player_speed = if tick < 600 { 270.0 } else { 0.0 };
            for (c, gap) in party.iter().zip(&mut gaps) {
                let see = Sight { gap: *gap, distance: gap.abs(), player_speed, moves: true, at_door: false };
                let speed = if c.waits(*gap) { 0.0 } else { c.speed(see, 150.0, 270.0).min(210.0 * 1.5) };
                *gap += (speed - player_speed) * DT;
                if (120..600).contains(&tick) {
                    assert!(*gap > 0.0 && (*gap - c.lead()).abs() < 60.0);
                }
            }
            assert!(gaps.windows(2).all(|pair| pair[1] - pair[0] >= 30.0));
        }
        let mut rear = -600.0;
        for _ in 0..480 {
            let see = Sight { gap: rear, distance: rear.abs(), player_speed: 0.0, moves: true, at_door: false };
            rear += party[0].speed(see, 150.0, 270.0).min(315.0) * DT;
            if rear >= party[0].lead() { break; }
        }
        assert!(rear >= party[0].lead());
        for (c, gap) in party.iter().zip(gaps) {
            assert!(c.waits(gap) && gap <= c.lead() + 480.0 + 75.0 * DT);
        }
    }

    #[test]
    fn a_party_that_lands_together_spreads_out_while_it_catches_up() {
        let party: Vec<_> = (0..5).map(|slot| Company {
            player: SimId::player_slot(0), slot, catching: false,
        }).collect();
        let mut gaps = [-300.0_f32; 5];
        for _ in 0..120 {
            let start = gaps;
            for (i, c) in party.iter().enumerate() {
                let see = Sight { gap: start[i], distance: start[i].abs(), player_speed: 270.0, moves: true, at_door: false };
                let shortfall = party.iter().zip(start).map(|(other, at)| c.shortfall(other, at - start[i]))
                    .fold(0.0_f32, f32::max);
                let speed = c.road_speed(c.speed(see, 150.0, 270.0).min(210.0 * c.stride_limit(see.gap)), 150.0, shortfall);
                gaps[i] += (speed - see.player_speed) * DT;
            }
        }
        assert!(gaps.windows(2).all(|pair| pair[1] - pair[0] >= 30.0), "{gaps:?}");
        assert!(gaps[4] > -150.0, "{gaps:?}");
    }

    #[test]
    fn a_player_who_runs_stays_a_little_behind() {
        for top in [120.0f32, 200.0] {
            let mut walk = Walk::new(top);
            let mut ahead = 0;
            for n in 0..900 {
                walk.tick(200.0);
                ahead += u32::from(walk.gap() < 0.0);
                // A body with the shortest legs keeps in front as far as its stride goes.
                if n > 180 && top == 200.0 {
                    assert!((90.0..170.0).contains(&walk.gap()), "tick {n}: {}", walk.gap());
                }
            }
            assert!(top < 200.0 || ahead == 0, "{ahead} ticks with the player in front");
        }
    }

    #[test]
    fn a_player_who_stands_is_waited_for_and_then_left() {
        let mut walk = Walk::new(200.0);
        (0..120).for_each(|_| { walk.tick(200.0); });
        let mut waited = 0;
        while walk.phase() != Some(LeadPhase::GoesOn) {
            waited += u32::from(walk.tick(0.0) == 0.0);
            assert!(waited <= WAIT_TICKS, "it waits for ever");
        }
        assert!((280.0..340.0).contains(&walk.gap()), "{}", walk.gap());
        assert_eq!(waited, WAIT_TICKS);
        (0..240).for_each(|_| assert_eq!(walk.tick(0.0), 150.0, "it goes on at its own pace"));
    }

    #[test]
    fn a_guide_waits_for_as_long_as_it_takes() {
        let mut walk = Walk::new(200.0);
        walk.guides = true;
        (0..7200).for_each(|_| { walk.tick(0.0); });
        assert_eq!(walk.phase(), Some(LeadPhase::Waits));
        (0..120).for_each(|_| { walk.tick(200.0); });
        assert_eq!(walk.phase(), Some(LeadPhase::Leads));
    }

    #[test]
    fn a_player_who_turns_back_is_led_no_more() {
        let mut walk = Walk::new(200.0);
        (0..120).for_each(|_| { walk.tick(200.0); });
        assert_eq!(walk.phase(), Some(LeadPhase::Leads));
        (0..LOST_TICKS + 1).for_each(|_| { walk.tick(-60.0); });
        assert_eq!(walk.phase(), None);
    }

    #[test]
    fn a_player_who_walks_sees_no_stop_and_go() {
        let mut walk = Walk::new(200.0);
        (0..120).for_each(|_| { walk.tick(200.0); });
        for n in 0..1800 {
            assert!(walk.tick(100.0) > 0.0, "tick {n}: it stops at {}", walk.gap());
        }
    }
}
