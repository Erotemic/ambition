//! Compare the saved values of a body with a draft of them, on one input: run,
//! jump and land. The two runs use the movement code of the game and the ground
//! of the room, and no body of the game moves.
use super::*;
use ambition_platformer2d::actor::ActorConfig;
use ambition_platformer2d::characters::actor::CharacterForm;
use ambition_platformer2d::platformer::markers::PrimaryPlayer;
use ae::movement::{InputState, MotionModel, MotionStepContext, MovementAction};

const DT: f32 = 1.0 / 60.0;
/// Seconds of the run-up, of the jump key, and of the whole run.
const RUN_UP: f32 = 0.6;
const HOLD: f32 = 0.4;
const WHOLE: f32 = 2.6;
/// How near the view goes to the run.
const NEAR: f32 = 0.6;

#[derive(Default, Clone, PartialEq)]
struct Trial {
    /// Room pixels.
    way: Vec<Vec2>,
    speed: f32,
    height: f32,
    length: f32,
    air: f32,
}

#[derive(Default)]
pub(super) struct Tuning {
    pub(super) filter: String,
    left: bool,
    saved: Option<Trial>,
    draft: Option<Trial>,
    /// Why there is no run to compare.
    why: &'static str,
    /// Whose values these are, and where the run starts: where the body was then.
    from: Option<((String, String), ae::Vec2)>,
}

/// The draft's values over the tuning that the body has now.
fn drafted(now: &ae::MovementTuning, doc: &content::Document) -> Option<ae::MovementTuning> {
    let mut all = serde_json::to_value(now).ok()?;
    for (label, text) in doc.changed() {
        let name = label.rsplit('.').next().unwrap_or(label);
        let name = if name == "run_speed" { "max_run_speed" } else { name };
        // Another part of the file can have a name that the movement has too.
        let moves = matches!(label.split('.').next(), Some("tuning" | "locomotion" | "movement" | "movement_tuning"));
        if let Some(value) = all.get_mut(name).filter(|_| moves) { *value = serde_json::from_str(text).ok()?; }
    }
    serde_json::from_value(all).ok()
}

fn run(world: &ae::World, from: ae::Vec2, size: ae::Vec2, abilities: ae::AbilitySet, tuning: &ae::MovementTuning, toward: f32) -> Trial {
    let mut body = ae::BodyClusterScratch::new_with_abilities(from, abilities);
    (body.kinematics.canonical_size, body.base_size.base_size) = (size, size);
    body.model = MotionModel::axis_swept(tuning.axis_swept_params());
    let mut trial = Trial::default();
    let mut left_at: Option<(ae::Vec2, usize)> = None;
    for tick in 0..(WHOLE / DT) as usize {
        let at = tick as f32 * DT;
        let landed = trial.air > 0.0;
        let mut input = InputState::with_axes(if landed { 0.0 } else { toward }, 0.0);
        let press = (RUN_UP / DT) as usize;
        input.movement.set_pressed(MovementAction::Jump, tick == press);
        input.movement.set_held(MovementAction::Jump, tick >= press && at < RUN_UP + HOLD);
        let before = body.kinematics.pos;
        let (model, mut clusters) = body.parts();
        ae::step_motion(model, &mut clusters, MotionStepContext {
            kernels: None, world, admission: None, input,
            frame: ae::MotionFrame::from_direction(ae::Vec2::Y, tuning.gravity),
            facing_intent: toward, dt: DT, contact: ae::movement::BodyContactField::NONE,
            pose_owned_externally: false, recovery_commitment_outstanding: false,
        });
        let pos = body.kinematics.pos;
        trial.way.push(Vec2::new(pos.x, pos.y));
        trial.speed = trial.speed.max(body.kinematics.vel.x.abs());
        if tick >= press && !landed {
            let (start, since) = *left_at.get_or_insert((before, tick));
            trial.height = trial.height.max(start.y - pos.y);
            if body.ground.on_ground && tick > since + 2 {
                (trial.air, trial.length) = ((tick - since) as f32 * DT, (pos.x - start.x).abs());
            }
        }
    }
    trial
}

