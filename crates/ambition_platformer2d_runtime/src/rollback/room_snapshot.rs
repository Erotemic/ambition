//! A snapshot of one room's entities, through the registered rollback rows.
//!
//! SIMULATION-ISLANDS ISL-2a: the App-wide `bevy_ggrs` `SaveWorld` runs one system per
//! registered row, whatever the room holds, so a rollback history per room on
//! that mechanism would pay the whole schedule once per room. This keeps, for
//! every registered component row, a type-erased save and restore that touch
//! only the entities they are given; a room snapshot visits only the rows its
//! entities carry. Both registrars record the rows (the schema one on a hosted
//! world, the `bevy_ggrs` one on a rollback host): a hosted world rewinds a
//! room too (`ambition_hosted_world::room_rollback`). It is a mechanism, not a
//! rollback host: it holds no resources (nor maps the entity references a
//! resource holds), and it carries no checksum. See
//! `docs/systems/hosted-multiplayer.md`.

use std::any::Any;
use std::collections::BTreeSet;

use bevy::ecs::component::{ComponentId, Mutable};
use bevy::ecs::entity::{EntityHashMap, EntityMapper, MapEntities};
use bevy::prelude::*;

use ambition_platformer2d_core::snapshot::{decode_state, encode_state, SnapshotState};
use ambition_platformer2d_shared_tangle::sim_id::SimId;

/// One row's values for a set of entities: `None` where an entity did not
/// carry the component.
struct Slice(Box<dyn Any + Send + Sync>);

/// One registered component row's type-erased save and restore.
struct RoomRow {
    name: &'static str,
    component: fn(&World) -> Option<ComponentId>,
    save: fn(&World, &[Entity]) -> Slice,
    restore: fn(&mut World, &[Entity], &Slice),
    /// The row's canonical bytes, for a row stored through its codec. A
    /// cloned row has none: its value can hold `Entity` handles or authored
    /// definitions, which are local to one App.
    canonical: Option<CanonicalRow>,
}

/// One codec row's canonical value of one entity, and its import. A
/// portable row (`record_portable_row`) writes its entity references as
/// stable identities, so its check reads the World it would import into.
#[derive(Clone, Copy)]
struct CanonicalRow {
    encode: fn(&World, Entity) -> Option<Vec<u8>>,
    decodes: fn(&World, &[u8]) -> bool,
    import: fn(&mut World, Entity, Option<&[u8]>),
}

/// One registered entity-mapping row: rewrite the references a component
/// holds after a restore re-created the entities they name.
struct MapRow {
    name: &'static str,
    apply: fn(&mut World, &[Entity], &EntityHashMap<Entity>),
}

/// Every registered component row and entity-mapping row, in registration
/// order.
#[derive(Resource, Default)]
pub struct RoomSnapshotRows {
    rows: Vec<RoomRow>,
    maps: Vec<MapRow>,
    /// Rows that bind an entity to its occurrence and its App (see
    /// [`record_subject_binding`]).
    bindings: Vec<&'static str>,
    /// The cloned rows that are part of a body's construction
    /// ([`record_body_construction`]).
    construction: Vec<&'static str>,
    /// Room-root rows a body's motion reads (see [`record_body_environment`]).
    environment: Vec<&'static str>,
    /// [`Self::profile`], once asked; each registration clears it.
    profile: std::sync::OnceLock<u64>,
}

/// Which rows a [`Continuation`] holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContinuationUnit {
    /// A body's: every codec row but its bindings.
    Body,
    /// A room root's environment for the bodies in it: the codec rows
    /// declared with [`record_body_environment`].
    Environment,
}

/// One entity's continuation: the canonical value of every codec row it
/// carries, except the rows that bind it to its occurrence and its App. Each
/// value is keyed by its row's name ([`row_key`]), in registration order.
///
/// It is the state the entity's next steps read, in a form another App of
/// the same build can import onto its own occurrence of the entity. A cloned
/// row is not in it (see [`RoomSnapshotRows::held_back`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Continuation {
    pub rows: Vec<(u64, Vec<u8>)>,
}

/// Why a continuation was not imported. Nothing was written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ContinuationFault {
    /// The continuation names a row this App does not import: another
    /// composition or build wrote it.
    UnknownRow(u64),
    /// A value its row's codec does not decode, or whose references name a
    /// body this App does not hold.
    Undecodable(&'static str),
    /// The entity does not live.
    NoEntity,
}

/// The key of a row's values in a [`Continuation`].
pub fn row_key(name: &str) -> u64 {
    ambition_platformer2d_core::snapshot::checksum_bytes(name.as_bytes())
}

