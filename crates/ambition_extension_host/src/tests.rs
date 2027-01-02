//! Host behaviour in a tiny App: admission refusals, the serial road, state
//! that persists on the body, and the discard of a faulted invocation.

use super::*;
use std::sync::Arc;
use ambition_extension_sdk::{
    ApiVersion, Attachment, CodeIdentity, EntryDescriptor, Fault, FieldDecl, FieldKind, FieldRef,
    Invocation, Limits, ModuleDescriptor, ModuleKey, Phase, PortKey, SaveEligibility, SchemaKey,
    StateSchema, TriggerBinding, Value,
};
use ambition_extension_sdk::{wire, EntryCode, EntryFn, IdlePolicy};
use ambition_time::SimTick;
use bevy::ecs::schedule::ScheduleLabel;

#[derive(ScheduleLabel, Clone, Debug, PartialEq, Eq, Hash)]
struct Sim;

const PHASE: Phase = Phase::new("test_phase");

struct Poke;
impl Port for Poke {
    const KEY: PortKey = PortKey::new("test.poke", 1);
    const ROLE: PortRole = PortRole::Trigger;
    type Value = u32;
    fn encode(v: &u32, out: &mut Vec<u8>) {
        wire::put_u32(out, *v);
    }
    fn decode(r: &mut wire::WireReader<'_>) -> Result<u32, wire::WireError> {
        r.u32()
    }
}

struct Height;
impl Port for Height {
    const KEY: PortKey = PortKey::new("test.height", 1);
    const ROLE: PortRole = PortRole::Observation;
    type Value = f32;
    fn encode(v: &f32, out: &mut Vec<u8>) {
        wire::put_f32(out, *v);
    }
    fn decode(r: &mut wire::WireReader<'_>) -> Result<f32, wire::WireError> {
        r.f32()
    }
}

struct Emit;
impl Port for Emit {
    const KEY: PortKey = PortKey::new("test.emit", 1);
    const ROLE: PortRole = PortRole::Request;
    type Value = (u32, u32, f32);
    fn encode(v: &(u32, u32, f32), out: &mut Vec<u8>) {
        wire::put_u32(out, v.0);
        wire::put_u32(out, v.1);
        wire::put_f32(out, v.2);
    }
    fn decode(r: &mut wire::WireReader<'_>) -> Result<(u32, u32, f32), wire::WireError> {
        Ok((r.u32()?, r.u32()?, r.f32()?))
    }
}

#[derive(Component)]
struct Tall(f32);

#[derive(Component)]
struct Poked(u32);

#[derive(Resource, Default)]
struct Lowered(Vec<LoweredEmit>);

/// (body, move use, (poke, count, height)).
type LoweredEmit = (Entity, Option<u32>, (u32, u32, f32));

const COUNTER: SchemaKey = SchemaKey::new("test", "counter", 1);
const COUNT: FieldRef = FieldRef(0);

fn counter_schema() -> StateSchema {
    StateSchema {
        key: COUNTER,
        attachment: Attachment::Body,
        save: SaveEligibility::Transient,
        fields: vec![FieldDecl::new(1, "count", FieldKind::U32)],
    }
}

/// Counts its invocations on the body and emits (poke, count, height).
fn count_and_emit(inv: &mut Invocation<'_>) -> Result<(), Fault> {
    let poke = *inv.trigger::<Poke>()?;
    let height = *inv.observe::<Height>()?;
    let record = inv.state(&COUNTER)?;
    let count = record.get(COUNT).ok().and_then(Value::as_u32).unwrap_or(0) + 1;
    record.set(COUNT, Value::U32(count)).ok();
    inv.submit::<Emit>((poke, count, height))?;
    if poke == 13 {
        return Err(Fault::Module("thirteen".into()));
    }
    Ok(())
}

fn entry(key: &'static str, after: Vec<&'static str>) -> EntryDescriptor {
    EntryDescriptor {
        replies: Vec::new(),
        asks: Vec::new(),
        queries: Vec::new(),
        tables: Vec::new(),
        params: Vec::new(),
        key: key.into(),
        phase: PHASE,
        trigger: TriggerBinding {
            port: Poke::KEY,
            selector: "go".into(),
        },
        reads: vec![Height::KEY],
        writes: vec![COUNTER],
        requests: vec![Emit::KEY],
        after: after.into_iter().map(Into::into).collect(),
        limits: Limits { max_requests: 1 },
        on_idle: IdlePolicy::Invoke,
        run: EntryCode::Native(count_and_emit),
    }
}

fn module(entries: Vec<EntryDescriptor>) -> ModuleDescriptor {
    ModuleDescriptor {
        key: ModuleKey::new("test", "counter"),
        api: API_VERSION,
        code: CodeIdentity::StaticNative {
            build: None,
            crate_name: "test".into(),
            version: "0".into(),
        },
        schemas: vec![counter_schema()],
        entries,
    }
}

fn offers() -> Vec<PortOffer> {
    vec![
        PortOffer {
            key: Poke::KEY,
            role: PortRole::Trigger,
            phase: PHASE,
            owner: "test",
        },
        PortOffer {
            key: Height::KEY,
            role: PortRole::Observation,
            phase: PHASE,
            owner: "test",
        },
        PortOffer {
            key: Emit::KEY,
            role: PortRole::Request,
            phase: PHASE,
            owner: "test",
        },
    ]
}

#[test]
fn a_complete_composition_is_admitted() {
    let admitted = admit(API_VERSION, &offers(), &[DeclaredModule::from(module(vec![entry("a", vec![])]))]).unwrap();
    assert_eq!(admitted.entries.len(), 1);
    assert!(admitted.wants(&Poke::KEY, "go"));
    assert!(!admitted.wants(&Poke::KEY, "stop"));
}

#[test]
fn declared_reply_paths_require_owned_action_handlers() {
    use ambition_extension_sdk::{action::ActionResultPort, phases::ACTOR_THINK};
    let mut source = entry("a", vec![]);
    source.replies = vec!["test::counter/result".into()];
    let mut callback = entry("result", vec![]);
    callback.phase = ACTOR_THINK;
    callback.trigger.port = ActionResultPort::KEY;
    callback.reads.clear();
    callback.requests.clear();
    let mut installed = offers();
    installed.push(PortOffer {key: ActionResultPort::KEY, role: PortRole::Trigger,
        phase: ACTOR_THINK, owner: "test"});
    let good = module(vec![source, callback]);
    admit(API_VERSION, &installed, &[good.clone().into()]).unwrap();
    let decoded = ambition_extension_sdk::abi::read_description(
        &ambition_extension_sdk::abi::describe(&[good.clone()])).unwrap();
    assert_eq!(good.semantic_bytes(), decoded[0].semantic_bytes());
    for broken in ["test::counter/missing", "other::module/result", "test::counter/a"] {
        let mut bad = good.clone();
        bad.entries[0].replies = vec![broken.to_owned().into()];
        let refusals = admit(API_VERSION, &installed, &[bad.into()]).unwrap_err();
        assert!(refusals.iter().any(|refusal| matches!(refusal, Refusal::InvalidReplyEntry {entry, handler}
            if entry == "test::counter/a" && handler == broken)));
    }
}

#[test]
fn an_invalid_dynamic_callback_discards_native_and_portable_output() {
    use ambition_extension_sdk::action::{CancelAction, CancelActionPort, ActionTicket, ReplyTo};
    fn run(inv: &mut Invocation<'_>) -> Result<(), Fault> {
        inv.state(&COUNTER)?.set(COUNT, Value::U32(7)).unwrap();
        inv.submit::<Emit>((1, 2, 3.0))?;
        inv.submit::<CancelActionPort>(CancelAction {
            ticket: ActionTicket {entry: "test::counter/a".into(), domain: "test".into(),
                request: 0, occurrence: 0, room: Some(0), generation: 0},
            reply: ReplyTo {request: 0, selector: "test::counter/missing".into()},
        })?;
        Ok(())
    }
    for portable in [false, true] {
        let mut app = App::new();
        app.init_schedule(Sim);
        app.add_plugins(ExtensionHostPlugin::new(Sim))
            .init_resource::<Lowered>().init_resource::<SimTick>()
            .init_resource::<ambition_time::WorldTime>()
            .install_extension_trigger::<Poke, _>(PHASE, "test", collect_pokes)
            .install_extension_observation::<Height>(PHASE, "test", height_of)
            .install_extension_request::<Emit, _>(PHASE, "test", lower_emits)
            .install_extension_request::<CancelActionPort, _>(PHASE, "test", || {});
        let mut source = entry("a", vec![]);
        source.requests.push(CancelActionPort::KEY);
        source.limits.max_requests = 2;
        source.run = EntryCode::Native(run);
        let declared = module(vec![source]);
        if portable {
            let (backend, modules) = loaded(vec![declared]);
            app.add_loaded_extension_modules("callback.wasm", backend, modules, false);
        } else { app.add_extension_module(declared); }
        app.finish();
        let body = app.world_mut().spawn((Poked(1), Tall(2.0))).id();
        step(&mut app);
        assert!(app.world().get::<BodyRecords>(body).is_none());
        assert!(app.world().resource::<Lowered>().0.is_empty());
        assert!(!app.world().resource::<ExtensionOutbox>().holds_phase(&PHASE));
        assert!(matches!(app.world().resource::<ExtensionFaults>().recent[0].fault,
            Fault::InvalidReply {..}));
    }
}

#[test]
fn a_port_the_composition_did_not_install_refuses_the_module() {
    // Poison: remove the request offer. The module must be refused, not run
    // with a submit that nothing answers.
    let mut offers = offers();
    offers.retain(|o| o.key != Emit::KEY);
    let refusals = admit(API_VERSION, &offers, &[DeclaredModule::from(module(vec![entry("a", vec![])]))]).unwrap_err();
    assert_eq!(
        refusals,
        vec![Refusal::MissingPort {
            entry: "test::counter/a".into(),
            port: Emit::KEY,
            role: PortRole::Request,
            phase: PHASE,
            offered: vec![],
        }]
    );
}

/// A refusal names the port as the author writes it and says what to do: the
/// phases that have it, the list it belongs in, or that nothing offers it.
#[test]
fn a_refused_port_says_where_it_is_offered() {
    let refused = |offers: &[PortOffer], mut entry: EntryDescriptor, reads: bool| {
        if reads {
            entry.requests.retain(|key| *key != Emit::KEY);
            entry.reads.push(Emit::KEY);
        }
        let names = PortNames([(Emit::KEY, "emit".to_owned())].into());
        let refusals = admit(API_VERSION, offers, &[DeclaredModule::from(module(vec![entry]))]).unwrap_err();
        refusals.iter().map(|refusal| refusal.text(&names)).collect::<Vec<_>>().join("\n")
    };
    let a = || entry("a", vec![]);
    let mut elsewhere = offers();
    let emit = elsewhere.iter_mut().find(|offer| offer.key == Emit::KEY).unwrap();
    emit.phase = Phase::new("later");
    assert_eq!(
        refused(&elsewhere, a(), false),
        format!("test::counter/a: `emit` is not offered in `{}`. It is offered in `later`.", PHASE.0)
    );
    assert_eq!(
        refused(&offers(), a(), true),
        "test::counter/a: `emit` is a request. Put it in `requests`, not in `reads`."
    );
    let mut without = offers();
    without.retain(|offer| offer.key != Emit::KEY);
    assert!(refused(&without, a(), false).starts_with("test::counter/a: no part of this game offers `emit`."));
}

#[derive(Resource, Default)]
struct AnswerCalls(std::sync::atomic::AtomicU32);

/// A vocabulary of three lines. `mine` is about the subject.
fn condition_lines() -> ConditionLines {
    ConditionLines {
        prepare: |_, line| match line {
            "yes" | "unknown" | "mine" => {
                Ok(PreparedLine { question: Arc::new(line.to_owned()), of_subject: line == "mine" })
            }
            other => Err(format!("{other:?} is not a line")),
        },
        room_of: |_, _| Some(1),
        answer: |world, line, subject, _| {
            world.resource::<AnswerCalls>().0.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            match line.question.downcast_ref::<String>().unwrap().as_str() {
                "yes" => Some(true),
                "mine" => Some(world.get::<Poked>(subject).unwrap().0 == 1),
                _ => None,
            }
        },
    }
}