pub(super) fn compare(
    mut editor: ResMut<RoomEditor>,
    primary: PrimaryLiveRoomSpec,
    active: Res<ae::ActiveMovementTuning>,
    mut tools: ResMut<DeveloperTools>,
    bodies: Query<(Option<&CharacterForm>, &ae::BodyKinematics, &ae::BodyBaseSize, &ae::BodyAbilities, &MotionModel, Option<&ae::AuthoredMovementTuning>, Option<&ActorConfig>, Has<PrimaryPlayer>)>,
) {
    let editor = &mut *editor;
    let tuning = &mut editor.tuning;
    (tuning.saved, tuning.draft, tuning.why) = (None, None, "");
    let (Some(doc), Some(spec)) = (editor.content.as_ref().filter(|doc| doc.is_tuning()), primary.spec()) else {
        tuning.from = None;
        return;
    };
    let body = match doc.character() {
        Some(who) => bodies.iter().find(|(form, ..)| form.is_some_and(|form| form.id() == who)),
        None => bodies.iter().find(|(.., player)| *player),
    };
    let Some((_, at, size, abilities, model, authored, config, player)) = body else {
        tuning.why = "Put this character in the room to compare how it moves.";
        return;
    };
    if model.axis().is_none() {
        tuning.why = "This body does not walk and jump, so its moves are not compared.";
        return;
    }
    let now = match (authored, config) {
        (Some(authored), _) => authored.0,
        (None, Some(config)) if !player => config.tuning.movement.body_tuning(config.tuning.max_run_speed),
        _ => active.0,
    };
    let Some(draft) = drafted(&now, doc) else { return };
    let toward = if tuning.left { -1.0 } else { 1.0 };
    let from = tuning.from.as_ref().filter(|(whose, _)| *whose == doc.source()).map(|(_, from)| *from);
    let start = from.unwrap_or(at.pos);
    if from.is_none() {
        tuning.from = Some((doc.source(), start));
        // The run is in the middle of what the panel leaves free.
        let wide = editor.screen.map_or(0.0, |screen| screen.size.x / screen.zoom.max(0.1)) * NEAR;
        tools.camera_look_at = Some(ae::Vec2::new(start.x + toward * 120.0 - wide * 0.12, start.y));
        tools.camera_look_scale = NEAR;
    }
    let go = |values: &ae::MovementTuning| run(&spec.world, start, size.base_size, abilities.abilities, values, toward);
    tuning.saved = Some(go(&now));
    tuning.draft = (draft != now).then(|| go(&draft));
}

pub(super) fn summary(ui: &mut egui::Ui, tuning: &mut Tuning) {
    if !tuning.why.is_empty() { ui.weak(tuning.why); }
    let Some(saved) = &tuning.saved else { return };
    ui.horizontal(|ui| {
        ui.weak("A run and a jump from here.");
        ui.checkbox(&mut tuning.left, "To the left");
    });
    egui::Grid::new("room_editor_tuning").num_columns(3).show(ui, |ui| {
        ui.label("");
        ui.colored_label(egui::Color32::from_rgb(120, 190, 255), "now");
        if tuning.draft.is_some() { ui.colored_label(egui::Color32::from_rgb(255, 210, 70), "draft"); }
        ui.end_row();
        let rows: [(&str, fn(&Trial) -> String); 4] = [
            ("Top speed", |t| format!("{:.0} px/s", t.speed)),
            ("Jump height", |t| format!("{:.0} px", t.height)),
            ("Jump length", |t| if t.air > 0.0 { format!("{:.0} px", t.length) } else { "no landing".into() }),
            ("In the air", |t| if t.air > 0.0 { format!("{:.2} s", t.air) } else { "no landing".into() }),
        ];
        for (name, of) in rows {
            ui.label(name);
            ui.label(of(saved));
            if let Some(draft) = &tuning.draft { ui.label(of(draft)); }
            ui.end_row();
        }
    });
}

pub(super) fn draw(editor: &RoomEditor, g: &mut bevy::gizmos::GizmoAsset) {
    let place = |at: Vec2| (at - editor.room_size * 0.5) * Vec2::new(1.0, -1.0);
    for (trial, colour) in [(&editor.tuning.saved, Color::srgb(0.47, 0.75, 1.0)), (&editor.tuning.draft, Color::srgb(1.0, 0.82, 0.27))] {
        let Some(trial) = trial else { continue };
        for pair in trial.way.windows(2) { g.line_2d(place(pair[0]), place(pair[1]), colour); }
    }
}
