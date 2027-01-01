//! Hold a body on one picture of its sheet: step through a clip, turn the body
//! round, play one clip into the next, and see its joints and contact points.
use super::*;
use ambition_platformer2d::characters::actor::Landmark;
use ambition_platformer2d::platformer::markers::PrimaryPlayer;
use ambition_platformer2d::render::rendering::FeatureVisual;
use ambition_platformer2d::sprite_sheet::{baked_body_rigs, baked_landmarks, character::{CharacterAnimator, StudiedCell}, SpriteContent};

/// How near the view goes to a body that is held.
const NEAR: f32 = 0.35;

struct Clip {
    slot: usize,
    name: String,
    frames: usize,
    /// The seconds of one frame.
    each: f32,
}

/// A point of the body, with its place in sheet pixels from the feet.
struct Point {
    name: String,
    pixel: Vec2,
    at: Vec2,
    /// Where it goes over the clip.
    way: Vec<Vec2>,
}

#[derive(Default)]
pub(super) struct Poses {
    on: bool,
    /// Whose sheet `clips` is of.
    who: String,
    clips: Vec<Clip>,
    first: usize,
    /// The clip that the first one goes into.
    then: Option<usize>,
    /// The frame, counted over the two clips.
    frame: usize,
    playing: bool,
    clock: f32,
    speed: f32,
    turned: bool,
    points: Vec<Point>,
    bones: Vec<(Vec2, Vec2)>,
    joints: Vec<Vec2>,
    hovered: Option<String>,
    paused_here: bool,
}

impl Poses {
    fn length(&self) -> usize {
        [Some(self.first), self.then].into_iter().flatten().filter_map(|clip| self.clips.get(clip)).map(|clip| clip.frames).sum()
    }

    /// The clip and its frame at a frame of the two.
    fn cell(&self, frame: usize) -> Option<(&Clip, usize)> {
        let first = self.clips.get(self.first)?;
        if frame < first.frames { return Some((first, frame)); }
        let then = self.then.and_then(|then| self.clips.get(then));
        Some(then.map_or((first, first.frames.saturating_sub(1)), |then| (then, (frame - first.frames).min(then.frames.saturating_sub(1)))))
    }
}

/// The game waits while a body is held, so that it does not walk out of the view.
pub(super) fn pause(mut editor: ResMut<RoomEditor>, tools: Option<Res<DeveloperTools>>, owner: Option<Res<ambition_platformer2d::rollback::RollbackSessionOwnership>>, mut time: ResMut<Time<Virtual>>) {
    let hold = editor.poses.on && tools.is_some_and(|tools| tools.room_editor_visible) && !owner.is_some_and(|mode| mode.has_remote_peers());
    if hold && !time.is_paused() {
        editor.poses.paused_here = true;
        time.pause();
    } else if !hold && std::mem::take(&mut editor.poses.paused_here) {
        time.unpause();
    }
}

