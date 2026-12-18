//! Lifecycle markers shared by simulation and presentation.
//!
//! Scope sweeps are presence-driven; entities that survive every scope carry no scope marker.

use bevy::prelude::*;

/// A sprite that both world renderers draw at its world position and order.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct WorldSprite;

/// A world sprite that changes color. It can keep its own card material.
#[derive(Component, Default)]
#[require(WorldSprite)]
pub struct AnimatedWorldSpriteTint;

/// Despawn when the current authored room unloads.
#[derive(Component, Default)]
pub struct RoomScopedEntity;

/// Does a custody row survive a process restart?
///
/// ⛔⛤ **IT USED TO BE AN ABSENCE, AND THAT MADE THE DEFAULT SILENT.** The save
/// decided durability by asking whether the SUBJECT carried
/// `ambition_held_items::ItemCustody` — a marker belonging to another domain
/// entirely. Both producers were correct, and the accepted-control writer map
/// named the real risk in writing: *"a third producer therefore becomes
/// non-durable by default, and it becomes non-durable SILENTLY. Anyone who adds
/// one must decide durability on purpose, because the save filter will not
/// ask."*
///
/// ⇒ It asks now. There is no `Default`: a writer cannot construct
/// [`InCustodyOf`] without saying which of these it means.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CustodyDurability {
    /// The owning domain saves this custody and applies it again on load, so the
    /// occurrence row crosses the durable horizon. An ITEM in a hand.
    Restored,
    /// Session state. A grip on a mount, a limb, a possession — the loader does
    /// not put a rider back on a mount, so a durable row saying *"somebody holds
    /// this body"* would be a claim the loader cannot answer.
    SessionOnly,
}

/// Suspends room residency while this entity is in another entity's custody.
///
/// The entity keeps [`RoomScopedEntity`], so reset/scope queries still see it;
/// [`RoomResident`] excludes it only from room-transition sweeps. Ending custody
/// resumes residency in whichever room is then active. The custodian is generic
/// body vocabulary, not an item-specific relationship.
///
/// ⭐⭐ **ONE FACT, TWO PRODUCERS, AND THEY DIFFER IN DURABILITY** — which is why
/// [`Self::durability`] is a field and not a second component. The fact is
/// *"room residency is suspended, because another entity holds this one"*;
/// `ambition_held_items` writes it for the holder of an ITEM and
/// `body_custody::project_body_custody` for riders, limbs and possessed BODIES.
/// A second component would be a second spelling of one relation, and a fork
/// drifts.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct InCustodyOf {
    pub custodian: Entity,
    /// Whether this row crosses the save boundary. ⛔ STATED BY THE PRODUCER,
    /// never inferred from what else the subject happens to carry.
    pub durability: CustodyDurability,
}

/// An entity whose own domain writes its [`InCustodyOf`] (an item, which the
/// item domain projects from its custody). The bodies' projection
/// (`body_custody::project_body_custody`) leaves it alone and names no
/// owner.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CustodyProjectedByOwner;

impl bevy::ecs::entity::MapEntities for InCustodyOf {
    fn map_entities<M: bevy::ecs::entity::EntityMapper>(&mut self, mapper: &mut M) {
        self.custodian = mapper.get_mapped(self.custodian);
    }
}

/// The entities that go with `roots` when they change rooms: the roots and
/// everything in their custody, followed through custody to the end (what a
/// body holds, rides or wears, and what that holds). `edges` are
/// (entity, custodian) pairs. One rule for every road that moves a body to
/// another room, so a crossing and a return cannot carry different sets.
pub fn custody_closure(
    roots: impl IntoIterator<Item = Entity>,
    edges: &[(Entity, Entity)],
) -> std::collections::BTreeSet<Entity> {
    let mut moving: std::collections::BTreeSet<Entity> = roots.into_iter().collect();
    loop {
        let before = moving.len();
        for (entity, custodian) in edges {
            if moving.contains(custodian) {
                moving.insert(*entity);
            }
        }
        if moving.len() == before {
            return moving;
        }
    }
}

/// A room resident its owner takes down itself, because a plain despawn is
/// not safe for it (a physics body must leave the solver first). Retiring its
/// room marks it [`RoomRetired`] instead of despawning it; its owner sees the
/// mark and finishes.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct RetiredByOwner;

/// The room of a [`RetiredByOwner`] resident has retired: its owner takes it
/// down now.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct RoomRetired;

/// Room-scoped entities currently resident in the room.
///
/// Room-transition sweeps use this filter; full world/session resets intentionally do not.
pub type RoomResident = (With<RoomScopedEntity>, Without<InCustodyOf>);

