//! Shared portal types, geometry constants, and small helpers used across the
//! portal submodules (placement, transit, presentation, …).

use ambition_platformer2d_core as ae;
use bevy::prelude::*;

use crate::pieces::{PortalAperture, PortalFrame};

use super::color::PortalChannel;

/// One placed portal. The pair is linked implicitly by `channel` — two portals
/// pair iff their channels are partners.
///
/// FIXME(portal-api): this is still Ambition's compact runtime component. A
/// standalone crate should expose a less-opinionated portal descriptor that can
/// represent authored/static portals, runtime-opened portals, moving portals,
/// arbitrary aperture bases, and host-defined link keys.
#[derive(Component, Clone, Debug)]
pub struct PlacedPortal {
    pub channel: PortalChannel,
    /// World-space center (on the hit surface). For a hosted portal the host
    /// refresh re-derives it from [`Self::host`] each frame. For an unhosted
    /// portal it is the fixed placement value.
    pub pos: Vec2,
    /// Unit surface normal, pointing out of the host surface into the room,
    /// at any angle. The opening runs along its tangent.
    pub normal: Vec2,
    /// The start pose and the host's published travel during this tick.
    pub step: ae::frame::ApertureStep,
    /// The authored half-length along the face and half-thickness across it.
    pub half_length: f32,
    pub half_thickness: f32,
    /// The face this aperture rides, if any. A hosted portal closes when its
    /// face disappears.
    pub host: PortalHost,
    /// The host's motion of the aperture, as the host published it (CC6,
    /// never a difference of positions): the velocity in px/s of its point at
    /// `pivot`, and its turn about `pivot` in rad/s
    /// ([`PortalFrame::velocity_at`]). Zero for unhosted portals.
    pub vel: Vec2,
    pub spin: f32,
    pub pivot: Vec2,
    /// The map convention of the connection this end belongs to, as
    /// [`crate::resolve_portal_connections`] resolved it when the connection
    /// was established; both ends of a pair hold the same one. Every reader
    /// of a pair (bodies, carry, casts, views) takes the map from here.
    pub convention: ae::frame::MapConvention,
    /// Progress of an authored opening. An incomplete opening has no link.
    pub opening: Option<f32>,
    pub rim: ae::frame::thread::RimResponse,
}

/// The channel whose colours draw a portal, when that is not the channel that
/// pairs it. Presentation reads it; pairing, transit and carve never do. A
/// portal paired by a [`crate::PortalLink`] gets its channel from the free
/// pairs of its room, and an owner that wants its own colours (a boss whose
/// pair is blue and orange) says so here. Colour is a look, not an identity.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct PortalLook(pub PortalChannel);

/// Which face, if any, a portal rides. One value, so "not looked at yet",
/// "static" and "hosted" cannot disagree, and a rewind restores the answer
/// with the portal.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum PortalHost {
    /// The host adapter has not looked for a face yet. It looks on its next
    /// pass, before the portal links.
    #[default]
    Unattributed,
    /// No identified face was under the portal when the adapter looked. The
    /// aperture stays static, with zero frame velocity, for its lifetime.
    Static,
    /// The aperture rides `face`. `lift` is the offset of `pos` off the face
    /// along the normal (the gun places a portal 2 px out from the wall), so
    /// each re-derivation keeps the placement pose.
    Face { face: ae::GeoFaceRef, lift: f32 },
    /// The aperture rides the line named `line` (a plank platform, a slope
    /// that moves) at its material place, `fraction` of the way along
    /// `segment`, `lift` out along its normal: it moves with the line and
    /// turns as it turns. A place, not a distance: on a line whose shape
    /// changes (SUP1's `shape_before`), a stretch carries the portal with the
    /// material under it.
    Line { line: String, segment: u32, fraction: f32, lift: f32 },
}

impl PortalHost {
    /// The face and lift of a portal hosted on a face.
    pub fn face(&self) -> Option<(&ae::GeoFaceRef, f32)> {
        match self {
            Self::Face { face, lift } => Some((face, *lift)),
            Self::Unattributed | Self::Static | Self::Line { .. } => None,
        }
    }

    /// Does the aperture ride something (a face or a line)?
    pub fn is_hosted(&self) -> bool {
        matches!(self, Self::Face { .. } | Self::Line { .. })
    }
}

