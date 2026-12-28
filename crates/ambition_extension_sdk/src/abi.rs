//! The loaded-module ABI, `ambition-ext-5`: the bytes a host and a guest
//! exchange, and the guest half that runs an entry from them.
//!
//! A guest exports three functions and its linear memory, and may export a
//! fourth:
//!
//! | export | signature | meaning |
//! |---|---|---|
//! | `amb_alloc` | `(len: u32) -> u32` | a buffer of `len` bytes for the host to write into |
//! | `amb_describe` | `() -> u64` | the module list ([`describe`]), as `ptr << 32 \| len` |
//! | `amb_invoke` | `(module: u32, entry: u32, ptr: u32, len: u32) -> u64` | run one entry ([`invoke`]) |
//! | `amb_prepare` (optional) | `() -> ()` | build the module table once, before the image every call starts from |
//!
//! It imports one function, `ambition::table_row(table, table_len, row, row_len,
//! out, out_cap) -> len`: the host writes the row's bytes when they fit in
//! `out_cap`, and gives their length, or `u32::MAX` for no such row. No clock,
//! no files, no entropy. Every call starts from
//! the instance's starting image (a new instance, or one the host put back to
//! that image), so no guest global outlives an invocation; all state that
//! lasts is in the records the host gives and takes back. A host that reuses
//! instances calls `amb_prepare` before it takes the image, so what it builds
//! is in every call's starting state and not rebuilt by each call.
//! [`export_modules!`](crate::export_modules) writes the exports.
//!
//! Input (host → guest): clock domain `u8`, tick or frame `u64`, dt `f32`;
//! occurrence `opt u32`; trigger port and
//! bytes; observations `[(port, bytes)]`; state `[(schema key, record)]`.
//! Output (guest → host): `0` then state `[(schema key, record)]` and
//! requests `[(port, bytes)]`; or `1` then a fault message.

use crate::invoke::{HostParts, Observation, OwnedPayload, Payload, StagedRequest};
use crate::module::{EntryCode, ModuleDescriptor};
use crate::port::PortKey;
use crate::schema::{Record, SchemaKey, StateSchema};
use crate::wire::{self, WireReader, WireError};
use crate::{Fault, Invocation, Tables};

/// The ABI name a loaded module's code identity records.
pub const ABI: &str = "ambition-ext-5";

/// The module list a guest publishes.
pub fn describe(modules: &[ModuleDescriptor]) -> Vec<u8> {
    let mut out = Vec::new();
    wire::put_str(&mut out, ABI);
    wire::put_u32(&mut out, modules.len() as u32);
    for module in modules {
        module.put(&mut out);
    }
    out
}

/// Decode a guest's module list.
pub fn read_description(bytes: &[u8]) -> Result<Vec<ModuleDescriptor>, WireError> {
    wire::decode_all(bytes, |r| {
        if r.str()? != ABI { return Err(WireError::UnsupportedAbi); }
        let n = r.read_len()?;
        (0..n).map(|_| ModuleDescriptor::read(r, ABI)).collect()
    })
}

/// One invocation's input, as the host holds it.
pub struct InvocationInput<'a> {
    pub clock: crate::InvocationClock,
    pub occurrence: Option<u32>,
    pub trigger_port: &'a PortKey,
    pub trigger: &'a [u8],
    pub observations: &'a [(PortKey, Vec<u8>)],
    pub state: &'a [(SchemaKey, Record)],
}

impl InvocationInput<'_> {
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        self.clock.put(&mut out);
        wire::put_opt(&mut out, self.occurrence, wire::put_u32);
        self.trigger_port.put(&mut out);
        wire::put_bytes(&mut out, self.trigger);
        wire::put_u32(&mut out, self.observations.len() as u32);
        for (port, bytes) in self.observations {
            port.put(&mut out);
            wire::put_bytes(&mut out, bytes);
        }
        wire::put_u32(&mut out, self.state.len() as u32);
        for (key, record) in self.state {
            key.put(&mut out);
            put_framed(&mut out, |out| record.put_wire(out));
        }
        out
    }
}

/// What a guest returned.
#[derive(Debug)]
pub enum InvocationOutput {
    Ok {
        state: Vec<(SchemaKey, Record)>,
        requests: Vec<(PortKey, Vec<u8>)>,
    },
    Fault(String),
}

