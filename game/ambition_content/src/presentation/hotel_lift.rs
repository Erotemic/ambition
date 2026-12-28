//! The lift's look: its doors, its floor indicators and its motor's hum,
//! read from [`HotelLift`]. Presentation only: it decides nothing.
//!
//! - Each `math_hotel_lift_doors` prop shows the frame of its `open` row that
//!   its doors' openness asks for: the cabin's doors open as the lift says;
//!   a landing's open only while the cabin stands there.
//! - Over each door, the indicator window shows the cabin's floor, and an
//!   arrow while it moves. A landing's lamp lights while it has a call.
//! - Over a landing's doors, words say what a call there does ("Called. The
//!   lift is coming."), and on the floor of the room a passenger asked to
//!   find, which door it is.
//! - On that floor, the room's door sign is lit gold and marked.
//! - The motor hums while the cabin moves and someone rides in it.

use bevy::prelude::*;

use crate::hotel::express::door_words;
use crate::hotel::lift::{cues, landing_floor, CallStatus, HotelLift, LiftPhase};
use crate::hotel::number::{abbreviate, FloorIndex};
use crate::hotel::source::authored;
use ambition_platformer2d::world::rooms::LiveRoomSpecs;
use ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance;
use ambition_render::rendering::{PropClip, PropVisual};
use ambition_render::ui_fonts::{UiFontWeight, UiFonts};

/// The doors' prop kind (`math_hotel_props.py`).
pub const LIFT_DOORS: &str = "math_hotel_lift_doors";
/// A landing's call button (`math_hotel_props.py`): rows `idle` and `lit`.
pub const CALL_BUTTON: &str = "math_hotel_call_button";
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

/// What the indicator over the doors of `of` says: the cabin's floor, its
/// way, and at a landing, the lamp of a call there.
fn indicator(lift: &HotelLift, of: &DoorsOf, arrow_on: bool) -> String {
    let lamp = match of {
        DoorsOf::Landing(floor) if matches!(lift.call_status(floor), CallStatus::Waiting | CallStatus::Coming) => "\u{25CF} ",
        _ => "",
    };
    format!("{lamp}{}", cabin_floor(lift, arrow_on))
}

/// The cabin's floor and way, as an indicator shows them.
/// While the cabin moves, its arrow blinks (`arrow_on` off: a space of the
/// arrow's width, so the number does not move).
fn cabin_floor(lift: &HotelLift, arrow_on: bool) -> String {
    let floor = |floor: &FloorIndex| abbreviate(&floor.digits(), 7);
    match &lift.journey {
        Some(journey) if matches!(journey.phase, LiftPhase::Moving) => {
            let arrow = if !arrow_on { "\u{2007}" } else if journey.going_up() { "\u{25B2}" } else { "\u{25BC}" };
            format!("{arrow} {}", floor(&journey.to))
        }
        Some(journey) if matches!(journey.phase, LiftPhase::Closing) => floor(&journey.from),
        Some(journey) => floor(&journey.to),
        None => floor(&lift.stop),
    }
}

/// What the words over the doors of `of` say: at a landing, a call's state
/// and the room sought on its floor. Empty: no words.
fn hint(lift: &HotelLift, of: &DoorsOf) -> String {
    let DoorsOf::Landing(floor) = of else { return String::new() };
    let mut lines = Vec::new();
    match lift.call_status(floor) {
        status @ (CallStatus::Waiting | CallStatus::Coming | CallStatus::TooManyCalls) => lines.push(status.words().to_string()),
        CallStatus::Here | CallStatus::NotCalled => {}
    }
    if let Some(room) = lift.sought.as_ref().filter(|room| room.floor() == *floor) {
        lines.push(format!("Room {}: {} \u{2192}", room.sign_text(18), door_words(room.door())));
    }
    lines.join("\n")
}

/// The game's UI face at `size` (it has the indicator's lamp and arrows),
/// or Bevy's own when the fonts are not loaded.
fn text_font(fonts: Option<&UiFonts>, size: f32) -> TextFont {
    fonts.map(|fonts| fonts.text_font(size, UiFontWeight::Semibold)).unwrap_or(TextFont {
        font_size: bevy::text::FontSize::Px(size),
        ..default()
    })
}

/// The indicator's text, a child of a doors prop.
#[derive(Component)]
struct LiftIndicator;

/// The words over a doors prop.
#[derive(Component)]
struct LiftHint;

const HINT: Color = Color::srgb(1.0, 0.90, 0.62);

