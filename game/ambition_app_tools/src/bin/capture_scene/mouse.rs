//! A mouse and a keyboard for the developer panels (`--press click:Save`).
//!
//! A capture has no window. The panels and the room editor read the cursor
//! from one, so the first step makes a window that nothing draws to. Each step
//! sends the messages that winit sends. A step names a window pixel (`640x360`),
//! a place in the room (`@1200x900`), or a text that a panel shows (`Save`).

use std::collections::VecDeque;

use ambition_platformer2d::render::rendering::card_view::orbit::CardViewOrbit;
use ambition_platformer2d::render::rendering::view_lens::ViewLenses;
use bevy::app::AppExit;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input::mouse::{MouseButtonInput, MouseScrollUnit, MouseWheel};
use bevy::input::touch::TouchPhase;
use bevy::input::{ButtonState, InputSystems};
use bevy::prelude::*;
use bevy::window::{CursorMoved, PrimaryWindow, WindowResolution};
use bevy_inspector_egui::bevy_egui::input::{
    EguiContextPointerPosition, FocusedNonWindowEguiContext, HoveredNonWindowEguiContext,
};
use bevy_inspector_egui::bevy_egui::{egui, EguiFullOutput, EguiPostUpdateSet, EguiPreUpdateSet, PrimaryEguiContext};

/// Frames that a drag takes from its first point to its last.
const DRAG_FRAMES: usize = 8;
/// Frames that a step waits for a panel to show its text.
const LABEL_FRAMES: u32 = 400;

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Place {
    Window(Vec2),
    Room(Vec2),
    Label(String),
}

/// What one frame does.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Act {
    Move(Place),
    /// The part of the way from one place to the other.
    Between(Place, Place, f32),
    Button(MouseButton, bool),
    Wheel(f32),
    Key(KeyCode, Key, Option<String>, bool),
    /// Turn the view by these degrees, as a middle drag does.
    Orbit(Vec2),
    /// Wait until a panel shows this text.
    Until(String),
}

fn place(text: &str) -> Place {
    let pair = |text: &str| {
        let (x, y) = text.split_once('x')?;
        Some(Vec2::new(x.trim().parse().ok()?, y.trim().parse().ok()?))
    };
    if let Some(at) = text.strip_prefix('@').and_then(pair) {
        return Place::Room(at);
    }
    pair(text).map_or_else(|| Place::Label(text.to_owned()), Place::Window)
}

fn chord(text: &str) -> Result<Vec<Act>, String> {
    let mut downs = Vec::new();
    for name in text.split('+') {
        let (code, key) = match name.to_ascii_lowercase().as_str() {
            "ctrl" => (KeyCode::ControlLeft, Key::Control),
            "shift" => (KeyCode::ShiftLeft, Key::Shift),
            "alt" => (KeyCode::AltLeft, Key::Alt),
            "f11" => (KeyCode::F11, Key::F11),
            "delete" => (KeyCode::Delete, Key::Delete),
            "backspace" => (KeyCode::Backspace, Key::Backspace),
            "home" => (KeyCode::Home, Key::Home),
            "pageup" => (KeyCode::PageUp, Key::PageUp),
            "pagedown" => (KeyCode::PageDown, Key::PageDown),
            "b" => (KeyCode::KeyB, Key::Character("b".into())),
            "y" => (KeyCode::KeyY, Key::Character("y".into())),
            "n" => (KeyCode::KeyN, Key::Character("n".into())),
            "v" => (KeyCode::KeyV, Key::Character("v".into())),
            "1" => (KeyCode::Digit1, Key::Character("1".into())),
            other => {
                let code = super::parse_key(other)?;
                let key = match code {
                    KeyCode::ArrowUp => Key::ArrowUp,
                    KeyCode::ArrowDown => Key::ArrowDown,
                    KeyCode::ArrowLeft => Key::ArrowLeft,
                    KeyCode::ArrowRight => Key::ArrowRight,
                    KeyCode::Enter => Key::Enter,
                    KeyCode::Escape => Key::Escape,
                    KeyCode::Tab => Key::Tab,
                    KeyCode::Space => Key::Space,
                    _ => Key::Character(other.into()),
                };
                (code, key)
            }
        };
        downs.push((code, key));
    }
    let ups = downs.iter().rev().cloned().map(|(code, key)| Act::Key(code, key, None, false)).collect::<Vec<_>>();
    Ok(downs.into_iter().map(|(code, key)| Act::Key(code, key, None, true)).chain(ups).collect())
}