/// What a restore did to the entities, beside putting values back.
#[derive(Debug, Default)]
pub struct RoomRestore {
    /// Entities spawned after the save, despawned by the restore.
    pub despawned: Vec<Entity>,
    /// Entities gone since the save, re-created: the saved entity, and the
    /// entity that stands for it now.
    pub recreated: Vec<(Entity, Entity)>,
    /// Saved ids with a replacement, including replacements from earlier restores.
    pub remap: EntityHashMap<Entity>,
}

/// The saved state of some entities: the rows they carried, each with its
/// values.
///
/// The values name entities by the ids they had at the save, and those ids
/// never change here. A restore that has to re-create an entity records its
/// stand-in in `live`, beside the saved id, and every restore maps the saved
/// ids to their stand-ins again: the values it puts back are the saved ones,
/// which still name the saved ids.
pub struct RoomSnapshot {
    /// The entities as saved.
    saved: Vec<Entity>,
    /// The entity that stands for each saved one now (the saved one itself
    /// until a restore re-creates it).
    live: Vec<Entity>,
    slices: Vec<(usize, Slice)>,
}

impl RoomSnapshot {
    /// How many rows the snapshot holds values for.
    pub fn rows(&self) -> usize {
        self.slices.len()
    }

    /// The entities that stand for the saved ones now.
    pub fn entities(&self) -> &[Entity] {
        &self.live
    }
}

