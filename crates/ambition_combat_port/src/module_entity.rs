//! Module-owned entities: a module asks the world for an entity of a kind it
//! names (a turret, a well), and the world ticks each such entity through
//! the module, until the entity's lifetime ends.
//!
//! The world owns the entity: its identity, its side, its session, its
//! position and its lifetime. The module owns what the entity DOES, and keeps
//! its own state (a cooldown) in records scoped to the entity.

use ambition_extension_sdk::wire::{self, WireError, WireReader};
use ambition_extension_sdk::{Port, PortKey, PortRole};

use crate::special::{number_at, put_params, read_params, text_at};
use crate::{ContactBody, SpecialParam};

/// The request port marker for a new module-owned entity.
///
/// Port card (`docs/planning/engine/extension-domain-contracts.md`):
///
/// * **Operation** — put an entity of kind `kind` at `at`, for `lifetime_s`
///   gameplay seconds. The entity ticks through the entries bound to
///   [`ModuleEntityTickPort`] with the selector `kind`. `half_extents` is
///   the size of the box that bodies touch (zero: a point, which no body
///   touches). `params` are the entity's authored values (a move's params,
///   as [`crate::FighterSpecial`] gives them); the world keeps them on the
///   entity unchanged and gives them back at each tick.
/// * **Owner** — `ambition_abilities::extension`.
/// * **Scope** — the spawner: the body the invocation ran for. The entity
///   takes the spawner's effective side, match team, session and
///   presentation source, frozen at the spawn (the entity outlives its
///   spawner). Its identity is minted from the spawner's identity, and it is
///   in the spawner's live room.
/// * **Time** — `wielded_use` and `technique_execution`. The entity exists at
///   `module_entity_tick` of the same tick.
/// * **Result** — a spawner that cannot name the entity (no `SimId` or no
///   `SimIdCounter`) spawns nothing, and the refusal is logged. A module
///   that asked `Wielder::names_spawns` is never refused.
pub struct SpawnModuleEntityPort;

#[derive(Clone, Debug, PartialEq)]
pub struct ModuleEntitySpawn {
    pub kind: String,
    pub at: [f32; 2],
    pub lifetime_s: f32,
    pub half_extents: [f32; 2],
    pub params: Vec<(String, SpecialParam)>,
}

impl Port for SpawnModuleEntityPort {
    const KEY: PortKey = PortKey::new("ambition.world.spawn_module_entity", 2);
    const ROLE: PortRole = PortRole::Request;
    type Value = ModuleEntitySpawn;

    fn encode(v: &ModuleEntitySpawn, out: &mut Vec<u8>) {
        ambition_extension_sdk::structure::put(v, out)
    }

    fn decode(r: &mut WireReader<'_>) -> Result<ModuleEntitySpawn, WireError> {
        ambition_extension_sdk::structure::read(r)
    }
}

ambition_extension_sdk::port_record! {
    ModuleEntitySpawn {
        /// The entity kind. It selects the entries of `module_entity_tick`.
        kind: String,
        /// The spawn position in world units, +Y down.
        at: [f32; 2],
        /// The maximum lifetime in gameplay seconds.
        lifetime_s: f32,
        /// The contact box half size. Zero gives a point that no body touches.
        half_extents: [f32; 2] = [0.0, 0.0],
        /// The values the entity reads in `this.trigger.params` on each tick.
        params: Vec<(String, SpecialParam)> as ambition_extension_sdk::structure::TextMap<SpecialParam> = Vec::new(),
    }
}

ambition_extension_sdk::script_port!(SpawnModuleEntityPort);

