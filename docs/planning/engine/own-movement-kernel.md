# A movement kernel of your own

**Status:** design, not started (2026-12-27). Read from the code; nothing was built. Item G9 of the
[architecture review](architecture-review-2026-12-27.md).
**Ruling (Jon, 2026-12-27):** a game must be able to write its own movement kernel "if they really, really, really want to".
**Owner of the general rule:** [defaults and overrides](defaults-and-overrides.md). This page is its deepest rung.

## What an author does

Try these in order. Each rung needs less code than the next, and the first three exist.

| Rung | The author writes | State |
| --- | --- | --- |
| 1. Numbers | `axis_tuning: Some((jump_speed: 720.0, coyote_time: 0.1))` in the character row, or the game's `tuning` | Exists |
| 2. A law | `horizontal_law` and `jump_law` in the same row; `momentum: Some(..)` for slopes and loops | Exists |
| 3. A technique or script | A dash, a grapple, a hover: a move that writes velocity | Exists |
| 4. **A kernel in front of the default** | One Rust type. It takes the ticks it wants (a wall run) and gives the others to the engine's walker | This page |
| 5. **A kernel instead of the default** | The same type, and it never calls the walker | This page |

Rung 4 is the one that most games need. A wall run then keeps the engine's jump buffer, ledge, dodge, knockback, water and
portals, because the default walker is still under it.

```rust
/// Runs along a wall for a second, then falls.
pub struct WallRunner;

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WallRunParams { pub speed: f32, pub seconds: f32 }

#[derive(Clone, Copy, Default, Serialize, Deserialize)]
pub struct WallRunState { pub left: f32 }

impl MotionKernel for WallRunner {
    const ID: &'static str = "my_game.wall_runner";
    type Params = WallRunParams;
    type State = WallRunState;

    fn step(params: &WallRunParams, state: &mut WallRunState, body: &mut KernelBody<'_, '_>) -> KernelTurn {
        if body.on_ground() { state.left = params.seconds; }
        let Some(wall) = body.wall_within(2.0) else { return KernelTurn::Walk };
        if state.left <= 0.0 || !body.held(MovementAction::Jump) { return KernelTurn::Walk }
        state.left -= body.dt();
        body.set_velocity(wall.along_up() * params.speed);
        body.slide();                       // the engine's sweep: walls, one-ways, slopes, portals
        body.pose("wall_run");              // a clip of the sheet, by name
        KernelTurn::Done
    }
}
```

```rust
module.motion_kernel::<WallRunner>();       // on ModuleDraft
```

```ron
// characters: the row chooses it
"ninja": ( motion: Some((kernel: "my_game.wall_runner", params: { "speed": 320.0, "seconds": 1.0 })), .. )
```

## Why this shape

`step_motion` (`crates/ambition_platformer2d_core/src/movement/kernel.rs`) is already the only gateway. Before and after the
model it does the work that no author should repeat: the body's material profile, reuse of a settled step, portal
crossings and their retry, righting, hit launches, landing edges, and a held body. So a new kernel goes **inside**
`step_world_motion`, beside the three that exist. It gets all of that with no code.

Three facts decide the data:

- `MotionModel` is a `Component` that is snapshotted. Its codec (`motion_codec.rs`) decodes from bytes with no `World`. So the
  model stores an **id and bytes**, never a function pointer or a `Box<dyn ..>`.
- `MotionModelSpec` is `Copy` and is part of `NavGraphKey`. So parameters live in a **fixed buffer**, not in a `Vec`.
- About 20 questions are asked of a model with no context: `commanded_top_speed`, `ground_stop_distance`, `grips_ceiling`,
  `air_jumps`. A table lookup at each call would need a new argument in about 40 places. So a kernel **publishes** its
  answers as plain data (`KernelTraits`), and the model returns the published value.

### Rejected