fn placement_normal(pos: Vec2, normal: Vec2) -> Result<Vec2, ae::frame::NumericFault> {
    use ae::frame::NumericFault;
    if !pos.is_finite() || !normal.is_finite() { return Err(NumericFault::NonFinite); }
    let normal = normal.as_dvec2();
    if normal == bevy::math::DVec2::ZERO { return Err(NumericFault::InvalidFrame); }
    Ok(normal.normalize().as_vec2())
}

impl PlacedPortal {
    pub fn is_open(&self) -> bool {
        self.opening.is_none_or(|progress| progress >= 1.0)
    }

    /// A portal placed at a fixed pose, its opening `half_length` long each
    /// way along the face ([`PORTAL_OPENING_HALF`] is the standard) and the
    /// standard thickness across it. The host adapter then decides whether
    /// it rides a face. The direction must be finite and nonzero.
    /// Invalid position, direction or length returns a numeric fault.
    pub fn fixed(channel: PortalChannel, pos: Vec2, normal: Vec2, half_length: f32) -> Result<Self, ae::frame::NumericFault> {
        use ae::frame::NumericFault;
        if !half_length.is_finite() { return Err(NumericFault::NonFinite); }
        if half_length <= 0.0 { return Err(NumericFault::InvalidScale); }
        let normal = placement_normal(pos, normal)?;
        let half_thickness = PORTAL_THICKNESS_HALF;
        Ok(Self {
            channel,
            pos,
            normal,
            half_length,
            half_thickness,
            host: PortalHost::Unattributed,
            vel: Vec2::ZERO,
            spin: 0.0,
            pivot: pos,
            step: ambition_platformer2d_core::frame::ApertureStep::fixed(pos, normal),
            convention: ae::frame::MapConvention::Rotation,
            opening: None,
            rim: ae::frame::thread::RimResponse::Solid,
        })
    }

    /// Place it at a new pose, as its owner does (not its host): the tick
    /// starts there, so eviction sees a new plane and transit no motion.
    /// Invalid input retains the live pose and its recorded motion.
    ///
    /// The face it rode is forgotten (`Unattributed`), and the face it now
    /// sits on is found again. A host kept from the old place re-derives the
    /// old pose each tick (`refresh_hosted_portal_frames`), so a held end its
    /// owner moved went back to where it first opened on any tick its owner
    /// did not ask again (a hitstop), with a body in it.
    pub fn place_at(&mut self, pos: Vec2, normal: Vec2) -> Result<(), ae::frame::NumericFault> {
        let normal = placement_normal(pos, normal)?;
        self.host = PortalHost::Unattributed;
        self.pos = pos;
        self.normal = normal;
        self.step = ae::frame::ApertureStep::fixed(self.pos,self.normal);
        self.vel = Vec2::ZERO;
        self.spin = 0.0;
        self.pivot = pos;
        Ok(())
    }

    /// Did its host move or turn it this tick?
    pub fn moved_this_tick(&self) -> bool {
        self.pos != self.step.origin || self.normal != self.step.normal
            || self.step.displacement!=Vec2::ZERO || self.step.turn!=0.0
    }

    /// The two ends of its opening's line.
    pub fn opening_ends(&self) -> [Vec2; 2] {
        let n = self.normal.normalize_or_zero();
        let along = Vec2::new(-n.y, n.x) * self.opening_half_length();
        [self.pos - along, self.pos + along]
    }

    /// Does its opening overlap `other`'s: do their lines cross, or come
    /// within [`PORTAL_OVERLAP_GAP`] of each other? Two portals never share a
    /// place: the newer of two that would fizzles (Jon, 2026-10-30: "if a
    /// portal detects an overlap they just fizzle"). Two openings back to
    /// back on the faces of a wall are the wall's thickness apart, and do not
    /// overlap.
    pub fn opening_overlaps(&self, other: &PlacedPortal) -> bool {
        let [a, b] = self.opening_ends();
        let [c, d] = other.opening_ends();
        segment_distance(a, b, c, d) < PORTAL_OVERLAP_GAP
    }
}

/// How near two portals' lines may come and not overlap.
pub const PORTAL_OVERLAP_GAP: f32 = 4.0;