/// The trigger port marker for one tick of a module-owned entity.
///
/// Port card:
///
/// * **Operation** — a module-owned entity lives this tick. The entry's
///   selector is the entity's kind.
/// * **Owner** — `ambition_abilities::extension`, which ages each entity by
///   the gameplay step first, and removes it (with no invocation) when its
///   lifetime ends.
/// * **Scope** — the entity. One invocation for EACH living entity of a bound
///   kind, EACH tick with a gameplay step greater than zero, in the order of
///   (position, remaining lifetime, identity). Records are the entity's and
///   go with it.
/// * **Time** — `module_entity_tick`, after `wielded_use` in the same tick.
///   Requests are consumed this tick.
/// * **Read model** — world units, +Y down. `nearest_enemy` is the centre of
///   the nearest body IN THE ENTITY'S OWN LIVE ROOM whose effective side is
///   `Enemy` and that can be hit (in play, on the playable plane), with ties
///   broken by identity. It is the `Enemy` side, NOT the side hostile to the
///   entity's own side.
///   `params` are the ones of the spawn. `touchers` are the bodies of the
///   entity's own live room whose box meets the entity's box (side to side
///   and top to bottom; a body that stands on a box meets it), that can be
///   hit (in play, on the playable plane), of any side, in identity order.
/// * **Absence** — `nearest_enemy` is `None` when there is no such body.
/// * **Replay** — derived each tick from rollback state.
pub struct ModuleEntityTickPort;

#[derive(Clone, Debug, PartialEq)]
pub struct ModuleEntityTick {
    pub position: [f32; 2],
    /// Seconds of lifetime left, after this tick's aging. Always above zero.
    pub remaining_s: f32,
    pub nearest_enemy: Option<[f32; 2]>,
    pub params: Vec<(String, SpecialParam)>,
    pub touchers: Vec<ContactBody>,
}

impl ModuleEntityTick {
    /// The number at `path` of the spawn's params.
    pub fn number(&self, path: &str) -> Option<f32> {
        number_at(&self.params, path)
    }

    /// The number at `path`, or a fault that names the path.
    pub fn need(&self, path: &'static str) -> Result<f32, ambition_extension_sdk::Fault> {
        self.number(path).ok_or(ambition_extension_sdk::Fault::Module(path.into()))
    }

    /// The text at `path` of the spawn's params.
    pub fn text(&self, path: &str) -> Option<&str> {
        text_at(&self.params, path)
    }
}

impl Port for ModuleEntityTickPort {
    const KEY: PortKey = PortKey::new("ambition.world.module_entity_tick", 2);
    const ROLE: PortRole = PortRole::Trigger;
    type Value = ModuleEntityTick;

    fn encode(v: &ModuleEntityTick, out: &mut Vec<u8>) {
        ambition_extension_sdk::structure::put(v, out)
    }

    fn decode(r: &mut WireReader<'_>) -> Result<ModuleEntityTick, WireError> {
        ambition_extension_sdk::structure::read(r)
    }
}

ambition_extension_sdk::port_record! {
    ModuleEntityTick {
        /// The entity's centre (world units, +Y down).
        position: [f32; 2],
        /// Seconds of lifetime left, after this tick's aging; above zero.
        remaining_s: f32,
        /// The centre of the nearest hittable `Enemy`-side body in the
        /// entity's own live room, or `()` when there is none.
        nearest_enemy: Option<[f32; 2]>,
        /// The spawn's params, by name.
        params: Vec<(String, SpecialParam)> as ambition_extension_sdk::structure::TextMap<SpecialParam>,
        /// The hittable bodies whose box meets the entity's, any side, in
        /// identity order.
        touchers: Vec<ContactBody>,
    }
}

/// The request port marker for ending a module entity before its lifetime.
///
/// Port card:
///
/// * **Operation** — remove the module entity the invocation runs for. Its
///   lifetime is the latest it lives; a module that keeps its own clock (a
///   well that pulls and THEN ages) ends it at the tick it chooses.
/// * **Owner** — `ambition_abilities::extension`.
/// * **Scope** — the invocation's scope. A scope that is not a module entity
///   is not removed, and the refusal is logged.
/// * **Time** — `module_entity_tick`; the entity is gone before the next
///   tick's `module_entity_tick`.
pub struct EndModuleEntityPort;

#[derive(Clone, Debug, PartialEq)]
pub struct EndModuleEntity;

