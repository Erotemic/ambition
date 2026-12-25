//! Super Mary-O demo content home — the M-track's world half.
//!
//! This crate names only `ambition_platformer2d` and `bevy`. It is the E9
//! engine-for-other-games ORACLE, run a SECOND time: if authoring a second
//! platformer's level, roster, and rules needs a type the umbrella does not
//! re-export, that is a real engine leak — and it fails to compile HERE, which is
//! the point. Sanic proved the oracle for a momentum game. This proves it for a
//! completely different grammar, which is the only way "engine, not game" stops
//! being a claim and starts being a measurement.
//!
//! Parody names are policy: homage in grammar, never a
//! copy. The level below is the 1-1 GRAMMAR — open teach, pit rhythm, a stair
//! pyramid, a goal — authored as original geometry, not a traced layout.
//!
//! What lives here is the LEVEL and the RULES.

pub mod ai_slop;
pub mod autoplay;
#[cfg(test)]
mod binding_tests;
pub mod bricks;
pub mod castle_end;
pub mod cosmic;
#[cfg(feature = "render")]
pub mod cosmic_aura;
#[cfg(feature = "render")]
pub mod cosmic_barrier;
pub mod death;
#[cfg(feature = "render")]
pub mod fire_shader;
pub mod flag;
pub mod forms;
#[cfg(test)]
mod ldtk_migration_tests;
pub mod ldtk_vocabulary;
pub mod level_1_2;
pub mod movement;
pub mod pipe;
#[cfg(feature = "render")]
pub mod pipe_signs;
pub mod plane;
pub mod plant;
pub mod powerups;
pub mod provider;
#[cfg(feature = "render")]
pub mod quasar_shader;
pub mod scenery;
#[cfg(feature = "render")]
pub mod shimmer_shader;
pub mod pack;
pub mod rules;
#[cfg(test)]
mod smash_moveset;
pub mod snake;
pub mod star;
pub mod stomp;
pub mod swallow;
pub mod test_course;
pub mod text;
pub mod void_lizard;
#[cfg(feature = "render")]
pub mod void_look;
pub mod void_star;

pub use provider::{
    mary_o_session_world, MaryOExperiencePlugin, MaryOSessionWorld, MARY_O_CHARACTER_ID,
    MARY_O_EXPERIENCE, MARY_O_GAMEPLAY_ROUTE, MARY_O_LAUNCHER_ROUTE,
};

use ambition_platformer2d::engine_core as ae;
use ambition_platformer2d::prelude::*;
use ambition_platformer2d::world::rooms::{PropSpec, RoomSpec};
use ldtk_vocabulary::{MaryOPipeMouth, MaryOPipeRole};

/// Stable room id for level 1-1.
pub const LEVEL_1_1_ROOM_ID: &str = "mary_o_1_1";

// 1-1's id survives because it is the ENTRY: `MaryOEntryRoom` defaults to it, and "which room
// does a session with no opinion start in" is genuinely a shipped-game decision rather than a
// level's own property.

/// The engine capabilities Mary-O's rooms use (see the declaration in
/// `MaryORulesPlugin`). A host of several games leaves out what none of them
/// uses.
pub const USED_CAPABILITIES: ambition_platformer2d::platformer::capability::UsedCapabilities = {
    use ambition_platformer2d::platformer::capability::{Capability, UsedCapabilities};
    UsedCapabilities::ALL
        .without(Capability::BossEncounters)
        .without(Capability::Dialogue)
        .without(Capability::HeldUse)
        .without(Capability::FighterSpecials)
        .without(Capability::Portals)
        .without(Capability::Mounts)
        .without(Capability::Encounters)
        .without(Capability::Captures)
        .without(Capability::Trails)
        .without(Capability::MatchStocks)
};

/// The game-MODE tag this demo's rooms carry (decomposition D-C).
///
/// Ambition can host this demo alongside its own rooms; [`MaryORulesPlugin`] gates
/// its systems on `RulesScope::Mode(MARY_O_MODE)` so the level clock never ticks
/// in a room that is not Mary-O's.
pub const MARY_O_MODE: &str = "mary_o";

/// One tile. The whole level is authored on this grid, because the 1-1 grammar IS
/// a grid grammar: a jump clears a few tiles, a pit is two or three wide.
pub(crate) const T: f32 = 32.0;

/// Ground thickness, in tiles.
///
/// What is left are 1-1's own assertions, which still measure against the slab — deriving those
/// from the room is the next thing this constant is waiting on.
#[cfg(test)]
const GROUND_TILES: f32 = 2.0;

// deleting them rather than leaving them "for reference" is the whole point.

// ── THE AUTHORED VOCABULARY ────────────────────────────────────────────────
//
// these prefixes are the contract between the LDtk file and this crate.
// Renaming one silently unhooks every block that wore it — the level still
// loads, the blocks are still solid, and they simply stop being special. Nothing
// in the type system can catch that, so
// `every_named_block_the_runtime_looks_for_survives_conversion` pins the whole
// list against the shipped file.

/// A ?-block: bonk it from below for the next rung of the powerup ladder.
pub const POWER_BLOCK_PREFIX: &str = "power_block_";
/// The pocket quasar — any form can take one and be briefly untouchable.
pub const QUASAR_BLOCK_PREFIX: &str = "quasar_block_";
/// Breakable masonry: a bonk from a grown body removes it.
pub const BRICK_PREFIX: &str = "brick_";
// `WARP_PIPE_PREFIX` AND `PIPE_MOUTH_DOWN_SUFFIX` ARE GONE ,
// and so is the naming convention they spelled. A pipe half is a `MaryOPipe`
// entity now, carrying an explicit `link`, `mouth` and `role` as authored
// FIELDS — see [`ldtk_vocabulary`] for the schema and why `PlacementSchema`
// could not carry it. The prefix and the suffix survive only as the encoding
// [`ldtk_vocabulary::pipe_of`] decodes, which is a convention two pieces of
// Mary-O share rather than one a human has to type correctly.
/// The flag: shaft, finial and banner, all the same width and column.
pub const GOAL_POLE_PREFIX: &str = "goal_pole";

// `LEVEL_WIDTH` / `LEVEL_HEIGHT` are GONE. Deleting them rather than leaving them "for reference"
// is the point: a constant that still names the world is a second authority waiting to disagree
// with the file.

// The pyramid is authored geometry now and the slop that stands on it is an
// authored placement, so the drift they guarded against is not possible: there
// is no second place for the shape to live.

/// The SURFACE half's height — every above-ground feature is placed against
/// this, so growing the world downward for the vault below leaves the authored
/// 1-1 layout byte-identical.
const SURFACE_HEIGHT: f32 = 15.0 * T;

/// How far below the ground slab the secret vault's floor sits.
const VAULT_DEPTH_TILES: f32 = 9.0;

/// Mary-O's two warp tubes, by the LINK ID their halves are authored with.
///
/// `PIPE_NAME`, `VAULT_ENTRY_PIPE_NAME`, `EXIT_PIPE_NAME` and `SURFACE_EXIT_PIPE_NAME` are GONE
/// — four Rust constants spelling `warp_pipe_<link>_<up|down>`, which was the pairing.
///
/// a link is not a name. These two are still Rust strings, and that is
/// fine and different: a link is the authored PAIRING KEY, so asking for the
/// `descent` tube is asking the level a question it answers — exactly how
/// `convert_portal` finds a portal's partner. Whether the tube exists, whether
/// it has both halves, where they are and which way they open are all read off
/// the file. Nothing about a half's spelling, position or draw order matters.
///
/// 1-1 is a two-way route made of two ONE-WAY tubes: you go down `descent`
/// and come back up `ascent`, arriving twelve tiles further along. That is the
/// classic shape, and it is why a half authors a `role` where a portal — which
/// is symmetric — needs nothing.
const DESCENT_LINK: &str = "descent";
const ASCENT_LINK: &str = "ascent";

/// The vault's interior, in world coordinates.
///
/// ▢ still derived, and it is the last of 1-1's geometry that is: the chamber's
/// walls are authored but its BOUNDS are computed here, and the two agree only
/// because the generator emitted the walls from this. Deriving it from the
/// authored `vault_wall_*` blocks is the obvious next move.
pub fn vault_bounds() -> ae::Aabb {
    let ceiling = SURFACE_HEIGHT;
    let floor = SURFACE_HEIGHT + (VAULT_DEPTH_TILES - 2.0) * T;
    let left = 23.0 * T;
    let size = ae::Vec2::new(18.0 * T, floor - ceiling);
    let min = ae::Vec2::new(left, ceiling);
    ae::Aabb::new(min + size * 0.5, size * 0.5)
}

/// How close to a pipe's open face counts as touching it: half a tile.
///
/// Not a trigger zone — a contact tolerance. It is small enough that a body has
/// to be AT the face (a grown body standing under a hanging lip is 8px from it;
/// a small one is 32px away and has to hop into the mouth) and large enough that
/// the press does not demand a pixel-exact overlap of two boxes that, resting on
/// each other, only ever touch at the edge.
const MOUTH_SLACK: f32 = 0.5 * T;

/// A pipe's mouth is its OPEN FACE — the lip end — with [`MOUTH_SLACK`] of
/// contact tolerance either side of it, spanning the pipe's own width.
///
/// One rule, derived from the half's own geometry, for both ends of every tube: the mouth cannot
/// drift away from the pipe it belongs to, and there is nothing to hand-measure.
fn mouth_band(aabb: ae::Aabb, mouth: MaryOPipeMouth) -> ae::Aabb {
    let (min, size) = (aabb.min, aabb.max - aabb.min);
    let face = match mouth {
        MaryOPipeMouth::Down => min.y + size.y,
        MaryOPipeMouth::Up => min.y,
    };
    let band = ae::Vec2::new(size.x, 2.0 * MOUTH_SLACK);
    let corner = ae::Vec2::new(min.x, face - MOUTH_SLACK);
    ae::Aabb::new(corner + band * 0.5, band * 0.5)
}

#[derive(Clone, Debug)]
pub struct PipeHalf {
    /// The encoded block name, so a refusal can name the pipe an author sees.
    pub name: String,
    /// The block's own box — where the pipe IS. Everything below derives from it.
    pub aabb: ae::Aabb,
    /// Which way its open face points.
    pub mouth: MaryOPipeMouth,
}

impl PipeHalf {
    /// This half's mouth is its OPEN FACE — the band you have to be touching.
    pub fn mouth_band(&self) -> ae::Aabb {
        mouth_band(self.aabb, self.mouth)
    }

    fn entered_by(&self, down: bool, up: bool) -> bool {
        match self.mouth {
            MaryOPipeMouth::Up => down,
            MaryOPipeMouth::Down => up,
        }
    }

    /// The middle of the pipe: a point of the line a body slides along.
    fn centre(&self) -> ae::Vec2 {
        (self.aabb.min + self.aabb.max) * 0.5
    }

    /// Where a body coming OUT of this half stands.
    ///
    /// Derived from the mouth, not authored: out of a lip that hangs overhead you fall, just clear
    /// of the face; out of one you stand on you arrive on top.
    ///
    /// `pub` since tubes became room-scoped: `vault_arrival` / `pipe_arrival`
    /// are 1-1's two answers by name, and a caller holding any other room's tube
    /// has no named function to ask. The whole type is already public data.
    pub fn arrival(&self) -> ae::Vec2 {
        let x = (self.aabb.min.x + self.aabb.max.x) * 0.5;
        match self.mouth {
            MaryOPipeMouth::Down => ae::Vec2::new(x, self.aabb.max.y + 0.5 * T),
            MaryOPipeMouth::Up => ae::Vec2::new(x, self.aabb.min.y - T),
        }
    }

    /// The direction of travel INTO this mouth, in world space. Both of 1-1's
    /// tubes are vertical, so it is the press direction itself.
    fn travel_axis(&self) -> ae::Vec2 {
        match self.mouth {
            MaryOPipeMouth::Up => ae::DEFAULT_GRAVITY_DIR,
            MaryOPipeMouth::Down => -ae::DEFAULT_GRAVITY_DIR,
        }
    }
}

/// A whole warp tube: the mouth you press into and the mouth you come out of,
/// paired by their authored `link` and by nothing else.
#[derive(Clone, Debug)]
pub struct PipeTube {
    pub link: String,
    pub entrance: PipeHalf,
    pub exit: PipeHalf,
}

/// Every `MaryOPipe` half in `room`, decoded.
fn pipe_halves_of(room: &RoomSpec) -> Vec<(PipeHalf, ldtk_vocabulary::MaryOPipe)> {
    let mut halves: Vec<_> = room
        .world
        .blocks
        .iter()
        .filter_map(|block| {
            let pipe = ldtk_vocabulary::pipe_of(&block.name)?;
            Some((
                PipeHalf {
                    name: block.name.clone(),
                    aabb: block.aabb,
                    mouth: pipe.mouth,
                },
                pipe,
            ))
        })
        .collect();
    // Sorted so what a level produces does not depend on block order.
    halves.sort_by(|a, b| a.0.name.cmp(&b.0.name));
    halves
}

/// THE LOAD-TIME CHECK: a pipe you enter has a pipe you come out of.
///
/// this is the whole reason the pairing became a field.
///
/// A link now has to have exactly one `Entrance` and one `Exit`. Anything else
/// names the half that is there and the partner it wants, because the author's
/// next question is always *"which one did I typo?"*.
fn pipe_tubes(room: &RoomSpec) -> Result<Vec<PipeTube>, String> {
    let mut by_link: std::collections::BTreeMap<String, Vec<(PipeHalf, MaryOPipeRole)>> =
        std::collections::BTreeMap::new();
    for (half, pipe) in pipe_halves_of(room) {
        // A sealed pipe is a half of no tube, and a pipe to another level
        // has no far pipe (see `warp_pipes`).
        if matches!(pipe.role, MaryOPipeRole::Sealed | MaryOPipeRole::Warp) {
            continue;
        }
        by_link
            .entry(pipe.link.clone())
            .or_default()
            .push((half, pipe.role));
    }
    let mut tubes = Vec::new();
    // every broken link, not the first — an author who mis-spelled one half
    // has TWO orphans (the link that lost a half and the one the typo invented),
    // and seeing them side by side is the whole diagnosis.
    let mut refusals = Vec::new();
    for (link, halves) in by_link {
        let of_role = |want: MaryOPipeRole| {
            halves
                .iter()
                .filter(|(_, role)| *role == want)
                .map(|(half, _)| half)
                .collect::<Vec<_>>()
        };
        let (entrances, exits) = (
            of_role(MaryOPipeRole::Entrance),
            of_role(MaryOPipeRole::Exit),
        );
        let named = |halves: &[&PipeHalf]| {
            halves
                .iter()
                .map(|half| format!("`{}` at {:?}", half.name, half.aabb.min))
                .collect::<Vec<_>>()
                .join(", ")
        };
        match (entrances.as_slice(), exits.as_slice()) {
            ([entrance], [exit]) => tubes.push(PipeTube {
                link: link.clone(),
                entrance: (*entrance).clone(),
                exit: (*exit).clone(),
            }),
            (entrances, exits) => refusals.push(format!(
                "the `{link}` warp tube has {} Entrance(s) [{}] and {} Exit(s) [{}]",
                entrances.len(),
                named(entrances),
                exits.len(),
                named(exits),
            )),
        }
    }
    if !refusals.is_empty() {
        return Err(format!(
            "{} — a pipe you enter always has a pipe you come out of, so a link \
             needs exactly one Entrance and one Exit. Check the `link` spelling \
             on every MaryOPipe involved.",
            refusals.join("; and ")
        ));
    }
    Ok(tubes)
}

/// Every authored area's warp tubes, keyed by the room that authors them.
///
/// Nothing in the vocabulary, the validator or the entity docs said so, so a tube authored in
/// another room was a green box that did nothing, and the only way to find out was to stand on it.
/// `mary_o_1_3` shipped with two correct, completely inert tube pairs.
///
/// and the flat list made a LINK NAME globally unique by accident. Two
/// rooms that both call their tube `descent` would have collided in a
/// single-keyed table, which is a naming rule no author was ever told. A link
/// is scoped to the room that authors it, exactly like the pairing check that
/// validates it.
///
/// The pairing refusal above becomes a panic here, which is the same call `authored_room`
/// already makes about this file — and it now covers every area rather than 1-1's four halves.
fn tubes_by_room() -> &'static std::collections::BTreeMap<String, Vec<PipeTube>> {
    static TUBES: std::sync::LazyLock<std::collections::BTreeMap<String, Vec<PipeTube>>> =
        std::sync::LazyLock::new(|| {
            authored_world()
                .into_rooms()
                .into_iter()
                .map(|room| {
                    let tubes = pipe_tubes(&room).unwrap_or_else(|why| panic!("{why}"));
                    (room.id.clone(), tubes)
                })
                .collect()
        });
    &TUBES
}

/// The warp tubes `room_id` authors — empty for a room that draws none, and
/// for the fixture course, which is a Rust-built probe room no world file holds.
///
/// an unknown id yields no tubes rather than a panic, and that is deliberate:
/// this answers a question about the room a session is STANDING IN, and a room
/// with no pipes and a room that is not in the file are the same answer to
/// *"what can she press into here"*.
pub fn tubes_for_room(room_id: &str) -> &'static [PipeTube] {
    const NONE: &[PipeTube] = &[];
    tubes_by_room()
        .get(room_id)
        .map_or(NONE, |tubes| tubes.as_slice())
}

/// A pipe that goes to another level: the mouth you press into, and the room
/// its authored `link` names. She comes out at the start of that room.
#[derive(Clone, Debug)]
pub struct WarpPipe {
    pub mouth: PipeHalf,
    pub room: String,
}

/// The pipes of `room` that go to another level.
fn warp_pipes(room: &RoomSpec) -> Vec<WarpPipe> {
    pipe_halves_of(room)
        .into_iter()
        .filter(|(_, pipe)| pipe.role == MaryOPipeRole::Warp)
        .map(|(mouth, pipe)| WarpPipe { mouth, room: pipe.link })
        .collect()
}

/// The pipes to another level that each authored area has, keyed by the room
/// that authors them.
///
/// THE LOAD-TIME CHECK: the level a pipe names is in the file. A pipe to a
/// level that is not there swallows her and the trip never arrives, so the
/// spelling is refused here, with the pipe and the levels there are.
fn warp_pipes_by_room() -> &'static std::collections::BTreeMap<String, Vec<WarpPipe>> {
    static WARPS: std::sync::LazyLock<std::collections::BTreeMap<String, Vec<WarpPipe>>> =
        std::sync::LazyLock::new(|| {
            let world = authored_world();
            let rooms = world.rooms();
            let ids: Vec<&str> = rooms.iter().map(|room| room.id.as_str()).collect();
            rooms
                .iter()
                .map(|room| {
                    let warps = warp_pipes(room);
                    for warp in &warps {
                        assert!(
                            ids.contains(&warp.room.as_str()),
                            "the Warp pipe `{}` of `{}` goes to the level `{}`, which is not \
                             in the file. The `link` of a Warp pipe is the id of a level: {ids:?}",
                            warp.mouth.name,
                            room.id,
                            warp.room,
                        );
                    }
                    (room.id.clone(), warps)
                })
                .collect()
        });
    &WARPS
}

/// The pipes of `room_id` that go to another level: empty for a room that has
/// none, and for a room that is not in the file (see [`tubes_for_room`]).
pub fn warp_pipes_for_room(room_id: &str) -> &'static [WarpPipe] {
    const NONE: &[WarpPipe] = &[];
    warp_pipes_by_room()
        .get(room_id)
        .map_or(NONE, |warps| warps.as_slice())
}

/// The tube `room_id` authors with this link id.
fn authored_tube(room_id: &str, link: &str) -> &'static PipeTube {
    tubes_for_room(room_id)
        .iter()
        .find(|tube| tube.link == link)
        .unwrap_or_else(|| {
            panic!(
                "room `{room_id}` authors a warp tube linked `{link}`; it has {:?}",
                tubes_for_room(room_id)
                    .iter()
                    .map(|tube| tube.link.as_str())
                    .collect::<Vec<_>>()
            )
        })
}

/// The mouth of 1-1's descent tube — the open top of the pipe you stand on.
pub fn pipe_mouth() -> ae::Aabb {
    authored_tube(LEVEL_1_1_ROOM_ID, DESCENT_LINK)
        .entrance
        .mouth_band()
}

/// Where 1-1's descent tube drops you: out of its VAULT half's mouth, so you
/// fall out of a pipe you can see rather than materializing in open stone.
pub fn vault_arrival() -> ae::Vec2 {
    authored_tube(LEVEL_1_1_ROOM_ID, DESCENT_LINK)
        .exit
        .arrival()
}

/// Where 1-1's ascent tube puts you: on top of its SURFACE half, directly above
/// the vault pipe you entered — twelve tiles further into the level than you
/// went down.
pub fn pipe_arrival() -> ae::Vec2 {
    authored_tube(LEVEL_1_1_ROOM_ID, ASCENT_LINK).exit.arrival()
}

/// The ascent tube's mouth — the open BOTTOM of the pipe hanging from the vault
/// ceiling. The same [`mouth_band`] rule the descent uses, so both ends of a trip
/// are one verb: touch the mouth, press into it.
pub fn vault_exit() -> ae::Aabb {
    authored_tube(LEVEL_1_1_ROOM_ID, ASCENT_LINK)
        .entrance
        .mouth_band()
}

/// The art identity is AUTHORED now, and this function is gone.
///
/// `EnemySpawn` authors a `character_id`, so the level says
/// which character it placed and the join no longer runs through a
/// human-readable string. `name` went back to meaning only what it says — the
/// label — and is authored in the world file beside the id.
///
/// kept as a doc comment on purpose. The history is the argument: I
/// deleted the original writer in `07f0fc7cc` on the thesis that *"the identity
/// is the BRAIN, not a display name"*, which is true of GAMEPLAY identity and
/// false of render identity, and every enemy in the demo lost its art. Anyone
/// who reaches for a post-conversion patch pass again should read that first.
const _ENEMY_ART_IS_AUTHORED_NOT_PATCHED: () = ();

// `mary_o_roster_ron` is GONE: the plane swarms — the fragment's
// last rows, kept as a standalone-build fallback for characters Ambition
// registered — are Mary-O's own registered characters now, and the demo ships
// no archetype rows at all. Every enemy states its body as a character.

/// World 1-1, which is [`authored_level`] and nothing else.
pub fn level_1_1(rules: &crate::rules::MaryORules) -> RoomSpec {
    authored_level(rules, LEVEL_1_1_ROOM_ID)
}

/// The authored world file, as Sanic's worlds are: a development build reads
/// it off disk, so a level edit costs a restart and no Rust build;
/// `static_content` embeds it, so a build with no source tree needs no asset
/// root.
pub static MARY_O_WORLD: ambition_platformer2d::content::PackText =
    ambition_platformer2d::content_text!("authoring/worlds/mary_o.ldtk");

/// The world file's text, as it is now.
pub fn mary_o_world_text() -> std::borrow::Cow<'static, str> {
    MARY_O_WORLD.text().unwrap_or_else(|error| panic!("{error}"))
}

/// Load one authored area out of [`MARY_O_WORLD`].
///
/// The world is read off disk in a development build, so a bad save reaches
/// this code without a build. The panicking roads ([`authored_room`],
/// [`authored_levels`], [`authored_room_links`]) are for startup and tests: a
/// bad file stops the program and the panic names every reason, which is the
/// LDtk authoring contract (print every error and exit nonzero). A road that
/// runs while the game plays takes [`try_authored_levels_and_links`], which
/// refuses and names every reason.
fn authored_room(area: &str) -> RoomSpec {
    authored_area(area).unwrap_or_else(|| panic!("mary_o.ldtk authors the `{area}` area"))
}