/// Decode a guest's output. `schema` gives the schema of each record key; a
/// key it does not know is an error.
pub fn read_output<'s>(
    bytes: &[u8],
    schema: impl Fn(&SchemaKey) -> Option<&'s StateSchema>,
) -> Result<InvocationOutput, WireError> {
    wire::decode_all(bytes, |r| match r.u8()? {
        0 => {
            let n = r.read_len()?;
            let mut state = Vec::with_capacity(n.min(64));
            for _ in 0..n {
                let key = SchemaKey::read(r)?;
                let record_bytes = r.bytes()?;
                let schema = schema(&key).ok_or(WireError::BadTag(0))?;
                let record = wire::decode_all(record_bytes, |r| schema.read_record(r))?;
                state.push((key, record));
            }
            let n = r.read_len()?;
            let mut requests = Vec::with_capacity(n.min(256));
            for _ in 0..n {
                let port = PortKey::read(r)?;
                requests.push((port, r.bytes()?.to_vec()));
            }
            Ok(InvocationOutput::Ok { state, requests })
        }
        1 => Ok(InvocationOutput::Fault(r.str()?.to_owned())),
        other => Err(WireError::BadTag(other)),
    })
}

/// Write what `put` writes as [`wire::put_bytes`] would, without a buffer of
/// its own: the length goes in front once the value is written.
fn put_framed(out: &mut Vec<u8>, put: impl FnOnce(&mut Vec<u8>)) {
    let at = out.len();
    out.extend_from_slice(&[0; 4]);
    put(out);
    let len = (out.len() - at - 4) as u32;
    out[at..at + 4].copy_from_slice(&len.to_le_bytes());
}

/// [`PortKey::read`] for a key the guest expects (its entry's trigger): when
/// the bytes name `known`, the key is `known`'s, and its name is neither
/// validated nor copied. In a compiled guest each string read, checked and
/// copied was hundreds of instructions of a call.
fn read_port_key(r: &mut WireReader<'_>, known: &PortKey) -> Result<PortKey, WireError> {
    let name = r.bytes()?;
    let other = if name == known.name.as_bytes() {
        None
    } else {
        Some(std::str::from_utf8(name).map_err(|_| WireError::BadString)?)
    };
    let version = r.u16()?;
    Ok(match other {
        None if version == known.version => known.clone(),
        None => PortKey { name: known.name.clone(), version },
        Some(name) => PortKey { name: name.to_owned().into(), version },
    })
}

/// The schema among `schemas` whose key the next bytes name, as
/// [`SchemaKey::read`] then a lookup would find it, without copying the key's
/// strings. A key no schema has is `None`; its strings are still checked, so
/// a malformed one fails as [`SchemaKey::read`] fails.
fn read_schema_key<'s>(r: &mut WireReader<'_>, schemas: &'s [StateSchema]) -> Result<Option<&'s StateSchema>, WireError> {
    let provider = r.bytes()?;
    if !schemas.iter().any(|s| s.key.provider.as_bytes() == provider) {
        std::str::from_utf8(provider).map_err(|_| WireError::BadString)?;
    }
    let key = r.bytes()?;
    if !schemas.iter().any(|s| s.key.key.as_bytes() == key) {
        std::str::from_utf8(key).map_err(|_| WireError::BadString)?;
    }
    let revision = r.u32()?;
    Ok(schemas
        .iter()
        .find(|s| s.key.revision == revision && s.key.key.as_bytes() == key && s.key.provider.as_bytes() == provider))
}

fn fault_bytes(message: &str) -> Vec<u8> {
    let mut out = vec![1];
    wire::put_str(&mut out, message);
    out
}

/// The guest half: decode the input, run entry `entry` of module `module`,
/// encode what it staged. A decode failure or a fault is a fault output.
pub fn invoke(modules: &[ModuleDescriptor], module: u32, entry: u32, input: &[u8], tables: Tables<'_>) -> Vec<u8> {
    match modules.get(module as usize) {
        Some(module) => invoke_one(module, entry, input, tables),
        None => fault_bytes(&format!("no module {module}")),
    }
}

/// [`invoke`] for one module the caller built: a guest that can build each of
/// its modules alone (`export_modules!(list: ...)`) builds only the one a
/// call names, not its whole table.
pub fn invoke_one(module: &ModuleDescriptor, entry: u32, input: &[u8], tables: Tables<'_>) -> Vec<u8> {
    match invoke_inner(module, entry, input, tables) {
        Ok(out) => out,
        Err(message) => fault_bytes(&message),
    }
}

fn invoke_inner(module: &ModuleDescriptor, entry: u32, input: &[u8], tables: Tables<'_>) -> Result<Vec<u8>, String> {
    let descriptor = module
        .entries
        .get(entry as usize)
        .ok_or_else(|| format!("no entry {entry} in {}", module.key))?;
    let EntryCode::Native(run) = descriptor.run else {
        return Err(format!("entry {} has no code in this guest", descriptor.key));
    };
    invoke_run(module, entry, input, tables, run)
}