/// The frames of one `--press` step, or `None` for a step of another kind.
pub(super) fn parse(step: &str) -> Option<Result<Vec<Act>, String>> {
    let (name, rest) = step.split_once(':')?;
    let click = |button| vec![Act::Move(place(rest)), Act::Button(button, true), Act::Button(button, false)];
    let drag = |button| {
        let (from, to) = rest.split_once('>').ok_or(format!("--press {name}: needs FROM>TO, got '{rest}'"))?;
        let (from, to) = (place(from), place(to));
        let mut acts = vec![Act::Move(from.clone()), Act::Button(button, true)];
        acts.extend((1..=DRAG_FRAMES).map(|n| Act::Between(from.clone(), to.clone(), n as f32 / DRAG_FRAMES as f32)));
        acts.push(Act::Button(button, false));
        Ok(acts)
    };
    Some(match name.to_ascii_lowercase().as_str() {
        "point" => Ok(vec![Act::Move(place(rest))]),
        "click" => Ok(click(MouseButton::Left)),
        "pull" => drag(MouseButton::Left),
        "pan" => drag(MouseButton::Right),
        "wheel" => rest.parse().map(|lines| vec![Act::Wheel(lines)]).map_err(|_| format!("--press wheel: needs a number, got '{rest}'")),
        "orbit" => match place(rest) {
            Place::Window(by) => Ok(vec![Act::Orbit(by)]),
            _ => Err(format!("--press orbit: needs YAWxPITCH in degrees, got '{rest}'")),
        },
        "key" => chord(rest),
        "down" | "up" => chord(rest).map(|acts| acts.into_iter().filter(|act| matches!(act, Act::Key(.., down) if *down == name.eq_ignore_ascii_case("down"))).collect()),
        "until" => Ok(vec![Act::Until(rest.to_owned())]),
        "type" => Ok(rest
            .chars()
            .flat_map(|c| {
                let key = Key::Character(c.to_string().into());
                [
                    Act::Key(KeyCode::Unidentified(bevy::input::keyboard::NativeKeyCode::Unidentified), key.clone(), Some(c.to_string()), true),
                    Act::Key(KeyCode::Unidentified(bevy::input::keyboard::NativeKeyCode::Unidentified), key, None, false),
                ]
            })
            .collect()),
        _ => return None,
    })
}

#[derive(Resource, Default)]
pub(super) struct Mouse {
    acts: VecDeque<Act>,
    at: Vec2,
    waited: u32,
    /// Each text that the panels show, and its place, the top layer last.
    labels: Vec<(String, egui::Rect)>,
}

impl Mouse {
    pub(super) fn send(&mut self, acts: &[Act]) {
        self.acts.extend(acts.iter().cloned());
    }

    pub(super) fn busy(&self) -> bool {
        !self.acts.is_empty()
    }

    /// The panels as text, top to bottom, for a reader with no eyes.
    pub(super) fn text(&self) -> String {
        let mut rows = self.labels.clone();
        rows.sort_by(|a, b| (a.1.top().round(), a.1.left()).partial_cmp(&(b.1.top().round(), b.1.left())).unwrap_or(std::cmp::Ordering::Equal));
        rows.iter().map(|(text, at)| format!("{:>5.0},{:<5.0} {text}\n", at.left(), at.top())).collect()
    }

    fn label(&self, wanted: &str) -> Option<Vec2> {
        let exact = self.labels.iter().rev().find(|(text, _)| text == wanted);
        let (_, at) = exact.or_else(|| self.labels.iter().rev().find(|(text, _)| text.starts_with(wanted)))?;
        Some(Vec2::new(at.left() + (at.width() * 0.5).min(40.0), at.center().y))
    }
}

pub(super) fn install(app: &mut App) {
    app.init_resource::<Mouse>()
        .add_systems(PreUpdate, drive.before(InputSystems).before(EguiPreUpdateSet::ProcessInput))
        .add_systems(PostUpdate, read_labels.after(EguiPostUpdateSet::EndPass).before(EguiPostUpdateSet::ProcessOutput));
}

fn read_labels(mut mouse: ResMut<Mouse>, outputs: Query<&EguiFullOutput, With<PrimaryEguiContext>>) {
    let Some(output) = outputs.iter().next().and_then(|output| output.0.as_ref()) else { return };
    fn collect(shape: &egui::Shape, clip: egui::Rect, into: &mut Vec<(String, egui::Rect)>) {
        match shape {
            egui::Shape::Text(text) => {
                let at = text.visual_bounding_rect();
                if clip.contains(at.center()) {
                    into.push((text.galley.text().to_owned(), at));
                }
            }
            egui::Shape::Vec(all) => all.iter().for_each(|shape| collect(shape, clip, into)),
            _ => {}
        }
    }
    mouse.labels.clear();
    for shape in &output.shapes {
        collect(&shape.shape, shape.clip_rect, &mut mouse.labels);
    }
}