/// The authored area with this id, or `None` when the file has no such area.
///
/// `None` is not an error here, and there is exactly one caller that can
/// see it: the fixture course is a Rust-built probe room no world file holds,
/// so "which area is this" has no answer for it. Anything that needs the room
/// to exist keeps using [`authored_room`], whose panic names the missing id.
fn authored_area(area: &str) -> Option<RoomSpec> {
    authored_world()
        .into_rooms()
        .into_iter()
        .find(|room| room.id == area)
}

/// One authored area, finished into the room the game plays.
///
/// This is the single builder; the roster and the rooms vec are read off the file (see
/// [`authored_levels`]), the pole off the room's own `goal_pole` block, and the successor off the
/// room's authored `next_room` (see `cycle_level_on_flag_tally`). A new level costs no Rust.
///
/// the pipe pairing is checked on EVERY level now, not just 1-1. A room with no pipes
/// yields no tubes and no refusals, so this costs the pipeless levels nothing.
pub fn authored_level(rules: &crate::rules::MaryORules, area: &str) -> RoomSpec {
    finish_authored_room(rules, authored_room(area))
}

/// Every authored area, finished — the room list, read rather than written.
///
/// the test course is NOT here on purpose: it is a Rust-built probe room that
/// no world file contains, and a session running it carries it INSTEAD of the
/// shipped levels.
pub fn authored_levels(rules: &crate::rules::MaryORules) -> Vec<RoomSpec> {
    authored_world()
        .into_rooms()
        .into_iter()
        .map(|room| finish_authored_room(rules, room))
        .collect()
}

/// The id of every area `mary_o.ldtk` authors.
pub fn authored_area_ids() -> Vec<String> {
    authored_world()
        .into_rooms()
        .into_iter()
        .map(|room| room.id)
        .collect()
}

fn finish_authored_room(rules: &crate::rules::MaryORules, room: RoomSpec) -> RoomSpec {
    try_finish_authored_room(rules, room).unwrap_or_else(|why| panic!("{why}"))
}

/// One authored area, finished, or why it cannot be played: a `MaryOPipe`
/// whose `link` is a typo is refused, naming the half that is there and the
/// partner it wants.
fn try_finish_authored_room(rules: &crate::rules::MaryORules, mut room: RoomSpec) -> Result<RoomSpec, String> {
    pipe_tubes(&room)?;
    lift_the_sky_zones(rules, &mut room);
    dress_authored_blocks(&mut room);
    room.props.extend(scenery_for_authored_room(&room));
    Ok(room)
}

/// How far over the top of a level its sky zone is, to the bottom of the zone:
/// the rules' `level.sky_zone_rise_tiles`, in px.
///
/// A view of the level ends at the top of the level, so a body in the zone is
/// this far out of the view (Jon, 2026-10-12: "I want her to have to go a bit
/// past the normal visible level boundry before she hits that loading zone, so
/// players who get the fly ability don't always find it").
pub fn sky_zone_rise(rules: &crate::rules::MaryORules) -> f32 {
    rules.level.sky_zone_rise_tiles * T
}

/// A loading zone on the top line of a level is the sky of the level: the game
/// puts it [`sky_zone_rise`] over the top.
///
/// The file has the zone IN the level, on its top line, because a level file
/// holds no thing that is out of its level. Where the sky is, is a rule of the
/// game and the same for each level. `cosmic::the_sky_has_a_top` lets a body go
/// up as far as the zone.
fn lift_the_sky_zones(rules: &crate::rules::MaryORules, room: &mut RoomSpec) {
    for zone in &mut room.loading_zones {
        if zone.aabb.min.y > 0.5 {
            continue;
        }
        let rise = zone.aabb.max.y + sky_zone_rise(rules);
        zone.aabb.min.y -= rise;
        zone.aabb.max.y -= rise;
    }
}

/// The top of the sky of `room`, in its own space: the top of the room, or the
/// top of a sky zone that is over it.
pub fn sky_top(room: &RoomSpec) -> f32 {
    room.loading_zones.iter().map(|zone| zone.aabb.min.y).fold(0.0, f32::min)
}

/// Every authored area, finished, and the graph between them, as the file is
/// now; or every reason the file cannot be played. The road for a reader that
/// runs while the game plays: a bad save is a refusal, not a panic.
pub fn try_authored_levels_and_links(rules: &crate::rules::MaryORules) -> Result<(Vec<RoomSpec>, Vec<ambition_platformer2d::world::rooms::RoomLink>), Vec<String>> {
    let text = MARY_O_WORLD.text().map_err(|error| vec![error])?;
    levels_and_links_of(rules, &text)
}

/// [`try_authored_levels_and_links`] over the world text `text`.
fn levels_and_links_of(rules: &crate::rules::MaryORules, text: &str,
) -> Result<(Vec<RoomSpec>, Vec<ambition_platformer2d::world::rooms::RoomLink>), Vec<String>> {
    let room_set = room_set_of(text)?;
    let links = room_set.canonical_links();
    let mut rooms = Vec::new();
    let mut refusals = Vec::new();
    for room in room_set.into_rooms() {
        match try_finish_authored_room(rules, room) {
            Ok(room) => rooms.push(room),
            Err(why) => refusals.push(why),
        }
    }
    if refusals.is_empty() {
        Ok((rooms, links))
    } else {
        Err(refusals)
    }
}

/// The rooms the world text `text` converts to with Mary-O's vocabulary, or
/// every reason it does not.
fn room_set_of(text: &str) -> Result<ambition_platformer2d::world::rooms::RoomSet, Vec<String>> {
    let project = ambition_platformer2d::ldtk_map::LdtkProject::from_json_str(text).map_err(|error| {
        vec![format!(
            "mary_o.ldtk: {error} (regen: game/ambition_demo_mary_o/tools/author_mary_o_ldtk.py)"
        )]
    })?;
    project
        .to_room_set_with_entry(LEVEL_1_1_ROOM_ID, &ldtk_vocabulary::vocabulary())
        .map_err(|errors| errors.into_iter().map(|error| format!("mary_o.ldtk: {error}")).collect())
}

/// Every authored area, and the graph between them.
///
/// THE READER SUPPLIES THE VOCABULARY, because the file cannot be read
/// without it. `MaryOBlock` is Mary-O's own LDtk noun; conversion refuses an
/// identifier it has no converter for, loudly and by design. Doing this only in
/// `MaryORulesPlugin::build` meant every test, tool and probe that loads the
/// level directly got nine refusals — and the level is not readable without its
/// vocabulary in ANY of those contexts, so the load is where the requirement
/// belongs.
fn authored_world() -> ambition_platformer2d::world::rooms::RoomSet {
    room_set_of(&mary_o_world_text()).unwrap_or_else(|errors| panic!("{}", errors.join("\n")))
}

/// The room graph, as the file declares it.
///
/// these two links were written in Rust (`provider.rs`), and the comment
/// there said why: a link needs both ends, and one end was a room no world file
/// contained. Every `LoadingZone` names its partner in `target_room` /
/// `target_zone`, so with both levels authored the LINK is authored data like
/// everything else — an editor can retarget the shaft without a line of Rust.
///
/// a zone that names NO target contributes no link on purpose: it is the
/// landing pad half of a one-way trip, and a pad with an outgoing edge fires on
/// the body that just arrived on it.
pub fn authored_room_links() -> Vec<ambition_platformer2d::world::rooms::RoomLink> {
    authored_world().canonical_links()
}

/// The levels that a loading zone leads to. They are side rooms: the circuit
/// of `next_room` does not go through them (the warp room, from the sky of
/// 1-1).
pub fn side_room_ids() -> Vec<String> {
    let mut rooms: Vec<String> = authored_room_links().into_iter().map(|link| link.to_room).collect();
    rooms.sort();
    rooms.dedup();
    rooms
}

/// The authored loading zone a room calls `id`.
pub fn authored_zone<'a>(
    room: &'a RoomSpec,
    id: &str,
) -> &'a ambition_platformer2d::world::rooms::LoadingZone {
    room.loading_zones
        .iter()
        .find(|zone| zone.id == id)
        .unwrap_or_else(|| {
            let known: Vec<&str> = room.loading_zones.iter().map(|z| z.id.as_str()).collect();
            panic!(
                "room `{}` authors no loading zone `{id}` (has {known:?})",
                room.id
            )
        })
}

/// Paint the authored blocks that wear something other than their kind's art.
///
/// The blocks whose look is not a colour, BY NAME: a warp pipe and the flagpole are collision
/// only (their look comes from the props below, laid over them), and a hidden block is drawn as
/// nothing. A colour is data: a level's `block_color`, or a block's own `color`. No level of
/// Mary-O has one now: a block with a colour gets no skin of the biome.
fn dress_authored_blocks(room: &mut RoomSpec) {
    for block in &mut room.world.blocks {
        // a HIDDEN block is drawn as nothing until it is struck. Same seam the pipes and the
        // pole use — the collision box stays exactly where the author put it (you find one by
        // jumping into it, which is the whole game of a hidden block) and only the paint goes away.
        // `dress_power_blocks` gives it the spent tile once it has paid, so it reveals itself by
        // being used.
        if ldtk_vocabulary::block_look_of(&block.name)
            == Some(ldtk_vocabulary::MaryOBlockLook::Hidden)
            || ldtk_vocabulary::pipe_of(&block.name).is_some()
            || block.name.starts_with(GOAL_POLE_PREFIX)
            || block.name == castle_end::GOAL_SWITCH
            || block.name == castle_end::GOAL_GATE
        {
            block.art_color = Some(scenery::TRANSPARENT);
        }
    }
}

/// Every authored block whose name starts with `prefix`, as `(name, min, size)`.
fn authored_blocks_named(room: &RoomSpec, prefix: &str) -> Vec<(String, ae::Vec2, ae::Vec2)> {
    let mut out: Vec<_> = room
        .world
        .blocks
        .iter()
        .filter(|block| block.name.starts_with(prefix))
        .map(|block| {
            (
                block.name.clone(),
                block.aabb.min,
                block.aabb.max - block.aabb.min,
            )
        })
        .collect();
    // Sorted so the props a level produces do not depend on block order.
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

/// How far each shaft tile of a pipe reaches under the tile before it (px).
/// See [`scenery_for_authored_room`].
const PIPE_TILE_OVERLAP: f32 = 2.0;

/// The flagpole and warp-pipe LOOK: decorative props laid over the transparent
/// collision blocks the file authors. Presentation only — none of it changes
/// geometry, the grab band, or the warp mouths.
///
/// derived from the loaded room, so moving a pipe in the editor moves its
/// art with it and a new pipe is dressed without a line of Rust.
fn scenery_for_authored_room(room: &RoomSpec) -> Vec<PropSpec> {
    let mut props = Vec::new();

    for (name, min, size) in authored_blocks_named(room, GOAL_POLE_PREFIX) {
        match name.as_str() {
            // BUILT WORLD, not scenery: character sizing derives a sprite's width
            // from the box's LONGEST side, so a shaft whose box is nine tiles tall
            // was drawn eighteen tiles WIDE. It stays behind the cast, though —
            // she has to be visible climbing it.
            "goal_pole" => props.push(scenery::structure_prop(
                "goal_pole_shaft_art",
                scenery::POLE_BODY_SPRITE,
                min,
                size,
            )),
            "goal_pole_knob" => props.push(scenery::prop_over(
                "goal_pole_finial_art",
                scenery::POLE_TOP_SPRITE,
                min - ae::Vec2::new(size.x * 0.5, size.y * 0.5),
                size * 2.0,
            )),
            // The banner: wider than the pole and hung to the right of the shaft
            // top, so the flag reads as a flag without widening what she can touch.
            "goal_pole_banner" => props.push(PropSpec {
                id: "goal_pole_banner_art".to_string(),
                name: "goal_pole_banner_art".to_string(),
                kind: scenery::FLAG_SPRITE.to_string(),
                pos: min + ae::Vec2::new(T - size.x * 0.5, T - size.y * 0.5),
                size: ae::Vec2::splat(1.5 * T),
                rotation_radians: 0.0,
                flip_x: false, flip_y: false,
                draw: Default::default(),
                draw_order: None,
                scenery_depth: None, present_when: None,
            }),
            _ => {}
        }
    }

    // The switch of a castle: its art is a square on the floor of its block,
    // and the top of its button is the top of the block.
    for (_, min, size) in authored_blocks_named(room, castle_end::GOAL_SWITCH) {
        let art = ae::Vec2::splat(castle_end::SWITCH_ART_PX);
        props.push(scenery::structure_prop(
            castle_end::SWITCH_ART,
            scenery::SWITCH_SPRITE,
            ae::Vec2::new(min.x + (size.x - art.x) * 0.5, min.y + size.y - art.y),
            art,
        ));
    }
    // The gate of a castle, over its block.
    for (_, min, size) in authored_blocks_named(room, castle_end::GOAL_GATE) {
        props.push(scenery::structure_prop(castle_end::GATE_ART, scenery::GATE_SPRITE, min, size));
    }

    // Every pipe, tiled over its OWN block: one LIP tile at the open end and body
    // tiles filling the rest. The lip is what makes a pipe point somewhere — top
    // tile for a mouth-up half (you drop in), BOTTOM tile for a mouth-down one
    // (hanging from the ceiling, you fall out of it or rise into it), mirrored to
    // match.
    for (half, pipe) in pipe_halves_of(room) {
        let mouth_down = half.mouth == MaryOPipeMouth::Down;
        let (min, size) = (half.aabb.min, half.aabb.max - half.aabb.min);
        // Named by the tube it belongs to and the end of it that it is —
        // `pipe_descent_entrance_lip_art` — which the pairing invariant makes
        // unique, and which a reader can find in the editor. The encoded block
        // name would have worked and is not a thing to put in front of anyone.
        let name = format!(
            "pipe_{}_{}",
            pipe.link,
            pipe.role.authored().to_ascii_lowercase()
        );
        // Laid FROM THE MOUTH inward, so the lip sits exactly on the open face
        // however long the half is — a pipe's length is set by where its mouth
        // has to be, not by a whole number of tiles, and only the far end (which
        // meets the ground slab and is never seen end-on) takes the remainder.
        let mut laid = 0.0f32;
        let mut row = 0usize;
        while laid < size.y - 0.5 {
            let height = (size.y - laid).min(T);
            // A shaft tile reaches back under the tile before it, so no two
            // tiles only touch: a tile's edge lies on a pixel boundary only at
            // some zooms, and at the others a row of edges that touch shows
            // the room behind them. The shaft's art is the same on every row,
            // and the head's neck is the shaft, so the part that is under is
            // the same picture. (The line that a tile's own edge row drew is a
            // different cause, removed where a prop is drawn:
            // `CharacterAnimator::sample_rect`.)
            let under = if row == 0 { 0.0 } else { PIPE_TILE_OVERLAP };
            let top = if mouth_down {
                min.y + size.y - laid - height
            } else {
                min.y + laid - under
            };
            let at = ae::Vec2::new(min.x, top);
            let tile = ae::Vec2::new(size.x, height + under);
            laid += height;
            row += 1;
            if row == 1 {
                // A mouth-down pipe is the SAME head sheet, mirrored — a pipe head
                // drawn right way up under a ceiling reads as standing on nothing.
                props.push(scenery::pipe_prop(
                    &format!("{name}_lip_art"),
                    scenery::PIPE_TOP_SPRITE,
                    at,
                    tile,
                    mouth_down,
                ));
            } else {
                props.push(scenery::pipe_prop(
                    &format!("{name}_body_art_{row}"),
                    scenery::PIPE_BODY_SPRITE,
                    at,
                    tile,
                    false,
                ));
            }
        }
    }

    // Each pit of lava: a top tile for each column, with the top of the lava
    // at the top of the pool's box, and under it the body, as deep as the box.
    // They are in front of the cast: a body that falls in goes into the lava.
    for (name, pool) in scenery::lava_pools_of(room) {
        let (min, size) = (pool.min, pool.max - pool.min);
        let columns = (size.x / T).round().max(1.0) as usize;
        for column in 0..columns {
            // Each tile reaches back under the one before it, as the tiles of
            // a pipe do, so no zoom shows the room between two tiles.
            let under = if column == 0 { 0.0 } else { PIPE_TILE_OVERLAP };
            let at_x = min.x + column as f32 * T - under;
            let wide = T + under;
            // The top of the lava is at the middle row of its frame
            // (`LAVA_SURFACE` in the sprite renderer).
            props.push(scenery::pipe_prop(
                &format!("{name}_top_art_{column}"),
                scenery::LAVA_TOP_SPRITE,
                ae::Vec2::new(at_x, min.y - T * 0.5),
                ae::Vec2::new(wide, T),
                false,
            ));
            let deep = size.y - T * 0.5 + PIPE_TILE_OVERLAP;
            if deep > PIPE_TILE_OVERLAP + 0.5 {
                props.push(scenery::pipe_prop(
                    &format!("{name}_body_art_{column}"),
                    scenery::LAVA_BODY_SPRITE,
                    ae::Vec2::new(at_x, min.y + T * 0.5 - PIPE_TILE_OVERLAP),
                    ae::Vec2::new(wide, deep),
                    false,
                ));
            }
        }
    }
    props
}

// The id is whatever the file says it is now (`GeoId::placement(<the LDtk iid>)`), and the position
// is the authored block's own corner.
//
// the index survives on purpose, for now. Every consumer — the spent set,
// the broken-brick bitset, the dresser — is keyed by `i`, and `i` is the suffix
// of the authored name (`power_block_2` is index 2). That keeps this change to
// the LOOKUP and leaves the rollback-state shapes alone. It also means the
// suffixes must stay dense from 0; `authored_family_count` is what notices when
// they do not.

/// The authored block a CONTACT names, looked up in the room the player is in.
pub fn authored_block_by_id<'a>(world: &'a ae::World, id: &ae::GeoId) -> Option<&'a ae::Block> {
    world.blocks.iter().find(|block| block.id == *id)
}

// `authored_named_blocks` IS GONE  — a by-name index of every authored block,
// `LazyLock`-cached over the embedded world file.
//
// a cached index nothing indexes is a `LazyLock` waiting to be the reason
// somebody asks whether it is rollback state.

// They answered "which position in a Rust array is this block", which is a
// question with no meaning once an author places the blocks: a converter sees one
// entity and cannot know an ordinal, and inserting a block would renumber every
// one after it — including the ones a rollback resource had already recorded as
// spent or broken.
//
// What replaced them is [`authored_block_by_id`] plus
// [`ldtk_vocabulary::block_look_of`]: ask the ROOM which block was struck, then
// ask the BLOCK what kind it is. Position comes from the block's own `aabb`, so a
// block dragged in the editor pops its reward where it now sits.

/// A room's flag, read off the shaft it is drawn as.
///
/// Once the block is authored there is nothing to keep in agreement: the block IS the pole, and the
/// grab band is its own box. Both levels answer through here, so 1-2 did not need a second copy of
/// the rule when it was authored.
///
/// the shaft is the block named exactly `goal_pole`; the finial and the banner
/// wear suffixes and are decoration hung off it.
pub fn authored_pole(room: &RoomSpec) -> flag::FlagPole {
    room_pole(room)
        .unwrap_or_else(|| panic!("room `{}` authors no `{GOAL_POLE_PREFIX}` block", room.id))
}

/// A room's flag, or `None` when the room draws no shaft.
///
/// The flag reads it from the active room every tick, so the goal is always the
/// goal of the room she is in, a rewind included.
pub fn room_pole(room: &RoomSpec) -> Option<flag::FlagPole> {
    // A castle has no pole: its goal is a switch (`castle_end::room_switch`).
    let aabb = room
        .world
        .blocks
        .iter()
        .find(|block| block.name == GOAL_POLE_PREFIX)
        .map(|block| block.aabb)?;
    Some(flag::FlagPole {
        x: (aabb.min.x + aabb.max.x) * 0.5,
        top_y: aabb.min.y,
        base_y: aabb.max.y,
        half_width: (aabb.max.x - aabb.min.x) * 0.5,
    })
}

/// World 1-1's flag.
pub fn goal_pole() -> flag::FlagPole {
    authored_pole(&authored_room(LEVEL_1_1_ROOM_ID))
}

/// Which pole a room finishes on.
///
/// Which room she is in already decides which world she gets
/// ([`provider::mary_o_session_world_entering`]); it decides the goal by the same answer here.
///
/// [`authored_pole`] reads the pole off the room's own `goal_pole` block, which every authored
/// area has to have anyway, so there is nothing left to enumerate: a room with no pole is a
/// loud panic naming the room.
pub fn pole_for_room(room_id: &str) -> flag::FlagPole {
    if room_id == test_course::TEST_COURSE_ROOM_ID {
        // Not an authored area: a Rust-built probe room, which draws its pole
        // as a `goal_pole` block like any authored one.
        authored_pole(&test_course::test_course())
    } else {
        authored_pole(&authored_room(room_id))
    }
}

/// Where to put the middle of a body so that it takes the goal of a room: on
/// the pole near its base, or in the air over the switch of a castle, so that
/// it lands on it. For a harness that ends a level and does not play it.
pub fn goal_entry_for_room(room_id: &str) -> ae::Vec2 {
    if room_id != test_course::TEST_COURSE_ROOM_ID {
        if let Some(switch) = castle_end::room_switch(&authored_room(room_id)) {
            return ae::Vec2::new((switch.min.x + switch.max.x) * 0.5, switch.min.y - 40.0);
        }
    }
    let pole = pole_for_room(room_id);
    ae::Vec2::new(pole.x, pole.base_y - 8.0)
}

/// Start a fresh lap when the mode arrives in another room, or when the replay
/// the level asked for is admitted.
///
/// The goal and where it leads are not copied here: the flag and the departure
/// read them from the active room where they use them, so no copy can be a
/// room behind. Which room the mode is in, and whether it has just arrived, is
/// the engine's `ModeVisit` on the same owner.
///
/// ⛔ A LAP THAT OUTLIVES ITS ROOM KILLS HER. `FlagSequence::driven` is a position
/// in the source room, the pole she slid down, and `run_flag_sequence` writes it
/// onto the body every tick the phase is not `Idle`. The sequence stays
/// `Tallied` while she leaves, so without this the transition put her at the new
/// room's spawn and the next tick put her back at the old pole's coordinates,
/// inside the new geometry. This runs before the flag for that reason.
///
/// A replay starts the lap in the tick it is admitted, for the same reason: the
/// replay has put her at the spawn. Only the level's own replay does this: the
/// engine reports it as its departure's end (`TripEnd::Replayed`), settled
/// before any game rule. A death also replays the room, ends no trip, and
/// keeps the lap it spent (see `spend_lives_on_death`). The first room is not
/// an arrival from anywhere: the owner was built with a fresh lap.
fn begin_a_lap_on_arrival(
    mut owners: bevy::prelude::Query<(
        &mut MaryOLevelState,
        &ambition_platformer2d::session::Departure,
        &ambition_platformer2d::session::ModeVisit,
    )>,
    mut sequences: bevy::prelude::Query<(
        &ambition_platformer2d::platformer::lifecycle::LiveRoomInstance,
        &mut flag::FlagSequence,
        Option<&ambition_platformer2d::session::Departure>,
    )>,
    packs: ambition_platformer2d::content::SelectedPacks,
) {
    use ambition_platformer2d::session::{Departure, TripEnd};
    let rules_row = crate::rules::mary_o_rules(&packs);
    let rules: &crate::rules::MaryORules = &rules_row;
    let Ok((mut level, departure, visit)) = owners.single_mut() else {
        return;
    };
    let replayed = |departure: Option<&Departure>| match departure.and_then(Departure::ended) {
        Some(TripEnd::Replayed { room }) => Some(room),
        _ => None,
    };
    // The mode owner's trip (a warp that found nowhere) replays the room it
    // names; a room's own trip, that room.
    let owners_replay = replayed(Some(departure));
    let mut own_replay = owners_replay.is_some();
    for (room, mut sequence, own) in &mut sequences {
        let this_room = replayed(own).is_some()
            || owners_replay.is_some_and(|replayed| replayed.is_none_or(|replayed| replayed == *room));
        if this_room {
            *sequence = flag::FlagSequence::default();
            own_replay = true;
        }
    }
    // A room she arrives in is a new live room, built with an idle sequence.
    let arrived = visit.arrival() == ambition_platformer2d::session::Arrival::FromAnotherRoom;
    if own_replay || arrived {
        start_a_lap(rules, &mut level);
    }
}

