//! What an authored technique puts in the world that can hurt somebody, and
//! the laws by which it gets there.
//!
//! `ThreatTravel`, `MoveHazard` and the `hazard_of` lowering are a closed
//! family: a hazard's travel law, what it does on contact, and the effect keys
//! the catalog knows. The family reads only the effect params it lowers from.
//!
//! `hazard_of` is `pub(crate)`: `MoveSpec::frame_data` calls it. Callers
//! outside this crate read [`MoveFrameData::hazard`], the joined answer.
//!
//! [`MoveFrameData::hazard`]: crate::MoveFrameData::hazard

use crate::EffectRef;

/// The movement stick controls this shot after release. The offset
/// starts at the muzzle in the facing frame of the move.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShotGuidance {
    pub speed: f32,
    pub offset: (f32, f32),
    pub radius: f32,
    pub lifetime_s: f32,
    pub turn_rate_rad_s: f32,
}

impl ShotGuidance {
    fn straight(self) -> ThreatTravel {
        ThreatTravel::Straight {
            speed: self.speed,
            span: self.speed * self.lifetime_s,
            free: self.offset.0.abs() + self.radius,
        }
    }

    /// Maximum height change at a forward distance from the muzzle.
    /// Turn at full rate, then continue on the tangent when control ends.
    pub fn vertical_reach(self, forward: f32, control_s: f32) -> f32 {
        let radius = self.speed / self.turn_rate_rad_s;
        let distance = forward.max(0.0);
        let limit = std::f32::consts::FRAC_PI_2;
        let angle = (self.turn_rate_rad_s * control_s.clamp(0.0, self.lifetime_s)).min(limit);
        let (sin, cos) = angle.sin_cos();
        let arc_rise = radius * (1.0 - cos);
        let coast_s = self.lifetime_s - angle / self.turn_rate_rad_s;
        let max_rise = arc_rise + self.speed * sin * coast_s;
        let rise = if distance < radius * sin {
            radius - (radius * radius - distance * distance).max(0.0).sqrt()
        } else if angle >= limit {
            max_rise
        } else {
            arc_rise + (distance - radius * sin) * sin / cos
        };
        rise.min(max_rise)
    }
}

impl crate::MoveEvent {
    /// Only effects that read the caster's stick offer this control.
    pub fn shot_guidance(&self) -> Option<ShotGuidance> {
        let crate::MoveEventKind::Effect(effect) = &self.kind else { return None };
        match hazard_of(effect)? {
            MoveHazard::Spawned { travel: ThreatTravel::Steered(shot), .. } => Some(shot),
            _ => None,
        }
    }
}

/// What an unjoined reader gets for a move that pulls the owner's own ranged
/// trigger.
///
/// The body owns the number, not the move:
/// [`MoveEventKind::Ranged`](crate::MoveEventKind::Ranged) fires the body's
/// `RangedActionSpec` (speed, flight, lifetime), and a catalog derivation has
/// no body. So this states only what is true of all of them: a shot crosses
/// ground a swing cannot. It is wider than any shipped stage, so to a reader
/// that cannot narrow it, a ranged move is admitted wherever the opponent is.
///
/// The kit builder joins a move to its body's action and answers
/// [`MoveHazard::OwnersRangedAction`] with real numbers.
pub const RANGED_ACTION_REACH: f32 = 1_000.0;