#[derive(bevy::ecs::system::SystemParam)]
struct Sends<'w> {
    moves: MessageWriter<'w, CursorMoved>,
    buttons: MessageWriter<'w, MouseButtonInput>,
    wheels: MessageWriter<'w, MouseWheel>,
    keys: MessageWriter<'w, KeyboardInput>,
    exit: MessageWriter<'w, AppExit>,
}

fn drive(
    mut commands: Commands,
    config: Res<super::SceneCaptureConfig>,
    mut mouse: ResMut<Mouse>,
    mut windows: Query<(Entity, &mut Window), With<PrimaryWindow>>,
    mut contexts: Query<(Entity, &mut EguiContextPointerPosition), With<PrimaryEguiContext>>,
    lenses: ViewLenses,
    room: Option<ambition_platformer2d::world::rooms::SoleLiveRoomSpec>,
    mut send: Sends,
) {
    let mouse = &mut *mouse;
    let Some(act) = mouse.acts.front().cloned() else { return };
    let Ok((window, mut surface)) = windows.single_mut() else {
        commands.spawn((
            Window { resolution: WindowResolution::new(config.size.x, config.size.y), ..default() },
            PrimaryWindow,
        ));
        return;
    };
    let size = config.size.as_vec2();
    let resolve = |place: &Place| match place {
        Place::Window(at) => Some(*at),
        Place::Label(text) => mouse.label(text),
        Place::Room(at) => {
            let spec = &room.as_ref()?.spec().world;
            Some(lenses.lens()?.part(super::world_to_render(spec.size, *at).extend(0.0))? * size)
        }
    };
    let target = match &act {
        Act::Move(to) => Some(resolve(to)),
        Act::Between(from, to, part) => Some(resolve(from).zip(resolve(to)).map(|(from, to)| from.lerp(to, *part))),
        Act::Until(text) => mouse.label(text).is_none().then_some(None),
        _ => None,
    };
    let entity = contexts.iter().next().map(|(entity, _)| entity);
    match target {
        // The place is not on the screen yet.
        Some(None) => {
            mouse.waited += 1;
            if mouse.waited > LABEL_FRAMES {
                eprintln!("capture_scene: no place for {act:?} after {LABEL_FRAMES} frames. The panels show:\n{}", mouse.text());
                send.exit.write(AppExit::from_code(2));
                mouse.acts.clear();
            }
            return;
        }
        Some(Some(at)) => {
            let delta = at - mouse.at;
            mouse.at = at;
            surface.set_cursor_position(Some(at));
            if let Some((entity, mut pointer)) = contexts.iter_mut().next() {
                pointer.position = egui::pos2(at.x, at.y);
                commands.insert_resource(HoveredNonWindowEguiContext(entity));
                commands.insert_resource(FocusedNonWindowEguiContext(entity));
            }
            send.moves.write(CursorMoved { window, position: at, delta: Some(delta) });
        }
        None => match &act {
            Act::Button(button, down) => {
                send.buttons.write(MouseButtonInput { button: *button, state: state(*down), window });
            }
            Act::Orbit(by) => {
                if let Some(sight) = lenses.sight() {
                    commands.entity(sight.view).insert(CardViewOrbit {
                        yaw_radians: by.x.to_radians(), pitch_radians: by.y.to_radians(), ..default()
                    });
                }
            }
            Act::Wheel(lines) => {
                send.wheels.write(MouseWheel { unit: MouseScrollUnit::Line, x: 0.0, y: *lines, window, phase: TouchPhase::Moved });
            }
            Act::Key(key_code, logical_key, text, down) => {
                if let Some(entity) = entity {
                    commands.insert_resource(FocusedNonWindowEguiContext(entity));
                }
                send.keys.write(KeyboardInput {
                    key_code: *key_code,
                    logical_key: logical_key.clone(),
                    state: state(*down),
                    text: text.as_deref().map(Into::into),
                    repeat: false,
                    window,
                });
            }
            _ => {}
        },
    }
    mouse.waited = 0;
    mouse.acts.pop_front();
}

fn state(down: bool) -> ButtonState {
    if down { ButtonState::Pressed } else { ButtonState::Released }
}