pub(super) fn hold(
    mut editor: ResMut<RoomEditor>,
    mut tools: Option<ResMut<DeveloperTools>>,
    real: Res<Time<Real>>,
    content: Res<SpriteContent>,
    mut bodies: Query<(Entity, &mut CharacterAnimator, Option<&Sprite>, &GlobalTransform, Option<&FeatureVisual>, Has<PrimaryPlayer>), Without<ambition_platformer2d::sprite_sheet::boss::BossAnimator>>,
    mut held: Local<Option<Entity>>,
) {
    let editor = &mut *editor;
    let open = tools.as_ref().is_some_and(|tools| tools.room_editor_visible);
    if !open { editor.poses.on = false; }
    let resident = editor.selected.as_ref().filter(|(kind, _)| matches!(kind, Kind::Placement | Kind::Source)).map(|(_, id)| id.clone());
    let named = |visual: &FeatureVisual, id: &str| editor.authored_id(&visual.id) == id;
    // The resident that is selected, or else the player.
    let whose = open.then(|| {
        bodies.iter().find(|(.., visual, _)| visual.zip(resident.as_deref()).is_some_and(|(visual, id)| named(visual, id)))
            .or_else(|| bodies.iter().find(|(.., player)| *player)).map(|(entity, ..)| entity)
    }).flatten();
    if let Some(last) = held.filter(|last| !editor.poses.on || whose != Some(*last)) {
        if let Ok((_, mut animator, ..)) = bodies.get_mut(last) { animator.studied = None; }
        *held = None;
    }
    let Some((entity, mut animator, sprite, at, ..)) = whose.and_then(|entity| bodies.get_mut(entity).ok()) else {
        (editor.poses.who, editor.poses.on) = (String::new(), false);
        return;
    };
    let poses = &mut editor.poses;
    let target = animator.spec.target().to_owned();
    if poses.who != target {
        let clips = animator.spec.row_names().enumerate().filter(|(_, name)| !name.contains('~')).map(|(slot, name)| {
            let frames = animator.spec.frame_count_at(slot).max(1);
            Clip { slot, name: name.to_owned(), frames, each: animator.spec.duration_secs_at(slot) / frames as f32 }
        }).collect();
        *poses = Poses { on: poses.on, who: target.clone(), clips, speed: 1.0, paused_here: poses.paused_here, ..default() };
    }
    (poses.points, poses.bones, poses.joints) = default();
    if !poses.on { return; }
    let length = poses.length();
    if poses.playing && length > 0 {
        poses.clock += real.delta_secs().min(0.1) * poses.speed;
        while let Some(each) = poses.cell(poses.frame).map(|(clip, _)| clip.each.max(0.01)).filter(|each| poses.clock >= *each) {
            poses.clock -= each;
            poses.frame = (poses.frame + 1) % length;
        }
    }
    poses.frame = poses.frame.min(length.saturating_sub(1));
    let Some((clip, frame)) = poses.cell(poses.frame) else { return };
    animator.studied = Some(StudiedCell { slot: clip.slot, frame, turned: poses.turned });
    if *held != Some(entity) {
        *held = Some(entity);
        // The body, near, beside the panel.
        if let Some(tools) = tools.as_deref_mut() {
            let wide = editor.screen.map_or(0.0, |screen| screen.size.x / screen.zoom.max(0.1)) * NEAR;
            let here = at.translation().truncate();
            tools.camera_look_at = Some(ae::Vec2::new(here.x + editor.room_size.x * 0.5 - wide * 0.12, editor.room_size.y * 0.5 - here.y));
            tools.camera_look_scale = NEAR;
        }
    }

    // Sheet pixels from the feet, on the quad that the body is drawn on.
    let Some(basis) = animator.render_basis else { return };
    let table = baked_landmarks::body_landmarks(&content, &target);
    let height = table.as_ref().map_or(animator.spec.frame_height as f32, |table| table.frame_height);
    let pixel = basis.render_size.y / height.max(1.0);
    let feet = (Vec2::new(animator.spec.feet_anchor_x, animator.spec.feet_anchor_y) - basis.feet_anchor) * basis.render_size;
    let mirrored = animator.draws_mirror_row() ^ sprite.is_some_and(|sprite| sprite.flip_x);
    let sides = Vec2::new(if mirrored { -1.0 } else { 1.0 }, if sprite.is_some_and(|sprite| sprite.flip_y) { -1.0 } else { 1.0 });
    let place = |point: Vec2| at.transform_point(((feet + point * Vec2::new(pixel, -pixel)) * sides).extend(0.0)).truncate();

    let name = clip.name.clone();
    let mut points = Vec::new();
    let mut add = |name: String, over: Vec<Option<Vec2>>| {
        let Some(now) = over.get(frame).copied().flatten() else { return };
        points.push(Point { name, pixel: now, at: place(now), way: over.into_iter().flatten().map(place).collect() });
    };
    let rig = baked_body_rigs::admitted_body_rig(&content, &target);
    let mut solved = Vec::new();
    if let Some(rig) = rig.as_deref().map(|rig| &rig.prepared).filter(|rig| rig.clip(&name).is_some()) {
        for attachment in rig.attachments() {
            let over = (0..clip.frames).map(|frame| rig.solve(&name, frame, &mut solved).then(|| solved[usize::from(attachment.joint)].transform_point2(attachment.offset))).collect();
            add(attachment.name.clone(), over);
        }
    }
    for mark in Landmark::ALL {
        let over: Vec<_> = (0..clip.frames).map(|frame| table.as_ref().and_then(|table| table.point(mark, &name, frame))).collect();
        add(format!("{} (art)", mark.attachment()), over);
    }
    let (mut bones, mut joints) = (Vec::new(), Vec::new());
    if let Some(rig) = rig.as_deref().map(|rig| &rig.prepared).filter(|rig| rig.solve(&name, frame, &mut solved)) {
        joints = solved.iter().map(|joint| place(joint.translation)).collect();
        bones = rig.parents().iter().enumerate().filter_map(|(n, parent)| Some((joints[usize::from((*parent)?)], joints[n]))).collect();
    }
    (poses.points, poses.bones, poses.joints) = (points, bones, joints);
}

