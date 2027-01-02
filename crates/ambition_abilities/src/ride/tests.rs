use super::*;
use ambition_characters::actor::{BodyHealth, Health};

fn health(max: i32) -> BodyHealth {
    BodyHealth::new(Health::new(max))
}

fn reservation(rider: Entity) -> MountReservedFor {
    MountReservedFor { rider, lease_seconds: 5.0, board_within: 200.0, expires_in: 1.0, entry_speed: None }
}

/// A rider reads the mount it waits for, the mount it rides and whether that
/// mount lives; a mount reads who is in its saddle and who is coming.
#[test]
fn a_rider_and_its_mount_read_the_ride() {
    let idle = RideView { rides:Boarding::None, mount_alive:false, ridden:false, saddle_waits:false };
    let mut world = World::new();
    let rider = world.spawn_empty().id();
    let mount = world.spawn((health(40), MountSlot { rider: None })).id();
    assert_eq!(ride_of(&world, rider), Some(idle));
    assert_eq!(ride_of(&world, mount), Some(idle));

    world.entity_mut(mount).insert(reservation(rider));
    assert_eq!(ride_of(&world, rider), Some(RideView { rides: Boarding::Awaiting, ..idle }));
    let stranger = world.spawn_empty().id();
    assert_eq!(ride_of(&world, stranger), Some(idle), "a reservation for another body was read as mine");
    assert_eq!(ride_of(&world, mount), Some(RideView { saddle_waits: true, ..idle }));

    world.entity_mut(mount).remove::<MountReservedFor>().insert(MountSlot { rider: Some(rider) });
    world.entity_mut(rider).insert(ambition_mount::RidingOn { mount });
    assert_eq!(ride_of(&world, rider), Some(RideView { rides:Boarding::Aboard, mount_alive:true, ..idle }));
    assert_eq!(ride_of(&world, mount), Some(RideView { ridden: true, ..idle }));

    // A record whose saddle no longer names the rider (a dead rider's, kept
    // for its revival) is no ride.
    world.entity_mut(mount).insert(MountSlot { rider: None });
    assert_eq!(ride_of(&world, rider), Some(idle), "a ride record with a freed saddle reads as aboard");
    world.entity_mut(mount).insert(MountSlot { rider: Some(rider) });

    world.get_mut::<BodyHealth>(mount).unwrap().damage(40);
    assert_eq!(ride_of(&world, rider), Some(RideView { rides:Boarding::Aboard, ..idle }), "a dead mount still lives");
    world.despawn(mount);
    assert_eq!(ride_of(&world, rider), Some(idle), "a gone mount has no saddle to be in");
}

/// A held course is the body's intent, whatever its brain asked.
#[test]
fn a_held_course_is_the_bodys_intent() {
    use bevy::ecs::system::RunSystemOnce as _;
    let mut world = World::new();
    let mut control = ActorControl::default();
    control.0.velocity_target = ambition_platformer2d_core::WorldVec2(Vec2::new(0.0, -300.0));
    let held = world.spawn((control, HeldCourse(Vec2::new(-1400.0, 0.0)))).id();
    let free = world.spawn(control).id();
    world.run_system_once(steer_held_courses).unwrap();
    assert_eq!(world.get::<ActorControl>(held).unwrap().0.velocity_target.0, Vec2::new(-1400.0, 0.0));
    assert_eq!(world.get::<ActorControl>(free).unwrap().0.velocity_target.0, Vec2::new(0.0, -300.0));
}
