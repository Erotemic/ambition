# API reference

Everything a game calls, in one page.

`scripts/tests/test_sdk_api_reference_is_current.py` checks this page in both
directions: documented methods must exist, and public methods must be documented.

---

## `PlatformerApp` — the composition

| Method | What it does |
|---|---|
| `for_game()` | a window with the title of the first mounted game |
| `windowed(title)` | a window with a title of your own, for a host of several games |
| `headless()` | no display; one `update()` is one sim tick |
| `without_gpu()` | full render graph, no wgpu backend — for CI and display-less boxes |
| `offscreen()` | full render graph on a real backend, no window — so no `winit` and no app runner, and the caller steps the app itself |
| `with_game_assets()` | prepare art on a headless host (a window implies it) |
| `start_at_launcher()` | boot into the title screen, a launcher over all mounted games. A window of one described game does so without the call |
| `rollback(participants)` | compose for rollback, seating `participants` local players — see [Rollback](#rollback) |
| `profile(profile)` | compose a supported engine profile (`app::profile`, for example `COMBAT_WITHOUT_INVENTORY_BOSS_DIALOGUE`): the engine installs none of the capabilities it omits, fixed-tick or under `rollback`, and a module's content pack that requires one is refused at declaration |
| `mount(module)` | fold in a `GameModule`; the FIRST mounted owns the host's home |
| `start_gameplay(room, character)` | Open the first mounted game. Each `Some(String)` sets a start value before validation. Each `None` keeps the game value. |
| `into_headless()` | Keep the modules and the profile. Run the simulation without a display. |
| `try_build()` | the `App`, or a `CompositionError` listing every problem at once |
| `build()` | same, panicking with those problems |
| `run()` | build and run |
| `install_into(&mut app)` | add to an `App` you already own — ⚠ cannot register asset sources if `AssetPlugin` already built, and says so |

## `ModuleDraft` — what a module declares

Call `game(description)` first; everything after it attaches to that game. A
composition may hold several, keyed by id. A module whose own capability
registers the route says `experience(id)`, `launcher_route(..)` and
`gameplay_route(..)` instead.

| Method | Required? |
|---|---|
| `game(description)` | yes, the first call for each game |
| `rooms(rooms)` | yes, or `world(map)` |
| `world(map)` | the rooms and doors of an LDtk map file: `world(content_text!("assets/worlds/cave.ldtk"))` (features `ldtk`, `content_pack`) |
| `object_templates(file)` | the groups that an `Object` in those maps places ([object templates](object-templates.md)) |
| `links(links)` | the doors: `RoomLink::both_ways((room, zone), (room, zone))` and `one_way` |
| `experience(id)` | only without `game`: the first call for each experience |
| `gameplay_route(route)` | only without `game`: per experience |
| `launcher_route(route)` | only without `game`: on the FIRST experience (the host's home) |
| `characters(ron)` / `no_characters()` | yes if the composition prepares art |
| `no_audio()` | yes, unless `StandardGame` is mounted, or the game states `sounds(..)`, `music(..)` or a pack with audio |
| `controls(bindings)` / `no_controls()` | a window needs one of them, or `StandardGame`: the keys and buttons, or your own input |
| `defaults(defaults)` | for a module of defaults such as `StandardGame`: what a game gets where it states nothing |
| `sheet(picture, GridSheet)` | a character sheet from a plain picture: [pictures and sounds](pictures-and-sounds.md) |
| `sounds(registry)` / `music(registry)` | optional: the game's own; `StandardGame` gives the cues that it does not state |
| `room(metadata)` | only without `game` — picks block/biome art at `Startup` |
| `hud(declaration)` | optional: the readouts of this game; `StandardGame` shows health, and coins once there are some. An empty declaration is no HUD |
| `replace(Part, plugin)` / `without(Part)` | optional: draw the title, the pause menu, the HUD or the dialogue box with your own plugin, or leave it out. [`Part`](../../crates/ambition_platformer2d/src/app.rs) names what each one can read |
| `capability(plugin)` | optional — a Bevy plugin the engine installs in its own order |
| `domain(plugin)` | optional — a plugin that declares its own rollback rows (`DomainDeclaration`); the engine installs it and declares the rows with each registrar the composition has |
| `content_domain(plugin)` | optional (feature `content_pack`) — a domain whose tuning is authored content (`ContentDomain`); the module's packs are admitted against the schemas it names, and it receives what they prepared before it installs |
| `content_pack(&PACK)` | optional (feature `content_pack`) — an `EmbeddedPack` the module ships; compiled at declaration against what the composition installs, so a pack that needs an omitted capability is refused there |

### What a capability CONTRIBUTES, beside its systems

A capability brings its behaviour, the verbs it answers and what a rewind
restores in one plugin:

```rust
module.domain(my_mechanic::MyPlugin::default());
```

A capability whose tuning is authored content also implements `ContentDomain`
and mounts with `module.content_domain(..)`: the composition admits the
module's packs against the schemas it names and hands it what they prepared
before it installs.

**Verbs.** The plugin offers its semantic actions from `build` with
`app.offer_actions(&[..])` (`ambition_input::OfferActions`). The composition
builds one registry from the engine's actions and every offer. Two plugins
offering the same id is a REFUSAL, not a last-one-wins.

**Provider actions support device bindings.** `ActionRegistry::key` mints a
`ProviderAction` for a declared semantic action. The composing host binds that
key in `ambition_input::semantic::ProviderBindings` (an
`InputMap<ProviderAction>`). Input routing publishes
`SemanticActionPressed { id, participant }` after checking the participant's
active input contexts. The capability reads that message and writes its own
gameplay request. A scripted sequence or an AI can issue the same request
without a device. See [adding a capability](../recipes/adding-a-capability.md#3-a-semantic-action)
and `examples/capability_demo/src/lib.rs` for the working integration.

The host owns the mapping and conflict policy. The capability does not need
its own keyboard handler.

**`domain(plugin)`** mounts a plugin that implements `DomainDeclaration`
(`ambition_platformer2d_core::snapshot`). The plugin states its rows against
the backend-neutral `RollbackRegistrar`, so the capability crate links no
rollback backend, and the module names no component, row or probe:

```rust
impl DomainDeclaration for MyPlugin {
    fn rollback_rows<R: RollbackRegistrar>(registrar: &mut R) {
        registrar.rollback_component_clone_probed::<MyCooldown>(
            MY_CAPABILITY,
            ROLLBACK_STATE,
            |c| u64::from(c.remaining_ticks),
        );
    }
}
```

The engine declares the rows with the schema recorder, and with the rollback
backend when the composition declared `rollback(n)`; it installs its own
selected domains the same way. Capability systems belong in the host
simulation schedule, not bare `Update`.

`examples/capability_demo` is the worked example, and
[`../recipes/adding-a-capability.md`](../recipes/adding-a-capability.md) is the
recipe.

## `GameModule` — the trait

```rust
fn manifest(&self) -> ModuleManifest;   // needed BEFORE the Bevy foundation
fn define(&self, module: &mut ModuleDraft);  // never touches `App`
```

`ModuleManifest::new(id)` and `.asset_source(AssetSource::at(scheme, root))` —
the asset source is optional; you need one only if your game ships its own art.

## `HostStatus` — did it start?

Useful field types the snippets use without naming: `BodyKinematics::pos` is a
`Vec2`, `ControlFrame::axis_x` is an `f32`.

`host_status(&app)` returns `NotComposed` / `Initializing` / `Activating` /
`Running { route, experience, prepared }` / `Refused { reasons }`.

| Method | Use |
|---|---|
| `is_running()` | live AND backed by a prepared session — both halves |
| `is_refused()` | it will never start; stop polling |
| `refusal()` | why — `&[String]` |
| `route()` | the active route, if any — `Option<&str>` |

## Where your gameplay systems go

`ModuleDraft::capability(plugin)` is where a game adds its own systems. Gameplay
systems belong in the **sim schedule**, not bare `Update`, so they participate
in both fixed-step simulation and rollback re-simulation:

```rust
use ambition_platformer2d::sim::{Platformer2dSimulationPhase, SimScheduleExt};

impl Plugin for MyCapability {
    fn build(&self, app: &mut App) {
        // NOT `Update`. `sim_schedule()` returns whichever schedule this host
        // simulates in — FixedUpdate on a fixed-tick host, the GGRS schedule
        // under rollback. Asking is what makes one plugin correct on both.
        let sim = app.sim_schedule();
        app.add_systems(
            sim,
            (charge_beacon, open_gate)
                .chain()
                .in_set(Platformer2dSimulationPhase::PlayerSimulation),
        );
    }
}
```

A capability that lives outside the engine and does not otherwise need the
facade can name the narrow crate instead: `use ambition_sim_schedule::{Platformer2dSimulationPhase, SimScheduleExt};`
(it depends only on `bevy`, and `examples/capability_demo` is the worked
example). The facade path above re-exports the same items.

Pick the phase by what your system reads:

| Phase | For |
|---|---|
| `WorldPrep` | world state before the player ticks — hazards, feature ticks |
| `PlayerInput` | the input pipeline, timers, interaction buffers |
| `PlayerSimulation` | post-input body authority — **the usual one** |
| `RoomTransition` | detecting and applying a room change |
| `Combat` | attack lifecycle, projectiles, damage |
| `PresentationSync` | write-back and presentation timers |
| `FeatureCollection` / `FeatureInteraction` | pickups; switches, chests, breakables |

Ordering *within* a phase is yours (`.chain()`); ordering *between* phases is
the engine's. If two of your systems have a real read-after-write dependency,
chain them and say so — that is a dependency, not a preference.

## Supplying input without a device

A headless harness, a replay, an RL agent, an acceptance walk — anything
supplying input that is not a device — writes through one verb:

```rust
ambition_platformer2d::sim::drive_control_frame(app.world_mut(), ControlFrame { axis_x: 1.0, ..default() });
```

⚠ **It is correct on BOTH hosts, and that is the whole reason it exists.**
There are two resources underneath and picking the wrong one fails silently —
the walk runs, the body never moves, nothing says why. Under a fixed-tick host
`ControlFrame` is the input the sim reads; under rollback it is an *output*
written from the session's confirmed inputs, so a driver writing it directly
would feed re-simulated input back in as new input. `drive_control_frame` picks
for you, and defers to the device latch when a windowed build has one.

## Rollback

Rollback is a supported session mode. Its public contract includes frozen schema,
a complete authoritative baseline, stable participants, deterministic activation,
lifecycle rebasing, and confirmation boundaries.

**Two halves, and they are separate on purpose.** `PlatformerApp::rollback(n)`
composes the host. `ambition_platformer2d::rollback::start(&mut app, plan)` starts the
session — it cannot happen at build time, because a session rebases frame zero
onto a world that has to be CONSTRUCTED first.

```rust
let mut app = PlatformerApp::headless()
    .rollback(2)
    .mount(MyGame)
    .build();

let session = ambition_platformer2d::rollback::start(&mut app, RollbackPlan::new())?;
assert_eq!(session.participants(), 2);
```

`start` activates the host, settles past activation, then rebases. Doing those
in the wrong order produces a checksum mismatch several frames later, where it
reads like a bug in your game — so the engine performs the sequence rather than
documenting it.

| `RollbackPlan` | Default |
|---|---|
| `new()` | 4 frames of comparison, 10 of prediction, 600-tick activation budget, 8 settle ticks |
| `check_distance(frames)` | how far back the session re-simulates and compares |
| `prediction_window(frames)` | how far ahead it may predict before stalling |
| `activation_budget(ticks)` | how long `start` waits for the host to run |
| `settle_ticks(ticks)` | quiet ticks after activation — ⚠ raise it, never lower it to zero |

⚠ **The participant count is not on the plan.** Declare it once at composition
with `rollback(n)`; session restarts reuse that count.

⚠ **`rollback(n)` sizes the GGRS input streams. It does not create n
characters.** These are independent facts today and nothing reconciles them:
the count decides how many streams are checksum-compared; the *seating* comes
from the stage and its devices. A headless composition seats one body no matter
what you declare, and no error says so. Check what you actually got by querying
`ambition_platformer2d::actor::MatchSeat`.

Use `drive_control_frame` for the primary seat and
`drive_slot_frame` with `PlayerSlot(n)` to drive a specific seat. The
rollback participant count and the number of spawned/seated characters remain
independent facts, so query the seats when that distinction matters.

| `RollbackSession` | |
|---|---|
| `participants()` | how many the session seated |
| `encoded_types()` | how many kinds of authoritative state the session carries |
| `ticks_to_activation()` | how long the host took to start |

⚠ **Assert on the delta of `encoded_types()`, not its absolute value.** The
count includes engine registrations and may change as the engine evolves.

`RollbackRefused` names the fix, not just the fault: `NotComposedForRollback`,
`NeverActivated`, `NoAuthoritativeState`, `NoSessionWorld`, `SessionRejected`.

⚠ **`NoSessionWorld` means activation has not produced the session world yet.**
Starting there would rebase frame zero onto an empty world. Wait for
`settle_until_session_world` before starting the rollback session.

### Is it still running?

A host can be running while its rollback timeline is stalled. Use
`ambition_platformer2d::rollback::health` for rollback health:

```rust
match ambition_platformer2d::rollback::health(&app) {
    RollbackHealth::Healthy { frame, .. } => { /* compare frame across updates */ }
    RollbackHealth::Desynced { frames, .. } => panic!("nondeterminism at {frames:?}"),
    RollbackHealth::Invalidated { reason } => panic!("{reason}"),
    RollbackHealth::NoSession => {}
}
```

`Desynced` means a re-simulated frame produced a different answer — a
determinism bug in your game or the engine, and the whole reason to run a sync
test. Without this, GGRS reports it through a log line a headless game never
sees.

| `RollbackHealth` | |
|---|---|
| `is_healthy()` | simulating, nothing mismatched — the one-line check |
| `frame()` | the session's current frame, if there is a session |
| `generation()` | WHICH session — see below |

⚠ **Liveness needs TWO samples.** A frozen session reports `Healthy` forever;
what a stall looks like is a `frame()` that stops advancing. Sample it before
and after a batch of updates — the engine cannot decide for you how long a
quiet frame is allowed to be.

⚠ **and a frame number cannot tell you WHICH session it belongs to.** Every
session starts numbering at zero, and the engine legitimately installs a new one
— a confirmed lifecycle commit rebases the timeline, and so does
[`ambition_platformer2d::rollback::stop`] followed by another `start`. A `frame()` that went
backwards is a restart, not a rewind, and `generation()` is what says so: it
changes on every session install and never repeats.

`ambition_platformer2d::rollback::stop(&mut app)` ends the session. After it, `health` reports
`NoSession` — the session, not a leftover read model, is what it asks — unless
the timeline it tore down had diverged, in which case the DIAGNOSIS survives as
`Invalidated { reason }`. A divergence that disappeared when its timeline ended
would be exactly the laundering the engine refuses everywhere else.

### Putting your own state in the wire format

```rust
use ambition_platformer2d::rollback::{put_u32, Reader, SnapshotState};

impl SnapshotState for BeaconCharge {
    fn encode(&self, out: &mut Vec<u8>) {
        put_u32(out, self.ticks);
    }
    fn decode(r: &mut Reader<'_>) -> Option<Self> {
        Some(Self { ticks: r.u32()? })
    }
}
```

The primitives are `put_bool`, `put_u8`, `put_u32`, `put_u64`, `put_i32`,
`put_f32`, `put_vec2`, `put_str`, `put_opt_str`, with matching `Reader`
accessors (`r.u32()`, `r.f32()`, `r.vec2()`, …).

⚠ **Encode and decode must read the same fields in the same ORDER.** This is a
wire format: a field added to one side and not the other, or read out of order,
does not fail to compile — it decodes garbage.

Then register it:

```rust
use ambition_platformer2d::rollback::AmbitionRollbackApp;
app.rollback_component_canonical::<BeaconCharge>("mygame", "mygame.beacon");
```

No engine file lists your type, and nothing in `ambition_platformer2d` has heard of it. The
registration is what puts it in the baseline — without it, your state silently
does not roll back.

⚠ **Spawn rollback entities before `start()`.** `start` rebases frame zero onto
the world it finds, so entities that must belong to the baseline must already exist.

⚠ **Registering a component is not enough if YOU spawned the entity.** A
component only rolls back on an entity the session tracks, and the engine
tracks its own entities (the player body, projectiles, encounter authorities,
the room root) — not one your game created. Registration on an untracked entity
is *accepted*, counted in `encoded_types()`, and does nothing.

Declare the entity family too, once, with the component that identifies it:

```rust
app.require_rollback::<MyBeacon>("mygame", "entity:my_beacon");
```

Now any entity carrying `MyBeacon` is a rollback participant, and the
components registered on it roll back.

**Attaching to an engine entity works without this.** If your component rides
on the `PrimaryPlayer` body, that entity is already tracked. That is why the
engine's own external fixture never hit the gap — a difference between two
correct-looking programs that nothing in the API surfaces.

## Constants

| Name | For |
|---|---|
| `MINIMAL_CHARACTER_ROSTER_RON` | a working one-character roster; the character it declares is **`my_hero`** |
| `EMPTY_CHARACTER_ROSTER_RON` | the empty case, for `no_characters()`'s shape |

## The modules a game names

The public surface is named for game concepts. These are curated modules: adding
something to an implementation crate does not make it public here automatically.

| Module | Holds |
|---|---|
| `ambition_platformer2d::app` | application composition, plus `app::prelude` |
| `ambition_platformer2d::effects` | Sound definitions, playback state and effect requests |
| `ambition_platformer2d::libraries` | Default content libraries for a game |
| `ambition_platformer2d::movement` | Motion kernels, contact data and body movement |
| `ambition_platformer2d::engine` | simulation-host selection and engine foundation assembly |
| `ambition_platformer2d::participant` | participant ids, semantic actions, local devices/seats/channels |
| `ambition_platformer2d::session` | prepared/live session identity, initial body policy and grants, and canonical session-world access |
| `ambition_platformer2d::world` | rooms and geometry — `world::prelude` is the one to import |
| `ambition_platformer2d::actor` | body state, spawn/construction requests, ability sets |
| `ambition_platformer2d::character` | catalogs, action sets, sheets, brains |
| `ambition_platformer2d::item` | item simulation state when the item capability is installed |
| `ambition_platformer2d::settings` | user gameplay settings when persistence is installed |
| `ambition_platformer2d::sim` | input frames, participant driving, simulation time and schedule sets |
| `ambition_platformer2d::view` | `GameAssets`, `Platformer2dAssetCatalog`, `RoomVisual` |
| `ambition_platformer2d::capture` | offscreen screenshots with no window — behind `capture`, default-off |
| `ambition_platformer2d::observation` | what an observer READS: authoritative combat geometry (hurtboxes with the rule that produced them, live strike volumes, each strike's hit-once memory), stable `SimId`, and the geometric vocabulary both are expressed in |
| `ambition_platformer2d::presentation` | generic visible-game presentation when rendering is installed |
| `ambition_platformer2d::windowed_host` | window/input host plugin groups |
| `ambition_platformer2d::rollback` | rollback sessions, snapshot vocabulary and registration verbs |
| `ambition_platformer2d::content` | the optional runtime content compiler |
| `ambition_platformer2d::causal` | the optional causal inspector |
| `ambition_platformer2d::provider` | the experience-provider protocol |
| `ambition_platformer2d::extension` | procedural extensions: `extension::sdk` (what a module is written against), declaring modules, naming module files: `.wasm` builds (`wasm_modules` feature) and `.rhai` sources (`script_modules` feature; `script_ports()`) through `ExtensionModuleFiles` or `AMBITION_EXTENSION_MODULES`, hot reload, and reading what the host admitted |
| `ambition_platformer2d::bevy` | Bevy itself, re-exported |

There are still crate-shaped mirrors under `ambition_platformer2d::` while the
first-party games migrate. They carry no SDK compatibility promise. Real
consumers are ratcheted against naming them by `scripts/checks/check_absence_contracts.py`;
when a consumer needs a missing concept, add the narrow semantic seam instead of
teaching it an implementation-crate path.