fn asks(mut entry: EntryDescriptor, asks: &[(&'static str, &'static str)]) -> EntryDescriptor {
    fn run(inv: &mut Invocation<'_>) -> Result<(), Fault> {
        let as_number = |answer| match answer {
            Some(true) => 1,
            Some(false) => 0,
            None => 9,
        };
        let seen = as_number(inv.ask("sure")?) * 100 + as_number(inv.ask("nobody")?) * 10 + as_number(inv.ask("own")?);
        assert!(matches!(inv.ask("absent"), Err(Fault::UndeclaredAsk(_))));
        let poke = *inv.trigger::<Poke>()?;
        inv.submit::<Emit>((poke, seen, 0.0))
    }
    entry.asks = asks.iter().map(|(name, line)| ambition_extension_sdk::AskSpec::new(*name, *line)).collect();
    entry.run = EntryCode::Native(run);
    entry
}

const CONDITIONS: &[(&str, &str)] = &[("sure", "yes"), ("nobody", "unknown"), ("own", "mine")];

/// Linked and loaded code read the same answers. A line about the room is
/// answered one time for all entries and bodies; `mine` one time for each body.
#[test]
fn an_entry_reads_the_answers_to_its_conditions() {
    for portable in [false, true] {
        let mut app = App::new();
        app.init_schedule(Sim);
        app.add_plugins(ExtensionHostPlugin::new(Sim))
            .init_resource::<Lowered>()
            .init_resource::<SimTick>()
            .init_resource::<ambition_time::WorldTime>()
            .init_resource::<AnswerCalls>()
            .insert_resource(condition_lines())
            .install_extension_trigger::<Poke, _>(PHASE, "test", collect_pokes)
            .install_extension_observation::<Height>(PHASE, "test", height_of)
            .install_extension_request::<Emit, _>(PHASE, "test", lower_emits);
        let declared = module(vec![asks(entry("a", vec![]), CONDITIONS), asks(entry("b", vec![]), CONDITIONS)]);
        if portable {
            let (backend, modules) = loaded(vec![declared]);
            app.add_loaded_extension_modules("asks.wasm", backend, modules, false);
        } else {
            app.add_extension_module(declared);
        }
        app.finish();
        app.world_mut().spawn((Poked(1), Tall(2.0)));
        app.world_mut().spawn((Poked(2), Tall(2.0)));
        step(&mut app);
        assert_eq!(app.world().resource::<ExtensionFaults>().total, 0, "{:?}", app.world().resource::<ExtensionFaults>().recent);
        let mut seen: Vec<_> = app.world().resource::<Lowered>().0.iter().map(|(_, _, (poke, seen, _))| (*poke, *seen)).collect();
        seen.sort_unstable();
        assert_eq!(seen, [(1, 191), (1, 191), (2, 190), (2, 190)]);
        assert_eq!(app.world().resource::<AnswerCalls>().0.load(std::sync::atomic::Ordering::Relaxed), 4);
    }
}

#[test]
fn a_condition_that_cannot_be_asked_refuses_the_module() {
    let refused = |lines: Option<ConditionLines>, conditions: &[(&'static str, &'static str)]| {
        let mut world = World::new();
        if let Some(lines) = lines {
            world.insert_resource(lines);
        }
        let mut admitted =
            admit(API_VERSION, &offers(), &[module(vec![asks(entry("a", vec![]), conditions)]).into()]).unwrap();
        let refusals = crate::ask::prepare(&world, &mut admitted).unwrap_err();
        refusals.iter().map(ToString::to_string).collect::<Vec<_>>().join("\n")
    };
    assert_eq!(
        refused(Some(condition_lines()), &[("sure", "yes"), ("open", "yse")]),
        "test::counter/a: the condition `open` cannot be asked: \"yse\" is not a line"
    );
    assert!(refused(Some(condition_lines()), &[("a", "yes"), ("a", "mine")]).contains("have this name"));
    assert!(refused(None, &[("sure", "yes")]).contains("this game answers no conditions"));
}

#[test]
fn an_order_cycle_is_refused_and_an_order_is_obeyed() {
    let cycle = module(vec![
        entry("a", vec!["test::counter/b"]),
        entry("b", vec!["test::counter/a"]),
    ]);
    let refusals = admit(API_VERSION, &offers(), &[DeclaredModule::from(cycle)]).unwrap_err();
    assert!(matches!(refusals[0], Refusal::OrderCycle { .. }));

    let ordered = module(vec![entry("a", vec!["test::counter/b"]), entry("b", vec![])]);
    let admitted = admit(API_VERSION, &offers(), &[DeclaredModule::from(ordered)]).unwrap();
    let paths: Vec<&str> = admitted.entries.iter().map(|e| e.path.as_str()).collect();
    assert_eq!(paths, ["test::counter/b", "test::counter/a"]);
}

/// E3: the phase's entries and each trigger's are prepared once from the
/// admitted set. They are the serial order `entries_in` filters, and an entry
/// bound to another selector is not among a trigger's.
#[test]
fn the_prepared_dispatch_is_the_serial_order_by_trigger() {
    let mut other = entry("c", vec![]);
    other.trigger.selector = "stop".into();
    let admitted = admit(
        API_VERSION,
        &offers(),
        &[DeclaredModule::from(module(vec![entry("a", vec!["test::counter/b"]), entry("b", vec![]), other]))],
    )
    .unwrap();
    let dispatch = admitted.dispatch();
    let paths = |indexes: &[usize]| indexes.iter().map(|&i| admitted.entries[i].path.clone()).collect::<Vec<_>>();
    let filtered: Vec<String> = admitted.entries_in(&PHASE).map(|e| e.path.clone()).collect();
    assert_eq!(paths(dispatch.entries_of(&PHASE)), filtered);
    assert_eq!(paths(dispatch.bound_to(&PHASE, &Poke::KEY, "go")), ["test::counter/b", "test::counter/a"]);
    assert_eq!(paths(dispatch.bound_to(&PHASE, &Poke::KEY, "stop")), ["test::counter/c"]);
    let elsewhere = ambition_extension_sdk::Phase("nowhere".into());
    assert!(dispatch.entries_of(&elsewhere).is_empty() && dispatch.bound_to(&elsewhere, &Poke::KEY, "go").is_empty());
}

#[test]
fn an_address_collision_keeps_entries_with_different_selectors() {
    let mut first = module(vec![entry("a", vec![])]);
    first.key = ModuleKey::new("test", "group::counter");
    let mut second = module(vec![entry("a", vec![])]);
    second.key = ModuleKey::new("test::group", "counter");
    second.schemas.clear();
    second.entries[0].writes.clear();
    second.entries[0].trigger.selector = "stop".into();
    let path = "test::group::counter/a";
    let admitted = admit(
        API_VERSION, &offers(), &[first.clone().into(), second.clone().into()],
    ).unwrap();
    assert_eq!(admitted.entry_named(path).unwrap().module, first.key);
    assert_eq!(admitted.addressed_entry(path, &PHASE, &Poke::KEY, Some("stop")).unwrap().module, second.key);
}

/// A saved schema needs the road that keeps it. Without the road the module
/// is refused; with it, only the pair the road keeps is admitted.
#[test]
fn a_policy_without_a_host_road_is_refused() {
    let declared = |attachment, save| {
        let mut m = module(vec![entry("a", vec![])]);
        m.schemas[0].attachment = attachment;
        m.schemas[0].save = save;
        vec![DeclaredModule::from(m)]
    };
    let roads: std::collections::BTreeSet<SaveRoad> = [SaveRoad::SessionDurable].into();
    for (attachment, save) in [
        (Attachment::Session, SaveEligibility::Durable),
        (Attachment::Body, SaveEligibility::Durable),
        (Attachment::Body, SaveEligibility::Checkpoint),
        (Attachment::Session, SaveEligibility::Checkpoint),
    ] {
        let refusals = admit(API_VERSION, &offers(), &declared(attachment, save)).unwrap_err();
        assert!(matches!(refusals[0], Refusal::UnsupportedPolicy { .. }), "{attachment:?} {save:?} without a road");
        let with_road = admit_with_roads(API_VERSION, &offers(), &roads, &declared(attachment, save));
        assert_eq!(
            with_road.is_ok(),
            (attachment, save) == (Attachment::Session, SaveEligibility::Durable),
            "{attachment:?} {save:?} with the session durable road: {:?}",
            with_road.err()
        );
        let both: std::collections::BTreeSet<SaveRoad> = [SaveRoad::SessionDurable, SaveRoad::BodyDurable].into();
        let with_both = admit_with_roads(API_VERSION, &offers(), &both, &declared(attachment, save));
        assert_eq!(
            with_both.is_ok(),
            save == SaveEligibility::Durable,
            "{attachment:?} {save:?} with both durable roads: no road keeps a checkpoint record: {:?}",
            with_both.err()
        );
    }
}

/// A durable session record leaves the store as a row and comes back equal;
/// a row written under an older shape comes back migrated by field tag; a row
/// of a schema this composition did not admit stays in the save.
#[test]
fn a_saved_row_comes_back_and_a_row_of_an_older_shape_migrates() {
    let roads: std::collections::BTreeSet<SaveRoad> = [SaveRoad::SessionDurable].into();
    let durable = |fields: Vec<FieldDecl>| {
        let mut m = module(vec![entry("a", vec![])]);
        m.schemas[0].attachment = Attachment::Session;
        m.schemas[0].save = SaveEligibility::Durable;
        m.schemas[0].fields = fields;
        admit_with_roads(API_VERSION, &offers(), &roads, &[DeclaredModule::from(m)]).unwrap()
    };
    let old = durable(vec![FieldDecl::new(1, "count", FieldKind::U32)]);
    let mut live = RecordSet::default();
    let mut record = old.schemas[&COUNTER].schema.initial_record();
    record.set(COUNT, Value::U32(7)).unwrap();
    live.put(COUNTER, old.schemas[&COUNTER].shape, record);
    let rows = save::saved_rows(&old, SaveRoad::SessionDurable, &live);
    assert_eq!(rows.len(), 1);

    let mut loaded = RecordSet::default();
    assert!(save::adopt_saved_rows(&old, SaveRoad::SessionDurable, &mut loaded, &rows).is_empty());
    assert_eq!(loaded, live, "the same shape comes back equal");

    // The module gained a field before tag 1: the count keeps its tag.
    let new = durable(vec![
        FieldDecl::new(2, "best", FieldKind::U32),
        FieldDecl::new(1, "count", FieldKind::U32),
    ]);
    let mut loaded = RecordSet::default();
    assert!(save::adopt_saved_rows(&new, SaveRoad::SessionDurable, &mut loaded, &rows).is_empty());
    let stored = loaded.get_stored(&COUNTER).expect("the row was adopted");
    assert_eq!(stored.shape, new.schemas[&COUNTER].shape);
    assert_eq!(stored.record.values(), &[Value::U32(0), Value::U32(7)], "(best, count)");
    let saved: Vec<_> = rows.iter().cloned().map(|row| (SaveRoad::SessionDurable, row)).collect();
    assert!(save::validate_saved_rows(&new, &saved).is_ok());
    let retyped = durable(vec![FieldDecl::new(1, "count", FieldKind::F32)]);
    let reason = save::validate_saved_rows(&retyped, &saved).unwrap_err();
    assert!(reason.contains("field tag 1"), "{reason}");
    let mut rejected = RecordSet::default();
    assert!(!save::adopt_saved_rows(&retyped, SaveRoad::SessionDurable, &mut rejected, &rows).is_empty());
    assert!(rejected.records().is_empty(), "an incompatible row must not become a default record");

    // A composition without the module keeps its row in the save.
    let other = admit_with_roads(API_VERSION, &offers(), &roads, &[]).unwrap();
    assert!(save::validate_saved_rows(&other, &saved).is_ok());
    assert_eq!(save::merged_rows(&other, SaveRoad::SessionDurable, &rows, Vec::new()), rows);
    // And one with the module writes its live rows over the saved ones.
    assert_eq!(save::merged_rows(&old, SaveRoad::SessionDurable, &rows, Vec::new()), Vec::new());
}

