use crate::snapshot::{put_u8, put_vec2, Reader, SnapshotState};

use super::AxisField;

pub(in crate::motion_codec) fn put_axis_maneuver_state(
    out: &mut Vec<u8>,
    state: &crate::AxisManeuverState,
) {
    state.write_axis(out);
}

pub(in crate::motion_codec) fn axis_maneuver_state(
    r: &mut Reader<'_>,
) -> Option<crate::AxisManeuverState> {
    crate::AxisManeuverState::read_axis(r)
}

impl AxisField for crate::Vec2 {
    fn write_axis(&self, out: &mut Vec<u8>) {
        put_vec2(out, *self);
    }

    fn read_axis(r: &mut Reader<'_>) -> Option<Self> {
        r.vec2()
    }

    #[inline(always)]
    fn same_bits(&self, other: &Self) -> bool {
        crate::snapshot::ExactState::same_bits(self, other)
    }
}

impl AxisField for Option<crate::movement::knockdown::LaunchDirection> {
    fn write_axis(&self, out: &mut Vec<u8>) {
        put_u8(
            out,
            self.map_or(0, crate::movement::knockdown::LaunchDirection::code),
        );
    }

    fn read_axis(r: &mut Reader<'_>) -> Option<Self> {
        Some(match r.u8()? {
            0 => None,
            code => Some(crate::movement::knockdown::LaunchDirection::from_code(
                code,
            )?),
        })
    }

    #[inline]
    fn same_bits(&self, other: &Self) -> bool {
        self == other
    }
}

impl AxisField for crate::movement::knockdown::GetupKind {
    fn write_axis(&self, out: &mut Vec<u8>) {
        put_u8(out, self.code());
    }

    fn read_axis(r: &mut Reader<'_>) -> Option<Self> {
        Self::from_code(r.u8()?)
    }

    #[inline]
    fn same_bits(&self, other: &Self) -> bool {
        self == other
    }
}

axis_fields!(crate::movement::knockdown::FloorRecovery {
    kind,
    occurrence,
    elapsed,
    seconds,
    push,
    jump_exit_after,
});

macro_rules! axis_use_enum_codec {
    ($ty:ty) => {
        impl AxisField for $ty {
            fn write_axis(&self, out: &mut Vec<u8>) {
                self.encode(out);
            }

            fn read_axis(r: &mut Reader<'_>) -> Option<Self> {
                Self::decode(r)
            }

            #[inline]
            fn same_bits(&self, other: &Self) -> bool {
                self == other
            }
        }
    };
}

axis_use_enum_codec!(crate::ledge_grab::LedgeGetupKind);
axis_use_enum_codec!(crate::ledge_grab::LedgeGrabQuality);
axis_use_enum_codec!(crate::WallHold);

impl AxisField for crate::AirDodgeAim {
    fn write_axis(&self, out: &mut Vec<u8>) {
        match self {
            Self::Neutral => put_u8(out, 0),
            Self::Aimed { up } => {
                put_u8(out, 1);
                up.write_axis(out);
            }
        }
    }

    fn read_axis(r: &mut Reader<'_>) -> Option<Self> {
        Some(match r.u8()? {
            0 => Self::Neutral,
            1 => Self::Aimed { up: AxisField::read_axis(r)? },
            _ => return None,
        })
    }

    #[inline]
    fn same_bits(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Neutral, Self::Neutral) => true,
            (Self::Aimed { up: a }, Self::Aimed { up: b }) => a.same_bits(b),
            _ => false,
        }
    }
}

/// One tag and the fields of the variant. The three functions name each field,
/// so an added one does not compile until each of them carries it.
macro_rules! axis_variants {
    ($ty:path { $($tag:literal => $variant:ident { $($field:ident / $other:ident),* }),+ $(,)? }) => {
        impl AxisField for $ty {
            fn write_axis(&self, out: &mut Vec<u8>) {
                match self {
                    $(Self::$variant { $($field),* } => {
                        put_u8(out, $tag);
                        $($field.write_axis(out);)*
                    })+
                }
            }

            fn read_axis(r: &mut Reader<'_>) -> Option<Self> {
                Some(match r.u8()? {
                    $($tag => Self::$variant { $($field: AxisField::read_axis(r)?),* },)+
                    _ => return None,
                })
            }

            #[inline]
            fn same_bits(&self, other: &Self) -> bool {
                match (self, other) {
                    $((Self::$variant { $($field),* }, Self::$variant { $($field: $other),* }) => {
                        true $(&& $field.same_bits($other))*
                    })+
                    _ => false,
                }
            }
        }
    };
}

