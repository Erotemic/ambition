//! A room within a room. A door is a line at the end of a cabin.
//! All distances are in the frame of the platform that carries the cabin.

use crate::platforms::MovingPlatformState;
use ambition_platformer2d_core as ae;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Doors {
    Left,
    Right,
    Both,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Cabin {
    pub id: String,
    /// Relative to the platform centre when the cabin rides a platform.
    pub bounds: ae::Aabb,
    pub rides: Option<String>,
    pub doors: Doors,
    /// Omit a face if the ordinary room floor or roof serves both sides.
    pub floor: Option<String>,
    pub roof: Option<String>,
}

impl Cabin {
    pub fn bounds_at(&self, platforms: &[MovingPlatformState]) -> Option<ae::Aabb> {
        use ae::AabbExt as _;
        let Some(id) = self.rides.as_deref() else {
            return Some(self.bounds);
        };
        let car = platforms.iter().find(|p| p.id == id)?;
        Some(self.bounds.translated(car.pos))
    }
}

use ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance;
use bevy_ecs::prelude::*;

/// A gangway can serve the right door of one car and the left door of the next.
#[derive(Component, Clone, Debug, PartialEq)]
pub struct InCabin {
    room: LiveRoomInstance,
    inside: Option<String>,
    from_left: Option<String>,
    from_right: Option<String>,
}

impl InCabin {
    pub fn inside(&self) -> Option<&str> {
        self.inside.as_deref()
    }

    pub fn together(a: Option<&Self>, b: Option<&Self>) -> bool {
        fn place(p: &InCabin) -> Option<(LiveRoomInstance, &str)> {
            p.inside().map(|id| (p.room, id))
        }
        a.and_then(place) == b.and_then(place)
    }

    fn at_door(&self, id: &str) -> bool {
        self.from_left.as_deref() == Some(id) || self.from_right.as_deref() == Some(id)
    }

    fn outside(room: LiveRoomInstance) -> Self {
        Self {
            room,
            inside: None,
            from_left: None,
            from_right: None,
        }
    }

    /// Read the feet in the frame of each car. The platform under the train
    /// is close to the deck, but it cannot give access to the door.
    fn sample(&mut self, cabins: &[LiveCabin<'_>], feet: ae::Vec2, grounded: bool, born: bool) {
        if let Some(id) = self.inside() {
            if cabins.iter().any(|c| c.spec.id == id && c.spans(feet.x)) {
                return;
            }
            self.inside = None;
        }
        for car in cabins {
            let bounds = car.bounds;
            if !car.spans(feet.x) || feet.y < bounds.min.y || feet.y > bounds.max.y + 4.0 {
                continue;
            }
            let id = car.spec.id.as_str();
            if born || self.at_door(id) {
                self.inside = Some(id.to_owned());
                self.from_left = None;
                self.from_right = None;
                return;
            }
        }
        if grounded {
            let near = |car: &&LiveCabin<'_>| (feet.y - car.bounds.max.y).abs() <= 4.0;
            let left = cabins.iter().filter(near).find(|c| {
                c.spec.doors != Doors::Right && (0.0..=c.left).contains(&(c.bounds.min.x - feet.x))
            });
            let right = cabins.iter().filter(near).find(|c| {
                c.spec.doors != Doors::Left && (0.0..=c.right).contains(&(feet.x - c.bounds.max.x))
            });
            set_door(&mut self.from_left, left);
            set_door(&mut self.from_right, right);
        }
    }
}

fn set_door(value: &mut Option<String>, car: Option<&LiveCabin<'_>>) {
    let id = car.map(|c| c.spec.id.as_str());
    if value.as_deref() != id {
        *value = id.map(str::to_owned);
    }
}

struct LiveCabin<'a> {
    spec: &'a Cabin,
    bounds: ae::Aabb,
    left: f32,
    right: f32,
}

impl LiveCabin<'_> {
    fn spans(&self, x: f32) -> bool {
        self.bounds.min.x < x && x < self.bounds.max.x
    }
}

impl ae::snapshot::SnapshotState for InCabin {
    fn encode(&self, out: &mut Vec<u8>) {
        use ae::snapshot::{put_opt_str, put_u32};
        put_u32(out, self.room.ordinal());
        for id in [&self.inside, &self.from_left, &self.from_right] {
            put_opt_str(out, id.as_deref());
        }
    }