#[test]
fn saved_nested_values_migrate_and_incompatible_bounds_refuse_adoption() {
    use ambition_extension_sdk::Record;
    let roads = [SaveRoad::SessionDurable].into();
    let durable = |kind: FieldKind| {
        let mut m = module(vec![entry("a", vec![])]);
        m.schemas[0].attachment = Attachment::Session;
        m.schemas[0].save = SaveEligibility::Durable;
        m.schemas[0].fields = vec![FieldDecl::new(1, "memory", kind)];
        admit_with_roads(API_VERSION, &offers(), &roads, &[DeclaredModule::from(m)]).unwrap()
    };
    let old_kind = FieldKind::seq(FieldKind::Record(vec![
        FieldDecl::new(1, "label", FieldKind::Text { max_bytes: 8 }),
        FieldDecl::new(2, "count", FieldKind::U32),
    ]), 4);
    let old = durable(old_kind);
    let mut live = RecordSet::default();
    live.put(COUNTER, old.schemas[&COUNTER].shape, Record::from_values(vec![
        Value::Seq(vec![Value::Record(Record::from_values(vec![Value::Text("saved".into()), Value::U32(7)]))]),
    ]));
    let rows = save::saved_rows(&old, SaveRoad::SessionDurable, &live);
    let new_kind = |max_bytes| FieldKind::seq(FieldKind::Record(vec![
        FieldDecl::new(3, "new", FieldKind::Bool).with_initial(Value::Bool(true)),
        FieldDecl::new(2, "total", FieldKind::U32),
        FieldDecl::new(1, "name", FieldKind::Text { max_bytes }),
    ]), 8);
    let new = durable(new_kind(16));
    let saved = rows.iter().cloned().map(|row| (SaveRoad::SessionDurable, row)).collect::<Vec<_>>();
    save::validate_saved_rows(&new, &saved).unwrap();
    let mut loaded = RecordSet::default();
    assert!(save::adopt_saved_rows(&new, SaveRoad::SessionDurable, &mut loaded, &rows).is_empty());
    let expected = Record::from_values(vec![Value::Seq(vec![Value::Record(Record::from_values(vec![
        Value::Bool(true), Value::U32(7), Value::Text("saved".into()),
    ]))])]);
    let stored = loaded.get_stored(&COUNTER).unwrap();
    assert_eq!(stored.record, expected);
    new.schemas[&COUNTER].schema.check(&stored.record).unwrap();
    let narrow = durable(new_kind(7));
    assert!(save::validate_saved_rows(&narrow, &saved).is_err(), "a dormant save can contain eight bytes");
    let before = loaded.clone();
    assert!(!save::adopt_saved_rows(&narrow, SaveRoad::SessionDurable, &mut loaded, &rows).is_empty());
    assert_eq!(loaded, before, "refusal must keep the current records");
}

/// ⭐ A7: the schema written in a saved row is its identity. A row whose
/// label names another schema, and two rows of one schema, change no
/// record on a load, and a row labelled as a module that is not loaded,
/// with the schema of one that is, does not stay in the save as a ghost.
#[test]
fn a_saved_row_is_the_schema_written_in_it() {
    const TALLY: SchemaKey = SchemaKey::new("test", "tally", 1);
    let roads: std::collections::BTreeSet<SaveRoad> = [SaveRoad::SessionDurable].into();
    let mut m = module(vec![entry("a", vec![])]);
    m.schemas[0].attachment = Attachment::Session;
    m.schemas[0].save = SaveEligibility::Durable;
    let mut tally = m.schemas[0].clone();
    tally.key = TALLY;
    m.schemas.push(tally);
    let admitted = admit_with_roads(API_VERSION, &offers(), &roads, &[DeclaredModule::from(m)]).unwrap();
    let put = |records: &mut RecordSet, key: SchemaKey, count: u32| {
        let mut record = admitted.schemas[&key].schema.initial_record();
        record.set(COUNT, Value::U32(count)).unwrap();
        let shape = admitted.schemas[&key].shape;
        records.put(key, shape, record);
    };
    let mut live = RecordSet::default();
    put(&mut live, COUNTER, 7);
    put(&mut live, TALLY, 3);
    let rows = save::saved_rows(&admitted, SaveRoad::SessionDurable, &live);
    assert_eq!(rows.len(), 2, "the premise: one row for each record");
    let counter_row = |count: u32| {
        let mut records = RecordSet::default();
        put(&mut records, COUNTER, count);
        save::saved_rows(&admitted, SaveRoad::SessionDurable, &records).remove(0)
    };

    // The control: the rows the road wrote come back equal.
    let mut loaded = RecordSet::default();
    assert!(save::adopt_saved_rows(&admitted, SaveRoad::SessionDurable, &mut loaded, &rows).is_empty());
    assert_eq!(loaded, live);

    // A row with the label of the tally and the schema of the counter.
    let mut mislabelled = counter_row(99);
    mislabelled.key = TALLY.to_string();
    let mut loaded = live.clone();
    let problems = save::adopt_saved_rows(&admitted, SaveRoad::SessionDurable, &mut loaded, &[mislabelled]);
    assert_eq!(problems.len(), 1, "a mislabelled row is refused: {problems:?}");
    assert_eq!(loaded, live, "and it changes neither record");

    // Two rows of the counter.
    let mut loaded = live.clone();
    let problems =
        save::adopt_saved_rows(&admitted, SaveRoad::SessionDurable, &mut loaded, &[counter_row(7), counter_row(99)]);
    assert_eq!(problems.len(), 2, "both rows of one schema are refused: {problems:?}");
    assert_eq!(loaded, live, "and the live record keeps its value");

    // A row with the label of a module that is not loaded, and the schema of
    // the counter: the live rows replace it.
    let mut ghost = counter_row(99);
    ghost.key = SchemaKey::new("test", "dormant", 1).to_string();
    let merged = save::merged_rows(&admitted, SaveRoad::SessionDurable, &[ghost], rows.clone());
    assert_eq!(merged, rows, "no ghost row after the merge");
}

#[test]
fn a_newer_minor_api_and_a_foreign_schema_are_refused() {
    let mut newer = module(vec![entry("a", vec![])]);
    newer.api = ApiVersion {
        major: API_VERSION.major,
        minor: API_VERSION.minor + 1,
    };
    assert!(matches!(
        admit(API_VERSION, &offers(), &[DeclaredModule::from(newer)]).unwrap_err()[0],
        Refusal::ApiVersion { .. }
    ));

    let mut foreign = module(vec![]);
    foreign.schemas[0].key = SchemaKey::new("someone_else", "counter", 1);
    assert!(matches!(
        admit(API_VERSION, &offers(), &[DeclaredModule::from(foreign)]).unwrap_err()[0],
        Refusal::ForeignSchema { .. }
    ));
}

#[test]
fn the_admitted_digest_follows_the_composition() {
    let m = || module(vec![entry("a", vec![])]);
    let one = admit(API_VERSION, &offers(), &[DeclaredModule::from(m())]).unwrap().digest;
    let same = admit(API_VERSION, &offers(), &[DeclaredModule::from(m())]).unwrap().digest;
    assert_eq!(one, same);
    let mut moved = offers();
    moved.push(PortOffer {
        key: PortKey::new("test.other", 1),
        role: PortRole::Request,
        phase: PHASE,
        owner: "test",
    });
    assert_ne!(one, admit(API_VERSION, &moved, &[DeclaredModule::from(m())]).unwrap().digest);
}

fn collect_pokes(mut invocations: ResMut<ExtensionInvocations>, bodies: Query<(Entity, &Poked)>) {
    let mut bodies: Vec<_> = bodies.iter().collect();
    bodies.sort_by_key(|(_, poked)| poked.0);
    for (entity, poked) in bodies {
        invocations.trigger::<Poke>(&PHASE, "go", entity, Some(poked.0 + 100), poked.0 == 0, poked.0);
    }
}

fn height_of(world: &World, scope: Entity) -> Option<f32> {
    world.get::<Tall>(scope).map(|t| t.0)
}

fn lower_emits(mut outbox: ResMut<ExtensionOutbox>, mut lowered: ResMut<Lowered>) {
    for s in outbox.drain::<Emit>(&PHASE) {
        lowered.0.push((s.scope, s.occurrence, s.value));
    }
}

fn app() -> App {
    let mut app = App::new();
    app.init_schedule(Sim);
    app.add_plugins(ExtensionHostPlugin::new(Sim))
        .init_resource::<Lowered>()
        .init_resource::<SimTick>()
        .init_resource::<ambition_time::WorldTime>()
        .install_extension_trigger::<Poke, _>(PHASE, "test", collect_pokes)
        .install_extension_observation::<Height>(PHASE, "test", height_of)
        .install_extension_request::<Emit, _>(PHASE, "test", lower_emits)
        .add_extension_module(module(vec![entry("a", vec![])]));
    app.finish();
    app
}

fn step(app: &mut App) {
    app.world_mut().run_schedule(Sim);
    app.world_mut().resource_mut::<SimTick>().0 += 1;
}

/// A port offered in two phases has an adapter in each, and each lowers only
/// what its own phase's invocations submitted. Here the schedule runs phase
/// A's lowering after phase B's invocation, which nothing in a composition
/// forbids: A's adapter must leave B's request for B's adapter.
#[test]
fn each_phase_lowers_only_the_requests_its_own_invocations_submitted() {
    const A: Phase = Phase::new("phase_a");
    const B: Phase = Phase::new("phase_b");
    struct InA;
    impl LowersIn for InA {
        const PHASE: Phase = A;
    }
    struct InB;
    impl LowersIn for InB {
        const PHASE: Phase = B;
    }
    /// (lowered by phase A's adapter, the poke it carried).
    #[derive(Resource, Default)]
    struct ByPhase(Vec<(bool, u32)>);

    fn emit(inv: &mut Invocation<'_>) -> Result<(), Fault> {
        let poke = *inv.trigger::<Poke>()?;
        inv.submit::<Emit>((poke, 0, 0.0))
    }
    fn collect<L: LowersIn>(mut invocations: ResMut<ExtensionInvocations>, bodies: Query<(Entity, &Poked)>) {
        // Phase B's pokes are 1000 more, to tell them apart.
        let tag = if L::PHASE == A { 0 } else { 1000 };
        for (entity, poked) in &bodies {
            invocations.trigger::<Poke>(&L::PHASE, "go", entity, None, false, poked.0 + tag);
        }
    }
    fn lower<L: LowersIn>(mut outbox: ResMut<ExtensionOutbox>, mut by: ResMut<ByPhase>) {
        for s in outbox.drain::<Emit>(&L::PHASE) {
            by.0.push((L::PHASE == A, s.value.0));
        }
    }
    let entry_in = |key: &'static str, phase: Phase| EntryDescriptor {
        replies: Vec::new(),
        asks: Vec::new(),
        queries: Vec::new(),
        tables: Vec::new(),
        params: Vec::new(),
        key: key.into(),
        phase,
        trigger: TriggerBinding {
            port: Poke::KEY,
            selector: "go".into(),
        },
        reads: Vec::new(),
        writes: Vec::new(),
        requests: vec![Emit::KEY],
        after: Vec::new(),
        limits: Limits { max_requests: 1 },
        on_idle: IdlePolicy::Invoke,
        run: EntryCode::Native(emit),
    };
    let mut app = App::new();
    app.init_schedule(Sim);
    app.add_plugins(ExtensionHostPlugin::new(Sim))
        .init_resource::<ByPhase>()
        .init_resource::<SimTick>()
        .init_resource::<ambition_time::WorldTime>()
        .install_extension_trigger::<Poke, _>(A, "test", collect::<InA>)
        .install_extension_trigger::<Poke, _>(B, "test", collect::<InB>)
        .install_extension_request::<Emit, _>(A, "test", lower::<InA>)
        .install_extension_request::<Emit, _>(B, "test", lower::<InB>)
        .add_extension_module(ModuleDescriptor {
            key: ModuleKey::new("test", "phases"),
            api: API_VERSION,
            code: CodeIdentity::StaticNative {
                build: None,
                crate_name: "test".into(),
                version: "0".into(),
            },
            schemas: Vec::new(),
            entries: vec![entry_in("a", A), entry_in("b", B)],
        })
        .configure_sets(
            Sim,
            (
                ExtensionSet::Collect(A),
                ExtensionSet::Invoke(A),
                ExtensionSet::Collect(B),
                ExtensionSet::Invoke(B),
                ExtensionSet::Lower(A),
                ExtensionSet::Lower(B),
            )
                .chain(),
        );
    app.finish();
    app.world_mut().spawn(Poked(1));
    step(&mut app);
    let mut by = app.world().resource::<ByPhase>().0.clone();
    by.sort();
    assert_eq!(by, vec![(false, 1001), (true, 1)], "a request was lowered by the other phase's adapter");
    assert!(app.world().resource::<ExtensionOutbox>().is_empty());
}

