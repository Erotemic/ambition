//! What a resident does in the game, beside what their schedule says: the step
//! they are at, where they go, and the way that they walked.
use super::*;
use ambition_platformer2d::characters::actor::CharacterForm;
use ambition_platformer2d::lives::life::{Doing, Life};
use ambition_platformer2d::platformer::lifecycle::LiveRooms;

/// The points of a trail, and the steps of the log, that are kept.
const TRAIL: usize = 600;
const LOG: usize = 40;

#[derive(Resource, Default)]
pub(super) struct Followed {
    /// The character whose way is kept, also while the editor is closed.
    who: Option<String>,
    /// The character that the panel asks about.
    asked: Option<String>,
    now: Vec<String>,
    goal: Option<Vec2>,
    /// Room pixels, each with the room it is in.
    trail: std::collections::VecDeque<(String, Vec2)>,
    /// The steps of the day, as they began or stopped.
    log: std::collections::VecDeque<String>,
}

impl Followed {
    fn panel_of(&mut self, ui: &mut egui::Ui, who: String, actions: &mut MessageWriter<DeveloperAction>) {
        self.asked = Some(who.clone());
        egui::CollapsingHeader::new("What they do now").id_salt("room_editor_now").default_open(true).show(ui, |ui| {
            for line in &self.now { ui.label(line); }
            let mut on = self.who.as_ref() == Some(&who);
            if ui.checkbox(&mut on, "Keep the way they walk").on_hover_text("Close the editor, play through a change of the hour, and look here again.").changed() {
                *self = Self { who: on.then(|| who.clone()), asked: Some(who), ..default() };
            }
            if ui.button("Advance one hour").on_hover_text("The time of the saved game changes.").clicked() { actions.write(DeveloperAction::AdvanceHour); }
            if self.log.is_empty() { return; }
            ui.weak("The orange line is the way that they walked.");
            egui::ScrollArea::vertical().id_salt("room_editor_steps").max_height(120.0).stick_to_bottom(true).show(ui, |ui| {
                for line in &self.log { ui.label(line); }
            });
        });
    }
}

/// The character of the resident that is selected.
fn character(editor: &RoomEditor) -> Option<String> {
    let view = editor.fields.as_ref().filter(|view| view.kind == "NpcSpawn" && !editor.draft.is_new(&view.key))?;
    Some(view.text("character_id").to_owned()).filter(|id| !id.is_empty() && id != "null")
}

pub(super) fn panel(ui: &mut egui::Ui, editor: &RoomEditor, followed: &mut Followed, actions: &mut MessageWriter<DeveloperAction>) {
    match character(editor) {
        Some(who) => followed.panel_of(ui, who, actions),
        None => followed.asked = None,
    }
}

pub(super) fn active(followed: Res<Followed>) -> bool {
    followed.who.is_some() || followed.asked.is_some()
}

pub(super) fn observe(
    mut followed: ResMut<Followed>,
    bodies: Query<(Entity, &Life, &CharacterForm, &ae::BodyKinematics)>,
    rooms: LiveRooms,
    primary: PrimaryLiveRoomSpec,
    day: crate::menu::day_time::DayTime,
) {
    let Some(who) = followed.who.clone().or_else(|| followed.asked.clone()) else { return };
    let seen = |id: &str| bodies.iter().find(|(_, _, form, _)| form.id() == id);
    if let Some(asked) = followed.asked.clone() {
        let now = match seen(&asked) {
            None => vec!["Not in this room now, or a resident with no schedule.".to_owned()],
            Some((entity, life, _, body)) => lines(life, body, rooms.of(entity) == primary.room(), &day),
        };
        if now != followed.now { followed.now = now; }
    }
    let Some((entity, life, _, body)) = seen(&who) else { return };
    followed.goal = match life.doing { Doing::GoingTo(at) => Some(Vec2::new(at.x, at.y)), _ => None };
    if followed.who.is_none() { return; }
    let at = Vec2::new(body.pos.x, body.pos.y);
    let room = primary.spec().filter(|_| rooms.of(entity) == primary.room()).map(|spec| spec.id.clone());
    if let Some(room) = room {
        if followed.trail.back().is_none_or(|(was, last)| *was != room || last.distance(at) > 4.0) {
            followed.trail.push_back((room, at));
            if followed.trail.len() > TRAIL { followed.trail.pop_front(); }
        }
    }
    let step = match (&life.stopped, life.task()) {
        (Some(why), _) => format!("stopped: {why:?}"),
        (None, Some(step)) => step_name(&step.action.verb, &step.action.target),
        (None, None) => "free until the next hour".to_owned(),
    };
    if followed.log.back().is_none_or(|last| last.split_once(" · ").is_none_or(|(_, last)| last != step)) {
        let time = day.now().map_or_else(String::new, |(time, _)| format!("{:02}:{:02}", time.hour, time.minute));
        followed.log.push_back(format!("{time} · {step}"));
        if followed.log.len() > LOG { followed.log.pop_front(); }
    }
}

fn step_name(verb: &str, target: &Option<String>) -> String {
    target.as_ref().map_or_else(|| verb.to_owned(), |target| format!("{verb} {target}"))
}

fn lines(life: &Life, body: &ae::BodyKinematics, here: bool, day: &crate::menu::day_time::DayTime) -> Vec<String> {
    let schedule = life.domain.split(" [").next().unwrap_or_default();
    let time = day.now().map_or_else(String::new, |(time, _)| format!(" · it is {:02}:{:02}", time.hour, time.minute));
    let mut out = vec![format!("Schedule {schedule}{time}")];
    if !here { out.push("In another room that runs now.".into()); }
    out.push(match life.doing {
        Doing::GoingTo(at) => format!("Goes to {:.0}, {:.0}: {:.0} px away", at.x, at.y, (at - body.pos).length()),
        Doing::Holding { until } => {
            day.hour_at(until).map_or_else(|| "At the task".to_owned(), |(hour, minute)| format!("At the task until {hour:02}:{minute:02}"))
        }
        Doing::Sitting => "Uses furniture".into(),
        Doing::Starting => "Starts the next step".into(),
        Doing::Idle => "Has nothing to do until the next plan".into(),
    });
    if !life.steps.is_empty() { out.push(format!("Steps: {}", life.steps.iter().map(|step| step_name(&step.action.verb, &step.action.target)).collect::<Vec<_>>().join(", "))); }
    if let Some(why) = &life.stopped { out.push(format!("The plan stopped: {why:?}")); }
    if let Some(why) = &life.because { out.push(format!("Planned again after: {why:?}")); }
    out
}

pub(super) fn draw(editor: &RoomEditor, followed: &Followed, g: &mut bevy::gizmos::GizmoAsset) {
    let place = |at: Vec2| (at - editor.room_size * 0.5) * Vec2::new(1.0, -1.0);
    let here = |room: &String| *room == editor.address || *room == editor.room;
    let ink = Color::srgb(1.0, 0.6, 0.15);
    let mut last: Option<Vec2> = None;
    for (room, at) in &followed.trail {
        if !here(room) { last = None; continue; }
        // A jump is a door or a new day, and no walk.
        if let Some(from) = last.filter(|from| from.distance(*at) < 200.0) { g.line_2d(place(from), place(*at), ink); }
        last = Some(*at);
    }
    if let Some(goal) = followed.goal.filter(|_| followed.asked.is_some() || followed.who.is_some()) {
        let at = place(goal);
        for turn in [Vec2::new(8.0, 8.0), Vec2::new(8.0, -8.0)] { g.line_2d(at - turn, at + turn, ink); }
    }
}