| Option | Why not |
| --- | --- |
| Make `MotionModel` a trait object | Not `Copy`, cannot decode without a registry, and each fast path becomes a virtual call for every body |
| Make `MotionModel` generic over a game's type | The type parameter reaches every system of the engine |
| Let a game replace the system that calls `step_motion` | It loses hitlag, held bodies, portals and the settled reuse. Route planning would still use the old kernel |
| A kernel in Rhai | Route planning steps a kernel thousands of times for one map. A script already moves a body by velocity and by buttons ([script ports](script-ports.md)). A WASM kernel can come later on the same table; nothing here blocks it |
| Give the author the raw `BodyClustersMut` and `World` | They could write a position into a wall or across a portal. `KernelBody` has no way to do that |

## The types

New file `crates/ambition_platformer2d_core/src/movement/custom.rs`.

```rust
/// 256 bytes that a kernel owns. `len` is part of the value; the tail is zero.
#[derive(Clone, Copy, PartialEq)]
pub struct KernelBytes { len: u16, bytes: [u8; 254] }

/// The stable number of a kernel's name (FNV-1a 64 of `MotionKernel::ID`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct MotionKernelId(u64);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CustomMotion {
    pub kernel: MotionKernelId,
    params: KernelBytes,
    state: KernelBytes,
    /// The engine's walker under this kernel. It always exists, so the
    /// parts of the engine that ask for an axis body find one.
    pub walker: AxisSweptMotion,
    /// Whether the last step was the walker's.
    walked: bool,
    traits: KernelTraits,
}

/// What other systems ask of a body's movement. `Default` is "it has none of this".
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct KernelTraits {
    pub top_speed: f32, pub ground_speed: f32, pub stop_distance: f32,
    pub terminal_speed: Option<f32>, pub air_jumps: u8,
    pub grips_ceiling: bool, pub attached: bool, pub running: bool,
    /// The clip of the sheet that shows this state, as an index in the kernel's `CLIPS`.
    pub pose: Option<u8>,
}

pub enum KernelTurn { /// This kernel moved the body.
    Done, /// The engine's walker takes this tick.
    Walk }

pub trait MotionKernel: Send + Sync + 'static {
    const ID: &'static str;
    /// Clips that `KernelBody::pose` may name.
    const CLIPS: &'static [&'static str] = &[];
    type Params: Copy + Serialize + DeserializeOwned + Send + Sync;
    type State: Copy + Default + Serialize + DeserializeOwned;
    fn problems(_: &Self::Params) -> Vec<String> { Vec::new() }
    fn step(params: &Self::Params, state: &mut Self::State, body: &mut KernelBody<'_, '_>) -> KernelTurn;
    /// After `Walk` too. The default reads the walker.
    fn traits(params: &Self::Params, state: &Self::State, walker: KernelTraits) -> KernelTraits { walker }
}

/// The kernels of this build, sorted by id. Cloning is one `Arc`.
#[derive(Resource, Clone, Default)]
pub struct MotionKernels(Arc<[KernelEntry]>);
```

`KernelEntry` holds the id, the name, `CLIPS` and four plain function pointers made by a generic adapter: `step`, `traits`,
`read_params(&ParamValue) -> Result<KernelBytes, String>` and `problems`. Two kernels with one name, or two names with one
number, are refused when the app is built.

`KernelBytes` is written with the codec helpers of `snapshot.rs`, little-endian and in field order. A type that needs more than
254 bytes is refused at registration with its size. The settled proof and the rewind compare these bytes, so the state may hold
no pointer and no hash map; `Copy` already refuses most of that.

### `KernelBody`: what a kernel may do