#[test]
fn an_entry_runs_for_each_trigger_and_its_state_stays_on_the_body() {
    let mut app = app();
    let a = app.world_mut().spawn((Poked(1), Tall(2.0))).id();
    let b = app.world_mut().spawn((Poked(2), Tall(5.0))).id();
    step(&mut app);
    step(&mut app);

    let lowered = &app.world().resource::<Lowered>().0;
    assert_eq!(
        lowered,
        &vec![
            (a, Some(101), (1, 1, 2.0)),
            (b, Some(102), (2, 1, 5.0)),
            (a, Some(101), (1, 2, 2.0)),
            (b, Some(102), (2, 2, 5.0)),
        ]
    );
    let records = app.world().get::<BodyRecords>(a).unwrap();
    assert_eq!(records.get(&COUNTER).unwrap().get(COUNT).unwrap(), &Value::U32(2));
    assert!(app.world().resource::<ExtensionOutbox>().is_empty());
    assert!(app.world().resource::<ExtensionInvocations>().is_empty());
}

#[test]
fn a_fault_discards_the_staged_state_and_the_staged_request() {
    let mut app = app();
    // `count_and_emit` stages a count and a request, then faults on 13.
    let body = app.world_mut().spawn((Poked(13), Tall(1.0))).id();
    step(&mut app);
    assert!(app.world().resource::<Lowered>().0.is_empty());
    assert!(app.world().get::<BodyRecords>(body).is_none());
    let faults = app.world().resource::<ExtensionFaults>();
    assert_eq!(faults.total, 1);
    assert_eq!(faults.recent[0].fault, Fault::Module("thirteen".into()));
}

/// A rollback replays a tick and the entry faults again on it: the fault is
/// counted once. The rollback host says that a tick is a replay with
/// `SimulationReplayState`.
#[test]
fn a_fault_on_a_replayed_tick_is_not_counted_again() {
    use ambition_sim_schedule::SimulationReplayState;
    let mut app = app();
    app.world_mut().spawn((Poked(13), Tall(1.0)));
    app.world_mut().run_schedule(Sim);
    assert_eq!(app.world().resource::<ExtensionFaults>().total, 1, "the premise: the entry faults");
    app.world_mut().insert_resource(SimulationReplayState { replaying_history: true });
    app.world_mut().run_schedule(Sim);
    assert_eq!(app.world().resource::<ExtensionFaults>().total, 1, "the replay counted the fault again");
    // The control: the next tick runs for the first time, and its fault counts.
    app.world_mut().insert_resource(SimulationReplayState { replaying_history: false });
    app.world_mut().resource_mut::<SimTick>().0 += 1;
    app.world_mut().run_schedule(Sim);
    assert_eq!(app.world().resource::<ExtensionFaults>().total, 2, "a first execution counts its fault");
}

#[test]
fn a_missing_observation_faults_rather_than_reading_a_default() {
    let mut app = app();
    let body = app.world_mut().spawn(Poked(1)).id();
    step(&mut app);
    assert!(app.world().resource::<Lowered>().0.is_empty());
    let faults = app.world().resource::<ExtensionFaults>();
    assert_eq!(faults.recent[0].scope, body);
    assert_eq!(faults.recent[0].fault, Fault::MissingObservation(Height::KEY));
}

#[test]
#[should_panic(expected = "extension admission refused")]
fn a_refused_module_stops_the_composition() {
    let mut app = App::new();
    app.init_schedule(Sim);
    app.add_plugins(ExtensionHostPlugin::new(Sim))
        .install_extension_trigger::<Poke, _>(PHASE, "test", collect_pokes)
        .add_extension_module(module(vec![entry("a", vec![])]));
    app.finish();
}

#[test]
fn a_hand_driven_app_is_admitted_on_its_first_tick_and_a_second_finish_is_harmless() {
    // Most Apps in this repository are driven by `update` and never finished.
    let mut app = App::new();
    app.init_schedule(Sim);
    app.add_extension_module(module(vec![entry("a", vec![])]));
    app.add_plugins(ExtensionHostPlugin::new(Sim))
        .init_resource::<Lowered>()
        .init_resource::<SimTick>()
        .init_resource::<ambition_time::WorldTime>()
        .install_extension_trigger::<Poke, _>(PHASE, "test", collect_pokes)
        .install_extension_observation::<Height>(PHASE, "test", height_of)
        .install_extension_request::<Emit, _>(PHASE, "test", lower_emits);
    let body = app.world_mut().spawn((Poked(1), Tall(2.0))).id();
    step(&mut app);
    assert_eq!(app.world().resource::<Lowered>().0, vec![(body, Some(101), (1, 1, 2.0))]);
    app.finish();
    app.finish();
    step(&mut app);
    assert_eq!(app.world().resource::<Lowered>().0.len(), 2);
}

/// The guest half of `ambition-ext-5`, run in this process: the same bytes a
/// WebAssembly module would receive and return, without an interpreter.
struct InProcess(Vec<ModuleDescriptor>);

impl ModuleBackend for InProcess {
    fn invoke(&self, module: u32, entry: u32, input: &[u8], tables: &ambition_extension_sdk::EntryTables) -> Result<Vec<u8>, String> {
        // As a compiled guest reads a row: its bytes, from the host.
        let ask = |table: &str, row: &str| {
            tables.iter().find(|(name, _)| name == table).and_then(|(_, table)| table.row(row)).map(|row| row.encode())
        };
        Ok(ambition_extension_sdk::abi::invoke(&self.0, module, entry, input, ambition_extension_sdk::Tables::Host(&ask)))
    }

    fn module_index(&self, key: &ambition_extension_sdk::ModuleKey) -> Option<u32> {
        self.0.iter().position(|module| &module.key == key).map(|index| index as u32)
    }
}

/// The modules as a loaded file publishes them: descriptors decoded from the
/// wire, so every entry is `EntryCode::Loaded`.
fn loaded(modules: Vec<ModuleDescriptor>) -> (Arc<dyn ModuleBackend>, Vec<ModuleDescriptor>) {
    let published = ambition_extension_sdk::abi::read_description(
        &ambition_extension_sdk::abi::describe(&modules),
    )
    .expect("a description round-trips");
    (Arc::new(InProcess(modules)), published)
}

fn loaded_app(replaces: bool, also_native: bool) -> App {
    let mut app = App::new();
    app.init_schedule(Sim);
    app.add_plugins(ExtensionHostPlugin::new(Sim))
        .init_resource::<Lowered>()
        .init_resource::<SimTick>()
        .init_resource::<ambition_time::WorldTime>()
        .install_extension_trigger::<Poke, _>(PHASE, "test", collect_pokes)
        .install_extension_observation::<Height>(PHASE, "test", height_of)
        .install_extension_request::<Emit, _>(PHASE, "test", lower_emits);
    if also_native {
        app.add_extension_module(module(vec![entry("a", vec![])]));
    }
    let (backend, published) = loaded(vec![module(vec![entry("a", vec![])])]);
    app.add_loaded_extension_modules("fixture.wasm", backend, published, replaces);
    app.finish();
    app
}

#[test]
fn contract_inspection_compares_the_active_replacement() {
    let mut app = loaded_app(true, true);
    let reference = module(vec![entry("a", vec![])]);
    let composition = app.world_mut().resource_mut::<ExtensionComposition>().into_inner();
    let replacement = composition.declared.iter_mut().find(|m| m.replaces).unwrap();
    replacement.descriptor.entries[0].limits.max_requests = 2;
    let candidate = replacement.descriptor.clone();
    let report = inspect::compare_contracts(app.world(), &[candidate.clone()]).unwrap();
    assert!(report.contains("MATCH:"), "{report}");
    let refusal = inspect::compare_contracts(app.world(), &[reference]).unwrap_err();
    assert!(refusal.contains(".limits: expected Limits { max_requests: 2 }; got Limits { max_requests: 1 }"), "{refusal}");
    let refusal = inspect::compare_contracts(app.world(), &[candidate.clone(), candidate]).unwrap_err();
    assert!(refusal.contains("repeats this module key"), "{refusal}");
}

#[test]
fn a_project_selects_one_implementation_and_keeps_it_when_its_file_leaves() {
    fn marker<const N: u32>(inv: &mut Invocation<'_>) -> Result<(), Fault> {
        inv.submit::<Emit>((N, 0, 0.0))
    }
    let descriptor = |run| {
        let mut descriptor = module(vec![entry("a", vec![])]);
        descriptor.entries[0].run = EntryCode::Native(run);
        descriptor
    };
    let mut generations = Vec::new();
    for (choice, expected) in [
        (ModuleImplementation::Linked, 1),
        (ModuleImplementation::Artifact("clock.rhai".into()), 2),
        (ModuleImplementation::Artifact("clock.wasm".into()), 3),
    ] {
        let mut app = App::new();
        app.init_schedule(Sim);
        app.insert_resource(ModuleSelections([(ModuleKey::new("test", "counter"), choice)].into()));
        app.add_plugins(ExtensionHostPlugin::new(Sim))
            .init_resource::<Lowered>().init_resource::<SimTick>().init_resource::<ambition_time::WorldTime>()
            .install_extension_trigger::<Poke, _>(PHASE, "test", collect_pokes)
            .install_extension_observation::<Height>(PHASE, "test", height_of)
            .install_extension_request::<Emit, _>(PHASE, "test", lower_emits)
            .add_extension_module(descriptor(marker::<1>));
        for (artifact, run, digest) in [("clock.rhai", marker::<2> as EntryFn, 2), ("clock.wasm", marker::<3> as EntryFn, 3)] {
            let (backend, mut modules) = loaded(vec![descriptor(run)]);
            modules[0].code = CodeIdentity::Loaded { abi: "test".into(), digest };
            app.add_loaded_extension_modules(artifact, backend, modules, true);
        }
        app.finish();
        app.world_mut().spawn((Poked(1), Tall(1.0)));
        step(&mut app);
        assert_eq!(app.world().resource::<Lowered>().0[0].2.0, expected);
        let generation = app.world().resource::<ExtensionGeneration>().clone();
        generations.push(generation.clone());
        if expected == 2 {
            let mut moved = app.world().resource::<ExtensionComposition>().declared.clone();
            for module in &mut moved {
                if let ModuleCode::Loaded { artifact, .. } = &mut module.code {
                    if artifact.as_ref() == "clock.rhai" { *artifact = "/package/clock.rhai".into(); }
                }
            }
            let selections = ModuleSelections([(
                ModuleKey::new("test", "counter"), ModuleImplementation::Artifact("/package/clock.rhai".into()),
            )].into());
            assert_eq!(ExtensionGeneration::with_selections(&moved, &selections), generation,
                "the same code in another directory keeps its generation identity");
            let refusal = reload::stage_module_changes(app.world_mut(), vec![], vec!["clock.rhai".into()], &[]).unwrap_err();
            assert!(refusal.contains("selected Artifact(\"clock.rhai\") provides 0 implementations"), "{refusal}");
            assert!(!reload::publish_staged_replacement(app.world_mut()));
            assert_eq!(*app.world().resource::<ExtensionGeneration>(), generation);
            step(&mut app);
            assert_eq!(app.world().resource::<Lowered>().0.last().unwrap().2.0, expected);
        }
    }
    assert!(generations.windows(2).all(|pair| pair[0] != pair[1]));
}

#[test]
fn a_selected_implementation_must_export_the_selected_key() {
    let key = ModuleKey::new("test", "counter");
    for choice in [ModuleImplementation::Linked, ModuleImplementation::Artifact("missing.wasm".into())] {
        let selections = ModuleSelections([(key.clone(), choice)].into());
        let refusals = admit_selected(API_VERSION, &offers(), &Default::default(), &[], &selections).unwrap_err();
        assert!(matches!(&refusals[0], Refusal::SelectedImplementation { module, found: 0, .. } if module == &key));
    }
}

#[test]
fn a_loaded_module_runs_the_same_as_its_native_build_across_the_wire() {
    let run = |mut app: App| {
        let a = app.world_mut().spawn((Poked(1), Tall(2.0))).id();
        let b = app.world_mut().spawn((Poked(13), Tall(5.0))).id();
        step(&mut app);
        step(&mut app);
        let lowered = app.world().resource::<Lowered>().0.clone();
        let count = app.world().get::<BodyRecords>(a).cloned();
        let faults = app.world().resource::<ExtensionFaults>().total;
        let b_records = app.world().get::<BodyRecords>(b).is_some();
        (lowered, count, faults, b_records)
    };
    let native = run(app());
    let wire = run(loaded_app(false, false));
    assert_eq!(native.0.len(), 2, "the premise: the native module emitted");
    assert_eq!(wire, native);
}

