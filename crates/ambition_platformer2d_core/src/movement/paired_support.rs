//! Ground pose from two longitudinal contact features.

use crate::collision_semantics::{Contact, ContactKind, is_support_surface};
use crate::frame::{BodyMaterial, NumericFault, PairedSupport};
use crate::world::{Boarding, MaterialCollider, World};
use crate::{Aabb, AabbExt, BodyKinematics, Vec2};

const CONTACT_EPSILON: f32 = 0.002;

#[derive(Clone, Copy)]
struct Face<'w> {
    ends: [Vec2; 2],
    normal: Vec2,
    source: MaterialCollider<'w>,
}

impl Face<'_> {
    fn connected(self, other: Self) -> bool {
        if let (
            MaterialCollider::Chain { chain, index: a, segment: i },
            MaterialCollider::Chain { index: b, segment: j, .. },
        ) = (self.source, other.source) {
            let gap = i.abs_diff(j);
            if a == b && (gap <= 1 || chain.closed && gap + 1 == chain.segment_count()) {
                return true;
            }
        }
        let meets = |ends: [Vec2; 2], p: Vec2| {
            let edge = ends[1] - ends[0];
            let u = ((p - ends[0]).dot(edge) / edge.length_squared()).clamp(0.0, 1.0);
            p.distance_squared(ends[0] + edge * u) <= CONTACT_EPSILON * CONTACT_EPSILON
        };
        self.ends.into_iter().any(|p| meets(other.ends, p))
            || other.ends.into_iter().any(|p| meets(self.ends, p))
    }
}

#[derive(Clone, Copy)]
struct Foot<'w> {
    at: Vec2,
    face: Face<'w>,
}

impl Foot<'_> {
    fn contact(self) -> Contact {
        Contact {
            kind: ContactKind::Support, point: self.at, normal: self.face.normal,
            toi: 0.0, impact_speed: 0.0, surface_velocity: Vec2::ZERO,
            involuntary: false, source: self.face.source.source(), met: None,
        }
    }
}

/// A lone contact can retain the accepted pitch. An absent contact releases
/// the body to the airborne solver.
pub(crate) enum PairSupport {
    Unsupported,
    Single(Contact),
    Two([Contact; 2]),
}

pub(crate) struct PairPose {
    pub pos: Vec2,
    pub material: BodyMaterial,
    pub turn: f64,
    pub support: PairSupport,
}

#[derive(Clone, Copy)]
pub(crate) struct FootQuery {
    pub target: Vec2,
    pub down: Vec2,
    pub rise: f32,
    pub reach: f32,
    pub up_held: bool,
    pub grounded: bool,
    pub pitch: FootPitch,
}

#[derive(Clone, Copy)]
pub(crate) enum FootPitch {
    Solve,
    Retain,
    Pivot(f64),
}

impl FootQuery {
    pub fn standing(body: &BodyKinematics, down: Vec2) -> Self {
        Self { target: body.pos, down, rise: CONTACT_EPSILON, reach: CONTACT_EPSILON,
            up_held: true, grounded: true, pitch: FootPitch::Retain }
    }
}

impl PairSupport {
    pub fn contacts(self) -> Option<[Option<Contact>; 2]> {
        match self {
            Self::Unsupported => None,
            Self::Single(contact) => Some([Some(contact), None]),
            Self::Two([rear, front]) => Some([Some(rear), Some(front)]),
        }
    }
}

