//! The visible app as a hosted world's host or guest (NET-AUTHORITY-EXPERIMENT).
//!
//! `--host-world PORT` opens a UDP socket on loopback and seats each guest that
//! joins; `--join-world ADDRESS` joins one. Either composes the simulation on
//! the fixed 60 Hz host instead of GGRS: a hosted world has one authority, so
//! nothing rewinds the whole App. A guest simulates its own boot, then sleeps
//! once it is connected and holds a live room, and from then on shows the
//! host's bodies; its keyboard and pads (its seat 0) drive the seat the host
//! gave it.
//!
//! With `--predict-own-body` a guest stays awake instead and predicts its own
//! body, correcting it by replaying its room when the host's rows say
//! otherwise (`ambition_hosted_world::PredictsOwnBody`).
//!
//! A guest may boot anywhere. It joins once its own session has built its
//! player's body, so that the host's bodies meet the guest's by `SimId`
//! (`join_once_the_session_has_a_body`).
//! The owner is `docs/systems/hosted-multiplayer.md`.

use std::net::SocketAddr;

use bevy::prelude::*;

use ambition_hosted_world::bevy_replicon::prelude::{RepliconPlugins, ServerPlugin};
use ambition_hosted_world::{udp, HostedRole, HostedWorldPlugin};

/// Which end of a hosted world this process is, from its command line.
#[derive(Resource, Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostedLaunch {
    /// Open the world on loopback `port` (0: any free port).
    Host { port: u16 },
    /// Join the world at `server`; `predicts`: predict the own body.
    Guest { server: SocketAddr, predicts: bool },
}

/// The most guests a host accepts.
const GUESTS: usize = 3;

/// `--host-world PORT` or `--join-world ADDRESS` (also `--flag=value`), and
/// with the latter `--predict-own-body`.
pub fn hosted_launch_from(args: &[String]) -> Result<Option<HostedLaunch>, String> {
    let value = |flag: &str| -> Option<String> {
        args.iter().enumerate().find_map(|(i, arg)| {
            if arg == flag {
                args.get(i + 1).cloned()
            } else {
                arg.strip_prefix(&format!("{flag}=")).map(str::to_owned)
            }
        })
    };
    let predicts = args.iter().any(|arg| arg == "--predict-own-body");
    match (value("--host-world"), value("--join-world")) {
        (Some(_), Some(_)) => Err("--host-world and --join-world name two ends of one process".into()),
        (Some(_), None) if predicts => Err("--predict-own-body is a guest's: the host simulates every body".into()),
        (Some(port), None) => port
            .parse()
            .map(|port| Some(HostedLaunch::Host { port }))
            .map_err(|_| format!("--host-world takes a port, not {port:?}")),
        (None, Some(server)) => server
            .parse()
            .map(|server| Some(HostedLaunch::Guest { server, predicts }))
            .map_err(|_| format!("--join-world takes an address like 127.0.0.1:47010, not {server:?}")),
        (None, None) => Ok(None),
    }
}

/// Compose this App as `launch` asks. Runs in the pre-simulation hook: the
/// simulation host must be chosen before the simulation plugins register.
pub fn compose_hosted_world(app: &mut App, launch: HostedLaunch) {
    use ambition_platformer2d::runtime::SimulationHostAppExt as _;
    app.set_simulation_host(ambition_platformer2d::runtime::SimulationHost::Fixed60Hz);
    let role = match launch {
        HostedLaunch::Host { .. } => HostedRole::Host,
        HostedLaunch::Guest { .. } => HostedRole::Guest,
    };
    let predicts = matches!(launch, HostedLaunch::Guest { predicts: true, .. });
    app.add_plugins((
        RepliconPlugins.set(ServerPlugin::new(PostUpdate)),
        udp::RepliconRenetPlugins,
        HostedWorldPlugin { role },
        ambition_tables::hosted::HostedTablesPlugin { role },
    ));
    app.insert_resource(launch);
    match role {
        HostedRole::Host => {
            app.add_systems(Startup, open_the_link);
            app.insert_resource(ambition_hosted_world::SeatsGuests);
            // A guest's input is predicted, and its room rewound when a late
            // input differs (SIMULATION-ISLANDS).
            app.insert_resource(ambition_hosted_world::RewindsGuestRooms);
        }
        HostedRole::Guest => {
            ambition_hosted_world::arm_the_guest_gate(app);
            app.add_systems(Update, join_once_the_session_has_a_body);
            app.insert_resource(ambition_hosted_world::InputFromSeat(
                ambition_platformer2d::characters::control::PlayerSlot(0),
            ));
            app.add_systems(Update, ambition_hosted_world::sleep_once_connected);
            if predicts {
                app.insert_resource(ambition_hosted_world::PredictsOwnBody);
            }
        }
    }
    app.add_systems(Update, report_the_link);
}

