//! Time the script backend with 20 entries on the same room record.
use ambition_extension_host::ModuleBackend as _;
use ambition_extension_rhai::{DEFAULT_MAX_OPERATIONS, RhaiModules};
use ambition_extension_sdk::*;
use std::time::Instant;

struct RoomTick;
impl Port for RoomTick {
    const KEY: PortKey = PortKey::new("bench.room", 1);
    const ROLE: PortRole = PortRole::Trigger;
    type Value = u32;
    fn encode(value: &u32, out: &mut Vec<u8>) {
        wire::put_u32(out, *value);
    }
    fn decode(r: &mut wire::WireReader<'_>) -> Result<u32, wire::WireError> {
        r.u32()
    }
}
ambition_extension_sdk::script_port!(RoomTick);

fn main() {
    let mut ports = script::ScriptPorts::default();
    ports.add::<RoomTick>("room");
    let mut text = String::from(
        r#"fn declare() {
        #{provider:"bench", key:"one_room", schemas:[
          #{key:"counter", fields:[#{tag:1, name:"calls", kind:"u32"}]}
        ], entries:["#,
    );
    for i in 0..20 {
        text.push_str(&format!(
            r#"#{{key:"run{i}", phase:"actor_think",
            trigger:#{{port:"room", selector:"one_room"}}, writes:["counter"]}},"#
        ));
    }
    text.push_str("]} }\n");
    for i in 0..20 {
        text.push_str(&format!(
            "fn run{i}() {{ this.state.counter.calls += 1; }}\n"
        ));
    }
    let (backend, modules) =
        RhaiModules::load_declared("room.rhai", &text, ports, DEFAULT_MAX_OPERATIONS).unwrap();
    let schema = &modules[0].schemas[0];
    let mut trigger = Vec::new();
    RoomTick::encode(&1, &mut trigger);
    let mut state = vec![(schema.key.clone(), schema.initial_record())];
    let start = Instant::now();
    for tick in 1..=600 {
        for entry in 0..20 {
            let input = abi::InvocationInput {
                clock: InvocationClock::Simulation {
                    tick,
                    dt: 1.0 / 60.0,
                },
                occurrence: None,
                trigger_port: &RoomTick::KEY,
                trigger: &trigger,
                observations: &[],
                state: &state,
            }
            .encode();
            let bytes = backend.invoke(0, entry, &input, &[]).unwrap();
            state = match abi::read_output(&bytes, |_| Some(schema)).unwrap() {
                abi::InvocationOutput::Ok { state, .. } => state,
                abi::InvocationOutput::Fault(error) => panic!("{error}"),
            };
        }
    }
    let ms = start.elapsed().as_secs_f64() * 1000.0;
    let calls = state[0].1.get(FieldRef(0)).unwrap().as_u32().unwrap();
    assert_eq!(calls, 12000);
    println!(
        "{calls} calls in {ms:.3} ms, {:.6} ms per call, {:.4} ms per tick",
        ms / f64::from(calls),
        ms / 600.0
    );
}