/// A fresh lap of the run: a full clock and the intro card. The room's own
/// sequence goes back to `Idle` beside it, or is new with its room.
fn start_a_lap(rules: &crate::rules::MaryORules, level: &mut MaryOLevelState) {
    level.time_remaining = rules.level.starting_time;
    level.intro_card = rules.level.intro_card_seconds;
}

/// The demo's cast as a catalog resource, for a fixture that wants the forms'
/// sheet rows without the whole provider (the transformation beat reads them to
/// time itself against the art).
pub fn mary_o_character_catalog(
) -> ambition_platformer2d::characters::actor::character_catalog::CharacterCatalog {
    use ambition_platformer2d::characters::actor::character_catalog::{lowered_catalog, CharacterCatalog};
    CharacterCatalog::from_data(
        lowered_catalog(&pack::PACK.prepared())
            .expect("the Mary-O pack states her cast")
            .clone(),
    )
}

/// Register Mary-O's cast: the pack's `character_catalog`. Her three forms, her
/// two walkers and the two plane swarms are each a row that states its sheet,
/// body scale, feel, health, gait, contact damage and policy, and every
/// placement names them by `character_id`. Mary-O is their one provider; the
/// Hall stages them in hosted builds by id from the merged catalog.
///
/// A runtime growth into `mary_o_tall` is a different character, not a mode of
/// this one (§4.3), so each form is its own row and its art is demanded.
///
/// A fixture that needs her characters calls this, so it builds them the way
/// the game does.
pub fn register_mary_o_cast(app: &mut App) {
    pack::PACK
        .cast(provider::MARY_O_EXPERIENCE, Some(provider::MARY_O_CHARACTER_ID))
        // What a Mary-O character that states no verbs can do as an actor.
        .with_actor_default_abilities(
            ambition_platformer2d::engine_core::AbilitySet::classic_actor(),
        )
        .register(app);
}

/// Register Mary-O's immutable authored character fragment in one Bevy `App`,
/// for [`provider::MaryOExperiencePlugin`].
/// Mary-O's presentation: systems that dress her rooms and bodies in
/// `Update`. They sleep while another game is on screen in the hub (no Mary-O
/// room is live then), and run on the frame the router moves.
#[derive(bevy::ecs::schedule::SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MaryOPresentationSet;

