//! Detect the first tick of a contact. The room owns the edits and the pending events.
use super::*;
use ambition_platformer2d_shared_tangle::{
    feature_overlay::FeatureEcsWorldOverlay,
    lifecycle::{LiveObjects, SessionCommands},
    schedule::{OverlaySlot, Platformer2dSimulationPhase, SimScheduleExt},
    sim_id::SimIdCounter,
};
use ambition_world_port::behavior::{BlockStruck, BlockStruckPort, CreateItemPort, SetBlockPort};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Component, Clone, Debug, Default)]
pub(super) struct Strikes {
    touching: BTreeSet<(SimId, ae::GeoId, &'static str)>,
    pending: Vec<BlockStruck>,
}
#[derive(Component, Clone, Debug, Default, serde::Serialize)]
pub(super) struct Changes(BTreeMap<String, (usize, Option<Material>)>);

#[derive(Clone, Copy, Debug, serde::Serialize)]
enum Material {
    Solid,
    OneWay,
    BonkOnly,
    Hazard,
}

impl Material {
    fn kind(self) -> ae::BlockKind {
        match self {
            Self::Solid => ae::BlockKind::Solid,
            Self::OneWay => ae::BlockKind::OneWay,
            Self::BonkOnly => ae::BlockKind::BonkOnly,
            Self::Hazard => ae::BlockKind::Hazard,
        }
    }
}

pub(super) fn install(app: &mut App) {
    const OWNER: &str = "ambition_platformer2d_runtime";
    let schedule = app.sim_schedule();
    app.add_systems(
        schedule,
        collect
            .in_set(Platformer2dSimulationPhase::FeatureInteraction)
            .run_if(ambition_extension_host::trigger_is_bound::<BlockStruckPort>),
    );
    app.add_systems(
        schedule,
        overlay
            .in_set(OverlaySlot)
            .run_if(any_with_component::<Changes>),
    );
    app.install_extension_trigger::<BlockStruckPort, _>(
        ACTOR_THINK,
        OWNER,
        deliver.run_if(any_with_component::<Strikes>),
    );
    app.install_extension_submitted_request::<SetBlockPort, _>(ACTOR_THINK, OWNER, change);
    app.install_extension_submitted_request::<CreateItemPort, _>(ACTOR_THINK, OWNER, create);
}

fn collect(
    mut commands: Commands,
    mut roots: Query<(Entity, &LiveRoomInstance, Option<&mut Strikes>), With<RoomInstanceRoot>>,
    frames: Query<(Entity, &SimId, &ae::BodyFrameOutput)>,
    geometry: Query<&ae::RoomGeometry>,
    freeze: RoomFreeze,
    objects: LiveObjects,
) {
    let mut hits = BTreeMap::new();
    for (entity, id, frame) in &frames {
        if frame.events.contacts.is_empty() {
            continue;
        }
        let Some(room) = freeze.of(entity) else {
            continue;
        };
        for contact in &frame.events.contacts {
            let ae::collision_semantics::ContactSource::Block { id: geo, .. } = &contact.source
            else {
                continue;
            };
            let n = contact.normal;
            let side = if n.y.abs() > n.x.abs() {
                if n.y > 0.0 {
                    "bottom"
                } else {
                    "top"
                }
            } else if n.x > 0.0 {
                "right"
            } else {
                "left"
            };
            hits.entry(room)
                .or_insert_with(BTreeMap::new)
                .entry((id.clone(), geo.clone(), side))
                .or_insert((entity, contact.point));
        }
    }
    for (root, room, mut old) in &mut roots {
        if freeze.scale_of(root) <= 0.0 {
            continue;
        }
        let Some(current) = hits.remove(room) else {
            if old.is_some() {
                commands.entity(root).remove::<Strikes>();
            }
            continue;
        };
        let Ok(geometry) = geometry.get(root) else {
            continue;
        };
        let mut new = Strikes::default();
        let state = old.as_deref_mut().unwrap_or(&mut new);
        let mut next = BTreeSet::new();
        let mut count = 0;
        for (key, (entity, point)) in current {
            if !state.touching.contains(&key) {
                if let Some(block) = geometry
                    .0
                    .block_by_id(&key.1)
                    .filter(|block| !block.name.is_empty())
                {
                    count += 1;
                    if count <= 16 {
                        state.pending.push(BlockStruck {
                            block: block.name.clone(),
                            side: key.2.into(),
                            by: objects.reference(entity),
                            at: [point.x, point.y],
                        });
                    }
                }
            }
            next.insert(key);
        }
        if count > 16 {
            warn!(
                "block_struck in {}: dropped {} contacts above the limit of 16",
                geometry.0.name,
                count - 16
            );
        }
        state.touching = next;
        if old.is_none() {
            commands.entity(root).insert(new);
        }
    }
}

fn deliver(
    mut roots: Query<(Entity, &LiveRoomInstance, &mut Strikes)>,
    mut invocations: ResMut<ExtensionInvocations>,
    freeze: RoomFreeze,
) {
    let mut roots: Vec<_> = roots
        .iter_mut()
        .filter(|(_, _, state)| !state.pending.is_empty())
        .collect();
    roots.sort_by_key(|(_, room, _)| **room);
    for (root, _, mut state) in roots {
        if freeze.scale_of(root) <= 0.0 {
            continue;
        }
        for (i, hit) in state.pending.drain(..).enumerate() {
            invocations.trigger::<BlockStruckPort>(
                &ACTOR_THINK,
                "block_struck",
                root,
                Some(i as u32),
                false,
                hit,
            );
        }
    }
}

fn change(
    mut commands: Commands,
    mut outbox: ResMut<ExtensionOutbox>,
    rooms: LiveRooms,
    geometry: Query<&ae::RoomGeometry>,
    mut roots: Query<(Entity, &LiveRoomInstance, Option<&mut Changes>), With<RoomInstanceRoot>>,
) {
    let mut new = BTreeMap::<Entity, Changes>::new();
    for request in outbox.drain::<SetBlockPort>(&ACTOR_THINK) {
        let row = request.value;
        let Some(room) = rooms.of(request.scope) else {
            continue;
        };
        let Some((root, _, current)) = roots.iter_mut().find(|(_, live, _)| **live == room) else {
            continue;
        };
        let Ok(geometry) = geometry.get(root) else {
            continue;
        };
        let mut found = geometry
            .0
            .blocks
            .iter()
            .enumerate()
            .filter(|(_, block)| block.name == row.block);
        let Some((index, _)) = found.next() else {
            warn!("set_block: no {} in {}", row.block, geometry.0.name);
            continue;
        };
        if row.block.is_empty() || found.next().is_some() {
            warn!("set_block: give one named block in {}", geometry.0.name);
            continue;
        }
        let material = match (row.gone, row.kind.as_deref()) {
            (true, None) => None,
            (false, Some("solid")) => Some(Material::Solid),
            (false, Some("one_way")) => Some(Material::OneWay),
            (false, Some("bonk_only")) => Some(Material::BonkOnly),
            (false, Some("hazard")) => Some(Material::Hazard),
            _ => {
                warn!(
                    "set_block {}: give gone or one of solid, one_way, bonk_only or hazard",
                    row.block
                );
                continue;
            }
        };
        if let Some(mut current) = current {
            current.0.insert(row.block, (index, material));
        } else {
            new.entry(root)
                .or_default()
                .0
                .insert(row.block, (index, material));
        }
    }
    for (root, changes) in new {
        commands.entity(root).insert(changes);
    }
}

fn overlay(
    geometry: Query<&ae::RoomGeometry>,
    mut roots: Query<(Entity, &Changes, &mut FeatureEcsWorldOverlay)>,
) {
    for (root, edits, mut overlay) in &mut roots {
        let Ok(geometry) = geometry.get(root) else {
            continue;
        };
        for (name, (index, replacement)) in &edits.0 {
            let Some(source) = geometry
                .0
                .blocks
                .get(*index)
                .filter(|b| b.name == *name)
                .or_else(|| geometry.0.blocks.iter().find(|b| b.name == *name))
            else {
                continue;
            };
            overlay.removed_block_names.push(name.clone());
            if let Some(material) = replacement {
                let mut block = source.clone();
                block.kind = material.kind();
                overlay.blocks.push(block);
            }
        }
    }
}

fn create(
    mut commands: SessionCommands,
    mut outbox: ResMut<ExtensionOutbox>,
    rooms: LiveRooms,
    items: ambition_characters::held_items::HeldItems,
    mut roots: Query<(&LiveRoomInstance, &SimId, &mut SimIdCounter), With<RoomInstanceRoot>>,
) {
    let Some(scope) = commands.spawn_scope() else {
        return;
    };
    for request in outbox.drain::<CreateItemPort>(&ACTOR_THINK) {
        let row = request.value;
        let Some(room) = rooms.of(request.scope) else {
            continue;
        };
        let Some((_, parent, mut counter)) = roots.iter_mut().find(|(live, ..)| **live == room)
        else {
            continue;
        };
        let Some(spec) = items.get(&row.item).cloned() else {
            warn!("create_item: unknown held item {}", row.item);
            continue;
        };
        ambition_platformer2d_items::loot::leave_item(
            &mut commands,
            scope.in_room(Some(room)),
            parent,
            counter.next(),
            spec,
            ae::Vec2::new(row.at[0], row.at[1]),
            ae::Vec2::ZERO,
            ae::Vec2::splat(10.0),
        );
    }
}

impl Strikes {
    pub(super) fn probe(&self) -> u64 {
        let mut bytes = ae::snapshot::canonical::encode(&self.touching).expect("contact state");
        ambition_extension_sdk::structure::put(&self.pending, &mut bytes);
        ae::snapshot::checksum_bytes(&bytes)
    }
}

pub(super) fn probe<T: serde::Serialize>(state: &T) -> u64 {
    ae::snapshot::checksum_bytes(&ae::snapshot::canonical::encode(state).expect("block state"))
}