    fn decode(r: &mut ae::snapshot::Reader<'_>) -> Option<Self> {
        Some(Self {
            room: LiveRoomInstance::from_ordinal(r.u32()?),
            inside: r.opt_str()?.map(str::to_owned),
            from_left: r.opt_str()?.map(str::to_owned),
            from_right: r.opt_str()?.map(str::to_owned),
        })
    }
}

use crate::collision::MovingPlatformSet;
use ambition_platformer2d_shared_tangle::{
    feature_overlay::{BodyBarrier, FeatureEcsWorldOverlay, GatePass, RoomOverlays},
    lifecycle::{InRoomInstance, LiveRoomOf},
};

impl<'a> LiveCabin<'a> {
    fn locate(
        spec: &'a Cabin,
        platforms: &[MovingPlatformState],
        world: &ae::World,
    ) -> Option<Self> {
        let bounds = spec.bounds_at(platforms)?;
        let mut car = Self {
            spec,
            bounds,
            left: 0.,
            right: 0.,
        };
        for deck in platforms
            .iter()
            .map(MovingPlatformState::aabb)
            .chain(world.blocks.iter().map(|b| b.aabb))
        {
            if (deck.min.y - bounds.max.y).abs() > 1.0 {
                continue;
            }
            if (deck.max.x - bounds.min.x).abs() <= 1.0 {
                car.left = car.left.max(bounds.min.x - deck.min.x);
            }
            if (deck.min.x - bounds.max.x).abs() <= 1.0 {
                car.right = car.right.max(deck.max.x - bounds.max.x);
            }
        }
        Some(car)
    }

    fn surfaces(
        &self,
        platforms: &[MovingPlatformState],
        world: &ae::World,
        overlay: &mut FeatureEcsWorldOverlay,
        passengers: &[Entity],
        on_deck: &[Entity],
    ) {
        let face = |id: &str| {
            platforms
                .iter()
                .find(|p| p.id == id)
                .map(MovingPlatformState::as_collision_block)
                .or_else(|| world.blocks.iter().find(|b| b.name == id).cloned())
        };
        if self.spec.doors != Doors::Both && !passengers.is_empty() {
            let bounds = self.bounds;
            let x = if self.spec.doors == Doors::Right {
                bounds.min.x - 4.
            } else {
                bounds.max.x + 4.
            };
            let source = self.spec.rides.as_ref().unwrap_or(&self.spec.id);
            let block = ae::Block {
                id: ae::GeoId::placement(ae::PlacementId::new(source.clone()), 1),
                name: self.spec.id.clone(),
                aabb: ae::Aabb::new(
                    ae::Vec2::new(x, (bounds.min.y + bounds.max.y) * 0.5),
                    ae::Vec2::new(4., (bounds.max.y - bounds.min.y) * 0.5),
                ),
                velocity: self
                    .spec
                    .rides
                    .as_deref()
                    .and_then(face)
                    .map_or(ae::Vec2::ZERO, |b| b.velocity),
                kind: ae::BlockKind::Solid,
                drag: ae::Vec2::ZERO,
                art_color: None,
            };
            overlay.body_barriers.push(BodyBarrier {
                block,
                bodies: passengers.to_vec(),
            });
        }
        for (id, roof) in [(&self.spec.floor, false), (&self.spec.roof, true)] {
            let Some(mut block) = id.as_deref().and_then(face) else {
                continue;
            };
            if !roof {
                overlay.removed_block_names.push(block.name.clone());
            }
            let bodies = if roof { passengers } else { on_deck };
            if bodies.is_empty() {
                continue;
            }
            if roof {
                overlay.gate_passes.push(GatePass {
                    block: block.name.clone(),
                    bodies: passengers.to_vec(),
                });
            }
            block.kind = ae::BlockKind::Solid;
            overlay.body_barriers.push(BodyBarrier {
                block,
                bodies: bodies.to_vec(),
            });
        }
    }
}