/// Ordering boundary after all body-side [`InCustodyOf`] derivation for this tick.
///
/// Item residency reads body custody, so consumers that inspect a custodian's
/// [`RoomResident`] status run after this set. Ordering against this semantic
/// boundary remains valid if the owning derive moves between systems or crates.
/// In compositions without a body-custody derive, `.after(BodyCustodySettled)` is a no-op.
#[derive(SystemSet, Debug, Hash, PartialEq, Eq, Clone, Copy)]
pub struct BodyCustodySettled;

/// Rendered entity scoped to the current room.
///
/// Requiring [`RoomScopedEntity`] gives presentation entities the same teardown as simulation.
#[derive(Component, Default, Clone)]
#[require(RoomScopedEntity)]
pub struct RoomVisual;

/// Despawn when the named game mode deactivates.
///
/// Mode-scoped entities survive room transitions within that mode, unlike
/// [`RoomScopedEntity`], but do not survive mode changes for the session.
#[derive(Component, Clone, Debug, PartialEq, Eq)]
pub struct ModeScopedEntity(pub String);

/// Marker on a rendered player sprite entity.
#[derive(Component, Clone, Default)]
pub struct PlayerVisual;

/// WHOSE BODY THIS DRAWABLE DRAWS — the one way to ask.
///
/// ⛔⛔ THE SAME FACT WAS SPELLED THREE WAYS AND OMITTED ONCE. Measured
/// 2026-09-06 across `ambition_render`: `FlylineVisual { body }`,
/// `TrapdoorVisual { body }` and `TetherVisual { body }` say `body`;
/// `HitFlashOverlay { source }` says `source`; `SlashVisual { owner }` (twice)
/// says `owner`; and `MorphBallVisual` records NO owner at all, because it is a
/// per-session singleton. Five families, three names, one silence.
///
/// ⇒ **A consumer could not ask "what else draws this body?", because there was
/// no question to ask.** That is why portal composition sees only the base
/// `FeatureVisual` / `PlayerVisual` sprite: a far-side character can have its
/// base art correctly clipped while its hit-flash silhouette draws whole over
/// the pane, and a MORPHED player bypasses portal composition entirely — the ball
/// sits at `WORLD_Z_PLAYER + 0.05`, far above the portal band pinned at or below
/// `WORLD_Z_DUMMY`.
///
/// ⭐ THIS LIVES IN `shared_tangle` BECAUSE OF THE DEPENDENCY DIRECTION, not by
/// preference: `ambition_render` depends on `ambition_portal2d_presentation`, so
/// a component defined in the render crate is invisible to the compositor that
/// needs to read it. Both crates already depend on this one — the same reason
/// `PlayerVisual` above sits here.
///
/// ⚠ IT DOES NOT REPLACE A DRAWABLE'S OWN DATA. `TetherVisual` still needs to
/// know which body is reaching in order to place its line; what moves here is the
/// ANSWER to "whose body", so a consumer that does not care about tethers can
/// still ask it.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct PresentationOf(pub Entity);

/// PUBLISH THIS BODY'S POSE READ MODEL — which row it draws, which clip, which
/// frame — whether or not anything is rendering.
///
/// ⛔⛔ THE POSE READ MODEL WAS GATED ON [`PlayerVisual`], AND A MATCH FIGHTER
/// NEVER RECEIVES ONE. `PlayerVisual` is granted in exactly one production place
/// — the exploration player's avatar — so `BodyPoseView` was simply not built
/// for a seated `MatchSeat` body. A headless diagnostic could therefore say
/// where a fighter was and what move it was playing, but not which POSE, CLIP
/// and FRAME the game intends to draw, and the moveset inspector reconstructed
/// that in JavaScript from sprite sheets.
///
/// ⭐ IT IS A SEPARATE MARKER AND NOT A WIDER `PlayerVisual` GRANT. That marker
/// means "this is the player's own drawn avatar" and other presentation keys on
/// it; handing it to every seat would turn those on too. This one says only the
/// thing the read model needs, and says it for any body somebody wants a pose
/// answer about.
///
/// ⛔ IT DOES NOT IMPLY A RENDERER. `BodyPoseView` is a pure function of sim
/// state rebuilt every tick, declared rollback-DERIVED, so a `NoWindow`
/// composition publishes it exactly as a windowed one does — which is the whole
/// point: the engine's animation decision becomes readable without a rasterizer.
#[derive(Component, Clone, Default)]
pub struct PosedBody;

/// Simulation-side feature entity spawned from the active room.
///
/// Presentation visuals remain separate and join live state by `FeatureId`.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FeatureSimEntity;

/// Rendered loading-zone indicator keyed by zone `id`.
#[derive(Component, Clone, Debug)]
pub struct LoadingZoneVisual {
    pub id: String,
}
