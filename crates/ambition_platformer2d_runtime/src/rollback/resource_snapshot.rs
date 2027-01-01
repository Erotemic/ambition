//! Save and put back every rollback resource at once, outside a rollback
//! session: what a rewind of the whole game restores beside its entities.
//!
//! The registrars record a row for each resource that they declare, so a
//! resource that a rewind restores is in the snapshot by its declaration.

use std::any::Any;

use bevy::ecs::entity::{EntityHashMap, MapEntities};
use bevy::prelude::*;

use ambition_platformer2d_core::snapshot::{decode_state, encode_state, SnapshotState};

type Value = Box<dyn Any + Send + Sync>;

struct ResourceRow {
    name: &'static str,
    save: fn(&World) -> Option<Value>,
    restore: fn(&mut World, Option<&Value>),
}

struct MapRow {
    name: &'static str,
    apply: fn(&mut World, &EntityHashMap<Entity>),
}

/// The rollback resources, in registration order.
#[derive(Resource, Default)]
pub struct ResourceSnapshotRows {
    rows: Vec<ResourceRow>,
    maps: Vec<MapRow>,
}

/// The value of each rollback resource at one tick. `None`: it was absent.
pub struct ResourceSnapshot(Vec<(&'static str, Option<Value>)>);

impl ResourceSnapshotRows {
    pub fn save(&self, world: &World) -> ResourceSnapshot {
        ResourceSnapshot(self.rows.iter().map(|row| (row.name, (row.save)(world))).collect())
    }

    /// Put each value back. `recreated` names the entities that the restore of
    /// the rooms made again: a resource that holds one gets the new one.
    pub fn restore(&self, world: &mut World, saved: &ResourceSnapshot, recreated: &EntityHashMap<Entity>) {
        for (name, value) in &saved.0 {
            if let Some(row) = self.rows.iter().find(|row| row.name == *name) {
                (row.restore)(world, value.as_ref());
            }
        }
        if !recreated.is_empty() {
            for map in &self.maps {
                (map.apply)(world, recreated);
            }
        }
    }
}

fn save_clone<T: Resource + Clone>(world: &World) -> Option<Value> {
    world.get_resource::<T>().map(|value| Box::new(value.clone()) as Value)
}

fn restore_clone<T: Resource + Clone>(world: &mut World, value: Option<&Value>) {
    put::<T>(world, value.and_then(|value| value.downcast_ref::<T>()).cloned());
}

fn save_codec<T: Resource + SnapshotState>(world: &World) -> Option<Value> {
    world.get_resource::<T>().map(|value| Box::new(encode_state(value)) as Value)
}

fn restore_codec<T: Resource + SnapshotState>(world: &mut World, value: Option<&Value>) {
    put::<T>(world, value.and_then(|value| value.downcast_ref::<Vec<u8>>()).and_then(|bytes| decode_state::<T>(bytes)));
}

fn put<T: Resource>(world: &mut World, value: Option<T>) {
    match value {
        Some(value) => world.insert_resource(value),
        None => {
            world.remove_resource::<T>();
        }
    }
}

fn apply_map<T: Resource + MapEntities>(world: &mut World, recreated: &EntityHashMap<Entity>) {
    if let Some(mut value) = world.remove_resource::<T>() {
        value.map_entities(&mut super::room_snapshot::Remap(recreated));
        world.insert_resource(value);
    }
}

fn record(app: &mut App, row: ResourceRow) {
    let mut rows = app.world_mut().get_resource_or_insert_with(ResourceSnapshotRows::default);
    // A declaration can reach the registrar from two plugins.
    if !rows.rows.iter().any(|kept| kept.name == row.name) {
        rows.rows.push(row);
    }
}

/// Record a resource that is kept by clone.
pub fn record_clone_resource<T: Resource + Clone>(app: &mut App, name: &'static str) {
    record(app, ResourceRow { name, save: save_clone::<T>, restore: restore_clone::<T> });
}

/// Record a resource that is kept by its canonical codec.
pub fn record_codec_resource<T: Resource + SnapshotState>(app: &mut App, name: &'static str) {
    record(app, ResourceRow { name, save: save_codec::<T>, restore: restore_codec::<T> });
}

/// Record that a resource holds entities.
pub fn record_map_resource<T: Resource + MapEntities>(app: &mut App, name: &'static str) {
    let mut rows = app.world_mut().get_resource_or_insert_with(ResourceSnapshotRows::default);
    if !rows.maps.iter().any(|kept| kept.name == name) {
        rows.maps.push(MapRow { name, apply: apply_map::<T> });
    }
}