pub(super) fn admit(
    world: &World, body: &BodyKinematics, profile: PairedSupport, query: FootQuery,
    dt: f32, carrier: Option<u64>, admission: Option<crate::frame::thread::MotionAdmission<'_>>,
) -> Result<Option<super::collision::GroundedAdvance>, crate::frame::thread::Refusal> {
    use crate::frame::thread::{Refusal, RefusalReason};
    let numeric = |fault| Refusal { path: vec![], link: None, reason: RefusalReason::Numeric(fault) };
    let grounded = query.grounded;
    let down = query.down;
    let mut pose = propose(world, body, profile, query).map_err(numeric)?;
    if matches!(pose.support, PairSupport::Unsupported) {
        return Ok(None);
    }
    let mut blocked = obstruction(world, body, &pose, down, dt, carrier, admission)?;
    if blocked.is_some() && grounded && pose.turn != 0.0 {
        let retained = propose(world, body, profile, FootQuery { pitch: FootPitch::Retain, ..query }).map_err(numeric)?;
        if !matches!(retained.support, PairSupport::Unsupported)
            && obstruction(world, body, &retained, down, dt, carrier, admission)?.is_none() {
            pose = retained;
            blocked = None;
        }
    }
    if let Some(hit) = blocked.as_ref().filter(|hit| grounded && crate::walkable_lines::walkable_face(hit.normal, down)) {
        // One planted foot can turn the torso away from a nearby grade.
        let turn = body.material.righting_turn(-hit.normal, 8.0 * f64::from(dt)).map_err(numeric)?;
        for target in [query.target, body.pos] {
            let pivot = propose(world, body, profile, FootQuery { target, pitch: FootPitch::Pivot(turn), ..query })
                .map_err(numeric)?;
            if !matches!(pivot.support, PairSupport::Unsupported)
                && obstruction(world, body, &pivot, down, dt, carrier, admission)?.is_none() {
                pose = pivot;
                blocked = None;
                break;
            }
        }
    }
    if blocked.is_some() {
        if !grounded {
            return Ok(None);
        }
        pose = propose(world, body, profile, FootQuery::standing(body, down)).map_err(numeric)?;
        pose.pos = body.pos;
    }
    let Some(supports) = pose.support.contacts() else { return Ok(None); };
    let turn = (pose.turn != 0.0).then_some(crate::SourceTurn { radians: pose.turn, duration: f64::from(dt) });
    Ok(Some(super::collision::GroundedAdvance {
        start: body.pos, end: pose.pos, material: pose.material,
        travel: crate::LinearTravel::Complete, supports, obstruction: blocked, turn,
    }))
}

/// Test the complete translating and turning torso before committing a pose.
pub(super) fn obstruction(
    world: &World, body: &BodyKinematics, pose: &PairPose, down: Vec2, dt: f32,
    carrier: Option<u64>, admission: Option<crate::frame::thread::MotionAdmission<'_>>,
) -> Result<Option<Contact>, crate::frame::thread::Refusal> {
    use crate::frame::{material_cast::MaterialCast, thread::{MaterialPrimitive, Refusal, RefusalReason}};
    use crate::BlockKind;

    let numeric = |reason| Refusal { path: vec![], link: None, reason: RefusalReason::Numeric(reason) };
    let domain = body.canonical_material().map_err(numeric)?;
    let polygon = domain.polygon().expect("a paired torso is a polygon");
    let [start, end] = crate::frame::thread::step_window(admission);
    let cast = MaterialCast::new(MaterialPrimitive { domain: &domain,
        to_world: body.material_map().map_err(numeric)? }, body.pos, pose.pos - body.pos, start..end)
        .carried_by(carrier).rotating_about(body.pos, pose.turn, f64::from(dt))?;
    let admission = cast.motion_admission(admission)?;
    let cells = cast.cells(admission)?;
    let hit = world.first_material_contact(&cells, |collider, cell, hit| {
        if hit.toi >= 1.0 || collider.clears_material_contact(cell, &polygon, hit, end - start).map_err(numeric)? {
            return Ok(false);
        }
        Ok(match collider {
            MaterialCollider::Block(block) => match block.kind {
                BlockKind::OneWay => {
                    let normal = hit.map.direction(hit.normal);
                    hit.normal.dot(-down) > 0.5
                        && cells.in_front_of(cell, 0.0, block.face_at(normal, start), normal.as_dvec2())?
                }
                BlockKind::BonkOnly => hit.normal.dot(down) > 0.5,
                kind => crate::collision_semantics::is_full_collision_surface(kind),
            },
            MaterialCollider::Chain { chain, segment, .. } => {
                if chain.closed && chain.kind == crate::world::SurfaceKind::Solid { true }
                else {
                    let face = chain.normal_at_time(segment, hit.world_time).map_err(numeric)?;
                    let (a, _) = chain.segment_at_time(segment, start).map_err(numeric)?;
                    crate::walkable_lines::supports_walker(face, hit, down)
                        && cells.in_front_of(cell, 0.0, a,
                            chain.normal_at_time(segment, start).map_err(numeric)?.as_dvec2())?
                }
            }
            MaterialCollider::Rim(_) => true,
        })
    })?;
    if let Some(hit) = hit {
        let contact = hit.contact;
        let normal = contact.normal;
        Ok(Some(Contact {
            kind: if normal.dot(down) > 0.5 { ContactKind::Head } else { ContactKind::Side },
            point: contact.point, normal, toi: contact.toi as f32,
            surface_velocity: hit.collider.step_in_root(&contact, admission)?,
            impact_speed: crate::collision_semantics::closing_speed(body.vel, normal),
            involuntary: false, source: hit.collider.source(),
            met: super::collision::met_through(hit.collider, &contact),
        }))
    } else {
        cells.admit_payloads(body.vel, &[])?;
        Ok(None)
    }
}