pub fn install_mary_o_content(app: &mut App) {
    #[cfg(feature = "render")]
    use bevy::prelude::IntoScheduleConfigs as _;

    app.configure_sets(
        bevy::prelude::Update,
        bevy::prelude::IntoScheduleConfigs::run_if(
            MaryOPresentationSet,
            ambition_platformer2d::game_shell::shell_scope_is_on_screen_or_routing(provider::MARY_O_EXPERIENCE),
        ),
    );
    register_mary_o_cast(app);
    // A build that reads her pack off disk plays an edit to her tuning and
    // her ladder from the next session: both are read where they are used.
    // Her cast is read here, once.
    app.add_plugins(ambition_platformer2d::content::live_reload::EmbeddedPackReloadPlugin {
        pack: &pack::PACK,
        // Each line is read where it is shown.
        live: &[rules::MARY_O_RULES_SCHEMA, forms::MARY_O_FORMS_SCHEMA, text::MARY_O_TEXT_SCHEMA],
        restated: Vec::new(),
    });
    app.add_plugins(ambition_platformer2d::content::live_reload::EmbeddedPackReloadPlugin::launcher_words(
        &pack::PACK,
        text::MARY_O_TEXT_SCHEMA,
        provider::MARY_O_EXPERIENCE,
    ));
    // Seventeen placements, thirty-four actors, and only the prefixed half carried `SnakeShell` /
    // `AiSlop`, so half of 1-1's enemies were un-stompable lookalikes. The ids differed, so the
    // construction plan's duplicate-id check could not see it.
    //
    // one authored placement, one root. The engine builds every authored
    // enemy; this crate only decides what its own archetypes MEAN, keyed off
    // `ActorConfig.brain`. Mary-O stages no room content: the staging
    // registry is for content a room does not author (the duel arena).
    // The flagpole + warp-pipe LOOK: the construction sheets are prop sheets,
    // so the decorative props authored on the level resolve to real art instead
    // of the placeholder quad.
    scenery::register_mary_o_construction_props(app);
    #[cfg(feature = "render")]
    app.add_systems(
        bevy::prelude::Update,
        bevy::prelude::IntoScheduleConfigs::in_set((
            // the bonus blocks' LOOK, and it was in the SIM chain first.
            // Registered beside `bonk_power_blocks` because that is where the
            // powerup rules live — and it mutates RENDER entities, from inside
            // the rollback schedule, which is a category error dressed as
            // tidiness. It drew nothing, the crate's tests passed, and only a
            // capture of the running demo showed the `?`-blocks as plain grey
            // tiles.
            //
            // Presentation reads sim state and writes render components, in
            // `Update`.
            powerups::dress_power_blocks,
            // The look of a bar of fire, for the same reason in `Update`.
            scenery::dress_fire,
            // The switch of a castle, up or down, and its gate.
            castle_end::dress_the_goal,
            pipe::draw_inside_the_pipe
                .after(ambition_platformer2d::render::rendering::actors::sync_visuals)
                .before(ambition_platformer2d::render::rendering::actors::rigged::RiggedDriveSet)
                .before(ambition_platformer2d::render::rendering::BodyOwnedDrawableSync),
        ), MaryOPresentationSet),
    );

    // Mary-O's mutable sim state joins the rollback contract through the same
    // seam engine crates use — here, before either construction path
    // fingerprints the App, so the schema fingerprint (part of the content
    // identity) includes these rows; a non-GGRS shell records metadata only.
    {
        use ambition_platformer2d::rollback::AmbitionRollbackApp;
        app.require_rollback::<MaryOLevelState>("ambition_demo_mary_o", "entity:mary_o_mode_owner")
            .rollback_component_clone_probed::<MaryOLevelState>(
                "ambition_demo_mary_o",
                "content.mary_o_level_state",
                rollback_probes::level_state,
            )
            .rollback_component_clone_probed::<flag::FlagSequence>(
                "ambition_demo_mary_o",
                "content.mary_o_flag_sequence",
                rollback_probes::flag_sequence,
            )
            .rollback_component_clone_probed::<star::PocketQuasar>(
                "ambition_demo_mary_o",
                "content.mary_o_pocket_quasar",
                |quasar| u64::from(quasar.remaining.to_bits()),
            )
            // It is engine state now — `DeathInterlude` / `OutOfPlay` on the body — and the engine
            // registers it, so a game that states death rules cannot forget to make them
            // rollback-safe. ADR 0033.) A snake's shell phase is the shell module's record on
            // the snake body, which the extension host registers (`BodyRecords`).
            // A burning star is authoritative sim state by the strictest reading
            // of it: while it runs, hits do not land, and anything that can make
            // a hit be IGNORED has to survive a rewind or the two sims disagree
            // about whether the player took damage. It rides the player BODY,
            // which the engine already anchors.
            //
            // Its own doc comment said this and it was not done — which matters
            // more than the tidiness: `BodyOffense` IS rollback state, so a star
            // that vanishes across a restore leaves the fact it was writing
            // un-refreshed, and the invincibility silently stops without the
            // pickup ever having been spent.
            // A transit in flight is authoritative sim state — it OWNS the body's
            // position for half a second, so a rewind that dropped it would put a
            // half-swallowed player back on the surface. It rides on the player
            // BODY, which the engine already anchors.
            .rollback_component_clone_probed::<pipe::PipeTransit>(
                "ambition_demo_mary_o",
                "content.mary_o_pipe_transit",
                rollback_probes::pipe_transit,
            )
            // How far out of its pipe a Snake Plant is: it follows its cycle at
            // a limited speed and stays down under a player, so a rewind must
            // put it back where it was.
            .rollback_component_clone_probed::<plant::SnakePlantOut>(
                "ambition_demo_mary_o",
                "content.mary_o_snake_plant_out",
                |out| (u64::from(out.cycle_tick.to_bits()) << 32) | u64::from(out.fraction.to_bits()),
            )
            // WHICH blocks are spent is authoritative: a rewind across the frame
            // a block was struck must leave that block ARMED again, or the same
            // bonk on the re-simulated timeline finds a block that already gave
            // up its pickup and the two sims disagree about what is in the room.
            .rollback_resource_clone_checksum::<powerups::SpentPowerBlocks>(
                "ambition_demo_mary_o",
                "content.mary_o_spent_power_blocks",
                "bevy_ggrs clone snapshot + an order-independent checksum over the spent ids",
                |spent| spent.checksum(),
            )
            // Its BRICK twin, and the same argument exactly: which bricks are broken decides
            // what the room is MADE OF — the feature overlay subtracts them from collision — so
            // a rewind that left a brick broken puts a hole in a wall the other timeline still
            // has.
            .rollback_resource_clone_checksum::<bricks::BrokenBricks>(
                "ambition_demo_mary_o",
                "content.mary_o_broken_bricks",
                "bevy_ggrs clone snapshot + an order-independent checksum over the broken names",
                |broken| broken.checksum(),
            )
            .rollback_component_clone_probed::<pipe::PipeEntryLatch>(
                "ambition_demo_mary_o",
                "content.mary_o_pipe_entry_latch",
                rollback_probes::pipe_entry_latch,
            );
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// The RULES plugin — the same D-C seam Sanic uses, for a different game.
// ─────────────────────────────────────────────────────────────────────────────

/// The level clock, owned by the mode. It rides a `ModeScopedEntity`, so leaving
/// Mary-O's rooms tears it down through the engine's lifetime-scope vocabulary
/// rather than any teardown code in this crate.
#[derive(bevy::prelude::Component, Clone, Copy, Debug, PartialEq)]
pub struct MaryOLevelState {
    /// Counts DOWN from `level.starting_time` (`mary_o_rules.ron`); clamps at zero.
    pub time_remaining: f32,
    /// Running total across flag grabs. `flag_score` scores ONE grab by
    /// contact height; this accumulates them, so the HUD can show a career
    /// total rather than the last banner.
    pub score: u32,
    /// Lives left. For now let's allow lives to go NEGATIVE and the user to play forever, so no
    /// game over screen yet."* This was a `u8` decremented with `saturating_sub`, which floors at
    /// zero — and the floor had a consequence attached: reaching it silently restarted the run and
    /// wiped the score, which is a game over in everything but name and the one thing that sentence
    /// ruled out.
    pub lives: i8,
    /// Seconds left on the level-intro card. Counts down on the sim clock, and
    /// the card is published only while it is positive — an unpublished HUD
    /// slot draws nothing, so the card retires itself.
    pub intro_card: f32,
}

impl MaryOLevelState {
    /// A level as `rules` begin one: its clock, lives and intro card.
    pub fn starting(rules: &crate::rules::MaryORules) -> Self {
        Self {
            time_remaining: rules.level.starting_time,
            score: 0,
            lives: rules.level.starting_lives,
            intro_card: rules.level.intro_card_seconds,
        }
    }
}

/// Mary-O's level rules. ONE system list; a constructor flag decides its gating —
/// [`MaryORulesPlugin::hosted`] when Ambition hosts the demo alongside its own
/// rooms, [`MaryORulesPlugin::global`] when the demo IS the game.
///
/// That two demos with nothing else in common share this exact shape is the D-C
/// pattern's whole point: a mode is a ROOM property, not a latch some plugin owns.
pub struct MaryORulesPlugin {
    /// The rooms these rules govern. The declared rules and every system are
    /// gated by this one value.
    scope: ambition_platformer2d::world::scoped_rules::RulesScope,
}

impl MaryORulesPlugin {
    /// Ambition hosts this demo: every rule sleeps outside Mary-O's rooms.
    pub fn hosted() -> Self {
        Self {
            scope: ambition_platformer2d::world::scoped_rules::RulesScope::Mode(MARY_O_MODE),
        }
    }

    /// The demo IS the game: the rules run unconditionally.
    pub fn global() -> Self {
        Self {
            scope: ambition_platformer2d::world::scoped_rules::RulesScope::EveryRoom,
        }
    }
}

impl Plugin for MaryORulesPlugin {
    fn build(&self, app: &mut App) {
        use bevy::prelude::IntoScheduleConfigs;
        // The player body is BUILT holding the input-gating latch these rules
        // read, so no pass adds it a tick later. It is a required component and
        // not inserted by a system: it is inert on a body these rules do not
        // govern, and a hosted game's player is the same body from room to
        // room.
        app.register_required_components::<
            ambition_platformer2d::platformer::markers::PlayerEntity,
            pipe::PipeEntryLatch,
        >();

        // The vocabulary is a value handed to the conversion now ([`ldtk_vocabulary::vocabulary`]),
        // so a reader that forgets it cannot get a half-populated global — it does not compile.
        // The enemy brains that are modules (the Void Lizard): they act on a
        // body whose placement authors their brain key, so they need no rules
        // scope.
        // The squash module reads her stomp rules from the published pack at
        // each invocation, so an edit to `stomp` reaches it with the pack. A
        // composition with no extension host admits no module, so it needs no
        // port.
        if ambition_platformer2d::extension::ExtensionAppExt::has_extension_host(app) {
            ambition_platformer2d::extension::ExtensionAppExt::install_extension_observation::<
                ambition_demo_mary_o_modules::rules::StompRulesPort,
            >(app, ambition_platformer2d::extension::sdk::phases::BODY_CONTACT, "ambition_demo_mary_o", |world, _| {
                Some(rules::mary_o_rules_of(crate::pack::PACK.selected_in(world)).stomp.observed())
            });
            ambition_platformer2d::extension::ExtensionAppExt::install_extension_observation::<
                ambition_demo_mary_o_modules::rules::ShellRulesPort,
            >(app, ambition_platformer2d::extension::sdk::phases::BODY_CONTACT, "ambition_demo_mary_o", |world, _| {
                Some(rules::mary_o_rules_of(crate::pack::PACK.selected_in(world)).shell.observed())
            });
        }
        for module in ambition_demo_mary_o_modules::modules() {
            ambition_platformer2d::extension::ExtensionAppExt::add_extension_module(app, module);
        }
        let sim = ambition_platformer2d::platformer::schedule::SimScheduleExt::sim_schedule(app);

        // `AMBITION_AUTOPLAY=mary_o`: this game's policy, run only when a host
        // selected it (`scripted_input::install_autoplay`).
        app.add_systems(
            bevy::prelude::Update,
            autoplay::play_mary_o
                .in_set(ambition_platformer2d::scripted_input::AutoplayPolicy)
                .run_if(ambition_platformer2d::scripted_input::autoplay_is(autoplay::AUTOPLAY_GAME)),
        );

        // declared HERE as well as engine-side, because a channel's EMITTER
        // owes its existence: a composition that installs this demo without the
        // full sim-core resources (every one of this crate's own test apps) still
        // runs `bonk_power_blocks`, and an unregistered message fails parameter
        // validation rather than being ignored.
        app.add_message::<ambition_platformer2d::platformer::block_nudge::BlockStruck>();
        // The authoritative attempt-lost fact `spend_lives_on_death` reads. The
        // engine registers it in `SimCoreResourcesPlugin`; a rules-only harness
        // does not, and a missing message is a hard system-param panic rather
        // than a skip. Idempotent, same as the rest of this block.
        app.add_message::<ambition_platformer2d::combat::death_rules::ActorDiedMessage>();
        // `WhenNoParticipantRemains` is the CO-OP value too. With a roster of one that
        // condition is met by the first death, so single player needs no special case — it is
        // the one-element case of the co-op rule, not the base case the co-op rule is an
        // exception to.
        //
        // scoped by the SAME flag that gates her systems. Hosted, these
        // govern the rooms tagged `mary_o` and nothing else. As a bare resource
        // they were a process global inserted at plugin build, and the shell
        // composes her AFTER Sanic — so every Smash match in the shipped host
        // ran under a three-second level replay, in an arena whose rules want
        // `LevelReset::Never`. Standalone, the demo IS the game.
        //
        // The dormancy rule has the same scope. Her enemies patrol, and none of
        // them is worth a brain on the far side of the level. A kicked shell
        // still slides when it is far: dormancy sleeps the brain and clears the
        // control frame, and the shell module asks for the body's velocity on
        // a different channel.
        {
            use ambition_platformer2d::world::scoped_rules::DeclareRulesExt as _;
            let scope = self.scope;
            // Her death replay is the pack's (`assets/data/room_rules.ron`).
            crate::pack::PACK.declare_room_rules(app, scope);
            // Which of her moves throw particles (`assets/data/particle_looks.ron`).
            crate::pack::PACK.declare_particle_looks(app, scope);
            // In her rooms: no named boss encounters (a castle's boss is an
            // enemy body), no dialogue (she has no talk verb), no held items
            // (her spark is her moveset's ranged verb), no fighter specials,
            // no portals, no mounts, no grabs (her grab is her Smash kit's;
            // at home she has no attack) and no player trail. The engine's work
            // for those sleeps there.
            app.declare_rules(
                scope,
                crate::USED_CAPABILITIES,
            );
            // The run button (the Attack slot) runs, whichever body she
            // drives. The cinder beacon relabels the same slot while she
            // wears it (see `run_technique`).
            app.declare_rules(
                scope,
                ambition_platformer2d::characters::action_scheme::DrivenTechniques(vec![
                    movement::run_technique("Run"),
                    // Her ultimate form, on the Utility control.
                    cosmic::transform_technique(),
                ]),
            );
        }
        // The snake stager reads room-load facts and writes spawn requests; the
        // engine registers both in a full app, but a thin rules-only test harness
        // may not, and `add_message` is idempotent.
        app.add_message::<ambition_platformer2d::world::rooms::RoomLoaded>();
        app.add_message::<ambition_platformer2d::actor::SpawnActorRequest>();
        // The snake reset listens to the engine's ONE "put this room back"
        // signal, which a full host emits and a rules-only harness does not.
        app.add_message::<ambition_platformer2d::combat::events::RoomReplayAdmitted>();
        // The snake squash pops a dust burst through the engine's vfx seam; a full
        // app registers this via the presentation plugins, but a thin rules-only
        // harness may not, and `add_message` is idempotent.
        app.add_message::<ambition_platformer2d::vfx::VfxInRoom>();
        // Same story for the cue queue: the brick-break voices through the shared
        // sfx seam, a full app registers this via the audio plugins, and a thin
        // rules-only harness may not. `add_message` is idempotent.
        app.add_message::<ambition_platformer2d::sfx::OwnedSfxMessage>();
        // A sliding snake shell deals damage through the shared `HitEvent` pipeline
        // (the shell module's kinetic hazard); the full app registers this via the engine's damage
        // plugin, but a thin rules-only harness may not. `add_message` is idempotent.
        app.add_message::<ambition_platformer2d::combat::events::HitEvent>();
        // Level progression lives in the canonical gameplay-effects phase. The
        // flag runs before the clock; the cycle emitter runs last so it sees the
        // settled tally and its clock reset is not immediately decremented.
        // The level clock and the flag sequence live on the mode's owner, which
        // the engine brings into being the first tick the mode is live.
        ambition_platformer2d::runtime::install_mode_owner_with::<ambition_platformer2d::content::SelectedPacks, _>(
            app,
            self.scope,
            MARY_O_MODE,
            mary_o_level_owner,
        );
        castle_end::install(app);
        let rules = (
            // The end of a level is its live room's (O5): each room root gets
            // its own idle sequence, which goes with the room.
            flag::give_each_live_room_its_sequence,
            // A new room starts a fresh lap before the flag reads that room's
            // pole, so a sequence never drives the body to the last room's pole.
            begin_a_lap_on_arrival,
            flag::run_flag_sequence,
            // A room has a pole or a switch: one of the two drives her.
            castle_end::run_castle_ending.in_set(castle_end::CastleEnding),
            flag::play_victory_music.run_if(flag::victory_music_is_owed),
            // After the lap of this room starts, so the goal that is taken is
            // the goal of this room and not of the last one.
            castle_end::charges_go_off_on_the_bridge.in_set(castle_end::CastleEnding),
            bricks::drop_planks_when_the_goal_is_taken,
            castle_end::the_lava_takes_the_boss.in_set(castle_end::CastleEnding),
            castle_end::the_gate_opens.in_set(castle_end::CastleEnding),
            castle_end::he_looks_at_her,
            tick_level_clock,
            // Reads the clock the tick above just settled, so a timeout leaves by
            // the SAME door a pit does — as a published death fact, on the frame
            // it happens rather than one late.
            publish_timeout_death,
            // Both roads are facts by the time the life counter runs, so it can
            // treat them identically. What follows the fact — the interlude, the
            // death row, the level reset — is the ENGINE's now (ADR 0033); this
            // crate states the rules in `MaryORulesPlugin::build` and keeps only
            // what is genuinely hers.
            // Each on a death (a peek: see `a_message_waits`).
            spend_lives_on_death.run_if(ambition_platformer2d::engine_core::a_message_waits::<ambition_platformer2d::combat::death_rules::ActorDiedMessage>),
            death::voice_her_death.run_if(ambition_platformer2d::engine_core::a_message_waits::<ambition_platformer2d::combat::death_rules::ActorDiedMessage>),
            death::play_death_music.run_if(death::death_music_is_owed),
            cosmic::the_sky_has_a_top,
            castle_end::the_robot_thanks_her.in_set(castle_end::CastleEnding),
            cycle_level_on_flag_tally,
        )
            .chain()
            .in_set(ambition_platformer2d::platformer::schedule::Platformer2dSimulationPhase::GameplayEffects)
            // The level begins on the tick its owner is born.
            .after(ambition_platformer2d::runtime::ModeOwnersSpawned)
            // A level that asks to leave is carried out the same tick.
            .before(ambition_platformer2d::session::DepartureSet);
        // A checkpoint restore's replay, at its publication, before the
        // departures answer it.
        app.add_systems(
            ambition_platformer2d::combat::events::RestoreConsequences,
            begin_a_lap_on_arrival
                .in_set(ambition_platformer2d::combat::events::RestoreConsequenceSet::Gameplay)
                .after(ambition_platformer2d::session::DepartureOutcomeSet)
                .before(ambition_platformer2d::session::DepartureSet)
                .run_if(ambition_platformer2d::runtime::in_rules_scope(self.scope)),
        );
        // Pipe input is authoritative rollback state on the player body. Entry
        // and transit run after ordinary WorldPrep movement, so the scripted
        // position wins this frame instead of racing the shared integrator.
        let pipe_rules = (
            warp_through_secret_pipe,
            pipe::run_pipe_transits,
            leave_through_a_warp_pipe,
        )
            .chain()
            .in_set(ambition_platformer2d::platformer::schedule::Platformer2dSimulationPhase::PlayerSimulation)
            .after(ambition_platformer2d::damage::PlayerHitResolutionSet);
        // The walkers are registered by `install_mary_o_content`, the single
        // authored-content composition seam shared by direct and shell hosts.
        // Rules consume the staged actors; they do not mutate construction
        // registries after prepared-content fingerprinting.
        // Tag freshly staged enemies, then run each one's stomp mechanic.
        //
        // Both sit BETWEEN the movement phase and the shared body-contact
        // pass, and both edges matter:
        //
        // * `.after(integrate_sim_bodies)` — a stomp is classified from where the
        //   bodies ARE, and the contact pass that follows reads exactly the same
        //   post-movement positions. Read pre-movement instead and the two
        //   disagree by one frame of falling: on the landing frame the contact
        //   pass sees the overlap while the stomp rule saw the player still in
        //   the air, so the enemy stays armed and landing on it HURTS. (That is
        //   not hypothetical — it is the regression that made this edge explicit
        //   rather than an accident of plugin insertion order.)
        // * `.before(apply_actor_contact_damage)` — a stomp resolves the enemy
        //   (snake → inert shell) in time for that pass to skip it, so the
        //   stomper is never also hurt. The AI Slop's squash is a module in
        //   `body_contact`, which has the same two edges.
        // The snake's shell is a module in `body_contact`, which has the same
        // two edges. The plant runs after the movement step, so its path wins,
        // and before the contact pass, so a hidden plant hurts nobody.
        let cronies = plant::run_snake_plants
            // Both edges are PHASES now, which is the same statement without a
            // game crate reaching for two engine function names.
            .in_set(ambition_platformer2d::platformer::schedule::WorldPrepSet::AfterIntegrate)
            .before(ambition_platformer2d::platformer::schedule::WorldPrepSet::ContactDamage);
        // The powerup rules on the two engine primitives: re-arm the ?-blocks on
        // (re)load, pop wand on a head-bonk, and keep the tall form in sync with
        // wearing the wand. The engine's `collect_world_items` (touch → equip) sits
        // between the bonk and the grow — no demo wiring for it.
        // BEFORE the engine's collector, which is the whole point: it equips
        // whatever a body touches, so the only way a Mary-O rule reaches a loose
        // form item is to consume the redundant one first.
        //
        // ⛔ THIS USED TO SAY THE OPPOSITE, AND THE COMMENT WAS THE BUG. It
        // registered on `Update` "so the ordering edge is real (a cross-schedule
        // `.before` is silently vacuous)" — but `collect_world_items` is in the
        // SIM schedule, and the shipped Mary-O host is `fixed_tick()`, so the
        // collector is in `FixedUpdate` and the `Update` edge ordered NOTHING.
        // A fire Mary-O overlapping a loose star wand could be demoted by the
        // collector before the refusal ever ran.
        //
        // ⭐ The slot exists for exactly this: same schedule, between motion and
        // collection, so the edge is a real one.
        let pre_collect_sim =
            ambition_platformer2d::platformer::schedule::SimScheduleExt::sim_schedule(app);
        app.add_systems(
            pre_collect_sim,
            powerups::refuse_a_weaker_form_pickup
                .in_set(ambition_platformer2d::platformer::schedule::WorldItemSet::PreCollect)
                .run_if(ambition_platformer2d::runtime::in_rules_scope(self.scope)),
        );
        let powerups = (
            powerups::bonk_power_blocks,
            powerups::sync_grown_form,
            // The star, after the form sync: collecting the quasar converts a
            // worn token into a timed body state, and `run_star_power` asserts
            // the untouchable fact AFTER the transformation beat has had its say
            // on the same flag this tick (see `star`'s module docs).
            star::begin_star_power,
        )
            .chain()
            .in_set(ambition_platformer2d::platformer::schedule::Platformer2dSimulationPhase::FeatureInteraction);
        // The star's theme is released on the frame `Empowered` leaves the
        // body rather than one frame later, so it follows the engine's
        // `EmpowermentExpiry` (in `GameplayEffects`).
        let after_the_star = (
            // The quasar's own clock first: a star that burns out this tick
            // has withdrawn its grant before the theme looks.
            star::burn_pocket_quasars,
            // Before the theme is decided, not after: victory ENDS the quasar,
            // so by the time `play_star_music` looks there is one claimant
            // rather than two racing for one slot. See
            // `star::end_star_power_at_victory`.
            star::end_star_power_at_victory,
            star::play_star_music.run_if(star::star_music_is_owed),
        )
            .chain()
            .in_set(ambition_platformer2d::platformer::schedule::Platformer2dSimulationPhase::GameplayEffects)
            .after(ambition_platformer2d::combat::empowerment::EmpowermentExpiry);
        // Contact harm in the combat phase, before `CombatSet::Resolve` reads
        // its hit: the hit channel is cleared on a rewind, so a hit is read in
        // the tick that wrote it or never (the in-tick contract). It reads the
        // grant as the tick before left it, after that tick's expiry and the
        // quasar's burn, so the frame a star ends flattens nothing.
        app.add_scoped_systems(
            sim,
            self.scope,
            ambition_platformer2d::combat::empowerment::apply_contact_harm
                .in_set(ambition_platformer2d::platformer::schedule::CombatSet::Materialize),
        );
        // Mary-O's locomotion POLICY and her spark's press edge. Both read the
        // `run` technique edge the control gate accepted; the throttle they set
        // flows through the ordinary body path, replay and rollback included.
        ambition_platformer2d::characters::action_scheme::declare_native_technique_route(app, movement::RUN,
            "ambition_demo_mary_o", "walk_by_default_run_while_held and fire_spark_on_run_press read the held edge");
        ambition_platformer2d::characters::action_scheme::declare_native_technique_route(app, cosmic::TRANSFORM_TECHNIQUE_ID,
            "ambition_demo_mary_o", "toggle_cosmic_form reads the press");
        let gait = (
            movement::walk_by_default_run_while_held(self.scope),
            movement::fire_spark_on_run_press,
        )
            .chain()
            .in_set(ambition_platformer2d::actors::control::AcceptedControlReaders);
        // The bricks — the reactive-block primitive's SECOND consumer: re-arm on
        // (re)load, break the bonked one, and contribute broken bricks to the
        // collision overlay's `removed_block_names` so they stop colliding (and, via
        // the render reconcile, drawing). The contribution runs AFTER the engine's
        // overlay rebuild clears that list — the same slot `contribute_encounter_lock_walls`
        // takes — so the removals survive the per-frame clean slate.
        let bricks = bricks::break_bricks
            .in_set(ambition_platformer2d::platformer::schedule::Platformer2dSimulationPhase::FeatureInteraction);
        let brick_overlay = (
            bricks::contribute_broken_bricks_to_overlay,
            // A struck hidden block stops being pass-through in the SAME slot a
            // broken brick stops being solid — one overlay, both directions.
            powerups::contribute_discovered_hidden_blocks_to_overlay,
        )
            .in_set(ambition_platformer2d::platformer::schedule::FeatureWorldOverlayContributions);
        // Aliased: the fully-qualified path wraps three ways at every call and
        // rustfmt then hides which type is being installed.
        use ambition_platformer2d::session::reset::install_attempt_scoped;
        // Each rule is in her `RulesScopeSet`, whose one condition is asked
        // once a run: a condition on each system was asked once a system
        // (findings F34, P18).
        use ambition_platformer2d::runtime::ScopedSystemsAppExt as _;
        let gate = ambition_platformer2d::runtime::in_rules_scope(self.scope);
        app.add_scoped_systems(sim, self.scope, rules);
        app.add_scoped_systems(sim, self.scope, pipe_rules);
        app.add_scoped_systems(sim, self.scope, cronies);
        app.add_scoped_systems(sim, self.scope, powerups);
        app.add_scoped_systems(sim, self.scope, after_the_star);
        app.add_scoped_systems(sim, self.scope, bricks);
        app.add_scoped_systems(sim, self.scope, gait);
        // The press of her transformation is a technique edge the gate accepted.
        app.add_scoped_systems(
            sim,
            self.scope,
            (
                cosmic::toggle_cosmic_form,
                cosmic::update_cosmic_return_clip.run_if(bevy::prelude::any_with_component::<ambition_platformer2d::combat::transform_beat::TransformBeat>),
                // Only a body whose form is changing has a beat.
                cosmic::come_back_from_the_form
                    .run_if(bevy::prelude::any_with_component::<ambition_platformer2d::combat::transform_beat::TransformBeat>),
            )
                .chain()
                .in_set(ambition_platformer2d::actors::control::AcceptedControlReaders),
        );
        app.add_scoped_systems(
            sim,
            self.scope,
            (cosmic::shorten_her_hit_stop, cosmic::play_cosmic_music.run_if(cosmic::cosmic_music_is_owed))
                .in_set(ambition_platformer2d::platformer::schedule::Platformer2dSimulationPhase::GameplayEffects),
        );
        app.add_scoped_systems(sim, self.scope, brick_overlay);
        // Mary-O's per-attempt block state. Which bricks are smashed and which
        // ?-blocks are spent is exactly the "content-named per-attempt state"
        // `ContentRoomReplayResetSet` exists for; `install_attempt_scoped` puts the
        // resource in the world and on that slot together, so neither can arrive
        // without the other. The cut-rope boss reaches the slot the same way.
        install_attempt_scoped::<bricks::BrokenBricks, _>(app, sim, gate.clone());
        install_attempt_scoped::<powerups::SpentPowerBlocks, _>(app, sim, gate);
    }
}

/// What the mode's owner holds when a level begins.
///
/// The sequence rides the same entity as the clock. The owner is owned by BOTH
/// the mode (it survives in-session room changes) and the active session (it
/// is torn down on a shell relaunch, which a same-mode reload is NOT).
fn mary_o_level_owner(packs: &ambition_platformer2d::content::SelectedPacks) -> MaryOLevelState {
    MaryOLevelState::starting(&crate::rules::mary_o_rules(packs))
}

/// The level clock runs on the SIM clock, so pause and bullet-time slow it exactly
/// as they slow everything else. It clamps at zero rather than going negative.
fn tick_level_clock(
    time: bevy::prelude::Res<ambition_platformer2d::time::WorldTime>,
    mut level: bevy::prelude::Query<(bevy::prelude::Entity, &mut MaryOLevelState)>,
    // The engine's death window, on the BODY (ADR 0033). A level-owned beat
    // could not say which participant is dying once there are two.
    dying: bevy::prelude::Query<&ambition_platformer2d::combat::death_rules::DeathInterlude>,
    // The run is the first player's: its clock stops when her room's level
    // has ended.
    her: bevy::prelude::Query<bevy::prelude::Entity, ambition_platformer2d::platformer::markers::PrimaryPlayerOnly>,
    sequences: bevy::prelude::Query<(&ambition_platformer2d::platformer::lifecycle::LiveRoomInstance, &flag::FlagSequence)>,
    live: ambition_platformer2d::platformer::lifecycle::LiveRooms,
) {
    let anybody_dying = dying.iter().any(|window| window.open());
    for (owner, mut state) in &mut level {
        // Her room; with no player seated, the run's own (the sole live room).
        let her_room = her.iter().next().or(Some(owner)).and_then(|body| live.of(body));
        let ended = sequences.iter().any(|(room, sequence)| Some(*room) == her_room && sequence.active());
        state.intro_card = (state.intro_card - time.sim_dt()).max(0.0);
        // A level whose flag has been grabbed is over. The clock stopping is what
        // turns the remaining time from a threat into a score.
        //
        // A level she just died on is over too, and for the same reason: the
        // attempt has already been decided, and a clock that kept draining
        // through the death beat would eat the fresh attempt's time before she
        // ever got it.
        if ended || anybody_dying {
            continue;
        }
        state.time_remaining = (state.time_remaining - time.sim_dt()).max(0.0);
    }
}

/// End the local player's attempt: spend a life, and take back what the attempt
/// earned her.
///
/// Consume `ActorDiedMessage`, not respawn/reset counters: room loads, replays,
/// and rebuilds also reset bodies but must not spend lives. Combat and terminal
/// kernel hazards publish death; `SafeRespawn`, room replay, and room load do not.
/// Death messages are drained even when no level state is present so an event
/// cannot be charged to a later attempt.
///
/// ⛔⛤ **HER POWERS ARE ATTEMPT-SCOPED, AND NOTHING SAID SO — 2026-09-21.**
/// `sandbox_reset` restores a great deal of body state on a death restart —
/// motion, combat, health — but her form is not body state: `sync_grown_form`
/// derives it from `WornEquipment`, which is PERSISTENT player state that room
/// replay deliberately preserves. So the body was rebuilt small and the
/// equipment immediately grew it back, and she restarted every attempt still
/// holding the wand. Measured: after a real pit death and respawn,
/// `form=mary_o_tall equipment=["star_wand"]`.
///
/// ⭐ THIS IS THE SEAM THAT CAN SAY IT, which is why it lives here rather than
/// in a reset system. Being the place that already knows a DEATH happened — as
/// opposed to a replay, a load or a rebuild, which must all leave her powers
/// alone — is exactly the fact the reset machinery does not have. It already
/// owns the other attempt-scoped facts beside it (`time_remaining`,
/// `intro_card`); the power ladder is one more.
///
/// ⚠ BOTH POWER CLASSES, because they are held differently: the durable ladder
/// is worn equipment, and the quasar has already been spent into its own
/// application (`star::PocketQuasar`) that no longer has an equipment row to
/// remove.
fn spend_lives_on_death(
    mut level: bevy::prelude::Query<&mut MaryOLevelState>,
    bodies: bevy::prelude::Query<
        bevy::prelude::Entity,
        ambition_platformer2d::platformer::markers::PrimaryPlayerOnly,
    >,
    players: bevy::prelude::Query<(), bevy::prelude::With<ambition_platformer2d::platformer::markers::PlayerEntity>>,
    mut deaths: ambition_platformer2d::engine_core::replay_messages::ReplayMessageReader<
        ambition_platformer2d::combat::death_rules::ActorDiedMessage,
    >,
    mut worn: bevy::prelude::Query<
        &mut ambition_platformer2d::characters::equipment::WornEquipment,
    >,
    grants: bevy::prelude::Query<Option<&ambition_platformer2d::combat::empowerment::Empowered>>,
    mut commands: bevy::prelude::Commands,
    packs: ambition_platformer2d::content::SelectedPacks,
) {
    let rules_row = crate::rules::mary_o_rules(&packs);
    let rules: &crate::rules::MaryORules = &rules_row;
    // Drain unconditionally: the cursor must advance even on a frame with no
    // level, or a death that landed during a load would be re-read later and
    // charged to the next attempt.
    //
    // drain FIRST, filter after. The victim filter below needs the body
    // query, and the early returns between here and there must not be allowed to
    // skip the drain — that is the invariant this comment has always been about.
    let victims: Vec<bevy::prelude::Entity> = deaths.read().map(|death| death.victim).collect();

    let Ok(mut level) = level.single_mut() else {
        return;
    };
    // Each player that died starts again with no power.
    for &victim in victims.iter().filter(|victim| players.contains(**victim)) {
        // Clearing the worn set is the whole form revert: `sync_grown_form`
        // reads it, and a size written here would be a second authority for
        // the shape.
        if let Ok(mut worn) = worn.get_mut(victim) {
            worn.rows.clear();
        }
        // The quasar was already spent out of the worn set into its own
        // application, so clearing the rows above cannot reach it: retire it
        // (and only its own grant).
        star::retire_quasar(&mut commands, victim, grants.get(victim).ok().flatten());
    }
    // The lives, the clock and the card are the run's, and the run is the
    // first player's.
    let Some(body) = bodies.iter().next() else {
        return;
    };
    // HER death, not any death. This used to count every `ActorDiedMessage`
    // in the frame, which is right only while one body can die: an enemy dying
    // would have spent one of her lives the moment anything else emitted the
    // fact.
    if !victims.contains(&body) {
        return;
    }

    // Nothing pins her now and the world stops acting on a body that is out of play, so ONE
    // attempt produces ONE death fact by construction — which is what a latch was always a
    // substitute for. no floor and no reset. Not `saturating_sub`: the count is allowed
    // below zero on purpose, and the run carries on with its score.
    level.lives -= 1;
    level.time_remaining = rules.level.starting_time;
    // A fresh attempt gets a fresh card — it is how the player reads how many
    // lives that death cost them.
    level.intro_card = rules.level.intro_card_seconds;
}

/// Running out of time is a death, so it goes out the same door.
///
/// The `Without<OutOfPlay>` filter is the whole re-entrancy guard: her clock is
/// restored when the life is spent, and until then she is already out of play, so
/// this cannot fire twice for one timeout.
fn publish_timeout_death(
    level: bevy::prelude::Query<&MaryOLevelState>,
    // the KINEMATICS are optional on purpose, and this comment is older
    // than this system. Whether an attempt ends must not depend on being able to
    // read a position — a body that EXISTS is what says an attempt was in
    // progress — and requiring more silently skips the whole system for any body
    // without the extra component. (Reintroduced as a hard `&` while this was
    // being rewritten for ADR 0033, and caught within the hour by the fixture
    // that spawns a bare rules-only body: *"the clock hitting zero kills"*, 3
    // lives instead of 2.)
    bodies: bevy::prelude::Query<
        (
            bevy::prelude::Entity,
            Option<&ambition_platformer2d::engine_core::BodyKinematics>,
        ),
        (
            ambition_platformer2d::platformer::markers::PrimaryPlayerOnly,
            bevy::prelude::Without<ambition_platformer2d::combat::death_rules::OutOfPlay>,
        ),
    >,
    mut deaths: bevy::prelude::MessageWriter<
        ambition_platformer2d::combat::death_rules::ActorDiedMessage,
    >,
) {
    let Ok(level) = level.single() else {
        return;
    };
    if level.time_remaining > 0.0 {
        return;
    }
    // No body, no attempt in progress — so nothing to lose. The level owner can
    // exist for frames before a body does, and a clock that reaches zero in that
    // window is a level that never started, not a life the player spent.
    let Some((body, kin)) = bodies.iter().next() else {
        return;
    };
    deaths.write(
        ambition_platformer2d::combat::death_rules::ActorDiedMessage {
            victim: body,
            // Where she stood when the clock beat her, or the origin when nothing
            // can say. The position is presentation — a cue and a VFX burst — and a
            // timeout that cannot name a place is still a timeout.
            pos: kin.map(|kin| kin.pos).unwrap_or_default(),
            // The same anonymous world-killed-you category a pit uses. The engine
            // charges a voluntary reset here too, for the reason its own
            // `death_source_of` gives: no vocabulary exists for "the rules ended
            // your attempt", and inventing one would only be honest if something
            // read it.
            cause: ambition_platformer2d::combat::death_rules::DeathCause {
                source: ambition_platformer2d::combat::HitSource::Hazard,
                attacker: None,
            },
        },
    );
}

/// Start a secret-pipe transit when the player presses into a pipe mouth.
///
/// Entry uses Down and return uses Up, so a held input cannot immediately
/// retrigger the opposite end. `PipeTransit` performs the relocation through the
/// engine transit seam, which reconciles attachment and maneuver state; bodies
/// already in transit are excluded.
fn warp_through_secret_pipe(
    mut commands: bevy::prelude::Commands,
    mut sfx: ambition_platformer2d::sfx::BodySfxWriter,
    // The tubes of the room each body is in.
    room_set: Option<ambition_platformer2d::world::rooms::LiveRoomSpecs>,
    mut bodies: bevy::prelude::Query<
        (
            bevy::prelude::Entity,
            &ae::BodyKinematics,
            &ambition_platformer2d::characters::control::ActorControl,
            &mut pipe::PipeEntryLatch,
            bevy::prelude::Has<ambition_platformer2d::platformer::markers::PrimaryPlayer>,
        ),
        (
            // Every player, so a second one can follow into the bonus area.
            bevy::prelude::With<ambition_platformer2d::platformer::markers::PlayerEntity>,
            bevy::prelude::Without<pipe::PipeTransit>,
            // A body that something holds does not go in: the transit would
            // take the pose from its holder, and give it to nobody at its end.
            bevy::prelude::Without<ae::PoseOwnedExternally>,
        ),
    >,
    packs: ambition_platformer2d::content::SelectedPacks,
) {
    let rules_row = crate::rules::mary_o_rules(&packs);
    let rules: &crate::rules::MaryORules = &rules_row;
    // Body-local locomotion, `+y` toward the feet (screen-down under Mary-O's
    // normal gravity): press toward the ground to go DOWN a pipe, away to go UP.
    const DIR_DEADZONE: f32 = 0.5;

    // THE TUBES OF THE ROOM SHE IS STANDING IN. This read one flat
    // process-global list built from 1-1, so every tube in the game was 1-1's
    // and a pipe authored anywhere else was scenery. `RoomSet` is the same
    // authority the flag and the departure ask — read live rather than cached,
    // because a remembered room id is exactly how the goal pole and the level
    // destination each drifted one room behind.
    //
    // no room, no tubes — and the loop still runs. Returning early here
    // would leave `PipeEntryLatch` holding last frame's press, so the first
    // frame after a session appears could fire a warp off a stale edge. An
    // empty slice enters nothing and clears the latch, which is the same
    // answer a pipeless room gives.
    const NO_ROOM_NO_TUBES: &[PipeTube] = &[];
    const NO_ROOM_NO_WARPS: &[WarpPipe] = &[];

    for (entity, kin, control, mut latch, first_player) in &mut bodies {
        let room = room_set.as_ref().and_then(|set| set.spec_of(entity));
        let tubes = room.map_or(NO_ROOM_NO_TUBES, |spec| tubes_for_room(&spec.id));
        // A pipe to another level ends this one, and the run is the first
        // player's (`leave_through_a_warp_pipe`).
        let warps = room.filter(|_| first_player).map_or(NO_ROOM_NO_WARPS, |spec| warp_pipes_for_room(&spec.id));
        let down = control.0.locomotion.y > DIR_DEADZONE;
        let up = control.0.locomotion.y < -DIR_DEADZONE;
        let body = ae::Aabb::new(kin.pos, kin.size() * 0.5);

        // every AUTHORED tube IN THIS ROOM, not two hand-named ones. Each
        // entrance answers only its own direction — the mouth field says which —
        // so additional authored tubes work without Rust changes in any level, and
        // opposite-direction ends still cannot
        // ping-pong a held press.
        //
        // A pipe to another level is entered by the same press at the same
        // mouth: it has no far pipe, so its transit ends in the pipe.
        let transit = match tube_entered(body, down, up, tubes) {
            Some(tube) => Some(pipe::PipeTransit::begin(rules, 
                kin.pos,
                tube.entrance.centre(),
                tube.exit.arrival(),
                tube.entrance.travel_axis(),
                T,
            )),
            None => warps
                .iter()
                .find(|warp| warp.mouth.entered_by(down, up) && at_mouth(body, warp.mouth.mouth_band()))
                .map(|warp| {
                    pipe::PipeTransit::begin_leaving(rules, kin.pos, warp.mouth.centre(), warp.mouth.travel_axis(), T)
                }),
        };
        let pressed = transit.is_some();
        let rising_edge = pressed && !latch.pressed;
        latch.pressed = pressed;
        let Some(transit) = transit else {
            continue;
        };
        if !rising_edge {
            continue;
        }

        commands.entity(entity).try_insert(transit);
        // The transit has her pose and her control from this tick (see
        // `pipe.rs`).
        ae::claim_pose_hold(&mut commands, entity, ae::PoseHold::Transit);
        ambition_platformer2d::characters::control::claim_control_hold(
            &mut commands,
            entity,
            ambition_platformer2d::characters::control::ControlHold::Transit,
        );
        // H2: the warp is the entering BODY's — she is the one sliding down it.
        sfx.write_for(
            entity,
            ambition_platformer2d::sfx::SfxMessage::Play {
                id: ambition_platformer2d::sfx::SfxId::new(pipe::PIPE_WARP_SFX),
                emitter: (kin.pos).into(),
            },
        );
    }
}

/// The level goes when a pipe that has no far pipe has swallowed her.
///
/// The pipe says WHERE: the room its authored `link` names. The mode owner's
/// [`Departure`](ambition_platformer2d::session::Departure) takes her there, as
/// it does from a goal. The request is made on the first tick of
/// [`pipe::TransitPhase::Leaving`], when the pipe art covers her.
fn leave_through_a_warp_pipe(
    room_set: Option<ambition_platformer2d::world::rooms::LiveRoomSpecs>,
    bodies: bevy::prelude::Query<
        (bevy::prelude::Entity, &pipe::PipeTransit),
        ambition_platformer2d::platformer::markers::PrimaryPlayerOnly,
    >,
    // The mode owner's: a room root carries the departure of its level's end.
    mut owners: bevy::prelude::Query<&mut ambition_platformer2d::session::Departure, bevy::prelude::With<MaryOLevelState>>,
) {
    // No live room: no pipe can be read, and no level can go.
    let Some(room_set) = room_set else {
        return;
    };
    for (entity, transit) in &bodies {
        if transit.phase != pipe::TransitPhase::Leaving || transit.elapsed != 0.0 {
            continue;
        }
        let Some(spec) = room_set.spec_of(entity) else {
            continue;
        };
        // The swallow ends in the pipe she went into.
        let Some(warp) = warp_pipes_for_room(&spec.id)
            .iter()
            .find(|warp| {
                let (min, max) = (warp.mouth.aabb.min, warp.mouth.aabb.max);
                transit.swallowed.cmpge(min).all() && transit.swallowed.cmple(max).all()
            })
        else {
            continue;
        };
        let Ok(mut departure) = owners.single_mut() else {
            continue;
        };
        ambition_platformer2d::platformer::world_log::world_event(format_args!(
            "mary-o warp pipe: `{}` to `{}`",
            spec.id, warp.room
        ));
        departure.leave(ambition_platformer2d::session::Destination::Room(warp.room.clone()));
    }
}

/// The tube a directional press at `body` enters, if any.
///
/// A mouth answers ONLY its own direction — [`PipeHalf::entered_by`] is the
/// rule, and it comes from the authored `mouth` field. Pressing the wrong way,
/// or Interact (which is neither), enters nothing: you no longer warp by bumping
/// a generic button, and two ends needing opposite directions is what stops a
/// held press ping-ponging.
///
/// only an `Entrance` is enterable. Both of the vault's pipes hang from the
/// same ceiling with the same down-facing mouth, so geometry cannot tell the one
/// you rise into from the one you fall out of — the authored `role` does.
fn tube_entered<'a>(
    body: ae::Aabb,
    down: bool,
    up: bool,
    tubes: &'a [PipeTube],
) -> Option<&'a PipeTube> {
    tubes.iter().find(|tube| {
        tube.entrance.entered_by(down, up) && at_mouth(body, tube.entrance.mouth_band())
    })
}

