//! Each admitted connection owns its map convention
//! (`docs/planning/engine/portal-pair-identity-and-aperture.md`, "The
//! connection owns its map convention").
//!
//! A portal states a [`PortalConventionPolicy`]; a connection resolves one
//! [`MapConvention`] from its two ends' policies when it is established and
//! keeps it for its whole life ([`PortalConnection`]): the hosts may move and
//! the gravity zones may change, and its map stays the one it was admitted
//! with. Both directed links carry the same convention, so each map is the
//! other's inverse. Replacing an end makes a new connection, which resolves
//! again.

use ambition_platformer2d_core::frame::MapConvention;
use ambition_platformer2d_shared_tangle::gravity::GravityCtx;
use bevy::prelude::*;

use crate::rooms::{PortalRoom, PortalRooms};
use crate::types::{stable_portal_order, PlacedPortal};
use crate::PortalTuning;

/// How a portal's connection chooses its map convention.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq, Reflect)]
pub enum PortalConventionPolicy {
    /// det +1: the entry chart rotates into the exit. The default of an
    /// authored portal (maintainer decision 2026-08-08).
    #[default]
    Rotation,
    /// det −1: the along-surface direction is kept and the world beyond is
    /// mirrored.
    Reflection,
    /// The orthogonal map that keeps "up" most nearly up between the two
    /// ends, by the gravity on each one's open side when the connection is
    /// established ([`automatic_convention`]). The default of a gun's pair.
    Automatic,
}

impl PortalConventionPolicy {
    /// The policy an authored `convention` field names (`rotation`,
    /// `reflection`, `automatic`); `None` for any other word.
    pub fn from_name(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "rotation" => Some(Self::Rotation),
            "reflection" => Some(Self::Reflection),
            "automatic" | "auto" => Some(Self::Automatic),
            _ => None,
        }
    }

    /// The policy of a connection whose ends state `self` and `other`: an
    /// explicit end decides over an automatic one; two explicit ends that
    /// disagree take the authored default, rotation.
    pub fn joined(self, other: Self) -> Self {
        match (self, other) {
            (Self::Automatic, other) | (other, Self::Automatic) => other,
            (a, b) if a == b => a,
            _ => Self::Rotation,
        }
    }
}

/// The convention a connection resolved, on each of its two ends, naming the
/// other end. It is kept while the same two ends are paired; a pairing it does
/// not name is a new connection and resolves again.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct PortalConnection {
    pub partner: Entity,
    pub convention: MapConvention,
}

impl bevy::ecs::entity::MapEntities for PortalConnection {
    fn map_entities<M: bevy::ecs::entity::EntityMapper>(&mut self, mapper: &mut M) {
        self.partner = mapper.get_mapped(self.partner);
    }
}

/// One end of a connection as the automatic policy reads it: the unit tangent
/// of its opening (`(-normal.y, normal.x)`, the frame `Sim2::through` maps)
/// and the local up on its open side (minus the gravity there), or `None`
/// where there is no gravity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EndFrame {
    pub tangent: Vec2,
    pub up: Option<Vec2>,
}

impl EndFrame {
    /// The end with outward `normal` and `gravity` (a direction, any length;
    /// zero for none) sampled on its open side.
    pub fn new(normal: Vec2, gravity: Vec2) -> Self {
        let normal = normal.normalize_or_zero();
        let up = (-gravity).try_normalize();
        Self { tangent: Vec2::new(-normal.y, normal.x), up }
    }
}

/// The convention whose map carries the source's up most nearly onto the
/// destination's up.
///
/// The map takes the source normal onto minus the destination normal under
/// either convention, and the source tangent onto plus (reflection) or minus
/// (rotation) the destination tangent. With `us = a·ns + b·ts` and
/// `ud = c·nd + d·td`, the transported up meets `ud` in `−a·c ± b·d`, so
/// reflection is the closer map exactly when `dot(us, ts) · dot(ud, td) > 0`.
/// A tie (`0`: a floor and a ceiling) or an end with no gravity takes
/// rotation.
pub fn automatic_convention(source: EndFrame, destination: EndFrame) -> MapConvention {
    let (Some(us), Some(ud)) = (source.up, destination.up) else {
        return MapConvention::Rotation;
    };
    if us.dot(source.tangent) * ud.dot(destination.tangent) > 0.0 {
        MapConvention::Reflection
    } else {
        MapConvention::Rotation
    }
}