/// How a hazard covers the ground between leaving its owner and touching
/// somebody: the law, not a sample of it.
///
/// A `(reach, speed)` pair describes only uniform motion, and some shipped
/// shapes are not uniform:
///
/// - A boomerang decelerates to a standstill at its turnaround, so its average
///   speed is correct only at maximum range. (Projectile Polygon's ponytail,
///   `v0` 430px/s turning at 0.34s, reaches 40px in 0.111s; the average-speed
///   model gives 0.186s.)
/// - A laid bomb is an object on a fuse, not a projectile whose blast is live
///   when it lands.
///
/// So the type answers `time_to(distance)`, not `speed`. A shape that cannot
/// reach a distance returns `None`.
///
/// Add a variant together with the content that needs it. A homing shot, a
/// tether or a proximity mine is a new law, not a new scalar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ThreatTravel {
    /// A horizontal shot that can turn under stick control.
    Steered(ShotGuidance),
    /// Constant velocity, out to `span` of centre travel.
    Straight {
        /// px/s, constant.
        speed: f32,
        /// How far the hazard's center travels before it expires.
        span: f32,
        /// Ground the hazard covers without flying: its spawn offset, its own
        /// half-extent, and any splash. Subtracted before the flight time is
        /// solved, because a shot touches somebody with its edge.
        free: f32,
    },
    /// A decelerating out-leg that stops at `out_s` and turns around:
    ///
    /// ```text
    /// x(t) = v0 t - v0 t^2 / (2 out_s),   x(out_s) = v0 out_s / 2
    /// ```
    ///
    /// The return leg is not modeled: a fighter deciding whether to throw one
    /// asks when it first connects, which is on the out-leg.
    Boomerang {
        /// Launch speed, px/s, before the deceleration.
        v0: f32,
        /// When it reaches the turnaround, seconds after release.
        out_s: f32,
        /// As [`Self::Straight::free`].
        free: f32,
    },
    /// An object put somewhere, which goes off by itself after
    /// `detonates_by_s` and can hurt somebody within `reach`. A bomb on a fuse.
    Placed {
        /// Where the object appears, body-local (`+x` toward facing, `+y`
        /// gravity-down), the frame its authored offset is written in.
        at: (f32, f32),
        /// How far from `at` the blast can touch somebody. The hazardous
        /// region is this disc, not a radius around the body: the polygon's
        /// bomb sits at `(-16, +14)`, behind and below, with a 56px blast, so
        /// it covers somebody behind her that a radius from her body would
        /// call out of reach, and misses somebody 70px in front that the old
        /// scalar (`|offset.x| + blast`, 72px) said it reached.
        radius: f32,
        /// Seconds after the object appears before it goes off by itself.
        ///
        /// A deadline, not an earliest time. The shipped bomb detonates after
        /// its fuse or on a hard enough impact (`DropBombParams::impact_speed`),
        /// whichever is first. The impact road depends on others and is not
        /// modeled; the deadline is what the thrower can count on.
        detonates_by_s: f32,
    },
}

impl ThreatTravel {
    /// The farthest this hazard can hurt somebody, measured from the body.
    pub fn reach(self) -> f32 {
        match self {
            Self::Steered(shot) => shot.straight().reach(),
            Self::Straight { span, free, .. } => free + span.max(0.0),
            Self::Boomerang { v0, out_s, free } => {
                free + (v0.max(0.0) * out_s.max(0.0) / 2.0)
            }
            Self::Placed { at, radius, .. } => (at.0 * at.0 + at.1 * at.1).sqrt() + radius.max(0.0),
        }
    }

    /// When this hazard goes off by itself, seconds from release; `0.0` for
    /// anything dangerous from the moment it exists.
    ///
    /// A deadline, not an earliest time (see [`Self::Placed::detonates_by_s`]).
    ///
    /// This is a separate question from [`Self::travel_to`]. Feeding a bomb's
    /// fuse into the aim lead would extrapolate the opponent seconds ahead,
    /// out of the blast, and the brain would stop using the bomb.
    ///
    /// Nothing prices the fuse yet. "Will they be within 72px in four
    /// seconds" is a stage-control question, and the attack-admission rule
    /// prices strikes. Like counters and buffs, traps stay off the attack
    /// ranking until a defensive feature can price them.
    pub fn detonates_by_s(self) -> f32 {
        match self {
            Self::Steered(_) | Self::Straight { .. } | Self::Boomerang { .. } => 0.0,
            Self::Placed {
                detonates_by_s, ..
            } => detonates_by_s.max(0.0),
        }
    }