impl Port for EndModuleEntityPort {
    const KEY: PortKey = PortKey::new("ambition.world.end_module_entity", 1);
    const ROLE: PortRole = PortRole::Request;
    type Value = EndModuleEntity;

    fn encode(v: &EndModuleEntity, out: &mut Vec<u8>) {
        ambition_extension_sdk::structure::put(v, out)
    }

    fn decode(r: &mut WireReader<'_>) -> Result<EndModuleEntity, WireError> {
        ambition_extension_sdk::structure::read(r)
    }
}

ambition_extension_sdk::port_record! {
    EndModuleEntity {}
}

ambition_extension_sdk::script_port!(EndModuleEntityPort);

/// The request port marker for a pull toward a point.
///
/// Port card:
///
/// * **Operation** — move each body that the pull reaches toward `center` by
///   the fraction `min(rate * dt, 1)` of its distance, this tick. A body is
///   reached when its centre is within `radius` of `center`, its effective
///   side is `Enemy`, it can be hit (in play, on the playable plane), and it is
///   in the puller's own live room. The
///   move is an external kinematic constraint (ADR 0024): the body's
///   collision step resolves a wall the pull pushes it into.
/// * **Owner** — `ambition_abilities::extension`.
/// * **Time** — `module_entity_tick`, in the body-path `Carry` set: the move
///   is travel the path readers see this tick. Two pulls on one tick apply in
///   request order.
pub struct PullBodiesPort;

#[derive(Clone, Debug, PartialEq)]
pub struct PullBodies {
    pub center: [f32; 2],
    pub radius: f32,
    /// The fraction of the remaining gap closed per second.
    pub rate: f32,
}

ambition_extension_sdk::port_record! {
    PullBodies {
        /// The point bodies are pulled toward (world units, +Y down).
        center: [f32; 2],
        /// How far from `center` a body's centre may be and be pulled.
        radius: f32,
        /// The part of its distance a body closes per second (a move of
        /// `min(rate * dt, 1)` of it this tick).
        rate: f32,
    }
}

ambition_extension_sdk::script_port!(PullBodiesPort);

impl Port for PullBodiesPort {
    const KEY: PortKey = PortKey::new("ambition.world.pull_bodies", 1);
    const ROLE: PortRole = PortRole::Request;
    type Value = PullBodies;

    fn encode(v: &PullBodies, out: &mut Vec<u8>) {
        ambition_extension_sdk::structure::put(v, out)
    }

    fn decode(r: &mut WireReader<'_>) -> Result<PullBodies, WireError> {
        ambition_extension_sdk::structure::read(r)
    }
}

/// The request port marker for a throw of one toucher.
///
/// Port card:
///
/// * **Operation** — the toucher at index `toucher` of this tick's
///   [`ModuleEntityTick::touchers`] leaves at `velocity` (world units per
///   second, +Y down). The velocity is set, not added: a body that falls fast
///   onto the entity is thrown as far as one that walks onto it.
/// * **Owner** — `ambition_abilities::extension`.
/// * **Scope** — the module entity the invocation ran for, and only its
///   touchers of this tick. An index that is not a toucher is refused, and
///   the refusal is logged.
/// * **Time** — `module_entity_tick`; the body integrates the velocity this
///   tick.
pub struct LaunchToucherPort;

#[derive(Clone, Debug, PartialEq)]
pub struct LaunchToucher {
    pub toucher: u32,
    pub velocity: [f32; 2],
}

ambition_extension_sdk::port_record! {
    LaunchToucher {
        /// Which of this tick's `touchers` (its index in the trigger's list).
        toucher: u32,
        /// The velocity it leaves at (world units per second, +Y down); set,
        /// not added.
        velocity: [f32; 2],
    }
}

ambition_extension_sdk::script_port!(LaunchToucherPort);

impl Port for LaunchToucherPort {
    const KEY: PortKey = PortKey::new("ambition.world.launch_toucher", 1);
    const ROLE: PortRole = PortRole::Request;
    type Value = LaunchToucher;