/// The convention a connection with `policy` resolves.
pub fn resolve_convention(policy: PortalConventionPolicy, source: EndFrame, destination: EndFrame) -> MapConvention {
    match policy {
        PortalConventionPolicy::Rotation => MapConvention::Rotation,
        PortalConventionPolicy::Reflection => MapConvention::Reflection,
        PortalConventionPolicy::Automatic => automatic_convention(source, destination),
    }
}

/// How far beyond its plane, on its open side, an end's gravity is read: past
/// its thickness, in the room a body arrives in.
const GRAVITY_SAMPLE_BEYOND: f32 = 1.0;

/// One end as the resolver reads it.
struct End {
    entity: Entity,
    portal: PlacedPortal,
    policy: PortalConventionPolicy,
    connection: Option<PortalConnection>,
}

/// Establish each pair's connection, and keep the ones that are.
///
/// Runs in `PortalSet::Pose` after the links resolve, so every reader of the
/// tick's pairs (carve, bodies, transit, carry, views) sees the convention
/// written here. A pair whose two ends name each other in a
/// [`PortalConnection`] with one convention keeps it, whatever its hosts and
/// the gravity did since. Any other pair is a new connection: its policy is
/// the two ends' policies joined ([`PortalConventionPolicy::joined`], or the
/// dev override in [`PortalTuning::convention_override`]), and an automatic
/// policy reads [`GravityCtx::dir_at`] on each end's open side now. An end
/// with no partner loses its connection and keeps the convention it was last
/// admitted with, so a closing pair's straddlers and eviction see the old map.
#[allow(clippy::type_complexity)]
pub fn resolve_portal_connections(
    mut commands: Commands,
    mut portals: Query<(Entity, &mut PlacedPortal, Option<&PortalConventionPolicy>, Option<&PortalConnection>)>,
    live: PortalRooms,
    gravity: GravityCtx,
    tuning: Option<Res<PortalTuning>>,
    // A changed dev override is a topology edit: every connection resolves
    // again under it.
    mut last_override: Local<Option<Option<crate::PortalConvention>>>,
) {
    let overridden = tuning.as_deref().and_then(|tuning| tuning.convention_override);
    let edited = last_override.is_some_and(|last| last != overridden);
    *last_override = Some(overridden);
    let mut rooms: std::collections::BTreeMap<PortalRoom, Vec<End>> = Default::default();
    for (entity, portal, policy, connection) in &portals {
        if !live.allows(entity) { continue; }
        rooms.entry(live.of(entity)).or_default().push(End {
            entity, portal: portal.clone(), policy: policy.copied().unwrap_or_default(), connection: connection.copied(),
        });
    }
    let mut writes: Vec<(Entity, Option<PortalConnection>)> = Vec::new();
    for (room, ends) in &mut rooms {
        ends.sort_by(|a, b| stable_portal_order(&a.portal, &b.portal).then(a.entity.cmp(&b.entity)));
        // The end `find_portal` takes for a channel: the first in stable order.
        let partner = |i: usize| ends.iter().position(|e| e.portal.channel == ends[i].portal.channel.partner());
        for i in 0..ends.len() {
            let end = &ends[i];
            let Some(j) = partner(i).filter(|&j| j != i && partner(j) == Some(i)) else {
                if end.connection.is_some() { writes.push((end.entity, None)); }
                continue;
            };
            let other = &ends[j];
            // Each pair once, from the end whose channel orders first.
            if end.portal.channel > other.portal.channel { continue; }
            let kept = match (end.connection, other.connection) {
                (Some(a), Some(b)) if !edited && a.partner == other.entity && b.partner == end.entity
                    && a.convention == b.convention => Some(a.convention),
                _ => None,
            };
            let convention = kept.unwrap_or_else(|| {
                let policy = match overridden {
                    Some(crate::PortalConvention::Rotation) => PortalConventionPolicy::Rotation,
                    Some(crate::PortalConvention::Reflection) => PortalConventionPolicy::Reflection,
                    None => end.policy.joined(other.policy),
                };
                let frame = |p: &PlacedPortal| {
                    let open_side = p.pos + p.normal * (p.half_thickness + GRAVITY_SAMPLE_BEYOND);
                    EndFrame::new(p.normal, gravity.dir_at(*room, open_side))
                };
                resolve_convention(policy, frame(&end.portal), frame(&other.portal))
            });
            for (this, that) in [(end, other), (other, end)] {
                let connection = PortalConnection { partner: that.entity, convention };
                if this.connection != Some(connection) { writes.push((this.entity, Some(connection))); }
                if this.portal.convention != convention {
                    if let Ok((_, mut placed, _, _)) = portals.get_mut(this.entity) { placed.convention = convention; }
                }
            }
        }
    }
    for (entity, connection) in writes {
        match connection {
            Some(connection) => { commands.entity(entity).insert(connection); }
            None => { commands.entity(entity).remove::<PortalConnection>(); }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_platformer2d_core::frame::{PortalAperture, PortalFrame, Sim2};

    /// y is down: gravity `+y`.
    const DOWN: Vec2 = Vec2::Y;

    fn aperture(at: Vec2, normal: Vec2) -> PortalAperture {
        PortalAperture { frame: PortalFrame::fixed(at, normal), half_length: 40.0 }
    }

    /// How far up the source's up lands from the destination's up through
    /// the connection's map (1: exactly up).
    fn upright(convention: MapConvention, ns: Vec2, gs: Vec2, nd: Vec2, gd: Vec2) -> f32 {
        let map = Sim2::through(&aperture(Vec2::ZERO, ns), &aperture(Vec2::new(500.0, 0.0), nd), convention).unwrap();
        map.vector(-gs).unwrap().normalize().dot((-gd).normalize())
    }

    #[test]
    fn walls_facing_each_other_rotate_and_two_on_one_wall_reflect() {
        let (left_wall, right_wall) = (Vec2::X, Vec2::NEG_X);
        assert_eq!(automatic_convention(EndFrame::new(left_wall, DOWN), EndFrame::new(right_wall, DOWN)), MapConvention::Rotation);
        assert_eq!(automatic_convention(EndFrame::new(left_wall, DOWN), EndFrame::new(left_wall, DOWN)), MapConvention::Reflection);
        // Floor and ceiling: a tie, which rotates (straight through).
        assert_eq!(automatic_convention(EndFrame::new(Vec2::NEG_Y, DOWN), EndFrame::new(Vec2::Y, DOWN)), MapConvention::Rotation);
        // No gravity on one side: rotation.
        assert_eq!(automatic_convention(EndFrame::new(left_wall, Vec2::ZERO), EndFrame::new(left_wall, DOWN)), MapConvention::Rotation);
    }

    /// ⭐ The automatic choice is the map that keeps up most nearly up, for
    /// every pair of facings and every pair of gravities, as the map itself
    /// measures it (not the formula restated).
    #[test]
    fn the_automatic_choice_keeps_up_most_nearly_up_through_the_actual_map() {
        let dirs: Vec<Vec2> = (0..16).map(|i| Vec2::from_angle(i as f32 * std::f32::consts::TAU / 16.0)).collect();
        for &ns in &dirs {
            for &nd in &dirs {
                for &gs in &dirs[..4] {
                    for &gd in &dirs[..4] {
                        let chosen = automatic_convention(EndFrame::new(ns, gs), EndFrame::new(nd, gd));
                        let other = match chosen { MapConvention::Rotation => MapConvention::Reflection, MapConvention::Reflection => MapConvention::Rotation };
                        let (kept, lost) = (upright(chosen, ns, gs, nd, gd), upright(other, ns, gs, nd, gd));
                        assert!(kept >= lost - 1.0e-4, "ns {ns} nd {nd} gs {gs} gd {gd}: {chosen:?} keeps {kept}, the other {lost}");
                    }
                }
            }
        }
    }

    #[test]
    fn an_explicit_end_decides_and_two_explicit_ends_that_disagree_rotate() {
        use PortalConventionPolicy::*;
        assert_eq!(Automatic.joined(Reflection), Reflection);
        assert_eq!(Rotation.joined(Automatic), Rotation);
        assert_eq!(Automatic.joined(Automatic), Automatic);
        assert_eq!(Reflection.joined(Reflection), Reflection);
        assert_eq!(Reflection.joined(Rotation), Rotation);
        assert_eq!(PortalConventionPolicy::from_name(" Reflection "), Some(Reflection));
        assert_eq!(PortalConventionPolicy::from_name("auto"), Some(Automatic));
        assert_eq!(PortalConventionPolicy::from_name("sideways"), None);
        assert_eq!(PortalConventionPolicy::default(), Rotation, "an authored portal rotates unless it says otherwise");
    }

    mod system {
        use super::super::*;
        use crate::{PortalChannel, PortalGunColor, PortalTuning};
        use ambition_platformer2d_shared_tangle::gravity::{BaseGravity, GravityZones};

        const BLUE: PortalChannel = PortalChannel::Gun(PortalGunColor::BLUE);
        const ORANGE: PortalChannel = PortalChannel::Gun(PortalGunColor::ORANGE);

        fn app() -> App {
            let mut app = App::new();
            app.add_systems(Update, resolve_portal_connections);
            app
        }

        fn end(app: &mut App, channel: PortalChannel, at: Vec2, normal: Vec2, policy: PortalConventionPolicy) -> Entity {
            app.world_mut().spawn((PlacedPortal::fixed(channel, at, normal, 40.0).unwrap(), policy)).id()
        }

        fn convention(app: &App, end: Entity) -> MapConvention {
            app.world().get::<PlacedPortal>(end).unwrap().convention
        }

        fn connection(app: &App, end: Entity) -> Option<PortalConnection> {
            app.world().get::<PortalConnection>(end).copied()
        }

        use PortalConventionPolicy::{Automatic, Reflection};

        /// Two ends on one wall under one gravity reflect; the connection names
        /// each end's partner on both.
        #[test]
        fn an_automatic_pair_on_one_wall_reflects_and_both_ends_name_each_other() {
            let mut app = app();
            let a = end(&mut app, BLUE, Vec2::new(0.0, 100.0), Vec2::X, Automatic);
            let b = end(&mut app, ORANGE, Vec2::new(0.0, 400.0), Vec2::X, Automatic);
            app.update();
            assert_eq!((convention(&app, a), convention(&app, b)), (MapConvention::Reflection, MapConvention::Reflection));
            assert_eq!(connection(&app, a), Some(PortalConnection { partner: b, convention: MapConvention::Reflection }));
            assert_eq!(connection(&app, b), Some(PortalConnection { partner: a, convention: MapConvention::Reflection }));
            // Both directed links carry it, and each map is the other's inverse.
            let portals: Vec<PlacedPortal> = [a, b].map(|e| app.world().get::<PlacedPortal>(e).unwrap().clone()).into();
            let links = crate::linked_pair_links(&portals);
            assert!(links.iter().all(|link| link.convention == MapConvention::Reflection));
            let round = links[0].map().unwrap().then(links[1].map().unwrap()).unwrap();
            let p = Vec2::new(30.0, 120.0);
            assert!((round.point(p).unwrap() - p).length() < 1.0e-3);
        }

        /// ⭐ The convention is the connection's for its whole life: the hosts
        /// move the ends to facing walls and the gravity turns, and the map the
        /// pair was admitted with stays.
        #[test]
        fn a_connection_keeps_its_convention_while_its_ends_move_and_the_gravity_turns() {
            let mut app = app();
            let a = end(&mut app, BLUE, Vec2::new(0.0, 100.0), Vec2::X, Automatic);
            let b = end(&mut app, ORANGE, Vec2::new(0.0, 400.0), Vec2::X, Automatic);
            app.update();
            app.world_mut().get_mut::<PlacedPortal>(b).unwrap().place_at(Vec2::new(600.0, 100.0), Vec2::NEG_X).unwrap();
            app.insert_resource(BaseGravity::in_room(None, Vec2::X));
            for _ in 0..3 { app.update(); }
            assert_eq!((convention(&app, a), convention(&app, b)), (MapConvention::Reflection, MapConvention::Reflection));
            // Under the gravity now, a new pair here would rotate: the kept map
            // is the admitted one, not one read again.
            let now = automatic_convention(EndFrame::new(Vec2::X, Vec2::X), EndFrame::new(Vec2::NEG_X, Vec2::X));
            assert_eq!(now, MapConvention::Rotation);
        }

        /// A gravity zone over one end decides when the pair connects; moving
        /// the zone afterwards changes nothing.
        #[test]
        fn a_gravity_zone_at_one_end_decides_when_the_pair_connects_and_not_after() {
            let mut app = app();
            // Facing walls under one gravity rotate (straight through).
            let a = end(&mut app, BLUE, Vec2::new(0.0, 200.0), Vec2::X, Automatic);
            let zone = |at: Vec2| GravityZones { zones: vec![(ambition_platformer2d_core::Aabb::new(at, Vec2::splat(50.0)), Vec2::NEG_Y, None)] };
            // Up is down at the far end: the map that keeps up up reflects.
            app.insert_resource(zone(Vec2::new(590.0, 200.0)));
            let b = end(&mut app, ORANGE, Vec2::new(600.0, 200.0), Vec2::NEG_X, Automatic);
            app.update();
            assert_eq!(convention(&app, a), MapConvention::Reflection);
            app.insert_resource(zone(Vec2::new(-5000.0, 0.0)));
            for _ in 0..3 { app.update(); }
            assert_eq!((convention(&app, a), convention(&app, b)), (MapConvention::Reflection, MapConvention::Reflection));
        }

        /// Replacing an end (a gun re-placing a colour) is a new connection,
        /// which resolves again; the end left alone keeps the map it was last
        /// admitted with until then, for what closes through it.
        #[test]
        fn replacing_an_end_establishes_a_new_connection() {
            let mut app = app();
            let a = end(&mut app, BLUE, Vec2::new(0.0, 100.0), Vec2::X, Automatic);
            let b = end(&mut app, ORANGE, Vec2::new(0.0, 400.0), Vec2::X, Automatic);
            app.update();
            app.world_mut().despawn(b);
            app.update();
            assert_eq!(connection(&app, a), None, "a lone end has no connection");
            assert_eq!(convention(&app, a), MapConvention::Reflection, "a lone end keeps its last admitted map");
            let c = end(&mut app, ORANGE, Vec2::new(600.0, 100.0), Vec2::NEG_X, Automatic);
            app.update();
            assert_eq!((convention(&app, a), convention(&app, c)), (MapConvention::Rotation, MapConvention::Rotation));
            assert_eq!(connection(&app, a).map(|c| c.partner), Some(c));
        }

        /// An explicit end decides over an automatic one, and both ends hold
        /// what it decided.
        #[test]
        fn an_explicit_end_decides_for_the_connection() {
            let mut app = app();
            let a = end(&mut app, BLUE, Vec2::new(0.0, 200.0), Vec2::X, Reflection);
            let b = end(&mut app, ORANGE, Vec2::new(600.0, 200.0), Vec2::NEG_X, Automatic);
            app.update();
            assert_eq!((convention(&app, a), convention(&app, b)), (MapConvention::Reflection, MapConvention::Reflection));
            // An end with no policy is an authored one: rotation.
            let mut app = self::app();
            let a = app.world_mut().spawn(PlacedPortal::fixed(BLUE, Vec2::new(0.0, 100.0), Vec2::X, 40.0).unwrap()).id();
            let b = app.world_mut().spawn(PlacedPortal::fixed(ORANGE, Vec2::new(0.0, 400.0), Vec2::X, 40.0).unwrap()).id();
            app.update();
            assert_eq!((convention(&app, a), convention(&app, b)), (MapConvention::Rotation, MapConvention::Rotation));
        }

        /// A rewind restores an end's connection with it: the restored record
        /// is kept, not resolved again from the gravity now.
        #[test]
        fn a_restored_connection_is_kept_and_not_resolved_again() {
            let mut app = app();
            let a = end(&mut app, BLUE, Vec2::new(0.0, 100.0), Vec2::X, Automatic);
            let b = end(&mut app, ORANGE, Vec2::new(0.0, 400.0), Vec2::X, Automatic);
            app.update();
            let saved = [a, b].map(|e| (app.world().get::<PlacedPortal>(e).unwrap().clone(), connection(&app, e).unwrap()));
            // The gravity turns so that this pair would now rotate.
            app.insert_resource(BaseGravity::in_room(None, Vec2::X));
            for (e, (portal, connection)) in [a, b].into_iter().zip(saved) {
                app.world_mut().entity_mut(e).insert((portal, connection));
            }
            app.update();
            assert_eq!(convention(&app, a), MapConvention::Reflection);
        }

        /// ⭐ One room, two pairs of different conventions (one explicit, one
        /// automatic, of unequal openings): the links bodies cross by and the
        /// links carry and the views read are the same links, each with its
        /// own pair's convention; a chain composes their parities, and each
        /// pair's two directions undo each other.
        #[test]
        fn mixed_conventions_in_one_room_agree_between_physics_and_presentation() {
            use crate::PortalChannelColor;
            let mut app = app();
            app.init_resource::<ambition_platformer2d_shared_tangle::body::geometry::BodyGeometry>();
            app.add_systems(Update, crate::publish_portal_apertures.after(resolve_portal_connections));
            // Facing walls, but stated reflecting.
            let a = end(&mut app, BLUE, Vec2::new(0.0, 200.0), Vec2::X, Reflection);
            let b = end(&mut app, ORANGE, Vec2::new(600.0, 200.0), Vec2::NEG_X, Automatic);
            // Facing walls, automatic: rotating. Unequal openings: half scale.
            let purple = PortalChannelColor::Purple.channel();
            let c = app.world_mut().spawn((PlacedPortal::fixed(purple, Vec2::new(100.0, 600.0), Vec2::X, 40.0).unwrap(), Automatic)).id();
            let d = app.world_mut().spawn((PlacedPortal::fixed(purple.partner(), Vec2::new(700.0, 600.0), Vec2::NEG_X, 20.0).unwrap(), Automatic)).id();
            app.update();
            assert_eq!([a, b].map(|e| convention(&app, e)), [MapConvention::Reflection; 2]);
            assert_eq!([c, d].map(|e| convention(&app, e)), [MapConvention::Rotation; 2]);
            let portals: Vec<PlacedPortal> = [a, b, c, d].map(|e| app.world().get::<PlacedPortal>(e).unwrap().clone()).into();
            let physics = app.world().resource::<ambition_platformer2d_shared_tangle::body::geometry::BodyGeometry>()
                .links_in(None).to_vec();
            let mut presentation = crate::linked_pair_links(&portals);
            assert_eq!(physics.len(), 4);
            for link in &physics {
                let shown = presentation.iter().position(|p| p.enter == link.enter && p.exit == link.exit)
                    .expect("presentation has every link physics has");
                assert_eq!(presentation.remove(shown).convention, link.convention, "one convention per link, read the same by both");
                let owner = portals.iter().find(|p| p.aperture() == link.enter).unwrap();
                assert_eq!(link.convention, owner.convention);
            }
            let through = |enter: &PlacedPortal| physics.iter().find(|link| link.enter == enter.aperture()).unwrap().map().unwrap();
            let [pa, pb, pc, pd] = [&portals[0], &portals[1], &portals[2], &portals[3]];
            // A chain through a reflecting pair and then a rotating one
            // reflects; through two of either it does not.
            assert!(through(pa).then(through(pc)).unwrap().reflected());
            assert!(!through(pa).then(through(pb)).unwrap().reflected());
            assert!(!through(pc).then(through(pd)).unwrap().reflected());
            // Each pair's two directions undo each other, the unequal one too.
            for (enter, exit) in [(pa, pb), (pc, pd)] {
                let round = through(enter).then(through(exit)).unwrap();
                let p = enter.pos + Vec2::new(-7.0, 11.0);
                assert!((round.point(p).unwrap() - p).length() < 1.0e-3, "{:?}", enter.channel);
            }
            assert!((through(pc).scale() - 0.5).abs() < 1.0e-6);
        }

        /// The dev override is a topology edit: every connection resolves
        /// again under it, and again under its policies when it is cleared.
        #[test]
        fn a_changed_override_re_establishes_every_connection() {
            let mut app = app();
            app.init_resource::<PortalTuning>();
            let a = end(&mut app, BLUE, Vec2::new(0.0, 100.0), Vec2::X, Automatic);
            let _b = end(&mut app, ORANGE, Vec2::new(0.0, 400.0), Vec2::X, Automatic);
            app.update();
            assert_eq!(convention(&app, a), MapConvention::Reflection);
            app.world_mut().resource_mut::<PortalTuning>().convention_override = Some(crate::PortalConvention::Rotation);
            app.update();
            assert_eq!(convention(&app, a), MapConvention::Rotation);
            app.world_mut().resource_mut::<PortalTuning>().convention_override = None;
            app.update();
            assert_eq!(convention(&app, a), MapConvention::Reflection);
        }
    }
}