    /// Seconds between the hazard's release and the moment its dangerous
    /// region first covers something `distance` away. `None` when it never
    /// does.
    ///
    /// This is the aiming question. A placed object answers `0.0`: there is
    /// nothing to aim, and its fuse is [`Self::detonates_by_s`].
    ///
    /// The `None` is required. A consumer that fell back to a number would
    /// lead its aim at a shot that cannot land.
    pub fn travel_to(self, distance: f32) -> Option<f32> {
        if distance > self.reach() {
            return None;
        }
        match self {
            Self::Steered(shot) => shot.straight().travel_to(distance),
            Self::Straight { speed, free, .. } => {
                let fly = (distance - free).max(0.0);
                if fly <= 0.0 {
                    return Some(0.0);
                }
                (speed > 0.0).then(|| fly / speed)
            }
            Self::Boomerang { v0, out_s, free } => {
                let fly = (distance - free).max(0.0);
                if fly <= 0.0 {
                    return Some(0.0);
                }
                if v0 <= 0.0 || out_s <= 0.0 {
                    return None;
                }
                // The earlier root of `t^2 - 2 out_s t + 2 out_s fly / v0 = 0`,
                // which is the out-leg; the later root is the return leg, not
                // modeled. The discriminant is non-negative while
                // `fly <= v0 out_s / 2`, which the guard above ensures.
                let disc = (out_s * out_s - 2.0 * out_s * fly / v0).max(0.0);
                Some(out_s - disc.sqrt())
            }
            Self::Placed { .. } => Some(0.0),
        }
    }
}

/// What a move puts into the world that can hurt somebody. For the one shape
/// the catalog cannot measure, it is a request to the layer that can.
///
/// A single distance answered three questions at once: how far the hazard
/// gets, whether there is one, and whose number it is. This type separates
/// them, so each new hazard is not another special case folded into a `max`.
///
/// It keeps the travel law, so a consumer can ask when the hazard arrives,
/// not only when it is thrown. (A bolt that crosses 671px at 300px/s lands up
/// to two seconds after the throw.)
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MoveHazard {
    /// An authored hazard the catalog can measure whole, carrying the law it
    /// travels by rather than a sample of it.
    Spawned {
        /// How it covers the ground between leaving its owner and touching
        /// somebody.
        travel: ThreatTravel,
        /// What it takes off the target when it arrives.
        ///
        /// [`MoveFrameData::max_damage`](crate::MoveFrameData::max_damage)
        /// folds only Active volumes, so without this a hazard move would be
        /// priced at zero power.
        ///
        /// The uncharged shot, like the travel law: a `RangedCharge` multiplies
        /// damage and speed, and the brain weighs the press it is about to
        /// make.
        damage: i32,
        /// How hard it throws the target, by the same strike law a volume's
        /// `knockback` / `knockback_growth` states. `None` when the spawner
        /// states no growing launch (the fixed nudge every shot has dealt), or
        /// when nothing has priced this hazard's launch yet.
        launch: Option<ShotLaunch>,
    },
    /// The move pulls the owner's own ranged trigger
    /// ([`MoveEventKind::Ranged`](crate::MoveEventKind::Ranged)), whose speed,
    /// flight and lifetime are the body's `RangedActionSpec`, not the move's.
    ///
    /// A request, not an answer. [`Self::reach`] answers it with the standing
    /// fallback for an unjoined introspecting reader. A reader that can see the
    /// body replaces the variant; if the body has no ranged action, it
    /// replaces it with nothing.
    ///
    /// It must never reach a fighter's kit. `resolve_owners_ranged_action`
    /// clears the hazard when neither an equipped weapon nor the body's
    /// standing action answers, and [`Self::travel_to`] refuses to answer for
    /// this variant.
    OwnersRangedAction,
}

/// A spawned hazard's growing launch: `base` px/s plus `growth` px/s per
/// point of the victim's percent, the law a volume's `knockback` /
/// `knockback_growth` states.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShotLaunch {
    pub base: f32,
    pub growth: f32,
}

impl ShotLaunch {
    /// The launch speed against an opponent under `conditions`, by the one
    /// copy of the law (`launch::launch_speed`).
    pub fn at(self, conditions: crate::launch::LaunchConditions) -> f32 {
        crate::launch::launch_speed(self.base, Some(self.growth), conditions)
    }
}

impl MoveHazard {
    /// Does this hazard's dangerous region come within `slack` of somebody at
    /// `foe_local` (body-local, as [`ThreatTravel::Placed::at`])? A placed
    /// object answers with its own disc; anything that flies answers with its
    /// reach from the body, since it can be aimed.
    pub fn reaches(self, foe_local: (f32, f32), slack: f32) -> bool {
        let length = |v: (f32, f32)| (v.0 * v.0 + v.1 * v.1).sqrt();
        match self {
            Self::Spawned { travel: ThreatTravel::Placed { at, radius, .. }, .. } => {
                length((foe_local.0 - at.0, foe_local.1 - at.1)) <= radius.max(0.0) + slack
            }
            _ => length(foe_local) <= self.reach() + slack,
        }
    }