    fn encode(v: &LaunchToucher, out: &mut Vec<u8>) {
        ambition_extension_sdk::structure::put(v, out)
    }

    fn decode(r: &mut WireReader<'_>) -> Result<LaunchToucher, WireError> {
        ambition_extension_sdk::structure::read(r)
    }
}

/// The request port marker for a new module-owned entity that is also an
/// item on the stage.
///
/// Port card:
///
/// * **Operation** — as [`SpawnModuleEntityPort`], and the entity is also
///   the held item `item` at rest at `at`, with `half_extents` as its item
///   box: any body may pick it up and throw it, and the entity is where the
///   item is, whoever holds it (its tick's `position`, and
///   [`OwnedEntitiesPort`]). No body touches it as a module entity (an
///   item's own contacts are [`ItemStatePort`]). An item the game does not
///   register is refused, and the refusal is logged.
/// * **Owner** — `ambition_abilities::extension`.
/// * **Scope** — the spawner, as for [`SpawnModuleEntityPort`]; the entity
///   is the spawner's own ([`OwnedEntitiesPort`]) however it changes hands.
/// * **Time** — `technique_execution`. The entity is first ticked at the
///   next tick's `module_entity_tick`.
pub struct SpawnModuleItemPort;

#[derive(Clone, Debug, PartialEq)]
pub struct ModuleItemSpawn {
    pub kind: String,
    pub item: String,
    pub at: [f32; 2],
    pub lifetime_s: f32,
    pub half_extents: [f32; 2],
    pub params: Vec<(String, SpecialParam)>,
}

impl Port for SpawnModuleItemPort {
    const KEY: PortKey = PortKey::new("ambition.world.spawn_module_item", 1);
    const ROLE: PortRole = PortRole::Request;
    type Value = ModuleItemSpawn;

    fn encode(v: &ModuleItemSpawn, out: &mut Vec<u8>) {
        wire::put_str(out, &v.kind);
        wire::put_str(out, &v.item);
        wire::put_vec2(out, v.at);
        wire::put_f32(out, v.lifetime_s);
        wire::put_vec2(out, v.half_extents);
        put_params(out, &v.params);
    }

    fn decode(r: &mut WireReader<'_>) -> Result<ModuleItemSpawn, WireError> {
        Ok(ModuleItemSpawn {
            kind: r.str()?.to_owned(),
            item: r.str()?.to_owned(),
            at: r.vec2()?,
            lifetime_s: r.f32()?,
            half_extents: r.vec2()?,
            params: read_params(r)?,
        })
    }
}

/// The observation port marker for the item a module entity is.
///
/// Port card:
///
/// * **Operation** — `in_world` while the item is loose on the stage (not in
///   a hand); `impact_speed` is how fast it was going when it last struck
///   something: the speed of the tick geometry stopped it (it stays while
///   the item rests), the speed of a body its path entered this tick, or the
///   speed into a surface it bounced off this tick, whichever is greater; `0`
///   for an item that rests without having struck anything.
/// * **Owner** — `ambition_abilities::module_entity`.
/// * **Scope** — the module entity the invocation ran for.
/// * **Time** — offered in `module_entity_tick`, after the items moved this
///   tick.
/// * **Absence** — absent for a scope that is not an item.
pub struct ItemStatePort;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ItemState {
    pub in_world: bool,
    pub impact_speed: f32,
}

impl Port for ItemStatePort {
    const KEY: PortKey = PortKey::new("ambition.world.item_state", 1);
    const ROLE: PortRole = PortRole::Observation;
    type Value = ItemState;

    fn encode(v: &ItemState, out: &mut Vec<u8>) {
        wire::put_bool(out, v.in_world);
        wire::put_f32(out, v.impact_speed);
    }

    fn decode(r: &mut WireReader<'_>) -> Result<ItemState, WireError> {
        Ok(ItemState { in_world: r.bool()?, impact_speed: r.f32()? })
    }
}