impl RoomSnapshotRows {
    /// Registered component rows.
    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// The names of the rows `entities` carry, in registration order.
    pub fn carried(&self, world: &World, entities: &[Entity]) -> Vec<&'static str> {
        self.carried_rows(world, entities).into_iter().map(|index| self.rows[index].name).collect()
    }

    fn carried_rows(&self, world: &World, entities: &[Entity]) -> Vec<usize> {
        let mut present: BTreeSet<ComponentId> = BTreeSet::new();
        for entity in entities {
            if let Ok(entity) = world.get_entity(*entity) {
                present.extend(entity.archetype().components().iter().copied());
            }
        }
        self.rows
            .iter()
            .enumerate()
            .filter(|(_, row)| (row.component)(world).is_some_and(|id| present.contains(&id)))
            .map(|(index, _)| index)
            .collect()
    }

    /// The rows a continuation of `unit` holds.
    fn continuation_rows(&self, unit: ContinuationUnit) -> impl Iterator<Item = (&RoomRow, CanonicalRow)> {
        self.rows
            .iter()
            .filter(move |row| match unit {
                ContinuationUnit::Body => !self.bindings.contains(&row.name),
                ContinuationUnit::Environment => self.environment.contains(&row.name),
            })
            .filter_map(|row| row.canonical.map(|canonical| (row, canonical)))
    }

    /// The continuation profile of this App: the rows a body's and an
    /// environment's continuation hold here, by name. Two Apps whose
    /// profiles differ do not mean one thing by a continuation: one holds a
    /// row the other does not import, or does not hold one the other
    /// compares.
    pub fn profile(&self) -> u64 {
        *self.profile.get_or_init(|| {
            let mut names: Vec<String> = [ContinuationUnit::Body, ContinuationUnit::Environment]
                .into_iter()
                .flat_map(|unit| self.continuation_rows(unit).map(move |(row, _)| format!("{unit:?}:{}", row.name)))
                .collect();
            names.sort();
            ambition_platformer2d_core::snapshot::checksum_bytes(names.join("\n").as_bytes())
        })
    }

    /// `entity`'s continuation as a body.
    pub fn continuation(&self, world: &World, entity: Entity) -> Continuation {
        self.continuation_of(ContinuationUnit::Body, world, entity)
    }

    /// `entity`'s continuation as `unit`.
    pub fn continuation_of(&self, unit: ContinuationUnit, world: &World, entity: Entity) -> Continuation {
        let rows = self
            .continuation_rows(unit)
            .filter_map(|(row, canonical)| (canonical.encode)(world, entity).map(|bytes| (row_key(row.name), bytes)))
            .collect();
        Continuation { rows }
    }

    /// The rows `entity` carries that its continuation does not hold: cloned
    /// rows, and the rows that bind it to its occurrence and its App.
    pub fn held_back(&self, world: &World, entity: Entity) -> Vec<&'static str> {
        let carried = self.carried(world, &[entity]);
        let held: BTreeSet<&'static str> = self.continuation_rows(ContinuationUnit::Body).map(|(row, _)| row.name).collect();
        carried.into_iter().filter(|name| !held.contains(name)).collect()
    }

    /// `entity`'s construction digest: which of the rows its owners declare
    /// part of a body's construction ([`record_body_construction`]) it
    /// carries, by name. Such a row is cloned, so its value is local to one
    /// App and a continuation does not hold it; whether the body carries it
    /// is a capability (a marker such as `ChargesProjectiles`). Two Apps
    /// whose bodies differ here do not run one body.
    pub fn construction(&self, world: &World, entity: Entity) -> u64 {
        let mut names: Vec<&'static str> =
            self.carried(world, &[entity]).into_iter().filter(|name| self.construction.contains(name)).collect();
        names.sort_unstable();
        ambition_platformer2d_core::snapshot::checksum_bytes(names.join("\n").as_bytes())
    }

    /// The name of the first row whose value differs between two
    /// continuations (one holds it and the other does not, or the values
    /// differ), or `None` when they are the same.
    pub fn differing_row(&self, a: &Continuation, b: &Continuation) -> Option<&'static str> {
        let value = |continuation: &Continuation, key: u64| {
            continuation.rows.iter().find(|(at, _)| *at == key).map(|(_, bytes)| bytes.clone())
        };
        self.rows
            .iter()
            .filter_map(|row| row.canonical.map(|canonical| (row, canonical)))
            .map(|(row, _)| row.name)
            .find(|name| value(a, row_key(name)) != value(b, row_key(name)))
    }

    /// Whether this App can import `continuation`: every row it names is a
    /// continuation row here, and every value decodes.
    pub fn admits(&self, world: &World, continuation: &Continuation) -> Result<(), ContinuationFault> {
        self.admits_as(ContinuationUnit::Body, world, continuation)
    }

    /// Whether this App can import `continuation` as `unit`.
    pub fn admits_as(&self, unit: ContinuationUnit, world: &World, continuation: &Continuation) -> Result<(), ContinuationFault> {
        for (key, bytes) in &continuation.rows {
            let Some((row, canonical)) = self.continuation_rows(unit).find(|(row, _)| row_key(row.name) == *key) else {
                return Err(ContinuationFault::UnknownRow(*key));
            };
            if !(canonical.decodes)(world, bytes) {
                return Err(ContinuationFault::Undecodable(row.name));
            }
        }
        Ok(())
    }

    /// Put `continuation` on `entity`: each row it holds is decoded and
    /// inserted, and each continuation row it does not hold is removed from
    /// the entity. Every value is checked ([`Self::admits`]) before any is
    /// written, so a refused continuation writes nothing. Rows outside the
    /// continuation (cloned rows and bindings) stay as they are.
    pub fn import_continuation(&self, world: &mut World, entity: Entity, continuation: &Continuation) -> Result<(), ContinuationFault> {
        self.import_as(ContinuationUnit::Body, world, entity, continuation)
    }

    /// Put `continuation` on `entity` as `unit` (see
    /// [`Self::import_continuation`]).
    pub fn import_as(&self, unit: ContinuationUnit, world: &mut World, entity: Entity, continuation: &Continuation) -> Result<(), ContinuationFault> {
        if world.get_entity(entity).is_err() {
            return Err(ContinuationFault::NoEntity);
        }
        self.admits_as(unit, world, continuation)?;
        for (row, canonical) in self.continuation_rows(unit) {
            let key = row_key(row.name);
            let value = continuation.rows.iter().find(|(at, _)| *at == key).map(|(_, bytes)| bytes.as_slice());
            (canonical.import)(world, entity, value);
        }
        Ok(())
    }

    /// Save the rows `entities` carry.
    pub fn save(&self, world: &World, entities: &[Entity]) -> RoomSnapshot {
        let slices = self
            .carried_rows(world, entities)
            .into_iter()
            .map(|index| (index, (self.rows[index].save)(world, entities)))
            .collect();
        RoomSnapshot { saved: entities.to_vec(), live: entities.to_vec(), slices }
    }

    /// Put the room back as it was saved. `now` is the room's entities at
    /// the restore: one the snapshot does not hold was spawned after the save
    /// and is despawned. A saved entity that no longer lives is spawned again
    /// (as a new entity) and every reference the room's components hold to it
    /// is rewritten by the registered entity-mapping rows. Then each saved row
    /// is put back; a row the entities carry now but did not carry then is
    /// removed from them.
    ///
    /// The snapshot records the stand-ins, so it can be restored again: the
    /// next restore reuses a stand-in that still lives, re-creates one that
    /// does not, and maps every saved id to its stand-in each time.
    pub fn restore(&self, world: &mut World, snapshot: &mut RoomSnapshot, now: &[Entity]) -> RoomRestore {
        let mut report = RoomRestore::default();
        for entity in now.iter().filter(|entity| !snapshot.live.contains(entity)) {
            if world.despawn(*entity) {
                report.despawned.push(*entity);
            }
        }
        for (saved, live) in snapshot.saved.iter().zip(snapshot.live.iter_mut()) {
            if world.get_entity(*live).is_err() {
                let again = world.spawn_empty().id();
                report.recreated.push((*saved, again));
                *live = again;
            }
        }
        // Saved id -> the entity standing for it, for every saved entity that
        // has a stand-in: the values put back below name the saved ids.
        let remap: EntityHashMap<Entity> = snapshot
            .saved
            .iter()
            .zip(&snapshot.live)
            .filter(|(saved, live)| saved != live)
            .map(|(saved, live)| (*saved, *live))
            .collect();
        let saved: BTreeSet<usize> = snapshot.slices.iter().map(|(index, _)| *index).collect();
        for (index, slice) in &snapshot.slices {
            (self.rows[*index].restore)(world, &snapshot.live, slice);
        }
        for index in self.carried_rows(world, &snapshot.live) {
            if !saved.contains(&index) {
                // A slice with no values: every entity loses the row.
                (self.rows[index].restore)(world, &snapshot.live, &Slice(Box::new(())));
            }
        }
        if !remap.is_empty() {
            for map in &self.maps {
                (map.apply)(world, &snapshot.live, &remap);
            }
        }
        report.remap = remap;
        report
    }
}