/// Open the host's socket or join it. A link that cannot open ends the process:
/// a host or guest with no link is not the game that was asked for.
fn open_the_link(world: &mut World) {
    let launch = *world.resource::<HostedLaunch>();
    let opened = match launch {
        HostedLaunch::Host { port } => udp::host(world, port, GUESTS).map(|address| format!("hosting on {address}")),
        HostedLaunch::Guest { server, .. } => {
            // Netcode tells clients apart by id; the process id is one no other
            // guest on this machine holds.
            udp::join(world, server, u64::from(std::process::id())).map(|()| format!("joining {server}"))
        }
    };
    match opened {
        Ok(what) => eprintln!("ambition_app: hosted world: {what}"),
        Err(error) => {
            eprintln!("ambition_app: hosted world: the link did not open: {error}");
            std::process::exit(2);
        }
    }
}

/// A guest joins once its own session has built its player's body.
///
/// ⛔ NOT AT STARTUP. A guest's bodies meet the host's by `SimId`: the guest
/// signs each body it built before replication's receive
/// (`sign_own_bodies`), and a host entity with that signature continues into
/// it. A guest that joined from the title menu had signed nothing. It built
/// the host's player as a second body, and then its own session built its own,
/// so two bodies held seat 0 and the seat drove nothing (2026-12-16).
fn join_once_the_session_has_a_body(
    world: &mut World,
    mut joined: Local<bool>,
    mut player: Local<Option<QueryState<(), With<ambition_platformer2d::platformer::markers::PrimaryPlayer>>>>,
) {
    if *joined {
        return;
    }
    let player = player.get_or_insert_with(|| world.query_filtered());
    if player.iter(world).next().is_none() {
        return;
    }
    *joined = true;
    open_the_link(world);
}

/// Once a second: who this end is linked to, and what a guest holds.
fn report_the_link(
    time: Res<Time<Real>>,
    mut next: Local<f32>,
    launch: Res<HostedLaunch>,
    guests: Query<&ambition_hosted_world::GuestSeat>,
    seat: Option<Res<ambition_hosted_world::LocalSeat>>,
    asleep: Option<Res<ambition_hosted_world::SimulationAsleep>>,
    held: Query<(), With<ambition_hosted_world::BodyRow>>,
    built: Query<(), With<ambition_hosted_world::BuiltFromSpawnRow>>,
) {
    let now = time.elapsed_secs();
    if now < *next {
        return;
    }
    *next = now + 1.0;
    match *launch {
        HostedLaunch::Host { .. } => {
            let seats: Vec<u8> = guests.iter().map(|seat| seat.0 .0).collect();
            eprintln!("ambition_app: hosted world: host, guests at seats {seats:?}");
        }
        HostedLaunch::Guest { .. } => eprintln!(
            "ambition_app: hosted world: guest at seat {:?}, simulation {}, {} body row(s) held, {} built from spawn rows",
            seat.map(|seat| seat.0 .0),
            if asleep.is_some() { "asleep" } else { "awake" },
            held.iter().count(),
            built.iter().count()
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_owned).collect()
    }

    #[test]
    fn the_launch_reads_either_flag_and_refuses_both() {
        assert_eq!(hosted_launch_from(&args("game --host-world 47010")), Ok(Some(HostedLaunch::Host { port: 47010 })));
        assert_eq!(
            hosted_launch_from(&args("game --join-world=127.0.0.1:47010")),
            Ok(Some(HostedLaunch::Guest { server: "127.0.0.1:47010".parse().unwrap(), predicts: false }))
        );
        assert_eq!(
            hosted_launch_from(&args("game --join-world 127.0.0.1:47010 --predict-own-body")),
            Ok(Some(HostedLaunch::Guest { server: "127.0.0.1:47010".parse().unwrap(), predicts: true }))
        );
        assert!(hosted_launch_from(&args("game --host-world 47010 --predict-own-body")).is_err());
        assert_eq!(hosted_launch_from(&args("game")), Ok(None));
        assert!(hosted_launch_from(&args("game --host-world 1 --join-world 127.0.0.1:1")).is_err());
        assert!(hosted_launch_from(&args("game --host-world here")).is_err());
    }
}
