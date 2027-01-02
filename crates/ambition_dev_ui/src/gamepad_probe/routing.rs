//! Read the device assignments after the input systems run.
use ambition_platformer2d::{
    actors::participant_seat::{participant_of, player_slot_of},
    characters::{
        actor::CharacterForm,
        control::{DrivingParticipant, SessionParticipants},
    },
    input::{
        InputAction, InputParticipant, LocalDeviceOrder, LocalInputSource, LocalSeatClaims,
        LocalSeatTopology, ParticipantId, SeatDeviceOwners, SeatInputContexts,
        SessionSeatingSource,
    },
    platformer::{
        lifecycle::{ActiveSessionScope, SessionRoot},
        sim_id::SimId,
    },
};
use bevy::prelude::*;
use leafwing_input_manager::prelude::InputMap;
use std::fmt::Write;

#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct Routes<'w, 's> {
    owners: SeatDeviceOwners<'w, 's>,
    devices: Option<Res<'w, LocalDeviceOrder>>,
    claims: Option<Res<'w, LocalSeatClaims>>,
    seating: Option<Res<'w, SessionSeatingSource>>,
    topology: Option<Res<'w, LocalSeatTopology>>,
    maps: Query<'w, 's, (&'static InputParticipant, &'static InputMap<InputAction>)>,
    contexts: Option<Res<'w, SeatInputContexts>>,
    active: Option<Res<'w, ActiveSessionScope>>,
    sessions: Query<'w, 's, (&'static SessionRoot, &'static SessionParticipants)>,
    bodies: Query<
        'w,
        's,
        (
            Entity,
            &'static DrivingParticipant,
            Option<&'static SimId>,
            Option<&'static CharacterForm>,
        ),
    >,
    #[cfg(feature = "hosted_world")]
    guests: Query<'w, 's, &'static ambition_hosted_world::GuestSeat>,
    #[cfg(feature = "hosted_world")]
    local: Option<Res<'w, ambition_hosted_world::LocalSeat>>,
}

impl Routes<'_, '_> {
    fn remote(&self, id: ParticipantId) -> bool {
        #[cfg(feature = "hosted_world")]
        {
            if let Some(local) = &self.local {
                return local.0 != player_slot_of(id);
            }
            self.guests.iter().any(|seat| seat.0 == player_slot_of(id))
        }
        #[cfg(not(feature = "hosted_world"))]
        {
            let _ = id;
            false
        }
    }

    fn destination(&self, channel: ParticipantId) -> ParticipantId {
        #[cfg(feature = "hosted_world")]
        if channel == ParticipantId::PRIMARY {
            if let Some(seat) = &self.local {
                return participant_of(seat.0);
            }
        }
        channel
    }