/// Maps a re-created entity to its stand-in, and every other entity to itself.
pub(super) struct Remap<'a>(pub(super) &'a EntityHashMap<Entity>);

impl EntityMapper for Remap<'_> {
    fn get_mapped(&mut self, source: Entity) -> Entity {
        self.0.get(&source).copied().unwrap_or(source)
    }

    fn set_mapped(&mut self, _source: Entity, _target: Entity) {}
}

fn apply_map<T: Component<Mutability = Mutable> + MapEntities>(world: &mut World, entities: &[Entity], remap: &EntityHashMap<Entity>) {
    for entity in entities {
        if let Some(mut value) = world.get_mut::<T>(*entity) {
            value.map_entities(&mut Remap(remap));
        }
    }
}

fn row_component<T: Component>(world: &World) -> Option<ComponentId> {
    world.component_id::<T>()
}

fn save_clone<T: Component + Clone>(world: &World, entities: &[Entity]) -> Slice {
    let values: Vec<Option<T>> = entities.iter().map(|entity| world.get::<T>(*entity).cloned()).collect();
    Slice(Box::new(values))
}

fn restore_clone<T: Component<Mutability = Mutable> + Clone>(world: &mut World, entities: &[Entity], slice: &Slice) {
    let values = slice.0.downcast_ref::<Vec<Option<T>>>();
    for (position, entity) in entities.iter().enumerate() {
        let Ok(mut entity) = world.get_entity_mut(*entity) else { continue };
        match values.and_then(|values| values[position].as_ref()) {
            Some(value) => match entity.get_mut::<T>() {
                Some(mut live) => *live = value.clone(),
                None => {
                    entity.insert(value.clone());
                }
            },
            None => {
                entity.remove::<T>();
            }
        }
    }
}

fn save_codec<T: Component + SnapshotState>(world: &World, entities: &[Entity]) -> Slice {
    let values: Vec<Option<Vec<u8>>> = entities.iter().map(|entity| world.get::<T>(*entity).map(encode_state)).collect();
    Slice(Box::new(values))
}

/// A codec row is put back by insertion: some are declared without mutable
/// access, and insertion replaces a live value.
fn restore_codec<T: Component + SnapshotState>(world: &mut World, entities: &[Entity], slice: &Slice) {
    let values = slice.0.downcast_ref::<Vec<Option<Vec<u8>>>>();
    for (position, entity) in entities.iter().enumerate() {
        let Ok(mut entity) = world.get_entity_mut(*entity) else { continue };
        match values.and_then(|values| values[position].as_deref()).and_then(decode_state::<T>) {
            Some(value) => {
                entity.insert(value);
            }
            None => {
                entity.remove::<T>();
            }
        }
    }
}

fn encode_canonical<T: Component + SnapshotState>(world: &World, entity: Entity) -> Option<Vec<u8>> {
    world.get::<T>(entity).map(encode_state)
}

fn decodes_canonical<T: SnapshotState>(_world: &World, bytes: &[u8]) -> bool {
    decode_state::<T>(bytes).is_some()
}

// A portable row's value: the stable identity (`SimId`) of each entity it
// references, in the order its `MapEntities` visits them, then its canonical
// encoding with each reference replaced by its place in that list.

fn encode_portable<T: Component + Clone + MapEntities + SnapshotState>(world: &World, entity: Entity) -> Option<Vec<u8>> {
    let mut value = world.get::<T>(entity)?.clone();
    let mut named = Vec::<Option<String>>::new();
    value.map_entities(&mut Naming { world, named: &mut named });
    let mut out = Vec::new();
    ambition_platformer2d_core::snapshot::put_u32(&mut out, named.len() as u32);
    for name in &named {
        ambition_platformer2d_core::snapshot::put_opt_str(&mut out, name.as_deref());
    }
    value.encode(&mut out);
    Some(out)
}

/// Replaces each reference with its place in `named`, which records the
/// referenced entity's `SimId` (`None` when it has none).
struct Naming<'a> {
    world: &'a World,
    named: &'a mut Vec<Option<String>>,
}