/// [`invoke_one`] with the entry's code given by the caller: a backend that
/// runs entries from source text (a script) decodes the invocation, stages
/// state and requests, and encodes them exactly as a compiled guest does. A
/// fault, or a decode failure, is a fault output, and nothing it staged is
/// returned. The backend gives the script its tables itself.
pub fn invoke_with(
    module: &ModuleDescriptor,
    entry: u32,
    input: &[u8],
    run: impl FnOnce(&mut Invocation<'_>) -> Result<(), Fault>,
) -> Vec<u8> {
    match invoke_run(module, entry, input, Tables::Here(&[]), run) {
        Ok(out) => out,
        Err(message) => fault_bytes(&message),
    }
}

fn invoke_run(
    module: &ModuleDescriptor,
    entry: u32,
    input: &[u8],
    tables: Tables<'_>,
    run: impl FnOnce(&mut Invocation<'_>) -> Result<(), Fault>,
) -> Result<Vec<u8>, String> {
    let descriptor = module
        .entries
        .get(entry as usize)
        .ok_or_else(|| format!("no entry {entry} in {}", module.key))?;

    let mut r = WireReader::new(input);
    let decoded = (|| -> Result<_, WireError> {
        let clock = crate::InvocationClock::read(&mut r)?;
        let occurrence = r.opt(WireReader::u32)?;
        let trigger_port = read_port_key(&mut r, &descriptor.trigger.port)?;
        let trigger = r.bytes()?;
        let n = r.read_len()?;
        let mut observations = Vec::with_capacity(n.min(64));
        for _ in 0..n {
            let port = PortKey::read(&mut r)?;
            observations.push(Observation {
                port,
                value: OwnedPayload::Wire(r.bytes()?.to_vec()),
            });
        }
        let n = r.read_len()?;
        let mut state = Vec::with_capacity(n.min(64));
        for _ in 0..n {
            let schema = read_schema_key(&mut r, &module.schemas)?;
            let bytes = r.bytes()?;
            let schema = schema.ok_or(WireError::BadTag(0))?;
            let key = schema.key.clone();
            state.push((key, wire::decode_all(bytes, |r| schema.read_record(r))?));
        }
        r.finish()?;
        Ok((clock, occurrence, trigger_port, trigger, observations, state))
    })()
    .map_err(|e| format!("the invocation input does not decode: {e}"))?;
    let (clock, occurrence, trigger_port, trigger, observations, mut state) = decoded;

    let mut requests: Vec<StagedRequest> = Vec::new();
    let mut call = Invocation::from_host(HostParts {
        entry: descriptor,
        clock,
        occurrence,
        trigger_port: &trigger_port,
        trigger: Payload::Wire(trigger),
        observations: &observations,
        tables,
        state: &mut state,
        requests: &mut requests,
    });
    run(&mut call).map_err(|fault: Fault| fault.to_string())?;
    drop(call);

    let mut out = Vec::with_capacity(256);
    out.push(0);
    wire::put_u32(&mut out, state.len() as u32);
    for (key, record) in &state {
        key.put(&mut out);
        put_framed(&mut out, |out| record.put_wire(out));
    }
    wire::put_u32(&mut out, requests.len() as u32);
    for request in &requests {
        request.port.put(&mut out);
        put_framed(&mut out, |out| (request.encode)(request.value.as_ref(), out));
    }
    Ok(out)
}

/// The guest half of `ambition::table_row`, for [`export_modules!`] only.
#[doc(hidden)]
#[macro_export]
macro_rules! import_table_row {
    () => {
        #[link(wasm_import_module = "ambition")]
        extern "C" {
            #[link_name = "table_row"]
            fn host_table_row(table: *const u8, table_len: u32, row: *const u8, row_len: u32, out: *mut u8, cap: u32) -> u32;
        }

        fn table_row(table: &str, row: &str) -> ::std::option::Option<::std::vec::Vec<u8>> {
            let mut out = ::std::vec![0u8; 512];
            loop {
                // SAFETY: each pointer is a live buffer of the length beside it.
                let len = unsafe {
                    host_table_row(table.as_ptr(), table.len() as u32, row.as_ptr(), row.len() as u32, out.as_mut_ptr(), out.len() as u32)
                };
                if len == u32::MAX {
                    return ::std::option::Option::None;
                }
                let fits = len as usize <= out.len();
                out.resize(len as usize, 0);
                if fits {
                    return ::std::option::Option::Some(out);
                }
            }
        }
    };
}

/// Write the `ambition-ext-5` exports for a function that lists this
/// crate's modules. It expands to nothing except on `wasm32`.
/// If a browser host also links the crate, enable this macro only in
/// the standalone guest build. The guest exports install its allocator.
///
/// ```ignore
/// ambition_extension_sdk::export_modules!(crate::modules);
/// ```
#[macro_export]
macro_rules! export_modules {
    // A list of module constructors: a call in a new instance builds only the
    // module it names (a whole table per call was about 30 us of guest time
    // with fifteen modules, 2026-10-01). A host that reuses instances calls
    // `amb_prepare` first, and every call reads the prepared table.
    (list: $list:path) => {
        #[cfg(target_arch = "wasm32")]
        mod __ambition_extension_exports {
            /// Nothing a call allocates outlives it (see `call_arena`).
            #[global_allocator]
            static CALL_ARENA: $crate::call_arena::CallArena = $crate::call_arena::CallArena::new();

            /// The table `amb_prepare` built, in the starting image of a host
            /// that reuses instances; empty in a new instance.
            static PREPARED: ::std::sync::OnceLock<
                ::std::vec::Vec<$crate::ModuleDescriptor>,
            > = ::std::sync::OnceLock::new();

            #[no_mangle]
            pub extern "C" fn amb_prepare() {
                PREPARED.get_or_init(|| $list.iter().map(|build| build()).collect());
            }

            $crate::import_table_row!();

            fn publish(bytes: ::std::vec::Vec<u8>) -> u64 {
                let bytes = ::std::mem::ManuallyDrop::new(bytes);
                ((bytes.as_ptr() as u64) << 32) | bytes.len() as u64
            }

            #[no_mangle]
            pub extern "C" fn amb_alloc(len: u32) -> u32 {
                let buffer = ::std::mem::ManuallyDrop::new(::std::vec::Vec::<u8>::with_capacity(
                    len as usize,
                ));
                buffer.as_ptr() as u32
            }

            #[no_mangle]
            pub extern "C" fn amb_describe() -> u64 {
                let modules: ::std::vec::Vec<_> = $list.iter().map(|build| build()).collect();
                publish($crate::abi::describe(&modules))
            }

            #[no_mangle]
            pub extern "C" fn amb_invoke(module: u32, entry: u32, ptr: u32, len: u32) -> u64 {
                // SAFETY: the host wrote `len` bytes at `ptr`, a buffer
                // `amb_alloc` returned, before this call.
                let input = unsafe { ::std::slice::from_raw_parts(ptr as *const u8, len as usize) };
                if let Some(prepared) = PREPARED.get() {
                    return publish($crate::abi::invoke(prepared, module, entry, input, $crate::Tables::Host(&table_row)));
                }
                publish(match $list.get(module as usize) {
                    Some(build) => $crate::abi::invoke_one(&build(), entry, input, $crate::Tables::Host(&table_row)),
                    None => $crate::abi::invoke(&[], module, entry, input, $crate::Tables::Host(&table_row)),
                })
            }
        }
    };
    ($modules:path) => {
        #[cfg(target_arch = "wasm32")]
        mod __ambition_extension_exports {
            /// Nothing a call allocates outlives it (see `call_arena`).
            #[global_allocator]
            static CALL_ARENA: $crate::call_arena::CallArena = $crate::call_arena::CallArena::new();

            /// The table `amb_prepare` built, in the starting image of a host
            /// that reuses instances; empty in a new instance.
            static PREPARED: ::std::sync::OnceLock<
                ::std::vec::Vec<$crate::ModuleDescriptor>,
            > = ::std::sync::OnceLock::new();

            #[no_mangle]
            pub extern "C" fn amb_prepare() {
                PREPARED.get_or_init($modules);
            }

            $crate::import_table_row!();

            fn publish(bytes: ::std::vec::Vec<u8>) -> u64 {
                let bytes = ::std::mem::ManuallyDrop::new(bytes);
                ((bytes.as_ptr() as u64) << 32) | bytes.len() as u64
            }

            #[no_mangle]
            pub extern "C" fn amb_alloc(len: u32) -> u32 {
                let buffer = ::std::mem::ManuallyDrop::new(::std::vec::Vec::<u8>::with_capacity(
                    len as usize,
                ));
                buffer.as_ptr() as u32
            }

            #[no_mangle]
            pub extern "C" fn amb_describe() -> u64 {
                publish($crate::abi::describe(&$modules()))
            }

            #[no_mangle]
            pub extern "C" fn amb_invoke(module: u32, entry: u32, ptr: u32, len: u32) -> u64 {
                // SAFETY: the host wrote `len` bytes at `ptr`, a buffer
                // `amb_alloc` returned, before this call.
                let input = unsafe { ::std::slice::from_raw_parts(ptr as *const u8, len as usize) };
                match PREPARED.get() {
                    Some(prepared) => publish($crate::abi::invoke(prepared, module, entry, input, $crate::Tables::Host(&table_row))),
                    None => publish($crate::abi::invoke(&$modules(), module, entry, input, $crate::Tables::Host(&table_row))),
                }
            }
        }
    };
}
