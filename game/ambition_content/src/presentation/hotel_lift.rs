//! The lift's look: its doors, its floor indicators and its motor's hum,
//! read from [`HotelLift`]. Presentation only: it decides nothing.
//!
//! - Each `math_hotel_lift_doors` prop shows the frame of its `open` row that
//!   its doors' openness asks for: the cabin's doors open as the lift says;
//!   a landing's open only while the cabin stands there.
//! - Over each door, the indicator window shows the cabin's floor, and an
//!   arrow while it moves.
//! - The motor hums while the cabin moves and someone rides in it.

use bevy::prelude::*;

use crate::hotel::lift::{cues, landing_floor, HotelLift, LiftPhase};
use crate::hotel::number::{abbreviate, FloorIndex};
use crate::hotel::source::authored;
use ambition_platformer2d::world::rooms::LiveRoomSpecs;
use ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance;
use ambition_render::rendering::PropVisual;
use ambition_sprite_sheet::character::CharacterAnimator;

/// The doors' prop kind (`math_hotel_props.py`).
pub const LIFT_DOORS: &str = "math_hotel_lift_doors";
/// The frames of the doors' `open` row.
const DOOR_FRAMES: usize = 8;
/// The indicator window's middle, down from the top of the doors' picture
/// (200 tall), and the picture's height.
const INDICATOR_FROM_TOP: f32 = 21.0;
const DOORS_HEIGHT: f32 = 200.0;
const INDICATOR: Color = Color::srgb(1.0, 0.72, 0.30);

/// Which lift door a doors prop stands at.
#[derive(Clone, Debug, PartialEq, Eq)]
enum DoorsOf {
    Cabin,
    Landing(FloorIndex),
}

/// How open the doors of `of` are, 0 to 1.
fn openness(lift: &HotelLift, of: &DoorsOf) -> f32 {
    let floor = match of {
        DoorsOf::Cabin => return lift.door_openness(),
        DoorsOf::Landing(floor) => floor,
    };
    match &lift.journey {
        None => f32::from(u8::from(lift.stop == *floor)),
        Some(journey) => match journey.phase {
            LiftPhase::Closing if journey.from == *floor => 1.0 - journey.progress(),
            LiftPhase::Opening if journey.to == *floor => journey.progress(),
            _ => 0.0,
        },
    }
}

/// What the indicator over the doors says: the cabin's floor, and its way.
fn indicator(lift: &HotelLift) -> String {
    let floor = |floor: &FloorIndex| abbreviate(&floor.digits(), 7);
    match &lift.journey {
        Some(journey) if matches!(journey.phase, LiftPhase::Moving) => {
            format!("{} {}", if journey.going_up() { "\u{25B2}" } else { "\u{25BC}" }, floor(&journey.to))
        }
        Some(journey) if matches!(journey.phase, LiftPhase::Closing) => floor(&journey.from),
        Some(journey) => floor(&journey.to),
        None => floor(&lift.stop),
    }
}

/// The indicator's text, a child of a doors prop.
#[derive(Component)]
struct LiftIndicator;

/// Show each lift door's frame and indicator.
fn show_lift_doors(
    mut commands: Commands,
    lift: Option<Res<HotelLift>>,
    rooms: LiveRoomSpecs,
    mut doors: Query<(Entity, &PropVisual, &InRoomInstance, &mut CharacterAnimator, Option<&Children>)>,
    mut indicators: Query<&mut Text2d, With<LiftIndicator>>,
) {
    let Some(lift) = lift else { return };
    let words = indicator(&lift);
    for (entity, prop, stamp, mut animator, children) in &mut doors {
        if prop.kind != LIFT_DOORS {
            continue;
        }
        let Some((_, definition)) = rooms.live_rooms().find(|(room, _)| *room == stamp.0) else { continue };
        let of = if definition.id() == authored::LIFT {
            DoorsOf::Cabin
        } else if definition.id() == authored::LOBBY {
            DoorsOf::Landing(FloorIndex::ground())
        } else if let Some(floor) = landing_floor(definition.id(), authored::LIFT_LANDING) {
            DoorsOf::Landing(floor)
        } else {
            continue;
        };
        let frame = (openness(&lift, &of) * (DOOR_FRAMES - 1) as f32).round() as usize;
        if let Some(slot) = animator.spec.clip_slot(["open"]) {
            if animator.showing_clip() != Some(slot) || animator.frame != frame {
                animator.show_cell(slot, frame);
            }
        }
        let shown = children.and_then(|children| children.iter().find(|child| indicators.contains(*child)));
        match shown {
            Some(child) => {
                if let Ok(mut text) = indicators.get_mut(child) {
                    if text.0 != words {
                        text.0 = words.clone();
                    }
                }
            }
            None => {
                // The window's middle, from the prop's middle (its picture is
                // drawn to its box).
                let up = (DOORS_HEIGHT * 0.5 - INDICATOR_FROM_TOP) / DOORS_HEIGHT * prop.size.y;
                commands.entity(entity).with_child((
                    LiftIndicator,
                    Text2d::new(words.clone()),
                    TextFont { font_size: bevy::text::FontSize::Px(13.0), ..default() },
                    TextColor(INDICATOR),
                    Transform::from_xyz(0.0, up, 0.01),
                ));
            }
        }
    }
}

/// Hum the motor while the cabin moves with a driven body in it.
fn hum_the_motor(
    lift: Option<Res<HotelLift>>,
    rooms: LiveRoomSpecs,
    drivers: Query<Entity, With<ambition_platformer2d::characters::control::DrivingParticipant>>,
    loops: Option<ambition_sfx::SfxLoopWriter>,
    mut humming: Local<bool>,
) {
    let Some(mut loops) = loops else { return };
    let key = ambition_sfx::SfxLoopKey(0x4c49_4654_4d4f_544f);
    let moving = lift.as_deref().and_then(|lift| lift.journey.as_ref()).is_some_and(|journey| {
        matches!(journey.phase, LiftPhase::Moving) || (journey.phase == LiftPhase::Arriving && journey.progress() < 0.5)
    });
    let riding = drivers
        .iter()
        .any(|body| rooms.definition_of(body).is_some_and(|definition| definition.id() == authored::LIFT));
    if moving && riding {
        loops.hold(key, cues::MOTOR, ambition_sfx::SfxEmitter::Global, 0.35);
        *humming = true;
    } else if std::mem::take(&mut *humming) {
        loops.stop(key, 0.5);
    }
}

/// Install the lift's look. Visible builds only.
pub(super) fn install(app: &mut App) {
    app.add_systems(Update, (show_lift_doors, hum_the_motor));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_landings_doors_open_only_where_the_cabin_stands() {
        let mut lift = HotelLift::default();
        let ground = DoorsOf::Landing(FloorIndex::ground());
        let five = DoorsOf::Landing(FloorIndex::from_u64(5).unwrap());
        assert_eq!((openness(&lift, &ground), openness(&lift, &five), openness(&lift, &DoorsOf::Cabin)), (1.0, 0.0, 1.0));
        lift.stop = FloorIndex::from_u64(5).unwrap();
        assert_eq!((openness(&lift, &ground), openness(&lift, &five)), (0.0, 1.0));
        assert_eq!(indicator(&lift), "5");
    }
}
