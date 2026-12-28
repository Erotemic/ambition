//! The values of a HUD that a game states as data
//! (`ambition_platformer2d_shared_tangle::gameplay_presentation::hud_file`):
//! the engine's sources, the values of scripts, and the publishing of both.

use std::collections::HashMap;

use ambition_characters::actor::{BodyHealth, BodyWallet};
use ambition_characters::control::PlayerSlot;
use ambition_combat::components::FighterStocks;
use ambition_combat_port::hud::{HudValuePort, HUD_VALUE_BYTES};
use ambition_combat_port::SpecialParam;
use ambition_extension_host::{AdmittedExtensions, ConditionLines, ExtensionOutbox, LowersIn, PreparedLine};
use ambition_extension_sdk::script::ScriptValue;
use ambition_platformer2d_core::snapshot::{put_bytes, Reader, RollbackRegistrar, SnapshotState};
use ambition_platformer2d_shared_tangle::gameplay_presentation::{
    ActiveHudDeclaration, HudAudience, HudDeclarationCatalog, HudKey, HudReadouts, HudSeatView, HudSeats, HudSourceAppExt,
    HudSources, HudSubject, HudValue, HudValuesSet, HudWhose,
};
use ambition_platformer2d_shared_tangle::lifecycle::{
    object_scope_room, session_world_entity, LiveRoomInstance, RoomInstanceRoot,
};
use ambition_sim_view::{LocalView, LocalViewId, PlayerHudFacts, SharedViewHudFacts, ViewHudFacts, ViewHudSeat, ViewPlacement};
use bevy::prelude::*;

/// The most values that the scripts of one body, room or session show.
const MOST_VALUES: usize = 16;