/// The observation port marker for the module entities a body spawned.
///
/// Port card:
///
/// * **Operation** — each living module entity the body the invocation ran
///   for spawned: its `kind`, where it is (an item: where the item is), how
///   long it has lived (`age_s`, gameplay seconds), and its `handle`, the
///   credit that names it ([`crate::BlastPort`]) and the name
///   [`EndOwnedEntityPort`] ends it by. A spawn stays its spawner's however
///   it changes hands.
/// * **Owner** — `ambition_abilities::module_entity`.
/// * **Scope** — the spawner.
/// * **Time** — offered in `technique_execution`; read when the entry runs.
/// * **Read model** — in the order of the entities' simulation identity.
/// * **Absence** — an empty list for a body that has spawned none.
pub struct OwnedEntitiesPort;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct OwnedEntities {
    pub entities: Vec<OwnedEntity>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct OwnedEntity {
    pub kind: String,
    pub position: [f32; 2],
    pub age_s: f32,
    pub handle: u64,
}

impl Port for OwnedEntitiesPort {
    const KEY: PortKey = PortKey::new("ambition.world.owned_entities", 1);
    const ROLE: PortRole = PortRole::Observation;
    type Value = OwnedEntities;

    fn encode(v: &OwnedEntities, out: &mut Vec<u8>) {
        wire::put_u32(out, v.entities.len() as u32);
        for owned in &v.entities {
            wire::put_str(out, &owned.kind);
            wire::put_vec2(out, owned.position);
            wire::put_f32(out, owned.age_s);
            wire::put_u64(out, owned.handle);
        }
    }

    fn decode(r: &mut WireReader<'_>) -> Result<OwnedEntities, WireError> {
        let count = r.read_len()?;
        let mut entities = Vec::with_capacity(count);
        for _ in 0..count {
            entities.push(OwnedEntity {
                kind: r.str()?.to_owned(),
                position: r.vec2()?,
                age_s: r.f32()?,
                handle: r.u64()?,
            });
        }
        Ok(OwnedEntities { entities })
    }
}

/// The request port marker for ending a module entity a body spawned.
///
/// Port card:
///
/// * **Operation** — remove the module entity that `handle` names
///   ([`OwnedEntitiesPort`]).
/// * **Owner** — `ambition_abilities::module_entity`.
/// * **Scope and grant** — the spawner, and only an entity it spawned: a
///   handle that names no entity of the scope's is refused, and the refusal
///   is logged.
/// * **Time** — `technique_execution`; the entity is gone before the next
///   tick.
pub struct EndOwnedEntityPort;

#[derive(Clone, Debug, PartialEq)]
pub struct EndOwnedEntity {
    pub handle: u64,
}

impl Port for EndOwnedEntityPort {
    const KEY: PortKey = PortKey::new("ambition.world.end_owned_entity", 1);
    const ROLE: PortRole = PortRole::Request;
    type Value = EndOwnedEntity;

    fn encode(v: &EndOwnedEntity, out: &mut Vec<u8>) {
        wire::put_u64(out, v.handle);
    }

    fn decode(r: &mut WireReader<'_>) -> Result<EndOwnedEntity, WireError> {
        Ok(EndOwnedEntity { handle: r.u64()? })
    }
}

/// The request port marker for moving a module entity.
///
/// Port card:
///
/// * **Operation** — the module entity the invocation ran for is at `to`
///   (world units, +Y down). A module that flies its entity keeps its own
///   velocity, and moves the entity by it.
/// * **Owner** — `ambition_abilities::module_entity`.
/// * **Scope** — the invocation's scope. A scope that is not a module
///   entity, an entity that is an item (it is where its item is), and a
///   point that is not finite are refused, and the refusal is logged.
/// * **Time** — `module_entity_tick`. The entity is at `to` for what reads
///   it later in the tick and for its next tick: its touchers there are the
///   bodies at `to`.
pub struct MoveModuleEntityPort;

#[derive(Clone, Debug, PartialEq)]
pub struct MoveModuleEntity {
    pub to: [f32; 2],
}

impl Port for MoveModuleEntityPort {
    const KEY: PortKey = PortKey::new("ambition.world.move_module_entity", 1);
    const ROLE: PortRole = PortRole::Request;
    type Value = MoveModuleEntity;