pub(crate) fn cabin_contacts(
    rooms: crate::rooms::LiveRoomSpecs,
    platforms: LiveRoomOf<MovingPlatformSet>,
    mut overlays: RoomOverlays,
    mut bodies: Query<(
        Entity,
        Ref<ae::BodyKinematics>,
        Option<&ae::BodyGroundState>,
        Option<&mut InCabin>,
    )>,
    tracked: Query<Entity, With<InCabin>>,
    mut commands: Commands,
) {
    use ae::AabbExt as _;
    let mut active = Vec::new();
    for (room, spec) in rooms.live_specs() {
        if spec.cabins.is_empty() {
            continue;
        }
        active.push(room);
        let moving = platforms.in_room(room).map_or(&[][..], |p| p.0.as_slice());
        let cars: Vec<_> = spec
            .cabins
            .iter()
            .filter_map(|c| LiveCabin::locate(c, moving, &spec.world))
            .collect();
        let mut occupants = vec![(Vec::new(), Vec::new()); cars.len()];
        for (entity, kin, ground, state) in &mut bodies {
            if rooms.live().of(entity) != Some(room) {
                continue;
            }
            let mut fresh = InCabin::outside(room);
            let born = state.is_none() && kin.is_added();
            let insert = state.is_none();
            let current = match state {
                Some(mut state) => {
                    if state.room != room || ground.is_some_and(|g| !g.contact_initialized) {
                        *state = InCabin::outside(room);
                    }
                    state.into_inner()
                }
                None => &mut fresh,
            };
            let body = kin.aabb();
            current.sample(
                &cars,
                ae::Vec2::new(body.center().x, body.max.y),
                ground.is_some_and(|g| g.on_ground),
                born,
            );
            // The two feet of a long body can straddle the gangway.
            // Support the leading foot before the centre crosses the door.
            if current.inside.is_some() || current.from_left.is_some() || current.from_right.is_some() {
                for (car, (passengers, on_deck)) in cars.iter().zip(&mut occupants) {
                    if current.inside() == Some(&car.spec.id) {
                        passengers.push(entity);
                        on_deck.push(entity);
                    } else if current.at_door(&car.spec.id) && ground.is_some_and(|g| g.on_ground) {
                        on_deck.push(entity);
                    }
                }
            }
            if insert {
                commands.entity(entity).insert(fresh);
            }
        }
        if let Some(mut overlay) = overlays.for_room(Some(&InRoomInstance(room))) {
            for (car, (passengers, on_deck)) in cars.iter().zip(occupants) {
                car.surfaces(moving, &spec.world, &mut overlay, &passengers, &on_deck);
            }
        }
    }
    for entity in &tracked {
        if !rooms.live().of(entity).is_some_and(|r| active.contains(&r)) {
            commands.entity(entity).remove::<InCabin>();
        }
    }
}

/// The brain sees the start of the step. The sweep needs the end and the delta.
pub(crate) fn move_barriers(mut rooms: Query<(&MovingPlatformSet, &mut FeatureEcsWorldOverlay)>) {
    for (platforms, mut overlay) in &mut rooms {
        if overlay.body_barriers.is_empty() {
            continue;
        }
        for wall in &mut overlay.body_barriers {
            let ae::GeoSource::Placement(id) = &wall.block.id.source else {
                continue;
            };
            if let Some(p) = platforms.0.iter().find(|p| p.id == id.as_str()) {
                use ae::AabbExt as _;
                wall.block.aabb = wall.block.aabb.translated(p.last_delta());
                wall.block.velocity = p.last_delta();
            }
        }
    }
}

/// Two bodies can touch when they are on the same side of the wall.
#[derive(bevy_ecs::system::SystemParam)]
pub struct CabinAccess<'w, 's> {
    places: Query<'w, 's, &'static InCabin>,
}

impl CabinAccess<'_, '_> {
    /// One body is in the cabin. The other is in it or at an open door.
    pub fn share_deck(&self, a: Entity, b: Entity) -> bool {
        let (Ok(a), Ok(b)) = (self.places.get(a), self.places.get(b)) else {
            return false;
        };
        let connects = |car: &InCabin, other: &InCabin| {
            car.inside().is_some_and(|id| {
                other.inside() == Some(id) || other.at_door(id)
            })
        };
        a.room == b.room && (connects(a, b) || connects(b, a))
    }

    pub fn together(&self, a: Entity, b: Entity) -> bool {
        InCabin::together(self.places.get(a).ok(), self.places.get(b).ok())
    }
}