/// What the scripts of this body, room or session show, by module and key.
#[derive(Component, Clone, Debug, Default, PartialEq)]
pub struct ScriptHudValues {
    rows: Vec<ScriptHudValue>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ScriptHudValue {
    module: String,
    key: String,
    value: SpecialParam,
}

ambition_extension_sdk::port_record! { ScriptHudValue { module: String, key: String, value: SpecialParam } }
ambition_extension_sdk::port_record! { ScriptHudValues { rows: Vec<ScriptHudValue> } }

impl SnapshotState for ScriptHudValues {
    fn encode(&self, out: &mut Vec<u8>) {
        let mut bytes = Vec::new();
        ambition_extension_sdk::structure::put(self, &mut bytes);
        put_bytes(out, &bytes);
    }
    fn decode(reader: &mut Reader<'_>) -> Option<Self> {
        ambition_extension_sdk::wire::decode_all(reader.bytes()?, ambition_extension_sdk::structure::read).ok()
    }
}

pub(crate) fn register_rollback_state(registrar: &mut impl RollbackRegistrar) {
    registrar.rollback_component_canonical::<ScriptHudValues>("ambition_platformer2d_runtime", "script.hud_values");
}

fn lower_hud_values<L: LowersIn>(world: &mut World) {
    let asked = world.resource_mut::<ExtensionOutbox>().drain::<HudValuePort>(&L::PHASE);
    for submitted in asked {
        let (key, value) = (submitted.value.key, submitted.value.value);
        let long = matches!(&value, Some(SpecialParam::Text(text)) if text.len() > HUD_VALUE_BYTES);
        if key.is_empty() || key.len() > HUD_VALUE_BYTES || long {
            warn!("{}: a `hud_value` has a key and at most {HUD_VALUE_BYTES} bytes of text; refused", submitted.entry);
            continue;
        }
        let module = submitted.entry.split('/').next().unwrap_or_default().to_owned();
        let Ok(mut home) = world.get_entity_mut(submitted.state_scope) else { continue };
        if home.get::<ScriptHudValues>().is_none() {
            if value.is_none() {
                continue;
            }
            home.insert(ScriptHudValues::default());
        }
        let mut shown = home.get_mut::<ScriptHudValues>().expect("inserted above");
        let at = shown.rows.iter().position(|row| row.module == module && row.key == key);
        match (at, value) {
            (Some(at), Some(value)) if shown.rows[at].value != value => shown.rows[at].value = value,
            (Some(_), Some(_)) | (None, None) => {}
            (Some(at), None) => {
                shown.rows.remove(at);
            }
            (None, Some(_)) if shown.rows.len() >= MOST_VALUES => {
                warn!("{}: it shows {MOST_VALUES} `hud_value`s already; {key:?} is refused", submitted.entry);
            }
            (None, Some(value)) => shown.rows.push(ScriptHudValue { module, key, value }),
        }
    }
}

fn script_value(world: &World, subject: HudSubject, key: &str) -> Option<HudValue> {
    let admitted = world.get_resource::<AdmittedExtensions>()?;
    let lives = |module: &str| {
        admitted.0.entries.iter().any(|entry| entry.path.strip_prefix(module).is_some_and(|rest| rest.starts_with('/')))
    };
    let room = subject.body.and_then(|body| object_scope_room(world, body)).and_then(|room| {
        let mut roots = world.try_query_filtered::<(Entity, &LiveRoomInstance), With<RoomInstanceRoot>>()?;
        roots.iter(world).find(|(_, live)| **live == room).map(|(root, _)| root)
    });
    [subject.body, room, session_world_entity(world)].into_iter().flatten().find_map(|home| {
        let row = world.get::<ScriptHudValues>(home)?.rows.iter().find(|row| row.key == key && lives(&row.module))?;
        Some(match &row.value {
            SpecialParam::Number(number) => HudValue::Number(f64::from(*number)),
            SpecialParam::Text(text) => HudValue::Text(text.clone()),
            SpecialParam::Flag(flag) => HudValue::Number(f64::from(u8::from(*flag))),
        })
    })
}

fn install_sources(app: &mut App) {
    fn health(world: &World, subject: HudSubject) -> Option<&BodyHealth> {
        world.get::<BodyHealth>(subject.body?)
    }
    app.hud_source("body.health", HudWhose::Body, "the health of the body that the view follows", |world, subject, _| {
        health(world, subject).map(|health| health.current().into())
    })
    .hud_source("body.max_health", HudWhose::Body, "its full health", |world, subject, _| {
        health(world, subject).map(|health| health.max().into())
    })
    .hud_source("body.health_part", HudWhose::Body, "its health from 0 to 1", |world, subject, _| {
        let health = health(world, subject)?;
        Some(HudValue::Number(f64::from(health.current()) / f64::from(health.max().max(1))))
    })
    .hud_source("body.mana", HudWhose::Body, "its mana; no value for a body with none", |world, subject, _| {
        let bank = world.get::<ambition_platformer2d_core::resources::ActorResources>(subject.body?)?;
        bank.level_of(&ambition_entity_catalog::mana::MANA).map(|level| HudValue::Number(f64::from(level.current)))
    })
    .hud_source("body.max_mana", HudWhose::Body, "its full mana", |world, subject, _| {
        let bank = world.get::<ambition_platformer2d_core::resources::ActorResources>(subject.body?)?;
        bank.level_of(&ambition_entity_catalog::mana::MANA).map(|level| HudValue::Number(f64::from(level.max)))
    })
    .hud_source("body.name", HudWhose::Body, "its name", |world, subject, _| {
        world.get::<ambition_combat::components::ActorIdentity>(subject.body?).map(|identity| HudValue::Text(identity.name.clone()))
    })
    .hud_source("wallet.coins", HudWhose::Body, "the coins in its purse; 0 for a body with none", |world, subject, _| {
        Some(world.get::<BodyWallet>(subject.body?).map_or(0, |wallet| wallet.balance).into())
    })
    .hud_source("item.", HudWhose::Shared, "how many of an item the player's bag holds, by the item's id", |world, _, id| {
        let catalog = ambition_items::item_catalog(world);
        let item = catalog.item_by_dialog_id(id)?;
        let owned = world.get_resource::<ambition_items::OwnedItems>()?;
        Some(HudValue::Number(f64::from(owned.count(item))))
    })
    .hud_source("quest.title", HudWhose::Shared, "the title of the first quest that is under way", |world, _, _| {
        let registry = world.get_resource::<ambition_persistence::quest::QuestRegistry>()?;
        registry.active_quest().map(|quest| HudValue::Text(quest.spec.title.to_string()))
    })
    .hud_source("quest.step", HudWhose::Shared, "what that quest asks for now", |world, _, _| {
        let registry = world.get_resource::<ambition_persistence::quest::QuestRegistry>()?;
        registry.active_quest()?.current_step().map(|step| HudValue::Text(step.description.to_string()))
    })
    .hud_source("room.name", HudWhose::Body, "the title of the room, or its id", |world, subject, _| {
        let spec = ambition_platformer2d_world::rooms::live_room_spec_of(world, subject.body?)?;
        Some(HudValue::Text(spec.metadata.title.clone().unwrap_or_else(|| spec.id.clone())))
    })
    .hud_source("clock.day", HudWhose::Shared, "the day, from 1; no value in a game with no days", |world, _, _| {
        let clock = world.get_resource::<ambition_time::day::DayClock>()?;
        (clock.day > 0).then(|| HudValue::Number(f64::from(clock.day)))
    })
    .hud_source("clock.time", HudWhose::Shared, "the time of the day, as 08:30", |world, _, _| {
        let clock = world.get_resource::<ambition_time::day::DayClock>().filter(|clock| clock.day > 0)?;
        let minutes = (clock.hour(world.get_resource::<ambition_time::day::DayCycle>()?) * 60.0) as u32;
        Some(HudValue::Text(format!("{:02}:{:02}", minutes / 60 % 24, minutes % 60)))
    })
    .hud_source("match.seconds", HudWhose::Shared, "how long the match has gone on", |world, _, _| {
        let active = world.get_resource::<ambition_match::ActiveMatch>()?;
        let ticks = world.get_resource::<ambition_match::live_match_clock::LiveMatchTicks>()?.of(active);
        Some(HudValue::Number(ticks as f64 / 60.0))
    })
    .hud_source("match.stocks", HudWhose::Body, "the lives that the body has left in the match", |world, subject, _| {
        world.get::<FighterStocks>(subject.body?).map(|stocks| HudValue::Number(f64::from(stocks.remaining)))
    })
    .hud_source("world.", HudWhose::Shared, "a world value, by its key; no value until something writes it", |world, _, key| {
        match crate::world_values::value_as_read(world, key)?.0 {
            ScriptValue::Int(number) => Some(HudValue::Number(number as f64)),
            ScriptValue::Num(number) => Some(HudValue::Number(f64::from(number))),
            ScriptValue::Text(text) => Some(HudValue::Text(text)),
            ScriptValue::Bool(truth) => Some(HudValue::Number(f64::from(u8::from(truth)))),
            _ => None,
        }
    })
    .hud_source("script.", HudWhose::Body, "what a script shows with `hud_value`, by its key", script_value);
}

/// One body that the screen shows, and where.
struct Shown {
    seat: Option<PlayerSlot>,
    body: Entity,
    placement: ViewPlacement,
}

/// The bodies that the views show, in the order of the views and the seats.
fn shown_bodies(world: &mut World) -> Vec<Shown> {
    let mut views = world.query_filtered::<
        (&LocalViewId, Option<&ViewPlacement>, &ViewHudFacts, Option<&ViewHudSeat>, Option<&SharedViewHudFacts>),
        With<LocalView>,
    >();
    let mut views: Vec<_> = views.iter(world).collect();
    views.sort_by_key(|view| *view.0);
    let mut shown = Vec::new();
    for (_, placement, facts, seat, others) in views {
        let placement = placement.copied().unwrap_or_default();
        let own = facts.0.body.map(|body| (seat.and_then(|seat| seat.0), body));
        let others = others.into_iter().flat_map(|others| &others.0).filter_map(|(slot, facts)| Some((Some(*slot), facts.body?)));
        shown.extend(own.into_iter().chain(others).map(|(seat, body)| Shown { seat, body, placement }));
    }
    shown
}

/// Publish the slots that fill themselves. A slot about a body has one readout
/// for each seat while the screen shows two or more bodies.
fn publish_hud_values(world: &mut World, mut lines: Local<HashMap<String, Option<PreparedLine>>>) {
    let Some(declaration) = world.get_resource::<ActiveHudDeclaration>().and_then(|active| active.0.clone()) else { return };
    let slots: Vec<_> = declaration.slots.iter().filter(|spec| spec.show.is_some()).collect();
    if slots.is_empty() {
        return;
    }
    let shown = shown_bodies(world);
    let first = shown.first().map(|shown| shown.body).or_else(|| world.get_resource::<PlayerHudFacts>().and_then(|facts| facts.body));
    let Some(sources) = world.get_resource::<HudSources>().cloned() else { return };
    let split = shown.len() > 1;
    let seats: Vec<(HudAudience, Entity, ViewPlacement)> = shown
        .iter()
        .enumerate()
        .map(|(at, shown)| (HudAudience::Seat(shown.seat.map_or(at as u8, |seat| seat.0)), shown.body, shown.placement))
        .collect();

    // The readouts of a seat that has gone.
    let before = world.resource::<HudSeats>().clone();
    let gone = before.views.iter().filter(|view| !seats.iter().any(|(audience, ..)| *audience == view.audience));
    let mut wanted: Vec<(HudKey, Option<_>)> = gone
        .flat_map(|view| before.slots.iter().map(|slot| (HudKey { audience: view.audience, slot: slot.clone() }, None)))
        .collect();
    let mut split_slots = Vec::new();
    for spec in slots {
        let own = split && sources.is_about_a_body(spec);
        if own {
            split_slots.push(spec.id.clone());
        }
        let say = |body: Option<Entity>, lines: &mut HashMap<String, Option<PreparedLine>>| {
            if let Some(when) = &spec.when {
                if !holds(world, when, body?, lines) {
                    return None;
                }
            }
            sources.readout(world, HudSubject { body }, spec)
        };
        let key = |audience| HudKey { audience, slot: spec.id.clone() };
        let shared = if own { None } else { say(first, &mut lines) };
        wanted.push((key(HudAudience::Shared), shared));
        for (audience, body, _) in &seats {
            wanted.push((key(*audience), if own { say(Some(*body), &mut lines) } else { None }));
        }
    }
    let mut readouts = world.resource_mut::<HudReadouts>();
    for (key, readout) in wanted {
        if readouts.of(&key) != readout.as_ref() {
            readouts.put(key, readout);
        }
    }
    let views = if split_slots.is_empty() {
        Vec::new()
    } else {
        seats.into_iter().map(|(audience, _, at)| HudSeatView { audience, min: at.min, max: at.max }).collect()
    };
    world.resource_mut::<HudSeats>().set_if_neq(HudSeats { views, slots: split_slots });
}

/// Whether the condition line of a slot says yes. A line that is wrong is
/// told once, and its slot stays down.
fn holds(world: &World, line: &str, body: Entity, lines: &mut HashMap<String, Option<PreparedLine>>) -> bool {
    let Some(catalog) = world.get_resource::<ConditionLines>() else { return false };
    if !lines.contains_key(line) {
        let prepared = (catalog.prepare)(world, line).map_err(|problem| error!("the HUD condition {line:?}: {problem}")).ok();
        lines.insert(line.to_owned(), prepared);
    }
    lines[line].as_ref().is_some_and(|line| (catalog.answer)(world, line, body, "hud") == Some(true))
}

/// Each problem of `declaration` that this program can see: a word that no
/// source gives, and a condition line that is wrong.
pub fn hud_problems(world: &World, declaration: &ambition_platformer2d_shared_tangle::gameplay_presentation::HudDeclaration) -> Vec<String> {
    let mut found = world.get_resource::<HudSources>().map(|sources| sources.problems(declaration)).unwrap_or_default();
    if let Some(lines) = world.get_resource::<ConditionLines>() {
        for spec in &declaration.slots {
            if let Some(Err(problem)) = spec.when.as_deref().map(|when| (lines.prepare)(world, when)) {
                found.push(format!("the slot `{}`: {problem}", spec.id.as_str()));
            }
        }
    }
    found
}

fn check_declared_huds(world: &mut World) {
    let Some(catalog) = world.get_resource::<HudDeclarationCatalog>() else { return };
    let problems: Vec<String> = catalog
        .declared()
        .flat_map(|(route, declaration)| hud_problems(world, declaration).into_iter().map(move |problem| format!("the HUD of {route}: {problem}")))
        .collect();
    for problem in problems {
        error!("{problem}");
    }
}

pub(crate) fn install(app: &mut App) {
    ambition_extension_host::install_submitted_request_in_body_phases!(app, HudValuePort, "ambition_platformer2d_runtime", lower_hud_values);
    install_sources(app);
    app.init_resource::<HudSeats>().init_resource::<HudReadouts>().init_resource::<ActiveHudDeclaration>();
    app.add_systems(PostStartup, check_declared_huds);
    let a_slot_fills_itself = |active: Option<Res<ActiveHudDeclaration>>| {
        active.is_some_and(|active| active.slots().iter().any(|spec| spec.show.is_some()))
    };
    app.add_systems(Update, publish_hud_values.in_set(HudValuesSet).run_if(a_slot_fills_itself));
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_platformer2d_shared_tangle::gameplay_presentation::{HudDeclaration, HudFigure, HudShow, HudSlotSpec};

    /// `docs/sdk/hud.md` lists each value that the engine gives.
    #[test]
    fn the_page_lists_each_value_of_the_engine() {
        let mut app = App::new();
        install_sources(&mut app);
        let table: String = app
            .world()
            .resource::<HudSources>()
            .iter()
            .map(|(name, source)| format!("| `{name}{}` | {} |\n", if name.ends_with('.') { "<name>" } else { "" }, source.help))
            .collect();
        let page = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/sdk/hud.md");
        let page = std::fs::read_to_string(page).unwrap();
        assert!(page.contains(&table), "put this table in docs/sdk/hud.md:\n{table}");
    }

    /// Two views of two bodies: each says the health of its own body, and the
    /// words that are not about a body are said once.
    #[test]
    fn each_view_says_the_health_of_its_own_body() {
        let mut app = App::new();
        install_sources(&mut app);
        app.init_resource::<HudSeats>().init_resource::<HudReadouts>();
        app.hud_source("test.word", HudWhose::Shared, "", |_, _, _| Some(HudValue::Text("one".into())));
        let mut declaration = HudDeclaration::basic();
        declaration.slots.push(HudSlotSpec::new("word").showing(HudShow::Text("{test.word}".into())));
        app.insert_resource(ActiveHudDeclaration(Some(declaration))).add_systems(Update, publish_hud_values);
        let bodies = [3, 5].map(|health| app.world_mut().spawn(BodyHealth::new(ambition_characters::actor::Health::new(health))).id());
        let views: Vec<Entity> = bodies
            .iter()
            .enumerate()
            .map(|(at, body)| {
                let facts = PlayerHudFacts { present: true, body: Some(*body), ..Default::default() };
                let seat = ViewHudSeat(Some(PlayerSlot(at as u8)));
                app.world_mut().spawn((LocalView, LocalViewId(at as u8), ViewPlacement::column(at, 2), ViewHudFacts(facts), seat)).id()
            })
            .collect();
        app.update();
        let hearts = |app: &App, audience| {
            let key = HudKey { audience, slot: "hearts".into() };
            match app.world().resource::<HudReadouts>().of(&key).map(|readout| readout.figure.clone()) {
                Some(Some(HudFigure::Pips { of, .. })) => Some(of),
                _ => None,
            }
        };
        assert_eq!([0, 1].map(|seat| hearts(&app, HudAudience::Seat(seat))), [Some(3), Some(5)]);
        assert_eq!(hearts(&app, HudAudience::Shared), None);
        assert!(app.world().resource::<HudReadouts>().holds("word"));
        assert_eq!(app.world().resource::<HudSeats>().views.len(), 2);

        // One view again: one row for the screen.
        app.world_mut().entity_mut(views[1]).despawn();
        app.update();
        assert_eq!((hearts(&app, HudAudience::Shared), hearts(&app, HudAudience::Seat(0))), (Some(3), None));
        assert_eq!(hearts(&app, HudAudience::Seat(1)), None, "the seat that left");
        assert_eq!(*app.world().resource::<HudSeats>(), HudSeats::default());
    }
}