pub(super) fn panel(ui: &mut egui::Ui, editor: &mut RoomEditor) {
    let poses = &mut editor.poses;
    if poses.clips.is_empty() { return; }
    poses.hovered = None;
    egui::CollapsingHeader::new("Poses").id_salt("room_editor_poses").show(ui, |ui| {
        ui.checkbox(&mut poses.on, format!("Hold {} on a picture", poses.who)).on_hover_text("The resident that is selected, or else the player. The game waits.");
        if !poses.on { return; }
        let pick = |ui: &mut egui::Ui, id: &str, clips: &[Clip], text: String, chosen: &mut Option<usize>, none: bool| {
            egui::ComboBox::from_id_salt(id).selected_text(text).height(360.0).show_ui(ui, |ui| {
                if none { ui.selectable_value(chosen, None, "nothing"); }
                for (n, clip) in clips.iter().enumerate() { ui.selectable_value(chosen, Some(n), format!("{} ({})", clip.name, clip.frames)); }
            });
        };
        let called = |clip: Option<usize>| clip.map_or_else(|| "nothing".to_owned(), |clip| poses.clips[clip].name.clone());
        let (mut first, mut then) = (Some(poses.first), poses.then);
        ui.horizontal(|ui| {
            ui.label("Clip");
            pick(ui, "room_editor_clip", &poses.clips, called(first), &mut first, false);
            ui.label("into");
            pick(ui, "room_editor_then", &poses.clips, called(then), &mut then, true);
        });
        if (first, then) != (Some(poses.first), poses.then) {
            if first != Some(poses.first) { poses.frame = 0; }
            (poses.first, poses.then) = (first.unwrap_or_default(), then);
        }
        let last = poses.length().saturating_sub(1);
        ui.horizontal(|ui| {
            if ui.button("◀").clicked() { (poses.playing, poses.frame) = (false, if poses.frame == 0 { last } else { poses.frame - 1 }); }
            if ui.add(egui::Slider::new(&mut poses.frame, 0..=last)).changed() { poses.playing = false; }
            if ui.button("▶").clicked() { (poses.playing, poses.frame) = (false, if poses.frame >= last { 0 } else { poses.frame + 1 }); }
        });
        if let Some((clip, frame)) = poses.cell(poses.frame) {
            ui.weak(format!("{} · frame {} of {} · {:.0} ms", clip.name, frame + 1, clip.frames, clip.each * 1000.0));
        }
        ui.horizontal(|ui| {
            ui.checkbox(&mut poses.playing, "Play");
            ui.add(egui::DragValue::new(&mut poses.speed).range(0.05..=2.0).speed(0.01).prefix("× "));
            ui.checkbox(&mut poses.turned, "Turn round");
        });
        if poses.joints.is_empty() { ui.weak("This sheet has no joints for this clip."); }
        if poses.points.is_empty() { ui.weak("This sheet names no contact point in this clip."); return; }
        ui.weak("Sheet pixels from the feet. Point at a name to see its way over the clip.");
        for point in &poses.points {
            if ui.selectable_label(false, format!("{}  {:.0}, {:.0}", point.name, point.pixel.x, point.pixel.y)).hovered() { poses.hovered = Some(point.name.clone()); }
        }
    });
}

pub(super) fn draw(editor: &RoomEditor, g: &mut bevy::gizmos::GizmoAsset) {
    let poses = &editor.poses;
    for (a, b) in &poses.bones { g.line_2d(*a, *b, Color::srgb(1.0, 0.55, 0.1)); }
    for joint in &poses.joints { g.circle_2d(Isometry2d::from_translation(*joint), 1.5, Color::srgb(1.0, 0.55, 0.1)); }
    for point in &poses.points {
        let chosen = poses.hovered.as_ref() == Some(&point.name);
        let colour = if chosen { Color::srgb(1.0, 0.85, 0.2) } else if point.name.ends_with("(art)") { Color::srgb(0.3, 1.0, 0.6) } else { Color::srgb(1.0, 0.45, 0.75) };
        for turn in [Vec2::new(3.0, 3.0), Vec2::new(3.0, -3.0)] { g.line_2d(point.at - turn, point.at + turn, colour); }
        if chosen { for pair in point.way.windows(2) { g.line_2d(pair[0], pair[1], colour); } }
    }
}
