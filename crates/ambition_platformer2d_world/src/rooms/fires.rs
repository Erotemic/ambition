//! Fires: what scenes did to the fires of a live room.
//!
//! Which prop burns, where, and with what look is authored presentation
//! (`ignition_looks`). How strongly it burns now is state on its room's root
//! ([`RoomFires`]), so a rewind of the room lights again the fire that was
//! lit. The renderer reads the level and the look for each name.
//!
//! The clocks are the room's: a held room holds its fires.

use super::set_pieces::Motion;

/// The highest level: a roaring fire.
pub const MAX_FIRE_LEVEL: f32 = 2.0;
/// The share of a flare that is its rise.
const FLARE_RISE: f32 = 0.18;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Flare {
    peak: f32,
    seconds: f32,
    elapsed: f32,
}

impl Flare {
    /// How much of the flare shows now, 0 to 1.
    fn share(&self) -> f32 {
        if self.elapsed >= self.seconds {
            return 0.0;
        }
        let t = self.elapsed / self.seconds;
        if t < FLARE_RISE {
            t / FLARE_RISE
        } else {
            let left = 1.0 - (t - FLARE_RISE) / (1.0 - FLARE_RISE);
            left * left
        }
    }
}

/// The fires of the props of one name in a live room.
#[derive(Clone, Debug, PartialEq)]
pub struct RoomFire {
    /// The prop name. All props with this name in the room burn together.
    pub name: String,
    /// 0 is out, 1 is the authored fire, 2 roars.
    level: Motion<1>,
    flare: Flare,
    /// The look a scene gave it, by its name. `None` is the authored look.
    pub look: Option<String>,
}

impl RoomFire {
    /// The level now.
    pub fn level(&self) -> f32 {
        let level = self.level.sample()[0];
        let share = self.flare.share();
        (level + (self.flare.peak - level) * share).clamp(0.0, MAX_FIRE_LEVEL)
    }

    /// Whether it burns when its change is done.
    pub fn lit(&self) -> bool {
        self.level.to[0] > 0.0
    }

    /// Burn at `to` after `seconds`, from the level now.
    pub fn set(&mut self, to: f32, seconds: f32) {
        self.level.start([self.level()], [to.clamp(0.0, MAX_FIRE_LEVEL)], seconds);
        self.flare = Flare::default();
    }

    /// Leap to `peak`, and settle in `seconds` at the level it had.
    pub fn flare(&mut self, peak: f32, seconds: f32) {
        self.flare = Flare { peak: peak.clamp(0.0, MAX_FIRE_LEVEL), seconds: seconds.max(0.0), elapsed: 0.0 };
    }

    fn changing(&self) -> bool {
        self.level.moving() || self.flare.elapsed < self.flare.seconds
    }

    fn advance(&mut self, dt: f32) {
        self.level.advance(dt);
        self.flare.elapsed = (self.flare.elapsed + dt).min(self.flare.seconds);
    }
}

/// The fires of one live room that a scene changed, on its root, by name.
#[derive(bevy_ecs::component::Component, Clone, Debug, Default, PartialEq)]
pub struct RoomFires(Vec<RoomFire>);

impl RoomFires {
    /// The fire of `name`. One that no scene changed yet starts at `authored`.
    pub fn fire_mut(&mut self, name: &str, authored: f32) -> &mut RoomFire {
        let at = match self.0.binary_search_by(|fire| fire.name.as_str().cmp(name)) {
            Ok(at) => at,
            Err(at) => {
                let mut level = Motion::default();
                level.start([authored], [authored], 0.0);
                self.0.insert(at, RoomFire { name: name.into(), level, flare: Flare::default(), look: None });
                at
            }
        };
        &mut self.0[at]
    }

    pub fn get(&self, name: &str) -> Option<&RoomFire> {
        self.0.binary_search_by(|fire| fire.name.as_str().cmp(name)).ok().map(|at| &self.0[at])
    }

    /// One number for the rollback probe.
    pub fn probe(&self) -> u64 {
        use ambition_platformer2d_core::snapshot::{checksum_bytes, put_str};
        let mut bytes = Vec::new();
        for fire in &self.0 {
            put_str(&mut bytes, &fire.name);
            put_str(&mut bytes, fire.look.as_deref().unwrap_or(""));
            for value in fire.level.values().chain([fire.flare.peak, fire.flare.seconds, fire.flare.elapsed]) {
                bytes.extend_from_slice(&value.to_bits().to_le_bytes());
            }
        }
        checksum_bytes(&bytes)
    }
}

/// Advance each live room's fires by its own pace.
pub fn advance_room_fires(
    time: bevy_ecs::system::Res<ambition_time::WorldTime>,
    freeze: ambition_platformer2d_shared_tangle::lifecycle::RoomFreeze,
    mut rooms: bevy_ecs::system::Query<
        (&super::LiveRoomInstance, &mut RoomFires),
        bevy_ecs::query::With<ambition_platformer2d_shared_tangle::lifecycle::RoomInstanceRoot>,
    >,
) {
    for (room, mut fires) in &mut rooms {
        let dt = time.sim_dt() * freeze.scale_in(Some(*room));
        // Written only while a fire changes, so a steady room is not a change
        // each tick.
        if dt > 0.0 && fires.0.iter().any(RoomFire::changing) {
            fires.0.iter_mut().for_each(|fire| fire.advance(dt));
        }
    }
}