/// Show each lift door's frame and indicator.
#[allow(clippy::too_many_arguments)]
fn show_lift_doors(
    mut commands: Commands,
    time: Res<Time>,
    lift: Option<Res<HotelLift>>,
    rooms: LiveRoomSpecs,
    mut doors: Query<(Entity, &PropVisual, &InRoomInstance, Option<&PropClip>, Option<&Children>)>,
    mut indicators: Query<&mut Text2d, (With<LiftIndicator>, Without<LiftHint>)>,
    mut hints: Query<&mut Text2d, (With<LiftHint>, Without<LiftIndicator>)>,
    fonts: Option<Res<UiFonts>>,
) {
    let Some(lift) = lift else { return };
    for (entity, prop, stamp, clip, children) in &mut doors {
        if prop.kind != LIFT_DOORS {
            continue;
        }
        let Some((_, definition)) = rooms.live_rooms().find(|(room, _)| *room == stamp.0) else { continue };
        let of = if definition.id() == authored::LIFT {
            DoorsOf::Cabin
        } else if let Some(floor) = landing_floor(definition.id(), authored::LIFT_LANDING) {
            DoorsOf::Landing(floor)
        } else {
            continue;
        };
        // The doors' row at the frame their openness asks for: a prop's
        // clip is the game's say over its idle row (`PropClip`), held at a
        // phase of the row.
        let frame = (openness(&lift, &of) * (DOOR_FRAMES - 1) as f32).round();
        let wanted = PropClip(
            ambition_sim_view::ClipRequest::only("open")
                .timed(ambition_sim_view::ClipTime::Phase(frame / (DOOR_FRAMES - 1) as f32)),
        );
        if clip != Some(&wanted) {
            commands.entity(entity).insert(wanted);
        }
        // The arrow blinks at 2.5 Hz while the cabin moves.
        let arrow_on = (time.elapsed_secs() * 2.5).fract() < 0.6;
        let words = indicator(&lift, &of, arrow_on);
        let hinted = hint(&lift, &of);
        let hint_child = children.and_then(|children| children.iter().find(|child| hints.contains(*child)));
        match hint_child {
            Some(child) => {
                if let Ok(mut text) = hints.get_mut(child) {
                    if text.0 != hinted {
                        text.0 = hinted.clone();
                    }
                }
            }
            None => {
                // Over the doors' picture.
                commands.entity(entity).with_child((
                    LiftHint,
                    Text2d::new(hinted.clone()),
                    text_font(fonts.as_deref(), 14.0),
                    TextColor(HINT),
                    bevy::sprite::Anchor::BOTTOM_CENTER,
                    Transform::from_xyz(0.0, prop.size.y * 0.5 + 10.0, 0.01),
                ));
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
                    text_font(fonts.as_deref(), 13.0),
                    TextColor(INDICATOR),
                    Transform::from_xyz(0.0, up, 0.01),
                ));
            }
        }
    }
}

/// The mark over the door sign of the room a passenger asked to find.
#[derive(Component)]
struct SoughtMark;

/// A door sign lit for the sought room: its colour to give back.
#[derive(Component)]
struct LitSign(ambition_render::rendering::label_layout::WorldLabelStyle);

const SOUGHT: Color = Color::srgb(1.0, 0.80, 0.25);