    fn encode(v: &MoveModuleEntity, out: &mut Vec<u8>) {
        wire::put_vec2(out, v.to);
    }

    fn decode(r: &mut WireReader<'_>) -> Result<MoveModuleEntity, WireError> {
        Ok(MoveModuleEntity { to: r.vec2()? })
    }
}

/// The observation port marker for the body that spawned a module entity.
///
/// Port card:
///
/// * **Operation** — `credit` names the spawner ([`crate::BlastPort`]), and
///   `stick` is what its player holds, the steering axis of its control
///   frame in the body's own axes (`+x` its side, `+y` toward its feet): the
///   axis is live while a move roots the body, so a body can fly what it
///   spawned while it stands still.
/// * **Owner** — `ambition_abilities::module_entity`.
/// * **Scope** — the module entity the invocation ran for.
/// * **Time** — offered in `module_entity_tick`.
/// * **Absence** — `credit` is `0` and `stick` is zero when the spawner is
///   not in the world (it left the match) or the entity has none; `stick` is
///   zero for a spawner with no control frame.
pub struct SpawnerBodyPort;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SpawnerBody {
    pub credit: u64,
    pub stick: [f32; 2],
}

impl Port for SpawnerBodyPort {
    const KEY: PortKey = PortKey::new("ambition.world.spawner_body", 1);
    const ROLE: PortRole = PortRole::Observation;
    type Value = SpawnerBody;

    fn encode(v: &SpawnerBody, out: &mut Vec<u8>) {
        wire::put_u64(out, v.credit);
        wire::put_vec2(out, v.stick);
    }

    fn decode(r: &mut WireReader<'_>) -> Result<SpawnerBody, WireError> {
        Ok(SpawnerBody { credit: r.u64()?, stick: r.vec2()? })
    }
}

/// The observation port marker for the foes of the body that spawned a
/// module entity, each named durably.
///
/// Port card:
///
/// * **Operation** — each body the spawner may aim at (the relation
///   `ambition.combat.foes` answers for the spawner), with its credit (the
///   name [`crate::BlastPort`] and [`ToucherCreditsPort`] use, kept across a
///   rewind and the same on every peer), its centre and its size, in identity
///   order. A module that locks one foe keeps the credit and finds it here
///   each tick; a foe that leaves is gone from the list.
/// * **Owner** — `ambition_abilities::module_entity`, from
///   `ambition_combat::extension::targets`.
/// * **Scope** — the module entity the invocation ran for.
/// * **Time** — offered in `module_entity_tick`.
/// * **Read model** — world units, +Y down.
/// * **Absence** — an empty list when the spawner is not in the world or has
///   no foe; a foe with no simulation identity cannot be named and is left
///   out.
pub struct SpawnerFoesPort;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SpawnerFoes {
    pub foes: Vec<MarkedFoe>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MarkedFoe {
    pub credit: u64,
    pub position: [f32; 2],
    pub size: [f32; 2],
}

impl Port for SpawnerFoesPort {
    const KEY: PortKey = PortKey::new("ambition.world.spawner_foes", 1);
    const ROLE: PortRole = PortRole::Observation;
    type Value = SpawnerFoes;

    fn encode(v: &SpawnerFoes, out: &mut Vec<u8>) {
        wire::put_u32(out, v.foes.len() as u32);
        for foe in &v.foes {
            wire::put_u64(out, foe.credit);
            wire::put_vec2(out, foe.position);
            wire::put_vec2(out, foe.size);
        }
    }

