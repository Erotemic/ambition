//! Scout's Ship of the Imagination: the menu's Use of its item brings the
//! ship out beside Scout in a burst of stars, and sends it away again. Scout
//! boards it and gets out of it as any mount (Interact), is inside it while
//! it flies, and flies it with the stick: up through the sky, across space,
//! at warp with its drive ([`crate::sky::warp`]). Inside it Scout has the ship's
//! controls and no others.
//!
//! What the ship is doing is the row that it holds ([`Posed`]), which rewinds
//! with it. One ship is out in a room at a time, and a ship that nobody took
//! along goes with its room.

use ambition_characters::summon::{SummonCalling, SummonRequest, SummonSpec};
use ambition_combat::extension::status::BodyStatuses;
use ambition_mount::MountSlot;
use ambition_platformer2d::characters::actor::{ActorFaction, CharacterForm};
use ambition_platformer2d::item_runtime::narrative::VehicleCalled;
use ambition_platformer2d_actor::body::direction::Posed;
use ambition_platformer2d_core::{self as ae, BodyKinematics};
use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance};
use ambition_platformer2d_world::rooms::LiveRoomDefinition;
use bevy::prelude::*;

/// The ship's character id, as its item names it.
pub const SHIP: &str = "scout_ship_of_the_imagination";
/// What a ship holds from birth until it begins to appear.
const ARRIVING: &str = "imagination_ship.arriving";
/// What a body holds from its use of the item until the ship answers. The menu
/// uses an item while play is paused, and the ship answers when play goes on:
/// a message would be gone by then.
const CALLED: &str = "imagination_ship.called";
/// Half of the ship's body.
pub(crate) const HALF: [f32; 2] = [104.0, 57.0];

/// The rows of its sheet that play once, and their ticks (frames times the
/// time of each, at 60 ticks each second).
const SUMMON: (&str, u64) = ("summon", 82);
const DISMISS: (&str, u64) = ("dismiss", 82);
const HATCH_OPEN: (&str, u64) = ("hatch_open", 35);
const HATCH_CLOSE: (&str, u64) = ("hatch_close", 35);
/// The row it loops while somebody flies it.
const FLIGHT: &str = "flight";

/// Where the ship may appear, from the body that calls it: in front of it,
/// behind it, over it. It takes the first that has room. Each is within a
/// hand's reach of the body (`ambition_mount::COMMANDEER_REACH`), so Interact
/// boards it from where the body stands.
fn places(at: ae::Vec2, facing: f32) -> [ae::Vec2; 4] {
    let ahead = if facing < 0.0 { -1.0 } else { 1.0 };
    [(ahead * 124.0, -37.0), (-ahead * 124.0, -37.0), (0.0, -91.0), (ahead * 124.0, -91.0)]
        .map(|(x, y)| at + ae::Vec2::new(x, y))
}

/// The item was used: the body holds its call.
fn call(called: On<VehicleCalled>, mut held: Query<&mut BodyStatuses>, mut commands: Commands) {
    if called.character != SHIP {
        return;
    }
    match held.get_mut(called.by) {
        Ok(statuses) if statuses.holds(CALLED) => {}
        Ok(mut statuses) => statuses.0.push(CALLED.into()),
        Err(_) => {
            commands.entity(called.by).insert(BodyStatuses(vec![CALLED.into()]));
        }
    }
}

/// Answer each call: bring the ship out, or send it away.
fn answer_calls(
    tick: Option<Res<ambition_time::SimTick>>,
    mut callers: Query<(Entity, &BodyKinematics, &InRoomInstance, &mut BodyStatuses)>,
    ships: Query<(Entity, &CharacterForm, &InRoomInstance, Option<&MountSlot>)>,
    rooms: Query<(&LiveRoomInstance, &LiveRoomDefinition)>,
    mut summons: MessageWriter<SummonRequest>,
    mut commands: Commands,
) {
    for (caller, body, room, mut statuses) in &mut callers {
        if !statuses.holds(CALLED) {
            continue;
        }
        statuses.0.retain(|held| held != CALLED);
        if let Some((ship, _, _, slot)) = ships.iter().find(|(_, form, at, _)| form.id() == SHIP && at.0 == room.0) {
            // Somebody is in it: it stays.
            if slot.is_none_or(|slot| slot.rider.is_none()) {
                let since = tick.as_ref().map_or(0, |tick| tick.0);
                commands.entity(ship).insert(Posed { row: DISMISS.0.into(), since, looping: false, during_hold: false });
            }
            continue;
        }
        let Some((_, definition)) = rooms.iter().find(|(live, _)| **live == room.0) else { continue };
        let world = &definition.spec().world;
        let fits = |at: &ae::Vec2| ambition_platformer2d_world::rooms::body_fits(world, *at, ae::Vec2::from(HALF) * 2.0);
        let Some(pos) = places(body.pos, body.facing).into_iter().find(fits) else {
            info!("no room for the ship at {:?}", body.pos);
            continue;
        };
        summons.write(SummonRequest {
            owner: caller,
            reply: None,
            spec: SummonSpec {
                id: SHIP.into(),
                pos,
                half_size: HALF.into(),
                character_id: SHIP.into(),
                encounter_id: SHIP.into(),
                faction: ActorFaction::Neutral,
                calling: SummonCalling::Fight,
                ridden_by_summoner: None,
                health: None,
                keeps_contact_damage: false,
                holds: vec![ARRIVING.into()],
            },
        });
    }
}