/// Is `body` at `mouth` — lined up with the pipe and touching its open face?
///
/// Two conditions, one for each half of "she is under the pipe and her box is
/// close enough to it":
/// * her CENTRE is inside the pipe's column, not merely a shoulder's worth of
///   box overlapping its edge. A pipe is something you stand in front of, and
///   grazing one is not entering it;
/// * her box reaches the open face, within [`MOUTH_SLACK`].
///
/// The second condition is the one that makes an overhead pipe honest: standing
/// on the vault floor is not enough, you have to reach the lip — grown you touch
/// it standing, small you hop into it.
fn at_mouth(body: ae::Aabb, mouth: ae::Aabb) -> bool {
    let centre = (body.min.x + body.max.x) * 0.5;
    centre >= mouth.min.x
        && centre <= mouth.max.x
        && body.min.y < mouth.max.y
        && body.max.y > mouth.min.y
}

/// Has a tallied level been on screen long enough to leave? The tally has been
/// read (`level.cycle_dwell_seconds`) AND the course-clear cue has played out
/// since the touch (`flag.victory_music_seconds`). Jon, 2026-12-18: a pole's
/// song did not finish before the next level; a castle, which stands in its
/// victory beat before its tally, waited too long.
fn ready_to_leave(rules: &crate::rules::MaryORules, sequence: &flag::FlagSequence) -> bool {
    sequence.tally_dwell >= rules.level.cycle_dwell_seconds
        && sequence.since_touch >= rules.flag.victory_music_seconds
}