    fn decode(r: &mut WireReader<'_>) -> Result<SpawnerFoes, WireError> {
        let count = r.read_len()?;
        let mut foes = Vec::with_capacity(count);
        for _ in 0..count {
            foes.push(MarkedFoe { credit: r.u64()?, position: r.vec2()?, size: r.vec2()? });
        }
        Ok(SpawnerFoes { foes })
    }
}

/// The observation port marker for who the touchers of a module entity are.
///
/// Port card:
///
/// * **Operation** — the credit of each of this tick's
///   [`ModuleEntityTick::touchers`], in the same order: the name a blast is
///   credited by ([`crate::BlastPort`]) and the one [`SpawnerBodyPort`]
///   gives, so a module can tell its spawner from a rival.
/// * **Owner** — `ambition_abilities::module_entity`.
/// * **Scope** — the module entity the invocation ran for.
/// * **Time** — offered in `module_entity_tick`.
/// * **Absence** — `0` for a toucher with no simulation identity; an empty
///   list for an entity nothing touches.
pub struct ToucherCreditsPort;

impl Port for ToucherCreditsPort {
    const KEY: PortKey = PortKey::new("ambition.world.toucher_credits", 1);
    const ROLE: PortRole = PortRole::Observation;
    type Value = Vec<u64>;

    fn encode(v: &Vec<u64>, out: &mut Vec<u8>) {
        wire::put_u32(out, v.len() as u32);
        for credit in v {
            wire::put_u64(out, *credit);
        }
    }

    fn decode(r: &mut WireReader<'_>) -> Result<Vec<u64>, WireError> {
        let count = r.read_len()?;
        (0..count).map(|_| r.u64()).collect()
    }
}

#[cfg(test)]
mod tests {

    /// Described structurally, the three module-entity requests keep the
    /// bytes their hand-written codecs published.
    #[test]
    fn the_described_module_entity_requests_keep_their_bytes() {
        let mut out = Vec::new();
        EndModuleEntityPort::encode(&EndModuleEntity, &mut out);
        assert!(out.is_empty());

        let pull = PullBodies { center: [1.5, -2.0], radius: 64.0, rate: 3.0 };
        let (mut described, mut by_hand) = (Vec::new(), Vec::new());
        PullBodiesPort::encode(&pull, &mut described);
        wire::put_vec2(&mut by_hand, pull.center);
        wire::put_f32(&mut by_hand, pull.radius);
        wire::put_f32(&mut by_hand, pull.rate);
        assert_eq!(described, by_hand);
        let mut r = WireReader::new(&described);
        assert_eq!(PullBodiesPort::decode(&mut r).unwrap(), pull);
        r.finish().unwrap();

        let launch = LaunchToucher { toucher: 3, velocity: [120.0, -480.0] };
        let (mut described, mut by_hand) = (Vec::new(), Vec::new());
        LaunchToucherPort::encode(&launch, &mut described);
        wire::put_u32(&mut by_hand, launch.toucher);
        wire::put_vec2(&mut by_hand, launch.velocity);
        assert_eq!(described, by_hand);
        let mut r = WireReader::new(&described);
        assert_eq!(LaunchToucherPort::decode(&mut r).unwrap(), launch);
        r.finish().unwrap();
    }
    use super::*;