/// The row a ship holds next, from the one it holds, for how long it has, and
/// whether somebody is in it. `None`: it goes.
fn next_row(row: Option<&str>, held: u64, ridden: bool) -> Option<Option<&'static str>> {
    let playing = |(name, ticks): (&str, u64)| row == Some(name) && held < ticks;
    let ended = |(name, ticks): (&str, u64)| row == Some(name) && held >= ticks;
    if ended(DISMISS) {
        return None;
    }
    Some(if playing(DISMISS) {
        Some(DISMISS.0)
    } else if playing(SUMMON) {
        Some(SUMMON.0)
    } else if ridden {
        Some(if row == Some(FLIGHT) || ended(HATCH_CLOSE) { FLIGHT } else { HATCH_CLOSE.0 })
    } else if row == Some(FLIGHT) || row == Some(HATCH_CLOSE.0) || playing(HATCH_OPEN) {
        Some(HATCH_OPEN.0)
    } else {
        None
    })
}

/// Play what the ship does: it appears, it shuts its hatch on its pilot, it
/// flies, it opens again, it goes.
#[allow(clippy::type_complexity)]
fn play_the_ship(
    tick: Option<Res<ambition_time::SimTick>>,
    mut ships: Query<(Entity, &CharacterForm, Option<&MountSlot>, Option<&Posed>, Option<&mut BodyStatuses>)>,
    mut commands: Commands,
) {
    let now = tick.map_or(0, |tick| tick.0);
    for (ship, form, slot, posed, statuses) in &mut ships {
        if form.id() != SHIP {
            continue;
        }
        let pose = |row: &str| Posed { row: row.into(), since: now, looping: row == FLIGHT, during_hold: false };
        if let Some(mut statuses) = statuses.filter(|statuses| statuses.holds(ARRIVING)) {
            statuses.0.retain(|held| held != ARRIVING);
            commands.entity(ship).insert(pose(SUMMON.0));
            continue;
        }
        let ridden = slot.is_some_and(|slot| slot.rider.is_some());
        let row = posed.map(|posed| posed.row.as_str());
        let held = posed.map_or(0, |posed| now.saturating_sub(posed.since));
        match next_row(row, held, ridden) {
            None => commands.entity(ship).despawn(),
            Some(next) if next == row => {}
            Some(Some(next)) => {
                commands.entity(ship).insert(pose(next));
            }
            Some(None) => {
                commands.entity(ship).remove::<Posed>();
            }
        }
    }
}

pub(crate) fn install(app: &mut App) {
    use ambition_platformer2d_shared_tangle::schedule::{GameplayGated, SimScheduleExt};
    let sim = app.sim_schedule();
    app.add_observer(call);
    app.add_systems(sim, (answer_calls, play_the_ship).chain().in_set(GameplayGated));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// From its first tick to its last, with one flight between.
    #[test]
    fn it_appears_is_flown_and_goes() {
        let (mut row, mut since) = (Some(SUMMON.0), 0);
        let mut seen = vec![SUMMON.0];
        for now in 1..1000u64 {
            if now == 500 {
                (row, since) = (Some(DISMISS.0), now);
                seen.push(DISMISS.0);
            }
            let ridden = (100..300).contains(&now);
            let Some(next) = next_row(row, now - since, ridden) else {
                assert_eq!(seen, ["summon", "hatch_close", "flight", "hatch_open", "dismiss"]);
                assert_eq!(now, 500 + DISMISS.1);
                return;
            };
            if next != row {
                (row, since) = (next, now);
                seen.extend(next);
            }
        }
        panic!("it never goes: {seen:?}");
    }
}