/// Light the door sign of the room sought on its floor, and mark it; put
/// back each sign that is no longer the sought one.
fn mark_the_sought_door(
    mut commands: Commands,
    lift: Option<Res<HotelLift>>,
    rooms: LiveRoomSpecs,
    mut labels: Query<(
        Entity,
        &Text2d,
        &mut ambition_render::rendering::label_layout::WorldLabel,
        Option<&InRoomInstance>,
        Option<&LitSign>,
    )>,
    marks: Query<(Entity, &ChildOf), With<SoughtMark>>,
    fonts: Option<Res<UiFonts>>,
) {
    let wanted = lift.as_deref().and_then(|lift| lift.sought.clone()).and_then(|room| {
        let floor = crate::hotel::source::floor_address(&room.floor());
        let live = rooms.live_rooms().find(|(_, definition)| definition.id() == floor).map(|(live, _)| live)?;
        Some((live, room.sign_text(crate::hotel::source::DOOR_SIGN_CHARS)))
    });
    for (entity, text, mut label, stamp, lit) in &mut labels {
        let is_it = wanted
            .as_ref()
            .is_some_and(|(live, sign)| stamp.is_some_and(|stamp| stamp.0 == *live) && text.0 == *sign);
        match (is_it, lit) {
            (true, None) => {
                commands.entity(entity).insert(LitSign(label.style.clone()));
                label.style.text = SOUGHT;
                commands.entity(entity).with_child((
                    SoughtMark,
                    Text2d::new("\u{25BC}"),
                    text_font(fonts.as_deref(), 18.0),
                    TextColor(SOUGHT),
                    Transform::from_xyz(0.0, 22.0, 0.01),
                ));
            }
            (false, Some(lit)) => {
                label.style = lit.0.clone();
                commands.entity(entity).remove::<LitSign>();
                for (mark, parent) in &marks {
                    if parent.parent() == entity {
                        commands.entity(mark).despawn();
                    }
                }
            }
            _ => {}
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
/// Light each landing's call button while the landing has a call (or the
/// cabin is coming to it); unlit otherwise.
fn light_call_buttons(
    mut commands: Commands,
    lift: Option<Res<HotelLift>>,
    rooms: LiveRoomSpecs,
    buttons: Query<(Entity, &PropVisual, &InRoomInstance, Option<&PropClip>)>,
) {
    let Some(lift) = lift else { return };
    for (entity, prop, stamp, clip) in &buttons {
        if prop.kind != CALL_BUTTON {
            continue;
        }
        let Some((_, definition)) = rooms.live_rooms().find(|(room, _)| *room == stamp.0) else { continue };
        let floor = if let Some(floor) = landing_floor(definition.id(), authored::LIFT_LANDING) {
            floor
        } else {
            continue;
        };
        let lit = matches!(lift.call_status(&floor), CallStatus::Waiting | CallStatus::Coming);
        match (lit, clip.is_some()) {
            (true, false) => {
                commands.entity(entity).insert(PropClip(
                    ambition_sim_view::ClipRequest::only("lit").timed(ambition_sim_view::ClipTime::Looping),
                ));
            }
            (false, true) => {
                commands.entity(entity).remove::<PropClip>();
            }
            _ => {}
        }
    }
}

/// A band of light that passes over the cabin's shut doors while it moves:
/// down while it goes up, up while it goes down, fastest mid-journey and
/// slowing to the stop. A child of the cabin's doors prop.
#[derive(Component)]
struct PassingLight;

fn pass_lights_over_the_doors(
    mut commands: Commands,
    time: Res<Time>,
    lift: Option<Res<HotelLift>>,
    rooms: LiveRoomSpecs,
    doors: Query<(Entity, &PropVisual, &InRoomInstance, Option<&Children>)>,
    mut lights: Query<(&mut Transform, &mut Sprite), With<PassingLight>>,
    mut travelled: Local<f32>,
) {
    let Some(lift) = lift else { return };
    // How fast the bands pass, 0 to 1: up to speed, steady, and down to the
    // stop with the journey's phases.
    let (speed, up) = match &lift.journey {
        Some(journey) => {
            let speed = match journey.phase {
                LiftPhase::Moving => (journey.progress() * 4.0).min(1.0),
                LiftPhase::Arriving => (1.0 - journey.progress()).max(0.0),
                LiftPhase::Closing | LiftPhase::Opening => 0.0,
            };
            (speed, journey.going_up())
        }
        None => (0.0, true),
    };
    *travelled += time.delta_secs() * speed * if up { -1.0 } else { 1.0 };
    for (entity, prop, stamp, children) in &doors {
        if prop.kind != LIFT_DOORS {
            continue;
        }
        let in_the_cabin = rooms
            .live_rooms()
            .find(|(room, _)| *room == stamp.0)
            .is_some_and(|(_, definition)| definition.id() == authored::LIFT);
        if !in_the_cabin {
            continue;
        }
        let height = prop.size.y * 0.7;
        let band = |phase: f32| (phase.rem_euclid(1.0) - 0.5) * height;
        let light = children.and_then(|children| children.iter().find(|child| lights.contains(*child)));
        match light {
            Some(child) => {
                if let Ok((mut transform, mut sprite)) = lights.get_mut(child) {
                    transform.translation.y = band(*travelled * 1.6) - prop.size.y * 0.08;
                    sprite.color = Color::srgba(1.0, 0.86, 0.55, 0.32 * speed);
                }
            }
            None => {
                commands.entity(entity).with_child((
                    PassingLight,
                    Sprite::from_color(Color::srgba(1.0, 0.86, 0.55, 0.0), Vec2::new(prop.size.x * 0.66, 10.0)),
                    Transform::from_xyz(0.0, 0.0, 0.02),
                ));
            }
        }
    }
}

pub(super) fn install(app: &mut App) {
    let in_the_hotel = super::in_a_room(|room| {
        room.id == authored::LIFT || landing_floor(&room.id, authored::LIFT_LANDING).is_some()
    });
    bevy_system_sleep::sleep_until(app, &[], in_the_hotel, |app| {
        app.add_systems(
            Update,
            (show_lift_doors, hum_the_motor, mark_the_sought_door, light_call_buttons, pass_lights_over_the_doors),
        );
    });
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
        assert_eq!(indicator(&lift, &DoorsOf::Cabin, true), "5");
        let seven = FloorIndex::from_u64(7).unwrap();
        lift.calls.push(seven.clone());
        assert_eq!(indicator(&lift, &DoorsOf::Landing(seven.clone()), true), "\u{25CF} 5", "a called landing's lamp is lit");
        lift.sought = Some(crate::hotel::number::RoomNumber::from_u64(44).unwrap());
        assert_eq!(hint(&lift, &DoorsOf::Landing(seven)), "Called. The lift comes when it is free.\nRoom 44: the 2nd door from the lift \u{2192}");
    }
}