    pub(super) fn write(&self, out: &mut String) {
        let empty = LocalSeatClaims::default();
        let claims = self.claims.as_deref().unwrap_or(&empty);
        let decided = self
            .seating
            .as_deref()
            .and_then(SessionSeatingSource::channel_plan);
        let plan = self
            .topology
            .as_deref()
            .and_then(LocalSeatTopology::declared_channels)
            .or(decided);
        let active = self.active.as_deref().and_then(ActiveSessionScope::current);
        let members = self
            .sessions
            .iter()
            .find(|(root, _)| Some(root.0) == active)
            .map(|(_, m)| m);
        let map = |id| {
            self.maps
                .iter()
                .find(|(p, _)| p.id == id)
                .and_then(|(_, m)| m.gamepad())
        };
        let shared = decided
            .and_then(|p| p.channel_for_source(LocalInputSource::Shared))
            .and_then(map);
        let claimable: Vec<_> = decided
            .into_iter()
            .flat_map(|p| p.channels_with_sources())
            .filter_map(|(id, source)| (source == LocalInputSource::Claimed).then_some(id))
            .collect();
        let mut seats: Vec<_> = self
            .maps
            .iter()
            .map(|(p, _)| self.destination(p.id))
            .collect();
        seats.extend(
            plan.into_iter()
                .flat_map(|p| p.channels_with_sources())
                .map(|(id, _)| self.destination(id)),
        );
        seats.extend(
            members
                .into_iter()
                .flat_map(|m| m.iter())
                .map(participant_of),
        );
        seats.extend(self.bodies.iter().map(|(_, d, _, _)| participant_of(d.0)));
        #[cfg(feature = "hosted_world")]
        seats.extend(self.guests.iter().map(|g| participant_of(g.0)));

        seats.sort_by_key(|id| id.slot());
        seats.dedup();
        out.push_str("CONTROLLERS    /    Shift+F6\n");
        let target = |id: ParticipantId| format!("seat {}", self.destination(id).slot());
        let keyboard = self.owners.keyboard_seat().map(ParticipantId);
        let _ = writeln!(
            out,
            "Keyboard + mouse  ->  {}",
            keyboard.map(target).unwrap_or_else(|| "free".into())
        );
        if let Some(order) = self.devices.as_deref() {
            for index in order.connected_slots() {
                let Some(pad) = order.pad(index) else {
                    continue;
                };
                let route = if let Some((p, _)) =
                    self.maps.iter().find(|(_, m)| m.gamepad() == Some(pad))
                {
                    target(p.id)
                } else if let Some(id) = claims
                    .next_claim(&claimable, order, pad)
                    .filter(|_| Some(pad) != shared && !claims.holds(pad, order))
                {
                    let action = if claims.is_claimed(id) {
                        "reclaim"
                    } else {
                        "claim"
                    };
                    format!("free    Start -> {action} {}", target(id))
                } else if let Some(id) =
                    plan.and_then(|p| p.channel_for_source(LocalInputSource::Shared))
                {
                    format!("idle    input -> shared {}", target(id))
                } else {
                    "free".into()
                };
                let _ = writeln!(out, "Pad {index}  ->  {route}");
            }
        }

        for id in seats {
            let remote = self.remote(id);
            let channel = self
                .maps
                .iter()
                .map(|(p, _)| p.id)
                .find(|&c| self.destination(c) == id)
                .unwrap_or(id);
            let joined = members.is_some_and(|m| m.contains(player_slot_of(id)));
            let source = plan.and_then(|p| p.source_for(channel));
            let owner = if remote {
                "remote".into()
            } else if let Some(slot) = claims.claimed_slot(channel) {
                if self
                    .devices
                    .as_deref()
                    .and_then(|o| claims.pad_of(channel, o))
                    .is_none()
                {
                    format!("pad {slot} disconnected, claim held")
                } else {
                    format!("claimed pad {slot}")
                }
            } else {
                match source {
                    Some(LocalInputSource::Shared) => "shared".into(),
                    Some(LocalInputSource::Claimed) => "free channel".into(),
                    Some(LocalInputSource::Pad(i)) => format!("fixed pad {i}"),
                    Some(LocalInputSource::Keyboard) => "keyboard".into(),
                    None => "local".into(),
                }
            };
            let context = self
                .contexts
                .as_deref()
                .filter(|_| !remote)
                .map(|c| c.for_seat(channel.slot()));
            let name = context
                .and_then(|c| c.owner())
                .map_or("no local context", |c| c.0);
            let action = if remote {
                "Start from peer"
            } else if context.is_some_and(|c| !c.gameplay_owned()) {
                "Start -> context"
            } else if joined {
                "Start -> pause (joined)"
            } else if members.is_some() && id != ParticipantId::PRIMARY {
                "Start -> join (open)"
            } else {
                "Start -> menu"
            };
            let _ = writeln!(
                out,
                "Seat {}   {owner}   /   {name}   /   {action}",
                id.slot()
            );
            for (entity, _, key, form) in self
                .bodies
                .iter()
                .filter(|(_, driver, _, _)| driver.0 == player_slot_of(id))
            {
                let key = key
                    .map(ToString::to_string)
                    .unwrap_or_else(|| format!("{entity:?}"));
                let _ = writeln!(
                    out,
                    "    -> {}   {key}",
                    form.map_or("body", CharacterForm::id)
                );
            }
        }
        out.push('\n');
    }
}