impl EntityMapper for Naming<'_> {
    fn get_mapped(&mut self, source: Entity) -> Entity {
        let name = self.world.get::<SimId>(source).map(|id| id.as_str().to_owned());
        self.named.push(name);
        Entity::from_raw_u32(self.named.len() as u32 - 1).expect("a reference list fits an entity index")
    }

    fn set_mapped(&mut self, _source: Entity, _target: Entity) {}
}

/// A portable value's references resolved to this App's entities, and the
/// value with placeholders. `None` when it does not decode or a reference
/// names no body this App holds.
fn read_portable<T: SnapshotState>(world: &World, bytes: &[u8]) -> Option<(Vec<Entity>, T)> {
    let mut reader = ambition_platformer2d_core::snapshot::Reader::new(bytes);
    let count = reader.u32()?;
    let mut names = Vec::with_capacity(count as usize);
    for _ in 0..count {
        names.push(reader.opt_str()?.map(str::to_owned));
    }
    let value = T::decode(&mut reader)?;
    reader.finish()?;
    let mut ids = world.try_query::<(Entity, &SimId)>()?;
    let resolved = names
        .iter()
        .map(|name| {
            let name = name.as_deref()?;
            ids.iter(world).find(|(_, id)| id.as_str() == name).map(|(entity, _)| entity)
        })
        .collect::<Option<Vec<Entity>>>()?;
    Some((resolved, value))
}

fn decodes_portable<T: SnapshotState>(world: &World, bytes: &[u8]) -> bool {
    read_portable::<T>(world, bytes).is_some()
}

/// Put back one portable value (checked by `decodes_portable`), with its
/// references resolved, or remove the row.
fn import_portable<T: Component + Clone + MapEntities + SnapshotState>(world: &mut World, entity: Entity, bytes: Option<&[u8]>) {
    let value = bytes.and_then(|bytes| read_portable::<T>(world, bytes)).map(|(resolved, mut value)| {
        value.map_entities(&mut Resolving(&resolved));
        value
    });
    let Ok(mut entity) = world.get_entity_mut(entity) else { return };
    match value {
        Some(value) => {
            entity.insert(value);
        }
        None => {
            entity.remove::<T>();
        }
    }
}

/// Replaces each placeholder with the entity resolved for its place.
struct Resolving<'a>(&'a [Entity]);

impl EntityMapper for Resolving<'_> {
    fn get_mapped(&mut self, source: Entity) -> Entity {
        self.0[source.index_u32() as usize]
    }

    fn set_mapped(&mut self, _source: Entity, _target: Entity) {}
}

/// Put back one value (checked by `decodes_canonical`), or remove the row.
fn import_canonical<T: Component + SnapshotState>(world: &mut World, entity: Entity, bytes: Option<&[u8]>) {
    let Ok(mut entity) = world.get_entity_mut(entity) else { return };
    match bytes.and_then(decode_state::<T>) {
        Some(value) => {
            entity.insert(value);
        }
        None => {
            entity.remove::<T>();
        }
    }
}

/// Keep `row` unless a row of that name is already kept: a declaration can
/// reach the registrar from two plugins.
fn record(app: &mut App, row: RoomRow) {
    let mut rows = app.world_mut().get_resource_or_insert_with(RoomSnapshotRows::default);
    rows.profile = Default::default();
    if !rows.rows.iter().any(|kept| kept.name == row.name) {
        rows.rows.push(row);
    }
}

/// Record an entity-mapping row.
pub fn record_map_row<T: Component<Mutability = Mutable> + MapEntities>(app: &mut App, name: &'static str) {
    let mut rows = app.world_mut().get_resource_or_insert_with(RoomSnapshotRows::default);
    if !rows.maps.iter().any(|kept| kept.name == name) {
        rows.maps.push(MapRow { name, apply: apply_map::<T> });
    }
}

/// Record a cloned component row.
pub fn record_clone_row<T: Component<Mutability = Mutable> + Clone>(app: &mut App, name: &'static str) {
    record(app, RoomRow { name, component: row_component::<T>, save: save_clone::<T>, restore: restore_clone::<T>, canonical: None });
}

/// Record a row stored through its canonical codec.
pub fn record_codec_row<T: Component + SnapshotState>(app: &mut App, name: &'static str) {
    let canonical = CanonicalRow { encode: encode_canonical::<T>, decodes: decodes_canonical::<T>, import: import_canonical::<T> };
    record(app, RoomRow { name, component: row_component::<T>, save: save_codec::<T>, restore: restore_codec::<T>, canonical: Some(canonical) });
}