| Group | Calls |
| --- | --- |
| Read | `dt` `input_stick` (in the body's frame) `pressed(action)` `held(action)` `facing` `velocity` `size` `on_ground` `ground_normal` `down` `side` `gravity` `speed_scale` `in_water` `on_ladder` |
| Sense | `wall_within(reach)` `ceiling_within(reach)` `ground_within(reach)` `ledge_ahead(reach)` `clear(delta)`; each answers with a point, a normal, the block's velocity and its kind |
| Move | `set_velocity` `accelerate` `fall(terminal)` `slide()` `shift(delta)` `set_facing` `attach(normal)` `ride_support()` |
| Report | `op(MovementOp)` `pose(clip)` `reset(cause)` |

It has **no** call that writes a position without a sweep. `slide()` is the body of `fall_step` in `adhesive_crawler.rs`: the side
axis, then the gravity axis, through `sweep_player_axis_clusters`. That function already carries portal admission, drop
through, crushing and repair. `shift` is one such sweep with a given distance. When a sweep is refused by a portal, the call
returns `false` and the step ends; `try_motion` then retries as it does for the other kernels.

`wall.along_up()` and the other directions are in the frame of the body's gravity, so a kernel works on a ceiling with no code.

## Steps

One commit each. Steps 1 and 2 change no behaviour.

### 1. One question for "is this an axis body?"

`MotionModel` gets `axis() -> Option<&AxisSweptMotion>`, `axis_mut()`, `riding_surface()` and `is_crawler()`. Replace the outside matches
on a variant with them. By `git grep -E 'MotionModel::(AxisSwept|SurfaceMomentum|AdhesiveCrawler)'` there are 38 files that are not
tests. These are the ones that matter:

- `combat/src/`: `ledge_trump.rs`, `moveset/mod.rs`, `exchange.rs`; `combat_port/src/wielded.rs`; `abilities/src/extension.rs`
- `actor/src/`: `body/{perception,movement,integration}.rs`, `body/actors/update.rs`, `body/damage/actor_hit.rs`, `body_mode/mechanics/mod.rs`
- `characters/src/actor/body_step.rs`, `session/src/rooms/systems.rs`, `portal2d/src/extension.rs`, `sim_view/src/{facts,pose_view}.rs`
- `core/src/movement/{authority,facts}.rs`, `core/src/{body_clusters,ability_projection,player_state}.rs`

Leave the matches in `model.rs`, `kernel.rs` and `motion_codec.rs`: they are the owners. A match that asks "is it **not** an axis body"
to choose the crawler or the rider becomes `is_crawler()` or `riding_surface()`.
**Test:** the existing suites of these crates. **Size** M.

### 2. The variant, with no way to reach it

- `MotionModel::Custom(CustomMotion)`, `MotionModelSpec::Custom { kernel, params }`, `MotionModelKind::Custom`. The compiler lists every match to finish.
- `axis()` returns the walker. The projections return `traits`. `apply_spec`: the same kernel keeps its state and takes the new
  parameters; another kernel starts new.
- Codec: tag 3, then id, both buffers, the walker (the same bytes that tag 0 writes) and the traits.
- `halt`: zero the velocity, let go of the walker's ledge as today, and tell the kernel nothing. It sees `velocity() == 0`.
- `step_admitted_motion`: scale the walker's parameters by the material as for an axis body. A custom kernel reads lengths and speeds
  through `KernelBody`, which converts them, so its own bytes are not scaled.
- Air righting: 8.0, as an axis body. `Attached` support gives the crawler's 28.0.

**Tests:** a round trip of the codec with both buffers full; `apply_spec` keeps state; `size_of::<MotionModel>()` before and after in the
commit message. If the enum grows by more than 600 bytes, put `CustomMotion` in a `Box`: it is `Clone`, and only a custom body pays.
**Size** M.

### 3. The table and the call

- `MotionStepContext` gets `kernels: Option<&MotionKernels>`. Its constructors outside the kernel are nine: `body/integration.rs`, `body/movement.rs`,
  `containment.rs`, `recovery.rs`, `navigation/{envelope,graph}.rs`, `gravity/resolve.rs` (two), `test_support.rs`. A required field, as the others.
- `step_world_motion` gets the fourth arm. Find the entry, decode, build `KernelBody`, call `step`. On `Walk`, call
  `update_body_with_frame_clusters` with the walker. On `Done`, do what the crawler's arm does: the contact baseline, then
  `refresh_on_support`. Then call `traits`, encode, store.
- A model whose kernel is not in the table holds the body still and reports `RefusalReason::UnknownKernel(id)`. That can happen only when a
  test builds the model by hand, because step 5 refuses the row.
- After `Done`, check that velocity and position are finite. If not, refuse the step with the existing `NumericFault`, and log the kernel's name once.
- `step_body` (`characters/src/actor/body_step.rs`) sets the walker's parameters from the live tuning through `axis_mut()`, so a slow, a
  freeze and a paralysis act on both.

**Tests**, in `movement/custom.rs` with a small kernel: `Walk` on every tick gives the same trace as `AxisSwept` for 600 ticks with
jumps, a ledge and a hit; `Done` runs into a wall and stops; a kernel that asks for an infinite speed is refused and the body stays.
**Size** M.

### 4. Everyone who rolls a body forward

- **Route maps.** `NavGraphOrder` carries a clone of `MotionKernels`: the builder threads have no `World`. `NavGraphKey` already holds
  the spec, so bodies of two kernels never share a map. A jump leg presses `Jump` and holds a side; a kernel that moves another way
  finds fewer links, and its body steers straight, as a body with no map does.
- **Recovery and containment.** Pass the table. `combat/src/brain/fighter/recovery.rs` builds a model from the spec: give it the `Custom` arm.
- **Settled reuse.** `encode_variable_state` already encodes a model that is not `AxisSwept`. A kernel with a running clock is then never
  settled, which is correct. Say so in the trait's documentation: do not count time while the body rests.
- **`worn_kit.rs`.** A worn body with its own movement replaces the walker's numbers and keeps the kernel.

**Test:** a body with `Walk` only finds the same route as an axis body in one fixture room. **Size** S.

### 5. Choose it in data

- `ModuleDraft::motion_kernel::<K>()` pushes an entry. `install_into` builds `MotionKernels` before any plugin is added, because
  content admission reads it. The composition of `ambition_app` calls the same function.
- The character row gets `motion: Option<AuthoredMotion>` with `kernel: String` and `params: ParamValue`, as an `EffectRef` has. `motion` with
  `momentum` is refused. `axis_tuning` beside `motion` tunes the walker.
- `PreparedCharacterDefinition` (`characters/src/prepared.rs`, where `motion_model` is chosen) turns the row into the spec:
  `read_params`, then `problems`. It is the first choice, before `surface_walker`. A failure names the file, the character and the kernel, and lists the kernels
  that exist.
- `ambition content check` for a project has no Rust kernel. There, an unknown kernel is a warning that says "checked when the game starts".
- The name goes into the content identity with the row. Two peers with one build have one table; a peer with another build is refused already.

**Tests:** a row with a wrong name, a wrong parameter name and a value that `problems` refuses each give one clear line. **Size** S.

### 6. Show it

`KernelTraits::pose` becomes a clip through the open clip names of
[defaults and overrides](defaults-and-overrides.md#3-clips-by-name). `BodyMotionFacts::from_model` starts from the walker's facts when the
walker took the tick, else from `Default` with `running` and `adhesive_crawling` from the traits. Then a fighter that
is in its wall run is not drawn as if it dodged. **Size** S.

### 7. The two examples that prove it

1. `WallRunner`, as above, in `fixtures/external_consumer`: rung 4 through the public API only.
2. `TopDown` in the same fixture: rung 5. Eight directions, no gravity, `slide()` and nothing else, in about 30 lines. It proves
   that an author can leave the platformer's rules.

Then one page, `docs/sdk/own-movement.md`, with rungs 1 to 5 and these two files. **Size** S.

## Done when

- The fixture has both kernels, uses no name outside the public facade, and its bodies cross a portal, take a hit, ride a lift and rewind.
- The rollback test of the fixture replays 300 ticks of `WallRunner` to the same checksum.
- A room of 40 axis bodies costs the same as before (`profile_tour.py`, one stage; more than 2% is a fault).

## Rules for a kernel (put them in the trait's documentation)

1. The same input gives the same output. No clock, no random number, no global. Bodies step in parallel.
2. It runs many times in one tick: a rewind and a route map call it too. Do no work outside the body.
3. It never spawns, plays a sound or hurts. Report an `op`; a technique or a script reacts to it.
4. Let `slide` stop you. If you need to pass a wall, that is a technique with its own rule, not a kernel.

## Not in this plan

- A kernel for a boss with many parts, or for a body that is not a box.
- Moving the engine's three kernels onto the trait. They are faster and simpler as they are.
- A choice of kernel by a script in the middle of play. `switch_motion_model` can do it when a game needs it.
