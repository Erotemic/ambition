//! Set AMBITION_SCENE_TRACE to a local TSV file for one playthrough.
use ambition_platformer2d::{
    actors::body::{direction::Posed, journey::Journey, visit::Visit},
    characters::actor::CharacterForm,
    cutscene::ActiveCutscene,
    dialog::DialogState,
    engine_core::BodyKinematics,
    interaction_runtime::InteractSelection,
    persistence::save::AmbitionGameSave,
    platformer::{markers::PrimaryPlayer, sim_id::SimId},
    time::SimTick,
    world::rooms::live_room_spec_of,
};
use bevy::prelude::*;
use std::{fs::File, io::Write};

#[derive(Resource)]
struct Trace {
    file: File,
    line: u64,
    printed: u64,
    text: String,
    event: String,
    last: String,
    room: String,
    orders: Vec<String>,
    pending: Option<String>,
    heard: bool,
    scene: String,
    facts: String,
}

impl Drop for Trace {
    fn drop(&mut self) {
        if let Some(row) = self.pending.take() {
            let _ = writeln!(self.file, "{row}");
        }
        if std::thread::panicking() {
            eprintln!("Last scene event and orders: {}", self.last);
        }
    }
}

pub fn install(app: &mut App) {
    let Some(path) = std::env::var_os("AMBITION_SCENE_TRACE") else {
        return;
    };
    let mut file = File::create(path).unwrap();
    writeln!(
        file,
        "tick\troom\tkind\tscene\ttarget\tspeaker\tname\tclip\ttext\tfacts\tcast\tvideo_seconds"
    )
    .unwrap();
    app.insert_resource(Trace {
        file,
        line: 0,
        printed: 0,
        text: String::new(),
        event: String::new(),
        last: String::new(),
        room: String::new(),
        orders: Vec::new(),
        pending: None,
        heard: false,
        scene: String::new(),
        facts: String::new(),
    });
    #[cfg(feature = "ui")]
    app.add_observer(
        |line: On<bevy_yarnspinner::events::PresentLine>, mut trace: ResMut<Trace>| {
            trace.line += 1;
            trace.text = line.line.text_without_character_name().to_string();
        },
    );
    app.add_systems(Last, |world: &mut World| sample(world, None));
}

pub fn chosen(app: &mut App, label: &str) {
    if app.world().contains_resource::<Trace>() {
        sample(app.world_mut(), Some(label));
    }
}