/// Give the cloned row `name` (recorded already) a portable canonical value
/// for a continuation: its entity references written as the referenced
/// bodies' `SimId`, and resolved to this App's bodies of those identities on
/// import. A snapshot keeps storing it by clone.
pub fn record_portable_row<T: Component<Mutability = Mutable> + Clone + MapEntities + SnapshotState>(app: &mut App, name: &'static str) {
    let mut rows = app.world_mut().get_resource_or_insert_with(RoomSnapshotRows::default);
    rows.profile = Default::default();
    let row = rows
        .rows
        .iter_mut()
        .find(|row| row.name == name)
        .unwrap_or_else(|| panic!("the portable row {name} is declared before its registration"));
    row.canonical = Some(CanonicalRow { encode: encode_portable::<T>, decodes: decodes_portable::<T>, import: import_portable::<T> });
}

/// Record that the room-root row `name` is environment a body's motion in
/// the room reads: a guest predicting the body takes it with the body's
/// continuation ([`ContinuationUnit::Environment`]).
pub fn record_body_environment(app: &mut App, name: &'static str) {
    let mut rows = app.world_mut().get_resource_or_insert_with(RoomSnapshotRows::default);
    rows.profile = Default::default();
    if !rows.environment.contains(&name) {
        rows.environment.push(name);
    }
}

/// Record that the row `name` binds its entity to its occurrence and its App
/// (an identity, a local room instance, a host-local stamp) rather than
/// holding how the entity continues. Its value is kept by a room snapshot as
/// before; a [`Continuation`] does not carry or compare it, since another
/// App binds its own occurrence of the entity.
/// Declare the cloned row `name` part of a body's construction
/// (`RollbackRegistrar::declare_body_construction`): a body's construction
/// digest names it when the body carries it.
pub fn record_body_construction(app: &mut App, name: &'static str) {
    let mut rows = app.world_mut().get_resource_or_insert_with(RoomSnapshotRows::default);
    if !rows.construction.contains(&name) {
        rows.construction.push(name);
    }
}