/// Find a supported root at its proposed side coordinate.
pub(crate) fn propose(
    world: &World, body: &BodyKinematics, profile: PairedSupport, query: FootQuery,
) -> Result<PairPose, NumericFault> {
    let FootQuery { target, down, rise, reach, up_held, grounded, pitch } = query;
    let side = Vec2::new(down.y, -down.x);
    let anchors = profile.anchors(body.canonical_size * 0.5);
    let region = Aabb::new(target, Vec2::splat(body.size().length() + rise.max(reach)));
    let mut faces = Vec::new();
    for (index, chain) in world.chains.indexed_swept_near(region) {
        if chain.moves() {
            continue;
        }
        for (segment, (a, b)) in chain.segments().enumerate() {
            let edge = b - a;
            let normal = Vec2::new(edge.y, -edge.x).normalize_or_zero();
            if crate::walkable_lines::walkable_face(normal, down) {
                faces.push(Face { ends: [a, b], normal, source: MaterialCollider::Chain { chain, index, segment } });
            }
        }
    }
    for block in world.blocks.swept_near(region) {
        if block.velocity != Vec2::ZERO || block.drag != Vec2::ZERO || !is_support_surface(block.kind) {
            continue;
        }
        let aabb = block.aabb;
        let top = aabb.center() - down * aabb.half_size().dot(down.abs());
        let span = side * aabb.half_size().dot(side.abs());
        faces.push(Face { ends: [top - span, top + span], normal: -down, source: MaterialCollider::Block(block) });
    }
    let unsupported = || PairPose { pos: target, material: body.material, turn: 0.0, support: PairSupport::Unsupported };
    if faces.is_empty() {
        return Ok(unsupported());
    }
    let before = body.material_map()?;
    let old_feet = [before.point(anchors[0])?, before.point(anchors[1])?];
    let sample = |foot: Vec2, old: Vec2, turn_reach: f32| {
        let x = foot.dot(side);
        faces.iter().filter_map(|face| {
            let [a, b] = face.ends;
            let x0 = a.dot(side);
            let x1 = b.dot(side);
            if x < x0.min(x1) - CONTACT_EPSILON || x > x0.max(x1) + CONTACT_EPSILON {
                return None;
            }
            let u = ((x - x0) / (x1 - x0)).clamp(0.0, 1.0);
            let at = a.lerp(b, u);
            let delta = (at - foot).dot(down);
            let from = (old - a).dot(face.normal);
            if delta < -rise - turn_reach || delta > reach + turn_reach
                || !grounded && from < -CONTACT_EPSILON {
                return None;
            }
            if matches!(face.source, MaterialCollider::Chain { chain, .. } if chain.boarding == Boarding::Up)
                && grounded && !up_held && from < -CONTACT_EPSILON {
                return None;
            }
            Some(Foot { at, face: *face })
        }).min_by(|a, b| a.at.dot(down).total_cmp(&b.at.dot(down))
            .then_with(|| a.face.source.cmp_identity(b.face.source)))
    };
    let evaluate = |turn: f64| -> Result<_, NumericFault> {
        let material = body.material.turned(turn)?;
        let map = material.at(target)?;
        let feet = [map.point(anchors[0])?, map.point(anchors[1])?];
        let turn_reach = body.size().length() * turn.sin().abs() as f32;
        Ok((material, feet, [sample(feet[0], old_feet[0], turn_reach), sample(feet[1], old_feet[1], turn_reach)]))
    };
    let upright = body.material.righting_turn(down, std::f64::consts::PI)?;
    let base_axis = body.material.turned(upright)?.orthogonal().x_axis;
    let (mut turn, pitch_steps) = match pitch {
        FootPitch::Solve => (0.0, 12),
        FootPitch::Retain => (0.0, 0),
        FootPitch::Pivot(turn) => (upright + (turn - upright).clamp(-profile.max_pitch(), profile.max_pitch()), 0),
    };
    for _ in 0..pitch_steps {
        let (_, _, feet) = evaluate(turn)?;
        let [Some(rear), Some(front)] = feet else {
            if turn == 0.0 {
                if let Some(foot) = feet.into_iter().flatten().next() {
                    turn = body.material.righting_turn(-foot.face.normal, std::f64::consts::PI)?;
                    turn = upright + (turn - upright).clamp(-profile.max_pitch(), profile.max_pitch());
                    if turn != 0.0 { continue; }
                }
            }
            turn = 0.0;
            break;
        };
        if !rear.face.connected(front.face) {
            turn = 0.0;
            break;
        }
        let edge = front.at - rear.at;
        let pitch = f64::from(base_axis.perp_dot(edge)).atan2(f64::from(base_axis.dot(edge)));
        let next = upright + pitch.clamp(-profile.max_pitch(), profile.max_pitch());
        if (turn - next).abs() < 1.0e-6 {
            break;
        }
        turn = next;
    }
    let (mut material, mut points, mut feet) = evaluate(turn)?;
    let mut depth = feet.map(|foot| foot.map(|f| f.at.dot(down)));
    let offsets = |points: [Vec2; 2], depths: [Option<f32>; 2]| [
        depths[0].map(|at| at - points[0].dot(down)),
        depths[1].map(|at| at - points[1].dot(down)),
    ];
    let mut heights = offsets(points, depth);
    let paired = match (feet, heights) {
        ([Some(a), Some(b)], [Some(y), Some(z)]) => a.face.connected(b.face) && (y - z).abs() <= CONTACT_EPSILON,
        _ => false,
    };
    if !paired && turn != 0.0 && matches!(pitch, FootPitch::Solve) {
        turn = 0.0;
        (material, points, feet) = evaluate(turn)?;
        depth = feet.map(|foot| foot.map(|f| f.at.dot(down)));
        heights = offsets(points, depth);
    }
    let first = (0..2).filter_map(|i| heights[i].map(|h| (i, h)))
        .min_by(|a, b| a.1.total_cmp(&b.1));
    let Some((i, height)) = first else { return Ok(unsupported()) };
    let pos = target + down * height;
    let support = if paired {
        PairSupport::Two(feet.map(|f| f.expect("two contacts qualify").contact()))
    } else {
        PairSupport::Single(feet[i].expect("the selected height has a contact").contact())
    };
    Ok(PairPose { pos, material, turn, support })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::body_clusters::BodyClusterScratch;
    use crate::movement::{InputState, tests::{step_scratch, test_world}};
    use crate::{AbilitySet, Block, LocalAxes, SurfaceChain};

    fn dog_at(pos: Vec2) -> BodyClusterScratch {
        let mut body = BodyClusterScratch::new_with_abilities(pos, AbilitySet::sandbox_all());
        let profile = PairedSupport::new(66, 25, 50).unwrap();
        body.kinematics.material = body.kinematics.material.with_profile(crate::frame::EnvironmentalProfile::Paired(profile));
        body.kinematics.canonical_size = Vec2::new(91.6, 64.0);
        body
    }

    fn walk(direction: f32) -> InputState {
        InputState { axes: LocalAxes::new(direction, 0.0), ..Default::default() }
    }

    #[test]
    fn paired_support_plants_both_feet_and_crosses_the_crests_and_valley() {
        let mut world = test_world();
        world.chains.push(SurfaceChain::open("hill", vec![
            Vec2::new(400.0, 852.0), Vec2::new(700.0, 732.0), Vec2::new(850.0, 732.0),
            Vec2::new(970.0, 804.0), Vec2::new(1090.0, 732.0), Vec2::new(1390.0, 852.0),
        ]));
        let mut body = dog_at(Vec2::new(330.0, 820.0));
        let crate::frame::EnvironmentalProfile::Paired(profile) = body.kinematics.material.profile() else { unreachable!() };
        for (direction, end) in [(1.0, 1450.0), (-1.0, 330.0)] {
            let mut both_on_grade = false;
            let mut reached_valley = false;
            for _ in 0..340 {
                let events = step_scratch(&world, &mut body, walk(direction));
                assert!(body.ground.on_ground, "lost support at {:?}: {:?}", body.kinematics.pos, events.contacts);
                let x = body.kinematics.pos.x;
                if (964.0..976.0).contains(&x) && body.kinematics.pos.y > 751.0 {
                    reached_valley = true;
                }
                if (520.0..600.0).contains(&x) {
                    let map = body.kinematics.material_map().unwrap();
                    for foot in profile.anchors(body.kinematics.canonical_size * 0.5) {
                        let foot = map.point(foot).unwrap();
                        assert!((foot.y - (852.0 - (foot.x - 400.0) * 0.4)).abs() < 0.02, "{foot:?}");
                    }
                    both_on_grade = true;
                }
                if (x - end) * direction >= 0.0 { break; }
            }
            assert!(both_on_grade && reached_valley && (body.kinematics.pos.x - end) * direction >= 0.0, "{:?}", body.kinematics.pos);
        }
    }

    #[test]
    fn paired_support_releases_after_the_last_foot_leaves_a_ledge() {
        let world = World::new("ledge", Vec2::new(1600.0, 1200.0), Vec2::ZERO, vec![
            Block::solid("ledge", Vec2::new(0.0, 852.0), Vec2::new(490.0, 48.0)),
        ]);
        let mut body = dog_at(Vec2::new(420.0, 820.0));
        let mut saw_one = false;
        for _ in 0..120 {
            let events = step_scratch(&world, &mut body, walk(1.0));
            let feet = events.contacts.iter().filter(|c| c.kind == ContactKind::Support).count();
            if body.ground.on_ground && feet == 1 {
                saw_one = true;
            }
            if !body.ground.on_ground && body.kinematics.pos.x > 490.0 {
                break;
            }
        }
        assert!(saw_one);
        assert!(!body.ground.on_ground && body.kinematics.pos.x > 515.0, "{:?}", body.kinematics.pos);
    }

    #[test]
    fn the_torso_stops_at_a_ceiling_and_the_feet_keep_their_accepted_pose() {
        let mut world = test_world();
        world.chains.push(SurfaceChain::open("ramp", vec![Vec2::new(400.0, 852.0), Vec2::new(700.0, 732.0)]));
        let ceiling = Block::solid("ceiling lip", Vec2::new(550.0, 690.0), Vec2::new(180.0, 30.0));
        let bounds = ceiling.aabb;
        world.blocks.push(ceiling);
        let mut body = dog_at(Vec2::new(370.0, 820.0));
        let mut stopped = false;
        for _ in 0..180 {
            let events = step_scratch(&world, &mut body, walk(1.0));
            let map = body.kinematics.material_map().unwrap();
            let torso = crate::CombatVolume::convex(body.kinematics.canonical_material().unwrap()
                .polygon().unwrap().into_iter().map(|p| map.point(p).unwrap()).collect());
            assert!(!torso.intersects_aabb(bounds));
            if events.contacts.iter().any(|c| c.kind == ContactKind::Head) {
                assert!(body.ground.on_ground);
                assert!(events.contacts.iter().any(|c| c.kind == ContactKind::Support));
                stopped = true;
                break;
            }
        }
        assert!(stopped && body.kinematics.pos.x > 460.0 && body.kinematics.pos.x < 700.0, "{:?}", body.kinematics.pos);
    }

    #[test]
    fn a_paired_body_leaves_its_support_on_a_jump_and_lands_on_the_grade() {
        use crate::movement::{ActionEdges, Edge, MovementAction};
        let mut world = test_world();
        world.chains.push(SurfaceChain::open("ramp", vec![Vec2::new(400.0, 852.0), Vec2::new(900.0, 652.0)]));
        let mut body = dog_at(Vec2::new(600.0, 710.0));
        for _ in 0..90 {
            step_scratch(&world, &mut body, InputState::default());
            if body.ground.on_ground { break; }
        }
        assert!(body.ground.on_ground && body.kinematics.material.render_angle().abs() > 0.2);
        step_scratch(&world, &mut body, InputState {
            movement: ActionEdges::EMPTY.with(MovementAction::Jump, Edge { pressed: true, held: true, released: false }),
            ..Default::default()
        });
        assert!(!body.ground.on_ground && body.kinematics.vel.y < 0.0);
        for _ in 0..120 {
            let events = step_scratch(&world, &mut body, InputState::default());
            if body.ground.on_ground {
                assert!(events.contacts.iter().any(|c| c.kind == ContactKind::Support));
                assert!(body.kinematics.pos.y < 810.0);
                return;
            }
        }
        panic!("the dog did not land: {:?}", body.kinematics.pos);
    }
}