    /// What this hazard throws its target for, when anything states it.
    pub fn launch(self) -> Option<ShotLaunch> {
        match self {
            Self::Spawned { launch, .. } => launch,
            Self::OwnersRangedAction => None,
        }
    }

    /// How far this hazard reaches, with [`RANGED_ACTION_REACH`] standing in
    /// for an unresolved ranged action.
    pub fn reach(self) -> f32 {
        match self {
            Self::Spawned { travel, .. } => travel.reach(),
            Self::OwnersRangedAction => RANGED_ACTION_REACH,
        }
    }

    /// Seconds from release until this hazard's dangerous region covers
    /// something `distance` away. `None` when it never does, and `None` for an
    /// unresolved ranged action, which has no law.
    pub fn travel_to(self, distance: f32) -> Option<f32> {
        match self {
            Self::Spawned { travel, .. } => travel.travel_to(distance),
            Self::OwnersRangedAction => None,
        }
    }

    /// Does this hazard's damage land at the time [`Self::travel_to`] answers?
    ///
    /// `Placed` answers `Some(0.0)` to `travel_to`, which is right for aiming
    /// and wrong for paying: the bomb's damage comes after its fuse or on a
    /// hard impact, not when it is dropped. So `travel_to` stays the aiming
    /// answer, and this says whether arrival is also the damage moment: true
    /// for a thing that flies, false for a thing that waits. Until the brain
    /// can price stage control, a trap's direct strike payoff is zero.
    ///
    /// `OwnersRangedAction` is false for another reason: its numbers are on
    /// the body, so an unresolved request answers neither question.
    /// [`Self::damage`] also gives nothing for it.
    ///
    /// A match on the variant, not a field on `Spawned`, so a new travel law
    /// is a compile error here and must answer. A default of `true` would be
    /// the optimistic reading this avoids.
    pub fn strikes_on_arrival(self) -> bool {
        match self {
            Self::Spawned { travel, .. } => match travel {
                ThreatTravel::Steered(_) | ThreatTravel::Straight { .. } | ThreatTravel::Boomerang { .. } => true,
                ThreatTravel::Placed { .. } => false,
            },
            Self::OwnersRangedAction => false,
        }
    }

    /// When this hazard goes off by itself, seconds from release; `0.0` for
    /// an unresolved ranged action, which claims nothing.
    pub fn detonates_by_s(self) -> f32 {
        match self {
            Self::Spawned { travel, .. } => travel.detonates_by_s(),
            Self::OwnersRangedAction => 0.0,
        }
    }

    /// What this hazard takes off whoever it reaches. `0` for an unresolved
    /// ranged action, whose damage is on the body.
    ///
    /// That `0` is a refusal, not a measurement, like [`Self::travel_to`]'s
    /// `None`: a reader that can see the body replaces the variant. See
    /// [`MoveFrameData::strongest_hit`](crate::MoveFrameData::strongest_hit),
    /// where the two roads meet.
    pub fn damage(self) -> i32 {
        match self {
            Self::Spawned { damage, .. } => damage,
            Self::OwnersRangedAction => 0,
        }
    }
}