pub fn record_subject_binding(app: &mut App, name: &'static str) {
    let mut rows = app.world_mut().get_resource_or_insert_with(RoomSnapshotRows::default);
    rows.profile = Default::default();
    if !rows.bindings.contains(&name) {
        rows.bindings.push(name);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Component, Clone, Debug, PartialEq)]
    struct Charge(u32);

    /// A restore puts back a changed value, takes away a component added
    /// since the save, and leaves an entity it was not given alone.
    #[test]
    fn a_restore_puts_back_values_and_takes_away_what_was_added() {
        let mut app = App::new();
        record_clone_row::<Charge>(&mut app, "test.charge");
        let world = app.world_mut();
        let charged = world.spawn(Charge(1)).id();
        let bare = world.spawn_empty().id();
        let elsewhere = world.spawn(Charge(7)).id();
        let rows = world.remove_resource::<RoomSnapshotRows>().expect("the row is recorded");
        let mut snapshot = rows.save(world, &[charged, bare]);
        assert_eq!(snapshot.rows(), 1);

        world.get_mut::<Charge>(charged).unwrap().0 = 2;
        world.entity_mut(bare).insert(Charge(5));
        world.get_mut::<Charge>(elsewhere).unwrap().0 = 8;
        rows.restore(world, &mut snapshot, &[charged, bare]);

        assert_eq!(world.get::<Charge>(charged), Some(&Charge(1)));
        assert_eq!(world.get::<Charge>(bare), None, "a component added after the save stayed");
        assert_eq!(world.get::<Charge>(elsewhere), Some(&Charge(8)), "an entity outside the snapshot was restored");
    }

    #[derive(Component, Clone, Debug, PartialEq)]
    struct Points(Entity);

    impl MapEntities for Points {
        fn map_entities<M: EntityMapper>(&mut self, mapper: &mut M) {
            self.0 = mapper.get_mapped(self.0);
        }
    }

    /// An entity gone since the save comes back, with its values, and a
    /// reference to it points at the entity that stands for it now; an entity
    /// spawned since the save is despawned.
    #[test]
    fn a_restore_brings_back_the_gone_and_takes_away_the_new() {
        let mut app = App::new();
        record_clone_row::<Charge>(&mut app, "test.charge");
        record_clone_row::<Points>(&mut app, "test.points");
        record_map_row::<Points>(&mut app, "map.test.points");
        let world = app.world_mut();
        let target = world.spawn(Charge(4)).id();
        let pointer = world.spawn(Points(target)).id();
        let rows = world.remove_resource::<RoomSnapshotRows>().expect("the rows are recorded");
        let mut snapshot = rows.save(world, &[target, pointer]);

        world.despawn(target);
        let newcomer = world.spawn(Charge(9)).id();
        let report = rows.restore(world, &mut snapshot, &[pointer, newcomer]);

        assert_eq!(report.despawned, vec![newcomer]);
        let [(gone, again)] = report.recreated[..] else { panic!("one entity re-created: {report:?}") };
        assert_eq!(gone, target);
        assert!(world.get_entity(newcomer).is_err(), "the newcomer still lives");
        assert_eq!(world.get::<Charge>(again), Some(&Charge(4)), "the re-created entity lost its value");
        assert_eq!(world.get::<Points>(pointer), Some(&Points(again)), "the reference names the gone entity");
        assert_eq!(snapshot.entities(), &[again, pointer], "the snapshot does not name the stand-in");
    }

    /// Review 2026-11-10: the snapshot used to swap a re-created entity's id
    /// for its stand-in while the saved values kept the old id, so a second
    /// restore put back a reference to the dead entity (the stand-in still
    /// lived, so nothing was mapped). Restored twice, and three times after
    /// the stand-in is gone again, the reference names the live stand-in.
    #[test]
    fn a_snapshot_restored_again_keeps_its_references_live() {
        let mut app = App::new();
        record_clone_row::<Charge>(&mut app, "test.charge");
        record_clone_row::<Points>(&mut app, "test.points");
        record_map_row::<Points>(&mut app, "map.test.points");
        let world = app.world_mut();
        let target = world.spawn(Charge(4)).id();
        let pointer = world.spawn(Points(target)).id();
        let rows = world.remove_resource::<RoomSnapshotRows>().expect("the rows are recorded");
        let mut snapshot = rows.save(world, &[target, pointer]);

        world.despawn(target);
        rows.restore(world, &mut snapshot, &[pointer]);
        let first = snapshot.entities()[0];
        assert_ne!(first, target);

        // Played again: the pointer is changed and restored once more, while
        // the stand-in lives.
        world.get_mut::<Points>(pointer).unwrap().0 = pointer;
        let report = rows.restore(world, &mut snapshot, &[first, pointer]);
        assert!(report.recreated.is_empty(), "a living stand-in is reused: {report:?}");
        assert_eq!(report.remap.get(&target), Some(&first));
        assert_eq!(world.get::<Points>(pointer), Some(&Points(first)), "the second restore names the dead entity");

        // The stand-in is gone too: the third restore maps from the saved id.
        world.despawn(first);
        let report = rows.restore(world, &mut snapshot, &[pointer]);
        let [(saved, second)] = report.recreated[..] else { panic!("one entity re-created: {report:?}") };
        assert_eq!(saved, target, "the report names the saved entity");
        assert_eq!(world.get::<Points>(pointer), Some(&Points(second)), "the third restore names a dead entity");
        assert_eq!(world.get::<Charge>(second), Some(&Charge(4)));
    }

    #[derive(Component, Clone, Debug, PartialEq)]
    struct Fuel(u32);

    impl SnapshotState for Fuel {
        fn encode(&self, out: &mut Vec<u8>) {
            ambition_platformer2d_core::snapshot::put_u32(out, self.0);
        }
        fn decode(reader: &mut ambition_platformer2d_core::snapshot::Reader<'_>) -> Option<Self> {
            Some(Self(reader.u32()?))
        }
    }

    #[derive(Component, Clone, Debug, PartialEq)]
    struct Badge(u32);

    impl SnapshotState for Badge {
        fn encode(&self, out: &mut Vec<u8>) {
            ambition_platformer2d_core::snapshot::put_u32(out, self.0);
        }
        fn decode(reader: &mut ambition_platformer2d_core::snapshot::Reader<'_>) -> Option<Self> {
            Some(Self(reader.u32()?))
        }
    }

    /// HP2: a continuation holds the codec rows and not the cloned rows or
    /// the bindings. Imported, it puts its values on another entity, takes
    /// away a continuation row it does not hold, and leaves the cloned row
    /// and the binding alone; one naming a row this App does not import
    /// writes nothing.
    #[test]
    fn a_continuation_carries_codec_rows_and_not_bindings() {
        let mut app = App::new();
        record_codec_row::<Fuel>(&mut app, "test.fuel");
        record_codec_row::<Badge>(&mut app, "test.badge");
        record_subject_binding(&mut app, "test.badge");
        record_clone_row::<Charge>(&mut app, "test.charge");
        let world = app.world_mut();
        let host = world.spawn((Fuel(3), Badge(1), Charge(9))).id();
        let guest = world.spawn((Badge(2), Charge(4))).id();
        let other = world.spawn((Fuel(8), Badge(5))).id();
        let rows = world.remove_resource::<RoomSnapshotRows>().expect("the rows are recorded");

        let continuation = rows.continuation(world, host);
        assert_eq!(continuation.rows, vec![(row_key("test.fuel"), vec![3, 0, 0, 0])]);
        assert_eq!(rows.held_back(world, host), vec!["test.badge", "test.charge"]);

        rows.import_continuation(world, guest, &continuation).unwrap();
        assert_eq!(world.get::<Fuel>(guest), Some(&Fuel(3)));
        assert_eq!(world.get::<Badge>(guest), Some(&Badge(2)), "the binding was imported");
        assert_eq!(world.get::<Charge>(guest), Some(&Charge(4)), "a cloned row was imported");
        assert_eq!(rows.differing_row(&continuation, &rows.continuation(world, guest)), None);

        rows.import_continuation(world, other, &Continuation::default()).unwrap();
        assert_eq!(world.get::<Fuel>(other), None, "a row the continuation does not hold stayed");

        let foreign = Continuation { rows: vec![(row_key("test.fuel"), vec![1, 0, 0, 0]), (row_key("test.badge"), vec![7, 0, 0, 0])] };
        assert_eq!(rows.import_continuation(world, guest, &foreign), Err(ContinuationFault::UnknownRow(row_key("test.badge"))));
        assert_eq!(world.get::<Fuel>(guest), Some(&Fuel(3)), "a refused continuation wrote a value");
        assert_eq!(rows.differing_row(&foreign, &continuation), Some("test.fuel"));
    }

    #[derive(Component, Clone, Debug, PartialEq)]
    struct Grudge(Option<Entity>);

    impl MapEntities for Grudge {
        fn map_entities<M: EntityMapper>(&mut self, mapper: &mut M) {
            if let Some(entity) = self.0.as_mut() {
                *entity = mapper.get_mapped(*entity);
            }
        }
    }

    impl SnapshotState for Grudge {
        fn encode(&self, out: &mut Vec<u8>) {
            ambition_platformer2d_core::snapshot::put_bool(out, self.0.is_some());
            if let Some(entity) = self.0 {
                out.extend_from_slice(&entity.to_bits().to_le_bytes());
            }
        }
        fn decode(reader: &mut ambition_platformer2d_core::snapshot::Reader<'_>) -> Option<Self> {
            Some(Self(if reader.bool()? { Some(Entity::try_from_bits(reader.u64()?)?) } else { None }))
        }
    }

    /// HP2: a portable row's reference crosses Apps by the referenced
    /// body's `SimId`. Encoded in one World, it is imported in another whose
    /// entities differ, onto the body there with that identity. A reference
    /// to a body the importing World does not hold refuses the continuation
    /// and writes nothing.
    #[test]
    fn a_portable_reference_lands_on_the_body_of_the_same_identity() {
        let record = |app: &mut App| {
            record_clone_row::<Grudge>(app, "test.grudge");
            record_portable_row::<Grudge>(app, "test.grudge");
        };
        let mut host = App::new();
        record(&mut host);
        let world = host.world_mut();
        let alice = world.spawn(SimId::player_slot(0)).id();
        let bob = world.spawn((SimId::player_slot(1), Grudge(Some(alice)))).id();
        let rows = world.remove_resource::<RoomSnapshotRows>().expect("the rows are recorded");
        let continuation = rows.continuation(world, bob);
        assert_eq!(continuation.rows.len(), 1, "the portable row is in the continuation");

        let mut guest = App::new();
        record(&mut guest);
        let world = guest.world_mut();
        world.spawn_empty();
        let alice_here = world.spawn(SimId::player_slot(0)).id();
        let bob_here = world.spawn((SimId::player_slot(1), Grudge(None))).id();
        assert_ne!(alice_here, alice, "premise: the two Worlds' entities differ");
        let rows_here = world.remove_resource::<RoomSnapshotRows>().expect("the rows are recorded");
        rows_here.import_continuation(world, bob_here, &continuation).unwrap();
        assert_eq!(world.get::<Grudge>(bob_here), Some(&Grudge(Some(alice_here))));
        assert_eq!(rows_here.differing_row(&continuation, &rows_here.continuation(world, bob_here)), None);

        world.despawn(alice_here);
        world.get_mut::<Grudge>(bob_here).unwrap().0 = None;
        assert_eq!(
            rows_here.import_continuation(world, bob_here, &continuation),
            Err(ContinuationFault::Undecodable("test.grudge")),
            "a reference to a body this World does not hold was imported"
        );
        assert_eq!(world.get::<Grudge>(bob_here), Some(&Grudge(None)), "a refused continuation wrote a value");
    }

    /// An entity that carried no row when saved, and carries one now, loses it.
    #[test]
    fn a_row_none_of_the_entities_carried_is_taken_away() {
        let mut app = App::new();
        record_clone_row::<Charge>(&mut app, "test.charge");
        let world = app.world_mut();
        let bare = world.spawn_empty().id();
        let rows = world.remove_resource::<RoomSnapshotRows>().expect("the row is recorded");
        let mut snapshot = rows.save(world, &[bare]);
        assert_eq!(snapshot.rows(), 0);
        world.entity_mut(bare).insert(Charge(3));
        rows.restore(world, &mut snapshot, &[bare]);
        assert_eq!(world.get::<Charge>(bare), None);
    }
}
