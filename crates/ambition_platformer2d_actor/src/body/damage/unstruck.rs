//! A defeat that no hit caused (CR3 in
//! `docs/systems/hit-reception.md`).
//!
//! A scene's `Fall` and a world that takes a body (Mary-O's lava) defeat an
//! ordinary actor with no strike. Each zeroed health with its own
//! consequences; this is the one operation they share. It sets health to zero,
//! the liveness authority, and records the death under the body's placement
//! respawn policy, dated in the body's live room, as a lethal hit does. An
//! `encounter:` id is left to its encounter. It pays nothing: nobody struck the
//! body, so there is no bounty coin, heart, drop, death cue or accent. Its
//! presentation belongs to its cause.

use ambition_characters::actor::BodyHealth;
use ambition_combat::actor_tuning::ActorConfig;
use ambition_combat::components::ActorIdentity;
use ambition_combat::events::SetFlagsRequested;
use ambition_platformer2d_shared_tangle::lifecycle::{LiveRooms, RoomWrite};
use bevy::ecs::system::SystemParam;
use bevy::prelude::{Commands, Entity, Query, Res, MessageWriter};
use ambition_platformer2d_shared_tangle::lifecycle::{LiveObjects,DefeatCommitted};

/// Defeat ordinary actors without a hit. See the module doc for what a defeat
/// does and does not do.
#[derive(SystemParam)]
pub struct UnstruckDefeats<'w, 's> {
    commands: Commands<'w, 's>,
    seats: Query<'w,'s,&'static ambition_characters::control::DrivingParticipant>,
    objects: LiveObjects<'w,'s>,
    defeats: Option<MessageWriter<'w,DefeatCommitted>>,
    bodies: Query<'w, 's, (&'static mut BodyHealth, Option<(&'static ActorIdentity, &'static ActorConfig)>)>,
    rooms: LiveRooms<'w, 's>,
    tick: Option<Res<'w, ambition_time::SimTick>>,
}

impl UnstruckDefeats<'_, '_> {
    /// Is `body` a living body?
    pub fn alive(&self, body: Entity) -> bool {
        self.bodies.get(body).is_ok_and(|(health, _)| health.alive())
    }

    /// Defeat `body` now. False when it has no health or is down already, so
    /// one death is recorded once.
    pub fn defeat(&mut self, body: Entity) -> bool {
        let written = self.rooms.of(body).zip(self.tick.as_deref()).map(|(room, tick)| RoomWrite { room, tick: tick.0 });
        let Ok((mut health, kept)) = self.bodies.get_mut(body) else {
            return false;
        };
        if !health.alive() {
            return false;
        }
        health.health.current = 0;
        if let (Some(room),Some(defeats))=(self.rooms.of(body),self.defeats.as_mut()){
            defeats.write(DefeatCommitted{object:self.objects.reference(body),by:None,room,how:"unstruck",seat:self.seats.get(body).ok().map(|p|p.0.0)});
        }
        let record = kept
            .filter(|(identity, _)| !identity.id.starts_with("encounter:"))
            .and_then(|(identity, config)| super::enemy_death_flag(config.tuning.respawn, &identity.id));
        if let Some(flag) = record {
            self.commands.write_message(SetFlagsRequested { reply: None, changes: vec![(flag, true)], written });
        }
        true
    }
}