/// The least distance between the segments `a..b` and `c..d` (0 when they
/// cross).
fn segment_distance(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> f32 {
    let cross = |o: Vec2, p: Vec2, q: Vec2| (p - o).perp_dot(q - o);
    let (d1, d2, d3, d4) = (cross(a, b, c), cross(a, b, d), cross(c, d, a), cross(c, d, b));
    if d1 * d2 < 0.0 && d3 * d4 < 0.0 {
        return 0.0;
    }
    let to_segment = |p: Vec2, s0: Vec2, s1: Vec2| {
        let span = s1 - s0;
        let t = if span.length_squared() > 0.0 { ((p - s0).dot(span) / span.length_squared()).clamp(0.0, 1.0) } else { 0.0 };
        p.distance(s0 + span * t)
    };
    to_segment(a, c, d).min(to_segment(b, c, d)).min(to_segment(c, a, b)).min(to_segment(d, a, b))
}

impl PlacedPortal {
    /// The geometry frame this portal gives the portal map: origin, normal,
    /// and motion.
    pub fn frame(&self) -> PortalFrame {
        PortalFrame {
            origin: self.pos,
            normal: self.normal,
            velocity: self.vel,
            spin: self.spin,
            pivot: self.pivot,
        }
    }

    /// `v` (of a body at `p`) relative to this portal's surface there: what
    /// says whether the body moves into the portal, and what it keeps when it
    /// crosses. A still body that a moving portal sweeps onto moves into it.
    pub fn relative_velocity(&self, p: Vec2, v: Vec2) -> Vec2 {
        v - self.frame().velocity_at(p)
    }

    /// The opening this frame, turned to its face: the opening length along
    /// it and the thickness across it.
    pub fn opening_face(&self) -> ae::frame::FaceRect {
        ae::frame::FaceRect {
            center: self.pos,
            normal: self.normal.normalize_or_zero(),
            half_along: self.opening_half_length(),
            half_out: self.half_thickness,
        }
    }

    /// The frame at the start of this tick, before its host moved it. A
    /// point fixed to the aperture is at `frame().from_local(l)` where it was
    /// at `prev_frame().from_local(l)`.
    pub fn prev_frame(&self) -> PortalFrame {
        PortalFrame { origin: self.step.origin, normal: self.step.normal,
            pivot:self.pivot-self.step.displacement,..self.frame() }
    }

    /// The full authored opening sets the pair's scale ratio.
    pub fn opening_half_length(&self) -> f32 {
        self.half_length
    }

    /// The half-thickness of the opening across the face.
    pub fn opening_half_thickness(&self) -> f32 {
        self.half_thickness
    }

    /// The axis-aligned box that bounds the opening this frame (the opening
    /// itself, for a floor, wall or ceiling portal). For a reader that wants
    /// a box; the turned opening is [`Self::aperture`].
    pub fn opening_half_extent(&self) -> Vec2 {
        portal_box(self.normal, self.opening_half_length(), self.half_thickness)
    }

    /// Turn the portal to face `normal` (its host turned it): its opening
    /// keeps its length and thickness.
    pub fn turn_to(&mut self, normal: Vec2) {
        self.normal = normal.normalize_or_zero();
    }

    /// Frame and opening extent, used by the piece decomposition, straddle
    /// test, carve, and portal-aware casts.
    pub fn aperture(&self) -> PortalAperture {
        PortalAperture { frame: self.frame(), half_length: self.opening_half_length() }
    }
}

/// The placed portal on `channel`, if any.
pub fn find_portal<'a>(
    portals: impl IntoIterator<Item = &'a PlacedPortal>,
    channel: PortalChannel,
) -> Option<PlacedPortal> {
    // Callers pass portals collected from a `Query` (archetype order, which a
    // rollback resimulation may not reproduce). Pick by
    // `stable_portal_order`, not the first match. Channels are usually unique
    // after `resolve_portal_links`, but nothing here requires it.
    //
    // This makes the choice deterministic. Which portal a shared channel
    // should lead to is an authoring question (awaiting-maintainer-decision
    // #65).
    portals
        .into_iter()
        .filter(|p| p.is_open() && p.channel == channel)
        .min_by(|a, b| stable_portal_order(a, b))
        .cloned()
}

/// The crate's one tie-break between portals, for every place that picks one
/// of several and must pick the same one each time: [`find_portal`],
/// the transit loops.
///
/// Lowest position first. `Query` order is archetype order, which a rollback
/// resimulation may not reproduce. One shared rule also keeps the sites from
/// disagreeing with each other. Uses `total_cmp`, so there is no `unwrap` and
/// no NaN gap.
pub fn stable_portal_order(a: &PlacedPortal, b: &PlacedPortal) -> std::cmp::Ordering {
    a.pos
        .x
        .total_cmp(&b.pos.x)
        .then_with(|| a.pos.y.total_cmp(&b.pos.y))
}