/// Once the tally has been read, the level goes where its room says.
///
/// The level says WHEN: `level.cycle_dwell_seconds` (`mary_o_rules.ron`) after the tally, and no sooner than
/// `flag.victory_music_seconds` after the goal was touched, it banks the grab
/// and asks its room's [`Departure`](ambition_platformer2d::session::Departure)
/// for `NextRoom`, with the body of the seat that took the goal. The engine says
/// HOW, as it does for Sanic: from that body's own live room, the room's
/// authored `next_room` (an LDtk level field, so a new area leads somewhere with
/// no line of Rust), or this room again when it names none. It keeps asking
/// until that body's room changes, and it replays this room, with a warning,
/// when the room is not in the session or the trip never arrives.
///
/// Each live room ends and leaves its own level (O5): two castles that end
/// together each send their own taker on, and a level a second player ends
/// moves that player, not her.
///
/// The tally stays `Tallied` while the taker leaves, so the taker is held at
/// the pole and cannot walk away from a finished level. The lap starts again
/// on arrival or on the admitted replay (`begin_a_lap_on_arrival`), and here
/// when the trip ends with neither.
fn cycle_level_on_flag_tally(
    time: bevy::prelude::Res<ambition_platformer2d::time::WorldTime>,
    mut owners: bevy::prelude::Query<&mut MaryOLevelState>,
    // ⛔ THE DWELL IS THE ROOM'S SEQUENCE'S, NOT THIS SYSTEM'S. It was a
    // `Local`, and a Bevy local does not rewind: see
    // [`flag::FlagSequence::tally_dwell`].
    mut rooms: bevy::prelude::Query<(
        &ambition_platformer2d::platformer::lifecycle::LiveRoomInstance,
        &mut flag::FlagSequence,
        &mut ambition_platformer2d::session::Departure,
    )>,
    seats: bevy::prelude::Query<(
        &ambition_platformer2d::platformer::sim_id::SimId,
        &ambition_platformer2d::characters::control::DrivingParticipant,
        &ambition_platformer2d::platformer::lifecycle::InRoomInstance,
    )>,
    packs: ambition_platformer2d::content::SelectedPacks,
) {
    let rules_row = crate::rules::mary_o_rules(&packs);
    let rules: &crate::rules::MaryORules = &rules_row;
    let Ok(mut level) = owners.single_mut() else {
        return;
    };
    let ready = |sequence: &flag::FlagSequence| ready_to_leave(rules, sequence);
    for (room, mut sequence, mut departure) in &mut rooms {
        if !sequence.active() {
            if sequence.since_touch != 0.0 {
                sequence.since_touch = 0.0;
            }
        }
        if !matches!(sequence.phase, flag::FlagPhase::Tallied { .. }) {
            if sequence.tally_dwell != 0.0 {
                sequence.tally_dwell = 0.0;
            }
            if sequence.active() {
                sequence.since_touch += time.sim_dt();
            }
            continue;
        }
        let reading_the_tally = !ready(&sequence);
        sequence.tally_dwell += time.sim_dt();
        sequence.since_touch += time.sim_dt();
        if !ready(&sequence) {
            continue;
        }
        if reading_the_tally {
            // Banked once, on the tick the level asks to leave.
            if let Some(grabbed) = sequence.score() {
                level.score = level.score.saturating_add(grabbed);
            }
            // ⭐ Jon, 2026-08-23, on 1-1 replaying itself: *"logs that indicate
            // major sequences of events is very likely a good idea to have
            // something that is enabled by default."* One line per level.
            ambition_platformer2d::platformer::world_log::world_event(format_args!(
                "mary-o level-complete (score {})",
                level.score
            ));
            // The taker's body, in this room. With none (it left the room,
            // or nobody took the goal), nobody is asked to leave, and the
            // next tick starts the lap again below.
            let taker = seats
                .iter()
                .find(|(_, seat, at)| Some(seat.0) == sequence.taker && at.0 == *room)
                .map(|(sim_id, ..)| sim_id.clone());
            if let Some(taker) = taker {
                departure.leave_with(ambition_platformer2d::session::Destination::NextRoom, taker);
            }
        } else if !departure.is_leaving() {
            // The trip ended with no new room and no admitted replay.
            *sequence = flag::FlagSequence::default();
            start_a_lap(rules, &mut level);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A session in 1-1 whose room claims `mode`: the room set is the only place a
    /// session's mode lives. A real authored room, because the flag rules resolve
    /// the active room's authored area by id.
    fn rooms_in_mode(mode: Option<&str>) -> ambition_platformer2d::world::rooms::RoomSet {
        let mut room = level_1_1(&crate::rules::shipped_rules());
        room.metadata.mode = mode.map(str::to_string);
        ambition_platformer2d::world::rooms::RoomSet::from_parts_or_panic(
            LEVEL_1_1_ROOM_ID,
            vec![room],
            Vec::new(),
        )
    }

    // Seven tests here looked terrain up by the name `level_1_1` gave it —
    // `ground_open_teach`, `stair_up_3`, `secret_pipe`. Terrain is painted into
    // an IntGrid now, and `area create`'s lowering EATS the name (the merged
    // rectangles all come back as `ldtk solid`), so those lookups could not
    // survive the migration and should not: a test that needs the level's fourth
    // ground run to still be CALLED something is pinned to how the level was
    // built, not to what it is.
    //
    // Ask collision rather than art so floor appearance can change independently.

    /// Is any solid or one-way surface covering this world point?
    fn solid_at(room: &RoomSpec, at: ae::Vec2) -> bool {
        room.world.blocks.iter().any(|b| {
            !matches!(b.kind, ae::BlockKind::Hazard)
                && b.aabb.min.x <= at.x
                && b.aabb.max.x >= at.x
                && b.aabb.min.y <= at.y
                && b.aabb.max.y >= at.y
        })
    }

    /// The level's GROUND RUNS as `[from_x, to_x)`, derived from the authored
    /// collision: contiguous spans of solid slab at the ground row. The gaps
    /// between them are the pits, which is what every pit assertion here wants.
    fn authored_ground_runs(room: &RoomSpec) -> Vec<(f32, f32)> {
        let probe_y = SURFACE_HEIGHT - GROUND_TILES * T + T * 0.5;
        let mut runs: Vec<(f32, f32)> = Vec::new();
        let mut x = 0.0f32;
        while x < room.world.size.x {
            if solid_at(room, ae::Vec2::new(x, probe_y)) {
                match runs.last_mut() {
                    Some(run) if (run.1 - x).abs() < T * 0.5 => run.1 = x + T,
                    _ => runs.push((x, x + T)),
                }
            }
            x += T;
        }
        runs
    }

    /// The TOP of the highest solid standing at column `x` above the ground row —
    /// how tall the step, stair or slab there is. `None` where the column is open.
    fn surface_top_at(room: &RoomSpec, x: f32) -> Option<f32> {
        room.world
            .blocks
            .iter()
            .filter(|b| {
                matches!(b.kind, ae::BlockKind::Solid)
                    && b.aabb.min.x <= x
                    && b.aabb.max.x >= x
                    && b.aabb.min.y < SURFACE_HEIGHT
            })
            .map(|b| b.aabb.min.y)
            .min_by(|a, b| a.partial_cmp(b).expect("finite"))
    }

    /// The authored block with this exact name.
    fn authored_named(room: &RoomSpec, name: &str) -> ae::Aabb {
        room.world
            .blocks
            .iter()
            .find(|b| b.name == name)
            .unwrap_or_else(|| panic!("the level authors a `{name}` block"))
            .aabb
    }

    #[test]
    fn mary_o_experience_plugin_installs_her_cast() {
    let sprite_content = ambition_platformer2d::sprite_sheet::test_support::shared_sprites();
        let mut app = App::new();
        app.insert_resource(sprite_content.clone());
        app.add_plugins(provider::MaryOExperiencePlugin);
        let catalog = app
            .world()
            .resource::<ambition_platformer2d::characters::actor::character_catalog::CharacterCatalog>();
        assert!(catalog.get(provider::MARY_O_CHARACTER_ID).is_some());
        // Her three power forms are all catalog characters — the small starting
        // sheet, the grown (star wand) sheet, and the fire (cinder beacon) sheet.
        // Before the fire row existed she wore the grown sheet while spark-powered,
        // so there was no distinct fire look.
        assert!(
            catalog.get("mary_o_tall").is_some(),
            "the grown power form is a catalog character"
        );
        assert!(
            catalog.get("mary_o_fire").is_some(),
            "the fire power form is a catalog character (Jon bug #10)"
        );
        // Solid Snake (the Koopa) is a catalog character, its display name is what
        // the enemy render resolves its sheet by, and — critically — a sheet SPEC
        // must resolve for it. If it does NOT, the loader SKIPS the row entirely
        // (not even deferring it), and the enemy falls back to the generic goblin
        // sheet. This is the guard for "the snakes render as goblins".
        let snake = catalog
            .get("solid_snake")
            .expect("Solid Snake is a catalog row");
        assert_eq!(snake.display_name, pack::PACK.display_name("solid_snake"), "the installed row is the pack's");
        assert!(
            ambition_platformer2d::assets::character_sprites::sheet_for_character_id_in(&sprite_content,
                &Default::default(),
                catalog,
                "solid_snake"
            )
            .is_some(),
            "a sheet spec resolves for solid_snake — else it is skipped and renders as a goblin"
        );
        // AI Slop is the SECOND enemy: the plain stomp-and-die walker. Same guard —
        // its `ai_slop` sheet spec must resolve, or it renders as a goblin too.
        let ai_slop_row = catalog.get("ai_slop").expect("AI Slop is a catalog row");
        assert_eq!(ai_slop_row.display_name, pack::PACK.display_name("ai_slop"), "the installed row is the pack's");
        assert!(
            ambition_platformer2d::assets::character_sprites::sheet_for_character_id_in(&sprite_content,
                &Default::default(),
                catalog,
                "ai_slop"
            )
            .is_some(),
            "a sheet spec resolves for ai_slop — else it is skipped and renders as a goblin"
        );
        // Mary-O Classic is deliberately the run/jump floor only. Wall jump
        // and ground pound are later abilities; the current Hollow-Knight wall
        // bundle and generic fast-fall must not contaminate the core oracle.
        let mary_o_kit = catalog
            .ability_set(provider::MARY_O_CHARACTER_ID)
            .expect("Mary-O authors a grant list");
        assert_eq!(
            mary_o_kit,
            ambition_platformer2d::engine_core::AbilitySet::compose(&[
                ambition_platformer2d::engine_core::AbilityGrant::RunJump,
            ]),
            "Mary-O Classic composes to ordinary horizontal movement + one variable jump"
        );
        assert!(mary_o_kit.jump && mary_o_kit.move_horizontal && mary_o_kit.variable_jump);
        assert!(
            !mary_o_kit.double_jump
                && !mary_o_kit.wall_jump
                && !mary_o_kit.wall_cling
                && !mary_o_kit.fast_fall
                && !mary_o_kit.blink
                && !mary_o_kit.dash
                && !mary_o_kit.fly
                && !mary_o_kit.attack
                // She has one on the Smash grid, which is a rule of that MATCH and reaches her
                // through a different door — a catalog grant list is what a session's own
                // avatar wears, and a seat intersects the CHARACTER DEFINITION with the stage.
                // Naming it here is what keeps the two doors from becoming one.
                && !mary_o_kit.ledge_grab,
            "advanced movement and the full Ambition kit stay out of the classic core"
        );
        // It is an ability now, absent from `NONE` and therefore from any composed grant list — so
        // the classic run-and-jump floor draws exactly two buttons, and her pipes are unaffected
        // because they answer UP or DOWN and never a button (her own rule, in `level_1_2.rs`).
        assert!(
            !mary_o_kit.interact,
            "Mary-O Classic has no talk verb: the game she converges on has none, \
             and a button that does nothing is what put a third control on her \
             phone HUD"
        );

        let mary_o_tuning = catalog
            .axis_tuning(provider::MARY_O_CHARACTER_ID)
            .expect("Mary-O authors an axis tuning");
        let horizontal = match mary_o_tuning.horizontal_law {
            ambition_platformer2d::engine_core::AxisHorizontalLaw::Momentum(params) => params,
            other => panic!("Mary-O must use the momentum law, got {other:?}"),
        };
        assert_eq!(mary_o_tuning.max_run_speed, 300.0);
        assert_eq!(mary_o_tuning.run_accel, 393.75);
        assert_eq!(mary_o_tuning.air_accel, 393.75);
        assert_eq!(horizontal.ground_reverse_accel, 1500.0);
        assert_eq!(
            horizontal.ground_coast_decel, 393.75,
            "the FAITHFUL conversion: classic friction equals classic walk \
             acceleration. An earlier pass stiffened this to 1200 to kill the \
             slide; converging on the source material won."
        );
        assert_eq!(horizontal.air_coast_decel, 0.0);

        let jump = match mary_o_tuning.jump_law {
            ambition_platformer2d::engine_core::AxisJumpLaw::PhasedGravity(params) => params,
            other => panic!("Mary-O must use phased gravity, got {other:?}"),
        };
        assert_eq!(jump.speed_thresholds, [120.0, 187.5, 210.0]);
        assert_eq!(jump.launch_offsets, [-30.0, -15.0, 0.0, 30.0]);
        assert_eq!(jump.held_rise_gravity_scale, 0.2);
        assert_eq!(jump.released_rise_gravity_scale, 1.0);
        assert_eq!(jump.fall_gravity_scale, 1.0);
        assert_eq!(jump.held_phase_min_upward_speed, 240.0);
        assert_eq!(mary_o_tuning.max_fall_speed, 480.0);
        // THE band decision, pinned: a RUNNING jump is her highest jump, exactly
        // as in the original. The top band's cut sits inside her run cap, so all
        // four bands are reachable through ordinary locomotion — none of them is
        // reserved for externally supplied overspeed. Flip this assertion (and
        // the threshold) if the top band is ever meant to be a fling-only reward.
        assert!(
            jump.top_band_speed() < mary_o_tuning.max_run_speed,
            "the top launch band must be reachable by running ({} vs cap {})",
            jump.top_band_speed(),
            mary_o_tuning.max_run_speed
        );
        assert_eq!(
            jump.band_for_side_speed(mary_o_tuning.max_run_speed),
            3,
            "full run selects the top band"
        );
        assert_eq!(
            jump.band_for_side_speed(crate::rules::shipped_rules().walk_throttle * mary_o_tuning.max_run_speed),
            1,
            "a walk selects a lower band, so the two gaits jump differently"
        );
        // The base knob still owns the whole family: every band is an offset
        // from it, so there is exactly ONE ground-jump height authority.
        assert_eq!(
            jump.launch_speed_for_band(mary_o_tuning.jump_speed, 3),
            mary_o_tuning.jump_speed + 30.0
        );
        assert_eq!(mary_o_tuning.coyote_time, 0.0);
        assert_eq!(
            mary_o_tuning.jump_buffer, 0.0,
            "Classic honors only the current press; it adds no pre-landing forgiveness"
        );
        assert_eq!(mary_o_tuning.gravity, 2250.0);
        assert_eq!(
            catalog.axis_tuning("mary_o_tall"),
            Some(mary_o_tuning),
            "growing changes Mary-O's body/art, not her physics profile"
        );
        assert_eq!(
            catalog.axis_tuning("mary_o_fire"),
            Some(mary_o_tuning),
            "the spark form keeps the exact same classic physics"
        );
        let defaults = app
            .world()
            .resource::<ambition_platformer2d::characters::actor::character_catalog::CharacterCatalogDefaults>(
        );
        assert_eq!(
            defaults.for_provider(provider::MARY_O_EXPERIENCE),
            Some(provider::MARY_O_CHARACTER_ID)
        );
    }

    #[test]
    fn no_pit_drops_into_the_secret_vault() {
        let room = level_1_1(&crate::rules::shipped_rules());
        let vault = vault_bounds();
        let runs = authored_ground_runs(&room);
        assert!(runs.len() >= 2, "the level authors ground with pits in it");
        for pair in runs.windows(2) {
            let (left, right) = (pair[0], pair[1]);
            let gap_min = left.1;
            let gap_max = right.0;
            assert!(gap_max > gap_min, "these runs do not bound a pit");
            assert!(
                gap_max <= vault.min.x || gap_min >= vault.max.x,
                "a pit spans [{gap_min}, {gap_max}] and the vault spans \
                 [{}, {}] — falling in the pit lands you in the secret",
                vault.min.x,
                vault.max.x,
            );
        }
    }

    /// The 1-1 grammar, asserted as geometry rather than as a screenshot. An
    /// open teach run, three WIDENING pits, a stepping stone inside the widest,
    /// a stair pyramid, a goal past it. If a future edit flattens the rhythm this
    /// fails — which is what makes it a level design and not a pile of boxes.
    #[test]
    fn level_1_1_carries_the_grammar_it_claims() {
        let room = level_1_1(&crate::rules::shipped_rules());
        let world = &room.world;

        // The spawn sits inside the room, on the open-teach run.
        let s = world.spawn;
        assert!(s.x >= 0.0 && s.x <= world.size.x && s.y >= 0.0 && s.y <= world.size.y);

        // Three pits, WIDENING. A pit is the gap between consecutive ground runs.
        let runs = authored_ground_runs(&room);
        assert!(
            runs.len() >= 4,
            "1-1's grammar is an open run and three pits: got {runs:?}"
        );
        let pits: Vec<f32> = runs.windows(2).map(|p| p[1].0 - p[0].1).collect();
        assert!(
            pits.windows(2).all(|p| p[0] < p[1]),
            "the pit rhythm must WIDEN — each pit charges more for the last one's \
             lesson: {pits:?}"
        );

        // The first platform hangs over SAFE ground: missing it costs nothing.
        let (open_from, open_to) = runs[0];
        let teach_top = SURFACE_HEIGHT - GROUND_TILES * T - 4.0 * T;
        let teach_x = (open_from + open_to) * 0.5;
        assert!(
            room.world.blocks.iter().any(|b| {
                matches!(b.kind, ae::BlockKind::OneWay)
                    && (b.aabb.min.y - teach_top).abs() < T
                    && b.aabb.min.x >= open_from
                    && b.aabb.max.x <= open_to
            }),
            "a jump-height platform must hang over the OPEN run (around x={teach_x}), \
             never over a pit"
        );

        // ...and the same jump is load-bearing exactly once, inside the WIDEST pit:
        // a one-way standing in the gap you cannot clear without it.
        let widest = runs
            .windows(2)
            .max_by(|a, b| {
                (a[1].0 - a[0].1)
                    .partial_cmp(&(b[1].0 - b[0].1))
                    .expect("finite")
            })
            .map(|p| (p[0].1, p[1].0))
            .expect("the level has pits");
        assert!(
            room.world.blocks.iter().any(|b| {
                matches!(b.kind, ae::BlockKind::OneWay)
                    && b.aabb.min.x >= widest.0
                    && b.aabb.max.x <= widest.1
            }),
            "a stepping stone must stand INSIDE the widest pit [{}, {}]",
            widest.0,
            widest.1
        );

        // every FLOATING platform in the level is one-way: you rise through them and never get
        // stuck under one.
        //
        // this filter excluded EVERYTHING and the assertion never ran. It
        // ended `!authored_named_blocks().contains_key(&b.name)`, and that map
        // is keyed by the name of EVERY block in the room — so the predicate was
        // false for all of them and the loop body was unreachable. A check that
        // cannot fail, sitting inside a test that passed.
        //
        // two things it was conflating, now separated. A thin block high
        // in the level is not automatically a platform:
        //
        // - a REACTIVE block is a placement this demo owns and is deliberately
        //   SOLID — you bonk it from below, which is the opposite of admitting
        //   you. Excluded by source, not by name.
        // - a STAIR TOP is thin and high and solid, and correctly so: it has the
        //   pyramid under it. Excluded by FLOATING, which is the property the
        //   rule was always about — "you get stuck under one" can only happen to
        //   something with air beneath it.
        let platform_top = SURFACE_HEIGHT - GROUND_TILES * T - 2.0 * T;
        let floats = |block: &ae::Block| {
            !room.world.blocks.iter().any(|other| {
                other.aabb.min.x < block.aabb.max.x
                    && other.aabb.max.x > block.aabb.min.x
                    && (other.aabb.min.y - block.aabb.max.y).abs() < 1.0
            })
        };
        let mut checked = 0usize;
        for block in room.world.blocks.iter().filter(|b| {
            b.aabb.min.y < platform_top
                && b.aabb.max.y - b.aabb.min.y <= T
                && matches!(b.id.source, ae::GeoSource::TileLayer { .. })
                && floats(b)
        }) {
            checked += 1;
            assert!(
                matches!(block.kind, ae::BlockKind::OneWay),
                "`{}` floats at jump height and is not a one-way — this grammar's \
                 platforms admit from below",
                block.name
            );
        }
        // and the loop has to have RUN. The defect this replaces was an
        // empty loop, so a rule stated over "the whole population" has to say out
        // loud that the population is not empty — otherwise the same failure
        // returns the next time someone tightens the filter.
        assert!(
            checked > 0,
            "no floating terrain platform was checked, so this rule proved \
             nothing — the filter excludes everything again"
        );

        // The pyramid ascends, then descends, and the goal is past both halves.
        let pole = authored_named(&room, "goal_pole");
        let tallest = (0..(room.world.size.x / T) as i32)
            .filter_map(|c| surface_top_at(&room, c as f32 * T + T * 0.5).map(|top| (c, top)))
            .filter(|(_, top)| *top < SURFACE_HEIGHT - GROUND_TILES * T - T)
            .map(|(c, _)| c as f32 * T)
            .collect::<Vec<_>>();
        assert!(
            !tallest.is_empty(),
            "the level raises something above ground height — the pyramid"
        );
        assert!(
            pole.min.x > tallest.iter().cloned().fold(f32::MIN, f32::max),
            "the goal is past the pyramid"
        );
    }

    /// The trench between the double stairs is somewhere an enemy can PACE.
    #[test]
    fn the_trench_between_the_double_stairs_is_wide_enough_to_patrol() {
    let sprite_content = ambition_platformer2d::sprite_sheet::test_support::shared_sprites();
        let room = level_1_1(&crate::rules::shipped_rules());
        let ground_top = SURFACE_HEIGHT - GROUND_TILES * T;
        let raised: Vec<f32> = (0..(room.world.size.x / T) as i32)
            .map(|c| c as f32 * T + T * 0.5)
            .filter(|&x| surface_top_at(&room, x).is_some_and(|top| top < ground_top - T * 0.5))
            .collect();
        assert!(!raised.is_empty(), "the level raises a pyramid");
        // The widest gap between consecutive raised columns IS the trench.
        let trench = raised
            .windows(2)
            .map(|p| p[1] - p[0])
            .fold(0.0f32, f32::max)
            - T;
        let slop_width = ai_slop::ai_slop_half_size(&sprite_content).x * 2.0;
        assert!(
            trench >= slop_width * 4.0,
            "the trench is {trench} wide and a slop is {slop_width} — it needs \
             room to walk, turn, and be run through, not just to fit"
        );
        let pole = room
            .world
            .blocks
            .iter()
            .find(|b| b.name == "goal_pole")
            .expect("the flagpole")
            .aabb;
        assert!(
            pole.min.x > raised.iter().cloned().fold(f32::MIN, f32::max),
            "widening the trench must not push the pyramid into the flagpole"
        );
    }

    /// Every authored enemy has ground under it.
    ///
    /// there is no second place now: the pyramid is authored geometry and
    /// the slop on it are authored placements, so they cannot disagree. What is
    /// still worth checking is the thing an author can get wrong by hand —
    /// dropping an enemy over a pit, where it falls out of the level before it is
    /// ever seen.
    #[test]
    fn every_authored_enemy_has_ground_under_it() {
        let room = level_1_1(&crate::rules::shipped_rules());
        assert!(
            !room.enemy_spawns.is_empty(),
            "the level authors its enemies"
        );
        for spawn in &room.enemy_spawns {
            use ae::AabbExt;
            let at = spawn.aabb.center();
            let ground = (0..40)
                .map(|step| at.y + step as f32 * T)
                .find(|y| solid_at(&room, ae::Vec2::new(at.x, *y)));
            assert!(
                ground.is_some(),
                "`{}` is authored at {at:?} with nothing under it — it falls out of \
                 the level before a player ever sees it",
                spawn.id
            );
        }
    }

    /// Every enemy in the demo names the character it wears.
    ///
    /// That pass is gone: `EnemySpawn` authors a `character_id`, so the world file states its own
    /// cast.
    ///
    /// That is how every enemy in this demo lost its art once already (`07f0fc7cc`) and stayed that
    /// way. So the check is on the AUTHORING, where the answer is unambiguous, rather than on a
    /// picture.
    ///
    /// it asserts against the catalog ids, not against a count: a level that
    /// authors an id nothing in the demo's roster publishes fails.
    ///
    /// What survives here is the half a type cannot decide: whether the named character is one this
    /// demo actually publishes a sheet for.
    #[test]
    fn every_authored_enemy_names_the_character_it_wears() {
        for (label, room) in [("1-1", level_1_1(&crate::rules::shipped_rules())), ("1-2", level_1_2::level_1_2(&crate::rules::shipped_rules()))] {
            assert!(
                !room.enemy_spawns.is_empty(),
                "{label} authors no enemies, so this check would pass by finding \
                 nothing to check"
            );
            for spawn in &room.enemy_spawns {
                let character_id = spawn.payload.character_id.as_str();
                // the list is "what the demo PUBLISHES", and it is four now. It read
                // `ai_slop | solid_snake` and the phrase "the two characters" was baked into
                // the message, so adding the flying pair to 1-2 failed here — correctly, and
                // for the right reason: nothing was publishing their sheets yet.
                assert!(
                    matches!(
                        character_id,
                        ai_slop::AI_SLOP_SHEET_TARGET
                            | snake::SNAKE_SHEET_TARGET
                            | plane::PAPER_PLANE_CHARACTER_ID
                            | plane::CARTESIAN_PLANE_CHARACTER_ID
                            | plant::SNAKE_PLANT_CHARACTER_ID
                            | swallow::LADEN_SWALLOW_CHARACTER_ID
                            | void_lizard::VOID_LIZARD_CHARACTER_ID
                            | void_star::VOID_STAR_CHARACTER_ID
                    ),
                    "{label}'s enemy `{}` wears `{character_id}`, which is not one \
                     of the characters this demo publishes sheets for — it will \
                     draw the placeholder",
                    spawn.id
                );
            }
        }
    }

    #[test]
    fn level_1_1_authors_the_bricks_the_break_runtime_expects() {
        use crate::ldtk_vocabulary::{block_look_of, MaryOBlockLook};
        let room = level_1_1(&crate::rules::shipped_rules());
        let bricks: Vec<&ae::Block> = room
            .world
            .blocks
            .iter()
            .filter(|b| block_look_of(&b.name) == Some(MaryOBlockLook::Brick))
            .collect();
        assert!(!bricks.is_empty(), "the level authors a brick wall");
        for brick in bricks {
            assert!(
                matches!(brick.kind, ae::BlockKind::Solid),
                "`{}` is a brick and must be solid geometry until a bonk breaks it",
                brick.name
            );
            assert_ne!(
                block_look_of(&brick.name),
                Some(MaryOBlockLook::Question),
                "`{}` must not read as a ?-block as well",
                brick.name
            );
        }
    }

    /// The room claims its mode, which is what a hosted `MaryORulesPlugin` wakes on.
    #[test]
    fn level_1_1_claims_the_mary_o_mode() {
        assert_eq!(level_1_1(&crate::rules::shipped_rules()).metadata.mode.as_deref(), Some(MARY_O_MODE));
        assert_ne!(MARY_O_MODE, "sanic", "two demos, two modes, one binary");
    }

    /// Each authored area says its mode and its biome in the LDtk file (the
    /// `mode` and `biome` level fields), not in Rust. No plain block has a
    /// colour of its own: the skin of the biome is its look, and a block
    /// with a colour gets no skin (`spawn_block`). 1-2 and the two vaults
    /// each had a flat colour, and were flat boxes in a room of textured
    /// ground (Jon, 2026-10-11).
    #[test]
    fn each_area_says_its_mode_and_its_biome_in_data() {
        use ambition_platformer2d::sprite_sheet::game_assets::ParallaxTheme;
        for room in authored_levels(&crate::rules::shipped_rules()) {
            assert_eq!(room.metadata.mode.as_deref(), Some(MARY_O_MODE), "{} claims no mode", room.id);
            // One of Mary-O's biomes: a room that names another one, or
            // none, is drawn with the look of another game.
            assert!(
                matches!(
                    ParallaxTheme::named_by_room_metadata(&room.metadata).map(ParallaxTheme::key),
                    Some("starlight" | "stardune" | "starless" | "void_castle")
                ),
                "the biome of {}",
                room.id
            );
            let undressed: Vec<_> = room
                .world
                .blocks
                .iter()
                .filter(|block| ldtk_vocabulary::block_look_of(&block.name).is_none())
                .filter(|block| ldtk_vocabulary::pipe_of(&block.name).is_none())
                .filter(|block| !block.name.starts_with(GOAL_POLE_PREFIX))
                // A prop draws the switch of a castle and its gate, as one draws a pole.
                .filter(|block| block.name != castle_end::GOAL_SWITCH && block.name != castle_end::GOAL_GATE)
                .collect();
            assert!(!undressed.is_empty(), "{} authors no plain block", room.id);
            for block in undressed {
                assert_eq!(block.art_color, None, "{} block `{}` has a colour, so it gets no skin", room.id, block.name);
            }
        }
    }

    /// The level clock counts DOWN on the sim clock and clamps at zero. `hosted()`
    /// gates it on the mode; `global()` does not. The same seam as Sanic's act
    /// timer, for a completely different game — which is the D-C pattern's claim.
    #[test]
    fn hosted_rules_tick_the_level_clock_only_in_mary_o_rooms() {

        fn remaining(app: &mut App) -> Option<f32> {
            let mut q = app.world_mut().query::<&MaryOLevelState>();
            q.iter(app.world()).next().map(|s| s.time_remaining)
        }
        fn shell(rules: MaryORulesPlugin, mode: Option<&str>, dt: f32) -> App {
            let mut app = App::new();
            app.insert_resource(ambition_platformer2d::sprite_sheet::test_support::shared_sprites());
            ambition_platformer2d::engine::add_headless_foundation(&mut app);
            ambition_platformer2d::world::rooms::insert_room_set(
                app.world_mut(),
                rooms_in_mode(mode),
            );
            app.insert_resource(ambition_platformer2d::time::WorldTime::new(0.0, dt));
            app.add_plugins(rules);
            app
        }

        // Hosted, in a Mary-O room: the clock counts DOWN. (`.chain()` puts a sync
        // point between spawn and tick, so the owner ticks on its own first frame.)
        let mut app = shell(MaryORulesPlugin::hosted(), Some(MARY_O_MODE), 1.0);
        app.update();
        app.update();
        assert_eq!(remaining(&mut app), Some(crate::rules::shipped_rules().level.starting_time - 2.0));

        // Hosted, in one of Ambition's own rooms: no owner, no clock.
        let mut app = shell(MaryORulesPlugin::hosted(), None, 1.0);
        app.update();
        assert_eq!(remaining(&mut app), None, "the rules sleep out of mode");

        // Standalone: the demo IS the game, so no mode is needed.
        let mut app = shell(MaryORulesPlugin::global(), None, 1.0);
        app.update();
        assert_eq!(remaining(&mut app), Some(crate::rules::shipped_rules().level.starting_time - 1.0));

        // The clock clamps at zero rather than running negative.
        let mut app = shell(MaryORulesPlugin::global(), None, crate::rules::shipped_rules().level.starting_time * 2.0);
        app.update();
        assert_eq!(remaining(&mut app), Some(0.0));
    }

    /// EVERY AUTHORED ENEMY STARTS FACING LEFT, AND THE FILE IS WHERE IT SAYS SO.
    ///
    /// the construction test one crate down pins the FUNCTION, not the WIRING.
    /// `a_placement_sets_initial_body_facing_on_the_construction_frame` proves a spec carrying
    /// `Left` builds a body facing left; it says nothing about whether Mary-O's world carries
    /// `Left` at all.
    ///
    /// and this is exactly what a regenerate silently drops. The field
    /// lives only in the `.ldtk`; a tool that rebuilds the world from specs
    /// that predate it writes a valid file with every enemy back on the `Right`
    /// default, and every other check passes on it.
    ///
    /// the count guard is not decoration: both loops below hold vacuously in
    /// a world with no enemies, and enemies are the subject.
    #[test]
    fn every_authored_enemy_starts_facing_left() {
        let mut enemies = 0;
        for id in authored_area_ids() {
            let room = authored_room(&id);
            for spawn in &room.enemy_spawns {
                assert_eq!(
                    spawn.payload.facing,
                    ambition_platformer2d::world::rooms::SpawnFacing::Left,
                    "room `{id}` authors an enemy that starts facing right; Mary-O's \
                     enemies walk toward the player, and the `Right` default is what \
                     the authored `facing` field exists to override"
                );
                enemies += 1;
            }
        }
        assert!(
            enemies >= 24,
            "only {enemies} authored enemies across {:?} — this test asserts a \
             property of enemies, so a world that has lost them passes it while \
             measuring nothing",
            authored_area_ids()
        );
    }

    /// A room offers exactly the tubes ITS OWN blocks author.
    ///
    /// A flat list would let a body standing in 1-3 press into 1-1's tube and arrive at 1-1's
    /// coordinates inside 1-3's geometry — a warp into stone rather than a warp that does nothing.
    #[test]
    fn each_room_offers_exactly_the_tubes_its_own_blocks_author() {
        let mut offered_anywhere = 0;
        for id in authored_area_ids() {
            let authored_here = pipe_tubes(&authored_room(&id))
                .expect("every authored area's pipes pair, or the room would not build");
            let links = |tubes: &[PipeTube]| {
                tubes
                    .iter()
                    .map(|tube| tube.link.clone())
                    .collect::<Vec<_>>()
            };
            assert_eq!(
                links(tubes_for_room(&id)),
                links(&authored_here),
                "room `{id}` is offered a tube list that is not its own drawing"
            );
            offered_anywhere += authored_here.len();
        }
        // not decoration: it is what stops this being a check that cannot
        // fail. Both assertions above hold vacuously in a world where NO room
        // authors a pipe, and the whole subject of this test is a pipe.
        assert!(
            offered_anywhere > tubes_for_room(LEVEL_1_1_ROOM_ID).len(),
            "no level outside 1-1 authors a warp tube, so nothing here is a \
             claim about room-scoped tubes at all"
        );
    }

    /// mouth, UP surfaces at the return mouth — and a generic press (Interact,
    /// which is neither direction, or the wrong direction) no longer warps you.
    #[test]
    fn the_pipe_only_answers_the_correct_directional_press() {
        use ambition_platformer2d::engine_core::AabbExt;

        let tubes = tubes_for_room(LEVEL_1_1_ROOM_ID);
        // A small body sitting exactly at a mouth. built from the AUTHORED
        // mouth rather than from a coordinate, so this asks the level where its
        // pipes are instead of restating it.
        let at = |mouth: ae::Aabb| ae::Aabb::new(mouth.center(), ae::Vec2::splat(0.4 * T));
        let on_descent = at(pipe_mouth());
        let under_ascent = at(vault_exit());
        let entered =
            |body, down, up| tube_entered(body, down, up, tubes).map(|tube| tube.link.clone());

        // The intended verbs work, and they reach the tube the level pairs.
        assert_eq!(
            entered(on_descent, true, false).as_deref(),
            Some(DESCENT_LINK),
            "DOWN on the entry pipe takes the descent tube"
        );
        assert_eq!(
            tube_entered(on_descent, true, false, tubes).map(|tube| tube.exit.arrival()),
            Some(vault_arrival()),
            "...and it drops you out of that tube's own exit"
        );
        assert_eq!(
            entered(under_ascent, false, true).as_deref(),
            Some(ASCENT_LINK),
            "UP under the return pipe takes the ascent tube"
        );
        assert_eq!(
            tube_entered(under_ascent, false, true, tubes).map(|tube| tube.exit.arrival()),
            Some(pipe_arrival()),
            "...and surfaces you on that tube's own exit"
        );
        // It must not anymore.
        assert_eq!(
            entered(on_descent, false, false),
            None,
            "Interact / no direction must NOT warp at the entry"
        );
        assert_eq!(entered(under_ascent, false, false), None);
        // The WRONG direction at a mouth does nothing.
        assert_eq!(
            entered(on_descent, false, true),
            None,
            "pressing UP at a mouth you enter by pressing DOWN does nothing"
        );
        assert_eq!(
            entered(under_ascent, true, false),
            None,
            "pressing DOWN at a mouth you enter by pressing UP does nothing"
        );
        // and an EXIT is not an entrance. Standing on the ascent tube's
        // surface pipe — the one you come out of — pressing DOWN enters nothing,
        // which is the whole job of the authored `role`: that pipe is the same
        // shape, in the same slab, with the same up-facing mouth as the descent
        // entrance beside it.
        let ascent_exit = &authored_tube(LEVEL_1_1_ROOM_ID, ASCENT_LINK).exit;
        assert_eq!(
            entered(at(ascent_exit.mouth_band()), true, false),
            None,
            "the pipe you SURFACE out of is not a second way down"
        );
        // Standing on no mouth: nothing warps whatever you press.
        let nowhere = ae::Aabb::new(ae::Vec2::new(2.0 * T, 2.0 * T), ae::Vec2::splat(0.4 * T));
        assert_eq!(entered(nowhere, true, true), None);
    }

    /// A link with one half is refused at load, and it says which.
    ///
    /// this is the check the name convention could not have. Under `warp_pipe_<link>_<up|down>` a
    /// typo'd half still converted and still stood there solid — the only thing that ever noticed
    /// was a test that spelled all four names, so a FIFTH pipe would have been unpaired with
    /// nothing to say so.
    #[test]
    fn a_pipe_with_no_partner_is_refused_by_name() {
        let mut room = level_1_1(&crate::rules::shipped_rules());
        // The typo an author actually makes: one half of `ascent` spelled
        // `ascnet`. Both halves still convert; neither is half of a tube.
        let broken = room
            .world
            .blocks
            .iter_mut()
            .find(|block| {
                ldtk_vocabulary::pipe_of(&block.name).is_some_and(|pipe| {
                    pipe.link == ASCENT_LINK && pipe.mouth == MaryOPipeMouth::Down
                })
            })
            .expect("1-1 authors the ascent tube's vault half");
        broken.name = broken.name.replace(ASCENT_LINK, "ascnet");
        let typo = broken.name.clone();

        let why = pipe_tubes(&room).expect_err("a link with one half is not a tube");
        // the LINKS, quoted as links — not merely the substrings, which the
        // encoded pipe names below would have supplied on their own. That is
        // what a probe caught: the first spelling of this assertion passed over
        // a message that had stopped naming the link at all.
        assert!(
            why.contains("`ascnet`") && why.contains("`ascent`"),
            "the refusal names BOTH orphaned links so the author can see the \
             typo next to what it should have said: {why}"
        );
        assert!(
            why.contains(&typo),
            "and it names the pipe itself, not just a count: {why}"
        );
    }

    /// The vault is a SECRET: reachable only through the pipe, and sealed.
    ///
    /// This is geometry, and geometry is exactly the thing that is invisible in a
    /// headless build and expensive to eyeball in a running one. A vault whose
    /// wall is one tile short, or whose arrival lands inside the stone, is a
    /// silently broken secret — the pipe still "works", you just fall through the
    /// world or get stuck. So: assert the arrival is inside the chamber, that the
    /// chamber is under the ground slab, and that both warp ends actually
    /// overlap a body standing where the player would be.
    #[test]
    fn the_pipe_leads_into_a_sealed_vault_and_back_out() {
    let sprite_content = ambition_platformer2d::sprite_sheet::test_support::shared_sprites();
        use ambition_platformer2d::engine_core::AabbExt;

        let vault = vault_bounds();
        let arrival = vault_arrival();
        let ground_top = SURFACE_HEIGHT - GROUND_TILES * T;
        let authored = level_1_1(&crate::rules::shipped_rules());

        // The vault hangs BELOW the ground slab — that is what makes it secret
        // rather than a visible annex of the level.
        assert!(
            vault.min.y >= ground_top + GROUND_TILES * T,
            "the vault ceiling must be at or under the ground slab; vault top \
             {} vs slab bottom {}",
            vault.min.y,
            ground_top + GROUND_TILES * T
        );

        // Arrival is strictly inside, with room for a body.
        assert!(
            arrival.x > vault.min.x
                && arrival.x < vault.max.x
                && arrival.y > vault.min.y
                && arrival.y < vault.max.y,
            "the pipe drops the player inside the vault, not into its stone: \
             arrival {arrival:?} vs {vault:?}"
        );

        assert!(
            vault.max.y < authored.world.size.y,
            "the vault floor must be inside the world bounds"
        );

        // Leaving the vault surfaces you standing ON the SURFACE EXIT pipe past pit
        // B — a visible pipe, not mid-air. Read the block's top off the AUTHORED
        // level, never the formula it was built from.
        let surface_exit = authored_tube(LEVEL_1_1_ROOM_ID, ASCENT_LINK).exit.aabb;
        assert!(
            pipe_arrival().x > surface_exit.min.x
                && pipe_arrival().x < surface_exit.max.x
                && pipe_arrival().y <= surface_exit.min.y,
            "the vault surfaces you standing on the exit pipe, not mid-air: \
             arrival {:?} vs pipe {surface_exit:?}",
            pipe_arrival()
        );
        // The return pipe hangs from the vault ceiling, so a player cannot stand
        // ON it — they stand UNDER it and press UP. Assert from where a body
        // actually ends up: on the vault FLOOR, beneath the pipe. Read the floor
        // off the AUTHORED level, never recompute it from the formula it was
        // supposed to use — recomputing tests the intent and passes no matter
        // where the geometry actually ended up. (An earlier version of this test
        // stood the body on the return pipe's top face; that face is now the
        // ceiling, and standing there is not a thing a player can do.)
        let vault_floor = level_1_1(&crate::rules::shipped_rules())
            .world
            .blocks
            .iter()
            .find(|b| b.name == "vault_floor")
            .expect("the vault has a floor")
            .aabb
            .min
            .y;
        // You enter a pipe by TOUCHING its mouth, so the pipe is hung at exactly
        // the height where a GROWN body standing on that floor reaches its lip.
        let standing = |size: ae::Vec2, x: f32| {
            ae::Aabb::new(ae::Vec2::new(x, vault_floor - size.y * 0.5), size * 0.5)
        };
        let under = vault_exit().center().x;
        assert!(
            at_mouth(standing(powerups::tall_body_size(&sprite_content), under), vault_exit()),
            "a GROWN body standing on the vault floor under the return pipe must \
             reach its mouth, or the press can never fire and the vault is a \
             one-way trip: mouth {:?}, floor {vault_floor}",
            vault_exit()
        );
        // ...and standing OFF to the side is not, however close: a mouth is a
        // place on the pipe, not a region of the room it hangs in.
        assert!(
            !at_mouth(
                standing(
                    powerups::tall_body_size(&sprite_content),
                    under + (vault_exit().max.x - vault_exit().min.x)
                ),
                vault_exit()
            ),
            "standing beside the return pipe must NOT enter it: mouth {:?}",
            vault_exit()
        );
        // The small form does not reach a lip hung for the grown one — she hops
        // into it. That is the shape of the rule, not a gap in it: the trigger is
        // contact with the pipe, so a body that is not touching does not warp.
        // (While the mouth was a band on the FLOOR, every body standing anywhere
        // in the pipe's column warped, which is what read as loose.)
        let small = ae::movement::default_player_body_size();
        assert!(
            !at_mouth(standing(small, under), vault_exit()),
            "the small form standing flat-footed is not touching a lip hung at \
             grown head height: mouth {:?}",
            vault_exit()
        );
        let hopped = {
            let flat = standing(small, under);
            ae::Aabb::new(flat.center() - ae::Vec2::new(0.0, T), flat.half_size())
        };
        assert!(
            at_mouth(hopped, vault_exit()),
            "...but a hop of one tile puts her head in the mouth: mouth {:?}",
            vault_exit()
        );

        // The level really does carry BOTH pipes and the coins that reward them. A warp whose mouth
        // you cannot see is not a warp, and no assertion about the ZONE would have caught it.
        let room = level_1_1(&crate::rules::shipped_rules());
        let authored_pipes: Vec<_> = pipe_halves_of(&room)
            .into_iter()
            .map(|(half, pipe)| (pipe.link, pipe.role, half.aabb))
            .collect();
        assert!(
            authored_pipes
                .iter()
                .any(|(link, role, _)| link == DESCENT_LINK && *role == MaryOPipeRole::Entrance),
            "the entrance pipe is authored into the level; got {authored_pipes:?}"
        );
        // the vault's return pipe is a BLOCK, asked for through the tube table
        // rather than by name — but it is still the block, not a zone, which is
        // the whole point of the assertion below it.
        let return_pipe = authored_tube(LEVEL_1_1_ROOM_ID, ASCENT_LINK).entrance.aabb;
        // The mouth IS the pipe's open face: exactly its width, straddling its lip.
        // Not a nearby region that happens to be under it — that is the difference
        // between "press up while touching the pipe" and "press up somewhere below
        // the pipe", and only the first one reads as entering anything.
        assert!(
            (vault_exit().min.x - return_pipe.min.x).abs() < 1.0
                && (vault_exit().max.x - return_pipe.max.x).abs() < 1.0,
            "the exit mouth spans the return pipe's own width: mouth {:?} vs pipe \
             {return_pipe:?}",
            vault_exit()
        );
        assert!(
            vault_exit().min.y < return_pipe.max.y && vault_exit().max.y > return_pipe.max.y,
            "and it straddles that pipe's LIP — its open bottom face, the part she \
             touches — not the floor several tiles below it: mouth {:?} vs pipe \
             {return_pipe:?}",
            vault_exit()
        );
        // What has to stay true is that the reward for finding the pipe EXISTS and is reachable —
        // inside the chamber rather than buried in its stone. selected by WHERE THEY ARE, not by
        // what they are called. An authored pickup's id is its LDtk iid (`PickupSpawn-106857`),
        // not a name the generator chose — so a filter on `vault_coin_` found nothing while all
        // eight coins sat in the chamber. The invariant is the reward itself: the secret holds
        // currency, inside the room you reach by pipe.
        let coins: Vec<_> = room
            .placements
            .iter()
            .filter(|p| {
                let at = p.aabb.center();
                matches!(
                    p.schema,
                    ambition_platformer2d::entity_catalog::placements::PlacementSchema::Pickup(_)
                ) && at.x > vault.min.x
                    && at.x < vault.max.x
                    && at.y > vault.min.y
                    && at.y < vault.max.y
            })
            .collect();
        assert!(
            !coins.is_empty(),
            "the vault is stocked — the whole reward for finding the pipe"
        );
    }

    /// A pipe you go INTO always has a pipe you come OUT of.
    ///
    /// 1. The descent pipe had NO output pipe — you pressed down on a pipe and
    ///    materialized in open stone, with nothing at the far end to come out of.
    /// 2. The vault's return pipe STOOD ON THE FLOOR pointing up out of solid rock,
    ///    when the way it leads is up through the ceiling.
    /// 3. Its surface pipe was across the pit instead of above it, so the "tube"
    ///    bent sideways through the ground for no reason a player could read.
    ///
    /// (1) is the universal rule and the only one that is really about pipes:
    /// wherever a warp puts you, there is a pipe there to come out of. A pipe whose
    /// far end is in another room may well be nowhere near its entrance — what has
    /// to hold is that it READS as connected, which means arriving at a visible
    /// mouth.
    ///
    /// (2) and (3) are the SAME-ROOM rule. Both of level 1-1's tubes are one
    /// physical object inside one room — a tube through the ground slab — so their
    /// halves are genuinely connected and must line up: matching columns, one
    /// hanging from the vault ceiling and one standing on the slab. That is a
    /// property of these tubes, not of every pipe the engine will ever host.
    #[test]
    fn a_pipe_you_enter_always_has_a_pipe_you_come_out_of() {
    let sprite_content = ambition_platformer2d::sprite_sheet::test_support::shared_sprites();
        let room = level_1_1(&crate::rules::shipped_rules());
        let vault = vault_bounds();
        let ground_top = SURFACE_HEIGHT - GROUND_TILES * T;
        let tubes = pipe_tubes(&room).expect("1-1's pipes pair up");
        assert_eq!(
            tubes.len(),
            2,
            "1-1 authors the descent and the ascent; got {:?}",
            tubes.iter().map(|t| &t.link).collect::<Vec<_>>()
        );
        let vault_floor = room
            .world
            .blocks
            .iter()
            .find(|b| b.name == "vault_floor")
            .expect("the vault has a floor")
            .aabb
            .min
            .y;
        let tall = powerups::tall_body_size(&sprite_content).y;

        for tube in &tubes {
            let link = &tube.link;
            let halves = [&tube.entrance, &tube.exit];
            // SAME-ROOM rule: these two tubes each pierce the slab inside one
            // room, so each is one physical object and its halves must line up. A
            // tube whose far end lived in a DIFFERENT room would be exempt — it
            // only has to read as connected, which the arrival check below covers.
            let (surface, under) = (
                halves
                    .iter()
                    .find(|half| half.mouth == MaryOPipeMouth::Up)
                    .unwrap_or_else(|| panic!("the `{link}` tube has a surface half")),
                halves
                    .iter()
                    .find(|half| half.mouth == MaryOPipeMouth::Down)
                    .unwrap_or_else(|| panic!("the `{link}` tube has a vault half")),
            );
            assert!(
                (surface.aabb.min.x - under.aabb.min.x).abs() < 1.0
                    && (surface.aabb.max.x - under.aabb.max.x).abs() < 1.0,
                "the `{link}` tube's two halves must share a column: {:?} vs {:?}",
                surface.aabb,
                under.aabb
            );
            // The surface half stands ON the ground slab...
            assert!(
                (surface.aabb.max.y - ground_top).abs() < 1.0,
                "the `{link}` tube's surface half must stand on the ground slab, \
                 not float: {:?}",
                surface.aabb
            );
            // ...and the vault half HANGS FROM THE CEILING, which is that same slab.
            assert!(
                (under.aabb.min.y - vault.min.y).abs() < 1.0,
                "the `{link}` tube's vault half must hang from the vault ceiling — \
                 a pipe that leads UP cannot stand on the floor: {:?} vs ceiling {}",
                under.aabb,
                vault.min.y
            );

            // A vault half REACHES DOWN to her, because you enter a pipe by
            // TOUCHING its mouth. Both bounds are forced: clear her tallest form
            // or she cannot walk under it (and so can never reach the lip at all),
            // but stay within touching distance of that same form or the mouth
            // floats above every reachable head and pressing UP becomes a button
            // that works in a column of air.
            let clearance = vault_floor - under.aabb.max.y;
            assert!(
                clearance > tall,
                "the `{link}` tube's vault lip must clear Mary-O's TALL form \
                 ({tall}px) or she cannot walk under it: {clearance}px"
            );
            assert!(
                clearance - tall < MOUTH_SLACK,
                "...and must hang within touching distance of that form's head, or \
                 she can stand under it and still not be at its mouth: {clearance}px \
                 leaves a {}px gap, slack is {MOUTH_SLACK}px",
                clearance - tall
            );

            // THE UNIVERSAL RULE: each warp delivers you at a visible pipe's
            // MOUTH, not into bare stone. This is the half that would still have
            // to hold for a pipe whose far end is in another room entirely.
            let (arrival, out_of) = (tube.exit.arrival(), tube.exit.aabb);
            assert!(
                arrival.x > out_of.min.x && arrival.x < out_of.max.x,
                "the `{link}` tube must deliver you in its exit pipe's column: \
                 {arrival:?} vs pipe {out_of:?}"
            );
            match tube.exit.mouth {
                // A lip overhead: you fall out of it, just clear of the face.
                MaryOPipeMouth::Down => assert!(
                    arrival.y >= out_of.max.y,
                    "the `{link}` tube's exit hangs mouth-down, so it must drop you \
                     out BELOW its lip: {arrival:?} vs pipe {out_of:?}"
                ),
                // A lip you stand on: you arrive on top of it.
                MaryOPipeMouth::Up => assert!(
                    arrival.y <= out_of.min.y,
                    "the `{link}` tube's exit opens upward, so it must put you ON \
                     TOP of it: {arrival:?} vs pipe {out_of:?}"
                ),
            }
        }
    }

    /// The vault ceiling is unbroken — no surface pit punches a hole into it.
    ///
    /// The vault's ceiling IS the level's ground slab. If any surface PIT sits over
    /// the vault's x-range, the pit's gap in the slab is a hole straight into the
    /// secret: a body that falls into that pit drops into the vault instead of
    /// dying, and from inside you see daylight through the ceiling. That is exactly
    /// what shipped — the 14-tile vault reached under pit B — and no existing test
    /// caught it, because they all checked the pipes and the arrival, never the
    /// roof. Sample across the whole vault width; every column must sit under the
    /// slab, never over a pit.
    #[test]
    fn the_vault_ceiling_is_unbroken_no_pit_opens_a_hole() {
        let vault = vault_bounds();
        let ground_top = SURFACE_HEIGHT - GROUND_TILES * T;
        let room = level_1_1(&crate::rules::shipped_rules());
        // ASK THE COLLISION, not the name. Terrain is painted into an IntGrid
        // and the merged blocks carry no `ground_*` name to match on — and the
        // question was never about names: is there slab over the secret at this
        // column, whatever drew it.
        let slab_covers = |x: f32| solid_at(&room, ae::Vec2::new(x, ground_top + T * 0.5));
        let mut x = vault.min.x;
        while x <= vault.max.x {
            assert!(
                slab_covers(x),
                "the vault ceiling has a HOLE at x={x}: a surface pit sits above the \
                 secret, so a faller drops into it (vault {vault:?})"
            );
            x += 4.0;
        }
    }

    /// A standalone Mary-O (`global()`) refuses a weaker form pickup too. The
    /// refusal was gated on her mode tag while every other rule read the
    /// plugin's scope, so in an untagged room a loose wand demoted fire Mary-O.
    #[test]
    fn a_standalone_mary_o_refuses_a_weaker_form_pickup() {
        let mut app = App::new();
        app.insert_resource(ambition_platformer2d::sprite_sheet::test_support::shared_sprites());
        ambition_platformer2d::engine::add_headless_foundation(&mut app);
        ambition_platformer2d::world::rooms::insert_room_set(
            app.world_mut(),
            rooms_in_mode(None),
        );
        app.insert_resource(ambition_platformer2d::time::WorldTime::default());
        app.add_message::<ambition_platformer2d::combat::death_rules::ActorDiedMessage>();
        app.add_plugins(MaryORulesPlugin::global());
        let at = ambition_platformer2d::engine_core::Vec2::new(100.0, 100.0);
        let item = app
            .world_mut()
            .spawn(ambition_platformer2d::world_items::WorldItem::equipping(
                powerups::star_wand(&crate::forms::shipped_forms()),
                at,
                ambition_platformer2d::engine_core::Vec2::splat(8.0),
            ))
            .id();
        app.world_mut().spawn((
            ambition_platformer2d::platformer::markers::PrimaryPlayer,
            ambition_platformer2d::platformer::markers::PlayerEntity,
            ambition_platformer2d::engine_core::BodyKinematics {
                pos: at,
                canonical_size: ambition_platformer2d::engine_core::Vec2::new(30.0, 48.0),
                ..Default::default()
            },
            ambition_platformer2d::characters::equipment::WornEquipment::new(vec![
                powerups::cinder_beacon(&crate::forms::shipped_forms()),
            ]),
        ));
        for _ in 0..3 {
            app.update();
        }
        assert!(
            app.world().get_entity(item).is_err(),
            "a standalone Mary-O left the redundant wand for the collector, which \
             would demote her from fire to tall"
        );
    }

    /// A death spends a life, and running out of time is a death.
    ///
    /// Drives [`ActorDiedMessage`] — the engine's authoritative attempt-lost
    /// fact, published by the hit resolver for combat deaths and by
    /// `publish_kernel_reset_death` for the pit/drown/hazard reset that never
    /// reaches the resolver.
    #[test]
    fn a_death_or_a_timeout_spends_a_life_and_zero_is_not_a_floor() {

        fn shell(dt: f32) -> App {
            let mut app = App::new();
            app.insert_resource(ambition_platformer2d::sprite_sheet::test_support::shared_sprites());
            ambition_platformer2d::engine::add_headless_foundation(&mut app);
            ambition_platformer2d::world::rooms::insert_room_set(
                app.world_mut(),
                rooms_in_mode(None),
            );
            app.insert_resource(ambition_platformer2d::time::WorldTime::new(0.0, dt));
            app.add_message::<ambition_platformer2d::combat::death_rules::ActorDiedMessage>();
            app.add_plugins(MaryORulesPlugin::global());
            app.world_mut().spawn((
                ambition_platformer2d::engine_core::BodyLifeStats::default(),
                ambition_platformer2d::platformer::markers::PlayerEntity,
                ambition_platformer2d::platformer::markers::PrimaryPlayer,
            ));
            app
        }
        fn kill(app: &mut App) {
            // The life counter charges HER death, so the fixture has to say the
            // body died — an unattributed death now spends nothing, correctly.
            let victim = app
                .world_mut()
                .query_filtered::<bevy::prelude::Entity, bevy::prelude::With<ambition_platformer2d::platformer::markers::PrimaryPlayer>>()
                .iter(app.world())
                .next()
                .expect("the fixture spawns the primary player before killing it");
            app.world_mut().write_message(
                ambition_platformer2d::combat::death_rules::ActorDiedMessage {
                    victim,
                    pos: ambition_platformer2d::engine_core::Vec2::ZERO,
                    cause: ambition_platformer2d::combat::death_rules::DeathCause {
                        source: ambition_platformer2d::combat::HitSource::Hazard,
                        attacker: None,
                    },
                },
            );
        }
        fn level(app: &mut App) -> (i8, u32, f32) {
            let mut q = app.world_mut().query::<&MaryOLevelState>();
            let s = q.iter(app.world()).next().expect("the mode owner exists");
            (s.lives, s.score, s.time_remaining)
        }

        // ── A death spends exactly one life ──────────────────────────────────
        let mut app = shell(0.0);
        app.update();
        assert_eq!(level(&mut app).0, crate::rules::shipped_rules().level.starting_lives, "no death, no cost");

        kill(&mut app);
        app.update();
        assert_eq!(
            level(&mut app).0,
            crate::rules::shipped_rules().level.starting_lives - 1,
            "she died, so a life is spent"
        );

        // No further deaths reported: the cost does not repeat per frame.
        app.update();
        app.update();
        assert_eq!(
            level(&mut app).0,
            crate::rules::shipped_rules().level.starting_lives - 1,
            "a life is spent per death, not per frame after one"
        );

        // ── Running out of time is a death, and refills the clock ────────────
        let mut app = shell(crate::rules::shipped_rules().level.starting_time * 2.0);
        app.update();
        let (lives, _, remaining) = level(&mut app);
        assert_eq!(lives, crate::rules::shipped_rules().level.starting_lives - 1, "the clock hitting zero kills");
        assert_eq!(
            remaining, crate::rules::shipped_rules().level.starting_time,
            "and the clock refills, which is also what disarms the timeout so it \
             cannot spend every remaining life on consecutive frames"
        );

        let mut app = shell(0.0);
        app.update();
        {
            let mut q = app.world_mut().query::<&mut MaryOLevelState>();
            let mut state = q.iter_mut(app.world_mut()).next().unwrap();
            state.lives = 0;
            state.score = 4200;
        }
        kill(&mut app);
        app.update();
        let (lives, score, remaining) = level(&mut app);
        assert_eq!(lives, -1, "the count goes below zero rather than stopping");
        assert_eq!(
            score, 4200,
            "and the run keeps its score, because nothing ended"
        );
        assert_eq!(remaining, crate::rules::shipped_rules().level.starting_time, "on a fresh clock, like any death");
    }

    /// A replay's own body reset must not read as a death.
    ///
    /// This stands in for the replay consumer by doing the one thing it does to
    /// the body — bumping the respawn counter — and then asserting that nothing
    /// happens. That is the whole claim: the counter is no longer an input to
    /// life accounting, so no caller of `reset_body_clusters` can spend a life.
    ///
    /// NOTE ON SCOPE: this composes Mary-O's rules, not the real host consumer,
    /// which lives in `ambition_app` and is unreachable from this crate. The
    /// hosted end-to-end proof is still open — see the demo's planning doc.
    #[test]
    fn a_replay_reset_is_not_a_death_so_lives_cannot_drain() {

        let mut app = App::new();
        app.insert_resource(ambition_platformer2d::sprite_sheet::test_support::shared_sprites());
        ambition_platformer2d::engine::add_headless_foundation(&mut app);
        ambition_platformer2d::world::rooms::insert_room_set(
            app.world_mut(),
            rooms_in_mode(None),
        );
        app.insert_resource(ambition_platformer2d::time::WorldTime::new(0.0, 0.0));
        app.add_message::<ambition_platformer2d::combat::death_rules::ActorDiedMessage>();
        app.add_plugins(MaryORulesPlugin::global());
        let body = app
            .world_mut()
            .spawn((
                ambition_platformer2d::engine_core::BodyLifeStats::default(),
                ambition_platformer2d::platformer::markers::PlayerEntity,
                ambition_platformer2d::platformer::markers::PrimaryPlayer,
            ))
            .id();
        app.update();
        assert_eq!(
            level_lives(&mut app),
            crate::rules::shipped_rules().level.starting_lives,
            "a fresh level starts on three lives"
        );

        // Every caller of `reset_body_clusters` looks like this from the
        // outside: a room replay, a room load, a sandbox reset, an avatar
        // rebuild. None of them is a death.
        for _ in 0..8 {
            app.world_mut()
                .get_mut::<ambition_platformer2d::engine_core::BodyLifeStats>(body)
                .unwrap()
                .resets += 1;
            app.update();
        }

        assert_eq!(
            level_lives(&mut app),
            crate::rules::shipped_rules().level.starting_lives,
            "eight body resets with no death reported must cost NOTHING — under \
             the old counter inference this had already drained and wrapped the \
             lives counter"
        );
    }

    fn level_lives(app: &mut App) -> i8 {
        let mut q = app.world_mut().query::<&MaryOLevelState>();
        q.iter(app.world())
            .next()
            .expect("the mode owner exists")
            .lives
    }

    /// The level loops: a settled tally rearms the level after a dwell. The
    /// tally holds for `level.cycle_dwell_seconds` (`mary_o_rules.ron`) before the sequence returns to `Idle`
    /// and the clock refills — that reset is what the cycle emitter does on the
    /// same line it writes `RoomReplayRequested` (so observing the reset proves the
    /// emit ran), and it must NOT fire early or the tally would never be seen.
    /// The flag is the pole of the room she is in, read where it is used.
    ///
    /// Nothing installs it: a session that opens in 1-2 grabs 1-2's pole on its
    /// first ticks, and 1-1's pole means nothing there. The pole was a resource
    /// installed from the entry room and copied again on each room change, so a
    /// tick that read it before the copy read the last room's pole.
    #[test]
    fn the_flag_is_the_pole_of_the_room_she_is_in() {
        fn grabs_at(at: flag::FlagPole) -> bool {
            let mut app = App::new();
            app.insert_resource(ambition_platformer2d::sprite_sheet::test_support::shared_sprites());
            ambition_platformer2d::engine::add_headless_foundation(&mut app);
            ambition_platformer2d::world::rooms::insert_room_set(
                app.world_mut(),
                ambition_platformer2d::world::rooms::RoomSet::from_parts_or_panic(
                    level_1_2::LEVEL_1_2_ROOM_ID,
                    vec![level_1_1(&crate::rules::shipped_rules()), level_1_2::level_1_2(&crate::rules::shipped_rules())],
                    Vec::new(),
                ),
            );
            app.init_resource::<ambition_platformer2d::time::WorldTime>();
            app.add_plugins(MaryORulesPlugin::global());
            let body = app
                .world_mut()
                .spawn(ambition_platformer2d::engine_core::BodyKinematics { material: Default::default(),
                    pos: ambition_platformer2d::engine_core::Vec2::new(
                        at.x,
                        (at.top_y + at.base_y) * 0.5,
                    ),
                    vel: ambition_platformer2d::engine_core::Vec2::ZERO,
                    canonical_size: ambition_platformer2d::engine_core::Vec2::new(24.0, 40.0),
                    facing: 1.0,
                })
                .insert(ambition_platformer2d::characters::control::DrivingParticipant(
                    ambition_platformer2d::characters::control::PlayerSlot::PRIMARY,
                ))
                .id();
            let _ = body;
            app.update();
            app.update();
            app.update();
            let mut sequences = app.world_mut().query::<&flag::FlagSequence>();
            let phase = sequences.single(app.world()).expect("the live room's sequence").phase;
            !matches!(phase, flag::FlagPhase::Idle)
        }

        let here = pole_for_room(level_1_2::LEVEL_1_2_ROOM_ID);
        let elsewhere = pole_for_room(LEVEL_1_1_ROOM_ID);
        assert_ne!(here.x, elsewhere.x, "the two levels' poles must stand apart");
        assert!(grabs_at(here), "she touched 1-2's pole in 1-2 and did not grab it");
        assert!(
            !grabs_at(elsewhere),
            "she grabbed at 1-1's pole while in 1-2: the flag read another room's goal"
        );
    }

    /// Seat a body that took the live room's goal: the tally sends the taker's
    /// body on, so a level with no taker in its room asks nobody to leave.
    fn seat_a_taker(app: &mut App) {
        use ambition_platformer2d::characters::control::{DrivingParticipant, PlayerSlot};
        use ambition_platformer2d::platformer::lifecycle::{InRoomInstance, LiveRoomInstance};
        let world = app.world_mut();
        let mut rooms = world.query::<(&LiveRoomInstance, &mut flag::FlagSequence)>();
        let (room, mut sequence) = rooms.single_mut(world).expect("the live room's sequence");
        let room = *room;
        sequence.taker = Some(PlayerSlot::PRIMARY);
        let mut seated = world.query::<&DrivingParticipant>();
        if seated.iter(world).next().is_none() {
            world.spawn((
                ambition_platformer2d::platformer::sim_id::SimId::placement("fixture_taker"),
                DrivingParticipant(PlayerSlot::PRIMARY),
                InRoomInstance(room),
            ));
        }
    }

    /// The level-end transition is a REQUEST, and a request can be dropped.
    ///
    /// maybe that you get to it in a weird way — you can keep playing after you
    /// hit the flag instead of transitioning to the next level."*
    ///
    /// Its recovery model IS the producer asking again. The flag asked once, reset itself to
    /// `Idle` in the same call, and `run_flag_sequence` then handed control back on the very
    /// next frame. Any of the transaction's several silent drop paths therefore reads, from the
    /// couch, as the flag doing nothing.
    ///
    /// This test is that drop: a bare app with no host to commit a transition.
    /// She must stay held at the pole, still asking.
    #[test]
    fn a_dropped_level_transition_does_not_hand_control_back() {

        let mut app = App::new();
        app.insert_resource(ambition_platformer2d::sprite_sheet::test_support::shared_sprites());
        ambition_platformer2d::engine::add_headless_foundation(&mut app);
        ambition_platformer2d::world::rooms::insert_room_set(
            app.world_mut(),
            rooms_in_mode(None),
        );
        ambition_platformer2d::world::rooms::insert_room_set(
            app.world_mut(),
            ambition_platformer2d::world::rooms::RoomSet::from_parts_or_panic(
                LEVEL_1_1_ROOM_ID,
                vec![level_1_1(&crate::rules::shipped_rules()), level_1_2::level_1_2(&crate::rules::shipped_rules())],
                Vec::new(),
            ),
        );
        app.insert_resource(ambition_platformer2d::time::WorldTime::new(0.0, crate::rules::shipped_rules().level.cycle_dwell_seconds * 0.5));
        app.add_plugins(MaryORulesPlugin::global());

        app.update();
        {
            let mut q = app.world_mut().query::<&mut flag::FlagSequence>();
            let world = app.world_mut();
            let mut seq = q.iter_mut(world).next().expect("the live room has its sequence");
            seq.phase = flag::FlagPhase::Tallied { score: 800 };
            // The course-clear cue has played out: only the tally is read here.
            seq.since_touch = crate::rules::shipped_rules().flag.victory_music_seconds;
        }
        seat_a_taker(&mut app);

        // Two halves of the dwell, then one more frame: the request has been
        // written and NOTHING has consumed it, because this app has no host.
        app.update();
        app.update();
        app.update();

        let mut q = app.world_mut().query::<&flag::FlagSequence>();
        let phase = q.iter(app.world()).next().expect("owner").phase;
        assert!(
            !matches!(phase, flag::FlagPhase::Idle),
            "the transition was dropped and the room never changed, so the flag \
             sequence must NOT have rearmed to Idle — an Idle sequence is \
             `run_flag_sequence` releasing ControlHolds, which is the player \
             walking away from a level they already finished. Phase was {phase:?}"
        );
    }

    /// The level's half of leaving: after the dwell it banks the grab once and
    /// asks its room's `Departure` for the next room with its taker, and it holds the tally
    /// while the engine carries the trip out. Its own replay starts the next
    /// lap (the engine reports it as the trip's end); a replay it did not ask
    /// for (a death) does not. This bare app has no departure driver, so the
    /// test plays the engine's part.
    /// A tally that has been read still waits for the course-clear cue; a cue
    /// that has played out still waits for the tally to be read.
    #[test]
    fn the_level_leaves_when_the_tally_is_read_and_the_cue_has_played() {
        let rules = crate::rules::shipped_rules();
        let at = |tally_dwell, since_touch| flag::FlagSequence {
            phase: flag::FlagPhase::Tallied { score: 100 },
            tally_dwell,
            since_touch,
            ..Default::default()
        };
        let (read, played) = (rules.level.cycle_dwell_seconds, rules.flag.victory_music_seconds);
        assert!(!ready_to_leave(&rules, &at(read, played - 0.1)), "the cue is still playing");
        assert!(!ready_to_leave(&rules, &at(read - 0.1, played + 3.0)), "the tally is still being read");
        assert!(ready_to_leave(&rules, &at(read, played)));
    }

    #[test]
    fn a_read_tally_asks_to_leave_once_and_its_own_replay_starts_the_lap() {
        use ambition_platformer2d::session::{Departure, DepartureState, Destination};

        let mut app = App::new();
        app.insert_resource(ambition_platformer2d::sprite_sheet::test_support::shared_sprites());
        ambition_platformer2d::engine::add_headless_foundation(&mut app);
        ambition_platformer2d::world::rooms::insert_room_set(
            app.world_mut(),
            rooms_in_mode(None),
        );
        // Half the dwell per frame: frame 1 arms nothing, frame 2 crosses it.
        app.insert_resource(ambition_platformer2d::time::WorldTime::new(0.0, crate::rules::shipped_rules().level.cycle_dwell_seconds * 0.5));
        app.add_plugins(MaryORulesPlugin::global());
        app.update();

        fn owner(app: &mut App) -> (flag::FlagPhase, f32, u32, DepartureState) {
            let mut q = app.world_mut().query::<&MaryOLevelState>();
            let level = q.single(app.world()).expect("the mode owner");
            let (remaining, score) = (level.time_remaining, level.score);
            let mut rooms = app.world_mut().query::<(&flag::FlagSequence, &Departure)>();
            let (sequence, departure) = rooms.single(app.world()).expect("the live room's sequence and departure");
            (sequence.phase, remaining, score, departure.state.clone())
        }
        fn tally_with_the_clock_at(app: &mut App, remaining: f32) {
            let mut q = app.world_mut().query::<&mut MaryOLevelState>();
            q.single_mut(app.world_mut()).expect("the mode owner").time_remaining = remaining;
            let mut sequences = app.world_mut().query::<&mut flag::FlagSequence>();
            let mut sequence = sequences.single_mut(app.world_mut()).expect("the live room's sequence");
            sequence.phase = flag::FlagPhase::Tallied { score: 800 };
            // The course-clear cue has played out: only the tally is read here.
            sequence.since_touch = crate::rules::shipped_rules().flag.victory_music_seconds;
            seat_a_taker(app);
        }
        fn engine_sets(app: &mut App, state: DepartureState) {
            let mut q = app.world_mut().query_filtered::<&mut Departure, bevy::prelude::With<flag::FlagSequence>>();
            q.single_mut(app.world_mut()).expect("the live room's departure").state = state;
        }
        fn admit_a_replay(app: &mut App) {
            app.world_mut().write_message(
                ambition_platformer2d::combat::events::RoomReplayAdmitted::because(
                    ambition_platformer2d::combat::RoomResetReason::Manual,
                ),
            );
        }

        tally_with_the_clock_at(&mut app, 123.0);
        app.update();
        let (phase, remaining, score, state) = owner(&mut app);
        assert!(matches!(phase, flag::FlagPhase::Tallied { .. }), "the tally holds for the dwell");
        assert_eq!((remaining, score, state), (123.0, 0, DepartureState::Staying));

        app.update();
        let (phase, remaining, score, state) = owner(&mut app);
        assert!(
            matches!(phase, flag::FlagPhase::Tallied { .. }),
            "asking to leave must not hand control back"
        );
        assert_eq!(
            (remaining, score, state),
            (123.0, 800, DepartureState::Requested(Destination::NextRoom)),
            "the dwell has passed: the grab is banked and the level asks to leave"
        );

        // The engine resolves no successor and replays. A tick later the grab is
        // still banked once.
        engine_sets(&mut app, DepartureState::Replaying { asked: 0.0 });
        app.update();
        let (phase, _, score, _) = owner(&mut app);
        assert!(matches!(phase, flag::FlagPhase::Tallied { .. }));
        assert_eq!(score, 800, "the grab was banked twice");

        // The engine reports the trip's end: a replay of this room.
        engine_sets(&mut app, DepartureState::Ended(ambition_platformer2d::session::TripEnd::Replayed { room: None }));
        app.update();
        let (phase, remaining, ..) = owner(&mut app);
        // The lap starts before the clock runs, so the full clock has already
        // spent this frame.
        assert_eq!(
            (phase, remaining),
            (flag::FlagPhase::Idle, crate::rules::shipped_rules().level.starting_time - crate::rules::shipped_rules().level.cycle_dwell_seconds * 0.5),
            "the level's own replay was admitted and the lap did not start again"
        );

        // A replay the level did not ask for leaves the lap alone.
        engine_sets(&mut app, DepartureState::Staying);
        tally_with_the_clock_at(&mut app, 50.0);
        admit_a_replay(&mut app);
        app.update();
        let (phase, remaining, ..) = owner(&mut app);
        assert!(
            matches!(phase, flag::FlagPhase::Tallied { .. }) && remaining == 50.0,
            "a replay the level did not ask for restarted its lap: {phase:?}, {remaining}"
        );
    }

    /// A trip that ends with no new room and no admitted replay (the engine gave
    /// up) still starts the next lap, so she is not held at the pole forever.
    #[test]
    fn a_trip_that_ends_in_place_starts_the_lap() {
        use ambition_platformer2d::session::{Departure, DepartureState, Destination};

        let mut app = App::new();
        app.insert_resource(ambition_platformer2d::sprite_sheet::test_support::shared_sprites());
        ambition_platformer2d::engine::add_headless_foundation(&mut app);
        ambition_platformer2d::world::rooms::insert_room_set(
            app.world_mut(),
            rooms_in_mode(None),
        );
        app.insert_resource(ambition_platformer2d::time::WorldTime::new(0.0, crate::rules::shipped_rules().level.cycle_dwell_seconds));
        app.add_plugins(MaryORulesPlugin::global());
        app.update();
        {
            let mut q = app.world_mut().query::<&mut flag::FlagSequence>();
            let mut sequence = q.single_mut(app.world_mut()).unwrap();
            sequence.phase = flag::FlagPhase::Tallied { score: 800 };
            // The course-clear cue has played out: only the tally is read here.
            sequence.since_touch = crate::rules::shipped_rules().flag.victory_music_seconds;
        }
        seat_a_taker(&mut app);
        app.update();
        let mut q = app.world_mut().query_filtered::<&mut Departure, bevy::prelude::With<flag::FlagSequence>>();
        let mut departure = q.single_mut(app.world_mut()).unwrap();
        assert_eq!(departure.state, DepartureState::Requested(Destination::NextRoom));
        departure.state = DepartureState::Staying;
        app.update();
        let mut q = app.world_mut().query::<&flag::FlagSequence>();
        assert_eq!(q.single(app.world()).unwrap().phase, flag::FlagPhase::Idle);
    }

    /// Every level's goal names where it goes, and the levels form a
    /// CIRCUIT.
    ///
    /// the destination was compiled in, so a level physically could not
    /// lead anywhere: completion wrote `RoomReplayRequested` unconditionally.
    /// you complete world 1-1 … The end of 1-2 should transition back to 1-1."*
    ///
    /// this asserts the WIRING — that the exits form a circuit, and that
    /// `Replay` is still what an unnamed room gets — rather than driving a
    /// playthrough. The end-to-end run belongs to the fixture course, and the
    /// course deliberately loops, so the transition case has no route to ride.
    #[test]
    fn the_levels_name_each_other_and_anything_else_still_loops() {
        let authored = authored_area_ids();
        assert!(
            authored.len() >= 2,
            "a circuit needs at least two levels to be a claim about anything; \
             the world authors {authored:?}"
        );

        let mut visited = vec![LEVEL_1_1_ROOM_ID.to_string()];
        let mut here = LEVEL_1_1_ROOM_ID.to_string();
        let mut closed = false;
        // One hop per area plus one: enough for the real circuit, never enough
        // to hide a broken one.
        for _ in 0..=authored.len() {
            let Some(next) = authored_level(&crate::rules::shipped_rules(), &here).metadata.next_room else {
                panic!(
                    "finishing `{here}` loops in place, so the walk {visited:?} \
                     is a DEAD END — an authored level with no `next_room` is \
                     the end of the game, not a level"
                );
            };
            if next == LEVEL_1_1_ROOM_ID {
                closed = true;
                break;
            }
            assert!(
                !visited.contains(&next),
                "finishing `{here}` leads to `{next}`, already on this walk \
                 ({visited:?}) — a SHORT LOOP that never returns to the entry, \
                 not a circuit"
            );
            visited.push(next.clone());
            here = next;
        }
        assert!(
            closed,
            "walked {visited:?} without ever coming back to `{}`; the authored \
             areas are {authored:?}",
            LEVEL_1_1_ROOM_ID
        );
        // A level that is not on the circuit is a side room: a loading zone
        // of a level leads to it (the warp room, from the sky of 1-1).
        let side_rooms = side_room_ids();
        let unreached: Vec<&String> = authored
            .iter()
            .filter(|area| !visited.contains(area) && !side_rooms.contains(area))
            .collect();
        assert!(
            unreached.is_empty(),
            "the circuit closed after visiting {visited:?} and loading zones lead to \
             {side_rooms:?}, but the world authors {unreached:?} also — a level nobody \
             can reach by playing is as good as unauthored"
        );

        assert_eq!(
            test_course::test_course().metadata.next_room,
            None,
            "the fixture course names no successor, so it loops"
        );

        // and every named destination is a room this world actually has.
        // A goal pointing at a room nobody built degrades to a replay with a
        // warning, which is deliberate but is not something to ship: it would
        // read as "the flag is broken" to a player and to nobody as a typo.
        let world = mary_o_session_world(&crate::rules::shipped_rules());
        for room in world.room_set.rooms().iter() {
            if let Some(target) = &room.metadata.next_room {
                assert!(
                    world.room_set.rooms().iter().any(|r| &r.id == target),
                    "room `{}` sends its goal to `{target}`, which this world \
                     does not contain",
                    room.id
                );
            }
        }
    }

    /// 1-2 has a goal to reach, and it is a real block in the room.
    ///
    /// the level had an EXIT — an alcove that walks you back to the surface —
    /// and no END. Those are different affordances: leaving is not finishing,
    /// and only one of them can name a destination.
    #[test]
    fn level_one_two_authors_the_pole_its_resource_describes() {
        let room = level_1_2::level_1_2(&crate::rules::shipped_rules());
        let pole = level_1_2::goal_pole(&crate::rules::shipped_rules());
        let block = room
            .world
            .blocks
            .iter()
            .find(|b| b.name == "goal_pole")
            .expect("1-2 authors a goal pole");
        let centre = (block.aabb.min.x + block.aabb.max.x) * 0.5;
        assert!(
            (centre - pole.x).abs() < 0.001,
            "the pole resource and the authored shaft are the same object: \
             block centre {centre}, resource x {}",
            pole.x
        );
        assert!(
            matches!(block.kind, ae::BlockKind::OneWay),
            "the pole is ONE-WAY: a flagpole you can walk into is a wall, and a \
             wall parks the body outside its own grab band"
        );
        // There is nothing left to race: the pole is now the ONLY way out of 1-2, which is a
        // stronger claim than the one the alcove made necessary and is the one worth asserting.
        assert!(
            room.loading_zones.is_empty(),
            "1-2 authors a loading zone again ({:?}) — finishing is the only way \
             out of this room, and a second one is the shortcut Jon rejected \
             coming back",
            room.loading_zones
                .iter()
                .map(|zone| zone.id.as_str())
                .collect::<Vec<_>>()
        );
        assert!(
            pole.x < room.world.size.x,
            "the goal stands inside the room"
        );
    }

    /// Each of her shaders in `src/shaders` is served as the file is saved,
    /// at the path its material names, so a shader edit costs a restart and
    /// no build of this crate.
    #[test]
    fn each_shader_is_served_as_its_file_is_saved() {
        use bevy::prelude::{AssetApp, AssetPlugin, AssetServer, MinimalPlugins};
        let mut app = App::new();
        app.insert_resource(ambition_platformer2d::sprite_sheet::test_support::shared_sprites());
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<bevy::shader::Shader>();
        quasar_shader::install(&mut app);
        shimmer_shader::install(&mut app);
        fire_shader::install(&mut app);
        cosmic_aura::install(&mut app);
        cosmic_barrier::install(&mut app);
        let source = app.world().resource::<AssetServer>().get_source("embedded").unwrap().reader();
        let shaders = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/shaders");
        let mut files: Vec<_> = std::fs::read_dir(&shaders).unwrap().map(|entry| entry.unwrap().path()).collect();
        files.sort();
        assert!(files.len() >= 5, "premise: the shaders are on disk: {files:?}");
        for file in files {
            let name = file.file_name().unwrap().to_str().unwrap();
            let served = std::path::PathBuf::from("ambition_demo_mary_o/shaders").join(name);
            let bytes = bevy::tasks::block_on(async {
                let mut reader = source.read(&served).await.unwrap_or_else(|error| panic!("{name} is not served: {error}"));
                let mut bytes = Vec::new();
                reader.read_to_end(&mut bytes).await.unwrap();
                bytes
            });
            assert!(bytes == std::fs::read(&file).unwrap(), "{name} is served, but not as its file is saved");
        }
    }
}

#[cfg(test)]
mod flag_geometry_oracle {
    use super::*;

    // `the_pole_resource_is_the_authored_block` IS GONE, and
    // deleting it is the point of the change it was watching. It compared
    // `goal_pole()` — built from `POLE_COLUMN` and `POLE_WIDTH` — against the
    // authored `goal_pole` block, because two descriptions of one flag can
    // drift. [`authored_pole`] reads the block, so there is one description now
    // and the comparison is `x == x`: a test that cannot fail, which is worse
    // than no test because it reads like coverage.

    /// Two rooms, two poles, no shared answer.
    #[test]
    fn every_room_finishes_on_the_pole_that_stands_in_it() {
        let one_one = pole_for_room(LEVEL_1_1_ROOM_ID);
        let one_two = pole_for_room(level_1_2::LEVEL_1_2_ROOM_ID);
        assert!(
            (one_one.x - one_two.x).abs() > T,
            "1-1 and 1-2 report the same flag at x={}; a goal you can reach in a \
             room whose pole belongs to another one never fires",
            one_one.x
        );
        for (room, pole) in [(level_1_1(&crate::rules::shipped_rules()), one_one), (level_1_2::level_1_2(&crate::rules::shipped_rules()), one_two)] {
            let shaft = room
                .world
                .blocks
                .iter()
                .find(|block| block.name == GOAL_POLE_PREFIX)
                .unwrap_or_else(|| panic!("`{}` authors no goal pole", room.id));
            assert!(
                shaft.aabb.min.x <= pole.x && pole.x <= shaft.aabb.max.x,
                "`{}`'s pole is reported at x={} and its shaft is at {:?}",
                room.id,
                pole.x,
                shaft.aabb
            );
        }
    }

    /// The grab band is narrower than the pole is tall, and the pole spans a real slide.
    #[test]
    fn the_pole_is_tall_enough_to_have_score_bands() {
        let pole = goal_pole();
        let span = pole.base_y - pole.top_y;
        assert!(span > 100.0, "a {span}px pole has no bands worth sliding");
        assert_eq!(flag::flag_score(&crate::rules::shipped_rules(), pole.grab_height(pole.top_y)), 5000);
        assert_eq!(flag::flag_score(&crate::rules::shipped_rules(), pole.grab_height(pole.base_y)), 100);
    }
}

/// Value projections for this demo's rollback state.
///
/// every one of these registrations was PRESENCE-ONLY, and nothing caught
/// it for months: `no_snapshot_registration_is_inert` and its sibling sweep run
/// against `Platformer2dSimHarness`, and the harness composed
/// `AmbitionGameSimulationPlugin` alone — Ambition's own content and none of the
/// demos. Deleting the build-time `SessionRoot` made the
/// harness compose the shipped shell host, and eighteen content registrations
/// across three crates arrived on the checker at once.
///
/// A presence probe satisfies the coverage sweep while seeing nothing of the
/// VALUE: a desync in any of these state types would have been localized to
/// "something in Mary-O", which is the resolution the whole oracle exists to
/// improve on.
///
/// f32 goes through `to_bits`, deliberately. A checksum that rounded would
/// call two timelines equal one ulp apart, and one ulp of a death timer is one
/// frame of difference by the time it reaches a comparison.
mod rollback_probes {
    use super::*;

    pub(super) fn level_state(state: &MaryOLevelState) -> u64 {
        (state.time_remaining.to_bits() as u64)
            ^ ((state.score as u64) << 8)
            ^ ((state.lives as u64) << 40)
            ^ ((state.intro_card.to_bits() as u64) << 1)
    }

    pub(super) fn flag_sequence(sequence: &flag::FlagSequence) -> u64 {
        let phase = match &sequence.phase {
            flag::FlagPhase::Idle => 1,
            flag::FlagPhase::Sliding { score } => 2 ^ ((*score as u64) << 8),
            flag::FlagPhase::WalkingOff { score, remaining } => {
                3 ^ ((*score as u64) << 8) ^ ((remaining.to_bits() as u64) << 32)
            }
            flag::FlagPhase::Tallied { score } => 4 ^ ((*score as u64) << 8),
            flag::FlagPhase::Castle { score, beat, since } => {
                5 ^ ((*score as u64) << 8) ^ ((*beat as u64) << 24) ^ ((since.to_bits() as u64) << 32)
            }
        };
        // the DRIVEN position is half the state: while the flag sequence owns
        // the body, a rewind that restored the phase and not the position would
        // put the body somewhere the phase does not describe.
        let driven = sequence
            .driven
            .map(|at| (at.x.to_bits() as u64) ^ ((at.y.to_bits() as u64) << 32))
            .unwrap_or(0);
        let taker = sequence.taker.map_or(0, |slot| u64::from(slot.0) + 1);
        phase
            ^ driven.rotate_left(17)
            ^ (taker << 56)
            ^ (sequence.tally_dwell.to_bits() as u64).rotate_left(23)
            ^ (sequence.since_touch.to_bits() as u64).rotate_left(41)
    }

    pub(super) fn pipe_entry_latch(latch: &pipe::PipeEntryLatch) -> u64 {
        latch.pressed as u64
    }

    pub(super) fn pipe_transit(transit: &pipe::PipeTransit) -> u64 {
        let phase = match transit.phase {
            pipe::TransitPhase::Swallowing => 1,
            pipe::TransitPhase::Emerging => 2,
            pipe::TransitPhase::Centering => 3,
            pipe::TransitPhase::Leaving => 4,
        };
        // The transit OWNS the body's position for its duration, so `elapsed`
        // alone is not the state — where it is going matters as much.
        let point = |v: ae::Vec2| (v.x.to_bits() as u64) ^ ((v.y.to_bits() as u64) << 32);
        phase
            ^ ((transit.elapsed.to_bits() as u64) << 8)
            ^ point(transit.from).rotate_left(7)
            ^ point(transit.to).rotate_left(19)
            ^ point(transit.arrival).rotate_left(31)
            ^ point(transit.swallowed).rotate_left(43)
            ^ ((transit.leaves as u64) << 5)
            ^ transit.room.map_or(0, |room| u64::from(room.ordinal()) + 1).rotate_left(53)
    }
}