axis_variants!(crate::Evade {
    0 => None {},
    1 => Roll { left / b_left, push / b_push, back / b_back },
    2 => Spot { left / b_left },
    3 => Air { left / b_left, push / b_push, aim / b_aim },
    4 => RollRecovery { left / b_left, back / b_back },
    5 => SpotRecovery { left / b_left },
    6 => AirRecovery { left / b_left, aim / b_aim },
    7 => LandingLag { left / b_left },
});

axis_fields!(crate::AxisManeuverState {
    coyote_timer,
    drop_through_timer,
    rebound_cooldown,
    wall_hold,
    pre_wall_vel,
    pre_wall_vel_age,
    time_off_ledge,
    ledge_grabs,
    buffer_jump,
    jump_squat_timer,
    jump_squat_attack,
    buffer_burst,
    buffer_blink,
    dash_timer,
    blink,
    blink_grace_timer,
    held_velocity_timer,
    evade,
    evade_invuln_timer,
    jab_locks,
    initial_dash_timer,
    initial_dash_dir,
    prev_steer_dir,
    turnaround_timer,
    teetering,
    air_jump_rise_owned,
    ledge_invuln_timer,
    ledge_vulnerable_timer,
    tumble_timer,
    tumble_until_landing,
    tumble_untechable,
    tumble_unannounced,
    tech_press_timer,
    tech_lockout_timer,
    knockdown_timer,
    getup_invuln_timer,
    launch_direction,
    prone_face_down,
    floor_recovery,
    floor_recoveries,
    ledge_grab,
    wire,
    gliding,
    fast_falling,
    running,
    flight_phase,
    phased_jump,
});

axis_fields!(crate::BlinkHold {
    held_for,
    quick_dir,
    aim,
    released,
});

axis_fields!(crate::PhasedJumpState {
    active,
    launch_band,
    hold_cancelled,
});

// The wire retains the authored settings of the move that started it.
axis_fields!(crate::WireState {
    anchor,
    length,
    angle,
    ang_vel,
    winch_speed,
    lift_remaining_s,
    lift_total_s,
    max_angle,
    swing_accel,
    release_rise,
    held,
    reel_speed,
    min_length,
    max_length,
    release_hop,
});

axis_fields!(crate::LedgeContact {
    wall_normal_x,
    anchor,
    climb_target,
});

axis_fields!(crate::LedgeGrabState {
    contact,
    elapsed,
    climbing,
    getup_kind,
    climb_elapsed,
    momentum_at_grab,
    grab_quality,
    offset,
    queued,
});

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AirDodgeAim, Evade, Vec2};

    #[test]
    fn each_evade_reads_back_as_it_was_written_and_no_two_look_the_same() {
        let push = Vec2::new(3.0, -4.0);
        let evades = [
            Evade::None,
            Evade::Roll { left: 0.2, push: 300.0, back: false },
            Evade::Roll { left: 0.2, push: 300.0, back: true },
            Evade::Spot { left: 0.2 },
            Evade::Air { left: 0.2, push, aim: AirDodgeAim::Neutral },
            Evade::Air { left: 0.2, push, aim: AirDodgeAim::Aimed { up: 0.0 } },
            Evade::RollRecovery { left: 0.2, back: true },
            Evade::SpotRecovery { left: 0.2 },
            Evade::AirRecovery { left: 0.2, aim: AirDodgeAim::Aimed { up: -1.0 } },
            Evade::LandingLag { left: 0.2 },
        ];
        for (at, evade) in evades.iter().enumerate() {
            let mut bytes = Vec::new();
            evade.write_axis(&mut bytes);
            let read = Evade::read_axis(&mut Reader::new(&bytes)).expect("it reads back");
            assert_eq!(read, *evade);
            for (other_at, other) in evades.iter().enumerate() {
                assert_eq!(evade.same_bits(other), at == other_at, "{evade:?} against {other:?}");
            }
        }
    }
}