/// A portal opening is the same size in every orientation:
/// `PORTAL_OPENING_HALF * 2` long along the surface, and thin across it. The
/// drawn face and the capture box both use these, so the warp happens at the
/// visible face.
pub const PORTAL_OPENING_HALF: f32 = 46.0;
/// Standard through-surface half-thickness, exposed so aperture fixtures
/// can rebuild a half-extent from a new along-length.
pub(crate) const PORTAL_THICKNESS_HALF: f32 = 9.0;
pub(crate) const PORTAL_MAX_RANGE: f32 = 6000.0;
/// PlacedPortal shot travel speed (px/s) — fast, but slow enough to see the streak.
pub(crate) const PORTAL_SHOT_SPEED: f32 = 1900.0;
pub(crate) const TELEPORT_COOLDOWN_S: f32 = 0.25;
/// Minimum exit speed, so a slow walk into a portal still comes out of the
/// exit. Public for host transit tests.
pub const MIN_EXIT_SPEED: f32 = 220.0;
/// On-screen thickness of the portal doorway. Matches the capture box, so
/// the player warps at the drawn face.
pub const PORTAL_VISUAL_THICKNESS: f32 = PORTAL_THICKNESS_HALF * 2.0;

/// The box `(x, y)` half-extents of an opening of `half_length` along the
/// face of `normal` and `half_thickness` across it: the box that bounds it.
pub fn portal_box(normal: Vec2, half_length: f32, half_thickness: f32) -> Vec2 {
    let n = normal.normalize_or_zero();
    let along = Vec2::new(-n.y, n.x);
    along.abs() * half_length + n.abs() * half_thickness
}

/// Per-actor cooldown after a portal jump, so the actor does not Begin into
/// the pair it just crossed. A different pair can be entered at once
/// (chained-portal rooms). Inserted on teleport and ticked down by
/// [`super::transit::tick_portal_cooldowns`]. The rescue path in
/// `transit_step` ignores it.
#[derive(Component, Clone, Copy, Debug)]
pub struct PortalTransitCooldown {
    /// Remaining latch time (s).
    pub remaining: f32,
    /// The pair the body just crossed (either end's channel; the latch matches
    /// both partners).
    pub pair: PortalChannel,
}

/// The transit rescue and the carve use it, so a portal on a thin wall does
/// not grab a body behind the wall. A channel with no entry is unmeasured
/// (`f32::INFINITY`), and callers bound it by [`crate::pieces::CARVE_DEPTH`].
#[derive(bevy::prelude::Resource, Clone, Debug, Default)]
pub struct PortalHostDepths(pub Vec<(PortalChannel, f32)>);

impl PortalHostDepths {
    pub fn depth(&self, channel: PortalChannel) -> f32 {
        self.0
            .iter()
            .find(|(c, _)| *c == channel)
            .map(|(_, d)| *d)
            .unwrap_or(f32::INFINITY)
    }
}

#[cfg(test)]
mod find_portal_determinism_tests {
    use super::*;
    use crate::color::PortalChannelColor;

    fn portal(channel: PortalChannel, x: f32, y: f32) -> PlacedPortal {
        PlacedPortal {
            channel,
            pos: Vec2::new(x, y),
            normal: Vec2::new(0.0, 1.0),
            half_length: PORTAL_OPENING_HALF,
            half_thickness: PORTAL_THICKNESS_HALF,
            host: Default::default(),
            vel: Vec2::ZERO,
            spin: 0.0,
            pivot: Vec2::ZERO,
            step: ambition_platformer2d_core::frame::ApertureStep::fixed(Vec2::new(x, y), Vec2::new(0.0, 1.0)),
            convention: ae::frame::MapConvention::Rotation,
            opening: None,
            rim: ae::frame::thread::RimResponse::Solid,
        }
    }

    /// A contrived tie: `find_portal` does not require unique channels. The
    /// same set in a different order must give the same answer.
    #[test]
    fn the_same_apertures_in_a_different_order_resolve_to_the_same_one() {
        let purple = PortalChannelColor::Purple.channel();
        let mut apertures: Vec<PlacedPortal> = (0..7)
            .map(|i| portal(purple, 400.0 - (i as f32) * 37.0, 100.0 + (i as f32) * 11.0))
            .collect();

        let forward = find_portal(&apertures, purple).expect("a purple aperture");
        apertures.reverse();
        let reversed = find_portal(&apertures, purple).expect("a purple aperture");
        apertures.rotate_left(3);
        let rotated = find_portal(&apertures, purple).expect("a purple aperture");

        assert_eq!(
            forward.pos, reversed.pos,
            "reversing the aperture order changed which portal the channel \
             resolves to — a rollback resimulation reorders the query, so this \
             is a body warping somewhere else on a replayed frame"
        );
        assert_eq!(rotated.pos, forward.pos, "rotating the order changed the answer");
    }