/// What an authored technique puts in the world that can hurt somebody, from
/// where the move puts it. `None` for keys that put no hazard anywhere (most
/// of them).
///
/// A launcher authors no Active volume on its owner's body, so without this
/// its `coverage: None` would look like a counter, a buff or a taunt.
///
/// The table covers the roster, not the whole vocabulary. Other hazard
/// techniques (`smash_mine::PLACE_MINE`, `smash_mark::MARK_BODY`,
/// `smash_tether::TETHER_PULL`, `smash_homing::HOMING_DASH`) have no authored
/// customer yet. Add the arm with the move.
///
/// A key not listed here answers `None`. The admission rule reads that as
/// "this move offers the opponent nothing" and keeps it off the attack menu.
/// The symptom is a new projectile that is never thrown.
///
/// The main projectile road is not a key: an ordinary ranged move pulls the
/// owner's trigger through
/// [`MoveEventKind::Ranged`](crate::MoveEventKind::Ranged) and authors no
/// Active volume. That arm is handled beside this one and answers
/// [`MoveHazard::OwnersRangedAction`].
pub(crate) fn hazard_of(effect: &EffectRef) -> Option<MoveHazard> {
    let hazard = match effect.key.as_str() {
        // A bolt travels under its own power until its clock runs out. Its
        // speed is constant, so this is the whole flight. It is an upper
        // bound: a steered bolt that turns covers less ground.
        crate::smash_bolt::STEERED_BOLT => effect
            .params
            .hydrate::<crate::smash_bolt::SteeredBoltParams>()
            .map(|p| {
                MoveHazard::Spawned {
                    travel: ThreatTravel::Steered(ShotGuidance {
                        speed: p.speed,
                        offset: p.offset,
                        radius: p.radius,
                        lifetime_s: p.lifetime_s,
                        turn_rate_rad_s: p.turn_rate_deg.to_radians(),
                    }),
                    damage: p.damage,
                    launch: None,
                }
            })
            .ok(),
        // A seeker flies like a bolt at a constant speed for its clock; it
        // turns toward the foe it locked, so the straight span is again an
        // upper bound.
        crate::smash_seeker::SEEKER => effect
            .params
            .hydrate::<crate::smash_seeker::SeekerParams>()
            .map(|p| MoveHazard::Spawned {
                travel: ThreatTravel::Straight {
                    speed: p.speed,
                    span: p.speed * p.lifetime_s,
                    free: p.offset.0.abs() + p.radius,
                },
                damage: p.damage,
                launch: None,
            })
            .ok(),
        // A drop bomb is dropped, not thrown. It appears at `offset` and only
        // the blast travels, so its reach is where it lands plus the blast
        // radius. `impact_speed` is a detonation threshold, not a launch
        // speed.
        crate::smash_bomb::DROP_BOMB => effect
            .params
            .hydrate::<crate::smash_bomb::DropBombParams>()
            .map(|p| {
                MoveHazard::Spawned {
                    travel: ThreatTravel::Placed {
                        at: p.offset,
                        radius: p.blast_radius,
                        // The fuse. It is the latest moment, not the only one:
                        // a bomb also detonates on a hard enough impact
                        // (`impact_speed`), which depends on others. The
                        // deadline is what the thrower can count on.
                        detonates_by_s: p.fuse_s,
                    },
                    // The blast at the center, which the move's authoring
                    // calls its damage. There is no falloff today; if one is
                    // added, it is a law for `ThreatTravel::Placed`, not a
                    // second scalar.
                    damage: p.damage,
                    launch: None,
                }
            })
            .ok(),
        // Two seeds that fly as one, and part. After that they do not hold the line.
        crate::smash_seeds::DIVERGING_SEEDS => effect
            .params
            .hydrate::<crate::smash_seeds::DivergingSeedsParams>()
            .map(|p| MoveHazard::Spawned {
                travel: ThreatTravel::Straight {
                    speed: p.speed,
                    span: p.speed * (p.parts_s + 1.0 / p.growth).min(p.lifetime_s),
                    free: p.offset.0.abs() + p.radius,
                },
                damage: p.damage,
                launch: None,
            })
            .ok(),
        // It waits where it was set until it is struck, called or out of time.
        crate::smash_butterflies::BUTTERFLIES => effect
            .params
            .hydrate::<crate::smash_butterflies::ButterfliesParams>()
            .map(|p| MoveHazard::Spawned {
                travel: ThreatTravel::Placed { at: p.offset, radius: p.radius, detonates_by_s: p.seconds },
                damage: p.damage,
                launch: None,
            })
            .ok(),
        // A copy that walks ahead and strikes, or an image that holds who breaks it.
        crate::smash_stand_in::STAND_IN => effect.params.hydrate::<crate::smash_stand_in::StandInParams>().ok().and_then(|p| {
            if p.walk_speed > 0.0 && p.walk_damage > 0 {
                Some(MoveHazard::Spawned {
                    travel: ThreatTravel::Straight { speed: p.walk_speed, span: (p.walk_speed * p.seconds).min(320.0), free: p.forward.abs() + 20.0 },
                    damage: p.walk_damage,
                    launch: None,
                })
            } else if p.break_holds_s > 0.0 {
                Some(MoveHazard::Spawned {
                    travel: ThreatTravel::Placed { at: (p.forward, 0.0), radius: 36.0, detonates_by_s: p.seconds },
                    damage: 1,
                    launch: None,
                })
            } else {
                None
            }
        }),
        // The image that a trade leaves when there is nobody to trade with.
        crate::smash_stand_in::TRADE_PLACES => effect.params.hydrate::<crate::smash_stand_in::TradePlacesParams>().ok().and_then(|p| {
            let image = p.or_leave.filter(|image| image.break_holds_s > 0.0)?;
            Some(MoveHazard::Spawned {
                travel: ThreatTravel::Placed { at: (image.forward, 0.0), radius: 36.0, detonates_by_s: image.seconds },
                damage: 1,
                launch: None,
            })
        }),
        // One vote is sure: her own. The count is at once and on all sides.
        crate::smash_stand_in::QUORUM => effect.params.hydrate::<crate::smash_stand_in::QuorumParams>().ok().and_then(|p| {
            let damage = *p.damage.first()?;
            Some(MoveHazard::Spawned { travel: ThreatTravel::Straight { speed: 6000.0, span: p.radius, free: p.radius }, damage, launch: None })
        }),
        _ => None,
    };
    // A non-positive reach is no hazard. The admission rule reads absence as
    // "offers nothing", and a `Some` of 0.0 would be admitted at point blank.
    hazard.filter(|h| h.reach() > 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shot_needs_room_to_turn_and_keeps_its_heading_after_control_ends() {
        let shot = ShotGuidance {
            speed: 100.0,
            turn_rate_rad_s: 1.0,
            offset: (0.0, 0.0),
            radius: 5.0,
            lifetime_s: 3.0,
        };
        assert_eq!(shot.vertical_reach(100.0, 0.0), 0.0);
        // A turn with radius 100 rises 20 at distance 60.
        assert!((shot.vertical_reach(60.0, 1.0) - 20.0).abs() < 0.001);
        let short = shot.vertical_reach(100.0, 0.5);
        assert!(short > shot.vertical_reach(60.0, 0.5));
        assert!(short < shot.vertical_reach(100.0, 1.0));
        assert!(shot.vertical_reach(100.0, 2.0).is_finite());
    }

    /// The projectile polygon's bomb as shipped (`movesets/projectile_polygon.ron`):
    /// it appears behind and below her, `(-16, 14)`, with a 56px blast.
    fn polygon_bomb() -> MoveHazard {
        MoveHazard::Spawned {
            travel: ThreatTravel::Placed { at: (-16.0, 14.0), radius: 56.0, detonates_by_s: 4.0 },
            damage: 12,
            launch: None,
        }
    }

    /// A placed hazard's region is its own disc, not a radius around the body.
    /// The old scalar (`|offset.x| + blast`, 72px) admitted a foe 70px in front
    /// and was blind to the blast's real shape.
    #[test]
    fn a_placed_bomb_reaches_its_own_region_not_a_radius_around_the_body() {
        let bomb = polygon_bomb();
        // Behind her, inside the blast.
        assert!(bomb.reaches((-40.0, 0.0), 0.0));
        // 70px in front: about 87px from where the bomb sits, out of a 56px
        // blast even with 24px of slack.
        assert!(!bomb.reaches((70.0, 0.0), 24.0));
        // The farthest it can touch, from the body.
        assert!((bomb.reach() - ((16.0f32 * 16.0 + 14.0 * 14.0).sqrt() + 56.0)).abs() < 1e-4);
        // Something that flies is still measured from the body.
        let shot = MoveHazard::Spawned {
            travel: ThreatTravel::Straight { speed: 300.0, span: 200.0, free: 0.0 },
            damage: 4,
            launch: None,
        };
        assert!(shot.reaches((-150.0, 0.0), 0.0));
        assert!(!shot.reaches((230.0, 0.0), 24.0));
    }
}