    /// The item and flight ports decode to what was encoded.
    #[test]
    fn module_item_values_survive_the_wire() {
        fn round_trip<P: Port>(value: P::Value) -> P::Value {
            let mut out = Vec::new();
            P::encode(&value, &mut out);
            let mut r = WireReader::new(&out);
            let back = P::decode(&mut r).unwrap();
            r.finish().unwrap();
            back
        }
        let spawn = ModuleItemSpawn {
            kind: "smash.mine".into(),
            item: "polygon_mine".into(),
            at: [3.0, -4.0],
            lifetime_s: 1.0e6,
            half_extents: [6.0, 6.0],
            params: vec![("arm_s".to_owned(), SpecialParam::Number(0.5))],
        };
        assert_eq!(round_trip::<SpawnModuleItemPort>(spawn.clone()), spawn);
        let state = ItemState { in_world: true, impact_speed: 310.0 };
        assert_eq!(round_trip::<ItemStatePort>(state), state);
        let owned = OwnedEntities {
            entities: vec![OwnedEntity { kind: "smash.mine".into(), position: [1.0, 2.0], age_s: 0.75, handle: u64::MAX - 1 }],
        };
        assert_eq!(round_trip::<OwnedEntitiesPort>(owned.clone()), owned);
        assert_eq!(round_trip::<EndOwnedEntityPort>(EndOwnedEntity { handle: 9 }), EndOwnedEntity { handle: 9 });
        let to = MoveModuleEntity { to: [-2.5, 40.0] };
        assert_eq!(round_trip::<MoveModuleEntityPort>(to.clone()), to);
        let spawner = SpawnerBody { credit: u64::MAX, stick: [-1.0, 0.5] };
        assert_eq!(round_trip::<SpawnerBodyPort>(spawner), spawner);
        assert_eq!(round_trip::<ToucherCreditsPort>(vec![0, 7, u64::MAX]), vec![0, 7, u64::MAX]);
        let foes = SpawnerFoes { foes: vec![MarkedFoe { credit: u64::MAX, position: [1.0, -2.0], size: [20.0, 48.0] }] };
        assert_eq!(round_trip::<SpawnerFoesPort>(foes.clone()), foes);
    }

    #[test]
    fn module_entity_values_survive_the_wire() {
        let spawn = ModuleEntitySpawn {
            kind: "sentry".into(),
            at: [3.0, -4.0],
            lifetime_s: 5.0,
            half_extents: [20.0, 6.0],
            params: vec![
                ("uses".to_owned(), SpecialParam::Number(3.0)),
                ("vfx".to_owned(), SpecialParam::Text("spring_pop".to_owned())),
            ],
        };
        let mut out = Vec::new();
        SpawnModuleEntityPort::encode(&spawn, &mut out);
        let mut expected = Vec::new();
        wire::put_str(&mut expected, &spawn.kind);
        wire::put_vec2(&mut expected, spawn.at);
        wire::put_f32(&mut expected, spawn.lifetime_s);
        wire::put_vec2(&mut expected, spawn.half_extents);
        put_params(&mut expected, &spawn.params);
        assert_eq!(out, expected, "the structural description keeps the published wire format");
        let mut r = WireReader::new(&out);
        assert_eq!(SpawnModuleEntityPort::decode(&mut r).unwrap(), spawn);
        r.finish().unwrap();

        for nearest_enemy in [None, Some([7.0, 8.0])] {
            let tick = ModuleEntityTick {
                position: [1.0, 2.0],
                remaining_s: 0.5,
                nearest_enemy,
                params: spawn.params.clone(),
                touchers: vec![ContactBody { position: [1.0, -10.0], size: [28.0, 40.0], velocity: [0.0, 90.0] }],
            };
            assert_eq!(tick.number("uses"), Some(3.0));
            assert_eq!(tick.text("vfx"), Some("spring_pop"));
            let mut out = Vec::new();
            ModuleEntityTickPort::encode(&tick, &mut out);
            let mut r = WireReader::new(&out);
            assert_eq!(ModuleEntityTickPort::decode(&mut r).unwrap(), tick);
            r.finish().unwrap();
        }

        let pull = PullBodies {
            center: [5.0, 6.0],
            radius: 220.0,
            rate: 5.0,
        };
        let mut out = Vec::new();
        PullBodiesPort::encode(&pull, &mut out);
        let mut r = WireReader::new(&out);
        assert_eq!(PullBodiesPort::decode(&mut r).unwrap(), pull);
        r.finish().unwrap();

        let launch = LaunchToucher { toucher: 2, velocity: [0.0, -900.0] };
        let mut out = Vec::new();
        LaunchToucherPort::encode(&launch, &mut out);
        let mut r = WireReader::new(&out);
        assert_eq!(LaunchToucherPort::decode(&mut r).unwrap(), launch);
        r.finish().unwrap();
    }
}

ambition_extension_sdk::script_port!(ModuleEntityTickPort);