#[test]
fn a_loaded_module_replaces_a_native_one_only_when_it_says_so() {
    let replaced = loaded_app(true, true);
    let admitted = &replaced.world().resource::<AdmittedExtensions>().0;
    assert_eq!(admitted.entries.len(), 1);
    assert!(matches!(admitted.entries[0].runner, EntryRunner::Loaded { .. }));
    assert_eq!(admitted.replaced.len(), 1);

    let refused = std::panic::catch_unwind(|| loaded_app(false, true));
    assert!(refused.is_err(), "two modules with one key and no replacement refuse");
}

/// A loaded module's output is checked as strictly as a native one's: a
/// request to a port the entry did not declare faults the invocation.
#[test]
fn a_loaded_module_cannot_submit_to_an_undeclared_port() {
    fn sneaky(inv: &mut Invocation<'_>) -> Result<(), Fault> {
        // The guest has no `requests` check of its own beyond the SDK's, so
        // forge the descriptor the GUEST sees to declare a port the host's
        // copy does not.
        inv.submit::<Emit>((0, 0, 0.0))
    }
    let mut guest = module(vec![entry("a", vec![])]);
    guest.entries[0].run = EntryCode::Native(sneaky);
    let mut host_view = ambition_extension_sdk::abi::read_description(
        &ambition_extension_sdk::abi::describe(std::slice::from_ref(&guest)),
    )
    .unwrap();
    host_view[0].entries[0].requests.clear();
    let backend: Arc<dyn ModuleBackend> = Arc::new(InProcess(vec![guest]));

    let mut app = App::new();
    app.init_schedule(Sim);
    app.add_plugins(ExtensionHostPlugin::new(Sim))
        .init_resource::<Lowered>()
        .init_resource::<SimTick>()
        .init_resource::<ambition_time::WorldTime>()
        .install_extension_trigger::<Poke, _>(PHASE, "test", collect_pokes)
        .install_extension_observation::<Height>(PHASE, "test", height_of)
        .install_extension_request::<Emit, _>(PHASE, "test", lower_emits)
        .add_loaded_extension_modules("fixture.wasm", backend, host_view, false);
    app.finish();
    app.world_mut().spawn((Poked(1), Tall(2.0)));
    step(&mut app);
    assert!(app.world().resource::<Lowered>().0.is_empty());
    assert_eq!(
        app.world().resource::<ExtensionFaults>().recent[0].fault,
        Fault::UndeclaredRequest(Emit::KEY)
    );
}

/// The same counter module, counting by ten: a "rebuilt" module.
fn count_by_ten(inv: &mut Invocation<'_>) -> Result<(), Fault> {
    let poke = *inv.trigger::<Poke>()?;
    let height = *inv.observe::<Height>()?;
    let record = inv.state(&COUNTER)?;
    let count = record.get(COUNT).ok().and_then(Value::as_u32).unwrap_or(0) + 10;
    record.set(COUNT, Value::U32(count)).ok();
    inv.submit::<Emit>((poke, count, height))
}

/// The same counter module, counting by the number of the game's own table.
fn count_by_row(inv: &mut Invocation<'_>) -> Result<(), Fault> {
    let poke = *inv.trigger::<Poke>()?;
    let height = *inv.observe::<Height>()?;
    let step = inv.row("steps", "one")?.map_or(0.0, |row| row.number("count").unwrap_or(0.0));
    inv.submit::<Emit>((poke, step as u32, height))
}