fn sample(world: &mut World, choice: Option<&str>) {
    let Ok(player) = world
        .query_filtered::<Entity, With<PrimaryPlayer>>()
        .single(world)
    else {
        return;
    };
    let Some(room) = live_room_spec_of(world, player).map(|r| r.id.clone()) else {
        return;
    };
    let Some(save) = world.get_resource::<AmbitionGameSave>() else {
        return;
    };
    let mut facts = [
        "intro_training_active",
        "intro_greeting_started",
        "alice_met_scout",
        "alice_errand_declined",
        "alice_errand_accepted",
        "intro_recharge_ready",
        "bob_map_delivered",
        "survey_joined",
        "hobford_ga_survey_pass",
        "intro_creator_dead",
        "knows.npc_alice.dennis",
        "knows.npc_bob.dennis",
        "bob_freed",
        "intro_reunited",
        "intro_departure_deferred",
        "intro_departure_begun",
        "alice_at_the_gate",
        "bob_at_the_gate",
        "bob_avoided_capture",
        "intro_bear_drop",
        "hobford_dial_smashed",
        "intro_bear_fight_begun",
        "intro_bear_runs_seen",
        "intro_boarding_started",
        "intro_departed",
        "intro_bob_at_the_inn",
        "intro_alice_at_station",
        "intro_bob_at_station",
        "intro_arrived_siding",
    ]
    .into_iter()
    .filter(|k| save.data().flag(k))
    .collect::<Vec<_>>()
    .join(",");
    if let Some(items) = world.get_resource::<ambition_platformer2d::item::OwnedItems>() {
        if let Some(map) =
            ambition_platformer2d::items::item_catalog(world).item_by_dialog_id("fieldsurvey")
        {
            facts.push_str(&format!(" map={}", items.count(map)));
        }
    }
    let tick = world.resource::<SimTick>().0;
    let target = world
        .get_resource::<InteractSelection>()
        .and_then(|s| s.of(player))
        .and_then(|s| s.target)
        .and_then(|e| world.get::<CharacterForm>(e))
        .map_or("-", |f| f.id())
        .to_owned();
    let mut rows = Vec::new();
    let mut orders = Vec::new();
    for (id, form, journey, visit) in world.query_filtered::<(&SimId, &CharacterForm, Option<&Journey>, Option<&Visit>), Or<(With<Journey>, With<Visit>)>>().iter(world) {
        if matches!(form.id(), "npc_creator" | "npc_bob" | "npc_alice" | "npc_hobford_widdershins") {
            orders.push(format!("{} {:?} {:?}", id.as_str(), journey.map(|j| (&j.room, &j.place, j.outcome)), visit.map(|v| (v.place, v.outcome, v.paused))));
        }
    }
    orders.sort();
    let trace = world.resource::<Trace>();
    let mut event = String::new();
    let mut scene = String::new();
    let mut heard = false;
    if let Some(active) = world.get_resource::<ActiveCutscene>() {
        for run in active.iter() {
            let id = &run.runtime.script.id;
            if !scene.is_empty() {
                scene.push_str(",");
            }
            scene.push_str(id);
            if let Some(ambition_platformer2d::cutscene::CutsceneBeat::WaitFor {
                condition, ..
            }) = run.runtime.current_beat()
            {
                event = format!("{id}/{}", run.runtime.beat_index);
                if trace.event != event {
                    rows.push(format!("wait\t{id}\t{target}\t-\t-\t-\t{condition}"));
                }
            }
            if let Some((name, text)) = &run.presentation.dialogue {
                event = format!("{id}/{}", run.runtime.beat_index);
                if trace.event != event {
                    rows.push(format!(
                        "beat\t{id}\t{target}\t{}\t{name}\t-\t{text}",
                        run.presentation.speaker_character_id
                    ));
                }
            }
        }
    }
    if trace.scene != scene {
        if !trace.scene.is_empty() {
            rows.push(format!("end\t{}\t{target}\t-\t-\t-\t-", trace.scene));
        }
        if !scene.is_empty() {
            rows.push(format!("start\t{scene}\t{target}\t-\t-\t-\t-"));
        }
    }
    if let Some(d) = world.get_resource::<DialogState>().filter(|d| d.active()) {
        let menu = d
            .options()
            .iter()
            .map(|c| c.label.as_str())
            .collect::<Vec<_>>()
            .join(" / ");
        let id = d.dialogue_id();
        let speaker = d.speaker_character_id();
        let name = d.speaker_label();
        let clip = d.portrait_clip();
        event = format!("{id}/{}/{menu}", trace.line);
        let info = format!("{id}\t{target}\t{speaker}\t{name}\t{clip}");
        if let Some(label) = choice {
            rows.push(format!("choice\t{info}\t{label}"));
        }
        if trace.heard {
            rows.push(format!("join\t{info}\t-"));
        }
        if trace.printed != trace.line {
            rows.push(format!("line\t{info}\t{}", trace.text));
        }
        if trace.event != event && !menu.is_empty() {
            rows.push(format!("menu\t{info}\t{menu}"));
        }
    } else if let Some(v) = world
        .get_resource::<ambition_content::overheard::OverheardView>()
        .filter(|v| v.0.active)
    {
        heard = true;
        let d = &v.0;
        event = format!("hear/{}/{}", d.dialogue_id, d.speaker_character_id);
        let prefix = trace
            .pending
            .as_ref()
            .and_then(|line| line.split('\t').nth(8));
        if trace.event != event || prefix != Some(d.body.as_str()) {
            rows.push(format!(
                "hear\t{}\t{target}\t{}\t{}\t{}\t{}",
                d.dialogue_id, d.speaker_character_id, d.speaker_label, d.portrait_clip, d.body
            ));
        }
    }
    if trace.room != room {
        rows.push(format!("room\t{scene}\t{target}\t-\t-\t-\t-"));
    }
    if trace.orders != orders {
        rows.push(format!("travel\t{scene}\t{target}\t-\t-\t-\t-"));
    }
    if trace.facts != facts && rows.is_empty() {
        rows.push(format!("state\t{scene}\t{target}\t-\t-\t-\t-"));
    }
    let mut trace = world.resource_mut::<Trace>();
    if let Some(previous) = trace.pending.take() {
        let text = previous.split('\t').nth(8).unwrap_or("");
        let continuation = rows
            .iter()
            .find(|r| r.starts_with("hear\t"))
            .and_then(|r| r.split('\t').nth(6));
        if !heard || trace.event != event || continuation.is_some_and(|new| !new.starts_with(text))
        {
            writeln!(trace.file, "{previous}").unwrap();
        } else if continuation.is_none() {
            trace.pending = Some(previous);
        }
    }
    if rows.iter().any(|r| r.starts_with("line\t")) {
        trace.printed = trace.line;
    }
    trace.orders = orders;
    trace.room = room.clone();
    trace.heard = heard;
    trace.event = event;
    trace.scene = scene;
    trace.facts = facts.clone();
    if rows.is_empty() {
        return;
    }

    let mut cast = Vec::new();
    // The roles of each scene that plays, so that a trace shows where they look.
    let roles: Vec<String> = world
        .get_resource::<ActiveCutscene>()
        .map(|active| active.iter().flat_map(|run| run.roles.iter().map(|(_, id)| id.clone())).collect())
        .unwrap_or_default();
    let mut missing = vec![
        "npc_creator",
        "npc_alice",
        "npc_bob",
        "npc_hobford_widdershins",
    ];
    for (e, id, f, k, pose, j, v) in world
        .query::<(
            Entity,
            &SimId,
            &CharacterForm,
            &BodyKinematics,
            Option<&Posed>,
            Option<&Journey>,
            Option<&Visit>,
        )>()
        .iter(world)
    {
        if e != player
            && !missing.contains(&f.id())
            && !matches!(f.id(), "npc_bear_mauler" | "barrow_king")
            && f.id() != target
            && !roles.iter().any(|role| role == id.as_str())
            && j.is_none()
        {
            continue;
        }
        missing.retain(|c| *c != f.id());
        let mut part = format!(
            "{}#{}@{:.0},{:.0}{} {}",
            f.id(),
            id.as_str(),
            k.pos.x,
            k.pos.y,
            if k.facing < 0.0 { "<" } else { ">" },
            pose.map_or("-", |p| p.row.as_str())
        );
        if let Some(j) = j {
            part.push_str(&format!(" ->{}/{} {:?}", j.room, j.place, j.outcome));
        }
        if let Some(v) = v {
            part.push_str(&format!(" {:?} {:?}", v.place, v.outcome));
        }
        cast.push(part);
    }
    cast.sort();
    let time = super::film::timecode(world)
        .map_or_else(|| "-".to_owned(), |seconds| format!("{seconds:.3}"));
    let mut trace = world.resource_mut::<Trace>();
    for row in rows {
        trace.last = format!(
            "{tick}\t{room}\t{}\t{facts}\t{} absent={}\t{time}",
            row.replace(['\n', '\r'], " "),
            cast.join(" | "),
            missing.join(",")
        );
        let trace = &mut *trace;
        if row.starts_with("hear\t") {
            trace.pending = Some(trace.last.clone());
        } else {
            writeln!(trace.file, "{}", trace.last).unwrap();
        }
    }
}