    /// Control: a channel with one aperture finds it, and a channel with none
    /// gives `None`.
    #[test]
    fn a_single_aperture_and_an_absent_channel_are_unchanged() {
        let purple = PortalChannelColor::Purple.channel();
        let yellow = PortalChannelColor::Yellow.channel();
        let only = vec![portal(yellow, 12.0, 34.0)];
        assert_eq!(
            find_portal(&only, yellow).map(|p| p.pos),
            Some(Vec2::new(12.0, 34.0))
        );
        assert!(find_portal(&only, purple).is_none());
    }
}

#[cfg(test)]
mod stable_order_tests {
    use super::*;
    use crate::color::PortalChannelColor;

    fn at(x: f32, y: f32) -> PlacedPortal {
        PlacedPortal {
            channel: PortalChannelColor::Purple.channel(),
            pos: Vec2::new(x, y),
            normal: Vec2::new(0.0, 1.0),
            half_length: PORTAL_OPENING_HALF,
            half_thickness: PORTAL_THICKNESS_HALF,
            host: Default::default(),
            vel: Vec2::ZERO,
            spin: 0.0,
            pivot: Vec2::ZERO,
            step: ambition_platformer2d_core::frame::ApertureStep::fixed(Vec2::new(x, y), Vec2::new(0.0, 1.0)),
            convention: ae::frame::MapConvention::Rotation,
            opening: None,
            rim: ae::frame::thread::RimResponse::Solid,
        }
    }

    /// The same portals in any order sort the same way. Checked from three
    /// starting permutations, so a comparator that always returns `Equal`
    /// fails.
    #[test]
    fn any_permutation_of_the_same_portals_sorts_identically() {
        let scene = [at(300.0, 10.0), at(100.0, 50.0), at(300.0, 5.0), at(-40.0, 0.0)];

        let mut forward = scene.to_vec();
        forward.sort_by(stable_portal_order);

        let mut reversed = scene.to_vec();
        reversed.reverse();
        reversed.sort_by(stable_portal_order);

        let mut rotated = scene.to_vec();
        rotated.rotate_left(2);
        rotated.sort_by(stable_portal_order);

        let key = |v: &Vec<PlacedPortal>| v.iter().map(|p| p.pos).collect::<Vec<_>>();
        assert_eq!(key(&forward), key(&reversed));
        assert_eq!(key(&forward), key(&rotated));
        // A real ordering: leftmost first, and equal x is split by y.
        assert_eq!(forward[0].pos, Vec2::new(-40.0, 0.0));
        assert_eq!(forward[2].pos, Vec2::new(300.0, 5.0));
        assert_eq!(forward[3].pos, Vec2::new(300.0, 10.0));
    }
}

#[cfg(test)]
mod overlap_tests {
    use super::*;
    use crate::color::PortalChannelColor;

    fn at(x: f32, y: f32, normal: Vec2) -> PlacedPortal {
        PlacedPortal::fixed(PortalChannelColor::Purple.channel(), Vec2::new(x, y), normal, 40.0).unwrap()
    }

    #[test]
    fn crossing_lines_overlap_and_one_line_on_another_overlaps() {
        let floor = at(0.0, 0.0, Vec2::new(0.0, -1.0));
        assert!(floor.opening_overlaps(&at(10.0, 0.0, Vec2::new(-1.0, 0.0))), "a wall line across a floor line");
        assert!(floor.opening_overlaps(&at(30.0, 0.0, Vec2::new(0.0, -1.0))), "two floor lines that share a span");
        assert!(floor.opening_overlaps(&at(30.0, 0.0, Vec2::new(0.0, 1.0))), "a ceiling line on a floor line");
    }

    #[test]
    fn lines_apart_do_not_overlap_and_back_to_back_on_a_wall_do_not() {
        let floor = at(0.0, 0.0, Vec2::new(0.0, -1.0));
        assert!(!floor.opening_overlaps(&at(90.0, 0.0, Vec2::new(0.0, -1.0))), "end to end, apart");
        assert!(!floor.opening_overlaps(&at(0.0, 16.0, Vec2::new(0.0, 1.0))), "on the two faces of a slab 16 thick");
        assert!(!floor.opening_overlaps(&at(0.0, -200.0, Vec2::new(1.0, 0.0))), "far away");
    }
}