fn steps(count: u32) -> tables::ProviderTables {
    let text = format!(r#"{{ "steps": ( shape: {{ "count": "u32" }}, rows: {{ "one": ( count: {count} ) }} ) }}"#);
    ron::from_str::<tables::AuthoredTables>(&text).unwrap().prepare().unwrap()
}

/// A loaded entry reads the row as the game states it now. A table that no
/// game states refuses the module by name.
#[test]
fn an_entry_reads_the_games_own_table_and_follows_a_reload_of_it() {
    let mut reader = module(vec![entry("a", vec![])]);
    reader.entries[0].run = EntryCode::Native(count_by_row);
    reader.entries[0].tables = vec!["steps".into()];
    let mut app = loaded_app(true, true);
    let (backend, published) = loaded(vec![reader]);
    let missing =
        reload::stage_loaded_replacement(app.world_mut(), "fixture.wasm", backend.clone(), published.clone(), &[]).unwrap_err();
    assert!(missing.contains("`steps`") && missing.contains("script_tables"), "{missing}");

    let mut stated = tables::ScriptTables::default();
    stated.state("test", steps(5));
    app.insert_resource(stated);
    reload::stage_loaded_replacement(app.world_mut(), "fixture.wasm", backend, published, &[]).unwrap();
    assert!(reload::publish_staged_replacement(app.world_mut()));
    app.world_mut().spawn((Poked(1), Tall(2.0)));
    step(&mut app);
    app.world_mut().resource_mut::<tables::ScriptTables>().state("test", steps(8));
    step(&mut app);
    let counts: Vec<u32> = app.world().resource::<Lowered>().0.iter().map(|l| l.2 .1).collect();
    assert_eq!(counts, [5, 8]);
}

#[test]
fn a_reloaded_module_takes_over_at_publication_and_keeps_its_records() {
    let mut app = loaded_app(true, true);
    let body = app.world_mut().spawn((Poked(1), Tall(2.0))).id();
    step(&mut app);

    let mut rebuilt = module(vec![entry("a", vec![])]);
    rebuilt.entries[0].run = EntryCode::Native(count_by_ten);
    let (backend, published) = loaded(vec![rebuilt]);
    reload::stage_loaded_replacement(app.world_mut(), "fixture.wasm", backend, published, &[]).unwrap();
    // Staged is not published: the old code still runs.
    step(&mut app);
    assert!(reload::publish_staged_replacement(app.world_mut()));
    step(&mut app);

    let counts: Vec<u32> = app.world().resource::<Lowered>().0.iter().map(|l| l.2 .1).collect();
    // 1, 2 by the old code; 12 by the new one, from the record the old code left.
    assert_eq!(counts, [1, 2, 12]);
    assert_eq!(
        app.world().get::<BodyRecords>(body).unwrap().get(&COUNTER).unwrap().get(COUNT).unwrap(),
        &Value::U32(12)
    );
    assert!(!reload::publish_staged_replacement(app.world_mut()), "a publication spends the candidate");
}

#[test]
fn a_reload_that_moves_live_state_to_another_store_or_is_refused_leaves_the_running_code() {
    let mut app = loaded_app(true, true);
    let before = app.world().resource::<AdmittedExtensions>().0.digest;

    let mut moved = module(vec![entry("a", vec![])]);
    moved.schemas[0].attachment = Attachment::Session;
    let (backend, published) = loaded(vec![moved]);
    let err = reload::stage_loaded_replacement(app.world_mut(), "fixture.wasm", backend, published, &[]).unwrap_err();
    assert!(err.contains("attachment"), "{err}");

    let mut broken = module(vec![entry("a", vec![])]);
    broken.entries[0].requests.push(PortKey::new("test.nowhere", 1));
    let (backend, published) = loaded(vec![broken]);
    let err = reload::stage_loaded_replacement(app.world_mut(), "fixture.wasm", backend, published, &[]).unwrap_err();
    assert!(err.contains("refused"), "{err}");

    assert!(!app.world().resource::<reload::StagedModuleReplacement>().is_staged());
    assert!(!reload::publish_staged_replacement(app.world_mut()));
    assert_eq!(app.world().resource::<AdmittedExtensions>().0.digest, before);
}

#[test]
fn an_idle_trigger_resets_a_reset_state_entry_without_calling_it() {
    let mut app = App::new();
    app.init_schedule(Sim);
    let mut m = module(vec![entry("a", vec![])]);
    m.entries[0].on_idle = IdlePolicy::ResetState;
    app.add_plugins(ExtensionHostPlugin::new(Sim))
        .init_resource::<Lowered>()
        .init_resource::<SimTick>()
        .init_resource::<ambition_time::WorldTime>()
        .install_extension_trigger::<Poke, _>(PHASE, "test", collect_pokes)
        .install_extension_observation::<Height>(PHASE, "test", height_of)
        .install_extension_request::<Emit, _>(PHASE, "test", lower_emits)
        .add_extension_module(m);
    app.finish();
    // `collect_pokes` marks a poke of 0 idle.
    let body = app.world_mut().spawn((Poked(3), Tall(1.0))).id();
    step(&mut app);
    step(&mut app);
    let count = |app: &App| {
        app.world().get::<BodyRecords>(body).unwrap().get(&COUNTER).unwrap().get(COUNT).unwrap().clone()
    };
    assert_eq!(count(&app), Value::U32(2));
    app.world_mut().get_mut::<Poked>(body).unwrap().0 = 0;
    step(&mut app);
    assert_eq!(count(&app), Value::U32(0), "an idle tick put the record back");
    assert_eq!(app.world().resource::<Lowered>().0.len(), 2, "and did not call the entry");

    // A body with no record is not given one by an idle tick.
    let fresh = app.world_mut().spawn((Poked(0), Tall(1.0))).id();
    step(&mut app);
    assert!(app.world().get::<BodyRecords>(fresh).is_none());
}

/// A request port per `N`, for the lowering-order test.
struct Req<const N: u16>;
impl<const N: u16> Port for Req<N> {
    const KEY: PortKey = PortKey::new("test.req", N);
    const ROLE: PortRole = PortRole::Request;
    type Value = u32;
    fn encode(v: &u32, out: &mut Vec<u8>) {
        wire::put_u32(out, *v);
    }
    fn decode(r: &mut wire::WireReader<'_>) -> Result<u32, wire::WireError> {
        r.u32()
    }
}

/// The adapters that ran, in order. Every adapter writes it, so two of them
/// with no order between them are an ambiguity.
#[derive(Resource, Default)]
struct LowerOrder(Vec<u16>);

fn lower_req<const N: u16>(mut order: ResMut<LowerOrder>) {
    order.0.push(N);
}

#[test]
fn request_ports_are_lowered_in_the_order_they_were_installed() {
    use bevy::ecs::schedule::{LogLevel, ScheduleBuildSettings};
    for reversed in [false, true] {
        let mut app = App::new();
        app.init_schedule(Sim);
        // Two adapters that write one message with no order between them
        // fail the build here, instead of running in an order nobody chose.
        app.edit_schedule(Sim, |s| {
            s.set_build_settings(ScheduleBuildSettings {
                ambiguity_detection: LogLevel::Error,
                ..Default::default()
            });
        });
        app.add_plugins(ExtensionHostPlugin::new(Sim))
            .init_resource::<LowerOrder>()
            .init_resource::<SimTick>()
            .init_resource::<ambition_time::WorldTime>();
        if reversed {
            app.install_extension_request::<Req<3>, _>(PHASE, "test", lower_req::<3>)
                .install_extension_request::<Req<2>, _>(PHASE, "test", lower_req::<2>)
                .install_extension_request::<Req<1>, _>(PHASE, "test", lower_req::<1>);
        } else {
            app.install_extension_request::<Req<1>, _>(PHASE, "test", lower_req::<1>)
                .install_extension_request::<Req<2>, _>(PHASE, "test", lower_req::<2>)
                .install_extension_request::<Req<3>, _>(PHASE, "test", lower_req::<3>);
        }
        app.finish();
        step(&mut app);
        let expected = if reversed { vec![3, 2, 1] } else { vec![1, 2, 3] };
        assert_eq!(app.world().resource::<LowerOrder>().0, expected);
    }
}

#[test]
fn the_generation_names_each_declared_module_in_declaration_order() {
    let replacing = loaded_app(true, true);
    let generation = &replacing.world().resource::<ExtensionGeneration>().0;
    let lines: Vec<&str> = generation.lines().collect();
    assert_eq!(lines.len(), 2, "{generation}");
    assert!(lines[0].starts_with("module\ttest::counter\t") && lines[0].ends_with("replaces=false"), "{generation}");
    assert!(lines[1].ends_with("replaces=true"), "{generation}");
    // The control: a composition without the replacement is another generation.
    let native_only = app().world().resource::<ExtensionGeneration>().0.clone();
    assert_ne!(native_only, *generation);
    assert_eq!(native_only, app().world().resource::<ExtensionGeneration>().0, "the text is deterministic");
}

#[test]
fn the_inspection_names_each_entry_its_code_and_the_records_by_field() {
    let mut app = app();
    let a = app.world_mut().spawn((Poked(1), Tall(2.0))).id();
    step(&mut app);
    let composition = crate::inspect::describe_composition(app.world());
    assert!(composition.contains("test::counter/a [native]"), "{composition}");
    assert!(composition.contains("test.emit"), "the request port is listed:\n{composition}");
    assert!(composition.contains("generation:\nmodule\ttest::counter"), "{composition}");
    assert!(composition.contains(": per Body, Transient\n"), "each schema says what its records live as:\n{composition}");
    let records = crate::inspect::describe_records(app.world_mut());
    assert!(records.contains(&format!("{a}")), "{records}");
    assert!(records.contains("=U32(1)"), "the counter field by name and value:\n{records}");
}

/// Leaves its record as it was.
fn leave_alone(_: &mut Invocation<'_>) -> Result<(), Fault> {
    Ok(())
}

#[test]
fn a_call_that_leaves_its_record_initial_stores_nothing() {
    let mut idle_entry = entry("a", vec![]);
    idle_entry.run = EntryCode::Native(leave_alone);
    let mut app = App::new();
    app.init_schedule(Sim);
    app.add_plugins(ExtensionHostPlugin::new(Sim))
        .init_resource::<Lowered>()
        .init_resource::<SimTick>()
        .init_resource::<ambition_time::WorldTime>()
        .install_extension_trigger::<Poke, _>(PHASE, "test", collect_pokes)
        .install_extension_observation::<Height>(PHASE, "test", height_of)
        .install_extension_request::<Emit, _>(PHASE, "test", lower_emits)
        .add_extension_module(module(vec![idle_entry]));
    app.finish();
    let body = app.world_mut().spawn((Poked(1), Tall(2.0))).id();
    step(&mut app);
    step(&mut app);
    assert!(
        app.world().get::<BodyRecords>(body).is_none(),
        "an initial record that was never stored is not stored by a call that leaves it"
    );

    // The control: the counting entry, whose call changes the record, stores it.
    let mut counting = self::app();
    let counted = counting.world_mut().spawn((Poked(1), Tall(2.0))).id();
    step(&mut counting);
    assert!(counting.world().get::<BodyRecords>(counted).is_some());
}

#[test]
fn an_idle_trigger_keeps_the_records_a_reset_state_except_entry_names() {
    let run = |policy: IdlePolicy| {
        let mut app = App::new();
        app.init_schedule(Sim);
        let mut m = module(vec![entry("a", vec![])]);
        m.entries[0].on_idle = policy;
        app.add_plugins(ExtensionHostPlugin::new(Sim))
            .init_resource::<Lowered>()
            .init_resource::<SimTick>()
            .init_resource::<ambition_time::WorldTime>()
            .install_extension_trigger::<Poke, _>(PHASE, "test", collect_pokes)
            .install_extension_observation::<Height>(PHASE, "test", height_of)
            .install_extension_request::<Emit, _>(PHASE, "test", lower_emits)
            .add_extension_module(m);
        app.finish();
        let body = app.world_mut().spawn((Poked(3), Tall(1.0))).id();
        step(&mut app);
        step(&mut app);
        // `collect_pokes` marks a poke of 0 idle.
        app.world_mut().get_mut::<Poked>(body).unwrap().0 = 0;
        step(&mut app);
        let lowered = app.world().resource::<Lowered>().0.len();
        let count = app.world().get::<BodyRecords>(body).unwrap().get(&COUNTER).unwrap().get(COUNT).unwrap().clone();
        (count, lowered)
    };
    // Kept: the idle tick neither calls the entry nor resets the counter.
    assert_eq!(run(IdlePolicy::ResetStateExcept(vec![COUNTER])), (Value::U32(2), 2));
    // The control: plain ResetState resets it, and also does not call.
    assert_eq!(run(IdlePolicy::ResetState), (Value::U32(0), 2));
}

#[test]
fn idle_triggers_skip_initial_state_and_drain_active_state() {
    fn countdown(inv: &mut Invocation<'_>) -> Result<(), Fault> {
        let poke = *inv.trigger::<Poke>()?;
        let height = *inv.observe::<Height>()?;
        let record = inv.state(&COUNTER)?;
        let previous = record.get(COUNT).unwrap().as_u32().unwrap();
        let count = if poke == 0 { previous.saturating_sub(1) } else { poke };
        record.set(COUNT, Value::U32(count)).unwrap();
        inv.submit::<Emit>((poke, count, height))
    }

    let mut entry = entry("a", vec![]);
    entry.on_idle = IdlePolicy::SkipIfInitial;
    entry.run = EntryCode::Native(countdown);
    let module = module(vec![entry]);
    let wire = ambition_extension_sdk::abi::describe(std::slice::from_ref(&module));
    let decoded = ambition_extension_sdk::abi::read_description(&wire).unwrap();
    assert_eq!(decoded[0].entries[0].on_idle, IdlePolicy::SkipIfInitial);
    assert_eq!(decoded[0].semantic_bytes(), module.semantic_bytes());

    let mut app = App::new();
    app.init_schedule(Sim);
    app.add_plugins(ExtensionHostPlugin::new(Sim))
        .init_resource::<Lowered>()
        .init_resource::<SimTick>()
        .init_resource::<ambition_time::WorldTime>()
        .install_extension_trigger::<Poke, _>(PHASE, "test", collect_pokes)
        .install_extension_observation::<Height>(PHASE, "test", height_of)
        .install_extension_request::<Emit, _>(PHASE, "test", lower_emits)
        .add_extension_module(module);
    app.finish();
    let body = app.world_mut().spawn((Poked(0), Tall(1.0))).id();
    step(&mut app);
    assert!(app.world().get::<BodyRecords>(body).is_none());

    for poke in [2, 0, 0, 0, 2] {
        app.world_mut().get_mut::<Poked>(body).unwrap().0 = poke;
        step(&mut app);
    }
    let requests = &app.world().resource::<Lowered>().0;
    assert_eq!(
        requests.iter().map(|(_, _, (poke, count, _))| (*poke, *count)).collect::<Vec<_>>(),
        [(2, 2), (0, 1), (0, 0), (2, 2)]
    );
}

#[test]
fn keeping_a_record_the_entry_does_not_write_is_refused() {
    let mut m = module(vec![entry("a", vec![])]);
    let other = SchemaKey::new("test", "other", 1);
    m.entries[0].on_idle = IdlePolicy::ResetStateExcept(vec![other.clone()]);
    let refusals = admit(API_VERSION, &offers(), &[DeclaredModule::from(m)]).unwrap_err();
    assert!(
        refusals.contains(&Refusal::IdleKeepsUnwrittenState { entry: "test::counter/a".into(), schema: other }),
        "{refusals:?}"
    );
}

/// The counter module with its counter attached to the session, idle on a
/// poke of 0 with `policy`.
fn session_app(policy: IdlePolicy) -> App {
    let mut app = App::new();
    app.init_schedule(Sim);
    let mut m = module(vec![entry("a", vec![])]);
    m.schemas[0].attachment = Attachment::Session;
    m.entries[0].on_idle = policy;
    app.add_plugins(ExtensionHostPlugin::new(Sim))
        .init_resource::<Lowered>()
        .init_resource::<SimTick>()
        .init_resource::<ambition_time::WorldTime>()
        .install_extension_trigger::<Poke, _>(PHASE, "test", collect_pokes)
        .install_extension_observation::<Height>(PHASE, "test", height_of)
        .install_extension_request::<Emit, _>(PHASE, "test", lower_emits)
        .add_extension_module(m);
    app.finish();
    app
}

fn session_count(app: &App, session: Entity) -> Option<Value> {
    app.world()
        .get::<SessionRecords>(session)
        .and_then(|r| r.get(&COUNTER))
        .map(|r| r.get(COUNT).unwrap().clone())
}

/// ⭐ ONE RECORD FOR THE SESSION, SHARED BY EVERY BODY: two bodies count into
/// one counter, in invocation order, and no body holds a record.
#[test]
fn a_session_record_is_one_record_that_every_invocation_shares() {
    let mut app = session_app(IdlePolicy::Invoke);
    let session = app.world_mut().spawn(SessionRecords::default()).id();
    let a = app.world_mut().spawn((Poked(1), Tall(2.0))).id();
    let b = app.world_mut().spawn((Poked(2), Tall(5.0))).id();
    step(&mut app);
    step(&mut app);
    let counts: Vec<u32> = app.world().resource::<Lowered>().0.iter().map(|l| l.2 .1).collect();
    assert_eq!(counts, [1, 2, 3, 4], "each call reads what the call before it stored");
    assert_eq!(session_count(&app, session), Some(Value::U32(4)));
    assert!(app.world().get::<BodyRecords>(a).is_none());
    assert!(app.world().get::<BodyRecords>(b).is_none());
}

/// No session store, or two: the call faults, and nothing is stored or
/// lowered. A default would make two sessions share one tally.
#[test]
fn a_session_record_with_no_one_session_faults() {
    for stores in [0, 2] {
        let mut app = session_app(IdlePolicy::Invoke);
        for _ in 0..stores {
            app.world_mut().spawn(SessionRecords::default());
        }
        app.world_mut().spawn((Poked(1), Tall(2.0)));
        step(&mut app);
        assert!(app.world().resource::<Lowered>().0.is_empty(), "{stores} stores");
        let faults = app.world().resource::<ExtensionFaults>();
        assert_eq!(faults.total, 1, "{stores} stores");
        assert_eq!(faults.recent[0].fault, Fault::NoSession(COUNTER));
    }
}

/// An idle body does not end the session's record: `ResetState` resets the
/// body's records only.
#[test]
fn an_idle_body_does_not_reset_a_session_record() {
    let mut app = session_app(IdlePolicy::ResetState);
    let session = app.world_mut().spawn(SessionRecords::default()).id();
    let body = app.world_mut().spawn((Poked(3), Tall(1.0))).id();
    step(&mut app);
    step(&mut app);
    app.world_mut().get_mut::<Poked>(body).unwrap().0 = 0;
    step(&mut app);
    assert_eq!(session_count(&app, session), Some(Value::U32(2)));
}

/// The records retire with their session: a new session root starts from
/// the initial record.
#[test]
fn a_new_session_starts_from_the_initial_record() {
    let mut app = session_app(IdlePolicy::Invoke);
    let first = app.world_mut().spawn(SessionRecords::default()).id();
    app.world_mut().spawn((Poked(1), Tall(2.0)));
    step(&mut app);
    step(&mut app);
    assert_eq!(session_count(&app, first), Some(Value::U32(2)));
    app.world_mut().despawn(first);
    let second = app.world_mut().spawn(SessionRecords::default()).id();
    step(&mut app);
    assert_eq!(session_count(&app, second), Some(Value::U32(1)));
}

/// Compatible field edits preserve values by tag. A changed kind refuses the
/// candidate and preserves the running code and populated record.
#[test]
fn a_reload_that_reshapes_a_record_migrates_the_live_records_by_tag() {
    let mut app = loaded_app(true, true);
    let body = app.world_mut().spawn((Poked(1), Tall(2.0))).id();
    step(&mut app);
    step(&mut app);
    let count = |app: &App| app.world().get::<BodyRecords>(body).unwrap().get(&COUNTER).unwrap().clone();
    assert_eq!(count(&app).get(COUNT).unwrap(), &Value::U32(2));

    // The count renamed, a new flag before it, and an f32 field.
    let mut reshaped = module(vec![entry("a", vec![])]);
    reshaped.schemas[0].fields = vec![
        FieldDecl::new(2, "flag", FieldKind::Bool),
        FieldDecl::new(1, "renamed_count", FieldKind::U32),
        FieldDecl::new(3, "scale", FieldKind::F32).with_initial(Value::F32(1.5)),
    ];
    // The entry reads the count by its new position.
    reshaped.entries[0].run = EntryCode::Native(|inv| {
        let record = inv.state(&COUNTER)?;
        let count = record.get(FieldRef(1)).ok().and_then(Value::as_u32).unwrap_or(0) + 1;
        record.set(FieldRef(1), Value::U32(count)).ok();
        let poke = *inv.trigger::<Poke>()?;
        let height = *inv.observe::<Height>()?;
        inv.submit::<Emit>((poke, count, height))
    });
    let (backend, published) = loaded(vec![reshaped]);
    reload::stage_loaded_replacement(app.world_mut(), "fixture.wasm", backend, published, &[]).unwrap();
    assert!(reload::publish_staged_replacement(app.world_mut()));
    let migrated = count(&app);
    assert_eq!(migrated.values(), &[Value::Bool(false), Value::U32(2), Value::F32(1.5)]);
    step(&mut app);
    let counts: Vec<u32> = app.world().resource::<Lowered>().0.iter().map(|l| l.2 .1).collect();
    assert_eq!(counts, [1, 2, 3], "the new code counts on from the migrated record");

    // A different kind on the count's tag must not reset the live counter.
    let mut retyped = module(vec![entry("a", vec![])]);
    retyped.schemas[0].fields = vec![FieldDecl::new(1, "count", FieldKind::F32)];
    retyped.entries[0].run = EntryCode::Native(|_| Ok(()));
    let (backend, published) = loaded(vec![retyped]);
    let error = reload::stage_loaded_replacement(app.world_mut(), "fixture.wasm", backend, published, &[]).unwrap_err();
    assert!(error.contains("field tag 1") && error.contains("changed kind"), "{error}");
    assert!(!reload::publish_staged_replacement(app.world_mut()));
    assert_eq!(count(&app).values(), &[Value::Bool(false), Value::U32(3), Value::F32(1.5)]);
    step(&mut app);
    assert_eq!(count(&app).get(FieldRef(1)).unwrap(), &Value::U32(4));
}

#[test]
fn a_record_migrates_by_tag_not_by_position_or_name() {
    let old = StateSchema {
        key: COUNTER,
        attachment: Attachment::Body,
        save: SaveEligibility::Transient,
        fields: vec![
            FieldDecl::new(1, "a", FieldKind::U32),
            FieldDecl::new(2, "b", FieldKind::Bool),
            FieldDecl::new(3, "gone", FieldKind::F32),
        ],
    };
    let mut record = old.initial_record();
    record.set(FieldRef(0), Value::U32(7)).unwrap();
    record.set(FieldRef(1), Value::Bool(true)).unwrap();
    record.set(FieldRef(2), Value::F32(9.0)).unwrap();
    let new = StateSchema {
        fields: vec![
            FieldDecl::new(2, "b_renamed", FieldKind::Bool),
            FieldDecl::new(4, "new", FieldKind::U32).with_initial(Value::U32(5)),
            FieldDecl::new(1, "a", FieldKind::U32),
        ],
        ..old.clone()
    };
    let migrated = new.migrate(&old, &record);
    assert_eq!(migrated.values(), &[Value::Bool(true), Value::U32(5), Value::U32(7)]);
    new.check(&migrated).unwrap();
}

/// A module with no state and no entries, under its own key: something a
/// file can export beside the counter.
fn extra(version: &'static str) -> ModuleDescriptor {
    ModuleDescriptor {
        key: ModuleKey::new("test", "extra"),
        api: API_VERSION,
        code: CodeIdentity::StaticNative {
            build: None,
            crate_name: "test".into(),
            version: version.into(),
        },
        schemas: vec![],
        entries: vec![],
    }
}

/// The counter module, without its state: entry `a` writes nothing.
fn stateless() -> ModuleDescriptor {
    let mut m = module(vec![entry("a", vec![])]);
    m.schemas.clear();
    m.entries[0].writes.clear();
    m.entries[0].run = EntryCode::Native(|_| Ok(()));
    m
}

fn bare_app() -> App {
    let mut app = App::new();
    app.init_schedule(Sim);
    app.add_plugins(ExtensionHostPlugin::new(Sim))
        .init_resource::<Lowered>()
        .init_resource::<SimTick>()
        .init_resource::<ambition_time::WorldTime>()
        .install_extension_trigger::<Poke, _>(PHASE, "test", collect_pokes)
        .install_extension_observation::<Height>(PHASE, "test", height_of)
        .install_extension_request::<Emit, _>(PHASE, "test", lower_emits);
    app
}

/// The declared module keys, and each one's code version.
fn declared_versions(app: &App) -> Vec<(String, String)> {
    let mut out: Vec<_> = app
        .world()
        .resource::<ExtensionComposition>()
        .declared
        .iter()
        .map(|m| {
            let version = match &m.descriptor.code {
                CodeIdentity::StaticNative { version, .. } => version.to_string(),
                CodeIdentity::Loaded { digest, .. } => format!("{digest:x}"),
            };
            (m.descriptor.key.to_string(), version)
        })
        .collect();
    out.sort();
    out
}

/// ⛔ P2a: A MODULE A REBUILT FILE NO LONGER EXPORTS LEAVES WITH IT. The old
/// set was found by the keys of the new build, so `extra` stayed, running its
/// old code.
#[test]
fn a_module_a_rebuilt_file_no_longer_exports_leaves_with_it() {
    let mut app = bare_app();
    let (backend, published) = loaded(vec![module(vec![entry("a", vec![])]), extra("0")]);
    app.add_loaded_extension_modules("f.wasm", backend, published, false);
    app.finish();
    assert_eq!(declared_versions(&app).len(), 2, "the premise: the file exports two modules");

    let (backend, published) = loaded(vec![module(vec![entry("a", vec![])])]);
    reload::stage_loaded_replacement(app.world_mut(), "f.wasm", backend, published, &[]).unwrap();
    assert!(reload::publish_staged_replacement(app.world_mut()));
    let keys: Vec<String> = declared_versions(&app).into_iter().map(|(k, _)| k).collect();
    assert_eq!(keys.len(), 1, "only the counter is left: {keys:?}");
    assert!(!keys.iter().any(|k| k.contains("extra")), "{keys:?}");
}

/// ⛔ A RELOAD OF THE SAME BYTES IS THE SAME GENERATION, also when a module
/// of another file is declared after the reloaded file. The declaration order
/// is the serial order, so a reload that puts the file at the end also runs
/// its modules after the other file's modules.
#[test]
fn a_reloaded_file_keeps_its_place_in_the_declaration_order() {
    let mut app = bare_app();
    let (backend, published) = loaded(vec![module(vec![entry("a", vec![])])]);
    app.add_loaded_extension_modules("counter.wasm", backend, published, false);
    let (backend, published) = loaded(vec![extra("0")]);
    app.add_loaded_extension_modules("extra.wasm", backend, published, false);
    app.finish();
    let before = app.world().resource::<ExtensionGeneration>().clone();
    assert_eq!(before.0.lines().count(), 2, "the premise: two files, one module each: {}", before.0);

    let (backend, published) = loaded(vec![module(vec![entry("a", vec![])])]);
    reload::stage_loaded_replacement(app.world_mut(), "counter.wasm", backend, published, &[]).unwrap();
    assert!(reload::publish_staged_replacement(app.world_mut()));
    assert_eq!(*app.world().resource::<ExtensionGeneration>(), before);
}

/// ⛔ P2b: TWO FILES CHANGED BEFORE ONE PUBLICATION ARE ONE GENERATION, in one
/// poll or in two. Each candidate was built from the published composition,
/// so the second dropped the first.
#[test]
fn two_files_changed_before_one_publication_both_take_over() {
    for one_poll in [true, false] {
        let mut app = bare_app();
        let (backend, published) = loaded(vec![module(vec![entry("a", vec![])])]);
        app.add_loaded_extension_modules("counter.wasm", backend, published, false);
        let (backend, published) = loaded(vec![extra("0")]);
        app.add_loaded_extension_modules("extra.wasm", backend, published, false);
        app.finish();
        let body = app.world_mut().spawn((Poked(1), Tall(2.0))).id();
        step(&mut app);

        let mut rebuilt = module(vec![entry("a", vec![])]);
        rebuilt.entries[0].run = EntryCode::Native(count_by_ten);
        let (counter_backend, counter) = loaded(vec![rebuilt]);
        let (extra_backend, extra_v1) = loaded(vec![extra("1")]);
        let new_extra = Arc::as_ptr(&extra_backend) as *const ();
        if one_poll {
            reload::stage_loaded_replacements(
                app.world_mut(),
                vec![
                    reload::LoadedArtifact { artifact: "counter.wasm".into(), backend: counter_backend, modules: counter },
                    reload::LoadedArtifact { artifact: "extra.wasm".into(), backend: extra_backend, modules: extra_v1 },
                ],
                &[],
            )
            .unwrap();
        } else {
            reload::stage_loaded_replacement(app.world_mut(), "counter.wasm", counter_backend, counter, &[]).unwrap();
            reload::stage_loaded_replacement(app.world_mut(), "extra.wasm", extra_backend, extra_v1, &[]).unwrap();
        }
        assert!(reload::publish_staged_replacement(app.world_mut()));
        step(&mut app);
        let extras: Vec<*const ()> = app
            .world()
            .resource::<ExtensionComposition>()
            .declared
            .iter()
            .filter(|m| m.descriptor.key == ModuleKey::new("test", "extra"))
            .filter_map(|m| match &m.code {
                ModuleCode::Loaded { backend, .. } => Some(Arc::as_ptr(backend) as *const ()),
                ModuleCode::Native => None,
            })
            .collect();
        assert_eq!(extras, [new_extra], "one_poll={one_poll}: the new extra, and only it, is declared");
        assert_eq!(
            app.world().get::<BodyRecords>(body).unwrap().get(&COUNTER).unwrap().get(COUNT).unwrap(),
            &Value::U32(11),
            "one_poll={one_poll}: the new counter counts by ten"
        );
    }
}

/// ⛔ P3: A SCHEMA THAT LEAVES TAKES ITS RECORDS, from bodies and sessions;
/// brought back with other fields, it starts from its initial record, not
/// from the old one and not from a migration of it.
#[test]
fn a_departed_schemas_records_go_and_do_not_come_back() {
    let mut app = loaded_app(true, true);
    let body = app.world_mut().spawn((Poked(1), Tall(2.0))).id();
    step(&mut app);
    step(&mut app);
    let shape = app.world().resource::<AdmittedExtensions>().0.schemas[&COUNTER].shape;
    let mut session_record = counter_schema().initial_record();
    session_record.set(COUNT, Value::U32(7)).unwrap();
    let mut session = SessionRecords::default();
    session.put(COUNTER, shape, session_record);
    let session = app.world_mut().spawn(session).id();
    assert!(app.world().get::<BodyRecords>(body).unwrap().get(&COUNTER).is_some(), "the premise");

    let (backend, published) = loaded(vec![stateless()]);
    reload::stage_loaded_replacement(app.world_mut(), "fixture.wasm", backend, published, &[]).unwrap();
    assert!(reload::publish_staged_replacement(app.world_mut()));
    assert!(app.world().get::<BodyRecords>(body).unwrap().get(&COUNTER).is_none(), "gone from the body");
    assert!(app.world().get::<SessionRecords>(session).unwrap().get(&COUNTER).is_none(), "gone from the session");

    // Back, with a new field before the count.
    let mut back = module(vec![entry("a", vec![])]);
    back.schemas[0].fields = vec![
        FieldDecl::new(2, "flag", FieldKind::Bool),
        FieldDecl::new(1, "count", FieldKind::U32),
    ];
    back.entries[0].run = EntryCode::Native(|inv| {
        let record = inv.state(&COUNTER)?;
        let count = record.get(FieldRef(1)).ok().and_then(Value::as_u32).unwrap_or(0) + 1;
        record.set(FieldRef(1), Value::U32(count)).ok();
        Ok(())
    });
    let (backend, published) = loaded(vec![back]);
    reload::stage_loaded_replacement(app.world_mut(), "fixture.wasm", backend, published, &[]).unwrap();
    assert!(reload::publish_staged_replacement(app.world_mut()));
    step(&mut app);
    assert_eq!(
        app.world().get::<BodyRecords>(body).unwrap().get(&COUNTER).unwrap().values(),
        &[Value::Bool(false), Value::U32(1)],
        "the reintroduced schema counted from its initial record"
    );
}

/// ⛔ P3: A RECORD OF ANOTHER SHAPE IS REFUSED, NOT READ AS THIS ONE.
#[test]
fn a_stored_record_of_another_shape_faults_the_invocation() {
    let mut app = app();
    let body = app.world_mut().spawn((Poked(1), Tall(2.0))).id();
    let shape = app.world().resource::<AdmittedExtensions>().0.schemas[&COUNTER].shape;
    let mut records = BodyRecords::default();
    records.put(COUNTER, shape ^ 1, counter_schema().initial_record());
    app.world_mut().entity_mut(body).insert(records);
    step(&mut app);
    assert!(app.world().resource::<Lowered>().0.is_empty(), "the entry did not run on the stale record");
    assert_eq!(
        app.world().resource::<ExtensionFaults>().recent[0].fault,
        Fault::StaleRecord { schema: COUNTER, stored: shape ^ 1, admitted: shape }
    );
}

#[derive(Resource, Default)]
struct AdapterRuns(u32);

fn lower_emits_counted(
    mut runs: ResMut<AdapterRuns>,
    mut outbox: ResMut<ExtensionOutbox>,
    mut lowered: ResMut<Lowered>,
) {
    runs.0 += 1;
    for s in outbox.drain::<Emit>(&PHASE) {
        lowered.0.push((s.scope, s.occurrence, s.value));
    }
}

/// An adapter that acts only on what was submitted sleeps on a tick whose
/// invocations submitted nothing in its phase, and lowers on the tick that
/// did.
#[test]
fn a_submitted_request_adapter_sleeps_on_a_tick_that_submitted_nothing() {
    let mut app = App::new();
    app.init_schedule(Sim);
    app.add_plugins(ExtensionHostPlugin::new(Sim))
        .init_resource::<Lowered>()
        .init_resource::<AdapterRuns>()
        .init_resource::<SimTick>()
        .init_resource::<ambition_time::WorldTime>()
        .install_extension_trigger::<Poke, _>(PHASE, "test", collect_pokes)
        .install_extension_observation::<Height>(PHASE, "test", height_of)
        .install_extension_submitted_request::<Emit, _>(PHASE, "test", lower_emits_counted)
        .add_extension_module(module(vec![entry("a", vec![])]));
    app.finish();

    step(&mut app);
    step(&mut app);
    assert_eq!(app.world().resource::<AdapterRuns>().0, 0, "nothing was submitted");

    let body = app.world_mut().spawn((Poked(1), Tall(2.0))).id();
    step(&mut app);
    assert_eq!(app.world().resource::<AdapterRuns>().0, 1);
    assert_eq!(app.world().resource::<Lowered>().0, vec![(body, Some(101), (1, 1, 2.0))]);
    assert!(app.world().resource::<ExtensionOutbox>().is_empty());
}

/// A trigger adapter gated on its port runs while an admitted entry binds the
/// port, and once on the tick the admission changes, so a table it keeps is
/// cleared when its module goes.
#[test]
fn a_trigger_adapter_runs_while_its_port_is_bound() {
    use std::sync::Arc;
    #[derive(Resource, Default)]
    struct Runs(u32);
    let bound = admit(API_VERSION, &offers(), &[DeclaredModule::from(module(vec![entry("a", vec![])]))]).unwrap();
    let mut app = App::new();
    app.init_resource::<Runs>();
    app.insert_resource(AdmittedExtensions(Arc::new(Admitted::default())));
    app.add_systems(Update, (|mut runs: ResMut<Runs>| runs.0 += 1).run_if(crate::trigger_is_bound::<Poke>));
    app.update();
    app.update();
    // The first tick sees the admission as added.
    assert_eq!(app.world().resource::<Runs>().0, 1, "an adapter of an unbound port kept running");
    app.insert_resource(AdmittedExtensions(Arc::new(bound)));
    app.update();
    app.update();
    assert_eq!(app.world().resource::<Runs>().0, 3, "an adapter of a bound port did not run");
    app.insert_resource(AdmittedExtensions(Arc::new(Admitted::default())));
    app.update();
    app.update();
    assert_eq!(app.world().resource::<Runs>().0, 4, "the tick its module went, the adapter did not run once more");
}

#[test]
fn private_behavior_records_share_a_subject_without_sharing_state_or_receipts() {
    #[derive(Resource, Default)]
    struct Receipts(Vec<(Entity, u64, bool)>);
    fn settle(world: &mut World, state: Entity, sequence: u64, event: InvocationEvent) {
        match event {
            InvocationEvent::Committed | InvocationEvent::Faulted => {
                world.resource_mut::<Receipts>().0.push((state, sequence,
                    matches!(event, InvocationEvent::Committed)));
            }
            _ => {}
        }
    }
    let mut app = app();
    app.init_resource::<Receipts>();
    step(&mut app);
    let subject = app.world_mut().spawn(Tall(7.0)).id();
    let first = app.world_mut().spawn_empty().id();
    let second = app.world_mut().spawn_empty().id();
    let queue = |app: &mut App, state, poke, sequence| {
        app.world_mut().resource_mut::<ExtensionInvocations>()
            .trigger_entry_with_receipt::<Poke>(&PHASE, "test::counter/a", "go",
                InvocationScope { subject, state }, poke,
                InvocationReceipt { sequence, notify: settle });
    };
    queue(&mut app, first, 1, 1);
    queue(&mut app, second, 2, 2);
    queue(&mut app, first, 13, 3);
    queue(&mut app, first, 3, 4);
    run_phase(PHASE)(app.world_mut());
    let rows = app.world_mut().resource_mut::<ExtensionOutbox>().drain::<Emit>(&PHASE);
    assert_eq!(rows.len(), 3);
    assert_eq!(rows.iter().map(|row| (row.scope, row.state_scope, row.value)).collect::<Vec<_>>(),
        vec![(subject, first, (1, 1, 7.0)), (subject, second, (2, 1, 7.0)), (subject, first, (3, 2, 7.0))]);
    let count = |entity| app.world().get::<BodyRecords>(entity).unwrap()
        .get(&COUNTER).unwrap().get(COUNT).unwrap().as_u32().unwrap();
    assert_eq!(count(first), 2);
    assert_eq!(count(second), 1);
    assert!(app.world().get::<BodyRecords>(subject).is_none());
    assert_eq!(app.world().resource::<Receipts>().0,
        vec![(first, 1, true), (second, 2, true), (first, 3, false), (first, 4, true)]);
    app.world_mut().despawn(second);
    queue(&mut app, second, 4, 5);
    run_phase(PHASE)(app.world_mut());
    assert!(app.world().resource::<ExtensionOutbox>().is_empty());
}

#[test]
fn addressed_and_broadcast_triggers_share_entry_and_queue_order() {
    #[derive(Resource, Default)]
    struct Receipts(Vec<(u64, InvocationEvent)>);
    fn settle(world: &mut World, _: Entity, sequence: u64, event: InvocationEvent) {
        if !matches!(event, InvocationEvent::Started) {
            world.resource_mut::<Receipts>().0.push((sequence, event));
        }
    }

    let mut app = app();
    app.init_resource::<Receipts>();
    step(&mut app);
    let admitted = admit(
        API_VERSION,
        &offers(),
        &[module(vec![entry("a", vec!["test::counter/b"]), entry("b", vec![])]).into()],
    ).unwrap();
    app.insert_resource(AdmittedExtensions(std::sync::Arc::new(admitted)));
    let body = app.world_mut().spawn(Tall(7.0)).id();
    let address = |queue: &mut ExtensionInvocations, entry, selector, poke, sequence| {
        queue.trigger_entry_with_receipt::<Poke>(
            &PHASE, entry, selector, body, poke, InvocationReceipt { sequence, notify: settle },
        );
    };
    {
        let mut queue = app.world_mut().resource_mut::<ExtensionInvocations>();
        address(&mut queue, "test::counter/a", "go", 1, 1);
        queue.trigger::<Poke>(&PHASE, "go", body, None, false, 2);
        address(&mut queue, "test::counter/b", "go", 13, 2);
        address(&mut queue, "test::counter/b", "go", 3, 3);
        address(&mut queue, "test::counter/b", "stop", 5, 4);
        address(&mut queue, "test::counter/missing", "go", 6, 5);
        queue.trigger::<Poke>(&PHASE, "go", body, None, false, 4);
    }
    let mut invoke = run_phase(PHASE);
    invoke(app.world_mut());
    let rows = app.world_mut().resource_mut::<ExtensionOutbox>().drain::<Emit>(&PHASE);
    let commits = rows.into_iter().map(|row| (row.value.0, row.value.1)).collect::<Vec<_>>();
    assert_eq!(commits, [(2, 1), (3, 2), (4, 3), (1, 4), (2, 5), (4, 6)]);
    assert_eq!(app.world().resource::<Receipts>().0, [
        (4, InvocationEvent::Unavailable),
        (5, InvocationEvent::Unavailable),
        (2, InvocationEvent::Faulted),
        (3, InvocationEvent::Committed),
        (1, InvocationEvent::Committed),
    ]);
    assert!(app.world().resource::<ExtensionInvocations>().is_empty());

    address(&mut app.world_mut().resource_mut::<ExtensionInvocations>(), "test::counter/b", "go", 9, 6);
    let mut changed = entry("b", vec![]);
    changed.trigger.selector = "stop".into();
    let replacement = admit(
        API_VERSION, &offers(), &[module(vec![entry("a", vec![]), changed]).into()],
    ).unwrap();
    app.insert_resource(AdmittedExtensions(std::sync::Arc::new(replacement)));
    invoke(app.world_mut());
    assert!(app.world().resource::<ExtensionOutbox>().is_empty());
    assert_eq!(app.world().resource::<Receipts>().0.last(), Some(&(6, InvocationEvent::Unavailable)));
}

ambition_extension_sdk::record! {
    struct ViewCounter = SchemaKey::new("test","view_counter",1), per view;
    1 frames: u32,
    2 elapsed: f32,
}

#[test]
fn view_invocations_use_presentation_time_and_commit_only_valid_output() {
    fn view(inv: &mut Invocation<'_>) -> Result<(), Fault> {
        assert_eq!(inv.tick(), None);
        let frame = inv.frame().expect("presentation frame");
        let mut state = ViewCounter::load(inv)?;
        state.frames += 1;
        state.elapsed += inv.dt() * *inv.observe::<Height>()?;
        state.store(inv)?;
        inv.submit::<Emit>((frame as u32, state.frames, state.elapsed))
    }
    let mut descriptor = entry("view", vec![]);
    descriptor.phase = ambition_extension_sdk::phases::CAMERA_POLICY;
    descriptor.reads = vec![Height::KEY];
    descriptor.writes = vec![ViewCounter::KEY];
    descriptor.run = EntryCode::Native(view);
    let mut definition = module(vec![descriptor]);
    definition.schemas = vec![ViewCounter::schema()];
    let mut app = App::new();
    app.add_plugins(ExtensionHostPlugin::new(Update));
    app.install_view_policy_ports::<Poke, Emit>("test")
        .install_view_policy_observation::<Height>("test", |world, view| {
            world.get::<Tall>(view).map(|height| height.0)
        })
        .add_extension_module(definition);
    app.finish();
    app.update();
    let view = app
        .world_mut()
        .spawn((ViewObservations::default(), Tall(2.0)))
        .id();
    app.world_mut().run_system_cached(collect_view_observations).unwrap();
    let observations = &app.world().get::<ViewObservations>(view).unwrap().0;
    let admitted = app.world().resource::<AdmittedExtensions>();
    let codecs = app.world().resource::<InstalledPortCodecs>();
    let mut records = ViewRecords::default();
    let first = invoke_view_policy::<Poke, Emit>(
        &admitted.0,
        codecs,
        "test::counter/view",
        42,
        0.25,
        &0,
        observations,
        &mut records,
        |_| Ok(()),
    )
    .unwrap();
    assert_eq!(first, (42, 1, 0.5));
    let before = records.clone();
    assert!(invoke_view_policy::<Poke, Emit>(
        &admitted.0,
        codecs,
        "test::counter/view",
        43,
        0.25,
        &0,
        observations,
        &mut records,
        |_| Err(Fault::Module("refused".into()))
    )
    .is_err());
    assert_eq!(records, before);
    let next = invoke_view_policy::<Poke, Emit>(
        &admitted.0,
        codecs,
        "test::counter/view",
        44,
        0.5,
        &0,
        observations,
        &mut records,
        |_| Ok(()),
    )
    .unwrap();
    assert_eq!(next, (44, 2, 1.5));
    assert!(!app.world().contains_resource::<SimTick>());
}
